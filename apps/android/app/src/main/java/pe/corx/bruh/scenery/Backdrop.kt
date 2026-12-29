// Animated GPU backdrops behind the main lists (Aurora, Weave, Rain, Contour, Plain) and their visual picker.
package pe.corx.bruh.scenery

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.RuntimeShader
import android.os.Build
import android.os.PowerManager
import androidx.annotation.RequiresApi
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.Crossfade
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.sin
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import pe.corx.bruh.R
import pe.corx.bruh.ui.LocalDark
import pe.corx.bruh.ui.LocalReduced
import pe.corx.bruh.ui.Round
import pe.corx.bruh.ui.inks
import pe.corx.bruh.ui.lively
import pe.corx.bruh.ui.soft

/** Where a finger touched the background, in container-local pixels, and when. */
@Immutable data class SceneryTouch(val at: Offset, val whenMs: Long)

/** Passively observes pointer downs without consuming them, so taps ripple the backdrop or stir the cat. */
fun Modifier.observeSceneryTouch(onTouch: (SceneryTouch) -> Unit): Modifier = pointerInput(Unit) {
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        onTouch(SceneryTouch(down.position, System.currentTimeMillis()))
    }
}

/** What lies behind the main lists: quiet procedural pictures for day and night, matching iOS `Backdrop`. */
enum class Backdrop(val key: String, val label: Int) {
    AURORA("aurora", R.string.backdrop_aurora),
    TRAMA("trama", R.string.backdrop_trama),
    LLUVIA("lluvia", R.string.backdrop_lluvia),
    RELIEVE("relieve", R.string.backdrop_relieve),
    LISO("liso", R.string.backdrop_liso);

    companion object {
        fun fromKey(key: String?): Backdrop = entries.find { it.key == key } ?: AURORA
    }
}

/** Tracks whether the device is in battery saver mode and whether the current lifecycle is resumed. */
@Composable internal fun rememberPowerAndActive(): Pair<Boolean, Boolean> {
    val context = LocalContext.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    var lowPower by remember {
        mutableStateOf((context.getSystemService(Context.POWER_SERVICE) as? PowerManager)?.isPowerSaveMode == true)
    }
    var active by remember { mutableStateOf(lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) }

    DisposableEffect(context) {
        val power = context.getSystemService(Context.POWER_SERVICE) as? PowerManager
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(ctx: Context?, intent: Intent?) {
                lowPower = power?.isPowerSaveMode == true
            }
        }
        runCatching { context.registerReceiver(receiver, IntentFilter(PowerManager.ACTION_POWER_SAVE_MODE_CHANGED)) }
        onDispose { runCatching { context.unregisterReceiver(receiver) } }
    }
    DisposableEffect(lifecycle) {
        val observer = LifecycleEventObserver { _, _ ->
            active = lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)
        }
        lifecycle.addObserver(observer)
        onDispose { lifecycle.removeObserver(observer) }
    }
    return lowPower to active
}

/**
 * Quiet GPU-drawn backdrop moving at ~18 fps when visible, and frozen for still previews, reduced motion,
 * battery saver or backgrounded app states.
 */
