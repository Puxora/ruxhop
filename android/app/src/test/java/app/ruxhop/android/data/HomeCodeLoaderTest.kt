package app.ruxhop.android.data

import app.ruxhop.android.core.Invite
import app.ruxhop.android.core.RuxHopFailure
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.yield
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

class HomeCodeLoaderTest {
    private fun verify(block: suspend (CoroutineScope) -> Unit) = runBlocking {
        val scope = CoroutineScope(coroutineContext + SupervisorJob())
        try {
            withTimeout(5_000) { block(scope) }
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun stalledNativeWorkDoesNotHoldSpinnerOrOverwriteTheRetry() = verify { scope ->
        val release = CompletableDeferred<Unit>()
        var calls = 0
        val codes = HomeCodeLoader(scope, {
            if (++calls == 1) {
                withContext(NonCancellable) { release.await() }
                Invite(code = "111111111")
            } else Invite(code = "222222222")
        }, { if ((it as? RuxHopFailure)?.key == "centerTimeout") 1 else 2 }, { true }, 100)
        codes.load(true, false)
        codes.load(true, false)
        assertEquals(1, codes.error.first { it != null })
        assertEquals(1, calls)
        assertFalse(codes.loading.value)
        codes.recover()
        codes.invite.first { it != null }
        release.complete(Unit)
        yield()
        assertEquals("222222222", codes.invite.value?.code)
        assertNull(codes.error.value)
    }

    @Test
    fun onlyTransientFailuresAreRetriedAndLogoutClearsTheCode() = verify { scope ->
        var calls = 0
        val codes = HomeCodeLoader(scope, {
            when (++calls) {
                1 -> throw RuxHopFailure("centerOffline")
                2 -> Invite(code = "123456789")
                else -> throw RuxHopFailure("removed")
            }
        }, { 1 }, { true })
        codes.load(true, false)
        codes.error.first { it != null }
        codes.invite.first { it != null }
        assertEquals(2, calls)
        codes.load(true, true)
        codes.error.first { it != null }
        codes.recover()
        yield()
        assertEquals(3, calls)
        assertNull(codes.invite.value)
        codes.reset()
        assertNull(codes.error.value)
    }

    @Test
    fun detachedTabAndSessionChangeCannotBringBackAnOldCode() = verify { scope ->
        val started = CompletableDeferred<Unit>()
        val release = CompletableDeferred<Unit>()
        val codes = HomeCodeLoader(scope, {
            started.complete(Unit)
            withContext(NonCancellable) { release.await() }
            Invite(code = "111111111")
        }, { 1 }, { false })
        codes.load(true, false)
        started.await()
        codes.reset()
        release.complete(Unit)
        yield()
        assertNull(codes.invite.value)
        assertFalse(codes.loading.value)
    }
}
