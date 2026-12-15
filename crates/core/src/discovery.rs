use super::*;
use ruxhop_wire::{Ticket, local};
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
        ensure!(
            code.len() == 6 && code.bytes().all(|c| c.is_ascii_digit()),
            "invite"
        );

        let hints = self.hints.lock().map_err(|_| anyhow::anyhow!("offline"))?;
        let (id, (addr, _)) = hints
            .iter()
            .find(|(k, (_, t))| k.starts_with(&format!("{code}:")) && now().saturating_sub(*t) < 12)
            .context("offline")?;
        Ok(Ticket {
            owner: id[7..].to_owned(),
            nonce: code.into(),
            hints: vec![*addr],
        })
    }
    fn beacon(&self) -> Option<String> {
        let s = self.lock();
        if let Some(inv) = &s.invite
            && inv.until > now()
        {
            // The locator is public. The TLS channel comparison, never this number, authenticates a LAN join.
            Some(format!(
                "{BEACON} {} {} {}",
                self.port(),
                self.id(),
                inv.locator
            ))
        } else if s.authorized() && s.members().count() > 1 && s.member(&self.id()).is_some() {
            Some(format!(
                "{BEACON} {} {}",
                self.port(),
                mark(&self.id(), now() / 300)
            ))
        } else {
            None
        }
    }
    fn observe(&self, buf: &[u8], src: SocketAddr) -> Option<()> {
        let mut fields = std::str::from_utf8(buf).ok()?.split_ascii_whitespace();
        if fields.next()? != BEACON {
            return None;
        }
        let a = SocketAddr::new(src.ip(), fields.next()?.parse().ok()?);
        if !local(&a) {
            return None;
        }
        let tag = fields.next()?;
        let key = if let Some(code) = fields.next() {
            if tag == self.id() || code.len() != 6 || !code.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let id = tag.parse::<iroh::EndpointId>().ok()?;
            format!("{code}:{id}")
        } else {
            let s = self.lock();
            let slot = now() / 300;
            let m = s.members().find(|m| {
                m.id != self.id()
                    && (slot.saturating_sub(1)..=slot + 1).any(|t| mark(&m.id, t) == tag)
            })?;
            m.id.clone()
        };
        let mut hints = self.hints.lock().ok()?;
        hints.retain(|_, (_, t)| now().saturating_sub(*t) < 60);
        if hints.len() < 128 {
            let prev = hints.insert(key.clone(), (a, now()));
            if key.len() == 64 && prev.map(|v| v.0) != Some(a) {
                self.wake.notify_one()
            }
        }
        Some(())
    }
    pub(crate) fn discovery(self: &Arc<Self>) {
        if cfg!(any(test, target_os = "ios")) {
            return;
        }
        for port in PORTS {
            self.listen_on(port);
        }
    }
    fn listen_on(self: &Arc<Self>, port: u16) {
        let Ok((sock, senders)) = listener(port) else {
            return;
        };
        let app = self.clone();
        tokio::spawn(async move {
            let mut clock = interval(Duration::from_secs(3));
            let mut buf = [0u8; 200];
            loop {
                tokio::select! {
                    _=app.closed()=>break,
                    _=clock.tick()=>{
                        if let Some(message)=app.beacon(){
                            for tx in &senders{let _=tx.send_to(message.as_bytes(),(MULTICAST,port)).await;}
                        }
                    }
                    result=sock.recv_from(&mut buf)=>{
                        let Ok((len,src))=result else{break};
                        app.observe(&buf[..len],src);
                    }
                }
            }
        });
    }
}
