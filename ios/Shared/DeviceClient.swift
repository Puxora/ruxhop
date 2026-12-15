import Foundation
import Security
import UniformTypeIdentifiers

func t(_ key: String) -> String {
    NSLocalizedString(key, comment: "")
}

struct CenterState: Decodable {
    let account, url: String
    let relay: String?
    let blocked, disconnected: Bool
    let expires: UInt64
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
}
struct Device: Decodable, Identifiable {
    let id, name, kind: String
    let route: String?
    let online: Bool
    let link: LinkInfo?
    var connectionLabel: String {
        guard online else { return t("offline") }
        let label = t(link?.label ?? route ?? "detecting")
        if let rtt = link?.rttMs { return String(format: t("latency"), label, rtt) }
        return label
    }
    let auto: Bool
    var icon: String { kind == "phone" ? "iphone" : (kind == "web" ? "globe" : "desktopcomputer") }
}
struct Request: Decodable, Identifiable {
    let id, type, name: String
    let kind, code, file: String?
    let size: Int64?
}
struct Invite: Decodable, Identifiable {
    let ticket: String
    var id: String { ticket }
}
struct Transfer: Decodable, Identifiable {
    let id, name, status: String
    let size, done: Int64
    let incoming: Bool
}
struct DeviceState: Decodable {
    let id, inbox: String
    let me, owner, joining, error: String?
    let revoked, internet: Bool
    let devices: [Device]
    let center: CenterState?
    let clipboard: [Clip]
    let requests: [Request]
    let invite: Invite?
    let jobs, recent: [Transfer]
}

struct ClientFailure: LocalizedError {
    let code: String
    init(_ code: String = "failed") { self.code = code }
    var errorDescription: String? {
        switch code {
        case "keyError","notpaired","denied","expired","senderror","unsupported","busy","perm": return t(code)
        case "invite": return t("inviteError")
        case "address","removed","centerOffline","credentials","rate","conflict","clock",
             "invalid","nameError","offline","limit","libraryDenied","saveError","missing":
            return t(code)
        case "name": return t("nameError")
        default: return t("failed")
        }
    }
}

