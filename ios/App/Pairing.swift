import SwiftUI
import VisionKit
import Vision
import CoreImage.CIFilterBuiltins
import AVFoundation

struct InviteCard: View {
    let invite: Invite
    @Environment(\.dismiss) var dismiss
    var body: some View {
        VStack(spacing: 18) {
            Text(t("invite")).font(.title2.bold())
            if let image = code {
                Image(uiImage:image).interpolation(.none).resizable().scaledToFit().frame(maxWidth:300)
            }
            Text(t("newinvite")).font(.callout)
            Button(t("copy")) {
                UIPasteboard.general.setItems([["public.utf8-plain-text":invite.ticket]],
                                             options:[.localOnly:true,.expirationDate:Date().addingTimeInterval(300)])
            }.buttonStyle(.borderedProminent)
            Button(t("close")) { dismiss() }
        }.padding()
    }
    private var code: UIImage? {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(invite.ticket.utf8)
        filter.correctionLevel = "M"
        guard let output = filter.outputImage,
              let bitmap = CIContext().createCGImage(output,from:output.extent) else {return nil}
        return UIImage(cgImage:bitmap)
    }
}

struct ScannerScreen: View {
    let result: (String?) -> Void
    @Environment(\.dismiss) var dismiss
    @State private var ready = false
    var body: some View {
        NavigationStack {
            Group {
                if ready { Scanner(result:result) }
                else { ProgressView() }
            }.navigationTitle(t("scan")).navigationBarTitleDisplayMode(.inline)
                .toolbar { Button(t("cancel")){dismiss()} }
        }.task {
            let allowed = await AVCaptureDevice.requestAccess(for:.video)
            if allowed && DataScannerViewController.isSupported && DataScannerViewController.isAvailable {
                ready = true
            } else { result(nil) }
        }
    }
}

private struct Scanner: UIViewControllerRepresentable {
    var result:(String?) -> Void
    func makeCoordinator()->Coordinator { Coordinator(result) }
    func makeUIViewController(context:Context)->DataScannerViewController {
        let scanner = DataScannerViewController(recognizedDataTypes:[.barcode(symbologies:[.qr])],
            recognizesMultipleItems:false, isHighlightingEnabled:true)
        scanner.delegate = context.coordinator
        DispatchQueue.main.async {
            do {try scanner.startScanning()} catch {result(nil)}
        }
        return scanner
    }
    func updateUIViewController(_ scanner:DataScannerViewController,context:Context){}
    static func dismantleUIViewController(_ scanner:DataScannerViewController,coordinator:Coordinator) {
        scanner.stopScanning()
    }
    @MainActor final class Coordinator:NSObject,DataScannerViewControllerDelegate {
        let result:(String?) -> Void
        init(_ result:@escaping(String?) -> Void){self.result=result}
        func dataScanner(_ scanner:DataScannerViewController,didAdd addedItems:[RecognizedItem],allItems:[RecognizedItem]){
            for item in addedItems {
                guard case .barcode(let barcode)=item,
                      let text=barcode.payloadStringValue,text.hasPrefix("relayleaf:1:") else{continue}
                scanner.stopScanning()
                result(text)
                return
            }
        }
    }
}
