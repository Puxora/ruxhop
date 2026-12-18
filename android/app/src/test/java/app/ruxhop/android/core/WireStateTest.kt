package app.ruxhop.android.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WireStateTest {
    @Test
    fun keepsDirectoryPresenceSeparateFromVerifiedConnectivity() {
        val state = wireJson.decodeFromString<DeviceState>(
            """
            {
                "id": "phone",
                "devices": [
                    {"id":"desktop","name":"Desktop","kind":"desktop","online":false,"centerOnline":true,"probing":true},
                    {"id":"server","name":"Server","kind":"desktop","online":true,"route":"relay","link":{"label":"privateRelay","rttMs":18}}
                ],
                "unknownFutureField": true
            }
            """.trimIndent(),
        )

        assertTrue(state.devices.first().centerOnline)
        assertTrue(state.devices.first().probing)
        assertTrue(state.devices.first().hasPresence)
        assertFalse(state.devices.first().online)
        assertEquals(18L, state.devices.last().link?.rttMs)
    }
}
