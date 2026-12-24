package app.ruxhop.android.ui

import android.text.format.Formatter
import androidx.annotation.StringRes
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.Send
import androidx.compose.material.icons.rounded.Computer
import androidx.compose.material.icons.rounded.Language
import androidx.compose.material.icons.rounded.Laptop
import androidx.compose.material.icons.rounded.NorthEast
import androidx.compose.material.icons.rounded.Smartphone
import androidx.compose.material.icons.rounded.SouthWest
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ruxhop.android.R
import app.ruxhop.android.core.Center
import app.ruxhop.android.core.oauthProviderIds
import app.ruxhop.android.core.Device
import app.ruxhop.android.ui.theme.RuxHopUi
import java.text.DateFormat
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

@Composable
internal fun GroupedCard(
    modifier: Modifier = Modifier,
    cornerRadius: Dp = 14.dp,
    borderWidth: Dp = 0.75.dp,
    containerColor: Color = RuxHopUi.palette.cardBackground,
    content: @Composable ColumnScope.() -> Unit,
) {
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(cornerRadius),
        color = containerColor,
        border = BorderStroke(borderWidth, RuxHopUi.palette.cardBorder),
    ) {
        Column(content = content)
    }
}

@Composable
internal fun SectionHeader(
    text: String,
    modifier: Modifier = Modifier,
    trailing: @Composable (() -> Unit)? = null,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(start = 16.dp, end = 16.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelMedium.copy(
                fontSize = 13.sp,
                fontWeight = FontWeight.Normal,
            ),
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.weight(1f),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        trailing?.invoke()
    }
}

@Composable
internal fun SectionFooter(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text,
        style = MaterialTheme.typography.bodySmall.copy(fontSize = 12.sp, lineHeight = 16.sp),
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = modifier.padding(start = 16.dp, end = 16.dp, top = 6.dp),
    )
}

@Composable
internal fun InsetDivider(startPadding: Dp = 16.dp) {
    HorizontalDivider(
        modifier = Modifier.padding(start = startPadding),
        thickness = 0.5.dp,
        color = RuxHopUi.palette.divider,
    )
}

@Composable
internal fun InlineTopBar(
    title: String,
    modifier: Modifier = Modifier,
    showDivider: Boolean = true,
    leading: @Composable RowScope.() -> Unit = {},
    trailing: @Composable RowScope.() -> Unit = {},
) {
    val palette = RuxHopUi.palette
    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(palette.groupedBackground)
            .statusBarsPadding(),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(48.dp)
                .padding(horizontal = 8.dp),
        ) {
            Row(
                modifier = Modifier.align(Alignment.CenterStart),
                verticalAlignment = Alignment.CenterVertically,
                content = leading,
            )
            Text(
                text = title,
                style = MaterialTheme.typography.titleMedium.copy(
                    fontSize = 17.sp,
                    fontWeight = FontWeight.SemiBold,
                ),
                color = MaterialTheme.colorScheme.onSurface,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.align(Alignment.Center),
            )
            Row(
                modifier = Modifier.align(Alignment.CenterEnd),
                verticalAlignment = Alignment.CenterVertically,
                content = trailing,
            )
        }
        if (showDivider) {
            HorizontalDivider(thickness = 0.5.dp, color = palette.divider)
        }
    }
}

@Composable
internal fun CircularIconButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = 36.dp,
    containerColor: Color = RuxHopUi.palette.tertiaryFill,
    border: BorderStroke? = null,
    enabled: Boolean = true,
    content: @Composable BoxScope.() -> Unit,
) {
    Surface(
        onClick = onClick,
        enabled = enabled,
        modifier = modifier.size(size),
        shape = CircleShape,
        color = containerColor,
        border = border,
    ) {
        Box(contentAlignment = Alignment.Center, content = content)
    }
}

