use super::*;
use crate::models::{Article, NO_TITLE};
use rusqlite::Connection;

fn test_conn() -> Connection {
    let mut conn = Connection::open_in_memory().unwrap();
    init_db(&mut conn).unwrap();
    conn
}

fn sample_article(feed_id: i64) -> Article {
    Article {
        id: 0,
        feed_id,
        title: "Title".to_string(),
        author: "Author".to_string(),
        summary: "Summary".to_string(),
        url: "https://example.com/article".to_string(),
        guid: "https://example.com/article".to_string(),
        image_url: "https://example.com/image.jpg".to_string(),
        image_low_res: false,
        timestamp: 1000,
        is_read: false,
        is_saved: false,
        has_tags: false,
    }
}

fn article_ids(conn: &Connection, feed_id: i64) -> Vec<(String, i64)> {
    get_articles_for_feed(conn, feed_id, 50, 0, true)
        .unwrap()
        .into_iter()
        .map(|a| (a.url, a.id))
        .collect()
}

fn is_read(conn: &Connection, id: i64) -> bool {
    let sql = "SELECT is_read FROM articles WHERE id = ?1";
    conn.query_row(sql, rusqlite::params![id], |r| r.get(0)).unwrap()
}

#[test]
fn init_db_is_idempotent() {
    let mut conn = Connection::open_in_memory().unwrap();
    init_db(&mut conn).unwrap();
    init_db(&mut conn).unwrap();
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(version, super::schema::MIGRATIONS.len() as i64);
}

#[test]
fn init_db_refuses_a_pre_baseline_schema() {
    let mut conn = Connection::open_in_memory().unwrap();
    // Pre-baseline libraries used their own counter, which overlaps the numbers
    // this build uses, and lack columns the baseline adds. The version is set to
    // the current one to prove the missing column, not the number, identifies
    // them, and to keep that true as migrations are appended.
    conn.execute_batch(
        "CREATE TABLE articles (id INTEGER PRIMARY KEY, feed_id INTEGER NOT NULL, title TEXT NOT NULL, url TEXT NOT NULL);",
    )
    .unwrap();
    conn.pragma_update(None, "user_version", super::schema::MIGRATIONS.len() as i64)
        .unwrap();

    let err = init_db(&mut conn).unwrap_err();
    assert!(err.downcast_ref::<UnsupportedSchema>().is_some());
}

#[test]
fn article_projections_map_all_columns() {
    let mut conn = test_conn();
    let folder = create_folder(&conn, "News").unwrap();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", Some(folder), "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();

    let id = get_articles_for_feed(&conn, feed, 1, 0, true).unwrap()[0].id;
    update_article_saved(&conn, id, true).unwrap();

    let result_sets = [
        get_articles_for_feed(&conn, feed, 10, 0, true).unwrap(),
        get_articles_for_folder(&conn, folder, 10, 0, true).unwrap(),
        get_latest_articles(&conn, 0, 10, 0, true).unwrap(),
        get_saved_articles(&conn, 10, 0, true).unwrap(),
        search_articles(&conn, "Title", 10, 0, false).unwrap(),
    ];

    for articles in result_sets {
        assert_eq!(articles.len(), 1);
        let a = &articles[0];
        assert_eq!(a.title, "Title");
        assert_eq!(a.author, "Author");
        assert_eq!(a.summary, "Summary");
        assert_eq!(a.url, "https://example.com/article");
        assert_eq!(a.image_url, "https://example.com/image.jpg");
        assert_eq!(a.timestamp, 1000);
        assert!(a.is_saved);
        assert!(!a.has_tags);
    }
}

#[test]
fn feed_projection_maps_fields_and_groups_by_folder() {
    let conn = test_conn();
    let folder = create_folder(&conn, "News").unwrap();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", Some(folder), "rss").unwrap();

    let single = get_feed(&conn, feed).unwrap();
    assert_eq!(single.name, "Feed");
    assert_eq!(single.url, "https://example.com/rss");
    assert_eq!(single.folder_id, Some(folder));
    assert_eq!(single.display_url, "https://example.com/rss");
    assert_eq!(single.unread_count, 0);

    let folders = get_folders_with_feeds(&conn).unwrap();
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0].id, folder);
    assert_eq!(folders[0].feeds.len(), 1);
    assert_eq!(folders[0].feeds[0].name, "Feed");
}

#[test]
fn purge_leaves_undated_articles_alone() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    let mut undated = sample_article(feed);
    undated.timestamp = 0;
    undated.url = "https://example.com/undated".to_string();
    undated.guid = "https://example.com/undated".to_string();
    batch_insert_articles(&mut conn, &[undated], None).unwrap();

    conn.execute("UPDATE articles SET created_at = 1", []).unwrap();
    assert_eq!(purge_old_articles(&conn, 90).unwrap(), 0);
    assert_eq!(get_articles_for_feed(&conn, feed, 10, 0, true).unwrap().len(), 1);
}