@Composable fun BackdropView(
    kind: Backdrop,
    modifier: Modifier = Modifier,
    touch: SceneryTouch? = null,
    still: Boolean = false,
) {
    val reduced = LocalReduced.current
    val dark = LocalDark.current
    val (lowPower, active) = rememberPowerAndActive()
    val moving = !still && !reduced && !lowPower && active

    Crossfade(
        targetState = kind,
        animationSpec = soft(),
        modifier = modifier.clearAndSetSemantics { },
        label = "backdrop",
    ) { current ->
        if (current == Backdrop.LISO) {
            Box(Modifier.fillMaxSize())
        } else {
            BackdropCanvas(
                kind = current,
                dark = dark,
                touch = if (moving) touch else null,
                moving = moving,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}

@Composable private fun BackdropCanvas(
    kind: Backdrop,
    dark: Boolean,
    touch: SceneryTouch?,
    moving: Boolean,
    modifier: Modifier = Modifier,
) {
    // 41 s matches iOS's still preview pose so cards and paused frames look rich and composed.
    var clock by remember(kind) { mutableFloatStateOf(41f) }
    var nowMs by remember(kind) { mutableLongStateOf(System.currentTimeMillis()) }

    LaunchedEffect(kind, moving) {
        if (!moving) return@LaunchedEffect
        val baseWall = System.currentTimeMillis()
        val baseClock = clock
        while (isActive) {
            val now = System.currentTimeMillis()
            nowMs = now
            clock = ((baseClock + (now - baseWall) / 1000f) % 3600f)
            delay(55L) // ~18 fps, matching iOS CAFrameRateRange(preferred: 18)
        }
    }

    val density = LocalDensity.current.density
    val shader = remember(kind) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) createShader(kind) else null
    }

    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && shader != null) {
        Canvas(modifier) {
            if (size.width <= 1f || size.height <= 1f) return@Canvas
            val scale = density.coerceAtLeast(1f)
            val widthDp = size.width / scale
            val heightDp = size.height / scale
            val age = if (moving && touch != null) ((nowMs - touch.whenMs).coerceAtLeast(0L) / 1000f) else 100f
            val tx = if (touch != null) touch.at.x / scale else 0f
            val ty = if (touch != null) touch.at.y / scale else 0f

            shader.setFloatUniform("time", clock)
            shader.setFloatUniform("dark", if (dark) 1f else 0f)
            shader.setFloatUniform("scale", scale)
            shader.setFloatUniform("age", age)
            shader.setFloatUniform("size", widthDp, heightDp)
            shader.setFloatUniform("touch", tx, ty)
            drawRect(brush = ShaderBrush(shader), size = size)
        }
    } else {
        FallbackBackdropCanvas(kind, dark, clock, modifier)
    }
}

/** Lightweight Canvas fallback for Android 10–12 (API 29–32) where AGSL RuntimeShader is unavailable. */
@Composable private fun FallbackBackdropCanvas(
    kind: Backdrop,
    dark: Boolean,
    clock: Float,
    modifier: Modifier,
) {
    Canvas(modifier) {
        if (size.width <= 1f || size.height <= 1f) return@Canvas
        val ink = if (dark) Color.White else Color.Black
        when (kind) {
            Backdrop.AURORA -> {
                val shift = sin(clock * 0.25f) * size.width * 0.12f
                val a = if (dark) Color(0x750F8C9E) else Color(0x7A66C2F0)
                val b = if (dark) Color(0x66663DCC) else Color(0x70AD99FA)
                drawRect(
                    brush = Brush.radialGradient(
                        colors = listOf(a, b, Color.Transparent),
                        center = Offset(size.width * 0.35f + shift, size.height * 0.16f),
                        radius = size.width * 0.95f,
                    ),
                )
            }
            Backdrop.TRAMA -> {
                val step = 12.dp.toPx()
                val cols = (size.width / step).toInt()
                val rows = (size.height / step).toInt()
                for (r in 0..rows) {
                    val y = (r + 0.5f) * step
                    val fade = (1f - 0.7f * (y / size.height).coerceIn(0f, 1f))
                    for (c in 0..cols) {
                        val x = (c + 0.5f) * step
                        val v = 0.5f + 0.5f * sin(x * 0.015f + clock * 0.3f) * cos(y * 0.015f - clock * 0.2f)
                        val rad = (0.5f + 2.2f * v).dp.toPx() * 0.6f
                        drawCircle(ink.copy(alpha = fade * if (dark) 0.14f else 0.16f), rad, Offset(x, y))
                    }
                }
            }
            Backdrop.LLUVIA -> {
                val colW = 14.dp.toPx()
                val rowH = 18.dp.toPx()
                val cols = (size.width / colW).toInt()
                val rows = (size.height / rowH).toInt()
                val dot = 2.dp.toPx()
                for (c in 0..cols) {
                    val speed = 16f + (c * 19 % 25)
                    val head = ((clock * speed + c * 73) % (rows * 1.6f))
                    for (r in 0..rows) {
                        val d = head - r
                        if (d > 0f && d < 10f) {
                            val alpha = ((1f - d / 10f) * (1f - 0.6f * (r.toFloat() / rows.coerceAtLeast(1))) * 0.24f)
                            drawRect(ink.copy(alpha = alpha), Offset(c * colW + 4f, r * rowH + 4f), Size(dot, dot * 2.5f))
                        }
                    }
                }
            }
            Backdrop.RELIEVE -> {
                val lines = 14
                for (i in 0 until lines) {
                    val baseY = size.height * (0.08f + 0.72f * i / lines)
                    val alpha = (1f - 0.65f * (baseY / size.height)) * if (i % 4 == 0) 0.24f else 0.13f
                    val step = 14.dp.toPx()
                    var prev = Offset(0f, baseY)
                    var x = step
                    while (x <= size.width + step) {
                        val y = baseY + sin(x * 0.008f + i * 0.9f + clock * 0.15f) * 24.dp.toPx()
                        val next = Offset(x, y)
                        drawLine(ink.copy(alpha = alpha), prev, next, strokeWidth = 1.dp.toPx())
                        prev = next
                        x += step
                    }
                }
            }
            Backdrop.LISO -> Unit
        }
    }
}

