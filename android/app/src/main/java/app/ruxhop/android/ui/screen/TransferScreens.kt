package app.ruxhop.android.ui.screen

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.InsertDriveFile
import androidx.compose.material.icons.outlined.ContentCopy
import androidx.compose.material.icons.outlined.ContentPaste
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.Image
import androidx.compose.material.icons.outlined.SwapVert
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import app.ruxhop.android.R
import app.ruxhop.android.core.Clip
import app.ruxhop.android.core.Transfer
import app.ruxhop.android.ui.ActionRow
import app.ruxhop.android.ui.ConfirmDialog
import app.ruxhop.android.ui.EmptyState
import app.ruxhop.android.ui.Panel
import app.ruxhop.android.ui.SectionTitle
import app.ruxhop.android.ui.sizeLabel
import app.ruxhop.android.ui.theme.Spacing
import app.ruxhop.android.ui.timeLabel

@Composable
internal fun ClipboardScreen(
    clips: List<Clip>,
    enabled: Boolean,
    sendText: (String) -> Unit,
    sendImage: () -> Unit,
    copy: (Clip) -> Unit,
) {
    var text by rememberSaveable { mutableStateOf("") }
    LazyColumn(
        modifier = Modifier.fillMaxSize().padding(horizontal = Spacing.content),
        verticalArrangement = Arrangement.spacedBy(Spacing.content),
    ) {
        item {
            Panel {
                SectionTitle(R.string.clip_send)
                OutlinedTextField(text, { text = it }, modifier = Modifier.fillMaxWidth(),
                    label = { Text(stringResource(R.string.clip_text)) }, maxLines = 5, enabled = enabled)
                Row(horizontalArrangement = Arrangement.spacedBy(Spacing.small)) {
                    Button(onClick = { sendText(text); text = "" }, enabled = enabled && text.isNotBlank()) {
                        Text(stringResource(R.string.send_text))
                    }
                    OutlinedButton(onClick = sendImage, enabled = enabled) { Text(stringResource(R.string.send_image)) }
                }
            }
        }
        if (clips.isEmpty()) item { EmptyState(Icons.Outlined.ContentPaste, R.string.no_clips, R.string.no_clips_description) }
        items(clips, key = { it.id }) { clip ->
            Panel {
                ActionRow(
                    if (clip.isImage) Icons.Outlined.Image else Icons.Outlined.ContentPaste,
                    stringResource(if (clip.incoming) R.string.received else R.string.sent),
                    clip.peerName ?: timeLabel(clip.time),
                ) {
                    IconButton(onClick = { copy(clip) }) {
                        Icon(Icons.Outlined.ContentCopy, contentDescription = stringResource(R.string.copy))
                    }
                }
                if (clip.isImage) Text(sizeLabel(clip.size), style = MaterialTheme.typography.bodySmall)
                else Text(clip.text.orEmpty(), maxLines = 6, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

@Composable
internal fun TransfersScreen(
    jobs: List<Transfer>,
    recent: List<Transfer>,
    sending: Boolean,
    cancel: (Transfer) -> Unit,
    save: (Transfer) -> Unit,
    share: (Transfer) -> Unit,
    clear: () -> Unit,
) {
    var confirmClear by remember { mutableStateOf(false) }
    LazyColumn(
        modifier = Modifier.fillMaxSize().padding(horizontal = Spacing.content),
        verticalArrangement = Arrangement.spacedBy(Spacing.content),
    ) {
        if (sending && jobs.isEmpty()) {
            item {
                Panel {
                    Text(stringResource(R.string.preparing))
                    LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
                }
            }
        }
        if (jobs.isNotEmpty()) {
            item { SectionTitle(R.string.transfer_in_progress) }
            items(jobs, key = { "job-" + it.id }) { job ->
                Panel {
                    ActionRow(Icons.Outlined.SwapVert, job.name, job.peerName)
                    LinearProgressIndicator(progress = { job.fraction }, modifier = Modifier.fillMaxWidth())
                    Row(horizontalArrangement = Arrangement.SpaceBetween, modifier = Modifier.fillMaxWidth()) {
                        Text(stringResource(R.string.transfer_bytes, sizeLabel(job.done), sizeLabel(job.size)))
                        TextButton(onClick = { cancel(job) }) { Text(stringResource(R.string.cancel)) }
                    }
                }
            }
        }
        if (recent.isNotEmpty()) {
            item {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    SectionTitle(R.string.history)
                    TextButton(onClick = { confirmClear = true }) { Text(stringResource(R.string.clear)) }
                }
            }
            items(recent, key = { "recent-" + it.id }) { item ->
                Panel {
                    ActionRow(
                        if (item.incoming) Icons.Outlined.Download else Icons.AutoMirrored.Outlined.InsertDriveFile,
                        item.name,
                        timeLabel(item.time),
                    )
                    val outcome = when (item.status) {
                        "done" -> if (item.incoming) R.string.received else R.string.sent
                        "cancelled" -> R.string.cancelled
                        "denied" -> R.string.error_denied
                        else -> R.string.transfer_failed
                    }
                    Text(stringResource(outcome), color = MaterialTheme.colorScheme.onSurfaceVariant)
                    if (item.incoming && item.status == "done" && item.path != null) {
                        Row(horizontalArrangement = Arrangement.spacedBy(Spacing.small)) {
                            OutlinedButton(onClick = { save(item) }) { Text(stringResource(R.string.save_file)) }
                            OutlinedButton(onClick = { share(item) }) { Text(stringResource(R.string.share_file)) }
                        }
                    }
                }
            }
        }
        if (jobs.isEmpty() && recent.isEmpty() && !sending) {
            item { EmptyState(Icons.Outlined.SwapVert, R.string.no_transfers, R.string.no_transfers_description) }
        }
    }
    if (confirmClear) {
        ConfirmDialog(R.string.clear, stringResource(R.string.clear_history_body), R.string.clear,
            { confirmClear = false }, { confirmClear = false; clear() })
    }
}
