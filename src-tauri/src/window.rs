use serde_json::Value;
use std::collections::HashSet;
use tauri::{AppHandle, Manager};

enum WakeReason {
    Activate,
    IncomingTransfer,
}

impl WakeReason {
    fn should_show(&self, visible: bool, minimized: bool) -> bool {
        matches!(self, Self::Activate) || !visible || minimized
    }
}

pub fn focus(app: &AppHandle) {
    show_main_window(app, WakeReason::Activate);
}

fn should_hide_on_toggle(visible: bool, minimized: bool, focused: bool) -> bool {
    visible && !minimized && focused
}

pub fn toggle(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(w) = handle.get_webview_window("main") else {
            return;
        };
        let visible = w.is_visible().unwrap_or(false);
        let minimized = w.is_minimized().unwrap_or(false);
        let focused = w.is_focused().unwrap_or(false);
        if should_hide_on_toggle(visible, minimized, focused) {
            let _ = w.hide();
            return;
        }
        if minimized {
            let _ = w.unminimize();
        }
        let _ = w.show();
        let _ = w.set_focus();
    });
}

fn show_main_window(app: &AppHandle, reason: WakeReason) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(w) = handle.get_webview_window("main") else {
            return;
        };
        // Check on the UI thread: another wake may already have restored the window.
        let minimized = w.is_minimized().unwrap_or(false);
        if !reason.should_show(w.is_visible().unwrap_or(false), minimized) {
            return;
        }
        if minimized {
            let _ = w.unminimize();
        }
        let _ = w.show();
        let _ = w.set_focus();
    });
}

#[derive(Default)]
pub struct IncomingTransfers {
    active: HashSet<String>,
}

impl IncomingTransfers {
    pub fn wake_if_needed(&mut self, app: &AppHandle, jobs: &Value) {
        if self.update(jobs) {
            show_main_window(app, WakeReason::IncomingTransfer);
        }
    }

    // Only track active transfers. Hiding the window during a transfer must stick.
    fn update(&mut self, jobs: &Value) -> bool {
        let current: HashSet<_> = jobs
            .as_array()
            .into_iter()
            .flatten()
            .filter(|job| job["incoming"] == true)
            .filter_map(|job| job["id"].as_str().map(str::to_owned))
            .collect();
        let started = !current.is_subset(&self.active);
        self.active = current;
        started
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn incoming_transfers_restore_but_do_not_refocus_visible_windows() {
        let incoming = WakeReason::IncomingTransfer;
        assert!(incoming.should_show(false, false));
        assert!(incoming.should_show(true, true));
        assert!(incoming.should_show(false, true));
        assert!(!incoming.should_show(true, false));
        assert!(WakeReason::Activate.should_show(true, false));
    }

    #[test]
    fn toggle_hides_only_when_visible_unminimized_and_focused() {
        assert!(should_hide_on_toggle(true, false, true));
        assert!(!should_hide_on_toggle(true, false, false));
        assert!(!should_hide_on_toggle(true, true, true));
        assert!(!should_hide_on_toggle(false, false, false));
        assert!(!should_hide_on_toggle(false, false, true));
    }

    #[test]
    fn only_new_incoming_jobs_request_a_wake() {
        let mut transfers = IncomingTransfers::default();
        let a = json!({"id": "a", "incoming": true});
        let b = json!({"id": "b", "incoming": true});
        let outgoing = json!({"id": "out", "incoming": false});

        assert!(!transfers.update(&json!([outgoing])));
        assert!(transfers.update(&json!([a, b, outgoing])));
        assert!(!transfers.update(&json!([b, a])));
        assert!(!transfers.update(&json!([a])));
        assert!(transfers.update(&json!([a, {"id": "c", "incoming": true}])));
        assert!(!transfers.update(&json!([])));
        assert!(transfers.active.is_empty());
    }
}
