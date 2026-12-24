package app.ruxhop.android.data

import app.ruxhop.android.core.Invite
import app.ruxhop.android.core.RuxHopFailure
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

// A synchronous JNI call cannot be interrupted by cancelling its caller. Keep
// the worker under the controller's supervisor and bound the UI's wait for it.
internal suspend fun <T> CoroutineScope.awaitNative(
    timeoutMs: Long,
    operation: suspend () -> T,
): T {
    val worker = async { operation() }
    try {
        val result = withTimeoutOrNull(timeoutMs) { Result.success(worker.await()) }
            ?: throw RuxHopFailure("centerTimeout")
        return result.getOrThrow()
    } finally {
        worker.cancel()
    }
}

// Owned by the session so leaving and re-entering the tab shares the same
// single-use code. Only the current session may publish a result.
internal class HomeCodeLoader(
    private val scope: CoroutineScope,
    private val request: suspend (fresh: Boolean) -> Invite?,
    private val errorMessage: (Exception) -> Int?,
    private val canRetry: () -> Boolean,
    private val timeoutMs: Long = 25_000,
) {
    private val current = MutableStateFlow<Invite?>(null)
    private val pending = MutableStateFlow(false)
    private val failure = MutableStateFlow<Int?>(null)
    val invite = current.asStateFlow()
    val loading = pending.asStateFlow()
    val error = failure.asStateFlow()

    private var active: Job? = null
    private var retry: Job? = null
    private var attempts = 0
    private var generation = 0L

    fun reset() {
        generation++
        active?.cancel()
        active = null
        retry?.cancel()
        retry = null
        attempts = 0
        current.value = null
        pending.value = false
        failure.value = null
    }

    fun recover() {
        if (attempts > 0 && canRetry()) load(fresh = true, silent = false)
    }

    fun load(fresh: Boolean, silent: Boolean) {
        if (active?.isActive == true) return
        retry?.cancel()
        retry = null
        val version = generation
        val task = scope.launch(start = CoroutineStart.LAZY) {
            if (!silent) {
                pending.value = true
                failure.value = null
            }
            try {
                val result = scope.awaitNative(timeoutMs) { request(fresh) }
                if (generation != version) return@launch
                current.value = result
                failure.value = null
                attempts = 0
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (error: Exception) {
                if (generation != version) return@launch
                val reason = (error as? RuxHopFailure)?.key
                // After a lost reply the center may already have replaced the old code.
                current.value = null
                failure.value = errorMessage(error)
                val wait = when (reason) {
                    "centerOffline", "centerConnect", "centerTimeout", "busy" -> 1_500L shl attempts.coerceAtMost(3)
                    "rate" -> 30_000L
                    else -> null
                }
                if (wait != null) {
                    attempts++
                    retry = scope.launch {
                        delay(wait)
                        retry = null
                        recover()
                    }
                } else {
                    attempts = 0
                }
            } finally {
                if (generation == version) pending.value = false
            }
        }
        active = task
        task.start()
    }
}
