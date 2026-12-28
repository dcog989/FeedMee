import type { AppSettings, Article, Folder, Tag } from "./types";
import type { UIState } from "./ui.svelte";

export type Theme = "light" | "dark" | "system";
export type SortOrder = "desc" | "asc";

export interface TagStore {
  getArticleTags(articleId: number): Promise<Tag[]>;
  getAllTags(): Promise<Tag[]>;
  addTag(articleId: number, name: string): Promise<Tag>;
  removeTag(articleId: number, tagId: number): Promise<void>;
  deleteTag(tagId: number): Promise<void>;
}

export interface FeedSelection {
  selectedFeedId: number | null;
  selectedFolderId: number | null;
}

export interface ArticleSelection {
  selectedArticle: Article | null;
  selectArticle(article: Article): void;
}

export interface FolderCollection {
  folders: Folder[];
}

export interface ArticleCollection {
  articles: Article[];
  isLoadingArticles: boolean;
}

export interface SearchState {
  searchQuery: string;
}

export interface SortState {
  sortOrder: SortOrder;
}

export interface AppSettingsRef {
  settings: AppSettings;
}

export interface PaneFocus {
  focusedPane: "nav" | "list" | "reading";
}

export interface BlockedPhrasesState {
  blockedPhrases: string[];
}

export interface RefreshTimestampState {
  lastRefreshed: Map<number, number>;
  persistLastRefreshed(): void;
}

export interface RefreshFolders {
  refreshFolders(): Promise<void>;
}

export interface RefreshFeeds extends RefreshFolders {
  refreshFeeds(feedIds: number[]): Promise<void>;
}

export interface RefreshAllFeeds extends RefreshFeeds {
  refreshAllFeeds(): Promise<void>;
}

export interface ReloadArticleList {
  reloadCurrentArticleList(): Promise<void>;
}

export interface SelectFeed {
  selectFeed(feedId: number): Promise<void>;
}

export interface MarkArticleRead {
  setArticleRead(article: Article, read: boolean): void;
}

export interface SettingsDialog {
  showSettings: boolean;
  openSettings(): void;
  closeSettings(): void;
}

export interface UserPrompt {
  alert(message: string): void;
  success(message: string): void;
  confirm(message: string, onConfirm: () => void | Promise<void>): void;
}

export interface ArticleStore
  extends FeedSelection,
    ArticleSelection,
    ArticleCollection,
    SearchState,
    SortState,
    AppSettingsRef,
    PaneFocus,
    BlockedPhrasesState,
    ReloadArticleList,
    MarkArticleRead,
    UserPrompt {
  readonly pageSize: number;
  readonly latestHours: number;
  page: number;
  hasMore: boolean;
  thumbnailEpoch: number;
  invalidateThumbnails(): void;
  adjustUnreadCount(feedId: number, delta: number): void;
  setSearch(query: string): Promise<void>;
  toggleSaved(article: Article): Promise<void>;
  fetchFullContent(article: Article): Promise<string | null>;
  loadMore(): Promise<void>;
}

export interface FeedStore
  extends FeedSelection,
    FolderCollection,
    ArticleSelection,
    ArticleCollection,
    RefreshTimestampState,
    BlockedPhrasesState,
    RefreshAllFeeds,
    ReloadArticleList,
    SelectFeed,
    UserPrompt {
  expandedFolders: Set<number>;
  markAllRead(): Promise<void>;
  markAllUnread(): Promise<void>;
  addFeed(url: string, folderId?: number | null): Promise<void>;
  createFolder(name: string): Promise<void>;
  importOpml(): Promise<void>;
  exportOpml(): Promise<void>;
  renameFolder(id: number, newName: string): Promise<void>;
  renameFeed(id: number, newName: string, newUrl: string): Promise<boolean>;
  deleteFeed(id: number): Promise<void>;
  deleteFolder(id: number): Promise<void>;
  moveFeed(feedId: number, folderId: number | null): Promise<void>;
  setBlockedPhrases(phrases: string[]): Promise<void>;
}

export interface NavStore
  extends FeedSelection,
    FolderCollection,
    ArticleSelection,
    ArticleCollection,
    SearchState,
    AppSettingsRef,
    PaneFocus,
    ReloadArticleList,
    SelectFeed,
    MarkArticleRead {
  expandedFolders: Set<number>;
  selectFolder(folderId: number): Promise<void>;
  navUp(): void;
  navDown(): void;
  articleUp(): void;
  articleDown(): void;
}

export interface RefreshStore
  extends FeedSelection,
    FolderCollection,
    RefreshTimestampState,
    RefreshAllFeeds,
    ReloadArticleList {
  updatingFeedIds: Set<number>;
  isRefreshingFeeds: boolean;
  readonly debounceMs: number;
  isFeedFresh(feedId: number): boolean;
  isFeedUpdating(feedId: number): boolean;
  isFolderUpdating(folderId: number): boolean;
  isFolderFresh(folderId: number): boolean;
  isAllFresh(): boolean;
  requestRefreshFeed(feedId: number): Promise<void>;
  requestRefreshFolder(folderId: number): Promise<void>;
}

export interface UIStore extends UIState, PaneFocus, SettingsDialog, UserPrompt {
  openAbout(): void;
  closeAbout(): void;
  closeModal(): void;
}

export interface SettingsStore extends SortState, AppSettingsRef, PaneFocus, SettingsDialog {
  theme: Theme;
  navWidth: number;
  listWidth: number;
  saveSettings(newSettings: AppSettings, closeModal?: boolean): Promise<void>;
  setTheme(theme: Theme): void;
  setSortOrder(order: SortOrder): Promise<void>;
  persistLayoutSettings(): void;
}

export interface ShortcutStore {
  customShortcuts: Record<string, string>;
  setShortcut(commandId: string, key: string): void;
  resetShortcut(commandId: string): void;
}

export interface AppState
  extends ArticleStore,
    FeedStore,
    NavStore,
    UIStore,
    SettingsStore,
    ShortcutStore,
    TagStore,
    RefreshStore {}
