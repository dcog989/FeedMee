use crate::AppState;
use image::imageops::FilterType;
use image::{GenericImageView, ImageReader, Limits};
use log::info;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use tauri::State;
use webp::Encoder;

use super::scraper::{scrape_image_variant, short_hash};

/// A thumbnail never downloads more than this from the original image; bigger
/// sources are resolved to a page-advertised variant instead. Some sites
/// publish only the original (NASA's are 100 MB+ or, for the ISS photos,
/// 6.8 MB), which a feed list must not fetch per tile.
const MAX_THUMBNAIL_SOURCE_BYTES: u64 = 2_000_000;
/// The variant only has to fill a thumbnail (at most 256 px, twice that on a
/// HiDPI screen), so ask for nothing wider than this.
const THUMBNAIL_VARIANT_MAX_WIDTH: u32 = 400;
/// Decoder guard against decompression bombs: images wider or taller than
/// this are refused before decoding. Real camera photos fit (a 45 MP photo is
/// 8256x5504), so only absurd canvases are rejected here.
const MAX_IMAGE_DIMENSION: u32 = 16384;
/// Bounds the decoded pixels: a 45 MP photo (~136 MB as RGB8) passes and is
/// resized down, a 16384x16384 source is refused before it allocates 800 MB.
const MAX_IMAGE_ALLOC_BYTES: u64 = 256 * 1024 * 1024;
const THUMBNAIL_QUALITY: f32 = 50.0;

/// Distinguishes concurrent cache writes to the same key.
static THUMBNAIL_WRITE_SEQ: AtomicU64 = AtomicU64::new(0);

fn process_thumbnail(bytes: &[u8], size: u32) -> Result<Vec<u8>, String> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_IMAGE_ALLOC_BYTES);

    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "Failed to read image format".to_string())?;
    reader.limits(limits);
    let img = reader.decode().map_err(|e| format!("Failed to decode image: {}", e))?;

    let (w, h) = img.dimensions();

    let size_f = size as f64;
    let (nw, nh) = if w > h {
        (size, (size_f * h as f64 / w as f64).round() as u32)
    } else {
        ((size_f * w as f64 / h as f64).round() as u32, size)
    };

    // Resize in the source pixel format: converting a 40 MP photo to RGBA first
    // doubles peak memory for no benefit.
    let resized = img.resize_exact(nw.max(1), nh.max(1), FilterType::Triangle).to_rgba8();

    let mut canvas = image::RgbaImage::new(size, size);
    let x = (size - nw) / 2;
    let y = (size - nh) / 2;
    image::imageops::overlay(&mut canvas, &resized, x as i64, y as i64);

    let img = image::DynamicImage::ImageRgba8(canvas);
    let webp = Encoder::from_image(&img)
        .map_err(|e| format!("WebP encoder init failed: {}", e))?
        .encode(THUMBNAIL_QUALITY);

    Ok(webp.to_vec())
}

fn write_thumbnail(path: &Path, bytes: &[u8]) -> Result<(), String> {
    // Write then rename, so a crash cannot leave a truncated file in the cache.
    // The temp name is unique per write: two requests for the same key would
    // otherwise share one temp file and rename a half-written image into place.
    let sequence = THUMBNAIL_WRITE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("{}-{sequence}.tmp", std::process::id()));
    fs::write(&tmp, bytes)
        .and_then(|()| {
            let _ = fs::remove_file(path);
            fs::rename(&tmp, path)
        })
        .map_err(|e| format!("Failed to cache thumbnail: {}", e))
}

fn path_string(path: PathBuf) -> Result<String, String> {
    path.into_os_string()
        .into_string()
        .map_err(|_| "Thumbnail path is not valid UTF-8".to_string())
}

async fn touch_thumbnail(path: PathBuf) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        if let Ok(file) = fs::File::options().write(true).open(&path) {
            let now = std::time::SystemTime::now();
            let _ = file.set_times(fs::FileTimes::new().set_modified(now));
        }
    })
    .await;
}

/// Downloads at most `max_bytes`, returning `None` for a bigger source. The
/// content length is checked before reading, so an oversized body is dropped
/// instead of transferred.
async fn download_capped(client: &reqwest::Client, url: &str, max_bytes: u64) -> Result<Option<Vec<u8>>, String> {
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Failed to download image: {}", e))?;
    if !response.status().is_success() {
        return Err(format!("Image request failed: HTTP {}", response.status()));
    }
    if response.content_length().is_some_and(|len| len > max_bytes) {
        return Ok(None);
    }

    let mut bytes: Vec<u8> = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if bytes.len() as u64 + chunk.len() as u64 > max_bytes {
            return Ok(None);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Some(bytes))
}

