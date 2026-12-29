package dev.litelink.android

import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

/** Colors derived directly from Stitch DESIGN.md & Bento Variant 1 ("Soft-Depth / Airy"). */
object LiteLinkColors {
    val AccentAmber = Color(0xFFE07A2B)
    val SuccessLight = Color(0xFF146C2E)
    val SuccessContainerLight = Color(0xFFD7F5DF)
    val OnSuccessContainerLight = Color(0xFF0A421B)
    val SuccessDark = Color(0xFF74DC8D)
    val SuccessContainerDark = Color(0xFF0D5324)
    val OnSuccessContainerDark = Color(0xFFD7F5DF)
}

data class ThemeOption(
    val id: String,
    val label: String,
    val isDark: Boolean,
    val swatchBg: Color,
    val swatchAccent: Color
)

val LITELINK_THEMES = listOf(
    ThemeOption("light", "Daylight Light", false, Color(0xFFF3F3FD), Color(0xFF1D56C9)),
    ThemeOption("dark", "Midnight Dark", true, Color(0xFF11131A), Color(0xFF1D56C9)),
    ThemeOption("amoled", "AMOLED Black", true, Color(0xFF000000), Color(0xFF3B82F6)),
    ThemeOption("ocean", "Ocean Blue", true, Color(0xFF071622), Color(0xFF0EA5E9)),
    ThemeOption("nord", "Nord Frost", true, Color(0xFF2E3440), Color(0xFF88C0D0)),
    ThemeOption("emerald", "Forest Emerald", true, Color(0xFF091A14), Color(0xFF10B981)),
    ThemeOption("sunset", "Sunset Ember", true, Color(0xFF1B1210), Color(0xFFF97316))
)

fun isLightTheme(themeId: String): Boolean = themeId == "light"

private val LightScheme = lightColorScheme(
    primary = Color(0xFF003FA3),
    onPrimary = Color.White,
    primaryContainer = Color(0xFF1D56C9),
    onPrimaryContainer = Color.White,
    secondary = Color(0xFF974900),
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFFFDBC7),
    onSecondaryContainer = Color(0xFF512400),
    background = Color(0xFFF3F3FD),
    onBackground = Color(0xFF191B22),
    surface = Color(0xFFF3F3FD),
    onSurface = Color(0xFF191B22),
    surfaceVariant = Color(0xFFDFE2F2),
    onSurfaceVariant = Color(0xFF434653),
    surfaceContainerLowest = Color.White,
    surfaceContainerLow = Color(0xFFF3F3FD),
    surfaceContainer = Color.White,
    surfaceContainerHigh = Color(0xFFEDEDF7),
    surfaceContainerHighest = Color(0xFFE2E2EC),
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

private val AmoledScheme = darkColorScheme(
    primary = Color(0xFF93C5FD),
    onPrimary = Color(0xFF001F4D),
    primaryContainer = Color(0xFF2563EB),
    onPrimaryContainer = Color.White,
    secondary = Color(0xFFFFB688),
    onSecondary = Color(0xFF512400),
    secondaryContainer = Color(0xFF4A2500),
    onSecondaryContainer = Color(0xFFFFEDE4),
    background = Color(0xFF000000),
    onBackground = Color(0xFFECEFF4),
    surface = Color(0xFF000000),
    onSurface = Color(0xFFECEFF4),
    surfaceVariant = Color(0xFF16181F),
    onSurfaceVariant = Color(0xFFB4BAC8),
    surfaceContainerLowest = Color(0xFF000000),
    surfaceContainerLow = Color(0xFF08090C),
    surfaceContainer = Color(0xFF101218),
    surfaceContainerHigh = Color(0xFF191C24),
    outline = Color(0xFF3E4452),
    outlineVariant = Color(0xFF242833),
    error = Color(0xFFFFB4AB),
    onError = Color(0xFF690005),
)

private val OceanScheme = darkColorScheme(
    primary = Color(0xFF7DD3FC),
    onPrimary = Color(0xFF042F49),
    primaryContainer = Color(0xFF0284C7),
    onPrimaryContainer = Color.White,
    secondary = Color(0xFF5EEAD4),
    onSecondary = Color(0xFF042F2E),
    secondaryContainer = Color(0xFF115E59),
    onSecondaryContainer = Color(0xFFCCFBF1),
    background = Color(0xFF071622),
    onBackground = Color(0xFFE0F2FE),
    surface = Color(0xFF071622),
    onSurface = Color(0xFFE0F2FE),
    surfaceVariant = Color(0xFF132D42),
    onSurfaceVariant = Color(0xFF9AC0D9),
    surfaceContainerLowest = Color(0xFF040E17),
    surfaceContainerLow = Color(0xFF0B2030),
    surfaceContainer = Color(0xFF0F293D),
    surfaceContainerHigh = Color(0xFF16354E),
    outline = Color(0xFF366080),
    outlineVariant = Color(0xFF1F425E),
    error = Color(0xFFFFB4AB),
    onError = Color(0xFF690005),
)

