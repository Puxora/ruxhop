#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(any(windows, target_os = "macos"))]
mod automation;
mod clipboard;
mod identity;
mod session;
mod shortcut;
mod system;
mod window;
use ruxhop_client::{send, update};

use anyhow::{Context, Result, ensure};
use directories::{ProjectDirs, UserDirs};
use ruxhop_core::Engine;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::{
    DragDropEvent, Emitter, Manager, WindowEvent,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_global_shortcut::ShortcutState;
use tauri_plugin_notification::NotificationExt;
use tokio::sync::RwLock;
use window::{IncomingTransfers, focus};

#[derive(Default)]
struct PendingDrop {
    paths: Vec<PathBuf>,
    updated_at: Option<Instant>,
}

struct Host {
    browser_login: ruxhop_client::oauth::BrowserLogin,
    engine: Arc<RwLock<Arc<Engine>>>,
    clipboard: Arc<clipboard::ClipboardBridge>,
    dir: PathBuf,
    hostname: Option<String>,
    dropped: Mutex<PendingDrop>,
    queue: Arc<send::Queue>,
    #[cfg(any(windows, target_os = "macos"))]
    automation: Arc<automation::Automation>,
    quit: MenuItem<tauri::Wry>,
    show: MenuItem<tauri::Wry>,
    settings: MenuItem<tauri::Wry>,
    shortcut: shortcut::ShortcutManager,
    pending_open_settings: AtomicBool,
    updating: AtomicBool,
    update_cancel: Mutex<Option<Arc<AtomicBool>>>,
    staged_update: Mutex<Option<update::StagedUpdate>>,
}

fn sanitize_hostname(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(30)
        .collect();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

fn detect_hostname() -> Option<String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::{
            ComputerNamePhysicalDnsHostname, GetComputerNameExW,
        };
        let mut len: u32 = 0;
        unsafe {
            GetComputerNameExW(
                ComputerNamePhysicalDnsHostname,
                std::ptr::null_mut(),
                &mut len,
            );
        }
        if len > 0 {
            let mut buf = vec![0u16; len as usize];
            let ok = unsafe {
                GetComputerNameExW(ComputerNamePhysicalDnsHostname, buf.as_mut_ptr(), &mut len)
            };
            if ok != 0 {
                let name = String::from_utf16_lossy(&buf[..len as usize]);
                if let Some(valid) = sanitize_hostname(&name) {
                    return Some(valid);
                }
            }
        }
        if let Ok(env_name) = std::env::var("COMPUTERNAME")
            && let Some(valid) = sanitize_hostname(&env_name)
        {
            return Some(valid);
        }
        None
    }
    #[cfg(not(windows))]
    {
        if let Ok(out) = std::process::Command::new("hostname").output()
            && out.status.success()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(valid) = sanitize_hostname(&text) {
                return Some(valid);
            }
        }
        if let Ok(text) = fs::read_to_string("/etc/hostname")
            && let Some(valid) = sanitize_hostname(&text)
        {
            return Some(valid);
        }
        if let Ok(env_name) = std::env::var("HOSTNAME")
            && let Some(valid) = sanitize_hostname(&env_name)
        {
            return Some(valid);
        }
        None
    }
}
fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut val = bytes as f64;
    let mut idx = 0usize;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{} {}", bytes, UNITS[idx])
    } else {
        format!("{:.1} {}", val, UNITS[idx])
    }
}