#[test]
fn duplicate_articles_upgrade_image_and_summary_without_duplicating() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    let mut first = sample_article(feed);
    first.image_url = "https://example.com/low.jpg".to_string();
    first.image_low_res = true;
    first.summary = "Old".to_string();
    assert_eq!(batch_insert_articles(&mut conn, &[first], None).unwrap(), 1);

    let mut second = sample_article(feed);
    second.image_url = "https://example.com/high.jpg".to_string();
    second.summary = "New".to_string();
    assert_eq!(batch_insert_articles(&mut conn, &[second], None).unwrap(), 0);

    let mut third = sample_article(feed);
    third.image_url = "https://example.com/other-low.jpg".to_string();
    third.image_low_res = true;
    third.summary = String::new();
    batch_insert_articles(&mut conn, &[third], None).unwrap();

    let articles = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap();
    assert_eq!(articles.len(), 1);
    assert_eq!(articles[0].image_url, "https://example.com/high.jpg");
    assert_eq!(articles[0].summary, "New");
}

#[test]
fn duplicate_articles_take_a_corrected_title_and_timestamp() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    let mut first = sample_article(feed);
    first.title = "Old title".to_string();
    first.timestamp = 1000;
    assert_eq!(batch_insert_articles(&mut conn, &[first], None).unwrap(), 1);

    let mut corrected = sample_article(feed);
    corrected.title = "Corrected title".to_string();
    corrected.timestamp = 2000;
    assert_eq!(batch_insert_articles(&mut conn, &[corrected], None).unwrap(), 0);

    let articles = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap();
    assert_eq!(articles.len(), 1);
    assert_eq!(articles[0].title, "Corrected title");
    assert_eq!(articles[0].timestamp, 2000);
}

#[test]
fn duplicate_articles_keep_the_stored_title_and_date_when_the_feed_omits_them() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();

    // A feed that loses the title or the date between refreshes must not turn
    // the stored article into an undated "No Title" one.
    let mut stripped = sample_article(feed);
    stripped.title = NO_TITLE.to_string();
    stripped.timestamp = 0;
    assert_eq!(batch_insert_articles(&mut conn, &[stripped], None).unwrap(), 0);

    let mut empty = sample_article(feed);
    empty.title = String::new();
    assert_eq!(batch_insert_articles(&mut conn, &[empty], None).unwrap(), 0);

    let articles = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap();
    assert_eq!(articles[0].title, "Title");
    assert_eq!(articles[0].timestamp, 1000);
}

#[test]
fn rotating_links_deduplicate_by_guid_and_keep_the_newest_url() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    let mut first = sample_article(feed);
    first.guid = "https://example.com/?p=1".to_string();
    first.url = "https://example.com/post?access_token=first".to_string();
    assert_eq!(batch_insert_articles(&mut conn, &[first], None).unwrap(), 1);

    let mut second = sample_article(feed);
    second.guid = "https://example.com/?p=1".to_string();
    second.url = "https://example.com/post?access_token=second".to_string();
    assert_eq!(batch_insert_articles(&mut conn, &[second], None).unwrap(), 0);

    let articles = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap();
    assert_eq!(articles.len(), 1);
    assert_eq!(articles[0].url, "https://example.com/post?access_token=second");
}

#[test]
fn legacy_rows_adopt_the_feed_guid_instead_of_duplicating() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    let mut legacy = sample_article(feed);
    legacy.url = "https://example.com/post?access_token=old".to_string();
    legacy.guid = legacy.url.clone();
    batch_insert_articles(&mut conn, &[legacy], None).unwrap();

    let mut fresh = sample_article(feed);
    fresh.guid = "https://example.com/?p=1".to_string();
    fresh.url = "https://example.com/post?access_token=new".to_string();
    adopt_legacy_guids(&conn, &[fresh.clone()]).unwrap();
    assert_eq!(batch_insert_articles(&mut conn, &[fresh], None).unwrap(), 0);

    let articles = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap();
    assert_eq!(articles.len(), 1);
    assert_eq!(articles[0].url, "https://example.com/post?access_token=new");
}

#[test]
fn adopting_a_guid_the_feed_already_stores_is_skipped() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    // The same article is stored once under the guid and once under its link,
    // so adopting the guid would collide with the row that already holds it.
    conn.execute(
        "INSERT INTO articles (feed_id, guid, title, url, timestamp)
         VALUES (?1, 'guid-real', 'Title', 'https://example.com/new', 1000)",
        rusqlite::params![feed],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO articles (feed_id, guid, title, url, timestamp)
         VALUES (?1, 'https://example.com/old', 'Title', 'https://example.com/old', 1000)",
        rusqlite::params![feed],
    )
    .unwrap();

    let mut incoming = sample_article(feed);
    incoming.guid = "guid-real".to_string();
    incoming.url = "https://example.com/new".to_string();

    adopt_legacy_guids(&conn, &[incoming.clone()]).unwrap();
    assert_eq!(batch_insert_articles(&mut conn, &[incoming], None).unwrap(), 0);
}

