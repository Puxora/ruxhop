import SwiftUI
import UniformTypeIdentifiers

struct DevicesScreen: View {
    @ObservedObject var model: DeviceModel
    let state: DeviceState

    @AppStorage("showOfflineDevices") private var showOffline = false
    @State private var grant: Invite?
    @State private var destination: Device?
    @State private var sendTarget: Device?
    @State private var pickingFiles = false
    @State private var pickingMedia = false
    @State private var editing: Device?
    @State private var isRefreshing = false
    @State private var showingJoin = false

    private var sortedDevices: [Device] { state.devices.sortedForDisplay() }
    private var onlineDevices: [Device] { sortedDevices.filter(\.online) }
    private var offlineDevices: [Device] { sortedDevices.filter { !$0.online } }
    private var canAddDevice: Bool {
        state.center?.blocked == false || (state.id == state.owner && !state.devices.isEmpty)
    }

    var body: some View {
        NavigationStack {
            List {
                if state.center == nil {
                    Section {
                        NavigationLink {
                            CenterLogin(model: model)
                        } label: {
                            HStack(spacing: 12) {
                                RoundedRectangle(cornerRadius: 10, style: .continuous)
                                    .fill(Color.accentColor.opacity(0.14))
                                    .frame(width: 38, height: 38)
                                    .overlay {
                                        Image(systemName: "globe")
                                            .font(.system(size: 16, weight: .semibold))
                                            .foregroundStyle(Color.accentColor)
                                    }
                                Text(t("signIn"))
                                    .font(.body.weight(.medium))
                                    .foregroundStyle(.primary)
                            }
                            .padding(.vertical, 2)
                        }
                    }
                }

                // Local device identity card
                Section {
                    if let name = state.me {
                        LocalDeviceRow(
                            name: name,
                            statusText: "\(t("onlineNow")) · \(t(state.internet ? "lanAndWan" : "lanOnly"))"
                        )
                        .id(state.id)
                    }
                    if state.center?.disconnected == true {
                        Label(t("centerOffline"), systemImage: "icloud.slash")
                            .font(.footnote)
                            .foregroundStyle(.orange)
                    }
                }

                if state.devices.isEmpty {
                    Section {
                        EmptyStateCard(
                            icon: "laptopcomputer.and.iphone",
                            title: t("empty"),
                            actionTitle: state.id == state.owner || state.center?.blocked == false ? t("invite") : nil,
                            actionIcon: "plus",
                            action: (state.id == state.owner || state.center?.blocked == false) ? {
                                if state.center?.blocked == false {
                                    Task {
                                        do { grant = try await model.client.grant() }
                                        catch { model.show(error) }
                                    }
                                } else {
                                    model.run("invite")
                                }
                            } : nil,
                            secondaryActionTitle: state.center == nil ? t("joinDevice") : nil,
                            secondaryActionIcon: "qrcode.viewfinder",
                            secondaryAction: state.center == nil ? { showingJoin = true } : nil
                        )
                    }
                } else {
                    // Online devices section (expanded by default)
                    Section {
                        if onlineDevices.isEmpty {
                            HStack(spacing: 10) {
                                Image(systemName: "wifi.exclamationmark")
                                    .foregroundStyle(.secondary)
                                Text(t("noOnlineDevices"))
                                    .font(.subheadline)
                                    .foregroundStyle(.secondary)
                            }
                            .padding(.vertical, 4)
                        } else {
                            ForEach(onlineDevices) { device in
                                deviceRow(device)
                            }
                        }
                    } header: {
                        HStack {
                            Text("\(t("onlineDevices")) · \(onlineDevices.count)")
                            Spacer()
                        }
                    }

                    // Collapsible offline devices section (Shadowrocket-inspired)
                    if !offlineDevices.isEmpty {
                        Section {
                            DisclosureGroup(
                                isExpanded: Binding(
                                    get: { onlineDevices.isEmpty ? true : showOffline },
                                    set: { showOffline = $0 }
                                )
                            ) {
                                ForEach(offlineDevices) { device in
                                    deviceRow(device)
                                }
                            } label: {
                                HStack(spacing: 8) {
                                    Image(systemName: "moon.zzz")
                                        .font(.subheadline)
                                        .foregroundStyle(.secondary)
                                    Text(t("offlineDevices"))
                                        .font(.subheadline.weight(.medium))
                                        .foregroundStyle(.secondary)
                                    Spacer()
                                    Text("\(offlineDevices.count)")
                                        .font(.caption.monospacedDigit())
                                        .foregroundStyle(.secondary)
                                }
                            }
                        }
                    }
                }
            }
            .listStyle(.insetGrouped)
            .scrollIndicators(.hidden)
            .navigationTitle(t("home"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .navigationBarTrailing) {
                    if canAddDevice {
                        Button {
                            if state.center?.blocked == false {
                                Task {
                                    do { grant = try await model.client.grant() }
                                    catch { model.show(error) }
                                }
                            } else {
                                model.run("invite")
                            }
                        } label: {
                            Image(systemName: "plus")
                        }
                        .accessibilityLabel(t(state.center?.blocked == false ? "grantTitle" : "invite"))
                    }
                }
            }
            .refreshable {
                await triggerRefresh()
            }
            .confirmationDialog(
                sendTarget.map { String(format: t("sendOptions"), $0.name) } ?? t("send"),
                isPresented: Binding(get: { sendTarget != nil }, set: { if !$0 { sendTarget = nil } }),
                titleVisibility: .visible
            ) {
                if let target = sendTarget {
                    Button {
                        destination = target
                        sendTarget = nil
                        pickingMedia = true
                    } label: {
                        Label(t("sendPhotos"), systemImage: "photo.on.rectangle")
                    }
                    Button {
                        destination = target
                        sendTarget = nil
                        pickingFiles = true
                    } label: {
                        Label(t("sendFiles"), systemImage: "doc")
                    }
                    Button(t("deviceInfo")) {
                        editing = target
                        sendTarget = nil
                    }
                    Button(t("cancel"), role: .cancel) { sendTarget = nil }
                }
            }
            .sheet(item: $grant) { InviteCard(invite: $0, account: true) }
            .sheet(item: $editing) { DeviceDetails(device: $0, model: model) }
            .sheet(isPresented: $showingJoin) {
                JoinGroupSheet(model: model, deviceName: state.me ?? t("device"))
            }
            .sheet(isPresented: $pickingMedia) {
                MediaPicker { urls, folder in
                    pickingMedia = false
                    if let peer = destination, !urls.isEmpty {
                        model.send(urls, to: peer.id, cleanupFolder: folder)
                    } else if let folder {
                        try? FileManager.default.removeItem(at: folder)
                    }
                } onError: { error in
                    pickingMedia = false
                    model.show(error)
                }
            }
            .fileImporter(isPresented: $pickingFiles, allowedContentTypes: [.item], allowsMultipleSelection: true) { result in
                if case .success(let files) = result, let peer = destination {
                    model.send(files, to: peer.id)
                } else if case .failure(let error) = result {
                    model.show(error)
                }
            }
        }
    }

