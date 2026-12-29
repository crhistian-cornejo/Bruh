// What crosses the chat sky (matching `app/src/landscape/sky.rs` and `Sky.swift`): sun/moon, drifting clouds and gentle showers.
package pe.corx.bruh.scenery

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import kotlin.math.floor
import kotlin.math.roundToInt

object Sky {
    data class CloudSpec(val which: Int, val from: Double, val high: Double, val speed: Double)
    data class OrbPath(val x: Double, val y: Double, val level: Double)
    data class Shower(val turn: Int, val strong: Double)

    val clouds = listOf(
        CloudSpec(0, 0.16, 0.13, 3.2),
        CloudSpec(1, 0.55, 0.29, 2.1),
        CloudSpec(2, 0.86, 0.08, 2.6),
        CloudSpec(3, 0.34, 0.20, 1.7),
    )

    /** Horizontal offset of a cloud relative to screen center, in dp. */
    fun cloud(one: CloudSpec, time: Double, wide: Double): Double {
        val span = wide + 2.0 * Engraving.CLOUD_WIDE
        var at = (one.from * span + time * one.speed) % span
        if (at < 0.0) at += span
        return at - span / 2.0 - Engraving.CLOUD_WIDE / 2.0
    }

    /** Arc of the sun or moon setting as `gone` moves from 0 to 1. */
    fun path(night: Boolean, gone: Double): OrbPath =
        OrbPath(
            x = (if (night) -84.0 else 46.0) * gone,
            y = 128.0 * gone * gone,
            level = 1.0 - Engraving.smooth(gone / 0.72),
        )

    private const val SHOWER = 46.0
    private const val POURS = 19.0

    /** How hard it rains at `time` (seconds), and which shower cycle it belongs to. */
    fun pouring(time: Double): Shower {
        val turn = floor(time / SHOWER)
        val ago = time - turn * SHOWER - 6.0
        val strong = Engraving.smooth(ago / 3.5) * Engraving.smooth((POURS - ago) / 5.0)
        return Shower(turn.toInt(), strong)
    }
}

/** Lazily cached day/night orb and cloud bitmaps for the live sky overlay. */
class SkyArt {
    private val orbs = HashMap<Int, ImageBitmap>()
    private val puffs = HashMap<Int, ImageBitmap>()

    private fun orb(night: Boolean, dark: Boolean): ImageBitmap {
        val key = (if (night) 2 else 0) + (if (dark) 1 else 0)
        return orbs.getOrPut(key) { Engraving.orb(night, dark) }
    }

    private fun puff(which: Int, dark: Boolean): ImageBitmap {
        val key = which * 2 + (if (dark) 1 else 0)
        return puffs.getOrPut(key) { Engraving.puff(41 + 7 * which, dark) }
    }

    /**
     * Draws sun/moon, clouds and occasional rain onto `DrawScope`.
     * Coordinates in `land` are in logical dp; `scale` maps dp to canvas pixels.
     */
    fun draw(
        scope: DrawScope,
        land: Engraving,
        scale: Float,
        night: Double,
        time: Double?,
        alphaScale: Float = 1f,
        orbAt: Double = 0.8,
        sunk: Double = 0.0,
    ) {
        if (!land.full || land.foot <= 330 || alphaScale <= 0.01f) return
        val top = land.moonTop.toDouble()
        val foot = land.foot.toDouble()
        val wide = scope.size.width / scale.toDouble()

        fun paint(image: ImageBitmap, xDp: Double, yDp: Double, wDp: Double, hDp: Double, level: Double) {
            val a = (level * alphaScale).toFloat()
            if (a <= 0.01f) return
            scope.drawImage(
                image = image,
                dstOffset = IntOffset((xDp * scale).roundToInt(), (yDp * scale).roundToInt()),
                dstSize = IntSize((wDp * scale).roundToInt().coerceAtLeast(1), (hDp * scale).roundToInt().coerceAtLeast(1)),
                alpha = a.coerceIn(0f, 1f),
                filterQuality = FilterQuality.None,
            )
        }

        val side = Engraving.ORB_SIDE.toDouble()
        val pairs = arrayOf(false to night, true to (1.0 - night))
        for ((moon, gone) in pairs) {
            val way = Sky.path(moon, gone)
            val x = (wide * orbAt - side / 2.0 + way.x).roundToInt().toDouble()
            val y = (top + 46.0 - side / 2.0 + way.y + sunk).roundToInt().toDouble()
            if (way.level * (1.0 - night) > 0.01) paint(orb(moon, dark = false), x, y, side, side, way.level * (1.0 - night))
            if (way.level * night > 0.01) paint(orb(moon, dark = true), x, y, side, side, way.level * night)
        }

        val now = time ?: 0.0
        val rain = time?.let { Sky.pouring(it) }
        var rained = false
        val cw = Engraving.CLOUD_WIDE.toDouble()
        val ch = Engraving.CLOUD_TALL.toDouble()
        for (one in Sky.clouds) {
            val x = Sky.cloud(one, now, wide)
            val left = (wide / 2.0 + x).roundToInt().toDouble()
            val y = (top - 60.0 + one.high * foot).roundToInt().toDouble()
            if (1.0 - night > 0.01) paint(puff(one.which, dark = false), left, y, cw, ch, 1.0 - night)
            if (night > 0.01) paint(puff(one.which, dark = true), left, y, cw, ch, night)

            if (!rained && rain != null && rain.strong > 0.0 && x > -wide / 2.0 - 20.0 && x < wide / 2.0 - 180.0) {
                rained = true
                drops(scope, left, y + ch - 7.0, one.which, scale, night, now, rain, alphaScale)
            }
        }
    }

    private fun drops(
        scope: DrawScope,
        left: Double,
        top: Double,
        which: Int,
        scale: Float,
        night: Double,
        time: Double,
        rain: Sky.Shower,
        alphaScale: Float,
    ) {
        val shade = night.toFloat().coerceIn(0f, 1f)
        val ink = Color(shade, shade, shade, 1f)
        for (n in 0 until 30) {
            fun own(salt: Int) = Engraving.hash(n + 40 * which, 241 + salt)
            val fall = time * (0.62 + 0.3 * own(0)) + own(1)
            val round = floor(fall)
            val gone = fall - round
            val x = left + 200.0 * (0.2 + 0.6 * Engraving.hash(n * 7 + round.toInt(), 247 + rain.turn)) - gone * 7.0
            val level = 0.35 * rain.strong * Engraving.smooth(gone / 0.12) * Engraving.smooth((1.0 - gone) / 0.55) * (0.5 + 0.5 * own(2)) * alphaScale
            if (level > 0.01) {
                scope.drawRect(
                    color = ink.copy(alpha = level.toFloat().coerceIn(0f, 1f)),
                    topLeft = Offset((x * scale).toFloat(), ((top + gone * 118.0) * scale).toFloat()),
                    size = Size(scale, ((5.0 + 4.0 * own(3)) * scale).toFloat()),
                )
            }
        }
    }
}