#[test]
fn a_link_reused_by_another_article_does_not_abort_the_batch() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    // One row holds the link the feed now gives to another row's guid; the
    // update must yield to the conflict instead of failing the whole refresh.
    conn.execute(
        "INSERT INTO articles (feed_id, guid, title, url) VALUES (?1, 'guid-a', 'A', 'https://example.com/shared')",
        rusqlite::params![feed],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO articles (feed_id, guid, title, url) VALUES (?1, 'guid-b', 'B', 'https://example.com/b')",
        rusqlite::params![feed],
    )
    .unwrap();

    let mut incoming = sample_article(feed);
    incoming.guid = "guid-b".to_string();
    incoming.url = "https://example.com/shared".to_string();

    assert_eq!(batch_insert_articles(&mut conn, &[incoming], None).unwrap(), 0);
}

#[test]
fn guid_migration_merges_existing_duplicates_and_keeps_state() {
    let mut conn = Connection::open_in_memory().unwrap();
    for sql in &super::schema::MIGRATIONS[..3] {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", 3i64).unwrap();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    let insert = |url: &str, is_read: bool, is_saved: bool| {
        conn.execute(
            "INSERT INTO articles (feed_id, title, author, summary, url, timestamp, is_read, is_saved)
             VALUES (?1, 'Same title', '', '', ?2, 1000, ?3, ?4)",
            rusqlite::params![feed, url, is_read, is_saved],
        )
        .unwrap();
        conn.last_insert_rowid()
    };
    insert("https://example.com/post?access_token=one", false, false);
    insert("https://example.com/post?access_token=two", true, false);
    let kept = insert("https://example.com/post?access_token=three", false, true);
    conn.execute("INSERT INTO tags (name) VALUES ('kept')", []).unwrap();
    conn.execute(
        "INSERT INTO article_tags (article_id, tag_id) SELECT ?1, id FROM tags",
        rusqlite::params![kept],
    )
    .unwrap();

    init_db(&mut conn).unwrap();

    let articles = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap();
    assert_eq!(articles.len(), 1);
    assert_eq!(articles[0].id, kept);
    assert_eq!(articles[0].url, "https://example.com/post?access_token=three");
    assert!(articles[0].is_read);
    assert!(articles[0].is_saved);
    assert!(articles[0].has_tags);
}

#[test]
fn bulk_mark_read_spares_saved_and_tagged_articles() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    let mut plain = sample_article(feed);
    plain.url = "https://example.com/plain".to_string();
    plain.guid = "https://example.com/plain".to_string();
    let mut saved = sample_article(feed);
    saved.url = "https://example.com/saved".to_string();
    saved.guid = "https://example.com/saved".to_string();
    let mut tagged = sample_article(feed);
    tagged.url = "https://example.com/tagged".to_string();
    tagged.guid = "https://example.com/tagged".to_string();
    batch_insert_articles(&mut conn, &[plain, saved, tagged], None).unwrap();

    let id_for = |url: &str| {
        get_articles_for_feed(&conn, feed, 10, 0, true)
            .unwrap()
            .into_iter()
            .find(|a| a.url == url)
            .unwrap()
            .id
    };
    update_article_saved(&conn, id_for("https://example.com/saved"), true).unwrap();
    add_tag_to_article(&conn, id_for("https://example.com/tagged"), "Tag").unwrap();

    mark_feed_read(&conn, feed).unwrap();

    let read_state = |url: &str| {
        get_articles_for_feed(&conn, feed, 10, 0, true)
            .unwrap()
            .into_iter()
            .find(|a| a.url == url)
            .unwrap()
            .is_read
    };
    assert!(read_state("https://example.com/plain"));
    assert!(!read_state("https://example.com/saved"));
    assert!(!read_state("https://example.com/tagged"));
}

#[test]
fn unsaving_a_sentinel_article_removes_the_orphan() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();

    let id = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap()[0].id;
    update_article_saved(&conn, id, true).unwrap();
    delete_feed(&conn, feed).unwrap();

    update_article_saved(&conn, id, false).unwrap();

    assert!(get_saved_articles(&conn, 10, 0, true).unwrap().is_empty());
    let remaining: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM articles WHERE id = ?1",
            rusqlite::params![id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(remaining, 0);
}

