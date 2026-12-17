import SwiftUI
import CoreImage.CIFilterBuiltins
import Combine

struct ConnectScreen: View {
    @ObservedObject var model: DeviceModel
    let state: DeviceState

    @State private var partnerCode = ""
    @State private var scanning = false
    @State private var connecting = false
    @State private var loadingCode = false
    @State private var copied = false
    @State private var grantInvite: Invite?
    @State private var codeError: String?
    @State private var nowSec = UInt64(Date().timeIntervalSince1970)

    private let ticker = Timer.publish(every: 1, on: .main, in: .common).autoconnect()
    private var isLoggedIn: Bool { state.center != nil }
    private var activeInvite: Invite? { isLoggedIn ? grantInvite : state.invite }

    private var secondsLeft: Int {
        guard let until = activeInvite?.until, until > nowSec else { return 0 }
        return Int(until - nowSec)
    }

    private var countdownText: String {
        guard secondsLeft > 0 else { return "" }
        return String(format: "%02d:%02d", secondsLeft / 60, secondsLeft % 60)
    }

    private var displayCode: String {
        if isLoggedIn {
            if let token = grantInvite?.code, !token.isEmpty {
                return ServiceConfig.formatGrantPreview(token)
            }
            return ""
        }
        if let code = state.invite?.code, !code.isEmpty {
            return ServiceConfig.formatLanCode(code)
        }
        return ""
    }

    private var copyPayload: String {
        if isLoggedIn { return grantInvite?.ticket ?? "" }
        return state.invite?.code ?? state.invite?.ticket ?? ""
    }

    private var qrImage: UIImage? {
        guard let ticket = activeInvite?.ticket, !ticket.isEmpty else { return nil }
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(ticket.utf8)
        filter.correctionLevel = "M"
        guard let output = filter.outputImage,
              let cg = CIContext().createCGImage(output, from: output.extent) else { return nil }
        return UIImage(cgImage: cg)
    }

