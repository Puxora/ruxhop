package app.ruxhop.android.core

import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

internal fun deviceOrderScope(center: Center?, owner: String?): String? {
    val parts = when {
        center != null && !center.blocked -> listOf("center", center.url, center.account)
        !owner.isNullOrEmpty() -> listOf("local", owner)
        else -> return null
    }
    return "ruxhop:deviceOrder:${Json.encodeToString(parts)}"
}

/**
 * Preserves first-seen display order per account/local scope so online/offline
 * flips and latency changes never reorder device rows, and supports manual drag reordering.
 * Mirrors `src/composables/useDeviceOrder.ts`.
 */
internal class DeviceOrderTracker(
    private val read: (String) -> List<String>,
    private val write: (String, List<String>) -> Unit,
) {
    private var currentKey: String? = null
    private var order: List<String> = emptyList()

    fun apply(devices: List<Device>, scopeKey: String?): List<Device> {
        if (scopeKey != currentKey) {
            currentKey = scopeKey
            order = if (scopeKey != null) read(scopeKey).distinct() else emptyList()
        }

        val positions = HashMap<String, Int>(order.size)
        order.forEachIndexed { index, id -> positions[id] = index }
        val afterKnown = order.size

        // Kotlin's sortedBy uses TimSort (stable), preserving incoming order for newly seen devices.
        val sorted = devices.sortedBy { positions[it.id] ?: afterKnown }
        val next = sorted.map { it.id }

        if (next != order) {
            order = next
            if (scopeKey != null) {
                write(scopeKey, next)
            }
        }
        return sorted
    }

    fun move(fromIndex: Int, toIndex: Int, devices: List<Device>, scopeKey: String?): List<Device> {
        val list = apply(devices, scopeKey).toMutableList()
        if (fromIndex !in list.indices || toIndex !in list.indices || fromIndex == toIndex) {
            return list
        }
        val moved = list.removeAt(fromIndex)
        list.add(toIndex, moved)
        val next = list.map { it.id }
        order = next
        if (scopeKey != null) {
            write(scopeKey, next)
        }
        return list
    }
}
