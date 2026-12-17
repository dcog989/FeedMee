import { beforeEach, describe, expect, it, vi } from "vitest";
import { createFeedRefresher } from "./feedRefresh.svelte";
import type { RefreshStore } from "./storeTypes";
import { makeFeed, makeFolder } from "./utils/testFixtures";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const DEBOUNCE_MS = 60_000;

function makeHarness(folders = [makeFolder(1, [makeFeed(1), makeFeed(2)])], freshIds: number[] = []) {
  const lastRefreshed = new Map(freshIds.map((id): [number, number] => [id, Date.now()]));
  const state = {
    folders,
    updatingFeedIds: new Set<number>(),
    lastRefreshed,
    debounceMs: DEBOUNCE_MS,
    isRefreshingFeeds: false,
    selectedFeedId: null,
    selectedFolderId: null,
    persistLastRefreshed: () => {},
    refreshFolders: vi.fn(async () => {}),
    reloadCurrentArticleList: vi.fn(async () => {}),
    isFeedFresh: (feedId: number) => Date.now() - (lastRefreshed.get(feedId) ?? 0) < DEBOUNCE_MS,
  } as unknown as RefreshStore;
  // Reads the current set, which the refresher replaces on every change.
  state.isFeedUpdating = (feedId: number) => state.updatingFeedIds.has(feedId);

  return { state, refresher: createFeedRefresher(state) };
}

beforeEach(() => {
  invoke.mockReset();
});

describe("refreshAllFeeds", () => {
  it("refreshes every stale feed once and clears the updating set", async () => {
    invoke.mockResolvedValue(3);
    const { state, refresher } = makeHarness();

    await refresher.refreshAllFeeds();

    expect(invoke).toHaveBeenCalledTimes(2);
    expect(invoke).toHaveBeenCalledWith("refresh_feed", { feedId: 1 });
    expect(invoke).toHaveBeenCalledWith("refresh_feed", { feedId: 2 });
    expect(state.updatingFeedIds.size).toBe(0);
    expect(state.isRefreshingFeeds).toBe(false);
    expect(state.folders[0].feeds[0].unread_count).toBe(3);
  });

  it("does nothing when every feed is fresh and has an icon", async () => {
    const folders = [
      makeFolder(1, [
        makeFeed(1, { icon_url: "https://example.com/icon.png" }),
        makeFeed(2, { icon_url: "https://example.com/icon.png" }),
      ]),
    ];
    const { state, refresher } = makeHarness(folders, [1, 2]);

    await refresher.refreshAllFeeds();

    expect(invoke).not.toHaveBeenCalled();
    expect(state.isRefreshingFeeds).toBe(false);
  });

  it("refreshes a fresh feed once to resolve a missing icon", async () => {
    invoke.mockResolvedValue(0);
    const { refresher } = makeHarness([makeFolder(1, [makeFeed(1)])], [1]);

    await refresher.refreshAllFeeds();

    expect(invoke).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenCalledWith("refresh_feed", { feedId: 1 });
  });

  it("refreshes the selected feed before the rest of the queue", async () => {
    invoke.mockResolvedValue(0);
    const folders = [
      makeFolder(
        1,
        [1, 2, 3, 4, 5, 6].map((id) => makeFeed(id)),
      ),
    ];
    const { state, refresher } = makeHarness(folders);
    state.selectedFeedId = 6;

    await refresher.refreshAllFeeds();

    expect(invoke.mock.calls[0]).toEqual(["refresh_feed", { feedId: 6 }]);
  });

  it("publishes the visible view before unrelated feeds finish", async () => {
    let releaseOther = (_count: number) => {};
    invoke.mockImplementation((_command, args: { feedId: number }) =>
      args.feedId === 2
        ? new Promise<number>((resolve) => {
            releaseOther = resolve;
          })
        : Promise.resolve(0),
    );
    const folders = [makeFolder(1, [makeFeed(1)]), makeFolder(2, [makeFeed(2)])];
    const { state, refresher } = makeHarness(folders);
    state.selectedFolderId = 1;
    const onPublished = vi.fn();

    const running = refresher.refreshAllFeeds(onPublished);
    for (let i = 0; i < 50 && onPublished.mock.calls.length === 0; i += 1) await Promise.resolve();

    expect(onPublished).toHaveBeenCalledTimes(1);
    expect(state.reloadCurrentArticleList).toHaveBeenCalledTimes(1);

    releaseOther(0);
    await running;
  });

  it("keeps the updating set clean when one feed fails", async () => {
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => {});
    invoke.mockImplementation((_command, args: { feedId: number }) =>
      args.feedId === 1 ? Promise.reject("boom") : Promise.resolve(4),
    );
    const { state, refresher } = makeHarness();

    await refresher.refreshAllFeeds();

    expect(invoke).toHaveBeenCalledTimes(2);
    expect(state.updatingFeedIds.size).toBe(0);
    expect(state.folders[0].feeds[0].unread_count).toBe(0);
    expect(state.folders[0].feeds[1].unread_count).toBe(4);
    consoleError.mockRestore();
  });
});

describe("requestRefreshFeed", () => {
  it("ignores a second request while the feed is refreshing", async () => {
    let release: (count: number) => void = () => {};
    invoke.mockImplementationOnce(
      () =>
        new Promise<number>((resolve) => {
          release = resolve;
        }),
    );
    const { state, refresher } = makeHarness([makeFolder(1, [makeFeed(1)])]);

    const first = refresher.requestRefreshFeed(1);
    await refresher.requestRefreshFeed(1);

    expect(invoke).toHaveBeenCalledTimes(1);

    release(5);
    await first;

    expect(state.updatingFeedIds.size).toBe(0);
  });
});
