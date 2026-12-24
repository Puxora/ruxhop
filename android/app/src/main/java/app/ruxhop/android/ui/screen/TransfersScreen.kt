package app.ruxhop.android.ui.screen

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Cancel
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.MoreHoriz
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.SwapHoriz
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ruxhop.android.R
import app.ruxhop.android.core.Device
import app.ruxhop.android.core.Transfer
import app.ruxhop.android.core.TransferTelemetry
import app.ruxhop.android.data.SendProgress
import app.ruxhop.android.ui.CircularIconButton
import app.ruxhop.android.ui.ConfirmDialog
import app.ruxhop.android.ui.DirectionBadge
import app.ruxhop.android.ui.EmptyStateCard
import app.ruxhop.android.ui.GroupedCard
import app.ruxhop.android.ui.InlineTopBar
import app.ruxhop.android.ui.InsetDivider
import app.ruxhop.android.ui.SectionHeader
import app.ruxhop.android.ui.SegmentedControl
import app.ruxhop.android.ui.clockTimeLabel
import app.ruxhop.android.ui.dateClockLabel
import app.ruxhop.android.ui.etaLabel
import app.ruxhop.android.ui.sizeLabel
import app.ruxhop.android.ui.speedLabel
import app.ruxhop.android.ui.theme.RuxHopUi
import kotlinx.coroutines.delay
import java.io.File
import java.util.Calendar

private enum class TransferFilter(val titleRes: Int) {
    All(R.string.filter_all),
    Received(R.string.filter_received),
    Sent(R.string.filter_sent),
}

private enum class DateBucket(val titleRes: Int) {
    Today(R.string.date_today),
    Yesterday(R.string.date_yesterday),
    Earlier(R.string.date_earlier),
}

