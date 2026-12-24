//! Keep the Win32 clipboard open only while copying a single native format.
//! Parsing malformed data and falling back to other formats must not hold up a paste.
use super::{
    MAX_CLIPBOARD_IMAGE, MAX_CLIPBOARD_TEXT, OsSnapshot, ReadOutcome, encode_rgba_png,
    rgb_pixel_hash,
};
use image::{DynamicImage, ImageDecoder, codecs::bmp::BmpDecoder, codecs::png::PngDecoder};
use std::{io::Cursor, ptr, slice, sync::OnceLock, time::Duration};
use windows_sys::Win32::System::{
    DataExchange::{
        CloseClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardSequenceNumber,
        IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
    },
    Memory::{GlobalLock, GlobalSize, GlobalUnlock},
    SystemInformation::GetTickCount,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;
const CF_DIBV5: u32 = 17;

fn png_formats() -> [u32; 2] {
    static PNG: OnceLock<[u32; 2]> = OnceLock::new();
    *PNG.get_or_init(|| unsafe {
        [
            RegisterClipboardFormatW(windows_sys::w!("PNG")),
            RegisterClipboardFormatW(windows_sys::w!("image/png")),
        ]
    })
}

// Give a foreground paste a short head start. Only the last event time is
// queried, once per changed image. Continuous input cannot starve syncing.
pub(super) fn paste_grace() -> Duration {
    if ![CF_DIB, CF_DIBV5]
        .into_iter()
        .chain(png_formats())
        .any(available)
    {
        return Duration::ZERO;
    }
    let mut input = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    if unsafe { GetLastInputInfo(&mut input) } == 0 {
        return Duration::ZERO;
    }
    grace_since(unsafe { GetTickCount() }, input.dwTime)
}

fn grace_since(now: u32, last: u32) -> Duration {
    Duration::from_millis(120).saturating_sub(Duration::from_millis(now.wrapping_sub(last).into()))
}

fn available(format: u32) -> bool {
    format != 0 && unsafe { IsClipboardFormatAvailable(format) } != 0
}

struct OpenGuard;

impl Drop for OpenGuard {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

impl OpenGuard {
    fn open() -> Option<Self> {
        if unsafe { OpenClipboard(ptr::null_mut()) } == 0 {
            return None;
        }
        Some(Self)
    }

    fn copy(&self, format: u32) -> Option<Vec<u8>> {
        if !available(format) {
            return None;
        }
        let handle = unsafe { GetClipboardData(format) };
        if handle.is_null() {
            return None;
        }
        let mut size = unsafe { GlobalSize(handle) };
        if format == CF_UNICODETEXT {
            // Some producers pad the allocation. One extra UTF-16 unit lets
            // the decoder reject an over-limit string without truncating it.
            size = size.min((MAX_CLIPBOARD_TEXT as usize + 1) * 2);
        }
        let limit = match format {
            CF_DIB | CF_DIBV5 => MAX_CLIPBOARD_IMAGE * 4,
            _ => MAX_CLIPBOARD_IMAGE,
        };
        if size == 0 || size as u64 > limit {
            return None;
        }
        let data = unsafe { GlobalLock(handle) };
        if data.is_null() {
            return None;
        }
        // The system owns this HGLOBAL. Only the owned copy may outlive CloseClipboard.
        let bytes = unsafe { slice::from_raw_parts(data.cast::<u8>(), size) }.to_vec();
        unsafe { GlobalUnlock(handle) };
        Some(bytes)
    }

    fn bitmap_formats(&self) -> [u32; 2] {
        if !available(CF_DIB) {
            return [CF_DIBV5, CF_DIB];
        }
        // Windows enumerates the original bitmap before any synthesized variants.
        // Asking for DIBV5 first on a DIB-only screenshot can convert it under the lock.
        let mut format = 0;
        loop {
            format = unsafe { EnumClipboardFormats(format) };
            match format {
                CF_DIB => return [CF_DIB, CF_DIBV5],
                CF_DIBV5 | 0 => return [CF_DIBV5, CF_DIB],
                _ => {}
            }
        }
    }
}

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
        clr_used.checked_mul(4)?
    } else if bit_count <= 8 {
        (1u32 << bit_count).saturating_mul(4)
    } else {
        0
    };

    // V4/V5 embed masks in the header. Only the 40-byte BITMAPINFOHEADER
    // stores its BI_BITFIELDS masks between the header and the palette.
    let masks = if header_size == 40 && compression == 3 {
        12
    } else {
        0
    };
    let pixel_offset = 14u32
        .checked_add(header_size)?
        .checked_add(masks)?
        .checked_add(color_table_bytes)?;
    let file_size = 14u32.checked_add(u32::try_from(dib.len()).ok()?)?;

    if pixel_offset >= file_size {
        return None;
    }
    let mut bmp = Vec::with_capacity(14 + dib.len());
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&pixel_offset.to_le_bytes());
    bmp.extend_from_slice(dib);
    Some(bmp)
}

