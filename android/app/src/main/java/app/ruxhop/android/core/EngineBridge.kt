package app.ruxhop.android.core

import android.content.Context
import androidx.annotation.Keep
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import java.net.InetSocketAddress
import java.net.Proxy
import java.net.ProxySelector
import java.net.URI
import java.util.concurrent.locks.ReentrantReadWriteLock
import kotlin.concurrent.read
import kotlin.concurrent.write

internal val wireJson = Json { ignoreUnknownKeys = true }

internal class RuxHopFailure(val key: String) : Exception(key)

internal object NativeBridge {
    init {
        System.loadLibrary("ruxhop_android")
    }

    external fun open(context: Context, key: ByteArray, config: String): Long
    external fun call(handle: Long, command: String): String?
    external fun oauth(handle: Long, command: String): String?
    external fun close(handle: Long)

    @Keep
    fun centerProxy(origin: String): String? = runCatching {
        val route = ProxySelector.getDefault()?.select(URI(origin))?.firstOrNull()
        if (route?.type() != Proxy.Type.HTTP) return null
        val address = route.address() as? InetSocketAddress ?: return null
        if (address.port !in 1..65535) return null
        URI("http", null, address.hostString, address.port, null, null, null).toASCIIString()
    }.getOrNull()
}

@Serializable
internal data class EngineConfig(val dir: String, val inbox: String, val internet: Boolean)

@Serializable
private data class Response(val code: Int, val message: String = "", val data: JsonElement = JsonNull)

internal class EngineBridge(private val context: Context) {
    private val lock = ReentrantReadWriteLock()
    private var handle = 0L

    suspend fun open(key: ByteArray, config: EngineConfig) = withContext(Dispatchers.IO) {
        lock.write {
            if (handle == 0L) {
                handle = NativeBridge.open(
                    context.applicationContext,
                    key,
                    wireJson.encodeToString(EngineConfig.serializer(), config),
                )
                if (handle == 0L) throw RuxHopFailure("openFailed")
            }
        }
    }

    suspend fun close() = withContext(Dispatchers.IO) {
        lock.write {
            val current = handle
            handle = 0
            if (current != 0L) NativeBridge.close(current)
        }
    }

    suspend fun request(command: String, oauth: Boolean = false): JsonElement = withContext(Dispatchers.IO) {
        lock.read {
            if (handle == 0L) throw RuxHopFailure("openFailed")
            val raw = if (oauth) NativeBridge.oauth(handle, command) else NativeBridge.call(handle, command)
            val reply = wireJson.decodeFromString<Response>(raw ?: throw RuxHopFailure("failed"))
            if (reply.code != 0) throw RuxHopFailure(reply.message.ifBlank { "failed" })
            reply.data
        }
    }
}
