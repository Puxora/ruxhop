use super::*;
use iroh::{EndpointAddr, endpoint::Connection};
use relayleaf_wire::{Reply, Request, read, write};
use tokio::time::{Duration, sleep, timeout};
fn local_source(addr: &SocketAddr) -> bool {
    let ip = addr.ip().to_canonical();
    // QUIC can select a virtual adapter on the same machine. Do not whitelist a VPN subnet.
    ip.is_loopback()
        || relayleaf_wire::private_ip(ip)
        || if_addrs::get_if_addrs()
            .is_ok_and(|nics| nics.iter().any(|a| a.ip().to_canonical() == ip))
}
pub(crate) fn path(conn: &Connection) -> &'static str {
    for p in conn.paths().iter().filter(|p| p.is_selected()) {
        if p.is_relay() {
            return "relay";
        }
        if let iroh::TransportAddr::Ip(a) = p.remote_addr()
            && local_source(a)
        {
            return "lan";
        }
    }
    "direct"
}
impl Engine {
    pub(crate) fn start(self: &Arc<Self>) {
        let this = self.clone();
        tokio::spawn(async move {
            while let Some(incoming) = this.ep.accept().await {
                // At handshake time the selected path watcher is not populated yet.
                let lan = matches!(incoming.remote_addr(),iroh::endpoint::IncomingAddr::Ip(a) if local_source(&a));
                if !this.internet && !lan {
                    incoming.refuse();
                    continue;
                }
                let Ok(guard) = this.limit.clone().try_acquire_owned() else {
                    incoming.refuse();
                    continue;
                };
                let app = this.clone();
                tokio::spawn(async move {
                    let _guard = guard;
                    if let Ok(Ok(c)) = timeout(Duration::from_secs(10), incoming).await {
                        // Malformed requests and dropped clients end only their own connection.
                        let _ = app.serve(c, lan).await;
                    }
                });
            }
        });
        let this = self.clone();
        tokio::spawn(async move {
            loop {
                let peers: Vec<_> = {
                    let s = this.lock();
                    s.members()
                        .filter(|m| s.trusted(&this.id(), &m.id))
                        .cloned()
                        .collect()
                };
                for m in peers {
                    let app = this.clone();
                    tokio::spawn(async move {
                        let _ = timeout(Duration::from_secs(12), app.sync(&m)).await;
                    });
                }
                tokio::select! {
                    _=this.ep.closed()=>break,
                    _=this.wake.notified()=>{},
                    _=sleep(Duration::from_secs(18))=>{}
                }
            }
        });
        self.discovery();
    }
    pub(crate) async fn connect(&self, id: &str, addrs: &[SocketAddr]) -> Result<Connection> {
        let mut dest = EndpointAddr::new(id.parse()?);
        if let Some(hint) = self.hint(id) {
            dest = dest.with_ip_addr(hint);
        }
        for a in addrs.iter().filter(|a| relayleaf_wire::local(a)) {
            dest = dest.with_ip_addr(*a);
        }
        ensure!(self.internet || dest.ip_addrs().next().is_some(), "offline");
        timeout(Duration::from_secs(22), self.ep.connect(dest, ALPN))
            .await
            .map_err(|_| anyhow::anyhow!("offline"))?
            .map_err(Into::into)
    }
    async fn sync(&self, m: &Member) -> Result<()> {
        let c = self.connect(&m.id, &m.hints).await?;
        let group = {
            let s = self.lock();
            ensure!(s.trusted(&self.id(), &m.id), "unknown");
            s.disk.group.clone().filter(|_| s.disk.center.is_none())
        };
        let (mut tx, mut rx) = c.open_bi().await?;
        write(&mut tx, &Request::Sync { group }).await?;
        tx.finish()?;
        match read::<Reply>(&mut rx).await? {
            Reply::Group { group } => {
                self.apply_group(group)?;
                let mut s = self.lock();
                if s.trusted(&self.id(), &m.id) {
                    s.online(&m.id, path(&c));
                }
            }
            Reply::Pong => {
                let mut s = self.lock();
                if s.trusted(&self.id(), &m.id) {
                    s.online(&m.id, path(&c));
                }
            }
            Reply::Denied => {
                // Only the authenticated group owner may withdraw this device's own membership.
                let mut s = self.lock();
                if s.disk.center.is_none() && s.disk.group.as_ref().is_some_and(|g| g.owner == m.id)
                {
                    s.disk.edit(&self.dir, |d| {
                        d.revoked = true;
                        d.auto.clear();
                        Ok(())
                    })?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    async fn serve(&self, c: Connection, lan: bool) -> Result<()> {
        let peer = c.remote_id().to_string();
        let (mut tx, mut rx) = timeout(Duration::from_secs(12), c.accept_bi()).await??;
        let req: Request = timeout(Duration::from_secs(10), read(&mut rx)).await??;
        let reply = match req {
            Request::Join { nonce, member } => self
                .accept_join(&peer, &c, member, &nonce, lan)
                .await
                .unwrap_or(Reply::Denied),
            Request::Sync { group } => {
                let trusted = self.lock().trusted(&self.id(), &peer);
                if !trusted {
                    Reply::Denied
                } else {
                    if let Some(g) = group {
                        self.apply_group(g)?
                    }
                    let mut s = self.lock();
                    if !s.trusted(&self.id(), &peer) {
                        Reply::Denied
                    } else {
                        s.online(&peer, path(&c));
                        if s.disk.center.is_some() || s.guests.contains_key(&peer) {
                            Reply::Pong
                        } else {
                            Reply::Group {
                                group: s.disk.group.clone().context("no_group")?,
                            }
                        }
                    }
                }
            }
            Request::Clipboard { item } => {
                if self.lock().trusted(&self.id(), &peer) {
                    self.lock().online(&peer, path(&c));
                    self.receive_clipboard(&peer, item, &mut rx)
                        .await
                        .unwrap_or(Reply::Denied)
                } else {
                    Reply::Denied
                }
            }
            Request::ClipboardOffer { item } => {
                if self.lock().trusted(&self.id(), &peer) {
                    self.lock().online(&peer, path(&c));
                    self.receive_clipboard_offer(&peer, item)
                        .unwrap_or(Reply::Denied)
                } else {
                    Reply::Denied
                }
            }
            Request::ClipboardFetch { id } => {
                if self.lock().trusted(&self.id(), &peer) {
                    self.lock().online(&peer, path(&c));
                    let _ = self.serve_clipboard_fetch(&peer, &id, &mut tx).await;
                    return Ok(());
                } else {
                    Reply::Denied
                }
            }
            Request::Offer { file } => {
                if self.lock().trusted(&self.id(), &peer) {
                    self.lock().online(&peer, path(&c));
                    match self.receive(&peer, file, &mut tx, &mut rx).await {
                        Ok(r) => r,
                        Err(e) if e.to_string() == "cancelled" => {
                            c.close(0u32.into(), b"cancelled");
                            return Ok(());
                        }
                        Err(_) => Reply::Denied,
                    }
                } else {
                    Reply::Denied
                }
            }
        };
        write(&mut tx, &reply).await?;
        tx.finish()?;
        let _ = timeout(Duration::from_secs(8), tx.stopped()).await;
        Ok(())
    }
}