struct RawFormat {
    format: u32,
    bytes: Vec<u8>,
}

impl RawFormat {
    fn decode(self) -> Option<OsSnapshot> {
        let Self { format, bytes } = self;
        if format == CF_UNICODETEXT {
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|unit| u16::from_le_bytes(*unit))
                .take_while(|&u| u != 0)
                .collect();
            let text = String::from_utf16_lossy(&units);
            return (!text.trim().is_empty() && text.len() as u64 <= MAX_CLIPBOARD_TEXT)
                .then(|| OsSnapshot::Text(text.into_bytes()));
        }

        let is_bitmap = matches!(format, CF_DIB | CF_DIBV5);
        let image = if is_bitmap {
            // Give the decoder the explicit pixel offset, including for DIBV5.
            let bmp = dib_to_bmp(&bytes)?;
            decode_image(BmpDecoder::new(Cursor::new(bmp)).ok()?)?
        } else {
            decode_image(PngDecoder::new(Cursor::new(bytes.as_slice())).ok()?)?
        };
        let rgba = image.into_rgba8();
        let (width, height) = rgba.dimensions();
        let png = if is_bitmap {
            encode_rgba_png(width, height, &rgba).ok()?
        } else {
            bytes
        };
        Some(OsSnapshot::Image {
            width,
            height,
            png,
            pixel_hash: rgb_pixel_hash(width, height, &rgba),
        })
    }
}

fn decode_image(decoder: impl ImageDecoder) -> Option<DynamicImage> {
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return None;
    }
    DynamicImage::from_decoder(decoder).ok()
}

struct Formats {
    remaining: [u32; 5],
    index: usize,
    sequence: u32,
}

impl Formats {
    fn capture(&mut self) -> Result<RawFormat, ReadOutcome> {
        let open = OpenGuard::open().ok_or(ReadOutcome::Locked)?;
        // If the preferred format couldn't be decoded, try the next format
        // only if it still belongs to the same copy.
        if unsafe { GetClipboardSequenceNumber() } != self.sequence {
            return Err(ReadOutcome::Empty);
        }
        while self.index < self.remaining.len() {
            if self.index == 2 {
                [self.remaining[2], self.remaining[3]] = open.bitmap_formats();
            }
            let format = self.remaining[self.index];
            self.index += 1;
            if let Some(bytes) = open.copy(format) {
                return Ok(RawFormat { format, bytes });
            }
        }
        Err(ReadOutcome::Empty)
    }
}

fn read_first_valid(mut capture: impl FnMut() -> Result<RawFormat, ReadOutcome>) -> ReadOutcome {
    loop {
        // No clipboard guard or borrowed handle can reach the decoder.
        let raw = match capture() {
            Ok(raw) => raw,
            Err(outcome) => return outcome,
        };
        if let Some(snapshot) = raw.decode() {
            return ReadOutcome::Ready(snapshot);
        }
    }
}

pub(super) fn read_os_clipboard() -> ReadOutcome {
    let [png, mime_png] = png_formats();
    let mut formats = Formats {
        remaining: [png, mime_png, CF_DIBV5, CF_DIB, CF_UNICODETEXT],
        index: 0,
        sequence: unsafe { GetClipboardSequenceNumber() },
    };
    read_first_valid(|| formats.capture())
}

#[cfg(test)]
mod tests;
