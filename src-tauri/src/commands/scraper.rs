use crate::AppState;
use crate::models::Article;
use log::debug;
use scraper::{Html, Selector};
use std::sync::Arc;
use url::Url;

/// A page can link to an unbounded number of URLs; cap what one add or refresh
/// may insert so a single hostile page cannot fill the library.
pub const MAX_PAGE_ARTICLES: usize = 300;

fn resolve_image_url(raw: &str, page_url: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if raw.starts_with("http://") || raw.starts_with("https://") {
        return Some(raw.to_string());
    }
    Url::parse(page_url)
        .ok()
        .and_then(|base| base.join(raw).ok())
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .map(|u| u.to_string())
}

/// Site chrome (logos, icons, avatars, tracking pixels) is never the article
/// image, even when it is the first image in the content container.
fn image_is_decorative(el: &scraper::ElementRef) -> bool {
    let class = el.value().attr("class").unwrap_or("").to_lowercase();
    let id = el.value().attr("id").unwrap_or("").to_lowercase();
    let alt = el.value().attr("alt").unwrap_or("").to_lowercase();
    let hay = format!("{class} {id} {alt}");
    if hay.split_whitespace().any(|word| {
        ["logo", "icon", "avatar", "emoji"]
            .iter()
            .any(|stem| word == *stem || word.starts_with(&format!("{stem}-")) || word.ends_with(&format!("-{stem}")))
    }) {
        return true;
    }
    let tiny = |name: &str| {
        el.value()
            .attr(name)
            .and_then(|v| v.trim().parse::<u32>().ok())
            .is_some_and(|v| v <= 2)
    };
    tiny("width") || tiny("height")
}

/// Some publishers leave `og:image` empty (The Independent does this for many
/// articles), so fall back to the first real image in the article body.
fn scrape_content_image_from_html(document: &Html, page_url: &str) -> Option<String> {
    for query in [
        "article figure img[src]",
        "main figure img[src]",
        "article img[src]",
        "main img[src]",
        "figure img[src]",
    ] {
        let Ok(selector) = Selector::parse(query) else {
            continue;
        };
        for el in document.select(&selector) {
            if image_is_decorative(&el) {
                continue;
            }
            let Some(raw) = el.value().attr("src") else {
                continue;
            };
            if let Some(url) = resolve_image_url(raw, page_url) {
                return Some(url);
            }
        }
    }
    None
}

pub fn scrape_og_image_from_html(html: &str, page_url: &str) -> Option<String> {
    let document = Html::parse_document(html);
    let meta_sel = Selector::parse("meta").ok()?;
    let raw = document.select(&meta_sel).find_map(|el| {
        let prop = el.value().attr("property").unwrap_or("");
        let name = el.value().attr("name").unwrap_or("");
        if prop == "og:image" || name == "twitter:image" || name == "twitter:image:src" {
            el.value().attr("content").map(str::trim).filter(|c| !c.is_empty())
        } else {
            None
        }
    });
    if let Some(url) = raw.and_then(|raw| resolve_image_url(raw, page_url)) {
        return Some(url);
    }
    scrape_content_image_from_html(&document, page_url)
}

const PAGE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

async fn fetch_page_html(client: &reqwest::Client, page_url: &str) -> Option<String> {
    if !crate::net::is_public_url(page_url) {
        return None;
    }

    let response = client.get(page_url).timeout(PAGE_TIMEOUT).send().await.ok()?;
    let charset = crate::connectors::response_charset(&response);
    let bytes = crate::connectors::read_body(response).await.ok()?;
    Some(crate::connectors::decode_html(&bytes, charset.as_deref()))
}

pub async fn scrape_og_image(client: &reqwest::Client, article_url: &str) -> Option<String> {
    let html = fetch_page_html(client, article_url).await?;
    let page_url = article_url.to_string();

    tauri::async_runtime::spawn_blocking(move || scrape_og_image_from_html(&html, &page_url))
        .await
        .ok()
        .flatten()
}

