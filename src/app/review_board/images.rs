use std::{
    collections::HashMap,
    sync::{mpsc, Arc},
    time::Duration,
};

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use image::imageops::FilterType;
use reqwest::Url;
use tokio::sync::{mpsc as tokio_mpsc, Semaphore};

const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAX_IMAGE_DIMENSION: u32 = 2048;
const MAX_CACHED_IMAGES: usize = 200;
const MAX_CONCURRENT_FETCHES: usize = 6;

pub(crate) enum ImageState<'a> {
    Loading,
    Ready(&'a TextureHandle),
    Failed,
}

enum CacheEntry {
    Loading,
    Ready(TextureHandle),
    Failed,
}

pub(crate) struct ReviewImageCache {
    entries: HashMap<String, CacheEntry>,
    req_tx: Option<tokio_mpsc::UnboundedSender<String>>,
    res_tx: mpsc::Sender<(String, Option<ColorImage>)>,
    res_rx: mpsc::Receiver<(String, Option<ColorImage>)>,
}

impl Default for ReviewImageCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ReviewImageCache {
    pub(crate) fn new() -> Self {
        let (res_tx, res_rx) = mpsc::channel();
        Self {
            entries: HashMap::new(),
            req_tx: None,
            res_tx,
            res_rx,
        }
    }

    pub(crate) fn get_or_request(&mut self, url: &str, ctx: &Context) -> ImageState<'_> {
        let trimmed = url.trim();
        if !is_allowed_image_url(trimmed) {
            return ImageState::Failed;
        }
        if !self.entries.contains_key(trimmed) {
            if self.entries.len() >= MAX_CACHED_IMAGES {
                return ImageState::Failed;
            }
            self.entries.insert(trimmed.to_owned(), CacheEntry::Loading);
            self.enqueue(trimmed.to_owned(), ctx);
        }
        match self.entries.get(trimmed) {
            Some(CacheEntry::Ready(tex)) => ImageState::Ready(tex),
            Some(CacheEntry::Loading) => ImageState::Loading,
            Some(CacheEntry::Failed) | None => ImageState::Failed,
        }
    }

    pub(crate) fn poll(&mut self, ctx: &Context) {
        let mut updated = false;
        while let Ok((url, decoded)) = self.res_rx.try_recv() {
            updated = true;
            match decoded {
                Some(color_image) => {
                    let handle = ctx.load_texture(
                        format!("review_board.img:{url}"),
                        color_image,
                        TextureOptions::LINEAR,
                    );
                    self.entries.insert(url, CacheEntry::Ready(handle));
                }
                None => {
                    self.entries.insert(url, CacheEntry::Failed);
                }
            }
        }
        if updated {
            ctx.request_repaint();
        }
    }

    fn enqueue(&mut self, url: String, ctx: &Context) {
        if self.req_tx.is_none() {
            self.req_tx = spawn_image_worker(self.res_tx.clone(), ctx.clone());
        }
        let sent = self
            .req_tx
            .as_ref()
            .is_some_and(|tx| tx.send(url.clone()).is_ok());
        if !sent {
            self.entries.insert(url, CacheEntry::Failed);
        }
    }
}

pub(crate) fn is_allowed_image_url(url: &str) -> bool {
    let Ok(parsed) = Url::parse(url) else {
        return false;
    };
    matches!(parsed.scheme(), "http" | "https") && parsed.has_host()
}

pub(crate) fn decode_image_bytes(bytes: &[u8]) -> Option<ColorImage> {
    let mut img = image::load_from_memory(bytes).ok()?;
    if img.width() == 0 || img.height() == 0 {
        return None;
    }
    if img.width() > MAX_IMAGE_DIMENSION || img.height() > MAX_IMAGE_DIMENSION {
        img = img.resize(
            MAX_IMAGE_DIMENSION,
            MAX_IMAGE_DIMENSION,
            FilterType::Triangle,
        );
    }
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

fn spawn_image_worker(
    res_tx: mpsc::Sender<(String, Option<ColorImage>)>,
    ctx: Context,
) -> Option<tokio_mpsc::UnboundedSender<String>> {
    let (req_tx, mut req_rx) = tokio_mpsc::unbounded_channel::<String>();
    let spawned = std::thread::Builder::new()
        .name("sannygit-review-images".into())
        .spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let Ok(client) = reqwest::Client::builder()
                    .user_agent("SannyGit")
                    .timeout(Duration::from_secs(20))
                    .redirect(reqwest::redirect::Policy::limited(5))
                    .build()
                else {
                    return;
                };
                let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_FETCHES));
                while let Some(url) = req_rx.recv().await {
                    let Ok(permit) = semaphore.clone().acquire_owned().await else {
                        break;
                    };
                    let client = client.clone();
                    let res_tx = res_tx.clone();
                    let ctx = ctx.clone();
                    tokio::spawn(async move {
                        let _permit = permit;
                        let decoded = fetch_and_decode(&client, &url).await;
                        let _ = res_tx.send((url, decoded));
                        ctx.request_repaint();
                    });
                }
            });
        });
    spawned.ok().map(|_| req_tx)
}

async fn fetch_and_decode(client: &reqwest::Client, url: &str) -> Option<ColorImage> {
    let mut response = client.get(url).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    if response
        .content_length()
        .is_some_and(|len| len > MAX_IMAGE_BYTES as u64)
    {
        return None;
    }
    let mut buf = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if buf.len().saturating_add(chunk.len()) > MAX_IMAGE_BYTES {
            return None;
        }
        buf.extend_from_slice(&chunk);
    }
    decode_image_bytes(&buf)
}
