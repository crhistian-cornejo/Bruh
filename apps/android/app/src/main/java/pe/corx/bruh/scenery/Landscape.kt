// Live chat landscape: static engraved dot ridges + 12 fps living layer (sun/moon, clouds, rain, stars, fireflies, walking cat).
package pe.corx.bruh.scenery

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext
import pe.corx.bruh.ui.LocalDark
import pe.corx.bruh.ui.LocalReduced

private const val DUSK_MS = 2400

private data class EngravedFrame(val spec: Engraving, val bitmap: ImageBitmap)

/**
 * The landscape behind a conversation: engraved mountain ridges and pines resting on top of the composer (`footPx`),
 * topped by a slowly animated sky and an interactive walking cat that responds to taps near the ground.
 */
@Composable fun LandscapeView(
    footPx: Float,
    moonTopPx: Float,
    modifier: Modifier = Modifier,
    touch: SceneryTouch? = null,
    alpha: Float = 1f,
) {
    val dark = LocalDark.current
    val reduced = LocalReduced.current
    val (lowPower, active) = rememberPowerAndActive()
    val still = reduced || lowPower
    val paused = still || !active
    val density = LocalDensity.current.density.coerceAtLeast(1f)

    val night by animateFloatAsState(
        targetValue = if (dark) 1f else 0f,
        animationSpec = if (reduced) snap() else tween(DUSK_MS, easing = FastOutSlowInEasing),
        label = "landscapeDusk",
    )
    val contentAlpha by animateFloatAsState(
        targetValue = alpha,
        animationSpec = if (reduced) snap() else tween(450),
        label = "landscapeAlpha",
    )

    val walker = remember { Walker() }
    val sky = remember { SkyArt() }
    var frame by remember { mutableStateOf<EngravedFrame?>(null) }

    BoxWithConstraints(modifier.fillMaxSize().clearAndSetSemantics { }) {
        val widthDp = maxWidth.value.roundToInt()
        val heightDp = maxHeight.value.roundToInt()
        val rawFootDp = (footPx / density).coerceIn(60f, maxHeight.value.coerceAtLeast(60f))
        // Snap in 4 dp steps so growing the composer by a single line does not re-engrave constantly.
        val groundDp = ((rawFootDp / 4f).roundToInt() * 4).coerceAtLeast(60)
        val moonTopDp = (moonTopPx / density).roundToInt().coerceAtLeast(48)

        val spec = remember(widthDp, heightDp, groundDp, moonTopDp, dark) {
            Engraving(widthDp, heightDp, groundDp, moonTopDp, dark)
        }

        LaunchedEffect(spec) {
            if (spec.width <= 0 || spec.height <= 0 || spec.foot <= 60) return@LaunchedEffect
            if (frame != null) delay(250L)
            val made = withContext(Dispatchers.Default) { spec.image() }
            if (made != null) frame = EngravedFrame(spec, made)
        }

        LaunchedEffect(touch, still, widthDp, groundDp) {
            if (touch != null && !still && widthDp > 0) {
                walker.call(
                    xDp = touch.at.x / density.toDouble(),
                    yDp = touch.at.y / density.toDouble(),
                    whenMs = touch.whenMs,
                    widthDp = widthDp.toDouble(),
                    footDp = groundDp.toDouble(),
                )
            }
        }

        var tick by remember { mutableLongStateOf(System.currentTimeMillis()) }
        LaunchedEffect(paused) {
            if (paused) return@LaunchedEffect
            while (isActive) {
                tick = System.currentTimeMillis()
                delay(83L) // ~12 fps, matching iOS TimelineView(minimumInterval: 1.0/12)
            }
        }

        // Crossfade cleanly between day and night ink engravings.
        Crossfade(
            targetState = frame,
            animationSpec = if (reduced) snap() else tween(if (frame == null) 600 else DUSK_MS),
            label = "engravingCrossfade",
        ) { current ->
            if (current != null) {
                Canvas(Modifier.fillMaxSize()) {
                    val shiftPx = ((groundDp - current.spec.foot) * density).roundToInt()
                    drawImage(
                        image = current.bitmap,
                        dstOffset = IntOffset(0, shiftPx),
                        dstSize = IntSize(
                            (current.spec.width * density).roundToInt().coerceAtLeast(1),
                            (current.spec.height * density).roundToInt().coerceAtLeast(1),
                        ),
                        alpha = contentAlpha,
                        filterQuality = FilterQuality.None,
                    )
                }
            }
        }

        Canvas(Modifier.fillMaxSize()) {
            val nowMs = if (still) null else tick
            val timeSec = nowMs?.let { it / 1000.0 }
            val a = contentAlpha
            if (a <= 0.01f) return@Canvas
            sky.draw(this, spec, density, night.toDouble(), timeSec, alphaScale = a)
            walker.draw(this, spec, density, nowMs, night.toDouble(), a)
        }
    }
}