#[test]
fn folder_feeds_report_unread_counts() {
    let mut conn = test_conn();
    let folder = create_folder(&conn, "News").unwrap();
    let busy = create_feed(&conn, "Busy", "https://example.com/busy", Some(folder), "rss").unwrap();
    let quiet = create_feed(&conn, "Quiet", "https://example.com/quiet", Some(folder), "rss").unwrap();
    let root_feed = create_feed(&conn, "Root", "https://example.com/root", None, "rss").unwrap();

    let mut first = sample_article(busy);
    first.url = "https://example.com/one".to_string();
    first.guid = "https://example.com/one".to_string();
    let mut second = sample_article(busy);
    second.url = "https://example.com/two".to_string();
    second.guid = "https://example.com/two".to_string();
    let mut third = sample_article(quiet);
    third.url = "https://example.com/three".to_string();
    third.guid = "https://example.com/three".to_string();
    let mut fourth = sample_article(root_feed);
    fourth.url = "https://example.com/four".to_string();
    fourth.guid = "https://example.com/four".to_string();
    batch_insert_articles(&mut conn, &[first, second, third, fourth], None).unwrap();

    let read_id = get_articles_for_feed(&conn, busy, 10, 0, true).unwrap()[0].id;
    set_article_read(&conn, read_id, true).unwrap();

    let folders = get_folders_with_feeds(&conn).unwrap();
    assert_eq!(folders.len(), 2);

    let news = folders.iter().find(|f| f.id == folder).unwrap();
    assert_eq!(news.feeds.len(), 2);
    assert_eq!(news.feeds.iter().find(|f| f.id == busy).unwrap().unread_count, 1);
    assert_eq!(news.feeds.iter().find(|f| f.id == quiet).unwrap().unread_count, 1);

    let root = folders.iter().find(|f| f.id == 0).unwrap();
    assert_eq!(root.feeds.len(), 1);
    assert_eq!(root.feeds[0].id, root_feed);
    assert_eq!(root.feeds[0].unread_count, 1);

    assert_eq!(get_feed_unread_count(&conn, busy).unwrap(), 1);
}

#[test]
fn folder_names_are_unique_regardless_of_case() {
    let conn = test_conn();
    let news = create_folder(&conn, "News").unwrap();
    let other = create_folder(&conn, "Tech").unwrap();

    assert!(folder_name_exists(&conn, "news", None).unwrap());
    assert!(!folder_name_exists(&conn, "news", Some(news)).unwrap());
    assert!(folder_name_exists(&conn, "news", Some(other)).unwrap());
    assert!(!folder_name_exists(&conn, "Podcasts", None).unwrap());
}

#[test]
fn feed_url_lookup_can_exclude_the_feed_itself() {
    let conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    assert!(feed_exists_by_url(&conn, "https://example.com/rss", None).unwrap());
    // Renaming a feed to the URL it already has must not look like a duplicate.
    assert!(!feed_exists_by_url(&conn, "https://example.com/rss", Some(feed)).unwrap());
}

#[test]
fn adding_an_existing_tag_reuses_its_id_and_colour() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();
    let article_id = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap()[0].id;

    let first = add_tag_to_article(&conn, article_id, "News").unwrap();
    let second = add_tag_to_article(&conn, article_id, "news").unwrap();

    assert_eq!(second.id, first.id);
    assert_eq!(second.name, "News");
    assert_eq!(first.name, "News");
    assert_eq!(get_tags_for_article(&conn, article_id).unwrap().len(), 1);
}

#[test]
fn expired_articles_are_not_reinserted_on_refresh() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    let cutoff = 1_000_000;

    let mut expired = sample_article(feed);
    expired.timestamp = cutoff - 1;
    expired.url = "https://example.com/expired".to_string();
    expired.guid = "https://example.com/expired".to_string();

    let mut current = sample_article(feed);
    current.timestamp = cutoff + 1;
    current.url = "https://example.com/current".to_string();
    current.guid = "https://example.com/current".to_string();

    let mut undated = sample_article(feed);
    undated.timestamp = 0;
    undated.url = "https://example.com/undated".to_string();
    undated.guid = "https://example.com/undated".to_string();

    let inserted = batch_insert_articles(&mut conn, &[expired, current, undated], Some(cutoff)).unwrap();

    assert_eq!(inserted, 2);
    let urls: Vec<String> = get_articles_for_feed(&conn, feed, 10, 0, true)
        .unwrap()
        .into_iter()
        .map(|a| a.url)
        .collect();
    assert!(!urls.contains(&"https://example.com/expired".to_string()));
    assert!(urls.contains(&"https://example.com/current".to_string()));
    assert!(urls.contains(&"https://example.com/undated".to_string()));
}

#[test]
fn retention_cutoff_is_none_when_disabled() {
    assert_eq!(retention_cutoff(0), None);
    assert!(retention_cutoff(30).is_some());
}

#[test]
fn purge_disabled_when_retention_zero() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();
    conn.execute("UPDATE articles SET created_at = 1", []).unwrap();

    assert_eq!(purge_old_articles(&conn, 0).unwrap(), 0);
    assert_eq!(get_articles_for_feed(&conn, feed, 10, 0, true).unwrap().len(), 1);
}

#[test]
fn delete_feed_preserves_saved_articles() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    let mut saved = sample_article(feed);
    saved.url = "https://example.com/saved".to_string();
    saved.guid = "https://example.com/saved".to_string();
    let mut unsaved = sample_article(feed);
    unsaved.url = "https://example.com/unsaved".to_string();
    unsaved.guid = "https://example.com/unsaved".to_string();
    batch_insert_articles(&mut conn, &[saved, unsaved], None).unwrap();

    let saved_id = get_articles_for_feed(&conn, feed, 10, 0, true)
        .unwrap()
        .into_iter()
        .find(|a| a.url == "https://example.com/saved")
        .unwrap()
        .id;
    update_article_saved(&conn, saved_id, true).unwrap();

    delete_feed(&conn, feed).unwrap();

    assert!(get_feed(&conn, feed).is_err());
    assert!(get_articles_for_feed(&conn, feed, 10, 0, true).unwrap().is_empty());
    let remaining = get_saved_articles(&conn, 10, 0, true).unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, saved_id);
}

