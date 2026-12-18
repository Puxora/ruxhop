package app.ruxhop.android.core

import java.util.Base64
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
import java.net.URI
import java.util.Locale

internal const val OFFICIAL_CENTER = "https://app.ruxhop.com"
internal const val LOGIN_PREFIX = "ruxhop:login:1:"
internal val grantToken = Regex("[a-f0-9]{64}")

internal fun centerOrigin(address: String): String {
    val raw = address.trim()
    val uri = runCatching { URI(if ("://" in raw) raw else "https://" + raw) }
        .getOrElse { throw RuxHopFailure("address") }
    val scheme = uri.scheme?.lowercase(Locale.ROOT)
    if (scheme !in setOf("http", "https") || uri.host == null || uri.userInfo != null ||
        uri.query != null || uri.fragment != null || uri.port == 0 || uri.port > 65535 ||
        uri.path.orEmpty() !in setOf("", "/")
    ) {
        throw RuxHopFailure("address")
    }
    return URI(scheme, null, uri.host, uri.port, null, null, null).toASCIIString()
}

internal data class LoginGrant(val url: String, val token: String) {
    fun encode(): String = LOGIN_PREFIX + Base64.getEncoder().encodeToString(
        wireJson.encodeToString(ListSerializer(String.serializer()), listOf(url, token)).toByteArray(),
    )

    companion object {
        fun decode(value: String): LoginGrant {
            if (!value.startsWith(LOGIN_PREFIX) || value.length > 4096) throw RuxHopFailure("invite")
            val fields = runCatching {
                val bytes = Base64.getDecoder().decode(value.substring(LOGIN_PREFIX.length))
                wireJson.decodeFromString(ListSerializer(String.serializer()), bytes.toString(Charsets.UTF_8))
            }.getOrElse { throw RuxHopFailure("invite") }
            if (fields.size != 2 || !grantToken.matches(fields[1])) throw RuxHopFailure("invite")
            return LoginGrant(centerOrigin(fields[0]), fields[1])
        }
    }
}