/** The cat's state machine: sits, wanders, responds to taps near the ground with a hop or trot, plus stars/fireflies/dust. */
private class Walker {
    private enum class Mode { WALK, SIT, HOP }

    private var x: Double? = null
    private var goal = 0.0
    private var right = true
    private var mode = Mode.SIT
    private var t = 0.0
    private var hurry = false
    private var turns = 1
    private var lastMs: Long? = null
    private var stirredX = 0.0
    private var stirredY = 0.0
    private var stirredMs: Long? = null
    private val frames = HashMap<String, ImageBitmap>()

    private fun span(width: Double): Pair<Double, Double> = 14.0 to max(14.0, width - Cat.WIDE - 14.0)

    fun call(xDp: Double, yDp: Double, whenMs: Long, widthDp: Double, footDp: Double) {
        stirredX = xDp
        stirredY = yDp
        stirredMs = whenMs
        val currentX = x ?: return
        if (yDp <= footDp - 140.0) return
        if (abs(xDp - (currentX + Cat.WIDE / 2.0)) < Cat.WIDE * 0.6) {
            mode = Mode.HOP
            t = 0.0
            return
        }
        val (low, high) = span(widthDp)
        goal = min(max(xDp - Cat.WIDE / 2.0, low), high)
        hurry = true
        right = goal > currentX
        mode = Mode.WALK
    }

    private fun advance(step: Double, width: Double) {
        val (low, high) = span(width)
        t += step
        when (mode) {
            Mode.WALK -> {
                var place = x ?: low
                place += (if (right) 1.0 else -1.0) * (if (hurry) 46.0 else 17.0) * step
                if (if (right) place >= goal else place <= goal) {
                    place = goal
                    mode = Mode.SIT
                    t = 0.0
                    hurry = false
                }
                x = place
            }
            Mode.SIT -> {
                val part = turns * 0.754
                if (t > 4.0 + 4.0 * (part - floor(part))) {
                    turns += 1
                    val where = turns * 0.618
                    goal = low + (high - low) * (where - floor(where))
                    right = goal > (x ?: low)
                    mode = Mode.WALK
                    t = 0.0
                }
            }
            Mode.HOP -> if (t > 0.7) {
                mode = Mode.SIT
                t = 0.0
            }
        }
    }

    fun draw(scope: DrawScope, land: Engraving, scale: Float, nowMs: Long?, night: Double, alphaScale: Float) {
        val width = scope.size.width / scale.toDouble()
        val (low, high) = span(width)
        if (x == null) x = low + (high - low) * 0.3
        x = min(max(x ?: low, low), high)
        if (nowMs != null) {
            val dt = lastMs?.let { ((nowMs - it).coerceAtLeast(0L) / 1000.0).coerceAtMost(0.25) } ?: 0.0
            advance(dt, width)
        }
        lastMs = nowMs

        val timeSec = (nowMs ?: 0L) / 1000.0
        alive(scope, width, land, scale, timeSec, nowMs, night, alphaScale)

        val currentX = x ?: low
        val pose: Cat.Pose
        val lift: Double
        when (mode) {
            Mode.WALK -> {
                pose = Cat.Pose.Walking((abs(currentX / Cat.STRIDE * Cat.STEPS).toInt()) % Cat.STEPS)
                lift = 0.0
            }
            Mode.SIT -> {
                pose = Cat.Pose.Sitting(if (nowMs == null) 0 else Cat.rest(t))
                lift = 0.0
            }
            Mode.HOP -> {
                pose = Cat.Pose.Sitting(1)
                lift = 16.0 * sin(PI * min(t / 0.7, 1.0))
            }
        }

        val dstOffset = IntOffset(
            (currentX.roundToInt() * scale).roundToInt(),
            (((land.foot - Cat.TALL + 3.0 - lift).roundToInt()) * scale).roundToInt(),
        )
        val dstSize = IntSize((Cat.WIDE * scale).roundToInt().coerceAtLeast(1), (Cat.TALL * scale).roundToInt().coerceAtLeast(1))

        val layers = arrayOf(false to (1.0 - night), true to night)
        for ((darkInk, level) in layers) {
            val finalAlpha = (level * alphaScale).toFloat()
            if (finalAlpha <= 0.01f) continue
            val key = "$pose|$right|$darkInk"
            val frame = frames.getOrPut(key) { Cat.image(pose, left = !right, dark = darkInk) }
            scope.drawImage(
                image = frame,
                dstOffset = dstOffset,
                dstSize = dstSize,
                alpha = finalAlpha.coerceIn(0f, 1f),
                filterQuality = FilterQuality.None,
            )
        }
    }

