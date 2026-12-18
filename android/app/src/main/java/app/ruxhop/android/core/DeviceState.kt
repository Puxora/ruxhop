package app.ruxhop.android.core

import kotlinx.serialization.Serializable

@Serializable
internal data class DeviceState(
    val id: String,
    val me: String? = null,
    val owner: String? = null,
    val revoked: Boolean = false,
    val center: Center? = null,
    val internet: Boolean = false,
    val autoAll: Boolean = false,
    val devices: List<Device> = emptyList(),
    val invite: Invite? = null,
    val joining: String? = null,
    val requests: List<DeviceRequest> = emptyList(),
    val jobs: List<Transfer> = emptyList(),
    val recent: List<Transfer> = emptyList(),
    val error: String? = null,
    val clipboard: List<Clip> = emptyList(),
)

@Serializable
internal data class Center(
    val url: String,
    val account: String,
    val blocked: Boolean = false,
    val disconnected: Boolean = false,
)

@Serializable
internal data class Device(
    val id: String,
    val name: String,
    val kind: String,
    val online: Boolean = false,
    val auto: Boolean = false,
    val last: Long? = null,
    val centerOnline: Boolean = false,
    val probing: Boolean = false,
    val route: String? = null,
    val link: Link? = null,
) {
    val hasPresence: Boolean get() = online || centerOnline
}

@Serializable
internal data class Link(val label: String, val rttMs: Long? = null)

@Serializable
internal data class Invite(val ticket: String? = null, val code: String? = null, val until: Long? = null)

@Serializable
internal data class DeviceRequest(
    val id: String,
    val type: String,
    val name: String? = null,
    val peerName: String? = null,
    val peer: String? = null,
    val size: Long? = null,
    val file: String? = null,
    val code: String? = null,
)

@Serializable
internal data class Transfer(
    val id: String,
    val peer: String,
    val peerName: String? = null,
    val name: String,
    val size: Long,
    val done: Long,
    val incoming: Boolean,
    val status: String,
    val error: String? = null,
    val time: Long,
    val path: String? = null,
) {
    val fraction: Float
        get() = if (size > 0) (done.toDouble() / size).toFloat().coerceIn(0f, 1f) else 0f
}

@Serializable
internal data class Clip(
    val id: String,
    val kind: String,
    val incoming: Boolean,
    val peerName: String? = null,
    val text: String? = null,
    val size: Long = 0,
    val time: Long,
) {
    val isImage: Boolean get() = kind == "image/png"
}
