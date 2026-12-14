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
    dropped: Mutex<Vec<PathBuf>>,
    queue: send::Queue,
    quit: MenuItem<tauri::Wry>,
    show: MenuItem<tauri::Wry>,
}
fn focus(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}
impl Host {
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
            return Ok(self.queue.attach(engine.view()));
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
            _ => return app.action(a).map(|v| self.queue.attach(v)),
        }
        Ok(self.queue.attach(app.view()))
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
            WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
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
