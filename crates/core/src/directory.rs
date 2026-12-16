use super::*;
use serde::{Deserialize, Serialize};
use state::State;
use std::collections::HashSet;

#[derive(Clone, Serialize, Deserialize)]
pub struct PoolInfo {
    pub community: bool,
    pub region: String,
    pub source: String,
    pub account_mbps: u32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Directory {
    #[serde(default)]
    pub pool: Option<PoolInfo>,
    #[serde(default)]
    pub providers: std::collections::BTreeMap<String, bool>,
    #[serde(default)]
    pub identities: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub relay: Option<String>,
    pub account: String,
    pub registration: String,
    pub expires: u64,
    pub members: Vec<Entry>,
    #[serde(default)]
    pub blocked: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    #[serde(flatten)]
    pub device: Member,
    pub last: u64,
    pub until: u64,
}
impl Directory {
    pub fn valid(&self) -> bool {
        !self.blocked && self.expires > now()
    }
    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.members
            .iter()
            .find(|e| e.device.id == id && (e.until == 0 || e.until > now()))
    }
    pub fn check(&self, me: &str) -> Result<()> {
        ensure!(
            self.members.len() <= 48
                && self.entry(me).is_some()
                && self.valid()
                && self.expires <= now() + 86520,
            "invalid"
        );
        transport::configured_relay(true, Some(self))?;
        let mut ids = HashSet::new();
        for e in &self.members {
            e.device.check()?;
            ensure!(
                e.device.hints.is_empty() && ids.insert(&e.device.id),
                "invalid"
            );
        }
        Ok(())
    }
}
impl State {
    pub fn members(&self) -> Box<dyn Iterator<Item = &Member> + '_> {
        if let Some(c) = &self.disk.center {
            Box::new(
                c.members
                    .iter()
                    .filter(|e| e.until == 0 || e.until > now())
                    .map(|e| &e.device),
            )
        } else {
            Box::new(self.disk.group.iter().flat_map(|g| &g.members))
        }
    }
    pub fn authorized(&self) -> bool {
        self.disk
            .center
            .as_ref()
            .map_or(!self.disk.revoked, Directory::valid)
    }
    pub fn can_invite(&self, id: &str) -> bool {
        self.authorized()
            && (self.disk.center.is_some()
                || self.disk.group.as_ref().is_some_and(|g| g.owner == id))
    }
    pub fn auto_receive(&self, id: &str) -> bool {
        if self.disk.center.is_some() {
            self.disk.center_auto.contains(id)
        } else {
            self.disk.auto.contains(id)
        }
    }
    pub fn display<'a>(&'a self, m: &'a Member) -> &'a String {
        if self.disk.center.is_some() {
            &m.name
        } else {
            self.disk.alias.get(&m.id).unwrap_or(&m.name)
        }
    }
    fn boundary(&mut self) {
        // History pulls must never expose the previous account's clipboard.
        self.clipboard.clear();
        self.clipboard_seq = self.clipboard_seq.wrapping_add(1);
        self.pending.clear();
        self.active.clear();
        self.guests.clear();
        self.invite = None;
        self.cancelled.extend(self.jobs.keys().cloned());
    }
}
impl Engine {
    pub fn leave_directory(&self) -> Result<()> {
        let mut s = self.lock();
        ensure!(s.disk.center.is_some(), "invalid");
        s.boundary();
        s.disk.edit(&self.dir, |d| {
            d.center = None;
            d.center_auto.clear();
            Ok(())
        })?;
        self.wake.notify_one();
        Ok(())
    }
    pub fn block_directory(&self) {
        let mut s = self.lock();
        if let Some(c) = s.disk.center.as_mut() {
            c.blocked = true;
            s.boundary();
            let _ = s.disk.save(&self.dir);
        }
    }
    pub fn update_directory(&self, mut data: Directory) -> Result<()> {
        data.check(&self.id())?;
        data.blocked = false;
        let mut s = self.lock();
        let changed = s.disk.center.as_ref().is_none_or(|old| {
            !old.valid()
                || old
                    .members
                    .iter()
                    .map(|e| &e.device)
                    .ne(data.members.iter().map(|e| &e.device))
        });
        let new_login = s
            .disk
            .center
            .as_ref()
            .is_none_or(|old| old.registration != data.registration || old.url != data.url);
        if new_login {
            s.boundary();
        } else if s
            .disk
            .center
            .as_ref()
            .is_some_and(|old| old.relay != data.relay)
        {
            s.invite = None;
            s.guests.clear();
        }
        s.disk.edit(&self.dir, |d| {
            if new_login {
                d.center_auto.clear();
            }
            d.center_auto.retain(|id| data.entry(id).is_some());
            d.center = Some(data);
            Ok(())
        })?;
        s.disconnected = false;
        if changed {
            self.wake.notify_one();
        }
        Ok(())
    }
}
