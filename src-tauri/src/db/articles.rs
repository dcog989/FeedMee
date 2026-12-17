use super::{SAVED_FEED_ID, kept_articles};
use crate::models::{Article, NO_TITLE};
use rusqlite::{Connection, Result, params};
use std::collections::HashMap;

/// Shared projection for article queries. `map_articles` reads columns by
/// positional index, so every query must select exactly this list in order.
const ARTICLE_COLUMNS: &str = "a.id, a.feed_id, a.title, a.author, a.summary, a.url, a.image_url, \
     a.timestamp, a.is_read, a.is_saved, \
     EXISTS (SELECT 1 FROM article_tags WHERE article_id = a.id) AS has_tags, a.guid";

/// Effective time for views that ask "what is new". Feeds without dates store
/// `timestamp = 0`, which would otherwise hide them from Latest and Today; the
/// row's insert time is a usable stand-in.
const ARTICLE_TIME: &str = "CASE WHEN a.timestamp > 0 THEN a.timestamp ELSE a.created_at END";

fn order_clause(desc: bool) -> &'static str {
    if desc { "DESC" } else { "ASC" }
}

pub fn get_articles_for_feed(
    conn: &Connection,
    feed_id: i64,
    limit: usize,
    offset: usize,
    sort_desc: bool,
) -> Result<Vec<Article>> {
    let order = order_clause(sort_desc);
    let sql = format!(
        "SELECT {ARTICLE_COLUMNS}
         FROM articles a WHERE a.feed_id = ?1
         ORDER BY a.timestamp {order}, a.id {order} LIMIT ?2 OFFSET ?3"
    );
    let mut stmt = conn.prepare(&sql)?;
    map_articles(&mut stmt, params![feed_id, limit as i64, offset as i64])
}

pub fn get_articles_for_folder(
    conn: &Connection,
    folder_id: i64,
    limit: usize,
    offset: usize,
    sort_desc: bool,
) -> Result<Vec<Article>> {
    let order = order_clause(sort_desc);
    let sql = format!(
        "SELECT {ARTICLE_COLUMNS}
         FROM articles a
         JOIN feeds f ON a.feed_id = f.id
         WHERE f.folder_id = ?1 AND f.id != {SAVED_FEED_ID}
         ORDER BY a.timestamp {order}, a.id {order} LIMIT ?2 OFFSET ?3"
    );
    let mut stmt = conn.prepare(&sql)?;
    map_articles(&mut stmt, params![folder_id, limit as i64, offset as i64])
}

pub fn get_latest_articles(
    conn: &Connection,
    cutoff_timestamp: i64,
    limit: usize,
    offset: usize,
    sort_desc: bool,
) -> Result<Vec<Article>> {
    let order = order_clause(sort_desc);
    let sql = format!(
        "SELECT {ARTICLE_COLUMNS}
         FROM articles a WHERE {ARTICLE_TIME} > ?1 AND a.feed_id != {SAVED_FEED_ID}
         ORDER BY {ARTICLE_TIME} {order}, a.id {order} LIMIT ?2 OFFSET ?3"
    );
    let mut stmt = conn.prepare(&sql)?;
    map_articles(&mut stmt, params![cutoff_timestamp, limit as i64, offset as i64])
}

pub fn get_saved_articles(conn: &Connection, limit: usize, offset: usize, sort_desc: bool) -> Result<Vec<Article>> {
    let order = order_clause(sort_desc);
    let sql = format!(
        "SELECT {ARTICLE_COLUMNS}
         FROM articles a WHERE a.is_saved = 1
         ORDER BY a.timestamp {order}, a.id {order} LIMIT ?1 OFFSET ?2"
    );
    let mut stmt = conn.prepare(&sql)?;
    map_articles(&mut stmt, params![limit as i64, offset as i64])
}

fn map_articles(stmt: &mut rusqlite::Statement, params: impl rusqlite::Params) -> Result<Vec<Article>> {
    stmt.query_map(params, |row| {
        Ok(Article {
            id: row.get(0)?,
            feed_id: row.get(1)?,
            title: row.get(2)?,
            author: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
            summary: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
            url: row.get(5)?,
            image_url: row.get(6)?,
            image_low_res: false,
            timestamp: row.get::<_, Option<i64>>(7)?.unwrap_or(0),
            is_read: row.get(8)?,
            is_saved: row.get(9)?,
            has_tags: row.get::<_, i64>(10)? != 0,
            guid: row.get(11)?,
        })
    })?
    .collect::<Result<Vec<Article>>>()
}

