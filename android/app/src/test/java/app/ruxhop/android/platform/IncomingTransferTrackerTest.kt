package app.ruxhop.android.platform

import app.ruxhop.android.core.DeviceRequest
import app.ruxhop.android.core.DeviceState
import app.ruxhop.android.core.Transfer
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class IncomingTransferTrackerTest {
    private val initial = DeviceState(id = "local")
    private val incoming = Transfer(
        id = "incoming",
        name = "photo.jpg",
        size = 100L,
        done = 0L,
        incoming = true,
        status = "receiving",
    )

    @Test
    fun backgroundOffersAndAutomaticReceivesHaveActivity() {
        val tracker = IncomingTransferTracker()
        val offer = initial.copy(requests = listOf(DeviceRequest(id = "offer", type = "offer")))
        assertEquals(IncomingActivity.Waiting, tracker.update(offer, background = true).activity)
        val receiving = initial.copy(jobs = listOf(incoming))
        assertEquals(IncomingActivity.Receiving, tracker.update(receiving, background = true).activity)
        assertEquals(null, tracker.update(receiving, background = false).activity)
    }

    @Test
    fun aFastBackgroundReceiveReportsTheNewReceiptExactlyOnce() {
        val tracker = IncomingTransferTracker()
        val old = incoming.copy(id = "old", status = "done")
        val completed = incoming.copy(status = "done", done = incoming.size)
        val refused = incoming.copy(id = "refused", status = "denied")
        assertTrue(tracker.update(initial.copy(recent = listOf(old)), background = true).results.isEmpty())
        val updated = initial.copy(recent = listOf(completed, refused, old))
        assertEquals(listOf(completed), tracker.update(updated, background = true).results)
        assertTrue(tracker.update(updated, background = true).results.isEmpty())
    }

    @Test
    fun foregroundResultsDoNotBecomeBackgroundNotificationsLater() {
        val tracker = IncomingTransferTracker()
        tracker.update(initial, background = false)
        val completed = initial.copy(recent = listOf(incoming.copy(status = "failed")))
        assertTrue(tracker.update(completed, background = false).results.isEmpty())
        assertTrue(tracker.update(completed, background = true).results.isEmpty())
    }
}
