import SwiftUI
import UniformTypeIdentifiers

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
    func show(_ error: Error) {
        message = (error as? ClientFailure)?.localizedDescription ?? t("failed")
    }
    func run(_ op: String, _ fields: [String:Any] = [:]) {
        Task {
            do { state = try await client.call(op,fields) }
            catch { show(error) }
        }
    }
    func center(_ request:[String:Any]) {
        Task {
            do { state = try await client.account(request) }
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
                let batch=FileBatch(urls)
                for (index,file) in urls.enumerated() {
                    try await client.send(file, to:peer, batch:batch.info(index))
                }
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
    @State private var grant: Invite?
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
                    if s.center?.blocked == true { Form { AccountEntry(model:model) } }
                    else if s.revoked {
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
                    if s.center?.blocked == false {
                        Button { Task {
                            do { grant=try await model.client.grant() }
                            catch { model.show(error) }
                        }} label: { Label(t("grantTitle"),systemImage:"plus") }
                    } else if s.id == s.owner && !s.devices.isEmpty {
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
        .sheet(item:$grant) { InviteCard(invite:$0,account:true) }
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
            AccountEntry(model:model)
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
                if let name = s.me {
                    LocalDeviceRow(name: name, deviceID: s.id).id(s.id)
                }
                if s.center?.disconnected == true { Text(t("centerOffline")).foregroundStyle(.secondary) }
                if s.devices.isEmpty {
                    Text(t("empty")).foregroundStyle(.secondary)
                    if s.id == s.owner { Button(t("invite")) { model.run("invite") } }
                }
                ForEach(s.devices) { d in
                    HStack {
                        Image(systemName:d.icon)
                        VStack(alignment:.leading) {
                            Text(d.name)
                            Text(d.connectionLabel).font(.caption).foregroundStyle(.secondary)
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
            if s.devices.isEmpty && s.center == nil { AccountEntry(model:model) }
            NavigationLink { ClipboardScreen(model:model) } label: {
                Label(t("clipboard"),systemImage:"doc.on.clipboard")
            }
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
                ForEach(received(s),id:\.self) { url in ReceivedFile(url:url) }
            }
        }.refreshable {
            if s.center != nil {
                do { model.state = try await model.client.account(["op":"list"]) }
                catch { model.show(error) }
            }
            model.run("refresh")
        }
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
                AccountEntry(model:model)
                Text(s.me ?? "")
                Text(s.id).font(.caption.monospaced()).textSelection(.enabled)
                Section {
                    Toggle(t("online"),isOn:Binding(get:{s.internet},set:model.changeNetwork))
                } footer: {Text(t(s.center?.relay == nil ? "netnote" : "centerNetwork"))}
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
                ConnectionInfo(device:model.state?.devices.first(where:{$0.id==device.id}) ?? device)
                if device.kind != "web" || model.state?.center != nil {
                    TextField(t("alias"),text:$alias)
                    if device.kind != "web" { Toggle(t("auto"),isOn:$auto) }
                    Button(t("save")) {
                        Task {
                            do {
                                if model.state?.center != nil && alias != device.name {
                                    model.state=try await model.client.account(["op":"rename","target":device.id,"name":alias])
                                }
                                if device.kind != "web" {
                                    model.state=try await model.client.call("preference",["id":device.id,"auto":auto,"name":alias])
                                }
                                dismiss()
                            } catch { dismiss(); model.show(error) }
                        }
                    }
                }
                if let s=model.state,s.owner==s.id || s.center != nil {
                    Button(t("remove"),role:.destructive) { removing=true }
                        .confirmationDialog(t("remove"),isPresented:$removing) {
                            Button(t("remove"),role:.destructive) {
                                if s.center != nil { model.center(["op":"remove","target":device.id]) }
                                else { model.run("revoke",["id":device.id]) }
                                dismiss()
                            }
                        }
                }
            }.navigationTitle(device.name)
                .toolbar { Button(t("close")) { dismiss() } }
        }.onAppear { alias=device.name;auto=device.auto }
    }
}