/// Resolves the icon the page declares, preferring `<link rel="icon">` over
/// `apple-touch-icon`. Many sites serve a blank `/favicon.ico`, so the declared
/// icon is the only reliable source.
pub fn scrape_icon_from_html(html: &str, page_url: &str) -> Option<String> {
    let base = Url::parse(page_url).ok()?;
    let selector = Selector::parse("link[rel][href]").ok()?;
    let document = Html::parse_document(html);
    let mut apple_touch: Option<String> = None;

    for el in document.select(&selector) {
        let rel = el.value().attr("rel").unwrap_or("").to_ascii_lowercase();
        let Some(href) = el.value().attr("href") else {
            continue;
        };
        let Ok(url) = base.join(href) else {
            continue;
        };
        if !matches!(url.scheme(), "http" | "https") {
            continue;
        }
        let rels: Vec<&str> = rel.split_whitespace().collect();
        if rels.contains(&"icon") {
            return Some(url.to_string());
        }
        if rels.contains(&"apple-touch-icon") && apple_touch.is_none() {
            apple_touch = Some(url.to_string());
        }
    }

    apple_touch
}

/// Finds a smaller variant of `image_url` advertised by the article page, so a
/// thumbnail never downloads the full-resolution original.
pub async fn scrape_image_variant(
    client: &reqwest::Client,
    page_url: &str,
    image_url: &str,
    max_width: u32,
) -> Option<String> {
    let html = fetch_page_html(client, page_url).await?;
    let page_url = page_url.to_string();
    let image_url = image_url.to_string();

    tauri::async_runtime::spawn_blocking(move || {
        scrape_image_variant_from_html(&html, &page_url, &image_url, max_width)
    })
    .await
    .ok()
    .flatten()
}

fn same_image(a: &Url, b: &Url) -> bool {
    a.host_str() == b.host_str() && a.path() == b.path()
}

fn image_file_name(url: &Url) -> &str {
    url.path().rsplit('/').next().unwrap_or_default()
}

/// Resized copies served under a style directory (Drupal's
/// `/styles/<style>/…/<name>.jpg`) keep the host and the file name but not the
/// path, so the file name is the only link back to the original image.
fn same_image_file_name(a: &Url, b: &Url) -> bool {
    a.host_str() == b.host_str() && image_file_name(a) == image_file_name(b)
}

/// Every image URL the page declares, with the width it states. A `srcset` (or
/// its lazy-loading twin) carries descriptors; a plain `src`/`data-src` carries
/// the element's `width` attribute.
fn page_image_candidates(document: &Html, base: &Url) -> Vec<(Url, Option<u32>)> {
    let Ok(selector) = Selector::parse("img, source") else {
        return Vec::new();
    };
    let mut candidates = Vec::new();

    for el in document.select(&selector) {
        let declared_width = el
            .value()
            .attr("width")
            .and_then(|width| width.trim().parse::<u32>().ok());
        for attr in ["srcset", "data-srcset"] {
            let Some(srcset) = el.value().attr(attr) else {
                continue;
            };
            for (raw, width) in parse_srcset(srcset) {
                if let Ok(url) = base.join(raw)
                    && matches!(url.scheme(), "http" | "https")
                {
                    candidates.push((url, width));
                }
            }
        }
        // A `<source>` inside `<video>` or `<audio>` also has a `src`; only an
        // `<img>` uses it for a still.
        if el.value().name() != "img" {
            continue;
        }
        for attr in ["src", "data-src"] {
            if let Some(raw) = el.value().attr(attr)
                && let Ok(url) = base.join(raw)
                && matches!(url.scheme(), "http" | "https")
            {
                candidates.push((url, declared_width));
            }
        }
    }

    candidates
}

