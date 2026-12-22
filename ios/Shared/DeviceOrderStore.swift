import Foundation
import SwiftUI

/// Preserves a stable per-account (or per-local-group) display order for devices,
/// matching `src/composables/useDeviceOrder.ts` so online/offline transitions and
/// latency fluctuations never reshuffle cards, while supporting manual reordering.
@MainActor
final class DeviceOrderStore: ObservableObject {
    static let shared = DeviceOrderStore()

    @Published private(set) var revision: Int = 0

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

    @discardableResult
    func move(
        fromOffsets source: IndexSet,
        toOffset destination: Int,
        in devices: [Device],
        center: CenterState?,
        owner: String?
    ) -> [Device] {
        let key = Self.scopeKey(center: center, owner: owner)
        var list = ordered(devices, scopeKey: key)
        list.move(fromOffsets: source, toOffset: destination)
        let next = list.map(\.id)
        if next != order {
            order = next
            if let key {
                defaults.set(next, forKey: key)
            }
            revision += 1
        }
        return list
    }

    private func readOrder(for key: String?) -> [String] {
        guard let key, let saved = defaults.stringArray(forKey: key) else { return [] }
        var seen = Set<String>()
        return saved.filter { seen.insert($0).inserted }
    }
}
