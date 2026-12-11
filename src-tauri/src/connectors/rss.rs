use std::io::Cursor;
use std::time::Duration;

use async_trait::async_trait;
use log::{debug, error};
use scraper::{Html, Selector};
use url::Url;

use crate::commands::scraper::{backfill_og_images, image_width_hint, short_hash};
use crate::{AppState, db, models::Article, models::NO_TITLE};

use super::{FeedConnector, FetchedFeed, FetchedPage};

pub struct RssConnector;

#[async_trait]
impl FeedConnector for RssConnector {
    fn feed_type(&self) -> &'static str {
        "rss"
    }

    async fn fetch_articles(
        &self,
        _url: &str,
        page: Option<&FetchedPage>,
        state: &AppState,
    ) -> Result<FetchedFeed, String> {
        let page = page.ok_or("RSS connector requires a prefetched page")?;
        let content_bytes = page.bytes.as_slice();
        let original_url = &page.final_url;

        if let Some(feed) = parse_feed(content_bytes, original_url.as_str()) {
            return Ok(feed);
        }

        let client = state.http_client.clone();
        let html = String::from_utf8_lossy(content_bytes);
        let mut candidates = Vec::new();
        if let Some(rss_url) = discover_rss_feed_url(&html, original_url) {
            debug!("rss connector: discovered RSS url={}", rss_url);
            // The discovered link is the likeliest hit; try it alone before
            // spending a round of probes on the conventional paths.
            if let Some(feed) = fetch_feed(&client, &rss_url).await {
                return Ok(feed);
            }
        }
        candidates.extend(candidate_feed_urls(original_url));

        // Probe together: sequentially, eight timeouts can add up to most of a
        // minute of waiting inside one "Add feed" click.
        let mut probes = Vec::with_capacity(candidates.len());
        for candidate in candidates {
            let client = client.clone();
            probes.push(tauri::async_runtime::spawn(async move {
                let feed = fetch_feed(&client, &candidate).await;
                (candidate, feed)
            }));
        }
        for probe in probes {
            if let Ok((candidate, Some(feed))) = probe.await {
                debug!("rss connector: probed RSS url={}", candidate);
                return Ok(feed);
            }
        }

        Err("No RSS feed found".to_string())
    }

    async fn refresh(&self, feed_url: &str, feed_id: i64, state: &AppState) -> Result<i64, String> {
        refresh_rss_feed(feed_url, feed_id, state).await
    }
}

/// Timeout for individual feed-probe requests, kept short so that probing many
/// conventional paths for an unsupported site stays responsive.
const FEED_PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// Conventional feed paths, appended to a page's directory when HTML
/// autodiscovery yields nothing (e.g. Cloudflare-protected homepages).
const FEED_PATH_CANDIDATES: &[&str] = &[
    "feed",
    "feed/",
    "rss",
    "rss/",
    "rss.xml",
    "feed.xml",
    "atom.xml",
    "index.xml",
];

fn parse_feed(content: &[u8], feed_url: &str) -> Option<FetchedFeed> {
    let feed = parse_document(content).ok()?;
    let title = feed
        .title
        .as_ref()
        .map(|t| t.content.clone())
        .unwrap_or_else(|| "Untitled Feed".to_string());
    Some(FetchedFeed {
        title,
        url: feed_url.to_string(),
        articles: entries_to_articles(&feed.entries, 0, feed_url),
        cursor: None,
    })
}

/// Parse a feed document, retrying without empty Atom text elements when the
/// first attempt fails.
///
/// feed-rs 3.1 rejects a valid Atom `<summary></summary>` (or a title holding
/// only whitespace) with "missing text" and abandons the whole document.
/// Jacobin's feed carries exactly that on some entries.
fn parse_document(content: &[u8]) -> Result<feed_rs::model::Feed, String> {
    let error = match feed_rs::parser::parse(Cursor::new(content)) {
        Ok(feed) => return Ok(feed),
        Err(error) => error,
    };
    let Some(cleaned) = std::str::from_utf8(content).ok().and_then(strip_empty_atom_text) else {
        return Err(error.to_string());
    };
    feed_rs::parser::parse(Cursor::new(cleaned.as_bytes())).map_err(|e| e.to_string())
}

