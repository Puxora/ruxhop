package app.ruxhop.android.ui.screen

import android.graphics.Bitmap
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Cancel
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.ContentPaste
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Photo
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import app.ruxhop.android.R
import app.ruxhop.android.core.Clip
import app.ruxhop.android.ui.CircularIconButton
import app.ruxhop.android.ui.ConfirmDialog
import app.ruxhop.android.ui.EmptyStateCard
import app.ruxhop.android.ui.GroupedCard
import app.ruxhop.android.ui.InlineTopBar
import app.ruxhop.android.ui.InsetDivider
import app.ruxhop.android.ui.SegmentedControl
import app.ruxhop.android.ui.SmallSpinner
import app.ruxhop.android.ui.clockTimeLabel
import app.ruxhop.android.ui.sizeLabel
import app.ruxhop.android.ui.theme.RuxHopUi
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private enum class ClipboardFilter(val titleRes: Int) {
    All(R.string.filter_all),
    Text(R.string.clipboard_filter_text),
    Image(R.string.clipboard_filter_image),
}

private data class ClipboardPreview(
    val id: String,
    val png: ByteArray,
    val bitmap: Bitmap,
)

@Composable
internal fun ClipboardScreen(
    clips: List<Clip>,
    thumbnails: Map<String, Bitmap>,
    loadingThumbs: Set<String>,
    onSendText: (String) -> Unit,
    onPickImage: () -> Unit,
    onLoadThumbnail: (Clip) -> Unit,
    onLoadPreview: suspend (Clip) -> Pair<ByteArray, Bitmap>?,
    onSavePreviewToGallery: (ByteArray) -> Unit,
    onCopy: (Clip, () -> Unit) -> Unit,
    onRemoveClip: (String) -> Unit,
    onClearAll: () -> Unit,
) {
    val palette = RuxHopUi.palette
    val scope = rememberCoroutineScope()

    var text by rememberSaveable { mutableStateOf("") }
    var searchOpen by rememberSaveable { mutableStateOf(false) }
    var searchQuery by rememberSaveable { mutableStateOf("") }
    var filterKind by rememberSaveable { mutableStateOf(ClipboardFilter.All) }
    var confirmClear by remember { mutableStateOf(false) }
    var copiedId by remember { mutableStateOf<String?>(null) }
    var expandedIds by remember { mutableStateOf(emptySet<String>()) }
    var previewImage by remember { mutableStateOf<ClipboardPreview?>(null) }
    var loadingPreview by remember { mutableStateOf(false) }

    val fromSelfLabel = stringResource(R.string.from_self)
    val filteredClips = remember(clips, searchQuery, filterKind, fromSelfLabel) {
        val q = searchQuery.trim().lowercase()
        clips.filter { item ->
            if (filterKind == ClipboardFilter.Text && item.isImage) return@filter false
            if (filterKind == ClipboardFilter.Image && !item.isImage) return@filter false
            if (q.isEmpty()) return@filter true
            val source = (if (item.incoming) item.peerName.orEmpty() else fromSelfLabel).lowercase()
            val body = item.text.orEmpty().lowercase()
            source.contains(q) || body.contains(q)
        }
    }
    val hasActiveFilter = filterKind != ClipboardFilter.All || searchQuery.trim().isNotEmpty()
    val canSendText = text.trim().isNotEmpty()

    LaunchedEffect(copiedId) {
        if (copiedId == null) return@LaunchedEffect
        delay(1_500L)
        copiedId = null
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.groupedBackground),
    ) {
        InlineTopBar(
            title = stringResource(R.string.tab_clipboard),
            trailing = {
                if (clips.isNotEmpty()) {
                    IconButton(onClick = {
                        searchOpen = !searchOpen
                        if (!searchOpen) {
                            searchQuery = ""
                            filterKind = ClipboardFilter.All
                        }
                    }) {
                        Icon(
                            imageVector = if (searchOpen) Icons.Rounded.Cancel else Icons.Rounded.Search,
                            contentDescription = stringResource(R.string.clipboard_search),
                            tint = MaterialTheme.colorScheme.primary,
                        )
                    }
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
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            // Composer card
            item(key = "composer") {
                GroupedCard {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 12.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        BasicTextField(
                            value = text,
                            onValueChange = { text = it },
                            maxLines = 4,
                            textStyle = MaterialTheme.typography.bodyLarge.copy(
                                color = MaterialTheme.colorScheme.onSurface,
                            ),
                            cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                            modifier = Modifier
                                .fillMaxWidth()
                                .defaultMinSize(minHeight = 32.dp),
                            decorationBox = { inner ->
                                Box(contentAlignment = Alignment.TopStart) {
                                    if (text.isEmpty()) {
                                        Text(
                                            text = stringResource(R.string.clip_input),
                                            style = MaterialTheme.typography.bodyLarge,
                                            color = palette.tertiaryLabel,
                                        )
                                    }
                                    inner()
                                }
                            },
                        )

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Row(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(8.dp))
                                    .clickable(onClick = onPickImage)
                                    .padding(vertical = 4.dp, horizontal = 2.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.PhotoLibrary,
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.primary,
                                    modifier = Modifier.size(18.dp),
                                )
                                Text(
                                    text = stringResource(R.string.select_picture),
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.primary,
                                )
                            }

                            Spacer(Modifier.weight(1f))

                            Surface(
                                onClick = {
                                    val value = text
                                    text = ""
                                    onSendText(value)
                                },
                                enabled = canSendText,
                                shape = CircleShape,
                                color = if (canSendText) MaterialTheme.colorScheme.primary else palette.tertiaryFill,
                            ) {
                                Text(
                                    text = stringResource(R.string.send),
                                    style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold),
                                    color = if (canSendText) Color.White else MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 7.dp),
                                )
                            }
                        }
                    }
                }
            }

            if (loadingPreview) {
                item(key = "preview-loading") {
                    GroupedCard {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            SmallSpinner()
                            Text(
                                text = stringResource(R.string.loading),
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
            }

            // Collapsible Search + Segmented Filter card
            item(key = "search-filter") {
                AnimatedVisibility(visible = searchOpen && clips.isNotEmpty()) {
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
                                textStyle = MaterialTheme.typography.bodyMedium.copy(
                                    color = MaterialTheme.colorScheme.onSurface,
                                ),
                                cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                                modifier = Modifier.weight(1f),
                                decorationBox = { inner ->
                                    Box(contentAlignment = Alignment.CenterStart) {
                                        if (searchQuery.isEmpty()) {
                                            Text(
                                                text = stringResource(R.string.clipboard_search_placeholder),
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
                                items = ClipboardFilter.entries,
                                selected = filterKind,
                                onSelect = { filterKind = it },
                                label = { stringResource(it.titleRes) },
                            )
                        }
                    }
                }
            }

            // Clipboard feed
            if (clips.isEmpty()) {
                item(key = "empty-clips") {
                    GroupedCard {
                        EmptyStateCard(
                            icon = Icons.Rounded.ContentPaste,
                            title = stringResource(R.string.no_clips),
                            subtitle = stringResource(R.string.no_clips_description),
                        )
                    }
                }
            } else if (filteredClips.isEmpty()) {
                item(key = "no-match") {
                    GroupedCard {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 22.dp, horizontal = 16.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text(
                                text = stringResource(R.string.clipboard_no_match),
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            if (hasActiveFilter) {
                                TextButton(onClick = {
                                    searchQuery = ""
                                    filterKind = ClipboardFilter.All
                                }) {
                                    Text(stringResource(R.string.clipboard_clear_search))
                                }
                            }
                        }
                    }
                }
            } else {
                item(key = "clips-feed") {
                    GroupedCard {
                        filteredClips.forEachIndexed { index, clip ->
                            if (index > 0) InsetDivider(16.dp)
                            SwipeToDeleteRow(onDelete = { onRemoveClip(clip.id) }) {
                                ClipRowItem(
                                    clip = clip,
                                    thumbnail = thumbnails[clip.id],
                                    isThumbLoading = clip.id in loadingThumbs,
                                    isCopied = copiedId == clip.id,
                                    isExpanded = clip.id in expandedIds,
                                    onLoadThumbnail = { onLoadThumbnail(clip) },
                                    onToggleExpand = {
                                        expandedIds = if (clip.id in expandedIds) {
                                            expandedIds - clip.id
                                        } else {
                                            expandedIds + clip.id
                                        }
                                    },
                                    onPreview = {
                                        if (!loadingPreview) {
                                            loadingPreview = true
                                            scope.launch {
                                                try {
                                                    val loaded = onLoadPreview(clip)
                                                    if (loaded != null) {
                                                        previewImage = ClipboardPreview(
                                                            id = clip.id,
                                                            png = loaded.first,
                                                            bitmap = loaded.second,
                                                        )
                                                    }
                                                } finally {
                                                    loadingPreview = false
                                                }
                                            }
                                        }
                                    },
                                    onCopy = {
                                        onCopy(clip) { copiedId = clip.id }
                                    },
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    if (confirmClear) {
        ConfirmDialog(
            title = R.string.clear_clipboard,
            body = stringResource(R.string.clear_clipboard_confirm),
            confirm = R.string.clear_clipboard,
            destructive = true,
            dismiss = { confirmClear = false },
            accept = {
                confirmClear = false
                onClearAll()
            },
        )
    }

    previewImage?.let { preview ->
        ClipboardImageViewerDialog(
            bitmap = preview.bitmap,
            onDismiss = { previewImage = null },
            onSaveToGallery = {
                val png = preview.png
                previewImage = null
                onSavePreviewToGallery(png)
            },
        )
    }
}

@Composable
private fun SwipeToDeleteRow(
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

@Composable
private fun ClipRowItem(
    clip: Clip,
    thumbnail: Bitmap?,
    isThumbLoading: Boolean,
    isCopied: Boolean,
    isExpanded: Boolean,
    onLoadThumbnail: () -> Unit,
    onToggleExpand: () -> Unit,
    onPreview: () -> Unit,
    onCopy: () -> Unit,
) {
    val palette = RuxHopUi.palette
    val sourceLabel = if (clip.incoming) {
        clip.peerName?.takeIf { it.isNotBlank() } ?: stringResource(R.string.received)
    } else {
        stringResource(R.string.from_self)
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(
                        if (clip.incoming) MaterialTheme.colorScheme.primary
                        else MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.6f),
                    ),
            )
            Text(
                text = sourceLabel,
                style = MaterialTheme.typography.bodySmall.copy(fontWeight = FontWeight.Medium),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            if (clip.time > 0L) {
                Text("·", style = MaterialTheme.typography.bodySmall, color = palette.tertiaryLabel)
                Text(
                    text = clockTimeLabel(clip.time),
                    style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            if (clip.isImage && clip.size > 0L) {
                Text("·", style = MaterialTheme.typography.bodySmall, color = palette.tertiaryLabel)
                Text(
                    text = sizeLabel(clip.size),
                    style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Spacer(Modifier.weight(1f))
            CircularIconButton(
                onClick = onCopy,
                size = 32.dp,
                containerColor = palette.tertiaryFill,
            ) {
                Icon(
                    imageVector = if (isCopied) Icons.Rounded.Check else Icons.Rounded.ContentCopy,
                    contentDescription = stringResource(R.string.copy),
                    tint = if (isCopied) palette.green else MaterialTheme.colorScheme.primary,
                    modifier = Modifier.size(15.dp),
                )
            }
        }

        if (clip.isImage) {
            LaunchedEffect(clip.id) {
                onLoadThumbnail()
            }
            if (thumbnail != null) {
                Image(
                    bitmap = thumbnail.asImageBitmap(),
                    contentDescription = stringResource(R.string.preview_image),
                    contentScale = ContentScale.Crop,
                    modifier = Modifier
                        .size(width = 224.dp, height = 140.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .clickable(onClick = onPreview),
                )
            } else {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(72.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(palette.tertiaryFill)
                        .clickable(onClick = onPreview),
                    horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (isThumbLoading) {
                        SmallSpinner()
                    } else {
                        Icon(
                            imageVector = Icons.Rounded.Photo,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                    Text(
                        text = stringResource(R.string.preview_image),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        } else {
            SelectionContainer {
                Text(
                    text = clip.text.orEmpty(),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurface,
                    maxLines = if (isExpanded) Int.MAX_VALUE else 4,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable(onClick = onToggleExpand),
                )
            }
        }
    }
}

@Composable
private fun ClipboardImageViewerDialog(
    bitmap: Bitmap,
    onDismiss: () -> Unit,
    onSaveToGallery: () -> Unit,
) {
    val palette = RuxHopUi.palette
    var scale by remember { mutableFloatStateOf(1f) }
    var offset by remember { mutableStateOf(Offset.Zero) }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(palette.groupedBackground)
                .statusBarsPadding()
                .navigationBarsPadding(),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(48.dp)
                    .padding(horizontal = 8.dp),
            ) {
                TextButton(
                    onClick = onDismiss,
                    modifier = Modifier.align(Alignment.CenterStart),
                ) {
                    Text(stringResource(R.string.close), fontSize = 16.sp)
                }
                TextButton(
                    onClick = onSaveToGallery,
                    modifier = Modifier.align(Alignment.CenterEnd),
                ) {
                    Text(
                        text = stringResource(R.string.save_photos),
                        fontSize = 16.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }
            InsetDivider(0.dp)

            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .pointerInput(Unit) {
                        detectTransformGestures { _, pan, zoom, _ ->
                            val nextScale = (scale * zoom).coerceIn(1f, 4f)
                            scale = nextScale
                            offset = if (nextScale > 1f) offset + pan else Offset.Zero
                        }
                    },
                contentAlignment = Alignment.Center,
            ) {
                Image(
                    bitmap = bitmap.asImageBitmap(),
                    contentDescription = stringResource(R.string.clip_image),
                    contentScale = ContentScale.Fit,
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(16.dp)
                        .graphicsLayer {
                            scaleX = scale
                            scaleY = scale
                            translationX = offset.x
                            translationY = offset.y
                        },
                )
            }
        }
    }
}
