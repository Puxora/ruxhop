package app.ruxhop.android.ui

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ContentPaste
import androidx.compose.material.icons.outlined.Devices
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.SwapVert
import androidx.compose.material3.CenterAlignedTopAppBar
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.ruxhop.android.R
import app.ruxhop.android.core.LOGIN_PREFIX
import app.ruxhop.android.core.LoginGrant
import app.ruxhop.android.data.DeviceController
import app.ruxhop.android.ui.screen.ClipboardScreen
import app.ruxhop.android.ui.screen.DevicesScreen
import app.ruxhop.android.ui.screen.HomeScreen
import app.ruxhop.android.ui.screen.SettingsScreen
import app.ruxhop.android.ui.screen.TransfersScreen
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import kotlinx.coroutines.launch
import kotlinx.serialization.json.put

private enum class Destination(@param:StringRes val label: Int, val icon: ImageVector) {
    Home(R.string.tab_home, Icons.Outlined.Home),
    Devices(R.string.tab_devices, Icons.Outlined.Devices),
    Clipboard(R.string.tab_clipboard, Icons.Outlined.ContentPaste),
    Transfers(R.string.tab_transfers, Icons.Outlined.SwapVert),
    Settings(R.string.tab_settings, Icons.Outlined.Settings),
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun RuxHopApp(model: DeviceController) {
    val context = LocalContext.current
    val state by model.state.collectAsStateWithLifecycle()
    val starting by model.isStarting.collectAsStateWithLifecycle()
    val busy by model.busy.collectAsStateWithLifecycle()
    val sending by model.isSending.collectAsStateWithLifecycle()
    val providers by model.loginProviders.collectAsStateWithLifecycle()
    val shared by model.shared.collectAsStateWithLifecycle()
    val grant by model.grant.collectAsStateWithLifecycle()
    val deviceName by model.deviceName.collectAsStateWithLifecycle()

    val snackbars = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    var active by rememberSaveable { mutableStateOf(Destination.Home) }
    var loginOpen by rememberSaveable { mutableStateOf(false) }
    var joinOpen by rememberSaveable { mutableStateOf(false) }
    var selectedPeer by rememberSaveable { mutableStateOf<String?>(null) }
    var exportId by rememberSaveable { mutableStateOf<String?>(null) }
    var pendingLogin by remember { mutableStateOf<LoginGrant?>(null) }
    var initialized by rememberSaveable { mutableStateOf(false) }

    fun useCode(text: String) {
        if (text.startsWith(LOGIN_PREFIX)) {
            val decoded = runCatching { LoginGrant.decode(text) }.getOrNull()
            if (decoded == null) {
                scope.launch { snackbars.showSnackbar(context.getString(R.string.error_pairing)) }
            } else {
                pendingLogin = decoded
            }
        } else {
            model.join(text)
            active = Destination.Devices
        }
        joinOpen = false
    }

    val scanner = rememberLauncherForActivityResult(ScanContract()) { result ->
        result.contents?.let(::useCode)
    }
    fun scan() {
        scanner.launch(ScanOptions().setDesiredBarcodeFormats(ScanOptions.QR_CODE)
            .setPrompt("").setBeepEnabled(false).setOrientationLocked(false))
    }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {}
    fun notifyForTransfer() {
        if (Build.VERSION.SDK_INT >= 33 &&
            ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            permission.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }

    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { files ->
        selectedPeer?.let { peer ->
            if (files.isNotEmpty()) {
                notifyForTransfer()
                model.send(peer, files)
                selectedPeer = null
                active = Destination.Transfers
            }
        }
    }
    val imagePicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        uri?.let(model::sendImage)
    }
    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        val item = state?.recent?.firstOrNull { it.id == exportId }
        if (item != null && uri != null) model.export(item, uri)
        exportId = null
    }

