use serde_json::Value;
use std::{
    collections::HashSet,
    sync::{Arc, RwLock},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::oneshot;

use crate::{Host, window};

const POLL_INTERVAL: Duration = Duration::from_millis(400);
const BATCH_DEBOUNCE: Duration = Duration::from_millis(1200);
const BATCH_MAX_WAIT: Duration = Duration::from_millis(3000);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Labels {
    pub incoming_request: String,
    pub join_request: String,
    pub file_received: String,
    pub files_received: String,
}

impl Labels {
    pub fn from_json(value: &Value) -> Self {
        Self {
            incoming_request: non_empty_str(&value["notifyIncomingRequest"])
                .unwrap_or("{sender} 请求发送 {file}")
                .to_owned(),
            join_request: non_empty_str(&value["notifyJoinRequest"])
                .unwrap_or("{sender} 请求连接")
                .to_owned(),
            file_received: non_empty_str(&value["notifyFileReceived"])
                .unwrap_or("已接收文件：{name}（{size}）")
                .to_owned(),
            files_received: non_empty_str(&value["notifyFilesReceived"])
                .unwrap_or("已接收 {count} 个文件（共 {size}）")
                .to_owned(),
        }
    }

    pub fn update_from_json(&mut self, value: &Value) {
        if let Some(v) = non_empty_str(&value["notifyIncomingRequest"]) {
            self.incoming_request = v.to_owned();
        }
        if let Some(v) = non_empty_str(&value["notifyJoinRequest"]) {
            self.join_request = v.to_owned();
        }
        if let Some(v) = non_empty_str(&value["notifyFileReceived"]) {
            self.file_received = v.to_owned();
        }
        if let Some(v) = non_empty_str(&value["notifyFilesReceived"]) {
            self.files_received = v.to_owned();
        }
    }

    pub fn format_request(&self, sender: &str, file: &str) -> String {
        if sender.is_empty() && file.is_empty() {
            return String::new();
        }
        if !file.is_empty() {
            if sender.is_empty() {
                return file.to_owned();
            }
            return self
                .incoming_request
                .replace("{sender}", sender)
                .replace("{file}", file);
        }
        self.join_request.replace("{sender}", sender)
    }

    pub fn format_received_single(&self, name: &str, bytes: u64) -> String {
        self.file_received
            .replace("{name}", name)
            .replace("{size}", &format_bytes(bytes))
    }

    pub fn format_received_batch(&self, count: usize, total_bytes: u64) -> String {
        self.files_received
            .replace("{count}", &count.to_string())
            .replace("{size}", &format_bytes(total_bytes))
    }
}

pub struct NotificationStore {
    labels: RwLock<Labels>,
}

impl NotificationStore {
    pub fn from_json(value: &Value) -> Self {
        Self {
            labels: RwLock::new(Labels::from_json(value)),
        }
    }

    pub fn update_from_json(&self, value: &Value) {
        if let Ok(mut guard) = self.labels.write() {
            guard.update_from_json(value);
        }
    }

    pub fn snapshot(&self) -> Labels {
        self.labels
            .read()
            .map(|guard| guard.clone())
            .unwrap_or_else(|err| err.into_inner().clone())
    }
}

fn non_empty_str(value: &Value) -> Option<&str> {
    value.as_str().map(str::trim).filter(|s| !s.is_empty())
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut val = bytes as f64;
    let mut idx = 0usize;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} {}", UNITS[idx])
    } else {
        format!("{val:.1} {}", UNITS[idx])
    }
}

fn default_sound() -> &'static str {
    #[cfg(windows)]
    {
        "Default"
    }
    #[cfg(target_os = "macos")]
    {
        "NSUserNotificationDefaultSoundName"
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        "message-new-instant"
    }
}

fn should_notify_window(visible: bool, minimized: bool, focused: bool) -> bool {
    !(visible && !minimized && focused)
}

async fn is_window_backgrounded(app: &AppHandle) -> bool {
    let (tx, rx) = oneshot::channel();
    let handle = app.clone();
    let scheduled = app.run_on_main_thread(move || {
        let should_notify = handle.get_webview_window("main").is_none_or(|w| {
            let visible = w.is_visible().unwrap_or(false);
            let minimized = w.is_minimized().unwrap_or(false);
            let focused = w.is_focused().unwrap_or(false);
            should_notify_window(visible, minimized, focused)
        });
        let _ = tx.send(should_notify);
    });
    if scheduled.is_err() {
        return true;
    }
    rx.await.unwrap_or(true)
}

