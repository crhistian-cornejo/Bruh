// His face, alive. The Mac draws him with a Metal shader; here it is the same head, palettes and eyes drawn with plain shapes,
// without the light's fine grain nor the music.
package pe.corx.bruh.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import pe.corx.bruh.R
import pe.corx.bruh.Reach
import pe.corx.bruh.Store
import pe.corx.bruh.logic.isRelay
import pe.corx.bruh.logic.isTailscale
import pe.corx.bruh.link.Tune
import pe.corx.bruh.logic.Meter
import kotlin.math.*

/** Seven colours and the eyes: width, height, lid (negative frowns, positive smiles) and how uneven they are. */
enum class Mood(val eyeW: Float, val eyeH: Float, val lid: Float, val odd: Float, vararg val colors: Long) {
    // At rest he is as in his icon.
    CALM(0.15f, 0.175f, 0f, 0f, 0xffe6d2f4, 0xffff6aa8, 0xffff5a86, 0xffff9238, 0xffffc84a, 0xff6fbdf2, 0xffffb04a),
    WARM(0.19f, 0.19f, 0.49f, 0f, 0xffe6d2f4, 0xffff6aa8, 0xffff5a86, 0xffff9238, 0xffffc84a, 0xff6fbdf2, 0xffffb04a),
    LISTENING(0.19f, 0.24f, 0f, 0.04f, 0xffd6f4ff, 0xff71bffa, 0xff50c0fa, 0xff8beaa8, 0xffe7ff84, 0xff63c9bb, 0xffb1eefe),
    CURIOUS(0.16f, 0.21f, 0f, 0.23f, 0xffdbc1ff, 0xff8481fc, 0xff68cbff, 0xff79f698, 0xffe0ff75, 0xff66d9ba, 0xffa0c7ff),
    THINKING(0.14f, 0.15f, 0f, -0.12f, 0xffc0ccff, 0xff6f65d9, 0xffbb6ada, 0xffa858cc, 0xfff498ca, 0xff8765c2, 0xffbfdfff),
    UNSURE(0.15f, 0.19f, 0f, 0.2f, 0xffe4e4f8, 0xffa29dc1, 0xffa7accc, 0xffa5c3b4, 0xffffe898, 0xff9a96b2, 0xffdcebec),
    DELIGHTED(0.22f, 0.21f, 0.61f, 0f, 0xffffbbec, 0xffff69c1, 0xffff967b, 0xffffcf47, 0xfffff689, 0xffff8dcc, 0xffffdfb6),
    DEFLATED(0.14f, 0.13f, 0f, 0f, 0xff9fb0cd, 0xff565a91, 0xff515989, 0xff606f98, 0xff669780, 0xff555786, 0xffb8bbde),
}

/** A face at work, as a loop with no seam: it reads two lines, looks up to think it over, blinks and goes back to the page. The same
 *  path as on the computer (`figure/src/work.rs`). */
internal object AtWork {
    /** Seconds of a whole turn, and its frames. */
    const val TURN = 4f
    const val FRAMES = 80
    private fun ease(t: Float) = t.coerceIn(0f, 1f).let { it * it * (3 - 2 * it) }
    /** When it gets to each place, how long it takes to go there, and the place: across, down and how far the head leans. */
    private val PATH = listOf(
        floatArrayOf(0.00f, 0.050f, -0.62f, 0.20f, -0.030f), floatArrayOf(0.09f, 0.035f, -0.08f, 0.20f, -0.005f), floatArrayOf(0.17f, 0.035f, 0.52f, 0.22f, 0.030f),
        floatArrayOf(0.27f, 0.050f, -0.62f, 0.46f, -0.030f), floatArrayOf(0.36f, 0.035f, -0.08f, 0.46f, -0.005f), floatArrayOf(0.44f, 0.035f, 0.52f, 0.48f, 0.030f),
        // What it has read, thought over.
        floatArrayOf(0.55f, 0.080f, 0.42f, -0.62f, 0.095f), floatArrayOf(0.74f, 0.070f, -0.30f, -0.56f, 0.060f), floatArrayOf(0.93f, 0.070f, -0.62f, 0.20f, -0.030f),
    )
    /** Where it looks and how it leans, from 0 to 1 of the turn. */
    fun gaze(t: Float): Triple<Float, Float, Float> {
        val at = PATH[0].copyOfRange(2, 5)
        for (leg in PATH.drop(1)) { val k = ease((t - leg[0]) / leg[1]); for (i in 0..2) at[i] += (leg[i + 2] - at[i]) * k }
        return Triple(at[0], at[1], at[2])
    }
    /** How open the eyes are: they close as it goes up, and as it comes back to the page. */
    fun open(t: Float) = minOf(1f, abs(t - 0.575f) / 0.026f, abs(t - 0.955f) / 0.026f).coerceAtLeast(0.07f)
}