@Composable
internal fun TransfersScreen(
    jobs: List<Transfer>,
    recent: List<Transfer>,
    devices: List<Device>,
    speeds: Map<String, TransferTelemetry>,
    sendingPeers: Map<String, SendProgress>,
    onCancelPreparation: (String) -> Unit,
    inboxFiles: List<File>,
    resolveLocalFile: (Transfer) -> File?,
    isMediaFile: (File) -> Boolean,
    isImageFile: (File) -> Boolean,
    onCancelJob: (Transfer) -> Unit,
    onRemoveHistory: (String) -> Unit,
    onCopyImage: (File) -> Unit,
    onSaveToGallery: (File) -> Unit,
    onSaveTransferToFiles: (Transfer) -> Unit,
    onSaveFileToFiles: (File) -> Unit,
    onShareTransfer: (Transfer) -> Unit,
    onShareFile: (File) -> Unit,
    onClearHistory: () -> Unit,
) {
    val palette = RuxHopUi.palette
    var filter by rememberSaveable { mutableStateOf(TransferFilter.All) }
    var confirmClear by remember { mutableStateOf(false) }

    fun matchesFilter(job: Transfer): Boolean = when (filter) {
        TransferFilter.All -> true
        TransferFilter.Received -> job.incoming
        TransferFilter.Sent -> !job.incoming
    }

    LaunchedEffect(sendingPeers.keys) {
        if (sendingPeers.isNotEmpty() && filter == TransferFilter.Received) filter = TransferFilter.All
    }
    val preparing = sendingPeers.filter { (peer, progress) ->
        filter != TransferFilter.Received && progress.saved < progress.count &&
            (progress.preparation != null || jobs.none { !it.incoming && it.peer == peer })
    }
    val filteredActive = remember(jobs, filter) { jobs.filter(::matchesFilter) }
    val filteredRecent = remember(recent, filter) { recent.filter(::matchesFilter) }

    val groupedRecent = remember(filteredRecent) {
        val todayCal = Calendar.getInstance()
        val yesterdayCal = Calendar.getInstance().apply { add(Calendar.DAY_OF_YEAR, -1) }
        val buckets = mutableMapOf<DateBucket, MutableList<Transfer>>()
        for (item in filteredRecent) {
            val bucket = if (item.time > 0L) {
                val cal = Calendar.getInstance().apply { timeInMillis = item.time * 1_000L }
                when {
                    sameDay(cal, todayCal) -> DateBucket.Today
                    sameDay(cal, yesterdayCal) -> DateBucket.Yesterday
                    else -> DateBucket.Earlier
                }
            } else {
                DateBucket.Earlier
            }
            buckets.getOrPut(bucket) { mutableListOf() }.add(item)
        }
        DateBucket.entries.mapNotNull { key ->
            val list = buckets[key]
            if (list.isNullOrEmpty()) null else key to list.toList()
        }
    }

    val unmatchedInboxFiles = remember(inboxFiles, recent, filter) {
        if (filter == TransferFilter.Sent) return@remember emptyList()
        val matchedNames = recent.mapNotNull { job ->
            if (job.incoming && job.status == "done") {
                job.path?.let(::File)?.name ?: job.name
            } else {
                null
            }
        }.toSet()
        inboxFiles.filter { it.name !in matchedNames }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.groupedBackground),
    ) {
        InlineTopBar(
            title = stringResource(R.string.tab_transfers),
            trailing = {
                if (recent.isNotEmpty()) {
                    TextButton(onClick = { confirmClear = true }) {
                        Text(
                            text = stringResource(R.string.clear),
                            color = palette.red,
                            fontSize = 15.sp,
                        )
                    }
                }
            },
        )

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(18.dp),
        ) {
            item(key = "filter-bar") {
                SegmentedControl(
                    items = TransferFilter.entries,
                    selected = filter,
                    onSelect = { filter = it },
                    label = { stringResource(it.titleRes) },
                )
            }

            preparing.forEach { (peer, progress) ->
                item(key = "preparing-$peer") {
                    GroupedCard {
                        PreparingTransferRow(progress, devices.find { it.id == peer }?.name) {
                            onCancelPreparation(peer)
                        }
                    }
                }
            }

            if (filteredActive.isNotEmpty()) {
                item(key = "active-section") {
                    Column {
                        SectionHeader(stringResource(R.string.transfer_in_progress))
                        GroupedCard {
                            filteredActive.forEachIndexed { index, job ->
                                if (index > 0) InsetDivider(60.dp)
                                ActiveTransferRow(
                                    job = job,
                                    peerLabel = resolvePeerLabel(job, devices),
                                    telemetry = speeds[job.id],
                                    onCancel = { onCancelJob(job) },
                                )
                            }
                        }
                    }
                }
            }

            groupedRecent.forEach { (bucket, items) ->
                item(key = "recent-${bucket.name}") {
                    Column {
                        SectionHeader(stringResource(bucket.titleRes))
                        GroupedCard {
                            items.forEachIndexed { index, job ->
                                if (index > 0) InsetDivider(60.dp)
                                val localFile = resolveLocalFile(job)
                                SwipeToDeleteHistoryRow(onDelete = { onRemoveHistory(job.id) }) {
                                    RecentTransferRow(
                                        job = job,
                                        bucket = bucket,
                                        peerLabel = resolvePeerLabel(job, devices),
                                        localFile = localFile,
                                        isMedia = localFile?.let(isMediaFile) == true,
                                        isImage = localFile?.let(isImageFile) == true,
                                        onCopyImage = { localFile?.let(onCopyImage) },
                                        onShare = { onShareTransfer(job) },
                                        onSaveGallery = { localFile?.let(onSaveToGallery) },
                                        onSaveFiles = { onSaveTransferToFiles(job) },
                                    )
                                }
                            }
                        }
                    }
                }
            }

            if (unmatchedInboxFiles.isNotEmpty()) {
                item(key = "unmatched-inbox") {
                    Column {
                        SectionHeader(stringResource(R.string.other_inbox_files))
                        GroupedCard {
                            unmatchedInboxFiles.forEachIndexed { index, file ->
                                if (index > 0) InsetDivider(60.dp)
                                StandaloneInboxFileRow(
                                    file = file,
                                    isMedia = isMediaFile(file),
                                    isImage = isImageFile(file),
                                    onCopyImage = { onCopyImage(file) },
                                    onShare = { onShareFile(file) },
                                    onSaveGallery = { onSaveToGallery(file) },
                                    onSaveFiles = { onSaveFileToFiles(file) },
                                )
                            }
                        }
                    }
                }
            }

            if (filteredActive.isEmpty() && groupedRecent.isEmpty() && unmatchedInboxFiles.isEmpty() && preparing.isEmpty()) {
                item(key = "empty-transfers") {
                    GroupedCard {
                        EmptyStateCard(
                            icon = Icons.Rounded.SwapHoriz,
                            title = stringResource(R.string.no_transfers),
                            subtitle = stringResource(R.string.no_transfers_description),
                        )
                    }
                }
            }
        }
    }

    if (confirmClear) {
        ConfirmDialog(
            title = R.string.clear,
            body = stringResource(R.string.clear_history_body),
            confirm = R.string.clear,
            destructive = true,
            dismiss = { confirmClear = false },
            accept = {
                confirmClear = false
                onClearHistory()
            },
        )
    }
}