fn pick_image_variant(
    candidates: &[(Url, Option<u32>)],
    target: &Url,
    max_width: u32,
    same: impl Fn(&Url, &Url) -> bool,
) -> Option<String> {
    let mut fitting: Option<(u32, String)> = None;
    let mut narrowest: Option<(u32, String)> = None;

    for (url, width) in candidates {
        // The original itself says nothing about a smaller copy.
        if url == target || !same(url, target) {
            continue;
        }
        let width = *width;
        // Pages often list one `source[srcset]` per media query with a single
        // URL and no descriptor (How-To Geek does), but the CDN query still
        // carries the width, so use it as the hint.
        let Some(width) = width.or_else(|| image_width_hint(url.as_str(), None)) else {
            continue;
        };
        let url = url.to_string();
        if width <= max_width && fitting.as_ref().is_none_or(|(best, _)| width > *best) {
            fitting = Some((width, url.clone()));
        }
        if narrowest.as_ref().is_none_or(|(best, _)| width < *best) {
            narrowest = Some((width, url));
        }
    }

    fitting.or(narrowest).map(|(_, url)| url)
}

/// Picks the widest variant of `image_url` advertised by the article page that
/// is at most `max_width`, else the narrowest one available. A candidate's width
/// comes from its `srcset` descriptor, its `width` attribute, or the CDN
/// `width`/`w` query. Candidates are matched by path, so query variants such as
/// `?resize=300,200` count as the same image, then by file name, which catches
/// style-directory copies such as `/styles/<style>/public/…/<name>.jpg`.
/// Size-suffixed file names (`-300x200.jpg`) are not detected.
pub fn scrape_image_variant_from_html(html: &str, page_url: &str, image_url: &str, max_width: u32) -> Option<String> {
    let base = Url::parse(page_url).ok()?;
    let target = Url::parse(image_url).ok()?;
    let document = Html::parse_document(html);
    let candidates = page_image_candidates(&document, &base);

    pick_image_variant(&candidates, &target, max_width, same_image)
        .or_else(|| pick_image_variant(&candidates, &target, max_width, same_image_file_name))
}

/// Splits a `srcset` the way HTML does: the URL runs to the next whitespace and
/// may contain commas (`?resize=300,200`), while a comma after the descriptors
/// separates candidates.
fn parse_srcset(srcset: &str) -> Vec<(&str, Option<u32>)> {
    let mut candidates = Vec::new();
    let mut rest = srcset;

    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
        if rest.is_empty() {
            break;
        }

        let url_end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let url = &rest[..url_end];
        rest = &rest[url_end..];

        // A trailing comma ends a descriptor-less candidate.
        if url.ends_with(',') {
            candidates.push((url.trim_end_matches(','), None));
            continue;
        }

        let descriptors_end = rest.find(',').unwrap_or(rest.len());
        let width = rest[..descriptors_end]
            .split_whitespace()
            .find_map(|descriptor| descriptor.strip_suffix('w')?.parse::<u32>().ok());
        candidates.push((url, width));
        rest = &rest[descriptors_end..];
    }

    candidates
}

/// Best-effort width for an image: a declared width when the source states one,
/// else the `width`/`w` query parameter used by common image CDNs.
pub(crate) fn image_width_hint(url: &str, declared: Option<u32>) -> Option<u32> {
    if declared.is_some() {
        return declared;
    }
    Url::parse(url).ok().and_then(|parsed| {
        parsed
            .query_pairs()
            .find(|(key, _)| key == "width" || key == "w")
            .and_then(|(_, value)| value.parse::<u32>().ok())
    })
}

/// Stable 64-bit FNV-1a key, used for placeholder ids and cache file names.
pub(crate) fn short_hash(content: &str) -> String {
    fn fnv1a_64(bytes: &[u8]) -> u64 {
        let prime: u64 = 0x100000001b3;
        let mut hash: u64 = 0xcbf29ce484222325;
        for &b in bytes {
            hash ^= b as u64;
            hash = hash.wrapping_mul(prime);
        }
        hash
    }
    format!("{:x}", fnv1a_64(content.as_bytes()))
}

