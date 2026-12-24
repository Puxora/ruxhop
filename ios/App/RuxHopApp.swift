import Network
import SwiftUI
import UIKit

enum MainTab: Hashable {
    case home
    case devices
    case clipboard
    case transfers
    case settings
}

@main
struct RuxHopApp: App {
    var body: some Scene { WindowGroup { DeviceHome() } }
}

@MainActor
final class DeviceModel: ObservableObject {
    let client = DeviceClient()
    private let localDiscovery = LocalConnectionDiscovery()
    @Published var state: DeviceState?
    @Published private(set) var startupError: String?
    @Published var message: String? {
        didSet {
            if message != nil {
                toastSeq += 1
            }
        }
    }
    @Published private(set) var toastSeq: Int = 0
    @Published private(set) var sendingPeers: [String: (saved: Int, count: Int)] = [:]
    var sending: Bool { !sendingPeers.isEmpty }
    @Published var reconnecting = false
    @Published var activeTab: MainTab = .home
    @Published var clipboardUnread = 0

    private var initializedLanding = false
    private var lastClipboardSeq: UInt64?
    private var seenIncomingJobIDs: Set<String> = []
    private var initializedJobs = false
    private var pollTask: Task<Void, Never>?
    private var backgroundCloseTask: Task<Void, Never>?
    private var bgTaskID: UIBackgroundTaskIdentifier = .invalid
    private var lastSilentRefreshAt: Date = .distantPast
    private var pathMonitor: NWPathMonitor?
    private var previousPath: NWPath?
    private(set) var codeSession = 0

    func show(_ error: Error) {
        let description = (error as? ClientFailure)?.localizedDescription ?? t("failed")
        if state == nil {
            startupError = description
        } else {
            message = description
        }
    }

    func applyExternal(_ next: DeviceState) {
        apply(next)
    }

    private func apply(_ next: DeviceState) {
        let prevCount = state?.devices.count ?? 0
        let hadCenter = state?.center != nil
        if state?.internet != next.internet || state?.center?.url != next.center?.url ||
            state?.center?.account != next.center?.account ||
            (hadCenter && next.devices.count > prevCount) {
            codeSession &+= 1
        }

        if !initializedLanding {
            initializedLanding = true
            activeTab = (next.center != nil || !next.devices.isEmpty) ? .devices : .home
        } else if (!hadCenter && next.center != nil) || (next.devices.count > prevCount && activeTab == .home) {
            activeTab = .devices
        }

        if let centerURL = next.center?.url {
            ServiceConfig.shared.syncFromActiveCenter(centerURL)
        }

        if let seq = next.clipboardSeq {
            if let prev = lastClipboardSeq, seq != prev,
               next.clipboard.first?.isIncoming == true,
               activeTab != .clipboard {
                clipboardUnread += 1
            }
            lastClipboardSeq = seq
        }
        let incomingIDs = Set(next.jobs.filter(\.incoming).map(\.id))
        if initializedJobs {
            let newIncoming = incomingIDs.subtracting(seenIncomingJobIDs)
            if !newIncoming.isEmpty && activeTab != .transfers {
                activeTab = .transfers
            }
        } else {
            initializedJobs = true
        }
        seenIncomingJobIDs = incomingIDs
        localDiscovery.publish(next.center == nil ? next.invite : nil, id: next.id)
        state = next
    }

    func run(_ op: String, _ fields: [String: Any] = [:]) {
        Task {
            do { apply(try await client.call(op, fields)) }
            catch { show(error) }
        }
    }

    func center(_ request: [String: Any]) {
        Task {
            do { apply(try await client.account(request)) }
            catch { show(error) }
        }
    }

    func redeemGrant(url: String, token: String) async throws {
        let name = state?.me?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        let current = try await client.account([
            "op": "redeem",
            "url": url,
            "token": token,
            "name": name.isEmpty ? t("device") : name,
            "remember": true,
        ])
        apply(current)
        if !current.internet {
            apply(try await client.start(share: false, network: true))
        }
        activeTab = .devices
    }

