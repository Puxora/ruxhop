package app.ruxhop.android.data

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Bundle
import android.os.PersistableBundle
import android.os.SystemClock
import android.util.Base64
import androidx.core.net.toUri
import app.ruxhop.android.R
import app.ruxhop.android.core.Clip
import app.ruxhop.android.core.Device
import app.ruxhop.android.core.DeviceOrderTracker
import app.ruxhop.android.core.DeviceState
import app.ruxhop.android.core.deviceOrderScope
import app.ruxhop.android.core.Invite
import app.ruxhop.android.core.LoginGrant
import app.ruxhop.android.core.ParsedConnectionCode
import app.ruxhop.android.core.RuxHopFailure
import app.ruxhop.android.core.ServiceMode
import app.ruxhop.android.core.Transfer
import app.ruxhop.android.core.TransferSpeedTracker
import app.ruxhop.android.core.TransferTelemetry
import app.ruxhop.android.core.centerOrigin
import app.ruxhop.android.core.normalizeOriginOrNull
import app.ruxhop.android.core.oauthProviderIds
import app.ruxhop.android.core.parseConnectionCode
import app.ruxhop.android.platform.DeviceFiles
import app.ruxhop.android.platform.IncomingTransferNotifications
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
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.isActive
import kotlinx.coroutines.job
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import java.io.File
import java.security.SecureRandom

internal enum class MainTab {
    Home,
    Devices,
    Clipboard,
    Transfers,
    Settings,
}

internal class DeviceController(private val context: Context) {
    private data class BrowserGrant(val grant: LoginGrant, val provider: String, val expiresAt: Long)

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val repository = DeviceRepository(context)
    private val incomingNotifications = IncomingTransferNotifications(context)
    private val files = DeviceFiles(context, repository.inbox)
    private val refreshLock = Mutex()
    private val lifecycleLock = Mutex()

    private val snapshot = MutableStateFlow<DeviceState?>(null)
    private val notices = MutableSharedFlow<Int>(extraBufferCapacity = 16)
    private val foreground = MutableStateFlow(false)
    private val preparing = mutableMapOf<String, Job>()
    private val outgoing = MutableStateFlow<Map<String, SendProgress>>(emptyMap())
    private val changing = MutableStateFlow(false)
    private val providersByOrigin = MutableStateFlow<Map<String, List<String>>>(emptyMap())
    private val incomingShare = MutableStateFlow<List<Uri>>(emptyList())
    private val invitation = MutableStateFlow<Invite?>(null)
    private val currentTab = MutableStateFlow(MainTab.Home)
    private val codes = HomeCodeLoader(
        scope = scope,
        request = ::loadHomeCode,
        errorMessage = { errorStringRes(it) ?: R.string.error_generic },
        canRetry = {
            foreground.value && currentTab.value == MainTab.Home &&
                snapshot.value?.center?.blocked == false
        },
    )
    private val name = MutableStateFlow(repository.deviceName)
    private val starting = MutableStateFlow(false)
    private val startError = MutableStateFlow<Int?>(null)
    private val unreadClips = MutableStateFlow(0)
    private val mode = MutableStateFlow(repository.serviceMode)
    private val customUrl = MutableStateFlow(repository.customCenterUrl)
    private val showOffline = MutableStateFlow(repository.showOfflineDevices)
    private val testingUrl = MutableStateFlow(false)
    private val probeOk = MutableStateFlow<Boolean?>(null)
    private val oauthLoading = MutableStateFlow<String?>(null)
    private val loginError = MutableStateFlow<Int?>(null)
    private var pendingBrowserGrant: BrowserGrant? = null
    private val thumbMap = MutableStateFlow<Map<String, Bitmap>>(emptyMap())
    private val loadingThumbIds = MutableStateFlow<Set<String>>(emptySet())
    private val transferSpeeds = MutableStateFlow<Map<String, TransferTelemetry>>(emptyMap())

    private val speedTracker = TransferSpeedTracker()
    private val deviceOrder = DeviceOrderTracker(repository::readDeviceOrder, repository::writeDeviceOrder)

