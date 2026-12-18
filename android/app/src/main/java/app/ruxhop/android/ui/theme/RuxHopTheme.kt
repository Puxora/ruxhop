package app.ruxhop.android.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

private val Ivory = Color(0xFFFFFFFF)
private val Ink = Color(0xFF18181B)
private val LightBackground = Color(0xFFF2F2F7)
private val LightAccent = Color(0xFFCD390D)
private val MutedInk = Color(0xFF56565E)
private val DarkBackground = Color(0xFF121214)
private val DarkSurface = Color(0xFF1F1F22)
private val DarkAccent = Color(0xFFFF7544)
private val DarkText = Color(0xFFF5F5F7)

private val light = lightColorScheme(
    primary = LightAccent,
    onPrimary = Ivory,
    primaryContainer = Color(0xFFFFDED1),
    onPrimaryContainer = Color(0xFF631600),
    background = LightBackground,
    onBackground = Ink,
    surface = Ivory,
    onSurface = Ink,
    surfaceVariant = Color(0xFFE9E9EF),
    onSurfaceVariant = MutedInk,
    outline = Color(0xFF74747E),
    outlineVariant = Color(0xFFDBDBE1),
)

private val dark = darkColorScheme(
    primary = DarkAccent,
    onPrimary = Color(0xFF431000),
    primaryContainer = Color(0xFF56240F),
    onPrimaryContainer = Color(0xFFFFDED1),
    background = DarkBackground,
    onBackground = DarkText,
    surface = DarkSurface,
    onSurface = DarkText,
    surfaceVariant = Color(0xFF303035),
    onSurfaceVariant = Color(0xFFB7B7C2),
    outline = Color(0xFF8B8B94),
    outlineVariant = Color(0xFF43434A),
)

internal object Spacing {
    val small = 8.dp
    val medium = 12.dp
    val content = 16.dp
    val section = 24.dp
    val large = 32.dp
}

internal val qrSurface = Ivory

private val mobileShapes = Shapes(
    small = RoundedCornerShape(10.dp),
    medium = RoundedCornerShape(14.dp),
    large = RoundedCornerShape(20.dp),
    extraLarge = RoundedCornerShape(24.dp),
)

@Composable
internal fun RuxHopTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = if (isSystemInDarkTheme()) dark else light,
        shapes = mobileShapes,
        content = content,
    )
}
