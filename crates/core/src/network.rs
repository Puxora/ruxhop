use super::*;
use iroh::endpoint::Connection;
use ruxhop_wire::{Reply, Request, read, write};
use tokio::time::{Duration, sleep, timeout};
fn local_source(addr: &SocketAddr) -> bool {
    let ip = addr.ip().to_canonical();
    // QUIC can select a virtual adapter on the same machine. Do not whitelist a VPN subnet.
    ip.is_loopback()
        || ruxhop_wire::private_ip(ip)
        || if_addrs::get_if_addrs()
            .is_ok_and(|nics| nics.iter().any(|a| a.ip().to_canonical() == ip))
}
fn selected_local(conn: &Connection) -> bool {
    conn.paths().iter().any(|p| {
        p.is_selected() && matches!(p.remote_addr(),iroh::TransportAddr::Ip(a) if local_source(a))
    })
}
impl Engine {
    pub(crate) fn start(self: &Arc<Self>) {
        let this = self.clone();
        tokio::spawn(async move {
            while let Some(incoming) = this.next_incoming().await {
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
                    _=this.closed()=>break,
                    _=this.wake.notified()=>{},
                    _=sleep(Duration::from_secs(18))=>{}
                }
            }
        });
        self.discovery();
    }
    pub(crate) fn cache_conn(&self, peer: &str, conn: &Connection) {
        let _ = self.track_connection(peer, conn);
    }
    // Keep the transfer's path visible if a simultaneous ping arrives on a
    // second, independently established connection to the same device.
    pub(crate) fn track_connection(
        &self,
        peer: &str,
        conn: &Connection,
    ) -> Option<Arc<ruxhop_wire::routes::Tracked>> {
        if conn.close_reason().is_some() {
            return None;
        }
        if let Ok(mut map) = self.conns.lock() {
            map.retain(|_, c| c.close_reason().is_none());
            if map.len() >= 64 && !map.contains_key(peer) {
                return None;
            }
            if let Some(v) = map.get(peer) {
                if v.stable_id() == conn.stable_id() {
                    return Some(v.clone());
                }
                if Arc::strong_count(v) > 1 {
                    return None;
                }
            }
            let mut events = conn.path_events();
            let (tracked, observer) = ruxhop_wire::routes::Tracked::new(
                conn,
                self.transport.borrow().relay.clone(),
                crate::route_scope::classify,
                now,
            );
            let tracked = Arc::new(tracked);
            map.insert(peer.to_owned(), tracked.clone());
            tokio::spawn(async move {
                use futures_util::StreamExt;
                while let Some(event) = events.next().await {
                    observer.event(event);
                }
            });
            return Some(tracked);
        }
        None
    }
    pub(crate) fn evict_conn(&self, peer: &str, conn: &Connection) {
        if let Ok(mut map) = self.conns.lock()
            && map
                .get(peer)
                .is_some_and(|existing| existing.stable_id() == conn.stable_id())
        {
            map.remove(peer);
        }
    }
    pub(crate) fn warm_conn(&self, peer: &str) -> Option<Connection> {
        let mut map = self.conns.lock().ok()?;
        if let Some(conn) = map.get(peer) {
            if conn.close_reason().is_none() {
                return Some(conn.connection.clone());
            }
            map.remove(peer);
        }
        None
    }
    pub(crate) fn drop_conn(&self, peer: &str) {
        if let Ok(mut map) = self.conns.lock()
            && let Some(conn) = map.remove(peer)
        {
            conn.close(0u32.into(), b"revoked");
        }
    }
    pub(crate) fn attach_outbound(self: &Arc<Self>, peer: &str, conn: &Connection) {
        if conn.close_reason().is_some() {
            return;
        }
        self.cache_conn(peer, conn);
        let app = self.clone();
        let c = conn.clone();
        let lan = selected_local(&c);
        tokio::spawn(async move {
            let _ = app.serve(c, lan).await;
        });
    }
    pub(crate) async fn connect_warm(
        self: &Arc<Self>,
        id: &str,
        addrs: &[SocketAddr],
    ) -> Result<Connection> {
        if let Some(conn) = self.warm_conn(id) {
            return Ok(conn);
        }
        let conn = self.connect(id, addrs).await?;
        self.attach_outbound(id, &conn);
        Ok(conn)
    }
    pub(crate) async fn open_file_stream(
        self: &Arc<Self>,
        m: &Member,
    ) -> Result<(
        Connection,
        iroh::endpoint::SendStream,
        iroh::endpoint::RecvStream,
    )> {
        let c = self.connect_warm(&m.id, &m.hints).await?;
        if let Ok(Ok((tx, rx))) = timeout(Duration::from_secs(4), c.open_bi()).await {
            return Ok((c, tx, rx));
        }
        self.evict_conn(&m.id, &c);
        let fresh = self.connect_warm(&m.id, &m.hints).await?;
        let (tx, rx) = timeout(Duration::from_secs(4), fresh.open_bi()).await??;
        Ok((fresh, tx, rx))
    }

    pub(crate) async fn connect(&self, id: &str, addrs: &[SocketAddr]) -> Result<Connection> {
        let current = self.transport.borrow().clone();
        let relay = transport::configured_relay(self.internet, self.lock().disk.center.as_ref())?;
        ensure!(relay == current.relay, "offline");
        let mut dest = ruxhop_wire::transport::destination(id.parse()?, relay.as_ref());
        if let Some(hint) = self.hint(id) {
            dest = dest.with_ip_addr(hint);
        }
        for a in addrs.iter().filter(|a| ruxhop_wire::local(a)) {
            dest = dest.with_ip_addr(*a);
        }
        ensure!(self.internet || dest.ip_addrs().next().is_some(), "offline");
        timeout(Duration::from_secs(22), current.ep.connect(dest, ALPN))
            .await
            .map_err(|_| anyhow::anyhow!("offline"))?
            .map_err(Into::into)
    }
    async fn sync(self: &Arc<Self>, m: &Member) -> Result<()> {
        let mut c = self.connect_warm(&m.id, &m.hints).await?;
        let group = {
            let s = self.lock();
            ensure!(s.trusted(&self.id(), &m.id), "unknown");
            s.disk.group.clone().filter(|_| s.disk.center.is_none())
        };
        let (mut tx, mut rx) = match timeout(Duration::from_secs(6), c.open_bi()).await {
            Ok(Ok(pair)) => pair,
            _ => {
                self.evict_conn(&m.id, &c);
                let fresh = self.connect(&m.id, &m.hints).await?;
                self.attach_outbound(&m.id, &fresh);
                c = fresh;
                c.open_bi().await?
            }
        };
        write(&mut tx, &Request::Sync { group }).await?;
        tx.finish()?;
        let reply = match timeout(Duration::from_secs(8), read::<Reply>(&mut rx)).await {
            Ok(Ok(r)) => r,
            Ok(Err(e)) => {
                self.evict_conn(&m.id, &c);
                return Err(e);
            }
            Err(_) => {
                self.evict_conn(&m.id, &c);
                anyhow::bail!("offline");
            }
        };
        match reply {
            Reply::Group { group } => {
                self.apply_group(group)?;
                let mut s = self.lock();
                if s.trusted(&self.id(), &m.id) {
                    s.online(&m.id);
                }
            }
            Reply::Pong => {
                let mut s = self.lock();
                if s.trusted(&self.id(), &m.id) {
                    s.online(&m.id);
                }
            }
            Reply::Denied { .. } => {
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
    async fn serve(self: &Arc<Self>, c: Connection, lan: bool) -> Result<()> {
        let peer = c.remote_id().to_string();
        if self.lock().trusted(&self.id(), &peer) {
            self.cache_conn(&peer, &c);
        }
        loop {
            let incoming = if self.lock().trusted(&self.id(), &peer) {
                match timeout(Duration::from_secs(90), c.accept_bi()).await {
                    Ok(incoming) => incoming,
                    Err(_)
                        if self
                            .warm_conn(&peer)
                            .is_some_and(|v| v.stable_id() == c.stable_id()) =>
                    {
                        continue;
                    }
                    Err(_) => break,
                }
            } else {
                timeout(Duration::from_secs(12), c.accept_bi()).await?
            };
            let Ok((mut tx, mut rx)) = incoming else {
                break;
            };
            let app = self.clone();
            let conn = c.clone();
            let peer_id = peer.clone();
            tokio::spawn(async move {
                let _ = app
                    .handle_stream(&conn, &peer_id, lan, &mut tx, &mut rx)
                    .await;
            });
        }
        self.evict_conn(&peer, &c);
        Ok(())
    }
    async fn handle_stream(
        &self,
        c: &Connection,
        peer: &str,
        lan: bool,
        tx: &mut iroh::endpoint::SendStream,
        rx: &mut iroh::endpoint::RecvStream,
    ) -> Result<()> {
        let req: Request = timeout(Duration::from_secs(10), read(rx)).await??;
        if self.lock().trusted(&self.id(), peer) {
            self.cache_conn(peer, c);
        }
        let reply = match req {
            Request::Clipboard { .. }
            | Request::ClipboardOffer { .. }
            | Request::ClipboardFetch { .. }
            | Request::ClipboardPull { .. }
                if self.options.disable_clipboard =>
            {
                Reply::DENIED
            }
            Request::Join { nonce, member } => {
                let r = self
                    .accept_join(peer, c, member, &nonce, lan)
                    .await
                    .unwrap_or(Reply::DENIED);
                if self.lock().trusted(&self.id(), peer) {
                    self.cache_conn(peer, c);
                }
                r
            }
            Request::Sync { group } => {
                let trusted = self.lock().trusted(&self.id(), peer);
                if !trusted {
                    Reply::DENIED
                } else {
                    if let Some(g) = group {
                        self.apply_group(g)?
                    }
                    let mut s = self.lock();
                    if !s.trusted(&self.id(), peer) {
                        Reply::DENIED
                    } else {
                        s.online(peer);
                        if s.disk.center.is_some() || s.guests.contains_key(peer) {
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
                if self.lock().trusted(&self.id(), peer) {
                    self.lock().online(peer);
                    self.receive_clipboard(peer, item, rx)
                        .await
                        .unwrap_or(Reply::DENIED)
                } else {
                    Reply::DENIED
                }
            }
            Request::ClipboardOffer { item } => {
                if self.lock().trusted(&self.id(), peer) {
                    self.lock().online(peer);
                    self.receive_clipboard_offer(peer, item)
                        .unwrap_or(Reply::DENIED)
                } else {
                    Reply::DENIED
                }
            }
            Request::ClipboardFetch { id } => {
                if self.lock().trusted(&self.id(), peer) {
                    self.lock().online(peer);
                    let _ = self.serve_clipboard_fetch(peer, &id, tx).await;
                    return Ok(());
                } else {
                    Reply::DENIED
                }
            }
            Request::ClipboardPull {
                since,
                known_hashes,
            } => {
                let authorized = {
                    let s = self.lock();
                    s.trusted(&self.id(), peer) && !s.guests.contains_key(peer)
                };
                if authorized {
                    self.lock().online(peer);
                    let _ = self
                        .serve_clipboard_pull(peer, since, &known_hashes, tx)
                        .await;
                    return Ok(());
                } else {
                    Reply::DENIED
                }
            }
            Request::Offer {
                file,
                progress,
                preferred_name,
                listing,
            } => {
                if self.lock().trusted(&self.id(), peer) {
                    self.lock().online(peer);
                    let _transfer_link = self.track_connection(peer, c);
                    let file = file.incoming(preferred_name);
                    match self.receive(peer, &file, progress, listing, tx, rx).await {
                        Ok(Reply::Denied { reason }) => {
                            if !matches!(self.options.acceptance, crate::Acceptance::Stored) {
                                self.record_refusal(peer, &file, reason);
                            }
                            Reply::Denied { reason }
                        }
                        Ok(r) => r,
                        Err(e) if e.to_string() == "cancelled" => {
                            return Ok(());
                        }
                        Err(_) => Reply::DENIED,
                    }
                } else {
                    Reply::DENIED
                }
            }
        };
        write(tx, &reply).await?;
        tx.finish()?;
        let _ = timeout(Duration::from_secs(8), tx.stopped()).await;
        Ok(())
    }
}
