import SwiftUI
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
                if let code = invite.code {
                    Text(ServiceConfig.formatConnectionCode(code))
                        .font(.title2.monospacedDigit().weight(.semibold))
                }
                Text(t(account ? "grantHint" : "newinvite"))
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .padding(.horizontal, 12)
                Button {
                    UIPasteboard.general.setItems(
                        [["public.utf8-plain-text": invite.code ?? invite.ticket]],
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
        filter.message = Data(invite.qrPayload.utf8)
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
        let connection = ["ruxhop:connect:1:", "https://", "http://"]
        if anyCode { return connection + ["ruxhop:login:1:", "ruxhop:1:"] }
        return connection + [account ? "ruxhop:login:1:" : "ruxhop:1:"]
    }
    let result: (String?) -> Void
    @Environment(\.dismiss) var dismiss
    @State private var cameraAllowed = false
    @State private var starting = true
    @State private var finished = false

    var body: some View {
        NavigationStack {
            ZStack {
                Color.black.ignoresSafeArea(edges: .bottom)
                if cameraAllowed {
                    Scanner(prefixes: prefixes, previewReady: { starting = false }, result: finish)
                }
                if starting {
                    Color.black.ignoresSafeArea(edges: .bottom)
                    ProgressView(t("cameraStarting"))
                        .tint(.white)
                        .foregroundStyle(.white)
                }
            }
            .navigationTitle(t(account ? "scanAccount" : "scan"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                Button(t("cancel")) {
                    finished = true
                    dismiss()
                }
            }
        }
        .task { await prepareCamera() }
    }

    @MainActor
    private func prepareCamera() async {
        let allowed: Bool
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized:
            allowed = true
        case .notDetermined:
            allowed = await AVCaptureDevice.requestAccess(for: .video)
        default:
            allowed = false
        }
        guard !Task.isCancelled, !finished else { return }
        guard allowed else { finish(nil); return }
        cameraAllowed = true
    }

    private func finish(_ value: String?) {
        guard !finished else { return }
        finished = true
        result(value)
    }
}

private struct Scanner: UIViewControllerRepresentable {
    let prefixes: [String]
    let previewReady: () -> Void
    let result: (String?) -> Void

    func makeUIViewController(context: Context) -> ScannerController {
        ScannerController(prefixes: prefixes, previewReady: previewReady, result: result)
    }

    func updateUIViewController(_ controller: ScannerController, context: Context) {}

    static func dismantleUIViewController(_ controller: ScannerController, coordinator: ()) {
        controller.cancel()
    }
}

private final class ScannerController: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
    private let prefixes: [String]
    private let previewReady: () -> Void
    private let result: (String?) -> Void
    private let camera = ScanCamera()
    private lazy var previewLayer = AVCaptureVideoPreviewLayer(session: camera.session)
    private var startup: Task<Void, Never>?
    private var visible = false
    private var finished = false

    init(prefixes: [String], previewReady: @escaping () -> Void, result: @escaping (String?) -> Void) {
        self.prefixes = prefixes
        self.previewReady = previewReady
        self.result = result
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) is unavailable")
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        previewLayer.videoGravity = .resizeAspectFill
        view.layer.addSublayer(previewLayer)
        camera.setMetadataDelegate(self)
        view.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(focus(_:))))
        view.addGestureRecognizer(UIPinchGestureRecognizer(target: self, action: #selector(zoom(_:))))
        NotificationCenter.default.addObserver(
            self,
            selector: #selector(cameraFailed(_:)),
            name: AVCaptureSession.runtimeErrorNotification,
            object: camera.session
        )
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        previewLayer.frame = view.bounds
        orientPreview()
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        visible = true
        startup?.cancel()
        startup = Task { @MainActor [weak self] in
            guard let self, !Task.isCancelled else { return }
            await start()
        }
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        visible = false
        stop()
    }

    private func start() async {
        guard visible, !finished else { return }
        let running = await camera.start()
        guard visible, !finished, !Task.isCancelled else { return }
        guard running else { finish(nil); return }
        orientPreview()

        let deadline = ContinuousClock.now.advanced(by: .seconds(10))
        while !previewLayer.isPreviewing {
            guard !Task.isCancelled else { return }
            guard ContinuousClock.now < deadline else { finish(nil); return }
            do {
                try await Task.sleep(for: .milliseconds(40))
            } catch {
                return
            }
        }
        guard visible, !finished, !Task.isCancelled else { return }
        previewReady()
    }

    private func orientPreview() {
        guard let connection = previewLayer.connection,
              let orientation = view.window?.windowScene?.interfaceOrientation else { return }
        if #available(iOS 17.0, *) {
            let angle: CGFloat
            switch orientation {
            case .portrait: angle = 90
            case .portraitUpsideDown: angle = 270
            case .landscapeLeft: angle = 180
            case .landscapeRight: angle = 0
            default: return
            }
            if connection.isVideoRotationAngleSupported(angle) {
                connection.videoRotationAngle = angle
            }
        } else if let orientation = AVCaptureVideoOrientation(rawValue: orientation.rawValue),
                  connection.isVideoOrientationSupported {
            connection.videoOrientation = orientation
        }
    }

    private func stop() {
        startup?.cancel()
        startup = nil
        camera.stop()
    }

    func cancel() {
        finished = true
        stop()
    }

    private func finish(_ value: String?) {
        guard visible, !finished else { return }
        cancel()
        result(value)
    }

    nonisolated func metadataOutput(
        _ output: AVCaptureMetadataOutput,
        didOutput metadataObjects: [AVMetadataObject],
        from connection: AVCaptureConnection
    ) {
        let codes = metadataObjects.compactMap { ($0 as? AVMetadataMachineReadableCodeObject)?.stringValue }
        Task { @MainActor [weak self] in
            guard let self, let code = codes.first(where: { value in
                self.prefixes.contains(where: { value.hasPrefix($0) })
            }) else { return }
            finish(code)
        }
    }

    @objc private nonisolated func cameraFailed(_ notification: Notification) {
        Task { @MainActor [weak self] in self?.finish(nil) }
    }

    @objc private func focus(_ gesture: UITapGestureRecognizer) {
        let point = previewLayer.captureDevicePointConverted(fromLayerPoint: gesture.location(in: view))
        camera.focus(at: point)
    }

    @objc private func zoom(_ gesture: UIPinchGestureRecognizer) {
        guard gesture.state == .changed else { return }
        camera.zoom(by: gesture.scale)
        gesture.scale = 1
    }
}

