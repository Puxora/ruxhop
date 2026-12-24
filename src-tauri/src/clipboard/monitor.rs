use super::{
    ClipboardBridge, Engine, OsSnapshot, ReadOutcome, os_clipboard_seq, read_os_clipboard,
    sha256_hex,
};
use std::sync::{Arc, atomic::Ordering};
use tokio::{
    sync::{RwLock, watch},
    time::{Duration, sleep},
};

const POLL: Duration = Duration::from_millis(420);
const SETTLE: Duration = Duration::from_millis(350);
const RETRY: Duration = Duration::from_millis(220);

#[cfg(test)]
mod tests;

/// A pending read or automatic write is valid for one enable cycle and one
/// clipboard revision. Re-enabling sync cannot revive an earlier operation.
#[derive(Clone)]
pub(super) struct Pending {
    enabled: watch::Receiver<bool>,
    sequence: Option<u32>,
}

impl Pending {
    pub(super) fn current(&self) -> bool {
        self.matches(os_clipboard_seq)
    }

    fn publishable(&self, bridge: &ClipboardBridge) -> bool {
        self.current()
            && !self
                .sequence
                .is_some_and(|seq| seq != 0 && seq == bridge.suppressed_seq.load(Ordering::SeqCst))
    }

    fn matches(&self, sequence: impl FnOnce() -> Option<u32>) -> bool {
        !self.enabled.has_changed().unwrap_or(true)
            && *self.enabled.borrow()
            && self.sequence == sequence()
    }

    pub(super) fn incoming(bridge: &ClipboardBridge) -> Option<Self> {
        let enabled = bridge.enabled.subscribe();
        if !*enabled.borrow() {
            return None;
        }
        Some(Self {
            enabled,
            sequence: os_clipboard_seq(),
        })
    }

    async fn read(&self) -> ReadOutcome {
        #[cfg(windows)]
        {
            let grace = super::windows::paste_grace();
            if !grace.is_zero() {
                sleep(grace).await;
            }
        }
        for attempt in 0..5 {
            let pending = self.clone();
            let read = tokio::task::spawn_blocking(move || {
                if pending.current() {
                    read_os_clipboard()
                } else {
                    ReadOutcome::Empty
                }
            })
            .await;
            match read {
                Ok(ReadOutcome::Locked) if attempt < 4 && self.current() => sleep(RETRY).await,
                Ok(result) => return result,
                Err(_) => return ReadOutcome::Locked,
            }
        }
        ReadOutcome::Locked
    }
}

struct Cursor {
    last: Option<u32>,
    seed: bool,
}

impl Cursor {
    fn new(sequence: Option<u32>) -> Self {
        // Only platforms without a change counter need a startup fingerprint.
        Self {
            last: sequence,
            seed: sequence.is_none(),
        }
    }

    fn needs_read(&self, sequence: Option<u32>) -> bool {
        sequence.is_none() || self.last != sequence
    }
}

impl ClipboardBridge {
    pub fn spawn_os_watcher(self: &Arc<Self>, engine_slot: Arc<RwLock<Arc<Engine>>>) {
        let bridge = self.clone();
        let mut enabled = self.enabled.subscribe();
        tokio::spawn(async move {
            loop {
                if enabled.wait_for(|on| *on).await.is_err() {
                    return;
                }
                let session = enabled.clone();
                tokio::select! {
                    biased;
                    _ = enabled.changed() => {},
                    _ = bridge.watch_changes(&engine_slot, &session) => return,
                }
            }
        });
    }

    async fn watch_changes(&self, engines: &RwLock<Arc<Engine>>, enabled: &watch::Receiver<bool>) {
        let mut cursor = Cursor::new(os_clipboard_seq());
        loop {
            sleep(POLL).await;
            let sequence = os_clipboard_seq();
            if !cursor.needs_read(sequence) {
                continue;
            }
            let pending = Pending {
                enabled: enabled.clone(),
                sequence,
            };
            if !pending.publishable(self) {
                cursor.last = sequence;
                continue;
            }
            if !cursor.seed {
                sleep(SETTLE).await;
            }
            if !pending.publishable(self) {
                continue;
            }
            let result = pending.read().await;
            if matches!(result, ReadOutcome::Locked) {
                // Don't consume a revision while its owner is still rendering it.
                continue;
            }
            let engine = engines.read().await.clone();
            if !pending.publishable(self) {
                continue;
            }
            cursor.last = sequence;
            let seed = std::mem::take(&mut cursor.seed);
            match result {
                ReadOutcome::Ready(OsSnapshot::Text(bytes)) => {
                    let hash = sha256_hex(&bytes);
                    if self.is_same_hash(&hash) {
                        continue;
                    }
                    self.remember_hash(hash, None);
                    if !seed {
                        let _ = engine.broadcast_clipboard("text/plain", bytes, None, None, None);
                    }
                }
                ReadOutcome::Ready(OsSnapshot::Image {
                    width,
                    height,
                    png,
                    pixel_hash,
                }) => {
                    if self.is_same_pixel_hash(&pixel_hash) {
                        continue;
                    }
                    let hash = sha256_hex(&png);
                    if !pending.publishable(self) {
                        continue;
                    }
                    self.remember_hash(hash, Some(pixel_hash.clone()));
                    if !seed {
                        let _ = engine.broadcast_clipboard(
                            "image/png",
                            png,
                            Some(width),
                            Some(height),
                            Some(pixel_hash),
                        );
                    }
                }
                ReadOutcome::Empty | ReadOutcome::Locked => {}
            }
        }
    }
}
