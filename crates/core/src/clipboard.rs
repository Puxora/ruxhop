use super::*;
use iroh::endpoint::{RecvStream, SendStream};
pub use relayleaf_wire::{MAX_CLIPBOARD_IMAGE, MAX_CLIPBOARD_TEXT};
use relayleaf_wire::{ClipboardInfo, Reply, Request, read, write};
use sha2::{Digest, Sha256};
use state::{now, token};
use tokio::time::{Duration, timeout};

const MAX_CLIPBOARD_ITEMS: usize = 30;
const MAX_CLIPBOARD_IMAGES: usize = 10;

#[derive(Clone)]
pub struct ClipboardEntry {
    pub id: String,
    pub peer: String,
    pub peer_name: String,
    pub incoming: bool,
    pub kind: String,
    pub text: Option<String>,
    pub data: Option<Vec<u8>>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub size: usize,
    pub hash: String,
    pub pixel_hash: Option<String>,
    pub time: u64,
}

#[derive(Clone)]
pub struct ClipboardEvent {
    pub id: String,
    pub kind: String,
    pub data: Vec<u8>,
    pub hash: String,
}

impl ClipboardEntry {
    pub fn to_view_json(&self) -> Value {
        json!({
            "id": self.id,
            "peer": self.peer,
            "peerName": self.peer_name,
            "incoming": self.incoming,
            "kind": self.kind,
            "text": self.text,
            "size": self.size,
            "hash": self.hash,
            "time": self.time,
            "width": self.width,
            "height": self.height,
            "hasImage": self.kind == "image/png",
            "loaded": self.data.is_some(),
        })
    }
}

fn push_clipboard_entry(list: &mut Vec<ClipboardEntry>, entry: ClipboardEntry) {
    list.retain(|existing| {
        if existing.hash == entry.hash {
            return false;
        }
        if let (Some(a), Some(b)) = (&existing.pixel_hash, &entry.pixel_hash)
            && a == b
        {
            return false;
        }
        true
    });
    list.insert(0, entry);
    let mut image_count = 0usize;
    list.retain(|item| {
        if item.kind == "image/png" {
            image_count += 1;
            image_count <= MAX_CLIPBOARD_IMAGES
        } else {
            true
        }
    });
    list.truncate(MAX_CLIPBOARD_ITEMS);
}

impl Engine {
    pub fn subscribe_clipboard(&self) -> tokio::sync::broadcast::Receiver<ClipboardEvent> {
        self.clipboard_tx.subscribe()
    }

    pub fn clipboard_entry(&self, id: &str) -> Option<ClipboardEntry> {
        self.lock()
            .clipboard
            .iter()
            .find(|item| item.id == id)
            .cloned()
    }

    pub fn remove_clipboard(&self, id: &str) -> Result<()> {
        ensure!(!id.is_empty(), "invalid");
        let mut s = self.lock();
        s.clipboard.retain(|item| item.id != id);
        s.clipboard_seq = s.clipboard_seq.wrapping_add(1);
        Ok(())
    }

    pub fn clear_clipboard(&self) {
        let mut s = self.lock();
        s.clipboard.clear();
        s.clipboard_seq = s.clipboard_seq.wrapping_add(1);
    }

    fn online_clipboard_targets(&self, s: &State) -> Vec<Member> {
        let me_id = self.id();
        s.members()
            .filter(|m| {
                m.id != me_id
                    && !s.guests.contains_key(&m.id)
                    && s.active
                        .get(&m.id)
                        .is_some_and(|(_, at)| now().saturating_sub(*at) < 42)
            })
            .cloned()
            .collect()
    }

    /// Eagerly pushes clipboard content (used for text and explicit manual UI image sends).
    pub fn broadcast_clipboard(
        self: &Arc<Self>,
        kind: &str,
        bytes: Vec<u8>,
        width: Option<u32>,
        height: Option<u32>,
        pixel_hash: Option<String>,
    ) -> Result<Value> {
        let hash = hex::encode(Sha256::digest(&bytes));
        let id = token();
        let time = now();
        let info = ClipboardInfo {
            id: id.clone(),
            kind: kind.to_owned(),
            size: bytes.len() as u64,
            hash: hash.clone(),
            time,
            width,
            height,
        };
        info.check()?;

        let text = if kind == "text/plain" {
            let s = String::from_utf8(bytes.clone()).map_err(|_| anyhow::anyhow!("invalid"))?;
            ensure!(!s.trim().is_empty(), "invalid");
            Some(s)
        } else {
            None
        };

        let (entry_json, targets): (Value, Vec<Member>) = {
            let mut s = self.lock();
            let me_id = self.id();
            let me_name = s
                .member(&me_id)
                .map(|m| m.name.clone())
                .unwrap_or_default();
            let entry = ClipboardEntry {
                id: id.clone(),
                peer: me_id,
                peer_name: me_name,
                incoming: false,
                kind: kind.to_owned(),
                text,
                data: Some(bytes.clone()),
                width,
                height,
                size: bytes.len(),
                hash,
                pixel_hash,
                time,
            };
            let entry_json = entry.to_view_json();
            push_clipboard_entry(&mut s.clipboard, entry);
            s.clipboard_seq = s.clipboard_seq.wrapping_add(1);
            let targets = self.online_clipboard_targets(&s);
            (entry_json, targets)
        };

        let payload = Arc::new(bytes);
        for target in targets {
            let app = self.clone();
            let item = info.clone();
            let data = payload.clone();
            tokio::spawn(async move {
                let _ = app.push_clipboard_to(&target, item, &data).await;
            });
        }

        Ok(entry_json)
    }

