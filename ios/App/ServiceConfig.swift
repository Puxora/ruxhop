import Foundation

enum ServiceMode: String, CaseIterable, Identifiable {
    case official
    case selfhosted

    var id: String { rawValue }
}

enum ParsedConnectionCode {
    case lan(code: String)
    case short(code: String, url: String?)
    case ticket(ticket: String)
    case grant(url: String, token: String)
}

@MainActor
final class ServiceConfig: ObservableObject {
    static let shared = ServiceConfig()
    nonisolated static let officialCenterURL = "https://app.ruxhop.com"

    private let modeKey = "ruxhop.serviceMode"
    private let customURLKey = "lastCenterURL"

    @Published var mode: ServiceMode {
        didSet {
            UserDefaults.standard.set(mode.rawValue, forKey: modeKey)
        }
    }

    @Published var customURL: String {
        didSet {
            UserDefaults.standard.set(customURL, forKey: customURLKey)
        }
    }

    private init() {
        let savedURL = (UserDefaults.standard.string(forKey: customURLKey) ?? "")
            .trimmingCharacters(in: .whitespacesAndNewlines)
        let savedMode = UserDefaults.standard.string(forKey: modeKey)

        if let raw = savedMode, let resolved = ServiceMode(rawValue: raw) {
            self.mode = resolved
        } else if !savedURL.isEmpty && !Self.isOfficialCenterURL(savedURL) {
            self.mode = .selfhosted
        } else {
            self.mode = .official
        }

        self.customURL = Self.isOfficialCenterURL(savedURL) ? "" : savedURL
    }

    var activeCenterURL: String {
        mode == .official
            ? Self.officialCenterURL
            : customURL.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    func syncFromActiveCenter(_ url: String?) {
        guard let raw = url?.trimmingCharacters(in: .whitespacesAndNewlines), !raw.isEmpty else {
            return
        }
        if Self.isOfficialCenterURL(raw) {
            if mode != .official { mode = .official }
        } else {
            if mode != .selfhosted { mode = .selfhosted }
            if customURL != raw { customURL = raw }
        }
    }

    func testCustomServer() async -> Bool {
        guard let origin = OAuthSession.normalizeOrigin(customURL),
              let url = URL(string: "\(origin)/v1/oauth/options") else {
            return false
        }
        var request = URLRequest(url: url)
        request.timeoutInterval = 5
        request.cachePolicy = .reloadIgnoringLocalCacheData
        do {
            let (_, response) = try await URLSession.shared.data(for: request)
            if let http = response as? HTTPURLResponse {
                return (200...499).contains(http.statusCode)
            }
            return false
        } catch {
            return false
        }
    }

    nonisolated static func isOfficialCenterURL(_ raw: String) -> Bool {
        let normalized = raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return normalized == officialCenterURL || normalized.hasPrefix(officialCenterURL + "/")
    }

    nonisolated static func formatConnectionCode(_ code: String) -> String {
        let digits = Array(code.filter { !$0.isWhitespace })
        guard digits.count == 6 || digits.count == 9 else { return code }
        return stride(from: 0, to: digits.count, by: 3).map {
            String(digits[$0..<$0 + 3])
        }.joined(separator: " ")
    }

    nonisolated static func parseConnectionCode(_ raw: String) -> ParsedConnectionCode? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }

        let compact = trimmed.filter { !$0.isWhitespace && $0 != "-" }
        if compact.utf8.allSatisfy({ (48...57).contains($0) }) {
            if compact.count == 9 { return .short(code: compact, url: nil) }
            if compact.count == 6 { return .lan(code: compact) }
        }
        let prefix = "ruxhop:connect:1:"
        if trimmed.hasPrefix(prefix) {
            guard trimmed.count <= 1024,
                  let data = Data(base64Encoded: String(trimmed.dropFirst(prefix.count))),
                  let parts = try? JSONSerialization.jsonObject(with: data) as? [String],
                  parts.count == 2, let url = OAuthSession.normalizeOrigin(parts[0]),
                  parts[1].utf8.count == 9, parts[1].utf8.allSatisfy({ (48...57).contains($0) })
            else { return nil }
            return .short(code: parts[1], url: url)
        }
        if let link = URLComponents(string: trimmed), let scheme = link.scheme,
           ["http", "https"].contains(scheme), link.user == nil, link.password == nil,
           link.path == "/", let fragment = link.fragment, fragment.hasPrefix("connect=") {
            let code = String(fragment.dropFirst("connect=".count))
            var origin = link
            origin.path = ""
            origin.fragment = nil
            origin.query = nil
            if code.utf8.count == 9, code.utf8.allSatisfy({ (48...57).contains($0) }),
               let address = origin.string.flatMap(OAuthSession.normalizeOrigin) {
                return .short(code: code, url: address)
            }
        }

        if trimmed.hasPrefix("ruxhop:login:1:") {
            guard let (url, token) = decodeGrant(trimmed) else { return nil }
            return .grant(url: url, token: token)
        }

        if trimmed.hasPrefix("ruxhop:1:") {
            return .ticket(ticket: trimmed)
        }

        return nil
    }

    nonisolated static func decodeGrant(_ raw: String) -> (String, String)? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard trimmed.count <= 2048, trimmed.hasPrefix("ruxhop:login:1:") else { return nil }
        let payload = String(trimmed.dropFirst("ruxhop:login:1:".count))
        guard let data = Data(base64Encoded: payload),
              let parts = try? JSONSerialization.jsonObject(with: data) as? [String],
              parts.count == 2,
              let origin = OAuthSession.normalizeOrigin(parts[0]),
              !parts[1].isEmpty else { return nil }
        return (origin, parts[1])
    }
}
