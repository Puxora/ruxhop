package app.ruxhop.android.ui.screen

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ExitToApp
import androidx.compose.material.icons.automirrored.rounded.KeyboardArrowRight
import androidx.compose.material.icons.rounded.AccountCircle
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Cloud
import androidx.compose.material.icons.rounded.CloudOff
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Dns
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Hub
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Language
import androidx.compose.material.icons.rounded.MoveToInbox
import androidx.compose.material.icons.rounded.QrCode2
import androidx.compose.material.icons.rounded.Smartphone
import androidx.compose.material.icons.rounded.Tag
import androidx.compose.material.icons.rounded.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.ruxhop.android.R
import app.ruxhop.android.core.DeviceState
import app.ruxhop.android.core.ServiceMode
import app.ruxhop.android.core.shortDeviceId
import app.ruxhop.android.ui.ConfirmDialog
import app.ruxhop.android.ui.GroupedCard
import app.ruxhop.android.ui.InlineTopBar
import app.ruxhop.android.ui.InsetDivider
import app.ruxhop.android.ui.ProviderIcon
import app.ruxhop.android.ui.SectionFooter
import app.ruxhop.android.ui.SectionHeader
import app.ruxhop.android.ui.SegmentedControl
import app.ruxhop.android.ui.SmallSpinner
import app.ruxhop.android.ui.centerDisplayAccount
import app.ruxhop.android.ui.centerDisplayHost
import app.ruxhop.android.ui.theme.RuxHopUi
import kotlinx.coroutines.delay

