import SwiftUI
import UniformTypeIdentifiers

private enum DeviceFilterMode: String, CaseIterable, Identifiable {
    case all
    case online

    var id: String { rawValue }
    var titleKey: String {
        switch self {
        case .all: return "deviceFilterAll"
        case .online: return "deviceFilterOnline"
        }
    }
}

struct DevicesScreen: View {
    @ObservedObject var model: DeviceModel
    let state: DeviceState
    @ObservedObject private var orderStore = DeviceOrderStore.shared

    @State private var destination: Device?
    @State private var sendTarget: Device?
    @State private var pickingFiles = false
    @State private var pickingMedia = false
    @State private var editing: Device?
    @State private var isRefreshing = false
    @State private var searchOpen = false
    @State private var searchQuery = ""
    @State private var filterMode: DeviceFilterMode = .all
    @FocusState private var searchFocused: Bool

    private var orderedDevices: [Device] {
        _ = orderStore.revision
        return orderStore.ordered(state.devices, center: state.center, owner: state.owner)
    }

    private var hasActiveFilter: Bool {
        filterMode != .all || !searchQuery.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    private var filteredDevices: [Device] {
        orderedDevices.filter { device in
            if filterMode == .online && !isDeviceOnline(device) { return false }
            return matchesDevice(device, query: searchQuery)
        }
    }

    private func isDeviceOnline(_ device: Device) -> Bool {
        device.online || device.centerOnline == true || device.link != nil
    }

    private func compactText(_ value: String) -> String {
        value.lowercased().filter { !$0.isWhitespace && $0 != "-" }
    }

    private func matchesDevice(_ device: Device, query raw: String) -> Bool {
        let q = raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return true }
        if device.name.lowercased().contains(q) || device.id.lowercased().contains(q) {
            return true
        }
        let compactQ = compactText(q)
        guard !compactQ.isEmpty else { return true }
        return compactText(device.name).contains(compactQ) || compactText(device.id).contains(compactQ)
    }

    private func resetFilter() {
        searchQuery = ""
        filterMode = .all
    }

    private func openDeviceAction(_ device: Device) {
        if model.sendingPeers[device.id] != nil {
            model.activeTab = .transfers
        } else {
            sendTarget = device
        }
    }

    var body: some View {
        NavigationStack {
            List {
                // Local device identity card (hidden while filtering to focus target devices)
                if !hasActiveFilter || state.center?.disconnected == true {
                    Section {
                        if !hasActiveFilter, let name = state.me {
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
                }

                if searchOpen && !state.devices.isEmpty {
                    Section {
                        HStack(spacing: 8) {
                            Image(systemName: "magnifyingglass")
                                .foregroundStyle(.secondary)
                            TextField(t("deviceSearchPlaceholder"), text: $searchQuery)
                                .focused($searchFocused)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                .submitLabel(.search)
                                .task {
                                    searchFocused = true
                                }
                                .onSubmit {
                                    if filteredDevices.count == 1, let sole = filteredDevices.first {
                                        searchFocused = false
                                        openDeviceAction(sole)
                                    }
                                }
                            if !searchQuery.isEmpty {
                                Button {
                                    searchQuery = ""
                                } label: {
                                    Image(systemName: "xmark.circle.fill")
                                        .foregroundStyle(.secondary)
                                }
                                .buttonStyle(.plain)
                            }
                        }
                        Picker("", selection: $filterMode) {
                            ForEach(DeviceFilterMode.allCases) { mode in
                                Text(t(mode.titleKey)).tag(mode)
                            }
                        }
                        .pickerStyle(.segmented)
                        .listRowInsets(EdgeInsets(top: 6, leading: 16, bottom: 8, trailing: 16))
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
                } else if filteredDevices.isEmpty {
                    Section {
                        VStack(spacing: 10) {
                            Text(t("deviceNoMatch"))
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                            if hasActiveFilter {
                                Button(t("deviceClearSearch")) {
                                    resetFilter()
                                }
                                .font(.footnote.weight(.medium))
                            }
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 18)
                    }
                } else {
                    Section {
                        ForEach(filteredDevices) { device in
                            deviceRow(device)
                                .moveDisabled(hasActiveFilter)
                        }
                        .onMove { source, destination in
                            guard !hasActiveFilter else { return }
                            orderStore.move(
                                fromOffsets: source,
                                toOffset: destination,
                                in: state.devices,
                                center: state.center,
                                owner: state.owner
                            )
                        }
                    } header: {
                        HStack {
                            Text("\(t("tabDevices")) · \(filteredDevices.count)")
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
                    HStack(spacing: 14) {
                        if !state.devices.isEmpty {
                            Button {
                                withAnimation(.easeOut(duration: 0.2)) {
                                    searchOpen.toggle()
                                    if !searchOpen {
                                        searchFocused = false
                                        resetFilter()
                                    }
                                }
                            } label: {
                                Image(systemName: searchOpen ? "xmark.circle" : "magnifyingglass")
                            }
                            .accessibilityLabel(t("deviceSearch"))
                        }

                        Button {
                            model.activeTab = .home
                        } label: {
                            Image(systemName: "plus")
                        }
                        .accessibilityLabel(t("invite"))
                    }
                }
            }
            .onChange(of: state.devices.isEmpty) { empty in
                if empty {
                    searchFocused = false
                    searchOpen = false
                    resetFilter()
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
                openDeviceAction(device)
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
    }

    private func triggerRefresh() async {
        guard !isRefreshing else { return }
        isRefreshing = true
        defer { isRefreshing = false }
        await model.manualRefresh()
    }
}
