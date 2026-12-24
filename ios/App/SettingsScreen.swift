import SwiftUI

struct SettingsScreen: View {
    @ObservedObject var model: DeviceModel
    @ObservedObject private var service = ServiceConfig.shared
    @State private var confirmClear = false
    @State private var confirmSignOut = false
    @State private var signingOut = false
    @State private var confirmLeaveGroup = false
    @State private var grant: Invite?
    @State private var testingServer = false
    @State private var serverProbeOK: Bool?

    private var appVersion: String {
        (Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String) ?? "0.5.12"
    }

    var body: some View {
        NavigationStack {
            Form {
                if let s = model.state {
                    serviceSection

                    AccountEntry(
                        model: model,
                        showSignOut: false,
                        deviceName: s.me,
                        deviceID: s.id,
                        onGrant: s.center?.blocked == false ? {
                            Task {
                                do { grant = try await model.client.grant() }
                                catch { model.show(error) }
                            }
                        } : nil,
                        onRename: s.center?.blocked == false ? { newName in
                            model.center(["op": "rename", "target": s.id, "name": newName])
                        } : nil
                    )

                    Section {
                        Toggle(isOn: Binding(
                            get: { s.autoAll ?? true },
                            set: { model.run("autoAll", ["value": $0]) }
                        )) {
                            settingsLabel(t("autoReceiveAll"), icon: "tray.and.arrow.down")
                        }

                        Toggle(isOn: Binding(
                            get: { s.internet },
                            set: model.changeNetwork
                        )) {
                            settingsLabel(t("online"), icon: "globe")
                        }

                        if let pool = s.center?.pool, s.center?.blocked == false {
                            Toggle(isOn: Binding(
                                get: { pool.community },
                                set: { model.center(["op": "pool", "community": $0, "region": pool.region]) }
                            )) {
                                settingsLabel(t("communityRelay"), icon: "network")
                            }
                        }
                    } header: {
                        Text(t("sectionTransfer"))
                    } footer: {
                        Text(t(s.center?.relay == nil ? "netnote" : "centerNetwork"))
                    }

                    Section(t("sectionData")) {
                        Button(role: .destructive) {
                            confirmClear = true
                        } label: {
                            Label(t("clear"), systemImage: "trash")
                        }
                    }

                    Section(t("sectionAbout")) {
                        LabeledContent {
                            Text("v\(appVersion)")
                                .font(.subheadline.monospacedDigit())
                                .foregroundStyle(.secondary)
                        } label: {
                            settingsLabel(t("version"), icon: "info.circle")
                        }
                    }

                    if let center = s.center {
                        Section {
                            Button(role: .destructive) {
                                confirmSignOut = true
                            } label: {
                                HStack(spacing: 10) {
                                    if signingOut {
                                        ProgressView()
                                            .controlSize(.small)
                                        Text(t("signingOut"))
                                    } else {
                                        Label(t("signOut"), systemImage: "rectangle.portrait.and.arrow.right")
                                    }
                                }
                            }
                            .disabled(signingOut)
                            .confirmationDialog(t("signOutConfirm"), isPresented: $confirmSignOut, titleVisibility: .visible) {
                                Button(t("signOut"), role: .destructive) {
                                    guard !signingOut else { return }
                                    signingOut = true
                                    Task {
                                        defer { signingOut = false }
                                        do {
                                            let next = try await model.client.account(
                                                center.blocked ? ["op": "leave"] : ["op": "remove", "target": s.id]
                                            )
                                            model.applyExternal(next)
                                        } catch {
                                            model.show(error)
                                        }
                                    }
                                }
                                Button(t("cancel"), role: .cancel) {}
                            }
                        }
                    } else if s.me != nil && !s.devices.isEmpty {
                        Section {
                            Button(role: .destructive) {
                                confirmLeaveGroup = true
                            } label: {
                                Label(t("leaveGroup"), systemImage: "rectangle.portrait.and.arrow.right")
                            }
                            .confirmationDialog(t("leaveGroupConfirm"), isPresented: $confirmLeaveGroup, titleVisibility: .visible) {
                                Button(t("leaveGroup"), role: .destructive) {
                                    model.leaveLocalGroup()
                                }
                                Button(t("cancel"), role: .cancel) {}
                            }
                        }
                    }
                }
            }
            .scrollIndicators(.hidden)
            .navigationTitle(t("tabSettings"))
            .navigationBarTitleDisplayMode(.inline)
            .sheet(item: $grant) { InviteCard(invite: $0, account: true) }
            .confirmationDialog(t("clearConfirm"), isPresented: $confirmClear, titleVisibility: .visible) {
                Button(t("clear"), role: .destructive) {
                    model.run("clear")
                }
                Button(t("cancel"), role: .cancel) {}
            }
        }
    }

