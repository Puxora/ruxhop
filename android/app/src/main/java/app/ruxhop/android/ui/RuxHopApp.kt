package app.ruxhop.android.ui

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.StringRes
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ContentPaste
import androidx.compose.material.icons.outlined.Devices
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.SwapHoriz
import androidx.compose.material.icons.rounded.ContentPaste
import androidx.compose.material.icons.rounded.Devices
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material.icons.rounded.SwapHoriz
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.ruxhop.android.R
import app.ruxhop.android.core.Device
import app.ruxhop.android.core.Transfer
import app.ruxhop.android.data.DeviceController
import app.ruxhop.android.data.MainTab
import app.ruxhop.android.platform.PickClipboardImage
import app.ruxhop.android.platform.PickTransferMedia
import app.ruxhop.android.ui.screen.ClipboardScreen
import app.ruxhop.android.ui.screen.ConnectScreen
import app.ruxhop.android.ui.screen.DeviceDetailSheet
import app.ruxhop.android.ui.screen.DevicesScreen
import app.ruxhop.android.ui.screen.LoginScreen
import app.ruxhop.android.ui.screen.SettingsScreen
import app.ruxhop.android.ui.screen.StartupScreen
import app.ruxhop.android.ui.screen.TransfersScreen
import app.ruxhop.android.ui.theme.RuxHopUi
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.io.File

private enum class TabDestination(
    val tab: MainTab,
    @param:StringRes val labelRes: Int,
    val selectedIcon: ImageVector,
    val unselectedIcon: ImageVector,
) {
    Home(MainTab.Home, R.string.tab_home, Icons.Rounded.Home, Icons.Outlined.Home),
    Devices(MainTab.Devices, R.string.tab_devices, Icons.Rounded.Devices, Icons.Outlined.Devices),
    Clipboard(MainTab.Clipboard, R.string.tab_clipboard, Icons.Rounded.ContentPaste, Icons.Outlined.ContentPaste),
    Transfers(MainTab.Transfers, R.string.tab_transfers, Icons.Rounded.SwapHoriz, Icons.Outlined.SwapHoriz),
    Settings(MainTab.Settings, R.string.tab_settings, Icons.Rounded.Settings, Icons.Outlined.Settings),
}