/// Atom text elements that feed-rs rejects when they are empty.
const ATOM_TEXT_ELEMENTS: &[&str] = &["title", "subtitle", "summary", "rights"];

/// Remove empty Atom text elements, returning the rewritten document, or `None`
/// when there is nothing to remove.
///
/// shortcut: only `atom:` prefixed elements are recognised, upgrade when a feed
/// uses another namespace prefix.
fn strip_empty_atom_text(xml: &str) -> Option<String> {
    let mut cleaned = xml.to_string();
    let mut removed = false;
    for name in ATOM_TEXT_ELEMENTS {
        removed |= strip_empty_element(&mut cleaned, name);
    }
    removed.then_some(cleaned)
}

fn strip_empty_element(xml: &mut String, name: &str) -> bool {
    let mut removed = false;
    let mut from = 0;
    while let Some(range) = find_opening_tag(xml, name, from) {
        let (tag_start, content_start) = (range.start, range.end);
        if xml[range].ends_with("/>") {
            xml.replace_range(tag_start..content_start, "");
            removed = true;
            from = tag_start;
            continue;
        }
        let Some((close_start, close_end)) = find_closing_tag(xml, name, content_start) else {
            break;
        };
        if xml[content_start..close_start].trim().is_empty() {
            xml.replace_range(tag_start..close_end, "");
            removed = true;
            from = tag_start;
        } else {
            from = close_end;
        }
    }
    removed
}

/// Byte range of the first `<name …>` (or `<atom:name …>`) at or after `from`,
/// including the closing `>`.
fn find_opening_tag(xml: &str, name: &str, from: usize) -> Option<std::ops::Range<usize>> {
    let mut cursor = from;
    while let Some(offset) = xml[cursor..].find('<') {
        let start = cursor + offset;
        let inner = &xml[start + 1..];
        let inner = inner.strip_prefix("atom:").unwrap_or(inner);
        if inner
            .strip_prefix(name)
            .is_some_and(|after| after.starts_with(|c: char| c == '>' || c == '/' || c.is_whitespace()))
        {
            let Some(end) = tag_end(xml, start) else {
                break;
            };
            return Some(start..end + 1);
        }
        cursor = start + 1;
    }
    None
}

/// Byte range of the first `</name>` (or `</atom:name>`) at or after `from`.
fn find_closing_tag(xml: &str, name: &str, from: usize) -> Option<(usize, usize)> {
    let mut cursor = from;
    while let Some(offset) = xml[cursor..].find("</") {
        let start = cursor + offset;
        let inner = &xml[start + 2..];
        let inner = inner.strip_prefix("atom:").unwrap_or(inner);
        if inner
            .strip_prefix(name)
            .is_some_and(|after| after.trim_start().starts_with('>'))
        {
            let end = tag_end(xml, start)?;
            return Some((start, end + 1));
        }
        cursor = start + 2;
    }
    None
}

/// Index of the `>` closing the tag at `start`, ignoring `>` inside quotes.
fn tag_end(xml: &str, start: usize) -> Option<usize> {
    let mut quote = None;
    for (offset, character) in xml[start..].char_indices() {
        match quote {
            Some(open) if character == open => quote = None,
            Some(_) => {},
            None if character == '"' || character == '\'' => quote = Some(character),
            None if character == '>' => return Some(start + offset),
            None => {},
        }
    }
    None
}

async fn fetch_feed(client: &reqwest::Client, url: &str) -> Option<FetchedFeed> {
    if !crate::net::is_public_url(url) {
        return None;
    }
    let response = client.get(url).timeout(FEED_PROBE_TIMEOUT).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let final_url = response.url().clone();
    let bytes = super::read_body(response).await.ok()?;
    parse_feed(&bytes, final_url.as_str())
}

/// Build the conventional feed URLs to probe for a page, relative to the
/// page's own directory.
fn candidate_feed_urls(base_url: &Url) -> Vec<String> {
    let mut base = base_url.clone();
    base.set_query(None);
    base.set_fragment(None);
    if !base.path().ends_with('/') {
        let parent = base.path().rsplit_once('/').map(|(head, _)| head).unwrap_or("");
        base.set_path(&format!("{}/", parent));
    }
    FEED_PATH_CANDIDATES
        .iter()
        .filter_map(|suffix| base.join(suffix).ok().map(|u| u.to_string()))
        .collect()
}

