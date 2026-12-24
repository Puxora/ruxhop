package app.ruxhop.android.platform

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.annotation.StringRes
import androidx.core.app.NotificationCompat
import app.ruxhop.android.MainActivity
import app.ruxhop.android.R
import app.ruxhop.android.core.DeviceState
import app.ruxhop.android.core.Transfer

internal const val OPEN_TRANSFERS = "app.ruxhop.android.OPEN_TRANSFERS"

internal enum class IncomingActivity(@param:StringRes val title: Int) {
    Waiting(R.string.receive_request),
    Receiving(R.string.status_receiving),
}

internal data class IncomingTransferUpdate(
    val activity: IncomingActivity?,
    val results: List<Transfer>,
)

internal class IncomingTransferTracker {
    private var seenReceipts: Set<String>? = null

    fun update(state: DeviceState, background: Boolean): IncomingTransferUpdate {
        val receipts = state.recent.filter { it.incoming && it.status in resultStatuses }
        val newReceipts = seenReceipts?.let { seen -> receipts.filter { it.id !in seen } }.orEmpty()
        seenReceipts = receipts.mapTo(mutableSetOf()) { it.id }

        if (!background) return IncomingTransferUpdate(null, emptyList())
        val activity = when {
            state.requests.any { it.type == "offer" } -> IncomingActivity.Waiting
            state.jobs.any { it.incoming } -> IncomingActivity.Receiving
            else -> null
        }
        return IncomingTransferUpdate(activity, newReceipts)
    }

    private companion object {
        val resultStatuses = setOf("done", "failed", "cancelled")
    }
}

internal class IncomingTransferNotifications(private val context: Context) {
    private val manager = context.getSystemService(NotificationManager::class.java)
    private val tracker = IncomingTransferTracker()
    private var displayedActivity: IncomingActivity? = null

    fun update(state: DeviceState, background: Boolean, hasIncomingProgress: Boolean) {
        val update = tracker.update(state, background)
        val activity = update.activity.takeUnless { it == IncomingActivity.Receiving && hasIncomingProgress }
        val notifications = manager ?: return
        if (Build.VERSION.SDK_INT >= 33 &&
            context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) return
        if (!notifications.areNotificationsEnabled()) return
        if (activity == displayedActivity && update.results.isEmpty()) return

        notifications.createNotificationChannel(
            NotificationChannel(CHANNEL, context.getString(R.string.incoming_notifications), NotificationManager.IMPORTANCE_HIGH),
        )
        if (activity != displayedActivity) {
            if (activity != null) {
                notifications.notify(ACTIVITY_ID, notification(activity.title).setOngoing(true).build())
            } else {
                notifications.cancel(ACTIVITY_ID)
            }
            displayedActivity = activity
        }
        if (update.results.isNotEmpty()) {
            notifications.notify(RESULT_ID, result(update.results))
        }
    }

    fun clearActivity() {
        if (displayedActivity == null) return
        manager?.cancel(ACTIVITY_ID)
        displayedActivity = null
    }

    private fun result(receipts: List<Transfer>): Notification {
        val only = receipts.singleOrNull()
        if (only != null) {
            val title = when (only.status) {
                "done" -> R.string.received
                "cancelled" -> R.string.cancelled
                else -> R.string.transfer_failed
            }
            return notification(title).setContentText(only.name).setAutoCancel(true).build()
        }
        val received = receipts.count { it.status == "done" }
        val unfinished = receipts.size - received
        val counts = listOfNotNull(
            received.takeIf { it > 0 }?.let {
                context.resources.getQuantityString(R.plurals.incoming_received_files, it, it)
            },
            unfinished.takeIf { it > 0 }?.let {
                context.resources.getQuantityString(R.plurals.incoming_unfinished_files, it, it)
            },
        )
        return notification(R.string.incoming_results)
            .setContentText(counts.joinToString(" · "))
            .setAutoCancel(true)
            .build()
    }

    private fun notification(@StringRes title: Int): NotificationCompat.Builder {
        val open = PendingIntent.getActivity(
            context,
            0,
            Intent(context, MainActivity::class.java)
                .setAction(OPEN_TRANSFERS)
                .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        return NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(android.R.drawable.stat_sys_download_done)
            .setContentTitle(context.getString(title))
            .setContentIntent(open)
            .setOnlyAlertOnce(true)
            .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
    }

    private companion object {
        const val CHANNEL = "incoming_transfers"
        const val ACTIVITY_ID = 101
        const val RESULT_ID = 102
    }
}