@Composable
internal fun RuxHopApp(model: DeviceController) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val palette = RuxHopUi.palette
    val scope = rememberCoroutineScope()
    var toastSeq by remember { mutableIntStateOf(0) }
    var toastText by remember { mutableStateOf<String?>(null) }

    val state by model.state.collectAsStateWithLifecycle()
    val startupError by model.startupError.collectAsStateWithLifecycle()
    val activeTab by model.activeTab.collectAsStateWithLifecycle()
    val clipboardUnread by model.clipboardUnread.collectAsStateWithLifecycle()
    val busy by model.busy.collectAsStateWithLifecycle()
    val sendingPeers by model.sendingPeers.collectAsStateWithLifecycle()
    val sending = sendingPeers.isNotEmpty()
    val providersByOrigin by model.loginProviders.collectAsStateWithLifecycle()
    val shared by model.shared.collectAsStateWithLifecycle()
    val grant by model.grant.collectAsStateWithLifecycle()
    val grantInvite by model.grantInvite.collectAsStateWithLifecycle()
    val loadingCode by model.loadingCode.collectAsStateWithLifecycle()
    val codeError by model.codeError.collectAsStateWithLifecycle()
    val deviceName by model.deviceName.collectAsStateWithLifecycle()
    val serviceMode by model.serviceMode.collectAsStateWithLifecycle()
    val customCenterUrl by model.customCenterUrl.collectAsStateWithLifecycle()
    val showOfflineDevices by model.showOfflineDevices.collectAsStateWithLifecycle()
    val testingServer by model.testingServer.collectAsStateWithLifecycle()
    val serverProbeOK by model.serverProbeOK.collectAsStateWithLifecycle()
    val oauthLoadingProvider by model.oauthLoadingProvider.collectAsStateWithLifecycle()
    val authError by model.authError.collectAsStateWithLifecycle()
    val thumbnails by model.thumbnails.collectAsStateWithLifecycle()
    val loadingThumbs by model.loadingThumbs.collectAsStateWithLifecycle()
    val speeds by model.speeds.collectAsStateWithLifecycle()

    var loginOpen by rememberSaveable { mutableStateOf(false) }
    var destinationPeerId by rememberSaveable { mutableStateOf<String?>(null) }
    var editingDeviceId by rememberSaveable { mutableStateOf<String?>(null) }
    var exportTransferId by rememberSaveable { mutableStateOf<String?>(null) }
    var exportInboxFilePath by rememberSaveable { mutableStateOf<String?>(null) }

    var requestingNotificationPermission by rememberSaveable { mutableStateOf(false) }
    val permissionLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
        requestingNotificationPermission = false
    }
    fun needsNotificationPermission() = Build.VERSION.SDK_INT >= 33 &&
        ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED

    fun notifyForTransfer() {
        if (needsNotificationPermission() && !requestingNotificationPermission) {
            requestingNotificationPermission = true
            permissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }

    val canReceive = state?.let { it.center?.blocked != true && (it.center != null || it.devices.isNotEmpty()) } == true
    LaunchedEffect(canReceive) {
        if (canReceive && needsNotificationPermission() && model.claimIncomingNotificationPrompt()) {
            notifyForTransfer()
        }
    }

    val scanLauncher = rememberLauncherForActivityResult(ScanContract()) { result ->
        val contents = result.contents ?: return@rememberLauncherForActivityResult
        scope.launch {
            model.submitConnectionCode(contents)
        }
    }
    fun launchScanner() {
        scanLauncher.launch(
            ScanOptions()
                .setDesiredBarcodeFormats(ScanOptions.QR_CODE)
                .setPrompt("")
                .setBeepEnabled(false)
                .setOrientationLocked(false),
        )
    }

    val mediaPicker = rememberLauncherForActivityResult(remember { PickTransferMedia() }) { uris ->
        val peer = destinationPeerId
        destinationPeerId = null
        if (peer != null && uris.isNotEmpty()) {
            notifyForTransfer()
            model.send(peer, uris)
        }
    }

    val filePicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        val peer = destinationPeerId
        destinationPeerId = null
        if (peer != null && uris.isNotEmpty()) {
            notifyForTransfer()
            model.send(peer, uris)
        }
    }

    val clipImagePicker = rememberLauncherForActivityResult(remember { PickClipboardImage() }) { uri ->
        uri?.let(model::sendImage)
    }

    val exportDocumentLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/octet-stream"),
    ) { destUri ->
        val transfer = state?.recent?.firstOrNull { it.id == exportTransferId }
        val inboxFile = exportInboxFilePath?.let(::File)
        if (destUri != null) {
            when {
                transfer != null -> model.export(transfer, destUri)
                inboxFile != null -> model.exportFile(inboxFile, destUri)
            }
        }
        exportTransferId = null
        exportInboxFilePath = null
    }

    LaunchedEffect(model) {
        model.messages.collect { resId ->
            toastText = context.getString(resId)
            toastSeq += 1
        }
    }

    LaunchedEffect(toastSeq) {
        if (toastText == null) return@LaunchedEffect
        delay(2_200L)
        toastText = null
    }

    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME && activeTab == MainTab.Home) {
                scope.launch { model.refreshCodeOnReturn() }
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    BackHandler(enabled = loginOpen || editingDeviceId != null || (activeTab != MainTab.Home && activeTab != MainTab.Devices)) {
        when {
            editingDeviceId != null -> editingDeviceId = null
            loginOpen -> {
                model.cancelAuthorization()
                model.clearAuthError()
                loginOpen = false
            }
            else -> model.selectTab(MainTab.Devices)
        }
    }

    Box(modifier = Modifier.fillMaxSize()) {
        val current = state
        when {
            current == null -> {
                StartupScreen(
                    errorRes = startupError,
                    onRetry = model::start,
                )
            }

            current.center?.blocked == true -> {
                LoginScreen(
                    serviceMode = serviceMode,
                    activeCenterUrl = model.activeCenterUrl,
                    providersByOrigin = providersByOrigin,
                    busy = busy,
                    oauthLoadingProvider = oauthLoadingProvider,
                    errorRes = authError,
                    isRootPage = true,
                    onProbeProviders = model::discoverProviders,
                    onLogin = { url, user, pass -> model.login(url, user, pass) },
                    onOAuth = { url, provider -> model.authorize(url, provider) },
                    onOpenSettings = {},
                    onBack = {},
                    onSubmitGrant = model::submitConnectionCode,
                    onScanGrant = ::launchScanner,
                )
            }

            current.revoked -> {
                Scaffold(
                    containerColor = palette.groupedBackground,
                    contentWindowInsets = WindowInsets(0, 0, 0, 0),
                ) { padding ->
                    Column(modifier = Modifier.fillMaxSize().padding(padding)) {
                        InlineTopBar(title = stringResource(R.string.app_name))
                        Box(
                            modifier = Modifier.fillMaxSize().padding(24.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            GroupedCard {
                                EmptyStateCard(
                                    icon = Icons.Rounded.Shield,
                                    title = stringResource(R.string.revoked),
                                    actionTitle = stringResource(R.string.reset_pairing),
                                    onAction = model::resetRevoked,
                                )
                            }
                        }
                    }
                }
            }

            current.joining != null -> {
                val joiningCode = current.joining
                Scaffold(
                    containerColor = palette.groupedBackground,
                    contentWindowInsets = WindowInsets(0, 0, 0, 0),
                ) { padding ->
                    Column(modifier = Modifier.fillMaxSize().padding(padding)) {
                        InlineTopBar(title = stringResource(R.string.app_name))
                        Column(
                            modifier = Modifier
                                .fillMaxSize()
                                .padding(24.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(18.dp, Alignment.CenterVertically),
                        ) {
                            CircularProgressIndicator(strokeWidth = 3.dp)
                            Text(
                                text = stringResource(
                                    if (joiningCode.isEmpty()) R.string.connecting else R.string.pairing_waiting,
                                ),
                                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                                color = MaterialTheme.colorScheme.onSurface,
                            )
                            if (joiningCode.isNotEmpty()) {
                                Text(
                                    text = joiningCode,
                                    style = MaterialTheme.typography.displaySmall.copy(
                                        fontWeight = FontWeight.Bold,
                                        fontFamily = FontFamily.Monospace,
                                        letterSpacing = 4.sp,
                                    ),
                                    color = MaterialTheme.colorScheme.onSurface,
                                )
                            }
                        }
                    }
                }
            }

            loginOpen -> {
                LoginScreen(
                    serviceMode = serviceMode,
                    activeCenterUrl = model.activeCenterUrl,
                    providersByOrigin = providersByOrigin,
                    busy = busy,
                    oauthLoadingProvider = oauthLoadingProvider,
                    errorRes = authError,
                    isRootPage = false,
                    onProbeProviders = model::discoverProviders,
                    onLogin = { url, user, pass ->
                        model.login(url, user, pass) { loginOpen = false }
                    },
                    onOAuth = { url, provider ->
                        model.authorize(url, provider) { loginOpen = false }
                    },
                    onOpenSettings = {
                        model.cancelAuthorization()
                        model.clearAuthError()
                        loginOpen = false
                        model.selectTab(MainTab.Settings)
                    },
                    onBack = {
                        model.cancelAuthorization()
                        model.clearAuthError()
                        loginOpen = false
                    },
                )
            }

            else -> {
                Scaffold(
                    containerColor = palette.groupedBackground,
                    contentWindowInsets = WindowInsets(0, 0, 0, 0),
                    bottomBar = {
                        IosBottomTabBar(
                            activeTab = activeTab,
                            clipboardUnread = clipboardUnread,
                            activeJobCount = current.jobs.size + sendingPeers.count { it.value.preparation != null },
                            onSelect = model::selectTab,
                        )
                    },
                ) { padding ->
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(padding),
                    ) {
                        when (activeTab) {
                MainTab.Home -> ConnectScreen(
                    state = current,
                    grantInvite = grantInvite,
                    loadingCode = loadingCode,
                    codeError = codeError,
                    busy = busy,
                    onEnsureReady = model::ensureCodeReady,
                    onRegenerate = model::regenerateHeroCode,
                    onCopyCode = { payload ->
                        model.copySensitiveText(context.getString(R.string.connect_heading), payload)
                    },
                    onSubmitCode = model::submitConnectionCode,
                    onScan = ::launchScanner,
                    onOpenLogin = {
                        model.clearAuthError()
                        loginOpen = true
                    },
                )

                MainTab.Devices -> DevicesScreen(
                    state = current,
                    sendingPeers = sendingPeers,
                    showOfflineDevices = showOfflineDevices,
                    onToggleShowOffline = model::setShowOfflineDevices,
                    onManualRefresh = model::manualRefresh,
                    onGoHome = { model.selectTab(MainTab.Home) },
                    onGoTransfers = { model.selectTab(MainTab.Transfers) },
                    onSendMedia = { device, media ->
                        destinationPeerId = device.id
                        mediaPicker.launch(PickVisualMediaRequest(media.type))
                    },
                    onSendFiles = { device ->
                        destinationPeerId = device.id
                        filePicker.launch(arrayOf("*/*"))
                    },
                    onOpenDetails = { device ->
                        editingDeviceId = device.id
                    },
                    onReorderDevice = model::reorderDevice,
                )

                MainTab.Clipboard -> ClipboardScreen(
                    clips = current.clipboard,
                    thumbnails = thumbnails,
                    loadingThumbs = loadingThumbs,
                    onSendText = model::sendText,
                    onPickImage = {
                        clipImagePicker.launch(
                            PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly),
                        )
                    },
                    onLoadThumbnail = model::loadThumbnailIfNeeded,
                    onLoadPreview = model::loadClipboardImageForPreview,
                    onSavePreviewToGallery = model::saveClipboardPngToGallery,
                    onCopy = model::copy,
                    onRemoveClip = model::removeClip,
                    onClearAll = model::clearClipboard,
                )

                MainTab.Transfers -> TransfersScreen(
                    jobs = current.jobs,
                    recent = current.recent,
                    devices = current.devices,
                    speeds = speeds,
                    sendingPeers = sendingPeers,
                    onCancelPreparation = model::cancelPreparation,
                    inboxFiles = remember(current.recent, current.inbox) { model.listInboxFiles() },
                    resolveLocalFile = model::resolveInboxFile,
                    isMediaFile = model::isMediaFile,
                    isImageFile = model::isImageFile,
                    onCancelJob = model::cancelTransfer,
                    onRemoveHistory = model::removeHistory,
                    onCopyImage = model::copyInboxImage,
                    onSaveToGallery = model::saveToGallery,
                    onSaveTransferToFiles = { transfer ->
                        exportTransferId = transfer.id
                        exportInboxFilePath = null
                        exportDocumentLauncher.launch(transfer.name)
                    },
                    onSaveFileToFiles = { file ->
                        exportInboxFilePath = file.absolutePath
                        exportTransferId = null
                        exportDocumentLauncher.launch(file.name)
                    },
                    onShareTransfer = { transfer ->
                        model.share(transfer, context::startActivity)
                    },
                    onShareFile = { file ->
                        model.shareFile(file, context::startActivity)
                    },
                    onClearHistory = model::clearHistory,
                )

                MainTab.Settings -> SettingsScreen(
                    state = current,
                    deviceName = deviceName,
                    serviceMode = serviceMode,
                    customCenterUrl = customCenterUrl,
                    testingServer = testingServer,
                    serverProbeOK = serverProbeOK,
                    busy = busy || sending,
                    onServiceModeChange = model::setServiceMode,
                    onCustomUrlChange = model::setCustomCenterUrl,
                    onTestServer = model::testCustomServer,
                    onOpenLogin = {
                        model.clearAuthError()
                        loginOpen = true
                    },
                    onRequestGrant = model::requestGrantInvite,
                    onRenameDevice = model::renameLocalDevice,
                    onCopyDeviceId = { id ->
                        model.copyPlainText(context.getString(R.string.device_id), id)
                    },
                    onAutoAllChange = model::setAutoReceiveAll,
                    onInternetChange = model::setInternet,
                    onCommunityPoolChange = model::setCommunityPool,
                    onClearHistory = model::clearHistory,
                    onSignOut = model::signOut,
                    onLeaveGroup = model::leaveLocalGroup,
                )
            }
        }
    }

    grant?.let { invite ->
        InviteCardSheet(
            invite = invite,
            onCopy = { ticket ->
                model.copySensitiveText(context.getString(R.string.grant_title), ticket)
            },
            dismiss = model::dismissInvite,
        )
    }

    val editingDevice = editingDeviceId?.let { id -> current.devices.firstOrNull { it.id == id } }
    if (editingDevice != null) {
        DeviceDetailSheet(
            device = editingDevice,
            state = current,
            busy = busy,
            onCopyId = { id ->
                model.copyPlainText(context.getString(R.string.device_id), id)
            },
            onSave = model::saveDeviceDetails,
            onRemove = { device -> model.removeDevice(device.id) },
            dismiss = { editingDeviceId = null },
        )
    }

    if (shared.isNotEmpty() && editingDevice == null) {
        ChooseRecipientSheet(
            devices = current.devices,
            center = current.center,
            dismiss = model::dismissShare,
            choose = { device ->
                notifyForTransfer()
                model.send(device.id, shared)
                model.dismissShare()
            },
        )
    }

                    current.requests.firstOrNull()?.let { request ->
                        RequestDialog(request = request) { allowed ->
                            if (allowed && (request.type == "offer" || request.file != null)) {
                                notifyForTransfer()
                            }
                            model.answer(request.id, allowed)
                        }
                    }
            }
        }

        // Unified Top-Center Floating Capsule Toast across all app states
        TopToastOverlay(
            text = toastText,
            onDismiss = { toastText = null },
            modifier = Modifier
                .align(Alignment.TopCenter)
                .statusBarsPadding()
                .padding(top = 10.dp, start = 16.dp, end = 16.dp)
                .zIndex(50f),
        )
    }
}

