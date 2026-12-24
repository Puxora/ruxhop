package app.ruxhop.android.ui.screen

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.Visibility
import androidx.compose.material.icons.rounded.VisibilityOff
import androidx.compose.material.icons.rounded.Warning
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ruxhop.android.R
import app.ruxhop.android.core.ServiceMode
import app.ruxhop.android.core.normalizeOriginOrNull
import app.ruxhop.android.core.resolveLoginProviders
import app.ruxhop.android.ui.GroupedCard
import app.ruxhop.android.ui.InlineTopBar
import app.ruxhop.android.ui.InsetDivider
import app.ruxhop.android.ui.ProviderIcon
import app.ruxhop.android.ui.providerLabel
import app.ruxhop.android.ui.SmallSpinner
import app.ruxhop.android.ui.theme.RuxHopUi
import kotlinx.coroutines.launch

@Composable
internal fun LoginScreen(
    serviceMode: ServiceMode,
    activeCenterUrl: String,
    providersByOrigin: Map<String, List<String>>,
    busy: Boolean,
    oauthLoadingProvider: String?,
    errorRes: Int?,
    isRootPage: Boolean,
    onProbeProviders: (String) -> Unit,
    onLogin: (url: String, user: String, password: String) -> Unit,
    onOAuth: (url: String, provider: String) -> Unit,
    onOpenSettings: () -> Unit,
    onBack: () -> Unit,
    onSubmitGrant: (suspend (String) -> Boolean)? = null,
    onScanGrant: (() -> Unit)? = null,
) {
    val palette = RuxHopUi.palette
    val focusManager = LocalFocusManager.current
    var user by rememberSaveable { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var showPassword by remember { mutableStateOf(false) }
    var useCode by remember { mutableStateOf(false) }

    if (useCode && onSubmitGrant != null && onScanGrant != null) {
        GrantEntryDialog(
            busy = busy,
            submit = onSubmitGrant,
            scan = {
                useCode = false
                onScanGrant()
            },
            close = { useCode = false },
        )
    }

    val isOfficial = serviceMode == ServiceMode.Official
    val origin = normalizeOriginOrNull(activeCenterUrl)
    val providers = resolveLoginProviders(origin, isOfficial, providersByOrigin)
    val loginError = errorRes ?: R.string.oauth_not_enabled.takeIf { isOfficial && providers.isEmpty() }
    val hasCustomServer = activeCenterUrl.isNotEmpty()
    val canSubmitPassword = !busy && hasCustomServer && user.trim().isNotEmpty() && password.isNotEmpty()

    LaunchedEffect(serviceMode, activeCenterUrl) {
        onProbeProviders(activeCenterUrl)
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.groupedBackground)
            .navigationBarsPadding()
            .imePadding(),
    ) {
        if (!isRootPage) {
            InlineTopBar(
                title = "",
                showDivider = false,
                leading = {
                    IconButton(onClick = onBack, enabled = !busy) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Rounded.ArrowBack,
                            contentDescription = stringResource(R.string.close),
                            tint = MaterialTheme.colorScheme.primary,
                        )
                    }
                },
            )
        } else {
            Spacer(Modifier.statusBarsPadding())
        }

        Box(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 22.dp),
            contentAlignment = Alignment.Center,
        ) {
            Column(
                modifier = Modifier
                    .widthIn(max = 380.dp)
                    .fillMaxWidth()
                    .padding(vertical = 28.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                // Brand Header
                Image(
                    painter = painterResource(R.drawable.ruxhop_mark),
                    contentDescription = null,
                    modifier = Modifier
                        .size(60.dp)
                        .shadow(10.dp, RoundedCornerShape(16.dp))
                        .clip(RoundedCornerShape(16.dp)),
                )
                Spacer(Modifier.height(14.dp))
                Text(
                    text = stringResource(
                        if (isOfficial) R.string.sign_in_official_title else R.string.sign_in_self_hosted_title,
                    ),
                    style = MaterialTheme.typography.headlineSmall.copy(
                        fontSize = 24.sp,
                        fontWeight = FontWeight.SemiBold,
                    ),
                    color = MaterialTheme.colorScheme.onSurface,
                )
                Spacer(Modifier.height(28.dp))

                Column(
                    modifier = Modifier.fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    if (isOfficial) {
                        providers.forEach { provider ->
                            val labelRes = providerLabel(provider, login = true)
                            Surface(
                                onClick = { onOAuth(activeCenterUrl, provider) },
                                enabled = !busy,
                                shape = CircleShape,
                                color = palette.cardBackground,
                                border = BorderStroke(1.dp, palette.cardBorder),
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(50.dp),
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxSize(),
                                    horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    if (oauthLoadingProvider == provider) {
                                        SmallSpinner()
                                    } else {
                                        ProviderIcon(provider = provider, size = 20.dp)
                                    }
                                    Text(
                                        text = stringResource(labelRes),
                                        style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
                                        color = MaterialTheme.colorScheme.onSurface,
                                        maxLines = 1,
                                    )
                                }
                            }
                        }
                    } else if (!hasCustomServer) {
                        Text(
                            text = stringResource(R.string.service_need_url),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            textAlign = TextAlign.Center,
                            modifier = Modifier.padding(top = 8.dp),
                        )
                        Button(
                            onClick = onOpenSettings,
                            shape = CircleShape,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = MaterialTheme.colorScheme.onSurface,
                                contentColor = palette.cardBackground,
                            ),
                            contentPadding = PaddingValues(horizontal = 22.dp),
                            modifier = Modifier.height(44.dp),
                        ) {
                            Text(stringResource(R.string.open_settings), fontWeight = FontWeight.SemiBold)
                        }
                    } else {
                        // Username & Password grouped card
                        GroupedCard(cornerRadius = 16.dp, borderWidth = 1.dp) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(50.dp)
                                    .padding(horizontal = 16.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Person,
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.size(18.dp),
                                )
                                BasicTextField(
                                    value = user,
                                    onValueChange = { user = it },
                                    enabled = !busy,
                                    singleLine = true,
                                    textStyle = MaterialTheme.typography.bodyLarge.copy(
                                        color = MaterialTheme.colorScheme.onSurface,
                                    ),
                                    cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
                                    keyboardActions = KeyboardActions(
                                        onNext = { focusManager.moveFocus(FocusDirection.Down) },
                                    ),
                                    modifier = Modifier.weight(1f),
                                    decorationBox = { inner ->
                                        Box(contentAlignment = Alignment.CenterStart) {
                                            if (user.isEmpty()) {
                                                Text(
                                                    text = stringResource(R.string.username),
                                                    style = MaterialTheme.typography.bodyLarge,
                                                    color = palette.tertiaryLabel,
                                                )
                                            }
                                            inner()
                                        }
                                    },
                                )
                            }

                            InsetDivider(startPadding = 50.dp)

                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(50.dp)
                                    .padding(horizontal = 16.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Lock,
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.size(18.dp),
                                )
                                BasicTextField(
                                    value = password,
                                    onValueChange = { password = it },
                                    enabled = !busy,
                                    singleLine = true,
                                    visualTransformation = if (showPassword) {
                                        VisualTransformation.None
                                    } else {
                                        PasswordVisualTransformation()
                                    },
                                    textStyle = MaterialTheme.typography.bodyLarge.copy(
                                        color = MaterialTheme.colorScheme.onSurface,
                                    ),
                                    cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                                    keyboardOptions = KeyboardOptions(
                                        keyboardType = KeyboardType.Password,
                                        imeAction = ImeAction.Go,
                                    ),
                                    keyboardActions = KeyboardActions(
                                        onGo = {
                                            if (canSubmitPassword) {
                                                focusManager.clearFocus()
                                                onLogin(activeCenterUrl, user, password)
                                            }
                                        },
                                    ),
                                    modifier = Modifier.weight(1f),
                                    decorationBox = { inner ->
                                        Box(contentAlignment = Alignment.CenterStart) {
                                            if (password.isEmpty()) {
                                                Text(
                                                    text = stringResource(R.string.password),
                                                    style = MaterialTheme.typography.bodyLarge,
                                                    color = palette.tertiaryLabel,
                                                )
                                            }
                                            inner()
                                        }
                                    },
                                )
                                IconButton(
                                    onClick = { showPassword = !showPassword },
                                    modifier = Modifier.size(28.dp),
                                ) {
                                    Icon(
                                        imageVector = if (showPassword) Icons.Rounded.VisibilityOff else Icons.Rounded.Visibility,
                                        contentDescription = null,
                                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                            }
                        }

                        // Primary login capsule button
                        Button(
                            onClick = {
                                focusManager.clearFocus()
                                onLogin(activeCenterUrl, user, password)
                            },
                            enabled = canSubmitPassword,
                            shape = CircleShape,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = MaterialTheme.colorScheme.onSurface,
                                contentColor = palette.cardBackground,
                                disabledContainerColor = palette.tertiaryFill,
                                disabledContentColor = MaterialTheme.colorScheme.onSurfaceVariant,
                            ),
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(48.dp),
                        ) {
                            if (busy && oauthLoadingProvider == null) {
                                SmallSpinner(color = palette.cardBackground)
                            } else {
                                Text(
                                    text = stringResource(R.string.login_center),
                                    style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                                )
                            }
                        }

                        // Dynamic self-hosted OAuth slot
                        Box(modifier = Modifier.fillMaxWidth()) {
                            androidx.compose.animation.AnimatedVisibility(
                                visible = providers.isNotEmpty(),
                                enter = fadeIn(),
                                exit = fadeOut(),
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                                ) {
                                    providers.forEach { provider ->
                                        val labelRes = providerLabel(provider)
                                        Surface(
                                            onClick = { onOAuth(activeCenterUrl, provider) },
                                            enabled = !busy,
                                            shape = CircleShape,
                                            color = palette.cardBackground,
                                            border = BorderStroke(1.dp, palette.cardBorder),
                                            modifier = Modifier
                                                .weight(1f)
                                                .height(44.dp),
                                        ) {
                                            Row(
                                                modifier = Modifier.fillMaxSize(),
                                                horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
                                                verticalAlignment = Alignment.CenterVertically,
                                            ) {
                                                if (oauthLoadingProvider == provider) {
                                                    SmallSpinner()
                                                } else {
                                                    ProviderIcon(provider = provider, size = 17.dp)
                                                }
                                                Text(
                                                    text = stringResource(labelRes),
                                                    style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                                                    color = MaterialTheme.colorScheme.onSurface,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis,
                                                )
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if (onSubmitGrant != null) {
                        TextButton(onClick = { useCode = true }, enabled = !busy) {
                            Text(stringResource(R.string.use_grant_code))
                        }
                    }

                    if (loginError != null) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(12.dp))
                                .background(palette.red.copy(alpha = 0.11f))
                                .padding(horizontal = 14.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Warning,
                                contentDescription = null,
                                tint = palette.red,
                                modifier = Modifier.size(16.dp),
                            )
                            Text(
                                text = stringResource(loginError),
                                style = MaterialTheme.typography.bodySmall,
                                color = palette.red,
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun GrantEntryDialog(
    busy: Boolean,
    submit: suspend (String) -> Boolean,
    scan: () -> Unit,
    close: () -> Unit,
) {
    var code by remember { mutableStateOf("") }
    val scope = rememberCoroutineScope()
    AlertDialog(
        onDismissRequest = { if (!busy) close() },
        title = { Text(stringResource(R.string.use_grant_code)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = code,
                    onValueChange = { code = it },
                    label = { Text(stringResource(R.string.paste_grant_code)) },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    enabled = !busy,
                    maxLines = 3,
                )
                TextButton(onClick = scan, enabled = !busy) {
                    Text(stringResource(R.string.scan_code))
                }
            }
        },
        confirmButton = {
            TextButton(
                onClick = { scope.launch { if (submit(code)) close() } },
                enabled = !busy && code.isNotBlank(),
            ) { Text(stringResource(R.string.connect_action)) }
        },
        dismissButton = {
            TextButton(onClick = close, enabled = !busy) { Text(stringResource(R.string.cancel)) }
        },
    )
}
