// Black, white and the greys between (or tinted gently by the computer's chosen theme). Shapes and
// movement are Material 3 Expressive; movement goes on springs and stops if the system says so.
package pe.corx.bruh.ui

import android.provider.Settings
import androidx.compose.animation.core.spring
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.UriHandler
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt
import pe.corx.bruh.R
import pe.corx.bruh.link.RoomTheme

/** App appearance preference: follow the system, or force light or dark. */
enum class ThemeMode(val key: String, val label: Int) {
    SYSTEM("system", R.string.theme_system),
    LIGHT("light", R.string.theme_light),
    DARK("dark", R.string.theme_dark);

    companion object {
        fun fromKey(key: String?): ThemeMode = entries.find { it.key == key } ?: SYSTEM
    }
}

@Immutable data class Inks(
    val paper: Color, val card: Color, val ink: Color,
    val rose: Color, val good: Color, val warn: Color,
    val outgoing: Color, val incoming: Color,
) {
    val soft = ink.copy(alpha = 0.66f)
    val faint = ink.copy(alpha = 0.50f)
    val fill = ink.copy(alpha = 0.06f)
    val line = ink.copy(alpha = 0.12f)
}

private val light = Inks(
    Color(0xFFF3F3F3), Color.White, Color(0xFF0B0B0B),
    Color(0xFFC83E4D), Color(0xFF288E56), Color(0xFFD18A1C),
    Color(0xFF7A6BFF), Color(0xFFFF7A59),
)
private val dark = Inks(
    Color(0xFF000000), Color(0xFF17171A), Color(0xFFF4F4F4),
    Color(0xFFFF6B7A), Color(0xFF3CC478), Color(0xFFF0AD3E),
    Color(0xFF8D80FF), Color(0xFFFF8A66),
)

val LocalInks = staticCompositionLocalOf { light }
val LocalReduced = staticCompositionLocalOf { false }
val LocalDark = staticCompositionLocalOf { false }
val inks: Inks @Composable get() = LocalInks.current

fun <T> soft() = spring<T>(dampingRatio = 0.85f, stiffness = 380f)
fun <T> lively() = spring<T>(dampingRatio = 0.6f, stiffness = 520f)

private fun rgb(hex: Long): Color = Color((0xFF000000L or (hex and 0xFFFFFFL)).toInt())

private fun mixRgb(a: Long, b: Long, t: Double): Long {
    var out = 0L
    for (shift in intArrayOf(16, 8, 0)) {
        val x = ((a shr shift) and 0xFFL).toDouble()
        val y = ((b shr shift) and 0xFFL).toDouble()
        out = out or ((x + (y - x) * t).roundToInt().coerceIn(0, 255).toLong() shl shift)
    }
    return out
}

/** Resolves effective [Inks] combining day/night mode with any theme colours sent by the computer. */
fun resolveInks(night: Boolean, computerTheme: RoomTheme?): Inks {
    val base = if (night) dark else light
    val tone = if (night) computerTheme?.dark else computerTheme?.light
    val ground = tone?.ground
    val accent = tone?.accent
    if (ground == null && accent == null) return base
    val paper = ground?.let { rgb(it) } ?: base.paper
    val card = ground?.let { rgb(mixRgb(it, 0xFFFFFFL, if (night) 0.07 else 0.55)) } ?: base.card
    val outgoing = accent?.let { rgb(it) } ?: base.outgoing
    return base.copy(paper = paper, card = card, outgoing = outgoing)
}

@Composable fun Theme(
    mode: ThemeMode = ThemeMode.SYSTEM,
    computerTheme: RoomTheme? = null,
    content: @Composable () -> Unit,
) {
    val systemDark = isSystemInDarkTheme()
    val night = when (mode) {
        ThemeMode.SYSTEM -> systemDark
        ThemeMode.LIGHT -> false
        ThemeMode.DARK -> true
    }
    val c = remember(night, computerTheme) { resolveInks(night, computerTheme) }
    val base = if (night) darkColorScheme() else lightColorScheme()
    val grey = if (night) Color(0xFF232326) else Color(0xFFE9E9E9)
    val scheme = base.copy(
        primary = c.ink, onPrimary = c.card, primaryContainer = grey, onPrimaryContainer = c.ink,
        secondary = c.ink, onSecondary = c.card, secondaryContainer = grey, onSecondaryContainer = c.ink,
        tertiary = c.ink, onTertiary = c.card, tertiaryContainer = grey, onTertiaryContainer = c.ink,
        background = c.paper, onBackground = c.ink, surface = c.paper, onSurface = c.ink, surfaceVariant = grey, onSurfaceVariant = c.soft,
        surfaceContainerLowest = c.card, surfaceContainerLow = c.card, surfaceContainer = c.card, surfaceContainerHigh = c.card,
        surfaceContainerHighest = grey, surfaceTint = Color.Transparent, outline = c.ink.copy(alpha = 0.4f), outlineVariant = c.line,
        error = c.ink, onError = c.card, inverseSurface = c.ink, inverseOnSurface = c.card, inversePrimary = c.card,
    )
    val context = LocalContext.current
    // Compose already follows the scale for its own animations; this is for what is drawn frame by frame.
    val reduced = Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
    val system = LocalUriHandler.current
    // A phone with no browser says nothing instead of closing the app.
    val safe = remember(system) { object : UriHandler { override fun openUri(uri: String) { runCatching { system.openUri(uri) } } } }
    CompositionLocalProvider(
        LocalInks provides c,
        LocalContentColor provides c.ink,
        LocalReduced provides reduced,
        LocalDark provides night,
        LocalUriHandler provides safe,
    ) {
        MaterialExpressiveTheme(colorScheme = scheme, motionScheme = MotionScheme.expressive(), typography = type, content = content)
    }
}

private val type = Typography().let {
    fun TextStyle.sized(size: Int, line: Int, weight: FontWeight = FontWeight.Normal) = copy(fontSize = size.sp, lineHeight = line.sp, fontWeight = weight, letterSpacing = 0.sp)
    it.copy(
        headlineLarge = it.headlineLarge.sized(32, 38, FontWeight.Bold), headlineMedium = it.headlineMedium.sized(28, 34, FontWeight.Bold),
        titleLarge = it.titleLarge.sized(20, 26, FontWeight.SemiBold), titleMedium = it.titleMedium.sized(17, 23, FontWeight.SemiBold),
        titleSmall = it.titleSmall.sized(15, 20, FontWeight.SemiBold), bodyLarge = it.bodyLarge.sized(16, 23), bodyMedium = it.bodyMedium.sized(15, 21),
        bodySmall = it.bodySmall.sized(13, 18), labelLarge = it.labelLarge.sized(15, 20, FontWeight.SemiBold),
        labelMedium = it.labelMedium.sized(13, 17, FontWeight.Medium), labelSmall = it.labelSmall.sized(12, 16, FontWeight.Medium),
    )
}
