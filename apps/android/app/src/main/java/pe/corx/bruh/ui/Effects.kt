// Subtle conversation motion: the wave on send/receive, the gentle swell per message, and arriving streaming words.
package pe.corx.bruh.ui

import android.graphics.RuntimeShader
import android.os.Build
import androidx.annotation.RequiresApi
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlin.math.pow

/** A wave of colour across a conversation: rising from the field on send, falling from the header when an answer arrives. */
@Immutable
data class Surge(val count: Int = 0, val rising: Boolean = true)

private const val WAVE_DURATION_SEC = 1.25f

private const val WAVE_AGSL = """
uniform float2 uSize;
uniform float4 uWave;
uniform float4 uColor;
half4 main(float2 fragCoord) {
    float2 uv = fragCoord / max(uSize, float2(1.0));
    float p = uWave.x;
    float up = uWave.y;
    float t = uWave.z;
    float x = uv.x * uColor.w;
    float y = up > 0.5 ? (1.0 - uv.y) : uv.y;
    float ripple = 0.022 * sin(x * 8.0 + t * 7.0) + 0.012 * sin(x * 19.0 - t * 11.0);
    float d = y - (p * 1.45 - 0.12) - ripple;
    float crest = exp(-d * d * 900.0);
    float body = d < 0.0 ? exp(d * 4.6) : exp(-d * d * 260.0);
    float fade = smoothstep(0.0, 0.08, p) * (1.0 - smoothstep(0.62, 1.0, p));
    float a = clamp(body * 0.34 + crest * 0.22, 0.0, 1.0) * fade * uWave.w;
    float3 c = mix(uColor.rgb, float3(1.0), crest * 0.35);
    return half4(half3(c * a), half(a));
}
"""

/** Draws the soft wave behind messages; requests frames only while a wave is crossing and stays off under reduced motion. */
@Composable
fun WaveField(surge: Surge, modifier: Modifier = Modifier) {
    val reduced = LocalReduced.current
    if (reduced || surge.count <= 0) return
    val night = isSystemInDarkTheme()
    val color = if (surge.rising) inks.outgoing else inks.incoming
    var active by remember { mutableStateOf(false) }
    val progress = remember { mutableFloatStateOf(0f) }

    LaunchedEffect(surge.count) {
        active = true
        progress.floatValue = 0f
        val start = withFrameNanos { it }
        while (true) {
            val elapsed = withFrameNanos { now -> (now - start) / 1e9f }
            val p = (elapsed / WAVE_DURATION_SEC).coerceIn(0f, 1f)
            progress.floatValue = p
            if (p >= 1f) break
        }
        active = false
    }

    if (!active) return
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        WaveShaderCanvas(progress, surge.rising, color, if (night) 0.78f else 0.95f, modifier)
    } else {
        WaveFallbackCanvas(progress, surge.rising, color, if (night) 0.24f else 0.30f, modifier)
    }
}

@RequiresApi(Build.VERSION_CODES.TIRAMISU)
@Composable
private fun WaveShaderCanvas(
    progress: FloatState,
    rising: Boolean,
    color: Color,
    strength: Float,
    modifier: Modifier,
) {
    val shader = remember { RuntimeShader(WAVE_AGSL) }
    Canvas(modifier.fillMaxSize().clearAndSetSemantics { }) {
        val p = progress.floatValue
        if (size.width <= 1f || size.height <= 1f || p <= 0f || p >= 1f) return@Canvas
        val eased = 1f - (1f - p).pow(2.2f)
        shader.setFloatUniform("uSize", size.width, size.height)
        shader.setFloatUniform("uWave", eased, if (rising) 1f else 0f, p * WAVE_DURATION_SEC, strength)
        shader.setFloatUniform("uColor", color.red, color.green, color.blue, size.width / size.height)
        drawRect(ShaderBrush(shader))
    }
}

@Composable
private fun WaveFallbackCanvas(
    progress: FloatState,
    rising: Boolean,
    color: Color,
    strength: Float,
    modifier: Modifier,
) {
    Canvas(modifier.fillMaxSize().clearAndSetSemantics { }) {
        val p = progress.floatValue
        if (size.height <= 1f || p <= 0f || p >= 1f) return@Canvas
        val eased = 1f - (1f - p).pow(2.2f)
        val fade = ((p / 0.08f).coerceIn(0f, 1f)) * (1f - ((p - 0.62f) / 0.38f).coerceIn(0f, 1f))
        val band = size.height * 0.32f
        val crestY = if (rising) size.height * (1.12f - eased * 1.45f) else size.height * (eased * 1.45f - 0.12f)
        val alpha = strength * fade
        val brush = Brush.verticalGradient(
            colors = listOf(Color.Transparent, color.copy(alpha = alpha), Color.Transparent),
            startY = crestY - band,
            endY = crestY + band,
        )
        drawRect(brush)
    }
}

