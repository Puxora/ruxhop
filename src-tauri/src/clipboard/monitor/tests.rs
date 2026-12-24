use super::*;

#[test]
fn change_counter_skips_contents_at_startup_and_reenable() {
    for current in [0, 1, u32::MAX] {
        let cursor = Cursor::new(Some(current));
        assert!(!cursor.seed);
        assert!(!cursor.needs_read(Some(current)));
        assert!(cursor.needs_read(Some(current.wrapping_add(1))));
    }
    let fallback = Cursor::new(None);
    assert!(fallback.seed && fallback.needs_read(None));
}

#[test]
fn disabled_sync_never_probes_and_an_old_read_cannot_revive() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("clipboard_sync"), "off").unwrap();
    let bridge = ClipboardBridge::new(dir.path().to_owned());
    assert!(!bridge.is_enabled());
    assert!(Pending::incoming(&bridge).is_none());
    bridge.set_enabled(true).unwrap();
    let pending = Pending {
        enabled: bridge.enabled.subscribe(),
        sequence: Some(31),
    };
    assert!(pending.matches(|| Some(31)));
    bridge.set_enabled(false).unwrap();
    assert!(!pending.matches(|| panic!("disabled clipboard accessed")));
    bridge.set_enabled(true).unwrap();
    assert!(!pending.matches(|| panic!("stale read accessed clipboard")));
}

#[test]
fn fast_copy_during_debounce_retry_or_decode_rejects_stale_work() {
    let setting = watch::Sender::new(true);
    let pending = Pending {
        enabled: setting.subscribe(),
        sequence: Some(41),
    };
    assert!(pending.matches(|| Some(41)));
    assert!(!pending.matches(|| Some(42)));
    let next = Pending {
        enabled: setting.subscribe(),
        sequence: Some(42),
    };
    assert!(next.matches(|| Some(42)));
    setting.send_replace(false);
    setting.send_replace(true);
    assert!(!next.matches(|| Some(42)));
}

#[test]
fn image_deduplication_does_not_suppress_a_copy_after_text() {
    let dir = tempfile::tempdir().unwrap();
    let bridge = ClipboardBridge::new(dir.path().to_owned());
    bridge.remember_hash("png".into(), Some("pixels".into()));
    assert!(bridge.is_same_hash("png"));
    assert!(bridge.is_same_pixel_hash("pixels"));
    bridge.remember_hash("text".into(), None);
    assert!(bridge.is_same_hash("text"));
    assert!(!bridge.is_same_pixel_hash("pixels"));
}
