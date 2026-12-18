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
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MAX_HISTORY_IMAGE_FILE: u64 = 25 * 1024 * 1024;

pub struct ClipboardBridge {
    dir: PathBuf,
    enabled: AtomicBool,
    last_hash: Mutex<Option<String>>,
    last_pixel_hash: Mutex<Option<String>>,
    suppressed_seq: AtomicU32,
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

#[cfg(not(windows))]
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
fn dib_to_bmp(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 {
        return None;
    }
    let header_size = u32::from_le_bytes(dib[0..4].try_into().ok()?);
    if (header_size as usize) < 40 || (header_size as usize) > dib.len() {
        return None;
    }
    let bit_count = u16::from_le_bytes(dib[14..16].try_into().ok()?);
    let compression = u32::from_le_bytes(dib[16..20].try_into().ok()?);
    let clr_used = u32::from_le_bytes(dib[32..36].try_into().ok()?);

    let color_table_bytes: u32 = if clr_used > 0 {
        clr_used.saturating_mul(4)
    } else if bit_count <= 8 {
        (1u32 << bit_count).saturating_mul(4)
    } else if header_size == 40 && compression == 3 {
        // BITMAPINFOHEADER (40 bytes) + BI_BITFIELDS (3): 3 DWORD color masks follow header.
        12
    } else {
        0
    };

    let pixel_offset = 14u32
        .checked_add(header_size)?
        .checked_add(color_table_bytes)?;
    let file_size = 14u32.checked_add(u32::try_from(dib.len()).ok()?)?;

    let mut bmp = Vec::with_capacity(14 + dib.len());
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&pixel_offset.to_le_bytes());
    bmp.extend_from_slice(dib);
    Some(bmp)
}

#[cfg(windows)]
fn read_os_clipboard() -> ReadOutcome {
    use std::{ffi::OsStr, iter::once, os::windows::ffi::OsStrExt, ptr, slice};
    use windows_sys::Win32::System::{
        DataExchange::{
            CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
            RegisterClipboardFormatW,
        },
        Memory::{GlobalLock, GlobalSize, GlobalUnlock},
    };

    const CF_DIB: u32 = 8;
    const CF_UNICODETEXT: u32 = 13;
    const CF_DIBV5: u32 = 17;

    struct OpenGuard;
    impl Drop for OpenGuard {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }

    fn read_format_bytes(fmt: u32) -> Option<Vec<u8>> {
        if fmt == 0 || unsafe { IsClipboardFormatAvailable(fmt) } == 0 {
            return None;
        }
        let handle = unsafe { GetClipboardData(fmt) };
        if handle.is_null() {
            return None;
        }
        let size = unsafe { GlobalSize(handle) };
        if size == 0 || size as u64 > MAX_CLIPBOARD_IMAGE * 4 {
            return None;
        }
        let ptr = unsafe { GlobalLock(handle) };
        if ptr.is_null() {
            return None;
        }
        let bytes = unsafe { slice::from_raw_parts(ptr as *const u8, size).to_vec() };
        unsafe {
            GlobalUnlock(handle);
        }
        Some(bytes)
    }

    fn registered_format(name: &str) -> u32 {
        let wide: Vec<u16> = OsStr::new(name).encode_wide().chain(once(0)).collect();
        unsafe { RegisterClipboardFormatW(wide.as_ptr()) }
    }

    if unsafe { OpenClipboard(ptr::null_mut()) } == 0 {
        return ReadOutcome::Locked;
    }
    let _guard = OpenGuard;

    // 1. Registered PNG format (used by WeChat, Feishu, Snipping Tool, Chromium, Snipaste)
    for fmt_name in ["PNG", "image/png"] {
        if let Some(raw_png) = read_format_bytes(registered_format(fmt_name))
            && raw_png.len() as u64 <= MAX_CLIPBOARD_IMAGE
            && let Ok(img) = image::load_from_memory_with_format(&raw_png, ImageFormat::Png)
        {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            if w > 0 && h > 0 && w <= 8192 && h <= 8192 {
                let pixel_hash = rgb_pixel_hash(w, h, &rgba);
                return ReadOutcome::Ready(OsSnapshot::Image {
                    width: w,
                    height: h,
                    png: raw_png,
                    pixel_hash,
                });
            }
        }
    }

    // 2. CF_DIBV5 / CF_DIB (Windows auto-synthesizes CF_DIB from CF_BITMAP too!)
    for dib_fmt in [CF_DIBV5, CF_DIB] {
        if let Some(dib) = read_format_bytes(dib_fmt)
            && let Some(bmp) = dib_to_bmp(&dib)
            && let Ok(img) = image::load_from_memory_with_format(&bmp, ImageFormat::Bmp)
        {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            if w > 0 && h > 0 && w <= 8192 && h <= 8192 {
                let raw_rgba = rgba.into_raw();
                let pixel_hash = rgb_pixel_hash(w, h, &raw_rgba);
                if let Ok(png) = encode_rgba_png(w, h, &raw_rgba) {
                    return ReadOutcome::Ready(OsSnapshot::Image {
                        width: w,
                        height: h,
                        png,
                        pixel_hash,
                    });
                }
            }
        }
    }

    // 3. Unicode plain text
    if let Some(raw_utf16) = read_format_bytes(CF_UNICODETEXT) {
        let units: Vec<u16> = raw_utf16
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&unit| u16::from_le_bytes(unit))
            .take_while(|&u| u != 0)
            .collect();
        let text = String::from_utf16_lossy(&units);
        let bytes = text.as_bytes();
        if !text.trim().is_empty() && bytes.len() as u64 <= MAX_CLIPBOARD_TEXT {
            return ReadOutcome::Ready(OsSnapshot::Text(bytes.to_vec()));
        }
    }

    ReadOutcome::Empty
}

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

