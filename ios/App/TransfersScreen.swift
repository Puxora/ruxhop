import SwiftUI
import UniformTypeIdentifiers

private enum TransferFilter: String, CaseIterable, Identifiable {
    case all
    case received
    case sent

    var id: String { rawValue }
    var titleKey: String {
        switch self {
        case .all: return "filterAll"
        case .received: return "filterReceived"
        case .sent: return "filterSent"
        }
    }
}

private enum DateBucket: String, CaseIterable, Identifiable {
    case today, yesterday, earlier

    var id: String { rawValue }
    var titleKey: String {
        switch self {
        case .today: return "dateToday"
        case .yesterday: return "dateYesterday"
        case .earlier: return "dateEarlier"
        }
    }
}

struct TransfersScreen: View {
    @ObservedObject var model: DeviceModel
    let state: DeviceState

    @State private var filter: TransferFilter = .all
    @State private var confirmClear = false
    @State private var exportURL: URL?
    @State private var savingID: String?
    @State private var copiedID: String?
    @StateObject private var speedTracker = TransferSpeedStore()

    private var pendingPeers: [String] {
        filter == .received ? [] : model.pendingPeers
    }

    private func preparationRow(_ peer: String) -> some View {
        let progress = model.preparations[peer] ?? FilePreparation(count: 1)
        let name = state.devices.first(where: { $0.id == peer })?.name
        return PreparationRow(progress: progress, peer: name) {
            model.cancelPreparation(for: peer)
        }
    }

    private var filteredActive: [Transfer] {
        state.jobs.filter(matchesFilter)
    }

    private var filteredRecent: [Transfer] {
        state.recent.filter(matchesFilter)
    }