#[test]
fn sentinel_feed_is_hidden_from_listings() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();

    let folders = get_folders_with_feeds(&conn).unwrap();
    let ids: Vec<i64> = folders.iter().flat_map(|f| f.feeds.iter().map(|fe| fe.id)).collect();
    assert_eq!(ids, vec![feed]);
}

#[test]
fn delete_folder_removes_nested_feeds_and_articles() {
    let mut conn = test_conn();
    let folder = create_folder(&conn, "News").unwrap();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", Some(folder), "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();

    delete_folder(&conn, folder).unwrap();

    assert!(get_folders_with_feeds(&conn).unwrap().is_empty());
    assert!(get_articles_for_feed(&conn, feed, 10, 0, true).unwrap().is_empty());
    assert!(get_feed(&conn, feed).is_err());
}

#[test]
fn delete_folder_preserves_saved_articles() {
    let mut conn = test_conn();
    let folder = create_folder(&conn, "News").unwrap();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", Some(folder), "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();
    let id = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap()[0].id;
    update_article_saved(&conn, id, true).unwrap();

    delete_folder(&conn, folder).unwrap();

    let saved = get_saved_articles(&conn, 10, 0, true).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].id, id);
}

#[test]
fn deleting_a_readded_feed_keeps_tags_on_the_surviving_copy() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();
    let id = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap()[0].id;
    update_article_saved(&conn, id, true).unwrap();
    add_tag_to_article(&conn, id, "Keep").unwrap();
    delete_feed(&conn, feed).unwrap();

    // Add the same feed and article again, save it, and delete it again.
    let readded = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(readded)], None).unwrap();
    let new_id = get_articles_for_feed(&conn, readded, 10, 0, true).unwrap()[0].id;
    update_article_saved(&conn, new_id, true).unwrap();
    delete_feed(&conn, readded).unwrap();

    let saved = get_saved_articles(&conn, 10, 0, true).unwrap();
    assert_eq!(saved.len(), 1);
    let tags = get_tags_for_article(&conn, saved[0].id).unwrap();
    assert_eq!(tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), vec!["Keep"]);
}

#[test]
fn deleting_a_readded_feed_carries_a_new_tag_to_the_surviving_copy() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();
    let id = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap()[0].id;
    update_article_saved(&conn, id, true).unwrap();
    delete_feed(&conn, feed).unwrap();

    // Re-add the feed, tag the new copy, and delete again without saving it.
    let readded = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(readded)], None).unwrap();
    let new_id = get_articles_for_feed(&conn, readded, 10, 0, true).unwrap()[0].id;
    add_tag_to_article(&conn, new_id, "Keep").unwrap();
    delete_feed(&conn, readded).unwrap();

    let saved = get_saved_articles(&conn, 10, 0, true).unwrap();
    assert_eq!(saved.len(), 1);
    let tags = get_tags_for_article(&conn, saved[0].id).unwrap();
    assert_eq!(tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), vec!["Keep"]);
}

#[test]
fn deleting_a_readded_feed_keeps_the_read_state_of_the_new_copy() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();
    let id = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap()[0].id;
    update_article_saved(&conn, id, true).unwrap();
    delete_feed(&conn, feed).unwrap();

    // Read the article again in a re-added feed, then delete that feed.
    let readded = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(readded)], None).unwrap();
    let new_id = get_articles_for_feed(&conn, readded, 10, 0, true).unwrap()[0].id;
    set_article_read(&conn, new_id, true).unwrap();
    delete_feed(&conn, readded).unwrap();

    let saved = get_saved_articles(&conn, 10, 0, true).unwrap();
    assert_eq!(saved.len(), 1);
    assert!(saved[0].is_read);
}

#[test]
fn deleting_a_readded_feed_keeps_a_newly_saved_article() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();
    let id = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap()[0].id;
    add_tag_to_article(&conn, id, "Keep").unwrap();
    delete_feed(&conn, feed).unwrap();

    // The hidden copy is tagged but not saved; save it after re-adding the feed.
    let readded = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(readded)], None).unwrap();
    let new_id = get_articles_for_feed(&conn, readded, 10, 0, true).unwrap()[0].id;
    update_article_saved(&conn, new_id, true).unwrap();
    delete_feed(&conn, readded).unwrap();

    assert_eq!(get_saved_articles(&conn, 10, 0, true).unwrap().len(), 1);
}

#[test]
fn deleting_a_feed_keeps_tagged_articles() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();
    let id = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap()[0].id;
    add_tag_to_article(&conn, id, "Keep").unwrap();

    delete_feed(&conn, feed).unwrap();

    // Same rule as retention: a tag means keep, and search still finds it.
    assert!(get_saved_articles(&conn, 10, 0, true).unwrap().is_empty());
    assert_eq!(get_tags_for_article(&conn, id).unwrap().len(), 1);
    let feed_id: i64 = conn
        .query_row("SELECT feed_id FROM articles WHERE id = ?1", [id], |r| r.get(0))
        .unwrap();
    assert_eq!(feed_id, SAVED_FEED_ID);
}

