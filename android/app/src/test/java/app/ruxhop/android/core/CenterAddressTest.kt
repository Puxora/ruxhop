package app.ruxhop.android.core

import org.junit.Assert.assertEquals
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
}