async fn download_thumbnail_source(
    client: &reqwest::Client,
    image_url: &str,
    article_url: Option<&str>,
) -> Result<Vec<u8>, String> {
    if let Some(bytes) = download_capped(client, image_url, MAX_THUMBNAIL_SOURCE_BYTES).await? {
        return Ok(bytes);
    }

    // Too big for a thumbnail: use the smaller variant the article page offers.
    let article_url = article_url
        .filter(|url| crate::net::is_public_url(url))
        .ok_or_else(|| "Image too large for a thumbnail".to_string())?;
    let variant = scrape_image_variant(client, article_url, image_url, THUMBNAIL_VARIANT_MAX_WIDTH)
        .await
        .ok_or_else(|| "Image too large and no smaller variant found".to_string())?;
    if !crate::net::is_public_url(&variant) {
        return Err("Image variant is not a public address".to_string());
    }

    download_capped(client, &variant, MAX_THUMBNAIL_SOURCE_BYTES)
        .await?
        .ok_or_else(|| "Image variant too large for a thumbnail".to_string())
}

#[tauri::command]
pub async fn get_thumbnail(
    image_url: String,
    article_url: Option<String>,
    size: u32,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let size = size.clamp(16, 256);
    let client = state.http_client.clone();

    let cache_dir = state.paths.thumbnail_dir();
    fs::create_dir_all(&cache_dir).map_err(|e| format!("Failed to create thumbnail cache: {}", e))?;
    let cache_path = cache_dir.join(format!("{}_{}.webp", short_hash(&image_url), size));

    if cache_path.exists() {
        touch_thumbnail(cache_path.clone()).await;
        return path_string(cache_path);
    }

    if !crate::net::is_public_url(&image_url) {
        return Err("Thumbnail URL is not a public address".to_string());
    }

    let bytes = download_thumbnail_source(&client, &image_url, article_url.as_deref()).await?;

    let write_path = cache_path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let webp = process_thumbnail(&bytes, size)?;
        write_thumbnail(&write_path, &webp)
    })
    .await
    .map_err(|e| e.to_string())??;

    path_string(cache_path)
}

/// Delete thumbnails older than `max_age_days`, then the oldest ones until the
/// cache is under `max_bytes`. Returns (files, bytes) removed.
pub fn cleanup_thumbnail_cache(cache_dir: &Path, max_age_days: u64, max_bytes: u64) -> (usize, u64) {
    let cutoff = std::time::SystemTime::now() - std::time::Duration::from_secs(max_age_days * 86_400);
    let mut remaining: Vec<(PathBuf, std::time::SystemTime, u64)> = Vec::new();
    let mut removed_files = 0;
    let mut removed_bytes = 0;

    if let Ok(entries) = fs::read_dir(cache_dir) {
        for entry in entries.flatten() {
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if !metadata.is_file() {
                continue;
            }
            let modified = metadata.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            if modified < cutoff {
                if fs::remove_file(entry.path()).is_ok() {
                    removed_files += 1;
                    removed_bytes += metadata.len();
                }
            } else {
                remaining.push((entry.path(), modified, metadata.len()));
            }
        }
    }

    let mut total: u64 = remaining.iter().map(|(_, _, len)| len).sum();
    remaining.sort_by_key(|(_, modified, _)| *modified);
    for (path, _, len) in remaining {
        if total <= max_bytes {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
            removed_files += 1;
            removed_bytes += len;
        }
    }

    if removed_files > 0 {
        info!(
            "Cleaned up {} stale thumbnail files ({} bytes)",
            removed_files, removed_bytes
        );
    }
    (removed_files, removed_bytes)
}

#[cfg(test)]
mod tests {
    use super::{process_thumbnail, write_thumbnail};

    #[test]
    fn rejects_undecodable_bytes() {
        assert!(process_thumbnail(b"not an image", 64).is_err());
    }

    #[test]
    fn concurrent_cache_writes_leave_a_complete_file() {
        let dir = std::env::temp_dir().join(format!("feedmee-thumbnails-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("thumb_56.webp");

        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| write_thumbnail(&path, b"complete").unwrap());
            }
        });

        assert_eq!(std::fs::read(&path).unwrap(), b"complete".to_vec());
        let leftovers = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "tmp"))
            .count();
        assert_eq!(leftovers, 0);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
