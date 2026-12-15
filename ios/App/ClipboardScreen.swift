import SwiftUI
import PhotosUI

struct ClipboardScreen: View {
    @ObservedObject var model: DeviceModel
    @State private var text=""
    @State private var photo: PhotosPickerItem?
    @State private var image: Preview?
    @State private var pending=false
    @State private var copied:String?
    private struct Preview: Identifiable {
        let id: String
        let png: Data
        let picture: UIImage
    }
    var body: some View {
        List {
            Section {
                TextField(t("clipInput"),text:$text,axis:.vertical).lineLimit(1...5)
                HStack {
                    PhotosPicker(selection:$photo,matching:.images) {
                        Label(t("selectPicture"),systemImage:"photo")
                    }
                    Spacer()
                    Button(t("send")){sendText()}.disabled(text.trimmingCharacters(in:.whitespacesAndNewlines).isEmpty)
                }.buttonStyle(.borderless)
            }.disabled(pending)
            Section {
                if pending { ProgressView() }
                ForEach(model.state?.clipboard ?? []) { item in
                    HStack {
                        VStack(alignment:.leading,spacing:6) {
                            Text(item.peerName).font(.caption).foregroundStyle(.secondary)
                            if item.hasImage {
                                Button {preview(item)} label:{Label(t("preview"),systemImage:"photo")}
                            } else {Text(item.text ?? "").lineLimit(5).textSelection(.enabled)}
                        }
                        Spacer()
                        Button {copy(item)} label:{
                            Image(systemName:copied == item.id ? "checkmark" : "doc.on.doc")
                        }.accessibilityLabel(t("copyClip"))
                    }
                    .buttonStyle(.borderless).disabled(pending)
                    .swipeActions {
                        Button(t("delete"),role:.destructive){model.run("clipboardRemove",["id":item.id])}
                    }
                }
            }
        }.navigationTitle(t("clipboard"))
        .onChange(of:photo){ selection in
            if let selection { sendImage(selection) }
        }
        .sheet(item:$image) { value in
            NavigationStack {
                ClipboardPicture(image: value.picture)
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement:.cancellationAction) {
                            Button(t("close")){image=nil}
                        }
                        ToolbarItem(placement:.primaryAction) {
                            Button(t("savePhotos")){
                                image=nil
                                Task {
                                    do {try await PhotoWriter.save(png:value.png);model.message=t("saved")}
                                    catch {model.message=(error as? ClientFailure)?.localizedDescription ?? t("saveError")}
                                }
                            }
                        }
                    }
            }
        }
    }

    private func sendText() {
        let value=text
        pending=true
        Task {
            defer {pending=false}
            do {
                model.state=try await model.client.call("clipboardSend",["kind":"text/plain","text":value])
                if text==value {text=""}
            } catch {model.show(error)}
        }
    }
    private func sendImage(_ selection:PhotosPickerItem) {
        pending=true
        Task {
            defer { photo=nil; pending=false }
            do {
                guard let data=try await selection.loadTransferable(type:Data.self),
                      let picture=UIImage(data:data), let png=picture.pngData() else {throw ClientFailure("unsupported")}
                guard png.count<=10*1024*1024 else {throw ClientFailure("limit")}
                model.state=try await model.client.call("clipboardSend",[
                    "kind":"image/png","width":Int(picture.size.width*picture.scale),
                    "height":Int(picture.size.height*picture.scale),"data":png.base64EncodedString()
                ])
            } catch {model.show(error)}
        }
    }
    private func preview(_ item:Clip) {
        pending=true
        Task {
            defer {pending=false}
            do {
                let png=try await model.client.loadImage(item.id)
                guard let picture=UIImage(data:png) else {throw ClientFailure("unsupported")}
                image=Preview(id:item.id,png:png,picture:picture)
            } catch {model.show(error)}
        }
    }
    private func copy(_ item:Clip) {
        pending=true
        Task {
            do {
                if item.hasImage {
                    let png=try await model.client.loadImage(item.id)
                    UIPasteboard.general.setData(png,forPasteboardType:"public.png")
                } else { UIPasteboard.general.string=item.text }
                copied=item.id
            } catch {model.show(error)}
            pending=false
            try? await Task.sleep(nanoseconds:1_500_000_000)
            if copied==item.id {copied=nil}
        }
    }
}