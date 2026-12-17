import SwiftUI
import VisionKit
import Vision
import CoreImage.CIFilterBuiltins
import AVFoundation

struct InviteCard: View {
    let invite: Invite
    var account = false
    @Environment(\.dismiss) var dismiss
    @State private var copied = false

    var body: some View {
        NavigationStack {
            VStack(spacing: 20) {
                Spacer(minLength: 8)
                if let image = code {
                    Image(uiImage: image)
                        .interpolation(.none)
                        .resizable()
                        .scaledToFit()
                        .frame(maxWidth: 240, maxHeight: 240)
                        .padding(18)
                        .background(Color.white, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
                        .shadow(color: .black.opacity(0.12), radius: 12, y: 4)
                }
                Text(t(account ? "grantHint" : "newinvite"))
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .padding(.horizontal, 12)
                Button {
                    UIPasteboard.general.setItems(
                        [["public.utf8-plain-text": invite.ticket]],
                        options: [.localOnly: true, .expirationDate: Date().addingTimeInterval(300)]
                    )
                    UIImpactFeedbackGenerator(style: .light).impactOccurred()
                    copied = true
                } label: {
                    Label(t(copied ? "copied" : "copy"), systemImage: copied ? "checkmark" : "doc.on.doc")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                Spacer(minLength: 8)
            }
            .padding(24)
            .navigationTitle(t(account ? "grantTitle" : "invite"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(t("close")) { dismiss() }
                }
            }
            .task(id: copied) {
                guard copied else { return }
                try? await Task.sleep(nanoseconds: 1_800_000_000)
                if !Task.isCancelled { copied = false }
            }
        }
    }

    private var code: UIImage? {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(invite.ticket.utf8)
        filter.correctionLevel = "M"
        guard let output = filter.outputImage,
              let bitmap = CIContext().createCGImage(output, from: output.extent) else { return nil }
        return UIImage(cgImage: bitmap)
    }
}

struct ScannerScreen: View {
    var account = false
    var anyCode = false
    private var prefixes: [String] {
        if anyCode { return ["ruxhop:login:1:", "ruxhop:1:"] }
        return [account ? "ruxhop:login:1:" : "ruxhop:1:"]
    }
    let result: (String?) -> Void
    @Environment(\.dismiss) var dismiss
    @State private var ready = false
    var body: some View {
        NavigationStack {
            Group {
                if ready { Scanner(prefixes: prefixes, result: result) }
                else { ProgressView() }
            }.navigationTitle(t(account ? "scanAccount" : "scan")).navigationBarTitleDisplayMode(.inline)
                .toolbar { Button(t("cancel")) { dismiss() } }
        }.task {
            let allowed = await AVCaptureDevice.requestAccess(for: .video)
            if allowed && DataScannerViewController.isSupported && DataScannerViewController.isAvailable {
                ready = true
            } else { result(nil) }
        }
    }
}

private struct Scanner: UIViewControllerRepresentable {
    var prefixes: [String]
    var result: (String?) -> Void
    func makeCoordinator() -> Coordinator { Coordinator(prefixes, result) }
    func makeUIViewController(context: Context) -> DataScannerViewController {
        let scanner = DataScannerViewController(
            recognizedDataTypes: [.barcode(symbologies: [.qr])],
            recognizesMultipleItems: false,
            isHighlightingEnabled: true
        )
        scanner.delegate = context.coordinator
        DispatchQueue.main.async {
            do { try scanner.startScanning() } catch { result(nil) }
        }
        return scanner
    }
    func updateUIViewController(_ scanner: DataScannerViewController, context: Context) {}
    static func dismantleUIViewController(_ scanner: DataScannerViewController, coordinator: Coordinator) {
        scanner.stopScanning()
    }
    @MainActor final class Coordinator: NSObject, DataScannerViewControllerDelegate {
        let result: (String?) -> Void
        let prefixes: [String]
        init(_ prefixes: [String], _ result: @escaping (String?) -> Void) {
            self.prefixes = prefixes
            self.result = result
        }
        func dataScanner(_ scanner: DataScannerViewController, didAdd addedItems: [RecognizedItem], allItems: [RecognizedItem]) {
            for item in addedItems {
                guard case .barcode(let barcode) = item,
                      let text = barcode.payloadStringValue,
                      prefixes.contains(where: { text.hasPrefix($0) }) else { continue }
                scanner.stopScanning()
                result(text)
                return
            }
        }
    }
}
