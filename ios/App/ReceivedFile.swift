import SwiftUI
import Photos
import UIKit
import UniformTypeIdentifiers

enum PhotoWriter {
    static func save(file: URL? = nil, png: Data? = nil) async throws {
        let access = await PHPhotoLibrary.requestAuthorization(for: .addOnly)
        guard access == .authorized || access == .limited else { throw ClientFailure("libraryDenied") }
        try await PHPhotoLibrary.shared().performChanges {
            let creation = PHAssetCreationRequest.forAsset()
            if let file {
                let isMovie = UTType(filenameExtension: file.pathExtension)?.conforms(to: .movie) == true
                creation.addResource(with: isMovie ? .video : .photo, fileURL: file, options: nil)
            } else if let png {
                creation.addResource(with: .photo, data: png, options: nil)
            }
        }
    }
}

enum ImagePasteboard {
    private static let maxImageBytes: Int64 = 25 * 1024 * 1024

    static func isCopyableImage(_ url: URL) -> Bool {
        guard let type = UTType(filenameExtension: url.pathExtension) else { return false }
        return type.conforms(to: .image) && type != .svg
    }

    @MainActor
    static func copy(url: URL) throws {
        guard FileManager.default.fileExists(atPath: url.path) else {
            throw ClientFailure("missing")
        }
        let size = (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize).map(Int64.init) ?? 0
        guard size > 0, size <= maxImageBytes else {
            throw ClientFailure(size > maxImageBytes ? "limit" : "missing")
        }
        let data = try Data(contentsOf: url)
        let type = UTType(filenameExtension: url.pathExtension)
        if type == .gif {
            UIPasteboard.general.setData(data, forPasteboardType: UTType.gif.identifier)
            return
        }
        guard let image = UIImage(data: data) else {
            throw ClientFailure("unsupported")
        }
        UIPasteboard.general.image = image
    }
}

private struct ExportFile: UIViewControllerRepresentable {
    let file: URL
    func makeUIViewController(context: Context) -> UIDocumentPickerViewController {
        UIDocumentPickerViewController(forExporting: [file], asCopy: true)
    }
    func updateUIViewController(_ uiViewController: UIDocumentPickerViewController, context: Context) {}
}

struct ReceivedFile: View {
    let url: URL
    var onNotify: ((String) -> Void)? = nil
    @State private var export = false
    @State private var saving = false
    @State private var copied = false
    @State private var feedback: String?

    private var isImage: Bool { ImagePasteboard.isCopyableImage(url) }
    private var media: Bool {
        guard let type = UTType(filenameExtension: url.pathExtension) else { return false }
        return type.conforms(to: .image) || type.conforms(to: .movie)
    }

    var body: some View {
        HStack(spacing: 8) {
            ShareLink(item: url) {
                Text(url.lastPathComponent).lineLimit(1).truncationMode(.middle)
            }
            Spacer(minLength: 6)
            if isImage {
                Button {
                    copyImage()
                } label: {
                    Image(systemName: copied ? "checkmark" : "doc.on.doc")
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(copied ? Color.green : Color.secondary)
                        .frame(width: 30, height: 30)
                        .background(Color(.tertiarySystemFill), in: Circle())
                }
                .accessibilityLabel(t("copyImage"))
            }
            Menu {
                ShareLink(item: url) {
                    Label(t("share"), systemImage: "square.and.arrow.up")
                }
                if media {
                    Button { save() } label: { Label(t("savePhotos"), systemImage: "photo.on.rectangle") }
                }
                Button { export = true } label: { Label(t("saveFiles"), systemImage: "folder") }
            } label: {
                if saving {
                    ProgressView()
                        .frame(width: 30, height: 30)
                } else {
                    Image(systemName: "ellipsis")
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(Color.secondary)
                        .frame(width: 30, height: 30)
                        .background(Color(.tertiarySystemFill), in: Circle())
                }
            }
            .accessibilityLabel(t("moreActions"))
            .disabled(saving)
        }
        .buttonStyle(.borderless)
        .sheet(isPresented: $export) { ExportFile(file: url) }
        .alert(t("alert"), isPresented: Binding(get: { feedback != nil }, set: { if !$0 { feedback = nil } })) {
            Button(t("close"), role: .cancel) {}
        } message: { Text(feedback ?? "") }
    }

    private func notify(_ text: String) {
        if let onNotify {
            onNotify(text)
        } else {
            feedback = text
        }
    }

    private func copyImage() {
        do {
            try ImagePasteboard.copy(url: url)
            UIImpactFeedbackGenerator(style: .light).impactOccurred()
            copied = true
            notify(t("imageCopied"))
            Task {
                try? await Task.sleep(nanoseconds: 1_500_000_000)
                copied = false
            }
        } catch {
            notify((error as? ClientFailure)?.localizedDescription ?? t("failed"))
        }
    }

    private func save() {
        saving = true
        Task {
            defer { saving = false }
            do { try await PhotoWriter.save(file: url); notify(t("saved")) }
            catch { notify((error as? ClientFailure)?.localizedDescription ?? t("saveError")) }
        }
    }
}