private val NordScheme = darkColorScheme(
    primary = Color(0xFF88C0D0),
    onPrimary = Color(0xFF1E293B),
    primaryContainer = Color(0xFF5E81AC),
    onPrimaryContainer = Color.White,
    secondary = Color(0xFFEBCB8B),
    onSecondary = Color(0xFF3B2F12),
    secondaryContainer = Color(0xFF4C566A),
    onSecondaryContainer = Color(0xFFECEFF4),
    background = Color(0xFF2E3440),
    onBackground = Color(0xFFECEFF4),
    surface = Color(0xFF2E3440),
    onSurface = Color(0xFFECEFF4),
    surfaceVariant = Color(0xFF434C5E),
    onSurfaceVariant = Color(0xFFD8DEE9),
    surfaceContainerLowest = Color(0xFF242933),
    surfaceContainerLow = Color(0xFF333947),
    surfaceContainer = Color(0xFF3B4252),
    surfaceContainerHigh = Color(0xFF434C5E),
    outline = Color(0xFF616E88),
    outlineVariant = Color(0xFF4C566A),
    error = Color(0xFFBF616A),
    onError = Color.White,
)

private val EmeraldScheme = darkColorScheme(
    primary = Color(0xFF6EE7B7),
    onPrimary = Color(0xFF022C22),
    primaryContainer = Color(0xFF059669),
    onPrimaryContainer = Color.White,
    secondary = Color(0xFFFCD34D),
    onSecondary = Color(0xFF422006),
    secondaryContainer = Color(0xFF164E3B),
    onSecondaryContainer = Color(0xFFD1FAE5),
    background = Color(0xFF091A14),
    onBackground = Color(0xFFECFDF5),
    surface = Color(0xFF091A14),
    onSurface = Color(0xFFECFDF5),
    surfaceVariant = Color(0xFF133328),
    onSurfaceVariant = Color(0xFF9AC9B7),
    surfaceContainerLowest = Color(0xFF05110D),
    surfaceContainerLow = Color(0xFF0E241C),
    surfaceContainer = Color(0xFF122C22),
    surfaceContainerHigh = Color(0xFF19392D),
    outline = Color(0xFF2F6652),
    outlineVariant = Color(0xFF1E4A3A),
    error = Color(0xFFFFB4AB),
    onError = Color(0xFF690005),
)

private val SunsetScheme = darkColorScheme(
    primary = Color(0xFFFDBA74),
    onPrimary = Color(0xFF431407),
    primaryContainer = Color(0xFFEA580C),
    onPrimaryContainer = Color.White,
    secondary = Color(0xFFFDA4AF),
    onSecondary = Color(0xFF4C0519),
    secondaryContainer = Color(0xFF5C2819),
    onSecondaryContainer = Color(0xFFFFEDD5),
    background = Color(0xFF1B1210),
    onBackground = Color(0xFFFFF1E6),
    surface = Color(0xFF1B1210),
    onSurface = Color(0xFFFFF1E6),
    surfaceVariant = Color(0xFF362420),
    onSurfaceVariant = Color(0xFFD9B8AA),
    surfaceContainerLowest = Color(0xFF120B0A),
    surfaceContainerLow = Color(0xFF241815),
    surfaceContainer = Color(0xFF2D1E1A),
    surfaceContainerHigh = Color(0xFF3A2722),
    outline = Color(0xFF6E4B40),
    outlineVariant = Color(0xFF4A312A),
    error = Color(0xFFFFB4AB),
    onError = Color(0xFF690005),
)

private fun schemeFor(themeId: String): ColorScheme = when (themeId) {
    "light" -> LightScheme
    "amoled" -> AmoledScheme
    "ocean" -> OceanScheme
    "nord" -> NordScheme
    "emerald" -> EmeraldScheme
    "sunset" -> SunsetScheme
    else -> DarkScheme
}

@Composable
fun LiteLinkTheme(themeId: String, content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = schemeFor(themeId),
        content = content
    )
}