pub fn register_click_handler(app: &AppHandle) {
    let handle = app.clone();
    if let Err(err) = app.notification().on_action(move |_action| {
        window::focus(&handle);
    }) {
        eprintln!("failed to register notification click handler: {err}");
    }
}

fn show_notification(app: &AppHandle, body: &str) {
    if body.is_empty() {
        return;
    }
    let result = app
        .notification()
        .builder()
        .title(app.package_info().name.clone())
        .body(body)
        .sound(default_sound())
        .show();
    if let Err(err) = result {
        eprintln!("failed to show desktop notification: {err}");
    }
}

#[derive(Default)]
struct CompletedBatch {
    count: usize,
    first_name: String,
    total_bytes: u64,
    first_at: Option<Instant>,
    last_at: Option<Instant>,
}

impl CompletedBatch {
    fn push(&mut self, name: &str, bytes: u64, now: Instant) {
        if self.count == 0 {
            self.first_name = name.to_owned();
            self.first_at = Some(now);
        }
        self.count += 1;
        self.total_bytes = self.total_bytes.saturating_add(bytes);
        self.last_at = Some(now);
    }

    fn is_ready(&self, now: Instant) -> bool {
        if self.count == 0 {
            return false;
        }
        let quiet_enough = self
            .last_at
            .is_some_and(|ts| now.saturating_duration_since(ts) >= BATCH_DEBOUNCE);
        let waited_long_enough = self
            .first_at
            .is_some_and(|ts| now.saturating_duration_since(ts) >= BATCH_MAX_WAIT);
        quiet_enough || waited_long_enough
    }

    fn take_message(&mut self, labels: &Labels) -> Option<String> {
        if self.count == 0 {
            return None;
        }
        let message = if self.count == 1 {
            labels.format_received_single(&self.first_name, self.total_bytes)
        } else {
            labels.format_received_batch(self.count, self.total_bytes)
        };
        self.clear();
        Some(message)
    }

    fn clear(&mut self) {
        self.count = 0;
        self.first_name.clear();
        self.total_bytes = 0;
        self.first_at = None;
        self.last_at = None;
    }
}

fn supports_native_notifications() -> bool {
    #[cfg(windows)]
    {
        // Windows registers the notification identity through the NSIS installer.
        tauri::is_dev()
            || std::env::current_exe()
                .is_ok_and(|exe| exe.with_file_name("uninstall.exe").is_file())
    }
    #[cfg(not(windows))]
    {
        true
    }
}