    private var initializedLanding = false
    private var lastClipboardSeq: Long? = null
    private var seenIncomingJobIds = emptySet<String>()
    private var initializedJobs = false
    private var lastSilentRefreshMs = 0L

    private var poll: Job? = null
    private var idleClose: Job? = null
    private val fileQueue = FileSendQueue(repository)
    private var oauthJob: Job? = null
    private var oauthRequestId: String? = null
    private var providersLookup: Job? = null
    private var multicast: WifiManager.MulticastLock? = null
    private var notifying = false
    private var opened = false

    val state = snapshot.asStateFlow()
    val messages = notices.asSharedFlow()
    val busy = changing.asStateFlow()
    val sendingPeers = outgoing.asStateFlow()
    val isStarting = starting.asStateFlow()
    val startupError = startError.asStateFlow()
    val activeTab = currentTab.asStateFlow()
    val clipboardUnread = unreadClips.asStateFlow()
    val loginProviders = providersByOrigin.asStateFlow()
    val shared = incomingShare.asStateFlow()
    val grant = invitation.asStateFlow()
    val grantInvite = codes.invite
    val loadingCode = codes.loading
    val codeError = codes.error
    val deviceName = name.asStateFlow()
    val serviceMode = mode.asStateFlow()
    val customCenterUrl = customUrl.asStateFlow()
    val showOfflineDevices = showOffline.asStateFlow()
    val testingServer = testingUrl.asStateFlow()
    val serverProbeOK = probeOk.asStateFlow()
    val oauthLoadingProvider = oauthLoading.asStateFlow()
    val authError = loginError.asStateFlow()
    val thumbnails = thumbMap.asStateFlow()
    val loadingThumbs = loadingThumbIds.asStateFlow()
    val speeds = transferSpeeds.asStateFlow()
    val activeCenterUrl: String
        get() = if (mode.value == ServiceMode.Official) repository.activeCenterUrl else customUrl.value.trim()

    fun selectTab(tab: MainTab) {
        currentTab.value = tab
        if (tab == MainTab.Clipboard) {
            unreadClips.value = 0
        } else if (tab == MainTab.Devices) {
            scope.launch { silentRefresh() }
        }
    }

    fun claimIncomingNotificationPrompt(): Boolean = repository.claimIncomingNotificationPrompt()

    fun openTransfersFromNotification() {
        initializedLanding = true
        selectTab(MainTab.Transfers)
    }

    fun setServiceMode(next: ServiceMode) {
        repository.serviceMode = next
        mode.value = next
        probeOk.value = null
        loginError.value = null
    }

    fun setCustomCenterUrl(value: String) {
        repository.customCenterUrl = value
        customUrl.value = value
        probeOk.value = null
        loginError.value = null
    }

    fun testCustomServer() {
        if (testingUrl.value) return
        val raw = customUrl.value.trim()
        if (raw.isEmpty()) return
        testingUrl.value = true
        scope.launch {
            try {
                probeOk.value = repository.testCustomServer(raw)
            } finally {
                testingUrl.value = false
            }
        }
    }

    fun setShowOfflineDevices(value: Boolean) {
        repository.showOfflineDevices = value
        showOffline.value = value
    }

    fun clearAuthError() {
        loginError.value = null
    }

    fun setForeground(value: Boolean) {
        foreground.value = value
        if (value) {
            idleClose?.cancel()
            incomingNotifications.clearActivity()
            if (opened && poll?.isActive == true) onNetworkChanged()
            else start()
        } else {
            closeWhenIdle()
        }
    }

    fun onNetworkChanged() {
        if (foreground.value) scope.launch {
            silentRefresh(resume = true)
            codes.recover()
        }
    }

