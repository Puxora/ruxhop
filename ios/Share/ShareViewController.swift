import UIKit
import SwiftUI
import UniformTypeIdentifiers

@MainActor
final class ShareViewController: UIViewController {
    private let client = DeviceClient()
    private let model = ShareModel()
    private var files: [URL] = []
    private let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)

    override func viewDidLoad() {
        super.viewDidLoad()
        let sheet = ShareList(model: model, send: { [weak self] device in
            self?.send(device)
        }, close: { [weak self] in
            self?.finish(cancel: true)
        })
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
            let items = extensionContext?.inputItems as? [NSExtensionItem] ?? []
            let providers = items.flatMap { $0.attachments ?? [] }
            guard (1...30).contains(providers.count) else { throw ClientFailure("unsupported") }
            for provider in providers {
                guard let type = provider.registeredTypeIdentifiers.first(where: {
                    UTType($0)?.conforms(to: .data) == true && $0 != UTType.fileURL.identifier
                }) else { throw ClientFailure("unsupported") }
                let file = try await Self.stage(provider, type, folder)
                files.append(file)
            }
            model.count = files.count
            model.devices = state.devices
            model.loading = false
        } catch {
            model.message = (error as? ClientFailure)?.localizedDescription ?? t("failed")
            model.loading = false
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
                        name = String(name.prefix(44)) + (ext.isEmpty || ext.utf8.count>32 ? "" : "." + ext)
                    }
                    let target = dir.appendingPathComponent(name)
                    try FileManager.default.copyItem(at: url, to: target)
                    continuation.resume(returning: target)
                } catch { continuation.resume(throwing: error) }
            }
        }
    }

    private func send(_ device: Device) {
        guard !model.sending else { return }
        model.sending = true
        model.message = nil
        Task {
            do {
                let batch = FileBatch(files)
                var index=0
                while let file = files.first {
                    try await client.send(file, to: device.id, batch:batch.info(index))
                    index += 1
                    files.removeFirst()
                    model.count = files.count
                }
                finish(cancel: false)
            } catch {
                model.sending = false
                model.message = t("senderror")
            }
        }
    }
    private func finish(cancel: Bool) {
        Task {
            await client.close()
            try? FileManager.default.removeItem(at: folder)
            if cancel { extensionContext?.cancelRequest(withError: CocoaError(.userCancelled)) }
            else { extensionContext?.completeRequest(returningItems: nil, completionHandler: nil) }
        }
    }
}

@MainActor private final class ShareModel: ObservableObject {
    @Published var devices: [Device] = []
    @Published var loading = true
    @Published var sending = false
    @Published var message: String?
    @Published var count = 0
}

private struct ShareList: View {
    @ObservedObject var model: ShareModel
    let send: (Device) -> Void
    let close: () -> Void
    var body: some View {
        NavigationStack {
            List {
                if let message = model.message { Text(message).foregroundStyle(.secondary) }
                if model.loading { ProgressView(t("loading")) }
                if model.sending { ProgressView(t("sending")) }
                if !model.devices.isEmpty {
                    Section(String(format: t("count"), model.count)) {
                        ForEach(model.devices) { device in
                            Button { send(device) } label: {
                                HStack {
                                    Label(device.name, systemImage: device.icon)
                                    Spacer()
                                    Image(systemName: "paperplane")
                                }
                            }.disabled(model.sending)
                        }
                    }
                }
            }
            .navigationTitle(t("sender"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { Button(t("cancel"), action: close).disabled(model.sending) }
        }
    }
}
