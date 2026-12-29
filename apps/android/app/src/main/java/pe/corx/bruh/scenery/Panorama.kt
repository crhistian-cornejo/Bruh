// Parallax engraved landscape behind the welcome tour (matching `Panorama.swift`):
// three depth slices sliding at different speeds, sun/moon crossing the sky, night stars and a walking cat.
package pe.corx.bruh.scenery

import android.os.PowerManager
import androidx.compose.animation.core.animateFloatAsState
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
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import pe.corx.bruh.ui.LocalDark
import pe.corx.bruh.ui.LocalReduced
import pe.corx.bruh.ui.inks

private data class PanoramaLand(
    val base: Engraving,
    val images: Map<Engraving.Part, ImageBitmap>,
    val crests: Map<Engraving.Part, List<Pair<Double, Double>>>,
)

private fun depthRate(part: Engraving.Part): Double = when (part) {
    Engraving.Part.FAR -> 14.0
    Engraving.Part.MIDDLE -> 30.0
    Engraving.Part.NEAR -> 56.0
}

private const val MARGIN_DP = 40.0
private const val TRAVEL_DP = 3.0 * 56.0

/**
 * Three-layer parallax engraving with sky, twinkling stars and a cat walking in lockstep with `progress` (0..3).
 */
@Composable fun PanoramaView(
    progress: Double,
    riseDp: Float,
    orbTopDp: Float,
    skyAlpha: Float,
    paused: Boolean,
    touch: SceneryTouch?,
    modifier: Modifier = Modifier,
) {
    val c = inks
    val dark = LocalDark.current
    val reduced = LocalReduced.current
    val context = LocalContext.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    var active by remember { mutableStateOf(lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) }
    DisposableEffect(lifecycle) {
        val observer = LifecycleEventObserver { _, _ -> active = lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED) }
        lifecycle.addObserver(observer)
        onDispose { lifecycle.removeObserver(observer) }
    }
    val lowPower = remember(context, active) {
        runCatching { context.getSystemService(PowerManager::class.java)?.isPowerSaveMode == true }.getOrDefault(false)
    }
    val still = reduced || lowPower
    val animating = !still && !paused && active

    val density = LocalDensity.current
    val skyArt = remember { SkyArt() }
    val stroller = remember { Stroller() }
    var land by remember { mutableStateOf<PanoramaLand?>(null) }
    var nowSec by remember { mutableDoubleStateOf(System.currentTimeMillis() / 1000.0) }

    LaunchedEffect(animating) {
        if (!animating) return@LaunchedEffect
        while (true) {
            nowSec = System.currentTimeMillis() / 1000.0
            delay(83L) // ~12 fps, matching iOS Panorama
        }
    }

    BoxWithConstraints(modifier.fillMaxSize().clearAndSetSemantics { }) {
        val widthDp = maxWidth.value.roundToInt().coerceAtLeast(1)
        val heightDp = maxHeight.value.roundToInt().coerceAtLeast(1)
        val foot = max(0, ((heightDp - riseDp) / 4f).roundToInt() * 4)
        val spec = Engraving(
            width = (widthDp + TRAVEL_DP + 2.0 * MARGIN_DP).roundToInt(),
            height = heightDp,
            foot = foot,
            moonTop = orbTopDp.roundToInt().coerceAtLeast(0),
            dark = dark,
        )

        LaunchedEffect(spec) {
            if (spec.width <= 0 || spec.foot <= 60) return@LaunchedEffect
            val built = withContext(Dispatchers.Default) {
                val imgs = LinkedHashMap<Engraving.Part, ImageBitmap>()
                val crests = LinkedHashMap<Engraving.Part, List<Pair<Double, Double>>>()
                for (part in Engraving.Part.entries) {
                    val slice = spec.copy(part = part)
                    slice.image()?.let { imgs[part] = it }
                    crests[part] = slice.crest()
                }
                PanoramaLand(spec, imgs, crests)
            }
            land = built
        }

        val landAlpha by animateFloatAsState(if (land != null) 1f else 0f, tween(500), label = "panoLand")
        val paper = c.paper
        val night = if (dark) 1.0 else 0.0
        val scale = density.density

        Canvas(Modifier.fillMaxSize()) {
            // 1. Sky: stars + sun/moon + drifting clouds
            if (skyAlpha > 0.01f) {
                drawPanoramaStars(night, foot.toDouble(), orbTopDp.toDouble(), scale, nowSec, skyAlpha)
                val gone = if (still) 0.0 else progress.coerceIn(0.0, 3.0)
                skyArt.draw(
                    scope = this,
                    land = spec,
                    scale = scale,
                    night = night,
                    time = if (still) null else nowSec,
                    alphaScale = skyAlpha,
                    orbAt = 0.83 - 0.025 * gone,
                    sunk = 20.0 * gone,
                )
            }

            // 2. Three parallax ridges with paper occlusion under each crest
            val current = land
            if (current != null && landAlpha > 0.01f) {
                val clamped = progress.coerceIn(-0.4, 3.4)
                for (part in Engraving.Part.entries) {
                    val offsetDp = -MARGIN_DP - (if (still) 0.0 else depthRate(part) * clamped)
                    val offsetPx = (offsetDp * scale).toFloat()
                    val pts = current.crests[part]
                    if (!pts.isNullOrEmpty()) {
                        val mask = Path().apply {
                            moveTo((pts.first().first * scale).toFloat() + offsetPx, (pts.first().second * scale).toFloat())
                            for (i in 1 until pts.size) {
                                lineTo((pts[i].first * scale).toFloat() + offsetPx, (pts[i].second * scale).toFloat())
                            }
                            lineTo((pts.last().first * scale).toFloat() + offsetPx, size.height + 200f * scale)
                            lineTo((pts.first().first * scale).toFloat() + offsetPx, size.height + 200f * scale)
                            close()
                        }
                        drawPath(mask, paper, alpha = landAlpha)
                    }
                    val img = current.images[part]
                    if (img != null) {
                        drawImage(
                            image = img,
                            dstOffset = IntOffset(offsetPx.roundToInt(), 0),
                            dstSize = IntSize((current.base.width * scale).roundToInt(), (current.base.height * scale).roundToInt()),
                            alpha = landAlpha,
                            filterQuality = FilterQuality.None,
                        )
                    }
                }

                // 3. Walking cat synchronized with pager progress
                stroller.draw(
                    scope = this,
                    wideDp = widthDp.toDouble(),
                    footDp = foot.toDouble(),
                    scale = scale,
                    progress = if (still) 0.0 else progress,
                    nowSec = if (still || paused) null else nowSec,
                    tap = touch,
                    dark = dark,
                    alpha = landAlpha,
                )
            }
        }
    }
}

