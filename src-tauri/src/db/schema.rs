use super::kept_articles;
use log::info;
use rusqlite::{Connection, Result, params};

pub const DB_FILENAME: &str = "feedmee.sqlite";

/// Hidden feed that retains saved articles after their original feed is
/// deleted. Never listed to the user; mirrors the `folder_id = 0` sentinel.
pub const SAVED_FEED_ID: i64 = 0;

/// Schema batches in application order. `PRAGMA user_version` records how many
/// have run, so existing batches must never be edited — append a new one.
pub(crate) const MIGRATIONS: &[&str] = &[
    BASELINE_SCHEMA,
    UNIQUE_TAG_NAMES,
    FEED_ICON_URL,
    ARTICLE_GUID,
    EFFECTIVE_TIME_INDEX,
    ARTICLE_TAG_INDEX,
    UNIQUE_FOLDER_NAMES,
];

/// Latest and Today filter and sort on the effective time, which no column
/// index can serve: without this the view scans every article and sorts it.
const EFFECTIVE_TIME_INDEX: &str = "CREATE INDEX IF NOT EXISTS idx_articles_effective_time
            ON articles((CASE WHEN timestamp > 0 THEN timestamp ELSE created_at END), id);";

/// `article_tags` is keyed `(article_id, tag_id)`, so dropping a tag could only
/// find its links by scanning the whole table.
const ARTICLE_TAG_INDEX: &str = "CREATE INDEX IF NOT EXISTS idx_article_tags_tag ON article_tags(tag_id);";

/// Folder names are compared case-insensitively; libraries written before that
/// check could hold "News" and "news". Move their feeds to the oldest folder of
/// that name first, so the foreign keys survive the fold, then enforce it.
const UNIQUE_FOLDER_NAMES: &str = "UPDATE feeds SET folder_id = (
                SELECT MIN(keep.id)
                FROM folders dup
                JOIN folders keep ON keep.name = dup.name COLLATE NOCASE
                WHERE dup.id = feeds.folder_id
            )
            WHERE folder_id IN (
                SELECT dup.id FROM folders dup
                WHERE EXISTS (
                    SELECT 1 FROM folders older
                    WHERE older.name = dup.name COLLATE NOCASE AND older.id < dup.id
                )
            );
        DELETE FROM folders
            WHERE EXISTS (
                SELECT 1 FROM folders older
                WHERE older.name = folders.name COLLATE NOCASE AND older.id < folders.id
            );
        CREATE UNIQUE INDEX IF NOT EXISTS idx_folders_name_nocase ON folders(name COLLATE NOCASE);";

/// Sites increasingly serve a blank `/favicon.ico` and declare the real icon in
/// the page, so the resolved icon URL is stored with the feed.
const FEED_ICON_URL: &str = "ALTER TABLE feeds ADD COLUMN icon_url TEXT NOT NULL DEFAULT '';";

/// Tag names are compared case-insensitively everywhere. Older files could hold
/// "News" and "news"; fold duplicates onto the oldest row before enforcing it.
const UNIQUE_TAG_NAMES: &str = "INSERT OR IGNORE INTO article_tags (article_id, tag_id)
            SELECT at.article_id, (
                SELECT MIN(t2.id) FROM tags t2 WHERE t2.name = t.name COLLATE NOCASE
            )
            FROM article_tags at
            JOIN tags t ON t.id = at.tag_id
            WHERE t.id != (
                SELECT MIN(t2.id) FROM tags t2 WHERE t2.name = t.name COLLATE NOCASE
            );
        DELETE FROM tags
            WHERE id != (
                SELECT MIN(t2.id) FROM tags t2 WHERE t2.name = tags.name COLLATE NOCASE
            );
        CREATE UNIQUE INDEX IF NOT EXISTS idx_tags_name_nocase ON tags(name COLLATE NOCASE);";

