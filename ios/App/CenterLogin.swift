import SwiftUI
import UIKit

struct CenterLogin: View {
    @ObservedObject var model: DeviceModel
    @Environment(\.dismiss) private var dismiss
    @AppStorage("lastCenterURL") private var lastURL = ""
    @State private var site = ""
    @State private var user = ""
    @State private var password = ""
    @State private var name = t("device")
    @State private var code = ""
    @State private var byCode = false
    @State private var scan = false
    @State private var pending = false
    @State private var error: String?
    @State private var internet = true
    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Picker(t("signIn"), selection: $byCode) {
                        Text(t("passwordLogin")).tag(false)
                        Text(t("codeLogin")).tag(true)
                    }
                    .pickerStyle(.segmented)
                    if byCode {
                        Button { scan = true } label: { Label(t("scanAccount"), systemImage: "qrcode.viewfinder") }
                        TextField(t("pasteGrant"), text: $code)
                            .autocorrectionDisabled()
                            .textInputAutocapitalization(.never)
                        if let grant = parseCode() {
                            Text(grant[0])
                                .font(.caption)
                                .foregroundStyle(.secondary)
                                .textSelection(.enabled)
                        }
                    } else {
                        TextField(t("server"), text: $site)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .keyboardType(.URL)
                        TextField(t("account"), text: $user)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .textContentType(.username)
                        SecureField(t("password"), text: $password)
                            .textContentType(.password)
                    }
                }
                Section {
                    TextField(t("name"), text: $name)
                    Toggle(t("online"), isOn: $internet)
                }
                Section {
                    if let error {
                        Label(error, systemImage: "exclamationmark.triangle")
                            .font(.footnote)
                            .foregroundStyle(.red)
                    }
                    Button(action: login) {
                        HStack {
                            Spacer()
                            if pending { ProgressView() } else { Text(t("signIn")).fontWeight(.semibold) }
                            Spacer()
                        }
                    }
                    .disabled(name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ||
                              (byCode ? code.isEmpty : (site.isEmpty || user.isEmpty || password.isEmpty)))
                }
            }
            .disabled(pending)
            .navigationTitle(t("signIn")).navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) {
                Button(t("cancel")) { dismiss() }.disabled(pending)
            }}
            .interactiveDismissDisabled(pending)
            .onAppear {
                if site.isEmpty { site = model.state?.center?.url ?? lastURL }
                if name == t("device") { name = model.state?.me ?? name }
            }
            .sheet(isPresented: $scan) {
                ScannerScreen(account: true) { result in
                    scan = false
                    if let result { code = result } else { error = t("grantCamera") }
                }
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
    private func login() {
        guard !pending else { return }
        var request: [String: Any] = ["name": name.trimmingCharacters(in: .whitespacesAndNewlines)]
        if byCode {
            guard let parts = parseCode() else { error = t("invalidGrant"); return }
            request["op"] = "redeem"
            request["url"] = parts[0]
            request["token"] = parts[1]
        } else {
            request["op"] = "login"
            request["url"] = site.trimmingCharacters(in: .whitespacesAndNewlines)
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
                if internet != current.internet {
                    model.state = try await model.client.start(share: false, network: internet)
                }
                dismiss()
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

    @State private var login = false
    @State private var signOut = false
    @State private var copiedID = false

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
                        accountLabel(
                            t(provider == "linuxdo" ? "providerLinuxdo" : "providerGithub"),
                            icon: provider == "linuxdo" ? "globe" : "chevron.left.forwardslash.chevron.right"
                        )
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
    }

    @ViewBuilder
    private var deviceInfoRows: some View {
        if let name = deviceName {
            LabeledContent {
                Text(name)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
            } label: {
                accountLabel(t("name"), icon: UIDevice.current.userInterfaceIdiom == .pad ? "ipad" : "iphone")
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