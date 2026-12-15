import SwiftUI
import UniformTypeIdentifiers

struct DevicesScreen: View {
    @ObservedObject var model: DeviceModel
    let state: DeviceState
    let onOpenTransfers: () -> Void

    @AppStorage("showOfflineDevices") private var showOffline = false
    @State private var grant: Invite?
    @State private var destination: Device?
    @State private var sendTarget: Device?
    @State private var pickingFiles = false
    @State private var pickingMedia = false
    @State private var editing: Device?
    @State private var isRefreshing = false

    private var sortedDevices: [Device] { state.devices.sortedForDisplay() }
    private var onlineDevices: [Device] { sortedDevices.filter(\.online) }
    private var offlineDevices: [Device] { sortedDevices.filter { !$0.online } }
    private var canAddDevice: Bool {
        state.center?.blocked == false || (state.id == state.owner && !state.devices.isEmpty)
    }

    var body: some View {
        NavigationStack {
            List {
                // Local device identity & connection summary card
                Section {
                    if let name = state.me {
                        LocalDeviceRow(name: name, deviceID: state.id).id(state.id)
                    }
                    HStack(spacing: 8) {
                        Image(systemName: "lock.shield")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        Text(String(format: t("e2eStatus"), t(state.internet ? "lanAndWan" : "lanOnly")))
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        Spacer()
                        if !state.devices.isEmpty {
                            Text(
                                onlineDevices.isEmpty
                                    ? String(format: t("deviceCountOnly"), state.devices.count)
                                    : String(format: t("onlineSummary"), state.devices.count, onlineDevices.count)
                            )
                            .font(.caption.monospacedDigit())
                            .foregroundStyle(onlineDevices.isEmpty ? Color.secondary : Color.green)
                        }
                    }
                    if state.center?.disconnected == true {
                        Label(t("centerOffline"), systemImage: "icloud.slash")
                            .font(.footnote)
                            .foregroundStyle(.orange)
                    }
                }

                // Active transfer pill card when a transfer is running
                if let activeJob = state.jobs.first {
                    Section {
                        Button(action: onOpenTransfers) {
                            VStack(alignment: .leading, spacing: 6) {
                                HStack(spacing: 8) {
                                    Image(systemName: activeJob.incoming ? "arrow.down.circle.fill" : "arrow.up.circle.fill")
                                        .foregroundStyle(Color.accentColor)
                                    Text(activeJob.name)
                                        .font(.subheadline.weight(.medium))
                                        .foregroundStyle(.primary)
                                        .lineLimit(1)
                                    Spacer()
                                    Text(t(activeJob.status))
                                        .font(.caption.weight(.medium))
                                        .foregroundStyle(Color.accentColor)
                                }
                                if activeJob.size > 0 {
                                    ProgressView(value: Double(min(activeJob.done, activeJob.size)), total: Double(activeJob.size))
                                }
                            }
                            .padding(.vertical, 2)
                        }
                    }
                } else if model.sending {
                    Section {
                        HStack(spacing: 10) {
                            ProgressView()
                            Text(t("sending"))
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                        }
                    }
                }

                if state.devices.isEmpty {
                    Section {
                        EmptyStateCard(icon: "laptopcomputer.and.iphone", title: t("empty"), subtitle: t("sub"))
                        if state.id == state.owner {
                            Button {
                                model.run("invite")
                            } label: {
                                Label(t("invite"), systemImage: "plus.circle.fill")
                                    .frame(maxWidth: .infinity)
                            }
                        }
                    }
                    if state.center == nil {
                        AccountEntry(model: model)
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
                        } footer: {
                            Text(t("sub"))
                        }
                    } else {
                        Section {} footer: {
                            Text(t("sub"))
                        }
                    }
                }
            }
            .listStyle(.insetGrouped)
            .navigationTitle(t("home"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .navigationBarLeading) {
                    Button {
                        Task { await triggerRefresh() }
                    } label: {
                        if isRefreshing {
                            ProgressView()
                        } else {
                            Image(systemName: "arrow.clockwise")
                        }
                    }
                    .disabled(isRefreshing)
                    .accessibilityLabel(t("refresh"))
                }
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
                sendTarget = device
            } label: {
                DeviceRowView(device: device)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(model.sending)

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
