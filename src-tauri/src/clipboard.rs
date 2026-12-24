use anyhow::{Context, Result, ensure};
use arboard::{Clipboard, ImageData};
use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use image::{ColorType, ImageEncoder, ImageFormat, ImageReader, codecs::png::PngEncoder};
use ruxhop_core::Engine;
use ruxhop_core::clipboard::{MAX_CLIPBOARD_IMAGE, MAX_CLIPBOARD_TEXT};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::watch;

mod monitor;
use monitor::Pending;

const MAX_HISTORY_IMAGE_FILE: u64 = 25 * 1024 * 1024;

pub struct ClipboardBridge {
    dir: PathBuf,
    enabled: watch::Sender<bool>,
    last: Mutex<Fingerprint>,
    suppressed_seq: AtomicU32,
}

#[derive(Default)]
struct Fingerprint {
    hash: String,
    pixels: Option<String>,
}

enum OsSnapshot {
    Text(Vec<u8>),
    Image {
        width: u32,
        height: u32,
        png: Vec<u8>,
        pixel_hash: String,
    },
}

enum ReadOutcome {
    Ready(OsSnapshot),
    Empty,
    Locked,
}

#[cfg(windows)]
fn os_clipboard_seq() -> Option<u32> {
    use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
    Some(unsafe { GetClipboardSequenceNumber() })
}

