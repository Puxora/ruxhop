package app.ruxhop.android.ui

import android.text.format.Formatter
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import app.ruxhop.android.R
import app.ruxhop.android.core.Device
import app.ruxhop.android.ui.theme.Spacing
import java.text.DateFormat
import java.util.Date

@Composable
internal fun Panel(content: @Composable ColumnScope.() -> Unit) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
    ) {
        Column(
            modifier = Modifier.padding(Spacing.content),
            verticalArrangement = Arrangement.spacedBy(Spacing.medium),
            content = content,
        )
    }
}

@Composable
internal fun SectionTitle(@StringRes title: Int) {
    Text(stringResource(title), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
}

@Composable
internal fun EmptyState(icon: ImageVector, @StringRes title: Int, @StringRes description: Int) {
    Box(modifier = Modifier.fillMaxWidth().padding(vertical = Spacing.large), contentAlignment = Alignment.Center) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(Spacing.small),
        ) {
            Icon(icon, contentDescription = null, tint = MaterialTheme.colorScheme.primary)
            Text(stringResource(title), style = MaterialTheme.typography.titleMedium)
            Text(
                stringResource(description),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
        }
    }
}

@Composable
internal fun ActionRow(icon: ImageVector, title: String, detail: String? = null, end: @Composable RowScope.() -> Unit = {}) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Spacing.medium),
    ) {
        Icon(icon, contentDescription = null, tint = MaterialTheme.colorScheme.primary)
        Column(modifier = Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.bodyLarge)
            if (detail != null) {
                Text(detail, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        end()
    }
}

@Composable
internal fun routeSummary(device: Device): String {
    val route = when (device.link?.label ?: device.route) {
        "lan" -> R.string.route_lan
        "direct", "virtualDirect", "internet" -> R.string.route_direct
        "relay", "privateRelay", "publicRelay" -> R.string.route_relay
        else -> null
    }
    if (device.online && route != null) {
        val label = stringResource(route)
        return device.link?.rttMs?.let { stringResource(R.string.route_latency, label, it) } ?: label
    }
    if (device.centerOnline) return stringResource(R.string.route_center_pending)
    if (device.online || device.probing) return stringResource(R.string.route_pending)
    return stringResource(R.string.status_offline)
}

@Composable
internal fun sizeLabel(bytes: Long): String = Formatter.formatShortFileSize(LocalContext.current, bytes)

internal fun timeLabel(seconds: Long): String = DateFormat.getDateTimeInstance(
    DateFormat.SHORT, DateFormat.SHORT,
).format(Date(seconds * 1_000))
