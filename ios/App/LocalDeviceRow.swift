import SwiftUI

struct LocalDeviceRow: View {
    let name: String
    let deviceID: String
    @State private var copied = false

    private var shortID: String {
        guard deviceID.count > 17 else { return deviceID }
        return String(format: t("shortDeviceID"), String(deviceID.prefix(8)), String(deviceID.suffix(8)))
    }

    var body: some View {
        HStack {
            Image(systemName: UIDevice.current.userInterfaceIdiom == .pad ? "ipad" : "iphone")
                .foregroundStyle(.tint)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    Text(name).lineLimit(1)
                    Text(t("thisDevice"))
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(.tint)
                        .padding(.horizontal, 7)
                        .padding(.vertical, 2)
                        .background(Color.accentColor.opacity(0.12), in: Capsule())
                        .layoutPriority(1)
                }
                Text(shortID)
                    .font(.caption.monospaced())
                    .foregroundStyle(.secondary)
                    .accessibilityLabel(Text(deviceID))
            }
            Spacer(minLength: 4)
            Button {
                UIPasteboard.general.string = deviceID
                copied = true
            } label: {
                Label(t(copied ? "idCopied" : "copyID"), systemImage: copied ? "checkmark" : "doc.on.doc")
                    .labelStyle(.iconOnly)
                    .frame(minWidth: 44, minHeight: 44)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.borderless)
            .task(id: copied) {
                guard copied else { return }
                try? await Task.sleep(nanoseconds: 1_800_000_000)
                if !Task.isCancelled { copied = false }
            }
        }
    }
}