/// Returns true when an anchor lives inside site boilerplate (footer, navigation,
/// or an author byline) rather than article content, so it can be skipped.
fn anchor_is_boilerplate(el: &scraper::ElementRef) -> bool {
    let class = el.attr("class").unwrap_or("").to_lowercase();
    if class
        .split_whitespace()
        .any(|c| c.contains("author") || c.contains("byline"))
    {
        return true;
    }
    let mut node = el.parent();
    while let Some(parent) = node {
        if let Some(element) = parent.value().as_element() {
            let tag = element.name().to_lowercase();
            if tag == "footer" || tag == "nav" || tag == "aside" {
                return true;
            }
            let cls = element.attr("class").unwrap_or("").to_lowercase();
            let id = element.attr("id").unwrap_or("").to_lowercase();
            let role = element.attr("role").unwrap_or("").to_lowercase();
            let hay = format!("{id} {cls} {role}");
            if hay
                .split_whitespace()
                .any(|c| c.contains("author") || c.contains("byline"))
                || hay
                    .split_whitespace()
                    .any(|c| matches!(c, "footer" | "navigation" | "contentinfo" | "nav" | "navbar"))
            {
                return true;
            }
        }
        node = parent.parent();
    }
    false
}

/// True when the anchor sits inside the page's main content, where article
/// links live. Navigation survives `anchor_is_boilerplate` on sites that wrap
/// it in a plain `<header>`, so its location is the stronger signal.
fn anchor_is_in_main_content(el: &scraper::ElementRef) -> bool {
    let mut node = el.parent();
    while let Some(parent) = node {
        if let Some(element) = parent.value().as_element() {
            let tag = element.name();
            if tag == "article" || tag == "main" || element.attr("role") == Some("main") {
                return true;
            }
        }
        node = parent.parent();
    }
    false
}

