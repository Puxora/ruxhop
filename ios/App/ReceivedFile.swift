import SwiftUI
import Photos
import UniformTypeIdentifiers

enum PhotoWriter {
    static func save(file: URL? = nil, png: Data? = nil) async throws {
        let access=await PHPhotoLibrary.requestAuthorization(for:.addOnly)
        guard access == .authorized || access == .limited else {throw ClientFailure("libraryDenied")}
        try await PHPhotoLibrary.shared().performChanges {
            let creation=PHAssetCreationRequest.forAsset()
            if let file {
                let isMovie=UTType(filenameExtension:file.pathExtension)?.conforms(to:.movie) == true
                creation.addResource(with:isMovie ? .video : .photo,fileURL:file,options:nil)
            } else if let png {
                creation.addResource(with:.photo,data:png,options:nil)
            }
        }
    }
}

private struct ExportFile: UIViewControllerRepresentable {
    let file:URL
    func makeUIViewController(context:Context) -> UIDocumentPickerViewController {
        UIDocumentPickerViewController(forExporting:[file],asCopy:true)
    }
    func updateUIViewController(_ uiViewController: UIDocumentPickerViewController,context:Context) {}
}

struct ReceivedFile: View {
    let url:URL
    @State private var export=false
    @State private var saving=false
    @State private var feedback:String?
    private var media:Bool {
        guard let type=UTType(filenameExtension:url.pathExtension) else {return false}
        return type.conforms(to:.image) || type.conforms(to:.movie)
    }
    var body: some View {
        HStack {
            ShareLink(item:url) {
                Text(url.lastPathComponent).lineLimit(1).truncationMode(.middle)
            }
            Spacer()
            Menu {
                if media {
                    Button { save() } label: {Label(t("savePhotos"),systemImage:"photo.on.rectangle")}
                }
                Button {export=true} label: {Label(t("saveFiles"),systemImage:"folder")}
            } label: {
                if saving { ProgressView() } else { Image(systemName:"square.and.arrow.down") }
            }.accessibilityLabel(t("save")).disabled(saving)
        }
        .buttonStyle(.borderless)
        .sheet(isPresented:$export){ ExportFile(file:url) }
        .alert(t("alert"),isPresented:Binding(get:{feedback != nil},set:{if !$0 { feedback=nil }})) {
            Button(t("close"),role:.cancel){}
        } message:{Text(feedback ?? "")}
    }
    private func save(){
        saving=true
        Task {
            defer { saving=false }
            do {try await PhotoWriter.save(file:url); feedback=t("saved")}
            catch {feedback=(error as? ClientFailure)?.localizedDescription ?? t("saveError")}
        }
    }
}