    func joinConnection(code: String, origin: String?) async throws {
        let name = state?.me?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        let url = origin ?? OAuthSession.normalizeOrigin(state?.center?.url ?? ServiceConfig.shared.activeCenterURL)
        var request: [String: Any] = [
            "op": "connect", "code": code, "name": name.isEmpty ? t("device") : name,
            "kind": "phone", "centerOnly": origin != nil, "remember": true,
        ]
        if let url { request["url"] = url }
        if origin == nil, state?.center == nil, let peer = await localDiscovery.find(code) {
            request["local"] = ["id": peer.id, "hints": peer.hints]
        }
        let (next, guest) = try await client.connect(request)
        apply(next)
        if guest, let url, var link = URLComponents(string: url) {
            link.path = "/"
            link.fragment = "connect=\(code)"
            if let value = link.url {
                _ = await UIApplication.shared.open(value)
            }
        }
    }

    func changeNetwork(_ value: Bool) {
        guard !sending, state?.requests.isEmpty == true, state?.jobs.isEmpty == true else {
            message = t("busy")
            return
        }
        Task {
            do { apply(try await client.start(share: false, network: value)) }
            catch { show(error) }
        }
    }

    func ensureLanCode(fresh: Bool = false) async -> Bool {
        do {
            if state?.me == nil {
                apply(try await client.call("create", ["name": t("device"), "kind": "phone"]))
            }
            if state?.internet == true,
               let url = OAuthSession.normalizeOrigin(ServiceConfig.shared.activeCenterURL) {
                do {
                    apply(try await client.account(["op": "connectionPeer", "url": url, "fresh": fresh]))
                    return true
                } catch {
                    apply(try await client.call("view"))
                    if state?.invite != nil { return true }
                }
            }
            apply(try await client.call(fresh ? "invite" : "keepInvite"))
            return true
        } catch {
            show(error)
            return false
        }
    }

    func leaveLocalGroup() {
        Task {
            do {
                let next = try await client.call("leaveGroup")
                apply(next)
                activeTab = .home
            } catch {
                show(error)
            }
        }
    }

    func manualRefresh() async {
        if state?.center?.blocked == false {
            do { apply(try await client.account(["op": "list"])) }
            catch { show(error) }
        }
        guard !Task.isCancelled else { return }
        do {
            apply(try await client.call("refresh"))
        } catch {
            show(error)
        }
    }

    func silentRefresh() async {
        let now = Date()
        guard now.timeIntervalSince(lastSilentRefreshAt) >= 3 else { return }
        lastSilentRefreshAt = now
        if let refreshed = try? await client.call("refreshPresence") {
            apply(refreshed)
        }
    }

    func handleActive() {
        backgroundCloseTask?.cancel()
        backgroundCloseTask = nil
        endBackgroundTask()
        guard pollTask == nil else { return }
        if pathMonitor == nil {
            let monitor = NWPathMonitor()
            pathMonitor = monitor
            monitor.pathUpdateHandler = { [weak self, weak monitor] path in
                Task { @MainActor [weak self] in
                    guard let self, let monitor, self.pathMonitor === monitor else { return }
                    let old = self.previousPath
                    self.previousPath = path
                    guard let old, old != path, path.status == .satisfied, self.client.isOpen else { return }
                    _ = try? await self.client.call("resume")
                }
            }
            monitor.start(queue: .main)
        }
        startupError = nil
        pollTask = Task { [weak self] in
            await self?.runForegroundLoop()
        }
    }

    func handleBackground() {
        pathMonitor?.cancel()
        pathMonitor = nil
        previousPath = nil
        pollTask?.cancel()
        pollTask = nil
        reconnecting = false
        guard backgroundCloseTask == nil, client.isOpen else { return }

        endBackgroundTask()
        bgTaskID = UIApplication.shared.beginBackgroundTask(withName: "RuxHopGracePeriod") { [weak self] in
            Task { @MainActor [weak self] in
                await self?.performBackgroundClose()
            }
        }

        backgroundCloseTask = Task { [weak self] in
            do {
                try await Task.sleep(nanoseconds: 22_000_000_000)
                guard !Task.isCancelled else { return }
                await self?.performBackgroundClose()
            } catch {
                // App returned to foreground within the grace period.
            }
        }
    }

