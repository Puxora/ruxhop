use super::*;
use iroh::RelayUrl;
use ruxhop_wire::transport::{builder, resolve_relay};

#[derive(Clone)]
pub(crate) struct Transport {
    pub ep: Endpoint,
    pub relay: Option<RelayUrl>,
    pub port: u16,
}

pub(crate) fn configured_relay(
    internet: bool,
    center: Option<&directory::Directory>,
) -> Result<Option<RelayUrl>> {
    match center {
        Some(c) if internet => resolve_relay(c.relay.as_deref(), &c.url),
        _ => Ok(None),
    }
}

impl Transport {
    pub async fn bind(key: SecretKey, internet: bool, relay: Option<RelayUrl>) -> Result<Self> {
        let preferred =
            32000 + u16::from_be_bytes(key.public().as_bytes()[..2].try_into()?) % 27000;
        let build = || {
            let ep = builder(relay.as_ref())
                .secret_key(key.clone())
                .alpns(vec![ALPN.to_vec()]);
            if internet {
                ep
            } else {
                ep.clear_address_lookup().relay_mode(RelayMode::Disabled)
            }
        };
        let ep = match build()
            .bind_addr(format!("0.0.0.0:{preferred}"))?
            .bind()
            .await
        {
            Ok(ep) => ep,
            Err(_) => build().bind().await?,
        };
        let port = ep
            .bound_sockets()
            .iter()
            .find(|a| a.is_ipv4())
            .context("bind")?
            .port();
        Ok(Self { ep, relay, port })
    }
}

impl Engine {
    pub(crate) fn ep(&self) -> Endpoint {
        self.transport.borrow().ep.clone()
    }

    pub(crate) fn port(&self) -> u16 {
        self.transport.borrow().port
    }

    // Changing centers must discard cached remote addresses as well as the old
    // relay map. Keep the identity, pending UI state and local history intact.
    pub(crate) async fn refresh_transport(&self) -> Result<()> {
        let relay = configured_relay(self.internet, self.lock().disk.center.as_ref())?;
        if relay == self.transport.borrow().relay {
            return Ok(());
        }
        let next = Transport::bind(self.ep().secret_key().clone(), self.internet, relay).await?;
        let old = self.transport.send_replace(next);
        let stale: Vec<_> = self
            .conns
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .drain()
            .map(|(_, conn)| conn)
            .collect();
        for conn in stale {
            conn.close(0u32.into(), b"transport");
        }
        {
            let mut s = self.lock();
            s.active.clear();
            s.probing.clear();
        }
        self.rediscover
            .send_modify(|epoch| *epoch = epoch.wrapping_add(1));
        self.wake.notify_one();
        tokio::spawn(async move {
            old.ep.close().await;
        });
        Ok(())
    }

    pub(crate) async fn closed(&self) {
        let mut current = self.transport.subscribe();
        loop {
            let ep = current.borrow_and_update().ep.clone();
            ep.closed().await;
            if !current.has_changed().unwrap_or(false) {
                break;
            }
        }
    }

    pub(crate) async fn next_incoming(&self) -> Option<iroh::endpoint::Incoming> {
        let mut current = self.transport.subscribe();
        loop {
            let ep = current.borrow_and_update().ep.clone();
            let incoming = ep.accept().await;
            if !current.has_changed().unwrap_or(false) {
                return incoming;
            }
        }
    }
}
