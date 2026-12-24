package app.ruxhop.android.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WireStateTest {
    @Test
    fun officialLoginShowsGoogleUntilTheCenterConfirmsItsOptions() {
        val official = "https://official.example"
        assertEquals(
            listOf("linuxdo", "github", "google"),
            resolveLoginProviders(official, official = true, confirmed = emptyMap()),
        )
        assertEquals(
            emptyList<String>(),
            resolveLoginProviders(official, official = true, confirmed = mapOf(official to emptyList())),
        )
    }

    @Test
    fun selfHostedLoginOnlyUsesOptionsFromItsOwnCenter() {
        val official = "https://official.example"
        val custom = "https://custom.example"
        val confirmed = mapOf(official to listOf("linuxdo", "github", "google"))
        assertEquals(emptyList<String>(), resolveLoginProviders(custom, official = false, confirmed = confirmed))
        assertEquals(
            listOf("github"),
            resolveLoginProviders(custom, official = false, confirmed = confirmed + (custom to listOf("github"))),
        )
    }

    @Test
    fun recognizesLinkedGoogleAccountsAndIgnoresUnknownProviders() {
        val center = wireJson.decodeFromString<Center>(
            """{"url":"https://example.test","account":"a","providers":{"google":true,"github":false,"unknown":true}}""",
        )
        assertEquals(listOf("google"), center.linkedProviders)
        assertTrue(center.copy(providers = null).linkedProviders.isEmpty())
    }

    @Test
    fun keepsDirectoryPresenceSeparateFromVerifiedConnectivityAndParsesLinkDetails() {
        val state = wireJson.decodeFromString<DeviceState>(
            """
            {
                "id": "phone",
                "inbox": "/tmp/inbox",
                "clipboardSeq": 7,
                "devices": [
                    {"id":"desktop","name":"Desktop","kind":"desktop","online":false,"centerOnline":true,"probing":true,"last":1700000000},
                    {"id":"server","name":"Server","kind":"desktop","online":true,"route":"relay","link":{"label":"privateRelay","rttMs":18,"loss":0.25,"directTx":120,"directRx":240,"relayTx":10,"relayRx":20,"switched":true,"traversal":true}}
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
        assertEquals(120L, state.devices.last().link?.directTx)
        assertTrue(state.devices.last().link?.traversal == true)
        assertEquals(7L, state.clipboardSeq)

        val order = DeviceOrderTracker(read = { listOf("server", "desktop") }, write = { _, _ -> })
        assertEquals("server", order.apply(state.devices, "test").first().id)
    }
}
