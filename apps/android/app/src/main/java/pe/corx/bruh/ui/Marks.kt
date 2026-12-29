// Provider and client logos generated from the computer's own assets (`mobile/marks.sh`), with graceful fallbacks.
package pe.corx.bruh.ui

import android.content.Context
import android.graphics.BitmapFactory
import android.util.Base64
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.serialization.Serializable
import pe.corx.bruh.link.Agent
import pe.corx.bruh.link.Setup
import pe.corx.bruh.link.Words
import pe.corx.bruh.logic.foldText

@Serializable
private data class LanguageRule(
    val logo: String = "",
    val mark: String = "",
    val tone: Long = 0L,
)

@Serializable
private data class MarkRules(
    val filled: List<String> = emptyList(),
    val mono: List<String> = emptyList(),
    val large: List<String> = emptyList(),
    val languages: Map<String, LanguageRule> = emptyMap(),
)

private object MarkCache {
    private var loaded = false
    var rules = MarkRules()
        private set
    private val bitmaps = mutableMapOf<String, ImageBitmap?>()

    fun rules(context: Context): MarkRules {
        if (!loaded) {
            loaded = true
            rules = runCatching {
                context.assets.open("marks/marks.json").bufferedReader().use { Words.decodeFromString(MarkRules.serializer(), it.readText()) }
            }.getOrDefault(MarkRules())
        }
        return rules
    }

    fun bitmap(context: Context, key: String): ImageBitmap? {
        if (key.isEmpty() || '/' in key) return null
        return bitmaps.getOrPut(key) {
            runCatching {
                context.assets.open("marks/$key.png").use { BitmapFactory.decodeStream(it)?.asImageBitmap() }
            }.getOrNull()
        }
    }

    fun sent(key: String, base64: String?): ImageBitmap? {
        if (base64.isNullOrEmpty()) return null
        val cacheKey = "sent/$key/${base64.hashCode()}"
        return bitmaps.getOrPut(cacheKey) {
            runCatching {
                val bytes = Base64.decode(base64, Base64.DEFAULT)
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.asImageBitmap()
            }.getOrNull()
        }
    }
}

private val CLIENTS = listOf("claude", "codex", "devin", "cursor", "grok", "antigravity", "opencode")

fun hasClientMark(context: Context, client: String?): Boolean =
    !client.isNullOrEmpty() && MarkCache.bitmap(context, client) != null

/** Maps a plan provider name (e.g. "Claude", "ChatGPT", "Codex") to its mark key. */
fun providerKey(name: String): String? {
    val low = name.lowercase()
    return if ("chatgpt" in low || "openai" in low) "codex" else CLIENTS.firstOrNull { it in low }
}

/** A client mark drawn with the computer's rules: monochrome marks take the theme ink. */
@Composable fun ClientMark(client: String, size: Dp = 20.dp, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val rules = remember(context) { MarkCache.rules(context) }
    val picture = remember(context, client) { MarkCache.bitmap(context, client) }
    if (picture != null) {
        val drawn = size * if (client in rules.large) 1.22f else 0.96f
        val filter = if (client in rules.mono) ColorFilter.tint(inks.ink) else null
        Box(modifier.size(size).clearAndSetSemantics { }, contentAlignment = Alignment.Center) {
            Image(picture, null, Modifier.size(drawn), contentScale = ContentScale.Fit, colorFilter = filter)
        }
    }
}

private fun fallbackAppIcon(name: String): ImageVector {
    val folded = foldText(name)
    return when {
        "automation" in folded -> Icons.Rounded.Schedule
        "web" in folded || "search" in folded -> Icons.Rounded.Public
        "imag" in folded -> Icons.Rounded.Image
        "document" in folded -> Icons.Rounded.Description
        "hotline" in folded -> Icons.Rounded.Phone
        "safety" in folded -> Icons.Rounded.Shield
        "terminal" in folded -> Icons.Rounded.Terminal
        "finder" in folded || "archiv" in folded -> Icons.Rounded.Folder
        "pantall" in folded || "screen" in folded -> Icons.Rounded.DesktopMac
        "map" in folded -> Icons.Rounded.Place
        "lienzo" in folded || "canvas" in folded -> Icons.Rounded.Draw
        "skill" in folded -> Icons.Rounded.AutoAwesome
        else -> Icons.Rounded.Build
    }
}

