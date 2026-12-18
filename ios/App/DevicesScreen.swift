import SwiftUI
import UniformTypeIdentifiers

struct DevicesScreen: View {
    @ObservedObject var model: DeviceModel
    let state: DeviceState

    @State private var destination: Device?
    @State private var sendTarget: Device?
    @State private var pickingFiles = false
    @State private var pickingMedia = false
    @State private var editing: Device?
    @State private var isRefreshing = false

    private var orderedDevices: [Device] {
        DeviceOrderStore.shared.ordered(state.devices, center: state.center, owner: state.owner)
    }

    var body: some View {
        NavigationStack {
            List {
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
                            actionTitle: t("invite"),
                            actionIcon: "plus",
                            action: {
                                model.activeTab = .home
                            }
                        )
                    }
                } else {
                    Section {
                        ForEach(orderedDevices) { device in
                            deviceRow(device)
                        }
                    } header: {
                        HStack {
                            Text("\(t("tabDevices")) · \(orderedDevices.count)")
                            Spacer()
                        }
                    }
                }
            }
            .listStyle(.insetGrouped)
            .scrollIndicators(.hidden)
            .navigationTitle(t("tabDevices"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .navigationBarTrailing) {
                    Button {
                        model.activeTab = .home
                    } label: {
                        Image(systemName: "plus")
                    }
                    .accessibilityLabel(t("invite"))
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
        let activity = model.sendingPeers[device.id].map { progress in
            progress.count == 1 ? t("statusSending") : String(format: t("sentCount"), progress.saved, progress.count)
        }
        return HStack(spacing: 8) {
            Button {
                if activity != nil {
                    model.activeTab = .transfers
                } else {
                    sendTarget = device
                }
            } label: {
                DeviceRowView(device: device, center: state.center, activity: activity)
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