fn write_os_clipboard(kind: &str, data: &[u8]) -> Result<Option<String>> {
    let mut cb = Clipboard::new().map_err(|_| anyhow::anyhow!("save"))?;
    if kind == "text/plain" {
        let text = std::str::from_utf8(data).map_err(|_| anyhow::anyhow!("invalid"))?;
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
            enabled: AtomicBool::new(enabled),
            last_hash: Mutex::new(None),
            last_pixel_hash: Mutex::new(None),
            suppressed_seq: AtomicU32::new(0),
        })
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn set_enabled(&self, value: bool) -> Result<()> {
        fs::write(
            self.dir.join("clipboard_sync"),
            if value { "on" } else { "off" },
        )?;
        self.enabled.store(value, Ordering::Relaxed);
        Ok(())
    }

    pub fn remember_hash(&self, hash: String, pixel_hash: Option<String>) {
        if let Ok(mut guard) = self.last_hash.lock() {
            *guard = Some(hash);
        }
        if let Some(ph) = pixel_hash
            && let Ok(mut guard) = self.last_pixel_hash.lock()
        {
            *guard = Some(ph);
        }
    }

    fn is_same_hash(&self, hash: &str) -> bool {
        self.last_hash
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .is_some_and(|prev| prev == hash)
    }

    fn is_same_pixel_hash(&self, pixel_hash: &str) -> bool {
        self.last_pixel_hash
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .is_some_and(|prev| prev == pixel_hash)
    }

    pub async fn apply_to_os(
        self: &Arc<Self>,
        kind: String,
        data: Vec<u8>,
        hash: String,
    ) -> Result<()> {
        self.remember_hash(hash.clone(), None);
        let bridge = self.clone();
        let pixel_hash = tokio::task::spawn_blocking(move || {
            let res = write_os_clipboard(&kind, &data);
            if res.is_ok()
                && let Some(seq) = os_clipboard_seq()
            {
                bridge.suppressed_seq.store(seq, Ordering::SeqCst);
            }
            res
        })
        .await??;
        self.remember_hash(hash, pixel_hash);
        Ok(())
    }

    pub async fn apply_image_file_to_os(self: &Arc<Self>, path: PathBuf) -> Result<()> {
        let bridge = self.clone();
        let (file_hash, pixel_hash) = tokio::task::spawn_blocking(move || -> Result<(String, String)> {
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
            ensure!(width > 0 && height > 0 && width <= 8192 && height <= 8192, "limit");
            let rgba = decoded.into_raw();
            let pixel_hash = rgb_pixel_hash(width, height, &rgba);
            bridge.remember_hash(file_hash.clone(), Some(pixel_hash.clone()));
            let mut cb = Clipboard::new().map_err(|_| anyhow::anyhow!("save"))?;
            cb.set_image(ImageData {
                width: width as usize,
                height: height as usize,
                bytes: Cow::Owned(rgba),
            })
            .map_err(|_| anyhow::anyhow!("save"))?;
            if let Some(seq) = os_clipboard_seq() {
                bridge.suppressed_seq.store(seq, Ordering::SeqCst);
            }
            Ok((file_hash, pixel_hash))
        })
        .await??;
        self.remember_hash(file_hash, Some(pixel_hash));
        Ok(())
    }

    pub fn spawn_incoming_listener(self: &Arc<Self>, engine: Arc<Engine>) {
        let bridge = self.clone();
        let mut rx = engine.subscribe_clipboard();
        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(ev) => {
                        if !bridge.is_enabled() {
                            continue;
                        }
                        if bridge.is_same_hash(&ev.hash) {
                            continue;
                        }
                        let _ = bridge.apply_to_os(ev.kind, ev.data, ev.hash).await;
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
    }

    pub fn spawn_os_watcher(
        self: &Arc<Self>,
        engine_slot: Arc<tokio::sync::RwLock<Arc<Engine>>>,
    ) {
        let bridge = self.clone();
        tokio::spawn(async move {
            let mut last_seq = os_clipboard_seq();
            // Seed initial clipboard fingerprint so startup never broadcasts stale clipboard data.
            if let Ok(ReadOutcome::Ready(snap)) =
                tokio::task::spawn_blocking(read_os_clipboard).await
            {
                match snap {
                    OsSnapshot::Text(bytes) => {
                        bridge.remember_hash(sha256_hex(&bytes), None);
                    }
                    OsSnapshot::Image { pixel_hash, .. } => {
                        bridge.remember_hash(String::new(), Some(pixel_hash));
                    }
                }
            }

            loop {
                tokio::time::sleep(Duration::from_millis(420)).await;
                if !bridge.is_enabled() {
                    last_seq = os_clipboard_seq();
                    continue;
                }
                let seq = os_clipboard_seq();
                if seq.is_some() && seq == last_seq {
                    continue;
                }
                if let Some(s) = seq
                    && s != 0
                    && s == bridge.suppressed_seq.load(Ordering::SeqCst)
                {
                    last_seq = seq;
                    continue;
                }

                // Debounce rapid consecutive copies/screenshots (~350ms settle window).
                tokio::time::sleep(Duration::from_millis(350)).await;
                let settled_seq = os_clipboard_seq();
                if settled_seq != seq {
                    continue;
                }
                if let Some(s) = settled_seq
                    && s != 0
                    && s == bridge.suppressed_seq.load(Ordering::SeqCst)
                {
                    last_seq = settled_seq;
                    continue;
                }

                // Retry up to 5 times when screenshot tools briefly hold the OS clipboard lock.
                let mut snapshot = None;
                for attempt in 0..5u8 {
                    match tokio::task::spawn_blocking(read_os_clipboard).await {
                        Ok(ReadOutcome::Ready(snap)) => {
                            snapshot = Some(snap);
                            break;
                        }
                        Ok(ReadOutcome::Locked) if attempt < 4 => {
                            tokio::time::sleep(Duration::from_millis(220)).await;
                        }
                        _ => break,
                    }
                }
                last_seq = settled_seq;

                let Some(snap) = snapshot else {
                    continue;
                };

                match snap {
                    OsSnapshot::Text(bytes) => {
                        let hash = sha256_hex(&bytes);
                        if bridge.is_same_hash(&hash) {
                            continue;
                        }
                        bridge.remember_hash(hash, None);
                        let engine = engine_slot.read().await.clone();
                        let _ = engine.broadcast_clipboard("text/plain", bytes, None, None, None);
                    }
                    OsSnapshot::Image {
                        width,
                        height,
                        png,
                        pixel_hash,
                    } => {
                        if bridge.is_same_pixel_hash(&pixel_hash) {
                            continue;
                        }
                        let png_hash = sha256_hex(&png);
                        bridge.remember_hash(png_hash, Some(pixel_hash.clone()));
                        let engine = engine_slot.read().await.clone();
                        let _ = engine.broadcast_clipboard(
                            "image/png",
                            png,
                            Some(width),
                            Some(height),
                            Some(pixel_hash),
                        );
                    }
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