    private var serviceSection: some View {
        Section(t("serviceSection")) {
            Picker(t("serviceSection"), selection: $service.mode) {
                Text(t("serviceOfficial")).tag(ServiceMode.official)
                Text(t("serviceSelfhosted")).tag(ServiceMode.selfhosted)
            }
            .pickerStyle(.segmented)
            .listRowInsets(EdgeInsets(top: 8, leading: 16, bottom: 8, trailing: 16))

            if service.mode == .selfhosted {
                HStack(spacing: 10) {
                    TextField(
                        text: $service.customURL,
                        prompt: Text(verbatim: "https://center.example.com")
                    ) {
                        EmptyView()
                    }
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .keyboardType(.URL)
                    .onChange(of: service.customURL) { _ in
                        serverProbeOK = nil
                    }

                    Button {
                        Task {
                            testingServer = true
                            serverProbeOK = await service.testCustomServer()
                            testingServer = false
                        }
                    } label: {
                        if testingServer {
                            ProgressView()
                                .controlSize(.small)
                        } else if let ok = serverProbeOK {
                            Text(t(ok ? "serviceConnected" : "serviceFailed"))
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(ok ? Color.green : Color.red)
                        } else {
                            Text(t("serviceTest"))
                                .font(.subheadline.weight(.medium))
                        }
                    }
                    .buttonStyle(.borderless)
                    .disabled(testingServer || service.customURL.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
        }
    }

    private func settingsLabel(_ title: String, icon: String) -> some View {
        Label {
            Text(title)
        } icon: {
            Image(systemName: icon)
                .foregroundStyle(Color.accentColor)
        }
    }
}

struct DeviceDetails: View {
    let device: Device
    @ObservedObject var model: DeviceModel
    @Environment(\.dismiss) private var dismiss
    @State private var alias = ""
    @State private var auto = false
    @State private var removing = false
    @State private var saving = false
    @State private var copiedID = false

    private var liveDevice: Device {
        model.state?.devices.first(where: { $0.id == device.id }) ?? device
    }

    private var canEdit: Bool {
        device.kind != "web" || model.state?.center != nil
    }

    var body: some View {
        NavigationStack {
            Form {
                Section(t("deviceInfo")) {
                    Button {
                        UIPasteboard.general.string = device.id
                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                        copiedID = true
                    } label: {
                        HStack(spacing: 10) {
                            Text(t("deviceID"))
                                .foregroundStyle(.primary)
                            Spacer()
                            Text(shortID(device.id))
                                .font(.caption.monospaced())
                                .foregroundStyle(.secondary)
                            Image(systemName: copiedID ? "checkmark" : "doc.on.doc")
                                .font(.footnote)
                                .foregroundStyle(copiedID ? Color.green : Color.accentColor)
                        }
                    }
                    .task(id: copiedID) {
                        guard copiedID else { return }
                        try? await Task.sleep(nanoseconds: 1_800_000_000)
                        if !Task.isCancelled { copiedID = false }
                    }
                }

                ConnectionInfo(device: liveDevice, center: model.state?.center)

                if canEdit {
                    Section(t("deviceSettings")) {
                        TextField(t("alias"), text: $alias)
                        if device.kind != "web" && !(model.state?.autoAll ?? true) {
                            Toggle(t("auto"), isOn: $auto)
                        }
                    }
                }

                if let s = model.state {
                    Section {
                        Button(t("remove"), role: .destructive) { removing = true }
                            .confirmationDialog(t("remove"), isPresented: $removing, titleVisibility: .visible) {
                                Button(t("remove"), role: .destructive) {
                                    if s.center != nil { model.center(["op": "remove", "target": device.id]) }
                                    else { model.run("revoke", ["id": device.id]) }
                                    dismiss()
                                }
                                Button(t("cancel"), role: .cancel) {}
                            }
                    }
                }
            }
            .scrollIndicators(.hidden)
            .navigationTitle(liveDevice.name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(t("close")) { dismiss() }
                }
                if canEdit {
                    ToolbarItem(placement: .confirmationAction) {
                        Button(t("save")) { saveChanges() }
                            .fontWeight(.semibold)
                            .disabled(saving || alias.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    }
                }
            }
        }
        .onAppear {
            alias = device.name
            auto = device.auto
        }
    }

    private func saveChanges() {
        let trimmed = alias.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, !saving else { return }
        saving = true
        Task {
            defer { saving = false }
            do {
                if model.state?.center != nil && trimmed != device.name {
                    model.state = try await model.client.account(["op": "rename", "target": device.id, "name": trimmed])
                }
                if device.kind != "web" {
                    model.state = try await model.client.call("preference", ["id": device.id, "auto": auto, "name": trimmed])
                }
                dismiss()
            } catch {
                dismiss()
                model.show(error)
            }
        }
    }

    private func shortID(_ id: String) -> String {
        guard id.count > 17 else { return id }
        return String(format: t("shortDeviceID"), String(id.prefix(8)), String(id.suffix(8)))
    }
}
