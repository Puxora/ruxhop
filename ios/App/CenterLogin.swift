import SwiftUI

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
                    TextField(t("name"), text:$name)
                    Picker(t("signIn"), selection:$byCode) {
                        Text(t("passwordLogin")).tag(false)
                        Text(t("codeLogin")).tag(true)
                    }.pickerStyle(.segmented)
                    if byCode {
                        Button { scan = true } label: { Label(t("scanAccount"),systemImage:"qrcode.viewfinder") }
                        TextField(t("pasteGrant"),text:$code)
                            .autocorrectionDisabled().textInputAutocapitalization(.never)
                        if let grant = parseCode() { Text(grant[0]).textSelection(.enabled) }
                    } else {
                        TextField(t("server"),text:$site)
                            .textInputAutocapitalization(.never).autocorrectionDisabled().keyboardType(.URL)
                        TextField(t("account"),text:$user)
                            .textInputAutocapitalization(.never).autocorrectionDisabled().textContentType(.username)
                        SecureField(t("password"),text:$password).textContentType(.password)
                    }
                }
                Section {
                    Toggle(t("online"),isOn:$internet)
                    if let error { Label(error,systemImage:"exclamationmark.triangle").foregroundStyle(.secondary) }
                    Button(action:login) {
                        if pending { ProgressView() } else { Text(t("signIn")) }
                    }.disabled(name.trimmingCharacters(in:.whitespacesAndNewlines).isEmpty ||
                               (byCode ? code.isEmpty : (site.isEmpty || user.isEmpty || password.isEmpty)))
                }
            }
            .disabled(pending)
            .navigationTitle(t("signIn")).navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement:.cancellationAction) {
                Button(t("cancel")){dismiss()}.disabled(pending)
            }}
            .interactiveDismissDisabled(pending)
            .onAppear {
                if site.isEmpty { site = model.state?.center?.url ?? lastURL }
                if name == t("device") { name = model.state?.me ?? name }
            }
            .sheet(isPresented:$scan) {
                ScannerScreen(account:true) { result in
                    scan=false
                    if let result { code = result } else { error=t("grantCamera") }
                }
            }
        }
    }
    private func parseCode() -> [String]? {
        let prefix="ruxhop:login:1:"
        let raw=code.trimmingCharacters(in:.whitespacesAndNewlines)
        guard raw.hasPrefix(prefix), raw.utf8.count < 4096,
              let data=Data(base64Encoded:String(raw.dropFirst(prefix.count))),
              let parts=try? JSONDecoder().decode([String].self,from:data), parts.count==2,
              parts[1].utf8.count==64, parts[1].allSatisfy({$0.isHexDigit}),
              let url=URLComponents(string:parts[0]), url.scheme=="https", url.host != nil,
              url.user == nil, url.password == nil, url.path.isEmpty, url.query == nil, url.fragment == nil
        else { return nil }
        return parts
    }
    private func login() {
        guard !pending else {return}
        var request:[String:Any] = ["name":name.trimmingCharacters(in:.whitespacesAndNewlines)]
        if byCode {
            guard let parts=parseCode() else {error=t("invalidGrant");return}
            request["op"]="redeem"
            request["url"]=parts[0]
            request["token"]=parts[1]
        } else {
            request["op"]="login"
            request["url"]=site.trimmingCharacters(in:.whitespacesAndNewlines)
            request["username"]=user.trimmingCharacters(in:.whitespacesAndNewlines)
            request["password"]=password
        }
        pending=true
        error=nil
        Task {
            defer { pending=false }
            do {
                let current=try await model.client.account(request)
                model.state=current
                password=""
                code=""
                lastURL=current.center?.url ?? ""
                if internet != current.internet {
                    model.state=try await model.client.start(share:false,network:internet)
                }
                dismiss()
            } catch let failure {
                error=(failure as? ClientFailure)?.localizedDescription ?? t("failed")
            }
        }
    }
}

struct AccountEntry: View {
    @ObservedObject var model: DeviceModel
    @State private var login = false
    @State private var signOut = false

    var body: some View {
        Section(t("sectionAccount")) {
            if let center = model.state?.center {
                LabeledContent {
                    Text(center.account)
                        .foregroundStyle(.secondary)
                } label: {
                    Label {
                        Text(t("account"))
                    } icon: {
                        Image(systemName: "person.crop.circle")
                            .foregroundStyle(Color.accentColor)
                    }
                }

                LabeledContent {
                    Text(center.url)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .textSelection(.enabled)
                } label: {
                    Label {
                        Text(t("serverShort"))
                            .lineLimit(1)
                    } icon: {
                        Image(systemName: "server.rack")
                            .foregroundStyle(Color.accentColor)
                    }
                    .layoutPriority(1)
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

                Button(role: .destructive) {
                    signOut = true
                } label: {
                    Label(t("signOut"), systemImage: "rectangle.portrait.and.arrow.right")
                }
                .confirmationDialog(t("signOut"), isPresented: $signOut, titleVisibility: .visible) {
                    Button(t("signOut"), role: .destructive) {
                        if let id = model.state?.id {
                            model.center(center.blocked ? ["op": "leave"] : ["op": "remove", "target": id])
                        }
                    }
                }
            }
            if model.state?.center == nil || model.state?.center?.blocked == true {
                Button { login = true } label: {
                    Label(t("signIn"), systemImage: "person.crop.circle.badge.plus")
                }
            }
        }
        .sheet(isPresented: $login) { CenterLogin(model: model) }
    }
}