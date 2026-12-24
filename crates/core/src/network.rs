use super::*;
use futures_util::future::{BoxFuture, select_ok};
use iroh::endpoint::Connection;
use ruxhop_wire::{Reply, Request, read, write};
use std::time::Instant;
use tokio::time::{Duration, sleep, timeout};

const WARM_SYNC_GRACE: Duration = Duration::from_millis(450);
const SYNC_REQUEST_TIMEOUT: Duration = Duration::from_secs(8);

async fn request_sync(conn: &Connection) -> Result<Reply> {
    timeout(SYNC_REQUEST_TIMEOUT, async {
        let (mut tx, mut rx) = conn.open_bi().await?;
        write(&mut tx, &Request::Sync { group: None }).await?;
        tx.finish()?;
        read(&mut rx).await
    })
    .await
    .context("offline")?
}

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
            let mut burst = Instant::now();
            let mut retry_only = false;
            loop {
                let probe = Instant::now();
                let peers = {
                    let mut s = this.lock();
                    let peers: Vec<_> = s
                        .members()
                        .filter(|m| s.trusted(&this.id(), &m.id) && !s.probing.contains_key(&m.id))
                        .filter(|m| !retry_only || !s.active.contains_key(&m.id))
                        .cloned()
                        .collect();
                    peers
                        .into_iter()
                        .map(|peer| {
                            let (cancel, cancelled) = tokio::sync::oneshot::channel();
                            s.probing.insert(peer.id.clone(), (probe, cancel));
                            (peer, cancelled)
                        })
                        .collect::<Vec<_>>()
                };
                for (peer, cancelled) in peers {
                    let app = this.clone();
                    tokio::spawn(async move {
                        let completed = tokio::select! {
                            _ = cancelled => return,
                            _ = app.closed() => return,
                            result = app.sync(&peer, probe) => result.is_ok()
                        };
                        let mut s = app.lock();
                        if s.probing.get(&peer.id).map(|p| p.0) == Some(probe) {
                            s.probing.remove(&peer.id);
                            if !completed && app.warm_conn(&peer.id).is_none() {
                                s.active.remove(&peer.id);
                            }
                        }
                    });
                }
                let fast = burst.elapsed() < Duration::from_secs(4) && this.pending_presence();
                let delay = if fast {
                    Duration::from_millis(850)
                } else {
                    Duration::from_secs(12)
                };
                retry_only = tokio::select! {
                    _=this.closed()=>break,
                    _=this.wake.notified()=>{burst=Instant::now();false},
                    _=sleep(delay)=>fast
                };
            }
        });
        self.discovery();
        #[cfg(not(any(test, target_os = "ios")))]
        {
            self.advertise_connection();
            self.discover_peers();
        }
    }
    fn pending_presence(&self) -> bool {
        let s = self.lock();
        s.disk.center.as_ref().is_some_and(|c| {
            c.valid()
                && c.members.iter().any(|e| {
                    e.device.id != self.id()
                        && e.recently_seen_at(now())
                        && !s.active.contains_key(&e.device.id)
                })
        })
    }

    pub(crate) fn refresh_routes(&self) {
        // Dropping a probe sender cancels only the old attempt, never a live transfer.
        self.lock().probing.clear();
        self.wake.notify_one();
    }

    pub(crate) fn refresh_presence(&self) {
        self.directory_wake.notify_one();
        self.wake.notify_one();
    }

    pub(crate) fn resume(&self) {
        let origin = self
            .lock()
            .disk
            .center
            .as_ref()
            .map(|center| center.url.clone());
        if let Some(origin) = origin {
            self.http.reset_network(&origin);
            self.heartbeat_cancel
                .send_modify(|epoch| *epoch = epoch.wrapping_add(1));
        }
        self.rediscover.send_modify(|n| *n = n.wrapping_add(1));
        self.directory_wake.notify_one();
        self.refresh_routes();
        let ep = self.ep();
        tokio::spawn(async move { ep.network_change().await });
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
    fn check_probe(&self, peer: &str, probe: Instant) -> Result<()> {
        let s = self.lock();
        ensure!(
            s.trusted(&self.id(), peer) && s.probing.get(peer).map(|p| p.0) == Some(probe),
            "unknown"
        );
        Ok(())
    }

    async fn sync_fresh(self: &Arc<Self>, m: &Member, probe: Instant) -> Result<Reply> {
        self.check_probe(&m.id, probe)?;
        let conn = self.connect(&m.id, &m.hints).await?;
        self.check_probe(&m.id, probe)?;
        let reply = request_sync(&conn).await?;
        if matches!(&reply, Reply::Group { .. } | Reply::Pong) {
            self.check_probe(&m.id, probe)?;
            self.attach_outbound(&m.id, &conn);
        }
        Ok(reply)
    }

    async fn sync(self: &Arc<Self>, m: &Member, probe: Instant) -> Result<()> {
        self.check_probe(&m.id, probe)?;
        let reply = if let Some(conn) = self.warm_conn(&m.id) {
            let warm = request_sync(&conn);
            tokio::pin!(warm);
            match timeout(WARM_SYNC_GRACE, &mut warm).await {
                Ok(Ok(reply)) => reply,
                Ok(Err(_)) => self.sync_fresh(m, probe).await?,
                Err(_) => {
                    // Keep a slow cached path eligible while testing a fresh connection.
                    let attempts: [BoxFuture<'_, Result<Reply>>; 2] =
                        [Box::pin(warm), Box::pin(self.sync_fresh(m, probe))];
                    select_ok(attempts).await?.0
                }
            }
        } else {
            self.sync_fresh(m, probe).await?
        };
        match reply {
            Reply::Group { .. } | Reply::Pong => {
                let mut s = self.lock();
                if s.trusted(&self.id(), &m.id) && s.probing.get(&m.id).map(|p| p.0) == Some(probe)
                {
                    s.online(&m.id);
                }
            }
            Reply::Denied { .. } => {
                // In peer-to-peer local mode, a denial from an authenticated peer
                // removes only that peer while keeping all other local pairings intact.
                let current = self.lock().probing.get(&m.id).map(|p| p.0) == Some(probe);
                if current {
                    let _ = self.remove_local_peer(&m.id);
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
            Request::Sync { .. } => {
                self.refresh_directory_for_peer(peer).await;
                let mut s = self.lock();
                if !s.trusted(&self.id(), peer) {
                    Reply::DENIED
                } else {
                    self.cache_conn(peer, c);
                    s.online(peer);
                    Reply::Pong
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
                ..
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
