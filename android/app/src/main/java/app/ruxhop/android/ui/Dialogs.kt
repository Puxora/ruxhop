package app.ruxhop.android.ui

import android.text.format.Formatter
import androidx.annotation.StringRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ruxhop.android.R
import app.ruxhop.android.core.Center
import app.ruxhop.android.core.Device
import app.ruxhop.android.core.DeviceRequest
import app.ruxhop.android.core.Invite
import app.ruxhop.android.core.formatConnectionCode
import app.ruxhop.android.ui.theme.RuxHopUi
import com.google.zxing.BarcodeFormat
import com.journeyapps.barcodescanner.BarcodeEncoder
import kotlinx.coroutines.delay

@Composable
internal fun ConfirmDialog(
    @StringRes title: Int,
    body: String,
    @StringRes confirm: Int,
    @StringRes cancel: Int = R.string.cancel,
    destructive: Boolean = false,
    dismiss: () -> Unit,
    accept: () -> Unit,
) {
    val palette = RuxHopUi.palette
    AlertDialog(
        onDismissRequest = dismiss,
        containerColor = palette.cardBackground,
        title = { Text(stringResource(title), fontWeight = FontWeight.SemiBold) },
        text = { Text(body, color = MaterialTheme.colorScheme.onSurfaceVariant) },
        confirmButton = {
            TextButton(onClick = accept) {
                Text(
                    stringResource(confirm),
                    color = if (destructive) palette.red else MaterialTheme.colorScheme.primary,
                    fontWeight = FontWeight.SemiBold,
                )
            }
        },
        dismissButton = {
            TextButton(onClick = dismiss) {
                Text(stringResource(cancel), color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        },
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun InviteCardSheet(
    invite: Invite,
    onCopy: (String) -> Unit,
    dismiss: () -> Unit,
) {
    val palette = RuxHopUi.palette
    val ticket = invite.qrPayload ?: return
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var copied by remember { mutableStateOf(false) }

    val bitmap = remember(ticket) {
        runCatching { BarcodeEncoder().encodeBitmap(ticket, BarcodeFormat.QR_CODE, 640, 640) }.getOrNull()
    }

    LaunchedEffect(copied) {
        if (!copied) return@LaunchedEffect
        delay(1_800)
        copied = false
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
                    text = stringResource(R.string.grant_title),
                    style = MaterialTheme.typography.titleMedium.copy(
                        fontSize = 17.sp,
                        fontWeight = FontWeight.SemiBold,
                    ),
                    modifier = Modifier.align(Alignment.Center),
                )
            }
            InsetDivider(0.dp)

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 24.dp, vertical = 28.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(20.dp),
            ) {
                if (bitmap != null) {
                    Box(
                        modifier = Modifier
                            .shadow(10.dp, RoundedCornerShape(20.dp))
                            .background(Color.White, RoundedCornerShape(20.dp))
                            .padding(18.dp),
                    ) {
                        Image(
                            bitmap = bitmap.asImageBitmap(),
                            contentDescription = stringResource(R.string.grant_title),
                            modifier = Modifier.size(216.dp),
                        )
                    }
                }
                Text(
                    text = formatConnectionCode(invite.code.orEmpty()),
                    style = MaterialTheme.typography.titleLarge,
                )
                Text(
                    text = stringResource(R.string.grant_hint),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                )
                Button(
                    onClick = {
                        onCopy(invite.code ?: ticket)
                        copied = true
                    },
                    shape = CircleShape,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(48.dp),
                ) {
                    Icon(
                        imageVector = if (copied) Icons.Rounded.Check else Icons.Rounded.ContentCopy,
                        contentDescription = null,
                        modifier = Modifier.size(18.dp),
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(
                        text = stringResource(if (copied) R.string.copied else R.string.copy),
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ChooseRecipientSheet(
    devices: List<Device>,
    center: Center?,
    dismiss: () -> Unit,
    choose: (Device) -> Unit,
) {
    val palette = RuxHopUi.palette
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)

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
                    Text(stringResource(R.string.cancel), fontSize = 16.sp)
                }
                Text(
                    text = stringResource(R.string.select_recipient),
                    style = MaterialTheme.typography.titleMedium.copy(
                        fontSize = 17.sp,
                        fontWeight = FontWeight.SemiBold,
                    ),
                    modifier = Modifier.align(Alignment.Center),
                )
            }
            InsetDivider(0.dp)

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 420.dp)
                    .verticalScroll(rememberScrollState())
                    .padding(16.dp),
            ) {
                GroupedCard {
                    if (devices.isEmpty()) {
                        Text(
                            text = stringResource(R.string.no_devices_description),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(16.dp),
                        )
                    } else {
                        devices.forEachIndexed { index, device ->
                            if (index > 0) InsetDivider(66.dp)
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { choose(device) }
                                    .padding(horizontal = 16.dp, vertical = 12.dp),
                            ) {
                                DeviceRowView(device = device, center = center, showChevron = true)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun RequestDialog(request: DeviceRequest, answer: (Boolean) -> Unit) {
    val context = LocalContext.current
    val isOffer = request.type == "offer" || request.file != null
    val title = if (isOffer) R.string.receive_request else R.string.pair_request
    val confirm = if (isOffer) R.string.receive_action else R.string.approve_action
    val lines = buildList {
        request.name?.takeIf { it.isNotBlank() }?.let(::add)
        if (request.kind == "web") add(context.getString(R.string.guest_hour))
        request.code?.takeIf { it.isNotBlank() }?.let(::add)
        request.file?.takeIf { it.isNotBlank() }?.let(::add)
        request.size?.takeIf { it > 0L }?.let { add(Formatter.formatShortFileSize(context, it)) }
    }
    ConfirmDialog(
        title = title,
        body = lines.joinToString("\n"),
        confirm = confirm,
        cancel = R.string.decline,
        dismiss = { answer(false) },
        accept = { answer(true) },
    )
}
