package app.ruxhop.android.ui.screen

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Cancel
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.CloudOff
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.Devices
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import app.ruxhop.android.R
import app.ruxhop.android.core.Center
import app.ruxhop.android.core.Device
import app.ruxhop.android.core.DeviceState
import app.ruxhop.android.core.shortDeviceId
import app.ruxhop.android.ui.ConfirmDialog
import app.ruxhop.android.ui.DeviceRowView
import app.ruxhop.android.ui.EmptyStateCard
import app.ruxhop.android.ui.GroupedCard
import app.ruxhop.android.ui.InlineTopBar
import app.ruxhop.android.ui.InsetDivider
import app.ruxhop.android.ui.LocalDeviceRow
import app.ruxhop.android.ui.SectionHeader
import app.ruxhop.android.ui.SegmentedControl
import app.ruxhop.android.ui.clockTimeLabel
import app.ruxhop.android.ui.deviceConnectionLabel
import app.ruxhop.android.ui.resolveRouteLabelRes
import app.ruxhop.android.ui.sizeLabel
import app.ruxhop.android.data.SendProgress
import app.ruxhop.android.ui.theme.RuxHopUi
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.util.Locale

private enum class DeviceFilterMode(val titleRes: Int) {
    All(R.string.filter_all),
    Online(R.string.device_filter_online),
}

private fun compactDeviceText(value: String): String =
    value.lowercase(Locale.ROOT).filter { !it.isWhitespace() && it != '-' }

