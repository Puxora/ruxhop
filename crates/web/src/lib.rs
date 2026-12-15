#![cfg(target_arch = "wasm32")]
//! Ephemeral paired guest or account endpoint with streaming transfers and breakpoint resume.
use anyhow::{Context, Result, bail, ensure};
use futures_util::future::{AbortHandle, Either, abortable, select};
use iroh::{
    Endpoint, EndpointId, SecretKey,
    endpoint::{Connection, RecvStream, SendStream, presets},
};
use js_sys::{Array, Function, Promise, Reflect, Uint8Array};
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

const HASH_CHUNK: u64 = 1024 * 1024;
const STREAM_CHUNK: usize = 256 * 1024;
const MAX_SAFE_JS_INT: f64 = 9_007_199_254_740_991.0;

type Peers = Rc<RefCell<HashMap<EndpointId, f64>>>;
type CancelSlot = Rc<RefCell<Option<AbortHandle>>>;

fn allowed(peers: &Peers, id: EndpointId) -> bool {
    peers
        .borrow()
        .get(&id)
        .is_some_and(|until| *until > js_sys::Date::now())
}

fn err(e: anyhow::Error) -> JsValue {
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

async fn call_sink(sink: &JsValue, method: &str, args: &[JsValue]) -> Result<JsValue> {
    let prop = Reflect::get(sink, &JsValue::from_str(method))
        .map_err(|_| anyhow::anyhow!("save"))?;
    let func: Function = prop.dyn_into().map_err(|_| anyhow::anyhow!("save"))?;
    let js_args = Array::new();
    for a in args {
        js_args.push(a);
    }
    let ret = func
        .apply(sink, &js_args)
        .map_err(|_| anyhow::anyhow!("save"))?;
    JsFuture::from(Promise::resolve(&ret))
        .await
        .map_err(|_| anyhow::anyhow!("save"))
}

fn sink_offset(sink: &JsValue) -> Result<u64> {
    let val = Reflect::get(sink, &JsValue::from_str("offset"))
        .map_err(|_| anyhow::anyhow!("save"))?;
    let n = val.as_f64().context("save")?;
    ensure!(n.is_finite() && n >= 0.0 && n <= MAX_SAFE_JS_INT, "save");
    Ok(n as u64)
}

#[wasm_bindgen]
pub struct Guest {
    ep: Endpoint,
    owner: Option<EndpointId>,
    peers: Peers,
    cancel: RefCell<Option<AbortHandle>>,
    recv_cancel: CancelSlot,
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
        self.cancel_receive();
        self.peers.borrow_mut().clear();
        self.ep.close().await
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
        *self.peers.borrow_mut() = next;
        Ok(())
    }

    pub fn cancel(&self) {
        if let Some(handle) = self.cancel.borrow().as_ref() {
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
        if !allowed(&self.peers, id) || self.cancel.borrow().is_some() {
            return Err("denied".into());
        }
        let batch: Option<BatchInfo> = match batch_json {
            Some(raw) if !raw.trim().is_empty() => Some(
                serde_json::from_str(&raw).map_err(|_| JsValue::from_str("invalid"))?,
            ),
            _ => None,
        };
        let (task, handle) = abortable(self.upload_stream(id, name, size, reader, batch));
        *self.cancel.borrow_mut() = Some(handle);
        let result = task.await;
        self.cancel.borrow_mut().take();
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
        owner: Some(owner),
        peers: Rc::new(RefCell::new(HashMap::from([(
            owner,
            js_sys::Date::now() + 3600000.0,
        )]))),
        cancel: Default::default(),
        recv_cancel: Default::default(),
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
        let recv_cancel = self.recv_cancel.clone();
        spawn_local(async move {
            let busy = Rc::new(Cell::new(false));
            while let Some(incoming) = ep.accept().await {
                let cb = cb.clone();
                let busy = busy.clone();
                let peers = peers.clone();
                let recv_cancel = recv_cancel.clone();
                spawn_local(async move {
                    let Ok(c) = incoming.await else { return };
                    if !allowed(&peers, c.remote_id()) {
                        return;
                    }
                    if let Err(e) = receive(c, &cb, &peers, &busy, &recv_cancel).await {
                        let code = e.to_string();
                        if code != "cancelled" {
                            event(&cb, json!({"type":"failed","error":code}), JsValue::NULL);
                        }
                    }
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
    ) -> Result<()> {
        ensure!(
            size.is_finite() && size >= 0.0 && size <= MAX_SAFE_JS_INT,
            "limit"
        );
        let total = size as u64;
        ensure!(total <= WEB_LIMIT, "limit");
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
            json!({"type":"progress","phase":"hashing","done":0,"size":total}),
            JsValue::NULL,
        );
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
                json!({"type":"progress","phase":"hashing","done":hashed,"size":total}),
                JsValue::NULL,
            );
        }
        let file = FileInfo {
            name,
            size: total,
            hash: hex::encode(hasher.finalize()),
            batch,
        };
        file.check()?;

        event(
            &self.events,
            json!({"type":"progress","phase":"connecting","done":0,"size":total}),
            JsValue::NULL,
        );
        let c = self.ep.connect(peer, ALPN).await?;
        let (tx, rx) = c.open_bi().await?;
        struct UploadAbortGuard {
            conn: Connection,
            tx: Option<SendStream>,
            rx: Option<RecvStream>,
            armed: bool,
        }
        impl Drop for UploadAbortGuard {
            fn drop(&mut self) {
                if self.armed {
                    if let Some(mut tx) = self.tx.take() {
                        let _ = tx.reset(0u32.into());
                    }
                    if let Some(mut rx) = self.rx.take() {
                        let _ = rx.stop(0u32.into());
                    }
                    self.conn.close(0u32.into(), b"cancelled");
                }
            }
        }
        let mut guard = UploadAbortGuard {
            conn: c,
            tx: Some(tx),
            rx: Some(rx),
            armed: true,
        };
        let tx = guard.tx.as_mut().expect("tx");
        let rx = guard.rx.as_mut().expect("rx");
        ensure!(allowed(&self.peers, peer), "denied");
        event(
            &self.events,
            json!({"type":"progress","phase":"waiting","done":0,"size":total}),
            JsValue::NULL,
        );
        write(tx, &Request::Offer { file }).await?;
        let Reply::Ready { offset } = read(rx).await? else {
            bail!("denied")
        };
        ensure!(offset <= total, "file");

        let mut done = offset;
        event(
            &self.events,
            json!({"type":"progress","phase":"sending","done":done,"size":total}),
            JsValue::NULL,
        );
        while done < total {
            ensure!(allowed(&self.peers, peer), "denied");
            let take = (total - done).min(STREAM_CHUNK as u64);
            let chunk = read_slice(&reader, done, take).await?;
            ensure!(chunk.len() as u64 == take, "file");
            tx.write_all(&chunk).await?;
            done += take;
            event(
                &self.events,
                json!({"type":"progress","phase":"sending","done":done,"size":total}),
                JsValue::NULL,
            );
        }
        tx.finish()?;
        event(
            &self.events,
            json!({"type":"progress","phase":"verifying","done":total,"size":total}),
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
        let c = self.ep.connect(peer, ALPN).await?;
        let (mut tx, mut rx) = c.open_bi().await?;
        ensure!(allowed(&self.peers, peer), "denied");
        write(&mut tx, &Request::Clipboard { item }).await?;
        tx.write_all(&bytes).await?;
        tx.finish()?;
        ensure!(matches!(read(&mut rx).await?, Reply::Saved), "denied");
        Ok(())
    }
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
    rx: &mut RecvStream,
    peers: &Peers,
    cb: &Function,
) -> Result<()> {
    let mut done = offset;
    let mut buf = vec![0u8; STREAM_CHUNK];
    event(
        cb,
        json!({"type":"recvProgress","phase":"receiving","done":done,"size":file.size,"name":file.name,"batch":file.batch}),
        JsValue::NULL,
    );
    while done < file.size {
        ensure!(allowed(peers, peer), "denied");
        let need = (file.size - done).min(STREAM_CHUNK as u64) as usize;
        rx.read_exact(&mut buf[..need]).await?;
        let chunk = Uint8Array::from(&buf[..need]);
        call_sink(sink, "write", &[chunk.into()]).await?;
        done += need as u64;
        event(
            cb,
            json!({"type":"recvProgress","phase":"receiving","done":done,"size":file.size,"name":file.name,"batch":file.batch}),
            JsValue::NULL,
        );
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

    if item.kind == "text/plain" {
        let text = String::from_utf8(data).map_err(|_| anyhow::anyhow!("file"))?;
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
        let arr = Uint8Array::from(&data[..]);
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
    finish_reply(tx, Reply::Saved).await
}

async fn receive(
    c: Connection,
    cb: &Function,
    peers: &Peers,
    busy: &Cell<bool>,
    recv_cancel: &CancelSlot,
) -> Result<()> {
    let (mut tx, mut rx) = c.accept_bi().await?;
    let peer = c.remote_id();
    let file = match read(&mut rx).await? {
        Request::Sync { group: None } if allowed(peers, peer) => {
            return finish_reply(&mut tx, Reply::Pong).await;
        }
        Request::Clipboard { item } if allowed(peers, peer) => {
            return receive_clipboard(peer, item, &mut tx, &mut rx, peers, cb).await;
        }
        Request::Offer { file } if allowed(peers, peer) && !busy.replace(true) => file,
        _ => {
            return finish_reply(&mut tx, Reply::Denied).await;
        }
    };
    let _guard = ReceivingGuard(busy, recv_cancel);
    file.check()?;

    let key = hex::encode(Sha256::digest(format!("{}:{}:{}", peer, file.hash, file.name)));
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
        return finish_reply(&mut tx, Reply::Denied).await;
    };

    let offset = sink_offset(&sink)?;
    if offset > file.size || !allowed(peers, peer) {
        let _ = call_sink(&sink, "pause", &[]).await;
        return finish_reply(&mut tx, Reply::Denied).await;
    }

    write(&mut tx, &Reply::Ready { offset }).await?;

    let (task, handle) = abortable(stream_into_sink(
        peer, &file, offset, &sink, &mut rx, peers, cb,
    ));
    *recv_cancel.borrow_mut() = Some(handle);
    let outcome = task.await;
    recv_cancel.borrow_mut().take();

    match outcome {
        Ok(Ok(())) => {
            event(cb, json!({"type":"recvDone"}), JsValue::NULL);
            finish_reply(&mut tx, Reply::Saved).await
        }
        Ok(Err(e)) => {
            let _ = rx.stop(0u32.into());
            let _ = tx.reset(0u32.into());
            c.close(0u32.into(), b"failed");
            let _ = call_sink(&sink, "pause", &[]).await;
            event(cb, json!({"type":"recvEnded","status":"failed"}), JsValue::NULL);
            Err(e)
        }
        Err(_) => {
            let _ = rx.stop(0u32.into());
            let _ = tx.reset(0u32.into());
            c.close(0u32.into(), b"cancelled");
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
