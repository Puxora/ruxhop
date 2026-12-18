package app.ruxhop.android.core

import org.junit.Assert.assertEquals
import org.junit.Test

class DeviceOrderTest {
    private fun device(id: String, name: String = id, online: Boolean = false, rtt: Long? = null) =
        Device(
            id = id,
            name = name,
            kind = "desktop",
            online = online,
            link = rtt?.let { Link(label = "lan", rttMs = it) },
        )

    @Test
    fun statusAndLatencyChangesPreserveCardPositions() {
        val store = mutableMapOf<String, List<String>>()
        var writes = 0
        val tracker = DeviceOrderTracker(
            read = { store[it].orEmpty() },
            write = { k, v -> store[k] = v; writes++ },
        )
        val scope = deviceOrderScope(Center(url = "https://app.example", account = "account-a"), null)

        val initial = tracker.apply(listOf(device("b", "Before", online = false), device("a", "Other", online = true, rtt = 5)), scope)
        assertEquals(listOf("b", "a"), initial.map { it.id })

        val updated = tracker.apply(listOf(device("a", "Other", online = false), device("b", "Renamed", online = true, rtt = 120)), scope)
        assertEquals(listOf("b", "a"), updated.map { it.id })
        assertEquals("Renamed", updated[0].name)
        assertEquals(true, updated[0].online)
        assertEquals(1, writes)

        val added = tracker.apply(listOf(device("c"), device("a"), device("b")), scope)
        assertEquals(listOf("b", "a", "c"), added.map { it.id })

        val removed = tracker.apply(listOf(device("c"), device("a")), scope)
        assertEquals(listOf("a", "c"), removed.map { it.id })

        val readded = tracker.apply(listOf(device("b"), device("a"), device("c")), scope)
        assertEquals(listOf("a", "c", "b"), readded.map { it.id })
    }

    @Test
    fun restoresPerAccountOrderAcrossReloads() {
        val store = mutableMapOf<String, List<String>>()
        val tracker = DeviceOrderTracker(
            read = { store[it].orEmpty() },
            write = { k, v -> store[k] = v },
        )
        val scopeA = deviceOrderScope(Center(url = "https://app.example", account = "a"), null)
        val scopeB = deviceOrderScope(Center(url = "https://app.example", account = "b"), null)

        assertEquals(listOf("a", "b"), tracker.apply(listOf(device("a"), device("b")), scopeA).map { it.id })
        assertEquals(listOf("b", "a"), tracker.apply(listOf(device("b"), device("a")), scopeB).map { it.id })

        val reloaded = DeviceOrderTracker(
            read = { store[it].orEmpty() },
            write = { k, v -> store[k] = v },
        )
        assertEquals(listOf("a", "b"), reloaded.apply(listOf(device("b"), device("a")), scopeA).map { it.id })
        assertEquals(listOf("b", "a"), reloaded.apply(listOf(device("a"), device("b")), scopeB).map { it.id })
    }

    @Test
    fun manualMovePersistsAcrossUpdatesAndReloads() {
        val store = mutableMapOf<String, List<String>>()
        val tracker = DeviceOrderTracker(
            read = { store[it].orEmpty() },
            write = { k, v -> store[k] = v },
        )
        val scope = deviceOrderScope(Center(url = "https://app.example", account = "a"), null)
        val initial = listOf(device("a"), device("b"), device("c"))

        val moved = tracker.move(2, 0, initial, scope)
        assertEquals(listOf("c", "a", "b"), moved.map { it.id })

        val updated = tracker.apply(listOf(device("b", online = true), device("a"), device("c")), scope)
        assertEquals(listOf("c", "a", "b"), updated.map { it.id })

        val reloaded = DeviceOrderTracker(
            read = { store[it].orEmpty() },
            write = { k, v -> store[k] = v },
        )
        assertEquals(listOf("c", "a", "b"), reloaded.apply(initial, scope).map { it.id })
    }
}
