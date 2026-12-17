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
                if !filteredActive.isEmpty {
                    Section(t("activeTransfers")) {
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
                            ReceivedFile(url: url)
                        }
                    }
                }

                if filteredActive.isEmpty && groupedRecent.isEmpty && unmatchedInboxFiles.isEmpty {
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
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 11) {
                directionBadge(incoming: job.incoming, danger: false)
                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 6) {
                        Text(job.name)
                            .font(.subheadline.weight(.medium))
                            .lineLimit(1)
                            .truncationMode(.middle)
                        Text(statusText(job.status))
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(Color.accentColor)
                            .padding(.horizontal, 7)
                            .padding(.vertical, 2)
                            .background(Color.accentColor.opacity(0.14), in: Capsule())
                            .fixedSize()
                    }
                    HStack(spacing: 5) {
                        if let peer = peerLabel(for: job) {
                            Text(peer)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                            if job.size > 0 {
                                Text("·")
                                    .font(.caption)
                                    .foregroundStyle(.tertiary)
                            }
                        }
                        if job.size > 0 {
                            Text("\(ByteCountFormatter.string(fromByteCount: job.done, countStyle: .file)) / \(ByteCountFormatter.string(fromByteCount: job.size, countStyle: .file))")
                                .font(.caption.monospacedDigit())
                                .foregroundStyle(.secondary)
                                .layoutPriority(1)
                        }
                    }
                }
                Spacer(minLength: 4)
                Button {
                    model.run("cancel", ["id": job.id])
                } label: {
                    Image(systemName: "xmark.circle.fill")
                        .font(.title3)
                        .foregroundStyle(.secondary)
                }
                .buttonStyle(.borderless)
                .accessibilityLabel(t("stopTransfer"))
            }
            if job.size > 0 {
                ProgressView(value: Double(min(job.done, job.size)), total: Double(job.size))
            }
        }
        .padding(.vertical, 4)
    }

    private func recentJobRow(_ job: Transfer, bucket: DateBucket) -> some View {
        let isDanger = job.status == "failed" || job.status == "denied"
        let isAbnormal = job.status != "done"
        let fileURL = localFileURL(for: job)

        return HStack(spacing: 11) {
            directionBadge(incoming: job.incoming, danger: isDanger, muted: isAbnormal && !isDanger)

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
                            .foregroundStyle(isDanger ? Color.red : Color.secondary)
                            .padding(.horizontal, 7)
                            .padding(.vertical, 2)
                            .background(
                                (isDanger ? Color.red.opacity(0.12) : Color(.tertiarySystemFill)),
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
                            .frame(width: 32, height: 32)
                    } else {
                        Image(systemName: "square.and.arrow.down")
                            .font(.system(size: 16, weight: .medium))
                            .foregroundStyle(Color.accentColor)
                            .frame(width: 32, height: 32)
                            .background(Color(.tertiarySystemFill), in: Circle())
                    }
                }
                .buttonStyle(.borderless)
                .disabled(savingID == job.id)
                .accessibilityLabel(t("save"))
            }
        }
        .padding(.vertical, 2)
    }

    private func directionBadge(incoming: Bool, danger: Bool, muted: Bool = false) -> some View {
        RoundedRectangle(cornerRadius: 9, style: .continuous)
            .fill(
                danger
                    ? Color.red.opacity(0.14)
                    : (muted
                        ? Color(.tertiarySystemFill)
                        : (incoming ? Color.accentColor.opacity(0.14) : Color(.tertiarySystemFill)))
            )
            .frame(width: 34, height: 34)
            .overlay {
                Image(systemName: incoming ? "arrow.down.left" : "arrow.up.right")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(
                        danger
                            ? Color.red
                            : (muted
                                ? Color.secondary
                                : (incoming ? Color.accentColor : Color.secondary))
                    )
            }
            .accessibilityHidden(true)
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
