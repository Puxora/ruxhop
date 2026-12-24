package app.ruxhop.android.core

import kotlinx.serialization.Serializable
import java.net.URI

internal val oauthProviderIds = listOf("linuxdo", "github", "google")

internal fun resolveLoginProviders(
    origin: String?,
    official: Boolean,
    confirmed: Map<String, List<String>>,
): List<String> = origin?.let(confirmed::get) ?: if (official) oauthProviderIds else emptyList()

@Serializable
internal data class DeviceState(
    val id: String,
    val inbox: String? = null,
    val me: String? = null,
    val owner: String? = null,
    val revoked: Boolean = false,
    val center: Center? = null,
    val internet: Boolean = false,
    val autoAll: Boolean? = null,
    val devices: List<Device> = emptyList(),
    val invite: Invite? = null,
    val joining: String? = null,
    val requests: List<DeviceRequest> = emptyList(),
    val jobs: List<Transfer> = emptyList(),
    val recent: List<Transfer> = emptyList(),
    val error: String? = null,
    val clipboard: List<Clip> = emptyList(),
    val clipboardSeq: Long? = null,
) {
    val isAutoReceiveAll: Boolean get() = autoAll ?: true
}

@Serializable
internal data class PoolState(
    val community: Boolean = false,
    val region: String = "",
    val source: String? = null,
)

@Serializable
internal data class Center(
    val url: String,
    val account: String,
    val relay: String? = null,
    val pool: PoolState? = null,
    val providers: Map<String, Boolean>? = null,
    val identities: Map<String, String>? = null,
    val blocked: Boolean = false,
    val disconnected: Boolean = false,
    val expires: Long = 0L,
) {
    val isOfficial: Boolean get() = isOfficialCenterUrl(url)

    val linkedProviders: List<String>
        get() = oauthProviderIds.filter { providers?.get(it) == true }

    val hostLabel: String?
        get() = runCatching {
            val uri = URI(url)
            val host = uri.host ?: return@runCatching null
            if (uri.port > 0) "$host:${uri.port}" else host
        }.getOrNull()

    val isGeneratedAccount: Boolean
        get() {
            if (!account.startsWith("user-")) return false
            val suffix = account.removePrefix("user-")
            return suffix.length == 20 && suffix.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }
        }
}

@Serializable
internal data class LinkChange(
    val label: String,
    val at: Long,
)

@Serializable
internal data class Link(
    val label: String,
    val rttMs: Long? = null,
    val loss: Double? = null,
    val relay: String? = null,
    val directTx: Long = 0L,
    val directRx: Long = 0L,
    val relayTx: Long = 0L,
    val relayRx: Long = 0L,
    val changes: List<LinkChange> = emptyList(),
    val partial: Boolean = false,
    val switched: Boolean = false,
    val traversal: Boolean = false,
)

@Serializable
internal data class Device(
    val id: String,
    val name: String,
    val kind: String,
    val online: Boolean = false,
    val auto: Boolean = false,
    val guest: Boolean = false,
    val last: Long? = null,
    val centerOnline: Boolean = false,
    val probing: Boolean = false,
    val route: String? = null,
    val link: Link? = null,
) {
    val hasPresence: Boolean get() = online || centerOnline
    val latencyMs: Long? get() = if (online) link?.rttMs else null
}

@Serializable
internal data class Invite(
    val ticket: String? = null,
    val code: String? = null,
    val until: Long? = null,
    val url: String? = null,
    val guest: Boolean = false,
) {
    val qrPayload: String?
        get() = if (url != null && code != null) encodeConnectionCode(url, code) else ticket
}

@Serializable
internal data class DeviceRequest(
    val id: String,
    val type: String,
    val name: String? = null,
    val kind: String? = null,
    val peerName: String? = null,
    val peer: String? = null,
    val size: Long? = null,
    val file: String? = null,
    val code: String? = null,
)

@Serializable
internal data class Transfer(
    val id: String,
    val peer: String? = null,
    val peerName: String? = null,
    val name: String,
    val size: Long,
    val done: Long,
    val prepared: Long = 0,
    val incoming: Boolean,
    val status: String,
    val error: String? = null,
    val time: Long = 0L,
    val path: String? = null,
) {
    val processed: Long
        get() = if (status == "hashing") prepared else done

    val fraction: Float
        get() = if (size > 0) (processed.toDouble() / size).toFloat().coerceIn(0f, 1f) else 0f
}

@Serializable
internal data class Clip(
    val id: String,
    val kind: String,
    val incoming: Boolean = true,
    val peerName: String? = null,
    val text: String? = null,
    val size: Long = 0L,
    val time: Long = 0L,
    val width: Int? = null,
    val height: Int? = null,
    val hasImage: Boolean = false,
) {
    val isImage: Boolean get() = hasImage || kind == "image/png"
}
