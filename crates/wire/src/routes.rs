//! Per-QUIC-connection diagnostics. Only the selected path carries application
//! traffic. A standby relay can remain open throughout a direct transfer.
use iroh::{
    RelayUrl, TransportAddr,
    endpoint::{Connection, LocalTransportAddr, PathEvent, PathStats},
};
use serde::Serialize;
use std::{
    net::IpAddr,
    ops::Deref,
    sync::{Arc, Mutex},
};

type Classify = fn(IpAddr, Option<IpAddr>) -> &'static str;

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Traffic {
    direct_tx: u64,
    direct_rx: u64,
    relay_tx: u64,
    relay_rx: u64,
}
impl Traffic {
    fn add(&mut self, addr: &TransportAddr, stats: &PathStats) {
        let (tx, rx) = match addr {
            TransportAddr::Ip(_) => (&mut self.direct_tx, &mut self.direct_rx),
            TransportAddr::Relay(_) => (&mut self.relay_tx, &mut self.relay_rx),
            _ => return,
        };
        *tx += stats.udp_tx.bytes;
        *rx += stats.udp_rx.bytes;
    }
}

#[derive(Clone, Serialize)]
struct Change {
    at: u64,
    label: &'static str,
}

#[derive(Default)]
struct Log {
    closed: Traffic,
    changes: Vec<Change>,
    partial: bool,
    relayed: bool,
    switched: bool,
    traversal: bool,
}
impl Log {
    fn select(&mut self, label: &'static str, now: u64) {
        if self.changes.last().is_some_and(|v| v.label == label) {
            return;
        }
        if matches!(label, "relay" | "publicRelay" | "privateRelay") {
            self.relayed = true
        }
        if self.relayed && matches!(label, "direct" | "lan" | "virtualDirect") {
            self.switched = true
        }
        if self.changes.len() >= 12 {
            self.changes.remove(0);
        }
        self.changes.push(Change { at: now, label });
    }
}

#[derive(Clone)]
pub struct Observer {
    log: Arc<Mutex<Log>>,
    relay: Option<RelayUrl>,
    classify: Classify,
    clock: fn() -> u64,
}
impl Observer {
    fn label(&self, addr: &TransportAddr, local: &LocalTransportAddr) -> &'static str {
        match addr {
            TransportAddr::Relay(url) if Some(url) == self.relay.as_ref() => "privateRelay",
            TransportAddr::Relay(url)
                if url
                    .host_str()
                    .is_some_and(|h| h.trim_end_matches('.').ends_with(".relay.n0.iroh.link")) =>
            {
                "publicRelay"
            }
            TransportAddr::Relay(_) => "relay",
            TransportAddr::Ip(a) => (self.classify)(
                a.ip().to_canonical(),
                match local {
                    LocalTransportAddr::Ip(Some(ip)) => Some(ip.to_canonical()),
                    _ => None,
                },
            ),
            _ => "detecting",
        }
    }
    pub fn event(&self, event: PathEvent) {
        let mut log = self.log.lock().unwrap_or_else(|e| e.into_inner());
        match event {
            PathEvent::Selected {
                remote_addr,
                local_addr,
                ..
            } => log.select(self.label(&remote_addr, &local_addr), (self.clock)()),
            PathEvent::Closed {
                remote_addr,
                last_stats,
                ..
            } => {
                log.closed.add(&remote_addr, &last_stats);
                log.traversal |= last_stats.frame_tx.reach_out + last_stats.frame_rx.reach_out > 0;
            }
            PathEvent::Lagged { .. } => log.partial = true,
            _ => (),
        }
    }
}

pub struct Tracked {
    pub connection: Connection,
    observer: Observer,
}
impl Deref for Tracked {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        &self.connection
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub route: Option<&'static str>,
    pub label: &'static str,
    pub rtt_ms: Option<u64>,
    pub loss: Option<f64>,
    pub relay: Option<String>,
    #[serde(flatten)]
    traffic: Traffic,
    changes: Vec<Change>,
    partial: bool,
    switched: bool,
    traversal: bool,
}

impl Tracked {
    pub fn new(
        connection: &Connection,
        relay: Option<RelayUrl>,
        classify: Classify,
        clock: fn() -> u64,
    ) -> (Self, Observer) {
        let observer = Observer {
            log: Default::default(),
            relay,
            classify,
            clock,
        };
        let this = Self {
            connection: connection.clone(),
            observer: observer.clone(),
        };
        if let Some(p) = connection.paths().iter().find(|p| p.is_selected()) {
            let label = observer.label(p.remote_addr(), p.local_addr());
            observer
                .log
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .select(label, clock());
        }
        (this, observer)
    }
    pub fn snapshot(&self) -> Snapshot {
        let obs = &self.observer;
        let mut log = obs.log.lock().unwrap_or_else(|e| e.into_inner());
        let mut traffic = log.closed;
        let mut label = "detecting";
        let (mut route, mut rtt_ms, mut loss, mut relay) = (None, None, None, None);
        for path in self.paths().iter() {
            let stats = path.stats();
            traffic.add(path.remote_addr(), &stats);
            log.traversal |= stats.frame_tx.reach_out + stats.frame_rx.reach_out > 0;
            if !path.is_selected() {
                continue;
            }
            label = obs.label(path.remote_addr(), path.local_addr());
            route = match path.remote_addr() {
                TransportAddr::Relay(url) => {
                    relay = Some(url.to_string());
                    Some("relay")
                }
                TransportAddr::Ip(_) => Some(if label == "lan" { "lan" } else { "direct" }),
                _ => None,
            };
            if !stats.rtt.is_zero() {
                rtt_ms = Some(stats.rtt.as_millis().max(1) as u64);
            }
            if stats.sent_packets > 0 {
                loss = Some(100.0 * stats.lost_packets as f64 / stats.sent_packets as f64);
            }
        }
        if log.partial && route.is_some() {
            log.select(label, (obs.clock)());
        }
        Snapshot {
            route,
            label,
            rtt_ms,
            loss,
            relay,
            traffic,
            changes: log.changes.clone(),
            partial: log.partial,
            switched: log.switched,
            traversal: log.traversal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relay_to_direct_is_not_on_its_own_proof_of_nat_traversal() {
        let mut log = Log::default();
        log.select("privateRelay", 1);
        log.select("privateRelay", 2);
        log.select("direct", 3);
        assert_eq!(log.changes.len(), 2);
        assert!(log.switched && !log.traversal);
        for i in 0..40 {
            log.select(if i % 2 == 0 { "relay" } else { "lan" }, i + 4);
        }
        assert_eq!(log.changes.len(), 12);
    }
}