#[cfg(target_os = "macos")]
fn os_clipboard_seq() -> Option<u32> {
    // Read the change counter without fetching TIFF data or triggering a paste.
    Some(objc2::rc::autoreleasepool(|_| {
        objc2_app_kit::NSPasteboard::generalPasteboard().changeCount() as u32
    }))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn os_clipboard_seq() -> Option<u32> {
    None
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// Computes an encoder- and alpha-invariant RGB pixel fingerprint so re-encoding the same
/// screenshot across PNG/DIB never produces an echo loop or duplicate history entry.
pub fn rgb_pixel_hash(width: u32, height: u32, rgba: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(width.to_be_bytes());
    hasher.update(height.to_be_bytes());
    for px in rgba.as_chunks::<4>().0 {
        hasher.update(&px[..3]);
    }
    hex::encode(hasher.finalize())
}

fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let encoder = PngEncoder::new(&mut out);
    encoder.write_image(rgba, width, height, ColorType::Rgba8.into())?;
    ensure!(out.len() as u64 <= MAX_CLIPBOARD_IMAGE, "limit");
    Ok(out)
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::read_os_clipboard;

#[cfg(not(windows))]
fn read_os_clipboard() -> ReadOutcome {
    let Ok(mut cb) = Clipboard::new() else {
        return ReadOutcome::Locked;
    };
    if let Ok(img) = cb.get_image()
        && let (Ok(w), Ok(h)) = (u32::try_from(img.width), u32::try_from(img.height))
        && w > 0
        && h > 0
        && w <= 8192
        && h <= 8192
    {
        let rgba = img.bytes.into_owned();
        let pixel_hash = rgb_pixel_hash(w, h, &rgba);
        if let Ok(png) = encode_rgba_png(w, h, &rgba) {
            return ReadOutcome::Ready(OsSnapshot::Image {
                width: w,
                height: h,
                png,
                pixel_hash,
            });
        }
    }
    if let Ok(text) = cb.get_text() {
        let bytes = text.as_bytes();
        if !text.trim().is_empty() && bytes.len() as u64 <= MAX_CLIPBOARD_TEXT {
            return ReadOutcome::Ready(OsSnapshot::Text(bytes.to_vec()));
        }
    }
    ReadOutcome::Empty
}

fn write_os_clipboard(
    kind: &str,
    data: &[u8],
    pending: Option<&Pending>,
) -> Result<Option<String>> {
    let mut cb = Clipboard::new().map_err(|_| anyhow::anyhow!("save"))?;
    if kind == "text/plain" {
        let text = std::str::from_utf8(data).map_err(|_| anyhow::anyhow!("invalid"))?;
        ensure!(pending.is_none_or(Pending::current), "cancelled");
        cb.set_text(text.to_owned())
            .map_err(|_| anyhow::anyhow!("save"))?;
        return Ok(None);
    }
    if kind == "image/png" {
        let decoded = image::load_from_memory_with_format(data, ImageFormat::Png)
            .map_err(|_| anyhow::anyhow!("file"))?
            .to_rgba8();
        let (width, height) = decoded.dimensions();
        let raw = decoded.into_raw();
        let pixel_hash = rgb_pixel_hash(width, height, &raw);
        let img = ImageData {
            width: width as usize,
            height: height as usize,
            bytes: Cow::Owned(raw),
        };
        ensure!(pending.is_none_or(Pending::current), "cancelled");
        cb.set_image(img).map_err(|_| anyhow::anyhow!("save"))?;
        return Ok(Some(pixel_hash));
    }
    anyhow::bail!("invalid")
}

impl ClipboardBridge {
    pub fn new(dir: PathBuf) -> Arc<Self> {
        let enabled = fs::read_to_string(dir.join("clipboard_sync"))
            .map(|s| s.trim() != "off")
            .unwrap_or(true);
        Arc::new(Self {
            dir,
            enabled: watch::Sender::new(enabled),
            last: Mutex::default(),
            suppressed_seq: AtomicU32::new(0),
        })
    }

    pub fn is_enabled(&self) -> bool {
        *self.enabled.borrow()
    }

    pub fn set_enabled(&self, value: bool) -> Result<()> {
        fs::write(
            self.dir.join("clipboard_sync"),
            if value { "on" } else { "off" },
        )?;
        if self.is_enabled() != value {
            self.enabled.send_replace(value);
        }
        Ok(())
    }

    pub fn remember_hash(&self, hash: String, pixel_hash: Option<String>) {
        *self.last.lock().unwrap_or_else(|p| p.into_inner()) = Fingerprint {
            hash,
            pixels: pixel_hash,
        };
    }

    fn is_same_hash(&self, hash: &str) -> bool {
        self.last.lock().unwrap_or_else(|p| p.into_inner()).hash == hash
    }

    fn is_same_pixel_hash(&self, pixel_hash: &str) -> bool {
        self.last
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .pixels
            .as_deref()
            == Some(pixel_hash)
    }

    fn remember_write(&self, hash: String, pixels: Option<String>) {
        if let Some(seq) = os_clipboard_seq() {
            self.suppressed_seq.store(seq, Ordering::SeqCst);
        }
        self.remember_hash(hash, pixels);
    }

    pub async fn apply_to_os(
        self: &Arc<Self>,
        kind: String,
        data: Vec<u8>,
        hash: String,
    ) -> Result<()> {
        self.write_to_os(kind, data, hash, None).await
    }

    async fn write_to_os(
        self: &Arc<Self>,
        kind: String,
        data: Vec<u8>,
        hash: String,
        pending: Option<Pending>,
    ) -> Result<()> {
        let bridge = self.clone();
        tokio::task::spawn_blocking(move || {
            ensure!(pending.as_ref().is_none_or(Pending::current), "cancelled");
            let pixel_hash = write_os_clipboard(&kind, &data, pending.as_ref())?;
            bridge.remember_write(hash, pixel_hash);
            Ok(())
        })
        .await?
    }

    pub async fn apply_image_file_to_os(self: &Arc<Self>, path: PathBuf) -> Result<()> {
        let bridge = self.clone();
        tokio::task::spawn_blocking(move || -> Result<()> {
            let meta = fs::metadata(&path).map_err(|_| anyhow::anyhow!("missing"))?;
            ensure!(meta.is_file(), "missing");
            ensure!(meta.len() <= MAX_HISTORY_IMAGE_FILE, "limit");
            let raw_bytes = fs::read(&path).map_err(|_| anyhow::anyhow!("missing"))?;
            let file_hash = sha256_hex(&raw_bytes);
            let reader = ImageReader::new(std::io::Cursor::new(&raw_bytes))
                .with_guessed_format()
                .map_err(|_| anyhow::anyhow!("file"))?;
            let decoded = reader
                .decode()
                .map_err(|_| anyhow::anyhow!("file"))?
                .to_rgba8();
            let (width, height) = decoded.dimensions();
            ensure!(
                width > 0 && height > 0 && width <= 8192 && height <= 8192,
                "limit"
            );
            let rgba = decoded.into_raw();
            let pixel_hash = rgb_pixel_hash(width, height, &rgba);
            let mut cb = Clipboard::new().map_err(|_| anyhow::anyhow!("save"))?;
            cb.set_image(ImageData {
                width: width as usize,
                height: height as usize,
                bytes: Cow::Owned(rgba),
            })
            .map_err(|_| anyhow::anyhow!("save"))?;
            bridge.remember_write(file_hash, Some(pixel_hash));
            Ok(())
        })
        .await?
    }

    pub fn spawn_incoming_listener(self: &Arc<Self>, engine: Arc<Engine>) {
        let bridge = self.clone();
        let mut rx = engine.subscribe_clipboard();
        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(ev) => {
                        if bridge.is_same_hash(&ev.hash) {
                            continue;
                        }
                        if let Some(pending) = Pending::incoming(&bridge) {
                            let _ = bridge
                                .write_to_os(ev.kind, ev.data, ev.hash, Some(pending))
                                .await;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
    }
}

pub fn encode_png_data_url(bytes: &[u8]) -> String {
    format!("data:image/png;base64,{}", B64.encode(bytes))
}

pub fn decode_png_with_meta(raw: &str) -> Result<(Vec<u8>, u32, u32, String)> {
    let trimmed = raw.trim();
    let payload = trimmed
        .strip_prefix("data:image/png;base64,")
        .or_else(|| trimmed.split_once("base64,").map(|(_, b)| b))
        .unwrap_or(trimmed);
    let bytes = B64.decode(payload).context("invalid")?;
    ensure!(
        !bytes.is_empty() && bytes.len() as u64 <= MAX_CLIPBOARD_IMAGE,
        "limit"
    );
    ensure!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "file");
    let decoded = image::load_from_memory_with_format(&bytes, ImageFormat::Png)
        .map_err(|_| anyhow::anyhow!("file"))?
        .to_rgba8();
    let (w, h) = decoded.dimensions();
    let pixel_hash = rgb_pixel_hash(w, h, &decoded);
    Ok((bytes, w, h, pixel_hash))
}

pub fn save_png_to_inbox(inbox: &Path, bytes: &[u8]) -> Result<PathBuf> {
    fs::create_dir_all(inbox)?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    for n in 0..1000u32 {
        let name = if n == 0 {
            format!("Clipboard-{ts}.png")
        } else {
            format!("Clipboard-{ts}-{n}.png")
        };
        let target = inbox.join(name);
        if !target.exists() {
            fs::write(&target, bytes)?;
            return Ok(target);
        }
    }
    anyhow::bail!("limit")
}