    /// Apple-style lazy sync for OS screenshots: caches PNG locally and sends ONLY lightweight
    /// metadata to online peers; peers pull the full image bytes on demand.
    pub fn announce_clipboard_image(
        self: &Arc<Self>,
        bytes: Vec<u8>,
        width: u32,
        height: u32,
        pixel_hash: String,
    ) -> Result<Value> {
        let hash = hex::encode(Sha256::digest(&bytes));
        let id = token();
        let time = now();
        let info = ClipboardInfo {
            id: id.clone(),
            kind: "image/png".to_owned(),
            size: bytes.len() as u64,
            hash: hash.clone(),
            time,
            width: Some(width),
            height: Some(height),
        };
        info.check()?;

        let (entry_json, targets): (Value, Vec<Member>) = {
            let mut s = self.lock();
            let me_id = self.id();
            let me_name = s
                .member(&me_id)
                .map(|m| m.name.clone())
                .unwrap_or_default();
            let entry = ClipboardEntry {
                id,
                peer: me_id,
                peer_name: me_name,
                incoming: false,
                kind: "image/png".to_owned(),
                text: None,
                data: Some(bytes),
                width: Some(width),
                height: Some(height),
                size: info.size as usize,
                hash,
                pixel_hash: Some(pixel_hash),
                time,
            };
            let entry_json = entry.to_view_json();
            push_clipboard_entry(&mut s.clipboard, entry);
            s.clipboard_seq = s.clipboard_seq.wrapping_add(1);
            let targets = self.online_clipboard_targets(&s);
            (entry_json, targets)
        };

        for target in targets {
            let app = self.clone();
            let item = info.clone();
            tokio::spawn(async move {
                let _ = app.push_clipboard_offer_to(&target, item).await;
            });
        }

        Ok(entry_json)
    }

    /// Fetches a lazy remote clipboard image on demand from its source peer and caches it locally.
    pub async fn fetch_clipboard_entry(&self, id: &str) -> Result<ClipboardEntry> {
        let entry = self.clipboard_entry(id).context("missing")?;
        if entry.data.is_some() {
            return Ok(entry);
        }
        let member = {
            let s = self.lock();
            ensure!(s.trusted(&self.id(), &entry.peer), "unknown");
            s.member(&entry.peer).context("offline")?.clone()
        };
        let conn = timeout(
            Duration::from_secs(12),
            self.connect(&member.id, &member.hints),
        )
        .await
        .map_err(|_| anyhow::anyhow!("offline"))??;
        let (mut tx, mut rx) = timeout(Duration::from_secs(10), conn.open_bi()).await??;
        write(&mut tx, &Request::ClipboardFetch { id: entry.id.clone() }).await?;
        tx.finish()?;

        let Reply::ClipboardData { size } = timeout(Duration::from_secs(10), read(&mut rx)).await??
        else {
            anyhow::bail!("missing");
        };
        ensure!(size > 0 && size <= MAX_CLIPBOARD_IMAGE, "limit");

        let mut data = vec![0u8; size as usize];
        timeout(Duration::from_secs(20), rx.read_exact(&mut data)).await??;
        let actual = hex::encode(Sha256::digest(&data));
        ensure!(actual == entry.hash, "file");

        let updated = {
            let mut s = self.lock();
            s.online(&member.id, network::path(&conn));
            let cloned = if let Some(slot) = s.clipboard.iter_mut().find(|item| item.id == id) {
                slot.data = Some(data.clone());
                slot.size = data.len();
                Some(slot.clone())
            } else {
                None
            };
            if let Some(item) = cloned {
                s.clipboard_seq = s.clipboard_seq.wrapping_add(1);
                item
            } else {
                let mut filled = entry;
                filled.data = Some(data);
                filled
            }
        };
        Ok(updated)
    }

    async fn push_clipboard_to(
        &self,
        member: &Member,
        item: ClipboardInfo,
        data: &[u8],
    ) -> Result<()> {
        let conn = timeout(
            Duration::from_secs(8),
            self.connect(&member.id, &member.hints),
        )
        .await
        .map_err(|_| anyhow::anyhow!("offline"))??;
        let (mut tx, mut rx) = timeout(Duration::from_secs(8), conn.open_bi()).await??;
        write(&mut tx, &Request::Clipboard { item }).await?;
        timeout(Duration::from_secs(15), tx.write_all(data)).await??;
        tx.finish()?;
        let reply: Reply = timeout(Duration::from_secs(8), read(&mut rx)).await??;
        ensure!(matches!(reply, Reply::Saved), "denied");
        self.lock().online(&member.id, network::path(&conn));
        Ok(())
    }

