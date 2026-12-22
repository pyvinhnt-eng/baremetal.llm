package org.baremetal.llm.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * Project visual identity: near-black background, muted phosphor-green
 * accent, amber warnings, red reserved for genuine errors, soft-grey metadata
 * and thin borders; a light counterpart uses the same restrained palette.
 */
data class BmllmPalette(
    val background: Color,
    val surface: Color,
    val card: Color,
    val cardElevated: Color,
    val border: Color,
    val primary: Color,
    val dim: Color,
    val amber: Color,
    val error: Color,
    val metadata: Color,
    val success: Color,
)

val DarkPalette = BmllmPalette(
    background = Color(0xFF060908),
    surface = Color(0xFF0A0F0D),
    card = Color(0xFF0E1512),
    cardElevated = Color(0xFF121B17),
    border = Color(0xFF1F2C26),
    primary = Color(0xFF7CC7A0),
    dim = Color(0xFF4E6E5E),
    amber = Color(0xFFD9A54A),
    error = Color(0xFFE06C6C),
    metadata = Color(0xFF8A9C92),
    success = Color(0xFF8ED1A8),
)

val LightPalette = BmllmPalette(
    background = Color(0xFFF4F6F1),
    surface = Color(0xFFFBFCF9),
    card = Color(0xFFEDF2EB),
    cardElevated = Color(0xFFE5ECE3),
    border = Color(0xFFC5D0C6),
    primary = Color(0xFF1F6B4A),
    dim = Color(0xFF5E7D6B),
    amber = Color(0xFF8A5A00),
    error = Color(0xFFB3261E),
    metadata = Color(0xFF53645A),
    success = Color(0xFF2B7A50),
)

val LocalBmllmPalette = staticCompositionLocalOf { DarkPalette }

private val BmllmTypography = Typography(
    headlineSmall = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Bold,
        fontSize = 24.sp,
        lineHeight = 30.sp,
        letterSpacing = (-0.4).sp,
    ),
    titleLarge = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Bold,
        fontSize = 21.sp,
        lineHeight = 27.sp,
        letterSpacing = (-0.2).sp,
    ),
    titleMedium = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.SemiBold,
        fontSize = 16.sp,
        lineHeight = 22.sp,
    ),
    titleSmall = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.SemiBold,
        fontSize = 13.sp,
        lineHeight = 18.sp,
        letterSpacing = 0.8.sp,
    ),
    bodyLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 16.sp,
        lineHeight = 24.sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 14.sp,
        lineHeight = 21.sp,
    ),
    bodySmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 12.sp,
        lineHeight = 17.sp,
    ),
    labelLarge = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Medium,
        fontSize = 13.sp,
        lineHeight = 18.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Medium,
        fontSize = 12.sp,
        lineHeight = 16.sp,
    ),
    labelSmall = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Medium,
        fontSize = 10.sp,
        lineHeight = 14.sp,
        letterSpacing = 0.7.sp,
    ),
)

private val BmllmShapes = Shapes(
    extraSmall = RoundedCornerShape(2.dp),
    small = RoundedCornerShape(3.dp),
    medium = RoundedCornerShape(4.dp),
    large = RoundedCornerShape(4.dp),
    extraLarge = RoundedCornerShape(4.dp),
)

fun resolveDarkTheme(themeMode: String, systemDark: Boolean): Boolean = when (themeMode) {
    "dark" -> true
    "light" -> false
    else -> systemDark
}

private val DarkColors = darkColorScheme(
    primary = DarkPalette.primary,
    onPrimary = Color(0xFF04120B),
    primaryContainer = Color(0xFF123326),
    onPrimaryContainer = Color(0xFFB7E8CE),
    secondary = DarkPalette.metadata,
    onSecondary = Color(0xFF0A1210),
    secondaryContainer = Color(0xFF1A2822),
    onSecondaryContainer = Color(0xFFD0DDD5),
    tertiary = DarkPalette.amber,
    onTertiary = Color(0xFF1F1604),
    tertiaryContainer = Color(0xFF3A2B10),
    onTertiaryContainer = Color(0xFFFFE2B0),
    background = DarkPalette.background,
    onBackground = Color(0xFFDCE8E0),
    surface = DarkPalette.surface,
    onSurface = Color(0xFFDCE8E0),
    surfaceVariant = DarkPalette.card,
    onSurfaceVariant = Color(0xFFC2D1C8),
    outline = DarkPalette.border,
    outlineVariant = Color(0xFF17231E),
    error = DarkPalette.error,
    onError = Color(0xFF250606),
    errorContainer = Color(0xFF3A1414),
    onErrorContainer = Color(0xFFFFD7D7),
    scrim = Color(0xCC000000),
)

private val LightColors = lightColorScheme(
    primary = LightPalette.primary,
    onPrimary = Color.White,
    primaryContainer = Color(0xFFCDEBD9),
    onPrimaryContainer = Color(0xFF0A3523),
    secondary = LightPalette.metadata,
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFDCE6DF),
    onSecondaryContainer = Color(0xFF1C2B22),
    tertiary = LightPalette.amber,
    onTertiary = Color.White,
    tertiaryContainer = Color(0xFFF3E2BC),
    onTertiaryContainer = Color(0xFF3E2A00),
    background = LightPalette.background,
    onBackground = Color(0xFF14201A),
    surface = LightPalette.surface,
    onSurface = Color(0xFF14201A),
    surfaceVariant = LightPalette.card,
    onSurfaceVariant = Color(0xFF3F5046),
    outline = LightPalette.border,
    outlineVariant = Color(0xFFD8E1D8),
    error = LightPalette.error,
    onError = Color.White,
    errorContainer = Color(0xFFF9DEDC),
    onErrorContainer = Color(0xFF410E0B),
    scrim = Color(0x66000000),
)

@Composable
fun BmllmTheme(themeMode: String, content: @Composable () -> Unit) {
    val dark = resolveDarkTheme(themeMode, isSystemInDarkTheme())
    val palette = if (dark) DarkPalette else LightPalette
    CompositionLocalProvider(LocalBmllmPalette provides palette) {
        MaterialTheme(
            colorScheme = if (dark) DarkColors else LightColors,
            typography = BmllmTypography,
            shapes = BmllmShapes,
            content = content,
        )
    }
}
