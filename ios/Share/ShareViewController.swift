import UIKit
import SwiftUI
import UniformTypeIdentifiers

@MainActor
final class ShareViewController: UIViewController {
    private let client = DeviceClient()
    private let model = ShareModel()
    private var files: [URL] = []
    private var pollTask: Task<Void, Never>?
    private let folder = FileManager.default.temporaryDirectory
        .appendingPathComponent(UUID().uuidString, isDirectory: true)

    override func viewDidLoad() {
        super.viewDidLoad()
        let sheet = ShareList(
            model: model,
            send: { [weak self] device in
                self?.send(device)
            },
            close: { [weak self] in
                self?.finish(cancel: true)
            }
        )
        let host = UIHostingController(rootView: sheet)
        addChild(host)
        view.addSubview(host.view)
        host.view.frame = view.bounds
        host.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        host.didMove(toParent: self)
        Task { await prepare() }
    }

    private func prepare() async {
        do {
            let state = try await client.start(share: true)
            guard !state.devices.isEmpty else { throw ClientFailure("notpaired") }
            model.devices = state.devices
            model.center = state.center
            startPolling()

            let items = extensionContext?.inputItems as? [NSExtensionItem] ?? []
            let providers = items.flatMap { $0.attachments ?? [] }
            guard (1...30).contains(providers.count) else { throw ClientFailure("unsupported") }
            var totalSize: Int64 = 0
            for provider in providers {
                guard let type = provider.registeredTypeIdentifiers.first(where: {
                    UTType($0)?.conforms(to: .data) == true && $0 != UTType.fileURL.identifier
                }) else { throw ClientFailure("unsupported") }
                let file = try await Self.stage(provider, type, folder)
                files.append(file)
                totalSize += Int64((try? file.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0)
            }
            model.totalCount = files.count
            model.totalBytes = totalSize
            model.loading = false
        } catch {
            model.message = (error as? ClientFailure)?.localizedDescription ?? t("failed")
            model.loading = false
        }
    }

    private func startPolling() {
        pollTask?.cancel()
        pollTask = Task { [weak self] in
            while let self, !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 800_000_000)
                guard !Task.isCancelled else { return }
                if let next = try? await self.client.call("view") {
                    self.model.devices = next.devices
                    self.model.center = next.center
                    if let job = next.jobs.first(where: { !$0.incoming }) {
                        self.model.activeFileName = job.name
                        self.model.activeDone = job.done
                        self.model.activeSize = job.size
                    }
                }
            }
        }
    }

    // Providers can revoke their temporary URL immediately after the completion block returns.
    private static func stage(_ provider: NSItemProvider, _ type: String, _ base: URL) async throws -> URL {
        try await withCheckedThrowingContinuation { continuation in
            let suggested = provider.suggestedName
            provider.loadFileRepresentation(forTypeIdentifier: type) { url, _ in
                do {
                    guard let url else { throw ClientFailure("unsupported") }
                    let dir = base.appendingPathComponent(UUID().uuidString, isDirectory: true)
                    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
                    let candidate = (suggested ?? url.lastPathComponent) as NSString
                    var name = candidate.lastPathComponent
                    if name.isEmpty || name.hasPrefix(".") || name.contains("/") { name = UUID().uuidString }
                    if (name as NSString).pathExtension.isEmpty {
                        let ext = UTType(type)?.preferredFilenameExtension ?? url.pathExtension
                        if !ext.isEmpty { name += "." + ext }
                    }
                    if name.utf8.count > 220 {
                        let ext = (name as NSString).pathExtension
                        name = String(name.prefix(44)) + (ext.isEmpty || ext.utf8.count > 32 ? "" : "." + ext)
                    }
                    let target = dir.appendingPathComponent(name)
                    try FileManager.default.copyItem(at: url, to: target)
                    continuation.resume(returning: target)
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    private func send(_ device: Device) {
        guard !model.sending, !files.isEmpty else { return }
        model.sending = true
        model.targetName = device.name
        model.sentCount = 0
        model.message = nil
        Task {
            do {
                let batch = FileBatch(files)
                var index = 0
                while let file = files.first {
                    model.activeFileName = file.lastPathComponent
                    try await client.send(file, to: device.id, batch: batch.info(index))
                    index += 1
                    files.removeFirst()
                    model.sentCount = index
                }
                finish(cancel: false)
            } catch {
                model.sending = false
                model.targetName = nil
                model.message = t("senderror")
            }
        }
    }

    private func finish(cancel: Bool) {
        pollTask?.cancel()
        pollTask = nil
        Task {
            await client.close()
            try? FileManager.default.removeItem(at: folder)
            if cancel {
                extensionContext?.cancelRequest(withError: CocoaError(.userCancelled))
            } else {
                extensionContext?.completeRequest(returningItems: nil, completionHandler: nil)
            }
        }
    }
}

@MainActor private final class ShareModel: ObservableObject {
    @Published var devices: [Device] = []
    @Published var center: CenterState?
    @Published var loading = true
    @Published var sending = false
    @Published var message: String?
    @Published var totalCount = 0
    @Published var totalBytes: Int64 = 0
    @Published var sentCount = 0
    @Published var targetName: String?
    @Published var activeFileName: String?
    @Published var activeDone: Int64 = 0
    @Published var activeSize: Int64 = 0
}

private struct ShareList: View {
    @ObservedObject var model: ShareModel
    let send: (Device) -> Void
    let close: () -> Void

    private var sortedDevices: [Device] { model.devices.sortedForDisplay() }
    private var onlineDevices: [Device] { sortedDevices.filter(\.online) }
    private var offlineDevices: [Device] { sortedDevices.filter { !$0.online } }

    var body: some View {
        NavigationStack {
            Group {
                if model.sending {
                    sendingView
                } else {
                    deviceListView
                }
            }
            .navigationTitle(t("sender"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(t("cancel"), action: close)
                        .disabled(model.sending)
                }
            }
        }
    }

    private var sendingView: some View {
        VStack(spacing: 16) {
            Spacer()
            if let name = model.targetName {
                Text(
                    model.totalCount > 1
                        ? String(
                            format: t("shareSendingTitle"),
                            name,
                            min(model.sentCount + 1, model.totalCount),
                            model.totalCount
                        )
                        : String(format: t("sendOptions"), name)
                )
                .font(.headline)
            }
            if let fileName = model.activeFileName {
                Text(fileName)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .padding(.horizontal, 28)
            }
            if model.activeSize > 0 {
                ProgressView(
                    value: Double(min(model.activeDone, model.activeSize)),
                    total: Double(model.activeSize)
                )
                .tint(Color.accentColor)
                .padding(.horizontal, 40)
            } else {
                ProgressView()
                    .tint(Color.accentColor)
            }
            Spacer()
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color(.systemGroupedBackground))
    }

    private var deviceListView: some View {
        List {
            if let message = model.message {
                Section {
                    Label(message, systemImage: "exclamationmark.triangle")
                        .font(.subheadline)
                        .foregroundStyle(.orange)
                }
            }

            if model.loading {
                Section {
                    HStack(spacing: 10) {
                        ProgressView()
                        Text(t("loading"))
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                }
            } else if model.totalCount > 0 {
                Section {
                    HStack(spacing: 10) {
                        Image(systemName: "doc.on.doc.fill")
                            .foregroundStyle(Color.accentColor)
                        Text(String(format: t("shareFilesReady"), model.totalCount))
                            .font(.subheadline.weight(.medium))
                        Spacer()
                        if model.totalBytes > 0 {
                            Text(ByteCountFormatter.string(fromByteCount: model.totalBytes, countStyle: .file))
                                .font(.caption.monospacedDigit())
                                .foregroundStyle(.secondary)
                        }
                    }
                }
            }

            if !onlineDevices.isEmpty {
                Section("\(t("onlineDevices")) · \(onlineDevices.count)") {
                    ForEach(onlineDevices) { device in
                        Button { send(device) } label: {
                            DeviceRowView(device: device, center: model.center, showChevron: true)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .disabled(model.loading || model.totalCount == 0)
                    }
                }
            }

            if !offlineDevices.isEmpty {
                Section("\(t("offlineDevices")) · \(offlineDevices.count)") {
                    ForEach(offlineDevices) { device in
                        Button { send(device) } label: {
                            DeviceRowView(device: device, center: model.center, showChevron: true)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .disabled(model.loading || model.totalCount == 0)
                    }
                }
            }
        }
        .listStyle(.insetGrouped)
        .scrollIndicators(.hidden)
    }
}