    private var inboxFiles: [URL] {
        let folder = URL(fileURLWithPath: state.inbox, isDirectory: true)
        let list = (try? FileManager.default.contentsOfDirectory(
            at: folder,
            includingPropertiesForKeys: [.contentModificationDateKey, .fileSizeKey],
            options: [.skipsHiddenFiles, .skipsSubdirectoryDescendants]
        )) ?? []
        return list.sorted { a, b in
            let da = (try? a.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast
            let db = (try? b.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast
            return da > db
        }
    }

    private var inboxByName: [String: URL] {
        Dictionary(inboxFiles.map { ($0.lastPathComponent, $0) }, uniquingKeysWith: { first, _ in first })
    }

    private var unmatchedInboxFiles: [URL] {
        guard filter != .sent else { return [] }
        let matchedNames = Set(state.recent.compactMap { job -> String? in
            guard job.incoming && job.status == "done" else { return nil }
            if let path = job.path { return URL(fileURLWithPath: path).lastPathComponent }
            return job.name
        })
        return inboxFiles.filter { !matchedNames.contains($0.lastPathComponent) }
    }

    private var groupedRecent: [(bucket: DateBucket, items: [Transfer])] {
        let calendar = Calendar.current
        var buckets: [DateBucket: [Transfer]] = [:]
        for job in filteredRecent {
            let bucket: DateBucket
            if let ts = job.time, ts > 0 {
                let date = Date(timeIntervalSince1970: TimeInterval(ts))
                if calendar.isDateInToday(date) { bucket = .today }
                else if calendar.isDateInYesterday(date) { bucket = .yesterday }
                else { bucket = .earlier }
            } else {
                bucket = .earlier
            }
            buckets[bucket, default: []].append(job)
        }
        return DateBucket.allCases.compactMap { key in
            guard let list = buckets[key], !list.isEmpty else { return nil }
            return (key, list)
        }
    }

    private static let timeFormatter: DateFormatter = {
        let formatter = DateFormatter()
        formatter.dateFormat = "HH:mm"
        return formatter
    }()

    private static let dateTimeFormatter: DateFormatter = {
        let formatter = DateFormatter()
        formatter.dateFormat = "MM/dd HH:mm"
        return formatter
    }()

    var body: some View {
        NavigationStack {
            List {
                // Segmented filter bar (LINUX DO-inspired clean filter)
                Section {
                    Picker("", selection: $filter) {
                        ForEach(TransferFilter.allCases) { item in
                            Text(t(item.titleKey)).tag(item)
                        }
                    }
                    .pickerStyle(.segmented)
                    .listRowBackground(Color.clear)
                    .listRowInsets(EdgeInsets(top: 4, leading: 0, bottom: 4, trailing: 0))
                }

                // Active jobs
                if !filteredActive.isEmpty || !pendingPeers.isEmpty {
                    Section(t("activeTransfers")) {
                        ForEach(pendingPeers, id: \.self) { peer in
                            preparationRow(peer)
                        }
                        ForEach(filteredActive) { job in
                            activeJobRow(job)
                        }
                    }
                }

                // Date-grouped recent transfers (with merged file actions for received items)
                ForEach(groupedRecent, id: \.bucket) { group in
                    Section(t(group.bucket.titleKey)) {
                        ForEach(group.items) { job in
                            recentJobRow(job, bucket: group.bucket)
                                .swipeActions(edge: .trailing) {
                                    Button(t("delete"), role: .destructive) {
                                        model.run("removeHistory", ["id": job.id])
                                    }
                                }
                        }
                    }
                }

                // Only show standalone local files if not already listed in recent transfers
                if !unmatchedInboxFiles.isEmpty {
                    Section(t("otherInboxFiles")) {
                        ForEach(unmatchedInboxFiles, id: \.self) { url in
                            ReceivedFile(url: url, onNotify: { model.message = $0 })
                        }
                    }
                }

                if pendingPeers.isEmpty && filteredActive.isEmpty && groupedRecent.isEmpty && unmatchedInboxFiles.isEmpty {
                    Section {
                        EmptyStateCard(
                            icon: "arrow.left.arrow.right.circle",
                            title: t("noTransfers"),
                            subtitle: t("noTransfersHint")
                        )
                    }
                }
            }
            .listStyle(.insetGrouped)
            .onChange(of: model.sendingPeers.count) { count in
                if count > 0 && filter == .received { filter = .all }
            }
            .onAppear {
                if model.sending && filter == .received { filter = .all }
            }
            .scrollIndicators(.hidden)
            .navigationTitle(t("tabTransfers"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .navigationBarTrailing) {
                    if !state.recent.isEmpty {
                        Button(t("clear")) {
                            confirmClear = true
                        }
                        .foregroundStyle(.red)
                    }
                }
            }
            .confirmationDialog(t("clearConfirm"), isPresented: $confirmClear, titleVisibility: .visible) {
                Button(t("clear"), role: .destructive) {
                    model.run("clear")
                }
                Button(t("cancel"), role: .cancel) {}
            }
            .sheet(item: Binding(
                get: { exportURL.map(ExportItem.init(url:)) },
                set: { if $0 == nil { exportURL = nil } }
            )) { item in
                DocumentExportPicker(file: item.url)
            }
            .onChange(of: state.jobs.map { "\($0.id):\($0.status):\($0.processed)" }) { _ in
                speedTracker.update(jobs: state.jobs)
            }
            .onAppear {
                speedTracker.update(jobs: state.jobs)
            }
        }
    }

    private func matchesFilter(_ job: Transfer) -> Bool {
        switch filter {
        case .all: return true
        case .received: return job.incoming
        case .sent: return !job.incoming
        }
    }

    private func localFileURL(for job: Transfer) -> URL? {
        guard job.incoming && job.status == "done" else { return nil }
        if let path = job.path {
            let url = URL(fileURLWithPath: path)
            if FileManager.default.fileExists(atPath: url.path) { return url }
        }
        return inboxByName[job.name]
    }

    private func isMedia(_ url: URL) -> Bool {
        guard let type = UTType(filenameExtension: url.pathExtension) else { return false }
        return type.conforms(to: .image) || type.conforms(to: .movie)
    }

    private func statusText(_ status: String) -> String {
        switch status {
        case "failed": return t("statusFailed")
        case "denied": return t("statusDenied")
        case "cancelled": return t("statusCancelled")
        case "done": return t("statusDone")
        case "sending": return t("statusSending")
        case "receiving": return t("statusReceiving")
        case "hashing": return t("statusHashing")
        case "verifying": return t("statusVerifying")
        case "waiting": return t("statusWaiting")
        case "connecting": return t("connecting")
        default: return t(status)
        }
    }

    private func peerLabel(for job: Transfer) -> String? {
        let resolved: String? = {
            if let peer = job.peer,
               let live = state.devices.first(where: { $0.id == peer })?.name,
               !live.isEmpty {
                return live
            }
            if let saved = job.peerName, !saved.isEmpty {
                return saved
            }
            return nil
        }()
        guard let name = resolved else { return nil }
        return String(format: t(job.incoming ? "fromPeer" : "toPeer"), name)
    }

    private func activeJobRow(_ job: Transfer) -> some View {
        let isQueued = job.status == "queued"
        let percent = job.size > 0
            ? min(100, max(0, Int((Double(job.processed) / Double(job.size) * 100.0).rounded())))
            : 0
        let telemetry = speedTracker.telemetry[job.id]
        let showPhase = isQueued || (job.status != "sending" && job.status != "receiving")

        return VStack(alignment: .leading, spacing: isQueued ? 4 : 8) {
            HStack(spacing: 11) {
                directionBadge(incoming: job.incoming)
                VStack(alignment: .leading, spacing: 3) {
                    Text(job.name)
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(isQueued ? .secondary : .primary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                    HStack(spacing: 5) {
                        if let peer = peerLabel(for: job) {
                            Text(peer)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                            Text("·")
                                .font(.caption)
                                .foregroundStyle(.tertiary)
                        }
                        if job.size > 0 {
                            Text(
                                isQueued
                                    ? ByteCountFormatter.string(fromByteCount: job.size, countStyle: .file)
                                    : "\(ByteCountFormatter.string(fromByteCount: job.processed, countStyle: .file)) / \(ByteCountFormatter.string(fromByteCount: job.size, countStyle: .file))"
                            )
                            .font(.caption.monospacedDigit())
                            .foregroundStyle(.secondary)
                            .layoutPriority(1)
                        }
                        if showPhase {
                            Text("·")
                                .font(.caption)
                                .foregroundStyle(.tertiary)
                            Text(statusText(job.status))
                                .font(.caption)
                                .foregroundStyle(.secondary)
                                .layoutPriority(1)
                        }
                    }
                }
                Spacer(minLength: 4)
                if !isQueued && job.size > 0 {
                    Text("\(percent)%")
                        .font(.caption.monospacedDigit().weight(.semibold))
                        .foregroundStyle(.secondary)
                }
                Button {
                    model.run("cancel", ["id": job.id])
                } label: {
                    Image(systemName: "xmark")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(.secondary)
                        .frame(width: 28, height: 28)
                        .background(Color(.tertiarySystemFill), in: Circle())
                }
                .buttonStyle(.borderless)
                .accessibilityLabel(t("stopTransfer"))
            }
            if !isQueued && job.size > 0 {
                VStack(alignment: .leading, spacing: 4) {
                    ProgressView(value: Double(min(job.processed, job.size)), total: Double(job.size))
                        .tint(Color.accentColor)
                    if let telemetry, let speedText = telemetry.speedText {
                        HStack(spacing: 5) {
                            Text(speedText)
                                .font(.caption2.monospacedDigit().weight(.medium))
                                .foregroundStyle(Color.accentColor)
                            if let etaText = telemetry.etaText {
                                Text("·")
                                    .font(.caption2)
                                    .foregroundStyle(.tertiary)
                                Text(etaText)
                                    .font(.caption2.monospacedDigit())
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }
                .padding(.leading, 45)
            }
        }
        .padding(.vertical, 4)
    }

    private func recentJobRow(_ job: Transfer, bucket: DateBucket) -> some View {
        let isDanger = job.status == "failed" || job.status == "denied"
        let isWarning = job.status == "cancelled"
        let isAbnormal = job.status != "done"
        let fileURL = localFileURL(for: job)

        return HStack(spacing: 11) {
            directionBadge(incoming: job.incoming)

            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    Text(job.name)
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(isAbnormal ? .secondary : .primary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                    if isAbnormal {
                        Text(statusText(job.status))
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(
                                isDanger
                                    ? Color.red
                                    : (isWarning ? Color.orange : Color.secondary)
                            )
                            .padding(.horizontal, 7)
                            .padding(.vertical, 2)
                            .background(
                                isDanger
                                    ? Color.red.opacity(0.12)
                                    : (isWarning ? Color.orange.opacity(0.14) : Color(.tertiarySystemFill)),
                                in: Capsule()
                            )
                            .lineLimit(1)
                            .fixedSize()
                    }
                }

                HStack(spacing: 5) {
                    if let peer = peerLabel(for: job) {
                        Text(peer)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                        Text("·")
                            .font(.caption)
                            .foregroundStyle(.tertiary)
                    }
                    Text(ByteCountFormatter.string(fromByteCount: job.size, countStyle: .file))
                        .font(.caption.monospacedDigit())
                        .foregroundStyle(.secondary)
                        .layoutPriority(1)
                    if let ts = job.time, ts > 0 {
                        Text("·")
                            .font(.caption)
                            .foregroundStyle(.tertiary)
                        let date = Date(timeIntervalSince1970: TimeInterval(ts))
                        Text((bucket == .earlier ? Self.dateTimeFormatter : Self.timeFormatter).string(from: date))
                            .font(.caption.monospacedDigit())
                            .foregroundStyle(.secondary)
                            .layoutPriority(1)
                    }
                }
            }

            Spacer(minLength: 8)

            if !isAbnormal, let fileURL {
                HStack(spacing: 6) {
                    if ImagePasteboard.isCopyableImage(fileURL) {
                        Button {
                            copyImage(url: fileURL, id: job.id)
                        } label: {
                            Image(systemName: copiedID == job.id ? "checkmark" : "doc.on.doc")
                                .font(.system(size: 14, weight: .medium))
                                .foregroundStyle(copiedID == job.id ? Color.green : Color.secondary)
                                .frame(width: 30, height: 30)
                                .background(Color(.tertiarySystemFill), in: Circle())
                        }
                        .buttonStyle(.borderless)
                        .accessibilityLabel(t("copyImage"))
                    }

                    Menu {
                        ShareLink(item: fileURL) {
                            Label(t("share"), systemImage: "square.and.arrow.up")
                        }
                        if isMedia(fileURL) {
                            Button {
                                saveToPhotos(url: fileURL, id: job.id)
                            } label: {
                                Label(t("savePhotos"), systemImage: "photo.on.rectangle")
                            }
                        }
                        Button {
                            exportURL = fileURL
                        } label: {
                            Label(t("saveFiles"), systemImage: "folder")
                        }
                    } label: {
                        if savingID == job.id {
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
                    .buttonStyle(.borderless)
                    .disabled(savingID == job.id)
                    .accessibilityLabel(t("moreActions"))
                }
            }
        }
        .padding(.vertical, 2)
    }

    private func directionBadge(incoming: Bool) -> some View {
        RoundedRectangle(cornerRadius: 9, style: .continuous)
            .fill(incoming ? Color.accentColor.opacity(0.14) : Color(.tertiarySystemFill))
            .frame(width: 34, height: 34)
            .overlay {
                Image(systemName: incoming ? "arrow.down.left" : "arrow.up.right")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(incoming ? Color.accentColor : Color.secondary)
            }
            .accessibilityHidden(true)
    }

    private func copyImage(url: URL, id: String) {
        do {
            try ImagePasteboard.copy(url: url)
            UIImpactFeedbackGenerator(style: .light).impactOccurred()
            copiedID = id
            model.message = t("imageCopied")
            Task {
                try? await Task.sleep(nanoseconds: 1_500_000_000)
                if copiedID == id { copiedID = nil }
            }
        } catch {
            model.message = (error as? ClientFailure)?.localizedDescription ?? t("failed")
        }
    }

    private func saveToPhotos(url: URL, id: String) {
        savingID = id
        Task {
            defer { savingID = nil }
            do {
                try await PhotoWriter.save(file: url)
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                model.message = t("saved")
            } catch {
                model.message = (error as? ClientFailure)?.localizedDescription ?? t("saveError")
            }
        }
    }
}

private struct TransferTelemetry {
    let speedText: String?
    let etaText: String?
}

@MainActor
private final class TransferSpeedStore: ObservableObject {
    @Published var telemetry: [String: TransferTelemetry] = [:]

    private struct Sample {
        var bytes: Int64
        var time: TimeInterval
        var ema: Double
    }

    private var samples: [String: Sample] = [:]

    func update(jobs: [Transfer]) {
        let now = Date().timeIntervalSinceReferenceDate
        let transferring = jobs.filter { $0.status == "sending" || $0.status == "receiving" }
        let activeIDs = Set(transferring.map(\.id))
        samples = samples.filter { activeIDs.contains($0.key) }

        var next: [String: TransferTelemetry] = [:]
        for job in transferring {
            let processed = job.done
            if var prev = samples[job.id] {
                let dt = now - prev.time
                if dt >= 0.25 && processed >= prev.bytes {
                    let instant = Double(processed - prev.bytes) / dt
                    let ema = prev.ema > 0 ? prev.ema * 0.65 + instant * 0.35 : instant
                    prev = Sample(bytes: processed, time: now, ema: ema)
                    samples[job.id] = prev
                }
                if prev.ema >= 1024 {
                    let speed = Self.formatSpeed(prev.ema)
                    let remaining = max(0, job.size - processed)
                    let eta: String? = remaining > 0 ? Self.formatETA(Int(ceil(Double(remaining) / prev.ema))) : nil
                    next[job.id] = TransferTelemetry(speedText: speed, etaText: eta)
                }
            } else {
                samples[job.id] = Sample(bytes: processed, time: now, ema: 0)
            }
        }
        telemetry = next
    }

    private static func formatSpeed(_ bytesPerSecond: Double) -> String {
        if bytesPerSecond >= 1024 * 1024 {
            return String(format: "%.1f MB/s", bytesPerSecond / (1024 * 1024))
        }
        return String(format: "%.0f KB/s", bytesPerSecond / 1024)
    }

    private static func formatETA(_ seconds: Int) -> String {
        if seconds < 60 {
            return String(format: t("etaSeconds"), max(1, seconds))
        }
        return String(format: t("etaMinutes"), Int(ceil(Double(seconds) / 60.0)))
    }
}

private struct ExportItem: Identifiable {
    let url: URL
    var id: URL { url }
}

private struct DocumentExportPicker: UIViewControllerRepresentable {
    let file: URL
    func makeUIViewController(context: Context) -> UIDocumentPickerViewController {
        UIDocumentPickerViewController(forExporting: [file], asCopy: true)
    }
    func updateUIViewController(_ uiViewController: UIDocumentPickerViewController, context: Context) {}
}
