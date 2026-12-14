#![cfg(target_arch = "wasm32")]
//! Ephemeral paired guest or account endpoint with a time-limited local allowlist.
use anyhow::{Context, Result, ensure};
use futures_util::future::{AbortHandle, abortable};
use iroh::{
    Endpoint, EndpointId, SecretKey,
    endpoint::{Connection, presets},
};
use js_sys::{Function, Promise, Uint8Array};
use relayleaf_wire::{
    ALPN, FileInfo, Member, Reply, Request, Ticket, WEB_LIMIT, match_code, read, valid_name, write,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};
type Peers = Rc<RefCell<HashMap<EndpointId, f64>>>;
fn allowed(peers: &Peers, id: EndpointId) -> bool {
    peers
        .borrow()
        .get(&id)
        .is_some_and(|until| *until > js_sys::Date::now())
}
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
fn err(e: anyhow::Error) -> JsValue {
    JsValue::from_str(match e.to_string().as_str() {
        "limit" => "limit",
        "denied" => "denied",
        "invite" => "invite",
        "name" => "name",
        "filename" => "filename",
        "guestInit" => "guestInit",
        "guestLookup" => "guestLookup",
        "guestConnect" => "guestConnect",
        _ => "offline",
    })
}
fn event(cb: &Function, msg: Value, bytes: JsValue) -> JsValue {
    cb.call2(&JsValue::NULL, &JsValue::from_str(&msg.to_string()), &bytes)
        .unwrap_or(JsValue::FALSE)
}
#[wasm_bindgen]
pub struct Guest {
    ep: Endpoint,
    owner: Option<EndpointId>,
    peers: Peers,
    cancel: RefCell<Option<AbortHandle>>,
    events: Function,
}
#[wasm_bindgen]
impl Guest {
    #[wasm_bindgen(getter)]
    pub fn id(&self) -> String {
        self.ep.id().to_string()
    }
    pub async fn close(&self) {
        self.cancel();
        self.peers.borrow_mut().clear();
        self.ep.close().await
    }
    pub async fn send(&self, name: String, data: Vec<u8>) -> Result<(), JsValue> {
        let owner = self.owner.ok_or(JsValue::from_str("denied"))?;
        self.send_to(owner.to_string(), name, data).await
    }
    pub fn sign(&self, path: &str, body: &str) -> Result<String, JsValue> {
        if self.owner.is_some()
            || !matches!(
                path,
                "/v1/auth/login"
                    | "/v1/auth/redeem"
                    | "/v1/device/list"
                    | "/v1/device/remove"
                    | "/v1/device/rename"
                    | "/v1/grant/create"
            )
        {
            return Err("denied".into());
        }
        Ok(hex::encode(
            self.ep
                .secret_key()
                .sign(format!("Relayleaf/center/1\0{path}\0{body}").as_bytes())
                .to_bytes(),
        ))
    }
    pub fn authorize(&self, peers: String) -> Result<(), JsValue> {
        if self.owner.is_some() {
            return Err("denied".into());
        }
        let list: HashMap<String, u64> =
            serde_json::from_str(&peers).map_err(|_| JsValue::from_str("invalid"))?;
        let mut next = HashMap::new();
        for (key, until) in list {
            let id = key.parse().map_err(|_| JsValue::from_str("invalid"))?;
            if id != self.ep.id() {
                next.insert(id, until as f64 * 1000.0);
            }
        }
        *self.peers.borrow_mut() = next;
        Ok(())
    }
    pub fn cancel(&self) {
        if let Some(handle) = self.cancel.borrow().as_ref() {
            handle.abort()
        }
    }
    pub async fn send_to(&self, peer: String, name: String, data: Vec<u8>) -> Result<(), JsValue> {
        let id = peer.parse().map_err(|_| JsValue::from_str("invalid"))?;
        if !allowed(&self.peers, id) || self.cancel.borrow().is_some() {
            return Err("denied".into());
        }
        let (task, handle) = abortable(self.upload(id, name, data));
        *self.cancel.borrow_mut() = Some(handle);
        let result = task.await;
        self.cancel.borrow_mut().take();
        result
            .map_err(|_| JsValue::from_str("cancelled"))?
            .map_err(err)
    }
}
#[wasm_bindgen]
pub async fn account(seed: Vec<u8>, cb: Function) -> Result<Guest, JsValue> {
    let seed: [u8; 32] = seed.try_into().map_err(|_| JsValue::from_str("invalid"))?;
    let ep = Endpoint::builder(presets::N0)
        .secret_key(SecretKey::from_bytes(&seed))
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await
        .map_err(|_| JsValue::from_str("guestInit"))?;
    let guest = Guest {
        ep,
        owner: None,
        peers: Default::default(),
        cancel: Default::default(),
        events: cb,
    };
    guest.listen();
    Ok(guest)
}
#[wasm_bindgen]
pub async fn join(ticket: String, name: String, cb: Function) -> Result<Guest, JsValue> {
    pair(&ticket, name, cb).await.map_err(err)
}
async fn pair(t: &str, name: String, cb: Function) -> Result<Guest> {
    let ticket = Ticket::decode(t).map_err(|_| anyhow::anyhow!("invite"))?;
    ensure!(valid_name(&name), "name");
    let owner: EndpointId = ticket.owner.parse()?;
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|_| anyhow::anyhow!("guestInit"))?;
    let ep = Endpoint::builder(presets::N0)
        .secret_key(SecretKey::from_bytes(&key))
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await
        .context("guestInit")?;
    // Preserve Endpoint::connect's default options and authenticated handshake.
    // Its two awaits let the UI distinguish missing addresses from a failed connection.
    event(&cb, json!({"type":"lookup"}), JsValue::NULL);
    let connecting = ep
        .connect_with_opts(owner, ALPN, Default::default())
        .await
        .context("guestLookup")?;
    event(&cb, json!({"type":"connecting"}), JsValue::NULL);
    let c = connecting.await.context("guestConnect")?;
    let (mut tx, mut rx) = c.open_bi().await.context("guestConnect")?;
    let member = Member {
        id: ep.id().to_string(),
        name,
        kind: "web".into(),
        hints: vec![],
    };
    event(
        &cb,
        json!({"type":"code","code":match_code(&c)?}),
        JsValue::NULL,
    );
    write(
        &mut tx,
        &Request::Join {
            member,
            nonce: ticket.nonce,
        },
    )
    .await?;
    tx.finish()?;
    let Reply::Guest { owner: host } = read(&mut rx).await? else {
        anyhow::bail!("denied")
    };
    ensure!(host.id == owner.to_string(), "denied");
    event(&cb, json!({"type":"paired","owner":host}), JsValue::NULL);
    let guest = Guest {
        ep,
        owner: Some(owner),
        peers: Rc::new(RefCell::new(HashMap::from([(
            owner,
            js_sys::Date::now() + 3600000.0,
        )]))),
        cancel: Default::default(),
        events: cb,
    };
    guest.listen();
    Ok(guest)
}
impl Guest {
    fn listen(&self) {
        let ep = self.ep.clone();
        let peers = self.peers.clone();
        let cb = self.events.clone();
        spawn_local(async move {
            let busy = Rc::new(Cell::new(false));
            while let Some(incoming) = ep.accept().await {
                let cb = cb.clone();
                let busy = busy.clone();
                let peers = peers.clone();
                spawn_local(async move {
                    let Ok(c) = incoming.await else { return };
                    if !allowed(&peers, c.remote_id()) {
                        return;
                    }
                    if receive(c, &cb, &peers, &busy).await.is_err() {
                        event(&cb, json!({"type":"failed"}), JsValue::NULL);
                    }
                });
            }
        });
    }
    async fn upload(&self, peer: EndpointId, name: String, data: Vec<u8>) -> Result<()> {
        let size = data.len() as u64;
        ensure!(size <= WEB_LIMIT, "limit");
        let file = FileInfo {
            name,
            size,
            hash: hex::encode(Sha256::digest(&data)),
        };
        file.check()?;
        let c = self.ep.connect(peer, ALPN).await?;
        let (mut tx, mut rx) = c.open_bi().await?;
        ensure!(allowed(&self.peers, peer), "denied");
        write(&mut tx, &Request::Offer { file }).await?;
        let Reply::Ready { offset } = read(&mut rx).await? else {
            anyhow::bail!("denied")
        };
        ensure!(offset <= size, "file");
        let mut done = offset;
        for chunk in data[offset as usize..].chunks(256 * 1024) {
            ensure!(allowed(&self.peers, peer), "denied");
            tx.write_all(chunk).await?;
            done += chunk.len() as u64;
            event(
                &self.events,
                json!({"type":"progress","done":done}),
                JsValue::NULL,
            );
        }
        tx.finish()?;
        ensure!(matches!(read(&mut rx).await?, Reply::Saved), "file");
        Ok(())
    }
}
struct Receiving<'a>(&'a Cell<bool>);
impl Drop for Receiving<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}
async fn receive(c: Connection, cb: &Function, peers: &Peers, busy: &Cell<bool>) -> Result<()> {
    let (mut tx, mut rx) = c.accept_bi().await?;
    let peer = c.remote_id();
    let file = match read(&mut rx).await? {
        Request::Sync { group: None } if allowed(peers, peer) => {
            write(&mut tx, &Reply::Pong).await?;
            tx.finish()?;
            let _ = tx.stopped().await;
            return Ok(());
        }
        Request::Offer { file } if allowed(peers, peer) && !busy.replace(true) => file,
        _ => {
            write(&mut tx, &Reply::Denied).await?;
            tx.finish()?;
            let _ = tx.stopped().await;
            return Ok(());
        }
    };
    let guard = Receiving(busy);
    file.check()?;
    let consent = if file.size <= WEB_LIMIT {
        let answer = JsFuture::from(Promise::resolve(&event(
            cb,
            json!({"type":"offer","file":file,"peer":peer.to_string()}),
            JsValue::NULL,
        )));
        use futures_util::future::{Either, select};
        match select(answer, std::pin::pin!(tx.stopped())).await {
            Either::Left((value, _)) => value.unwrap_or(JsValue::FALSE) == JsValue::TRUE,
            Either::Right(_) => {
                event(cb, json!({"type":"withdrawn"}), JsValue::NULL);
                return Ok(());
            }
        }
    } else {
        false
    };
    let ack = if consent && allowed(peers, peer) {
        write(&mut tx, &Reply::Ready { offset: 0 }).await?;
        let bytes = rx.read_to_end(file.size as usize).await?;
        ensure!(
            allowed(peers, peer)
                && bytes.len() == file.size as usize
                && hex::encode(Sha256::digest(&bytes)) == file.hash,
            "file"
        );
        event(
            cb,
            json!({"type":"download","file":file}),
            Uint8Array::from(bytes.as_slice()).into(),
        );
        Reply::Saved
    } else {
        Reply::Denied
    };
    drop(guard);
    write(&mut tx, &ack).await?;
    tx.finish()?;
    let _ = tx.stopped().await;
    Ok(())
}