    fun start() {
        if (starting.value || poll?.isActive == true) return
        starting.value = true
        startError.value = null
        scope.launch {
            try {
                ensureStarted()
                // Opening the engine already starts discovery and the initial heartbeat.
                // An immediate resume would cancel that first request.
                refreshSnapshot()
                if (foreground.value && currentTab.value == MainTab.Home && snapshot.value?.center?.blocked == false) {
                    ensureCodeReady()
                }
            } catch (failure: Exception) {
                if (snapshot.value == null) {
                    startError.value = errorStringRes(failure, R.string.start_failed)
                } else {
                    report(failure, R.string.start_failed)
                }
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
            var lastNotificationSecond = -1L
            while (isActive && opened) {
                delay(if (isTransferring() || snapshot.value?.devices?.any { it.probing && it.centerOnline } == true) 300 else 650)
                try {
                    val next = refreshSnapshot()
                    val err = next.error
                    if (err != null) {
                        report(RuxHopFailure(err))
                        runCatching { repository.action("dismiss") }
                    }
                    if (notifying) {
                        val current = next.jobs.firstOrNull { it.status in activeStatuses }
                        val tick = android.os.SystemClock.elapsedRealtime() / 1000
                        if (current != null && tick != lastNotificationSecond) {
                            lastNotificationSecond = tick
                            val speedText = transferSpeeds.value[current.id]?.let { telemetry ->
                                android.text.format.Formatter.formatShortFileSize(
                                    context,
                                    telemetry.bytesPerSec.toLong().coerceAtLeast(0L),
                                ) + "/s"
                            }
                            runCatching { TransferService.update(context, current, speedText) }
                        }
                        if (outgoing.value.isEmpty() && current == null && next.requests.none { it.type == "offer" }) {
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
            delay(20_000)
            lifecycleLock.withLock {
                if (!foreground.value && !isTransferring() && !changing.value && opened) {
                    poll?.cancel()
                    poll = null
                    opened = false
                    codes.reset()
                    withContext(NonCancellable) {
                        repository.close()
                        multicast?.release()
                        multicast = null
                        incomingNotifications.clearActivity()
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

    private fun applyState(next: DeviceState) {
        val previous = snapshot.value
        val prevCount = previous?.devices?.size ?: 0
        val hadCenter = previous?.center != null
        val previousCenter = previous?.center
        val sessionChanged = previous?.internet != next.internet || previousCenter?.url != next.center?.url ||
            previousCenter?.account != next.center?.account || previousCenter?.blocked != next.center?.blocked
        if (sessionChanged || (hadCenter && next.devices.size > prevCount)) {
            codes.reset()
            invitation.value = null
        }

        if (!initializedLanding) {
            initializedLanding = true
            currentTab.value = if (next.center != null || next.devices.isNotEmpty()) {
                MainTab.Devices
            } else {
                MainTab.Home
            }
        } else if ((!hadCenter && next.center != null) ||
            (next.devices.size > prevCount && currentTab.value == MainTab.Home)
        ) {
            currentTab.value = MainTab.Devices
        }

        val centerUrl = next.center?.url
        if (centerUrl != null) {
            repository.syncFromActiveCenter(centerUrl)
            mode.value = repository.serviceMode
            customUrl.value = repository.customCenterUrl
        }

        val seq = next.clipboardSeq
        if (seq != null) {
            val prev = lastClipboardSeq
            if (prev != null && seq != prev && next.clipboard.firstOrNull()?.incoming == true &&
                currentTab.value != MainTab.Clipboard
            ) {
                unreadClips.value += 1
            }
            lastClipboardSeq = seq
        }

        val incomingIds = next.jobs.filter { it.incoming }.map { it.id }.toSet()
        if (initializedJobs) {
            val newIncoming = incomingIds - seenIncomingJobIds
            if (newIncoming.isNotEmpty() && currentTab.value != MainTab.Transfers) {
                currentTab.value = MainTab.Transfers
            }
        } else {
            initializedJobs = true
        }
        seenIncomingJobIds = incomingIds
        transferSpeeds.value = speedTracker.updateAll(next.jobs)
        val ordered = deviceOrder.apply(next.devices, deviceOrderScope(next.center, next.owner))
        snapshot.value = next.copy(devices = ordered)
        if (previousCenter?.disconnected == true && next.center?.disconnected == false) codes.recover()
        val hasIncomingProgress = notifying && next.jobs.firstOrNull { it.status in activeStatuses }?.incoming == true
        incomingNotifications.update(next, background = !foreground.value, hasIncomingProgress = hasIncomingProgress)
    }

    private suspend fun refreshSnapshot(): DeviceState = refreshLock.withLock {
        repository.snapshot().also(::applyState)
    }

    suspend fun manualRefresh() {
        try {
            scope.awaitNative(14_000) {
                ensureStarted()
                try {
                    if (snapshot.value?.center?.blocked == false) repository.center("list")
                } finally {
                    // Probe local routes even when the signed list request failed.
                    repository.action("refresh")
                    refreshSnapshot()
                }
            }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (failure: Exception) {
            report(failure)
        }
    }

    private suspend fun silentRefresh(resume: Boolean = false) {
        val now = android.os.SystemClock.elapsedRealtime()
        if (!resume && now - lastSilentRefreshMs < 1_000) return
        lastSilentRefreshMs = now
        runCatching {
            ensureStarted()
            repository.action(if (resume) "resume" else "refreshPresence")
            refreshSnapshot()
        }
    }

    fun refresh() = task {
        repository.action("refreshPresence")
    }

    suspend fun ensureCodeReady() {
        val current = snapshot.value ?: return
        if (current.center != null) {
            if (codeError.value != null) codes.recover() else refreshCodeOnReturn()
        } else {
            if (current.invite == null && codeError.value == null) {
                regenerateHeroCode(fresh = false, silent = false)
            }
        }
    }

    suspend fun refreshCodeOnReturn() {
        val current = snapshot.value ?: return
        if (current.center != null) {
            val nowSec = System.currentTimeMillis() / 1000L
            val until = grantInvite.value?.until ?: 0L
            if (until > nowSec + 10L) return
            regenerateHeroCode(fresh = true, silent = until > nowSec)
        } else {
            regenerateHeroCode(fresh = false, silent = current.invite != null)
        }
    }

    suspend fun regenerateHeroCode(fresh: Boolean, silent: Boolean) {
        if (!foreground.value || currentTab.value != MainTab.Home) return
        codes.load(fresh, silent)
    }

    private suspend fun loadHomeCode(fresh: Boolean): Invite? {
        ensureStarted()
        val current = snapshot.value ?: throw RuxHopFailure("openFailed")
        current.center?.let { return repository.grant(it) }
        if (current.me == null) {
            repository.action("create") {
                put("name", repository.deviceName)
                put("kind", "phone")
            }
        }
        val url = normalizeOriginOrNull(activeCenterUrl)
        var published = false
        if (current.internet && url != null) {
            try {
                repository.center("connectionPeer") {
                    put("url", url)
                    put("fresh", fresh)
                }
                published = true
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                published = refreshSnapshot().invite?.guest == false
            }
        }
        if (!published) repository.action(if (fresh) "invite" else "keepInvite")
        refreshSnapshot()
        return null
    }

    suspend fun submitConnectionCode(raw: String): Boolean {
        val parsed = parseConnectionCode(raw)
        if (parsed == null) {
            notices.tryEmit(R.string.error_pairing)
            return false
        }
        val current = snapshot.value
        val center = current?.center
        if (center != null && (!center.blocked ||
                (parsed !is ParsedConnectionCode.Grant && parsed !is ParsedConnectionCode.Short))) {
            notices.tryEmit(R.string.already_bound)
            return false
        }
        val devName = current?.me?.trim()?.takeIf { it.isNotEmpty() } ?: repository.deviceName
        return when (parsed) {
            is ParsedConnectionCode.Short -> {
                try {
                    ensureStarted()
                    val url = parsed.url ?: normalizeOriginOrNull(center?.url ?: activeCenterUrl)
                    val result = repository.center("connect") {
                        if (url != null) put("url", url)
                        put("code", parsed.code)
                        put("name", devName)
                        put("kind", "phone")
                        put("centerOnly", parsed.url != null)
                    }.jsonObject
                    refreshSnapshot()
                    if (result["guest"]?.jsonPrimitive?.booleanOrNull == true && url != null) {
                        openBrowserTab("$url/#connect=${parsed.code}".toUri())
                    }
                    true
                } catch (failure: Exception) {
                    if (failure is CancellationException) throw failure
                    report(failure)
                    false
                }
            }
            is ParsedConnectionCode.Grant -> {
                if (changing.value) return false
                changing.value = true
                try {
                    ensureStarted()
                    repository.redeem(LoginGrant(parsed.url, parsed.token))
                    pendingBrowserGrant = null
                    refreshSnapshot()
                    currentTab.value = MainTab.Devices
                    true
                } catch (failure: Exception) {
                    if (failure is CancellationException) throw failure
                    report(failure)
                    false
                } finally {
                    changing.value = false
                }
            }
            is ParsedConnectionCode.Lan -> {
                try {
                    ensureStarted()
                    repository.action("join") {
                        put("name", devName)
                        put("kind", "phone")
                        put("ticket", parsed.code)
                    }
                    refreshSnapshot()
                    true
                } catch (failure: Exception) {
                    if (failure is CancellationException) throw failure
                    report(failure)
                    false
                }
            }
            is ParsedConnectionCode.Ticket -> {
                try {
                    ensureStarted()
                    repository.action("join") {
                        put("name", devName)
                        put("kind", "phone")
                        put("ticket", parsed.ticket)
                    }
                    refreshSnapshot()
                    true
                } catch (failure: Exception) {
                    if (failure is CancellationException) throw failure
                    report(failure)
                    false
                }
            }
        }
    }

    fun copySensitiveText(label: String, text: String) {
        if (text.isEmpty()) return
        val clipboard = ClipData.newPlainText(label, text).apply {
            description.extras = PersistableBundle().apply {
                putBoolean("android.content.extra.IS_SENSITIVE", true)
            }
        }
        context.getSystemService(ClipboardManager::class.java).setPrimaryClip(clipboard)
    }

    fun copyPlainText(label: String, text: String, notify: Boolean = false) {
        if (text.isEmpty()) return
        context.getSystemService(ClipboardManager::class.java)
            .setPrimaryClip(ClipData.newPlainText(label, text))
        if (notify) notices.tryEmit(R.string.copied)
    }

    fun setDeviceName(value: String) {
        val trimmed = value.trim()
        if (trimmed.isNotEmpty() && trimmed.toByteArray().size <= 96) {
            repository.deviceName = trimmed
            name.value = trimmed
        }
    }

    fun renameLocalDevice(newName: String) {
        val trimmed = newName.trim()
        if (trimmed.isEmpty() || trimmed.toByteArray().size > 96) return
        setDeviceName(trimmed)
        val current = snapshot.value ?: return
        if (current.center != null && !current.center.blocked) {
            exclusive {
                repository.center("rename") {
                    put("target", current.id)
                    put("name", trimmed)
                }
            }
        }
    }

    private suspend fun enabledProviders(origin: String): List<String> {
        val result = repository.authorize("options") { put("url", origin) }
        return oauthProviderIds.filter { result[it]?.jsonPrimitive?.booleanOrNull == true }
    }

    fun discoverProviders(address: String) {
        providersLookup?.cancel()
        loginError.value = null
        val origin = normalizeOriginOrNull(address)
        if (origin == null || !origin.startsWith("https://", ignoreCase = true)) return
        providersLookup = scope.launch {
            val available = runCatching {
                ensureStarted()
                enabledProviders(origin)
            }.getOrNull() ?: return@launch
            if (isActive) providersByOrigin.update { it + (origin to available) }
        }
    }

    fun login(url: String, user: String, password: String, onSuccess: () -> Unit = {}) {
        if (changing.value) return
        pendingBrowserGrant = null
        loginError.value = null
        changing.value = true
        scope.launch {
            try {
                ensureStarted()
                repository.login(url, user, password)
                refreshSnapshot()
                currentTab.value = MainTab.Devices
                onSuccess()
            } catch (failure: Exception) {
                if (failure is CancellationException) throw failure
                loginError.value = errorStringRes(failure)
            } finally {
                changing.value = false
            }
        }
    }

    fun authorize(address: String, provider: String, onSuccess: () -> Unit = {}) {
        if (changing.value || oauthJob?.isActive == true) return
        val origin = normalizeOriginOrNull(address)
        if (origin == null) {
            loginError.value = R.string.service_need_url
            return
        }
        if (!origin.startsWith("https://", ignoreCase = true)) {
            loginError.value = R.string.oauth_https_only
            return
        }
        val id = ByteArray(32).also(SecureRandom()::nextBytes)
            .joinToString("") { "%02x".format(it.toInt() and 0xff) }
        oauthRequestId = id
        loginError.value = null
        changing.value = true
        oauthLoading.value = provider
        var attempt = pendingBrowserGrant?.takeIf {
            it.grant.url == origin && it.provider == provider && it.expiresAt > SystemClock.elapsedRealtime()
        }
        pendingBrowserGrant = null
        oauthJob = scope.launch {
            try {
                ensureStarted()
                val grant = attempt ?: requestBrowserGrant(origin, provider, id)
                if (grant == null) {
                    loginError.value = R.string.oauth_not_enabled
                    return@launch
                }
                attempt = grant
                repository.redeem(grant.grant)
                refreshSnapshot()
                currentTab.value = MainTab.Devices
                onSuccess()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (failure: Exception) {
                val key = (failure as? RuxHopFailure)?.key
                if (key == "registrationPending" || key == "centerConnect") pendingBrowserGrant = attempt
                loginError.value = errorStringRes(failure)
            } finally {
                withContext(NonCancellable) {
                    cancelBrowserRequest(id)
                    oauthRequestId = null
                    oauthLoading.value = null
                    changing.value = false
                }
            }
        }
    }

    private suspend fun requestBrowserGrant(origin: String, provider: String, id: String): BrowserGrant? {
        val enabled = enabledProviders(origin)
        providersByOrigin.update { it + (origin to enabled) }
        if (provider !in enabled) return null

        val begin = repository.authorize("begin") {
            put("id", id)
            put("url", origin)
            put("provider", provider)
        }
        openBrowserTab(begin.getValue("url").jsonPrimitive.content.toUri())
        val result = repository.authorize("wait") { put("id", id) }
        val token = result.getValue("token").jsonPrimitive.content
        return BrowserGrant(LoginGrant(origin, token), provider, SystemClock.elapsedRealtime() + 120_000)
    }

    private fun openBrowserTab(uri: Uri) {
        val customTabs = Intent(Intent.ACTION_VIEW, uri).apply {
            putExtras(Bundle().apply {
                putBinder("android.support.customtabs.extra.SESSION", null)
            })
            putExtra("android.support.customtabs.extra.TITLE_VISIBILITY", 1)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        val serviceIntent = Intent("android.support.customtabs.action.CustomTabsService")
        val resolved = context.packageManager.queryIntentServices(serviceIntent, 0)
            .firstOrNull()?.serviceInfo?.packageName
        if (resolved != null) {
            customTabs.setPackage(resolved)
            val launched = runCatching { context.startActivity(customTabs) }.isSuccess
            if (launched) return
        }
        context.startActivity(Intent(Intent.ACTION_VIEW, uri).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    fun cancelAuthorization() {
        pendingBrowserGrant = null
        val id = oauthRequestId ?: return
        oauthJob?.cancel()
        scope.launch { cancelBrowserRequest(id) }
    }

    private suspend fun cancelBrowserRequest(id: String) {
        runCatching { repository.authorize("cancel") { put("id", id) } }
    }

    fun requestGrantInvite() = task {
        val current = snapshot.value?.center ?: throw RuxHopFailure("notpaired")
        // A settings invite replaces the home code on the server.
        codes.reset()
        invitation.value = repository.grant(current)
    }

    fun dismissInvite() {
        invitation.value = null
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

    fun setAutoReceiveAll(enabled: Boolean) = action("autoAll") {
        put("value", enabled)
    }

    fun setCommunityPool(community: Boolean, region: String) = exclusive {
        repository.center("pool") {
            put("community", community)
            put("region", region)
        }
    }

    fun saveDeviceDetails(device: Device, newName: String, auto: Boolean) = exclusive {
        val trimmed = newName.trim()
        if (trimmed.isEmpty()) return@exclusive
        if (snapshot.value?.center != null && trimmed != device.name) {
            repository.center("rename") {
                put("target", device.id)
                put("name", trimmed)
            }
        }
        if (device.kind != "web") {
            repository.action("preference") {
                put("id", device.id)
                put("auto", auto)
                put("name", trimmed)
            }
        }
    }

    fun removeDevice(id: String) = exclusive {
        if (snapshot.value?.center != null) repository.center("remove") { put("target", id) }
        else repository.action("revoke") { put("id", id) }
    }

    fun reorderDevice(fromIndex: Int, toIndex: Int) {
        val current = snapshot.value ?: return
        val next = deviceOrder.move(
            fromIndex = fromIndex,
            toIndex = toIndex,
            devices = current.devices,
            scopeKey = deviceOrderScope(current.center, current.owner),
        )
        snapshot.value = current.copy(devices = next)
    }

    fun signOut() = exclusive {
        val state = snapshot.value ?: throw RuxHopFailure("invalid")
        if (isTransferring()) throw RuxHopFailure("busy")
        if (state.center?.blocked == true) repository.center("leave")
        else repository.center("remove") { put("target", state.id) }
        lifecycleLock.withLock { repository.setInternet(false) }
    }

    fun leaveLocalGroup() = exclusive {
        if (isTransferring()) throw RuxHopFailure("busy")
        repository.action("leaveGroup")
        currentTab.value = MainTab.Home
    }

    fun resetRevoked() = exclusive {
        repository.action("reset")
        currentTab.value = MainTab.Home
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
        if (selection.isEmpty() || peer in outgoing.value) return
        outgoing.value += peer to SendProgress(selection.size)
        currentTab.value = MainTab.Transfers
        startNotifications()
        scope.launch {
            var batch: File? = null
            try {
                preparing[peer] = coroutineContext.job
                ensureStarted()
                val stage = withContext(Dispatchers.IO) { files.newBatch().also { batch = it } }
                val staged = files.stage(selection, stage) { progress ->
                    withContext(Dispatchers.Main.immediate) {
                        outgoing.value += peer to outgoing.value.getValue(peer).copy(preparation = progress)
                    }
                }
                coroutineContext.ensureActive()
                preparing.remove(peer)
                outgoing.value += peer to outgoing.value.getValue(peer).copy(preparation = null)
                fileQueue.send(peer, snapshot.value?.devices?.find { it.id == peer }, staged) {
                    val previous = outgoing.value.getValue(peer)
                    outgoing.value += peer to previous.copy(saved = previous.saved + 1)
                }
                notices.tryEmit(R.string.send_done)
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (failure: Exception) {
                val outOfSpace = generateSequence<Throwable>(failure) { it.cause }.any {
                    it is android.system.ErrnoException && it.errno == android.system.OsConstants.ENOSPC
                }
                if (outOfSpace) notices.tryEmit(R.string.error_space)
                else report(failure, R.string.error_file)
            } finally {
                preparing.remove(peer)
                withContext(NonCancellable + Dispatchers.IO) { batch?.deleteRecursively() }
                outgoing.value -= peer
                runCatching { refreshSnapshot() }
                if (!isTransferring()) stopNotifications()
                closeWhenIdle()
            }
        }
    }

    fun cancelPreparation(peer: String) {
        preparing[peer]?.cancel()
    }

    fun cancelTransfer(job: Transfer) = action("cancel") {
        put("id", job.id)
    }

    fun removeHistory(id: String) = action("removeHistory") {
        put("id", id)
    }

    fun clearHistory() = action("clear")

    fun listInboxFiles(): List<File> = files.listInboxFiles(snapshot.value?.inbox)

    fun resolveInboxFile(item: Transfer): File? = files.resolveInboxFile(item, snapshot.value?.inbox)

    fun isMediaFile(file: File): Boolean = files.isMediaFile(file)

    fun isImageFile(file: File): Boolean = files.isImageFile(file)

    fun copyInboxImage(file: File) = task {
        files.copyInboxImage(file)
        notices.tryEmit(R.string.image_copied)
    }

    fun export(item: Transfer, destination: Uri) = task {
        files.export(item, destination)
        notices.tryEmit(R.string.file_saved)
    }

    fun exportFile(file: File, destination: Uri) = task {
        files.exportFile(file, destination)
        notices.tryEmit(R.string.file_saved)
    }

    fun share(item: Transfer, open: (Intent) -> Unit) = task {
        open(files.share(item, context.getString(R.string.share_file)))
    }

    fun shareFile(file: File, open: (Intent) -> Unit) = task {
        open(files.shareFile(file, context.getString(R.string.share_file)))
    }

    fun saveToGallery(file: File) = task {
        files.saveToGallery(file)
        notices.tryEmit(R.string.file_saved)
    }

    fun saveClipboardPngToGallery(png: ByteArray) = task {
        files.savePngToGallery(png)
        notices.tryEmit(R.string.file_saved)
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

    fun removeClip(id: String) = action("clipboardRemove") {
        put("id", id)
    }

    fun clearClipboard() = action("clipboardClear")

    fun loadThumbnailIfNeeded(clip: Clip) {
        if (!clip.isImage || thumbMap.value.containsKey(clip.id) || clip.id in loadingThumbIds.value) return
        loadingThumbIds.value = loadingThumbIds.value + clip.id
        scope.launch {
            try {
                ensureStarted()
                val bytes = repository.loadClipboardImage(clip.id)
                val bitmap = withContext(Dispatchers.IO) { files.decodeSampledBitmap(bytes, 720) }
                if (bitmap != null) {
                    thumbMap.value = thumbMap.value + (clip.id to bitmap)
                }
            } catch (_: Exception) {
                // Keep placeholder when thumbnail fails to decode.
            } finally {
                loadingThumbIds.value = loadingThumbIds.value - clip.id
            }
        }
    }

    suspend fun loadClipboardImageForPreview(clip: Clip): Pair<ByteArray, Bitmap>? {
        return try {
            ensureStarted()
            val bytes = repository.loadClipboardImage(clip.id)
            val bitmap = withContext(Dispatchers.IO) { files.decodeSampledBitmap(bytes, 2048) }
                ?: throw RuxHopFailure("unsupported")
            thumbMap.value = thumbMap.value + (clip.id to bitmap)
            bytes to bitmap
        } catch (failure: Exception) {
            if (failure is CancellationException) throw failure
            report(failure)
            null
        }
    }

    fun copy(clip: Clip, onCopied: () -> Unit = {}) = task {
        if (clip.isImage) {
            val bytes = repository.loadClipboardImage(clip.id)
            files.copyImage(bytes, context.getString(R.string.clip_image))
        } else {
            context.getSystemService(ClipboardManager::class.java)
                .setPrimaryClip(ClipData.newPlainText(context.getString(R.string.tab_clipboard), clip.text.orEmpty()))
        }
        onCopied()
        notices.tryEmit(R.string.copied)
    }

    fun emitNotice(stringRes: Int) {
        notices.tryEmit(stringRes)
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
        outgoing.value.isNotEmpty() || snapshot.value?.jobs?.any { it.status in activeStatuses } == true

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
        val res = errorStringRes(error, fallback)
        if (res != null) notices.tryEmit(res)
    }

    private fun errorStringRes(error: Exception, fallback: Int = R.string.error_generic): Int? =
        when ((error as? RuxHopFailure)?.key) {
            "address" -> R.string.error_address
            "invalid", "name", "invite", "expired", "clock" -> R.string.error_pairing
            "credentials", "oauthFailed" -> R.string.error_login
            "centerTimeout" -> R.string.error_center_timeout
            "centerOffline", "centerConnect" -> R.string.error_center
            "registrationPending" -> R.string.registration_pending
            "offline" -> R.string.error_offline
            "denied", "removed" -> R.string.error_denied
            "busy", "bound" -> R.string.error_busy
            "limit" -> R.string.error_limit
            "file" -> R.string.error_file
            "saveError" -> R.string.error_save
            "identityFailed" -> R.string.error_identity
            "unsupported" -> R.string.error_unsupported
            "missing" -> R.string.error_missing
            "rate" -> R.string.error_rate
            "conflict" -> R.string.error_conflict
            "notpaired" -> R.string.error_not_paired
            "cancelled" -> null
            else -> fallback
        }

    private companion object {
        val activeStatuses = setOf("offered", "hashing", "connecting", "waiting", "sending", "receiving", "verifying")
    }
}
