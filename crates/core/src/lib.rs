//! Authenticated device group and file transfer engine. No HTTP file server.
mod batches;
mod center;
pub mod clipboard;
mod directory;
mod discovery;
pub mod mobile;
mod network;
mod pairing;
mod presence;
mod route_scope;
mod state;
#[cfg(test)]
mod tests;
mod transfer;
mod transport;

use anyhow::{Context, Result, ensure};
pub use center::{CenterProxy, CenterRoute, center_client_builder};
#[cfg(test)]
use iroh::endpoint::presets;
use iroh::{Endpoint, RelayMode, SecretKey};
use ruxhop_wire::{ALPN, Member};
pub use ruxhop_wire::{BatchFile, BatchInfo};
use serde_json::{Value, json};
use state::{Disk, State, now};
use std::{
    collections::HashMap,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};
use tokio::sync::{Notify, Semaphore};
use transport::Transport;

/// Per-process choices applied before opening the first network socket.
/// Existing desktop and mobile clients keep their stored preferences.
#[derive(Clone, Copy, Default)]
pub enum Acceptance {
    #[default]
    Stored,
    Reject,
    Confirm,
    Selected,
    Trusted,
}

#[derive(Default)]
pub struct EngineOptions {
    pub acceptance: Acceptance,
    pub unattended: bool,
    pub disable_clipboard: bool,
    pub max_bytes: Option<u64>,
    /// Report the free bytes available for incoming transfers after any reserve.
    pub available: Option<Box<dyn Fn() -> u64 + Send + Sync>>,
    pub center_proxy: Option<CenterProxy>,
}

pub struct Engine {
    options: EngineOptions,
    transport: tokio::sync::watch::Sender<Transport>,
    dir: PathBuf,
    inbox: PathBuf,
    internet: bool,
    data: Mutex<State>,
    wake: Notify,
    rediscover: tokio::sync::watch::Sender<u64>,
    hash_slots: Semaphore,
    directory_wake: Notify,
    directory_updates: tokio::sync::watch::Sender<()>,
    heartbeat_cancel: tokio::sync::watch::Sender<u64>,
    management: tokio::sync::Mutex<()>,
    http: center::Http,
    limit: Arc<Semaphore>,
    hints: Mutex<HashMap<String, (SocketAddr, u64)>>,
    #[cfg(not(target_os = "ios"))]
    bonjour: bonjour::Bonjour,
    conns: Mutex<HashMap<String, Arc<ruxhop_wire::routes::Tracked>>>,
    clipboard_tx: tokio::sync::broadcast::Sender<clipboard::ClipboardEvent>,
    incoming_tx: tokio::sync::broadcast::Sender<Value>,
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
        Self::open_with_options(seed, dir, inbox, internet, EngineOptions::default()).await
    }

    pub async fn open_with_options(
        seed: [u8; 32],
        dir: PathBuf,
        inbox: PathBuf,
        internet: bool,
        mut options: EngineOptions,
    ) -> Result<Arc<Self>> {
        let key = SecretKey::from_bytes(&seed);
        let mut disk = Disk::load(&dir)?;
        disk.migrate_peer_owned(&dir, &key)?;
        std::fs::create_dir_all(&inbox)?;
        let relay = transport::configured_relay(internet, disk.center.as_ref())?;
        let transport = Transport::bind(key, internet, relay).await?;
        let this = Arc::new(Self {
            http: center::Http::with_proxy(options.center_proxy.take()),
            options,
            transport: tokio::sync::watch::channel(transport).0,
            data: Mutex::new(State {
                disk,
                ..Default::default()
            }),
            dir,
            inbox,
            internet,
            wake: Notify::new(),
            rediscover: tokio::sync::watch::channel(0).0,
            hash_slots: Semaphore::new(2),
            directory_wake: Notify::new(),
            directory_updates: tokio::sync::watch::channel(()).0,
            heartbeat_cancel: tokio::sync::watch::channel(0).0,
            management: Default::default(),
            limit: Arc::new(Semaphore::new(24)),
            hints: Mutex::new(HashMap::new()),
            #[cfg(not(target_os = "ios"))]
            bonjour: Default::default(),
            conns: Mutex::new(HashMap::new()),
            clipboard_tx: tokio::sync::broadcast::channel(32).0,
            incoming_tx: tokio::sync::broadcast::channel(512).0,
        });
        this.start();
        this.heartbeat();
        this.watch_directory();
        Ok(this)
    }
    pub fn id(&self) -> String {
        self.ep().id().to_string()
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
        self.heartbeat_cancel
            .send_modify(|epoch| *epoch = epoch.wrapping_add(1));
        let _guard = self.management.lock().await;
        self.ep().close().await;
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
            "keepInvite" => self.keep_invite()?,
            "cancelInvite" => self.lock().invite = None,
            "join" => self.begin_join(arg("ticket"), name, arg("kind"))?,
            "answer" => self.answer(id, args["yes"] == true)?,
            "revoke" => self.revoke(id)?,
            "leaveGroup" => self.leave_group()?,
            "preference" => self.preference(id, name, args["auto"] == true)?,
            "autoAll" => self.set_auto_all(args["value"] == true)?,
            "refresh" => self.refresh_routes(),
            "refreshPresence" => self.refresh_presence(),
            "resume" => self.resume(),
            "refreshDirectory" => self.directory_wake.notify_one(),
            "dismiss" => self.lock().error = None,
            "clear" => self.clear_history()?,
            "removeHistory" => self.remove_history(id)?,
            "clipboardRemove" => self.remove_clipboard(id)?,
            "clipboardClear" => self.clear_clipboard(),
            "cancelBatch" => self.cancel_transfer(id, true)?,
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

    /// Null signals a new offer/job. Completed jobs carry their receipt even
    /// if a whole batch finishes before the next desktop view refresh.
    pub fn subscribe_incoming(&self) -> tokio::sync::broadcast::Receiver<Value> {
        self.incoming_tx.subscribe()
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
    pub fn registration_error(e: &anyhow::Error) -> Option<&'static str> {
        e.downcast_ref::<center::RegistrationConflict>()
            .map(center::RegistrationConflict::code)
    }
    pub fn public_error(e: &anyhow::Error) -> String {
        if let Some(reason) = e.downcast_ref::<ruxhop_wire::Refusal>() {
            return reason.code().into();
        }
        let code = e.to_string();
        match code.as_str() {
            "batchCancelled"
            | "sourceRead"
            | "sourceChanged"
            | "name"
            | "owner"
            | "busy"
            | "expired"
            | "bound"
            | "invalid"
            | "no_group"
            | "unknown"
            | "invite"
            | "filename"
            | "file"
            | "denied"
            | "offline"
            | "save"
            | "cancelled"
            | "limit"
            | "address"
            | "removed"
            | "centerOffline"
            | "credentials"
            | "centerConnect"
            | "centerTimeout"
            | "connectionCodeBusy"
            | "registrationPending"
            | "rate"
            | "conflict"
            | "clock"
            | "missing"
            | "oauthFailed"
            | "oauthConnect"
            | "oauthGatewayTimeout"
            | "oauthCollectTimeout"
            | "oauthIncomplete"
            | "updateCheckFailed"
            | "updateRate"
            | "updateBusy"
            | "updateDownloadFailed"
            | "updateChecksum"
            | "updateCancelled"
            | "updateStagedMissing"
            | "updateInstallFailed"
            | "updateUnsupported"
            | "shortcutConflict"
            | "shortcutInvalid" => code,
            _ => "failed".into(),
        }
    }
}
#[cfg(not(target_os = "ios"))]
mod bonjour;