@RequiresApi(Build.VERSION_CODES.TIRAMISU)
private fun createShader(kind: Backdrop): RuntimeShader? {
    val body = when (kind) {
        Backdrop.AURORA -> AURORA_AGSL
        Backdrop.TRAMA -> TRAMA_AGSL
        Backdrop.LLUVIA -> LLUVIA_AGSL
        Backdrop.RELIEVE -> RELIEVE_AGSL
        Backdrop.LISO -> return null
    }
    return runCatching { RuntimeShader(COMMON_AGSL + body) }.getOrNull()
}

// AGSL equivalents of `apps/ios/Bruh/Scenery/Backdrop.swift` Metal shaders.
private const val COMMON_AGSL = """
uniform float time;
uniform float dark;
uniform float scale;
uniform float age;
uniform float2 size;
uniform float2 touch;

float hash(float2 p) {
    return fract(sin(dot(p, float2(127.1, 311.7))) * 43758.5453);
}
float noise(float2 p) {
    float2 i = floor(p);
    float2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + float2(1.0, 0.0)), f.x),
        mix(hash(i + float2(0.0, 1.0)), hash(i + float2(1.0, 1.0)), f.x),
        f.y
    );
}
float fbm(float2 p) {
    float s = 0.0;
    float a = 0.5;
    for (int i = 0; i < 4; i++) {
        s += a * noise(p);
        p *= 2.03;
        a *= 0.5;
    }
    return s;
}
float ripple(float2 p) {
    if (age > 1.4) return 0.0;
    float d = distance(p, touch) - age * 260.0;
    return exp(-d * d / 900.0) * (1.0 - age / 1.4);
}
half4 inkColor(float a) {
    float ca = clamp(a, 0.0, 1.0);
    float c = dark > 0.5 ? 1.0 : 0.0;
    return half4(half3(c * ca), half(ca));
}
"""

