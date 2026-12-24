use super::*;
use ruxhop_wire::{Ticket, connection_code, local};
use sha2::{Digest, Sha256};
use socket2::{Domain, Protocol, Socket, Type};
use std::net::{Ipv4Addr, SocketAddrV4};
use tokio::{
    net::UdpSocket,
    time::{Duration, interval},
};

const BEACON: &str = "ruxhop/1";
const MULTICAST: Ipv4Addr = Ipv4Addr::new(239, 255, 74, 83);
// Windows may reserve the legacy discovery port in its dynamic range.
const PORTS: [u16; 2] = [31491, 49193];
fn mark(id: &str, t: u64) -> String {
    hex::encode(&Sha256::digest(format!("ruxhop/discovery/1/{id}/{t}").as_bytes())[..16])
}
fn listener(port: u16) -> Result<(UdpSocket, Vec<UdpSocket>)> {
    let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    sock.set_reuse_address(true)?;
    sock.set_nonblocking(true)?;
    sock.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port).into())?;
    let mut senders = Vec::new();
    for iface in if_addrs::get_if_addrs()? {
        let std::net::IpAddr::V4(ip) = iface.ip() else {
            continue;
        };
        if !(ip.is_private() || ip.is_link_local()) {
            continue;
        }
        if sock.join_multicast_v4(&MULTICAST, &ip).is_err() {
            continue;
        }
        let sender = || -> Result<UdpSocket> {
            let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
            socket.set_nonblocking(true)?;
            socket.bind(&SocketAddrV4::new(ip, 0).into())?;
            socket.set_multicast_if_v4(&ip)?;
            socket.set_multicast_loop_v4(true)?;
            socket.set_multicast_ttl_v4(1)?;
            Ok(UdpSocket::from_std(socket.into())?)
        };
        if let Ok(tx) = sender() {
            senders.push(tx)
        }
    }
    ensure!(!senders.is_empty(), "offline");
    Ok((UdpSocket::from_std(sock.into())?, senders))
}
impl Engine {
    pub(crate) fn local_hints(&self) -> Vec<SocketAddr> {
        if_addrs::get_if_addrs()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|a| match a.ip() {
                std::net::IpAddr::V4(ip) if ip.is_private() => {
                    Some(SocketAddr::from((ip, self.port())))
                }
                _ => None,
            })
            .filter(local)
            .take(8)
            .collect()
    }
    pub(crate) fn hint(&self, id: &str) -> Option<SocketAddr> {
        self.hints
            .lock()
            .ok()?
            .get(id)
            .filter(|(_, t)| now().saturating_sub(*t) < 55)
            .map(|(a, _)| *a)
    }
    pub(crate) fn by_code(&self, code: &str) -> Result<Ticket> {
        let code = connection_code(code).context("invite")?;
        let prefix = format!("{code}:");

        let hints = self.hints.lock().map_err(|_| anyhow::anyhow!("offline"))?;
        let (id, (addr, _)) = hints
            .iter()
            .find(|(k, (_, t))| k.starts_with(&prefix) && now().saturating_sub(*t) < 12)
            .context("offline")?;
        Ok(Ticket {
            owner: id[prefix.len()..].to_owned(),
            nonce: code,
            hints: vec![*addr],
        })
    }
    fn beacon(&self, invite: bool) -> Option<String> {
        let s = self.lock();
        if invite
            && let Some(inv) = &s.invite
            && !inv.guest_only
            && inv.until > now()
        {
            // The locator is public. The TLS channel comparison, never this number, authenticates a LAN join.
            Some(format!(
                "{BEACON} {} {} {}",
                self.port(),
                self.id(),
                inv.locator
            ))
        } else if !invite {
            self.peer_service(&s)
                .map(|(tag, port)| format!("{BEACON} {port} {tag}"))
        } else {
            None
        }
    }

    // DNS-SD uses the same rotating pseudonym as the UDP beacon. Never publish
    // a roster, a user-facing name, a connection code or a permanent device ID.
    pub(crate) fn peer_service(&self, s: &State) -> Option<(String, u16)> {
        let me = self.id();
        (s.authorized()
            && s.member(&me).is_some()
            && s.members().any(|m| m.id != me && m.kind != "web"))
        .then(|| (mark(&me, now() / 300), self.port()))
    }

    fn known_peer(&self, tag: &str) -> Option<String> {
        if tag.len() != 32 || !tag.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let s = self.lock();
        let me = self.id();
        if !s.authorized() || s.member(&me).is_none() {
            return None;
        }
        let slot = now() / 300;
        s.members()
            .find(|m| {
                m.id != me
                    && m.kind != "web"
                    && (slot.saturating_sub(1)..=slot + 1)
                        .any(|t| mark(&m.id, t).eq_ignore_ascii_case(tag))
            })
            .map(|m| m.id.clone())
    }

    // A candidate can only wake a probe. The authenticated Sync exchange
    // alone confirms that the expected device is reachable at this address.
    pub(crate) fn observe_peer(&self, tag: &str, addresses: impl IntoIterator<Item = SocketAddr>) {
        let Some(id) = self.known_peer(tag) else {
            return;
        };
        let address = addresses
            .into_iter()
            .take(16)
            .filter(local)
            .min_by_key(|a| (crate::route_scope::classify(a.ip(), None) != "lan", *a));
        if let Some(addr) = address {
            self.remember_hint(id, addr);
        }
    }
    fn observe(&self, buf: &[u8], src: SocketAddr) -> Option<bool> {
        let mut fields = std::str::from_utf8(buf).ok()?.split_ascii_whitespace();
        if fields.next()? != BEACON {
            return None;
        }
        let a = SocketAddr::new(src.ip(), fields.next()?.parse().ok()?);
        if !local(&a) {
            return None;
        }
        let tag = fields.next()?;
        let next = fields.next();
        let request = next == Some("?");
        let key = if let Some(code) = next.filter(|_| !request) {
            if tag == self.id() || connection_code(code).as_deref() != Some(code) {
                return None;
            }
            let id = tag.parse::<iroh::EndpointId>().ok()?;
            format!("{code}:{id}")
        } else {
            self.known_peer(tag)?
        };
        self.remember_hint(key, a);
        Some(request)
    }

    fn remember_hint(&self, key: String, a: SocketAddr) {
        let Ok(mut hints) = self.hints.lock() else {
            return;
        };
        hints.retain(|_, (_, t)| now().saturating_sub(*t) < 60);
        if hints.len() < 128 || hints.contains_key(&key) {
            let prev = hints.insert(key.clone(), (a, now()));
            if key.len() == 64 && prev.map(|v| v.0) != Some(a) {
                drop(hints);
                self.lock().probing.remove(&key);
                self.wake.notify_one();
            }
        }
    }
    pub(crate) fn discovery(self: &Arc<Self>) {
        if cfg!(any(test, target_os = "ios")) {
            return;
        }
        let app = self.clone();
        tokio::spawn(async move {
            let mut previous = app.local_hints();
            previous.sort_unstable();
            let mut tick = interval(Duration::from_secs(2));
            let mut last = std::time::Instant::now();
            loop {
                tokio::select! {
                    _=app.closed()=>break,
                    _=tick.tick()=>{}
                }
                let mut current = app.local_hints();
                current.sort_unstable();
                if previous != current || last.elapsed() > Duration::from_secs(5) {
                    previous = current;
                    if let Ok(mut hints) = app.hints.lock() {
                        hints.clear();
                    }
                    app.resume();
                }
                last = std::time::Instant::now();
            }
        });
        for port in PORTS {
            let engine = self.clone();
            tokio::spawn(async move {
                let mut changes = engine.rediscover.subscribe();
                loop {
                    changes.borrow_and_update();
                    tokio::select! {
                        _=engine.closed()=>break,
                        _=changes.changed()=>{},
                        _=engine.listen_on(port)=>tokio::time::sleep(Duration::from_millis(500)).await,
                    }
                }
            });
        }
    }

    async fn listen_on(&self, port: u16) {
        let Ok((sock, senders)) = listener(port) else {
            return;
        };
        let mut buf = [0u8; 200];
        let mut count = 0;
        let mut next = tokio::time::Instant::now();
        loop {
            tokio::select! {
                _=tokio::time::sleep_until(next)=>{
                    for message in [self.beacon(false), self.beacon(true)].into_iter().flatten() {
                        let request=if count<3 && message.split_ascii_whitespace().count()==3 {
                            Some(format!("{message} ?"))
                        } else {None};
                        for tx in &senders {
                            let _=tx.send_to(message.as_bytes(),(MULTICAST,port)).await;
                            if let Some(q)=&request {
                                let _=tx.send_to(q.as_bytes(),(MULTICAST,port)).await;
                            }
                        }
                    }
                    count=(count+1).min(4);
                    next=tokio::time::Instant::now()+if count<3 {Duration::from_millis(300)} else {Duration::from_secs(3)};
                }
                result=sock.recv_from(&mut buf)=>{
                    let Ok((len,src))=result else{break};
                    if self.observe(&buf[..len],src)==Some(true) && let Some(answer)=self.beacon(false) {
                        let _=sock.send_to(answer.as_bytes(),(src.ip(),port)).await;
                    }
                }
            }
        }
    }
}
