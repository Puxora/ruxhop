//! Authenticated device group and file transfer engine. No HTTP file server.
#[cfg(not(target_os = "ios"))]
mod center;
pub mod clipboard;
mod directory;
mod discovery;
mod mobile;
mod network;
mod pairing;
mod state;
#[cfg(test)]
mod tests;
mod transfer;

use anyhow::{Context, Result, ensure};
use iroh::{Endpoint, RelayMode, SecretKey, endpoint::presets};
pub use ruxhop_wire::BatchInfo;
use ruxhop_wire::{ALPN, Member};
use serde_json::{Value, json};
use state::{Disk, State, now};
use std::{
    collections::HashMap,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};
use tokio::sync::{Notify, Semaphore};

pub struct Engine {
    pub(crate) ep: Endpoint,
    dir: PathBuf,
    inbox: PathBuf,
    internet: bool,
    data: Mutex<State>,
    wake: Notify,
    #[cfg(not(target_os = "ios"))]
    management: tokio::sync::Mutex<()>,
    #[cfg(not(target_os = "ios"))]
    http: tokio::sync::OnceCell<reqwest::Client>,
    limit: Arc<Semaphore>,
    hints: Mutex<HashMap<String, (SocketAddr, u64)>>,
    clipboard_tx: tokio::sync::broadcast::Sender<clipboard::ClipboardEvent>,
    pub(crate) port: u16,
}
pub fn new_secret() -> [u8; 32] {
    rand::random()
}
impl Engine {
    pub async fn open(
        seed: [u8; 32],
        dir: PathBuf,
        inbox: PathBuf,
        internet: bool,
    ) -> Result<Arc<Self>> {
        let key = SecretKey::from_bytes(&seed);
        let disk = Disk::load(&dir)?;
        std::fs::create_dir_all(&inbox)?;
        let port = 32000 + u16::from_be_bytes(key.public().as_bytes()[..2].try_into()?) % 27000;
        let builder = || {
            let b = Endpoint::builder(presets::N0)
                .secret_key(key.clone())
                .alpns(vec![ALPN.to_vec()]);
            if internet {
                b
            } else {
                b.clear_address_lookup().relay_mode(RelayMode::Disabled)
            }
        };
        let ep = match builder().bind_addr(format!("0.0.0.0:{port}"))?.bind().await {
            Ok(ep) => ep,
            Err(_) => builder().bind().await?,
        };
        let port = ep
            .bound_sockets()
            .iter()
            .find(|a| a.is_ipv4())
            .context("bind")?
            .port();
        let this = Arc::new(Self {
            ep,
            data: Mutex::new(State {
                disk,
                ..Default::default()
            }),
            dir,
            inbox,
            internet,
            port,
            wake: Notify::new(),
            #[cfg(not(target_os = "ios"))]
            management: Default::default(),
            #[cfg(not(target_os = "ios"))]
            http: Default::default(),
            limit: Arc::new(Semaphore::new(24)),
            hints: Mutex::new(HashMap::new()),
            clipboard_tx: tokio::sync::broadcast::channel(32).0,
        });
        this.start();
        #[cfg(not(target_os = "ios"))]
        this.heartbeat();
        Ok(this)
    }
    pub fn id(&self) -> String {
        self.ep.id().to_string()
    }
    fn lock(&self) -> MutexGuard<'_, State> {
        self.data.lock().unwrap_or_else(|p| p.into_inner())
    }
    fn describe(&self, name: &str, kind: &str) -> Result<Member> {
        let member = Member {
            id: self.id(),
            name: name.trim().to_owned(),
            kind: kind.into(),
            hints: self.local_hints(),
        };
        member.check()?;
        Ok(member)
    }
    pub async fn close(&self) {
        self.ep.close().await;
        let _ = self.lock().disk.save(&self.dir);
    }
    pub fn action(self: &Arc<Self>, args: Value) -> Result<Value> {
        let arg = |k: &str| args[k].as_str().unwrap_or("");
        let id = arg("id");
        let name = arg("name");
        match arg("op") {
            "view" => {}
            "create" => self.create(name, arg("kind"))?,
            "invite" => self.invite()?,
            "cancelInvite" => self.lock().invite = None,
            "join" => self.begin_join(arg("ticket"), name, arg("kind"))?,
            "answer" => self.answer(id, args["yes"] == true)?,
            "revoke" => self.revoke(id)?,
            "preference" => self.preference(id, name, args["auto"] == true)?,
            "autoAll" => self.set_auto_all(args["value"] == true)?,
            "refresh" => self.wake.notify_one(),
            "dismiss" => self.lock().error = None,
            "clear" => self.clear_history()?,
            "removeHistory" => self.remove_history(id)?,
            "clipboardRemove" => self.remove_clipboard(id)?,
            "clipboardClear" => self.clear_clipboard(),
            "cancel" => {
                let mut s = self.lock();
                if s.jobs.contains_key(id) {
                    s.cancelled.insert(id.into());
                }
            }
            "reset" => {
                let mut s = self.lock();
                ensure!(
                    s.jobs.is_empty() && s.pending.is_empty() && s.joining.is_none(),
                    "busy"
                );
                ensure!(s.disk.center.is_none(), "bound");
                ensure!(
                    s.disk.revoked
                        || s.disk
                            .group
                            .as_ref()
                            .is_some_and(|g| g.member(&self.id()).is_none()),
                    "bound"
                );
                Disk::default().save(&self.dir)?;
                *s = State::default();
            }
            _ => anyhow::bail!("invalid"),
        }
        Ok(self.view())
    }

    pub fn inbox(&self) -> &std::path::Path {
        &self.inbox
    }
    pub fn internet(&self) -> bool {
        self.internet
    }
    pub fn busy(&self) -> bool {
        let s = self.lock();
        !s.jobs.is_empty() || !s.pending.is_empty() || s.joining.is_some()
    }
    pub fn public_error(e: &anyhow::Error) -> String {
        let code = e.to_string();
        match code.as_str() {
            "name" | "owner" | "busy" | "expired" | "bound" | "invalid" | "no_group"
            | "unknown" | "invite" | "filename" | "file" | "denied" | "offline" | "save"
            | "cancelled" | "limit" | "address" | "removed" | "centerOffline" | "credentials"
            | "rate" | "conflict" | "clock" | "missing" | "updateCheckFailed"
            | "shortcutConflict" | "shortcutInvalid" => code,
            _ => "failed".into(),
        }
    }
}