/** The head of an agent: his own, in the agent's colours, as on the computer. It is drawn once: a list or a long conversation full
 *  of them asks for no frames. Only one at `work` moves, twenty times a second, and it stops with the screen. */
@Composable fun AgentHead(colors: List<Long>, size: Dp, modifier: Modifier = Modifier, work: Boolean = false) {
    if (work && !LocalReduced.current) return WorkingHead(colors, size, modifier)
    val tints = remember(colors) { List(7) { Color(if (colors.size == 7) 0xff000000 or colors[it] else 0xff8e8e93) } }
    Canvas(modifier.size(size).clearAndSetSemantics { }) {
        val stance = Stance.of(colors)
        rotate(stance.tilt * 57.3f) { head(Mood.CALM, tints, 0f, working = true, still = true, lookTarget = stance.look, stance = stance) }
    }
}

@Composable private fun WorkingHead(colors: List<Long>, size: Dp, modifier: Modifier) {
    val tints = remember(colors) { List(7) { Color(if (colors.size == 7) 0xff000000 or colors[it] else 0xff8e8e93) } }
    val stance = remember(colors) { Stance.of(colors) }
    // By the clock of the screen, so that two at work move together. Read only while drawing.
    val at = remember { mutableFloatStateOf(0f) }
    LaunchedEffect(Unit) {
        while (true) {
            withFrameMillis { at.floatValue = (it % (AtWork.TURN * 1000).toLong()) / (AtWork.TURN * 1000) }
            kotlinx.coroutines.delay((AtWork.TURN * 1000 / AtWork.FRAMES).toLong())
        }
    }
    Canvas(modifier.size(size).clearAndSetSemantics { }) {
        val t = at.floatValue
        val (x, y, lean) = AtWork.gaze(t)
        rotate((stance.tilt + lean) * 57.3f) { head(Mood.THINKING, tints, 0f, working = true, still = true, lookTarget = Offset(x, y), stance = stance, lids = AtWork.open(t)) }
    }
}

/** The silhouettes, as `Shape` on the computer. The ears are only of Bruh; the others, of the agents. */
enum class Silhouette { EARS, LOCK, STONE, BEAR, RABBIT, ANTENNA }

