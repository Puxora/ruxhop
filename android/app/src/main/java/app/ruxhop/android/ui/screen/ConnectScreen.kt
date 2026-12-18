package app.ruxhop.android.ui.screen

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowForward
import androidx.compose.material.icons.automirrored.rounded.KeyboardArrowRight
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Cloud
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Link
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Warning
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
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
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ruxhop.android.R
import app.ruxhop.android.core.DeviceState
import app.ruxhop.android.core.Invite
import app.ruxhop.android.core.formatGrantPreview
import app.ruxhop.android.core.formatLanCode
import app.ruxhop.android.ui.CircularIconButton
import app.ruxhop.android.ui.GroupedCard
import app.ruxhop.android.ui.SmallSpinner
import app.ruxhop.android.ui.theme.RuxHopUi
import com.google.zxing.BarcodeFormat
import com.journeyapps.barcodescanner.BarcodeEncoder
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

@Composable
internal fun ConnectScreen(
    state: DeviceState,
    grantInvite: Invite?,
    loadingCode: Boolean,
    codeError: Int?,
    busy: Boolean,
    onEnsureReady: suspend () -> Unit,
    onRegenerate: suspend (fresh: Boolean, silent: Boolean) -> Unit,
    onCopyCode: (String) -> Unit,
    onSubmitCode: suspend (String) -> Boolean,
    onScan: () -> Unit,
    onOpenLogin: () -> Unit,
) {
    val palette = RuxHopUi.palette
    val scope = rememberCoroutineScope()
    val focusManager = LocalFocusManager.current

    var partnerCode by rememberSaveable { mutableStateOf("") }
    var connecting by remember { mutableStateOf(false) }
    var copied by remember { mutableStateOf(false) }

    val isLoggedIn = state.center != null
    val activeInvite = if (isLoggedIn) grantInvite else state.invite

    val displayCode = remember(isLoggedIn, grantInvite?.code, state.invite?.code) {
        if (isLoggedIn) {
            val token = grantInvite?.code.orEmpty()
            if (token.isNotEmpty()) formatGrantPreview(token) else ""
        } else {
            val code = state.invite?.code.orEmpty()
            if (code.isNotEmpty()) formatLanCode(code) else ""
        }
    }

    val copyPayload = remember(isLoggedIn, grantInvite?.ticket, state.invite) {
        if (isLoggedIn) grantInvite?.ticket.orEmpty()
        else state.invite?.code ?: state.invite?.ticket.orEmpty()
    }

    val ticket = activeInvite?.ticket.orEmpty()
    val qrBitmap = remember(ticket) {
        if (ticket.isEmpty()) null
        else runCatching { BarcodeEncoder().encodeBitmap(ticket, BarcodeFormat.QR_CODE, 520, 520) }.getOrNull()
    }

    val canSubmit = partnerCode.trim().isNotEmpty() && !connecting && !busy

    LaunchedEffect(state.center?.url, state.center?.account, state.invite?.ticket) {
        onEnsureReady()
    }

    LaunchedEffect(isLoggedIn, grantInvite?.until) {
        if (isLoggedIn) {
            val until = grantInvite?.until ?: return@LaunchedEffect
            val nowSec = System.currentTimeMillis() / 1000L
            val waitSecs = maxOf(5L, until - nowSec - 10L)
            delay(waitSecs * 1_000L)
            if (isActive) onRegenerate(true, true)
        } else {
            while (isActive) {
                delay(120_000L)
                if (isActive) onRegenerate(false, true)
            }
        }
    }

    LaunchedEffect(copied) {
        if (!copied) return@LaunchedEffect
        delay(1_500L)
        copied = false
    }

    fun triggerSubmit(raw: String) {
        if (connecting || raw.trim().isEmpty()) return
        focusManager.clearFocus()
        connecting = true
        val draft = raw
        partnerCode = ""
        scope.launch {
            try {
                onSubmitCode(draft)
            } finally {
                connecting = false
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.groupedBackground)
            .statusBarsPadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp)
            .padding(top = 16.dp, bottom = 28.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        // Header row
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(bottom = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = stringResource(R.string.connect_heading),
                style = MaterialTheme.typography.headlineMedium.copy(
                    fontSize = 28.sp,
                    fontWeight = FontWeight.Bold,
                ),
                color = MaterialTheme.colorScheme.onSurface,
                modifier = Modifier.weight(1f),
            )
            CircularIconButton(
                onClick = { scope.launch { onRegenerate(true, false) } },
                enabled = !loadingCode,
                containerColor = palette.cardBackground,
                border = BorderStroke(0.75.dp, palette.cardBorder),
            ) {
                if (loadingCode) {
                    SmallSpinner(color = MaterialTheme.colorScheme.onSurface)
                } else {
                    Icon(
                        imageVector = Icons.Rounded.Refresh,
                        contentDescription = stringResource(R.string.refresh_code),
                        tint = MaterialTheme.colorScheme.onSurface,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
        }

        // QR Hero Card
        GroupedCard(cornerRadius = 24.dp) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .defaultMinSize(minHeight = 276.dp)
                    .padding(horizontal = 22.dp, vertical = 26.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(22.dp, Alignment.CenterVertically),
            ) {
                if (codeError != null && displayCode.isEmpty()) {
                    Icon(
                        imageVector = Icons.Rounded.Warning,
                        contentDescription = null,
                        tint = palette.orange,
                        modifier = Modifier.size(30.dp),
                    )
                    Text(
                        text = stringResource(codeError),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        textAlign = TextAlign.Center,
                    )
                    Button(
                        onClick = { scope.launch { onRegenerate(true, false) } },
                        shape = CircleShape,
                        contentPadding = PaddingValues(horizontal = 18.dp, vertical = 8.dp),
                    ) {
                        Text(stringResource(R.string.retry), fontWeight = FontWeight.SemiBold)
                    }
                } else if (displayCode.isNotEmpty()) {
                    if (qrBitmap != null) {
                        Box(
                            modifier = Modifier
                                .shadow(
                                    elevation = 6.dp,
                                    shape = RoundedCornerShape(20.dp),
                                    ambientColor = Color.Black.copy(alpha = 0.08f),
                                )
                                .background(Color.White, RoundedCornerShape(20.dp))
                                .padding(14.dp),
                        ) {
                            Image(
                                bitmap = qrBitmap.asImageBitmap(),
                                contentDescription = stringResource(R.string.connect_heading),
                                modifier = Modifier.size(176.dp),
                            )
                        }
                    }

                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Text(
                            text = displayCode,
                            style = MaterialTheme.typography.headlineLarge.copy(
                                fontSize = 30.sp,
                                fontWeight = FontWeight.SemiBold,
                                fontFamily = FontFamily.Monospace,
                                letterSpacing = 2.5.sp,
                            ),
                            color = MaterialTheme.colorScheme.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .clickable(enabled = copyPayload.isNotEmpty()) {
                                    onCopyCode(copyPayload)
                                    copied = true
                                }
                                .padding(horizontal = 4.dp, vertical = 2.dp),
                        )

                        CircularIconButton(
                            onClick = {
                                if (copyPayload.isNotEmpty()) {
                                    onCopyCode(copyPayload)
                                    copied = true
                                }
                            },
                            containerColor = if (copied) palette.green.copy(alpha = 0.14f) else palette.tertiaryFill,
                        ) {
                            Icon(
                                imageVector = if (copied) Icons.Rounded.Check else Icons.Rounded.ContentCopy,
                                contentDescription = stringResource(R.string.copy),
                                tint = if (copied) palette.green else MaterialTheme.colorScheme.onSurface,
                                modifier = Modifier.size(17.dp),
                            )
                        }
                    }
                } else {
                    CircularProgressIndicator(
                        modifier = Modifier.size(28.dp),
                        strokeWidth = 2.5.dp,
                    )
                }
            }
        }

        // Unified code input card
        GroupedCard(cornerRadius = 18.dp) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 16.dp, end = 8.dp, top = 9.dp, bottom = 9.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Icon(
                    imageVector = Icons.Rounded.Link,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.size(18.dp),
                )

                BasicTextField(
                    value = partnerCode,
                    onValueChange = { partnerCode = it },
                    enabled = !connecting,
                    singleLine = true,
                    textStyle = MaterialTheme.typography.bodyLarge.copy(
                        color = MaterialTheme.colorScheme.onSurface,
                    ),
                    cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
                    keyboardActions = KeyboardActions(onGo = { if (canSubmit) triggerSubmit(partnerCode) }),
                    modifier = Modifier.weight(1f),
                    decorationBox = { innerTextField ->
                        Box(contentAlignment = Alignment.CenterStart) {
                            if (partnerCode.isEmpty()) {
                                Text(
                                    text = stringResource(R.string.connect_placeholder),
                                    style = MaterialTheme.typography.bodyLarge,
                                    color = palette.tertiaryLabel,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            innerTextField()
                        }
                    },
                )

                CircularIconButton(
                    onClick = onScan,
                    enabled = !connecting,
                    containerColor = palette.tertiaryFill,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.QrCodeScanner,
                        contentDescription = stringResource(R.string.scan_code),
                        tint = MaterialTheme.colorScheme.onSurface,
                        modifier = Modifier.size(18.dp),
                    )
                }

                CircularIconButton(
                    onClick = { triggerSubmit(partnerCode) },
                    enabled = canSubmit,
                    containerColor = if (canSubmit) MaterialTheme.colorScheme.primary else palette.tertiaryFill,
                ) {
                    if (connecting) {
                        SmallSpinner(color = Color.White)
                    } else {
                        Icon(
                            imageVector = Icons.AutoMirrored.Rounded.ArrowForward,
                            contentDescription = stringResource(R.string.connect_action),
                            tint = if (canSubmit) Color.White else palette.tertiaryLabel,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            }
        }

        // Sign-in entry card when not logged into a device center
        if (!isLoggedIn) {
            GroupedCard(cornerRadius = 18.dp) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable(onClick = onOpenLogin)
                        .padding(horizontal = 16.dp, vertical = 13.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(34.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .background(MaterialTheme.colorScheme.primary.copy(alpha = 0.14f)),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Cloud,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                    Text(
                        text = stringResource(R.string.login_center),
                        style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
                        color = MaterialTheme.colorScheme.onSurface,
                        modifier = Modifier.weight(1f),
                    )
                    Icon(
                        imageVector = Icons.AutoMirrored.Rounded.KeyboardArrowRight,
                        contentDescription = null,
                        tint = palette.tertiaryLabel,
                        modifier = Modifier.size(20.dp),
                    )
                }
            }
        }
    }
}