pub fn entries_to_articles(entries: &[feed_rs::model::Entry], feed_id: i64, feed_url: &str) -> Vec<Article> {
    let mut articles: Vec<Article> = entries
        .iter()
        .map(|entry| {
            let article_url = resolve_article_url(entry, feed_url);
            // `<guid>`/Atom `<id>` is the feed's stable identity; links can
            // carry a credential that changes on every regeneration.
            let guid = if entry.id.is_empty() {
                article_url.clone()
            } else {
                entry.id.clone()
            };

            let (image_url, image_low_res) = resolve_image(entry, &article_url);

            Article {
                id: 0,
                feed_id,
                title: entry
                    .title
                    .as_ref()
                    .map(|t| t.content.clone())
                    .unwrap_or_else(|| NO_TITLE.to_string()),
                author: entry
                    .authors
                    .first()
                    .and_then(|p| {
                        p.name
                            .clone()
                            .filter(|name| !name.is_empty())
                            .or_else(|| p.email.clone())
                    })
                    .unwrap_or_default(),
                summary: entry
                    .content
                    .as_ref()
                    .and_then(|c| c.body.clone())
                    .or_else(|| entry.summary.as_ref().map(|s| s.content.clone()))
                    .unwrap_or_default(),
                url: article_url,
                guid,
                image_url,
                image_low_res,
                timestamp: entry
                    .published
                    .as_ref()
                    .or(entry.updated.as_ref())
                    .map(|d| d.timestamp().as_second())
                    .unwrap_or(0),
                is_read: false,
                is_saved: false,
                has_tags: false,
            }
        })
        .collect();
    disambiguate_shared_guids(&mut articles);
    articles
}

/// A broken feed can stamp the same guid on every item. Such an id cannot
/// identify one article, so fall back to the link for the affected entries and
/// keep the old URL-based deduplication.
fn disambiguate_shared_guids(articles: &mut [Article]) {
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for article in articles.iter() {
        *counts.entry(article.guid.clone()).or_default() += 1;
    }
    for article in articles.iter_mut() {
        if counts.get(&article.guid).is_some_and(|count| *count > 1) {
            article.guid = article.url.clone();
        }
    }
}

/// Images smaller than this are considered too low-resolution to render as a
/// full-width hero and are flagged for og:image backfill.
const MIN_ACCEPTABLE_IMAGE_WIDTH: u32 = 400;

/// Media that is never a still, even when it declares a width. Feeds often list
/// a video or audio enclosure first, which must not become the thumbnail.
const NON_IMAGE_EXTENSIONS: &[&str] = &[
    "mp4", "m4v", "mov", "webm", "ogv", "avi", "mkv", "mp3", "m4a", "ogg", "wav",
];

fn media_is_image(content_type: Option<&str>, url: &str) -> bool {
    if let Some(content_type) = content_type {
        let content_type = content_type.to_ascii_lowercase();
        if content_type.starts_with("video/") || content_type.starts_with("audio/") {
            return false;
        }
        if content_type.starts_with("image/") {
            return true;
        }
    }
    let Ok(parsed) = Url::parse(url) else {
        return true;
    };
    let Some((_, extension)) = parsed.path().rsplit_once('.') else {
        return true;
    };
    !NON_IMAGE_EXTENSIONS
        .iter()
        .any(|candidate| extension.eq_ignore_ascii_case(candidate))
}

