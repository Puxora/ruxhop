use crate::*;
#[cfg(not(test))]
use mdns_sd::ServiceInfo;
use mdns_sd::{ServiceDaemon, ServiceEvent};
use ruxhop_wire::{Ticket, local};
#[cfg(not(test))]
use std::net::IpAddr;
#[cfg(not(test))]
use tokio::time::interval;
use tokio::time::{Duration, timeout};

const SERVICE: &str = "_ruxhop-join._udp.local.";

#[derive(Default)]
pub(crate) struct Bonjour {
    daemon: Mutex<Option<ServiceDaemon>>,
    browser: tokio::sync::Mutex<()>,
}

impl Bonjour {
    fn daemon(&self) -> Result<ServiceDaemon> {
        let mut daemon = self.daemon.lock().map_err(|_| anyhow::anyhow!("offline"))?;
        if let Some(daemon) = daemon.as_ref() {
            return Ok(daemon.clone());
        }
        let created = ServiceDaemon::new()?;
        *daemon = Some(created.clone());
        Ok(created)
    }

    pub(crate) async fn find(&self, code: &str, own_id: &str) -> Option<Ticket> {
        let _browser = self.browser.try_lock().ok()?;
        let daemon = self.daemon().ok()?;
        let events = daemon.browse(SERVICE).ok()?;
        let found = timeout(Duration::from_millis(1500), async {
            while let Ok(event) = events.recv_async().await {
                let ServiceEvent::ServiceResolved(service) = event else {
                    continue;
                };
                if service.get_property_val_str("code") != Some(code) {
                    continue;
                }
                let Some(owner) = service.get_property_val_str("id") else {
                    continue;
                };
                if owner == own_id || owner.parse::<iroh::EndpointId>().is_err() {
                    continue;
                }
                let hints = service
                    .get_addresses_v4()
                    .into_iter()
                    .map(|address| SocketAddr::from((address, service.get_port())))
                    .filter(local)
                    .take(8)
                    .collect::<Vec<_>>();
                if !hints.is_empty() {
                    return Some(Ticket {
                        owner: owner.into(),
                        nonce: code.into(),
                        hints,
                    });
                }
            }
            None
        })
        .await
        .ok()
        .flatten();
        let _ = daemon.stop_browse(SERVICE);
        found
    }
}

#[cfg(not(test))]
impl Engine {
    pub(crate) fn advertise_connection(self: &Arc<Self>) {
        let app = self.clone();
        tokio::spawn(async move {
            let mut published: Option<String> = None;
            let id = app.id();
            let host = format!("ruxhop-{}.local.", &id[..12]);
            let mut tick = interval(Duration::from_secs(1));
            let mut changes = app.rediscover.subscribe();
            loop {
                tokio::select! {
                    _ = app.closed() => break,
                    _ = tick.tick() => {},
                    _ = changes.changed() => {},
                }
                let code = app
                    .lock()
                    .invite
                    .as_ref()
                    .filter(|i| !i.guest_only && i.until > now())
                    .map(|i| i.locator.clone());
                let name = code.as_ref().map(|code| format!("{code}-{}", &id[..12]));
                let current = name.as_ref().map(|name| format!("{name}.{SERVICE}"));
                if current == published {
                    continue;
                }
                let Ok(daemon) = app.bonjour.daemon() else {
                    continue;
                };
                if let Some(previous) = published.take() {
                    let _ = daemon.unregister(&previous);
                }
                if let (Some(code), Some(name)) = (code, name) {
                    let addresses: Vec<IpAddr> =
                        app.local_hints().iter().map(SocketAddr::ip).collect();
                    if addresses.is_empty() {
                        continue;
                    }
                    let properties = [("id", id.as_str()), ("code", code.as_str())];
                    if let Ok(service) = ServiceInfo::new(
                        SERVICE,
                        &name,
                        &host,
                        addresses.as_slice(),
                        app.port(),
                        &properties[..],
                    ) && daemon.register(service).is_ok()
                    {
                        published = current;
                    }
                }
            }
            if let Ok(daemon) = app.bonjour.daemon.lock()
                && let Some(daemon) = daemon.as_ref()
            {
                if let Some(name) = published {
                    let _ = daemon.unregister(&name);
                }
                let _ = daemon.shutdown();
            }
        });
    }
}