@Composable
private fun SwipeToDeleteHistoryRow(
    onDelete: () -> Unit,
    content: @Composable () -> Unit,
) {
    val palette = RuxHopUi.palette
    val dismissState = rememberSwipeToDismissBoxState(
        confirmValueChange = { value ->
            if (value == SwipeToDismissBoxValue.EndToStart) {
                onDelete()
                true
            } else {
                false
            }
        },
    )

    SwipeToDismissBox(
        state = dismissState,
        enableDismissFromStartToEnd = false,
        backgroundContent = {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(palette.red)
                    .padding(horizontal = 20.dp),
                contentAlignment = Alignment.CenterEnd,
            ) {
                Icon(
                    imageVector = Icons.Rounded.Delete,
                    contentDescription = stringResource(R.string.delete),
                    tint = Color.White,
                )
            }
        },
    ) {
        Box(modifier = Modifier.background(palette.cardBackground)) {
            content()
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PreparingTransferRow(progress: SendProgress, peer: String?, cancel: () -> Unit) {
    val current = progress.preparation
    val fraction = current?.fraction
    val phase = when {
        current == null -> stringResource(R.string.connecting)
        current.name == null -> stringResource(R.string.reading_file)
        else -> stringResource(R.string.preparing)
    }
    val title = if (current != null && progress.count > 1) {
        stringResource(R.string.preparing_position, phase, current.index, progress.count)
    } else phase

    Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(current?.name ?: title, style = MaterialTheme.typography.bodyMedium,
                    maxLines = 1, overflow = TextOverflow.Ellipsis)
                val details = listOfNotNull(
                    title.takeIf { current?.name != null },
                    peer?.let { stringResource(R.string.to_peer, it) },
                )
                if (details.isNotEmpty()) Text(
                    details.joinToString(" · "), style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis,
                )
            }
            if (current != null) {
                IconButton(onClick = cancel) {
                    Icon(Icons.Rounded.Cancel, contentDescription = stringResource(R.string.stop_transfer))
                }
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (fraction == null) {
                LinearProgressIndicator(modifier = Modifier.weight(1f), strokeCap = StrokeCap.Round)
                if (current != null && current.copied > 0) {
                    Text(sizeLabel(current.copied), style = MaterialTheme.typography.labelSmall)
                }
            } else {
                LinearProgressIndicator(progress = { fraction }, modifier = Modifier.weight(1f), strokeCap = StrokeCap.Round)
                Text(stringResource(R.string.preparation_percent, (fraction * 100).toInt()),
                    style = MaterialTheme.typography.labelSmall)
            }
        }
    }
}

