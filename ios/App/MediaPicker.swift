import SwiftUI
import PhotosUI
import UniformTypeIdentifiers

struct MediaPicker: UIViewControllerRepresentable {
    let onFinish: ([URL], URL?) -> Void
    let onError: (Error) -> Void

    func makeCoordinator() -> Coordinator {
        Coordinator(onFinish: onFinish, onError: onError)
    }

    func makeUIViewController(context: Context) -> PHPickerViewController {
        var config = PHPickerConfiguration(photoLibrary: .shared())
        config.selectionLimit = 30
        config.filter = .any(of: [.images, .videos])
        let picker = PHPickerViewController(configuration: config)
        picker.delegate = context.coordinator
        return picker
    }

    func updateUIViewController(_ uiViewController: PHPickerViewController, context: Context) {}

    final class Coordinator: NSObject, PHPickerViewControllerDelegate {
        let onFinish: ([URL], URL?) -> Void
        let onError: (Error) -> Void

        init(onFinish: @escaping ([URL], URL?) -> Void, onError: @escaping (Error) -> Void) {
            self.onFinish = onFinish
            self.onError = onError
        }

        func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
            picker.dismiss(animated: true)
            guard !results.isEmpty else {
                onFinish([], nil)
                return
            }
            let folder = FileManager.default.temporaryDirectory
                .appendingPathComponent("ruxhop-media-\(UUID().uuidString)", isDirectory: true)
            Task {
                do {
                    var urls: [URL] = []
                    for item in results {
                        let provider = item.itemProvider
                        guard let typeID = provider.registeredTypeIdentifiers.first(where: {
                            UTType($0)?.conforms(to: .movie) == true || UTType($0)?.conforms(to: .image) == true
                        }) ?? provider.registeredTypeIdentifiers.first else {
                            continue
                        }
                        let url = try await Self.stage(provider: provider, typeID: typeID, base: folder)
                        urls.append(url)
                    }
                    await MainActor.run {
                        self.onFinish(urls, folder)
                    }
                } catch {
                    try? FileManager.default.removeItem(at: folder)
                    await MainActor.run {
                        self.onError(error)
                    }
                }
            }
        }

        private static func stage(provider: NSItemProvider, typeID: String, base: URL) async throws -> URL {
            try await withCheckedThrowingContinuation { continuation in
                let suggested = provider.suggestedName
                provider.loadFileRepresentation(forTypeIdentifier: typeID) { url, error in
                    if let error {
                        continuation.resume(throwing: error)
                        return
                    }
                    guard let url else {
                        continuation.resume(throwing: ClientFailure("unsupported"))
                        return
                    }
                    do {
                        let dir = base.appendingPathComponent(UUID().uuidString, isDirectory: true)
                        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
                        let raw = ((suggested ?? url.lastPathComponent) as NSString).lastPathComponent
                        var name = (raw.isEmpty || raw.hasPrefix(".") || raw.contains("/")) ? UUID().uuidString : raw
                        if (name as NSString).pathExtension.isEmpty {
                            let ext = UTType(typeID)?.preferredFilenameExtension ?? url.pathExtension
                            if !ext.isEmpty { name += "." + ext }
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
    }
}