/// Consolidated baseline schema. Earlier incremental migrations were collapsed
/// into this single migration; fresh installs only. Existing databases must be
/// recreated (the app does not upgrade pre-baseline DBs).
pub(super) const BASELINE_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS folders (
            id   INTEGER PRIMARY KEY,
            name TEXT NOT NULL UNIQUE
        );
        CREATE TABLE IF NOT EXISTS feeds (
            id             INTEGER PRIMARY KEY,
            name           TEXT NOT NULL,
            url            TEXT NOT NULL,
            folder_id      INTEGER NOT NULL,
            has_error      BOOLEAN NOT NULL DEFAULT 0,
            feed_type      TEXT NOT NULL DEFAULT 'rss',
            bluesky_cursor TEXT,
            error_count    INTEGER NOT NULL DEFAULT 0,
            FOREIGN KEY (folder_id) REFERENCES folders (id)
        );
        CREATE TABLE IF NOT EXISTS articles (
            id         INTEGER PRIMARY KEY,
            feed_id    INTEGER NOT NULL,
            title      TEXT NOT NULL,
            author     TEXT,
            summary    TEXT,
            url        TEXT NOT NULL,
            timestamp  INTEGER,
            is_read    BOOLEAN NOT NULL DEFAULT 0,
            is_saved   BOOLEAN NOT NULL DEFAULT 0,
            image_url  TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL DEFAULT 0,
            FOREIGN KEY (feed_id) REFERENCES feeds (id),
            UNIQUE(feed_id, url)
        );
        CREATE TABLE IF NOT EXISTS tags (
            id    INTEGER PRIMARY KEY,
            name  TEXT NOT NULL UNIQUE,
            color TEXT NOT NULL DEFAULT '#4899ec'
        );
        CREATE TABLE IF NOT EXISTS article_tags (
            article_id INTEGER NOT NULL,
            tag_id     INTEGER NOT NULL,
            PRIMARY KEY (article_id, tag_id),
            FOREIGN KEY (article_id) REFERENCES articles(id) ON DELETE CASCADE,
            FOREIGN KEY (tag_id) REFERENCES tags(id) ON DELETE CASCADE
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS articles_fts USING fts5(
            title, author, summary,
            content='articles', content_rowid='id'
        );
        CREATE TRIGGER IF NOT EXISTS articles_ai AFTER INSERT ON articles BEGIN
            INSERT INTO articles_fts(rowid, title, author, summary)
                VALUES (new.id, new.title, COALESCE(new.author,''), COALESCE(new.summary,''));
        END;
        CREATE TRIGGER IF NOT EXISTS articles_ad AFTER DELETE ON articles BEGIN
            INSERT INTO articles_fts(articles_fts, rowid, title, author, summary)
                VALUES ('delete', old.id, old.title, COALESCE(old.author,''), COALESCE(old.summary,''));
        END;
        CREATE TRIGGER IF NOT EXISTS articles_au AFTER UPDATE ON articles
        WHEN old.title IS NOT new.title OR old.author IS NOT new.author OR old.summary IS NOT new.summary
        BEGIN
            INSERT INTO articles_fts(articles_fts, rowid, title, author, summary)
                VALUES ('delete', old.id, old.title, COALESCE(old.author,''), COALESCE(old.summary,''));
            INSERT INTO articles_fts(rowid, title, author, summary)
                VALUES (new.id, new.title, COALESCE(new.author,''), COALESCE(new.summary,''));
        END;
        CREATE INDEX IF NOT EXISTS idx_articles_feed_timestamp ON articles(feed_id, timestamp);
        CREATE INDEX IF NOT EXISTS idx_articles_timestamp ON articles(timestamp);
        CREATE INDEX IF NOT EXISTS idx_articles_feed_unread ON articles(feed_id, is_read);
        CREATE INDEX IF NOT EXISTS idx_articles_saved ON articles(timestamp, id) WHERE is_saved = 1;
        INSERT OR IGNORE INTO folders (id, name) VALUES (0, '');
        INSERT OR IGNORE INTO feeds (id, name, url, folder_id, has_error, feed_type)
            VALUES (0, 'Saved', 'feedmee:saved', 0, 0, 'rss');";

/// Articles are deduplicated by the feed's stable id: links from member or
/// signed feeds can carry a rotating credential, which made every regeneration
/// a "new" URL. Rows from before this column are identified by their URL, so
/// first collapse the copies already stored. A feed republishes one title with
/// one publication time, hence the group key; undated rows (timestamp 0) are
/// left alone because repeated titles there are common. Read/saved state and
/// tags move to the kept row, the newest copy with the freshest link. The
/// hidden Saved feed (feed_id 0) is skipped: it collects copies from deleted
/// feeds, so equal titles there can be genuinely different articles.
const ARTICLE_GUID: &str = "INSERT OR IGNORE INTO article_tags (article_id, tag_id)
            SELECT (
                SELECT MAX(k.id) FROM articles k
                WHERE k.feed_id = a.feed_id AND k.title = a.title
                  AND k.timestamp = a.timestamp
            ), at.tag_id
            FROM articles a
            JOIN article_tags at ON at.article_id = a.id
            WHERE a.timestamp > 0 AND a.feed_id != 0;
        UPDATE articles SET is_read = 1
            WHERE timestamp > 0 AND feed_id != 0
              AND EXISTS (
                  SELECT 1 FROM articles s
                  WHERE s.feed_id = articles.feed_id AND s.title = articles.title
                    AND s.timestamp = articles.timestamp AND s.is_read = 1
              );
        UPDATE articles SET is_saved = 1
            WHERE timestamp > 0 AND feed_id != 0
              AND EXISTS (
                  SELECT 1 FROM articles s
                  WHERE s.feed_id = articles.feed_id AND s.title = articles.title
                    AND s.timestamp = articles.timestamp AND s.is_saved = 1
              );
        DELETE FROM articles
            WHERE timestamp > 0 AND feed_id != 0
              AND id NOT IN (
                  SELECT MAX(id) FROM articles
                  WHERE timestamp > 0 AND feed_id != 0
                  GROUP BY feed_id, title, timestamp
              );
        ALTER TABLE articles ADD COLUMN guid TEXT NOT NULL DEFAULT '';
        UPDATE articles SET guid = url;
        CREATE UNIQUE INDEX IF NOT EXISTS idx_articles_feed_guid ON articles(feed_id, guid);";

pub fn init_db(conn: &mut Connection) -> Result<(), Box<dyn std::error::Error>> {
    info!("Initializing database");

    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA cache_size = -64000;
         PRAGMA mmap_size = 268435456;
         PRAGMA journal_size_limit = 67108864;",
    )?;

    migrate(conn)?;

    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    info!("Database schema at version {}", version);

    Ok(())
}