private const val AURORA_AGSL = """
half4 main(float2 fragCoord) {
    float2 p = fragCoord / scale;
    float2 q = p / max(size.x, 1.0);
    float t = time * 0.045;
    float2 warp = float2(
        fbm(q * 1.6 + float2(t, -t * 0.7)),
        fbm(q * 1.6 + float2(-t * 0.6, t) + float2(5.2, 5.2))
    );
    bool night = dark > 0.5;
    float3 a = night ? float3(0.06, 0.55, 0.62) : float3(0.40, 0.76, 0.94);
    float3 b = night ? float3(0.40, 0.24, 0.80) : float3(0.68, 0.60, 0.98);
    float3 c = night ? float3(0.05, 0.28, 0.66) : float3(0.52, 0.72, 1.00);
    float band = smoothstep(0.32, 0.72, fbm(q * float2(1.3, 2.1) + warp * 1.6 + float2(0.0, t)));
    float3 col = mix(a, b, smoothstep(0.36, 0.62, warp.x));
    col = mix(col, c, smoothstep(0.40, 0.60, warp.y));
    float top = 1.0 - smoothstep(0.05, 0.90, p.y / max(size.y, 1.0));
    float alpha = (0.22 + 0.78 * band) * (0.18 + 0.82 * top) * (night ? 0.46 : 0.48) + ripple(p) * 0.16;
    alpha = clamp(alpha + (hash(floor(fragCoord)) - 0.5) / 80.0, 0.0, 1.0);
    return half4(half3(col * alpha), half(alpha));
}
"""

private const val TRAMA_AGSL = """
half4 main(float2 fragCoord) {
    float2 p = fragCoord / scale;
    float2 cell = floor(p / 8.0);
    float2 center = (cell + 0.5) * 8.0;
    float t = time * 0.06;
    float v = fbm(center / 150.0 + float2(t, t * 0.35) + fbm(center / 260.0 - float2(t * 0.5, t * 0.5)));
    v = smoothstep(0.36, 0.72, v) + ripple(center) * 0.8;
    float r = 0.35 + 2.5 * clamp(v, 0.0, 1.0);
    float dot_ = 1.0 - smoothstep(r - 0.4, r + 0.4, distance(p, center));
    float fade = 1.0 - 0.7 * smoothstep(0.2, 1.0, p.y / max(size.y, 1.0));
    return inkColor(dot_ * fade * (dark > 0.5 ? 0.16 : 0.18));
}
"""

private const val LLUVIA_AGSL = """
half4 main(float2 fragCoord) {
    float2 p = fragCoord / scale;
    float2 cellSize = float2(11.0, 15.0);
    float2 cell = floor(p / cellSize);
    float2 inside = p - cell * cellSize;
    int gx = int(floor((inside.x - 2.0) / 2.2));
    int gy = int(floor((inside.y - 2.0) / 2.2));
    if (gx < 0 || gx > 2 || gy < 0 || gy > 4) return half4(0.0);
    float change = floor(time * 0.6 + hash(cell) * 9.0);
    if (hash(float2(cell.x * 7.0 + float(gx), cell.y * 13.0 + float(gy)) + float2(change * 0.37, change * 0.37)) < 0.56) {
        return half4(0.0);
    }
    float len_ = 110.0 + 170.0 * hash(float2(cell.x, 9.0));
    float gap = max(size.y, 1.0) + len_ + 260.0 * hash(float2(cell.x, 3.0));
    float head = mod(time * (16.0 + 26.0 * hash(float2(cell.x, 5.0))) + hash(float2(cell.x, 7.0)) * gap, gap);
    float d = head - cell.y * cellSize.y;
    float a = (d > 0.0 && d < len_) ? pow(1.0 - d / len_, 1.7) : 0.0;
    a += ripple(cell * cellSize + cellSize * 0.5) * 0.9;
    float2 local = mod(inside - 2.0, 2.2);
    float dot_ = step(local.x, 1.5) * step(local.y, 1.5);
    float fade = 1.0 - 0.6 * smoothstep(0.35, 1.0, p.y / max(size.y, 1.0));
    return inkColor(clamp(a, 0.0, 1.0) * dot_ * fade * (dark > 0.5 ? 0.26 : 0.30));
}
"""

