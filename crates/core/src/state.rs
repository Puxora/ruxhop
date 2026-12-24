use crate::Engine;
use anyhow::{Context, Result, ensure};
use iroh::SecretKey;
use ruxhop_wire::{Group, Member, Ticket, valid_name};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::oneshot;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn token() -> String {
    hex::encode(rand::random::<[u8; 16]>())
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Disk {
    pub center: Option<crate::directory::Directory>,
    pub center_auto: HashSet<String>,
    pub group: Option<Group>,
    pub revoked: bool,
    pub auto: HashSet<String>,
    #[serde(default = "default_true")]
    pub auto_all: bool,
    pub alias: HashMap<String, String>,
    pub recent: Vec<Job>,
    pub last: HashMap<String, u64>,
}
impl Default for Disk {
    fn default() -> Self {
        Self {
            center: None,
            center_auto: HashSet::new(),
            group: None,
            revoked: false,
            auto: HashSet::new(),
            auto_all: true,
            alias: HashMap::new(),
            recent: Vec::new(),
            last: HashMap::new(),
        }
    }
}
impl Disk {
    pub fn load(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let path = dir.join("devices.json");
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        let disk: Self = serde_json::from_slice(&fs::read(path)?)?;
        if let Some(g) = &disk.group {
            g.check(&g.owner)?
        }
        Ok(disk)
    }
    pub fn save(&self, dir: &Path) -> Result<()> {
        let temp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(temp.as_file(), self)?;
        temp.as_file().sync_all()?;
        temp.persist(dir.join("devices.json"))?;
        Ok(())
    }
    pub fn migrate_peer_owned(&mut self, dir: &Path, key: &SecretKey) -> Result<()> {
        if self.center.is_some() {
            return Ok(());
        }
        let me = key.public().to_string();
        if self.revoked {
            self.edit(dir, |d| {
                d.group = None;
                d.revoked = false;
                d.auto.clear();
                d.alias.clear();
                Ok(())
            })?;
            return Ok(());
        }
        let Some(existing) = &self.group else {
            return Ok(());
        };
        if existing.owner == me {
            return Ok(());
        }
        if existing.member(&me).is_none() {
            self.edit(dir, |d| {
                d.group = None;
                d.auto.clear();
                d.alias.clear();
                Ok(())
            })?;
            return Ok(());
        }
        let members = existing.members.clone();
        self.edit(dir, |d| {
            let mut g = Group {
                owner: me.clone(),
                version: 0,
                members,
                signature: String::new(),
            };
            g.sign(key)?;
            d.group = Some(g);
            d.revoked = false;
            Ok(())
        })
    }
    pub fn edit(&mut self, dir: &Path, f: impl FnOnce(&mut Disk) -> Result<()>) -> Result<()> {
        let mut copy = self.clone();
        f(&mut copy)?;
        copy.save(dir)?;
        *self = copy;
        Ok(())
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub peer: String,
    #[serde(default, rename = "peerName", skip_serializing_if = "Option::is_none")]
    pub peer_name: Option<String>,
    pub name: String,
    pub size: u64,
    pub done: u64,
    #[serde(default)]
    pub prepared: u64,
    pub incoming: bool,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub time: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch: Option<ruxhop_wire::BatchInfo>,
}
pub struct Pending {
    pub details: Value,
    pub answer: oneshot::Sender<bool>,
}
pub struct Invite {
    pub ticket: Ticket,
    pub until: u64,
    pub locator: String,
    pub guest_only: bool,
    pub center_url: Option<String>,
}
#[derive(Default)]
pub struct State {
    pub disconnected: bool,
    pub disk: Disk,
    pub pending: HashMap<String, Pending>,
    pub connection_invite: Option<String>,
    pub jobs: HashMap<String, Job>,
    pub cancelled: HashSet<String>,
    pub batches: crate::batches::Batches,
    pub receiving: HashSet<String>,
    pub guests: HashMap<String, (Member, u64)>,
    pub active: HashMap<String, u64>,
    pub probing: HashMap<String, (std::time::Instant, oneshot::Sender<()>)>,
    pub peer_directory_refresh_at: Option<std::time::Instant>,
    pub invite: Option<Invite>,
    pub joining: Option<String>,
    pub error: Option<String>,
    pub clipboard: Vec<crate::clipboard::ClipboardEntry>,
    pub clipboard_seq: u64,
}
impl State {
    pub fn member(&self, id: &str) -> Option<&Member> {
        if let Some((m, t)) = self.guests.get(id)
            && *t > now()
        {
            return Some(m);
        }
        if let Some(c) = &self.disk.center {
            return c.entry(id).map(|e| &e.device);
        }
        self.disk.group.as_ref()?.member(id)
    }
    pub fn online(&mut self, peer: &str) {
        self.active.insert(peer.into(), now());
        self.disk.last.insert(peer.to_owned(), now());
    }
    pub fn trusted(&self, me: &str, peer: &str) -> bool {
        self.authorized() && me != peer && self.member(me).is_some() && self.member(peer).is_some()
    }
}
// A peer can cancel while its approval dialog is still open.
struct PendingGuard<'a>(&'a Engine, String);
impl Drop for PendingGuard<'_> {
    fn drop(&mut self) {
        self.0.lock().pending.remove(&self.1);
    }
}
impl Engine {
    pub fn view(&self) -> Value {
        let s = self.lock();
        let me = self.id();
        let center = s.disk.center.as_ref();
        let group = s.disk.group.as_ref().filter(|_| center.is_none());
        let revoked =
            center.is_none() && (s.disk.revoked || group.is_some() && s.member(&me).is_none());
        let mut devices = Vec::new();
        if !revoked && center.is_none_or(|c| !c.blocked) {
            for m in s.members().chain(
                s.guests
                    .values()
                    .filter(|(_, end)| *end > now())
                    .map(|(m, _)| m),
            ) {
                if m.id == me {
                    continue;
                }
                let online = s.authorized()
                    && (s
                        .active
                        .get(&m.id)
                        .is_some_and(|at| now().saturating_sub(*at) < 42)
                        || s.jobs.values().any(|job| {
                            job.peer == m.id
                                && matches!(
                                    job.status.as_str(),
                                    "sending" | "receiving" | "verifying"
                                )
                        }));
                let link = if online {
                    self.conns.lock().ok().and_then(|map| {
                        map.get(&m.id)
                            .filter(|c| c.close_reason().is_none())
                            .map(|c| c.snapshot())
                    })
                } else {
                    None
                };
                let route = link.as_ref().and_then(|p| p.route);
                let entry = center.and_then(|c| c.entry(&m.id));
                devices.push(json!({
                    "id": m.id, "kind": m.kind, "name": s.display(m), "guest": s.guests.contains_key(&m.id),
                    "auto": s.auto_receive(&m.id), "last": entry.map(|e| e.last).or_else(|| s.disk.last.get(&m.id).copied()),
                    "online": online, "centerOnline": entry.is_some_and(|e| e.recently_seen_at(now())),
                    "probing": s.probing.contains_key(&m.id), "route": route, "link": link,
                }));
            }
        }
        let invite = s.invite.as_ref().filter(|i| i.until > now()).map(|i| {
            json!({
                "ticket":i.ticket.encode().ok(),"until":i.until,"code":i.locator,
                "guest":i.guest_only, "port":self.port(), "url":i.center_url
            })
        });
        #[cfg(target_os = "ios")]
        let discovery = self
            .peer_service(&s)
            .map(|(tag, port)| json!({"tag":tag,"port":port}));
        let mut jobs: Vec<_> = s.jobs.values().collect();
        jobs.sort_by_key(|j| std::cmp::Reverse(j.time));
        let view = json!({"id":me,"me":s.member(&me).map(|m|&m.name),"owner":group.map(|g|&g.owner),"revoked":revoked,
            "center":center.map(|c|json!({"url":c.url,"account":c.account,"relay":c.relay,"pool":c.pool,"watchEnabled":c.presence.is_some(),"providers":c.providers,"identities":c.identities,"blocked":c.blocked,"temporary":c.temporary,"expires":c.expires,"disconnected":s.disconnected})),
            "internet":self.internet,"autoAll":s.disk.auto_all,"devices":devices,"invite":invite,"joining":s.joining,
            "requests":s.pending.values().map(|p|&p.details).collect::<Vec<_>>(),
            "jobs":jobs,"recent":s.disk.recent,"error":s.error,"inbox":self.inbox,
            "clipboard":s.clipboard.iter().map(crate::clipboard::ClipboardEntry::to_view_json).collect::<Vec<_>>(),
            "clipboardSeq":s.clipboard_seq});
        #[cfg(target_os = "ios")]
        let view = {
            let mut result = view;
            result["peerService"] = json!(discovery);
            result
        };
        view
    }
    pub fn create(&self, name: &str, kind: &str) -> Result<()> {
        let mut s = self.lock();
        ensure!(
            s.disk.center.is_none() && s.disk.group.is_none() && s.joining.is_none(),
            "bound"
        );
        let me = self.describe(name, kind)?;
        let mut g = Group {
            owner: self.id(),
            version: 0,
            members: vec![me],
            signature: String::new(),
        };
        g.sign(self.ep().secret_key())?;
        s.disk.edit(&self.dir, |d| {
            d.group = Some(g);
            Ok(())
        })
    }
    pub fn rename_group_owner(&self, name: &str) -> Result<()> {
        ensure!(valid_name(name), "name");
        let me = self.id();
        let mut state = self.lock();
        ensure!(state.disk.center.is_none(), "bound");
        state.disk.edit(&self.dir, |disk| {
            let group = disk.group.as_mut().context("no_group")?;
            ensure!(group.owner == me, "owner");
            group
                .members
                .iter_mut()
                .find(|m| m.id == me)
                .context("unknown")?
                .name = name.into();
            group.sign(self.ep().secret_key())
        })?;
        self.wake.notify_one();
        Ok(())
    }
    pub fn invite(&self) -> Result<()> {
        self.make_invite(false)
    }
    pub(crate) fn make_invite(&self, guest_only: bool) -> Result<()> {
        let mut s = self.lock();
        ensure!(s.can_invite(&self.id()), "owner");
        // Anonymous tickets use public discovery. A pinned relay requires an
        // enrolled endpoint, so private accounts use device grants instead.
        ensure!(
            s.disk.center.as_ref().is_none_or(|c| c.relay.is_none()),
            "denied"
        );
        ensure!(
            !s.pending.values().any(|p| p.details["type"] == "join"),
            "busy"
        );
        let ticket = Ticket {
            owner: self.id(),
            nonce: hex::encode(rand::random::<[u8; 24]>()),
            hints: self.local_hints(),
        };
        let locator = format!("{:09}", rand::random_range(0..1_000_000_000));
        s.invite = Some(Invite {
            ticket,
            until: now() + 300,
            locator,
            guest_only,
            center_url: None,
        });
        self.rediscover
            .send_modify(|epoch| *epoch = epoch.wrapping_add(1));
        Ok(())
    }
    pub fn keep_invite(&self) -> Result<()> {
        {
            let mut s = self.lock();
            if s.invite
                .as_ref()
                .is_some_and(|invite| !invite.guest_only && invite.until > now())
            {
                ensure!(s.can_invite(&self.id()), "owner");
                ensure!(
                    s.disk.center.as_ref().is_none_or(|c| c.relay.is_none()),
                    "denied"
                );
                if let Some(invite) = s.invite.as_mut() {
                    invite.until = now() + 300;
                }
                return Ok(());
            }
        }
        self.invite()
    }
    pub fn answer(&self, id: &str, yes: bool) -> Result<()> {
        let p = self.lock().pending.remove(id).context("expired")?;
        p.answer.send(yes).map_err(|_| anyhow::anyhow!("expired"))
    }
    pub fn revoke(&self, peer: &str) -> Result<()> {
        let mut s = self.lock();
        ensure!(self.id() != peer, "owner");
        ensure!(s.can_invite(&self.id()), "owner");
        if s.guests.remove(peer).is_some() {
            s.active.remove(peer);
            drop(s);
            self.drop_conn(peer);
            return Ok(());
        }
        ensure!(s.disk.center.is_none(), "owner");
        s.disk.edit(&self.dir, |d| {
            let g = d.group.as_mut().context("no_group")?;
            ensure!(g.member(peer).is_some(), "unknown");
            g.members.retain(|m| m.id != peer);
            d.auto.remove(peer);
            d.alias.remove(peer);
            g.sign(self.ep().secret_key())
        })?;
        s.active.remove(peer);
        drop(s);
        self.drop_conn(peer);
        self.wake.notify_one();
        Ok(())
    }
    pub fn leave_group(&self) -> Result<()> {
        let peers: Vec<String> = {
            let mut s = self.lock();
            ensure!(
                s.jobs.is_empty() && s.pending.is_empty() && s.joining.is_none(),
                "busy"
            );
            ensure!(s.disk.center.is_none(), "bound");
            let g = s.disk.group.as_ref().context("no_group")?;
            let me = self.id();
            let mut ids: Vec<String> = g
                .members
                .iter()
                .filter(|m| m.id != me)
                .map(|m| m.id.clone())
                .collect();
            ids.extend(s.guests.keys().cloned());
            s.disk.edit(&self.dir, |d| {
                d.group = None;
                d.auto.clear();
                d.alias.clear();
                d.revoked = false;
                Ok(())
            })?;
            s.invite = None;
            s.guests.clear();
            s.active.clear();
            ids
        };
        for peer in peers {
            self.drop_conn(&peer);
        }
        self.wake.notify_one();
        Ok(())
    }
    pub fn remove_local_peer(&self, peer: &str) -> Result<bool> {
        let mut s = self.lock();
        if s.disk.center.is_some() {
            return Ok(false);
        }
        let me = self.id();
        let present = s
            .disk
            .group
            .as_ref()
            .is_some_and(|g| g.owner == me && g.member(peer).is_some() && peer != me);
        if !present {
            return Ok(false);
        }
        s.disk.edit(&self.dir, |d| {
            let g = d.group.as_mut().context("no_group")?;
            g.members.retain(|m| m.id != peer);
            d.auto.remove(peer);
            d.alias.remove(peer);
            g.sign(self.ep().secret_key())
        })?;
        s.active.remove(peer);
        drop(s);
        self.drop_conn(peer);
        Ok(true)
    }
    pub fn apply_group(&self, g: Group) -> Result<()> {
        let mut s = self.lock();
        ensure!(s.disk.center.is_none(), "foreign");
        let current = s.disk.group.as_ref().context("no_group")?;
        ensure!(current.owner == g.owner, "foreign");
        if current.version >= g.version {
            return Ok(());
        }
        g.check(&current.owner)?;
        s.disk.edit(&self.dir, |d| {
            d.auto.retain(|k| g.member(k).is_some());
            d.alias.retain(|k, _| g.member(k).is_some());
            d.group = Some(g);
            Ok(())
        })?;
        self.wake.notify_one();
        Ok(())
    }
    pub fn preference(&self, peer: &str, name: &str, auto: bool) -> Result<()> {
        let mut s = self.lock();
        ensure!(
            s.member(peer).is_some_and(|m| m.kind != "web") && valid_name(name),
            "name"
        );
        s.disk.edit(&self.dir, |d| {
            let allowed = if d.center.is_some() {
                &mut d.center_auto
            } else {
                d.alias.insert(peer.into(), name.trim().into());
                &mut d.auto
            };
            if auto {
                allowed.insert(peer.into());
            } else {
                allowed.remove(peer);
            }
            Ok(())
        })
    }
    /// Replace a set chosen in one terminal interaction in a single disk edit.
    pub fn set_auto_senders(&self, ids: Vec<String>) -> Result<()> {
        let mut s = self.lock();
        let me = self.id();
        for id in &ids {
            ensure!(
                id != &me
                    && s.trusted(&me, id)
                    && !s.guests.contains_key(id)
                    && s.member(id).is_some_and(|m| m.kind != "web"),
                "unknown"
            );
        }
        s.disk.edit(&self.dir, |disk| {
            let allowed = if disk.center.is_some() {
                &mut disk.center_auto
            } else {
                &mut disk.auto
            };
            *allowed = ids.into_iter().collect();
            Ok(())
        })
    }
    pub fn set_auto_all(&self, enabled: bool) -> Result<()> {
        self.lock().disk.edit(&self.dir, |d| {
            d.auto_all = enabled;
            Ok(())
        })
    }
    pub fn clear_history(&self) -> Result<()> {
        self.lock().disk.edit(&self.dir, |d| {
            d.recent.clear();
            Ok(())
        })
    }
    pub fn remove_history(&self, id: &str) -> Result<()> {
        ensure!(!id.is_empty(), "invalid");
        self.lock().disk.edit(&self.dir, |d| {
            d.recent.retain(|j| j.id != id);
            Ok(())
        })
    }
    pub fn history_path(&self, id: &str) -> Option<std::path::PathBuf> {
        let s = self.lock();
        let job = s
            .disk
            .recent
            .iter()
            .find(|j| j.id == id)
            .or_else(|| s.jobs.get(id))?;
        if let Some(path) = &job.path {
            return Some(std::path::PathBuf::from(path));
        }
        if job.incoming && job.status == "done" {
            return Some(self.inbox.join(&job.name));
        }
        None
    }
    pub fn set_job_path(&self, id: &str, path: &Path) {
        if let Some(j) = self.lock().jobs.get_mut(id) {
            j.path = Some(path.to_string_lossy().into_owned());
        }
    }
    pub fn progress(&self, id: &str, done: u64, status: &str) -> Result<()> {
        let mut s = self.lock();
        let j = s.jobs.get(id).context("cancelled")?;
        ensure!(
            !s.cancelled.contains(id) && s.trusted(&self.id(), &j.peer),
            "cancelled"
        );
        if let Some(j) = s.jobs.get_mut(id) {
            j.done = done;
            j.status = status.into();
        }
        Ok(())
    }
    pub fn complete(&self, id: &str, result: &Result<()>) {
        let mut s = self.lock();
        let stopped = s.cancelled.remove(id);
        if let Some(mut j) = s.jobs.remove(id) {
            j.status = match result {
                Ok(()) => {
                    j.done = j.size;
                    "done"
                }
                Err(e) if stopped || ruxhop_wire::transport::cancelled(e) => "cancelled",
                Err(e) if e.to_string() == "denied" => "denied",
                Err(_) => "failed",
            }
            .into();
            if let Err(err) = result {
                j.error = Some(if j.status == "cancelled" {
                    j.status.clone()
                } else {
                    Self::public_error(err)
                });
            }
            if j.incoming && self.incoming_tx.receiver_count() > 0 {
                let _ = self.incoming_tx.send(json!(&j));
            }
            self.remember(&mut s, j);
        }
    }

