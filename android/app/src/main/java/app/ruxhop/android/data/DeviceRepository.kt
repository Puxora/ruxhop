package app.ruxhop.android.data

import android.content.Context
import android.os.Build
import android.os.SystemClock
import android.util.Base64
import android.util.Log
import androidx.core.content.edit
import app.ruxhop.android.core.Center
import app.ruxhop.android.core.DeviceState
import app.ruxhop.android.core.EngineBridge
import app.ruxhop.android.core.EngineConfig
import app.ruxhop.android.core.InstallIdentity
import app.ruxhop.android.core.Invite
import app.ruxhop.android.core.LoginGrant
import app.ruxhop.android.core.OFFICIAL_CENTER
import app.ruxhop.android.core.RuxHopFailure
import app.ruxhop.android.core.ServiceMode
import app.ruxhop.android.core.centerOrigin
import app.ruxhop.android.core.encodeConnectionCode
import app.ruxhop.android.core.isOfficialCenterUrl
import app.ruxhop.android.core.normalizeOriginOrNull
import app.ruxhop.android.core.wireJson
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

internal class DeviceRepository(context: Context) {
    private val engine = EngineBridge(context)
    private val identity = InstallIdentity(context)
    private val prefs = context.getSharedPreferences("ruxhop_settings", Context.MODE_PRIVATE)
    private val engineDir = File(context.filesDir, "engine")
    val inbox = File(context.filesDir, "inbox")

    var deviceName: String
        get() = prefs.getString("device_name", null) ?: Build.MODEL.take(24).ifBlank { "Android" }
        set(value) { prefs.edit { putString("device_name", value) } }

    var serviceMode: ServiceMode
        get() {
            val saved = prefs.getString("service_mode", null)
            return when (saved) {
                ServiceMode.Official.name -> ServiceMode.Official
                ServiceMode.SelfHosted.name -> ServiceMode.SelfHosted
                else -> {
                    val custom = customCenterUrl
                    if (custom.isNotEmpty() && !isOfficialCenterUrl(custom)) ServiceMode.SelfHosted
                    else ServiceMode.Official
                }
            }
        }
        set(value) { prefs.edit { putString("service_mode", value.name) } }

    var customCenterUrl: String
        get() {
            val saved = (prefs.getString("custom_center_url", null)
                ?: prefs.getString("last_center", null)).orEmpty().trim()
            return if (isOfficialCenterUrl(saved)) "" else saved
        }
        set(value) {
            val trimmed = value.trim()
            prefs.edit {
                putString("custom_center_url", if (isOfficialCenterUrl(trimmed)) "" else trimmed)
            }
        }

    var showOfflineDevices: Boolean
        get() = prefs.getBoolean("show_offline_devices", false)
        set(value) { prefs.edit { putBoolean("show_offline_devices", value) } }

    fun claimIncomingNotificationPrompt(): Boolean {
        if (prefs.getBoolean("incoming_notification_prompted", false)) return false
        prefs.edit { putBoolean("incoming_notification_prompted", true) }
        return true
    }

    fun readDeviceOrder(key: String): List<String> {
        val raw = prefs.getString(key, null) ?: return emptyList()
        return runCatching {
            wireJson.decodeFromString<List<String>>(raw)
        }.getOrDefault(emptyList())
    }

    fun writeDeviceOrder(key: String, ids: List<String>) {
        prefs.edit { putString(key, wireJson.encodeToString(ids)) }
    }

    val activeCenterUrl: String
        get() = if (serviceMode == ServiceMode.Official) OFFICIAL_CENTER else customCenterUrl

    var lastCenter: String
        get() = activeCenterUrl.ifBlank { OFFICIAL_CENTER }
        set(value) { syncFromActiveCenter(value) }

    private var internet: Boolean
        get() = prefs.getBoolean("internet", false)
        set(value) { prefs.edit { putBoolean("internet", value) } }

    fun syncFromActiveCenter(rawUrl: String?) {
        val trimmed = rawUrl?.trim().orEmpty()
        if (trimmed.isEmpty()) return
        if (isOfficialCenterUrl(trimmed)) {
            serviceMode = ServiceMode.Official
        } else {
            serviceMode = ServiceMode.SelfHosted
            customCenterUrl = trimmed
        }
    }

