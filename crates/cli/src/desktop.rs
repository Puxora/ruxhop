pub use crate::common::{Language, terminal_options};
use crate::{
    args::ConfigAction,
    targets,
    terminal::{Screen, Tone::*},
    ui::{self, safe, short, text},
};
use anyhow::{Context, Result};
pub use ruxhop_client::control::Call;
use serde_json::{Value, json};
pub struct Paths {
    pub root: std::path::PathBuf,
}
impl Paths {
    pub fn load() -> Result<Self> {
        let dirs = directories::ProjectDirs::from("app", "RuxHop", "RuxHop").context("home")?;
        Ok(Self {
            root: dirs.data_local_dir().to_owned(),
        })
    }
}

/// This process holds no signing keys and never starts another Engine.
pub struct Client;
impl Client {
    pub async fn open(_: &Paths) -> Result<Self> {
        Ok(Self)
    }
    pub async fn close(&self) {}
    pub async fn call(&self, call: Call) -> Result<Value> {
        self.request(call, |_, _| {}).await
    }
    pub async fn request(&self, call: Call, progress: impl FnMut(&Value, &Value)) -> Result<Value> {
        ruxhop_client::desktop::request(call, progress).await
    }
}
pub async fn config(_: &Paths, client: &Client, action: ConfigAction, v: &Value) -> Result<Value> {
    match action {
        ConfigAction::List => {
            let mut cfg = v["config"].clone();
            cfg["allow"] = targets::devices(v)?
                .iter()
                .filter(|d| d["auto"] == true)
                .map(|d| json!({"id":d["id"],"name":d["name"]}))
                .collect();
            Ok(cfg)
        }
        ConfigAction::Allow { device } => {
            client
                .call(Call::Allow(targets::id(v, &device)?, true))
                .await
        }
        ConfigAction::Deny { device } => {
            client
                .call(Call::Allow(targets::id(v, &device)?, false))
                .await
        }
    }
}
pub fn list(l: Language, cfg: &Value) {
    let t = Screen::out();
    if let Some(allowed) = cfg["auto"].as_bool() {
        let label = if allowed {
            l.t("已允许自动接收", "Auto-receive allowed")
        } else {
            l.t("已移出自动接收名单", "Removed from allow list")
        };
        println!("{}  {}", t.paint(Good, label), short(text(&cfg["id"])));
        return;
    }
    println!("{}", t.section(l.t("桌面设置", "Desktop settings"), ""));
    println!(
        "{}",
        t.field(l.t("接收目录", "Inbox"), safe(text(&cfg["receive-dir"])))
    );
    println!(
        "{}",
        t.field(
            l.t("接收策略", "Receive"),
            ui::mode(l, &cfg["auto-receive"])
        )
    );
    for d in cfg["allow"].as_array().into_iter().flatten() {
        println!("{}", t.field(short(text(&d["id"])), safe(text(&d["name"]))));
    }
}