#[test]
fn latest_hides_articles_kept_from_a_deleted_feed() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();

    let id = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap()[0].id;
    update_article_saved(&conn, id, true).unwrap();
    delete_feed(&conn, feed).unwrap();

    // The row survives in Bookmarks, but it has no feed to attribute it
    // to, so the Latest view must not show it.
    assert!(get_latest_articles(&conn, 0, 10, 0, true).unwrap().is_empty());
    assert_eq!(get_saved_articles(&conn, 10, 0, true).unwrap().len(), 1);
}

#[test]
fn search_matches_all_terms_in_any_order() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();

    // "Summary" is in the summary column and "Title" in the title column;
    // a phrase search would never match either order.
    assert_eq!(search_articles(&conn, "Summary Title", 10, 0, true).unwrap().len(), 1);
    assert!(search_articles(&conn, "   ", 10, 0, true).unwrap().is_empty());
}

#[test]
fn unread_counts_ignore_saved_and_tagged_articles() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    let mut plain = sample_article(feed);
    plain.url = "https://example.com/plain".to_string();
    plain.guid = "https://example.com/plain".to_string();
    let mut saved = sample_article(feed);
    saved.url = "https://example.com/saved".to_string();
    saved.guid = "https://example.com/saved".to_string();
    let mut tagged = sample_article(feed);
    tagged.url = "https://example.com/tagged".to_string();
    tagged.guid = "https://example.com/tagged".to_string();
    batch_insert_articles(&mut conn, &[plain, saved, tagged], None).unwrap();

    let ids = article_ids(&conn, feed);
    let id_for = |url: &str| ids.iter().find(|(u, _)| u.as_str() == url).unwrap().1;
    update_article_saved(&conn, id_for("https://example.com/saved"), true).unwrap();
    add_tag_to_article(&conn, id_for("https://example.com/tagged"), "Tag").unwrap();

    // Only the plain article can clear, so the badge must only count it.
    assert_eq!(get_feed_unread_count(&conn, feed).unwrap(), 1);
    let folders = get_folders_with_feeds(&conn).unwrap();
    let listed = folders.iter().flat_map(|f| &f.feeds).find(|f| f.id == feed).unwrap();
    assert_eq!(listed.unread_count, 1);
}

#[test]
fn folder_and_global_mark_read_spare_saved_and_tagged_articles() {
    let mut conn = test_conn();
    let folder = create_folder(&conn, "News").unwrap();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", Some(folder), "rss").unwrap();
    let outside = create_feed(&conn, "Other", "https://example.com/other", None, "rss").unwrap();

    let mut plain = sample_article(feed);
    plain.url = "https://example.com/plain".to_string();
    plain.guid = "https://example.com/plain".to_string();
    let mut saved = sample_article(feed);
    saved.url = "https://example.com/saved".to_string();
    saved.guid = "https://example.com/saved".to_string();
    let mut tagged = sample_article(feed);
    tagged.url = "https://example.com/tagged".to_string();
    tagged.guid = "https://example.com/tagged".to_string();
    let mut other = sample_article(outside);
    other.url = "https://example.com/other-article".to_string();
    other.guid = "https://example.com/other-article".to_string();
    batch_insert_articles(&mut conn, &[plain, saved, tagged, other], None).unwrap();

    let ids = article_ids(&conn, feed);
    let id_for = |url: &str| ids.iter().find(|(u, _)| u.as_str() == url).unwrap().1;
    update_article_saved(&conn, id_for("https://example.com/saved"), true).unwrap();
    add_tag_to_article(&conn, id_for("https://example.com/tagged"), "Tag").unwrap();

    mark_folder_read(&conn, folder).unwrap();

    assert!(is_read(&conn, id_for("https://example.com/plain")));
    assert!(!is_read(&conn, id_for("https://example.com/saved")));
    assert!(!is_read(&conn, id_for("https://example.com/tagged")));
    let outside_id = article_ids(&conn, outside)[0].1;
    assert!(!is_read(&conn, outside_id));

    mark_global_read(&conn).unwrap();

    assert!(is_read(&conn, outside_id));
    assert!(!is_read(&conn, id_for("https://example.com/saved")));
    assert!(!is_read(&conn, id_for("https://example.com/tagged")));
}