    private func deviceRow(_ device: Device) -> some View {
        HStack(spacing: 8) {
            Button {
                if model.sending {
                    model.activeTab = .transfers
                } else {
                    sendTarget = device
                }
            } label: {
                DeviceRowView(device: device)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)

            Button {
                editing = device
            } label: {
                Image(systemName: "info.circle")
                    .font(.system(size: 18))
                    .foregroundStyle(Color.accentColor)
                    .frame(width: 32, height: 32)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.borderless)
            .accessibilityLabel(t("deviceInfo"))
        }
        .contextMenu {
            Button {
                destination = device
                pickingMedia = true
            } label: {
                Label(t("sendPhotos"), systemImage: "photo.on.rectangle")
            }
            Button {
                destination = device
                pickingFiles = true
            } label: {
                Label(t("sendFiles"), systemImage: "doc")
            }
            Button {
                editing = device
            } label: {
                Label(t("deviceInfo"), systemImage: "info.circle")
            }
        }
    }

    private func triggerRefresh() async {
        guard !isRefreshing else { return }
        isRefreshing = true
        defer { isRefreshing = false }
        await model.manualRefresh()
    }
}

private struct JoinGroupSheet: View {
    @ObservedObject var model: DeviceModel
    let deviceName: String

    @Environment(\.dismiss) private var dismiss
    @State private var invitation = ""
    @State private var scanner = false

    private var trimmed: String {
        invitation.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Button {
                        scanner = true
                    } label: {
                        Label(t("scan"), systemImage: "qrcode.viewfinder")
                    }
                    TextField(t("paste"), text: $invitation)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                }
                Section {
                    Button {
                        model.run("join", ["name": deviceName, "kind": "phone", "ticket": trimmed])
                        dismiss()
                    } label: {
                        HStack {
                            Spacer()
                            Text(t("join"))
                                .fontWeight(.semibold)
                            Spacer()
                        }
                    }
                    .disabled(trimmed.isEmpty)
                }
            }
            .navigationTitle(t("join"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(t("cancel")) { dismiss() }
                }
            }
            .sheet(isPresented: $scanner) {
                ScannerScreen { value in
                    scanner = false
                    if let value {
                        invitation = value
                    } else {
                        model.message = t("perm")
                    }
                }
            }
        }
    }
}