    LaunchedEffect(model) { model.messages.collect { snackbars.showSnackbar(context.getString(it)) } }
    LaunchedEffect(state?.me) {
        if (!initialized && state != null) {
            initialized = true
            if (state?.me != null) active = Destination.Devices
        }
    }
    LaunchedEffect(state?.center?.url) {
        if (state?.center != null && loginOpen) {
            loginOpen = false
            active = Destination.Devices
        }
    }
    LaunchedEffect(active) {
        if (active == Destination.Devices) model.refresh()
    }
    BackHandler(enabled = active != Destination.Home && selectedPeer == null && !loginOpen && !joinOpen) {
        active = Destination.Home
    }

    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        snackbarHost = { SnackbarHost(snackbars) },
        topBar = {
            if (active != Destination.Home) {
                CenterAlignedTopAppBar(
                    title = { Text(stringResource(active.label)) },
                    actions = {
                        if (active == Destination.Devices) {
                            IconButton(onClick = model::refresh) {
                                Icon(Icons.Outlined.Refresh, contentDescription = stringResource(R.string.refresh))
                            }
                        }
                    },
                )
            }
        },
        bottomBar = {
            NavigationBar(containerColor = MaterialTheme.colorScheme.surface) {
                Destination.entries.forEach { destination ->
                    NavigationBarItem(
                        selected = active == destination,
                        onClick = { active = destination },
                        icon = { Icon(destination.icon, contentDescription = null) },
                        label = { Text(stringResource(destination.label), maxLines = 1) },
                        colors = NavigationBarItemDefaults.colors(
                            selectedIconColor = MaterialTheme.colorScheme.onPrimaryContainer,
                            indicatorColor = MaterialTheme.colorScheme.primaryContainer,
                        ),
                    )
                }
            }
        },
    ) { padding ->
        Box(modifier = Modifier.fillMaxSize().padding(padding)) {
            val current = state
            if (current == null) {
                HomeScreen(null, deviceName, starting, true, model::start, {}, {}, {}, {})
            } else {
                when (active) {
                    Destination.Home -> HomeScreen(
                        current, deviceName, starting, busy,
                        { loginOpen = true }, { model.createLocal(deviceName) }, { joinOpen = true },
                        ::scan, { active = Destination.Devices },
                    )
                    Destination.Devices -> DevicesScreen(
                        current, sending, { selectedPeer = it.id }, model::invite,
                        { joinOpen = true }, ::scan, { loginOpen = true },
                    )
                    Destination.Clipboard -> ClipboardScreen(current.clipboard, current.me != null,
                        model::sendText, { imagePicker.launch(arrayOf("image/*")) }, model::copy,
                    )
                    Destination.Transfers -> TransfersScreen(
                        current.jobs, current.recent, sending, model::cancelTransfer,
                        save = { exportId = it.id; export.launch(it.name) },
                        share = { item -> model.share(item, context::startActivity) },
                        clear = { model.action("clear") },
                    )
                    Destination.Settings -> SettingsScreen(
                        current, deviceName, busy || sending, { loginOpen = true },
                        model::setDeviceName, model::setInternet, model::signOut,
                        { model.action("leaveGroup") },
                        { enabled -> model.action("autoAll") { put("value", enabled) } },
                    )
                }
            }
        }
    }

    if (loginOpen) {
        LoginDialog(
            lastCenter = model.lastCenter,
            providers = providers,
            busy = busy,
            onAddress = model::discoverProviders,
            onLogin = model::login,
            onOAuth = { url, provider ->
                model.authorize(url, provider) { context.startActivity(Intent(Intent.ACTION_VIEW, it)) }
            },
            onScan = ::scan,
            onCancel = { model.cancelAuthorization(); loginOpen = false },
        )
    }
    if (joinOpen) JoinDialog({ joinOpen = false }, ::useCode)
    pendingLogin?.let { value ->
        ConfirmDialog(
            title = R.string.login_center,
            body = stringResource(R.string.confirm_center_address, value.url),
            confirm = R.string.login,
            dismiss = { pendingLogin = null },
            accept = { pendingLogin = null; model.redeem(value) },
        )
    }
    grant?.let { InviteDialog(it, model::dismissInvite) }

    val peer = state?.devices?.firstOrNull { it.id == selectedPeer }
    if (peer != null) {
        DeviceDialog(
            peer, state?.owner == state?.id || state?.center != null,
            dismiss = { selectedPeer = null },
            send = { picker.launch(arrayOf("*/*")) },
            auto = { enabled ->
                model.action("preference") {
                    put("id", peer.id)
                    put("auto", enabled)
                }
            },
            remove = { model.removeDevice(peer.id); selectedPeer = null },
        )
    }
    if (shared.isNotEmpty() && !loginOpen && !joinOpen && pendingLogin == null && peer == null) {
        ChooseRecipientDialog(state?.devices.orEmpty(), model::dismissShare) { device ->
            notifyForTransfer()
            model.send(device.id, shared)
            model.dismissShare()
            active = Destination.Transfers
        }
    }
    state?.requests?.firstOrNull()?.let { request ->
        RequestDialog(request) { allowed ->
            if (allowed && request.type == "offer") notifyForTransfer()
            model.answer(request.id, allowed)
        }
    }
}
