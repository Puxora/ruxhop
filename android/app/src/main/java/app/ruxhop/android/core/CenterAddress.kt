package app.ruxhop.android.core

import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
import java.net.URI
import java.util.Base64
import java.util.Locale

internal const val OFFICIAL_CENTER = "https://app.ruxhop.com"
internal const val LOGIN_PREFIX = "ruxhop:login:1:"
internal const val LAN_TICKET_PREFIX = "ruxhop:1:"
internal const val CONNECTION_PREFIX = "ruxhop:connect:1:"
internal val grantToken = Regex("[a-fA-F0-9]{64}")
private val shortCode = Regex("[0-9]{9}")

internal enum class ServiceMode {
    Official,
    SelfHosted,
}

internal sealed interface ParsedConnectionCode {
    data class Lan(val code: String) : ParsedConnectionCode
    data class Short(val code: String, val url: String? = null) : ParsedConnectionCode
    data class Ticket(val ticket: String) : ParsedConnectionCode
    data class Grant(val url: String, val token: String) : ParsedConnectionCode
}

internal fun isOfficialCenterUrl(raw: String): Boolean {
    val normalized = raw.trim().lowercase(Locale.ROOT)
    return normalized == OFFICIAL_CENTER || normalized.startsWith("$OFFICIAL_CENTER/")
}

internal fun centerOrigin(address: String): String {
    val raw = address.trim()
    val uri = runCatching { URI(if ("://" in raw) raw else "https://$raw") }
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

internal fun normalizeOriginOrNull(address: String): String? =
    runCatching { centerOrigin(address) }.getOrNull()

internal fun formatConnectionCode(code: String): String {
    val digits = code.filterNot(Char::isWhitespace)
    return if (digits.length in setOf(6, 9) && digits.all { it in '0'..'9' }) {
        digits.chunked(3).joinToString(" ")
    } else code
}

internal fun encodeConnectionCode(url: String, code: String): String =
    CONNECTION_PREFIX + Base64.getEncoder().encodeToString(
        wireJson.encodeToString(ListSerializer(String.serializer()), listOf(url, code)).toByteArray(),
    )

internal fun parseConnectionCode(raw: String): ParsedConnectionCode? {
    val trimmed = raw.trim()
    if (trimmed.isEmpty()) return null

    val compact = trimmed.filterNot { it.isWhitespace() || it == '-' }
    if (shortCode.matches(compact)) return ParsedConnectionCode.Short(compact)
    if (compact.length == 6 && compact.all { it in '0'..'9' }) {
        return ParsedConnectionCode.Lan(compact)
    }
    if (trimmed.startsWith(CONNECTION_PREFIX) && trimmed.length <= 1024) {
        return runCatching {
            val bytes = Base64.getDecoder().decode(trimmed.removePrefix(CONNECTION_PREFIX))
            val fields = wireJson.decodeFromString(ListSerializer(String.serializer()), bytes.toString(Charsets.UTF_8))
            if (fields.size != 2 || !shortCode.matches(fields[1])) return null
            ParsedConnectionCode.Short(fields[1], centerOrigin(fields[0]))
        }.getOrNull()
    }
    if (trimmed.startsWith("https://") || trimmed.startsWith("http://")) {
        return runCatching {
            val uri = URI(trimmed)
            val fragment = uri.fragment.orEmpty()
            val code = fragment.removePrefix("connect=")
            if (uri.userInfo != null || uri.path != "/" || code == fragment || !shortCode.matches(code)) return null
            val origin = centerOrigin(URI(uri.scheme, null, uri.host, uri.port, null, null, null).toString())
            ParsedConnectionCode.Short(code, origin)
        }.getOrNull()
    }

    if (trimmed.startsWith(LOGIN_PREFIX)) {
        val grant = runCatching { LoginGrant.decode(trimmed) }.getOrNull() ?: return null
        return ParsedConnectionCode.Grant(grant.url, grant.token)
    }

    if (trimmed.startsWith(LAN_TICKET_PREFIX)) {
        return ParsedConnectionCode.Ticket(trimmed)
    }

    return null
}

internal fun shortDeviceId(id: String): String {
    if (id.length <= 17) return id
    return "${id.take(8)}…${id.takeLast(8)}"
}

internal data class LoginGrant(val url: String, val token: String) {
    fun encode(): String = LOGIN_PREFIX + Base64.getEncoder().encodeToString(
        wireJson.encodeToString(ListSerializer(String.serializer()), listOf(url, token)).toByteArray(),
    )

    companion object {
        fun decode(value: String): LoginGrant {
            val trimmed = value.trim()
            if (!trimmed.startsWith(LOGIN_PREFIX) || trimmed.length > 4096) throw RuxHopFailure("invite")
            val fields = runCatching {
                val bytes = Base64.getDecoder().decode(trimmed.substring(LOGIN_PREFIX.length))
                wireJson.decodeFromString(ListSerializer(String.serializer()), bytes.toString(Charsets.UTF_8))
            }.getOrElse { throw RuxHopFailure("invite") }
            if (fields.size != 2 || !grantToken.matches(fields[1])) throw RuxHopFailure("invite")
            return LoginGrant(centerOrigin(fields[0]), fields[1])
        }
    }
}
