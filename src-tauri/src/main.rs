#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod identity;
mod send;

use anyhow::{Context, Result, ensure};
use directories::{ProjectDirs, UserDirs};
use relayleaf_core::Engine;
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{
    DragDropEvent, Manager, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tokio::sync::RwLock;

struct Host {
    engine: RwLock<Arc<Engine>>,
    dir: PathBuf,
    hostname: Option<String>,
    dropped: Mutex<Vec<PathBuf>>,
    queue: send::Queue,
    quit: MenuItem<tauri::Wry>,
    show: MenuItem<tauri::Wry>,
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
            GetComputerNameExW(ComputerNamePhysicalDnsHostname, std::ptr::null_mut(), &mut len);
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
fn focus(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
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
        std::process::Command::new("xdg-open")
            .arg(target)
            .spawn()?;
    }
    Ok(())
}
impl Host {
    fn decorate(&self, view: Value) -> Value {
        let mut v = self.queue.attach(view);
        if let Some(name) = &self.hostname {
            v["hostname"] = json!(name);
        }
        v
    }
    async fn perform(&self, a: Value) -> Result<Value> {
        let op = a["op"].as_str().context("invalid")?;
        let peer = a["id"].as_str().unwrap_or_default();
        if op == "network" {
            let mut engine = self.engine.write().await;
            let online = a["value"] == true;
            if engine.internet() != online {
                ensure!(!self.queue.running() && !engine.busy(), "busy");
                let seed = identity::load(&self.dir)?;
                let inbox = engine.inbox().to_path_buf();
                let prev = engine.internet();
                engine.close().await;
                match Engine::open(*seed, self.dir.clone(), inbox.clone(), online).await {
                    Ok(new) => *engine = new,
                    Err(err) => {
                        *engine = Engine::open(*seed, self.dir.clone(), inbox, prev).await?;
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
                let engine = self.engine.read().await;
                let request = &a["request"];
                if matches!(request["op"].as_str(), Some("login" | "redeem" | "leave"))
                    || (request["op"] == "remove" && request["target"] == engine.id())
                {
                    ensure!(!self.queue.running() && !engine.busy(), "busy");
                    self.queue.clear()?;
                }
                return engine.directory_action(request.clone()).await;
            }
            "batchStop" => self.queue.stop(&app)?,
            "batchRetry" => self.queue.run(app.clone(), peer, None).await?,
            "batchClear" => self.queue.clear()?,
            "labels" => {
                self.show.set_text(a["show"].as_str().context("invalid")?)?;
                self.quit.set_text(a["quit"].as_str().context("invalid")?)?;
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
            "dropInfo" => {
                let files = self.dropped.lock().map_err(|_| anyhow::anyhow!("busy"))?;
                return Ok(json!(
                    files
                        .iter()
                        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy()))
                        .collect::<Vec<_>>()
                ));
            }
            "discard" => self
                .dropped
                .lock()
                .map_err(|_| anyhow::anyhow!("busy"))?
                .clear(),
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
                    _ => std::mem::take(
                        &mut *self.dropped.lock().map_err(|_| anyhow::anyhow!("busy"))?,
                    ),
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
async fn device(state: tauri::State<'_, Host>, args: Value) -> Result<Value, String> {
    state
        .perform(args)
        .await
        .map_err(|e| Engine::public_error(&e))
}
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| focus(app)))
        .invoke_handler(tauri::generate_handler![device])
        .setup(|app| {
            let dirs = ProjectDirs::from("app", "Relayleaf", "Relayleaf").context("data")?;
            let dir = dirs.data_local_dir().to_owned();
            fs::create_dir_all(&dir)?;
            let user = UserDirs::new().context("home")?;
            let inbox = user
                .download_dir()
                .unwrap_or(user.home_dir())
                .join("Relayleaf");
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
            let quit = MenuItem::with_id(
                app,
                "quit",
                labels["quit"].as_str().context("quit")?,
                true,
                None::<&str>,
            )?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().context("icon")?.clone())
                .tooltip(app.package_info().name.clone())
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| match ev.id().as_ref() {
                    "show" => focus(app),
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
            app.manage(Host {
                engine: RwLock::new(engine),
                dir,
                hostname: detect_hostname(),
                dropped: Mutex::new(vec![]),
                queue: Default::default(),
                quit,
                show,
            });
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut last = String::new();
                loop {
                    tokio::time::sleep(Duration::from_millis(900)).await;
                    let view = handle.state::<Host>().engine.read().await.view();
                    let request = view["requests"][0]["id"].as_str().unwrap_or("");
                    if !request.is_empty() && request != last {
                        focus(&handle)
                    }
                    last = request.into();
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
                let _ = tauri::Emitter::emit(window, "files-hover", false);
                if let Some(host) = window.try_state::<Host>()
                    && let Ok(mut saved) = host.dropped.lock()
                {
                    *saved = paths.clone();
                    let _ = tauri::Emitter::emit(window, "files-ready", ());
                }
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("desktop startup");
}
