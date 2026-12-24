use super::*;

const PNG: u32 = 0xc001;

// One red, one blue pixel as a bottom-up Windows bitmap.
fn bitmap(v5: bool) -> RawFormat {
    let mut fields = vec![
        if v5 { 124u32 } else { 40 },
        2,
        1,
        (32 << 16) | 1,
        if v5 { 3 } else { 0 },
        8,
        0,
        0,
        0,
        0,
    ];
    if v5 {
        fields.extend([0x00ff0000, 0x0000ff00, 0x000000ff, 0xff000000, 0x73524742]);
        fields.resize(31, 0);
    }
    let mut bytes: Vec<u8> = fields.into_iter().flat_map(u32::to_le_bytes).collect();
    bytes.extend([0, 0, 255, 255, 255, 0, 0, 255]);
    RawFormat {
        format: if v5 { CF_DIBV5 } else { CF_DIB },
        bytes,
    }
}

fn text(value: &str) -> RawFormat {
    RawFormat {
        format: CF_UNICODETEXT,
        bytes: value.encode_utf16().flat_map(u16::to_le_bytes).collect(),
    }
}

#[test]
fn native_bitmap_variants_match_png_without_reencoding_png() {
    let pixels = [255, 0, 0, 255, 0, 0, 255, 255];
    let png = encode_rgba_png(2, 1, &pixels).unwrap();
    let raw = RawFormat {
        format: PNG,
        bytes: png.clone(),
    };
    let allocation = raw.bytes.as_ptr();
    let Some(OsSnapshot::Image {
        png: original,
        pixel_hash: expected,
        ..
    }) = raw.decode()
    else {
        panic!("PNG")
    };
    assert_eq!(original.as_ptr(), allocation);
    assert_eq!(original, png);
    for v5 in [false, true] {
        let Some(OsSnapshot::Image {
            width,
            height,
            png,
            pixel_hash,
        }) = bitmap(v5).decode()
        else {
            panic!("DIB v5={v5}")
        };
        assert_eq!((width, height), (2, 1));
        assert_eq!(pixel_hash, expected);
        assert_eq!(
            image::load_from_memory(&png).unwrap().into_rgba8().as_raw(),
            &pixels
        );
    }
}

#[test]
fn invalid_png_falls_back_without_fetching_unused_formats() {
    let mut reads = 0;
    let result = read_first_valid(|| {
        reads += 1;
        match reads {
            1 => Ok(RawFormat {
                format: PNG,
                bytes: vec![0, 1, 2],
            }),
            2 => Ok(bitmap(false)),
            _ => panic!("unneeded extra format"),
        }
    });
    assert!(matches!(
        result,
        ReadOutcome::Ready(OsSnapshot::Image {
            width: 2,
            height: 1,
            ..
        })
    ));
    assert_eq!(reads, 2);
}

#[test]
fn changed_or_locked_clipboard_stops_format_fallback() {
    for locked in [false, true] {
        let mut reads = 0;
        let result = read_first_valid(|| {
            reads += 1;
            match reads {
                1 => Ok(RawFormat {
                    format: CF_DIB,
                    bytes: vec![0; 10],
                }),
                2 => Err(if locked {
                    ReadOutcome::Locked
                } else {
                    ReadOutcome::Empty
                }),
                _ => panic!("clipboard should not reopen"),
            }
        });
        assert!(matches!(result, ReadOutcome::Locked) == locked);
        assert_eq!(reads, 2);
    }
}

#[test]
fn text_stops_at_nul_and_respects_the_utf8_byte_limit() {
    let Some(OsSnapshot::Text(bytes)) = text("截图📋\0unused").decode() else {
        panic!("text")
    };
    assert_eq!(bytes, "截图📋".as_bytes());
    assert!(text("  \0").decode().is_none());
    assert!(
        text(&"文".repeat(MAX_CLIPBOARD_TEXT as usize / 3 + 1))
            .decode()
            .is_none()
    );
}

#[test]
fn image_size_is_checked_before_full_decode() {
    let mut raw = bitmap(false);
    raw.bytes[4..8].copy_from_slice(&8193u32.to_le_bytes());
    assert!(raw.decode().is_none());
    let png = encode_rgba_png(8193, 1, &vec![0; 8193 * 4]).unwrap();
    assert!(
        RawFormat {
            format: PNG,
            bytes: png
        }
        .decode()
        .is_none()
    );
}

#[test]
fn paste_grace_is_bounded_even_across_tick_wrap() {
    assert_eq!(grace_since(900, 900), Duration::from_millis(120));
    assert_eq!(grace_since(900, 780), Duration::ZERO);
    assert_eq!(grace_since(900, 901), Duration::ZERO);
    assert_eq!(grace_since(15, u32::MAX - 4), Duration::from_millis(100));
}
