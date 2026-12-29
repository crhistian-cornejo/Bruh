// What moves while something runs: the matrix, the light over the words, the voice and the song. As on the computer and the iPhone.
package pe.corx.bruh.ui

import androidx.compose.animation.core.*
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import pe.corx.bruh.R
import pe.corx.bruh.link.Tune
import pe.corx.bruh.logic.Meter
import kotlin.math.*

/** Seconds that go by only while something is drawn with them, and never with the animations off. Read it while drawing. */
@Composable fun ticking(on: Boolean = true, frame: Int = 30): FloatState {
    val time = remember { mutableFloatStateOf(0f) }
    val run = on && !LocalReduced.current
    if (run) LaunchedEffect(frame) {
        val start = withFrameNanos { it } - (time.floatValue * 1e9).toLong()
        var last = 0L
        while (true) withFrameNanos { now -> if (now - last >= frame * 1_000_000L) { last = now; time.floatValue = (now - start) / 1e9f } }
    }
    return time
}

/** Five by five dots with a soft diagonal sweep every two seconds. */
@Composable fun Matrix(modifier: Modifier = Modifier, color: Color = inks.ink) {
    val time = ticking(frame = 48)
    Canvas(modifier.clearAndSetSemantics { }) {
        val turn = time.floatValue / 2f % 1f
        val cell = size.minDimension / 5f
        for (row in 0..4) for (column in 0..4) {
            val wave = 0.5f + 0.5f * cos((turn - ((row + column) % 5 + 1) / 5f) * 2 * PI.toFloat())
            drawCircle(color.copy(alpha = color.alpha * (0.14f + 0.72f * wave * wave)), cell * 0.31f, Offset((column + 0.5f) * cell, (row + 0.5f) * cell))
        }
    }
}

/** A soft light that crosses the words every couple of seconds. */
@Composable fun Modifier.shimmer(): Modifier {
    if (LocalReduced.current) return this
    val time = ticking(frame = 30)
    return graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }.drawWithContent {
        drawContent()
        val at = (time.floatValue / 1.9f % 1f * 2.4f - 0.7f) * size.width
        val half = size.width * 0.35f + 24.dp.toPx()
        drawRect(Brush.horizontalGradient(listOf(Color.Black.copy(alpha = 0.42f), Color.Black, Color.Black.copy(alpha = 0.42f)), at - half, at + half), blendMode = BlendMode.DstIn)
    }
}

/** Blue, purple, pink and orange, the ones of the computer. */
@Composable private fun voices(): List<Color> = if (LocalDark.current) listOf(Color(0xFF0091FF), Color(0xFFDB34F2), Color(0xFFFF375F), Color(0xFFFF9230))
    else listOf(Color(0xFF0088FF), Color(0xFFCB30E0), Color(0xFFFF2D55), Color(0xFFFF8D28))
/** The sound comes in uneven pieces: it is drawn a little late so that the bars move evenly. */
const val LATE = 0.22

/** The bars that travel to the left as one speaks. Silence is a row of dots. */
@Composable fun VoiceWave(meter: Meter, modifier: Modifier = Modifier) {
    val time = ticking(frame = 0)
    val colors = voices()
    Canvas(modifier.height(28.dp).graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }.clearAndSetSemantics { }) {
        time.floatValue
        val now = Meter.now() - LATE
        val pitch = 5.dp.toPx(); val wide = 3.dp.toPx(); val speed = pitch / Meter.STEP
        val bars = meter.recent
        val ink = Brush.horizontalGradient(colors)
        fun mark(x: Double, tall: Float) {
            if (x > -wide && x < size.width) drawRoundRect(ink, Offset(x.toFloat(), (size.height - tall) / 2), Size(wide, tall), CornerRadius(wide / 2))
        }
        val first = bars.firstOrNull()?.at ?: Double.MAX_VALUE
        var x = size.width - now % Meter.STEP * speed
        while (x > 0) { if (now - (size.width - x) / speed < first) mark(x, wide); x -= pitch }
        bars.forEach { mark(size.width - (now - it.at) * speed, max(wide, it.value * size.height)) }
        drawRect(Brush.horizontalGradient(0f to Color.Transparent, 0.12f to Color.Black, 0.94f to Color.Black, 1f to Color.Transparent), blendMode = BlendMode.DstIn)
    }
}

