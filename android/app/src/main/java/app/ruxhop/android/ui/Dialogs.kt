package app.ruxhop.android.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.os.PersistableBundle
import androidx.annotation.StringRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Computer
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import app.ruxhop.android.R
import app.ruxhop.android.core.Device
import app.ruxhop.android.core.DeviceRequest
import app.ruxhop.android.core.Invite
import app.ruxhop.android.ui.theme.Spacing
import app.ruxhop.android.ui.theme.qrSurface
import com.google.zxing.BarcodeFormat
import com.journeyapps.barcodescanner.BarcodeEncoder
import kotlinx.coroutines.delay

@Composable
internal fun ConfirmDialog(
    @StringRes title: Int,
    body: String,
    @StringRes confirm: Int,
    dismiss: () -> Unit,
    accept: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = dismiss,
        title = { Text(stringResource(title)) },
        text = { Text(body) },
        confirmButton = { TextButton(onClick = accept) { Text(stringResource(confirm)) } },
        dismissButton = { TextButton(onClick = dismiss) { Text(stringResource(R.string.cancel)) } },
    )
}

@Composable
internal fun LoginDialog(
    lastCenter: String,
    providers: List<String>,
    busy: Boolean,
    onAddress: (String) -> Unit,
    onLogin: (String, String, String) -> Unit,
    onOAuth: (String, String) -> Unit,
    onScan: () -> Unit,
    onCancel: () -> Unit,
) {
    var url by rememberSaveable { mutableStateOf(lastCenter) }
    var username by rememberSaveable { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    LaunchedEffect(url) {
        delay(350)
        onAddress(url)
    }
    AlertDialog(
        onDismissRequest = onCancel,
        title = { Text(stringResource(R.string.login_center)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(Spacing.small), modifier = Modifier.verticalScroll(rememberScrollState())) {
                OutlinedTextField(url, { url = it }, label = { Text(stringResource(R.string.center_address)) },
                    singleLine = true, enabled = !busy, modifier = Modifier.fillMaxWidth())
                providers.forEach { provider ->
                    val label = if (provider == "github") R.string.login_github else R.string.login_linuxdo
                    OutlinedButton(onClick = { onOAuth(url, provider) }, enabled = !busy,
                        modifier = Modifier.fillMaxWidth()) {
                        Text(stringResource(label))
                    }
                }
                OutlinedTextField(username, { username = it }, label = { Text(stringResource(R.string.username)) },
                    singleLine = true, enabled = !busy, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(password, { password = it }, label = { Text(stringResource(R.string.password)) },
                    singleLine = true, enabled = !busy, modifier = Modifier.fillMaxWidth(),
                    visualTransformation = PasswordVisualTransformation(),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password))
                TextButton(onClick = onScan, enabled = !busy) { Text(stringResource(R.string.scan_login)) }
                if (busy) LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
            }
        },
        confirmButton = {
            Button(onClick = { onLogin(url, username, password) },
                enabled = !busy && username.isNotBlank() && password.isNotEmpty() && url.isNotBlank()) {
                Text(stringResource(R.string.login))
            }
        },
        dismissButton = { TextButton(onClick = onCancel) { Text(stringResource(R.string.cancel)) } },
    )
}

@Composable
internal fun JoinDialog(dismiss: () -> Unit, onJoin: (String) -> Unit) {
    var text by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = dismiss,
        title = { Text(stringResource(R.string.join_device)) },
        text = {
            OutlinedTextField(text, { text = it }, label = { Text(stringResource(R.string.pairing_code)) },
                singleLine = true, modifier = Modifier.fillMaxWidth())
        },
        confirmButton = {
            Button(enabled = text.isNotBlank(), onClick = { onJoin(text.trim()) }) {
                Text(stringResource(R.string.join_device))
            }
        },
        dismissButton = { TextButton(onClick = dismiss) { Text(stringResource(R.string.cancel)) } },
    )
}

