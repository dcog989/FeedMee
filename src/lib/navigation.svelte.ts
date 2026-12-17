import { invoke } from "@tauri-apps/api/core";
import type { NavStore } from "./storeTypes";
import { expandFolder as expandFolderSet } from "./utils/expandedFolders";
import { findFeed } from "./utils/feeds";
import { LS_LAST_VIEW_ID, LS_LAST_VIEW_TYPE, writeInt, writeString } from "./utils/persistence";

export function createNavigation(state: NavStore) {
  async function markFeedReadOnExit(previousFeedId: number | null) {
    if (!state.settings.mark_feed_read_on_exit || !previousFeedId || previousFeedId <= 0) return;
    try {
      await invoke("mark_all_read", { targetType: "feed", id: previousFeedId });
      const unreadCount = await invoke<number>("get_feed_unread_count", {
        feedId: previousFeedId,
      });
      const feed = findFeed(state.folders, previousFeedId);
      if (feed) feed.unread_count = unreadCount;
    } catch (e) {
      console.error("mark_feed_read_on_exit failed:", e);
    }
  }

  // The open article is left unread until the view changes; switching views
  // counts as leaving it, just like selecting another article does.
  function markSelectedArticleRead() {
    if (state.selectedArticle) state.setArticleRead(state.selectedArticle, true);
  }

  function persistLastView(type: "feed" | "folder", id: number) {
    writeString(LS_LAST_VIEW_TYPE, type);
    writeInt(LS_LAST_VIEW_ID, id);
  }

  async function selectFolder(folderId: number) {
    if (state.selectedFolderId === folderId && !state.selectedFeedId) return;
    void markFeedReadOnExit(state.selectedFeedId);
    state.searchQuery = "";
    state.selectedFolderId = folderId;
    state.selectedFeedId = null;
    markSelectedArticleRead();
    state.selectedArticle = null;
    state.isLoadingArticles = true;
    persistLastView("folder", folderId);
    try {
      await state.reloadCurrentArticleList();
      if (state.articles.length > 0) state.selectArticle(state.articles[0]);
      state.focusedPane = "nav";
    } finally {
      state.isLoadingArticles = false;
    }
  }

  async function selectFeed(feedId: number) {
    if (state.selectedFeedId === feedId) return;
    void markFeedReadOnExit(state.selectedFeedId);
    state.searchQuery = "";
    state.selectedFeedId = feedId;
    state.selectedFolderId = null;
    markSelectedArticleRead();
    state.selectedArticle = null;
    state.isLoadingArticles = true;
    if (feedId > 0) persistLastView("feed", feedId);
    try {
      await state.reloadCurrentArticleList();
      if (state.articles.length > 0) state.selectArticle(state.articles[0]);
      state.focusedPane = "nav";
    } finally {
      state.isLoadingArticles = false;
    }
  }

  function getFlatNavItems(): { type: "feed" | "folder"; id: number }[] {
    const items: { type: "feed" | "folder"; id: number }[] = [];
    for (const folder of state.folders) {
      // Folder 0 is the header-less "Uncategorized" section, so it has no row to land on.
      if (folder.id !== 0) items.push({ type: "folder", id: folder.id });
      if (folder.id === 0 || state.expandedFolders.has(folder.id)) {
        for (const feed of folder.feeds) {
          items.push({ type: "feed", id: feed.id });
        }
      }
    }
    return items;
  }

  function expandFolder(folderId: number) {
    state.expandedFolders = expandFolderSet(folderId);
  }

  function navUp() {
    const items = getFlatNavItems();
    if (items.length === 0) return;
    const currentIdx = items.findIndex(
      (i) =>
        (i.type === "feed" && i.id === state.selectedFeedId) ||
        (i.type === "folder" && i.id === state.selectedFolderId && !state.selectedFeedId),
    );
    const nextIdx = currentIdx <= 0 ? items.length - 1 : currentIdx - 1;
    const item = items[nextIdx];
    if (item.type === "feed") selectFeed(item.id);
    else {
      expandFolder(item.id);
      selectFolder(item.id);
    }
  }

  function navDown() {
    const items = getFlatNavItems();
    if (items.length === 0) return;
    const currentIdx = items.findIndex(
      (i) =>
        (i.type === "feed" && i.id === state.selectedFeedId) ||
        (i.type === "folder" && i.id === state.selectedFolderId && !state.selectedFeedId),
    );
    const nextIdx = currentIdx < 0 || currentIdx >= items.length - 1 ? 0 : currentIdx + 1;
    const item = items[nextIdx];
    if (item.type === "feed") selectFeed(item.id);
    else {
      expandFolder(item.id);
      selectFolder(item.id);
    }
  }

  function scrollSelectedIntoView(selector: string) {
    requestAnimationFrame(() => {
      document.querySelector<HTMLElement>(selector)?.scrollIntoView({ block: "nearest" });
    });
  }

  function articleUp() {
    if (state.articles.length === 0) return;
    const idx = state.articles.findIndex((a) => a.id === state.selectedArticle?.id);
    const nextIdx = idx <= 0 ? 0 : idx - 1;
    state.selectArticle(state.articles[nextIdx]);
    scrollSelectedIntoView(".list-area .article-card.selected");
  }

  function articleDown() {
    if (state.articles.length === 0) return;
    const idx = state.articles.findIndex((a) => a.id === state.selectedArticle?.id);
    const nextIdx = idx < 0 ? 0 : Math.min(idx + 1, state.articles.length - 1);
    state.selectArticle(state.articles[nextIdx]);
    scrollSelectedIntoView(".list-area .article-card.selected");
  }

  return {
    selectFeed,
    selectFolder,
    navUp,
    navDown,
    articleUp,
    articleDown,
  };
}
