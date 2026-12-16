import AuthenticationServices
import CryptoKit
import Foundation
import Network
import Security
import UIKit

enum OAuthProvider: String, CaseIterable, Identifiable {
    case linuxdo
    case github

    var id: String { rawValue }

    var labelKey: String {
        switch self {
        case .linuxdo: return "providerLinuxdo"
        case .github: return "providerGithub"
        }
    }

    var buttonKey: String {
        switch self {
        case .linuxdo: return "loginWithLinuxdo"
        case .github: return "loginWithGithub"
        }
    }

    var systemIcon: String {
        switch self {
        case .linuxdo: return "globe"
        case .github: return "chevron.left.forwardslash.chevron.right"
        }
    }
}

enum OAuthSession {
    private struct Envelope<T: Decodable>: Decodable {
        let code: Int
        let data: T?
    }

    private struct OptionsPayload: Decodable {
        let linuxdo: Bool?
        let github: Bool?
    }

    private struct CollectPayload: Decodable {
        let token: String?
    }

    static func normalizeOrigin(_ raw: String) -> String? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let comps = URLComponents(string: trimmed),
              let scheme = comps.scheme?.lowercased(),
              (scheme == "https" || scheme == "http"),
              let host = comps.host, !host.isEmpty,
              comps.user == nil, comps.password == nil,
              (comps.path.isEmpty || comps.path == "/"),
              comps.query == nil, comps.fragment == nil,
              comps.port != 0
        else { return nil }

        let formattedHost = host.contains(":") ? "[\(host)]" : host
        if let port = comps.port {
            return "\(scheme)://\(formattedHost):\(port)"
        }
        return "\(scheme)://\(formattedHost)"
    }

    static func fetchOptions(origin: String) async -> [OAuthProvider] {
        guard origin.lowercased().hasPrefix("https://"),
              let url = URL(string: "\(origin)/v1/oauth/options")
        else { return [] }

        var request = URLRequest(url: url)
        request.timeoutInterval = 6
        request.cachePolicy = .reloadIgnoringLocalCacheData

        do {
            let (data, response) = try await URLSession.shared.data(for: request)
            guard let http = response as? HTTPURLResponse, http.statusCode == 200 else { return [] }
            let envelope = try JSONDecoder().decode(Envelope<OptionsPayload>.self, from: data)
            guard envelope.code == 0, let payload = envelope.data else { return [] }
            var list: [OAuthProvider] = []
            if payload.linuxdo == true { list.append(.linuxdo) }
            if payload.github == true { list.append(.github) }
            return list
        } catch {
            return []
        }
    }

    static func authorize(origin: String, provider: OAuthProvider) async throws -> String {
        guard origin.lowercased().hasPrefix("https://") else {
            throw ClientFailure("oauthHttpsOnly")
        }

        let verifier = try randomHex(byteCount: 32)
        let challenge = sha256Hex(verifier)
        let catcher = try LoopbackCatcher(challenge: challenge)
        defer { catcher.stop() }

        let port = try await catcher.start()
        guard port >= 1024,
              let authURL = URL(string: "\(origin)/?login=desktop#provider=\(provider.rawValue)&port=\(port)&challenge=\(challenge)")
        else {
            throw ClientFailure("invalid")
        }

        try await runWebAuthSession(url: authURL, callbackScheme: "ruxhop")

        guard let ticket = catcher.takeTicket() else {
            throw ClientFailure("credentials")
        }
        if ticket == "cancelled" {
            throw CancellationError()
        }
        if ticket == "failed" || !isHexKey(ticket) {
            throw ClientFailure("credentials")
        }
        return try await collectToken(origin: origin, ticket: ticket, verifier: verifier)
    }

    private static func collectToken(origin: String, ticket: String, verifier: String) async throws -> String {
        guard let url = URL(string: "\(origin)/v1/oauth/desktop/collect") else {
            throw ClientFailure("address")
        }
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.timeoutInterval = 10
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try JSONSerialization.data(withJSONObject: [
            "ticket": ticket,
            "verifier": verifier,
        ])

        let (data, response): (Data, URLResponse)
        do {
            (data, response) = try await URLSession.shared.data(for: request)
        } catch {
            throw ClientFailure("centerOffline")
        }
        guard let http = response as? HTTPURLResponse else {
            throw ClientFailure("centerOffline")
        }
        if http.statusCode == 429 { throw ClientFailure("rate") }
        if http.statusCode == 401 { throw ClientFailure("expired") }
        guard http.statusCode == 200 else { throw ClientFailure("centerOffline") }

        let envelope = try JSONDecoder().decode(Envelope<CollectPayload>.self, from: data)
        guard envelope.code == 0,
              let token = envelope.data?.token,
              isHexKey(token)
        else {
            throw ClientFailure("invalid")
        }
        return token
    }

    @MainActor
    private static func runWebAuthSession(url: URL, callbackScheme: String) async throws {
        let contextProvider = WebAuthContextProvider()
        var activeSession: ASWebAuthenticationSession?

        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
            let session = ASWebAuthenticationSession(
                url: url,
                callbackURLScheme: callbackScheme
            ) { _, error in
                activeSession = nil
                _ = contextProvider
                if let error {
                    if let authError = error as? ASWebAuthenticationSessionError,
                       authError.code == .canceledLogin {
                        continuation.resume(throwing: CancellationError())
                    } else {
                        continuation.resume(throwing: ClientFailure("credentials"))
                    }
                    return
                }
                continuation.resume(returning: ())
            }
            session.presentationContextProvider = contextProvider
            session.prefersEphemeralWebBrowserSession = false
            activeSession = session
            if !session.start() {
                activeSession = nil
                continuation.resume(throwing: ClientFailure("failed"))
            }
        }
    }

    private static func randomHex(byteCount: Int) throws -> String {
        var bytes = [UInt8](repeating: 0, count: byteCount)
        let status = SecRandomCopyBytes(kSecRandomDefault, byteCount, &bytes)
        guard status == errSecSuccess else { throw ClientFailure("invalid") }
        return bytes.map { String(format: "%02x", $0) }.joined()
    }

    private static func sha256Hex(_ text: String) -> String {
        SHA256.hash(data: Data(text.utf8)).map { String(format: "%02x", $0) }.joined()
    }

    fileprivate static func isHexKey(_ value: String) -> Bool {
        value.utf8.count == 64 && value.allSatisfy(\.isHexDigit)
    }
}

