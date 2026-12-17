import SwiftUI
import PhotosUI

private enum ClipboardFilter: String, CaseIterable, Identifiable {
    case all
    case text
    case image

    var id: String { rawValue }
    var titleKey: String {
        switch self {
        case .all: return "clipboardFilterAll"
        case .text: return "clipboardFilterText"
        case .image: return "clipboardFilterImage"
        }
    }
}

struct ClipboardScreen: View {
    @ObservedObject var model: DeviceModel
    @State private var text = ""
    @State private var photo: PhotosPickerItem?
    @State private var image: Preview?
    @State private var pending = false
    @State private var copiedID: String?
    @State private var expandedIDs: Set<String> = []
    @State private var thumbnails: [String: UIImage] = [:]
    @State private var loadingThumbs: Set<String> = []
    @State private var confirmClear = false
    @State private var searchOpen = false
    @State private var searchQuery = ""
    @State private var filterKind: ClipboardFilter = .all

    private struct Preview: Identifiable {
        let id: String
        let png: Data
        let picture: UIImage
    }

    private var items: [Clip] {
        model.state?.clipboard ?? []
    }

    private var filteredItems: [Clip] {
        let q = searchQuery.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return items.filter { item in
            if filterKind == .text && item.hasImage { return false }
            if filterKind == .image && !item.hasImage { return false }
            guard !q.isEmpty else { return true }
            let source = (item.isIncoming ? item.peerName : t("fromSelf")).lowercased()
            let body = (item.text ?? "").lowercased()
            return source.contains(q) || body.contains(q)
        }
    }

