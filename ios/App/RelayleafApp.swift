import SwiftUI
import UniformTypeIdentifiers

@main
struct RelayleafApp: App {
    var body: some Scene { WindowGroup { DeviceHome() } }
}

@MainActor
final class DeviceModel: ObservableObject {
    let client = DeviceClient()
    @Published var state: DeviceState?
    @Published var message: String?
    @Published var sending = false
    func show(_ error: Error) {
        message = (error as? ClientFailure)?.localizedDescription ?? t("failed")
    }
    func run(_ op: String, _ fields: [String:Any] = [:]) {
        Task {
            do { state = try await client.call(op,fields) }
            catch { show(error) }
        }
    }
    func changeNetwork(_ value: Bool) {
        guard !sending, state?.requests.isEmpty == true, state?.jobs.isEmpty == true else {
            message = t("busy")
            return
        }
        Task {
            do { state = try await client.start(share: false, network: value) }
            catch { show(error) }
        }
    }
    func refresh() async {
        do {
            state = try await client.start(share: false)
            while !Task.isCancelled {
                try await Task.sleep(nanoseconds: 800_000_000)
                let next = try await client.call("view")
                guard !Task.isCancelled else { return }
                state = next
                if let code = next.error {
                    message = ClientFailure(code).localizedDescription
                    _ = try await client.call("dismiss")
                }
            }
        } catch is CancellationError { }
        catch { if !Task.isCancelled { show(error) } }
    }
    func send(_ urls: [URL], to peer: String) {
        guard !sending else { return }
        sending = true
        Task {
            defer { sending = false }
            do {
                for file in urls { try await client.send(file, to: peer) }
                message = t("done")
            } catch { message = t("senderror") }
        }
    }
}

struct DeviceHome: View {
    @StateObject private var model = DeviceModel()
    @Environment(\.scenePhase) private var phase
    @State private var name = t("device")
    @State private var invitation = ""
    @State private var scanner = false
    @State private var picking = false
    @State private var destination: Device?
    @State private var editing: Device?
    @State private var refreshID = UUID()
    private var state: DeviceState? { model.state }
    private var pending: Request? { state?.requests.first }

