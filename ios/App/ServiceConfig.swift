import Foundation

enum ServiceMode: String, CaseIterable, Identifiable {
    case official
    case selfhosted

    var id: String { rawValue }
}

enum ParsedConnectionCode {
    case lan(code: String)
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

    nonisolated static func formatLanCode(_ code: String) -> String {
        let digits = code.filter(\.isNumber)
        if digits.count == 6 {
            return "\(digits.prefix(3)) \(digits.suffix(3))"
        }
        return code
    }

    nonisolated static func formatGrantPreview(_ token: String) -> String {
        let clean = token.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
        if clean.count <= 10 { return clean }
        return "\(clean.prefix(4)) · \(clean.suffix(4))"
    }

    nonisolated static func parseConnectionCode(_ raw: String) -> ParsedConnectionCode? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }

        let compact = trimmed.replacingOccurrences(of: " ", with: "")
            .replacingOccurrences(of: "-", with: "")
        if compact.count == 6 && compact.allSatisfy(\.isNumber) {
            return .lan(code: compact)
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