@Composable
private fun ActiveTransferRow(
    job: Transfer,
    peerLabel: String?,
    telemetry: TransferTelemetry?,
    onCancel: () -> Unit,
) {
    val palette = RuxHopUi.palette
    val accent = MaterialTheme.colorScheme.primary
    val fontScale = LocalDensity.current.fontScale
    val processed = job.processed
    val isQueued = job.status == "queued"
    val isDataPhase = job.status == "sending" || job.status == "receiving"
    val showPhase = isQueued || !isDataPhase
    val speedText = if (isDataPhase && telemetry != null) speedLabel(telemetry.bytesPerSec) else null
    val etaText = if (isDataPhase && telemetry != null) etaLabel(telemetry.etaSeconds) else null
    val percent = if (job.size > 0L) ((processed.toDouble() / job.size.toDouble()) * 100.0).toInt().coerceIn(0, 100) else 0

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = if (isQueued) 10.dp else 12.dp),
        verticalArrangement = Arrangement.spacedBy(if (isQueued) 4.dp else 8.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(11.dp),
        ) {
            DirectionBadge(incoming = job.incoming)
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                Text(
                    text = job.name,
                    style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                    color = if (isQueued) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.MiddleEllipsis,
                )
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    if (peerLabel != null) {
                        Text(
                            text = peerLabel,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false),
                        )
                    }
                    if (showPhase) {
                        if (peerLabel != null) {
                            Text("·", style = MaterialTheme.typography.bodySmall, color = palette.tertiaryLabel)
                        }
                        Text(
                            text = statusLabel(job.status),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                        )
                    }
                    if (isQueued && job.size > 0L) {
                        Text("·", style = MaterialTheme.typography.bodySmall, color = palette.tertiaryLabel)
                        Text(
                            text = sizeLabel(job.size),
                            style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                        )
                    }
                }
            }
            IconButton(onClick = onCancel, modifier = Modifier.size(32.dp)) {
                Icon(
                    imageVector = Icons.Rounded.Cancel,
                    contentDescription = stringResource(R.string.stop_transfer),
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.size(20.dp),
                )
            }
        }

        if (!isQueued && job.size > 0L) {
            Column(
                modifier = Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    LinearProgressIndicator(
                        progress = { job.fraction },
                        modifier = Modifier.weight(1f),
                        strokeCap = StrokeCap.Round,
                    )
                    Text(
                        text = "$percent%",
                        style = MaterialTheme.typography.labelSmall.copy(
                            fontWeight = FontWeight.SemiBold,
                            fontFeatureSettings = "tnum",
                        ),
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        textAlign = TextAlign.End,
                        modifier = Modifier.widthIn(min = 34.dp),
                    )
                }

                BoxWithConstraints(modifier = Modifier.fillMaxWidth()) {
                    val allowEta = maxWidth >= 280.dp && fontScale < 1.25f
                    val bytesText = stringResource(
                        R.string.transfer_bytes,
                        sizeLabel(processed),
                        sizeLabel(job.size),
                    )

                    FlowRow(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        if (speedText != null) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(5.dp),
                            ) {
                                Text(
                                    text = speedText,
                                    style = MaterialTheme.typography.bodySmall.copy(
                                        fontWeight = FontWeight.SemiBold,
                                        fontFeatureSettings = "tnum",
                                    ),
                                    color = accent,
                                    maxLines = 1,
                                )
                                if (allowEta && etaText != null) {
                                    Text("·", style = MaterialTheme.typography.bodySmall, color = palette.tertiaryLabel)
                                    Text(
                                        text = etaText,
                                        style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        maxLines = 1,
                                    )
                                }
                            }
                        } else {
                            Spacer(Modifier.widthIn(min = 1.dp))
                        }

                        Text(
                            text = bytesText,
                            style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun RecentTransferRow(
    job: Transfer,
    bucket: DateBucket,
    peerLabel: String?,
    localFile: File?,
    isMedia: Boolean,
    isImage: Boolean,
    onCopyImage: () -> Unit,
    onShare: () -> Unit,
    onSaveGallery: () -> Unit,
    onSaveFiles: () -> Unit,
) {
    val palette = RuxHopUi.palette
    val isDanger = job.status == "failed" || job.status == "denied"
    val isWarning = job.status == "cancelled"
    val isAbnormal = job.status != "done"
    var menuExpanded by remember { mutableStateOf(false) }
    var copiedJustNow by remember { mutableStateOf(false) }

    LaunchedEffect(copiedJustNow) {
        if (!copiedJustNow) return@LaunchedEffect
        delay(1_500)
        copiedJustNow = false
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(11.dp),
    ) {
        DirectionBadge(incoming = job.incoming)

        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = job.name,
                    style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                    color = if (isAbnormal) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.MiddleEllipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (isAbnormal) {
                    val pillTextColor = when {
                        isDanger -> palette.red
                        isWarning -> palette.orange
                        else -> MaterialTheme.colorScheme.onSurfaceVariant
                    }
                    val pillBg = when {
                        isDanger -> palette.red.copy(alpha = 0.12f)
                        isWarning -> palette.orange.copy(alpha = 0.14f)
                        else -> palette.tertiaryFill
                    }
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(pillBg)
                            .padding(horizontal = 7.dp, vertical = 2.dp),
                    ) {
                        Text(
                            text = statusLabel(job.status),
                            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                            color = pillTextColor,
                            maxLines = 1,
                        )
                    }
                }
            }

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp),
            ) {
                if (peerLabel != null) {
                    Text(
                        text = peerLabel,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    Text("·", style = MaterialTheme.typography.bodySmall, color = palette.tertiaryLabel)
                }
                Text(
                    text = sizeLabel(job.size),
                    style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                if (job.time > 0L) {
                    Text("·", style = MaterialTheme.typography.bodySmall, color = palette.tertiaryLabel)
                    Text(
                        text = if (bucket == DateBucket.Earlier) dateClockLabel(job.time) else clockTimeLabel(job.time),
                        style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }

        if (!isAbnormal && localFile != null) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                if (isImage) {
                    CircularIconButton(
                        onClick = {
                            onCopyImage()
                            copiedJustNow = true
                        },
                        size = 30.dp,
                        containerColor = palette.tertiaryFill,
                    ) {
                        Icon(
                            imageVector = if (copiedJustNow) Icons.Rounded.Check else Icons.Rounded.ContentCopy,
                            contentDescription = stringResource(R.string.copy_image),
                            tint = if (copiedJustNow) palette.green else MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(15.dp),
                        )
                    }
                }
                Box {
                    CircularIconButton(
                        onClick = { menuExpanded = true },
                        size = 30.dp,
                        containerColor = palette.tertiaryFill,
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.MoreHoriz,
                            contentDescription = stringResource(R.string.more_actions),
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(17.dp),
                        )
                    }
                    FileActionMenu(
                        expanded = menuExpanded,
                        isMedia = isMedia,
                        onDismiss = { menuExpanded = false },
                        onShare = onShare,
                        onSaveGallery = onSaveGallery,
                        onSaveFiles = onSaveFiles,
                    )
                }
            }
        }
    }
}