    fn remember(&self, s: &mut State, job: Job) {
        s.batches.finished(&job);
        s.disk.recent.insert(0, job);
        s.disk.recent.truncate(80);
        if s.disk.save(&self.dir).is_err() {
            s.error = Some("save".into())
        }
    }

    // No transfer job is started for a rejected offer. Retain it locally for
    // headless diagnostics, without announcing an incoming file or a path.
    pub(crate) fn record_refusal(
        &self,
        peer: &str,
        file: &ruxhop_wire::FileInfo,
        reason: ruxhop_wire::Refusal,
    ) {
        let mut state = self.lock();
        if !state.trusted(&self.id(), peer) || state.guests.contains_key(peer) {
            return;
        }
        let peer_name = state.member(peer).map(|m| state.display(m).clone());
        self.remember(
            &mut state,
            Job {
                id: token(),
                incoming: true,
                peer: peer.to_owned(),
                peer_name,
                name: file.name.clone(),
                size: file.size,
                done: 0,
                prepared: 0,
                status: "denied".into(),
                error: Some(reason.code().into()),
                time: now(),
                path: None,
                batch: file.batch.clone(),
            },
        )
    }
    pub async fn ask(&self, details: Value) -> bool {
        self.decision(details).await == Some(true)
    }
    pub(crate) async fn decision(&self, mut details: Value) -> Option<bool> {
        let id = token();
        let (tx, rx) = oneshot::channel();
        details["id"] = json!(id);
        details["until"] = json!(now() + 100);
        {
            let mut s = self.lock();
            if s.pending.len() >= 8 {
                return None;
            }
            s.pending.insert(
                id.clone(),
                Pending {
                    details,
                    answer: tx,
                },
            );
        }
        let _guard = PendingGuard(self, id);
        let result = tokio::time::timeout(std::time::Duration::from_secs(100), rx).await;
        result.ok().and_then(Result::ok)
    }
}