/** The rim of light round the field, that turns and grows with the voice. */
@Composable fun Modifier.voiceGlow(meter: Meter?, radius: Dp): Modifier {
    val shown by animateFloatAsState(if (meter == null) 0f else 1f, soft(), label = "glow")
    if (meter == null && shown < 0.01f) return this
    val time = ticking(meter != null)
    val still = LocalReduced.current
    val colors = voices().let { it + it.first() }
    return drawBehind {
        val turn = time.floatValue * 70f
        val force = if (still) 0.4f else meter?.loudness(Meter.now() - LATE) ?: 0f
        val corner = CornerRadius(radius.toPx())
        val round = Path().apply { addRoundRect(androidx.compose.ui.geometry.RoundRect(0f, 0f, size.width, size.height, corner)) }
        // Several faint strokes, one inside the other, are the blur: they cost nothing and look the same on every version.
        for (i in 5 downTo 0) {
            val wide = if (i == 0) 3.dp.toPx() else (3 + i * (2.5f + 3f * force)).dp.toPx()
            val alpha = shown * if (i == 0) 1f else (0.05f + 0.11f * force)
            // The light turns and the shape does not: the gradient is a circle larger than the field, seen through its edge.
            drawIntoCanvas { canvas ->
                val shader = SweepGradientShader(center, colors)
                shader.setLocalMatrix(android.graphics.Matrix().apply { setRotate(turn, center.x, center.y) })
                canvas.drawPath(round, Paint().apply { this.shader = shader; this.alpha = alpha; style = PaintingStyle.Stroke; strokeWidth = wide; isAntiAlias = true })
            }
        }
    }
}

/** The bar `i` of the wave of a song, from 0 to 1. Nobody lets a phone hear what plays: it is drawn from the beat. */
fun waveBar(i: Int, t: Double, tempo: Double): Float {
    val beat = exp(-(t / (60 / tempo) % 1.0) * 3.2)
    val sway = 0.5 + 0.5 * sin(i * 1.9 + t * 2.3) * cos(i * 0.7 - t * 3.1)
    return (0.2 + 0.8 * min(1.0, sway * (0.45 + 0.55 * beat) + 0.18 * beat)).toFloat()
}

/** What plays on the computer: he dances on one side and the wave goes on the other. */
@Composable fun SongStrip(tune: Tune, modifier: Modifier = Modifier) {
    val time = ticking(tune.playing)
    val ink = inks.ink
    val said = stringResource(R.string.playing_there, tune.title, tune.artist)
    Row(
        modifier.fillMaxWidth().clip(RoundedCornerShape(28.dp)).background(inks.card).padding(start = 12.dp, end = 18.dp, top = 9.dp, bottom = 9.dp)
            .clearAndSetSemantics { contentDescription = said },
        Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
    ) {
        Face(Mood.WARM, 36.dp, tune = tune)
        Column(Modifier.weight(1f)) {
            Text(tune.title, style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold), maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (tune.artist.isNotEmpty()) Text(tune.artist, style = MaterialTheme.typography.labelSmall, color = inks.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Canvas(Modifier.size(74.dp, 24.dp)) {
            time.floatValue
            val now = System.currentTimeMillis() / 1000.0
            val t = tune.time(now)
            val share = if (tune.duration > 0) min(1.0, t / tune.duration) else 1.0
            val count = 14; val cell = size.width / count; val wide = cell * 0.6f
            for (i in 0 until count) {
                val tall = max(wide, size.height * if (tune.playing) waveBar(i, t, tune.beats) else 0.14f)
                drawRoundRect(ink.copy(alpha = if (i < share * count) 1f else 0.26f), Offset(i * cell, (size.height - tall) / 2), Size(wide, tall), CornerRadius(wide / 2))
            }
        }
    }
}