    private var hasActiveFilter: Bool {
        filterKind != .all || !searchQuery.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    private static let timeFormatter: DateFormatter = {
        let formatter = DateFormatter()
        formatter.dateFormat = "HH:mm"
        return formatter
    }()

    var body: some View {
        NavigationStack {
            List {
                // Composer card
                Section {
                    TextField(t("clipInput"), text: $text, axis: .vertical)
                        .lineLimit(1...4)
                    HStack(spacing: 12) {
                        PhotosPicker(selection: $photo, matching: .images) {
                            Label(t("selectPicture"), systemImage: "photo")
                                .font(.subheadline)
                        }
                        .buttonStyle(.borderless)

                        Spacer(minLength: 4)

                        Button {
                            sendText()
                        } label: {
                            Text(t("send"))
                                .font(.subheadline.weight(.semibold))
                                .padding(.horizontal, 14)
                                .padding(.vertical, 6)
                                .background(
                                    text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                                        ? Color(.tertiarySystemFill)
                                        : Color.accentColor,
                                    in: Capsule()
                                )
                                .foregroundStyle(
                                    text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                                        ? Color.secondary
                                        : Color.white
                                )
                        }
                        .buttonStyle(.plain)
                        .disabled(text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    }
                    .padding(.vertical, 2)
                }
                .disabled(pending)

                if pending {
                    Section {
                        HStack(spacing: 10) {
                            ProgressView()
                            Text(t("loading"))
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                        }
                    }
                }

                if searchOpen && !items.isEmpty {
                    Section {
                        HStack(spacing: 8) {
                            Image(systemName: "magnifyingglass")
                                .foregroundStyle(.secondary)
                            TextField(t("clipboardSearchPlaceholder"), text: $searchQuery)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                            if !searchQuery.isEmpty {
                                Button {
                                    searchQuery = ""
                                } label: {
                                    Image(systemName: "xmark.circle.fill")
                                        .foregroundStyle(.secondary)
                                }
                                .buttonStyle(.plain)
                            }
                        }
                        Picker("", selection: $filterKind) {
                            ForEach(ClipboardFilter.allCases) { kind in
                                Text(t(kind.titleKey)).tag(kind)
                            }
                        }
                        .pickerStyle(.segmented)
                        .listRowInsets(EdgeInsets(top: 6, leading: 16, bottom: 8, trailing: 16))
                    }
                }

                // Shared clipboard feed
                if items.isEmpty {
                    Section {
                        EmptyStateCard(
                            icon: "doc.on.clipboard",
                            title: t("clipboardEmpty"),
                            subtitle: t("clipboardEmptyHint")
                        )
                    }
                } else if filteredItems.isEmpty {
                    Section {
                        VStack(spacing: 10) {
                            Text(t("clipboardNoMatch"))
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                            if hasActiveFilter {
                                Button(t("clipboardClearSearch")) {
                                    searchQuery = ""
                                    filterKind = .all
                                }
                                .font(.footnote.weight(.medium))
                            }
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 18)
                    }
                } else {
                    Section {
                        ForEach(filteredItems) { item in
                            clipRow(item)
                                .swipeActions(edge: .trailing) {
                                    Button(t("delete"), role: .destructive) {
                                        model.run("clipboardRemove", ["id": item.id])
                                    }
                                }
                        }
                    }
                }
            }
            .listStyle(.insetGrouped)
            .scrollIndicators(.hidden)
            .navigationTitle(t("tabClipboard"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .navigationBarTrailing) {
                    if !items.isEmpty {
                        HStack(spacing: 14) {
                            Button {
                                withAnimation(.easeOut(duration: 0.2)) {
                                    searchOpen.toggle()
                                    if !searchOpen {
                                        searchQuery = ""
                                        filterKind = .all
                                    }
                                }
                            } label: {
                                Image(systemName: searchOpen ? "xmark.circle" : "magnifyingglass")
                            }
                            .accessibilityLabel(t("clipboardSearch"))

                            Button(t("clear")) {
                                confirmClear = true
                            }
                            .foregroundStyle(.red)
                        }
                    }
                }
            }
            .confirmationDialog(t("clearClipboardConfirm"), isPresented: $confirmClear, titleVisibility: .visible) {
                Button(t("clearClipboard"), role: .destructive) {
                    model.run("clipboardClear")
                }
                Button(t("cancel"), role: .cancel) {}
            }
            .onChange(of: photo) { selection in
                if let selection { sendImage(selection) }
            }
            .sheet(item: $image) { value in
                NavigationStack {
                    ClipboardPicture(image: value.picture)
                        .navigationBarTitleDisplayMode(.inline)
                        .toolbar {
                            ToolbarItem(placement: .cancellationAction) {
                                Button(t("close")) { image = nil }
                            }
                            ToolbarItem(placement: .primaryAction) {
                                Button(t("savePhotos")) {
                                    image = nil
                                    Task {
                                        do {
                                            try await PhotoWriter.save(png: value.png)
                                            model.message = t("saved")
                                        } catch {
                                            model.message = (error as? ClientFailure)?.localizedDescription ?? t("saveError")
                                        }
                                    }
                                }
                            }
                        }
                }
            }
        }
    }

    private func clipRow(_ item: Clip) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 6) {
                Circle()
                    .fill(item.isIncoming ? Color.accentColor : Color.secondary.opacity(0.6))
                    .frame(width: 6, height: 6)
                Text(item.isIncoming ? item.peerName : t("fromSelf"))
                    .font(.caption.weight(.medium))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                if let timestamp = item.time, timestamp > 0 {
                    Text("·")
                        .font(.caption)
                        .foregroundStyle(.tertiary)
                    Text(Self.timeFormatter.string(from: Date(timeIntervalSince1970: TimeInterval(timestamp))))
                        .font(.caption.monospacedDigit())
                        .foregroundStyle(.secondary)
                }
                if item.hasImage, let size = item.size, size > 0 {
                    Text("·")
                        .font(.caption)
                        .foregroundStyle(.tertiary)
                    Text(ByteCountFormatter.string(fromByteCount: size, countStyle: .file))
                        .font(.caption.monospacedDigit())
                        .foregroundStyle(.secondary)
                }
                Spacer(minLength: 4)
                Button {
                    copy(item)
                } label: {
                    Image(systemName: copiedID == item.id ? "checkmark" : "doc.on.doc")
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(copiedID == item.id ? Color.green : Color.accentColor)
                        .frame(width: 32, height: 32)
                        .background(Color(.tertiarySystemFill), in: Circle())
                }
                .buttonStyle(.borderless)
                .disabled(pending)
                .accessibilityLabel(t("copyClip"))
            }

            if item.hasImage {
                Button {
                    preview(item)
                } label: {
                    if let thumb = thumbnails[item.id] {
                        Image(uiImage: thumb)
                            .resizable()
                            .scaledToFill()
                            .frame(width: 224, height: 140)
                            .clipped()
                            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                    } else {
                        HStack(spacing: 8) {
                            if loadingThumbs.contains(item.id) {
                                ProgressView()
                            } else {
                                Image(systemName: "photo")
                            }
                            Text(t("preview"))
                                .font(.subheadline)
                        }
                        .frame(maxWidth: .infinity, minHeight: 72)
                        .background(Color(.tertiarySystemFill), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                    }
                }
                .buttonStyle(.plain)
                .task(id: item.id) {
                    await loadThumbnailIfNeeded(item)
                }
            } else {
                let isExpanded = expandedIDs.contains(item.id)
                Text(item.text ?? "")
                    .font(.subheadline)
                    .foregroundStyle(.primary)
                    .lineLimit(isExpanded ? nil : 4)
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(Rectangle())
                    .onTapGesture {
                        if isExpanded { expandedIDs.remove(item.id) }
                        else { expandedIDs.insert(item.id) }
                    }
            }
        }
        .padding(.vertical, 4)
    }