    suspend fun testCustomServer(rawUrl: String): Boolean = withContext(Dispatchers.IO) {
        val origin = normalizeOriginOrNull(rawUrl) ?: return@withContext false
        val endpoint = runCatching { URL("$origin/v1/oauth/options") }.getOrNull() ?: return@withContext false
        val connection = (endpoint.openConnection() as? HttpURLConnection) ?: return@withContext false
        try {
            connection.connectTimeout = 5_000
            connection.readTimeout = 5_000
            connection.useCaches = false
            connection.requestMethod = "GET"
            connection.codeInRange()
        } catch (_: Exception) {
            false
        } finally {
            connection.disconnect()
        }
    }

    private fun HttpURLConnection.codeInRange(): Boolean {
        val code = responseCode
        return code in 200..499
    }

    suspend fun open(enabled: Boolean = internet) {
        val seed = withContext(Dispatchers.IO) { identity.readOrCreate() }
        try {
            engine.open(seed, EngineConfig(engineDir.path, inbox.path, enabled))
        } finally {
            seed.fill(0)
        }
    }

    suspend fun close() = engine.close()

    suspend fun setInternet(enabled: Boolean) {
        val previous = snapshot().internet
        if (previous == enabled) return
        engine.close()
        try {
            open(enabled)
            internet = enabled
        } catch (failure: Exception) {
            runCatching { open(previous) }
            throw failure
        }
    }

    suspend fun action(op: String, fields: JsonObjectBuilder.() -> Unit = {}): JsonElement =
        engine.request(buildJsonObject {
            put("op", op)
            fields()
        }.toString())

    suspend fun snapshot(): DeviceState = wireJson.decodeFromJsonElement(action("view"))

    suspend fun center(op: String, fields: JsonObjectBuilder.() -> Unit = {}): JsonElement {
        val start = SystemClock.elapsedRealtime()
        var outcome = "interrupted"
        try {
            val response = action("center") {
                put("request", buildJsonObject {
                    put("op", op)
                    fields()
                })
            }
            outcome = "ok"
            return response
        } catch (failure: RuxHopFailure) {
            outcome = when (failure.key) {
                "centerTimeout", "centerConnect", "centerOffline", "busy", "rate" -> failure.key
                else -> "failed"
            }
            throw failure
        } finally {
            val elapsed = SystemClock.elapsedRealtime() - start
            // Never log an origin, identity, request body, code or exception.
            if ((op == "connection" || op == "connectionPeer" || op == "list") &&
                (outcome != "ok" || elapsed > 3_000)
            ) {
                Log.w("RuxHopCenter", "op=$op elapsed_ms=$elapsed result=$outcome")
            }
        }
    }

    suspend fun login(address: String, username: String, password: String) {
        val origin = centerOrigin(address)
        center("login") {
            put("url", origin)
            put("name", deviceName)
            put("username", username.trim())
            put("password", password)
        }
        syncFromActiveCenter(origin)
        setInternet(true)
    }

    suspend fun redeem(grant: LoginGrant) {
        center("redeem") {
            put("url", grant.url)
            put("name", deviceName)
            put("token", grant.token)
            put("remember", true)
        }
        syncFromActiveCenter(grant.url)
        setInternet(true)
    }

    suspend fun grant(center: Center): Invite {
        val data = center("connection").jsonObject
        val code = data["code"]?.jsonPrimitive?.contentOrNull ?: throw RuxHopFailure("invalid")
        val expires = data["expires"]?.jsonPrimitive?.longOrNull
            ?: (System.currentTimeMillis() / 1000L + 120L)
        return Invite(
            ticket = encodeConnectionCode(center.url, code),
            code = code,
            until = expires,
        )
    }

    suspend fun loadClipboardImage(id: String): ByteArray {
        val data = action("clipboardImage") { put("id", id) }.jsonObject
        val encoded = data["data"]?.jsonPrimitive?.contentOrNull ?: throw RuxHopFailure("missing")
        return Base64.decode(encoded, Base64.DEFAULT)
    }

    suspend fun authorize(op: String, fields: JsonObjectBuilder.() -> Unit = {}): JsonObject =
        engine.request(buildJsonObject {
            put("op", op)
            fields()
        }.toString(), oauth = true).jsonObject
}