@Composable
internal fun <T> SegmentedControl(
    items: List<T>,
    selected: T,
    onSelect: (T) -> Unit,
    label: @Composable (T) -> String,
    modifier: Modifier = Modifier,
) {
    val palette = RuxHopUi.palette
    val trackShape = RoundedCornerShape(9.dp)
    val thumbShape = RoundedCornerShape(7.dp)
    val thumbColor = if (palette.isDark) Color(0xFF3A3A3C) else Color.White

    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(trackShape)
            .background(palette.tertiaryFill)
            .padding(2.dp),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        items.forEach { item ->
            val isSelected = item == selected
            Box(
                modifier = Modifier
                    .weight(1f)
                    .defaultMinSize(minHeight = 32.dp)
                    .then(
                        if (isSelected) {
                            Modifier
                                .shadow(
                                    elevation = if (palette.isDark) 0.dp else 1.dp,
                                    shape = thumbShape,
                                    ambientColor = Color.Black.copy(alpha = 0.12f),
                                    spotColor = Color.Black.copy(alpha = 0.12f),
                                )
                                .clip(thumbShape)
                                .background(thumbColor)
                        } else {
                            Modifier.clip(thumbShape)
                        },
                    )
                    .clickable { onSelect(item) }
                    .padding(horizontal = 8.dp, vertical = 6.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = label(item),
                    style = MaterialTheme.typography.labelLarge.copy(
                        fontSize = 13.sp,
                        fontWeight = if (isSelected) FontWeight.SemiBold else FontWeight.Medium,
                    ),
                    color = MaterialTheme.colorScheme.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

internal fun providerLabel(provider: String, login: Boolean = false): Int = when (provider) {
    "linuxdo" -> if (login) R.string.login_linuxdo else R.string.provider_linuxdo
    "github" -> if (login) R.string.login_github else R.string.provider_github
    "google" -> if (login) R.string.login_google else R.string.provider_google
    else -> error("Unsupported OAuth provider")
}

@Composable
internal fun ProviderIcon(provider: String, size: Dp = 18.dp) {
    if (provider == "linuxdo") {
        Image(
            painter = painterResource(R.drawable.ic_linuxdo),
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = Modifier
                .size(size)
                .clip(CircleShape)
                .border(0.75.dp, MaterialTheme.colorScheme.onSurface.copy(alpha = 0.12f), CircleShape),
        )
    } else {
        Image(
            painter = painterResource(if (provider == "google") R.drawable.ic_google else R.drawable.ic_github),
            contentDescription = null,
            contentScale = ContentScale.Fit,
            colorFilter = if (provider == "google") null else ColorFilter.tint(MaterialTheme.colorScheme.onSurface),
            modifier = Modifier.size(size),
        )
    }
}

@Composable
internal fun LocalDeviceRow(
    name: String,
    statusText: String,
    modifier: Modifier = Modifier,
) {
    val palette = RuxHopUi.palette
    val accent = MaterialTheme.colorScheme.primary
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(modifier = Modifier.size(38.dp)) {
            Box(
                modifier = Modifier
                    .size(38.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(accent.copy(alpha = 0.14f)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Rounded.Smartphone,
                    contentDescription = null,
                    tint = accent,
                    modifier = Modifier.size(18.dp),
                )
            }
            Box(
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .offset(x = 2.dp, y = 2.dp)
                    .size(10.dp)
                    .clip(CircleShape)
                    .background(palette.green)
                    .border(2.dp, palette.cardBackground, CircleShape),
            )
        }

        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = name,
                    style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                    color = MaterialTheme.colorScheme.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                Box(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(accent.copy(alpha = 0.14f))
                        .padding(horizontal = 7.dp, vertical = 2.dp),
                ) {
                    Text(
                        text = stringResource(R.string.this_device),
                        style = MaterialTheme.typography.labelSmall.copy(
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                        ),
                        color = accent,
                        maxLines = 1,
                    )
                }
            }
            Text(
                text = statusText,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
internal fun DeviceRowView(
    device: Device,
    center: Center? = null,
    showChevron: Boolean = false,
    activity: String? = null,
    modifier: Modifier = Modifier,
) {
    val palette = RuxHopUi.palette
    val accent = MaterialTheme.colorScheme.primary
    val subtitle = deviceRouteSubtitle(device, center)
    val rowAlpha = if (device.online) 1f else 0.72f

    Row(
        modifier = modifier
            .fillMaxWidth()
            .alpha(rowAlpha),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(modifier = Modifier.size(38.dp)) {
            Box(
                modifier = Modifier
                    .size(38.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(if (device.online) accent.copy(alpha = 0.14f) else palette.tertiaryFill),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = deviceKindIcon(device.kind),
                    contentDescription = null,
                    tint = if (device.online) accent else MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.size(18.dp),
                )
            }
            if (device.online) {
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .offset(x = 2.dp, y = 2.dp)
                        .size(10.dp)
                        .clip(CircleShape)
                        .background(palette.green)
                        .border(2.dp, palette.cardBackground, CircleShape),
                )
            }
        }

        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(
                text = device.name,
                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
                color = if (device.online) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }

        if (activity != null) {
            Text(text = activity, style = MaterialTheme.typography.labelMedium, color = accent)
        } else device.latencyMs?.let { ms ->
            Text(
                text = stringResource(R.string.latency_only, ms),
                style = MaterialTheme.typography.labelMedium.copy(
                    fontWeight = FontWeight.Medium,
                    fontFeatureSettings = "tnum",
                ),
                color = if (ms < 120L) palette.green else palette.orange,
            )
        }

        if (showChevron) {
            Icon(
                imageVector = Icons.AutoMirrored.Rounded.Send,
                contentDescription = null,
                tint = if (device.online) accent else MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.size(16.dp),
            )
        }
    }
}

@Composable
internal fun EmptyStateCard(
    icon: ImageVector,
    title: String,
    subtitle: String? = null,
    actionTitle: String? = null,
    actionIcon: ImageVector? = null,
    onAction: (() -> Unit)? = null,
    secondaryActionTitle: String? = null,
    secondaryActionIcon: ImageVector? = null,
    onSecondaryAction: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 28.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.size(36.dp),
        )
        Text(
            text = title,
            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
            color = MaterialTheme.colorScheme.onSurface,
            textAlign = TextAlign.Center,
        )
        if (subtitle != null) {
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
        }
        if (actionTitle != null && onAction != null) {
            Row(
                modifier = Modifier.padding(top = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Button(
                    onClick = onAction,
                    shape = CircleShape,
                    contentPadding = PaddingValues(horizontal = 18.dp, vertical = 9.dp),
                ) {
                    if (actionIcon != null) {
                        Icon(actionIcon, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                    }
                    Text(actionTitle, fontWeight = FontWeight.SemiBold, maxLines = 1)
                }
                if (secondaryActionTitle != null && onSecondaryAction != null) {
                    OutlinedButton(
                        onClick = onSecondaryAction,
                        shape = CircleShape,
                        colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.onSurface),
                        contentPadding = PaddingValues(horizontal = 18.dp, vertical = 9.dp),
                    ) {
                        if (secondaryActionIcon != null) {
                            Icon(secondaryActionIcon, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(6.dp))
                        }
                        Text(secondaryActionTitle, fontWeight = FontWeight.Medium, maxLines = 1)
                    }
                }
            }
        }
    }
}

@Composable
internal fun DirectionBadge(incoming: Boolean) {
    val palette = RuxHopUi.palette
    val accent = MaterialTheme.colorScheme.primary
    Box(
        modifier = Modifier
            .size(34.dp)
            .clip(RoundedCornerShape(9.dp))
            .background(if (incoming) accent.copy(alpha = 0.14f) else palette.tertiaryFill),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = if (incoming) Icons.Rounded.SouthWest else Icons.Rounded.NorthEast,
            contentDescription = null,
            tint = if (incoming) accent else MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.size(16.dp),
        )
    }
}

@Composable
internal fun SmallSpinner(color: Color = MaterialTheme.colorScheme.primary) {
    CircularProgressIndicator(
        modifier = Modifier.size(16.dp),
        strokeWidth = 2.dp,
        color = color,
    )
}

internal fun deviceKindIcon(kind: String): ImageVector = when (kind) {
    "phone" -> Icons.Rounded.Smartphone
    "web" -> Icons.Rounded.Language
    "laptop" -> Icons.Rounded.Laptop
    else -> Icons.Rounded.Computer
}

@StringRes
internal fun resolveRouteLabelRes(raw: String, center: Center?): Int {
    if (raw == "privateRelay" && center?.isOfficial == true) {
        return if (center.pool?.source == "community") R.string.route_community_relay
        else R.string.route_official_relay
    }
    return when (raw) {
        "lan" -> R.string.route_lan
        "direct", "internet" -> R.string.route_direct
        "virtualDirect" -> R.string.route_virtual_direct
        "relay" -> R.string.route_relay
        "publicRelay" -> R.string.route_public_relay
        "privateRelay" -> R.string.route_private_relay
        else -> R.string.route_pending
    }
}

@Composable
internal fun deviceRouteLabel(device: Device, center: Center?): String {
    val rawRoute = device.link?.label ?: device.route
    if (device.online && rawRoute != null) {
        return stringResource(resolveRouteLabelRes(rawRoute, center))
    }
    if (device.centerOnline) return stringResource(R.string.route_center_pending)
    return stringResource(if (device.online || device.probing) R.string.route_pending else R.string.status_offline)
}

@Composable
internal fun deviceRouteSubtitle(device: Device, center: Center?): String {
    if (device.online || device.centerOnline) {
        return deviceRouteLabel(device, center)
    }
    val last = device.last
    if (last != null && last > 0L) {
        return stringResource(R.string.last_seen, timeLabel(last))
    }
    return stringResource(R.string.status_offline)
}

@Composable
internal fun deviceConnectionLabel(device: Device, center: Center?): String {
    if (!device.online && !device.centerOnline) return stringResource(R.string.status_offline)
    val label = deviceRouteLabel(device, center)
    val rtt = device.link?.rttMs
    return if (rtt != null) stringResource(R.string.route_latency, label, rtt) else label
}

@Composable
internal fun centerDisplayAccount(center: Center): String {
    for (key in oauthProviderIds) {
        val handle = center.identities?.get(key)?.trim()
        if (!handle.isNullOrEmpty()) return handle
    }
    if (center.isGeneratedAccount) {
        center.linkedProviders.firstOrNull()?.let { provider ->
            return stringResource(R.string.provider_account, stringResource(providerLabel(provider)))
        }
    }
    return center.account
}

@Composable
internal fun centerDisplayHost(center: Center): String {
    if (center.isOfficial) return stringResource(R.string.service_official)
    return center.hostLabel ?: center.url
}

@Composable
internal fun sizeLabel(bytes: Long): String = Formatter.formatShortFileSize(LocalContext.current, bytes)

@Composable
internal fun speedLabel(bytesPerSec: Double): String {
    val rounded = kotlin.math.round(bytesPerSec).toLong().coerceAtLeast(0L)
    return stringResource(
        R.string.transfer_speed,
        Formatter.formatShortFileSize(LocalContext.current, rounded),
    )
}

@Composable
internal fun etaLabel(etaSeconds: Long?): String? {
    if (etaSeconds == null) return null
    return when {
        etaSeconds <= 1L -> stringResource(R.string.eta_almost)
        etaSeconds < 60L -> stringResource(R.string.eta_seconds, etaSeconds)
        else -> stringResource(R.string.eta_minutes, (etaSeconds + 59L) / 60L)
    }
}

internal fun timeLabel(seconds: Long): String = DateFormat.getDateTimeInstance(
    DateFormat.SHORT,
    DateFormat.SHORT,
).format(Date(seconds * 1_000L))

internal fun clockTimeLabel(seconds: Long): String =
    SimpleDateFormat("HH:mm", Locale.getDefault()).format(Date(seconds * 1_000L))

internal fun dateClockLabel(seconds: Long): String =
    SimpleDateFormat("MM/dd HH:mm", Locale.getDefault()).format(Date(seconds * 1_000L))
