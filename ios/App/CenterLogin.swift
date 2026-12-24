import SwiftUI
import UIKit

@MainActor
private final class ProviderCache: ObservableObject {
    static let shared = ProviderCache()
    @Published var entries: [String: [OAuthProvider]] = [:]
}

struct CenterLogin: View {
    private enum Field: Hashable {
        case user, password
    }
    private struct BrowserGrant {
        let origin: String
        let provider: OAuthProvider
        let token: String
        let expires: Date
    }

    @ObservedObject var model: DeviceModel
    @ObservedObject private var service = ServiceConfig.shared
    @ObservedObject private var providerCache = ProviderCache.shared
    var isRootPage: Bool = false

    @Environment(\.dismiss) private var dismiss
    @Environment(\.colorScheme) private var colorScheme
    @FocusState private var focusedField: Field?

    @State private var user = ""
    @State private var password = ""
    @State private var showPassword = false
    @State private var pending = false
    @State private var oauthLoadingProvider: OAuthProvider?
    @State private var pendingGrant: BrowserGrant?
    @State private var error: String?

    private var isOfficial: Bool {
        service.mode == .official
    }

    private var availableProviders: [OAuthProvider] {
        guard let origin = OAuthSession.normalizeOrigin(service.activeCenterURL),
              origin.hasPrefix("https://") else { return [] }
        return providerCache.entries[origin] ?? (isOfficial ? OAuthProvider.allCases : [])
    }

    private var hasCustomServer: Bool {
        !service.activeCenterURL.isEmpty
    }

    private var resolvedDeviceName: String {
        let existing = model.state?.me?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return existing.isEmpty ? t("device") : existing
    }