/** How a head stands: its silhouette, where it looks, how it leans and whether its eyes are dark. The same rules as `crew/avatar.rs`. */
class Stance(val shape: Silhouette = Silhouette.EARS, val look: Offset = Offset.Zero, val tilt: Float = 0f, val dark: Boolean = false) {
    companion object {
        val BRUH = Stance()
        private val HUES = doubleArrayOf(0.60, 0.07, 0.38, 0.91, 0.74, 0.145, 0.49, 0.0, 0.27, 0.82)
        private val WAYS = listOf(
            Triple(-0.55f, -0.10f, 0.10f), Triple(0.55f, 0.05f, -0.06f), Triple(0.10f, -0.55f, 0.16f), Triple(-0.35f, 0.40f, -0.14f),
            Triple(0.50f, -0.40f, -0.12f), Triple(0f, 0.10f, 0.18f), Triple(-0.60f, 0.15f, 0f),
        )
        private fun hue(n: Int) = HUES[n % 10] + n / 10 * 0.033
        private fun tone(n: Int): Stance {
            val (x, y, tilt) = WAYS[n % 7]
            return Stance(Silhouette.entries[1 + (n + n / 5) % 5], Offset(x, y), tilt, hue(n) in 0.11..0.56)
        }
        /** The computer sends the seven colours of an agent and not its number, which is read back from the hue of the one in the middle. */
        fun of(colors: List<Long>): Stance {
            if (colors.size != 7) return BRUH
            val c = colors[2]
            val (r, g, b) = Triple((c shr 16 and 255).toDouble(), (c shr 8 and 255).toDouble(), (c and 255).toDouble())
            val most = maxOf(r, g, b)
            val span = most - minOf(r, g, b)
            if (span <= 0) return BRUH
            val turn = when (most) { r -> (g - b) / span; g -> 2 + (b - r) / span; else -> 4 + (r - g) / span }
            val hue = (turn / 6 + 1) % 1
            val own = tone((0 until 30).minBy { n -> abs(hue(n) - hue).let { d -> min(d % 1, 1 - d % 1) } })
            // The silhouette goes over the first colour, unless the computer is from before. Those of ink and of the deep palettes keep white eyes.
            val shape = Silhouette.entries.getOrNull((colors[0] shr 24 and 255).toInt() - 1) ?: own.shape
            val lit = (colors[3] shr 16 and 255) * 0.3 + (colors[3] shr 8 and 255) * 0.59 + (colors[3] and 255) * 0.11
            return Stance(shape, own.look, own.tilt, own.dark && lit >= 120)
        }
        /** The same colours with another silhouette said over them. */
        fun colors(colors: List<Long>, shape: Silhouette): List<Long> = colors.mapIndexed { i, c -> if (i == 0) (c and 0xffffff) or ((shape.ordinal + 1L) shl 24) else c }
        /** The seven colours of a number, for the faces the phone makes by itself. */
        fun colors(n: Int): List<Long> = listOf(
            Triple(0.0, 0.14f, 1f), Triple(-0.02, 0.52f, 0.98f), Triple(0.0, 0.78f, 0.94f), Triple(0.035, 0.66f, 1f), Triple(0.07, 0.36f, 1f), Triple(-0.05, 0.64f, 0.84f), Triple(0.05, 0.20f, 1f),
        ).map { (shift, sat, light) -> android.graphics.Color.HSVToColor(floatArrayOf((((hue(n) + shift) % 1 + 1) % 1 * 360).toFloat(), sat, light)).toLong() and 0xffffff }
    }
}

/** The face of a conversation or folder: a head of the team, the same every time for the same name, matching iOS (`AgentFace`). */
@Composable fun AgentFace(seed: String, size: Dp = 28.dp, modifier: Modifier = Modifier) {
    val colors = remember(seed) { Stance.colors(seed.fold(0) { acc, c -> (acc * 31 + c.code) and 0xffff } % 10) }
    AgentHead(colors, size, modifier)
}

/** What it wears on its head, in heads from the middle of the ball. The same places as the drawing of the computer. */
private fun crest(shape: Silhouette, at: Offset, r: Float): Path = Path().apply {
    fun p(x: Float, y: Float) = Offset(at.x + x * r, at.y + y * r)
    fun ball(x: Float, y: Float, size: Float) = addOval(androidx.compose.ui.geometry.Rect(p(x, y), size * r))
    /** A limb with round ends, thinner at the far one. */
    fun limb(x1: Float, y1: Float, x2: Float, y2: Float, a: Float, b: Float) { for (i in 0..14) { val t = i / 14f; ball(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t, a + (b - a) * t) } }
    fun ear(x1: Float, y1: Float, x2: Float, y2: Float, x3: Float, y3: Float) {
        limb(x1, y1, x2, y2, 0.11f, 0.11f); limb(x2, y2, x3, y3, 0.11f, 0.11f)
        val (a, b, c) = Triple(p(x1, y1), p(x2, y2), p(x3, y3))
        moveTo(a.x, a.y); lineTo(b.x, b.y); lineTo(c.x, c.y); close()
    }
    fillType = PathFillType.NonZero
    when (shape) {
        Silhouette.EARS -> { ear(-0.80f, -0.22f, -0.70f, -1.06f, -0.12f, -0.72f); ear(0.14f, -0.74f, 0.74f, -1.18f, 0.80f, -0.26f) }
        Silhouette.LOCK -> { limb(0.06f, -0.80f, 0.02f, -1.10f, 0.30f, 0.17f); limb(0.02f, -1.10f, -0.22f, -1.25f, 0.17f, 0.08f) }
        Silhouette.STONE -> {}
        Silhouette.BEAR -> { ball(-0.70f, -0.80f, 0.33f); ball(0.70f, -0.80f, 0.33f) }
        Silhouette.RABBIT -> { limb(-0.36f, -0.70f, -0.46f, -1.50f, 0.22f, 0.19f); limb(0.36f, -0.70f, 0.48f, -1.30f, 0.22f, 0.18f); limb(0.48f, -1.30f, 0.86f, -1.36f, 0.18f, 0.15f) }
        Silhouette.ANTENNA -> { limb(0f, -0.80f, 0.06f, -1.24f, 0.13f, 0.07f); ball(0.08f, -1.36f, 0.18f) }
    }
}