@Composable
private fun StandaloneInboxFileRow(
    file: File,
    isMedia: Boolean,
    isImage: Boolean,
    onCopyImage: () -> Unit,
    onShare: () -> Unit,
    onSaveGallery: () -> Unit,
    onSaveFiles: () -> Unit,
) {
    val palette = RuxHopUi.palette
    var menuExpanded by remember { mutableStateOf(false) }
    var copiedJustNow by remember { mutableStateOf(false) }

    LaunchedEffect(copiedJustNow) {
        if (!copiedJustNow) return@LaunchedEffect
        delay(1_500)
        copiedJustNow = false
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(11.dp),
    ) {
        DirectionBadge(incoming = true)
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            Text(
                text = file.name,
                style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                color = MaterialTheme.colorScheme.onSurface,
                maxLines = 1,
                overflow = TextOverflow.MiddleEllipsis,
            )
            Text(
                text = sizeLabel(file.length()),
                style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            if (isImage) {
                CircularIconButton(
                    onClick = {
                        onCopyImage()
                        copiedJustNow = true
                    },
                    size = 30.dp,
                    containerColor = palette.tertiaryFill,
                ) {
                    Icon(
                        imageVector = if (copiedJustNow) Icons.Rounded.Check else Icons.Rounded.ContentCopy,
                        contentDescription = stringResource(R.string.copy_image),
                        tint = if (copiedJustNow) palette.green else MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(15.dp),
                    )
                }
            }
            Box {
                CircularIconButton(
                    onClick = { menuExpanded = true },
                    size = 30.dp,
                    containerColor = palette.tertiaryFill,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.MoreHoriz,
                        contentDescription = stringResource(R.string.more_actions),
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(17.dp),
                    )
                }
                FileActionMenu(
                    expanded = menuExpanded,
                    isMedia = isMedia,
                    onDismiss = { menuExpanded = false },
                    onShare = onShare,
                    onSaveGallery = onSaveGallery,
                    onSaveFiles = onSaveFiles,
                )
            }
        }
    }
}

