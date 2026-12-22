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

const FRAME_BYTES: u32 = 32 * 1024;
const LEGACY_WINDOW_BYTES: u32 = 512 * 1024;
// A receiver must acknowledge a write before a legacy sender runs out of credit.
const IO_BATCH_BYTES: u32 = LEGACY_WINDOW_BYTES / 2;
const SEND_BATCH_BYTES: u32 = 64 * 1024;
pub(crate) const RECEIVE_WINDOW_BYTES: u32 = 4 * 1024 * 1024;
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
                "receiveWindow": RECEIVE_WINDOW_BYTES,
                "frameSize": FRAME_BYTES,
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
        receive_window: Option<u32>,
        authorized: impl Fn() -> bool,
        mut report: impl FnMut(u64) -> Result<()>,
    ) -> Result<()> {
        // Old receivers omit the window and still require 32 KiB frames.
        let window = receive_window
            .unwrap_or(LEGACY_WINDOW_BYTES)
            .clamp(LEGACY_WINDOW_BYTES, RECEIVE_WINDOW_BYTES);
        let window = u64::from(window / FRAME_BYTES * FRAME_BYTES);
        let mut sent = range.start;
        let mut saved = range.start;
        let mut batch = Uint8Array::new_with_length(0);
        let mut consumed = 0;
        while saved < range.end {
            ensure!(authorized(), "denied");
            let credit = window - (sent - saved);
            if sent == range.end || credit == 0 {
                let done = self
                    .wait_on_channel(control, "read")
                    .await?
                    .as_f64()
                    .context("file")?;
                ensure!(
                    done == done.trunc() && done > saved as f64 && done <= sent as f64,
                    "file"
                );
                saved = done as u64;
                ensure!(
                    saved == range.end || (saved - range.start) % u64::from(FRAME_BYTES) == 0,
                    "file"
                );
                report(saved)?;
                continue;
            }
            if consumed == batch.length() {
                let len = (range.end - sent).min(u64::from(IO_BATCH_BYTES));
                batch = read_slice(reader, sent, len).await?;
                ensure!(u64::from(batch.length()) == len, "file");
                consumed = 0;
            }
            let len =
                u64::from((batch.length() - consumed).min(SEND_BATCH_BYTES)).min(credit) as u32;
            let bytes = batch.subarray(consumed, consumed + len);
            self.wait_on_channel(control, "waitForSend").await?;
            ensure!(authorized(), "denied");
            call_method(&self.0, "send", &[bytes.into()])
                .map_err(|_| anyhow::anyhow!("offline"))?;
            sent += u64::from(len);
            consumed += len;
        }
        ensure!(authorized(), "denied");
        call_method(&self.0, "finish", &[]).map_err(|_| anyhow::anyhow!("offline"))?;
        Ok(())
    }

    pub(crate) async fn receive_file(
        &self,
        sink: &JsValue,
        range: Range<u64>,
        control: &SendStream,
        authorized: impl Fn() -> bool,
        mut report: impl FnMut(u64),
    ) -> Result<()> {
        let mut done = range.start;
        while done < range.end {
            let len = (range.end - done).min(u64::from(IO_BATCH_BYTES)) as u32;
            let batch = Uint8Array::new_with_length(len);
            let mut filled = 0;
            while filled < len {
                ensure!(authorized(), "denied");
                let chunk: Uint8Array = self
                    .wait_on_channel(control, "read")
                    .await?
                    .dyn_into()
                    .map_err(|_| anyhow::anyhow!("file"))?;
                let need = (len - filled).min(FRAME_BYTES);
                ensure!(chunk.length() == need, "file");
                batch.set(&chunk, filled);
                filled += need;
            }
            ensure!(authorized(), "denied");
            call_sink(sink, "write", &[batch.into()]).await?;
            done += u64::from(len);
            call_method(&self.0, "acknowledge", &[JsValue::from_f64(done as f64)])
                .map_err(|_| anyhow::anyhow!("offline"))?;
            report(done);
        }
        ensure!(
            self.wait_on_channel(control, "read").await?.is_null(),
            "file"
        );
        Ok(())
    }

    async fn wait_on_channel(&self, control: &SendStream, method: &str) -> Result<JsValue> {
        let pending = call_sink(&self.0, method, &[]);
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
