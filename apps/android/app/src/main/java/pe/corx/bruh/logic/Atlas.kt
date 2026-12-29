// The part of the world a map shows and how it moves, with no interface. The world is a square from 0 to 1, as every web map
// stretches it, so that what is drawn over it matches any other map.
package pe.corx.bruh.logic

import kotlin.math.*
import pe.corx.bruh.md.Spot

data class Mark(val lat: Double, val lon: Double)
val Spot.mark get() = if (lat != null && lon != null) Mark(lat, lon) else null

fun east(lon: Double) = lon / 360 + 0.5
fun south(lat: Double) = 0.5 - ln(tan(PI / 4 + Math.toRadians(lat) / 2)) / (2 * PI)
private fun latitude(y: Double) = Math.toDegrees(atan(sinh((0.5 - y) * 2 * PI)))

/** About 150 m across, and nearly the whole world. */
private const val NEAR = 0.0015 / 360
private const val FAR = 320.0 / 360

/** What is seen: the point in the middle and how much of the world fits across. */
data class Eye(val x: Double, val y: Double, val wide: Double) {
    /** Where a point falls in a picture of this size, in its own pixels. */
    fun place(at: Mark, w: Float, h: Float): Pair<Float, Float> {
        val scale = w / wide
        return (w / 2 + (east(at.lon) - x) * scale).toFloat() to (h / 2 + (south(at.lat) - y) * scale).toFloat()
    }
    /** After the finger dragged it so many pixels. */
    fun moved(dx: Float, dy: Float, w: Float) = Eye(x - dx * wide / w, y - dy * wide / w, wide).kept()
    /** So many times closer, with what is under the fingers staying under them. */
    fun closer(times: Float, fx: Float, fy: Float, w: Float, h: Float): Eye {
        val next = (wide / times).coerceIn(NEAR, FAR)
        val left = (wide - next) / w
        return Eye(x + (fx - w / 2) * left, y + (fy - h / 2) * left, next).kept()
    }
    private fun kept() = Eye(x.coerceIn(0.0, 1.0), y.coerceIn(0.0, 1.0), wide)
    val centre get() = Mark(latitude(y), (x - 0.5) * 360)
    /** Metres across: the further from the equator, the less a degree is. */
    val metres get() = wide * 40_075_017 * cos(Math.toRadians(latitude(y)))

    companion object {
        /** All of the points with air around, in a picture of this shape. One alone is seen with its streets around, not a dot in nothing. */
        fun around(points: List<Mark>, w: Float, h: Float): Eye? {
            if (points.isEmpty()) return null
            val xs = points.map { east(it.lon) }; val ys = points.map { south(it.lat) }
            val across = max((xs.max() - xs.min()) * 1.45, (ys.max() - ys.min()) * 1.7 * w / h)
            return Eye((xs.max() + xs.min()) / 2, (ys.max() + ys.min()) / 2, across.coerceIn(0.006 / 360, FAR))
        }
        fun between(a: Eye, b: Eye, t: Float): Eye {
            // Evenly in times closer, not in width: that is how going nearer is felt.
            val wide = a.wide * (b.wide / a.wide).pow(t.toDouble())
            val along = if (abs(a.wide - b.wide) < 1e-15) t.toDouble() else (a.wide - wide) / (a.wide - b.wide)
            return Eye(a.x + (b.x - a.x) * along, a.y + (b.y - a.y) * along, wide)
        }
    }
}

/** The round step of a scale or a grid that fits in about `most`. */
fun nice(most: Double): Double {
    val power = 10.0.pow(floor(log10(max(most, 1e-9))))
    return power * if (most >= power * 5) 5 else if (most >= power * 2) 2 else 1
}

/** Metres between two points, as the crow flies. */
fun apart(a: Mark, b: Mark): Double {
    val lat = Math.toRadians(b.lat - a.lat) / 2; val lon = Math.toRadians(b.lon - a.lon) / 2
    val h = sin(lat).pow(2) + cos(Math.toRadians(a.lat)) * cos(Math.toRadians(b.lat)) * sin(lon).pow(2)
    return 2 * 6_371_000 * asin(min(1.0, sqrt(h)))
}

/** What a map app is asked to show: a point with its name, or an address to look for. */
fun geo(lat: Double?, lon: Double?, name: String, encode: (String) -> String) =
    if (lat != null && lon != null) "geo:$lat,$lon?q=$lat,$lon(${encode(name)})" else "geo:0,0?q=${encode(name)}"
/** The same part of the world, with nothing chosen. */
fun Eye.geo(): String {
    val at = centre
    return "geo:%.5f,%.5f?z=%d".format(java.util.Locale.ROOT, at.lat, at.lon, (log2(1 / wide)).roundToInt().coerceIn(1, 20) + 1)
}
