package app.ruxhop.android.ui.screen

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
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
import androidx.compose.material3.IconButton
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
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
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
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.decoder.ErrorCorrectionLevel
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
    val darkTheme = isSystemInDarkTheme()
    val accent = MaterialTheme.colorScheme.primary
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
        if (ticket.isEmpty()) {
            null
        } else {
            runCatching {
                val hints = mapOf(
                    EncodeHintType.ERROR_CORRECTION to ErrorCorrectionLevel.H,
                    EncodeHintType.MARGIN to 1,
                )
                BarcodeEncoder().encodeBitmap(ticket, BarcodeFormat.QR_CODE, 520, 520, hints)
            }.getOrNull()
        }
    }

    val canSubmit = partnerCode.trim().isNotEmpty() && !connecting && !busy
    val glowAlpha = if (darkTheme) 0.09f else 0.045f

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

    BoxWithConstraints(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.groupedBackground)
            .drawBehind {
                drawRect(
                    brush = Brush.radialGradient(
                        colors = listOf(accent.copy(alpha = glowAlpha), Color.Transparent),
                        center = Offset(size.width * 0.5f, size.height * 0.36f),
                        radius = size.minDimension * 0.72f,
                    ),
                )
            }
            .statusBarsPadding(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = maxHeight)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(top = 14.dp, bottom = 22.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            // Clean header with borderless refresh action
            Row(
                modifier = Modifier.fillMaxWidth(),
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
                IconButton(
                    onClick = { scope.launch { onRegenerate(true, false) } },
                    enabled = !loadingCode,
                ) {
                    if (loadingCode) {
                        SmallSpinner(color = MaterialTheme.colorScheme.onSurfaceVariant)
                    } else {
                        Icon(
                            imageVector = Icons.Rounded.Refresh,
                            contentDescription = stringResource(R.string.refresh_code),
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                }
            }

            Spacer(modifier = Modifier.weight(1f).defaultMinSize(minHeight = 24.dp))

            // Borderless floating QR + dead-centered pairing code
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .defaultMinSize(minHeight = 244.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(24.dp, Alignment.CenterVertically),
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
                                    elevation = if (darkTheme) 12.dp else 8.dp,
                                    shape = RoundedCornerShape(22.dp),
                                    ambientColor = Color.Black.copy(alpha = if (darkTheme) 0.35f else 0.08f),
                                )
                                .background(Color.White, RoundedCornerShape(22.dp))
                                .padding(14.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Image(
                                bitmap = qrBitmap.asImageBitmap(),
                                contentDescription = stringResource(R.string.connect_heading),
                                modifier = Modifier.size(184.dp),
                            )
                            Box(
                                modifier = Modifier
                                    .size(38.dp)
                                    .background(Color.White, RoundedCornerShape(9.dp))
                                    .padding(3.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Image(
                                    painter = painterResource(R.drawable.ruxhop_mark),
                                    contentDescription = null,
                                    modifier = Modifier
                                        .fillMaxSize()
                                        .clip(RoundedCornerShape(7.dp)),
                                )
                            }
                        }
                    }

                    // Keep code strictly dead-center beneath the QR centerline
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Spacer(modifier = Modifier.width(36.dp))
                        Text(
                            text = displayCode,
                            style = MaterialTheme.typography.headlineLarge.copy(
                                fontSize = 29.sp,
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
                        IconButton(
                            onClick = {
                                if (copyPayload.isNotEmpty()) {
                                    onCopyCode(copyPayload)
                                    copied = true
                                }
                            },
                            modifier = Modifier.size(36.dp),
                        ) {
                            Icon(
                                imageVector = if (copied) Icons.Rounded.Check else Icons.Rounded.ContentCopy,
                                contentDescription = stringResource(R.string.copy),
                                tint = if (copied) palette.green else MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.size(18.dp),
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

            Spacer(modifier = Modifier.weight(1f).defaultMinSize(minHeight = 28.dp))

            // Thumb-zone action row: connect input + standalone tactile scan button
            Column(
                modifier = Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .height(52.dp)
                            .clip(RoundedCornerShape(18.dp))
                            .background(palette.cardBackground)
                            .border(0.75.dp, palette.cardBorder, RoundedCornerShape(18.dp))
                            .padding(start = 16.dp, end = 8.dp),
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
                            cursorBrush = SolidColor(accent),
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
                            onClick = { triggerSubmit(partnerCode) },
                            enabled = canSubmit,
                            containerColor = if (canSubmit) accent else palette.tertiaryFill,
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

                    Box(
                        modifier = Modifier
                            .size(52.dp)
                            .clip(RoundedCornerShape(18.dp))
                            .background(palette.cardBackground)
                            .border(0.75.dp, palette.cardBorder, RoundedCornerShape(18.dp))
                            .clickable(enabled = !connecting, onClick = onScan),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.QrCodeScanner,
                            contentDescription = stringResource(R.string.scan_code),
                            tint = MaterialTheme.colorScheme.onSurface,
                            modifier = Modifier.size(21.dp),
                        )
                    }
                }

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
                                    .background(accent.copy(alpha = 0.14f)),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Cloud,
                                    contentDescription = null,
                                    tint = accent,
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
    }
}