@Composable
internal fun InviteDialog(grant: Invite, dismiss: () -> Unit) {
    val context = LocalContext.current
    val title = stringResource(R.string.invite_device)
    val ticket = grant.ticket ?: return
    val bitmap = remember(ticket) {
        runCatching { BarcodeEncoder().encodeBitmap(ticket, BarcodeFormat.QR_CODE, 480, 480) }.getOrNull()
    }
    AlertDialog(
        onDismissRequest = dismiss,
        title = { Text(title) },
        text = {
            Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(Spacing.content)) {
                if (bitmap != null) {
                    Image(bitmap.asImageBitmap(), title,
                        Modifier.size(224.dp).background(qrSurface, MaterialTheme.shapes.medium).padding(Spacing.small))
                }
                grant.code?.takeIf { it.length == 6 }?.let {
                    Text(it, style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.SemiBold)
                }
            }
        },
        confirmButton = { TextButton(onClick = dismiss) { Text(stringResource(R.string.done)) } },
        dismissButton = {
            TextButton(onClick = {
                val clipboard = ClipData.newPlainText(title, ticket)
                clipboard.description.extras = PersistableBundle().apply {
                    putBoolean("android.content.extra.IS_SENSITIVE", true)
                }
                context.getSystemService(ClipboardManager::class.java).setPrimaryClip(clipboard)
            }) { Text(stringResource(R.string.copy)) }
        },
    )
}

@Composable
internal fun DeviceDialog(
    device: Device,
    canRemove: Boolean,
    dismiss: () -> Unit,
    send: () -> Unit,
    auto: (Boolean) -> Unit,
    remove: () -> Unit,
) {
    var confirming by remember { mutableStateOf(false) }
    if (confirming) {
        ConfirmDialog(R.string.remove_device, stringResource(R.string.remove_device_body, device.name),
            R.string.remove, { confirming = false }, remove)
        return
    }
    AlertDialog(
        onDismissRequest = dismiss,
        title = { Text(device.name) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(Spacing.medium)) {
                Text(routeSummary(device), color = MaterialTheme.colorScheme.onSurfaceVariant)
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically) {
                    Text(stringResource(R.string.auto_receive), modifier = Modifier.weight(1f))
                    Switch(checked = device.auto, onCheckedChange = auto)
                }
                if (canRemove) TextButton(onClick = { confirming = true }) { Text(stringResource(R.string.remove_device)) }
            }
        },
        confirmButton = { Button(onClick = send) { Text(stringResource(R.string.send_file)) } },
        dismissButton = { TextButton(onClick = dismiss) { Text(stringResource(R.string.done)) } },
    )
}

@Composable
internal fun ChooseRecipientDialog(devices: List<Device>, dismiss: () -> Unit, choose: (Device) -> Unit) {
    AlertDialog(
        onDismissRequest = dismiss,
        title = { Text(stringResource(R.string.select_recipient)) },
        text = {
            Column(Modifier.heightIn(max = 380.dp).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(Spacing.small)) {
                if (devices.isEmpty()) Text(stringResource(R.string.no_devices_description))
                devices.sortedByDescending(Device::hasPresence).forEach { device ->
                    Row(Modifier.fillMaxWidth().clickable { choose(device) }.padding(vertical = Spacing.medium)) {
                        ActionRow(Icons.Outlined.Computer, device.name, routeSummary(device))
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = dismiss) { Text(stringResource(R.string.cancel)) } },
    )
}

@Composable
internal fun RequestDialog(request: DeviceRequest, answer: (Boolean) -> Unit) {
    val title = if (request.type == "offer") R.string.receive_request else R.string.pair_request
    val description = if (request.type == "offer") {
        stringResource(R.string.receive_description, request.name.orEmpty(), request.file.orEmpty(), sizeLabel(request.size ?: 0))
    } else {
        stringResource(R.string.pair_description, request.name.orEmpty(), request.code.orEmpty())
    }
    ConfirmDialog(title, description, R.string.accept, { answer(false) }, { answer(true) })
}
