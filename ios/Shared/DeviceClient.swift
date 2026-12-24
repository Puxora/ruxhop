import Foundation
import Security
import UniformTypeIdentifiers

func t(_ key: String) -> String {
    NSLocalizedString(key, comment: "")
}

struct PoolState: Decodable {
    let community: Bool
    let region: String
    let source: String?
}

func resolveRouteLabelKey(_ raw: String, center: CenterState?) -> String {
    if raw == "privateRelay", let center, center.isOfficial {
        return center.pool?.source == "community" ? "communityRelayRoute" : "officialRelay"
    }
    return raw
}

struct CenterState: Decodable {
    let account, url: String
    let relay: String?
    let pool: PoolState?
    let providers: [String: Bool]?
    let identities: [String: String]?
    let blocked, disconnected: Bool
    let expires: UInt64

    var isOfficial: Bool {
        let normalized = url.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return normalized == "https://app.ruxhop.com" || normalized.hasPrefix("https://app.ruxhop.com/")
    }

    var displayHost: String {
        if isOfficial {
            return t("serviceOfficial")
        }
        if let comps = URLComponents(string: url), let host = comps.host {
            if let port = comps.port { return "\(host):\(port)" }
            return host
        }
        return url
    }

    var linkedProviders: [OAuthProvider] {
        OAuthProvider.allCases.filter { providers?[$0.rawValue] == true }
    }

    var displayAccount: String {
        for provider in OAuthProvider.allCases {
            if let handle = identities?[provider.rawValue]?.trimmingCharacters(in: .whitespacesAndNewlines),
               !handle.isEmpty {
                return handle
            }
        }
        if isGeneratedAccount, let provider = linkedProviders.first {
            return String(format: t("providerAccount"), t(provider.labelKey))
        }
        return account
    }

    private var isGeneratedAccount: Bool {
        guard account.hasPrefix("user-") else { return false }
        let suffix = account.dropFirst(5)
        return suffix.count == 20 && suffix.allSatisfy(\.isHexDigit)
    }
}

struct LinkInfo: Decodable {
    struct Change: Decodable {
        let label: String
        let at: UInt64
    }
    let label: String
    let rttMs: Int?
    let loss: Double?
    let relay: String?
    let directTx, directRx, relayTx, relayRx: Int64
    let changes: [Change]
    let partial, switched, traversal: Bool
}

struct Clip: Decodable, Identifiable {
    let id, peerName, kind: String
    let text: String?
    let hasImage: Bool
    let incoming: Bool?
    let size: Int64?
    let time: UInt64?
    let width: Int?
    let height: Int?

    var isIncoming: Bool { incoming ?? true }
}

struct Device: Decodable, Identifiable {
    let id, name, kind: String
    let route: String?
    let online: Bool
    let centerOnline: Bool?
    let link: LinkInfo?
    let auto: Bool
    let guest: Bool?
    let last: UInt64?

    var routeLabel: String {
        routeLabel(center: nil)
    }

    func routeLabel(center: CenterState?) -> String {
        if online, let route {
            return t(resolveRouteLabelKey(link?.label ?? route, center: center))
        }
        if centerOnline == true { return t("centerConnectionUnconfirmed") }
        return t(online ? "connectionUnconfirmed" : "offline")
    }

    var latencyMs: Int? {
        online ? link?.rttMs : nil
    }

    var connectionLabel: String {
        connectionLabel(center: nil)
    }

    func connectionLabel(center: CenterState?) -> String {
        guard online else { return t("offline") }
        let label = routeLabel(center: center)
        if let rtt = link?.rttMs { return String(format: t("latency"), label, rtt) }
        return label
    }

    var icon: String {
        switch kind {
        case "phone": return "iphone"
        case "web": return "globe"
        case "laptop": return "laptopcomputer"
        default: return "desktopcomputer"
        }
    }
}

struct Request: Decodable, Identifiable {
    let id, type, name: String
    let kind, code, file: String?
    let size: Int64?
}

struct Invite: Decodable, Identifiable {
    let ticket: String
    let code: String?
    let until: UInt64?
    let url: String?
    let port: Int?
    let guest: Bool?
    var id: String { ticket }

    var qrPayload: String {
        guard let url, let code,
              let data = try? JSONSerialization.data(withJSONObject: [url, code]) else { return ticket }
        return "ruxhop:connect:1:" + data.base64EncodedString()
    }

    init(ticket: String, code: String? = nil, until: UInt64? = nil) {
        self.ticket = ticket
        self.code = code
        self.until = until
        self.url = nil
        self.port = nil
        self.guest = nil
    }
}

struct Transfer: Decodable, Identifiable {
    let id, name, status: String
    let peer: String?
    let peerName: String?
    let size, done: Int64
    let prepared: Int64?
    var processed: Int64 { status == "hashing" ? prepared ?? 0 : done }
    let incoming: Bool
    let time: UInt64?
    let path: String?
}