@MainActor
private final class WebAuthContextProvider: NSObject, ASWebAuthenticationPresentationContextProviding {
    func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let active = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
        if let key = active?.windows.first(where: \.isKeyWindow) { return key }
        if let first = active?.windows.first { return first }
        return ASPresentationAnchor()
    }
}

private final class LoopbackCatcher {
    private let challenge: String
    private let queue = DispatchQueue(label: "app.ruxhop.oauth.loopback")
    private let lock = NSLock()
    private let listener: NWListener
    private var boundPort: UInt16 = 0
    private var capturedTicket: String?
    private var stopped = false

    init(challenge: String) throws {
        self.challenge = challenge
        let params = NWParameters.tcp
        params.requiredLocalEndpoint = NWEndpoint.hostPort(host: .ipv4(.loopback), port: .any)
        self.listener = try NWListener(using: params)
    }

    func start() async throws -> UInt16 {
        try await withCheckedThrowingContinuation { continuation in
            var resumed = false
            let resumeOnce: (Result<UInt16, Error>) -> Void = { result in
                guard !resumed else { return }
                resumed = true
                continuation.resume(with: result)
            }

            listener.newConnectionHandler = { [weak self] connection in
                self?.handle(connection)
            }
            listener.stateUpdateHandler = { [weak self] state in
                guard let self else { return }
                switch state {
                case .ready:
                    if let port = self.listener.port?.rawValue, port >= 1024 {
                        self.lock.lock()
                        self.boundPort = port
                        self.lock.unlock()
                        resumeOnce(.success(port))
                    } else {
                        resumeOnce(.failure(ClientFailure("failed")))
                    }
                case .failed:
                    resumeOnce(.failure(ClientFailure("failed")))
                case .cancelled:
                    resumeOnce(.failure(CancellationError()))
                default:
                    break
                }
            }
            listener.start(queue: queue)
        }
    }

    func takeTicket() -> String? {
        lock.lock()
        defer { lock.unlock() }
        return capturedTicket
    }

    func stop() {
        lock.lock()
        let alreadyStopped = stopped
        stopped = true
        lock.unlock()
        guard !alreadyStopped else { return }
        listener.cancel()
    }

    private func handle(_ connection: NWConnection) {
        connection.start(queue: queue)
        receiveHeaders(on: connection, buffer: Data())
    }

    private func receiveHeaders(on connection: NWConnection, buffer: Data) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 8192) { [weak self] data, _, isComplete, error in
            guard let self else {
                connection.cancel()
                return
            }
            if error != nil {
                connection.cancel()
                return
            }
            var next = buffer
            if let data { next.append(data) }
            if next.count > 8192 {
                connection.cancel()
                return
            }
            if next.range(of: Data("\r\n\r\n".utf8)) != nil || isComplete {
                self.finish(connection: connection, requestData: next)
            } else {
                self.receiveHeaders(on: connection, buffer: next)
            }
        }
    }

    private func finish(connection: NWConnection, requestData: Data) {
        guard let text = String(data: requestData, encoding: .utf8),
              let ticket = parseTicket(from: text)
        else {
            let bad = Data("HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".utf8)
            connection.send(content: bad, completion: .contentProcessed { _ in connection.cancel() })
            return
        }

        lock.lock()
        if capturedTicket == nil {
            capturedTicket = ticket
        }
        lock.unlock()

        let redirect = Data("HTTP/1.1 302 Found\r\nLocation: ruxhop://oauth/done\r\nCache-Control: no-store\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".utf8)
        connection.send(content: redirect, completion: .contentProcessed { _ in
            connection.cancel()
        })
    }

    private func parseTicket(from request: String) -> String? {
        let lines = request.components(separatedBy: "\r\n")
        guard let requestLine = lines.first else { return nil }
        let prefix = "GET /return/\(challenge)/"
        guard requestLine.hasPrefix(prefix), requestLine.hasSuffix(" HTTP/1.1") else { return nil }
        let start = requestLine.index(requestLine.startIndex, offsetBy: prefix.count)
        let end = requestLine.index(requestLine.endIndex, offsetBy: -" HTTP/1.1".count)
        guard start < end else { return nil }
        let ticket = String(requestLine[start..<end])
        guard ticket == "cancelled" || ticket == "failed" || OAuthSession.isHexKey(ticket) else { return nil }

        lock.lock()
        let port = boundPort
        lock.unlock()
        let expectedHost = "127.0.0.1:\(port)"
        let hostHeaders = lines.dropFirst().prefix(while: { !$0.isEmpty }).compactMap { line -> String? in
            guard let colon = line.firstIndex(of: ":") else { return nil }
            let name = line[..<colon].trimmingCharacters(in: .whitespaces)
            guard name.caseInsensitiveCompare("host") == .orderedSame else { return nil }
            return line[line.index(after: colon)...].trimmingCharacters(in: .whitespaces)
        }
        guard hostHeaders.count == 1, hostHeaders[0] == expectedHost else { return nil }
        return ticket
    }
}
