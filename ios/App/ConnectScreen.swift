import SwiftUI
import CoreImage.CIFilterBuiltins

struct ConnectScreen: View {
    private static let qrContext = CIContext()

    @ObservedObject var model: DeviceModel
    let state: DeviceState
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.colorScheme) private var colorScheme

    @State private var partnerCode = ""
    @State private var scanning = false
    @State private var connecting = false
    @State private var loadingCode = false
    @State private var requestingCode = false
    @State private var copied = false
    @State private var grantInvite: Invite?
    @State private var codeError: String?
    @State private var retryAttempt = 0
    @State private var retryDelay: UInt64 = 0
    @State private var cachedQRTicket = ""
    @State private var cachedQRImage: UIImage?

    private var isLoggedIn: Bool { state.center != nil }
    private var activeInvite: Invite? { isLoggedIn ? grantInvite : state.invite }

    private var displayCode: String {
        ServiceConfig.formatConnectionCode(activeInvite?.code ?? "")
    }

    private var copyPayload: String {
        activeInvite?.code ?? ""
    }

    private var canSubmitCode: Bool {
        !partnerCode.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && !connecting
    }

    private var subtleBorderColor: Color {
        Color.primary.opacity(colorScheme == .dark ? 0.10 : 0.06)
    }

    var body: some View {
        NavigationStack {
            GeometryReader { geometry in
                ScrollView {
                    VStack(spacing: 0) {
                        headerRow

                        Spacer(minLength: 24)

                        codeHeroSection

                        Spacer(minLength: 28)

                        VStack(spacing: 12) {
                            connectActionRow

                            if state.center == nil {
                                signInCardRow
                            }
                        }
                    }
                    .padding(.horizontal, 20)
                    .padding(.top, 14)
                    .padding(.bottom, 22)
                    .frame(maxWidth: .infinity, minHeight: geometry.size.height)
                }
                .scrollIndicators(.hidden)
                .scrollDismissesKeyboard(.interactively)
            }
            .background {
                ZStack {
                    Color(.systemGroupedBackground)
                    RadialGradient(
                        colors: [
                            Color.accentColor.opacity(colorScheme == .dark ? 0.09 : 0.045),
                            .clear
                        ],
                        center: UnitPoint(x: 0.5, y: 0.36),
                        startRadius: 16,
                        endRadius: 250
                    )
                }
                .ignoresSafeArea()
            }
            .toolbar(.hidden, for: .navigationBar)
            .task(id: "\(state.center?.url ?? "")|\(state.center?.account ?? "")|\(state.invite?.qrPayload ?? "")") {
                updateCachedQR(for: activeInvite?.qrPayload)
                await ensureCodeReady()
            }
            .task(id: "\(isLoggedIn)|\(grantInvite?.until ?? 0)|\(scenePhase == .active)") {
                guard scenePhase == .active else { return }
                await runKeepAliveLoop()
            }
            .task(id: "\(retryAttempt)|\(scenePhase == .active)|\(model.activeTab == .home)") {
                guard retryAttempt > 0, scenePhase == .active, model.activeTab == .home else { return }
                try? await Task.sleep(nanoseconds: retryDelay * 1_000_000)
                guard !Task.isCancelled, retryAttempt > 0 else { return }
                await regenerateCode(fresh: true, silent: false)
            }
            .onChange(of: state.center?.disconnected) { disconnected in
                guard disconnected == false, retryAttempt > 0, model.activeTab == .home, scenePhase == .active else { return }
                Task { await refreshOnReturn() }
            }
            .onChange(of: grantInvite?.ticket ?? "") { ticket in
                updateCachedQR(for: ticket.isEmpty ? activeInvite?.ticket : ticket)
            }
            .onChange(of: scenePhase) { nextPhase in
                guard nextPhase == .active else { return }
                Task { await refreshOnReturn() }
            }
            .task(id: copied) {
                guard copied else { return }
                try? await Task.sleep(nanoseconds: 1_500_000_000)
                if !Task.isCancelled { copied = false }
            }
            .sheet(isPresented: $scanning) {
                ScannerScreen(anyCode: true) { scanned in
                    scanning = false
                    if let scanned {
                        Task { await submitCode(scanned) }
                    } else {
                        model.message = t("camera")
                    }
                }
            }
        }
    }

    private var headerRow: some View {
        HStack(alignment: .center, spacing: 12) {
            Text(t("connectHeading"))
                .font(.system(size: 28, weight: .bold))
                .foregroundStyle(.primary)

            Spacer(minLength: 8)

            Button {
                Task { await regenerateCode(fresh: true, silent: false) }
            } label: {
                Group {
                    if loadingCode {
                        ProgressView()
                            .controlSize(.small)
                    } else {
                        Image(systemName: "arrow.clockwise")
                            .font(.system(size: 17, weight: .medium))
                    }
                }
                .foregroundStyle(.secondary)
                .frame(width: 40, height: 40)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(loadingCode)
            .accessibilityLabel(t("refreshCode"))
        }
    }

    private var codeHeroSection: some View {
        VStack(spacing: 24) {
            if let codeError, displayCode.isEmpty {
                VStack(spacing: 14) {
                    Image(systemName: "exclamationmark.triangle")
                        .font(.system(size: 26, weight: .medium))
                        .foregroundStyle(.orange)
                    Text(codeError)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .multilineTextAlignment(.center)
                    Button(t("retry")) {
                        Task { await regenerateCode(fresh: true, silent: false) }
                    }
                    .buttonStyle(.borderedProminent)
                    .controlSize(.small)
                }
                .frame(maxWidth: .infinity)
                .frame(minHeight: 236)
            } else if !displayCode.isEmpty {
                if let qr = cachedQRImage {
                    ZStack {
                        Image(uiImage: qr)
                            .interpolation(.none)
                            .resizable()
                            .scaledToFit()
                            .frame(width: 184, height: 184)

                        Image("BrandMark")
                            .resizable()
                            .scaledToFit()
                            .frame(width: 34, height: 34)
                            .padding(3)
                            .background(Color.white, in: RoundedRectangle(cornerRadius: 9, style: .continuous))
                    }
                    .padding(14)
                    .background(
                        Color.white,
                        in: RoundedRectangle(cornerRadius: 22, style: .continuous)
                    )
                    .shadow(color: .black.opacity(colorScheme == .dark ? 0.28 : 0.08), radius: 18, y: 6)
                }

                // Dead-center the pairing code along the QR vertical axis while keeping
                // the borderless copy icon comfortably anchored on the right.
                HStack(spacing: 6) {
                    Color.clear
                        .frame(width: 36, height: 36)

                    Button {
                        copyCurrentCode()
                    } label: {
                        Text(displayCode)
                            .font(.system(size: 30, weight: .semibold, design: .monospaced))
                            .tracking(2.5)
                            .foregroundStyle(.primary)
                            .lineLimit(1)
                            .minimumScaleFactor(0.72)
                    }
                    .buttonStyle(.plain)

                    Button {
                        copyCurrentCode()
                    } label: {
                        Image(systemName: copied ? "checkmark" : "doc.on.doc")
                            .font(.system(size: 16, weight: .medium))
                            .foregroundStyle(copied ? Color.green : Color.secondary)
                            .frame(width: 36, height: 36)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(t("copy"))
                }
            } else {
                ProgressView()
                    .frame(maxWidth: .infinity)
                    .frame(minHeight: 236)
            }
        }
        .frame(maxWidth: .infinity)
    }

    private var connectActionRow: some View {
        HStack(spacing: 10) {
            HStack(spacing: 10) {
                Image(systemName: "link")
                    .font(.system(size: 15, weight: .medium))
                    .foregroundStyle(.secondary)

                TextField(t("connectPlaceholder"), text: $partnerCode)
                    .keyboardType(.numberPad)
                    .font(.body)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .submitLabel(.go)
                    .disabled(connecting)
                    .onSubmit {
                        if canSubmitCode {
                            let value = partnerCode
                            partnerCode = ""
                            Task { await submitCode(value) }
                        }
                    }

                Button {
                    let value = partnerCode
                    partnerCode = ""
                    Task { await submitCode(value) }
                } label: {
                    Group {
                        if connecting {
                            ProgressView()
                                .tint(.white)
                                .controlSize(.small)
                        } else {
                            Image(systemName: "arrow.right")
                                .font(.system(size: 14, weight: .semibold))
                        }
                    }
                    .foregroundStyle(canSubmitCode ? Color.white : Color(.tertiaryLabel))
                    .frame(width: 36, height: 36)
                    .background(
                        canSubmitCode ? Color.accentColor : Color(.tertiarySystemFill),
                        in: Circle()
                    )
                }
                .buttonStyle(.plain)
                .disabled(!canSubmitCode)
                .accessibilityLabel(t("connectAction"))
            }
            .padding(.leading, 16)
            .padding(.trailing, 8)
            .frame(height: 52)
            .background(
                Color(.secondarySystemGroupedBackground),
                in: RoundedRectangle(cornerRadius: 18, style: .continuous)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 18, style: .continuous)
                    .strokeBorder(subtleBorderColor, lineWidth: 0.75)
            )

            Button {
                scanning = true
            } label: {
                Image(systemName: "qrcode.viewfinder")
                    .font(.system(size: 19, weight: .medium))
                    .foregroundStyle(.primary)
                    .frame(width: 52, height: 52)
                    .background(
                        Color(.secondarySystemGroupedBackground),
                        in: RoundedRectangle(cornerRadius: 18, style: .continuous)
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 18, style: .continuous)
                            .strokeBorder(subtleBorderColor, lineWidth: 0.75)
                    )
            }
            .buttonStyle(.plain)
            .accessibilityLabel(t("scan"))
        }
    }

    private var signInCardRow: some View {
        NavigationLink {
            CenterLogin(model: model)
        } label: {
            HStack(spacing: 12) {
                Image(systemName: "cloud.fill")
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(Color.accentColor)
                    .frame(width: 34, height: 34)
                    .background(
                        Color.accentColor.opacity(0.14),
                        in: RoundedRectangle(cornerRadius: 10, style: .continuous)
                    )

                Text(t("signIn"))
                    .font(.body.weight(.medium))
                    .foregroundStyle(.primary)

                Spacer(minLength: 8)

                Image(systemName: "chevron.right")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(Color(.tertiaryLabel))
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 13)
            .background(
                Color(.secondarySystemGroupedBackground),
                in: RoundedRectangle(cornerRadius: 18, style: .continuous)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 18, style: .continuous)
                    .strokeBorder(subtleBorderColor, lineWidth: 0.75)
            )
        }
        .buttonStyle(.plain)
    }

    private func updateCachedQR(for ticket: String?) {
        let value = ticket ?? ""
        guard value != cachedQRTicket else { return }
        cachedQRTicket = value
        guard !value.isEmpty else {
            cachedQRImage = nil
            return
        }
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(value.utf8)
        filter.correctionLevel = "H"
        if let output = filter.outputImage,
           let cg = Self.qrContext.createCGImage(output, from: output.extent) {
            cachedQRImage = UIImage(cgImage: cg)
        } else {
            cachedQRImage = nil
        }
    }

    private func ensureCodeReady() async {
        if isLoggedIn {
            if grantInvite == nil && retryAttempt == 0 {
                await regenerateCode(fresh: true, silent: false)
            }
        } else {
            grantInvite = nil
            if state.invite == nil && codeError == nil {
                await regenerateCode(fresh: false, silent: false)
            }
        }
    }

    private func runKeepAliveLoop() async {
        if isLoggedIn {
            guard let until = grantInvite?.until else { return }
            let nowSec = Int(Date().timeIntervalSince1970)
            let waitSecs = max(5, Int(until) - nowSec - 10)
            try? await Task.sleep(nanoseconds: UInt64(waitSecs) * 1_000_000_000)
            guard !Task.isCancelled, isLoggedIn else { return }
            await regenerateCode(fresh: true, silent: true)
            return
        }

        while !Task.isCancelled {
            try? await Task.sleep(nanoseconds: 120_000_000_000)
            guard !Task.isCancelled, !isLoggedIn else { break }
            await regenerateCode(fresh: false, silent: true)
        }
    }

    private func refreshOnReturn() async {
        if isLoggedIn {
            let nowSec = Int(Date().timeIntervalSince1970)
            if let until = grantInvite?.until, Int(until) > nowSec + 10 {
                return
            }
            await regenerateCode(fresh: true, silent: grantInvite != nil)
        } else {
            await regenerateCode(fresh: false, silent: state.invite != nil)
        }
    }

    private func regenerateCode(fresh: Bool, silent: Bool) async {
        guard !requestingCode else { return }
        requestingCode = true
        if !silent {
            loadingCode = true
            codeError = nil
        }
        defer {
            requestingCode = false
            if !silent { loadingCode = false }
        }

        if isLoggedIn {
            let session = model.codeSession
            do {
                let next = try await model.client.grant()
                guard model.codeSession == session else { return }
                grantInvite = next
                retryAttempt = 0
                codeError = nil
                updateCachedQR(for: next.ticket)
            } catch {
                guard model.codeSession == session else { return }
                grantInvite = nil
                updateCachedQR(for: nil)
                let failure = error as? ClientFailure
                codeError = failure?.localizedDescription ?? t("failed")
                switch failure?.code {
                case "centerOffline", "centerConnect", "centerTimeout", "busy":
                    retryDelay = 1_500 << min(retryAttempt, 3)
                    retryAttempt += 1
                case "rate":
                    retryDelay = 30_000
                    retryAttempt += 1
                default:
                    retryAttempt = 0
                }
            }
        } else {
            let ok = await model.ensureLanCode(fresh: fresh)
            if ok {
                codeError = nil
            } else if !silent || state.invite == nil {
                codeError = t("failed")
            }
        }
    }

    private func copyCurrentCode() {
        guard !copyPayload.isEmpty else { return }
        UIPasteboard.general.setItems(
            [["public.utf8-plain-text": copyPayload]],
            options: [.localOnly: true, .expirationDate: Date().addingTimeInterval(300)]
        )
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        copied = true
    }

    private func submitCode(_ raw: String) async {
        guard !connecting else { return }
        guard let parsed = ServiceConfig.parseConnectionCode(raw) else {
            model.message = t("inviteError")
            return
        }

        if let center = model.state?.center {
            switch parsed {
            case .grant, .short:
                if center.blocked { break }
                model.message = t("alreadyBound")
                return
            default:
                model.message = t("alreadyBound")
                return
            }
        }

        connecting = true
        defer { connecting = false }

        let deviceName = {
            let existing = state.me?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            return existing.isEmpty ? t("device") : existing
        }()

        switch parsed {
        case .short(let code, let origin):
            do { try await model.joinConnection(code: code, origin: origin) }
            catch { model.show(error) }

        case .grant(let url, let token):
            do {
                try await model.redeemGrant(url: url, token: token)
            } catch {
                model.show(error)
            }

        case .lan(let code):
            model.run("join", ["name": deviceName, "kind": "phone", "ticket": code])

        case .ticket(let ticket):
            model.run("join", ["name": deviceName, "kind": "phone", "ticket": ticket])
        }
    }
}