pub fn batch_insert_articles(conn: &mut Connection, articles: &[Article], cutoff: Option<i64>) -> Result<usize> {
    let tx = conn.transaction()?;
    let mut inserter = ArticleInserter::new(&tx, cutoff)?;
    let mut count = 0;
    for article in articles {
        count += inserter.insert(article)?;
    }
    drop(inserter);
    tx.commit()?;
    Ok(count)
}

/// Prepared statements for bulk article upserts. Reuses one statement per
/// operation instead of re-preparing on every row; drop before committing.
struct ArticleInserter<'a> {
    insert: rusqlite::Statement<'a>,
    update_url: rusqlite::Statement<'a>,
    update_image: rusqlite::Statement<'a>,
    update_summary: rusqlite::Statement<'a>,
    update_title: rusqlite::Statement<'a>,
    update_timestamp: rusqlite::Statement<'a>,
    cutoff: Option<i64>,
}

impl<'a> ArticleInserter<'a> {
    fn new(conn: &'a Connection, cutoff: Option<i64>) -> Result<Self> {
        Ok(Self {
            cutoff,
            insert: conn.prepare(
                "INSERT INTO articles (feed_id, guid, title, author, summary, url, image_url, timestamp, created_at, is_read, is_saved)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, CAST(strftime('%s','now') AS INTEGER), 0, 0)
                 ON CONFLICT DO NOTHING",
            )?,
            update_url: conn.prepare(
                // A feed can attribute a stored link to another guid; the
                // conflict target's row wins instead of aborting the batch.
                "UPDATE OR IGNORE articles SET url = ?1
                 WHERE feed_id = ?2 AND guid = ?3 AND url IS NOT ?1",
            )?,
            update_image: conn.prepare(
                "UPDATE articles SET image_url = ?1
                 WHERE feed_id = ?2 AND guid = ?3 AND (image_url = '' OR ?4)
                   AND image_url IS NOT ?1",
            )?,
            update_summary: conn.prepare(
                "UPDATE articles SET summary = ?1
                 WHERE feed_id = ?2 AND guid = ?3
                   AND summary IS NOT ?1
                   AND (summary IS NULL OR summary = '' OR length(?1) >= length(summary))",
            )?,
            // A feed correcting its own title replaces the stored one, unless it
            // is the placeholder for a missing title.
            update_title: conn.prepare(
                "UPDATE articles SET title = ?1
                 WHERE feed_id = ?2 AND guid = ?3
                   AND title IS NOT ?1
                   AND ?1 <> '' AND ?1 <> ?4",
            )?,
            // A corrected date replaces the stored one, but a feed that drops
            // the date must not erase it.
            update_timestamp: conn.prepare(
                "UPDATE articles SET timestamp = ?1
                 WHERE feed_id = ?2 AND guid = ?3
                   AND timestamp IS NOT ?1
                   AND ?1 > 0",
            )?,
        })
    }

    fn insert(&mut self, article: &Article) -> Result<usize> {
        // Never resurrect articles that are past the retention window; refresh
        // would otherwise re-add rows the startup purge just removed.
        if let Some(cutoff) = self.cutoff
            && article.timestamp != 0
            && article.timestamp < cutoff
        {
            return Ok(0);
        }
        let inserted = self.insert.execute(params![
            article.feed_id,
            article.guid,
            article.title,
            article.author,
            article.summary,
            article.url,
            article.image_url,
            article.timestamp,
        ])?;
        if inserted == 0 {
            // The link can change between refreshes while the identity stays;
            // keep the newest one so signed links do not go stale.
            self.update_url
                .execute(params![article.url, article.feed_id, article.guid])?;
            self.update_title
                .execute(params![article.title, article.feed_id, article.guid, NO_TITLE])?;
            self.update_timestamp
                .execute(params![article.timestamp, article.feed_id, article.guid])?;
            if !article.image_url.is_empty() {
                self.update_image.execute(params![
                    article.image_url,
                    article.feed_id,
                    article.guid,
                    !article.image_low_res,
                ])?;
            }
            if !article.summary.is_empty() {
                // Only fill in or lengthen the summary; a shorter duplicate
                // must not replace the stored copy.
                self.update_summary
                    .execute(params![article.summary, article.feed_id, article.guid])?;
            }
        }
        Ok(inserted)
    }
}

