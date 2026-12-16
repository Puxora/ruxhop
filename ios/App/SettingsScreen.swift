import SwiftUI

struct SettingsScreen: View {
    @ObservedObject var model: DeviceModel
    @State private var copiedID = false
    @State private var confirmClear = false

    private var appVersion: String {
        (Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String) ?? "0.5.2"
    }

    var body: some View {
        NavigationStack {
            Form {
                if let s = model.state {
                    AccountEntry(model: model)

                    Section(t("sectionThisDevice")) {
                        if let name = s.me {
                            LabeledContent {
                                Text(name)
                                    .foregroundStyle(.secondary)
                            } label: {
                                settingsLabel(t("name"), icon: UIDevice.current.userInterfaceIdiom == .pad ? "ipad" : "iphone")
                            }
                        }

                        Button {
                            UIPasteboard.general.string = s.id
                            UIImpactFeedbackGenerator(style: .light).impactOccurred()
                            copiedID = true
                        } label: {
                            HStack(spacing: 10) {
                                settingsLabel(t("deviceID"), icon: "number")
                                Spacer(minLength: 8)
                                Text(shortID(s.id))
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
                }
            }
            .scrollIndicators(.hidden)
            .navigationTitle(t("tabSettings"))
            .navigationBarTitleDisplayMode(.inline)
            .confirmationDialog(t("clearConfirm"), isPresented: $confirmClear, titleVisibility: .visible) {
                Button(t("clear"), role: .destructive) {
                    model.run("clear")
                }
                Button(t("cancel"), role: .cancel) {}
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

    private func shortID(_ id: String) -> String {
        guard id.count > 17 else { return id }
        return String(format: t("shortDeviceID"), String(id.prefix(8)), String(id.suffix(8)))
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

                ConnectionInfo(device: liveDevice)

                if canEdit {
                    Section(t("deviceSettings")) {
                        TextField(t("alias"), text: $alias)
                        if device.kind != "web" && !(model.state?.autoAll ?? true) {
                            Toggle(t("auto"), isOn: $auto)
                        }
                    }
                }

                if let s = model.state, s.owner == s.id || s.center != nil {
                    Section {
                        Button(t("remove"), role: .destructive) { removing = true }
                            .confirmationDialog(t("remove"), isPresented: $removing, titleVisibility: .visible) {
                                Button(t("remove"), role: .destructive) {
                                    if s.center != nil { model.center(["op": "remove", "target": device.id]) }
                                    else { model.run("revoke", ["id": device.id]) }
                                    dismiss()
                                }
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