private enum SharedKeychain {
    static func query(_ account: String) throws -> [String:Any] {
        guard let group = Bundle.main.object(forInfoDictionaryKey: "RuxHopKeychain") as? String,
              !group.isEmpty else { throw ClientFailure("keyError") }
        return [kSecClass as String: kSecClassGenericPassword, kSecAttrAccount as String: account,
                kSecAttrService as String: "ruxhop.device.v1", kSecAttrAccessGroup as String: group]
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
        let change: [String:Any] = [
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
        let status = key.withUnsafeMutableBytes { raw in SecRandomCopyBytes(kSecRandomDefault, 32, raw.baseAddress!) }
        guard status == errSecSuccess else { throw ClientFailure("keyError") }
        try put("key", key)
        return key
    }
}

// Serializes calls, including shutdown. UI work stays on the main actor.
actor DeviceClient {
    private var handle: OpaquePointer?
    private var lastRoster: Data?
    private var isShare = false
    func start(share: Bool, network: Bool? = nil) throws -> DeviceState {
        if handle != nil && network == nil { return try call("view") }
        close()
        isShare = share
        let files = FileManager.default
        let dir = try files.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
        let inbox = try files.url(for: .documentDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
        let snapshot = try SharedKeychain.get("membership")
        let saved = try snapshot.flatMap { try JSONSerialization.jsonObject(with: $0) as? [String:Any] }
        let center = saved?["center"] as? [String:Any]
        if share && center == nil && !(saved?["roster"] is [String:Any]) {
            throw ClientFailure("notpaired")
        }
        let online = network ?? (saved?["internet"] as? Bool ?? false)
        let extDir = dir.appendingPathComponent("Share", isDirectory: true)
        var config: [String:Any] = ["dir": (share ? extDir : dir).path, "inbox": inbox.path, "internet": online]
        let exists = files.fileExists(atPath: dir.appendingPathComponent("devices.json").path)
        config["share"] = share
        if share || !exists {
            if let center {
                if let until = center["expires"] as? NSNumber,
                   until.doubleValue > Date().timeIntervalSince1970 {
                    config["center"] = center
                } else if share { throw ClientFailure("expired") }
            } else { config["roster"] = saved?["roster"] }
        }
        var key = try SharedKeychain.identity(create: !share && !exists && snapshot == nil)
        defer { key.resetBytes(in: 0..<key.count) }
        let json = String(decoding: try JSONSerialization.data(withJSONObject: config), as: UTF8.self)
        handle = key.withUnsafeBytes { raw in
            json.withCString { ruxhop_open(raw.bindMemory(to: UInt8.self).baseAddress, $0) }
        }
        guard handle != nil else { throw ClientFailure(share ? "notpaired" : "failed") }
        return try call("view")
    }
    private func raw(_ op: String, _ payload: [String:Any]) throws -> [String:Any] {
        guard let handle else { throw ClientFailure() }
        var body = payload
        body["op"] = op
        let command = String(decoding: try JSONSerialization.data(withJSONObject: body), as: UTF8.self)
        guard let result = command.withCString({ ruxhop_call(handle, $0) }) else { throw ClientFailure() }
        defer { ruxhop_free(result) }
        let value = try JSONSerialization.jsonObject(with: Data(String(cString: result).utf8)) as? [String:Any]
        guard value?["code"] as? Int == 0, let data = value?["data"] as? [String:Any] else {
            throw ClientFailure(value?["message"] as? String ?? "failed")
        }
        return data
    }
    func call(_ op: String, _ payload: [String:Any] = [:]) throws -> DeviceState {
        let value = try raw(op, payload)
        let state = try JSONDecoder().decode(DeviceState.self, from: JSONSerialization.data(withJSONObject: value))
        if !isShare {
            var data = try raw("roster", [:])
            if state.revoked || state.center?.blocked == true { data = [:] }
            data["internet"] = state.internet
            let bytes = try JSONSerialization.data(withJSONObject: data, options: [.sortedKeys])
            if lastRoster != bytes {
                try SharedKeychain.put("membership", bytes)
                lastRoster = bytes
            }
        }
        return state
    }
    func account(_ request: [String:Any]) throws -> DeviceState {
        _ = try raw("center", ["request": request])
        return try call("view")
    }
    func grant() throws -> Invite {
        let current = try call("view")
        guard let center = current.center else { throw ClientFailure("notpaired") }
        let result = try raw("center", ["request": ["op":"grant"]])
        guard let token = result["token"] as? String else { throw ClientFailure() }
        let data = try JSONSerialization.data(withJSONObject:[center.url,token])
        return Invite(ticket: "ruxhop:login:1:" + data.base64EncodedString())
    }
    func loadImage(_ id: String) throws -> Data {
        let result = try raw("clipboardImage", ["id":id])
        guard let encoded = result["data"] as? String, let image = Data(base64Encoded:encoded)
        else { throw ClientFailure("missing") }
        return image
    }
    func send(_ file: URL, to peer: String, batch: [String:Any] = [:]) throws {
        let accessible = file.startAccessingSecurityScopedResource()
        defer { if accessible { file.stopAccessingSecurityScopedResource() } }
        if isShare {
            let saved = try SharedKeychain.get("membership")
            let membership = try saved.flatMap { try JSONSerialization.jsonObject(with:$0) as? [String:Any] }
            let latest = try raw("roster", [:])
            if let center = latest["center"] as? [String:Any] {
                let savedCenter = membership?["center"] as? [String:Any]
                guard let registration = center["registration"] as? String,
                      savedCenter?["registration"] as? String == registration,
                      let members = savedCenter?["members"] as? [[String:Any]],
                      members.contains(where: { $0["id"] as? String == peer })
                else { throw ClientFailure("removed") }
            } else {
                guard let roster = latest["roster"] as? NSDictionary,
                      roster.isEqual(membership?["roster"]) else { throw ClientFailure("notpaired") }
            }
        }
        var fields: [String:Any] = ["id":peer, "path":file.path, "name":file.lastPathComponent]
        if !batch.isEmpty { fields["batch"] = batch }
        _ = try raw("send", fields)
    }
    func close() {
        if let handle { ruxhop_close(handle) }
        handle = nil
    }
}

struct FileBatch {
    private let id=UUID().uuidString
    private let sizes: [Int64]
    private let kind: String
    init(_ urls:[URL]) {
        sizes=urls.map { url in
            let access=url.startAccessingSecurityScopedResource()
            defer { if access { url.stopAccessingSecurityScopedResource() } }
            return Int64((try? url.resourceValues(forKeys:[.fileSizeKey]).fileSize) ?? 0)
        }
        kind=urls.allSatisfy { UTType(filenameExtension:$0.pathExtension)?.conforms(to:.image) == true } ? "image" : "file"
    }
    func info(_ index:Int) -> [String:Any] {
        guard sizes.count>1, sizes.count<=500 else { return [:] }
        return ["id":id,"count":sizes.count,"index":index+1,"kind":kind,
                "offsetBytes":sizes.prefix(index).reduce(0,+),"totalBytes":sizes.reduce(0,+)]
    }
}
