import Foundation

/// Preserves a stable per-account (or per-local-group) display order for devices,
/// matching `src/composables/useDeviceOrder.ts` so online/offline transitions and
/// latency fluctuations never reshuffle cards.
@MainActor
final class DeviceOrderStore {
    static let shared = DeviceOrderStore()

    private let defaults: UserDefaults
    private var currentKey: String?
    private var order: [String] = []

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    static func scopeKey(center: CenterState?, owner: String?) -> String? {
        let parts: [String]
        if let center, !center.blocked {
            parts = ["center", center.url, center.account]
        } else if let owner, !owner.isEmpty {
            parts = ["local", owner]
        } else {
            return nil
        }
        guard let data = try? JSONSerialization.data(withJSONObject: parts),
              let encoded = String(data: data, encoding: .utf8)
        else {
            return nil
        }
        return "ruxhop:deviceOrder:\(encoded)"
    }

    func ordered(_ devices: [Device], center: CenterState?, owner: String?) -> [Device] {
        ordered(devices, scopeKey: Self.scopeKey(center: center, owner: owner))
    }

    func ordered(_ devices: [Device], scopeKey key: String?) -> [Device] {
        if key != currentKey {
            currentKey = key
            order = readOrder(for: key)
        }

        let positions = Dictionary(uniqueKeysWithValues: order.enumerated().map { ($0.element, $0.offset) })
        let afterKnown = order.count
        let sorted = devices.enumerated().sorted { lhs, rhs in
            let leftPos = positions[lhs.element.id] ?? afterKnown
            let rightPos = positions[rhs.element.id] ?? afterKnown
            if leftPos != rightPos { return leftPos < rightPos }
            return lhs.offset < rhs.offset
        }.map(\.element)

        let next = sorted.map(\.id)
        if next != order {
            order = next
            if let key {
                defaults.set(next, forKey: key)
            }
        }
        return sorted
    }

    private func readOrder(for key: String?) -> [String] {
        guard let key, let saved = defaults.stringArray(forKey: key) else { return [] }
        var seen = Set<String>()
        return saved.filter { seen.insert($0).inserted }
    }
}
