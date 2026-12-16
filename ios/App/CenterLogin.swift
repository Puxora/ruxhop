import SwiftUI
import UIKit

struct CenterLogin: View {
    private enum Field: Hashable {
        case site, user, password, code
    }

    @ObservedObject var model: DeviceModel
    var isRootPage: Bool = false
    var onLocalOnly: (() -> Void)? = nil

    @Environment(\.dismiss) private var dismiss
    @Environment(\.colorScheme) private var colorScheme
    @AppStorage("lastCenterURL") private var lastURL = ""
    @FocusState private var focusedField: Field?

    @State private var site = ""
    @State private var user = ""
    @State private var password = ""
    @State private var showPassword = false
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

    private var cardBorderColor: Color {
        Color.primary.opacity(colorScheme == .dark ? 0.10 : 0.06)
    }

    var body: some View {
        ZStack(alignment: .top) {
            Color(.systemGroupedBackground)
                .ignoresSafeArea()

            RadialGradient(
                colors: [
                    Color.accentColor.opacity(colorScheme == .dark ? 0.22 : 0.11),
                    Color.accentColor.opacity(colorScheme == .dark ? 0.06 : 0.025),
                    Color.clear,
                ],
                center: .top,
                startRadius: 8,
                endRadius: 340
            )
            .frame(height: 360)
            .ignoresSafeArea()
            .allowsHitTesting(false)

            GeometryReader { proxy in
                ScrollView {
                    VStack(spacing: 0) {
                        Spacer(minLength: isRootPage ? 38 : 12)

                        brandHeader
                            .padding(.bottom, 30)

                        VStack(spacing: 16) {
                            if byCode {
                                codeLoginContent
                            } else {
                                passwordLoginContent
                            }

                            if let error {
                                errorBanner(error)
                                    .transition(.opacity.combined(with: .move(edge: .top)))
                            }

                            primaryActionButton

                            if !byCode && !displayedProviders.isEmpty {
                                oauthSection
                                    .padding(.top, 4)
                            }
                        }

                        Spacer(minLength: 32)

                        footerLinks
                            .padding(.bottom, 12)
                    }
                    .frame(maxWidth: 420)
                    .padding(.horizontal, 22)
                    .frame(maxWidth: .infinity, minHeight: proxy.size.height)
                }
                .scrollIndicators(.hidden)
                .scrollDismissesKeyboard(.interactively)
            }
        }
        .disabled(pending)
        .navigationBarTitleDisplayMode(.inline)
        .navigationBarBackButtonHidden(isRootPage || pending)
        .toolbar(isRootPage ? .hidden : .visible, for: .navigationBar)
        .toolbar(.hidden, for: .tabBar)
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

    @ViewBuilder
    private var brandHeader: some View {
        VStack(spacing: 12) {
            Image("BrandMark")
                .resizable()
                .scaledToFill()
                .frame(width: 68, height: 68)
                .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
                .overlay {
                    RoundedRectangle(cornerRadius: 18, style: .continuous)
                        .stroke(Color.white.opacity(colorScheme == .dark ? 0.16 : 0.35), lineWidth: 0.75)
                }
                .shadow(color: Color.accentColor.opacity(colorScheme == .dark ? 0.35 : 0.24), radius: 18, y: 8)

            VStack(spacing: 5) {
                Text(t(byCode ? "codeLoginTitle" : "signIn"))
                    .font(.system(size: 26, weight: .bold, design: .rounded))
                    .foregroundStyle(.primary)

                if !byCode {
                    Text(verbatim: "Files in a hop.")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
            }
        }
    }

    @ViewBuilder
    private var passwordLoginContent: some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                Image(systemName: "server.rack")
                    .font(.system(size: 15, weight: .medium))
                    .foregroundStyle(.secondary)
                    .frame(width: 22)

                TextField(
                    text: $site,
                    prompt: Text(verbatim: "https://center.example.com")
                        .foregroundColor(Color(.tertiaryLabel))
                ) {
                    EmptyView()
                }
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .keyboardType(.URL)
                .submitLabel(.next)
                .focused($focusedField, equals: .site)
                .onSubmit { focusedField = .user }

                if !site.isEmpty {
                    Button {
                        site = ""
                        error = nil
                    } label: {
                        Image(systemName: "xmark.circle.fill")
                            .font(.system(size: 16))
                            .foregroundStyle(Color(.tertiaryLabel))
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 16)
            .frame(height: 52)

            Divider()
                .padding(.leading, 50)

            HStack(spacing: 12) {
                Image(systemName: "person")
                    .font(.system(size: 15, weight: .medium))
                    .foregroundStyle(.secondary)
                    .frame(width: 22)

                TextField(
                    text: $user,
                    prompt: Text(t("account"))
                        .foregroundColor(Color(.tertiaryLabel))
                ) {
                    EmptyView()
                }
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .textContentType(.username)
                .submitLabel(.next)
                .focused($focusedField, equals: .user)
                .onSubmit { focusedField = .password }
            }
            .padding(.horizontal, 16)
            .frame(height: 52)

            Divider()
                .padding(.leading, 50)

            HStack(spacing: 12) {
                Image(systemName: "lock")
                    .font(.system(size: 15, weight: .medium))
                    .foregroundStyle(.secondary)
                    .frame(width: 22)

                Group {
                    if showPassword {
                        TextField(
                            text: $password,
                            prompt: Text(t("password"))
                                .foregroundColor(Color(.tertiaryLabel))
                        ) {
                            EmptyView()
                        }
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    } else {
                        SecureField(
                            text: $password,
                            prompt: Text(t("password"))
                                .foregroundColor(Color(.tertiaryLabel))
                        ) {
                            EmptyView()
                        }
                    }
                }
                .textContentType(.password)
                .submitLabel(.go)
                .focused($focusedField, equals: .password)
                .onSubmit {
                    if canSubmitPrimary { login() }
                }

                Button {
                    showPassword.toggle()
                } label: {
                    Image(systemName: showPassword ? "eye.slash" : "eye")
                        .font(.system(size: 15))
                        .foregroundStyle(.secondary)
                        .frame(width: 28, height: 28)
                }
                .buttonStyle(.plain)
            }
            .padding(.horizontal, 16)
            .frame(height: 52)
        }
        .background(
            Color(.secondarySystemGroupedBackground),
            in: RoundedRectangle(cornerRadius: 16, style: .continuous)
        )
        .overlay {
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .stroke(cardBorderColor, lineWidth: 1)
        }
    }

    @ViewBuilder
    private var codeLoginContent: some View {
        VStack(spacing: 12) {
            Button {
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                scan = true
            } label: {
                HStack(spacing: 10) {
                    Image(systemName: "qrcode.viewfinder")
                        .font(.system(size: 20, weight: .semibold))
                    Text(t("scanAccount"))
                        .font(.body.weight(.semibold))
                }
                .frame(maxWidth: .infinity)
                .frame(height: 54)
                .foregroundStyle(Color.accentColor)
                .background(
                    Color.accentColor.opacity(colorScheme == .dark ? 0.16 : 0.10),
                    in: RoundedRectangle(cornerRadius: 15, style: .continuous)
                )
                .overlay {
                    RoundedRectangle(cornerRadius: 15, style: .continuous)
                        .stroke(Color.accentColor.opacity(0.24), lineWidth: 1)
                }
            }
            .buttonStyle(.plain)

            HStack(spacing: 12) {
                Image(systemName: "key")
                    .font(.system(size: 15, weight: .medium))
                    .foregroundStyle(.secondary)
                    .frame(width: 22)

                TextField(
                    text: $code,
                    prompt: Text(t("pasteGrant"))
                        .foregroundColor(Color(.tertiaryLabel))
                ) {
                    EmptyView()
                }
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
                .submitLabel(.go)
                .focused($focusedField, equals: .code)
                .onSubmit {
                    if canSubmitPrimary { login() }
                }

                if !code.isEmpty {
                    Button {
                        code = ""
                        error = nil
                    } label: {
                        Image(systemName: "xmark.circle.fill")
                            .font(.system(size: 16))
                            .foregroundStyle(Color(.tertiaryLabel))
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 16)
            .frame(height: 52)
            .background(
                Color(.secondarySystemGroupedBackground),
                in: RoundedRectangle(cornerRadius: 16, style: .continuous)
            )
            .overlay {
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .stroke(cardBorderColor, lineWidth: 1)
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
                .padding(.horizontal, 4)
            }
        }
    }

    @ViewBuilder
    private var primaryActionButton: some View {
        Button {
            UIImpactFeedbackGenerator(style: .medium).impactOccurred()
            focusedField = nil
            login()
        } label: {
            HStack(spacing: 8) {
                if pending && oauthLoadingProvider == nil {
                    ProgressView()
                        .tint(.white)
                } else {
                    Text(t("signIn"))
                        .font(.body.weight(.semibold))
                }
            }
            .frame(maxWidth: .infinity)
            .frame(height: 52)
            .foregroundStyle(.white.opacity(canSubmitPrimary ? 1 : 0.85))
            .background(
                LinearGradient(
                    colors: [
                        Color.accentColor,
                        Color.accentColor.opacity(0.88),
                    ],
                    startPoint: .top,
                    endPoint: .bottom
                ),
                in: RoundedRectangle(cornerRadius: 15, style: .continuous)
            )
            .overlay {
                RoundedRectangle(cornerRadius: 15, style: .continuous)
                    .stroke(Color.white.opacity(0.16), lineWidth: 0.75)
            }
            .shadow(
                color: Color.accentColor.opacity(canSubmitPrimary ? 0.30 : 0.0),
                radius: 14,
                y: 6
            )
        }
        .buttonStyle(.plain)
        .disabled(!canSubmitPrimary)
        .opacity(canSubmitPrimary ? 1 : 0.52)
        .animation(.easeOut(duration: 0.18), value: canSubmitPrimary)
    }

    @ViewBuilder
    private var oauthSection: some View {
        VStack(spacing: 14) {
            HStack(spacing: 12) {
                Rectangle()
                    .fill(Color.primary.opacity(colorScheme == .dark ? 0.12 : 0.08))
                    .frame(height: 0.5)
                Text(t("orUseThirdParty"))
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .fixedSize()
                Rectangle()
                    .fill(Color.primary.opacity(colorScheme == .dark ? 0.12 : 0.08))
                    .frame(height: 0.5)
            }

            HStack(spacing: 12) {
                ForEach(displayedProviders) { provider in
                    Button {
                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                        loginWithProvider(provider)
                    } label: {
                        HStack(spacing: 8) {
                            if oauthLoadingProvider == provider {
                                ProgressView()
                                    .controlSize(.small)
                            } else {
                                ProviderIconView(provider: provider.rawValue, size: 20)
                            }
                            Text(t(provider.labelKey))
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(.primary)
                                .lineLimit(1)
                        }
                        .frame(maxWidth: .infinity)
                        .frame(height: 50)
                        .background(
                            Color(.secondarySystemGroupedBackground),
                            in: RoundedRectangle(cornerRadius: 14, style: .continuous)
                        )
                        .overlay {
                            RoundedRectangle(cornerRadius: 14, style: .continuous)
                                .stroke(cardBorderColor, lineWidth: 1)
                        }
                    }
                    .buttonStyle(.plain)
                    .disabled(pending)
                }
            }
        }
    }

    @ViewBuilder
    private func errorBanner(_ text: String) -> some View {
        HStack(spacing: 8) {
            Image(systemName: "exclamationmark.triangle.fill")
                .font(.footnote)
            Text(text)
                .font(.footnote)
                .multilineTextAlignment(.leading)
            Spacer(minLength: 0)
        }
        .foregroundStyle(.red)
        .padding(.horizontal, 14)
        .padding(.vertical, 11)
        .background(Color.red.opacity(0.11), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }

    @ViewBuilder
    private var footerLinks: some View {
        HStack(spacing: 26) {
            Button {
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                focusedField = nil
                withAnimation(.easeInOut(duration: 0.2)) {
                    error = nil
                    byCode.toggle()
                }
            } label: {
                HStack(spacing: 6) {
                    Image(systemName: byCode ? "lock" : "qrcode")
                        .font(.footnote.weight(.medium))
                    Text(t(byCode ? "usePasswordLogin" : "useCodeLogin"))
                        .font(.footnote.weight(.medium))
                }
                .foregroundStyle(.secondary)
                .padding(.vertical, 8)
            }
            .buttonStyle(.plain)

            if let onLocalOnly {
                Button {
                    UIImpactFeedbackGenerator(style: .light).impactOccurred()
                    focusedField = nil
                    onLocalOnly()
                } label: {
                    HStack(spacing: 6) {
                        Image(systemName: "wifi")
                            .font(.footnote.weight(.medium))
                        Text(t("lanOnlyMode"))
                            .font(.footnote.weight(.medium))
                    }
                    .foregroundStyle(.secondary)
                    .padding(.vertical, 8)
                }
                .buttonStyle(.plain)
            }
        }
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
        guard let origin = OAuthSession.normalizeOrigin(site) else {
            withAnimation(.easeOut(duration: 0.18)) {
                error = t("address")
            }
            focusedField = .site
            return
        }
        guard origin.lowercased().hasPrefix("https://") else {
            withAnimation(.easeOut(duration: 0.18)) {
                error = t("oauthHttpsOnly")
            }
            return
        }

        focusedField = nil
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
            guard let parts = parseCode() else {
                withAnimation(.easeOut(duration: 0.18)) { error = t("invalidGrant") }
                return
            }
            request["op"] = "redeem"
            request["url"] = parts[0]
            request["token"] = parts[1]
        } else {
            guard let origin = OAuthSession.normalizeOrigin(site) else {
                withAnimation(.easeOut(duration: 0.18)) { error = t("address") }
                focusedField = .site
                return
            }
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

struct AccountEntry: View {
    @ObservedObject var model: DeviceModel
    var showSignOut: Bool = true
    var deviceName: String? = nil
    var deviceID: String? = nil
    var onGrant: (() -> Void)? = nil
    var onRename: ((String) -> Void)? = nil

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
                NavigationLink {
                    CenterLogin(model: model)
                } label: {
                    Label(t("signIn"), systemImage: "person.crop.circle.badge.plus")
                }
            }
        }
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
