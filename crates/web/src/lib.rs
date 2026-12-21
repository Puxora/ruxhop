#![cfg(target_arch = "wasm32")]
//! Ephemeral paired guest or account endpoint with streaming transfers and breakpoint resume.
use anyhow::{Context, Result, bail, ensure};
use futures_util::future::{AbortHandle, Either, abortable, select, try_join};
use iroh::{
    Endpoint, EndpointId, SecretKey,
    endpoint::{Connection, RecvStream, SendStream, presets},
};
use js_sys::{Array, Function, Promise, Reflect, Uint8Array};
use ruxhop_wire::transport::{self, CANCEL, FAILED, FileStream, RECEIPT_CHUNK};
use ruxhop_wire::{
    ALPN, BatchInfo, ClipboardInfo, FileInfo, Member, Reply, Request, Ticket, WEB_LIMIT,
    match_code, read, valid_name, write,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::{JsFuture, spawn_local};

mod direct;

const HASH_CHUNK: u64 = 1024 * 1024;
const STREAM_CHUNK: usize = 256 * 1024;
const MAX_SAFE_JS_INT: f64 = 9_007_199_254_740_991.0;

type Peers = Rc<RefCell<HashMap<EndpointId, f64>>>;
type CancelSlot = Rc<RefCell<Option<AbortHandle>>>;
type Conns = Rc<RefCell<HashMap<EndpointId, ruxhop_wire::routes::Tracked>>>;

fn web_connection(c: &Connection, relay: Option<iroh::RelayUrl>) -> ruxhop_wire::routes::Tracked {
    use futures_util::StreamExt;
    let mut events = c.path_events();
    let (tracked, observer) = ruxhop_wire::routes::Tracked::new(
        c,
        relay,
        |_, _| "direct",
        || (js_sys::Date::now() / 1000.0) as u64,
    );
    spawn_local(async move {
        while let Some(e) = events.next().await {
            observer.event(e);
        }
    });
    tracked
}

fn allowed(peers: &Peers, id: EndpointId) -> bool {
    peers
        .borrow()
        .get(&id)
        .is_some_and(|until| *until > js_sys::Date::now())
}

fn err(e: anyhow::Error) -> JsValue {
    if transport::cancelled(&e) {
        return "cancelled".into();
    }
    JsValue::from_str(match e.to_string().as_str() {
        "limit" => "limit",
        "denied" => "denied",
        "invite" => "invite",
        "name" => "name",
        "filename" => "filename",
        "file" => "file",
        "save" => "save",
        "cancelled" => "cancelled",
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

async fn read_slice(reader: &Function, offset: u64, len: u64) -> Result<Vec<u8>> {
    let ret = reader
        .call2(
            &JsValue::NULL,
            &JsValue::from_f64(offset as f64),
            &JsValue::from_f64(len as f64),
        )
        .map_err(|_| anyhow::anyhow!("file"))?;
    let val = JsFuture::from(Promise::resolve(&ret))
        .await
        .map_err(|_| anyhow::anyhow!("file"))?;
    let arr: Uint8Array = val.dyn_into().map_err(|_| anyhow::anyhow!("file"))?;
    Ok(arr.to_vec())
}

fn call_method(sink: &JsValue, method: &str, args: &[JsValue]) -> Result<JsValue> {
    let prop =
        Reflect::get(sink, &JsValue::from_str(method)).map_err(|_| anyhow::anyhow!("save"))?;
    let func: Function = prop.dyn_into().map_err(|_| anyhow::anyhow!("save"))?;
    let js_args = Array::new();
    for a in args {
        js_args.push(a);
    }
    func.apply(sink, &js_args)
        .map_err(|_| anyhow::anyhow!("save"))
}

async fn call_sink(sink: &JsValue, method: &str, args: &[JsValue]) -> Result<JsValue> {
    let ret = call_method(sink, method, args)?;
    JsFuture::from(Promise::resolve(&ret))
        .await
        .map_err(|_| anyhow::anyhow!("save"))
}

fn sink_offset(sink: &JsValue) -> Result<u64> {
    let val =
        Reflect::get(sink, &JsValue::from_str("offset")).map_err(|_| anyhow::anyhow!("save"))?;
    let n = val.as_f64().context("save")?;
    ensure!(n.is_finite() && n >= 0.0 && n <= MAX_SAFE_JS_INT, "save");
    Ok(n as u64)
}

#[wasm_bindgen]
pub struct Guest {
    ep: Endpoint,
    relay: Option<iroh::RelayUrl>,
    owner: Option<EndpointId>,
    peers: Peers,
    conns: Conns,
    busy: Rc<Cell<bool>>,
    cancel: RefCell<HashMap<String, AbortHandle>>,
    recv_cancel: CancelSlot,
    events: Function,
}

#[wasm_bindgen]
impl Guest {
    #[wasm_bindgen(getter)]
    pub fn id(&self) -> String {
        self.ep.id().to_string()
    }

    pub fn connection_info(&self, id: &str) -> Option<String> {
        let peer = if id.is_empty() {
            self.owner?
        } else {
            id.parse().ok()?
        };
        let map = self.conns.borrow();
        let tracked = map.get(&peer).filter(|c| c.close_reason().is_none())?;
        serde_json::to_string(&tracked.snapshot()).ok()
    }

    pub async fn close(&self) {
        self.cancel();
        self.cancel_receive();
        self.peers.borrow_mut().clear();
        self.conns.borrow_mut().clear();
        self.ep.close().await
    }

    pub fn sign(&self, path: &str, body: &str) -> Result<String, JsValue> {
        if self.owner.is_some()
            || !matches!(
                path,
                "/v1/auth/login"
                    | "/v1/auth/redeem"
                    | "/v1/device/list"
                    | "/v1/device/watch"
                    | "/v1/device/remove"
                    | "/v1/device/rename"
                    | "/v1/grant/create"
                    | "/v1/connection/create"
                    | "/v1/connection/pending/get"
                    | "/v1/connection/answer"
                    | "/v1/pool/preference/update"
                    | "/v1/oauth/link/confirm"
            )
        {
            return Err("denied".into());
        }
        Ok(hex::encode(
            self.ep
                .secret_key()
                .sign(ruxhop_wire::center_message(path, body).as_bytes())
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
        self.conns.borrow_mut().retain(|peer, c| {
            let keep = next
                .get(peer)
                .is_some_and(|until| *until > js_sys::Date::now());
            if !keep {
                c.close(0u32.into(), b"revoked");
            }
            keep
        });
        *self.peers.borrow_mut() = next;
        Ok(())
    }

    pub fn cancel(&self) {
        for handle in self.cancel.borrow().values() {
            handle.abort()
        }
    }

    pub fn cancel_file(&self, key: &str) {
        if let Some(handle) = self.cancel.borrow().get(key) {
            handle.abort()
        }
    }

    pub fn cancel_receive(&self) {
        if let Some(handle) = self.recv_cancel.borrow().as_ref() {
            handle.abort()
        }
    }

    pub async fn send_file(
        &self,
        name: String,
        size: f64,
        reader: Function,
        batch_json: Option<String>,
    ) -> Result<(), JsValue> {
        let owner = self.owner.ok_or(JsValue::from_str("denied"))?;
        self.send_file_to(owner.to_string(), name, size, reader, batch_json)
            .await
    }

    pub async fn send_file_to(
        &self,
        peer: String,
        name: String,
        size: f64,
        reader: Function,
        batch_json: Option<String>,
    ) -> Result<(), JsValue> {
        let id = peer.parse().map_err(|_| JsValue::from_str("invalid"))?;
        if !allowed(&self.peers, id) {
            return Err("denied".into());
        }
        let batch: Option<BatchInfo> = match batch_json {
            Some(raw) if !raw.trim().is_empty() => {
                Some(serde_json::from_str(&raw).map_err(|_| JsValue::from_str("invalid"))?)
            }
            _ => None,
        };
        let key = batch
            .as_ref()
            .map(|info| format!("{}:{}", info.id, info.index))
            .unwrap_or_else(|| peer.clone());
        if self.cancel.borrow().contains_key(&key) || self.cancel.borrow().len() >= 8 {
            return Err("busy".into());
        }
        let (task, handle) = abortable(self.upload_stream(id, name, size, reader, batch, &key));
        self.cancel.borrow_mut().insert(key.clone(), handle);
        let result = task.await;
        self.cancel.borrow_mut().remove(&key);
        result
            .map_err(|_| JsValue::from_str("cancelled"))?
            .map_err(err)
    }

    pub async fn send_clipboard(
        &self,
        peer: String,
        kind: String,
        data: Uint8Array,
    ) -> Result<(), JsValue> {
        let id: EndpointId = peer.parse().map_err(|_| JsValue::from_str("invalid"))?;
        if !allowed(&self.peers, id) {
            return Err("denied".into());
        }
        self.push_clipboard(id, kind, data.to_vec())
            .await
            .map_err(err)
    }

    pub async fn pull_clipboard(
        &self,
        peer: String,
        since: f64,
        known_hashes_json: String,
    ) -> Result<u32, JsValue> {
        let id: EndpointId = peer.parse().map_err(|_| JsValue::from_str("invalid"))?;
        if !allowed(&self.peers, id) {
            return Err("denied".into());
        }
        let known_hashes: Vec<String> = if known_hashes_json.trim().is_empty() {
            Vec::new()
        } else {
            serde_json::from_str(&known_hashes_json).map_err(|_| JsValue::from_str("invalid"))?
        };
        let since_secs = if since.is_finite() && since > 0.0 {
            since as u64
        } else {
            0
        };
        self.fetch_clipboard_batch(id, since_secs, known_hashes)
            .await
            .map_err(err)
    }
}

// Sign enrollment without opening a public endpoint before the center tells
// us which relay to use. The private relay only admits registered device IDs.
#[wasm_bindgen]
pub struct LoginKey(SecretKey);

#[wasm_bindgen]
impl LoginKey {
    #[wasm_bindgen(constructor)]
    pub fn new(seed: Vec<u8>) -> Result<Self, JsValue> {
        let seed: [u8; 32] = seed.try_into().map_err(|_| JsValue::from_str("invalid"))?;
        Ok(Self(SecretKey::from_bytes(&seed)))
    }
    #[wasm_bindgen(getter)]
    pub fn id(&self) -> String {
        self.0.public().to_string()
    }
    pub fn sign(&self, path: &str, body: &str) -> Result<String, JsValue> {
        if !matches!(
            path,
            "/v1/auth/login"
                | "/v1/auth/redeem"
                | "/v1/auth/registration/get"
                | "/v1/connection/request"
                | "/v1/connection/get"
                | "/v1/device/remove"
        ) {
            return Err("denied".into());
        }
        Ok(hex::encode(
            self.0
                .sign(ruxhop_wire::center_message(path, body).as_bytes())
                .to_bytes(),
        ))
    }
}

#[wasm_bindgen]
pub async fn account(
    seed: Vec<u8>,
    cb: Function,
    relay_url: Option<String>,
) -> Result<Guest, JsValue> {
    let relay = transport::resolve_relay(relay_url.as_deref(), "")
        .map_err(|_| JsValue::from_str("address"))?;
    let ep = transport::builder(relay.as_ref())
        .secret_key(LoginKey::new(seed)?.0)
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await
        .map_err(|_| JsValue::from_str("guestInit"))?;
    let guest = Guest {
        ep,
        relay,
        owner: None,
        peers: Default::default(),
        conns: Default::default(),
        busy: Rc::new(Cell::new(false)),
        cancel: Default::default(),
        recv_cancel: Default::default(),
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
        bail!("denied")
    };
    ensure!(host.id == owner.to_string(), "denied");
    event(&cb, json!({"type":"paired","owner":host}), JsValue::NULL);
    let guest = Guest {
        ep,
        relay: None,
        owner: Some(owner),
        peers: Rc::new(RefCell::new(HashMap::from([(
            owner,
            js_sys::Date::now() + 3600000.0,
        )]))),
        conns: Default::default(),
        busy: Rc::new(Cell::new(false)),
        cancel: Default::default(),
        recv_cancel: Default::default(),
        events: cb,
    };
    guest.listen();
    guest.attach_conn(owner, c);
    Ok(guest)
}

impl Guest {
    fn attach_conn(&self, peer: EndpointId, c: Connection) {
        if c.close_reason().is_some() {
            return;
        }
        self.conns
            .borrow_mut()
            .insert(peer, web_connection(&c, self.relay.clone()));
        let cb = self.events.clone();
        let peers = self.peers.clone();
        let busy = self.busy.clone();
        let recv_cancel = self.recv_cancel.clone();
        let conns = self.conns.clone();
        spawn_local(async move {
            serve_connection(c, &cb, &peers, &busy, &recv_cancel, &conns).await;
        });
    }

    async fn open_warm_bi(&self, peer: EndpointId) -> Result<(Connection, SendStream, RecvStream)> {
        let existing = {
            let mut map = self.conns.borrow_mut();
            if let Some(c) = map.get(&peer) {
                if c.close_reason().is_none() {
                    Some(c.connection.clone())
                } else {
                    map.remove(&peer);
                    None
                }
            } else {
                None
            }
        };
        if let Some(c) = existing {
            if let Ok((tx, rx)) = c.open_bi().await {
                return Ok((c, tx, rx));
            }
            evict_web_conn(&self.conns, peer, &c);
        }
        let addr = transport::destination(peer, self.relay.as_ref());
        let fresh = self.ep.connect(addr, ALPN).await?;
        let (tx, rx) = fresh.open_bi().await?;
        self.attach_conn(peer, fresh.clone());
        Ok((fresh, tx, rx))
    }

    fn listen(&self) {
        let ep = self.ep.clone();
        let peers = self.peers.clone();
        let cb = self.events.clone();
        let busy = self.busy.clone();
        let recv_cancel = self.recv_cancel.clone();
        let conns = self.conns.clone();
        let relay = self.relay.clone();
        spawn_local(async move {
            while let Some(incoming) = ep.accept().await {
                let cb = cb.clone();
                let busy = busy.clone();
                let peers = peers.clone();
                let recv_cancel = recv_cancel.clone();
                let conns = conns.clone();
                let relay = relay.clone();
                spawn_local(async move {
                    let Ok(c) = incoming.await else { return };
                    let peer = c.remote_id();
                    if !allowed(&peers, peer) {
                        return;
                    }
                    conns.borrow_mut().insert(peer, web_connection(&c, relay));
                    serve_connection(c, &cb, &peers, &busy, &recv_cancel, &conns).await;
                });
            }
        });
    }

    async fn upload_stream(
        &self,
        peer: EndpointId,
        name: String,
        size: f64,
        reader: Function,
        batch: Option<BatchInfo>,
        key: &str,
    ) -> Result<()> {
        ensure!(
            size.is_finite() && size >= 0.0 && size <= MAX_SAFE_JS_INT,
            "limit"
        );
        let total = size as u64;
        ensure!(total <= WEB_LIMIT, "limit");
        let name = ruxhop_wire::filename::portable_name(&name);
        // Validate filename and batch metadata before hashing a large file.
        FileInfo {
            name: name.clone(),
            size: total,
            hash: "0".repeat(64),
            batch: batch.clone(),
        }
        .check()?;

        event(
            &self.events,
            json!({"type":"progress","key":key,"phase":"hashing","done":0,"size":total}),
            JsValue::NULL,
        );
        let hashing = async {
            let mut hasher = Sha256::new();
            let mut hashed: u64 = 0;
            while hashed < total {
                let take = (total - hashed).min(HASH_CHUNK);
                let chunk = read_slice(&reader, hashed, take).await?;
                ensure!(chunk.len() as u64 == take, "file");
                hasher.update(&chunk);
                hashed += take;
                event(
                    &self.events,
                    json!({"type":"progress","key":key,"phase":"hashing","done":hashed,"size":total}),
                    JsValue::NULL,
                );
            }
            let hash = hex::encode(hasher.finalize());
            event(
                &self.events,
                json!({"type":"progress","key":key,"phase":"connecting","done":0,"size":total}),
                JsValue::NULL,
            );
            Ok::<_, anyhow::Error>(hash)
        };
        let prepare_direct = async {
            let channel = if self.owner.is_none() {
                direct::Channel::prepare(&self.events, peer, None).await
            } else {
                None
            };
            Ok::<_, anyhow::Error>(channel)
        };
        let (hash, prepared) = try_join(hashing, prepare_direct).await?;
        let (_conn, tx, rx) = self.open_warm_bi(peer).await?;
        let file = FileInfo {
            name,
            size: total,
            hash,
            batch,
        };
        file.check()?;
        let mut guard = FileStream::new(tx, rx);
        let tx = &mut guard.tx;
        let rx = &mut guard.rx;
        ensure!(allowed(&self.peers, peer), "denied");
        event(
            &self.events,
            json!({"type":"progress","key":key,"phase":"waiting","done":0,"size":total}),
            JsValue::NULL,
        );
        let mut offer = file.into_offer();
        if let (Request::Offer { direct_offer, .. }, Some((_, sdp))) = (&mut offer, &prepared) {
            *direct_offer = Some(sdp.clone());
        }
        write(tx, &offer).await?;
        let Reply::Ready {
            offset,
            progress,
            direct_answer,
            ..
        } = read(rx).await?
        else {
            bail!("denied")
        };
        ensure!(offset <= total, "file");
        let channel = direct::choose(
            prepared.filter(|_| progress).map(|(channel, _)| channel),
            direct_answer.as_deref(),
            tx,
            rx,
        )
        .await?;
        direct::report_path(&self.events, peer, channel.is_some(), false);

        tx.set_priority(-1)?;
        let report = |done| {
            event(
                &self.events,
                json!({"type":"progress","key":key,"phase":"sending","done":done,"size":total}),
                JsValue::NULL,
            );
            Ok::<_, anyhow::Error>(())
        };
        report(offset)?;
        if let Some(channel) = &channel {
            let result = channel
                .send_file(
                    &reader,
                    offset..total,
                    tx,
                    || allowed(&self.peers, peer),
                    report,
                )
                .await;
            if let Err(error) = channel.resolve_io_failure(result, tx).await {
                if !transport::cancelled(&error) {
                    let _ = tx.reset(FAILED.into());
                    let _ = rx.stop(FAILED.into());
                    guard.armed = false;
                }
                return Err(error);
            }
            tx.finish()?;
        } else {
            let send = async {
                let mut done = offset;
                while done < total {
                    ensure!(allowed(&self.peers, peer), "denied");
                    let take = (total - done).min(STREAM_CHUNK as u64);
                    let chunk = read_slice(&reader, done, take).await?;
                    ensure!(chunk.len() as u64 == take, "file");
                    tx.write_all(&chunk).await?;
                    done += take;
                    if !progress {
                        report(done)?;
                    }
                }
                tx.finish()?;
                Ok::<_, anyhow::Error>(())
            };
            if progress {
                try_join(send, transport::receipts(rx, offset, total, report)).await?;
            } else {
                send.await?;
            }
        }
        event(
            &self.events,
            json!({"type":"progress","key":key,"phase":"verifying","done":total,"size":total}),
            JsValue::NULL,
        );
        ensure!(matches!(read(rx).await?, Reply::Saved), "file");
        guard.armed = false;
        Ok(())
    }

    async fn push_clipboard(&self, peer: EndpointId, kind: String, bytes: Vec<u8>) -> Result<()> {
        let mut raw_id = [0u8; 16];
        getrandom::fill(&mut raw_id).map_err(|_| anyhow::anyhow!("invalid"))?;
        let item = ClipboardInfo {
            id: hex::encode(raw_id),
            kind,
            size: bytes.len() as u64,
            hash: hex::encode(Sha256::digest(&bytes)),
            time: (js_sys::Date::now() / 1000.0) as u64,
            width: None,
            height: None,
        };
        item.check()?;
        let (c, mut tx, mut rx) = self.open_warm_bi(peer).await?;
        ensure!(allowed(&self.peers, peer), "denied");
        let res = async {
            tx.set_priority(if item.kind == "text/plain" { 2 } else { 0 })?;
            write(&mut tx, &Request::Clipboard { item }).await?;
            tx.write_all(&bytes).await?;
            tx.finish()?;
            ensure!(matches!(read(&mut rx).await?, Reply::Saved), "denied");
            Ok(())
        }
        .await;
        if res.is_err() {
            evict_web_conn(&self.conns, peer, &c);
        }
        res
    }

    async fn fetch_clipboard_batch(
        &self,
        peer: EndpointId,
        since: u64,
        known_hashes: Vec<String>,
    ) -> Result<u32> {
        let (c, mut tx, mut rx) = self.open_warm_bi(peer).await?;
        ensure!(allowed(&self.peers, peer), "denied");
        let res = async {
            write(
                &mut tx,
                &Request::ClipboardPull {
                    since,
                    known_hashes,
                },
            )
            .await?;
            tx.finish()?;
            let reply: Reply = read(&mut rx).await?;
            let items = match reply {
                Reply::ClipboardBatch { items } => items,
                Reply::Denied { .. } => return Ok(0),
                _ => bail!("invalid"),
            };
            let mut count = 0u32;
            for item in items {
                item.check()?;
                let mut data = vec![0u8; item.size as usize];
                rx.read_exact(&mut data).await?;
                let actual = hex::encode(Sha256::digest(&data));
                ensure!(actual == item.hash, "file");
                emit_clipboard_event(&self.events, peer, &item, &data)?;
                count += 1;
            }
            Ok(count)
        }
        .await;
        if res.is_err() {
            evict_web_conn(&self.conns, peer, &c);
        }
        res
    }
}

fn evict_web_conn(conns: &Conns, peer: EndpointId, c: &Connection) {
    let mut map = conns.borrow_mut();
    if map
        .get(&peer)
        .is_some_and(|existing| existing.stable_id() == c.stable_id())
    {
        map.remove(&peer);
    }
}

fn emit_clipboard_event(
    cb: &Function,
    peer: EndpointId,
    item: &ClipboardInfo,
    data: &[u8],
) -> Result<()> {
    if item.kind == "text/plain" {
        let text = String::from_utf8(data.to_vec()).map_err(|_| anyhow::anyhow!("file"))?;
        ensure!(!text.trim().is_empty(), "file");
        event(
            cb,
            json!({
                "type": "clipboard",
                "id": item.id,
                "peer": peer.to_string(),
                "kind": item.kind,
                "size": item.size,
                "hash": item.hash,
                "time": item.time,
                "text": text,
            }),
            JsValue::NULL,
        );
    } else {
        let arr = Uint8Array::from(data);
        event(
            cb,
            json!({
                "type": "clipboard",
                "id": item.id,
                "peer": peer.to_string(),
                "kind": item.kind,
                "size": item.size,
                "hash": item.hash,
                "time": item.time,
            }),
            arr.into(),
        );
    }
    Ok(())
}

struct ReceivingGuard<'a>(&'a Cell<bool>, &'a CancelSlot);
impl Drop for ReceivingGuard<'_> {
    fn drop(&mut self) {
        self.0.set(false);
        self.1.borrow_mut().take();
    }
}

async fn stream_into_sink(
    peer: EndpointId,
    file: &FileInfo,
    offset: u64,
    sink: &JsValue,
    tx: &mut SendStream,
    progress: bool,
    rx: &mut RecvStream,
    peers: &Peers,
    cb: &Function,
    channel: Option<&direct::Channel>,
) -> Result<()> {
    let mut done = offset;
    let mut buf = vec![
        0u8;
        if channel.is_some() {
            direct::CHUNK_BYTES
        } else if progress {
            RECEIPT_CHUNK
        } else {
            STREAM_CHUNK
        }
    ];
    event(
        cb,
        json!({"type":"recvProgress","phase":"receiving","done":done,"size":file.size,"name":file.name,"batch":file.batch}),
        JsValue::NULL,
    );
    while done < file.size {
        ensure!(allowed(peers, peer), "denied");
        let need = (file.size - done).min(buf.len() as u64) as usize;
        let chunk = if let Some(channel) = channel {
            let chunk = channel.read(tx).await?.context("file")?;
            ensure!(chunk.length() as usize == need, "file");
            chunk
        } else {
            rx.read_exact(&mut buf[..need]).await?;
            Uint8Array::from(&buf[..need])
        };
        call_sink(sink, "write", &[chunk.into()]).await?;
        done += need as u64;
        if let Some(channel) = channel {
            channel.acknowledge(done)?;
        } else if progress {
            write(tx, &Reply::Progress { done }).await?;
        }
        event(
            cb,
            json!({"type":"recvProgress","phase":"receiving","done":done,"size":file.size,"name":file.name,"batch":file.batch}),
            JsValue::NULL,
        );
    }
    if let Some(channel) = channel {
        ensure!(channel.read(tx).await?.is_none(), "file");
    }
    let extra = rx.read(&mut buf[..1]).await?;
    ensure!(extra.is_none(), "file");

    call_sink(sink, "closeWriter", &[]).await?;
    event(
        cb,
        json!({"type":"recvProgress","phase":"verifying","done":file.size,"size":file.size,"name":file.name,"batch":file.batch}),
        JsValue::NULL,
    );

    let mut hasher = Sha256::new();
    let mut verified: u64 = 0;
    while verified < file.size {
        let take = (file.size - verified).min(HASH_CHUNK);
        let val = call_sink(
            sink,
            "read",
            &[
                JsValue::from_f64(verified as f64),
                JsValue::from_f64(take as f64),
            ],
        )
        .await?;
        let arr: Uint8Array = val.dyn_into().map_err(|_| anyhow::anyhow!("file"))?;
        ensure!(arr.length() as u64 == take, "file");
        hasher.update(arr.to_vec());
        verified += take;
    }
    let actual = hex::encode(hasher.finalize());
    if actual != file.hash {
        let _ = call_sink(sink, "discard", &[]).await;
        bail!("file");
    }
    ensure!(allowed(peers, peer), "denied");
    call_sink(sink, "commit", &[]).await?;
    Ok(())
}

async fn finish_reply(tx: &mut SendStream, reply: Reply) -> Result<()> {
    write(tx, &reply).await?;
    tx.finish()?;
    let _ = tx.stopped().await;
    Ok(())
}

async fn receive_clipboard(
    peer: EndpointId,
    item: ClipboardInfo,
    tx: &mut SendStream,
    rx: &mut RecvStream,
    peers: &Peers,
    cb: &Function,
) -> Result<()> {
    item.check()?;
    let total = item.size as usize;
    let mut data = vec![0u8; total];
    let mut offset = 0usize;
    while offset < total {
        ensure!(allowed(peers, peer), "denied");
        let need = (total - offset).min(STREAM_CHUNK);
        rx.read_exact(&mut data[offset..offset + need]).await?;
        offset += need;
    }
    let mut extra = [0u8; 1];
    ensure!(rx.read(&mut extra).await?.is_none(), "file");
    let actual = hex::encode(Sha256::digest(&data));
    ensure!(actual == item.hash, "file");
    emit_clipboard_event(cb, peer, &item, &data)?;
    finish_reply(tx, Reply::Saved).await
}

async fn serve_connection(
    c: Connection,
    cb: &Function,
    peers: &Peers,
    busy: &Rc<Cell<bool>>,
    recv_cancel: &CancelSlot,
    conns: &Conns,
) {
    let peer = c.remote_id();
    while let Ok((mut tx, mut rx)) = c.accept_bi().await {
        if !allowed(peers, peer) {
            let _ = finish_reply(&mut tx, Reply::DENIED).await;
            break;
        }
        let cb = cb.clone();
        let peers = peers.clone();
        let busy = busy.clone();
        let recv_cancel = recv_cancel.clone();
        spawn_local(async move {
            if let Err(e) =
                handle_bi_stream(peer, &mut tx, &mut rx, &cb, &peers, &busy, &recv_cancel).await
            {
                let code = e.to_string();
                if code != "cancelled" {
                    event(&cb, json!({"type":"failed","error":code}), JsValue::NULL);
                }
            }
        });
    }
    evict_web_conn(conns, peer, &c);
}

async fn handle_bi_stream(
    peer: EndpointId,
    tx: &mut SendStream,
    rx: &mut RecvStream,
    cb: &Function,
    peers: &Peers,
    busy: &Cell<bool>,
    recv_cancel: &CancelSlot,
) -> Result<()> {
    // Ignore failures on unrelated control streams. A file UI belongs only
    // to the stream that acquired the receiving slot.
    let Ok(request) = read(rx).await else {
        return Ok(());
    };
    let (file, progress, direct_offer) = match request {
        Request::Sync { group: None } if allowed(peers, peer) => {
            let _ = finish_reply(tx, Reply::Pong).await;
            return Ok(());
        }
        Request::Clipboard { item } if allowed(peers, peer) => {
            let _ = receive_clipboard(peer, item, tx, rx, peers, cb).await;
            return Ok(());
        }
        Request::Offer {
            file,
            progress,
            preferred_name,
            direct_offer,
            ..
        } if allowed(peers, peer) && !busy.replace(true) => {
            (file.incoming(preferred_name), progress, direct_offer)
        }
        _ => {
            let _ = finish_reply(tx, Reply::DENIED).await;
            return Ok(());
        }
    };
    let guard = ReceivingGuard(busy, recv_cancel);
    file.check()?;

    let key = hex::encode(Sha256::digest(format!(
        "{}:{}:{}",
        peer, file.hash, file.name
    )));
    let sink_val = if file.size <= WEB_LIMIT {
        let answer = JsFuture::from(Promise::resolve(&event(
            cb,
            json!({"type":"offer","file":file,"peer":peer.to_string(),"key":key}),
            JsValue::NULL,
        )));
        match select(answer, std::pin::pin!(tx.stopped())).await {
            Either::Left((Ok(val), _)) if val.is_object() && !val.is_null() => Some(val),
            Either::Left(_) => None,
            Either::Right(_) => {
                event(cb, json!({"type":"withdrawn"}), JsValue::NULL);
                return Ok(());
            }
        }
    } else {
        None
    };

    let Some(sink) = sink_val else {
        return finish_reply(tx, Reply::DENIED).await;
    };

    let offset = sink_offset(&sink)?;
    if offset > file.size || !allowed(peers, peer) {
        let _ = call_sink(&sink, "pause", &[]).await;
        return finish_reply(tx, Reply::DENIED).await;
    }

    let (task, handle) = abortable(async {
        let prepared = match direct_offer.as_deref() {
            Some(sdp) if progress => direct::Channel::prepare(cb, peer, Some(sdp)).await,
            _ => None,
        };
        let (channel, direct_answer) = prepared
            .map(|(channel, sdp)| (Some(channel), Some(sdp)))
            .unwrap_or_default();
        ensure!(allowed(peers, peer), "denied");
        write(
            tx,
            &Reply::Ready {
                offset,
                progress,
                listing: false,
                direct_answer,
            },
        )
        .await?;
        let channel = direct::accept(channel, tx, rx).await?;
        direct::report_path(cb, peer, channel.is_some(), true);
        let result = stream_into_sink(
            peer,
            &file,
            offset,
            &sink,
            tx,
            progress,
            rx,
            peers,
            cb,
            channel.as_ref(),
        )
        .await;
        match channel.as_ref() {
            Some(channel) => channel.resolve_io_failure(result, tx).await,
            None => result,
        }
    });
    *recv_cancel.borrow_mut() = Some(handle);
    let outcome = task.await;
    recv_cancel.borrow_mut().take();

    match outcome {
        Ok(Ok(())) => {
            event(cb, json!({"type":"recvDone"}), JsValue::NULL);
            drop(guard);
            let _ = finish_reply(tx, Reply::Saved).await;
            Ok(())
        }
        Ok(Err(e)) if !transport::cancelled(&e) => {
            let _ = rx.stop(FAILED.into());
            let _ = tx.reset(FAILED.into());
            let _ = call_sink(&sink, "pause", &[]).await;
            event(
                cb,
                json!({"type":"recvEnded","status":"failed"}),
                JsValue::NULL,
            );
            Err(e)
        }
        Err(_) | Ok(Err(_)) => {
            let _ = rx.stop(CANCEL.into());
            let _ = tx.reset(CANCEL.into());
            let _ = call_sink(&sink, "pause", &[]).await;
            event(
                cb,
                json!({"type":"recvEnded","status":"cancelled"}),
                JsValue::NULL,
            );
            bail!("cancelled")
        }
    }
}
