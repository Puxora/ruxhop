use anyhow::{Result, bail, ensure};
use std::{
    fs,
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

pub const DEFAULT_SHORTCUT: &str = "Alt+Shift+R";

pub struct ShortcutManager {
    file: PathBuf,
    current: Mutex<String>,
    registered: AtomicBool,
    paused: AtomicBool,
}

fn parse_valid_shortcut(raw: &str) -> Result<Shortcut> {
    let trimmed = raw.trim();
    ensure!(!trimmed.is_empty(), "shortcutInvalid");
    let shortcut: Shortcut = trimmed
        .parse()
        .map_err(|_| anyhow::anyhow!("shortcutInvalid"))?;
    ensure!(!shortcut.mods.is_empty(), "shortcutInvalid");
    Ok(shortcut)
}

impl ShortcutManager {
    pub fn new(dir: PathBuf) -> Self {
        let file = dir.join("shortcut");
        let saved = match fs::read_to_string(&file) {
            Ok(content) => content.trim().to_owned(),
            Err(_) => DEFAULT_SHORTCUT.to_owned(),
        };
        Self {
            file,
            current: Mutex::new(saved),
            registered: AtomicBool::new(false),
            paused: AtomicBool::new(false),
        }
    }

    pub fn current(&self) -> String {
        self.current
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn is_registered(&self) -> bool {
        self.registered.load(Ordering::SeqCst)
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub fn register_initial(&self, app: &AppHandle) {
        let value = self.current();
        if value.is_empty() {
            self.registered.store(false, Ordering::SeqCst);
            return;
        }
        if let Ok(shortcut) = parse_valid_shortcut(&value)
            && app.global_shortcut().register(shortcut).is_ok()
        {
            self.registered.store(true, Ordering::SeqCst);
        } else {
            self.registered.store(false, Ordering::SeqCst);
        }
    }

    pub fn set_paused(&self, app: &AppHandle, pause: bool) {
        let prev = self.paused.swap(pause, Ordering::SeqCst);
        if prev == pause {
            return;
        }
        let value = self.current();
        if value.is_empty() {
            return;
        }
        let Ok(shortcut) = parse_valid_shortcut(&value) else {
            return;
        };
        if pause {
            if self.registered.load(Ordering::SeqCst) {
                let _ = app.global_shortcut().unregister(shortcut);
            }
        } else if app.global_shortcut().register(shortcut).is_ok() {
            self.registered.store(true, Ordering::SeqCst);
        } else {
            self.registered.store(false, Ordering::SeqCst);
        }
    }

    pub fn update(&self, app: &AppHandle, next_raw: &str) -> Result<String> {
        let next = next_raw.trim().to_owned();
        let next_parsed = if next.is_empty() {
            None
        } else {
            Some(parse_valid_shortcut(&next)?)
        };

        let mut guard = self
            .current
            .lock()
            .map_err(|_| anyhow::anyhow!("busy"))?;
        let old = guard.clone();
        let old_parsed = if old.is_empty() {
            None
        } else {
            parse_valid_shortcut(&old).ok()
        };
        let was_registered = self.registered.load(Ordering::SeqCst);
        let was_paused = self.paused.swap(false, Ordering::SeqCst);

        // Unregister existing shortcut before attempting the new one (unless already paused).
        if !was_paused
            && was_registered
            && let Some(prev_sc) = old_parsed
        {
            let _ = app.global_shortcut().unregister(prev_sc);
        }

        if let Some(new_sc) = next_parsed {
            if app.global_shortcut().register(new_sc).is_err() {
                // Rollback to previously working shortcut if possible.
                let restored = if was_registered
                    && let Some(prev_sc) = old_parsed
                {
                    app.global_shortcut().register(prev_sc).is_ok()
                } else {
                    false
                };
                self.registered.store(restored, Ordering::SeqCst);
                bail!("shortcutConflict");
            }
            self.registered.store(true, Ordering::SeqCst);
        } else {
            self.registered.store(false, Ordering::SeqCst);
        }

        if let Err(err) = fs::write(&self.file, &next) {
            // Rollback registration if disk write fails.
            if let Some(new_sc) = next_parsed {
                let _ = app.global_shortcut().unregister(new_sc);
            }
            let restored = if was_registered
                && let Some(prev_sc) = old_parsed
            {
                app.global_shortcut().register(prev_sc).is_ok()
            } else {
                false
            };
            self.registered.store(restored, Ordering::SeqCst);
            return Err(err.into());
        }

        *guard = next.clone();
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_default_and_rejects_unmodified_keys() {
        assert!(parse_valid_shortcut(DEFAULT_SHORTCUT).is_ok());
        assert!(parse_valid_shortcut("Control+Alt+R").is_ok());
        assert!(parse_valid_shortcut("Control+Alt+Space").is_ok());
        assert!(parse_valid_shortcut("Control+Shift+F1").is_ok());
        assert!(parse_valid_shortcut("Control+Alt+ArrowUp").is_ok());
        assert!(parse_valid_shortcut("Control+Alt+BracketLeft").is_ok());
        assert!(parse_valid_shortcut("Super+Shift+1").is_ok());
        assert!(parse_valid_shortcut("KeyR").is_err());
        assert!(parse_valid_shortcut("R").is_err());
        assert!(parse_valid_shortcut("").is_err());
        assert!(parse_valid_shortcut("Invalid+Key").is_err());
    }
}