/** The way to Settings. With a line to the computer there is nothing to tell; only when it is lost there is a mark on it. */
@Composable fun SettingsButton(store: Store, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val label = stringResource(R.string.settings)
    val state = when (store.reach) {
        Reach.Here -> {
            val via = store.link?.via?.takeIf { it.isNotEmpty() }?.let {
                if (isTailscale(it)) "Tailscale" else stringResource(if (isRelay(it)) R.string.from_anywhere else R.string.on_this_network)
            }
            if (via != null) "${stringResource(R.string.connected)} · $via" else stringResource(R.string.connected)
        }
        Reach.Finding -> stringResource(R.string.searching)
        is Reach.Away, Reach.Blocked -> stringResource(R.string.disconnected)
        is Reach.Expired -> stringResource(R.string.expired_title)
        Reach.Stranger -> stringResource(R.string.stranger_title)
    }
    Surface(
        onClick = onClick,
        modifier = modifier.size(46.dp).semantics { contentDescription = label; stateDescription = state },
        shape = CircleShape,
        color = inks.card,
        shadowElevation = 2.dp,
        border = androidx.compose.foundation.BorderStroke(1.dp, inks.line),
    ) {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Icon(Icons.Rounded.Settings, null, Modifier.size(22.dp), inks.ink)
            if (store.reach != Reach.Here && store.reach != Reach.Finding) LostBadge(Modifier.align(Alignment.BottomEnd).padding(2.dp))
        }
    }
}

/** The computer is not there. */
@Composable private fun LostBadge(modifier: Modifier = Modifier) {
    val c = inks
    Canvas(modifier.size(16.dp).clip(CircleShape).background(c.ink).border(1.5.dp, c.paper, CircleShape).padding(3.5.dp).clearAndSetSemantics { }) {
        val pad = size.width * 0.22f
        val stroke = 1.6.dp.toPx()
        drawLine(c.paper, Offset(pad, pad), Offset(size.width - pad, size.height - pad), stroke, StrokeCap.Round)
        drawLine(c.paper, Offset(size.width - pad, pad), Offset(pad, size.height - pad), stroke, StrokeCap.Round)
    }
}

/** Live activity shown by Bruh's face in a conversation header, matching iOS (`Activity.swift`). */
enum class Activity {
    THINKING,
    WRITING,
    APPROVAL,
}

@Composable fun Face(
    mood: Mood,
    size: Dp,
    modifier: Modifier = Modifier,
    working: Boolean = false,
    activity: Activity? = null,
    lookTarget: Offset = Offset.Zero,
    poked: Int = 0,
    /** The colours of an agent: his own at rest and at work. */
    tints: List<Long> = emptyList(),
    /** He hears the user, or the music of the computer. */
    meter: Meter? = null,
    tune: Tune? = null,
) {
    val still = LocalReduced.current
    val stance = remember(tints) { Stance.of(tints) }
    val bounce = remember { Animatable(1f) }
    LaunchedEffect(poked) {
        if (poked > 0 && !still) {
            bounce.snapTo(1.14f)
            bounce.animateTo(1f, spring(dampingRatio = 0.42f, stiffness = Spring.StiffnessMediumLow))
        }
    }
    val palette = when (activity) {
        Activity.THINKING -> Mood.THINKING.colors
        Activity.WRITING -> longArrayOf(0xffd6f4ff, 0xff71bffa, 0xff50c0fa, 0xff8beaa8, 0xffe7ff84, 0xff63c9bb, 0xffb1eefe)
        Activity.APPROVAL -> Mood.LISTENING.colors
        null -> mood.colors
    }.let { if (tints.size == 7) LongArray(7) { i -> 0xff000000 or tints[i] } else it }
    val colors = palette.mapIndexed { i, c -> animateColorAsState(Color(c), soft(), label = "c$i") }
    val busy = working || activity == Activity.THINKING || activity == Activity.WRITING
    // Read only while drawing: a frame redraws the canvas and nothing else.
    val time = remember { mutableFloatStateOf(0f) }
    if (!still) LaunchedEffect(Unit) {
        val start = withFrameNanos { it }
        var last = 0L
        while (true) withFrameNanos { now -> if (now - last >= 30_000_000) { last = now; time.floatValue = (now - start) / 1e9f } }
    }
    Canvas(modifier.size(size).graphicsLayer {
        time.floatValue
        val beat = if (still || meter != null) null else tune?.takeIf { it.playing }?.let { it.time(System.currentTimeMillis() / 1000.0) * it.beats / 60 }?.takeIf { tune.duration <= 0 || it * 60 / tune.beats < tune.duration + 4 }
        // On the beat he goes down and wide, and he leans to one side and to the other.
        val hit = if (beat == null) 0f else exp(-(beat % 1.0) * 4).toFloat()
        scaleX = bounce.value * (1f + 0.05f * hit); scaleY = bounce.value * (1f - 0.07f * hit)
        translationY = this.size.height * 0.035f * hit
        rotationZ = if (beat == null) 0f else (sin(beat * PI) * 7).toFloat()
    }.clearAndSetSemantics { }) {
        head(mood, colors.map { it.value }, time.floatValue, busy, still, activity, lookTarget, meter?.five(Meter.now() - LATE), stance)
    }
}