pub fn spawn_notifier(handle: AppHandle, store: Arc<NotificationStore>) {
    let native_notifications = supports_native_notifications();
    tauri::async_runtime::spawn(async move {
        let mut seen_requests: HashSet<String> = HashSet::new();
        let mut seen_done_recent: HashSet<String> = {
            let initial = handle.state::<Host>().engine.read().await.view();
            initial["recent"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|j| j["id"].as_str().map(ToOwned::to_owned))
                .collect()
        };
        let mut completed_batch = CompletedBatch::default();

        loop {
            tokio::time::sleep(POLL_INTERVAL).await;
            let view = handle.state::<Host>().engine.read().await.view();
            let now = Instant::now();

            // 1. Collect newly arrived manual approval requests.
            let mut active_request_ids = HashSet::new();
            let mut new_requests = Vec::new();
            for req in view["requests"].as_array().into_iter().flatten() {
                if let Some(id) = req["id"].as_str()
                    && !id.is_empty()
                {
                    active_request_ids.insert(id.to_owned());
                    if seen_requests.insert(id.to_owned()) {
                        let sender = req["name"].as_str().unwrap_or("");
                        let file = req["file"].as_str().unwrap_or("");
                        new_requests.push((sender.to_owned(), file.to_owned()));
                    }
                }
            }
            seen_requests.retain(|id| active_request_ids.contains(id));

            // 2. Collect newly completed incoming transfers into the debounce batch.
            for job in view["recent"].as_array().into_iter().flatten() {
                if let Some(id) = job["id"].as_str()
                    && seen_done_recent.insert(id.to_owned())
                    && job["incoming"] == true
                    && job["status"] == "done"
                {
                    let name = job["name"].as_str().unwrap_or("");
                    let bytes = job["size"].as_u64().unwrap_or(0);
                    if !name.is_empty() {
                        completed_batch.push(name, bytes, now);
                    }
                }
            }

            let batch_ready = completed_batch.is_ready(now);
            if new_requests.is_empty() && !batch_ready {
                continue;
            }

            // Only emit OS notifications when the main window is hidden, minimized, or unfocused.
            if !is_window_backgrounded(&handle).await {
                if batch_ready {
                    completed_batch.clear();
                }
                continue;
            }

            if !native_notifications {
                // A portable Windows copy still needs to surface approvals and received files.
                if !new_requests.is_empty() {
                    window::focus(&handle);
                } else if batch_ready {
                    window::restore_hidden(&handle);
                }
                if batch_ready {
                    completed_batch.clear();
                }
                continue;
            }

            let labels = store.snapshot();
            for (sender, file) in new_requests {
                let body = labels.format_request(&sender, &file);
                show_notification(&handle, &body);
            }

            if batch_ready && let Some(body) = completed_batch.take_message(&labels) {
                show_notification(&handle, &body);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn suppresses_notifications_only_when_window_is_visible_unminimized_and_focused() {
        assert!(!should_notify_window(true, false, true));
        assert!(should_notify_window(true, false, false));
        assert!(should_notify_window(true, true, true));
        assert!(should_notify_window(false, false, false));
        assert!(should_notify_window(false, false, true));
    }

    #[test]
    fn formats_localized_request_and_received_messages() {
        let zh = Labels::from_json(&json!({}));
        assert_eq!(
            zh.format_request("MacBook", "report.pdf"),
            "MacBook 请求发送 report.pdf"
        );
        assert_eq!(zh.format_request("iPhone", ""), "iPhone 请求连接");
        assert_eq!(
            zh.format_received_single("photo.png", 2048),
            "已接收文件：photo.png（2.0 KB）"
        );
        assert_eq!(
            zh.format_received_batch(3, 5 * 1024 * 1024),
            "已接收 3 个文件（共 5.0 MB）"
        );

        let mut en = zh.clone();
        en.update_from_json(&json!({
            "notifyIncomingRequest": "{sender} wants to send {file}",
            "notifyJoinRequest": "{sender} wants to connect",
            "notifyFileReceived": "Received file: {name} ({size})",
            "notifyFilesReceived": "Received {count} files ({size})"
        }));
        assert_eq!(
            en.format_request("MacBook", "report.pdf"),
            "MacBook wants to send report.pdf"
        );
        assert_eq!(en.format_request("iPhone", ""), "iPhone wants to connect");
        assert_eq!(
            en.format_received_single("photo.png", 2048),
            "Received file: photo.png (2.0 KB)"
        );
        assert_eq!(
            en.format_received_batch(3, 5 * 1024 * 1024),
            "Received 3 files (5.0 MB)"
        );
    }

    #[test]
    fn batches_rapid_completions_and_respects_debounce_and_max_wait() {
        let labels = Labels::from_json(&json!({}));
        let start = Instant::now();
        let mut batch = CompletedBatch::default();

        batch.push("a.txt", 512, start);
        assert!(!batch.is_ready(start + Duration::from_millis(600)));

        batch.push("b.txt", 1536, start + Duration::from_millis(600));
        assert!(!batch.is_ready(start + Duration::from_millis(1200)));
        assert!(batch.is_ready(start + Duration::from_millis(1800)));

        assert_eq!(
            batch.take_message(&labels).as_deref(),
            Some("已接收 2 个文件（共 2.0 KB）")
        );
        assert!(!batch.is_ready(start + Duration::from_secs(10)));

        // Continuous arrivals still flush once BATCH_MAX_WAIT elapses.
        batch.push("c.txt", 100, start);
        batch.push("d.txt", 200, start + Duration::from_millis(2900));
        assert!(batch.is_ready(start + Duration::from_millis(3000)));
    }
}
