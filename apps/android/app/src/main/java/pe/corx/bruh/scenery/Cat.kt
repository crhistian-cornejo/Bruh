// The little SDF cat that walks along the top of the composer (matching `app/src/landscape/cat.rs` and `Cat.swift`).
package pe.corx.bruh.scenery

import android.graphics.Bitmap
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt

object Cat {
    const val WIDE = 66
    const val TALL = 50
    const val STEPS = 12
    const val STRIDE = 30.0

    sealed interface Pose {
        data class Walking(val step: Int) : Pose
        data class Sitting(val pose: Int) : Pose
    }

    /** While sitting, the cat occasionally swishes its tail and blinks. */
    fun rest(time: Double): Int {
        fun part(x: Double) = x - floor(x)
        val tail = part(time / 5.2)
        if (part((time + 1.0) / 4.3) < 0.04) return 3
        return when {
            tail < 0.07 -> 1
            tail < 0.17 -> 2
            tail < 0.24 -> 1
            else -> 0
        }
    }

    private data class P(val x: Double, val y: Double) {
        operator fun plus(o: P) = P(x + o.x, y + o.y)
        operator fun minus(o: P) = P(x - o.x, y - o.y)
        operator fun times(s: Double) = P(x * s, y * s)
    }

    private fun dot(a: P, b: P) = a.x * b.x + a.y * b.y
    private fun len(a: P) = hypot(a.x, a.y)

    private fun rod(p: P, a: P, b: P, r: Double): Double {
        val pa = p - a
        val ba = b - a
        val h = min(max(dot(pa, ba) / max(dot(ba, ba), 1e-9), 0.0), 1.0)
        return len(pa - ba * h) - r
    }

    private fun ball(p: P, c: P, r: Double): Double = len(p - c) - r

    private fun corner(p: P, a: P, b: P, c: P): Double {
        val e0 = b - a; val e1 = c - b; val e2 = a - c
        val v0 = p - a; val v1 = p - b; val v2 = p - c
        val turn = e0.x * e2.y - e0.y * e2.x
        val sign = if (turn < 0.0) -1.0 else 1.0
        var near = Double.POSITIVE_INFINITY
        var side = Double.POSITIVE_INFINITY

        fun edge(e: P, v: P) {
            val q = v - e * min(max(dot(v, e) / max(dot(e, e), 1e-9), 0.0), 1.0)
            near = min(near, dot(q, q))
            side = min(side, sign * (v.x * e.y - v.y * e.x))
        }
        edge(e0, v0)
        edge(e1, v1)
        edge(e2, v2)
        return -sqrt(near) * if (side < 0.0) -1.0 else 1.0
    }

    private fun melt(a: Double, b: Double, k: Double): Double {
        val h = min(max(0.5 + 0.5 * (b - a) / k, 0.0), 1.0)
        return b + (a - b) * h - k * h * (1.0 - h)
    }

    private fun tail(p: P, c0: P, c1: P, c2: P, c3: P, thick: Double): Double {
        fun at(t: Double): P {
            val u = 1.0 - t
            return c0 * (u * u * u) + c1 * (3.0 * u * u * t) + c2 * (3.0 * u * t * t) + c3 * (t * t * t)
        }
        var near = Double.POSITIVE_INFINITY
        var prev = at(0.0)
        for (i in 0 until 9) {
            val next = at((i + 1) / 9.0)
            near = min(near, rod(p, prev, next, thick * (1.0 - 0.4 * (i / 9.0))))
            prev = next
        }
        return near
    }

    private fun head(p: P, c: P): Double {
        val q = p - c
        var skull = melt(ball(q, P(0.0, 0.0), 6.9), ball(q, P(4.6, 2.6), 3.3), 2.0)
        skull = min(skull, corner(q, P(-6.4, -2.6), P(-4.6, -11.2), P(0.0, -6.0)))
        return min(skull, corner(q, P(0.6, -6.2), P(4.6, -11.0), P(6.0, -2.8)))
    }

    private data class Shape(val near: Double, val far: Double, val eye: P)

