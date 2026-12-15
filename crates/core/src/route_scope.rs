//! Display only. Never use adapter heuristics to authorize pairing or LAN-only mode.
use if_addrs::{IfAddr, Interface};
use std::{
    net::IpAddr,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

fn virtual_adapter(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [
        "tailscale",
        "zerotier",
        "wireguard",
        "vpn",
        "virtualbox",
        "vmware",
        "vethernet",
        "hyper-v",
        "utun",
        "wintun",
        "hamachi",
        "docker",
        "veth",
        "tunnel",
        "netbird",
    ]
    .iter()
    .any(|s| name.contains(s))
        || ["tun", "tap", "wg"].iter().any(|p| name.starts_with(p))
}
fn same_network(peer: IpAddr, addr: &IfAddr) -> bool {
    match (peer, addr) {
        (IpAddr::V4(p), IfAddr::V4(a)) => a.prefixlen > 0 && (p & a.netmask) == (a.ip & a.netmask),
        (IpAddr::V6(p), IfAddr::V6(a)) => a.prefixlen > 0 && (p & a.netmask) == (a.ip & a.netmask),
        _ => false,
    }
}
pub fn classify(peer: IpAddr, source: Option<IpAddr>) -> &'static str {
    if peer.is_loopback() {
        return "lan";
    }
    type Interfaces = Option<(Instant, Vec<Interface>)>;
    static NETWORKS: OnceLock<Mutex<Interfaces>> = OnceLock::new();
    let mut cache = NETWORKS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    if cache
        .as_ref()
        .is_none_or(|(t, _)| t.elapsed() >= Duration::from_secs(8))
    {
        *cache = Some((Instant::now(), if_addrs::get_if_addrs().unwrap_or_default()));
    }
    let Some((_, nics)) = cache.as_ref() else {
        return "direct";
    };
    // Two local endpoints can switch to different physical or VPN addresses
    // on this host. Such packets stay local even if the source NIC differs.
    if nics.iter().any(|nic| nic.ip().to_canonical() == peer) {
        return "lan";
    }
    let source = source.filter(|s| !s.is_unspecified());
    for nic in nics {
        if let Some(src) = source
            && nic.ip().to_canonical() != src
        {
            continue;
        }
        let subnet = same_network(peer, &nic.addr);
        if virtual_adapter(&nic.name) && (source.is_some() || subnet) {
            return "virtualDirect";
        }
        if subnet {
            return "lan";
        }
    }
    // Public, private and CGNAT addresses can all be routed between networks.
    // Without on-link evidence the only known fact is direct IP transport.
    "direct"
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_machine_stays_local_across_interfaces() {
        let nics = if_addrs::get_if_addrs().unwrap();
        for local in &nics {
            for peer in &nics {
                assert_eq!(
                    classify(peer.ip().to_canonical(), Some(local.ip().to_canonical())),
                    "lan"
                );
            }
        }
    }
    #[test]
    fn scope_requires_evidence() {
        let addr = IfAddr::V4(if_addrs::Ifv4Addr {
            ip: "192.168.8.1".parse().unwrap(),
            netmask: "255.255.255.0".parse().unwrap(),
            prefixlen: 24,
            broadcast: None,
        });
        assert!(same_network("192.168.8.3".parse().unwrap(), &addr));
        assert!(!same_network("192.168.9.3".parse().unwrap(), &addr));
        assert!(virtual_adapter("Tailscale Tunnel"));
        assert!(virtual_adapter("utun1"));
        assert!(!virtual_adapter("en0"));
        assert_eq!(classify("127.0.0.1".parse().unwrap(), None), "lan");
    }
}
