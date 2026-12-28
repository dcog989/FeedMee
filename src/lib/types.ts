export interface Folder {
  id: number;
  name: string;
  feeds: Feed[];
}

export interface Feed {
  id: number;
  name: string;
  folder_id: number | null;
  unread_count: number;
  has_error: boolean;
  error_count: number;
  source_type: string;
  display_url: string;
  source_id: string;
  icon_url: string;
}

export interface Article {
  id: number;
  feed_id: number;
  title: string;
  summary: string;
  author: string;
  url: string;
  image_url: string;
  timestamp: number;
  is_read: boolean;
  is_saved: boolean;
  has_tags: boolean;
}

export interface Tag {
  id: number;
  name: string;
}

export interface AppSettings {
  auto_update_interval_minutes: number;
  log_level: string;
  default_view_type: string;
  default_view_id: number;
  startup_article: string;
  mark_feed_read_on_exit: boolean;
  article_title_font: string;
  article_title_font_size: number;
  article_body_font: string;
  article_body_font_size: number;
  article_title_color: string;
  article_body_color: string;
  article_bg_color: string;
  thumbnail_size: number;
  article_retention_days: number;
}

/** Pre-load placeholder; keep in sync with `AppSettings::default()` in `src-tauri/src/settings.rs`. */
export const DEFAULT_SETTINGS: AppSettings = {
  auto_update_interval_minutes: 30,
  log_level: "info",
  default_view_type: "latest",
  default_view_id: -1,
  startup_article: "latest",
  mark_feed_read_on_exit: false,
  article_title_font: "",
  article_title_font_size: 32,
  article_body_font: "",
  article_body_font_size: 18,
  article_title_color: "",
  article_body_color: "",
  article_bg_color: "",
  thumbnail_size: 56,
  article_retention_days: 90,
};
