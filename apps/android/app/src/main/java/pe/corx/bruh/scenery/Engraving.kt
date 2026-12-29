// The engraved dot landscape behind a conversation (matching `app/src/landscape/engrave.rs` and `Engraving.swift`):
// misty mountain ridges, halftone ASCII-style stippling, pines, grass, sun/moon orbs and drifting clouds.
package pe.corx.bruh.scenery

import android.graphics.Bitmap
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.exp
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.roundToInt

/**
 * Parameters for one static landscape engraving in logical dp coordinates (1 dot = 1 dp).
 * Drawn once off the UI thread and cached until size, ground line or day/night ink changes.
 */
data class Engraving(
    val width: Int,
    val height: Int,
    val foot: Int,
    val moonTop: Int,
    val dark: Boolean,
    val part: Part? = null,
) {
    /** Single depth slice for parallax in the welcome panorama; null draws the whole scene. */
    enum class Part { FAR, MIDDLE, NEAR }

    private data class Ridge(
        val base: Double,
        val high: Double,
        val length: Double,
        val seed: Int,
        val ink: Double,
        val mist: Double,
    )

    val full: Boolean get() = foot > 330

    private val top: Double
        get() = max(0.0, if (full) max(foot * 0.36, foot - 330.0) else foot - 96.0)

    private val ridges: List<Ridge>
        get() {
            if (!full) {
                return listOf(
                    Ridge(14.0, 54.0, 150.0, 21, 0.19, 26.0),
                    Ridge(2.0, 26.0, 90.0, 47, 0.24, 16.0),
                )
            }
            val k = min((foot - top) / 330.0, 1.0)
            return listOf(
                Ridge(96.0 * k, 215.0 * k, 330.0, 3, 0.19, 78.0 * k),
                Ridge(46.0 * k, 138.0 * k, 230.0, 33, 0.25, 58.0 * k),
                Ridge(12.0 * k, 62.0 * k, 170.0, 61, 0.31, 40.0 * k),
            )
        }

    private fun line(ridge: Ridge, x: Double): Double {
        val u = x / width.coerceAtLeast(1) * 2.0 - 1.0
        val open = 0.5 + 0.5 * smooth(min(abs(u) * 1.15, 1.0))
        return foot - ridge.base - ridge.high * open * crest(x + 900.0, ridge.length, ridge.seed)
    }

    private fun drawn(count: Int): List<Int> = when (part) {
        null -> (0 until count).toList()
        Part.FAR -> listOf(0)
        Part.MIDDLE -> if (count > 2) listOf(1) else emptyList()
        Part.NEAR -> listOf(count - 1)
    }

    /** Silhouette points along this layer's highest ridge so nearer layers can mask farther ones during parallax. */
    fun crest(step: Double = 3.0): List<Pair<Double, Double>> {
        val ridgeList = ridges
        val own = drawn(ridgeList.size)
        if (own.isEmpty()) return emptyList()
        val points = mutableListOf<Pair<Double, Double>>()
        var x = 0.0
        while (x <= width + step) {
            var best = foot.toDouble()
            for (idx in own) {
                val y = line(ridgeList[idx], x + 0.5)
                if (y < best) best = y
            }
            points += x to best
            x += step
        }
        return points
    }

    /** Highest mountain point at horizontal coordinate `x`; stars below this are occluded. */
    fun skyline(x: Double): Double {
        var best = foot.toDouble()
        for (ridge in ridges) {
            val y = line(ridge, x)
            if (y < best) best = y
        }
        return best
    }

    private fun pine(x: Double, y: Double, nearest: Ridge): Double {
        val apart = 10.0
        val at = floor(x / apart).toInt()
        var most = 0.0
        for (n in (at - 2)..(at + 2)) {
            val mid = (n + 0.5 + (hash(n, 77) - 0.5) * 0.7) * apart
            val u = abs(mid / width.coerceAtLeast(1) * 2.0 - 1.0)
            val crowd = min(max((u - 0.4) / 0.5, 0.0), 1.0) * (0.55 + 0.45 * noise(mid / 70.0, 81))
            if (hash(n, 78) > 0.25 + crowd) continue
            val tall = (15.0 + 44.0 * crowd * (0.55 + 0.45 * hash(n, 79))) * (if (full) 1.0 else 0.6)
            val root = line(nearest, mid) + 6.0
            val t = (y - (root - tall)) / tall
            if (t < 0.0 || t > 1.0) continue
            val tier = t * max((tall / 6.5).roundToInt().toDouble(), 3.0)
            val half = tall * 0.24 * t * (0.45 + 0.55 * (tier - floor(tier))) + 0.6
            val inside = half - abs(x - mid)
            if (inside > 0.0) most = max(most, min(inside / half, 1.0))
        }
        return most
    }

    /** Renders unpremultiplied ARGB pixels (0xAARRGGBB) for the mountain, pine and grass engraving. */
    fun renderPixels(): IntArray {
        val w = width
        val h = height
        if (w <= 0 || h <= 0) return IntArray(0)
        val pixels = IntArray(w * h)
        val rgb = if (dark) 0x00FFFFFF else 0x00000000
        val strength = (if (dark) 1.0 else 0.86) * 255.0

        val start = top.toInt().coerceIn(0, h)
        val low = min(foot + 34, h)
        val spanY = max(low - start, 0)
        if (spanY == 0) return pixels

        val ridgeList = ridges
        val ownIndices = drawn(ridgeList.size)
        if (ownIndices.isEmpty()) return pixels
        val nearest = ridgeList.last()
        val drawsNear = part == null || part == Part.NEAR
        val tops = ridgeList.map { ridge ->
            DoubleArray(w + 19) { idx -> line(ridge, (idx - 9) + 0.5) }
        }

        for (x in 0 until w) {
            val fx = x + 0.5
            val edge = foot - 5.0 + 2.0 * noise(fx / 60.0, 91)
            val blade = 10.0 * max(noise(fx / 1.9, 92) - 0.5, 0.0) * 2.0 * (0.3 + 0.7 * noise(fx / 70.0, 93))
            val pinesTop = line(nearest, fx) - 60.0
            val room = smooth(min(fx, w - fx) / 26.0)
            val seen = 0.92 * room

            for (y in 0 until spanY) {
                val py = start + y
                val fy = py + 0.5
                var isSolid = false
                var solidInk = 0.0
                var signDense = 0.0
                var signInk = 0.0
                var hasDot = false

                if (drawsNear && fy > edge - blade) {
                    hasDot = true
                    if (fy < edge) {
                        isSolid = true
                        solidInk = 0.30
                    } else {
                        val deep = min(max((fy - edge) / 34.0, 0.0), 1.0)
                        signDense = 0.62 - 0.34 * cloud(fx / 30.0, fy / 9.0, 5) - 0.3 * deep
                        signInk = 0.30 * (1.0 - deep)
                    }
                } else if (drawsNear && fy > pinesTop) {
                    val inside = pine(fx, fy, nearest)
                    if (inside > 0.0) {
                        hasDot = true
                        isSolid = true
                        solidInk = if (inside < 0.28) 0.31 else if ((x + y) % 2 == 0) 0.25 else 0.13
                    }
                }

                if (!hasDot) {
                    for (pos in ownIndices.lastIndex downTo 0) {
                        val index = ownIndices[pos]
                        val column = tops[index]
                        val head = column[x + 9]
                        if (fy < head) continue
                        val ridge = ridgeList[index]
                        val deep = fy - head
                        hasDot = true
                        if (deep < 1.0) {
                            isSolid = true
                            solidInk = ridge.ink * 1.15
                        } else {
                            val lit = min(max((column[x + 18] - column[x]) / 12.0, -1.0), 1.0) * 0.5 + 0.5
                            val rock = cloud((fx + deep * 0.7) / 13.0, deep / 21.0, ridge.seed) * 0.65 +
                                cloud((fx + deep * 0.7) / 5.0, deep / 9.0, ridge.seed + 5) * 0.35
                            val mist = exp(-(deep / max(ridge.mist, 0.001)).pow(1.35))
                            signDense = (0.52 * lit + 0.62 * rock - 0.08) * mist
                            signInk = ridge.ink * (0.25 + 0.75 * mist)
                        }
                        break
                    }
                }

                if (!hasDot) continue
                val ink = if (isSolid) {
                    solidInk * seen
                } else {
                    val row = y / 6
                    val across = x + (row % 2) * 2
                    val cellX = across % 4
                    val cellY = y % 6
                    if (cellX == 3 || cellY == 5) continue
                    val jitter = (hash(across / 4, row) - 0.5) * 0.12
                    val level = (min(max(signDense + jitter, 0.0), 1.0) * 9.0).roundToInt().coerceIn(0, 9)
                    if ((SIGNS[level][cellY] and (0b100 shr cellX)) == 0) continue
                    signInk * seen
                }

                val alpha = min(ink * strength, 255.0).toInt()
                if (alpha >= 3) {
                    pixels[py * w + x] = (alpha shl 24) or rgb
                }
            }
        }
        return pixels
    }

    /** Wraps the engraved pixel buffer into an immutable Compose [ImageBitmap]. */
    fun image(): ImageBitmap? {
        if (width <= 0 || height <= 0) return null
        val pixels = renderPixels()
        if (pixels.isEmpty()) return null
        return Bitmap.createBitmap(pixels, width, height, Bitmap.Config.ARGB_8888).asImageBitmap()
    }

    companion object {
        const val ORB_SIDE = 112
        const val CLOUD_WIDE = 200
        const val CLOUD_TALL = 50

        // 10 halftone stipple patterns (3x5 cells) from empty to solid, matching `engrave.rs`.
        private val SIGNS = arrayOf(
            intArrayOf(0, 0, 0, 0, 0),
            intArrayOf(0, 0, 0b010, 0, 0),
            intArrayOf(0, 0b100, 0, 0b001, 0),
            intArrayOf(0b001, 0, 0b100, 0, 0b010),
            intArrayOf(0, 0b101, 0, 0b010, 0b100),
            intArrayOf(0b010, 0b101, 0, 0b101, 0b010),
            intArrayOf(0b101, 0b010, 0b101, 0b010, 0b101),
            intArrayOf(0b101, 0b111, 0b010, 0b111, 0b101),
            intArrayOf(0b111, 0b101, 0b111, 0b101, 0b111),
            intArrayOf(0b111, 0b111, 0b111, 0b111, 0b111),
        )

        private val BAYER = doubleArrayOf(
            0.0, 0.5, 0.125, 0.625,
            0.75, 0.25, 0.875, 0.375,
            0.1875, 0.6875, 0.0625, 0.5625,
            0.9375, 0.4375, 0.8125, 0.3125,
        )

        private fun dithered(x: Int, y: Int): Double = BAYER[(y % 4) * 4 + (x % 4)]

        fun hash(x: Int, y: Int): Double {
            var n = (x.toUInt() * 0x9E3779B1u) xor (y.toUInt() * 0x85EBCA77u)
            n = (n xor (n shr 15)) * 0xC2B2AE3Du
            n = n xor (n shr 13)
            n *= 0x27D4EB2Fu
            return (n xor (n shr 16)).toDouble() / UInt.MAX_VALUE.toDouble()
        }

        fun smooth(t: Double): Double {
            val c = min(max(t, 0.0), 1.0)
            return c * c * (3.0 - 2.0 * c)
        }

        fun noise(x: Double, seed: Int): Double {
            val i = floor(x)
            val f = smooth(x - i)
            val ii = i.toInt()
            return hash(ii, seed) * (1.0 - f) + hash(ii + 1, seed) * f
        }

        fun cloud(x: Double, y: Double, seed: Int): Double {
            val ix = floor(x)
            val iy = floor(y)
            val fx = smooth(x - ix)
            val fy = smooth(y - iy)
            val a = ix.toInt() + seed * 131
            val b = iy.toInt()
            val up = hash(a, b) * (1.0 - fx) + hash(a + 1, b) * fx
            val down = hash(a, b + 1) * (1.0 - fx) + hash(a + 1, b + 1) * fx
            return up * (1.0 - fy) + down * fy
        }

        private fun crest(x: Double, length: Double, seed: Int): Double {
            var sum = 0.0
            var size = 0.56
            var step = 1.0
            for (n in 0 until 5) {
                sum += size * (1.0 - abs(2.0 * noise(x / length * step + n * 7.3, seed + n) - 1.0))
                size *= 0.48
                step *= 2.1
            }
            return sum
        }

        /** Sun (day) or moon (night) engraved into ARGB pixels. */
        fun orbPixels(night: Boolean, dark: Boolean): IntArray {
            val side = ORB_SIDE
            val pixels = IntArray(side * side)
            val rgb = if (dark) 0x00FFFFFF else 0x00000000
            val strength = (if (dark) 1.0 else 0.86) * 255.0
            val round = 21.0

            for (y in 0 until side) {
                for (x in 0 until side) {
                    val dx = x + 0.5 - side / 2.0
                    val dy = y + 0.5 - side / 2.0
                    val far = hypot(dx, dy)
                    val glow = min(max(1.0 - (far - round) / (56.0 - round), 0.0), 1.0)
                    val order = dithered(x, y)
                    var ink = 0.0
                    if (night) {
                        if (far < round) {
                            val shade = min(max((hypot(dx + 13.0, dy - 4.0) - 15.0) / 15.0, 0.0), 1.0)
                            val sea = max(cloud((dx + 40.0) / 9.0, (dy + 40.0) / 9.0, 17) - 0.45, 0.0) * 1.3
                            ink = when {
                                far > 20.0 && shade > 0.5 -> 0.5
                                shade - sea + 0.08 > order -> 0.40
                                else -> 0.08
                            }
                        } else if (far >= 22.5 && order < glow * glow * 0.55) {
                            ink = 0.05 + 0.08 * glow
                        }
                    } else {
                        val turn = atan2(dy, dx) / (2.0 * Math.PI) * 16.0
                        val ray = (turn + 0.5) - floor(turn + 0.5) - 0.5
                        val long = if (turn.roundToInt() % 2 == 0) 36.0 else 31.0
                        ink = when {
                            far < 19.8 -> if (order < 0.10 + 0.22 * smooth(far / round)) 0.16 else 0.025
                            far < round -> 0.42
                            far >= 25.0 && far < long && abs(ray) * far * (2.0 * Math.PI) / 16.0 < 0.8 ->
                                0.30 * (1.0 - (far - 25.0) / 16.0)
                            order < glow * glow * glow * 0.4 -> 0.09 * glow
                            else -> 0.0
                        }
                    }
                    val alpha = min(ink * strength, 255.0).toInt()
                    if (alpha >= 3) pixels[y * side + x] = (alpha shl 24) or rgb
                }
            }
            return pixels
        }

        fun orb(night: Boolean, dark: Boolean): ImageBitmap =
            Bitmap.createBitmap(orbPixels(night, dark), ORB_SIDE, ORB_SIDE, Bitmap.Config.ARGB_8888).asImageBitmap()

        /** A procedural dithered cloud puff for a given seed. */
        fun puffPixels(seed: Int, dark: Boolean): IntArray {
            val w = CLOUD_WIDE
            val h = CLOUD_TALL
            val pixels = IntArray(w * h)
            val rgb = if (dark) 0x00FFFFFF else 0x00000000
            val strength = (if (dark) 1.0 else 0.86) * 255.0

            val heaps = 4 + floor(hash(seed, 1) * 3.0).toInt()
            val step = 20.0 + hash(seed, 2) * 6.0
            val bx = DoubleArray(heaps)
            val by = DoubleArray(heaps)
            val br = DoubleArray(heaps)
            for (n in 0 until heaps) {
                val from = n - (heaps - 1) / 2.0
                bx[n] = 100.0 + from * step + (hash(n, seed) - 0.5) * 8.0
                val swell = max(1.0 - (from / heaps * 1.8).pow(2.0), 0.0)
                val r = 11.0 + 13.0 * swell * (0.6 + 0.4 * hash(n, seed + 1))
                by[n] = 42.0 - r * 0.45
                br[n] = r
            }

            fun inside(x: Double, y: Double): Double {
                var most = Double.NEGATIVE_INFINITY
                for (n in 0 until heaps) {
                    val d = br[n] - hypot(x - bx[n], y - by[n])
                    if (d > most) most = d
                }
                return min(most, 42.0 - y) + (cloud(x / 7.0, y / 5.0, seed + 2) - 0.5) * 2.0
            }

            for (y in 0 until h) {
                for (x in 0 until w) {
                    val fx = x + 0.5
                    val fy = y + 0.5
                    val deep = inside(fx, fy)
                    val ends = smooth(min(fx, w - fx) / 40.0)
                    val alpha = when {
                        deep > 0.0 && deep < 1.0 && fy < 37.0 -> 0.19 * smooth((37.0 - fy) / 9.0)
                        deep >= 1.0 && dithered(x, y) < 0.26 * smooth((42.0 - fy) / 18.0) * (1.0 - smooth((deep - 2.0) / 12.0) * 0.6) -> 0.13
                        y == 38 && inside(fx, 36.0) > 0.0 && noise(fx / 11.0, seed + y) > 0.3 -> 0.12
                        else -> 0.0
                    }
                    if (alpha <= 0.0) continue
                    val a = min(alpha * ends * strength, 255.0).toInt()
                    if (a >= 3) pixels[y * w + x] = (a shl 24) or rgb
                }
            }
            return pixels
        }

        fun puff(seed: Int, dark: Boolean): ImageBitmap =
            Bitmap.createBitmap(puffPixels(seed, dark), CLOUD_WIDE, CLOUD_TALL, Bitmap.Config.ARGB_8888).asImageBitmap()
    }
}