fn reveal_in_file_manager(path: &std::path::Path) -> Result<()> {
    ensure!(path.exists(), "missing");
    #[cfg(windows)]
    {
        let normalized = path.to_string_lossy().replace('/', "\\");
        let clean = normalized.strip_prefix(r"\\?\").unwrap_or(&normalized);
        std::process::Command::new("explorer.exe")
            .arg("/select,")
            .arg(clean)
            .spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn()?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let target = if path.is_dir() {
            path
        } else {
            path.parent().unwrap_or(path)
        };
        std::process::Command::new("xdg-open").arg(target).spawn()?;
    }
    Ok(())
}
fn measure_paths(paths: Vec<PathBuf>) -> (Vec<String>, u64, bool) {
    const MAX_ENTRIES: usize = 50_000;
    const BUDGET: Duration = Duration::from_millis(800);
    let started = Instant::now();
    let mut names = Vec::with_capacity(paths.len());
    let mut total: u64 = 0;
    let mut scanned: usize = 0;
    let mut approx = false;

    for path in &paths {
        if let Some(name) = path.file_name() {
            names.push(name.to_string_lossy().into_owned());
        }
        if approx {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(path) else {
            continue;
        };
        if meta.is_file() {
            total = total.saturating_add(meta.len());
        } else if meta.is_dir() {
            for entry in walkdir::WalkDir::new(path).follow_links(false).min_depth(1) {
                scanned += 1;
                if scanned > MAX_ENTRIES || started.elapsed() > BUDGET {
                    approx = true;
                    break;
                }
                let Ok(entry) = entry else { continue };
                if !entry.file_type().is_symlink()
                    && entry.file_type().is_file()
                    && let Ok(m) = entry.metadata()
                {
                    total = total.saturating_add(m.len());
                }
            }
        }
    }
    (names, total, approx)
}

fn forward_incoming(handle: &tauri::AppHandle, engine: &Engine) {
    engine.enable_center_diagnostics();
    let mut events = engine.subscribe_incoming();
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        use tokio::sync::broadcast::error::RecvError;
        loop {
            let receipt = match events.recv().await {
                Ok(job) => job,
                Err(RecvError::Lagged(_)) => Value::Null,
                Err(RecvError::Closed) => break,
            };
            let _ = handle.emit_to("main", "transfer-incoming", receipt);
        }
    });
}

