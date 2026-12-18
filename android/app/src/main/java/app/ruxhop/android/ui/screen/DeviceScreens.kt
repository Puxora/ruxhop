package app.ruxhop.android.ui.screen

import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowForward
import androidx.compose.material.icons.outlined.Computer
import androidx.compose.material.icons.outlined.Devices
import androidx.compose.material.icons.outlined.Language
import androidx.compose.material.icons.outlined.PhoneAndroid
import androidx.compose.material.icons.outlined.QrCodeScanner
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.ruxhop.android.R
import app.ruxhop.android.core.Device
import app.ruxhop.android.core.DeviceState
import app.ruxhop.android.ui.ActionRow
import app.ruxhop.android.ui.EmptyState
import app.ruxhop.android.ui.Panel
import app.ruxhop.android.ui.SectionTitle
import app.ruxhop.android.ui.routeSummary
import app.ruxhop.android.ui.theme.Spacing

@Composable
internal fun HomeScreen(
    state: DeviceState?,
    deviceName: String,
    starting: Boolean,
    busy: Boolean,
    start: () -> Unit,
    local: () -> Unit,
    join: () -> Unit,
    scan: () -> Unit,
    devices: () -> Unit,
) {
    LazyColumn(
        modifier = Modifier.fillMaxSize().padding(horizontal = Spacing.content),
        verticalArrangement = Arrangement.spacedBy(Spacing.content),
    ) {
        item {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(Spacing.small),
                modifier = Modifier.fillMaxWidth().padding(vertical = Spacing.section),
            ) {
                Image(painterResource(R.drawable.ruxhop_mark), contentDescription = null, modifier = Modifier.size(78.dp))
                Text(stringResource(R.string.app_name), style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.SemiBold)
                Text(stringResource(R.string.home_description), color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        if (state == null) {
            item {
                Panel {
                    if (starting) {
                        LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
                    } else {
                        Text(stringResource(R.string.start_failed))
                        Button(onClick = start) { Text(stringResource(R.string.retry)) }
                    }
                }
            }
        } else if (state.me != null) {
            item {
                Panel {
                    ActionRow(Icons.Outlined.PhoneAndroid, state.me, stringResource(R.string.this_device))
                    ActionRow(
                        Icons.Outlined.Language,
                        stringResource(if (state.internet) R.string.lan_and_internet else R.string.lan_only),
                        state.center?.url,
                    )
                    Button(onClick = devices, modifier = Modifier.fillMaxWidth()) {
                        Text(stringResource(R.string.tab_devices))
                    }
                }
            }
        } else {
            item {
                Panel {
                    ActionRow(Icons.Outlined.PhoneAndroid, deviceName, stringResource(R.string.this_device))
                    Button(onClick = start, enabled = !busy, modifier = Modifier.fillMaxWidth()) {
                        Text(stringResource(R.string.login_center))
                    }
                    OutlinedButton(onClick = scan, enabled = !busy, modifier = Modifier.fillMaxWidth()) {
                        Text(stringResource(R.string.scan_code))
                    }
                }
            }
            item {
                Panel {
                    SectionTitle(R.string.local_group)
                    OutlinedButton(onClick = local, enabled = !busy, modifier = Modifier.fillMaxWidth()) {
                        Text(stringResource(R.string.create_group))
                    }
                    OutlinedButton(onClick = join, enabled = !busy, modifier = Modifier.fillMaxWidth()) {
                        Text(stringResource(R.string.join_device))
                    }
                }
            }
        }
    }
}

@Composable
internal fun DevicesScreen(
    state: DeviceState,
    sending: Boolean,
    viewDevice: (Device) -> Unit,
    invite: () -> Unit,
    join: () -> Unit,
    scan: () -> Unit,
    login: () -> Unit,
) {
    val (online, offline) = state.devices.partition(Device::hasPresence)
    val canInvite = state.me != null && (state.center != null || state.id == state.owner)
    LazyColumn(
        modifier = Modifier.fillMaxSize().padding(horizontal = Spacing.content),
        verticalArrangement = Arrangement.spacedBy(Spacing.content),
    ) {
        item {
            if (state.me != null) {
                Panel {
                    ActionRow(Icons.Outlined.PhoneAndroid, state.me, stringResource(R.string.this_device))
                    if (canInvite) {
                        Button(onClick = invite, enabled = !sending, modifier = Modifier.fillMaxWidth()) {
                            Text(stringResource(R.string.invite_device))
                        }
                    }
                }
            } else {
                Panel {
                    Button(onClick = login, modifier = Modifier.fillMaxWidth()) {
                        Text(stringResource(R.string.login_center))
                    }
                }
            }
        }
        if (online.isNotEmpty()) {
            item { SectionTitle(R.string.online_devices) }
            items(online, key = { it.id }) { device -> DeviceTile(device, !sending) { viewDevice(device) } }
        }
        if (offline.isNotEmpty()) {
            item { SectionTitle(R.string.offline_devices) }
            items(offline, key = { it.id }) { device -> DeviceTile(device, !sending) { viewDevice(device) } }
        }
        if (state.devices.isEmpty()) {
            item { EmptyState(Icons.Outlined.Devices, R.string.no_devices, R.string.no_devices_description) }
        }
        if (state.center == null) {
            item {
                Panel {
                    Row(horizontalArrangement = Arrangement.spacedBy(Spacing.small)) {
                        OutlinedButton(onClick = join, modifier = Modifier.weight(1f)) {
                            Text(stringResource(R.string.join_device))
                        }
                        OutlinedButton(onClick = scan, modifier = Modifier.weight(1f)) {
                            Icon(Icons.Outlined.QrCodeScanner, contentDescription = null,
                                modifier = Modifier.padding(end = Spacing.small))
                            Text(stringResource(R.string.scan_code))
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun DeviceTile(device: Device, enabled: Boolean, open: () -> Unit) {
    Box(modifier = Modifier.clickable(enabled = enabled, onClick = open)) {
        Panel {
            ActionRow(
                if (device.kind == "phone") Icons.Outlined.PhoneAndroid else Icons.Outlined.Computer,
                device.name,
                routeSummary(device),
            ) {
                Icon(Icons.AutoMirrored.Outlined.ArrowForward, contentDescription = null)
            }
        }
    }
}
