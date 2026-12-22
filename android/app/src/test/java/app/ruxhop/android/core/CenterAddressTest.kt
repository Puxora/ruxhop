package app.ruxhop.android.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CenterAddressTest {
    @Test
    fun preservesCustomPortAndAcceptsHostWithoutScheme() {
        assertEquals("https://center.example:8443", centerOrigin(" center.example:8443/ "))
    }

    @Test(expected = RuxHopFailure::class)
    fun refusesCredentialsInCenterAddress() {
        centerOrigin("https://alice@example.com")
    }

    @Test(expected = RuxHopFailure::class)
    fun refusesLinksInsteadOfCenterOrigins() {
        centerOrigin("https://center.example/auth?code=123")
    }

    @Test
    fun pairsUsingTheExistingCrossPlatformLoginGrantFormat() {
        val grant = LoginGrant("https://center.example:8443", "ab".repeat(32))
        assertEquals(grant, LoginGrant.decode(grant.encode()))
    }

    @Test(expected = RuxHopFailure::class)
    fun rejectsMalformedQrPayload() {
        LoginGrant.decode("ruxhop:login:1:not-a-grant")
    }

    @Test
    fun parsesAndFormatsConnectionCodesConsistentlyWithIos() {
        assertEquals("123 456", formatConnectionCode("123456"))
        assertEquals("012 345 678", formatConnectionCode("012345678"))
        assertEquals(ParsedConnectionCode.Short("012345678"), parseConnectionCode("012 345 678"))
        assertEquals(
            ParsedConnectionCode.Short("012345678", "https://center.example:8443"),
            parseConnectionCode(encodeConnectionCode("https://center.example:8443", "012345678")),
        )
        assertEquals(ParsedConnectionCode.Lan("123456"), parseConnectionCode("123-456"))
        assertEquals(ParsedConnectionCode.Ticket("ruxhop:1:abc"), parseConnectionCode("ruxhop:1:abc"))

        val grant = LoginGrant("https://center.example:8443", "ab".repeat(32))
        val parsed = parseConnectionCode(grant.encode())
        assertTrue(parsed is ParsedConnectionCode.Grant)
        assertEquals("https://center.example:8443", (parsed as ParsedConnectionCode.Grant).url)
        assertNull(parseConnectionCode("invalid"))
    }
}