#[test]
fn mark_unread_resets_the_selected_scope_including_saved_and_tagged() {
    let mut conn = test_conn();
    let folder = create_folder(&conn, "News").unwrap();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", Some(folder), "rss").unwrap();
    let outside = create_feed(&conn, "Other", "https://example.com/other", None, "rss").unwrap();

    let mut plain = sample_article(feed);
    plain.url = "https://example.com/plain".to_string();
    plain.guid = "https://example.com/plain".to_string();
    let mut saved = sample_article(feed);
    saved.url = "https://example.com/saved".to_string();
    saved.guid = "https://example.com/saved".to_string();
    let mut tagged = sample_article(feed);
    tagged.url = "https://example.com/tagged".to_string();
    tagged.guid = "https://example.com/tagged".to_string();
    let mut other = sample_article(outside);
    other.url = "https://example.com/other-article".to_string();
    other.guid = "https://example.com/other-article".to_string();
    batch_insert_articles(&mut conn, &[plain, saved, tagged, other], None).unwrap();

    let ids = article_ids(&conn, feed);
    let id_for = |url: &str| ids.iter().find(|(u, _)| u.as_str() == url).unwrap().1;
    let saved_id = id_for("https://example.com/saved");
    let tagged_id = id_for("https://example.com/tagged");
    update_article_saved(&conn, saved_id, true).unwrap();
    add_tag_to_article(&conn, tagged_id, "Tag").unwrap();
    let outside_id = article_ids(&conn, outside)[0].1;
    for id in [id_for("https://example.com/plain"), saved_id, tagged_id, outside_id] {
        set_article_read(&conn, id, true).unwrap();
    }

    mark_feed_unread(&conn, feed).unwrap();

    assert!(!is_read(&conn, id_for("https://example.com/plain")));
    assert!(!is_read(&conn, saved_id));
    assert!(!is_read(&conn, tagged_id));
    assert!(is_read(&conn, outside_id));

    set_article_read(&conn, id_for("https://example.com/plain"), true).unwrap();
    mark_folder_unread(&conn, folder).unwrap();
    assert!(!is_read(&conn, id_for("https://example.com/plain")));
    assert!(is_read(&conn, outside_id));

    mark_global_unread(&conn).unwrap();
    assert!(!is_read(&conn, outside_id));
}

#[test]
fn search_treats_fts_operators_as_literal_text() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();

    for query in ["\"", "*", "-", "OR", "NEAR(", "title:Title", "\"unterminated"] {
        assert!(
            search_articles(&conn, query, 10, 0, true).is_ok(),
            "query {query:?} must not fail"
        );
    }
}

#[test]
fn stored_image_lookup_spans_more_than_one_parameter_chunk() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    let other = create_feed(&conn, "Other", "https://example.com/other", None, "rss").unwrap();

    let urls: Vec<String> = (0..501).map(|i| format!("https://example.com/{i}")).collect();
    let mut article = sample_article(feed);
    article.url = urls[500].clone();
    article.guid = urls[500].clone();
    batch_insert_articles(&mut conn, &[article], None).unwrap();

    let stored = get_stored_image_urls(&conn, feed, &urls).unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(
        stored.get(&urls[500]).map(String::as_str),
        Some("https://example.com/image.jpg")
    );
    assert!(get_stored_image_urls(&conn, other, &urls).unwrap().is_empty());
}

#[test]
fn a_shorter_duplicate_summary_does_not_replace_the_stored_one() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    let mut first = sample_article(feed);
    first.summary = "A long and useful summary".to_string();
    first.image_url = String::new();
    first.image_low_res = true;
    batch_insert_articles(&mut conn, &[first], None).unwrap();

    let mut shorter = sample_article(feed);
    shorter.summary = "Short".to_string();
    shorter.image_url = "https://example.com/small.jpg".to_string();
    shorter.image_low_res = true;
    batch_insert_articles(&mut conn, &[shorter], None).unwrap();

    let mut corrected = sample_article(feed);
    corrected.summary = "A long and useful summary, now corrected".to_string();
    corrected.image_url = "https://example.com/small.jpg".to_string();
    corrected.image_low_res = true;
    batch_insert_articles(&mut conn, &[corrected], None).unwrap();

    let articles = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap();
    assert_eq!(articles.len(), 1);
    assert_eq!(articles[0].summary, "A long and useful summary, now corrected");
    assert_eq!(articles[0].image_url, "https://example.com/small.jpg");
}

#[test]
fn undated_articles_still_reach_the_latest_view() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();

    let mut undated = sample_article(feed);
    undated.timestamp = 0;
    batch_insert_articles(&mut conn, &[undated], None).unwrap();

    // `created_at` is now, so any cutoff in the past must include the row.
    let latest = get_latest_articles(&conn, 1, 10, 0, true).unwrap();
    assert_eq!(latest.len(), 1);
    assert_eq!(latest[0].timestamp, 0);
}

#[test]
fn removing_the_last_tag_keeps_an_article_from_a_deleted_feed() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();

    let id = article_ids(&conn, feed)[0].1;
    let tag = add_tag_to_article(&conn, id, "Keep").unwrap();
    delete_feed(&conn, feed).unwrap();

    remove_tag_from_article(&conn, id, tag.id).unwrap();

    // The article was kept only by its tag, so it moves to Bookmarks
    // instead of disappearing.
    let saved = get_saved_articles(&conn, 10, 0, true).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].id, id);
    assert!(!saved[0].has_tags);
}