/** Each message gives a subtle hop as the wave passes over it; `place` counts from the end where the wave starts. */
fun Modifier.swell(surge: Surge, place: Int, reduced: Boolean): Modifier = composed {
    val lift = remember { Animatable(0f) }
    val seen = remember { mutableIntStateOf(surge.count) }
    LaunchedEffect(surge.count, reduced) {
        if (reduced || surge.count <= 0 || surge.count == seen.intValue) {
            seen.intValue = surge.count
            return@LaunchedEffect
        }
        seen.intValue = surge.count
        delay(60L + minOf(place, 8) * 70L)
        lift.animateTo(1f, spring(dampingRatio = 0.72f, stiffness = 780f))
        lift.animateTo(0f, spring(dampingRatio = 0.58f, stiffness = 360f))
    }
    graphicsLayer {
        val v = lift.value
        if (v > 0.001f) {
            val scale = 1f + v * 0.022f
            scaleX = scale
            scaleY = scale
            translationY = if (surge.rising) -v * 5.dp.toPx() else v * 4.dp.toPx()
        }
    }
}

/** Animates an optimistically sent message lifting out of the composer into its resting place. */
fun Modifier.launched(reduced: Boolean): Modifier = composed {
    if (reduced) return@composed this
    val progress = remember { Animatable(0f) }
    LaunchedEffect(Unit) {
        progress.animateTo(1f, spring(dampingRatio = 0.76f, stiffness = 420f))
    }
    graphicsLayer {
        val p = progress.value
        alpha = (0.25f + p * 0.75f).coerceIn(0f, 1f)
        val s = 1f + (1f - p) * 0.04f
        scaleX = s
        scaleY = s
        transformOrigin = TransformOrigin(1f, 0.5f)
        translationY = (1f - p) * 38.dp.toPx()
    }
}

private const val REVEAL_MS = 420L
private const val STEP_MS = 4L

private data class ArrivalMark(val count: Int, val atMs: Long, val from: Int)

/** Smoothly reveals newly arrived characters in the live draft while keeping older text untouched. */
@Composable
fun ArrivingAnnotatedText(
    text: AnnotatedString,
    modifier: Modifier = Modifier,
    style: TextStyle = MaterialTheme.typography.bodyLarge,
    align: TextAlign? = null,
) {
    val reduced = LocalReduced.current
    if (reduced) {
        Text(text, modifier, style = style, textAlign = align)
        return
    }
    val baseColor = if (style.color != Color.Unspecified) style.color else LocalContentColor.current
    var marks by remember { mutableStateOf<List<ArrivalMark>>(emptyList()) }
    // If a long draft is already on screen when opened, reveal only what arrives next.
    var lastCount by remember { mutableIntStateOf(if (text.length > 48) text.length else 0) }
    var settled by remember { mutableStateOf(true) }
    val clockMs = remember { mutableLongStateOf(0L) }
    val blockRise = remember { Animatable(if (text.length > 48) 1f else 0f) }

    LaunchedEffect(Unit) {
        blockRise.animateTo(1f, spring(dampingRatio = 0.85f, stiffness = 420f))
    }

    LaunchedEffect(text.length) {
        val now = System.nanoTime() / 1_000_000L
        clockMs.longValue = now
        val count = text.length
        when {
            count == 0 -> {
                marks = emptyList()
                lastCount = 0
                settled = true
            }
            count > lastCount -> {
                val kept = marks.filter { now - it.atMs < REVEAL_MS + 240L && it.count < count }
                marks = kept + ArrivalMark(count = count, atMs = now, from = lastCount)
                lastCount = count
                settled = false
            }
            count < lastCount -> {
                // Draft reset or shortened (e.g., markdown fence resolved).
                marks = listOf(ArrivalMark(count = count, atMs = now, from = 0))
                lastCount = count
                settled = false
            }
        }
    }

    LaunchedEffect(settled) {
        if (settled) return@LaunchedEffect
        while (true) {
            val now = withFrameNanos { it / 1_000_000L }
            clockMs.longValue = now
            val last = marks.lastOrNull()
            if (last == null) {
                settled = true
                break
            }
            val spanDelay = ((last.count - last.from).coerceAtMost(80)) * STEP_MS
            if (now - last.atMs >= REVEAL_MS + spanDelay + 60L) {
                marks = emptyList()
                settled = true
                break
            }
        }
    }

    val rendered = if (settled || marks.isEmpty()) {
        text
    } else {
        val now = clockMs.longValue
        val old = marks.first().from.coerceIn(0, text.length)
        if (old >= text.length) {
            text
        } else {
            buildAnnotatedString {
                append(text)
                // Group characters in small runs so even fast bursts stay cheap per frame.
                val freshCount = text.length - old
                val step = when {
                    freshCount > 120 -> 6
                    freshCount > 48 -> 3
                    else -> 2
                }
                var i = old
                while (i < text.length) {
                    val end = minOf(i + step, text.length)
                    val mark = marks.firstOrNull { i < it.count } ?: marks.last()
                    val age = now - mark.atMs
                    val late = ((i - mark.from).coerceAtLeast(0).coerceAtMost(80)) * STEP_MS
                    val raw = ((age - late).toFloat() / REVEAL_MS.toFloat()).coerceIn(0f, 1f)
                    if (raw < 0.995f) {
                        val smooth = raw * raw * (3f - 2f * raw)
                        addStyle(SpanStyle(color = baseColor.copy(alpha = smooth.coerceIn(0.05f, 1f))), i, end)
                    }
                    i = end
                }
            }
        }
    }

    Text(
        text = rendered,
        modifier = modifier.graphicsLayer {
            val r = blockRise.value
            if (r < 0.999f) {
                translationY = (1f - r) * 4.dp.toPx()
                alpha = (0.35f + r * 0.65f).coerceIn(0f, 1f)
            }
        },
        style = style,
        textAlign = align,
    )
}
