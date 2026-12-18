use crate::{call_method, call_sink, event, read_slice};
use anyhow::{Context, Result, bail, ensure};
use futures_util::future::{Either, select};
use iroh::{
    EndpointId,
    endpoint::{RecvStream, SendStream},
};
use js_sys::{Function, Uint8Array};
use ruxhop_wire::{
    read,
    transport::{CANCEL, CANCEL_BATCH},
    write,
};
use serde_json::json;
use std::{ops::Range, pin::pin};
use wasm_bindgen::{JsCast, JsValue};

pub(crate) const CHUNK_BYTES: usize = 32 * 1024;
const WINDOW_BYTES: u64 = 512 * 1024;
const MAX_SDP: usize = 16 * 1024;

fn valid_sdp(sdp: &str) -> bool {
    !sdp.is_empty() && sdp.len() <= MAX_SDP
}

fn is_cancel(code: u64) -> bool {
    code == u64::from(CANCEL) || code == u64::from(CANCEL_BATCH)
}

pub(crate) struct Channel(JsValue);

impl Channel {
    pub(crate) async fn prepare(
        cb: &Function,
        peer: EndpointId,
        offer: Option<&str>,
    ) -> Option<(Self, String)> {
        if offer.is_some_and(|sdp| !valid_sdp(sdp)) {
            return None;
        }
        let value = event(
            cb,
            json!({
                "type": "directFile",
                "peer": peer.to_string(),
                "offer": offer,
                "receiveWindow": WINDOW_BYTES,
            }),
            JsValue::NULL,
        );
        if !value.is_object() || value.is_null() {
            return None;
        }
        let channel = Self(value);
        let sdp = call_sink(&channel.0, "prepare", &[])
            .await
            .ok()?
            .as_string()?;
        valid_sdp(&sdp).then_some((channel, sdp))
    }

    async fn connect(&self, answer: Option<&str>) -> bool {
        if answer.is_some_and(|sdp| !valid_sdp(sdp)) {
            return false;
        }
        let answer = answer.map_or(JsValue::NULL, JsValue::from_str);
        call_sink(&self.0, "connect", &[answer])
            .await
            .ok()
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
    }

    pub(crate) async fn send_file(
        &self,
        reader: &Function,
        range: Range<u64>,
        control: &SendStream,
        authorized: impl Fn() -> bool,
        mut report: impl FnMut(u64) -> Result<()>,
    ) -> Result<()> {
        let mut sent = range.start;
        let mut saved = range.start;
        while sent < range.end {
            let limit = (sent + WINDOW_BYTES).min(range.end);
            while sent < limit {
                ensure!(authorized(), "denied");
                let len = (limit - sent).min(CHUNK_BYTES as u64);
                let bytes = read_slice(reader, sent, len).await?;
                ensure!(bytes.len() as u64 == len, "file");
                ensure!(authorized(), "denied");
                let bytes = Uint8Array::from(bytes.as_slice());
                call_method(&self.0, "send", &[bytes.into()])
                    .map_err(|_| anyhow::anyhow!("offline"))?;
                sent += len;
            }
            // Bound queued data by bytes written by the receiver, even with slow storage.
            while saved < sent {
                let done = self.read_frame(control).await?.as_f64().context("file")?;
                ensure!(
                    done == done.trunc() && done > saved as f64 && done <= sent as f64,
                    "file"
                );
                saved = done as u64;
                report(saved)?;
            }
        }
        ensure!(authorized(), "denied");
        call_method(&self.0, "finish", &[]).map_err(|_| anyhow::anyhow!("offline"))?;
        Ok(())
    }

    async fn read_frame(&self, control: &SendStream) -> Result<JsValue> {
        let pending = call_sink(&self.0, "read", &[]);
        match select(pin!(control.stopped()), pin!(pending)).await {
            Either::Left((Ok(Some(code)), _)) if is_cancel(code.into_inner()) => bail!("cancelled"),
            Either::Left(_) => bail!("offline"),
            Either::Right((result, _)) => result.map_err(|_| anyhow::anyhow!("offline")),
        }
    }

    pub(crate) async fn resolve_io_failure(
        &self,
        result: Result<()>,
        control: &SendStream,
    ) -> Result<()> {
        let Err(error) = result else { return Ok(()) };
        // The data channel can close before a cancellation reaches the peer over Iroh.
        if error.to_string() == "offline" {
            let timeout = call_sink(&self.0, "waitForControl", &[]);
            if let Either::Left((Ok(Some(code)), _)) =
                select(pin!(control.stopped()), pin!(timeout)).await
                && is_cancel(code.into_inner())
            {
                bail!("cancelled");
            }
        }
        Err(error)
    }

    pub(crate) async fn read(&self, control: &SendStream) -> Result<Option<Uint8Array>> {
        let value = self.read_frame(control).await?;
        if value.is_null() {
            return Ok(None);
        }
        value
            .dyn_into()
            .map(Some)
            .map_err(|_| anyhow::anyhow!("file"))
    }

    pub(crate) fn acknowledge(&self, done: u64) -> Result<()> {
        call_method(&self.0, "acknowledge", &[JsValue::from_f64(done as f64)])
            .map_err(|_| anyhow::anyhow!("offline"))?;
        Ok(())
    }
}

impl Drop for Channel {
    fn drop(&mut self) {
        let _ = call_method(&self.0, "close", &[]);
    }
}

pub(crate) async fn choose(
    channel: Option<Channel>,
    answer: Option<&str>,
    tx: &mut SendStream,
    rx: &mut RecvStream,
) -> Result<Option<Channel>> {
    let Some(answer) = answer else {
        return Ok(None);
    };
    let ready = match channel.as_ref() {
        Some(channel) => channel.connect(Some(answer)).await,
        None => false,
    };
    write(tx, &ready).await?;
    if ready && read::<bool>(rx).await? {
        return Ok(channel);
    }
    Ok(None)
}

pub(crate) async fn accept(
    channel: Option<Channel>,
    tx: &mut SendStream,
    rx: &mut RecvStream,
) -> Result<Option<Channel>> {
    let Some(channel) = channel else {
        return Ok(None);
    };
    if !read::<bool>(rx).await? {
        return Ok(None);
    }
    let ready = channel.connect(None).await;
    write(tx, &ready).await?;
    Ok(ready.then_some(channel))
}

pub(crate) fn report_path(cb: &Function, peer: EndpointId, direct: bool, incoming: bool) {
    event(
        cb,
        json!({"type":"filePath","peer":peer.to_string(),"direct":direct,"incoming":incoming}),
        JsValue::NULL,
    );
}
