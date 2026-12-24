import SwiftUI
import UniformTypeIdentifiers

struct FilePreparation: Sendable {
    enum Phase: Sendable { case reading, copying, starting }

    let count: Int
    var index = 1
    var name: String?
    var phase: Phase = .reading
    var copied: Int64 = 0
    var total: Int64 = 0

    var title: String {
        switch phase {
        case .reading: return t("readingFile")
        case .copying: return t("preparingFile")
        case .starting: return t("connecting")
        }
    }

    var fraction: Double? {
        guard total > 0, copied <= total else { return nil }
        return Double(copied) / Double(total)
    }

    static func message(for error: Error) -> String {
        let failure = error as NSError
        if (failure.domain == NSCocoaErrorDomain && failure.code == CocoaError.fileWriteOutOfSpace.rawValue)
            || (failure.domain == NSPOSIXErrorDomain && failure.code == Int(ENOSPC)) {
            return t("preparationSpace")
        }
        return (error as? ClientFailure)?.localizedDescription ?? t("preparationFailed")
    }
}

struct PreparationRow: View {
    let progress: FilePreparation
    var peer: String? = nil
    var cancel: (() -> Void)? = nil

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                VStack(alignment: .leading, spacing: 3) {
                    if let name = progress.name, !name.isEmpty {
                        Text(name).font(.subheadline.weight(.medium)).lineLimit(1).truncationMode(.middle)
                    }
                    HStack(spacing: 6) {
                        Text(progress.title)
                        if progress.count > 1 && progress.phase != .starting {
                            Text(String(format: t("preparingPosition"), progress.index, progress.count))
                                .monospacedDigit()
                        }
                        if let peer {
                            Text(String(format: t("toPeer"), peer)).lineLimit(1)
                        }
                    }
                    .font(.caption)
                    .foregroundStyle(.secondary)
                }
                Spacer(minLength: 4)
                if let cancel, progress.phase != .starting {
                    Button(action: cancel) {
                        Image(systemName: "xmark.circle.fill").font(.title3)
                            .frame(width: 40, height: 40)
                    }
                    .accessibilityLabel(t("cancel"))
                    .buttonStyle(.borderless)
                }
            }
            if let fraction = progress.fraction {
                HStack {
                    ProgressView(value: fraction)
                    Text(fraction, format: .percent.precision(.fractionLength(0)))
                        .font(.caption.monospacedDigit())
                }
            } else {
                HStack {
                    ProgressView().controlSize(.small)
                    if progress.copied > 0 {
                        Text(ByteCountFormatter.string(fromByteCount: progress.copied, countStyle: .file))
                            .font(.caption.monospacedDigit())
                    }
                }
            }
        }
    }
}

/// A provider may revoke its URL when its callback returns. Copy inside that
/// callback, keeping a single bounded buffer and a cancellation point per chunk.
enum ProviderFiles {
    typealias Report = @MainActor (FilePreparation) -> Void

    @MainActor
    static func prepare(_ providers: [NSItemProvider], media: Bool, in folder: URL,
                        report: @escaping Report) async throws -> [URL] {
        guard (1...30).contains(providers.count) else { throw ClientFailure("unsupported") }
        var files: [URL] = []
        for (offset, provider) in providers.enumerated() {
            try Task.checkCancellation()
            let id = provider.registeredTypeIdentifiers.first { identifier in
                guard let type = UTType(identifier) else { return false }
                if media { return type.conforms(to: .movie) || type.conforms(to: .image) }
                return type.conforms(to: .data) && identifier != UTType.fileURL.identifier
            } ?? (media ? provider.registeredTypeIdentifiers.first : nil)
            guard let id else { throw ClientFailure("unsupported") }
            let state = FilePreparation(count: providers.count, index: offset + 1, name: provider.suggestedName)
            report(state)
            let load = ProviderLoad()
            let file = try await withTaskCancellationHandler {
                try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<URL, Error>) in
                    guard load.begin(continuation) else { return }
                    let progress = provider.loadFileRepresentation(forTypeIdentifier: id) { url, error in
                        guard let pending = load.take() else { return }
                        pending.resume(with: Result {
                            if let error { throw error }
                            guard let url else { throw ClientFailure("unsupported") }
                            return try copy(url, type: id, in: folder, state: state, load: load, report: report)
                        })
                    }
                    load.track(progress)
                }
            } onCancel: {
                load.cancel()
            }
            try Task.checkCancellation()
            files.append(file)
        }
        return files
    }

    private static func copy(_ url: URL, type: String, in folder: URL, state: FilePreparation,
                             load: ProviderLoad, report: @escaping Report) throws -> URL {
        try load.check()
        let dir = folder.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        var name = ((state.name ?? url.lastPathComponent) as NSString).lastPathComponent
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
        let size = Int64((try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0)
        let input = try FileHandle(forReadingFrom: url)
        defer { try? input.close() }
        try Data().write(to: target)
        let output = try FileHandle(forWritingTo: target)
        var closed = false
        defer { if !closed { try? output.close() } }
        var copied: Int64 = 0
        var next: TimeInterval = 0
        while true {
            try load.check()
            let now = ProcessInfo.processInfo.systemUptime
            if now >= next {
                let update = FilePreparation(count: state.count, index: state.index, name: name,
                                             phase: .copying, copied: copied, total: size)
                Task { @MainActor in report(update) }
                next = now + 0.1
            }
            let length = try autoreleasepool { () throws -> Int in
                guard let data = try input.read(upToCount: 1024 * 1024), !data.isEmpty else { return 0 }
                try output.write(contentsOf: data)
                return data.count
            }
            if length == 0 { break }
            copied += Int64(length)
        }
        try output.close()
        closed = true
        return target
    }
}

/// Cancellation while waiting can complete immediately. After take(), only the
/// copy loop resumes the continuation, so cleanup cannot race a writer.
private final class ProviderLoad: @unchecked Sendable {
    private let lock = NSLock()
    private var cancelled = false
    private var pending: CheckedContinuation<URL, Error>?
    private var progress: Progress?

    func begin(_ value: CheckedContinuation<URL, Error>) -> Bool {
        lock.lock()
        if !cancelled {
            pending = value
            lock.unlock()
            return true
        }
        lock.unlock()
        value.resume(throwing: CancellationError())
        return false
    }

    func track(_ value: Progress) {
        lock.lock()
        let stop = cancelled
        if pending != nil { progress = value }
        lock.unlock()
        if stop { value.cancel() }
    }

    func check() throws {
        lock.lock()
        defer { lock.unlock() }
        if cancelled { throw CancellationError() }
    }

    func take() -> CheckedContinuation<URL, Error>? {
        lock.lock()
        defer { lock.unlock() }
        let value = pending
        pending = nil
        progress = nil
        return value
    }

    func cancel() {
        lock.lock()
        cancelled = true
        let value = pending
        let active = progress
        pending = nil
        progress = nil
        lock.unlock()
        active?.cancel()
        value?.resume(throwing: CancellationError())
    }
}