/// Gives rows stored before the `guid` column existed the identity the feed
/// now supplies. Those rows kept `guid = url`, which a rotating link no longer
/// matches, so a refresh would otherwise add one more copy of every article
/// left over from the old deduplication. Call before looking rows up by guid.
pub fn adopt_legacy_guids(conn: &Connection, articles: &[Article]) -> Result<()> {
    let mut stmt = conn.prepare(
        "UPDATE articles SET guid = ?1, url = ?2
         WHERE feed_id = ?3 AND title = ?4 AND timestamp = ?5
           AND timestamp > 0 AND guid = url AND guid <> ?1
           AND NOT EXISTS (SELECT 1 FROM articles x WHERE x.feed_id = ?3 AND x.guid = ?1)",
    )?;
    for article in articles.iter().filter(|a| a.guid != a.url && a.timestamp != 0) {
        stmt.execute(params![
            article.guid,
            article.url,
            article.feed_id,
            article.title,
            article.timestamp,
        ])?;
    }
    Ok(())
}

/// Articles of one feed that still have no image, newest first. Website feeds
/// store only links, so these are the rows whose page still has to be read for
/// an `og:image`. Only `url` is populated: the caller probes the page and stores
/// the result by URL, and a website feed can hold thousands of archived rows, so
/// reading the other columns would be wasted work.
pub fn get_articles_missing_images(conn: &Connection, feed_id: i64) -> Result<Vec<Article>> {
    let mut stmt = conn.prepare(
        "SELECT url FROM articles
         WHERE feed_id = ?1 AND image_url = ''
         ORDER BY timestamp DESC, id DESC",
    )?;
    stmt.query_map(params![feed_id], |row| {
        Ok(Article {
            id: 0,
            feed_id,
            title: String::new(),
            author: String::new(),
            summary: String::new(),
            url: row.get(0)?,
            image_url: String::new(),
            image_low_res: false,
            timestamp: 0,
            is_read: false,
            is_saved: false,
            has_tags: false,
            guid: String::new(),
        })
    })?
    .collect::<Result<Vec<Article>>>()
}

/// Stores an image found by a page lookup, unless another writer filled it
/// first.
pub fn set_article_image(conn: &Connection, feed_id: i64, url: &str, image_url: &str) -> Result<usize> {
    conn.execute(
        "UPDATE articles SET image_url = ?1 WHERE feed_id = ?2 AND url = ?3 AND image_url = ''",
        params![image_url, feed_id, url],
    )
}