    private func loadThumbnailIfNeeded(_ item: Clip) async {
        guard item.hasImage, thumbnails[item.id] == nil, !loadingThumbs.contains(item.id) else { return }
        loadingThumbs.insert(item.id)
        defer { loadingThumbs.remove(item.id) }
        if let png = try? await model.client.loadImage(item.id),
           let pic = UIImage(data: png) {
            thumbnails[item.id] = pic
        }
    }

    private func sendText() {
        let value = text
        pending = true
        Task {
            defer { pending = false }
            do {
                model.state = try await model.client.call("clipboardSend", ["kind": "text/plain", "text": value])
                if text == value { text = "" }
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
            } catch {
                model.show(error)
            }
        }
    }

    private func sendImage(_ selection: PhotosPickerItem) {
        pending = true
        Task {
            defer { photo = nil; pending = false }
            do {
                guard let data = try await selection.loadTransferable(type: Data.self),
                      let picture = UIImage(data: data),
                      let png = picture.pngData() else { throw ClientFailure("unsupported") }
                guard png.count <= 10 * 1024 * 1024 else { throw ClientFailure("limit") }
                model.state = try await model.client.call("clipboardSend", [
                    "kind": "image/png",
                    "width": Int(picture.size.width * picture.scale),
                    "height": Int(picture.size.height * picture.scale),
                    "data": png.base64EncodedString()
                ])
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
            } catch {
                model.show(error)
            }
        }
    }

    private func preview(_ item: Clip) {
        pending = true
        Task {
            defer { pending = false }
            do {
                let png = try await model.client.loadImage(item.id)
                guard let picture = UIImage(data: png) else { throw ClientFailure("unsupported") }
                thumbnails[item.id] = picture
                image = Preview(id: item.id, png: png, picture: picture)
            } catch {
                model.show(error)
            }
        }
    }

    private func copy(_ item: Clip) {
        pending = true
        Task {
            do {
                if item.hasImage {
                    let png = try await model.client.loadImage(item.id)
                    UIPasteboard.general.setData(png, forPasteboardType: "public.png")
                } else {
                    UIPasteboard.general.string = item.text
                }
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                copiedID = item.id
            } catch {
                model.show(error)
            }
            pending = false
            try? await Task.sleep(nanoseconds: 1_500_000_000)
            if copiedID == item.id { copiedID = nil }
        }
    }
}