    var body: some View {
        NavigationStack {
            Group {
                if let s = state {
                    if s.revoked {
                        VStack { Text(t("revoked")); Button(t("reset")) { model.run("reset") } }
                    } else if let code = s.joining {
                        VStack(spacing: 18) {
                            Text(t(code.isEmpty ? "connect" : "pairing"))
                            Text(code).font(.largeTitle.monospacedDigit().bold())
                        }
                    } else if s.me == nil { setup(s) }
                    else { devices(s) }
                } else {
                    VStack {
                        ProgressView()
                        Button(t("retry")) { refreshID = UUID() }
                    }
                }
            }
            .navigationTitle(t("home"))
            .toolbar {
                if let s = state, s.me != nil {
                    if s.id == s.owner && !s.devices.isEmpty {
                        Button { model.run("invite") } label: { Label(t("invite"), systemImage:"plus") }
                    }
                    NavigationLink { SettingsScreen(model:model) } label: {
                        Label(t("settings"), systemImage:"gearshape")
                    }
                }
            }
        }
        .task(id: phase) {
            if phase == .active { await model.refresh() }
            else if phase == .background { await model.client.close() }
        }
        .id(refreshID)
        .sheet(isPresented:$scanner) {
            ScannerScreen { value in
                scanner = false
                if let value { invitation = value } else { model.message = t("perm") }
            }
        }
        .sheet(item:Binding(get:{state?.invite},set:{ if $0 == nil {model.run("cancelInvite")} })) { item in
            InviteCard(invite:item)
        }
        .sheet(item:$editing) { device in DeviceDetails(device:device,model:model) }
        .fileImporter(isPresented:$picking,allowedContentTypes:[.item],allowsMultipleSelection:true) { result in
            if case .success(let files) = result, let peer = destination {
                model.send(files,to:peer.id)
            } else if case .failure(let e) = result { model.show(e) }
        }
        .alert(t(pending?.file == nil ? "compare" : "incoming"),
               isPresented:Binding(get:{pending != nil},set:{ _ in }),presenting:pending) { r in
            Button(t("decline"),role:.cancel) { model.run("answer",["id":r.id,"yes":false]) }
            Button(t(r.file == nil ? "approve" : "receive")) { model.run("answer",["id":r.id,"yes":true]) }
        } message: { r in
            Text([r.name,r.kind == "web" ? t("guest") : nil,r.code,r.file,
                  r.size.map { ByteCountFormatter.string(fromByteCount:$0,countStyle:.file) }]
                .compactMap { $0 }.joined(separator:"\n"))
        }
        .alert(t("alert"),isPresented:Binding(get:{model.message != nil},set:{if !$0 {model.message = nil}})){
            Button(t("close"),role:.cancel) { model.message = nil }
        } message:{Text(model.message ?? "")}
    }
    private func setup(_ s: DeviceState) -> some View {
        Form {
            Section { TextField(t("name"),text:$name) }
            Section {
                Toggle(t("online"),isOn:Binding(get:{s.internet},set:model.changeNetwork))
            } footer: {Text(t("netnote"))}
            Section {
                Button(t("start")) { model.run("create",["name":name,"kind":"phone"]) }
            }
            Section(t("join")) {
                Button { scanner = true } label: { Label(t("scan"),systemImage:"qrcode.viewfinder") }
                TextField(t("paste"),text:$invitation)
                    .textInputAutocapitalization(.never).autocorrectionDisabled()
                Button(t("join")) {
                    model.run("join",["name":name,"kind":"phone","ticket":invitation])
                    invitation = ""
                }.disabled(invitation.isEmpty)
            }
        }
    }
    private func devices(_ s: DeviceState) -> some View {
        List {
            Section {
                if s.devices.isEmpty {
                    Text(t("empty")).foregroundStyle(.secondary)
                    if s.id == s.owner { Button(t("invite")) { model.run("invite") } }
                }
                ForEach(s.devices) { d in
                    HStack {
                        Image(systemName:d.icon)
                        VStack(alignment:.leading) {
                            Text(d.name)
                            Text(t(d.route ?? "offline")).font(.caption).foregroundStyle(.secondary)
                        }
                        Spacer()
                        Button { destination=d; picking=true } label: {
                            Label(t("send"),systemImage:"paperplane").labelStyle(.iconOnly)
                        }.disabled(model.sending)
                        Button { editing=d } label: { Image(systemName:"ellipsis.circle") }
                            .accessibilityLabel(t("settings"))
                    }.buttonStyle(.borderless)
                }
            } footer:{Text(t("sub"))}
            if model.sending { ProgressView(t("sending")) }
            if !s.jobs.isEmpty || !s.recent.isEmpty {
                Section(t("history")) {
                    ForEach(s.jobs + Array(s.recent.prefix(20))) { job in
                        VStack(alignment:.leading) {
                            Label(job.name,systemImage:job.incoming ? "arrow.down" : "arrow.up")
                            Text(t(job.status)).font(.caption).foregroundStyle(.secondary)
                            if job.done < job.size && s.jobs.contains(where:{$0.id==job.id}) {
                                ProgressView(value:Double(job.done),total:Double(job.size))
                            }
                        }
                    }
                }
            }
            Section(t("inbox")) {
                ForEach(received(s),id:\.self) { url in ShareLink(item:url){Text(url.lastPathComponent)} }
            }
        }.refreshable { model.run("refresh") }
    }
    private func received(_ s:DeviceState) -> [URL] {
        let folder = URL(fileURLWithPath:s.inbox,isDirectory:true)
        return (try? FileManager.default.contentsOfDirectory(at:folder,includingPropertiesForKeys:nil,
                    options:[.skipsHiddenFiles,.skipsSubdirectoryDescendants])) ?? []
    }
}

struct SettingsScreen: View {
    @ObservedObject var model: DeviceModel
    var body: some View {
        Form {
            if let s = model.state {
                Text(s.me ?? "")
                Text(s.id).font(.caption.monospaced()).textSelection(.enabled)
                Section {
                    Toggle(t("online"),isOn:Binding(get:{s.internet},set:model.changeNetwork))
                } footer: {Text(t("netnote"))}
                Button(t("clear"), role:.destructive) { model.run("clear") }
            }
        }.navigationTitle(t("settings"))
    }
}

struct DeviceDetails: View {
    let device: Device
    @ObservedObject var model: DeviceModel
    @Environment(\.dismiss) var dismiss
    @State var alias = ""
    @State var auto = false
    @State var removing = false
    var body: some View {
        NavigationStack {
            Form {
                Text(device.id).textSelection(.enabled)
                if device.kind != "web" {
                    TextField(t("alias"),text:$alias)
                    Toggle(t("auto"),isOn:$auto)
                    Button(t("save")) {
                        model.run("preference",["id":device.id,"auto":auto,"name":alias]); dismiss()
                    }
                }
                if let s=model.state,s.owner==s.id {
                    Button(t("remove"),role:.destructive) { removing=true }
                        .confirmationDialog(t("remove"),isPresented:$removing) {
                            Button(t("remove"),role:.destructive) { model.run("revoke",["id":device.id]);dismiss() }
                        }
                }
            }.navigationTitle(device.name)
                .toolbar { Button(t("close")) { dismiss() } }
        }.onAppear { alias=device.name;auto=device.auto }
    }
}
