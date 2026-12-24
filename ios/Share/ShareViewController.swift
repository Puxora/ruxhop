import UIKit
import SwiftUI

@MainActor
final class ShareViewController: UIViewController {
    private let client = DeviceClient()
    private let model = ShareModel()
    private var files: [URL] = []
    private var prepareTask: Task<Void, Never>?
    private var finishing = false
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
        prepareTask = Task { await prepare() }
    }

    private func prepare() async {
        do {
            let state = try await client.start(share: true)
            try Task.checkCancellation()
            guard !state.devices.isEmpty else { throw ClientFailure("notpaired") }
            model.devices = DeviceOrderStore.shared.ordered(state.devices, center: state.center, owner: state.owner)
            model.center = state.center
            model.owner = state.owner
            startPolling()

            let items = extensionContext?.inputItems as? [NSExtensionItem] ?? []
            let providers = items.flatMap { $0.attachments ?? [] }
            let staged = try await ProviderFiles.prepare(providers, media: false, in: folder) { [weak self] progress in
                guard let self, self.model.loading, !self.finishing,
                      progress.index >= (self.model.preparation?.index ?? 0) else { return }
                self.model.preparation = progress
            }
            let batch = try await FileBatch(staged)
            try Task.checkCancellation()
            files = staged
            model.totalCount = files.count
            model.totalBytes = batch.sizes.reduce(0, +)
            model.loading = false
        } catch {
            guard !Task.isCancelled else { return }
            model.message = FilePreparation.message(for: error)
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
                    self.model.devices = DeviceOrderStore.shared.ordered(next.devices, center: next.center, owner: next.owner)
                    self.model.center = next.center
                    self.model.owner = next.owner
                    if let job = next.jobs.first(where: { !$0.incoming }) {
                        self.model.activeStatus = job.status
                        self.model.activeFileName = job.name
                        self.model.activeDone = job.processed
                        self.model.activeSize = job.size
                    } else {
                        self.model.resetProgress()
                    }
                }
            }
        }
    }

    private func send(_ device: Device) {
        guard !model.sending, !model.loading, !finishing, !files.isEmpty else { return }
        model.resetProgress()
        model.sending = true
        model.targetName = device.name
        model.sentCount = 0
        model.message = nil
        Task {
            do {
                let selection = files
                var saved = Set<Int>()
                defer { files = selection.indices.filter { !saved.contains($0) }.map { selection[$0] } }
                try await client.sendFiles(selection, to: device.id, browser: device.kind == "web", saved: { index in
                    saved.insert(index)
                    model.sentCount = saved.count
                })
                finish(cancel: false)
            } catch {
                model.sending = false
                model.targetName = nil
                model.message = t("senderror")
            }
        }
    }

    private func finish(cancel: Bool) {
        guard !finishing else { return }
        finishing = true
        prepareTask?.cancel()
        pollTask?.cancel()
        pollTask = nil
        Task {
            await prepareTask?.value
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
    @Published var owner: String?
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
    @Published var preparation: FilePreparation?
    @Published var activeStatus = "connecting"

    func resetProgress() {
        activeSize = 0
        activeDone = 0
        activeFileName = nil
        activeStatus = "connecting"
    }

    var phase: String {
        switch activeStatus {
        case "hashing": return t("statusHashing")
        case "verifying": return t("statusVerifying")
        case "waiting", "offered": return t("statusWaiting")
        case "sending": return t("statusSending")
        default: return t("connecting")
        }
    }
}

private struct ShareList: View {
    @ObservedObject var model: ShareModel
    let send: (Device) -> Void
    let close: () -> Void

    private var orderedDevices: [Device] {
        DeviceOrderStore.shared.ordered(model.devices, center: model.center, owner: model.owner)
    }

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
            HStack {
                Text(model.phase)
                if model.activeSize > 0 && (model.activeStatus == "hashing" || model.activeStatus == "sending") {
                    let fraction = Double(min(model.activeDone, model.activeSize)) / Double(model.activeSize)
                    Text(fraction, format: .percent.precision(.fractionLength(0))).monospacedDigit()
                }
            }
            .font(.subheadline)
            if model.activeSize > 0 && (model.activeStatus == "hashing" || model.activeStatus == "sending") {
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
                    if let progress = model.preparation {
                        PreparationRow(progress: progress)
                    } else {
                        ProgressView(t("loading"))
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

            if !orderedDevices.isEmpty {
                Section("\(t("tabDevices")) · \(orderedDevices.count)") {
                    ForEach(orderedDevices) { device in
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