private fun DrawScope.head(
    mood: Mood,
    c: List<Color>,
    t: Float,
    working: Boolean,
    still: Boolean,
    activity: Activity? = null,
    lookTarget: Offset = Offset.Zero,
    /** The last levels of the voice he hears: his eyes open into waves. */
    voice: List<Float>? = null,
    stance: Stance = Stance.BRUH,
    /** How open the eyes of a still face are. */
    lids: Float = 1f,
) {
    // Smaller and lower the more it wears, so that all of it fits where a head goes.
    val (fit, drop) = when (stance.shape) {
        Silhouette.EARS -> 0.86f to 0.12f; Silhouette.LOCK -> 0.86f to 0.14f; Silhouette.STONE -> 0.86f to 0f
        Silhouette.BEAR -> 0.82f to 0.10f; Silhouette.RABBIT -> 0.74f to 0.28f; Silhouette.ANTENNA -> 0.78f to 0.22f
    }
    val radius = size.minDimension * 0.47f * fit
    val center = Offset(this.center.x, this.center.y + size.minDimension * 0.47f * drop)
    val breath = if (still) 0f else sin(t * 2f) * 0.009f
    // At work he settles into his own shape: what moves is the colour.
    val calm = if (working) 0.12f else 1f
    val outline = Path().apply {
        for (i in 0..72) {
            val a = i / 72f * 2 * PI.toFloat()
            val bumps = 0.064f * cos(a * 3 + 1.2f * sin(t * 1.3f)) + 0.046f * sin(2 * a + t * 1.45f) + 0.025f * cos(5 * a - t * 1.7f)
            // The underside is flatter.
            val floor = 1f - 0.85f * ((sin(a) - 0.48f) / 0.5f).coerceIn(0f, 1f)
            val r = radius * 0.94f * (1f + (breath + bumps * calm * floor * 0.8f))
            // A stone is a square with its corners worn away.
            val square = if (stance.shape == Silhouette.STONE) (abs(cos(a)).pow(4.4f) + abs(sin(a)).pow(4.4f)).pow(-1 / 4.4f) * 0.92f else 1f
            val x = center.x + cos(a) * r * square * 1.08f
            val y = center.y + sin(a) * r * square * 0.95f
            if (i == 0) moveTo(x, y) else lineTo(x, y)
        }
        close()
    }.let { ball -> if (stance.shape == Silhouette.STONE) ball else Path().apply { op(ball, crest(stance.shape, center, radius * 0.94f), PathOperation.Union) } }
    val flow = if (still) 0f else sin(t * if (working) 1.4f else 0.6f) * radius * if (working) 0.5f else 0.14f
    clipPath(outline) {
        drawRect(Brush.verticalGradient(listOf(c[0], c[1], c[2], c[3], c[4]), center.y - radius * 1.25f + flow, center.y + radius + flow))
        fun glow(colour: Color, x: Float, y: Float, alpha: Float, wide: Float) {
            val at = Offset(center.x + x * radius + flow * 0.6f, center.y + y * radius)
            drawCircle(Brush.radialGradient(listOf(colour.copy(alpha), colour.copy(0f)), at, radius * wide), radius * wide, at)
        }
        glow(c[5], -0.68f, -0.30f, 0.75f, 0.95f)
        glow(c[6], 0.56f, 0.50f, 0.6f, 0.9f)
        glow(Color.White, -0.40f, -0.52f, 0.34f, 0.55f)
        // The rim goes to the lightest colour.
        drawCircle(Brush.radialGradient(0.7f to c[0].copy(0f), 1f to c[0].copy(0.45f), center = center, radius = radius), radius, center)
    }
    // Where he looks and how far the eyes are open.
    val look = when {
        still -> lookTarget
        activity == Activity.THINKING -> Offset(0.34f * cos(1.2f * t), -0.58f)
        activity == Activity.WRITING -> {
            // Reads/writes across a line and returns quickly to the left, matching iOS (`Activity.swift`).
            val line = (t / 2.1f) % 1f
            val x = min(line / 0.82f, (1f - line) / 0.18f)
            Offset((x - 0.5f) * 1.25f, 0.32f + 0.1f * x)
        }
        activity == Activity.APPROVAL -> Offset.Zero
        lookTarget != Offset.Zero -> Offset(lookTarget.x + 0.08f * sin(t * 0.8f), lookTarget.y + 0.05f * sin(t * 0.5f))
        working -> Offset(0.82f * tanh(2.8f * sin(2.65f * t - 1f)), -0.12f + 0.2f * sin(1.32f * t))
        mood == Mood.THINKING -> Offset(0.34f * cos(1.2f * t), -0.58f)
        else -> Offset(0.18f * sin(t * 0.7f), 0.08f * sin(t * 0.45f))
    }
    val blink = if (still) lids else (t % 3.7f).let { if (it < 0.22f) max(0.08f, abs(it - 0.08f) / 0.12f).coerceAtMost(1f) else 1f }
    for (side in listOf(-1f, 1f)) {
        val x = center.x + radius * (side * 0.34f + look.x * 0.2f)
        val y = center.y + radius * (0.02f + look.y * 0.16f)
        val grow = max(0.45f, 1f + side * mood.odd)
        val w = radius * mood.eyeW * 1.05f
        val h = radius * mood.eyeH * grow * blink * 1.05f
        if (voice != null) {
            for (i in 0..2) {
                val wide = radius * 0.085f
                val tall = max(wide, radius * 0.5f * voice[(i + if (side > 0) 0 else 1).coerceAtMost(4)])
                drawRoundRect(Color.White, Offset(center.x + radius * side * 0.34f + (i - 1) * wide * 1.6f - wide / 2, center.y - tall / 2), Size(wide, tall), androidx.compose.ui.geometry.CornerRadius(wide / 2))
            }
            continue
        }
        if (mood.lid > 0.55f) {
            // A smiling crescent.
            drawArc(Color.White, 200f, 140f, false, Offset(x - w, y - h * 0.4f), Size(w * 2, h * 1.6f), style = Stroke(radius * 0.085f, cap = StrokeCap.Round))
            continue
        }
        // The capsules of the icon.
        val thin = w * 0.74f
        val eye = Path().apply { addRoundRect(androidx.compose.ui.geometry.RoundRect(x - thin, y - h * 1.14f, x + thin, y + h * 1.14f, thin, thin)) }
        val lid = Path().apply {
            if (mood.lid == 0f) addRect(androidx.compose.ui.geometry.Rect(x - w * 2, y - h * 2, x + w * 2, y + h * 2)) else {
                // A lid that falls towards the nose when he frowns, and one that rises from below when he smiles.
                val cut = h * (1f - abs(mood.lid) * 1.3f)
                if (mood.lid < 0) { moveTo(x - w * 2 * side, y - cut - w * 0.4f); lineTo(x + w * 2 * side, y - cut + w * 0.4f); lineTo(x + w * 2 * side, y + h * 2); lineTo(x - w * 2 * side, y + h * 2) }
                else { moveTo(x - w * 2, y + cut); lineTo(x + w * 2, y + cut); lineTo(x + w * 2, y - h * 2); lineTo(x - w * 2, y - h * 2) }
                close()
            }
        }
        val seen = Path().apply { op(eye, lid, PathOperation.Intersect) }
        // Over a light skin the eyes are of a deep ink of its own colour.
        if (stance.dark) drawPath(seen, Color(c[4].red * c[4].red * 0.16f, c[4].green * c[4].green * 0.16f, c[4].blue * c[4].blue * 0.16f)) else {
            drawPath(seen, Color.White.copy(0.25f), style = Stroke(radius * 0.07f))
            drawPath(seen, Color.White)
        }
    }
}