@Composable
private fun TopToastOverlay(
    text: String?,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val darkTheme = isSystemInDarkTheme()
    AnimatedVisibility(
        visible = !text.isNullOrEmpty(),
        enter = fadeIn() + slideInVertically { -it },
        exit = fadeOut() + slideOutVertically { -it },
        modifier = modifier,
    ) {
        val bg = if (darkTheme) Color(0xFFF3F4F6) else Color(0xFF14161B)
        val fg = if (darkTheme) Color(0xFF111318) else Color(0xFFFFFFFF)
        Box(
            modifier = Modifier
                .widthIn(max = 340.dp)
                .shadow(elevation = 10.dp, shape = CircleShape, ambientColor = Color.Black.copy(alpha = 0.2f))
                .clip(CircleShape)
                .background(bg)
                .clickable(onClick = onDismiss)
                .padding(horizontal = 16.dp, vertical = 9.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = text.orEmpty(),
                style = MaterialTheme.typography.bodySmall.copy(
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium,
                ),
                color = fg,
                textAlign = TextAlign.Center,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun IosBottomTabBar(
    activeTab: MainTab,
    clipboardUnread: Int,
    activeJobCount: Int,
    onSelect: (MainTab) -> Unit,
) {
    val palette = RuxHopUi.palette
    val tabBarColor = if (palette.isDark) Color(0xFF161618) else Color(0xFFF9F9FB)

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(tabBarColor)
            .navigationBarsPadding(),
    ) {
        HorizontalDivider(thickness = 0.5.dp, color = palette.divider)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(54.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TabDestination.entries.forEach { dest ->
                val selected = activeTab == dest.tab
                val tint = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant
                val badgeCount = when (dest.tab) {
                    MainTab.Clipboard -> clipboardUnread
                    MainTab.Transfers -> activeJobCount
                    else -> 0
                }
                val interactionSource = remember { MutableInteractionSource() }

                Column(
                    modifier = Modifier
                        .weight(1f)
                        .clickable(
                            interactionSource = interactionSource,
                            indication = null,
                        ) { onSelect(dest.tab) }
                        .padding(vertical = 4.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(2.dp, Alignment.CenterVertically),
                ) {
                    BadgedBox(
                        badge = {
                            if (badgeCount > 0) {
                                Badge(
                                    containerColor = palette.red,
                                    contentColor = Color.White,
                                ) {
                                    Text(
                                        text = if (badgeCount > 99) "99+" else badgeCount.toString(),
                                        fontSize = 10.sp,
                                    )
                                }
                            }
                        },
                    ) {
                        Icon(
                            imageVector = if (selected) dest.selectedIcon else dest.unselectedIcon,
                            contentDescription = null,
                            tint = tint,
                            modifier = Modifier.size(22.dp),
                        )
                    }
                    Text(
                        text = stringResource(dest.labelRes),
                        style = MaterialTheme.typography.labelSmall.copy(
                            fontSize = 11.sp,
                            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                        ),
                        color = tint,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}