    private var canSubmitPassword: Bool {
        !pending
            && hasCustomServer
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

            GeometryReader { proxy in
                ScrollView {
                    VStack(spacing: 0) {
                        Spacer(minLength: 28)

                        brandHeader
                            .padding(.bottom, 28)

                        VStack(spacing: 14) {
                            if isOfficial {
                                officialOAuthStack
                            } else if !hasCustomServer {
                                missingServerCard
                            } else {
                                passwordLoginContent
                                primaryActionButton
                                selfHostedOAuthSlot
                            }

                            if let error {
                                errorBanner(error)
                                    .transition(.opacity)
                            } else if isOfficial && availableProviders.isEmpty {
                                errorBanner(t("oauthNotEnabled"))
                            }
                        }

                        Spacer(minLength: 36)
                    }
                    .frame(maxWidth: 380)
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
        .task(id: "\(service.mode.rawValue)|\(service.customURL)") {
            await probeProviders()
        }
    }

    @ViewBuilder
    private var brandHeader: some View {
        VStack(spacing: 14) {
            Image("BrandMark")
                .resizable()
                .scaledToFill()
                .frame(width: 60, height: 60)
                .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                .shadow(color: Color.accentColor.opacity(colorScheme == .dark ? 0.28 : 0.18), radius: 14, y: 6)

            Text(t(isOfficial ? "signInOfficialTitle" : "signInSelfHostedTitle"))
                .font(.system(size: 24, weight: .semibold))
                .foregroundStyle(.primary)
        }
    }

    @ViewBuilder
    private var officialOAuthStack: some View {
        VStack(spacing: 12) {
            ForEach(availableProviders) { provider in
                Button {
                    UIImpactFeedbackGenerator(style: .light).impactOccurred()
                    loginWithProvider(provider)
                } label: {
                    HStack(spacing: 10) {
                        if oauthLoadingProvider == provider {
                            ProgressView()
                                .controlSize(.small)
                        } else {
                            ProviderIconView(provider: provider, size: 20)
                        }
                        Text(t(provider.buttonKey))
                            .font(.body.weight(.medium))
                            .foregroundStyle(.primary)
                            .lineLimit(1)
                    }
                    .frame(maxWidth: .infinity)
                    .frame(height: 50)
                    .background(
                        Color(.secondarySystemGroupedBackground),
                        in: Capsule()
                    )
                    .overlay {
                        Capsule()
                            .stroke(cardBorderColor, lineWidth: 1)
                    }
                }
                .buttonStyle(.plain)
                .disabled(pending)
            }
        }
    }

    @ViewBuilder
    private var missingServerCard: some View {
        VStack(spacing: 16) {
            Text(t("serviceNeedUrl"))
                .font(.subheadline)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)

            Button {
                model.activeTab = .settings
                if !isRootPage { dismiss() }
            } label: {
                Text(t("openSettings"))
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(.white)
                    .padding(.horizontal, 22)
                    .frame(height: 44)
                    .background(Color.primary, in: Capsule())
            }
            .buttonStyle(.plain)
        }
        .padding(.top, 8)
    }

    @ViewBuilder
    private var passwordLoginContent: some View {
        VStack(spacing: 0) {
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
            .frame(height: 50)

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
                    if canSubmitPassword { loginWithPassword() }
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
            .frame(height: 50)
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
    private var primaryActionButton: some View {
        Button {
            UIImpactFeedbackGenerator(style: .medium).impactOccurred()
            focusedField = nil
            loginWithPassword()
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
            .frame(height: 48)
            .foregroundStyle(canSubmitPassword ? Color.white : Color.secondary)
            .background(
                canSubmitPassword ? Color.primary : Color(.tertiarySystemFill),
                in: Capsule()
            )
        }
        .buttonStyle(.plain)
        .disabled(!canSubmitPassword)
    }

    @ViewBuilder
    private var selfHostedOAuthSlot: some View {
        ZStack {
            if !availableProviders.isEmpty {
                HStack(spacing: 10) {
                    ForEach(availableProviders) { provider in
                        Button {
                            UIImpactFeedbackGenerator(style: .light).impactOccurred()
                            loginWithProvider(provider)
                        } label: {
                            HStack(spacing: 8) {
                                if oauthLoadingProvider == provider {
                                    ProgressView()
                                        .controlSize(.small)
                                } else {
                                    ProviderIconView(provider: provider, size: 17)
                                }
                                Text(t(provider.labelKey))
                                    .font(.subheadline.weight(.medium))
                                    .foregroundStyle(.primary)
                                    .lineLimit(1)
                                    .minimumScaleFactor(0.8)
                            }
                            .frame(maxWidth: .infinity)
                            .frame(height: 44)
                            .background(Color(.secondarySystemGroupedBackground), in: Capsule())
                            .overlay {
                                Capsule().stroke(cardBorderColor, lineWidth: 1)
                            }
                        }
                        .buttonStyle(.plain)
                        .disabled(pending)
                    }
                }
                .transition(.opacity)
            }
        }
        .frame(minHeight: 48)
        .animation(.easeOut(duration: 0.16), value: availableProviders.map(\.rawValue))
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
        .padding(.vertical, 10)
        .background(Color.red.opacity(0.11), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }

    private func probeProviders() async {
        error = nil
        guard let origin = OAuthSession.normalizeOrigin(service.activeCenterURL),
              origin.hasPrefix("https://"),
              let enabled = await OAuthSession.fetchOptions(origin: origin),
              !Task.isCancelled else { return }
        providerCache.entries[origin] = enabled
    }

    private func loginWithProvider(_ provider: OAuthProvider) {
        guard !pending else { return }
        guard let origin = OAuthSession.normalizeOrigin(service.activeCenterURL) else {
            error = t("serviceNeedUrl")
            return
        }
        guard origin.lowercased().hasPrefix("https://") else {
            error = t("oauthHttpsOnly")
            return
        }

        focusedField = nil
        pending = true
        oauthLoadingProvider = provider
        error = nil
        let previous = pendingGrant
        pendingGrant = nil
        Task {
            defer {
                pending = false
                oauthLoadingProvider = nil
            }
            var attempt: BrowserGrant?
            do {
                if let previous, previous.origin == origin, previous.provider == provider, previous.expires > Date() {
                    attempt = previous
                } else {
                    attempt = try await requestBrowserGrant(origin: origin, provider: provider)
                }
                guard let attempt else {
                    error = t("oauthNotEnabled")
                    return
                }
                try await model.redeemGrant(url: attempt.origin, token: attempt.token)
                if !isRootPage { dismiss() }
            } catch is CancellationError {
            } catch let failure {
                let clientFailure = failure as? ClientFailure
                if clientFailure?.code == "registrationPending" || clientFailure?.code == "centerConnect" {
                    pendingGrant = attempt
                }
                error = clientFailure?.localizedDescription ?? t("failed")
            }
        }
    }

    private func requestBrowserGrant(origin: String, provider: OAuthProvider) async throws -> BrowserGrant? {
        guard let enabled = await OAuthSession.fetchOptions(origin: origin) else {
            throw ClientFailure("centerOffline")
        }
        providerCache.entries[origin] = enabled
        guard enabled.contains(provider) else { return nil }
        let token = try await OAuthSession.authorize(origin: origin, provider: provider)
        return BrowserGrant(origin: origin, provider: provider, token: token, expires: Date().addingTimeInterval(120))
    }

    private func loginWithPassword() {
        guard canSubmitPassword,
              let origin = OAuthSession.normalizeOrigin(service.activeCenterURL) else {
            error = t("serviceNeedUrl")
            return
        }
        pending = true
        pendingGrant = nil
        error = nil
        Task {
            defer { pending = false }
            do {
                let current = try await model.client.account([
                    "op": "login",
                    "url": origin,
                    "username": user.trimmingCharacters(in: .whitespacesAndNewlines),
                    "password": password,
                    "name": resolvedDeviceName,
                ])
                model.applyExternal(current)
                password = ""
                if !current.internet {
                    let online = try await model.client.start(share: false, network: true)
                    model.applyExternal(online)
                }
                model.activeTab = .devices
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

                ForEach(center.linkedProviders) { provider in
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
                            Text(t(provider.labelKey))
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
                    Label(t("signIn"), systemImage: "cloud")
                }
            }
            if model.state?.center?.blocked == true {
                NavigationLink {
                    CenterGrantEntry(model: model)
                } label: {
                    Label(t("useCodeLogin"), systemImage: "qrcode")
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
