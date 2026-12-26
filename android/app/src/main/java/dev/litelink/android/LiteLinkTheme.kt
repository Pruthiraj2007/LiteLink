package dev.litelink.android

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

/** Colors derived directly from Stitch DESIGN.md ("LiteLink Design System"). */
object LiteLinkColors {
    val AccentAmber = Color(0xFFE07A2B)
    val SuccessLight = Color(0xFF146C2E)
    val SuccessContainerLight = Color(0xFFD7F5DF)
    val SuccessDark = Color(0xFF74DC8D)
    val SuccessContainerDark = Color(0xFF0D5324)
}

private val LightScheme = lightColorScheme(
    primary = Color(0xFF1D56C9),
    onPrimary = Color.White,
    primaryContainer = Color(0xFFDFE7FD),
    onPrimaryContainer = Color(0xFF003FA3),
    secondary = Color(0xFF974900),
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFFFDBC7),
    onSecondaryContainer = Color(0xFF512400),
    background = Color(0xFFFAF8FF),
    onBackground = Color(0xFF191B22),
    surface = Color(0xFFFAF8FF),
    onSurface = Color(0xFF191B22),
    surfaceVariant = Color(0xFFF3F3FD),
    onSurfaceVariant = Color(0xFF434653),
    surfaceContainerLowest = Color.White,
    surfaceContainerLow = Color(0xFFF3F3FD),
    surfaceContainer = Color(0xFFEDEDF7),
    surfaceContainerHigh = Color(0xFFE7E7F1),
    outline = Color(0xFF737685),
    outlineVariant = Color(0xFFC3C6D6),
    error = Color(0xFFBA1A1A),
    onError = Color.White,
)

private val DarkScheme = darkColorScheme(
    primary = Color(0xFFB3C5FF),
    onPrimary = Color(0xFF002B75),
    primaryContainer = Color(0xFF1D56C9),
    onPrimaryContainer = Color.White,
    secondary = Color(0xFFFFB688),
    onSecondary = Color(0xFF512400),
    secondaryContainer = Color(0xFF733600),
    onSecondaryContainer = Color(0xFFFFEDE4),
    background = Color(0xFF11131A),
    onBackground = Color(0xFFE2E2EC),
    surface = Color(0xFF11131A),
    onSurface = Color(0xFFE2E2EC),
    surfaceVariant = Color(0xFF282A31),
    onSurfaceVariant = Color(0xFFC3C6D6),
    surfaceContainerLowest = Color(0xFF0C0E15),
    surfaceContainerLow = Color(0xFF191B22),
    surfaceContainer = Color(0xFF1D1F27),
    surfaceContainerHigh = Color(0xFF282A31),
    outline = Color(0xFF8D909F),
    outlineVariant = Color(0xFF434653),
    error = Color(0xFFFFB4AB),
    onError = Color(0xFF690005),
)

@Composable
fun LiteLinkTheme(darkTheme: Boolean, content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = if (darkTheme) DarkScheme else LightScheme,
        content = content
    )
}
