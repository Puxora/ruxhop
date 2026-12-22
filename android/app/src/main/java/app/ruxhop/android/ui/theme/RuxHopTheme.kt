package app.ruxhop.android.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

private val LightAccent = Color(0xFFCD390D)
private val DarkAccent = Color(0xFFFF7544)

private val lightScheme = lightColorScheme(
    primary = LightAccent,
    onPrimary = Color.White,
    primaryContainer = Color(0xFFFFDED1),
    onPrimaryContainer = Color(0xFF631600),
    background = Color(0xFFF2F2F7),
    onBackground = Color(0xFF000000),
    surface = Color(0xFFFFFFFF),
    onSurface = Color(0xFF000000),
    surfaceVariant = Color(0xFFE5E5EA),
    onSurfaceVariant = Color(0xFF6C6C70),
    outline = Color(0xFFAEAEB2),
    outlineVariant = Color(0x14000000),
)

private val darkScheme = darkColorScheme(
    primary = DarkAccent,
    onPrimary = Color(0xFF431000),
    primaryContainer = Color(0xFF56240F),
    onPrimaryContainer = Color(0xFFFFDED1),
    background = Color(0xFF000000),
    onBackground = Color(0xFFFFFFFF),
    surface = Color(0xFF1C1C1E),
    onSurface = Color(0xFFFFFFFF),
    surfaceVariant = Color(0xFF2C2C2E),
    onSurfaceVariant = Color(0xFF98989F),
    outline = Color(0xFF636366),
    outlineVariant = Color(0x1FFFFFFF),
)

@Immutable
internal data class IosPalette(
    val groupedBackground: Color,
    val cardBackground: Color,
    val tertiaryFill: Color,
    val cardBorder: Color,
    val divider: Color,
    val tertiaryLabel: Color,
    val green: Color,
    val orange: Color,
    val red: Color,
    val isDark: Boolean,
)

private val lightPalette = IosPalette(
    groupedBackground = Color(0xFFF2F2F7),
    cardBackground = Color(0xFFFFFFFF),
    tertiaryFill = Color(0x1F767680),
    cardBorder = Color(0x0F000000),
    divider = Color(0x59C6C6C8),
    tertiaryLabel = Color(0x4D3C3C43),
    green = Color(0xFF34C759),
    orange = Color(0xFFFF9500),
    red = Color(0xFFFF3B30),
    isDark = false,
)

private val darkPalette = IosPalette(
    groupedBackground = Color(0xFF000000),
    cardBackground = Color(0xFF1C1C1E),
    tertiaryFill = Color(0x3D767680),
    cardBorder = Color(0x1AFFFFFF),
    divider = Color(0x9938383A),
    tertiaryLabel = Color(0x4DEBEBF5),
    green = Color(0xFF30D158),
    orange = Color(0xFFFF9F0A),
    red = Color(0xFFFF453A),
    isDark = true,
)

private val LocalIosPalette = staticCompositionLocalOf { lightPalette }

internal object Spacing {
    val small = 8.dp
    val medium = 12.dp
    val content = 16.dp
    val section = 22.dp
    val large = 32.dp
}

private val mobileShapes = Shapes(
    small = RoundedCornerShape(10.dp),
    medium = RoundedCornerShape(14.dp),
    large = RoundedCornerShape(18.dp),
    extraLarge = RoundedCornerShape(24.dp),
)

internal object RuxHopUi {
    val palette: IosPalette
        @Composable
        @ReadOnlyComposable
        get() = LocalIosPalette.current
}

@Composable
internal fun RuxHopTheme(content: @Composable () -> Unit) {
    val dark = isSystemInDarkTheme()
    val palette = if (dark) darkPalette else lightPalette
    CompositionLocalProvider(LocalIosPalette provides palette) {
        MaterialTheme(
            colorScheme = if (dark) darkScheme else lightScheme,
            shapes = mobileShapes,
            content = content,
        )
    }
}