    private func performBackgroundClose() async {
        backgroundCloseTask?.cancel()
        backgroundCloseTask = nil
        codeSession &+= 1
        await client.close()
        endBackgroundTask()
    }

    private func endBackgroundTask() {
        if bgTaskID != .invalid {
            UIApplication.shared.endBackgroundTask(bgTaskID)
            bgTaskID = .invalid
        }
    }

    private func runForegroundLoop() async {
        defer {
            if !Task.isCancelled {
                reconnecting = false
                pollTask = nil
            }
        }
        do {
            let previousOnline = state?.devices.filter(\.online).count ?? 0
            let alreadyOpen = client.isOpen
            let coldResume = !alreadyOpen && state != nil
            if coldResume {
                reconnecting = true
            }
            let initial = try await client.start(share: false)
            guard !Task.isCancelled else { return }

            if coldResume && previousOnline > 0 {
                var resolved = initial
                for _ in 0..<4 {
                    if resolved.devices.filter(\.online).count >= previousOnline { break }
                    try await Task.sleep(nanoseconds: 350_000_000)
                    guard !Task.isCancelled else { return }
                    resolved = try await client.call("view")
                }
                reconnecting = false
                apply(resolved)
            } else {
                reconnecting = false
                apply(initial)
                if alreadyOpen { _ = try? await client.call("resume") }
            }

            while !Task.isCancelled {
                try await Task.sleep(nanoseconds: sending || state?.jobs.isEmpty == false ? 300_000_000 : 550_000_000)
                let next = try await client.call("view")
                guard !Task.isCancelled else { return }
                apply(next)
                if let code = next.error {
                    message = ClientFailure(code).localizedDescription
                    _ = try await client.call("dismiss")
                }
            }
        } catch is CancellationError {
        } catch {
            if !Task.isCancelled { show(error) }
        }
    }

    func send(_ urls: [URL], to peer: String, cleanupFolder: URL? = nil) {
        guard !urls.isEmpty, sendingPeers[peer] == nil else {
            if let cleanupFolder { try? FileManager.default.removeItem(at: cleanupFolder) }
            return
        }
        sendingPeers[peer] = (0, urls.count)
        activeTab = .transfers
        Task {
            defer {
                sendingPeers[peer] = nil
                if let cleanupFolder { try? FileManager.default.removeItem(at: cleanupFolder) }
            }
            do {
                let browser = state?.devices.first { $0.id == peer }?.kind == "web"
                try await client.sendFiles(urls, to: peer, browser: browser) { _ in
                    sendingPeers[peer]?.saved += 1
                }
                UIImpactFeedbackGenerator(style: .medium).impactOccurred()
                message = t("done")
            } catch {
                message = t("senderror")
            }
        }
    }
}

struct DeviceHome: View {
    @StateObject private var model = DeviceModel()
    @Environment(\.scenePhase) private var phase

    private var state: DeviceState? { model.state }
    private var pending: Request? { state?.requests.first }

