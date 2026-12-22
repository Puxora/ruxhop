package app.ruxhop.android.core

import android.os.SystemClock
import kotlin.math.ceil

internal data class TransferTelemetry(
    val bytesPerSec: Double,
    val etaSeconds: Long?,
)

internal class TransferSpeedTracker(
    private val windowMs: Long = 2_600L,
    private val nowMs: () -> Long = { SystemClock.elapsedRealtime() },
) {
    private data class Sample(val atMs: Long, val bytes: Long)

    private val history = HashMap<String, ArrayDeque<Sample>>()

    fun reset() {
        history.clear()
    }

    fun updateAll(jobs: List<Transfer>): Map<String, TransferTelemetry> {
        val now = nowMs()
        val activeIds = jobs.mapTo(HashSet(jobs.size)) { it.id }
        history.keys.retainAll(activeIds)

        val result = HashMap<String, TransferTelemetry>(jobs.size)
        for (job in jobs) {
            if (job.status !in transferringStatuses) {
                history.remove(job.id)
                continue
            }

            val samples = history.getOrPut(job.id) { ArrayDeque() }
            if (samples.isNotEmpty() && job.done < samples.last().bytes) {
                samples.clear()
            }
            if (samples.isEmpty() || job.done > samples.last().bytes) {
                samples.addLast(Sample(now, job.done))
            }

            val cutoff = now - windowMs
            while (samples.size > 2 && samples.first().atMs < cutoff) {
                samples.removeFirst()
            }

            if (samples.size < 2) continue
            val first = samples.first()
            val last = samples.last()
            val dtSec = (last.atMs - first.atMs) / 1000.0
            val deltaBytes = last.bytes - first.bytes
            if (dtSec < 0.25 || deltaBytes <= 0L) continue

            val bps = deltaBytes.toDouble() / dtSec
            val eta = if (job.size > 0L && bps > 0.0) {
                val remaining = (job.size - job.done).coerceAtLeast(0L)
                ceil(remaining / bps).toLong()
            } else {
                null
            }
            result[job.id] = TransferTelemetry(bytesPerSec = bps, etaSeconds = eta)
        }
        return result
    }

    private companion object {
        val transferringStatuses = setOf("sending", "receiving")
    }
}
