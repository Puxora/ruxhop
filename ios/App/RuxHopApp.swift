import SwiftUI
import UIKit

enum MainTab: Hashable {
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
    @Published var state: DeviceState?
    @Published var message: String?
    @Published var sending = false
    @Published var reconnecting = false
    @Published var activeTab: MainTab = .devices
    @Published var clipboardUnread = 0
    @Published var choseLocalMode = false

    private var lastClipboardSeq: UInt64?
    private var seenIncomingJobIDs: Set<String> = []
    private var initializedJobs = false
    private var pollTask: Task<Void, Never>?
    private var backgroundCloseTask: Task<Void, Never>?
    private var bgTaskID: UIBackgroundTaskIdentifier = .invalid
    private var lastSilentRefreshAt: Date = .distantPast

    func show(_ error: Error) {
        message = (error as? ClientFailure)?.localizedDescription ?? t("failed")
    }

    private func apply(_ next: DeviceState) {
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
        if state?.center != nil && next.center == nil {
            choseLocalMode = false
        }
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

    func startLocalOnly() {
        choseLocalMode = true
        Task {
            do {
                if state?.internet == true {
                    apply(try await client.start(share: false, network: false))
                }
                if state?.me == nil {
                    apply(try await client.call("create", ["name": t("device"), "kind": "phone"]))
                }
            } catch {
                show(error)
            }
        }
    }

    func leaveLocalGroup() {
        Task {
            do {
                let next = try await client.call("leaveGroup")
                choseLocalMode = false
                apply(next)
            } catch {
                show(error)
            }
        }
    }

    func manualRefresh() async {
        if state?.center != nil {
            do { apply(try await client.account(["op": "list"])) }
            catch { show(error) }
        }
        do {
            apply(try await client.call("refresh"))
            try? await Task.sleep(nanoseconds: 900_000_000)
            guard !Task.isCancelled else { return }
            apply(try await client.call("view"))
        } catch {
            show(error)
        }
    }

    func silentRefresh() async {
        let now = Date()
        guard now.timeIntervalSince(lastSilentRefreshAt) >= 3 else { return }
        lastSilentRefreshAt = now
        if state?.center != nil, let updated = try? await client.account(["op": "list"]) {
            apply(updated)
        }
        if let refreshed = try? await client.call("refresh") {
            apply(refreshed)
        }
    }

    func handleActive() {
        backgroundCloseTask?.cancel()
        backgroundCloseTask = nil
        endBackgroundTask()
        guard pollTask == nil else { return }
        pollTask = Task { [weak self] in
            await self?.runForegroundLoop()
        }
    }

    func handleBackground() {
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
            reconnecting = false
            pollTask = nil
        }
        do {
            let previousOnline = state?.devices.filter(\.online).count ?? 0
            let coldResume = !client.isOpen && state != nil
            if coldResume {
                reconnecting = true
            }
            let initial = try await client.start(share: false)
            guard !Task.isCancelled else { return }

            if coldResume && previousOnline > 0 {
                _ = try? await client.call("refresh")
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
                _ = try? await client.call("refresh")
            }

            while !Task.isCancelled {
                try await Task.sleep(nanoseconds: 800_000_000)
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
        guard !sending, !urls.isEmpty else {
            if let cleanupFolder { try? FileManager.default.removeItem(at: cleanupFolder) }
            return
        }
        sending = true
        activeTab = .transfers
        Task {
            defer {
                sending = false
                if let cleanupFolder { try? FileManager.default.removeItem(at: cleanupFolder) }
            }
            do {
                let batch = FileBatch(urls)
                for (index, file) in urls.enumerated() {
                    try await client.send(file, to: peer, batch: batch.info(index))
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
                } else if shouldShowRootLogin(s) {
                    NavigationStack {
                        CenterLogin(model: model, isRootPage: true) {
                            model.startLocalOnly()
                        }
                    }
                } else {
                    mainTabs(s)
                }
            } else {
                VStack(spacing: 14) {
                    ProgressView()
                    Button(t("retry")) { model.handleActive() }
                        .buttonStyle(.bordered)
                }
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
        .sheet(item: Binding(get: { state?.invite }, set: { if $0 == nil { model.run("cancelInvite") } })) { item in
            InviteCard(invite: item)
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
        .alert(
            t("alert"),
            isPresented: Binding(get: { model.message != nil }, set: { if !$0 { model.message = nil } })
        ) {
            Button(t("close"), role: .cancel) { model.message = nil }
        } message: {
            Text(model.message ?? "")
        }
    }

    private func shouldShowRootLogin(_ s: DeviceState) -> Bool {
        if s.me == nil { return true }
        return s.center == nil && s.devices.isEmpty && !model.choseLocalMode
    }

    private func mainTabs(_ s: DeviceState) -> some View {
        TabView(selection: $model.activeTab) {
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