    var body: some View {
        Group {
            if let s = state {
                if s.center?.blocked == true {
                    NavigationStack {
                        Form { AccountEntry(model: model) }
                            .navigationTitle(t("home"))
                            .navigationBarTitleDisplayMode(.inline)
                    }
                } else if s.revoked {
                    NavigationStack {
                        VStack(spacing: 16) {
                            EmptyStateCard(icon: "exclamationmark.shield", title: t("revoked"))
                            Button(t("reset")) { model.run("reset") }
                                .buttonStyle(.borderedProminent)
                        }
                        .padding()
                        .navigationTitle(t("home"))
                        .navigationBarTitleDisplayMode(.inline)
                    }
                } else if let code = s.joining {
                    NavigationStack {
                        VStack(spacing: 18) {
                            ProgressView()
                            Text(t(code.isEmpty ? "connect" : "pairing"))
                                .font(.headline)
                            if !code.isEmpty {
                                Text(code)
                                    .font(.largeTitle.monospacedDigit().bold())
                            }
                        }
                        .padding()
                        .navigationTitle(t("home"))
                        .navigationBarTitleDisplayMode(.inline)
                    }
                } else {
                    mainTabs(s)
                }
            } else {
                StartupScreen(error: model.startupError, retry: model.handleActive)
            }
        }
        .onAppear {
            if phase == .active { model.handleActive() }
        }
        .onChange(of: phase) { nextPhase in
            if nextPhase == .active { model.handleActive() }
            else if nextPhase == .background { model.handleBackground() }
        }
        .onChange(of: model.activeTab) { tab in
            if tab == .clipboard {
                model.clipboardUnread = 0
            } else if tab == .devices {
                Task { await model.silentRefresh() }
            }
        }
        .alert(
            t(pending?.file == nil ? "compare" : "incoming"),
            isPresented: Binding(get: { pending != nil }, set: { _ in }),
            presenting: pending
        ) { r in
            Button(t("decline"), role: .cancel) { model.run("answer", ["id": r.id, "yes": false]) }
            Button(t(r.file == nil ? "approve" : "receive")) { model.run("answer", ["id": r.id, "yes": true]) }
        } message: { r in
            Text([
                r.name,
                r.kind == "web" ? t("guest") : nil,
                r.code,
                r.file,
                r.size.map { ByteCountFormatter.string(fromByteCount: $0, countStyle: .file) }
            ].compactMap { $0 }.joined(separator: "\n"))
        }
        .overlay(alignment: .top) {
            if let text = model.message, !text.isEmpty {
                TopToastBanner(text: text) {
                    withAnimation(.spring(response: 0.28, dampingFraction: 0.86)) {
                        model.message = nil
                    }
                }
                .padding(.top, 8)
                .padding(.horizontal, 16)
                .transition(.move(edge: .top).combined(with: .opacity))
            }
        }
        .animation(.spring(response: 0.3, dampingFraction: 0.86), value: model.message)
        .task(id: model.toastSeq) {
            guard model.message != nil else { return }
            try? await Task.sleep(nanoseconds: 2_200_000_000)
            guard !Task.isCancelled else { return }
            withAnimation(.easeOut(duration: 0.2)) {
                model.message = nil
            }
        }
    }

    private func mainTabs(_ s: DeviceState) -> some View {
        TabView(selection: $model.activeTab) {
            ConnectScreen(model: model, state: s)
                .id(model.codeSession)
                .tabItem {
                    Label(t("tabConnect"), systemImage: "house")
                }
                .tag(MainTab.home)

            DevicesScreen(model: model, state: s)
                .tabItem {
                    Label(t("tabDevices"), systemImage: "laptopcomputer.and.iphone")
                }
                .tag(MainTab.devices)

            ClipboardScreen(model: model)
                .tabItem {
                    Label(t("tabClipboard"), systemImage: "doc.on.clipboard")
                }
                .badge(model.clipboardUnread)
                .tag(MainTab.clipboard)

            TransfersScreen(model: model, state: s)
                .tabItem {
                    Label(t("tabTransfers"), systemImage: "arrow.left.arrow.right")
                }
                .badge(s.jobs.count)
                .tag(MainTab.transfers)

            SettingsScreen(model: model)
                .tabItem {
                    Label(t("tabSettings"), systemImage: "gearshape")
                }
                .tag(MainTab.settings)
        }
    }
}

private struct TopToastBanner: View {
    let text: String
    let dismiss: () -> Void
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        Text(text)
            .font(.subheadline.weight(.medium))
            .foregroundStyle(colorScheme == .dark ? Color.black : Color.white)
            .multilineTextAlignment(.center)
            .lineLimit(3)
            .padding(.horizontal, 16)
            .padding(.vertical, 9)
            .background(
                (colorScheme == .dark ? Color(white: 0.95) : Color(white: 0.11)),
                in: Capsule()
            )
            .shadow(color: .black.opacity(colorScheme == .dark ? 0.35 : 0.18), radius: 14, y: 6)
            .contentShape(Capsule())
            .onTapGesture(perform: dismiss)
            .gesture(
                DragGesture(minimumDistance: 10)
                    .onEnded { value in
                        if value.translation.height < -10 { dismiss() }
                    }
            )
            .accessibilityAddTraits(.isStaticText)
    }
}