    private var canSubmitCode: Bool {
        !partnerCode.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && !connecting
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 18) {
                    codeBentoCard

                    unifiedCodeInput

                    if state.center == nil {
                        NavigationLink {
                            CenterLogin(model: model)
                        } label: {
                            HStack(spacing: 8) {
                                Image(systemName: "cloud")
                                    .font(.subheadline.weight(.semibold))
                                Text(t("signIn"))
                                    .font(.subheadline.weight(.medium))
                            }
                            .foregroundStyle(.secondary)
                            .padding(.horizontal, 16)
                            .padding(.vertical, 10)
                            .background(Color(.secondarySystemGroupedBackground), in: Capsule())
                        }
                        .padding(.top, 8)
                    }
                }
                .padding(.horizontal, 18)
                .padding(.top, 14)
                .padding(.bottom, 28)
            }
            .background(Color(.systemGroupedBackground).ignoresSafeArea())
            .scrollIndicators(.hidden)
            .scrollDismissesKeyboard(.interactively)
            .navigationTitle(t("connectHeading"))
            .navigationBarTitleDisplayMode(.large)
            .toolbar {
                ToolbarItem(placement: .navigationBarTrailing) {
                    HStack(spacing: 8) {
                        if !countdownText.isEmpty {
                            Text(countdownText)
                                .font(.caption.monospacedDigit())
                                .foregroundStyle(.secondary)
                        }
                        Button {
                            Task { await regenerateCode() }
                        } label: {
                            if loadingCode {
                                ProgressView()
                                    .controlSize(.small)
                            } else {
                                Image(systemName: "arrow.clockwise")
                            }
                        }
                        .disabled(loadingCode)
                        .accessibilityLabel(t("refreshCode"))
                    }
                }
            }
            .onReceive(ticker) { date in
                nowSec = UInt64(date.timeIntervalSince1970)
            }
            .task(id: "\(state.center?.url ?? "")|\(state.center?.account ?? "")|\(state.invite?.ticket ?? "")") {
                await ensureInitialCode()
            }
            .onChange(of: secondsLeft) { remaining in
                if remaining == 0 {
                    Task { await regenerateCode() }
                }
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

    private var codeBentoCard: some View {
        HStack(alignment: .center, spacing: 18) {
            VStack(alignment: .leading, spacing: 10) {
                if let codeError {
                    Text(codeError)
                        .font(.subheadline)
                        .foregroundStyle(.red)
                } else if !displayCode.isEmpty {
                    HStack(spacing: 8) {
                        Button {
                            copyCurrentCode()
                        } label: {
                            Text(displayCode)
                                .font(.system(size: 28, weight: .semibold, design: .monospaced))
                                .tracking(1.5)
                                .foregroundStyle(.primary)
                                .lineLimit(1)
                                .minimumScaleFactor(0.75)
                        }
                        .buttonStyle(.plain)

                        Button {
                            copyCurrentCode()
                        } label: {
                            Image(systemName: copied ? "checkmark" : "doc.on.doc")
                                .font(.system(size: 15, weight: .medium))
                                .foregroundStyle(copied ? Color.green : Color.secondary)
                                .frame(width: 32, height: 32)
                                .background(Color(.tertiarySystemFill), in: Circle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(t("copy"))
                    }
                } else {
                    ProgressView()
                        .frame(height: 36)
                }
            }

            Spacer(minLength: 4)

            if let qr = qrImage {
                Image(uiImage: qr)
                    .interpolation(.none)
                    .resizable()
                    .scaledToFit()
                    .frame(width: 96, height: 96)
                    .padding(8)
                    .background(Color.white, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .shadow(color: .black.opacity(0.06), radius: 6, y: 2)
            }
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 22)
        .background(Color(.secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 20, style: .continuous))
    }

    private var unifiedCodeInput: some View {
        HStack(spacing: 10) {
            Image(systemName: "link")
                .font(.system(size: 15, weight: .medium))
                .foregroundStyle(.secondary)

            TextField(t("connectPlaceholder"), text: $partnerCode)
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
                scanning = true
            } label: {
                Image(systemName: "qrcode.viewfinder")
                    .font(.system(size: 17, weight: .medium))
                    .foregroundStyle(.secondary)
                    .frame(width: 32, height: 32)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(t("scan"))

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
                .foregroundStyle(canSubmitCode ? Color.white : Color.secondary)
                .frame(width: 34, height: 34)
                .background(
                    canSubmitCode ? Color.primary : Color(.tertiarySystemFill),
                    in: Circle()
                )
            }
            .buttonStyle(.plain)
            .disabled(!canSubmitCode)
            .accessibilityLabel(t("connectAction"))
        }
        .padding(.leading, 16)
        .padding(.trailing, 8)
        .padding(.vertical, 8)
        .background(Color(.secondarySystemGroupedBackground), in: Capsule())
    }

    private func ensureInitialCode() async {
        if isLoggedIn {
            if grantInvite == nil || secondsLeft == 0 {
                await regenerateCode()
            }
        } else if state.invite == nil || secondsLeft == 0 {
            await regenerateCode()
        }
    }

    private func regenerateCode() async {
        guard !loadingCode else { return }
        loadingCode = true
        codeError = nil
        defer { loadingCode = false }

        if isLoggedIn {
            do {
                grantInvite = try await model.client.grant()
            } catch {
                codeError = (error as? ClientFailure)?.localizedDescription ?? t("failed")
            }
        } else {
            let ok = await model.ensureLanCode()
            if !ok {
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

        if state.center != nil {
            model.message = t("alreadyBound")
            return
        }

        connecting = true
        defer { connecting = false }

        let deviceName = {
            let existing = state.me?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            return existing.isEmpty ? t("device") : existing
        }()

        switch parsed {
        case .grant(let url, let token):
            do {
                let next = try await model.client.account([
                    "op": "redeem",
                    "url": url,
                    "token": token,
                    "name": deviceName,
                    "remember": true,
                ])
                ServiceConfig.shared.syncFromActiveCenter(url)
                model.applyExternal(next)
                model.activeTab = .devices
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
