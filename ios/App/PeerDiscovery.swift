import Foundation

/// Browse only the declared peer service in the foreground. The Rust engine
/// verifies the rotating tag against the current roster before probing a hint.
@MainActor
final class PeerDiscovery: NSObject, NetServiceBrowserDelegate, NetServiceDelegate {
    private static let type = "_ruxhop-peer._udp."
    private let client: DeviceClient
    private var current: PeerService?
    private var publisher: NetService?
    private var browser: NetServiceBrowser?
    private var resolving: [String: NetService] = [:]
    private var nextBrowse: TimeInterval = 0

    init(client: DeviceClient) {
        self.client = client
    }

    func update(_ peer: PeerService?) {
        guard let peer else {
            if current != nil { stop() }
            return
        }
        if current != peer {
            stop()
            current = peer
        }
        let now = ProcessInfo.processInfo.systemUptime
        guard now >= nextBrowse else { return }
        nextBrowse = now + 35
        if publisher == nil {
            let service = NetService(domain: "local.", type: Self.type, name: peer.tag, port: peer.port)
            service.delegate = self
            service.setTXTRecord(NetService.data(fromTXTRecord: ["v": Data("1".utf8)]))
            publisher = service
            service.publish()
        }
        // Re-resolve before the native engine's local address hints expire.
        stopBrowsing()
        let search = NetServiceBrowser()
        browser = search
        search.delegate = self
        search.searchForServices(ofType: Self.type, inDomain: "local.")
    }

    func stop() {
        stopBrowsing()
        publisher?.delegate = nil
        publisher?.stop()
        publisher = nil
        current = nil
        nextBrowse = 0
    }

    private func stopBrowsing() {
        browser?.delegate = nil
        browser?.stop()
        browser = nil
        for service in resolving.values {
            service.delegate = nil
            service.stop()
        }
        resolving.removeAll()
    }

    func netServiceBrowser(_ browser: NetServiceBrowser, didFind service: NetService, moreComing: Bool) {
        guard browser === self.browser, let peer = current, service.name != peer.tag,
              service.name.utf8.count == 32, service.name.allSatisfy({ $0.isHexDigit }),
              resolving[service.name] == nil, resolving.count < 64 else { return }
        resolving[service.name] = service
        service.delegate = self
        service.resolve(withTimeout: 3)
    }

    func netServiceDidResolveAddress(_ sender: NetService) {
        guard resolving[sender.name] === sender else { return }
        let hints = sender.ruxhopIPv4Hints
        finish(sender)
        if !hints.isEmpty { client.observePeer(tag: sender.name, hints: hints) }
    }

    private func finish(_ service: NetService) {
        guard resolving[service.name] === service else { return }
        resolving[service.name] = nil
        service.delegate = nil
        service.stop()
    }

    func netService(_ sender: NetService, didNotResolve errorDict: [String: NSNumber]) {
        finish(sender)
    }

    func netService(_ sender: NetService, didNotPublish errorDict: [String: NSNumber]) {
        guard publisher === sender else { return }
        publisher = nil
        nextBrowse = ProcessInfo.processInfo.systemUptime + 5
    }

    func netServiceBrowser(_ browser: NetServiceBrowser, didNotSearch errorDict: [String: NSNumber]) {
        guard browser === self.browser else { return }
        stopBrowsing()
        nextBrowse = ProcessInfo.processInfo.systemUptime + 5
    }
}