@Composable
internal fun SettingsScreen(
    state: DeviceState,
    deviceName: String,
    serviceMode: ServiceMode,
    customCenterUrl: String,
    testingServer: Boolean,
    serverProbeOK: Boolean?,
    busy: Boolean,
    onServiceModeChange: (ServiceMode) -> Unit,
    onCustomUrlChange: (String) -> Unit,
    onTestServer: () -> Unit,
    onOpenLogin: () -> Unit,
    onRequestGrant: () -> Unit,
    onRenameDevice: (String) -> Unit,
    onCopyDeviceId: (String) -> Unit,
    onAutoAllChange: (Boolean) -> Unit,
    onInternetChange: (Boolean) -> Unit,
    onCommunityPoolChange: (Boolean, String) -> Unit,
    onClearHistory: () -> Unit,
    onSignOut: () -> Unit,
    onLeaveGroup: () -> Unit,
) {
    val palette = RuxHopUi.palette
    val context = LocalContext.current
    val versionName = remember(context) {
        runCatching {
            context.packageManager.getPackageInfo(context.packageName, 0).versionName
        }.getOrNull().orEmpty().ifBlank { "0.5.3" }
    }

    var confirmClear by remember { mutableStateOf(false) }
    var confirmSignOut by remember { mutableStateOf(false) }
    var confirmLeaveGroup by remember { mutableStateOf(false) }
    var renaming by remember { mutableStateOf(false) }
    var draftName by remember { mutableStateOf("") }
    var copiedId by remember { mutableStateOf(false) }

    LaunchedEffect(copiedId) {
        if (!copiedId) return@LaunchedEffect
        delay(1_800L)
        copiedId = false
    }

    val center = state.center
    val displayedName = state.me ?: deviceName

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.groupedBackground),
    ) {
        InlineTopBar(title = stringResource(R.string.tab_settings))

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 16.dp),
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            // Service source section
            item(key = "service-section") {
                Column {
                    SectionHeader(stringResource(R.string.service_section))
                    GroupedCard {
                        Box(modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp)) {
                            SegmentedControl(
                                items = ServiceMode.entries,
                                selected = serviceMode,
                                onSelect = onServiceModeChange,
                                label = {
                                    stringResource(
                                        if (it == ServiceMode.Official) R.string.service_official
                                        else R.string.service_selfhosted,
                                    )
                                },
                            )
                        }
                        if (serviceMode == ServiceMode.SelfHosted) {
                            InsetDivider(16.dp)
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(start = 16.dp, end = 8.dp, top = 8.dp, bottom = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                BasicTextField(
                                    value = customCenterUrl,
                                    onValueChange = onCustomUrlChange,
                                    singleLine = true,
                                    textStyle = MaterialTheme.typography.bodyMedium.copy(
                                        color = MaterialTheme.colorScheme.onSurface,
                                    ),
                                    cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                                    modifier = Modifier.weight(1f),
                                    decorationBox = { inner ->
                                        Box(contentAlignment = Alignment.CenterStart) {
                                            if (customCenterUrl.isEmpty()) {
                                                Text(
                                                    text = "https://center.example.com",
                                                    style = MaterialTheme.typography.bodyMedium,
                                                    color = palette.tertiaryLabel,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis,
                                                )
                                            }
                                            inner()
                                        }
                                    },
                                )

                                TextButton(
                                    onClick = onTestServer,
                                    enabled = !testingServer && customCenterUrl.trim().isNotEmpty(),
                                ) {
                                    if (testingServer) {
                                        SmallSpinner()
                                    } else if (serverProbeOK != null) {
                                        Text(
                                            text = stringResource(
                                                if (serverProbeOK) R.string.service_connected else R.string.service_failed,
                                            ),
                                            style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                                            color = if (serverProbeOK) palette.green else palette.red,
                                        )
                                    } else {
                                        Text(
                                            text = stringResource(R.string.service_test),
                                            style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Account section
            item(key = "account-section") {
                Column {
                    SectionHeader(stringResource(R.string.section_account))
                    GroupedCard {
                        if (center != null) {
                            SettingsValueRow(
                                icon = Icons.Rounded.AccountCircle,
                                title = stringResource(R.string.username),
                                value = centerDisplayAccount(center),
                            )
                            InsetDivider(52.dp)
                            SettingsValueRow(
                                icon = Icons.Rounded.Dns,
                                title = stringResource(R.string.server_short),
                                value = centerDisplayHost(center),
                            )
                            InsetDivider(52.dp)
                        }

                        // Device Name row (editable)
                        val canRename = center == null || !center.blocked
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable(enabled = canRename && !busy) {
                                    draftName = displayedName
                                    renaming = true
                                }
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Smartphone,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.size(20.dp),
                            )
                            Text(
                                text = stringResource(R.string.device_name),
                                style = MaterialTheme.typography.bodyLarge,
                                color = MaterialTheme.colorScheme.onSurface,
                                modifier = Modifier.weight(1f),
                            )
                            Text(
                                text = displayedName,
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.MiddleEllipsis,
                            )
                            if (canRename) {
                                Icon(
                                    imageVector = Icons.Rounded.Edit,
                                    contentDescription = stringResource(R.string.rename_device),
                                    tint = MaterialTheme.colorScheme.primary,
                                    modifier = Modifier.size(16.dp),
                                )
                            }
                        }

                        InsetDivider(52.dp)

                        // Device ID copy row
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    onCopyDeviceId(state.id)
                                    copiedId = true
                                }
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Tag,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.size(20.dp),
                            )
                            Text(
                                text = stringResource(R.string.device_id),
                                style = MaterialTheme.typography.bodyLarge,
                                color = MaterialTheme.colorScheme.onSurface,
                                modifier = Modifier.weight(1f),
                            )
                            Text(
                                text = shortDeviceId(state.id),
                                style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            Icon(
                                imageVector = if (copiedId) Icons.Rounded.Check else Icons.Rounded.ContentCopy,
                                contentDescription = stringResource(R.string.copy),
                                tint = if (copiedId) palette.green else MaterialTheme.colorScheme.primary,
                                modifier = Modifier.size(16.dp),
                            )
                        }

                        if (center != null) {
                            center.linkedProviders.forEach { provider ->
                                InsetDivider(52.dp)
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 16.dp, vertical = 11.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                ) {
                                    Box(modifier = Modifier.width(20.dp), contentAlignment = Alignment.Center) {
                                        ProviderIcon(provider = provider, size = 19.dp)
                                    }
                                    Text(
                                        text = stringResource(
                                            if (provider == "linuxdo") R.string.provider_linuxdo
                                            else R.string.provider_github,
                                        ),
                                        style = MaterialTheme.typography.bodyLarge,
                                        color = MaterialTheme.colorScheme.onSurface,
                                        modifier = Modifier.weight(1f),
                                    )
                                    Row(
                                        modifier = Modifier
                                            .clip(CircleShape)
                                            .background(palette.green.copy(alpha = 0.12f))
                                            .padding(horizontal = 9.dp, vertical = 3.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.Check,
                                            contentDescription = null,
                                            tint = palette.green,
                                            modifier = Modifier.size(12.dp),
                                        )
                                        Text(
                                            text = stringResource(R.string.linked),
                                            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Medium),
                                            color = palette.green,
                                        )
                                    }
                                }
                            }

                            if (!center.blocked) {
                                InsetDivider(52.dp)
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clickable(enabled = !busy, onClick = onRequestGrant)
                                        .padding(horizontal = 16.dp, vertical = 12.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                ) {
                                    Icon(
                                        imageVector = Icons.Rounded.QrCode2,
                                        contentDescription = null,
                                        tint = MaterialTheme.colorScheme.primary,
                                        modifier = Modifier.size(20.dp),
                                    )
                                    Text(
                                        text = stringResource(R.string.grant_title),
                                        style = MaterialTheme.typography.bodyLarge,
                                        color = MaterialTheme.colorScheme.onSurface,
                                        modifier = Modifier.weight(1f),
                                    )
                                    Icon(
                                        imageVector = Icons.AutoMirrored.Rounded.KeyboardArrowRight,
                                        contentDescription = null,
                                        tint = palette.tertiaryLabel,
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                            }

                            if (center.blocked) {
                                InsetDivider(52.dp)
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 16.dp, vertical = 11.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                                ) {
                                    Icon(
                                        imageVector = Icons.Rounded.Warning,
                                        contentDescription = null,
                                        tint = palette.red,
                                        modifier = Modifier.size(16.dp),
                                    )
                                    Text(
                                        text = stringResource(R.string.removed_notice),
                                        style = MaterialTheme.typography.bodySmall,
                                        color = palette.red,
                                    )
                                }
                            } else if (center.disconnected) {
                                InsetDivider(52.dp)
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 16.dp, vertical = 11.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                                ) {
                                    Icon(
                                        imageVector = Icons.Rounded.CloudOff,
                                        contentDescription = null,
                                        tint = palette.orange,
                                        modifier = Modifier.size(16.dp),
                                    )
                                    Text(
                                        text = stringResource(R.string.error_center),
                                        style = MaterialTheme.typography.bodySmall,
                                        color = palette.orange,
                                    )
                                }
                            }
                        }

                        if (center == null || center.blocked) {
                            InsetDivider(52.dp)
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable(enabled = !busy, onClick = onOpenLogin)
                                    .padding(horizontal = 16.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Cloud,
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.primary,
                                    modifier = Modifier.size(20.dp),
                                )
                                Text(
                                    text = stringResource(R.string.login_center),
                                    style = MaterialTheme.typography.bodyLarge,
                                    color = MaterialTheme.colorScheme.onSurface,
                                    modifier = Modifier.weight(1f),
                                )
                                Icon(
                                    imageVector = Icons.AutoMirrored.Rounded.KeyboardArrowRight,
                                    contentDescription = null,
                                    tint = palette.tertiaryLabel,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }
                    }
                }
            }

            // Transfer & Network preferences section
            item(key = "transfer-section") {
                Column {
                    SectionHeader(stringResource(R.string.transfer_preferences))
                    GroupedCard {
                        SettingsSwitchRow(
                            icon = Icons.Rounded.MoveToInbox,
                            title = stringResource(R.string.auto_receive_all),
                            checked = state.isAutoReceiveAll,
                            enabled = !busy,
                            onCheckedChange = onAutoAllChange,
                        )
                        InsetDivider(52.dp)
                        SettingsSwitchRow(
                            icon = Icons.Rounded.Language,
                            title = stringResource(R.string.internet),
                            checked = state.internet,
                            enabled = !busy,
                            onCheckedChange = onInternetChange,
                        )
                        val pool = center?.pool
                        if (pool != null && center.blocked == false) {
                            InsetDivider(52.dp)
                            SettingsSwitchRow(
                                icon = Icons.Rounded.Hub,
                                title = stringResource(R.string.community_relay),
                                checked = pool.community,
                                enabled = !busy,
                                onCheckedChange = { checked -> onCommunityPoolChange(checked, pool.region) },
                            )
                        }
                    }
                    SectionFooter(
                        text = stringResource(
                            if (center?.relay == null) R.string.net_note else R.string.center_network_note,
                        ),
                    )
                }
            }

            // Data management section
            item(key = "data-section") {
                Column {
                    SectionHeader(stringResource(R.string.section_data))
                    GroupedCard {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable(enabled = !busy) { confirmClear = true }
                                .padding(horizontal = 16.dp, vertical = 13.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Delete,
                                contentDescription = null,
                                tint = palette.red,
                                modifier = Modifier.size(20.dp),
                            )
                            Text(
                                text = stringResource(R.string.clear_history_title),
                                style = MaterialTheme.typography.bodyLarge,
                                color = palette.red,
                            )
                        }
                    }
                }
            }

            // About section
            item(key = "about-section") {
                Column {
                    SectionHeader(stringResource(R.string.section_about))
                    GroupedCard {
                        SettingsValueRow(
                            icon = Icons.Rounded.Info,
                            title = stringResource(R.string.version_label),
                            value = "v$versionName",
                        )
                    }
                }
            }

            // Sign out / Leave group section
            if (center != null) {
                item(key = "signout-section") {
                    GroupedCard {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable(enabled = !busy) { confirmSignOut = true }
                                .padding(horizontal = 16.dp, vertical = 13.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            if (busy) {
                                SmallSpinner(color = palette.red)
                            } else {
                                Icon(
                                    imageVector = Icons.AutoMirrored.Rounded.ExitToApp,
                                    contentDescription = null,
                                    tint = palette.red,
                                    modifier = Modifier.size(20.dp),
                                )
                            }
                            Text(
                                text = stringResource(if (busy) R.string.signing_out else R.string.sign_out),
                                style = MaterialTheme.typography.bodyLarge,
                                color = palette.red,
                            )
                        }
                    }
                }
            } else if (state.me != null && state.devices.isNotEmpty()) {
                item(key = "leave-group-section") {
                    GroupedCard {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable(enabled = !busy) { confirmLeaveGroup = true }
                                .padding(horizontal = 16.dp, vertical = 13.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Icon(
                                imageVector = Icons.AutoMirrored.Rounded.ExitToApp,
                                contentDescription = null,
                                tint = palette.red,
                                modifier = Modifier.size(20.dp),
                            )
                            Text(
                                text = stringResource(R.string.leave_group),
                                style = MaterialTheme.typography.bodyLarge,
                                color = palette.red,
                            )
                        }
                    }
                }
            }
        }
    }

    if (renaming) {
        AlertDialog(
            onDismissRequest = { renaming = false },
            containerColor = palette.cardBackground,
            title = { Text(stringResource(R.string.rename_device), fontWeight = FontWeight.SemiBold) },
            text = {
                OutlinedTextField(
                    value = draftName,
                    onValueChange = { draftName = it },
                    label = { Text(stringResource(R.string.device_name)) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                TextButton(
                    enabled = draftName.trim().isNotEmpty(),
                    onClick = {
                        val trimmed = draftName.trim()
                        renaming = false
                        if (trimmed != displayedName) {
                            onRenameDevice(trimmed)
                        }
                    },
                ) {
                    Text(stringResource(R.string.save), fontWeight = FontWeight.SemiBold)
                }
            },
            dismissButton = {
                TextButton(onClick = { renaming = false }) {
                    Text(stringResource(R.string.cancel))
                }
            },
        )
    }

    if (confirmClear) {
        ConfirmDialog(
            title = R.string.clear_history_title,
            body = stringResource(R.string.clear_history_body),
            confirm = R.string.clear_history_title,
            destructive = true,
            dismiss = { confirmClear = false },
            accept = {
                confirmClear = false
                onClearHistory()
            },
        )
    }

    if (confirmSignOut) {
        ConfirmDialog(
            title = R.string.sign_out,
            body = stringResource(R.string.sign_out_confirm),
            confirm = R.string.sign_out,
            destructive = true,
            dismiss = { confirmSignOut = false },
            accept = {
                confirmSignOut = false
                onSignOut()
            },
        )
    }

    if (confirmLeaveGroup) {
        ConfirmDialog(
            title = R.string.leave_group,
            body = stringResource(R.string.leave_group_confirm),
            confirm = R.string.leave_group,
            destructive = true,
            dismiss = { confirmLeaveGroup = false },
            accept = {
                confirmLeaveGroup = false
                onLeaveGroup()
            },
        )
    }
}

@Composable
private fun SettingsValueRow(
    icon: ImageVector,
    title: String,
    value: String,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.primary,
            modifier = Modifier.size(20.dp),
        )
        Text(
            text = title,
            style = MaterialTheme.typography.bodyLarge,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Spacer(Modifier.width(8.dp))
        Text(
            text = value,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 1,
            overflow = TextOverflow.MiddleEllipsis,
            modifier = Modifier.weight(1f),
            textAlign = androidx.compose.ui.text.style.TextAlign.End,
        )
    }
}

@Composable
private fun SettingsSwitchRow(
    icon: ImageVector,
    title: String,
    checked: Boolean,
    enabled: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.primary,
            modifier = Modifier.size(20.dp),
        )
        Text(
            text = title,
            style = MaterialTheme.typography.bodyLarge,
            color = MaterialTheme.colorScheme.onSurface,
            modifier = Modifier.weight(1f),
        )
        Switch(
            checked = checked,
            onCheckedChange = onCheckedChange,
            enabled = enabled,
        )
    }
}