fn resolve_image(entry: &feed_rs::model::Entry, article_url: &str) -> (String, bool) {
    let media = entry
        .media
        .iter()
        .flat_map(|m| m.content.iter())
        .filter(|c| {
            c.url.as_ref().is_some_and(|url| {
                let content_type = c.content_type.as_ref().map(|t| t.to_string());
                media_is_image(content_type.as_deref(), url.as_str())
            })
        })
        .filter_map(|c| c.url.as_ref().map(|url| (url.as_str(), c.width)))
        .max_by_key(|(url, declared)| image_width_hint(url, *declared));

    if let Some((url, declared)) = media {
        let low_res = image_width_hint(url, declared).is_some_and(|w| w < MIN_ACCEPTABLE_IMAGE_WIDTH);
        return (url.to_string(), low_res);
    }

    // Some feeds carry the only still as `media:thumbnail` (BBC's RSS does), so
    // use it before falling back to the images found in the article body.
    let thumbnail = entry
        .media
        .iter()
        .flat_map(|m| m.thumbnails.iter())
        .map(|t| (t.image.uri.as_str(), t.image.width))
        .filter(|(url, _)| url.starts_with("http://") || url.starts_with("https://"))
        .max_by_key(|(url, declared)| image_width_hint(url, *declared));

    if let Some((url, declared)) = thumbnail {
        let low_res = image_width_hint(url, declared).is_some_and(|w| w < MIN_ACCEPTABLE_IMAGE_WIDTH);
        return (url.to_string(), low_res);
    }

    for link in &entry.links {
        if link.rel.as_deref() == Some("enclosure")
            && link.media_type.as_deref().is_some_and(|m| m.starts_with("image/"))
        {
            return (link.href.clone(), false);
        }
    }

    let html_sources = [
        entry.content.as_ref().and_then(|c| c.body.as_deref()),
        entry.summary.as_ref().map(|s| s.content.as_str()),
    ];
    for html in html_sources.into_iter().flatten() {
        if let Ok(sel) = Selector::parse("img[src]") {
            let doc = Html::parse_fragment(html);
            if let Some(el) = doc.select(&sel).next()
                && let Some(src) = el.value().attr("src")
            {
                let src = src.to_string();
                if src.starts_with("http://") || src.starts_with("https://") {
                    return (src, false);
                }
                if let Ok(base) = Url::parse(article_url)
                    && let Ok(abs) = base.join(&src)
                {
                    return (abs.to_string(), false);
                }
            }
        }
    }

    (String::new(), false)
}

fn compute_placeholder_url(feed_url: &str, entry: &feed_rs::model::Entry) -> String {
    let key = if !entry.id.is_empty() {
        entry.id.clone()
    } else {
        entry.title.as_ref().map(|t| t.content.clone()).unwrap_or_default()
    };
    format!("{}/#{}", feed_url.trim_end_matches('/'), short_hash(&key))
}

fn resolve_article_url(entry: &feed_rs::model::Entry, feed_url: &str) -> String {
    if let Some(link) = entry
        .links
        .iter()
        .find(|l| l.rel.as_deref() == Some("alternate"))
        .or(entry.links.first())
    {
        return strip_tracking_params(&link.href);
    }
    if let Ok(parsed) = Url::parse(&entry.id)
        && matches!(parsed.scheme(), "http" | "https")
    {
        return strip_tracking_params(&entry.id);
    }
    compute_placeholder_url(feed_url, entry)
}

/// Whether the article page should be scraped for a larger image: nothing larger
/// is stored yet, or the stored image is still the feed's small thumbnail.
fn image_needs_upgrade(article: &Article, stored_image: Option<&String>) -> bool {
    article.image_low_res && stored_image.is_none_or(|stored| stored == &article.image_url)
}

async fn refresh_rss_feed(feed_url: &str, feed_id: i64, state: &AppState) -> Result<i64, String> {
    let client = state.http_client.clone();
    let result = client.get(feed_url).send().await;

    match result {
        Ok(response) => {
            let status = response.status();
            if !status.is_success() {
                error!(
                    "refresh_rss_feed: HTTP {} for feed_id={} (blocked or unavailable)",
                    status, feed_id
                );
                return Err(format!("HTTP {} for {}", status, feed_url));
            }

            let content = super::read_body(response).await?;

            match parse_document(&content) {
                Ok(feed) => {
                    debug!("refresh_rss_feed: feed_id={}, {} entries", feed_id, feed.entries.len());

                    let mut articles = entries_to_articles(&feed.entries, feed_id, feed_url);

                    let stored_images = {
                        let conn = state.db.lock().unwrap();
                        db::adopt_legacy_guids(&conn, &articles).map_err(|e| e.to_string())?;
                        let batch_guids: Vec<String> = articles.iter().map(|a| a.guid.clone()).collect();
                        db::get_stored_image_urls(&conn, feed_id, &batch_guids).map_err(|e| e.to_string())?
                    };

                    // Feeds without any image need a page lookup; do those for
                    // the newest entries only, as each is a network request.
                    // An article stored without an image is retried once per
                    // session, so a page that now exposes one gets picked up.
                    let limit = articles.len().min(super::BACKFILL_LIMIT);
                    backfill_og_images(state, &mut articles[..limit], |a| {
                        a.image_url.is_empty() && stored_images.get(&a.guid).is_none_or(|stored| stored.is_empty())
                    })
                    .await;

                    // A small feed thumbnail is replaced by the page's og:image.
                    // The stored URL shows whether that upgrade already ran, so
                    // an article whose page has no larger image is retried, but
                    // an upgraded one is not fetched again.
                    backfill_og_images(state, &mut articles, |a| {
                        image_needs_upgrade(a, stored_images.get(&a.guid))
                    })
                    .await;

                    let cutoff = state.article_retention_cutoff();
                    let mut conn = state.db.lock().unwrap();
                    db::batch_insert_articles(&mut conn, &articles, cutoff).map_err(|e| e.to_string())?;
                    let unread = db::get_feed_unread_count(&conn, feed_id).map_err(|e| e.to_string())?;
                    Ok(unread)
                },
                Err(e) => {
                    error!("refresh_rss_feed: parse error for feed_id={}: {}", feed_id, e);
                    Err(format!("Parse error: {}", e))
                },
            }
        },
        Err(e) => Err(format!("Network error: {}", e)),
    }
}