    async fn push_clipboard_offer_to(&self, member: &Member, item: ClipboardInfo) -> Result<()> {
        let conn = timeout(
            Duration::from_secs(8),
            self.connect(&member.id, &member.hints),
        )
        .await
        .map_err(|_| anyhow::anyhow!("offline"))??;
        let (mut tx, mut rx) = timeout(Duration::from_secs(8), conn.open_bi()).await??;
        write(&mut tx, &Request::ClipboardOffer { item }).await?;
        tx.finish()?;
        let reply: Reply = timeout(Duration::from_secs(8), read(&mut rx)).await??;
        ensure!(matches!(reply, Reply::Saved), "denied");
        self.lock().online(&member.id, network::path(&conn));
        Ok(())
    }

    pub(crate) fn receive_clipboard_offer(&self, peer: &str, item: ClipboardInfo) -> Result<Reply> {
        item.check()?;
        let mut s = self.lock();
        ensure!(
            s.trusted(&self.id(), peer) && !s.guests.contains_key(peer),
            "unknown"
        );
        let member = s.member(peer).context("unknown")?;
        let peer_name = s.display(member).clone();
        push_clipboard_entry(
            &mut s.clipboard,
            ClipboardEntry {
                id: item.id,
                peer: peer.to_owned(),
                peer_name,
                incoming: true,
                kind: item.kind,
                text: None,
                data: None,
                width: item.width,
                height: item.height,
                size: item.size as usize,
                hash: item.hash,
                pixel_hash: None,
                time: if item.time > 0 { item.time } else { now() },
            },
        );
        s.clipboard_seq = s.clipboard_seq.wrapping_add(1);
        Ok(Reply::Saved)
    }

    pub(crate) async fn serve_clipboard_fetch(
        &self,
        peer: &str,
        id: &str,
        tx: &mut SendStream,
    ) -> Result<()> {
        let data = {
            let s = self.lock();
            ensure!(
                s.trusted(&self.id(), peer) && !s.guests.contains_key(peer),
                "unknown"
            );
            s.clipboard
                .iter()
                .find(|item| item.id == id)
                .and_then(|item| item.data.clone())
        };
        let Some(bytes) = data else {
            write(tx, &Reply::Denied).await?;
            tx.finish()?;
            return Ok(());
        };
        write(
            tx,
            &Reply::ClipboardData {
                size: bytes.len() as u64,
            },
        )
        .await?;
        timeout(Duration::from_secs(20), tx.write_all(&bytes)).await??;
        tx.finish()?;
        let _ = timeout(Duration::from_secs(8), tx.stopped()).await;
        Ok(())
    }

    pub(crate) async fn receive_clipboard(
        &self,
        peer: &str,
        item: ClipboardInfo,
        rx: &mut RecvStream,
    ) -> Result<Reply> {
        item.check()?;
        let peer_name = {
            let s = self.lock();
            ensure!(
                s.trusted(&self.id(), peer) && !s.guests.contains_key(peer),
                "unknown"
            );
            let member = s.member(peer).context("unknown")?;
            s.display(member).clone()
        };

        let mut data = vec![0u8; item.size as usize];
        timeout(Duration::from_secs(15), rx.read_exact(&mut data)).await??;
        let mut extra = [0u8; 1];
        ensure!(
            timeout(Duration::from_secs(4), rx.read(&mut extra))
                .await??
                .is_none(),
            "file"
        );

        let actual = hex::encode(Sha256::digest(&data));
        ensure!(actual == item.hash, "file");

        let text = if item.kind == "text/plain" {
            let s = String::from_utf8(data.clone()).map_err(|_| anyhow::anyhow!("file"))?;
            ensure!(!s.trim().is_empty(), "file");
            Some(s)
        } else {
            None
        };

        let event = ClipboardEvent {
            id: item.id.clone(),
            kind: item.kind.clone(),
            data: data.clone(),
            hash: item.hash.clone(),
        };

        {
            let mut s = self.lock();
            ensure!(s.trusted(&self.id(), peer), "unknown");
            push_clipboard_entry(
                &mut s.clipboard,
                ClipboardEntry {
                    id: item.id,
                    peer: peer.to_owned(),
                    peer_name,
                    incoming: true,
                    kind: item.kind,
                    text,
                    data: Some(data),
                    width: item.width,
                    height: item.height,
                    size: item.size as usize,
                    hash: item.hash,
                    pixel_hash: None,
                    time: if item.time > 0 { item.time } else { now() },
                },
            );
            s.clipboard_seq = s.clipboard_seq.wrapping_add(1);
        }

        let _ = self.clipboard_tx.send(event);
        Ok(Reply::Saved)
    }
}