/// Stored image URLs for the fetched batch, keyed by article guid. Only the
/// batch is looked up, so a refresh never loads every URL the feed has stored.
pub fn get_stored_image_urls(conn: &Connection, feed_id: i64, guids: &[String]) -> Result<HashMap<String, String>> {
    // Chunked because SQLite caps the number of bound parameters.
    const CHUNK: usize = 500;

    let mut stored = HashMap::new();
    for chunk in guids.chunks(CHUNK) {
        let placeholders = std::iter::repeat_n("?", chunk.len()).collect::<Vec<_>>().join(",");
        let sql = format!("SELECT guid, image_url FROM articles WHERE feed_id = ?1 AND guid IN ({placeholders})");
        let mut stmt = conn.prepare(&sql)?;

        let mut values: Vec<&dyn rusqlite::ToSql> = Vec::with_capacity(chunk.len() + 1);
        values.push(&feed_id);
        values.extend(chunk.iter().map(|guid| guid as &dyn rusqlite::ToSql));

        let rows = stmt.query_map(values.as_slice(), |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        stored.extend(rows.collect::<Result<Vec<(String, String)>>>()?);
    }
    Ok(stored)
}

pub fn set_article_read(conn: &Connection, article_id: i64, is_read: bool) -> Result<()> {
    conn.execute(
        "UPDATE articles SET is_read = ?1 WHERE id = ?2",
        params![is_read, article_id],
    )?;
    Ok(())
}

fn mark_read_where(conn: &Connection, filter: &str, param: Option<i64>) -> Result<()> {
    let sql = format!(
        "UPDATE articles SET is_read = 1
         WHERE is_read = 0
           AND NOT ({})
           {filter}",
        kept_articles("articles")
    );
    match param {
        Some(id) => conn.execute(&sql, params![id])?,
        None => conn.execute(&sql, [])?,
    };
    Ok(())
}

pub fn mark_feed_read(conn: &Connection, feed_id: i64) -> Result<()> {
    mark_read_where(conn, "AND feed_id = ?1", Some(feed_id))
}

pub fn mark_folder_read(conn: &Connection, folder_id: i64) -> Result<()> {
    // The sentinel feed sits in folder 0 but must never be touched by a
    // folder-wide action.
    let filter = format!(
        "AND feed_id != {SAVED_FEED_ID}
         AND feed_id IN (SELECT id FROM feeds WHERE folder_id = ?1)"
    );
    mark_read_where(conn, &filter, Some(folder_id))
}

pub fn mark_global_read(conn: &Connection) -> Result<()> {
    mark_read_where(conn, "", None)
}

fn mark_unread_where(conn: &Connection, filter: &str, param: Option<i64>) -> Result<()> {
    let sql = format!(
        "UPDATE articles SET is_read = 0
         WHERE is_read = 1
           {filter}"
    );
    match param {
        Some(id) => conn.execute(&sql, params![id])?,
        None => conn.execute(&sql, [])?,
    };
    Ok(())
}

pub fn mark_feed_unread(conn: &Connection, feed_id: i64) -> Result<()> {
    mark_unread_where(conn, "AND feed_id = ?1", Some(feed_id))
}

pub fn mark_folder_unread(conn: &Connection, folder_id: i64) -> Result<()> {
    let filter = format!(
        "AND feed_id != {SAVED_FEED_ID}
         AND feed_id IN (SELECT id FROM feeds WHERE folder_id = ?1)"
    );
    mark_unread_where(conn, &filter, Some(folder_id))
}

pub fn mark_global_unread(conn: &Connection) -> Result<()> {
    mark_unread_where(conn, "", None)
}

pub fn update_article_saved(conn: &Connection, article_id: i64, is_saved: bool) -> Result<()> {
    conn.execute(
        "UPDATE articles SET is_saved = ?1 WHERE id = ?2",
        params![is_saved as i64, article_id],
    )?;
    if !is_saved {
        // Saved articles from deleted feeds live in the sentinel feed. Unsaving
        // one would leave a row no view can reach, so drop it instead — unless a
        // tag still makes it reachable through search. Runs after the update so
        // the stale is_saved flag does not keep the row alive.
        conn.execute(
            &format!(
                "DELETE FROM articles
                 WHERE id = ?1 AND feed_id = ?2
                   AND NOT ({})",
                kept_articles("articles")
            ),
            params![article_id, SAVED_FEED_ID],
        )?;
    }
    Ok(())
}

pub fn search_articles(
    conn: &Connection,
    query: &str,
    limit: usize,
    offset: usize,
    sort_desc: bool,
) -> Result<Vec<Article>> {
    let order = order_clause(sort_desc);
    // Escape each term for FTS5: wrap it in quotes to treat it as a literal
    // phrase, and double any embedded double quotes to prevent operator
    // injection. Terms combine with AND, so word order does not matter.
    let escaped = query
        .split_whitespace()
        .map(|term| format!("\"{}\"", term.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" AND ");
    if escaped.is_empty() {
        return Ok(Vec::new());
    }
    let sql = format!(
        "SELECT {ARTICLE_COLUMNS}
         FROM articles_fts
         JOIN articles a ON articles_fts.rowid = a.id
         WHERE articles_fts MATCH ?1
         ORDER BY a.timestamp {order}, a.id {order} LIMIT ?2 OFFSET ?3"
    );
    let mut stmt = conn.prepare(&sql)?;
    map_articles(&mut stmt, params![escaped, limit as i64, offset as i64])
}