fn discover_rss_feed_url(html: &str, base_url: &Url) -> Option<String> {
    let feed_types = ["application/rss+xml", "application/atom+xml"];
    let document = Html::parse_document(html);
    let sel = Selector::parse("link").ok()?;
    document.select(&sel).find_map(|el| {
        let feed_type = el.value().attr("type")?;
        if !feed_types.iter().any(|ft| feed_type.contains(ft)) {
            return None;
        }
        el.value()
            .attr("href")
            .and_then(|href| base_url.join(href).ok().map(|u| u.to_string()))
    })
}

const TRACKING_PARAMS: &[&str] = &[
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "mc_cid",
    "mc_eid",
];

fn strip_tracking_params(url: &str) -> String {
    let mut parsed = match Url::parse(url) {
        Ok(u) => u,
        Err(_) => return url.to_string(),
    };
    let kept: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| !TRACKING_PARAMS.contains(&k.as_ref()))
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    parsed.set_query(None);
    for (key, value) in kept {
        parsed.query_pairs_mut().append_pair(&key, &value);
    }
    parsed.to_string()
}

#[cfg(test)]
mod tests {
    use super::{
        MIN_ACCEPTABLE_IMAGE_WIDTH, candidate_feed_urls, discover_rss_feed_url, entries_to_articles,
        image_needs_upgrade, media_is_image, parse_feed,
    };
    use crate::commands::scraper::image_width_hint;
    use feed_rs::model::{Entry, Person};

    fn person(name: Option<&str>, email: Option<&str>) -> Person {
        Person {
            name: name.map(str::to_string),
            uri: None,
            email: email.map(str::to_string),
            role: None,
        }
    }

    fn author_of(entry: Entry) -> String {
        entries_to_articles(&[entry], 0, "https://example.com/feed")[0]
            .author
            .clone()
    }

    #[test]
    fn author_prefers_name_over_email() {
        let entry = Entry {
            authors: vec![person(Some("Jane Doe"), Some("jane@example.com"))],
            ..Default::default()
        };
        assert_eq!(author_of(entry), "Jane Doe");
    }

    #[test]
    fn author_falls_back_to_email_when_name_missing() {
        let entry = Entry {
            authors: vec![person(None, Some("writer@example.com"))],
            ..Default::default()
        };
        assert_eq!(author_of(entry), "writer@example.com");
    }

    #[test]
    fn author_falls_back_to_email_when_name_blank() {
        let entry = Entry {
            authors: vec![person(Some(""), Some("writer@example.com"))],
            ..Default::default()
        };
        assert_eq!(author_of(entry), "writer@example.com");
    }

    #[test]
    fn author_empty_when_name_and_email_absent() {
        let entry = Entry {
            authors: vec![person(None, None)],
            ..Default::default()
        };
        assert!(author_of(entry).is_empty());
    }

