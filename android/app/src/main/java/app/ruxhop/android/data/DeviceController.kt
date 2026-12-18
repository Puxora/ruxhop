package app.ruxhop.android.data

import android.content.ClipboardManager
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.net.wifi.WifiManager
import android.util.Base64
import androidx.core.net.toUri
import app.ruxhop.android.R
import app.ruxhop.android.core.Clip
import app.ruxhop.android.core.DeviceState
import app.ruxhop.android.core.Invite
import app.ruxhop.android.core.LoginGrant
import app.ruxhop.android.core.RuxHopFailure
import app.ruxhop.android.core.Transfer
import app.ruxhop.android.core.centerOrigin
import app.ruxhop.android.core.wireJson
import app.ruxhop.android.platform.DeviceFiles
import app.ruxhop.android.platform.TransferService
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.buildJsonObject
import java.io.File
import java.security.SecureRandom
import java.util.UUID

internal class DeviceController(private val context: Context) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val repository = DeviceRepository(context)
    private val files = DeviceFiles(context, repository.inbox)
    private val refreshLock = Mutex()
    private val lifecycleLock = Mutex()
    private val snapshot = MutableStateFlow<DeviceState?>(null)
    private val notices = MutableSharedFlow<Int>(extraBufferCapacity = 8)
    private val foreground = MutableStateFlow(false)
    private val outgoing = MutableStateFlow(false)
    private val changing = MutableStateFlow(false)
    private val providers = MutableStateFlow<List<String>>(emptyList())
    private val incomingShare = MutableStateFlow<List<Uri>>(emptyList())
    private val invitation = MutableStateFlow<Invite?>(null)
    private val name = MutableStateFlow(repository.deviceName)
    private val starting = MutableStateFlow(false)
    private var poll: Job? = null
    private var idleClose: Job? = null
    private var activeSend: Job? = null
    private var oauthJob: Job? = null
    private var oauthRequestId: String? = null
    private var providersLookup: Job? = null
    private var multicast: WifiManager.MulticastLock? = null
    private var notifying = false
    private var opened = false

    val state = snapshot.asStateFlow()
    val messages = notices.asSharedFlow()
    val busy = changing.asStateFlow()
    val isSending = outgoing.asStateFlow()
    val isStarting = starting.asStateFlow()
    val loginProviders = providers.asStateFlow()
    val shared = incomingShare.asStateFlow()
    val grant = invitation.asStateFlow()
    val deviceName = name.asStateFlow()
    val lastCenter: String get() = repository.lastCenter

    fun setForeground(value: Boolean) {
        foreground.value = value
        if (value) {
            idleClose?.cancel()
            start()
        } else {
            closeWhenIdle()
        }
    }

    fun start() {
        if (starting.value || poll?.isActive == true) return
        starting.value = true
        scope.launch {
            try {
                ensureStarted()
                refreshSnapshot()
            } catch (failure: Exception) {
                report(failure, R.string.start_failed)
            } finally {
                starting.value = false
            }
        }
    }

    private suspend fun ensureStarted() {
        lifecycleLock.withLock {
            if (!opened) {
                repository.open()
                opened = true
            }
        }
        acquireMulticast()
        runPoll()
    }

    private fun runPoll() {
        if (poll?.isActive == true) return
        poll = scope.launch {
            var lastReported: String? = null
            var lastNotificationSecond = -1L
            while (isActive && opened) {
                delay(if (isTransferring()) 300 else 650)
                try {
                    val next = refreshSnapshot()
                    if (next.error != null && next.error != lastReported) {
                        lastReported = next.error
                        report(RuxHopFailure(next.error))
                    } else if (next.error == null) {
                        lastReported = null
                    }
                    if (notifying) {
                        val current = next.jobs.firstOrNull { it.status in activeStatuses }
                        val tick = android.os.SystemClock.elapsedRealtime() / 1000
                        if (current != null && tick != lastNotificationSecond) {
                            lastNotificationSecond = tick
                            runCatching { TransferService.update(context, current) }
                        }
                        if (!outgoing.value && current == null && next.requests.none { it.type == "offer" }) {
                            stopNotifications()
                        }
                    }
                } catch (error: CancellationException) {
                    throw error
                } catch (_: Exception) {
                    // Resume polling after a concurrent restart or network change.
                }
                if (!foreground.value && !isTransferring() && !changing.value) closeWhenIdle()
            }
        }
    }

    private fun closeWhenIdle() {
        if (idleClose?.isActive == true || foreground.value || isTransferring() || changing.value) return
        idleClose = scope.launch {
            delay(15_000)
            lifecycleLock.withLock {
                if (!foreground.value && !isTransferring() && !changing.value && opened) {
                    poll?.cancel()
                    poll = null
                    opened = false
                    withContext(NonCancellable) {
                        repository.close()
                        multicast?.release()
                        multicast = null
                        stopNotifications()
                    }
                }
            }
        }
    }

    private fun acquireMulticast() {
        if (multicast != null) return
        multicast = runCatching {
            context.getSystemService(WifiManager::class.java)?.createMulticastLock("RuxHop discovery")?.apply {
                setReferenceCounted(false)
                acquire()
            }
        }.getOrNull()
    }

    private suspend fun refreshSnapshot(): DeviceState = refreshLock.withLock {
        repository.snapshot().also { snapshot.value = it }
    }

    fun refresh() = task {
        repository.action("refresh")
        if (snapshot.value?.center != null) repository.action("refreshDirectory")
    }

    fun createLocal(label: String) = exclusive {
        repository.action("create") {
            put("name", label.trim())
            put("kind", "phone")
        }
        setDeviceName(label)
    }

    fun setDeviceName(value: String) {
        val trimmed = value.trim()
        if (trimmed.isNotEmpty() && trimmed.toByteArray().size <= 96) {
            repository.deviceName = trimmed
            name.value = trimmed
        }
    }

    fun discoverProviders(address: String) {
        providersLookup?.cancel()
        providers.value = emptyList()
        if (!opened) return
        providersLookup = scope.launch {
            val available = runCatching {
                val result = repository.authorize("options") { put("url", centerOrigin(address)) }
                listOf("linuxdo", "github").filter { result[it]?.jsonPrimitive?.booleanOrNull == true }
            }.getOrDefault(emptyList())
            if (isActive) providers.value = available
        }
    }

    fun login(url: String, user: String, password: String) = exclusive {
        repository.login(url, user, password)
    }

    fun redeem(grant: LoginGrant) = exclusive { repository.redeem(grant) }

    fun authorize(address: String, provider: String, browser: (Uri) -> Unit) {
        if (changing.value || oauthJob?.isActive == true) return
        val id = ByteArray(32).also(SecureRandom()::nextBytes)
            .joinToString("") { "%02x".format(it.toInt() and 0xff) }
        oauthRequestId = id
        changing.value = true
        oauthJob = scope.launch {
            try {
                ensureStarted()
                val url = centerOrigin(address)
                val begin = repository.authorize("begin") {
                    put("id", id)
                    put("url", url)
                    put("provider", provider)
                }
                browser(begin.getValue("url").jsonPrimitive.content.toUri())
                val result = repository.authorize("wait") { put("id", id) }
                val token = result.getValue("token").jsonPrimitive.content
                repository.redeem(LoginGrant(url, token))
                refreshSnapshot()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (failure: Exception) {
                report(failure)
            } finally {
                withContext(NonCancellable) {
                    cancelBrowserRequest(id)
                    oauthRequestId = null
                    changing.value = false
                }
            }
        }
    }

    fun cancelAuthorization() {
        val id = oauthRequestId ?: return
        oauthJob?.cancel()
        scope.launch { cancelBrowserRequest(id) }
    }

    private suspend fun cancelBrowserRequest(id: String) {
        runCatching { repository.authorize("cancel") { put("id", id) } }
    }

    fun invite() = task {
        val current = snapshot.value?.center
        invitation.value = if (current != null) Invite(repository.grant(current).encode())
        else wireJson.decodeFromJsonElement<DeviceState>(repository.action("invite")).invite
    }

    fun dismissInvite() {
        invitation.value = null
        if (snapshot.value?.center == null) action("cancelInvite")
    }

    fun join(ticket: String) = action("join") {
        put("ticket", ticket.trim())
        put("name", repository.deviceName)
        put("kind", "phone")
    }

    fun answer(id: String, yes: Boolean) = task {
        val request = snapshot.value?.requests?.firstOrNull { it.id == id }
        if (yes && request?.type == "offer") startNotifications()
        try {
            repository.action("answer") {
                put("id", id)
                put("yes", yes)
            }
        } catch (failure: Exception) {
            if (!isTransferring()) stopNotifications()
            throw failure
        }
    }

    fun action(op: String, fields: JsonObjectBuilder.() -> Unit = {}) = task {
        repository.action(op, fields)
    }

    fun removeDevice(id: String) = exclusive {
        if (snapshot.value?.center != null) repository.center("remove") { put("target", id) }
        else repository.action("revoke") { put("id", id) }
    }

    fun signOut() = exclusive {
        val state = snapshot.value ?: throw RuxHopFailure("invalid")
        if (isTransferring()) throw RuxHopFailure("busy")
        if (state.center?.blocked == true) repository.center("leave")
        else repository.center("remove") { put("target", state.id) }
        repository.setInternet(false)
    }

    fun setInternet(value: Boolean) = exclusive {
        if (isTransferring()) throw RuxHopFailure("busy")
        lifecycleLock.withLock { repository.setInternet(value) }
    }

    fun enqueueShare(files: List<Uri>) {
        if (files.isNotEmpty()) incomingShare.value = files
    }

    fun dismissShare() {
        incomingShare.value = emptyList()
    }

    fun send(peer: String, selection: List<Uri>) {
        if (selection.isEmpty() || activeSend?.isActive == true) return
        outgoing.value = true
        startNotifications()
        activeSend = scope.launch {
            var batch: File? = null
            try {
                ensureStarted()
                val stage = withContext(Dispatchers.IO) { files.newBatch() }
                batch = stage
                val staged = files.stage(selection, stage)
                val total = staged.sumOf { it.size }
                val batchId = UUID.randomUUID().toString()
                var offset = 0L
                for ((index, item) in staged.withIndex()) {
                    repository.action("send") {
                        put("id", peer)
                        put("path", item.file.path)
                        put("name", item.name)
                        if (staged.size > 1) put("batch", buildJsonObject {
                            put("id", batchId)
                            put("index", index + 1)
                            put("count", staged.size)
                            put("total_bytes", total)
                            put("offset_bytes", offset)
                            put("kind", "file")
                        })
                    }
                    offset += item.size
                }
                notices.tryEmit(R.string.send_done)
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (failure: Exception) {
                report(failure)
            } finally {
                withContext(NonCancellable + Dispatchers.IO) { batch?.deleteRecursively() }
                outgoing.value = false
                runCatching { refreshSnapshot() }
                if (!isTransferring()) stopNotifications()
                closeWhenIdle()
            }
        }
    }

    fun cancelTransfer(job: Transfer) = action("cancel") {
        put("id", job.id)
    }

    fun export(item: Transfer, destination: Uri) = task {
        files.export(item, destination)
        notices.tryEmit(R.string.file_saved)
    }

    fun share(item: Transfer, open: (Intent) -> Unit) = task {
        open(files.share(item, context.getString(R.string.share_file)))
    }

    fun sendText(text: String) = action("clipboardSend") {
        put("kind", "text/plain")
        put("text", text)
    }

    fun sendImage(uri: Uri) = task {
        val image = files.clipboardImage(uri)
        repository.action("clipboardSend") {
            put("kind", "image/png")
            put("data", Base64.encodeToString(image.png, Base64.NO_WRAP))
            put("width", image.width)
            put("height", image.height)
        }
    }

    fun copy(clip: Clip) = task {
        if (clip.isImage) {
            val result = repository.action("clipboardImage") { put("id", clip.id) }
            val data = (result as? kotlinx.serialization.json.JsonObject)?.get("data")?.jsonPrimitive?.content
                ?: throw RuxHopFailure("file")
            files.copyImage(Base64.decode(data, Base64.NO_WRAP), context.getString(R.string.clip_image))
        } else {
            context.getSystemService(ClipboardManager::class.java)
                .setPrimaryClip(ClipData.newPlainText(context.getString(R.string.tab_clipboard), clip.text.orEmpty()))
        }
        notices.tryEmit(R.string.copied)
    }

    private fun startNotifications() {
        if (notifying) return
        notifying = runCatching { TransferService.start(context) }.isSuccess
    }

    private fun stopNotifications() {
        if (!notifying) return
        notifying = false
        TransferService.stop(context)
    }

    private fun isTransferring(): Boolean =
        outgoing.value || snapshot.value?.jobs?.any { it.status in activeStatuses } == true

    private fun exclusive(block: suspend () -> Unit) {
        if (changing.value) return
        changing.value = true
        task(onComplete = { changing.value = false }, block = block)
    }

    private fun task(onComplete: () -> Unit = {}, block: suspend () -> Unit) {
        scope.launch {
            try {
                ensureStarted()
                block()
                refreshSnapshot()
            } catch (error: CancellationException) {
                throw error
            } catch (failure: Exception) {
                report(failure)
            } finally {
                onComplete()
            }
        }
    }

    private fun report(error: Exception, fallback: Int = R.string.error_generic) {
        notices.tryEmit(when ((error as? RuxHopFailure)?.key) {
            "address" -> R.string.error_address
            "invalid", "name", "invite", "expired", "clock" -> R.string.error_pairing
            "credentials", "oauthFailed" -> R.string.error_login
            "centerOffline", "centerConnect", "centerTimeout" -> R.string.error_center
            "offline" -> R.string.error_offline
            "denied", "removed" -> R.string.error_denied
            "busy", "bound" -> R.string.error_busy
            "limit" -> R.string.error_limit
            "file" -> R.string.error_file
            "identityFailed" -> R.string.error_identity
            "cancelled" -> return
            else -> fallback
        })
    }

    private companion object {
        val activeStatuses = setOf("offered", "waiting", "sending", "receiving", "verifying")
    }
}