pub fn scrape_articles_from_page(html: &str, page_url: &str) -> Vec<Article> {
    debug!("scrape_articles_from_page: url={}", page_url);
    let base = match Url::parse(page_url) {
        Ok(u) => u,
        Err(_) => return vec![],
    };
    let base_host = base.host_str().unwrap_or("").to_string();

    let document = Html::parse_document(html);
    let anchor_sel = match Selector::parse("a[href]") {
        Ok(s) => s,
        Err(_) => return vec![],
    };

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let mut seen = std::collections::HashSet::new();
    let mut candidates: Vec<(bool, Article)> = Vec::new();

    for el in document.select(&anchor_sel) {
        if anchor_is_boilerplate(&el) {
            continue;
        }

        let href = match el.value().attr("href") {
            Some(h) => h,
            None => continue,
        };

        let abs = match base.join(href) {
            Ok(u) => u,
            Err(_) => continue,
        };

        if abs.host_str().unwrap_or("") != base_host {
            continue;
        }
        if abs.path() == base.path() {
            continue;
        }

        let url_str = abs.to_string();
        if !seen.insert(url_str.clone()) {
            continue;
        }

        let anchor_text: String = el.text().collect::<Vec<_>>().join(" ");
        let anchor_text = anchor_text.split_whitespace().collect::<Vec<_>>().join(" ");

        let title = if anchor_text.len() >= 10 {
            anchor_text.clone()
        } else if let Some(t) = el.value().attr("title").filter(|t| t.len() >= 10) {
            t.to_string()
        } else {
            let slug = abs
                .path_segments()
                .and_then(|mut segs| segs.rfind(|s| !s.is_empty() && s.len() > 3))
                .unwrap_or("");
            let from_slug = slug.replace(['-', '_'], " ");
            if from_slug.len() >= 10 {
                from_slug
                    .split_whitespace()
                    .map(|w| {
                        let mut c = w.chars();
                        match c.next() {
                            None => String::new(),
                            Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                debug!("scrape: skipping, no usable title for {}", url_str);
                continue;
            }
        };

        let path_depth = abs
            .path_segments()
            .map(|s| s.filter(|p| !p.is_empty()).count())
            .unwrap_or(0);
        if path_depth < 2 && anchor_text.len() < 10 {
            debug!("scrape: skipping shallow nav url {}", url_str);
            continue;
        }

        debug!("scrape: accepting {:?} -> {}", title, url_str);
        candidates.push((
            anchor_is_in_main_content(&el),
            Article {
                id: 0,
                feed_id: 0,
                title,
                author: String::new(),
                summary: String::new(),
                url: url_str.clone(),
                guid: url_str,
                image_url: String::new(),
                image_low_res: false,
                timestamp: now,
                is_read: false,
                is_saved: false,
                has_tags: false,
            },
        ));
    }

    let mut trusted = Vec::new();
    let mut fallback = Vec::new();
    for (in_main, article) in candidates {
        if in_main {
            trusted.push(article);
        } else {
            fallback.push(article);
        }
    }
    // Sites that wrap everything in one container have no main content marker,
    // so keep the old behaviour instead of returning an empty feed.
    if trusted.is_empty() {
        fallback.truncate(MAX_PAGE_ARTICLES);
        fallback
    } else {
        trusted.truncate(MAX_PAGE_ARTICLES);
        trusted
    }
}

pub async fn backfill_og_images<F>(state: &AppState, articles: &mut [Article], mut should_fill: F)
where
    F: FnMut(&Article) -> bool,
{
    const CONCURRENCY: usize = 6;

    let targets: Vec<(usize, String, bool)> = articles
        .iter()
        .enumerate()
        .filter(|(_, a)| (a.image_url.is_empty() || a.image_low_res) && should_fill(a))
        .map(|(idx, a)| (idx, a.url.clone(), a.image_url.is_empty()))
        .collect();

    if targets.is_empty() {
        return;
    }

    let client = state.http_client.clone();
    let semaphore = Arc::clone(&state.og_image_semaphore);
    let attempted = Arc::clone(&state.og_image_attempted);
    let queue = std::sync::Arc::new(std::sync::Mutex::new(std::collections::VecDeque::from(targets)));
    let results = std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new()));

    let mut workers = Vec::new();
    for _ in 0..CONCURRENCY {
        let queue = std::sync::Arc::clone(&queue);
        let results = std::sync::Arc::clone(&results);
        let client = client.clone();
        let semaphore = Arc::clone(&semaphore);
        let attempted = Arc::clone(&attempted);
        workers.push(tauri::async_runtime::spawn(async move {
            loop {
                let next = queue.lock().unwrap().pop_front();
                let Some((idx, article_url, empty_image)) = next else {
                    break;
                };
                if empty_image && !attempted.lock().unwrap().insert(article_url.clone()) {
                    continue;
                }
                let Ok(_permit) = semaphore.acquire().await else {
                    break;
                };
                if let Some(img) = scrape_og_image(&client, &article_url).await {
                    results.lock().unwrap().insert(idx, img);
                }
            }
        }));
    }

    for worker in workers {
        let _ = worker.await;
    }

    let filled = std::mem::take(&mut *results.lock().unwrap());
    for (idx, img) in filled {
        articles[idx].image_url = img;
        articles[idx].image_low_res = false;
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_PAGE_ARTICLES, scrape_articles_from_page, scrape_icon_from_html, scrape_image_variant_from_html,
        scrape_og_image_from_html,
    };

    #[test]
    fn resolves_relative_og_image() {
        let html = r#"<html><head><meta property="og:image" content="/img/cover.png"></head></html>"#;
        assert_eq!(
            scrape_og_image_from_html(html, "https://example.com/post/1").as_deref(),
            Some("https://example.com/img/cover.png")
        );
    }

    #[test]
    fn ignores_empty_og_image() {
        let html = r#"<html><head><meta property="og:image" content="  "></head></html>"#;
        assert_eq!(scrape_og_image_from_html(html, "https://example.com/post/1"), None);
    }

    #[test]
    fn falls_back_to_the_first_article_image_when_og_image_is_empty() {
        let html = r#"<html><head><meta property="og:image" content=""></head><body>
            <main><article>
                <img class="logo-premium-image" src="/membership.png">
                <figure><img src="/images/photo.jpg"></figure>
            </article></main>
        </body></html>"#;

        assert_eq!(
            scrape_og_image_from_html(html, "https://example.com/post/1").as_deref(),
            Some("https://example.com/images/photo.jpg")
        );
    }

    #[test]
    fn ignores_logos_and_tracking_pixels_in_the_content_fallback() {
        let html = r#"<html><body><article>
            <img class="site-logo" src="/logo.png">
            <img src="/pixel.gif" width="1" height="1">
        </article></body></html>"#;

        assert_eq!(scrape_og_image_from_html(html, "https://example.com/post/1"), None);
    }

    #[test]
    fn resolves_the_declared_icon_over_apple_touch_icon() {
        let html = r#"<html><head>
            <link rel="apple-touch-icon" href="/touch.png">
            <link rel="shortcut icon" href="/icons/favicon-32.png">
        </head></html>"#;

        assert_eq!(
            scrape_icon_from_html(html, "https://example.com/post/1").as_deref(),
            Some("https://example.com/icons/favicon-32.png")
        );
    }

    #[test]
    fn falls_back_to_apple_touch_icon() {
        let html = r#"<html><head><link rel="apple-touch-icon" href="/touch.png"></head></html>"#;

        assert_eq!(
            scrape_icon_from_html(html, "https://example.com/post/1").as_deref(),
            Some("https://example.com/touch.png")
        );
    }

    #[test]
    fn ignores_icons_that_are_not_http() {
        let html = r#"<html><head><link rel="icon" href="data:image/png;base64,AAAA"></head></html>"#;

        assert_eq!(scrape_icon_from_html(html, "https://example.com/post/1"), None);
    }

    #[test]
    fn keeps_main_content_links_only() {
        let html = r#"<html><body>
            <header><a href="/about">About the company</a></header>
            <main>
                <article><a href="/posts/one">A real article title</a></article>
                <a href="/posts/two">Another real article</a>
            </main>
        </body></html>"#;
        let articles = scrape_articles_from_page(html, "https://example.com/");
        let urls: Vec<&str> = articles.iter().map(|a| a.url.as_str()).collect();
        assert_eq!(
            urls,
            vec!["https://example.com/posts/one", "https://example.com/posts/two"]
        );
    }

    #[test]
    fn falls_back_to_all_links_without_main_content() {
        let html = r#"<html><body><div><a href="/posts/three">A third real title</a></div></body></html>"#;
        let articles = scrape_articles_from_page(html, "https://example.com/");
        assert_eq!(articles.len(), 1);
    }

    #[test]
    fn one_page_is_capped_to_a_sane_article_count() {
        let links: String = (0..MAX_PAGE_ARTICLES + 50)
            .map(|i| format!("<a href=\"/posts/{i}\">Article title number {i}</a>"))
            .collect();
        let html = format!("<html><body><main>{links}</main></body></html>");

        let articles = scrape_articles_from_page(&html, "https://example.com/");

        assert_eq!(articles.len(), MAX_PAGE_ARTICLES);
    }

    #[test]
    fn picks_a_smaller_srcset_variant_of_the_same_image() {
        let html = r#"<html><body>
            <img src="https://example.com/uploads/photo.jpg"
                 srcset="https://example.com/uploads/photo.jpg 8256w, https://example.com/uploads/photo.jpg?resize=300,200 300w, https://example.com/uploads/photo.jpg?resize=1024,683 1024w">
            <img src="https://example.com/other.jpg"
                 srcset="https://example.com/other.jpg?resize=300,200 300w">
        </body></html>"#;

        assert_eq!(
            scrape_image_variant_from_html(
                html,
                "https://example.com/post/1",
                "https://example.com/uploads/photo.jpg",
                400,
            )
            .as_deref(),
            Some("https://example.com/uploads/photo.jpg?resize=300,200")
        );
    }

    #[test]
    fn uses_the_narrowest_variant_when_all_exceed_the_width_cap() {
        let html = r#"<img src="/a.jpg" srcset="/a.jpg?w=900 900w, /a.jpg?w=600 600w">"#;

        assert_eq!(
            scrape_image_variant_from_html(html, "https://example.com/post/1", "https://example.com/a.jpg", 400,)
                .as_deref(),
            Some("https://example.com/a.jpg?w=600")
        );
    }

    #[test]
    fn reads_the_width_from_the_query_when_a_srcset_has_no_descriptor() {
        let html = r#"<picture>
            <source srcset="/uploads/photo.jpg?w=600&h=338&dpr=2" media="(max-width: 480px)">
            <source srcset="/uploads/photo.jpg?w=1600&h=900&dpr=1" media="(min-width: 481px)">
            <source srcset="/uploads/photo.jpg?w=120&h=80&dpr=2" media="(max-width: 767px)">
            <img src="/uploads/photo.jpg?w=1600" alt="">
        </picture>"#;

        assert_eq!(
            scrape_image_variant_from_html(
                html,
                "https://example.com/post/1",
                "https://example.com/uploads/photo.jpg",
                400,
            )
            .as_deref(),
            Some("https://example.com/uploads/photo.jpg?w=120&h=80&dpr=2")
        );
    }

    #[test]
    fn ignores_variants_of_a_different_image() {
        let html = r#"<img src="/a.jpg" srcset="/b.jpg?w=300 300w">"#;

        assert_eq!(
            scrape_image_variant_from_html(html, "https://example.com/post/1", "https://example.com/a.jpg", 400,),
            None
        );
    }

    #[test]
    fn finds_a_style_directory_variant_by_file_name() {
        let html = r#"<article>
            <img src="/sites/default/files/styles/news_article__download/public/download/202612/photo.jpg?itok=abc"
                 width="270" height="180">
        </article>"#;

        assert_eq!(
            scrape_image_variant_from_html(
                html,
                "https://example.com/2026/story",
                "https://example.com/sites/default/files/images/202612/photo.jpg",
                400,
            )
            .as_deref(),
            Some(
                "https://example.com/sites/default/files/styles/news_article__download/public/download/202612/photo.jpg?itok=abc"
            )
        );
    }

    #[test]
    fn reads_a_lazy_loaded_style_directory_variant() {
        let html = r#"<img src="/placeholder.jpg" data-src="/styles/gallery/public/202612/photo.jpg?itok=x"
             width="270" height="180">"#;

        assert_eq!(
            scrape_image_variant_from_html(
                html,
                "https://example.com/2026/story",
                "https://example.com/images/202612/photo.jpg",
                400,
            )
            .as_deref(),
            Some("https://example.com/styles/gallery/public/202612/photo.jpg?itok=x")
        );
    }

    #[test]
    fn prefers_a_srcset_variant_over_a_same_name_copy() {
        let html = r#"<img src="/thumb/photo.jpg" width="120">
            <img srcset="/uploads/photo.jpg 800w, /uploads/photo.jpg?w=300 300w">"#;

        assert_eq!(
            scrape_image_variant_from_html(
                html,
                "https://example.com/post/1",
                "https://example.com/uploads/photo.jpg",
                400,
            )
            .as_deref(),
            Some("https://example.com/uploads/photo.jpg?w=300")
        );
    }

    #[test]
    fn never_returns_the_original_as_its_own_variant() {
        let html = r#"<img src="/uploads/photo.jpg" width="8256">"#;

        assert_eq!(
            scrape_image_variant_from_html(
                html,
                "https://example.com/post/1",
                "https://example.com/uploads/photo.jpg",
                400,
            ),
            None
        );
    }
}