    #[test]
    fn candidates_are_relative_to_page_directory() {
        let base = url::Url::parse("https://www.neowin.net/news/").unwrap();
        let candidates = candidate_feed_urls(&base);
        assert!(candidates.contains(&"https://www.neowin.net/news/rss/".to_string()));
        assert!(candidates.contains(&"https://www.neowin.net/news/feed".to_string()));
        assert!(candidates.iter().all(|u| u.starts_with("https://www.neowin.net/news/")));
    }

    #[test]
    fn candidates_drop_filename_and_query() {
        let base = url::Url::parse("https://example.com/blog/post?utm_source=x").unwrap();
        let candidates = candidate_feed_urls(&base);
        assert!(candidates.contains(&"https://example.com/blog/feed".to_string()));
        assert!(candidates.contains(&"https://example.com/blog/rss.xml".to_string()));
    }

    #[test]
    fn candidates_for_root_page_use_root_directory() {
        let base = url::Url::parse("https://example.com").unwrap();
        let candidates = candidate_feed_urls(&base);
        assert!(candidates.contains(&"https://example.com/feed".to_string()));
        assert!(candidates.contains(&"https://example.com/rss".to_string()));
    }

    #[test]
    fn width_hint_prefers_declared_value() {
        assert_eq!(
            image_width_hint("https://example.com/img.jpg?width=9999", Some(140)),
            Some(140)
        );
    }

    #[test]
    fn width_hint_falls_back_to_query_param() {
        assert_eq!(
            image_width_hint("https://example.com/img.jpg?width=140", None),
            Some(140)
        );
        assert_eq!(image_width_hint("https://example.com/img.jpg?w=800", None), Some(800));
        assert_eq!(image_width_hint("https://example.com/img.jpg", None), None);
    }

    #[test]
    fn low_res_threshold_matches_guardian_thumbnail() {
        let guardian = "https://i.guim.co.uk/img/media/abc/master/6336.jpg?width=140&quality=85&auto=format&fit=max";
        assert_eq!(image_width_hint(guardian, Some(140)), Some(140));
        assert!(image_width_hint(guardian, Some(140)).unwrap() < MIN_ACCEPTABLE_IMAGE_WIDTH);
    }

    const MEDIA_THUMBNAIL_FEED: &str = r#"<?xml version="1.0"?>
        <rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/"><channel>
        <title>BBC News</title>
        <item>
            <title>Dolphin sightings reach record levels</title>
            <link>https://example.com/post</link>
            <pubDate>Fri, 04 Dec 2026 11:56:19 GMT</pubDate>
            <media:thumbnail width="240" height="135" url="https://example.com/thumb.jpg"/>
        </item>
        </channel></rss>"#;

    fn thumbnail_article() -> crate::models::Article {
        parse_feed(MEDIA_THUMBNAIL_FEED.as_bytes(), "https://example.com/feed")
            .expect("feed should parse")
            .articles
            .into_iter()
            .next()
            .expect("feed should have one entry")
    }

    #[test]
    fn parses_a_feed_media_thumbnail_as_the_article_image() {
        let article = thumbnail_article();

        assert_eq!(article.image_url, "https://example.com/thumb.jpg");
        assert!(article.image_low_res);
    }

    #[test]
    fn upgrade_is_skipped_once_a_larger_image_is_stored() {
        let mut article = thumbnail_article();
        let thumbnail = article.image_url.clone();

        assert!(image_needs_upgrade(&article, None));
        assert!(image_needs_upgrade(&article, Some(&thumbnail)));

        article.image_url = "https://example.com/large.jpg".to_string();
        assert!(!image_needs_upgrade(&article, Some(&thumbnail)));
    }

    #[test]
    fn video_media_is_not_used_as_the_article_image() {
        let xml = r#"<?xml version="1.0"?>
            <rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/"><channel>
            <title>Video site</title>
            <item>
                <title>A post with a clip</title>
                <link>https://example.com/post</link>
                <media:content url="https://example.com/clip.mp4" type="video/mp4" width="1920"/>
                <media:content url="https://example.com/photo.jpg" type="image/jpeg" width="800"/>
            </item>
            </channel></rss>"#;

        let feed = parse_feed(xml.as_bytes(), "https://example.com/feed").expect("feed should parse");
        let article = &feed.articles[0];

        assert_eq!(article.image_url, "https://example.com/photo.jpg");
        assert!(!article.image_low_res);
    }