/// A library written by a pre-baseline or newer release. The baseline only
/// creates missing tables, so replaying it would stamp an older schema as
/// current and leave writes failing on columns it never got. `setup_database`
/// moves such a file aside instead.
#[derive(Debug)]
pub struct UnsupportedSchema(pub i64);

impl std::fmt::Display for UnsupportedSchema {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "database schema version {} cannot be upgraded by this build", self.0)
    }
}

impl std::error::Error for UnsupportedSchema {}

/// Applies pending `MIGRATIONS` entries in one transaction and records progress
/// in `PRAGMA user_version`.
fn migrate(conn: &mut Connection) -> Result<(), Box<dyn std::error::Error>> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let applied = usize::try_from(version).unwrap_or(0);
    if applied > MIGRATIONS.len() {
        return Err(Box::new(UnsupportedSchema(version)));
    }
    // Pre-baseline libraries used their own counter, which overlaps the numbers
    // this build uses, so the number cannot identify them. Their missing
    // baseline columns can, at any version and however many migrations follow.
    if applied > 0 && !has_baseline_schema(conn)? {
        return Err(Box::new(UnsupportedSchema(version)));
    }
    if applied == MIGRATIONS.len() {
        return Ok(());
    }

    let tx = conn.transaction()?;
    for sql in &MIGRATIONS[applied..] {
        tx.execute_batch(sql)?;
    }
    tx.pragma_update(None, "user_version", MIGRATIONS.len() as i64)?;
    tx.commit()?;
    Ok(())
}

/// Whether the baseline ran: `articles.created_at` only exists from then on.
fn has_baseline_schema(conn: &Connection) -> Result<bool> {
    let matches: i64 = conn.query_row(
        "SELECT COUNT(*) FROM pragma_table_info('articles') WHERE name = 'created_at'",
        [],
        |r| r.get(0),
    )?;
    Ok(matches > 0)
}

pub fn run_vacuum(conn: &Connection) -> Result<()> {
    info!("Running database VACUUM...");
    conn.execute("VACUUM", [])?;
    // FTS5 keeps deleted rows until its segments merge. Rebuild here, where a
    // long lock is expected, not during the daily purge.
    conn.execute("INSERT INTO articles_fts(articles_fts) VALUES('optimize')", [])?;
    info!("Database VACUUM completed");
    Ok(())
}

/// Unix timestamp (seconds) before which timestamped articles are considered
/// expired. `None` means retention is disabled and nothing should be filtered.
pub fn retention_cutoff(retention_days: u64) -> Option<i64> {
    if retention_days == 0 {
        return None;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default();
    Some(now - retention_days as i64 * 86400)
}

pub fn purge_old_articles(conn: &Connection, retention_days: u64) -> Result<usize> {
    let Some(cutoff) = retention_cutoff(retention_days) else {
        info!("Article retention disabled; skipping purge");
        return Ok(0);
    };
    // Undated rows are left alone: a refresh would re-insert them as unread,
    // because the insert path can only skip items that carry a timestamp.
    let count = conn.execute(
        &format!(
            "DELETE FROM articles
             WHERE timestamp > 0 AND timestamp < ?1 AND NOT ({})",
            kept_articles("articles")
        ),
        params![cutoff],
    )?;
    if count > 0 {
        info!("Purged {} old articles (retention: {} days)", count, retention_days);
    }
    Ok(count)
}
