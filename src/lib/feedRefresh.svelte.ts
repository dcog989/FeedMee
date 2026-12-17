import { invoke } from "@tauri-apps/api/core";
import type { RefreshStore } from "./storeTypes";
import { findFeed, resolveVisibleFeedIds, selectStaleFeeds } from "./utils/feeds";
import { withAdded, withRemoved } from "./utils/sets";

const REFRESH_CONCURRENCY = 5;
export const FEED_FAILURE_LIMIT = 10;

async function runWithConcurrency<T>(items: T[], fn: (item: T) => Promise<void>, concurrency: number) {
  let index = 0;
  const worker = async () => {
    while (index < items.length) {
      const item = items[index++];
      await fn(item);
    }
  };
  await Promise.all(Array.from({ length: concurrency }, () => worker()));
}

export function createFeedRefresher(state: RefreshStore) {
  let saveTimer: ReturnType<typeof setTimeout> | null = null;

  function saveLastRefreshed() {
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      state.persistLastRefreshed();
      saveTimer = null;
    }, 50);
  }

  async function performSingleFeedRefresh(feedId: number) {
    try {
      const unreadCount = await invoke<number>("refresh_feed", { feedId });
      state.lastRefreshed.set(feedId, Date.now());
      saveLastRefreshed();
      const feed = findFeed(state.folders, feedId);
      if (feed) feed.unread_count = unreadCount;
    } catch (e) {
      console.error(`Failed to refresh feed ${feedId}:`, e);
    } finally {
      // Remove from updating set — this is the single place that does it
      state.updatingFeedIds = withRemoved(state.updatingFeedIds, feedId);
    }
  }

  async function refreshAllFeeds(onVisiblePublished?: () => void | Promise<void>) {
    const staleFeeds = selectStaleFeeds(state.folders, {
      isFeedFresh: state.isFeedFresh,
      isFeedUpdating: state.isFeedUpdating,
      failureLimit: FEED_FAILURE_LIMIT,
    });
    // A feed with no stored icon needs one refresh to resolve it, even when its
    // articles are still fresh, or the sidebar keeps showing a blank favicon.
    const staleIds = new Set(staleFeeds.map((feed) => feed.id));
    const iconlessFeeds = state.folders
      .flatMap((folder) => folder.feeds)
      .filter(
        (feed) =>
          !feed.icon_url &&
          feed.source_type !== "bluesky" &&
          feed.error_count < FEED_FAILURE_LIMIT &&
          !state.isFeedUpdating(feed.id) &&
          !staleIds.has(feed.id),
      );
    const feedsToRefresh = [...staleFeeds, ...iconlessFeeds];
    if (feedsToRefresh.length === 0) return;

    state.isRefreshingFeeds = true;

    // Identify the currently viewed folder/feed so its list can be published as
    // soon as its own feeds finish, instead of waiting for the whole batch.
    const visibleFeedIds = resolveVisibleFeedIds(state.folders, {
      selectedFolderId: state.selectedFolderId,
      selectedFeedId: state.selectedFeedId,
    });
    // Refresh visible feeds first so they are not queued behind every other
    // stale feed when the concurrency slots are full.
    const visibleFeeds = feedsToRefresh.filter((f) => visibleFeedIds.has(f.id));
    const orderedFeeds = [...visibleFeeds, ...feedsToRefresh.filter((f) => !visibleFeedIds.has(f.id))];

    state.updatingFeedIds = withAdded(state.updatingFeedIds, ...orderedFeeds.map((f) => f.id));

    let visibleRemaining = visibleFeeds.length;
    let resolveVisible: (() => void) | null = null;
    const publishVisible = visibleRemaining > 0;
    const visibleDone = publishVisible
      ? new Promise<void>((resolve) => {
          resolveVisible = resolve;
        })
      : Promise.resolve();

    try {
      await Promise.all([
        runWithConcurrency(
          orderedFeeds,
          async (feed) => {
            await performSingleFeedRefresh(feed.id);
            if (visibleRemaining > 0 && visibleFeedIds.has(feed.id) && --visibleRemaining === 0) {
              resolveVisible?.();
            }
          },
          REFRESH_CONCURRENCY,
        ),
        publishVisible
          ? (async () => {
              await visibleDone;
              await state.refreshFolders();
              await state.reloadCurrentArticleList();
              await onVisiblePublished?.();
            })()
          : Promise.resolve(),
      ]);
      await state.refreshFolders();
      // If the visible selection was published early, avoid clearing the list again.
      if (!publishVisible && (state.selectedFeedId !== null || state.selectedFolderId !== null)) {
        await state.reloadCurrentArticleList();
        await onVisiblePublished?.();
      }
    } catch (e) {
      console.error("Failed to refresh all feeds:", e);
    } finally {
      state.isRefreshingFeeds = false;
    }
  }

  async function refreshFeeds(feedIds: number[]) {
    const pending = feedIds.filter((feedId) => !state.isFeedFresh(feedId) && !state.updatingFeedIds.has(feedId));
    if (pending.length === 0) return;

    state.updatingFeedIds = withAdded(state.updatingFeedIds, ...pending);
    try {
      await runWithConcurrency(pending, (feedId) => performSingleFeedRefresh(feedId), REFRESH_CONCURRENCY);
      await state.refreshFolders();
      if (state.selectedFeedId !== null || state.selectedFolderId !== null) {
        await state.reloadCurrentArticleList();
      }
    } catch (e) {
      console.error("Failed to refresh feeds:", e);
    }
  }

  async function requestRefreshFeed(feedId: number) {
    // The debounce covers manual clicks too: refreshing the same site again
    // inside the window is a no-op on purpose, so a user cannot hammer it.
    if (state.isFeedFresh(feedId) || state.updatingFeedIds.has(feedId)) return;

    // Mark as updating before kicking off the refresh.
    // performSingleFeedRefresh's finally block is the single place that removes it.
    state.updatingFeedIds = withAdded(state.updatingFeedIds, feedId);

    await performSingleFeedRefresh(feedId);
    await state.refreshFolders();

    if (state.selectedFeedId === feedId) {
      await state.reloadCurrentArticleList();
    }
  }

  async function requestRefreshFolder(folderId: number) {
    const folder = state.folders.find((f) => f.id === folderId);
    if (!folder || folder.feeds.length === 0) return;

    const staleFeeds = folder.feeds.filter((f) => !state.isFeedFresh(f.id) && !state.updatingFeedIds.has(f.id));
    if (staleFeeds.length === 0) return;

    state.updatingFeedIds = withAdded(state.updatingFeedIds, ...staleFeeds.map((f) => f.id));

    try {
      await runWithConcurrency(staleFeeds, (feed) => performSingleFeedRefresh(feed.id), REFRESH_CONCURRENCY);
      await state.refreshFolders();
      if (state.selectedFolderId === folderId || folder.feeds.some((f) => f.id === state.selectedFeedId)) {
        await state.reloadCurrentArticleList();
      }
    } catch (e) {
      console.error(`Failed to refresh folder ${folderId}:`, e);
    }
  }

  return { refreshAllFeeds, refreshFeeds, requestRefreshFeed, requestRefreshFolder };
}
