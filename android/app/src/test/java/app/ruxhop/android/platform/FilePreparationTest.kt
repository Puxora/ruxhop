package app.ruxhop.android.platform

import app.ruxhop.android.core.RuxHopFailure
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.junit.Assert.*
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream

class FilePreparationTest {
    @Test fun sizeMayBeUnknownOrInaccurate() {
        assertNull(FilePreparation().fraction)
        assertNull(FilePreparation(copied = 12, total = 10).fraction)
        assertNull(FilePreparation(total = 0).fraction)
        assertEquals(0.5f, FilePreparation(copied = 4L shl 30, total = 8L shl 30).fraction)
    }

    @Test fun streamedBytesMatchAndFinishAtActualSize() = runBlocking {
        val bytes = ByteArray(540001) { it.toByte() }
        val reports = mutableListOf<Long>()
        val output = ByteArrayOutputStream()
        val size = copyForSend(bytes.inputStream(), output, bytes.size.toLong()) { reports.add(it) }
        assertArrayEquals(bytes, output.toByteArray())
        assertEquals(bytes.size.toLong(), size)
        assertEquals(size, reports.last())
    }

    @Test fun limitStopsBeforeOverflowingWrite() {
        val output = ByteArrayOutputStream()
        val error = assertThrows(RuxHopFailure::class.java) {
            runBlocking { copyForSend(ByteArray(3).inputStream(), output, 2) {} }
        }
        assertEquals("limit", error.key)
        assertEquals(0, output.size())
    }

    @Test fun cancellationDuringReadStopsBeforeWritingOrSubmitting() = runBlocking {
        val output = ByteArrayOutputStream()
        val job = launch {
            val scope = this
            val source = object : ByteArrayInputStream(ByteArray(16)) {
                override fun read(bytes: ByteArray, offset: Int, length: Int): Int {
                    scope.cancel(CancellationException("cancel"))
                    return super.read(bytes, offset, length)
                }
            }
            copyForSend(source, output, 100) { fail() }
            fail()
        }
        job.join()
        assertTrue(job.isCancelled)
        assertEquals(0, output.size())
    }
}
