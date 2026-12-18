package app.ruxhop.android.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TransferSpeedTest {
    private fun job(
        id: String = "j1",
        done: Long,
        size: Long = 10_000L,
        status: String = "sending",
    ) = Transfer(
        id = id,
        peer = "peer1",
        name = "video.mp4",
        size = size,
        done = done,
        incoming = false,
        status = status,
    )

    @Test
    fun calculatesSpeedAndEtaWithinSlidingWindow() {
        var now = 1_000L
        val tracker = TransferSpeedTracker(windowMs = 2_600L) { now }

        assertTrue(tracker.updateAll(listOf(job(done = 0L))).isEmpty())

        now = 1_150L
        // dt = 0.15s (< 0.25s warmup), should wait for stable sample
        assertTrue(tracker.updateAll(listOf(job(done = 1_000L))).isEmpty())

        now = 2_000L
        val stats = tracker.updateAll(listOf(job(done = 2_000L)))
        val telemetry = stats["j1"]!!
        assertEquals(2_000.0, telemetry.bytesPerSec, 1.0)
        assertEquals(4L, telemetry.etaSeconds)
    }

    @Test
    fun clearsTelemetryWhenPhaseChangesOrJobFinishes() {
        var now = 1_000L
        val tracker = TransferSpeedTracker(windowMs = 2_600L) { now }

        tracker.updateAll(listOf(job(done = 0L)))
        now = 2_000L
        assertTrue(tracker.updateAll(listOf(job(done = 4_000L))).containsKey("j1"))

        now = 2_300L
        val verifying = tracker.updateAll(listOf(job(done = 10_000L, status = "verifying")))
        assertNull(verifying["j1"])

        val finished = tracker.updateAll(emptyList())
        assertFalse(finished.containsKey("j1"))
    }

    @Test
    fun resetsSamplesWhenByteCountRegresses() {
        var now = 1_000L
        val tracker = TransferSpeedTracker(windowMs = 2_600L) { now }

        tracker.updateAll(listOf(job(done = 5_000L)))
        now = 2_000L
        assertTrue(tracker.updateAll(listOf(job(done = 8_000L))).containsKey("j1"))

        now = 2_500L
        // Regression clears old samples so only 1 sample exists until next tick
        assertTrue(tracker.updateAll(listOf(job(done = 1_000L))).isEmpty())
    }
}