struct PeerService: Decodable, Equatable {
    let tag: String
    let port: Int32
}

struct DeviceState: Decodable {
    let peerService: PeerService?
    let id, inbox: String
    let me, owner, joining, error: String?
    let revoked, internet: Bool
    let autoAll: Bool?
    let devices: [Device]
    let center: CenterState?
    let clipboard: [Clip]
    let clipboardSeq: UInt64?
    let requests: [Request]
    let invite: Invite?
    let jobs, recent: [Transfer]
}

struct ClientFailure: LocalizedError {
    let code: String
    init(_ code: String = "failed") { self.code = code }
    var errorDescription: String? {
        switch code {
        case "keyError", "notpaired", "denied", "expired", "senderror", "unsupported", "busy", "perm":
            return t(code)
        case "invite":
            return t("inviteError")
        case "address", "removed", "centerOffline", "credentials", "rate", "conflict", "clock",
             "centerTimeout", "registrationPending",
             "invalid", "nameError", "offline", "limit", "libraryDenied", "saveError", "missing":
            return t(code)
        case "centerConnect":
            return t("centerOffline")
        case "name":
            return t("nameError")
        default:
            return t("failed")
        }
    }
}

private enum SharedKeychain {
    static func query(_ account: String) throws -> [String: Any] {
        guard let group = Bundle.main.object(forInfoDictionaryKey: "RuxHopKeychain") as? String,
              !group.isEmpty else { throw ClientFailure("keyError") }
        return [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrAccount as String: account,
            kSecAttrService as String: "ruxhop.device.v1",
            kSecAttrAccessGroup as String: group
        ]
    }
    static func get(_ key: String) throws -> Data? {
        var attributes = try query(key)
        attributes[kSecReturnData as String] = true
        var item: CFTypeRef?
        let result = SecItemCopyMatching(attributes as CFDictionary, &item)
        if result == errSecItemNotFound { return nil }
        guard result == errSecSuccess, let data = item as? Data else { throw ClientFailure("keyError") }
        return data
    }
    static func put(_ key: String, _ bytes: Data) throws {
        var attributes = try query(key)
        let change: [String: Any] = [
            kSecValueData as String: bytes,
            kSecAttrAccessible as String: kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        ]
        var result = SecItemUpdate(attributes as CFDictionary, change as CFDictionary)
        if result == errSecItemNotFound {
            attributes.merge(change) { _, next in next }
            result = SecItemAdd(attributes as CFDictionary, nil)
        }
        guard result == errSecSuccess else { throw ClientFailure("keyError") }
    }
    static func identity(create: Bool) throws -> Data {
        if let data = try get("key") {
            guard data.count == 32 else { throw ClientFailure("keyError") }
            return data
        }
        guard create else { throw ClientFailure("notpaired") }
        var key = Data(count: 32)
        let status = key.withUnsafeMutableBytes { raw in
            SecRandomCopyBytes(kSecRandomDefault, 32, raw.baseAddress!)
        }
        guard status == errSecSuccess else { throw ClientFailure("keyError") }
        try put("key", key)
        return key
    }
}

/// Reader-writer bridge over the Rust C handle: concurrent FFI calls (so long-running `send`
/// never blocks `view` polling or `cancel`) with exclusive barriers on `open` and `close`.
final class DeviceClient: @unchecked Sendable {
    private let queue = DispatchQueue(label: "app.ruxhop.client", qos: .userInitiated, attributes: .concurrent)
    private let rosterLock = NSLock()
    private var handle: OpaquePointer?
    private var openFlag = false
    private var lastRoster: Data?
    private var isShare = false

    var isOpen: Bool {
        rosterLock.lock()
        defer { rosterLock.unlock() }
        return openFlag
    }

    private func setOpen(_ value: Bool) {
        rosterLock.lock()
        openFlag = value
        rosterLock.unlock()
    }