    private fun alive(
        scope: DrawScope,
        w: Double,
        land: Engraving,
        scale: Float,
        time: Double,
        nowMs: Long?,
        night: Double,
        alphaScale: Float,
    ) {
        fun dot(xDp: Double, yDp: Double, sizeDp: Double, level: Double, ink: Color) {
            val a = (level * alphaScale).toFloat()
            if (a > 0.01f) {
                scope.drawRect(
                    color = ink.copy(alpha = a.coerceIn(0f, 1f)),
                    topLeft = Offset((xDp * scale).toFloat(), (yDp * scale).toFloat()),
                    size = Size((sizeDp * scale).toFloat(), (sizeDp * scale).toFloat()),
                )
            }
        }

        val foot = land.foot.toDouble()
        if (night > 0.0 && land.full) {
            for (n in 0 until 26) {
                val sx = (Engraving.hash(n, 201) * w).roundToInt().toDouble()
                val sy = (land.moonTop - 60.0 + Engraving.hash(n, 202) * foot * 0.42).roundToInt().toDouble()
                if (sy > land.skyline(sx) - 6.0) continue
                val own = 0.5 + 0.5 * sin(time * (0.5 + Engraving.hash(n, 203)) + n * 2.4)
                val size = if (Engraving.hash(n, 204) > 0.8) 1.5 else 1.0
                dot(sx, sy, size, night * (0.12 + 0.26 * own * Engraving.hash(n, 205)), Color.White)
            }
        }

        val count = if (land.full) 7 else 4
        if (w > 1.0) {
            for (n in 0 until count) {
                val a = Engraving.hash(n, 211)
                val b = Engraving.hash(n, 212)
                val gx = ((a * w + 26.0 * sin(time * 0.23 + b * 9.0)) % w + w) % w
                val gy = foot - 14.0 - 38.0 * b - 9.0 * sin(time * 0.41 + a * 7.0)
                val glow = max(sin(time * 0.7 + a * 11.0), 0.0).pow(2.0)
                dot(gx - 1.5, gy - 1.5, 5.0, 0.10 * glow * night, Color.White)
                dot(gx, gy, 2.0, 0.5 * glow * night, Color.White)

                val sx = ((a * w + time * (7.0 + 5.0 * b)) % w + w) % w
                val sy = foot - 24.0 - 70.0 * b + 8.0 * sin(time * 0.6 + a * 8.0)
                dot(sx, sy, 1.5, 0.26 * (1.0 - night), Color.Black)
            }
        }

        val tMs = stirredMs
        if (tMs != null && nowMs != null && stirredY > foot - 140.0) {
            val ago = (nowMs - tMs) / 1000.0
            if (ago in 0.0..0.9) {
                val ink = if (night > 0.5) Color.White else Color.Black
                for (n in 0 until 9) {
                    val go = (Engraving.hash(n, 221) - 0.5) * 70.0
                    val up = 10.0 + 20.0 * Engraving.hash(n, 222)
                    dot(stirredX + go * ago, foot - 7.0 - up * sin(PI * ago / 0.9), 1.5, 0.4 * (1.0 - ago / 0.9), ink)
                }
            }
        }
    }
}