impl Host {
    fn queue_paths(&self, incoming: Vec<PathBuf>, merge_window: bool) -> bool {
        let valid: Vec<PathBuf> = incoming.into_iter().filter(|p| p.exists()).collect();
        if valid.is_empty() {
            return false;
        }
        let Ok(mut pending) = self.dropped.lock() else {
            return false;
        };
        let within_window = merge_window
            && pending
                .updated_at
                .is_some_and(|ts| ts.elapsed() <= Duration::from_millis(1200))
            && !pending.paths.is_empty();
        if !within_window {
            pending.paths.clear();
        }
        for path in valid {
            if pending.paths.len() >= 500 {
                break;
            }
            if !system::has_valid_path(&pending.paths, &path) {
                pending.paths.push(path);
            }
        }
        pending.updated_at = Some(Instant::now());
        !pending.paths.is_empty()
    }
    fn auto_update_enabled(&self) -> bool {
        fs::read_to_string(self.dir.join("auto_update"))
            .map(|s| s.trim() != "off")
            .unwrap_or(true)
    }
    fn decorate(&self, view: Value) -> Value {
        let mut v = self.queue.attach(view);
        if let Some(name) = &self.hostname {
            v["hostname"] = json!(name);
        }
        v["autostart"] = json!(system::autostart_enabled());
        v["contextMenu"] = json!(system::context_menu_enabled());
        v["canContextMenu"] = json!(system::can_context_menu());
        v["version"] = json!(update::CURRENT_VERSION);
        v["autoUpdate"] = json!(self.auto_update_enabled());
        v["repoUrl"] = json!(update::REPO_URL);
        v["clipboardSync"] = json!(self.clipboard.is_enabled());
        v["wakeShortcut"] = json!(self.shortcut.current());
        v["wakeShortcutActive"] = json!(self.shortcut.is_registered());
        v
    }
    async fn perform(&self, app_handle: &tauri::AppHandle, a: Value) -> Result<Value> {
        let op = a["op"].as_str().context("invalid")?;
        let peer = a["id"].as_str().unwrap_or_default();
        #[cfg(any(windows, target_os = "macos"))]
        if op == "automation" {
            return automation::handle(self.automation.clone(), a).await;
        }
        if op == "network" {
            let mut engine = self
                .engine
                .try_write()
                .map_err(|_| anyhow::anyhow!("busy"))?;
            let online = a["value"] == true;
            if engine.internet() != online {
                ensure!(!self.queue.running() && !engine.busy(), "busy");
                let seed = identity::load(&self.dir)?;
                let inbox = engine.inbox().to_path_buf();
                let prev = engine.internet();
                engine.close().await;
                match Engine::open(*seed, self.dir.clone(), inbox.clone(), online).await {
                    Ok(new) => {
                        forward_incoming(app_handle, &new);
                        self.clipboard.spawn_incoming_listener(new.clone());
                        *engine = new;
                    }
                    Err(err) => {
                        let fallback = Engine::open(*seed, self.dir.clone(), inbox, prev).await?;
                        forward_incoming(app_handle, &fallback);
                        self.clipboard.spawn_incoming_listener(fallback.clone());
                        *engine = fallback;
                        return Err(err);
                    }
                }
                fs::write(
                    self.dir.join("network"),
                    if online { "internet" } else { "lan" },
                )?;
            }
            return Ok(self.decorate(engine.view()));
        }
        let app = self.engine.read().await.clone();
        match op {
            "center" => {
                let request = &a["request"];
                if matches!(
                    request["op"].as_str(),
                    Some("connection" | "connectionPeer")
                ) {
                    return app.connection_action(request.clone()).await;
                }
                if request["op"] == "grant" {
                    // A slow grant must not hold the host read lock against logout.
                    return app.directory_action(request.clone()).await;
                }
                let signout = request["op"] == "leave"
                    || (request["op"] == "remove" && request["target"] == app.id());
                if signout {
                    let view = session::sign_out(
                        self.engine.clone(),
                        self.queue.clone(),
                        request["op"] == "leave",
                    )
                    .await?;
                    return Ok(self.decorate(view));
                }
                if matches!(request["op"].as_str(), Some("login" | "redeem" | "connect")) {
                    let engine = self
                        .engine
                        .try_write()
                        .map_err(|_| anyhow::anyhow!("busy"))?;
                    ensure!(!self.queue.running() && !engine.busy(), "busy");
                    self.queue.clear()?;
                    let result = if request["op"] == "connect" {
                        engine.connection_action(request.clone()).await?
                    } else {
                        engine.directory_action(request.clone()).await?
                    };
                    self.queue.forget_tasks();
                    return Ok(result);
                }
                return self
                    .engine
                    .read()
                    .await
                    .directory_action(request.clone())
                    .await;
            }
            "clear" => {
                app.action(a)?;
                self.queue.clear_finished();
            }
            "batchStop" => self.queue.stop_batch(&app, peer)?,
            "batchRetry" => self.queue.run(app.clone(), peer, None).await?,
            "batchClear" => self
                .queue
                .clear_peer(peer, a["batchId"].as_str().context("invalid")?)?,
            "batchCancelItem" => self.queue.cancel_item(
                &app,
                peer,
                a["index"].as_u64().context("invalid")? as usize,
            )?,
            "labels" => {
                self.show.set_text(a["show"].as_str().context("invalid")?)?;
                if let Some(settings_label) = a["settings"].as_str()
                    && !settings_label.trim().is_empty()
                {
                    self.settings.set_text(settings_label)?;
                }
                self.quit.set_text(a["quit"].as_str().context("invalid")?)?;
                if let Some(ctx_label) = a["contextMenuLabel"].as_str()
                    && !ctx_label.trim().is_empty()
                    && system::context_menu_enabled()
                {
                    let _ = system::set_context_menu(true, ctx_label);
                }
            }
            "takeOpenSettings" => {
                return Ok(json!({
                    "open": self.pending_open_settings.swap(false, Ordering::SeqCst),
                }));
            }
            "autostart" => {
                system::set_autostart(a["value"] == true)?;
            }
            "contextMenu" => {
                let label = a["label"].as_str().unwrap_or_default();
                system::set_context_menu(a["value"] == true, label)?;
            }
            "shortcut" => {
                let value = a["value"].as_str().unwrap_or_default();
                self.shortcut.update(app_handle, value)?;
            }
            "shortcutPause" => {
                self.shortcut.set_paused(app_handle, a["value"] == true);
            }
            "autoUpdate" => {
                fs::write(
                    self.dir.join("auto_update"),
                    if a["value"] == true { "on" } else { "off" },
                )?;
            }
            "loginOptions" => {
                return self
                    .browser_login
                    .options(a["url"].as_str().context("address")?)
                    .await;
            }
            "cancelBrowserLogin" => {
                self.browser_login
                    .cancel(a["requestId"].as_str().context("invalid")?);
                return Ok(Value::Null);
            }
            "beginBrowserLogin" => {
                let device = (a["link"] == true).then(|| app.id());
                self.browser_login
                    .begin(
                        a["requestId"].as_str().context("invalid")?,
                        a["url"].as_str().context("address")?,
                        a["provider"].as_str().context("invalid")?,
                        device.as_deref(),
                    )
                    .await?;
                return Ok(Value::Null);
            }
            "openBrowserLogin" | "copyBrowserLogin" => {
                let url = self
                    .browser_login
                    .url(a["requestId"].as_str().context("invalid")?)?;
                if op == "openBrowserLogin" {
                    tokio::task::spawn_blocking(move || url.open()).await??;
                } else {
                    // Suppress the bridge's automatic broadcast when copying a login link.
                    let hash = clipboard::sha256_hex(url.as_str().as_bytes());
                    self.clipboard
                        .apply_to_os("text/plain".into(), url.as_str().as_bytes().to_vec(), hash)
                        .await?;
                }
                return Ok(Value::Null);
            }
            "waitBrowserLogin" => {
                let result = self
                    .browser_login
                    .wait(a["requestId"].as_str().context("invalid")?)
                    .await;
                if !matches!(&result, Err(error) if error.to_string() == "cancelled") {
                    focus(app_handle);
                }
                return result;
            }
            "openUrl" => {
                let url = a["url"].as_str().context("invalid")?;
                let url = url.to_owned();
                tokio::task::spawn_blocking(move || update::open_allowed_url(&url)).await??;
            }
            "checkUpdate" => {
                return update::check_latest().await.context("updateCheckFailed");
            }
            "downloadUpdate" => {
                let version = a["version"].as_str().unwrap_or_default().trim().to_owned();
                if let Ok(slot) = self.staged_update.lock()
                    && let Some(existing) = slot.as_ref()
                    && !version.is_empty()
                    && existing.version == version
                    && existing.file_path.is_file()
                {
                    return Ok(json!({ "ready": true, "version": existing.version }));
                }
                if self
                    .updating
                    .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                    .is_err()
                {
                    anyhow::bail!("updateBusy");
                }

                let download_url = a["downloadUrl"].as_str().context("invalid")?.to_owned();
                let checksum_url = a["checksumUrl"].as_str().context("invalid")?.to_owned();
                let asset_name = a["assetName"].as_str().context("invalid")?.to_owned();
                let install_mode = match a["installMode"].as_str().unwrap_or("manual") {
                    "nsis" => update::InstallMode::Nsis,
                    "portable" => update::InstallMode::Portable,
                    _ => update::InstallMode::Manual,
                };

                let cancel = Arc::new(AtomicBool::new(false));
                if let Ok(mut slot) = self.update_cancel.lock() {
                    *slot = Some(cancel.clone());
                }

                let progress_handle = app_handle.clone();
                let res = update::download_and_verify(
                    update::InstallRequest {
                        version: version.clone(),
                        download_url,
                        checksum_url,
                        asset_name,
                        install_mode,
                    },
                    cancel,
                    move |p| {
                        let _ = progress_handle.emit_to(
                            "main",
                            "update-progress",
                            json!({
                                "stage": p.stage,
                                "downloaded": p.downloaded,
                                "total": p.total,
                                "percent": p.percent,
                            }),
                        );
                    },
                )
                .await;

                if let Ok(mut slot) = self.update_cancel.lock() {
                    *slot = None;
                }
                self.updating.store(false, Ordering::SeqCst);

                let staged = res?;
                if let Ok(mut slot) = self.staged_update.lock() {
                    if let Some(prev) = slot.take()
                        && prev.file_path != staged.file_path
                    {
                        let _ = fs::remove_file(&prev.file_path);
                    }
                    *slot = Some(staged);
                }
                return Ok(json!({ "ready": true, "version": version }));
            }
            "applyUpdate" => {
                let active_jobs = app.view()["jobs"]
                    .as_array()
                    .is_some_and(|list| !list.is_empty());
                ensure!(!active_jobs, "updateBusy");

                let staged = self
                    .staged_update
                    .lock()
                    .ok()
                    .and_then(|slot| slot.clone())
                    .ok_or_else(|| anyhow::anyhow!("updateStagedMissing"))?;

                let _ = app_handle.emit_to(
                    "main",
                    "update-progress",
                    json!({ "stage": "installing", "downloaded": 0, "percent": 100 }),
                );

                let apply_res =
                    tokio::task::spawn_blocking(move || update::apply_staged_update(&staged))
                        .await?;
                if apply_res.is_err()
                    && let Ok(mut slot) = self.staged_update.lock()
                {
                    *slot = None;
                }
                apply_res?;

                let exit_handle = app_handle.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(260)).await;
                    exit_handle.exit(0);
                });
                return Ok(json!({ "restarting": true }));
            }
            "cancelUpdate" => {
                if let Ok(slot) = self.update_cancel.lock()
                    && let Some(token) = slot.as_ref()
                {
                    token.store(true, Ordering::SeqCst);
                }
                return Ok(Value::Null);
            }
            "clipboardSync" => {
                self.clipboard.set_enabled(a["value"] == true)?;
            }
            "clipboardSend" => {
                let kind = a["kind"].as_str().unwrap_or("text/plain");
                if kind == "image/png" {
                    let b64 = a["data"].as_str().context("invalid")?;
                    let (bytes, w, h, pixel_hash) = tokio::task::spawn_blocking({
                        let raw = b64.to_owned();
                        move || clipboard::decode_png_with_meta(&raw)
                    })
                    .await??;
                    let hash = clipboard::sha256_hex(&bytes);
                    self.clipboard.remember_hash(hash, Some(pixel_hash.clone()));
                    let _ =
                        app.broadcast_clipboard(kind, bytes, Some(w), Some(h), Some(pixel_hash))?;
                } else {
                    let text = a["text"].as_str().context("invalid")?;
                    ensure!(!text.trim().is_empty(), "invalid");
                    let bytes = text.as_bytes().to_vec();
                    let hash = clipboard::sha256_hex(&bytes);
                    self.clipboard.remember_hash(hash, None);
                    let _ = app.broadcast_clipboard(kind, bytes, None, None, None)?;
                }
            }
            "clipboardCopy" => {
                let entry = app.fetch_clipboard_entry(peer).await?;
                let bytes = entry.data.context("missing")?;
                self.clipboard
                    .apply_to_os(entry.kind, bytes, entry.hash)
                    .await?;
            }
            "clipboardImage" => {
                let entry = app.fetch_clipboard_entry(peer).await?;
                ensure!(entry.kind == "image/png", "invalid");
                let bytes = entry.data.context("missing")?;
                let data_url = clipboard::encode_png_data_url(&bytes);
                return Ok(json!({ "dataUrl": data_url }));
            }
            "clipboardSave" => {
                let entry = app.fetch_clipboard_entry(peer).await?;
                ensure!(entry.kind == "image/png", "invalid");
                let bytes = entry.data.context("missing")?;
                let inbox = app.inbox().to_path_buf();
                let saved = tokio::task::spawn_blocking(move || {
                    clipboard::save_png_to_inbox(&inbox, &bytes)
                })
                .await??;
                reveal_in_file_manager(&saved)?;
            }
            "inbox" => {
                let program = if cfg!(windows) {
                    "explorer.exe"
                } else if cfg!(target_os = "macos") {
                    "open"
                } else {
                    "xdg-open"
                };
                std::process::Command::new(program)
                    .arg(app.inbox())
                    .spawn()?;
            }
            "reveal" => {
                let path = app.history_path(peer).context("missing")?;
                reveal_in_file_manager(&path)?;
            }
            "historyCopyImage" => {
                let path = app.history_path(peer).context("missing")?;
                self.clipboard.apply_image_file_to_os(path).await?;
            }
            "historyCopyPath" => {
                let path = app.history_path(peer).context("missing")?;
                ensure!(path.exists(), "missing");
                #[cfg(windows)]
                let clean = {
                    let normalized = path.to_string_lossy().replace('/', "\\");
                    normalized
                        .strip_prefix(r"\\?\")
                        .unwrap_or(&normalized)
                        .to_owned()
                };
                #[cfg(not(windows))]
                let clean = path.to_string_lossy().into_owned();
                let bytes = clean.into_bytes();
                let hash = clipboard::sha256_hex(&bytes);
                self.clipboard
                    .apply_to_os("text/plain".into(), bytes, hash)
                    .await?;
            }
            "dropInfo" => {
                let paths = {
                    let pending = self.dropped.lock().map_err(|_| anyhow::anyhow!("busy"))?;
                    pending.paths.clone()
                };
                let (names, size, approx) =
                    tokio::task::spawn_blocking(move || measure_paths(paths)).await?;
                return Ok(json!({ "names": names, "size": size, "approx": approx }));
            }
            "discard" => {
                let mut pending = self.dropped.lock().map_err(|_| anyhow::anyhow!("busy"))?;
                pending.paths.clear();
                pending.updated_at = None;
            }
            "pick" | "folder" | "drop" => {
                let paths = match op {
                    "pick" => rfd::AsyncFileDialog::new()
                        .pick_files()
                        .await
                        .unwrap_or_default()
                        .iter()
                        .map(|p| p.path().to_owned())
                        .collect(),
                    "folder" => rfd::AsyncFileDialog::new()
                        .pick_folder()
                        .await
                        .iter()
                        .map(|p| p.path().to_owned())
                        .collect(),
                    _ => {
                        let mut pending =
                            self.dropped.lock().map_err(|_| anyhow::anyhow!("busy"))?;
                        pending.updated_at = None;
                        std::mem::take(&mut pending.paths)
                    }
                };
                if !paths.is_empty() {
                    self.queue.run(app.clone(), peer, Some(paths)).await?
                }
            }
            _ => return app.action(a).map(|v| self.decorate(v)),
        }
        Ok(self.decorate(app.view()))
    }
}
#[tauri::command]
async fn device(
    app: tauri::AppHandle,
    state: tauri::State<'_, Host>,
    args: Value,
) -> Result<Value, String> {
    state.perform(&app, args).await.map_err(|e| {
        Engine::registration_error(&e).map_or_else(|| Engine::public_error(&e), str::to_owned)
    })
}
fn main() {
    update::wait_for_previous_instance(std::env::args());
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed
                        && let Some(host) = app.try_state::<Host>()
                        && !host.shortcut.is_paused()
                    {
                        window::toggle(app);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            let (_, send_paths) = system::parse_cli_args(&args);
            if !send_paths.is_empty()
                && let Some(host) = app.try_state::<Host>()
                && host.queue_paths(send_paths, true)
                && let Some(w) = app.get_webview_window("main")
            {
                let _ = w.emit("files-ready", "context");
            }
            focus(app);
        }))
        .invoke_handler(tauri::generate_handler![device])
        .setup(|app| {
            let (autostart_launch, cli_send_paths) = system::parse_cli_args(std::env::args());
            system::refresh_paths_if_enabled("使用 RuxHop 发送");
            let product = &app.package_info().name;
            let dirs = ProjectDirs::from("app", product, product).context("data")?;
            let dir = dirs.data_local_dir().to_owned();
            fs::create_dir_all(&dir)?;
            let user = UserDirs::new().context("home")?;
            let inbox = user.download_dir().unwrap_or(user.home_dir()).join(product);
            let seed = identity::load(&dir)?;
            let internet =
                fs::read_to_string(dir.join("network")).unwrap_or_default() == "internet";
            let engine =
                tauri::async_runtime::block_on(Engine::open(*seed, dir.clone(), inbox, internet))?;
            let labels: Value =
                serde_json::from_str(include_str!("../../src/i18n/zh-CN/tray.json"))?;
            let show = MenuItem::with_id(
                app,
                "show",
                labels["show"].as_str().context("show")?,
                true,
                None::<&str>,
            )?;
            let settings = MenuItem::with_id(
                app,
                "settings",
                labels["settings"].as_str().context("settings")?,
                true,
                None::<&str>,
            )?;
            #[cfg(target_os = "macos")]
            if let Some(native) = app.menu()
                && let Some(application) = native
                    .items()?
                    .first()
                    .and_then(|i| i.as_submenu())
                    .cloned()
            {
                settings.set_accelerator(Some("Cmd+Comma"))?;
                application.insert(&settings, 2)?;
                application.insert(&PredefinedMenuItem::separator(app)?, 3)?;
            }
            let sep = PredefinedMenuItem::separator(app)?;
            let quit = MenuItem::with_id(
                app,
                "quit",
                labels["quit"].as_str().context("quit")?,
                true,
                None::<&str>,
            )?;
            let menu = Menu::with_items(app, &[&show, &settings, &sep, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().context("icon")?.clone())
                .tooltip(app.package_info().name.clone())
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| match ev.id().as_ref() {
                    "show" => focus(app),
                    "settings" => {
                        focus(app);
                        if let Some(host) = app.try_state::<Host>() {
                            host.pending_open_settings.store(true, Ordering::SeqCst);
                        }
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.emit("open-settings", ());
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|icon, e| {
                    if matches!(
                        e,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        focus(icon.app_handle())
                    }
                })
                .build(app)?;
            let has_cli_send = !cli_send_paths.is_empty();
            forward_incoming(app.handle(), &engine);
            let engine_slot = Arc::new(RwLock::new(engine.clone()));
            let clipboard_bridge = clipboard::ClipboardBridge::new(dir.clone());
            tauri::async_runtime::spawn({
                let bridge = clipboard_bridge.clone();
                let eng = engine.clone();
                let slot = engine_slot.clone();
                async move {
                    bridge.spawn_incoming_listener(eng);
                    bridge.spawn_os_watcher(slot);
                }
            });
            let shortcut_mgr = shortcut::ShortcutManager::new(dir.clone());
            shortcut_mgr.register_initial(app.handle());
            let queue = Arc::new(send::Queue::default());
            #[cfg(any(windows, target_os = "macos"))]
            let automation =
                automation::Automation::start(ruxhop_client::desktop::DesktopHost::new(
                    engine_slot.clone(),
                    queue.clone(),
                    dir.clone(),
                ));
            app.manage(Host {
                browser_login: ruxhop_client::oauth::BrowserLogin::desktop(dir.clone()),
                engine: engine_slot,
                clipboard: clipboard_bridge,
                dir,
                hostname: detect_hostname(),
                dropped: Mutex::new(PendingDrop {
                    paths: cli_send_paths,
                    updated_at: has_cli_send.then(Instant::now),
                }),
                queue,
                #[cfg(any(windows, target_os = "macos"))]
                automation,
                quit,
                show,
                settings,
                shortcut: shortcut_mgr,
                pending_open_settings: AtomicBool::new(false),
                updating: AtomicBool::new(false),
                update_cancel: Mutex::new(None),
                staged_update: Mutex::new(None),
            });
            if !autostart_launch || has_cli_send {
                focus(app.handle());
            }
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut last_req = String::new();
                let mut incoming = IncomingTransfers::default();
                let mut seen_done_recent: HashSet<String> = {
                    let initial = handle.state::<Host>().engine.read().await.view();
                    initial["recent"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|j| j["id"].as_str().map(ToOwned::to_owned))
                        .collect()
                };
                loop {
                    tokio::time::sleep(Duration::from_millis(650)).await;
                    let view = handle.state::<Host>().engine.read().await.view();

                    // 1. Manual approval requests -> wake window + system notification
                    let request = view["requests"][0]["id"].as_str().unwrap_or("");
                    if !request.is_empty() && request != last_req {
                        focus(&handle);
                        let sender = view["requests"][0]["name"].as_str().unwrap_or("");
                        let file = view["requests"][0]["file"].as_str().unwrap_or("");
                        let body = if !file.is_empty() {
                            format!("{sender} · {file}")
                        } else {
                            sender.to_owned()
                        };
                        if !body.is_empty() {
                            let _ = handle
                                .notification()
                                .builder()
                                .title(handle.package_info().name.clone())
                                .body(body)
                                .show();
                        }
                    }
                    last_req = request.into();

                    // 2. Restore a hidden or minimized window once per group of new transfers.
                    incoming.wake_if_needed(&handle, &view["jobs"]);

                    // 3. Newly completed incoming transfers -> native Windows system notification
                    for job in view["recent"].as_array().into_iter().flatten() {
                        if let Some(id) = job["id"].as_str()
                            && seen_done_recent.insert(id.to_owned())
                            && job["incoming"] == true
                            && job["status"] == "done"
                        {
                            let name = job["name"].as_str().unwrap_or("");
                            let bytes = job["size"].as_u64().unwrap_or(0);
                            if !name.is_empty() {
                                let _ = handle
                                    .notification()
                                    .builder()
                                    .title(handle.package_info().name.clone())
                                    .body(format!("已接收文件：{name}（{}）", format_bytes(bytes)))
                                    .show();
                            }
                        }
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = window.hide();
            }
            WindowEvent::DragDrop(DragDropEvent::Enter { .. }) => {
                let _ = tauri::Emitter::emit(window, "files-hover", true);
            }
            WindowEvent::DragDrop(DragDropEvent::Leave) => {
                let _ = tauri::Emitter::emit(window, "files-hover", false);
            }
            WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                let _ = window.emit("files-hover", false);
                if let Some(host) = window.try_state::<Host>()
                    && host.queue_paths(paths.clone(), false)
                {
                    let _ = window.emit("files-ready", "drop");
                }
            }
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("desktop startup")
        .run(|_app, _event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                focus(_app);
            }
        });
}