#[test]
fn deleting_a_tag_saves_the_articles_it_alone_kept() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    let mut only_kept = sample_article(feed);
    only_kept.url = "https://example.com/only-kept".to_string();
    only_kept.guid = "https://example.com/only-kept".to_string();
    let mut also_tagged = sample_article(feed);
    also_tagged.url = "https://example.com/also-tagged".to_string();
    also_tagged.guid = "https://example.com/also-tagged".to_string();
    batch_insert_articles(&mut conn, &[only_kept, also_tagged], None).unwrap();

    let ids = article_ids(&conn, feed);
    let id_for = |url: &str| ids.iter().find(|(u, _)| u.as_str() == url).unwrap().1;
    let only_kept_id = id_for("https://example.com/only-kept");
    let also_tagged_id = id_for("https://example.com/also-tagged");
    let keep = add_tag_to_article(&conn, only_kept_id, "Keep").unwrap();
    add_tag_to_article(&conn, also_tagged_id, "Keep").unwrap();
    add_tag_to_article(&conn, also_tagged_id, "Other").unwrap();
    delete_feed(&conn, feed).unwrap();

    delete_tag(&conn, keep.id).unwrap();

    let saved = get_saved_articles(&conn, 10, 0, true).unwrap();
    assert!(saved.iter().any(|a| a.id == only_kept_id));
    // The article with another tag stays hidden, not saved.
    assert!(saved.iter().all(|a| a.id != also_tagged_id));
    let tags = get_tags_for_article(&conn, also_tagged_id).unwrap();
    assert_eq!(tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), vec!["Other"]);
}

#[test]
fn article_projection_reports_tags() {
    let mut conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    batch_insert_articles(&mut conn, &[sample_article(feed)], None).unwrap();

    let id = article_ids(&conn, feed)[0].1;
    add_tag_to_article(&conn, id, "Tag").unwrap();

    let articles = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap();
    assert!(articles[0].has_tags);
}

#[test]
fn migration_merges_case_variant_tags() {
    let mut conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(super::schema::BASELINE_SCHEMA).unwrap();
    conn.pragma_update(None, "user_version", 1).unwrap();
    conn.execute_batch(
        "INSERT INTO articles (id, feed_id, title, url) VALUES (1, 0, 'A', 'https://example.com/a');
         INSERT INTO articles (id, feed_id, title, url) VALUES (2, 0, 'B', 'https://example.com/b');
         INSERT INTO tags (id, name) VALUES (10, 'News');
         INSERT INTO tags (id, name) VALUES (11, 'news');
         INSERT INTO article_tags (article_id, tag_id) VALUES (1, 10), (2, 11);",
    )
    .unwrap();

    init_db(&mut conn).unwrap();

    let tag_id: i64 = conn.query_row("SELECT id FROM tags", [], |r| r.get(0)).unwrap();
    let links: i64 = conn
        .query_row("SELECT COUNT(*) FROM article_tags", [], |r| r.get(0))
        .unwrap();
    assert_eq!(tag_id, 10);
    assert_eq!(links, 2);
}

#[test]
fn migration_merges_case_variant_folders_and_keeps_their_feeds() {
    let mut conn = Connection::open_in_memory().unwrap();
    // Built just before the folder index, so the duplicates the fold exists for
    // can be inserted.
    for sql in &super::schema::MIGRATIONS[..6] {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", 6).unwrap();
    conn.execute_batch(
        "INSERT INTO folders (id, name) VALUES (10, 'News');
         INSERT INTO folders (id, name) VALUES (11, 'news');
         INSERT INTO folders (id, name) VALUES (12, 'Tech');
         INSERT INTO feeds (id, name, url, folder_id) VALUES (20, 'A', 'https://example.com/a', 11);
         INSERT INTO feeds (id, name, url, folder_id) VALUES (21, 'B', 'https://example.com/b', 12);
         INSERT INTO feeds (id, name, url, folder_id) VALUES (22, 'C', 'https://example.com/c', 0);",
    )
    .unwrap();

    init_db(&mut conn).unwrap();

    let folder_of = |feed_id: i64| {
        conn.query_row("SELECT folder_id FROM feeds WHERE id = ?1", [feed_id], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
    };
    assert_eq!(folder_of(20), 10);
    assert_eq!(folder_of(21), 12);
    assert_eq!(folder_of(22), 0);
    let folders: i64 = conn
        .query_row("SELECT COUNT(*) FROM folders WHERE id != 0", [], |r| r.get(0))
        .unwrap();
    assert_eq!(folders, 2);
}

#[test]
fn null_timestamp_is_read_as_undated() {
    let conn = test_conn();
    let feed = create_feed(&conn, "Feed", "https://example.com/rss", None, "rss").unwrap();
    conn.execute(
        "INSERT INTO articles (feed_id, title, url, timestamp) VALUES (?1, 'Title', 'https://example.com/a', NULL)",
        rusqlite::params![feed],
    )
    .unwrap();

    let articles = get_articles_for_feed(&conn, feed, 10, 0, true).unwrap();
    assert_eq!(articles[0].timestamp, 0);
}
