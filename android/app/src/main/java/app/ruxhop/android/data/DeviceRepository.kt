package app.ruxhop.android.data

import android.content.Context
import android.os.Build
import androidx.core.content.edit
import app.ruxhop.android.core.Center
import app.ruxhop.android.core.DeviceState
import app.ruxhop.android.core.EngineBridge
import app.ruxhop.android.core.EngineConfig
import app.ruxhop.android.core.InstallIdentity
import app.ruxhop.android.core.LoginGrant
import app.ruxhop.android.core.OFFICIAL_CENTER
import app.ruxhop.android.core.RuxHopFailure
import app.ruxhop.android.core.centerOrigin
import app.ruxhop.android.core.wireJson
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import java.io.File

internal class DeviceRepository(context: Context) {
    private val engine = EngineBridge(context)
    private val identity = InstallIdentity(context)
    private val prefs = context.getSharedPreferences("ruxhop_settings", Context.MODE_PRIVATE)
    private val engineDir = File(context.filesDir, "engine")
    val inbox = File(context.filesDir, "inbox")

    var deviceName: String
        get() = prefs.getString("device_name", null) ?: Build.MODEL.take(24).ifBlank { "Android" }
        set(value) { prefs.edit { putString("device_name", value) } }

    var lastCenter: String
        get() = prefs.getString("last_center", null) ?: OFFICIAL_CENTER
        set(value) { prefs.edit { putString("last_center", value) } }

    private var internet: Boolean
        get() = prefs.getBoolean("internet", false)
        set(value) { prefs.edit { putBoolean("internet", value) } }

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

    suspend fun center(op: String, fields: JsonObjectBuilder.() -> Unit = {}): JsonElement =
        action("center") {
            put("request", buildJsonObject {
                put("op", op)
                fields()
            })
        }

    suspend fun login(address: String, username: String, password: String) {
        val origin = centerOrigin(address)
        center("login") {
            put("url", origin)
            put("name", deviceName)
            put("username", username.trim())
            put("password", password)
        }
        lastCenter = origin
        setInternet(true)
    }

    suspend fun redeem(grant: LoginGrant) {
        center("redeem") {
            put("url", grant.url)
            put("name", deviceName)
            put("token", grant.token)
        }
        lastCenter = grant.url
        setInternet(true)
    }

    suspend fun grant(center: Center): LoginGrant {
        val data = center("grant").jsonObject
        val token = data["token"]?.jsonPrimitive?.contentOrNull ?: throw RuxHopFailure("invalid")
        return LoginGrant(center.url, token)
    }

    suspend fun authorize(op: String, fields: JsonObjectBuilder.() -> Unit = {}): JsonObject =
        engine.request(buildJsonObject {
            put("op", op)
            fields()
        }.toString(), oauth = true).jsonObject
}
