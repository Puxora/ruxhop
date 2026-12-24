import Foundation
import Darwin

struct LocalConnectionPeer {
    let id: String
    let hints: [String]
}

@MainActor
final class LocalConnectionDiscovery: NSObject, NetServiceBrowserDelegate, NetServiceDelegate {
    private static let type = "_ruxhop-join._udp."
    private var published: NetService?
    private var publishedCode: String?
    private var browser: NetServiceBrowser?
    private var services: [NetService] = []
    private var expectedCode: String?
    private var continuation: CheckedContinuation<LocalConnectionPeer?, Never>?
    private var deadline: Task<Void, Never>?

    func publish(_ invite: Invite?, id: String) {
        let valid = invite.flatMap { value -> Invite? in
            guard value.guest != true, let code = value.code, code.count == 9,
                  let until = value.until, until > UInt64(Date().timeIntervalSince1970),
                  let port = value.port, port > 0, port <= 65535 else { return nil }
            return value
        }
        guard publishedCode != valid?.code else { return }
        published?.stop()
        published = nil
        publishedCode = nil
        guard let code = valid?.code, let port = valid?.port else { return }
        let service = NetService(domain: "local.", type: Self.type, name: "\(code)-\(id.prefix(12))", port: Int32(port))
        service.setTXTRecord(NetService.data(fromTXTRecord: ["id": Data(id.utf8), "code": Data(code.utf8)]))
        service.publish()
        published = service
        publishedCode = code
    }

    func find(_ code: String) async -> LocalConnectionPeer? {
        finish(nil)
        return await withCheckedContinuation { continuation in
            self.continuation = continuation
            expectedCode = code
            let browser = NetServiceBrowser()
            self.browser = browser
            browser.delegate = self
            browser.searchForServices(ofType: Self.type, inDomain: "local.")
            deadline = Task { [weak self] in
                try? await Task.sleep(nanoseconds: 1_800_000_000)
                if !Task.isCancelled { self?.finish(nil) }
            }
        }
    }

    func netServiceBrowser(_ browser: NetServiceBrowser, didFind service: NetService, moreComing: Bool) {
        guard browser === self.browser, let code = expectedCode,
              service.name.hasPrefix("\(code)-"), services.count < 8 else { return }
        services.append(service)
        service.delegate = self
        service.resolve(withTimeout: 1.5)
    }

    func netServiceDidResolveAddress(_ sender: NetService) {
        guard services.contains(where: { $0 === sender }),
              let code = expectedCode, let data = sender.txtRecordData() else { return }
        let record = NetService.dictionary(fromTXTRecord: data)
        guard let rawCode = record["code"], String(data: rawCode, encoding: .utf8) == code,
              let rawId = record["id"], let id = String(data: rawId, encoding: .utf8),
              id.count == 64, sender.port > 0, sender.port <= 65535 else { return }
        let hints = sender.ruxhopIPv4Hints
        if !hints.isEmpty { finish(LocalConnectionPeer(id: id, hints: hints)) }
    }

    private func finish(_ result: LocalConnectionPeer?) {
        deadline?.cancel()
        deadline = nil
        browser?.stop()
        browser = nil
        for service in services { service.stop() }
        services.removeAll()
        expectedCode = nil
        let callback = continuation
        continuation = nil
        callback?.resume(returning: result)
    }
}

extension NetService {
    var ruxhopIPv4Hints: [String] {
        guard (1024...65535).contains(port) else { return [] }
        return (addresses ?? []).compactMap { address -> String? in
            address.withUnsafeBytes { bytes in
                guard bytes.count >= MemoryLayout<sockaddr_in>.size,
                      let socket = bytes.bindMemory(to: sockaddr.self).baseAddress,
                      socket.pointee.sa_family == sa_family_t(AF_INET) else { return nil }
                var host = [CChar](repeating: 0, count: Int(NI_MAXHOST))
                guard getnameinfo(socket, socklen_t(bytes.count), &host, socklen_t(host.count), nil, 0, NI_NUMERICHOST) == 0
                else { return nil }
                return "\(String(cString: host)):\(self.port)"
            }
        }
    }
}