private fun DrawScope.drawPanoramaStars(
    night: Double,
    footDp: Double,
    orbTopDp: Double,
    scale: Float,
    time: Double,
    alphaScale: Float,
) {
    if (night <= 0.01 || footDp <= 330.0) return
    val wide = size.width / scale.toDouble()
    for (n in 0 until 22) {
        val x = (Engraving.hash(n, 201) * wide).roundToInt() * scale
        val y = (orbTopDp - 70.0 + Engraving.hash(n, 202) * footDp * 0.34).roundToInt() * scale
        val own = 0.5 + 0.5 * sin(time * (0.5 + Engraving.hash(n, 203)) + n * 2.4)
        val dot = (if (Engraving.hash(n, 204) > 0.8) 1.5f else 1f) * scale
        val a = ((0.10 + 0.22 * own * Engraving.hash(n, 205)) * alphaScale).toFloat().coerceIn(0f, 1f)
        drawRect(Color.White.copy(alpha = a), Offset(x, y), Size(dot, dot))
    }
}

/** Cat that walks along the ridge as the user swipes welcome pages, sits when still, and jumps when tapped. */
private class Stroller {
    private var last = 0.0
    private var movedAt = 0.0
    private var right = true
    private var hoppedAt = -10.0
    private var lastTap: SceneryTouch? = null
    private val frames = HashMap<String, ImageBitmap>()

    fun draw(
        scope: DrawScope,
        wideDp: Double,
        footDp: Double,
        scale: Float,
        progress: Double,
        nowSec: Double?,
        tap: SceneryTouch?,
        dark: Boolean,
        alpha: Float,
    ) {
        val from = 24.0
        val to = max(from, wideDp - Cat.WIDE - 24.0)
        val x = from + (to - from) * min(max(progress / 3.0, 0.0), 1.0)
        var pose: Cat.Pose = Cat.Pose.Sitting(0)
        var lift = 0.0
        if (nowSec != null) {
            if (abs(progress - last) > 0.002) {
                right = progress > last
                last = progress
                movedAt = nowSec
            }
            if (tap != null && tap != lastTap) {
                lastTap = tap
                val tapX = tap.at.x / scale
                val tapY = tap.at.y / scale
                if (abs(tapX - (x + Cat.WIDE / 2.0)) < 56.0 && abs(tapY - (footDp - 22.0)) < 60.0) {
                    hoppedAt = nowSec
                }
            }
            val sinceHop = nowSec - hoppedAt
            pose = when {
                sinceHop in 0.0..0.7 -> {
                    lift = 16.0 * sin(PI * sinceHop / 0.7)
                    Cat.Pose.Sitting(1)
                }
                nowSec - movedAt < 0.2 -> {
                    Cat.Pose.Walking((abs(x) / Cat.STRIDE * Cat.STEPS).toInt() % Cat.STEPS)
                }
                else -> Cat.Pose.Sitting(Cat.rest(nowSec))
            }
        }
        val key = "$pose/$right/$dark"
        val frame = frames.getOrPut(key) { Cat.image(pose, left = !right, dark = dark) }
        val drawX = (x * scale).roundToInt()
        val drawY = ((footDp - Cat.TALL + 3.0 - lift) * scale).roundToInt()
        scope.drawImage(
            image = frame,
            dstOffset = IntOffset(drawX, drawY),
            dstSize = IntSize((Cat.WIDE * scale).roundToInt(), (Cat.TALL * scale).roundToInt()),
            alpha = alpha,
            filterQuality = FilterQuality.None,
        )
    }
}
