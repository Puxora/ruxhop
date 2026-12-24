package app.ruxhop.android.platform

import app.ruxhop.android.core.RuxHopFailure
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import java.io.InputStream
import java.io.OutputStream

internal data class FilePreparation(
    val index: Int = 1,
    val name: String? = null,
    val copied: Long = 0,
    val total: Long? = null,
) {
    // Some providers omit SIZE or report the size before transcoding.
    val fraction: Float?
        get() = total?.takeIf { it > 0 && copied <= it }?.let { copied.toFloat() / it }
}

internal suspend fun copyForSend(
    input: InputStream,
    output: OutputStream,
    limit: Long,
    report: suspend (Long) -> Unit,
): Long {
    val buffer = ByteArray(128 * 1024)
    var size = 0L
    var lastUpdate = System.nanoTime()
    val context = currentCoroutineContext()
    while (true) {
        context.ensureActive()
        val read = input.read(buffer)
        if (read < 0) break
        context.ensureActive()
        if (read > limit - size) throw RuxHopFailure("limit")
        output.write(buffer, 0, read)
        size += read
        val now = System.nanoTime()
        if (now - lastUpdate >= 100_000_000L) {
            report(size)
            lastUpdate = now
        }
    }
    context.ensureActive()
    report(size)
    return size
}
