package app.ruxhop.android.platform

import android.content.Intent
import android.net.Uri
import androidx.core.content.IntentCompat

internal fun sharedFiles(intent: Intent): List<Uri> {
    val streams = when (intent.action) {
        Intent.ACTION_SEND -> listOfNotNull(IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java))
        Intent.ACTION_SEND_MULTIPLE -> IntentCompat.getParcelableArrayListExtra(
            intent, Intent.EXTRA_STREAM, Uri::class.java,
        ).orEmpty()
        else -> return emptyList()
    }
    val clip = intent.clipData
    val attached = (0 until (clip?.itemCount ?: 0)).mapNotNull { clip?.getItemAt(it)?.uri }
    return (streams + attached).distinct().filter { it.scheme == "content" }.take(500)
}
