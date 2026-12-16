import SwiftUI
import UIKit

struct CenterLogin: View {
    @ObservedObject var model: DeviceModel
    var isRootPage: Bool = false
    var onLocalOnly: (() -> Void)? = nil

    @Environment(\.dismiss) private var dismiss
    @AppStorage("lastCenterURL") private var lastURL = ""
    @State private var site = ""
    @State private var user = ""
    @State private var password = ""
    @State private var code = ""
    @State private var byCode = false
    @State private var scan = false
    @State private var pending = false
    @State private var oauthLoadingProvider: OAuthProvider?
    @State private var probedProviders: [OAuthProvider]?
    @State private var error: String?

    private var displayedProviders: [OAuthProvider] {
        if let probed = probedProviders {
            return probed
        }
        return OAuthProvider.allCases
    }

    private var resolvedDeviceName: String {
        let existing = model.state?.me?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return existing.isEmpty ? t("device") : existing
    }

    private var canSubmitPrimary: Bool {
        if pending { return false }
        if byCode {
            return !code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        }
        return !site.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            && !user.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            && !password.isEmpty
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 20) {
                    Spacer(minLength: isRootPage ? 24 : 8)

                    VStack(spacing: 18) {
                        VStack(spacing: 10) {
                            Image("BrandMark")
                                .resizable()
                                .scaledToFill()
                                .frame(width: 54, height: 54)
                                .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                                .shadow(color: Color.accentColor.opacity(0.24), radius: 10, y: 4)

                            Text(t(byCode ? "codeLoginTitle" : "signIn"))
                                .font(.title3.weight(.bold))
                                .foregroundStyle(.primary)
                        }
                        .padding(.top, 4)

                        if byCode {
                            codeLoginContent
                        } else {
                            passwordLoginContent
                        }

                        if let error {
                            HStack(spacing: 8) {
                                Image(systemName: "exclamationmark.triangle.fill")
                                    .font(.footnote)
                                Text(error)
                                    .font(.footnote)
                                    .multilineTextAlignment(.leading)
                                Spacer(minLength: 0)
                            }
                            .foregroundStyle(.red)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 10)
                            .background(Color.red.opacity(0.1), in: RoundedRectangle(cornerRadius: 11, style: .continuous))
                        }

                        Button(action: login) {
                            HStack(spacing: 8) {
                                if pending && oauthLoadingProvider == nil {
                                    ProgressView()
                                        .tint(.white)
                                } else {
                                    Image(systemName: byCode ? "qrcode" : "lock.fill")
                                        .font(.subheadline.weight(.semibold))
                                    Text(t("signIn"))
                                        .font(.body.weight(.semibold))
                                }
                            }
                            .frame(maxWidth: .infinity)
                            .frame(height: 48)
                            .foregroundStyle(.white)
                            .background(Color.accentColor, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                        }
                        .buttonStyle(.plain)
                        .disabled(!canSubmitPrimary)
                        .opacity(canSubmitPrimary ? 1 : 0.45)

                        if !byCode && !displayedProviders.isEmpty {
                            oauthDividerAndButtons
                        }
                    }
                    .padding(22)
                    .background(
                        Color(.secondarySystemGroupedBackground),
                        in: RoundedRectangle(cornerRadius: 24, style: .continuous)
                    )
                    .overlay {
                        RoundedRectangle(cornerRadius: 24, style: .continuous)
                            .stroke(Color.primary.opacity(0.08), lineWidth: 1)
                    }

                    footerLinks

                    Spacer(minLength: 20)
                }
                .frame(maxWidth: 420)
                .padding(.horizontal, 20)
                .frame(maxWidth: .infinity)
            }
            .scrollIndicators(.hidden)
            .scrollDismissesKeyboard(.interactively)
            .background(Color(.systemGroupedBackground).ignoresSafeArea())
            .disabled(pending)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                if !isRootPage {
                    ToolbarItem(placement: .cancellationAction) {
                        Button(t("cancel")) { dismiss() }
                            .disabled(pending)
                    }
                }
            }
            .toolbar(isRootPage ? .hidden : .visible, for: .navigationBar)
            .interactiveDismissDisabled(pending)
            .onAppear {
                if site.isEmpty { site = model.state?.center?.url ?? lastURL }
            }
            .task(id: site) {
                let raw = site.trimmingCharacters(in: .whitespacesAndNewlines)
                guard !raw.isEmpty else {
                    probedProviders = nil
                    return
                }
                guard let origin = OAuthSession.normalizeOrigin(raw) else { return }
                if origin.lowercased().hasPrefix("http://") {
                    probedProviders = []
                    return
                }
                try? await Task.sleep(nanoseconds: 350_000_000)
                guard !Task.isCancelled else { return }
                let options = await OAuthSession.fetchOptions(origin: origin)
                guard !Task.isCancelled else { return }
                probedProviders = options
            }
            .sheet(isPresented: $scan) {
                ScannerScreen(account: true) { result in
                    scan = false
                    if let result { code = result } else { error = t("grantCamera") }
                }
            }
        }
    }

    @ViewBuilder
    private var passwordLoginContent: some View {
        VStack(spacing: 14) {
            VStack(alignment: .leading, spacing: 6) {
                Text(t("server"))
                    .font(.caption.weight(.medium))
                    .foregroundStyle(.secondary)
                TextField("https://center.example.com", text: $site)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .keyboardType(.URL)
                    .modifier(LoginInputModifier())
            }

            VStack(alignment: .leading, spacing: 6) {
                Text(t("account"))
                    .font(.caption.weight(.medium))
                    .foregroundStyle(.secondary)
                TextField("", text: $user)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .textContentType(.username)
                    .modifier(LoginInputModifier())
            }

            VStack(alignment: .leading, spacing: 6) {
                Text(t("password"))
                    .font(.caption.weight(.medium))
                    .foregroundStyle(.secondary)
                SecureField("", text: $password)
                    .textContentType(.password)
                    .modifier(LoginInputModifier())
            }
        }
    }

    @ViewBuilder
    private var codeLoginContent: some View {
        VStack(spacing: 14) {
            Button {
                scan = true
            } label: {
                HStack(spacing: 8) {
                    Image(systemName: "qrcode.viewfinder")
                        .font(.body.weight(.semibold))
                    Text(t("scanAccount"))
                        .font(.subheadline.weight(.semibold))
                }
                .frame(maxWidth: .infinity)
                .frame(height: 46)
                .foregroundStyle(Color.accentColor)
                .background(Color.accentColor.opacity(0.12), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            }
            .buttonStyle(.plain)

            VStack(alignment: .leading, spacing: 6) {
                Text(t("codeLogin"))
                    .font(.caption.weight(.medium))
                    .foregroundStyle(.secondary)
                TextField(t("pasteGrant"), text: $code)
                    .autocorrectionDisabled()
                    .textInputAutocapitalization(.never)
                    .modifier(LoginInputModifier())
            }

            if let grant = parseCode() {
                HStack(spacing: 6) {
                    Image(systemName: "checkmark.circle.fill")
                        .font(.caption)
                        .foregroundStyle(.green)
                    Text(grant[0])
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .textSelection(.enabled)
                    Spacer(minLength: 0)
                }
            }
        }
    }

    @ViewBuilder
    private var oauthDividerAndButtons: some View {
        VStack(spacing: 14) {
            HStack(spacing: 10) {
                Rectangle()
                    .fill(Color.primary.opacity(0.08))
                    .frame(height: 1)
                Text(t("orUseThirdParty"))
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .fixedSize()
                Rectangle()
                    .fill(Color.primary.opacity(0.08))
                    .frame(height: 1)
            }
            .padding(.top, 2)

            HStack(spacing: 10) {
                ForEach(displayedProviders) { provider in
                    Button {
                        loginWithProvider(provider)
                    } label: {
                        HStack(spacing: 8) {
                            if oauthLoadingProvider == provider {
                                ProgressView()
                                    .controlSize(.small)
                            } else {
                                ProviderIconView(provider: provider.rawValue, size: 18)
                            }
                            Text(t(provider.labelKey))
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(.primary)
                                .lineLimit(1)
                        }
                        .frame(maxWidth: .infinity)
                        .frame(height: 44)
                        .background(
                            Color(.tertiarySystemFill).opacity(0.55),
                            in: RoundedRectangle(cornerRadius: 12, style: .continuous)
                        )
                        .overlay {
                            RoundedRectangle(cornerRadius: 12, style: .continuous)
                                .stroke(Color.primary.opacity(0.09), lineWidth: 1)
                        }
                    }
                    .buttonStyle(.plain)
                    .disabled(pending || site.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    .opacity(site.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? 0.5 : 1)
                }
            }
        }
    }

    @ViewBuilder
    private var footerLinks: some View {
        HStack(spacing: 22) {
            Button {
                error = nil
                byCode.toggle()
            } label: {
                HStack(spacing: 6) {
                    Image(systemName: byCode ? "lock" : "qrcode")
                        .font(.footnote)
                    Text(t(byCode ? "usePasswordLogin" : "useCodeLogin"))
                        .font(.footnote.weight(.medium))
                }
                .foregroundStyle(.secondary)
            }
            .buttonStyle(.plain)

            if let onLocalOnly {
                Button(action: onLocalOnly) {
                    HStack(spacing: 6) {
                        Image(systemName: "wifi")
                            .font(.footnote)
                        Text(t("lanOnlyMode"))
                            .font(.footnote.weight(.medium))
                    }
                    .foregroundStyle(.secondary)
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.top, 2)
    }

    private func parseCode() -> [String]? {
        let prefix = "ruxhop:login:1:"
        let raw = code.trimmingCharacters(in: .whitespacesAndNewlines)
        guard raw.hasPrefix(prefix), raw.utf8.count < 4096,
              let data = Data(base64Encoded: String(raw.dropFirst(prefix.count))),
              let parts = try? JSONDecoder().decode([String].self, from: data), parts.count == 2,
              parts[1].utf8.count == 64, parts[1].allSatisfy({ $0.isHexDigit }),
              let url = URLComponents(string: parts[0]),
              (url.scheme == "https" || url.scheme == "http"), url.host != nil,
              url.user == nil, url.password == nil, url.path.isEmpty, url.query == nil, url.fragment == nil
        else { return nil }
        return parts
    }

    private func loginWithProvider(_ provider: OAuthProvider) {
        guard !pending else { return }
        guard let origin = OAuthSession.normalizeOrigin(site) else { error = t("address"); return }
        guard origin.lowercased().hasPrefix("https://") else { error = t("oauthHttpsOnly"); return }

        site = origin
        pending = true
        oauthLoadingProvider = provider
        error = nil
        Task {
            defer {
                pending = false
                oauthLoadingProvider = nil
            }
            do {
                let enabled = await OAuthSession.fetchOptions(origin: origin)
                probedProviders = enabled
                guard enabled.contains(provider) else {
                    error = t("oauthNotEnabled")
                    return
                }
                let grantToken = try await OAuthSession.authorize(origin: origin, provider: provider)
                let current = try await model.client.account([
                    "op": "redeem",
                    "url": origin,
                    "token": grantToken,
                    "name": resolvedDeviceName,
                ])
                model.state = current
                lastURL = current.center?.url ?? origin
                if !current.internet {
                    model.state = try await model.client.start(share: false, network: true)
                }
                if !isRootPage { dismiss() }
            } catch is CancellationError {
            } catch let failure {
                error = (failure as? ClientFailure)?.localizedDescription ?? t("failed")
            }
        }
    }

    private func login() {
        guard !pending else { return }
        var request: [String: Any] = ["name": resolvedDeviceName]
        if byCode {
            guard let parts = parseCode() else { error = t("invalidGrant"); return }
            request["op"] = "redeem"
            request["url"] = parts[0]
            request["token"] = parts[1]
        } else {
            guard let origin = OAuthSession.normalizeOrigin(site) else { error = t("address"); return }
            site = origin
            request["op"] = "login"
            request["url"] = origin
            request["username"] = user.trimmingCharacters(in: .whitespacesAndNewlines)
            request["password"] = password
        }
        pending = true
        error = nil
        Task {
            defer { pending = false }
            do {
                let current = try await model.client.account(request)
                model.state = current
                password = ""
                code = ""
                lastURL = current.center?.url ?? ""
                if !current.internet {
                    model.state = try await model.client.start(share: false, network: true)
                }
                if !isRootPage { dismiss() }
            } catch let failure {
                error = (failure as? ClientFailure)?.localizedDescription ?? t("failed")
            }
        }
    }
}

private struct LoginInputModifier: ViewModifier {
    func body(content: Content) -> some View {
        content
            .font(.body)
            .padding(.horizontal, 14)
            .frame(height: 46)
            .background(
                Color(.tertiarySystemFill).opacity(0.6),
                in: RoundedRectangle(cornerRadius: 12, style: .continuous)
            )
            .overlay {
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .stroke(Color.primary.opacity(0.08), lineWidth: 1)
            }
    }
}

struct AccountEntry: View {
    @ObservedObject var model: DeviceModel
    var showSignOut: Bool = true
    var deviceName: String? = nil
    var deviceID: String? = nil
    var onGrant: (() -> Void)? = nil
    var onRename: ((String) -> Void)? = nil

    @State private var login = false
    @State private var signOut = false
    @State private var copiedID = false
    @State private var renaming = false
    @State private var draftName = ""

    var body: some View {
        Section(t("sectionAccount")) {
            if let center = model.state?.center {
                LabeledContent {
                    Text(center.displayAccount)
                        .fontWeight(.medium)
                        .foregroundStyle(.primary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                } label: {
                    accountLabel(t("account"), icon: "person.crop.circle")
                }

                LabeledContent {
                    Text(center.displayHost)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .textSelection(.enabled)
                } label: {
                    accountLabel(t("serverShort"), icon: "server.rack")
                        .layoutPriority(1)
                }

                deviceInfoRows

                ForEach(center.linkedProviders, id: \.self) { provider in
                    LabeledContent {
                        HStack(spacing: 4) {
                            Image(systemName: "checkmark")
                                .font(.caption2.weight(.semibold))
                            Text(t("linked"))
                                .font(.caption.weight(.medium))
                        }
                        .foregroundStyle(.green)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 3)
                        .background(Color.green.opacity(0.12), in: Capsule())
                    } label: {
                        HStack(spacing: 12) {
                            ProviderIconView(provider: provider, size: 20)
                                .frame(width: 24)
                            Text(t(provider == "linuxdo" ? "providerLinuxdo" : "providerGithub"))
                                .lineLimit(1)
                        }
                    }
                }

                if !center.blocked, let onGrant {
                    Button(action: onGrant) {
                        HStack(spacing: 10) {
                            accountLabel(t("grantTitle"), icon: "qrcode")
                            Spacer(minLength: 8)
                            Image(systemName: "chevron.right")
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(.tertiary)
                        }
                    }
                    .foregroundStyle(.primary)
                }

                if center.blocked {
                    Label(t("removed"), systemImage: "exclamationmark.triangle")
                        .font(.footnote)
                        .foregroundStyle(.red)
                } else if center.disconnected {
                    Label(t("centerOffline"), systemImage: "icloud.slash")
                        .font(.footnote)
                        .foregroundStyle(.orange)
                }

                if showSignOut {
                    Button(role: .destructive) {
                        signOut = true
                    } label: {
                        Label(t("signOut"), systemImage: "rectangle.portrait.and.arrow.right")
                    }
                    .confirmationDialog(t("signOutConfirm"), isPresented: $signOut, titleVisibility: .visible) {
                        Button(t("signOut"), role: .destructive) {
                            if let id = model.state?.id {
                                model.center(center.blocked ? ["op": "leave"] : ["op": "remove", "target": id])
                            }
                        }
                        Button(t("cancel"), role: .cancel) {}
                    }
                }
            } else {
                deviceInfoRows
            }

            if model.state?.center == nil || model.state?.center?.blocked == true {
                Button { login = true } label: {
                    Label(t("signIn"), systemImage: "person.crop.circle.badge.plus")
                }
            }
        }
        .sheet(isPresented: $login) { CenterLogin(model: model) }
        .alert(t("renameDevice"), isPresented: $renaming) {
            TextField(t("name"), text: $draftName)
            Button(t("cancel"), role: .cancel) {}
            Button(t("save")) {
                let trimmed = draftName.trimmingCharacters(in: .whitespacesAndNewlines)
                if !trimmed.isEmpty, trimmed != deviceName {
                    onRename?(trimmed)
                }
            }
        }
    }

    @ViewBuilder
    private var deviceInfoRows: some View {
        if let name = deviceName {
            if onRename != nil {
                Button {
                    draftName = name
                    renaming = true
                } label: {
                    HStack(spacing: 10) {
                        accountLabel(t("name"), icon: UIDevice.current.userInterfaceIdiom == .pad ? "ipad" : "iphone")
                        Spacer(minLength: 8)
                        Text(name)
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                            .truncationMode(.middle)
                        Image(systemName: "pencil")
                            .font(.footnote)
                            .foregroundStyle(Color.accentColor)
                    }
                }
                .foregroundStyle(.primary)
            } else {
                LabeledContent {
                    Text(name)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                } label: {
                    accountLabel(t("name"), icon: UIDevice.current.userInterfaceIdiom == .pad ? "ipad" : "iphone")
                }
            }
        }

        if let id = deviceID {
            Button {
                UIPasteboard.general.string = id
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                copiedID = true
            } label: {
                HStack(spacing: 10) {
                    accountLabel(t("deviceID"), icon: "number")
                    Spacer(minLength: 8)
                    Text(shortID(id))
                        .font(.caption.monospaced())
                        .foregroundStyle(.secondary)
                    Image(systemName: copiedID ? "checkmark" : "doc.on.doc")
                        .font(.footnote)
                        .foregroundStyle(copiedID ? Color.green : Color.accentColor)
                }
            }
            .foregroundStyle(.primary)
            .task(id: copiedID) {
                guard copiedID else { return }
                try? await Task.sleep(nanoseconds: 1_800_000_000)
                if !Task.isCancelled { copiedID = false }
            }
        }
    }

    private func accountLabel(_ title: String, icon: String) -> some View {
        Label {
            Text(title)
                .lineLimit(1)
        } icon: {
            Image(systemName: icon)
                .foregroundStyle(Color.accentColor)
        }
    }

    private func shortID(_ id: String) -> String {
        guard id.count > 17 else { return id }
        return String(format: t("shortDeviceID"), String(id.prefix(8)), String(id.suffix(8)))
    }
}