@Composable
private fun FileActionMenu(
    expanded: Boolean,
    isMedia: Boolean,
    onDismiss: () -> Unit,
    onShare: () -> Unit,
    onSaveGallery: () -> Unit,
    onSaveFiles: () -> Unit,
) {
    DropdownMenu(expanded = expanded, onDismissRequest = onDismiss) {
        DropdownMenuItem(
            text = { Text(stringResource(R.string.share)) },
            leadingIcon = { Icon(Icons.Rounded.Share, contentDescription = null) },
            onClick = {
                onDismiss()
                onShare()
            },
        )
        if (isMedia) {
            DropdownMenuItem(
                text = { Text(stringResource(R.string.save_photos)) },
                leadingIcon = { Icon(Icons.Rounded.PhotoLibrary, contentDescription = null) },
                onClick = {
                    onDismiss()
                    onSaveGallery()
                },
            )
        }
        DropdownMenuItem(
            text = { Text(stringResource(R.string.save_file)) },
            leadingIcon = { Icon(Icons.Rounded.Folder, contentDescription = null) },
            onClick = {
                onDismiss()
                onSaveFiles()
            },
        )
    }
}

@Composable
private fun resolvePeerLabel(job: Transfer, devices: List<Device>): String? {
    val live = job.peer?.let { peerId -> devices.firstOrNull { it.id == peerId }?.name }
        ?.takeIf { it.isNotBlank() }
    val name = live ?: job.peerName?.takeIf { it.isNotBlank() } ?: return null
    return stringResource(if (job.incoming) R.string.from_peer else R.string.to_peer, name)
}

@Composable
private fun statusLabel(status: String): String = stringResource(
    when (status) {
        "failed" -> R.string.transfer_failed
        "denied" -> R.string.status_denied
        "cancelled" -> R.string.cancelled
        "done" -> R.string.done
        "sending" -> R.string.status_sending
        "receiving" -> R.string.status_receiving
        "hashing" -> R.string.status_hashing
        "connecting" -> R.string.connecting
        "packing" -> R.string.preparing
        "verifying" -> R.string.status_verifying
        "waiting" -> R.string.status_waiting
        else -> R.string.transfer_failed
    },
)

private fun sameDay(a: Calendar, b: Calendar): Boolean =
    a.get(Calendar.YEAR) == b.get(Calendar.YEAR) && a.get(Calendar.DAY_OF_YEAR) == b.get(Calendar.DAY_OF_YEAR)