    #[test]
    fn media_without_a_type_is_judged_by_its_extension() {
        assert!(!media_is_image(None, "https://example.com/clip.mp4?token=x"));
        assert!(media_is_image(None, "https://example.com/photo.jpg"));
        // CDN URLs often have no extension at all; keep those as candidates.
        assert!(media_is_image(None, "https://cdn.example.com/abc123"));
    }

    #[test]
    fn autodiscovery_prefers_the_first_feed_link() {
        let html = r#"
            <html><head>
            <link rel="alternate" type="application/rss+xml" href="/feed/">
            <link rel="alternate" type="application/rss+xml" href="/comments/feed/">
            </head></html>
        "#;
        let base = url::Url::parse("https://example.com/").unwrap();
        assert_eq!(
            discover_rss_feed_url(html, &base).as_deref(),
            Some("https://example.com/feed/")
        );
    }

    #[test]
    fn autodiscovery_ignores_json_feeds() {
        let html = r#"<link rel="alternate" type="application/feed+json" href="/feed.json">"#;
        let base = url::Url::parse("https://example.com/").unwrap();
        assert_eq!(discover_rss_feed_url(html, &base), None);
    }

    #[test]
    fn guid_is_the_feed_id_not_the_rotating_link() {
        let xml = r#"<?xml version="1.0"?>
            <rss version="2.0"><channel><title>Member feed</title>
            <item>
                <title>One</title>
                <link>https://example.com/one?access_token=rotates</link>
                <guid>https://example.com/?p=1</guid>
            </item>
            </channel></rss>"#;
        let feed = parse_feed(xml.as_bytes(), "https://example.com/feed").expect("feed should parse");
        let article = &feed.articles[0];

        assert_eq!(article.guid, "https://example.com/?p=1");
        assert_eq!(article.url, "https://example.com/one?access_token=rotates");
    }

    #[test]
    fn a_guid_shared_by_several_items_falls_back_to_the_link() {
        let xml = r#"<?xml version="1.0"?>
            <rss version="2.0"><channel><title>Broken guids</title>
            <item><title>One</title><link>https://example.com/one</link>
                <guid>https://example.com/feed</guid></item>
            <item><title>Two</title><link>https://example.com/two</link>
                <guid>https://example.com/feed</guid></item>
            </channel></rss>"#;
        let feed = parse_feed(xml.as_bytes(), "https://example.com/feed").expect("feed should parse");

        assert_eq!(feed.articles[0].guid, "https://example.com/one");
        assert_eq!(feed.articles[1].guid, "https://example.com/two");
    }

    #[test]
    fn empty_atom_text_elements_do_not_fail_the_feed() {
        let xml = r#"<?xml version="1.0"?>
            <feed xmlns="http://www.w3.org/2005/Atom" xmlns:atom="http://www.w3.org/2005/Atom">
            <title>Jacobin</title>
            <subtitle type="text"></subtitle>
            <entry>
                <id>https://example.com/one</id>
                <title>One</title>
                <link rel="alternate" href="https://example.com/one"/>
                <summary type="text"></summary>
            </entry>
            <entry>
                <id>https://example.com/two</id>
                <title>Two</title>
                <link rel="alternate" href="https://example.com/two"/>
                <atom:summary/>
            </entry>
            <entry>
                <id>https://example.com/three</id>
                <title>Three</title>
                <link rel="alternate" href="https://example.com/three"/>
                <summary>Keep me</summary>
            </entry>
            </feed>"#;

        let feed = parse_feed(xml.as_bytes(), "https://example.com/feed").expect("feed should parse");

        assert_eq!(feed.articles.len(), 3);
        assert_eq!(feed.articles[0].title, "One");
        assert_eq!(feed.articles[1].title, "Two");
        assert_eq!(feed.articles[2].summary, "Keep me");
    }

    #[test]
    fn empty_feed_still_parses() {
        let xml = r#"<?xml version="1.0"?>
            <rss version="2.0"><channel>
            <title>Empty</title><link>https://example.com/</link><description>none</description>
            </channel></rss>"#;
        let feed = parse_feed(xml.as_bytes(), "https://example.com/feed").expect("empty feed should parse");
        assert_eq!(feed.title, "Empty");
        assert!(feed.articles.is_empty());
    }
}