private const val RELIEVE_AGSL = """
float relieveH(float2 p, float t) {
    float2 q = p / max(size.x, 1.0);
    return fbm(q * 1.7 + float2(t, t * 0.4) + 0.6 * fbm(q * 1.2 - float2(t, t))) * 11.0 + ripple(p) * 0.5;
}
half4 main(float2 fragCoord) {
    float2 p = fragCoord / scale;
    float t = time * 0.025;
    float h = relieveH(p, t);
    float eps = max(1.0 / scale, 0.5);
    float hx = relieveH(p + float2(eps, 0.0), t);
    float hy = relieveH(p + float2(0.0, eps), t);
    float w = max(abs(hx - h) + abs(hy - h), 0.0001);
    float near = abs(fract(h + 0.5) - 0.5);
    float line = 1.0 - smoothstep(0.4 * w, 1.3 * w, near);
    float strong = mod(abs(floor(h + 0.5)), 4.0) < 0.5 ? 1.0 : 0.55;
    float fade = 1.0 - 0.65 * smoothstep(0.25, 1.0, p.y / max(size.y, 1.0));
    return inkColor(line * strong * fade * (dark > 0.5 ? 0.21 : 0.28));
}
"""

/** Visual grid picker of all 5 backdrops, shown from Settings → Appearance → Background. */
@Composable fun BackdropPicker(
    selected: Backdrop,
    onSelect: (Backdrop) -> Unit,
    onBack: () -> Unit,
) {
    val haptic = LocalHapticFeedback.current
    Column(Modifier.fillMaxWidth().navigationBarsPadding()) {
        Row(
            Modifier.fillMaxWidth().padding(start = 8.dp, end = 16.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            IconButton(onClick = onBack) {
                Icon(Icons.AutoMirrored.Rounded.ArrowBack, stringResource(R.string.back), tint = inks.ink)
            }
            Text(
                stringResource(R.string.backdrop_title),
                Modifier.weight(1f).semantics { heading() },
                style = MaterialTheme.typography.headlineSmall,
            )
        }

        BoxWithConstraints(
            Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 8.dp),
        ) {
            val gridWidth = maxWidth
            val all = Backdrop.entries
            val across = maxOf(2, ((gridWidth.value + 14f) / 190f).toInt())
            val rows = all.chunked(across)
            Column(
                Modifier.fillMaxWidth().padding(bottom = 16.dp),
                verticalArrangement = Arrangement.spacedBy(18.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                rows.forEach { rowItems ->
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(14.dp, Alignment.CenterHorizontally),
                    ) {
                        rowItems.forEach { one ->
                            val widthMod = if (rowItems.size == across) {
                                Modifier.weight(1f)
                            } else {
                                Modifier.width((gridWidth - 14.dp * (across - 1)) / across)
                            }
                            BackdropCard(
                                kind = one,
                                chosen = one == selected,
                                onClick = {
                                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    onSelect(one)
                                },
                                modifier = widthMod,
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable private fun BackdropCard(
    kind: Backdrop,
    chosen: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val label = stringResource(kind.label)
    Column(
        modifier = modifier
            .clip(Round)
            .clickable(onClick = onClick)
            .semantics(mergeDescendants = true) {
                selected = chosen
                contentDescription = label
            },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(
            Modifier
                .fillMaxWidth()
                .height(196.dp)
                .clip(Round)
                .background(inks.paper)
                .border(
                    BorderStroke(if (chosen) 2.5.dp else 1.dp, if (chosen) inks.ink else inks.line),
                    Round,
                ),
        ) {
            BackdropView(kind = kind, still = true, modifier = Modifier.fillMaxSize())
            androidx.compose.animation.AnimatedVisibility(
                visible = chosen,
                modifier = Modifier.align(Alignment.BottomEnd).padding(10.dp),
                enter = scaleIn(lively()) + fadeIn(soft()),
                exit = scaleOut(soft()) + fadeOut(soft()),
            ) {
                Box(
                    Modifier.size(26.dp).clip(CircleShape).background(inks.ink),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(Icons.Rounded.Check, null, Modifier.size(15.dp), inks.paper)
                }
            }
        }
        Text(
            label,
            style = MaterialTheme.typography.bodyMedium.copy(
                fontWeight = if (chosen) FontWeight.SemiBold else FontWeight.Normal,
            ),
            color = inks.ink,
        )
    }
}