private final class ScanCamera: @unchecked Sendable {
    let session = AVCaptureSession()
    private let output = AVCaptureMetadataOutput()
    // Configure and operate the session on this queue.
    private let queue = DispatchQueue(label: "app.ruxhop.qr-camera", qos: .userInitiated)
    private var device: AVCaptureDevice?

    @MainActor
    func setMetadataDelegate(_ delegate: AVCaptureMetadataOutputObjectsDelegate) {
        output.setMetadataObjectsDelegate(delegate, queue: .main)
    }

    func start() async -> Bool {
        await withCheckedContinuation { continuation in
            queue.async { [self] in
                guard device != nil || configure() else {
                    continuation.resume(returning: false)
                    return
                }
                if !session.isRunning { session.startRunning() }
                continuation.resume(returning: session.isRunning)
            }
        }
    }

    func stop() {
        queue.async { [self] in
            if session.isRunning { session.stopRunning() }
        }
    }

    private func configure() -> Bool {
        guard let camera = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back)
                ?? AVCaptureDevice.default(for: .video),
              let input = try? AVCaptureDeviceInput(device: camera) else { return false }
        session.beginConfiguration()
        defer { session.commitConfiguration() }
        guard session.canAddInput(input) else { return false }
        session.addInput(input)
        guard session.canAddOutput(output) else {
            session.removeInput(input)
            return false
        }
        session.addOutput(output)
        guard output.availableMetadataObjectTypes.contains(.qr) else {
            session.removeOutput(output)
            session.removeInput(input)
            return false
        }
        output.metadataObjectTypes = [.qr]
        device = camera
        return true
    }

    func focus(at point: CGPoint) {
        configureDevice { device in
            if device.isFocusPointOfInterestSupported, device.isFocusModeSupported(.autoFocus) {
                device.focusPointOfInterest = point
                device.focusMode = .autoFocus
            }
            if device.isExposurePointOfInterestSupported, device.isExposureModeSupported(.continuousAutoExposure) {
                device.exposurePointOfInterest = point
                device.exposureMode = .continuousAutoExposure
            }
        }
    }

    func zoom(by scale: CGFloat) {
        configureDevice { device in
            device.videoZoomFactor = min(
                max(device.videoZoomFactor * scale, device.minAvailableVideoZoomFactor),
                device.maxAvailableVideoZoomFactor
            )
        }
    }

    private func configureDevice(_ change: @escaping @Sendable (AVCaptureDevice) -> Void) {
        queue.async { [self] in
            guard let device, (try? device.lockForConfiguration()) != nil else { return }
            defer { device.unlockForConfiguration() }
            change(device)
        }
    }
}
