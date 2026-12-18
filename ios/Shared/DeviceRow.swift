import SwiftUI

struct DeviceRowView: View {
    let device: Device
    var center: CenterState? = nil
    var showChevron: Bool = false
    var activity: String? = nil

    private var subtitleText: String {
        if device.online || device.centerOnline == true {
            return device.routeLabel(center: center)
        }
        if let last = device.last, last > 0 {
            let date = Date(timeIntervalSince1970: TimeInterval(last))
            return String(format: t("lastSeen"), Self.lastSeenFormatter.string(from: date))
        }
        return t("offline")
    }

    private static let lastSeenFormatter: DateFormatter = {
        let formatter = DateFormatter()
        formatter.dateStyle = .short
        formatter.timeStyle = .short
        return formatter
    }()

    var body: some View {
        HStack(spacing: 12) {
            ZStack(alignment: .bottomTrailing) {
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .fill(device.online ? Color.accentColor.opacity(0.14) : Color(.tertiarySystemFill))
                    .frame(width: 38, height: 38)
                    .overlay {
                        Image(systemName: device.icon)
                            .font(.system(size: 16, weight: .medium))
                            .foregroundStyle(device.online ? Color.accentColor : Color.secondary)
                    }

                if device.online {
                    Circle()
                        .fill(Color.green)
                        .frame(width: 10, height: 10)
                        .overlay {
                            Circle()
                                .stroke(Color(.secondarySystemGroupedBackground), lineWidth: 2)
                        }
                        .offset(x: 2, y: 2)
                }
            }
            .accessibilityHidden(true)

            VStack(alignment: .leading, spacing: 2) {
                Text(device.name)
                    .font(.body.weight(.medium))
                    .foregroundStyle(device.online ? .primary : .secondary)
                    .lineLimit(1)
                Text(subtitleText)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }

            Spacer(minLength: 6)

            if let activity {
                Text(activity)
                    .font(.caption.monospacedDigit().weight(.medium))
                    .foregroundStyle(Color.accentColor)
                    .layoutPriority(1)
            } else if let ms = device.latencyMs {
                Text(String(format: t("latencyOnly"), ms))
                    .font(.caption.monospacedDigit().weight(.medium))
                    .foregroundStyle(ms < 120 ? Color.green : Color.orange)
                    .layoutPriority(1)
            }

            if showChevron {
                Image(systemName: "paperplane")
                    .font(.subheadline)
                    .foregroundStyle(device.online ? Color.accentColor : Color.secondary)
            }
        }
        .padding(.vertical, 2)
        .opacity(device.online ? 1 : 0.72)
    }
}

struct EmptyStateCard: View {
    let icon: String
    let title: String
    var subtitle: String? = nil
    var actionTitle: String? = nil
    var actionIcon: String? = nil
    var action: (() -> Void)? = nil
    var secondaryActionTitle: String? = nil
    var secondaryActionIcon: String? = nil
    var secondaryAction: (() -> Void)? = nil

    var body: some View {
        VStack(spacing: 12) {
            Image(systemName: icon)
                .font(.system(size: 34, weight: .light))
                .foregroundStyle(.secondary)
                .padding(.bottom, 2)
            Text(title)
                .font(.headline)
                .foregroundStyle(.primary)
            if let subtitle {
                Text(subtitle)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
            }
            if actionTitle != nil || secondaryActionTitle != nil {
                HStack(spacing: 10) {
                    if let actionTitle, let action {
                        Button(action: action) {
                            HStack(spacing: 6) {
                                if let actionIcon {
                                    Image(systemName: actionIcon)
                                        .font(.subheadline.weight(.semibold))
                                }
                                Text(actionTitle)
                                    .font(.subheadline.weight(.semibold))
                                    .lineLimit(1)
                            }
                            .padding(.horizontal, 16)
                            .padding(.vertical, 9)
                        }
                        .buttonStyle(.borderedProminent)
                        .clipShape(Capsule())
                    }
                    if let secondaryActionTitle, let secondaryAction {
                        Button(action: secondaryAction) {
                            HStack(spacing: 6) {
                                if let secondaryActionIcon {
                                    Image(systemName: secondaryActionIcon)
                                        .font(.subheadline.weight(.medium))
                                }
                                Text(secondaryActionTitle)
                                    .font(.subheadline.weight(.medium))
                                    .lineLimit(1)
                            }
                            .padding(.horizontal, 16)
                            .padding(.vertical, 9)
                        }
                        .buttonStyle(.bordered)
                        .tint(.primary)
                        .clipShape(Capsule())
                    }
                }
                .padding(.top, 4)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 32)
        .padding(.horizontal, 16)
    }
}

extension Array where Element == Device {
    func sortedForDisplay() -> [Device] {
        sorted { lhs, rhs in
            if lhs.online != rhs.online { return lhs.online && !rhs.online }
            if lhs.online && rhs.online {
                let lRtt = lhs.latencyMs ?? Int.max
                let rRtt = rhs.latencyMs ?? Int.max
                if lRtt != rRtt { return lRtt < rRtt }
            } else {
                let lLast = lhs.last ?? 0
                let rLast = rhs.last ?? 0
                if lLast != rLast { return lLast > rLast }
            }
            return lhs.name.localizedStandardCompare(rhs.name) == .orderedAscending
        }
    }
}