/** Connector / app logo: bundled mark on white tile, computer-sent icon, or Material symbol fallback. */
@Composable fun AppMark(name: String, setup: Setup?, size: Dp = 26.dp, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val key = remember(name, setup) { setup?.key(name) ?: name.lowercase() }
    val rules = remember(context) { MarkCache.rules(context) }
    val bundled = remember(context, key) { MarkCache.bitmap(context, key) }
    val sent = remember(key, setup?.icons) { if (bundled == null) MarkCache.sent(key, setup?.icons?.get(key)) else null }
    val tile = RoundedCornerShape(size * 0.24f)
    Box(modifier.size(size).clearAndSetSemantics { }, contentAlignment = Alignment.Center) {
        when {
            bundled != null -> {
                val pad = if (key in rules.filled) 0.dp else size * 0.095f
                Box(
                    Modifier.fillMaxSize().clip(tile).background(Color.White)
                        .border(0.6.dp, inks.ink.copy(alpha = 0.09f), tile).padding(pad),
                    contentAlignment = Alignment.Center,
                ) {
                    Image(bundled, null, Modifier.fillMaxSize(), contentScale = ContentScale.Fit)
                }
            }
            sent != null -> {
                Image(sent, null, Modifier.fillMaxSize(), contentScale = ContentScale.Fit)
            }
            else -> {
                Box(
                    Modifier.fillMaxSize().clip(tile).background(inks.ink.copy(alpha = 0.08f)),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(fallbackAppIcon(name), null, Modifier.size(size * 0.56f), inks.ink)
                }
            }
        }
    }
}

/** Provider logo for quota/limits sections, falling back to a deterministic face when unknown. */
@Composable fun ProviderLogo(name: String, size: Dp = 26.dp, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val key = remember(name) { providerKey(name) }
    val hasPicture = remember(context, key) { key != null && MarkCache.bitmap(context, key) != null }
    if (key != null && hasPicture) ClientMark(key, size, modifier)
    else AgentFace(name, size, modifier)
}

/** Agent head with a tiny client mark badge at its bottom-right corner when available. */
@Composable fun AgentAvatar(colors: List<Long>, client: String?, size: Dp = 36.dp, modifier: Modifier = Modifier, work: Boolean = false) {
    val context = LocalContext.current
    val hasMark = remember(context, client) { !client.isNullOrEmpty() && MarkCache.bitmap(context, client) != null }
    Box(modifier.size(size)) {
        AgentHead(colors, size, work = work)
        if (hasMark && client != null) {
            val badge = maxOf(size * 0.44f, 14.dp)
            Box(
                Modifier.align(Alignment.BottomEnd).offset(x = badge * 0.22f, y = badge * 0.14f)
                    .size(badge).clip(CircleShape).background(inks.card).border(0.8.dp, inks.line, CircleShape),
                contentAlignment = Alignment.Center,
            ) {
                ClientMark(client, badge * 0.72f)
            }
        }
    }
}

/** What a file ends in, as the computer reads it to name its language. */
fun fileEnding(path: String): String {
    val cut = path.lastIndexOfAny(charArrayOf('.', '/', '\\'))
    return if (cut >= 0) path.substring(cut + 1).lowercase() else path.lowercase()
}

/** Language badge of a file: bundled language logo on its brand colour, two letters when it has none, or a document icon. */
@Composable fun LanguageMark(path: String, size: Dp = 28.dp, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val rules = remember(context) { MarkCache.rules(context) }
    val rule = remember(rules, path) { rules.languages[fileEnding(path)] }
    if (rule != null) {
        val tone = rule.tone
        val r = ((tone shr 16) and 0xFF).toInt()
        val g = ((tone shr 8) and 0xFF).toInt()
        val b = (tone and 0xFF).toInt()
        val lightBg = r * 30 + g * 59 + b * 11 > 17_000
        val fg = if (lightBg) Color.Black else Color.White
        val logo = remember(context, rule.logo) {
            if (rule.logo.isNotEmpty()) MarkCache.bitmap(context, "lang-${rule.logo}") else null
        }
        val tile = RoundedCornerShape(size * 0.26f)
        Box(
            modifier.size(size).clip(tile).background(Color(tone or 0xFF000000L)).clearAndSetSemantics { },
            contentAlignment = Alignment.Center,
        ) {
            if (logo != null) {
                Image(logo, null, Modifier.size(size * 0.64f), contentScale = ContentScale.Fit, colorFilter = ColorFilter.tint(fg))
            } else {
                Text(
                    rule.mark,
                    color = fg,
                    fontSize = (size.value * 0.44f).sp,
                    fontWeight = FontWeight.ExtraBold,
                    maxLines = 1,
                )
            }
        }
    } else {
        Box(modifier.size(size).clearAndSetSemantics { }, contentAlignment = Alignment.Center) {
            Icon(Icons.Rounded.Description, null, Modifier.size(size * 0.78f), inks.soft)
        }
    }
}

@Composable fun AgentAvatar(agent: Agent, size: Dp = 36.dp, modifier: Modifier = Modifier, work: Boolean = false) =
    AgentAvatar(agent.colors, agent.client, size, modifier, work)
