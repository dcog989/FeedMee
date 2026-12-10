use async_trait::async_trait;
use scraper::{Html, Selector};

use crate::commands::scraper::{backfill_og_images, scrape_articles_from_page};
use crate::{AppState, db, models::Article};

use super::{FeedConnector, FetchedFeed, FetchedPage, decode_html};

pub struct WebsiteConnector;

#[async_trait]
impl FeedConnector for WebsiteConnector {
    fn feed_type(&self) -> &'static str {
        "website"
    }

    async fn fetch_articles(
        &self,
        _url: &str,
        page: Option<&FetchedPage>,
        _state: &AppState,
    ) -> Result<FetchedFeed, String> {
        let page = page.ok_or("Website connector requires a prefetched page")?;
        let html = decode_html(&page.bytes, page.charset.as_deref());
        let base_url = page.final_url.to_string();

        let (title, articles) = extract_website_articles(&html, &base_url)?;
        Ok(FetchedFeed {
            title,
            url: base_url,
            articles,
            cursor: None,
        })
    }

    async fn refresh(&self, feed_url: &str, feed_id: i64, state: &AppState) -> Result<i64, String> {
        refresh_website_feed(feed_url, feed_id, state).await
    }
}

fn scrape_page(html: &str, page_url: &str, feed_id: i64) -> Vec<Article> {
    let mut articles = scrape_articles_from_page(html, page_url);
    for a in &mut articles {
        a.feed_id = feed_id;
    }
    articles
}

pub fn extract_website_articles(html: &str, page_url: &str) -> Result<(String, Vec<Article>), String> {
    let articles = scrape_page(html, page_url, 0);
    if articles.is_empty() {
        return Err("No articles found on page".to_string());
    }
    Ok((extract_page_title(html, page_url), articles))
}

pub fn extract_page_title(html: &str, fallback_url: &str) -> String {
    let document = Html::parse_document(html);
    let title_sel = Selector::parse("title").ok();
    title_sel
        .and_then(|sel| document.select(&sel).next())
        .map(|el| el.text().collect::<String>())
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| fallback_url.to_string())
}

/// A website feed stores only links, so its articles have no image until their
/// page is read for an `og:image`. Every lookup is a network request, so one
/// refresh fills the newest `BACKFILL_LIMIT` rows missing one; older rows follow
/// on later refreshes. Rows already probed in this session are skipped, so a
/// page without an image cannot block the ones behind it.
async fn backfill_stored_page_images(state: &AppState, feed_id: i64) -> Result<(), String> {
    let mut articles = {
        let conn = state.db.lock().unwrap();
        db::get_articles_missing_images(&conn, feed_id).map_err(|e| e.to_string())?
    };
    {
        let attempted = state.og_image_attempted.lock().unwrap();
        articles.retain(|article| !attempted.contains(&article.url));
    }
    articles.truncate(super::BACKFILL_LIMIT);
    if articles.is_empty() {
        return Ok(());
    }

    backfill_og_images(state, &mut articles, |article| article.image_url.is_empty()).await;

    let conn = state.db.lock().unwrap();
    for article in articles.iter().filter(|article| !article.image_url.is_empty()) {
        if let Err(e) = db::set_article_image(&conn, feed_id, &article.url, &article.image_url) {
            log::error!("Failed to store image for {}: {}", article.url, e);
        }
    }
    Ok(())
}

async fn refresh_website_feed(feed_url: &str, feed_id: i64, state: &AppState) -> Result<i64, String> {
    let client = state.http_client.clone();
    let response = client.get(feed_url).send().await.map_err(|e| e.to_string())?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("HTTP {} for {}", status, feed_url));
    }
    let charset = super::response_charset(&response);
    let bytes = super::read_body(response).await?;
    let html = decode_html(&bytes, charset.as_deref());

    let articles = scrape_page(&html, feed_url, feed_id);
    let cutoff = state.article_retention_cutoff();
    {
        let mut conn = state.db.lock().unwrap();
        db::batch_insert_articles(&mut conn, &articles, cutoff).map_err(|e| e.to_string())?;
    }
    backfill_stored_page_images(state, feed_id).await?;

    let conn = state.db.lock().unwrap();
    Ok(db::get_feed_unread_count(&conn, feed_id).unwrap_or(0))
}