    func start(share: Bool, network: Bool? = nil) async throws -> DeviceState {
        try await withCheckedThrowingContinuation { continuation in
            queue.async(flags: .barrier) {
                do {
                    if self.handle != nil && network == nil {
                        let state = try self.callLocked("view", [:])
                        continuation.resume(returning: state)
                        return
                    }
                    self.closeLocked()
                    self.isShare = share
                    let files = FileManager.default
                    let dir = try files.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
                    let inbox = try files.url(for: .documentDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
                    let snapshot = try SharedKeychain.get("membership")
                    let saved = try snapshot.flatMap { try JSONSerialization.jsonObject(with: $0) as? [String: Any] }
                    let center = saved?["center"] as? [String: Any]
                    if share && center == nil && !(saved?["roster"] is [String: Any]) {
                        throw ClientFailure("notpaired")
                    }
                    let online = network ?? (saved?["internet"] as? Bool ?? false)
                    let extDir = dir.appendingPathComponent("Share", isDirectory: true)
                    var config: [String: Any] = ["dir": (share ? extDir : dir).path, "inbox": inbox.path, "internet": online]
                    let exists = files.fileExists(atPath: dir.appendingPathComponent("devices.json").path)
                    config["share"] = share
                    if share || !exists {
                        if let center {
                            if let until = center["expires"] as? NSNumber,
                               until.doubleValue > Date().timeIntervalSince1970 {
                                config["center"] = center
                            } else if share { throw ClientFailure("expired") }
                        } else {
                            config["roster"] = saved?["roster"]
                        }
                    }
                    var key = try SharedKeychain.identity(create: !share && !exists && snapshot == nil)
                    defer { key.resetBytes(in: 0..<key.count) }
                    let json = String(decoding: try JSONSerialization.data(withJSONObject: config), as: UTF8.self)
                    self.handle = key.withUnsafeBytes { raw in
                        json.withCString {
                            ruxhop_open_with_proxy(raw.bindMemory(to: UInt8.self).baseAddress, $0, centerSystemProxy)
                        }
                    }
                    guard self.handle != nil else { throw ClientFailure(share ? "notpaired" : "failed") }
                    self.setOpen(true)
                    let state = try self.callLocked("view", [:])
                    continuation.resume(returning: state)
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    private func rawLocked(_ op: String, _ payload: [String: Any]) throws -> [String: Any] {
        guard let handle else { throw ClientFailure() }
        var body = payload
        body["op"] = op
        let command = String(decoding: try JSONSerialization.data(withJSONObject: body), as: UTF8.self)
        guard let result = command.withCString({ ruxhop_call(handle, $0) }) else { throw ClientFailure() }
        defer { ruxhop_free(result) }
        let value = try JSONSerialization.jsonObject(with: Data(String(cString: result).utf8)) as? [String: Any]
        guard value?["code"] as? Int == 0, let data = value?["data"] as? [String: Any] else {
            throw ClientFailure(value?["message"] as? String ?? "failed")
        }
        return data
    }

    private func callLocked(_ op: String, _ payload: [String: Any]) throws -> DeviceState {
        let value = try rawLocked(op, payload)
        let state = try JSONDecoder().decode(DeviceState.self, from: JSONSerialization.data(withJSONObject: value))
        if !isShare {
            var data = try rawLocked("roster", [:])
            if state.revoked || state.center?.blocked == true { data = [:] }
            data["internet"] = state.internet
            let bytes = try JSONSerialization.data(withJSONObject: data, options: [.sortedKeys])
            rosterLock.lock()
            let changed = lastRoster != bytes
            if changed { lastRoster = bytes }
            rosterLock.unlock()
            if changed {
                try SharedKeychain.put("membership", bytes)
            }
        }
        return state
    }

    func call(_ op: String, _ payload: [String: Any] = [:]) async throws -> DeviceState {
        try await withCheckedThrowingContinuation { continuation in
            queue.async {
                do {
                    continuation.resume(returning: try self.callLocked(op, payload))
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    func observePeer(tag: String, hints: [String]) {
        queue.async { [weak self] in
            _ = try? self?.rawLocked("localPeer", ["tag": tag, "hints": Array(hints.prefix(16))])
        }
    }

    func account(_ request: [String: Any]) async throws -> DeviceState {
        try await withCheckedThrowingContinuation { continuation in
            queue.async {
                do {
                    _ = try self.rawLocked("center", ["request": request])
                    continuation.resume(returning: try self.callLocked("view", [:]))
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    func connect(_ request: [String: Any]) async throws -> (DeviceState, Bool) {
        try await withCheckedThrowingContinuation { continuation in
            queue.async {
                do {
                    let result = try self.rawLocked("center", ["request": request])
                    continuation.resume(returning: (try self.callLocked("view", [:]), result["guest"] as? Bool == true))
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    func grant() async throws -> Invite {
        try await withCheckedThrowingContinuation { continuation in
            queue.async {
                do {
                    let current = try self.callLocked("view", [:])
                    guard let center = current.center else { throw ClientFailure("notpaired") }
                    let result = try self.rawLocked("center", ["request": ["op": "connection"]])
                    guard let code = result["code"] as? String else { throw ClientFailure() }
                    let expires = (result["expires"] as? UInt64)
                        ?? (result["expires"] as? Int).map(UInt64.init)
                        ?? UInt64(Date().timeIntervalSince1970) + 120
                    let data = try JSONSerialization.data(withJSONObject: [center.url, code])
                    continuation.resume(returning: Invite(
                        ticket: "ruxhop:connect:1:" + data.base64EncodedString(),
                        code: code,
                        until: expires
                    ))
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    func loadImage(_ id: String) async throws -> Data {
        try await withCheckedThrowingContinuation { continuation in
            queue.async {
                do {
                    let result = try self.rawLocked("clipboardImage", ["id": id])
                    guard let encoded = result["data"] as? String, let image = Data(base64Encoded: encoded)
                    else { throw ClientFailure("missing") }
                    continuation.resume(returning: image)
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    func send(_ file: URL, to peer: String, batch: [String: Any] = [:]) async throws {
        try await withCheckedThrowingContinuation { continuation in
            queue.async {
                let accessible = file.startAccessingSecurityScopedResource()
                defer { if accessible { file.stopAccessingSecurityScopedResource() } }
                do {
                    if self.isShare {
                        let saved = try SharedKeychain.get("membership")
                        let membership = try saved.flatMap { try JSONSerialization.jsonObject(with: $0) as? [String: Any] }
                        let latest = try self.rawLocked("roster", [:])
                        if let center = latest["center"] as? [String: Any] {
                            let savedCenter = membership?["center"] as? [String: Any]
                            guard let registration = center["registration"] as? String,
                                  savedCenter?["registration"] as? String == registration,
                                  let members = savedCenter?["members"] as? [[String: Any]],
                                  members.contains(where: { $0["id"] as? String == peer })
                            else { throw ClientFailure("removed") }
                        } else {
                            guard let roster = latest["roster"] as? NSDictionary,
                                  roster.isEqual(membership?["roster"]) else { throw ClientFailure("notpaired") }
                        }
                    }
                    var fields: [String: Any] = ["id": peer, "path": file.path, "name": file.lastPathComponent]
                    if !batch.isEmpty { fields["batch"] = batch }
                    _ = try self.rawLocked("send", fields)
                    continuation.resume()
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    // Limit each destination separately. The shared native bridge caps the total at three.
    @MainActor
    func sendFiles(_ files: [URL], to peer: String, browser: Bool,
                   inspecting: @MainActor (Int) -> Void = { _ in },
                   prepared: () -> Void = {}, saved: (Int) -> Void = { _ in }) async throws {
        guard !files.isEmpty, files.count <= 500 else { throw ClientFailure("limit") }
        let batch = try await FileBatch(files, inspecting: inspecting)
        try Task.checkCancellation()
        prepared()
        let width = browser ? 1 : 2
        var failure: String?
        await withTaskGroup(of: (Int, String?).self) { group in
            var pending = Array(files.indices)
            var active = Set<String>()
            var offset: Int64 = 0
            while !pending.isEmpty || !active.isEmpty {
                while active.count < width,
                      let slot = pending.firstIndex(where: { !active.contains(files[$0].lastPathComponent) }) {
                    let index = pending.remove(at: slot)
                    let file = files[index]
                    active.insert(file.lastPathComponent)
                    group.addTask { [offset] in
                        do {
                            try await self.send(file, to: peer, batch: batch.info(index, offset: offset))
                            return (index, nil)
                        } catch {
                            return (index, (error as? ClientFailure)?.code ?? "failed")
                        }
                    }
                }
                guard let (index, error) = await group.next() else { break }
                active.remove(files[index].lastPathComponent)
                if let error {
                    failure = failure ?? error
                    if error == "batchCancelled" { pending.removeAll() }
                } else {
                    offset += batch.sizes[index]
                    saved(index)
                }
            }
        }
        if let failure { throw ClientFailure(failure) }
    }

    private func closeLocked() {
        if let handle { ruxhop_close(handle) }
        handle = nil
        setOpen(false)
    }

    func close() async {
        await withCheckedContinuation { continuation in
            queue.async(flags: .barrier) {
                self.closeLocked()
                continuation.resume()
            }
        }
    }
}

struct FileBatch: Sendable {
    private let id = UUID().uuidString
    let sizes: [Int64]
    private let kind: String
    init(_ urls: [URL], inspecting: @MainActor (Int) -> Void = { _ in }) async throws {
        var lengths = [Int64]()
        for (index, url) in urls.enumerated() {
            try Task.checkCancellation()
            await inspecting(index)
            let access = url.startAccessingSecurityScopedResource()
            defer { if access { url.stopAccessingSecurityScopedResource() } }
            lengths.append(Int64((try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0))
        }
        sizes = lengths
        kind = urls.allSatisfy { UTType(filenameExtension: $0.pathExtension)?.conforms(to: .image) == true } ? "image" : "file"
    }
    func info(_ index: Int, offset: Int64) -> [String: Any] {
        guard sizes.count > 1, sizes.count <= 500 else { return [:] }
        return [
            "id": id,
            "count": sizes.count,
            "index": index + 1,
            "kind": kind,
            "offsetBytes": offset,
            "totalBytes": sizes.reduce(0, +)
        ]
    }
}
