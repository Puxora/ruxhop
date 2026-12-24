package app.ruxhop.android.data

import app.ruxhop.android.core.Device
import app.ruxhop.android.core.RuxHopFailure
import app.ruxhop.android.platform.FilePreparation
import app.ruxhop.android.platform.StagedFile
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.util.UUID

internal data class SendProgress(
    val count: Int,
    val saved: Int = 0,
    val preparation: FilePreparation? = FilePreparation(),
)

/** Runs on the controller's main dispatcher. The bridge switches to IO for each send. */
internal class FileSendQueue(private val repository: DeviceRepository) {
    suspend fun send(
        peer: String,
        device: Device?,
        files: List<StagedFile>,
        onSaved: () -> Unit,
    ) = coroutineScope {
        val total = files.sumOf { it.size }
        val id = UUID.randomUUID().toString()
        val kind = if (files.all { it.isImage }) "image" else "file"
        val pending = files.withIndex().toMutableList()
        val active = mutableSetOf<String>()
        var saved = 0L
        var error: Exception? = null
        val width = when {
            device?.kind == "web" -> 1
            device?.route == "lan" -> 3
            else -> 2
        }
        val workers = List(minOf(width, files.size)) {
            launch {
                while (pending.isNotEmpty()) {
                    val position = pending.indexOfFirst { it.value.name !in active }
                    if (position < 0) break
                    val (index, item) = pending.removeAt(position)
                    active += item.name
                    val offset = saved
                    try {
                        repository.action("send") {
                            put("id", peer)
                            put("path", item.file.path)
                            put("name", item.name)
                            put("batch", buildJsonObject {
                                put("id", id)
                                put("index", index + 1)
                                put("count", files.size)
                                put("totalBytes", total)
                                put("offsetBytes", offset)
                                put("kind", kind)
                            })
                        }
                        saved += item.size
                        onSaved()
                    } catch (cancelled: CancellationException) {
                        throw cancelled
                    } catch (failure: Exception) {
                        if (failure is RuxHopFailure && failure.key == "batchCancelled") pending.clear()
                        if (error == null) error = failure
                    } finally {
                        active -= item.name
                    }
                }
            }
        }
        workers.forEach { it.join() }
        error?.let { throw it }
        Unit
    }
}
