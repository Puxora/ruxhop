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
        HStack(spacing: 12) {
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .fill(Color.accentColor.opacity(0.14))
                .frame(width: 38, height: 38)
                .overlay {
                    Image(systemName: UIDevice.current.userInterfaceIdiom == .pad ? "ipad" : "iphone")
                        .font(.system(size: 16, weight: .semibold))
                        .foregroundStyle(Color.accentColor)
                }
                .accessibilityHidden(true)

            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    Text(name)
                        .font(.body.weight(.semibold))
                        .lineLimit(1)
                    Text(t("thisDevice"))
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(Color.accentColor)
                        .padding(.horizontal, 7)
                        .padding(.vertical, 2)
                        .background(Color.accentColor.opacity(0.14), in: Capsule())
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
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                copied = true
            } label: {
                Image(systemName: copied ? "checkmark" : "doc.on.doc")
                    .font(.system(size: 15, weight: .medium))
                    .foregroundStyle(copied ? Color.green : Color.accentColor)
                    .frame(width: 34, height: 34)
                    .background(Color(.tertiarySystemFill), in: Circle())
            }
            .buttonStyle(.borderless)
            .accessibilityLabel(t(copied ? "idCopied" : "copyID"))
            .task(id: copied) {
                guard copied else { return }
                try? await Task.sleep(nanoseconds: 1_800_000_000)
                if !Task.isCancelled { copied = false }
            }
        }
        .padding(.vertical, 2)
    }
}