    private fun walking(p: P, step: Int): Shape {
        val turn = PI * 2.0
        val phase = step.toDouble() / STEPS * turn
        val bob = 0.8 * sin(2.0 * phase)
        fun up(x: Double, y: Double) = P(x, y + bob)
        fun leg(hip: P, off: Double, back: Boolean): Double {
            val a = phase + off
            val foot = P(hip.x + 6.8 * cos(a), 46.8 - 4.2 * max(-sin(a), 0.0))
            val knee = P((hip.x + foot.x) / 2.0 + if (back) -2.2 else 1.4, (hip.y + foot.y) / 2.0)
            return min(rod(p, hip, knee, 3.0), min(rod(p, knee, foot, 2.0), rod(p, foot, P(foot.x + 2.2, foot.y + 0.3), 1.6)))
        }
        val trunk = melt(rod(p, up(19.0, 28.5), up(40.0, 27.5), 7.0), ball(p, up(42.0, 27.0), 6.6), 4.0)
        val neck = melt(trunk, rod(p, up(43.0, 25.0), up(50.0, 19.0), 4.6), 3.5)
        val sway = 3.0 * sin(phase)
        val body = min(
            melt(neck, tail(p, up(14.0, 25.0), up(4.0, 26.0), P(3.0 + sway * 0.4, 12.0 + bob), P(8.0 + sway, 5.0 + bob), 2.3), 2.0),
            head(p, up(53.0, 17.5)),
        )
        val near = melt(body, min(leg(up(18.5, 31.0), 0.0, true), leg(up(41.5, 31.0), turn * 0.25, false)), 1.6)
        val far = min(leg(up(21.5, 31.0), turn * 0.5, true), leg(up(38.5, 31.0), turn * 0.75, false))
        return Shape(near, far, up(56.0, 16.8))
    }

    private fun sitting(p: P, pose: Int): Shape {
        val lift = if (pose < 3) pose * 4.5 else 0.0
        val back = melt(ball(p, P(25.0, 36.5), 10.6), rod(p, P(30.0, 31.0), P(36.5, 21.5), 7.0), 7.0)
        var front = melt(back, rod(p, P(38.5, 27.0), P(40.0, 45.0), 2.9), 2.5)
        front = min(front, min(rod(p, P(40.0, 46.4), P(43.0, 46.6), 1.9), rod(p, P(25.0, 46.0), P(33.0, 46.4), 2.1)))
        val all = melt(front, tail(p, P(18.0, 45.5), P(10.0, 48.5), P(5.0, 46.0 - lift), P(3.0, 40.0 - lift * 1.4), 2.4), 1.5)
        val c = P(40.5, 13.5)
        return Shape(min(all, head(p, c)), Double.POSITIVE_INFINITY, P(c.x + 3.2, c.y - 0.6))
    }

    /** Renders one cat frame to ARGB pixels. Looking left mirrors horizontally. */
    fun pixels(pose: Pose, left: Boolean, dark: Boolean): IntArray {
        val out = IntArray(WIDE * TALL)
        val rgb = if (dark) 0x00FFFFFF else 0x00000000
        val strength = (if (dark) 1.0 else 0.86) * 255.0
        val open = if (pose is Pose.Sitting) pose.pose < 3 else true

        fun sample(p: P): Shape = when (pose) {
            is Pose.Walking -> walking(p, pose.step)
            is Pose.Sitting -> sitting(p, pose.pose)
        }

        for (y in 0 until TALL) {
            for (x in 0 until WIDE) {
                val p = P(x + 0.5, y + 0.5)
                val here = sample(p)
                val alpha = when {
                    here.near < 0.0 -> {
                        if (abs(p.x - here.eye.x) < 1.1 && abs(p.y - here.eye.y) < if (open) 1.6 else 0.6) 0.0
                        else if (sample(P(p.x + 1.0, p.y - 1.8)).near > 0.0) 0.62
                        else if ((x + y) % 2 == 0) 0.44
                        else 0.33
                    }
                    here.far < 0.0 -> 0.24
                    else -> 0.0
                }
                if (alpha <= 0.0) continue
                val dstX = if (left) WIDE - 1 - x else x
                val a = min(alpha * strength, 255.0).toInt()
                if (a > 0) out[y * WIDE + dstX] = (a shl 24) or rgb
            }
        }
        return out
    }

    fun image(pose: Pose, left: Boolean, dark: Boolean): ImageBitmap =
        Bitmap.createBitmap(pixels(pose, left, dark), WIDE, TALL, Bitmap.Config.ARGB_8888).asImageBitmap()
}
