//! Relay policy and stream lifecycle shared by native and browser endpoints.
use anyhow::{Result, ensure};
use iroh::{
    Endpoint, EndpointAddr, EndpointId, RelayMode, RelayUrl,
    endpoint::{Builder, ReadError, ReadExactError, RecvStream, SendStream, WriteError, presets},
};

/// An absent hint means a standalone/legacy center. An invalid hint must never
/// silently send a private account's traffic to the public relays.
pub fn resolve_relay(hint: Option<&str>, origin: &str) -> Result<Option<RelayUrl>> {
    let Some(raw) = hint else { return Ok(None) };
    let raw = if raw == "same-origin" { origin } else { raw };
    let url: RelayUrl = raw.parse().map_err(|_| anyhow::anyhow!("address"))?;
    ensure!(
        (url.scheme() == "https"
            || (url.scheme() == "http"
                && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))))
            && url.host().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && url.path() == "/"
            && url.port() != Some(0),
        "address"
    );
    Ok(Some(url))
}

pub fn builder(relay: Option<&RelayUrl>) -> Builder {
    match relay {
        Some(url) => Endpoint::builder(presets::Minimal)
            .clear_address_lookup()
            .relay_mode(RelayMode::custom([url.clone()])),
        None => Endpoint::builder(presets::N0),
    }
}

pub fn destination(id: EndpointId, relay: Option<&RelayUrl>) -> EndpointAddr {
    let addr = EndpointAddr::new(id);
    match relay {
        Some(url) => addr.with_relay_url(url.clone()),
        None => addr,
    }
}

// A cancellation is scoped to one QUIC stream. Closing the whole connection
// would also tear down concurrent clipboard, sync and reverse transfers.
pub const CANCEL: u32 = 0x5258;
pub const FAILED: u32 = 0x5259;
pub const CANCEL_BATCH: u32 = 0x525a;
pub const RECEIPT_CHUNK: usize = 64 * 1024;

// Negotiated on Offer/Ready. Older peers send only Saved. Receipt frames
// are consumed concurrently with file writes, never one RTT per chunk.
pub async fn receipts(
    rx: &mut RecvStream,
    mut done: u64,
    size: u64,
    mut report: impl FnMut(u64) -> Result<()>,
) -> Result<()> {
    while done < size {
        let crate::Reply::Progress { done: next } = crate::read(rx).await? else {
            anyhow::bail!("file")
        };
        ensure!(next > done && next <= size, "file");
        report(next)?;
        done = next;
    }
    Ok(())
}

pub fn disconnected(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<ReadExactError>(),
        Some(ReadExactError::ReadError(ReadError::ConnectionLost(_)))
    ) || matches!(
        error.downcast_ref::<ReadError>(),
        Some(ReadError::ConnectionLost(_))
    ) || matches!(
        error.downcast_ref::<WriteError>(),
        Some(WriteError::ConnectionLost(_))
    )
}

pub fn cancelled(error: &anyhow::Error) -> bool {
    batch_cancelled(error) || stopped_with(error, CANCEL) || error.to_string() == "cancelled"
}

pub fn batch_cancelled(error: &anyhow::Error) -> bool {
    stopped_with(error, CANCEL_BATCH) || error.to_string() == "batchCancelled"
}

fn stopped_with(error: &anyhow::Error, value: u32) -> bool {
    let code = value.into();
    matches!(error.downcast_ref::<ReadExactError>(),
        Some(ReadExactError::ReadError(ReadError::Reset(c))) if *c == code)
        || matches!(error.downcast_ref::<ReadError>(), Some(ReadError::Reset(c)) if *c == code)
        || matches!(error.downcast_ref::<WriteError>(), Some(WriteError::Stopped(c)) if *c == code)
}

pub struct FileStream {
    pub tx: SendStream,
    pub rx: RecvStream,
    pub armed: bool,
}

impl FileStream {
    pub fn new(tx: SendStream, rx: RecvStream) -> Self {
        Self {
            tx,
            rx,
            armed: true,
        }
    }
}

impl Drop for FileStream {
    fn drop(&mut self) {
        if self.armed {
            let _ = self.tx.reset(CANCEL.into());
            let _ = self.rx.stop(CANCEL.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_peers_do_not_require_progress_frames() {
        let ready = serde_json::json!({"type": "ready", "offset": 7});
        assert!(matches!(
            serde_json::from_value::<crate::Reply>(ready).unwrap(),
            crate::Reply::Ready {
                offset: 7,
                progress: false,
                listing: false,
                direct_answer: None,
                direct_receive_window: None,
            }
        ));
        let offer = serde_json::json!({
            "type": "offer",
            "file": {"name": "test.bin", "size": 42, "hash": "a".repeat(64)}
        });
        assert!(matches!(
            serde_json::from_value::<crate::Request>(offer).unwrap(),
            crate::Request::Offer {
                progress: false,
                listing: false,
                direct_offer: None,
                ..
            }
        ));
    }

    #[test]
    fn configured_relay_is_pinned_without_public_fallback() {
        let id = iroh::SecretKey::from_bytes(&[17; 32]).public();
        let url = resolve_relay(Some("same-origin"), "https://host.example:8443")
            .unwrap()
            .unwrap();
        assert_eq!(url.to_string(), "https://host.example:8443/");
        assert_eq!(destination(id, Some(&url)).relay_urls().next(), Some(&url));
        assert!(resolve_relay(None, "").unwrap().is_none());
        for bad in [
            "",
            "http://host.example",
            "https://user@host.example",
            "https://host.example/?token=a",
            "https://host.example/path",
        ] {
            assert!(resolve_relay(Some(bad), "").is_err());
        }
    }
}