private fun matchesDeviceQuery(device: Device, rawQuery: String): Boolean {
    val q = rawQuery.trim().lowercase(Locale.ROOT)
    if (q.isEmpty()) return true
    if (device.name.lowercase(Locale.ROOT).contains(q) || device.id.lowercase(Locale.ROOT).contains(q)) {
        return true
    }
    val compactQ = compactDeviceText(q)
    if (compactQ.isEmpty()) return true
    return compactDeviceText(device.name).contains(compactQ) || compactDeviceText(device.id).contains(compactQ)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun DevicesScreen(
    state: DeviceState,
    sendingPeers: Map<String, SendProgress>,
    showOfflineDevices: Boolean,
    onToggleShowOffline: (Boolean) -> Unit,
    onManualRefresh: suspend () -> Unit,
    onGoHome: () -> Unit,
    onGoTransfers: () -> Unit,
    onSendMedia: (Device) -> Unit,
    onSendFiles: (Device) -> Unit,
    onOpenDetails: (Device) -> Unit,
    onReorderDevice: (fromIndex: Int, toIndex: Int) -> Unit,
) {
    val palette = RuxHopUi.palette
    val haptic = LocalHapticFeedback.current
    val keyboard = LocalSoftwareKeyboardController.current
    val scope = rememberCoroutineScope()
    var isRefreshing by remember { mutableStateOf(false) }
    var sendTarget by remember { mutableStateOf<Device?>(null) }
    var searchOpen by rememberSaveable { mutableStateOf(false) }
    var searchQuery by rememberSaveable { mutableStateOf("") }
    var filterMode by rememberSaveable { mutableStateOf(DeviceFilterMode.All) }
    val searchFocusRequester = remember { FocusRequester() }

    val orderedDevices = state.devices
    val hasActiveFilter = filterMode != DeviceFilterMode.All || searchQuery.trim().isNotEmpty()
    val filteredDevices = remember(orderedDevices, searchQuery, filterMode) {
        orderedDevices.filter { device ->
            if (filterMode == DeviceFilterMode.Online && !device.hasPresence && device.link == null) {
                return@filter false
            }
            matchesDeviceQuery(device, searchQuery)
        }
    }
    val currentDevices by rememberUpdatedState(orderedDevices)
    val allowReorder by rememberUpdatedState(!hasActiveFilter)
    var draggingId by remember { mutableStateOf<String?>(null) }
    var dragOffsetY by remember { mutableFloatStateOf(0f) }
    val rowHeights = remember { mutableStateMapOf<String, Int>() }

    LaunchedEffect(searchOpen) {
        if (!searchOpen) {
            searchQuery = ""
            filterMode = DeviceFilterMode.All
            keyboard?.hide()
        }
    }

    LaunchedEffect(orderedDevices.isEmpty()) {
        if (orderedDevices.isEmpty()) {
            searchOpen = false
            searchQuery = ""
            filterMode = DeviceFilterMode.All
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.groupedBackground),
    ) {
        InlineTopBar(
            title = stringResource(R.string.tab_devices),
            trailing = {
                if (orderedDevices.isNotEmpty()) {
                    IconButton(onClick = { searchOpen = !searchOpen }) {
                        Icon(
                            imageVector = if (searchOpen) Icons.Rounded.Cancel else Icons.Rounded.Search,
                            contentDescription = stringResource(R.string.device_search),
                            tint = MaterialTheme.colorScheme.primary,
                        )
                    }
                }
                IconButton(onClick = onGoHome) {
                    Icon(
                        imageVector = Icons.Rounded.Add,
                        contentDescription = stringResource(R.string.invite_device),
                        tint = MaterialTheme.colorScheme.primary,
                    )
                }
            },
        )

        AnimatedVisibility(visible = searchOpen && orderedDevices.isNotEmpty()) {
            LaunchedEffect(Unit) {
                runCatching { searchFocusRequester.requestFocus() }
            }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 16.dp, end = 16.dp, top = 10.dp),
            ) {
                GroupedCard {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 11.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Search,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(18.dp),
                        )
                        BasicTextField(
                            value = searchQuery,
                            onValueChange = { searchQuery = it },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                            keyboardActions = KeyboardActions(
                                onSearch = {
                                    keyboard?.hide()
                                    if (filteredDevices.size == 1) {
                                        val sole = filteredDevices.first()
                                        if (sole.id in sendingPeers) onGoTransfers() else sendTarget = sole
                                    }
                                },
                            ),
                            textStyle = MaterialTheme.typography.bodyMedium.copy(
                                color = MaterialTheme.colorScheme.onSurface,
                            ),
                            cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                            modifier = Modifier
                                .weight(1f)
                                .focusRequester(searchFocusRequester),
                            decorationBox = { inner ->
                                Box(contentAlignment = Alignment.CenterStart) {
                                    if (searchQuery.isEmpty()) {
                                        Text(
                                            text = stringResource(R.string.device_search_placeholder),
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
                        if (searchQuery.isNotEmpty()) {
                            IconButton(
                                onClick = { searchQuery = "" },
                                modifier = Modifier.size(22.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Cancel,
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.size(16.dp),
                                )
                            }
                        }
                    }
                    InsetDivider(16.dp)
                    Box(modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
                        SegmentedControl(
                            items = DeviceFilterMode.entries,
                            selected = filterMode,
                            label = { stringResource(it.titleRes) },
                            onSelect = { filterMode = it },
                        )
                    }
                }
            }
        }

        PullToRefreshBox(
            isRefreshing = isRefreshing,
            onRefresh = {
                if (!isRefreshing) {
                    isRefreshing = true
                    scope.launch {
                        try {
                            onManualRefresh()
                        } finally {
                            isRefreshing = false
                        }
                    }
                }
            },
            modifier = Modifier.fillMaxSize(),
        ) {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(horizontal = 16.dp, vertical = 16.dp),
                verticalArrangement = Arrangement.spacedBy(20.dp),
            ) {
                // Local device section (hidden while filtering to keep target devices front and center)
                if ((!hasActiveFilter && state.me != null) || state.center?.disconnected == true) {
                    item(key = "local-section") {
                        val statusText = stringResource(
                            R.string.local_status_line,
                            stringResource(R.string.online_now),
                            stringResource(if (state.internet) R.string.lan_and_internet else R.string.lan_only),
                        )
                        GroupedCard {
                            if (!hasActiveFilter) {
                                state.me?.let { name ->
                                    LocalDeviceRow(name = name, statusText = statusText)
                                }
                            }
                            if (state.center?.disconnected == true) {
                                if (!hasActiveFilter && state.me != null) InsetDivider(16.dp)
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 16.dp, vertical = 10.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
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
                    }
                }

                if (state.devices.isEmpty()) {
                    item(key = "empty-devices") {
                        GroupedCard {
                            EmptyStateCard(
                                icon = Icons.Rounded.Devices,
                                title = stringResource(R.string.no_devices),
                                actionTitle = stringResource(R.string.invite_device),
                                actionIcon = Icons.Rounded.Add,
                                onAction = onGoHome,
                            )
                        }
                    }
                } else if (filteredDevices.isEmpty()) {
                    item(key = "devices-no-match") {
                        GroupedCard {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 24.dp, vertical = 28.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Text(
                                    text = stringResource(R.string.device_no_match),
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                                if (hasActiveFilter) {
                                    TextButton(onClick = {
                                        searchQuery = ""
                                        filterMode = DeviceFilterMode.All
                                    }) {
                                        Text(text = stringResource(R.string.device_clear_search))
                                    }
                                }
                            }
                        }
                    }
                } else {
                    item(key = "devices-section") {
                        Column {
                            SectionHeader(
                                text = stringResource(R.string.section_count_header, stringResource(R.string.tab_devices), filteredDevices.size),
                            )
                            GroupedCard {
                                filteredDevices.forEachIndexed { index, device ->
                                    if (index > 0) InsetDivider(66.dp)
                                    val isDragging = draggingId == device.id
                                    Box(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .zIndex(if (isDragging) 2f else 0f)
                                            .onSizeChanged { rowHeights[device.id] = it.height }
                                            .graphicsLayer {
                                                if (isDragging) {
                                                    translationY = dragOffsetY
                                                    scaleX = 1.015f
                                                    scaleY = 1.015f
                                                    shadowElevation = 10f
                                                }
                                            }
                                            .background(if (isDragging) palette.cardBackground else androidx.compose.ui.graphics.Color.Transparent)
                                            .pointerInput(device.id) {
                                                detectDragGesturesAfterLongPress(
                                                    onDragStart = {
                                                        if (allowReorder && currentDevices.size > 1) {
                                                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                                            draggingId = device.id
                                                            dragOffsetY = 0f
                                                        }
                                                    },
                                                    onDrag = { change, dragAmount ->
                                                        if (!allowReorder || draggingId != device.id) return@detectDragGesturesAfterLongPress
                                                        change.consume()
                                                        dragOffsetY += dragAmount.y
                                                        val list = currentDevices
                                                        val cur = list.indexOfFirst { it.id == device.id }
                                                        if (cur < 0) return@detectDragGesturesAfterLongPress
                                                        val rowH = (rowHeights[device.id] ?: 160).coerceAtLeast(80)
                                                        if (dragOffsetY > rowH * 0.55f && cur < list.lastIndex) {
                                                            val nextH = (rowHeights[list[cur + 1].id] ?: rowH).coerceAtLeast(80)
                                                            onReorderDevice(cur, cur + 1)
                                                            dragOffsetY -= nextH
                                                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                        } else if (dragOffsetY < -rowH * 0.55f && cur > 0) {
                                                            val prevH = (rowHeights[list[cur - 1].id] ?: rowH).coerceAtLeast(80)
                                                            onReorderDevice(cur, cur - 1)
                                                            dragOffsetY += prevH
                                                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                        }
                                                    },
                                                    onDragEnd = {
                                                        draggingId = null
                                                        dragOffsetY = 0f
                                                    },
                                                    onDragCancel = {
                                                        draggingId = null
                                                        dragOffsetY = 0f
                                                    },
                                                )
                                            },
                                    ) {
                                        DeviceActionRow(
                                            device = device,
                                            center = state.center,
                                            progress = sendingPeers[device.id],
                                            onTap = {
                                                if (draggingId != null) return@DeviceActionRow
                                                if (device.id in sendingPeers) onGoTransfers() else sendTarget = device
                                            },
                                            onInfo = { onOpenDetails(device) },
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    sendTarget?.let { target ->
        val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
        ModalBottomSheet(
            onDismissRequest = { sendTarget = null },
            sheetState = sheetState,
            containerColor = palette.groupedBackground,
            dragHandle = null,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                GroupedCard(cornerRadius = 14.dp) {
                    Text(
                        text = stringResource(R.string.send_options, target.name),
                        style = MaterialTheme.typography.labelLarge,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        textAlign = TextAlign.Center,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 12.dp),
                    )
                    InsetDivider(0.dp)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                sendTarget = null
                                onSendMedia(target)
                            }
                            .padding(horizontal = 16.dp, vertical = 15.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.PhotoLibrary,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.size(20.dp),
                        )
                        Text(
                            text = stringResource(R.string.send_photos),
                            style = MaterialTheme.typography.bodyLarge,
                            color = MaterialTheme.colorScheme.onSurface,
                        )
                    }
                    InsetDivider(0.dp)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                sendTarget = null
                                onSendFiles(target)
                            }
                            .padding(horizontal = 16.dp, vertical = 15.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Description,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.size(20.dp),
                        )
                        Text(
                            text = stringResource(R.string.send_files),
                            style = MaterialTheme.typography.bodyLarge,
                            color = MaterialTheme.colorScheme.onSurface,
                        )
                    }
                    InsetDivider(0.dp)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                sendTarget = null
                                onOpenDetails(target)
                            }
                            .padding(horizontal = 16.dp, vertical = 15.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.Info,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.size(20.dp),
                        )
                        Text(
                            text = stringResource(R.string.device_info),
                            style = MaterialTheme.typography.bodyLarge,
                            color = MaterialTheme.colorScheme.onSurface,
                        )
                    }
                }

                GroupedCard(cornerRadius = 14.dp) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { sendTarget = null }
                            .padding(vertical = 15.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = stringResource(R.string.cancel),
                            style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                            color = MaterialTheme.colorScheme.primary,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun DeviceActionRow(
    device: Device,
    center: Center?,
    progress: SendProgress?,
    onTap: () -> Unit,
    onInfo: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onTap)
            .padding(start = 16.dp, end = 8.dp, top = 11.dp, bottom = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(modifier = Modifier.weight(1f)) {
            val activity = when {
                progress == null -> null
                progress.count == 1 -> stringResource(R.string.status_sending)
                else -> stringResource(R.string.sent_count, progress.saved, progress.count)
            }
            DeviceRowView(device = device, center = center, activity = activity)
        }
        IconButton(
            onClick = onInfo,
            modifier = Modifier.size(36.dp),
        ) {
            Icon(
                imageVector = Icons.Outlined.Info,
                contentDescription = stringResource(R.string.device_info),
                tint = MaterialTheme.colorScheme.primary,
                modifier = Modifier.size(20.dp),
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun DeviceDetailSheet(
    device: Device,
    state: DeviceState,
    busy: Boolean,
    onCopyId: (String) -> Unit,
    onSave: (device: Device, newName: String, auto: Boolean) -> Unit,
    onRemove: (Device) -> Unit,
    dismiss: () -> Unit,
) {
    val palette = RuxHopUi.palette
    val liveDevice = state.devices.firstOrNull { it.id == device.id } ?: device
    val canEdit = device.kind != "web" || state.center != null
    val canRemove = state.owner == state.id || state.center != null

    var alias by rememberSaveable(device.id) { mutableStateOf(device.name) }
    var auto by rememberSaveable(device.id) { mutableStateOf(device.auto) }
    var copiedId by remember { mutableStateOf(false) }
    var confirmRemove by remember { mutableStateOf(false) }

    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)

    LaunchedEffect(copiedId) {
        if (!copiedId) return@LaunchedEffect
        delay(1_800)
        copiedId = false
    }

    ModalBottomSheet(
        onDismissRequest = dismiss,
        sheetState = sheetState,
        containerColor = palette.groupedBackground,
        dragHandle = null,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding(),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(52.dp)
                    .padding(horizontal = 8.dp),
            ) {
                TextButton(
                    onClick = dismiss,
                    modifier = Modifier.align(Alignment.CenterStart),
                ) {
                    Text(stringResource(R.string.close), fontSize = 16.sp)
                }
                Text(
                    text = liveDevice.name,
                    style = MaterialTheme.typography.titleMedium.copy(
                        fontSize = 17.sp,
                        fontWeight = FontWeight.SemiBold,
                    ),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier
                        .align(Alignment.Center)
                        .padding(horizontal = 72.dp),
                )
                if (canEdit) {
                    TextButton(
                        onClick = {
                            onSave(device, alias.trim(), auto)
                            dismiss()
                        },
                        enabled = !busy && alias.trim().isNotEmpty(),
                        modifier = Modifier.align(Alignment.CenterEnd),
                    ) {
                        Text(
                            text = stringResource(R.string.save),
                            fontSize = 16.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            }
            InsetDivider(0.dp)

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp, vertical = 18.dp),
                verticalArrangement = Arrangement.spacedBy(20.dp),
            ) {
                // Device Info card
                Column {
                    SectionHeader(stringResource(R.string.device_info))
                    GroupedCard {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    onCopyId(device.id)
                                    copiedId = true
                                }
                                .padding(horizontal = 16.dp, vertical = 13.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Text(
                                text = stringResource(R.string.device_id),
                                style = MaterialTheme.typography.bodyLarge,
                                color = MaterialTheme.colorScheme.onSurface,
                                modifier = Modifier.weight(1f),
                            )
                            Text(
                                text = shortDeviceId(device.id),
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
                    }
                }

                // Connection Info card
                Column {
                    SectionHeader(stringResource(R.string.connection_info))
                    GroupedCard {
                        Text(
                            text = deviceConnectionLabel(liveDevice, state.center),
                            style = MaterialTheme.typography.bodyLarge,
                            color = MaterialTheme.colorScheme.onSurface,
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 13.dp),
                        )
                        liveDevice.link?.let { link ->
                            link.loss?.let { loss ->
                                InsetDivider(16.dp)
                                LabeledDetailRow(
                                    label = stringResource(R.string.packet_loss),
                                    value = String.format(Locale.getDefault(), "%.2f%%", loss),
                                )
                            }
                            link.relay?.let { relay ->
                                InsetDivider(16.dp)
                                Text(
                                    text = relay,
                                    style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 11.dp),
                                )
                            }
                            InsetDivider(16.dp)
                            LabeledDetailRow(
                                label = stringResource(R.string.direct_traffic),
                                value = stringResource(R.string.traffic_format, sizeLabel(link.directTx), sizeLabel(link.directRx)),
                            )
                            InsetDivider(16.dp)
                            LabeledDetailRow(
                                label = stringResource(R.string.relay_traffic),
                                value = stringResource(R.string.traffic_format, sizeLabel(link.relayTx), sizeLabel(link.relayRx)),
                            )
                            if (link.label == "direct") {
                                val negotiated = link.switched && link.traversal && !link.partial
                                val noteRes = when {
                                    negotiated -> R.string.traversal_direct
                                    link.switched -> R.string.relay_to_direct
                                    else -> R.string.direct_observed
                                }
                                InsetDivider(16.dp)
                                Text(
                                    text = stringResource(noteRes),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 11.dp),
                                )
                            }
                            if (link.partial) {
                                InsetDivider(16.dp)
                                Text(
                                    text = stringResource(R.string.partial_traffic_note),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 11.dp),
                                )
                            }
                            link.changes.forEach { change ->
                                InsetDivider(16.dp)
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 16.dp, vertical = 10.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                ) {
                                    Text(
                                        text = stringResource(resolveRouteLabelRes(change.label, state.center)),
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                    Text(
                                        text = clockTimeLabel(change.at),
                                        style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                            }
                        }
                    }
                }

                // Device Settings card
                if (canEdit) {
                    Column {
                        SectionHeader(stringResource(R.string.device_settings))
                        GroupedCard {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp, vertical = 13.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Text(
                                    text = stringResource(R.string.alias),
                                    style = MaterialTheme.typography.bodyLarge,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                                BasicTextField(
                                    value = alias,
                                    onValueChange = { alias = it },
                                    singleLine = true,
                                    textStyle = MaterialTheme.typography.bodyLarge.copy(
                                        color = MaterialTheme.colorScheme.onSurface,
                                    ),
                                    cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                                    modifier = Modifier.weight(1f),
                                )
                            }
                            if (device.kind != "web" && !state.isAutoReceiveAll) {
                                InsetDivider(16.dp)
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 16.dp, vertical = 8.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        text = stringResource(R.string.auto_receive),
                                        style = MaterialTheme.typography.bodyLarge,
                                        color = MaterialTheme.colorScheme.onSurface,
                                        modifier = Modifier.weight(1f),
                                    )
                                    Switch(
                                        checked = auto,
                                        onCheckedChange = { auto = it },
                                    )
                                }
                            }
                        }
                    }
                }

                if (canRemove) {
                    GroupedCard {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { confirmRemove = true }
                                .padding(horizontal = 16.dp, vertical = 14.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = stringResource(R.string.remove_device),
                                style = MaterialTheme.typography.bodyLarge,
                                color = palette.red,
                            )
                        }
                    }
                }
            }
        }
    }

    if (confirmRemove) {
        ConfirmDialog(
            title = R.string.remove_device,
            body = stringResource(R.string.remove_device_body, device.name),
            confirm = R.string.remove,
            destructive = true,
            dismiss = { confirmRemove = false },
            accept = {
                confirmRemove = false
                onRemove(device)
                dismiss()
            },
        )
    }
}

@Composable
private fun LabeledDetailRow(label: String, value: String) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.bodyLarge,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Text(
            text = value,
            style = MaterialTheme.typography.bodyMedium.copy(fontFeatureSettings = "tnum"),
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
