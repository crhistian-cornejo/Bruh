// The sums behind a chart, with no drawing: the same as app/src/cards/chart.rs.
package pe.corx.bruh.logic

import kotlin.math.*
import pe.corx.bruh.md.Axis
import pe.corx.bruh.md.Chart

/** After the ink of the text, colours that stay apart also for who does not tell red from green: the order is part of it, and
 *  each has its step for the light and for the dark. With the ink they are as many as series a chart may have, so none repeats. */
private val LIGHT = intArrayOf(0xf47230, 0x00b894, 0xf2a600, 0xee7fac, 0x008a17, 0x6a4ce2, 0xec4647)
private val DARK = intArrayOf(0xe76624, 0x00a888, 0xd28e05, 0xe24d8b, 0x0aac23, 0x9887ef, 0xeb6263)
/** What a change is painted with, good and bad. */
const val UP = 0x21ad66
const val DOWN = 0xeb4a4a

private fun lightness(rgb: Int): Double {
    val parts = listOf(rgb shr 16 and 255, rgb shr 8 and 255, rgb and 255)
    return (parts.max() + parts.min()) / 510.0
}
/** The colour of a series, or null for the ink. One the model names is not used if it would be lost on this paper. */
fun tint(index: Int, hex: String?, paper: Int, dark: Boolean): Int? {
    val asked = hex?.removePrefix("#")?.takeIf { it.length == 6 }?.toIntOrNull(16)
    if (asked != null && abs(lightness(asked) - lightness(paper and 0xffffff)) > 0.15) return asked
    return if (index == 0) null else (if (dark) DARK else LIGHT)[(index - 1) % LIGHT.size]
}

/** Round figures for about `count` marks, and the domain they close. */
fun ticks(low: Double, high: Double, count: Int): List<Double> {
    val (from, to) = if (high > low) low to high else low - 1 to high + 1
    val rough = (to - from) / (max(count, 2) - 1)
    val power = 10.0.pow(floor(log10(rough)))
    val step = power * (listOf(1.0, 2.0, 2.5, 5.0, 10.0).firstOrNull { it * power >= rough } ?: 10.0)
    return (floor(from / step).toLong()..ceil(to / step).toLong()).map { it * step }
}

/** Where a series starts and ends at a point, stacked or not. Null where it is not known. */
fun Chart.span(s: Int, i: Int): Pair<Double, Double>? {
    val value = series[s].values[i] ?: return null
    if (!stacked || series.size < 2) return 0.0 to value
    val below = series.take(s).sumOf { it.values[i] ?: 0.0 }
    return below to below + value
}

fun Chart.domain(): List<Double> {
    val ends = series.indices.flatMap { s -> series[s].values.indices.mapNotNull { span(s, it) } }.flatMap { if (stacked) listOf(it.first, it.second) else listOf(it.second) }.toMutableList()
    target?.let { ends += it.value }
    // A line keeps its detail; areas and bars stand on zero.
    if (kind != "line" || ends.isEmpty()) ends += 0.0
    return ticks(ends.min(), ends.max(), 4)
}

/** Where each point lies across the plot, from 0 to 1. */
fun Chart.across(wide: Float): List<Float> {
    val at = when (val axis = axis) { is Axis.Dates -> axis.at; is Axis.Numbers -> axis.at; Axis.Names -> return labels.indices.map { (it + 0.5f) / max(1, labels.size) } }
    val low = at.min(); val high = at.max()
    val edge = min(6f / max(1f, wide), 0.1f)
    return at.map { if (high > low) edge + (1 - 2 * edge) * ((it - low) / (high - low)).toFloat() else 0.5f }
}

/** A stretch where a series is known: each point with where it starts and ends. */
data class Known(val i: Int, val from: Double, val to: Double)
/** What is not known leaves a hole: it is neither joined over nor drawn as zero. */
fun runs(all: List<Pair<Double, Double>?>): List<List<Known>> {
    val out = mutableListOf<MutableList<Known>>()
    var open = false
    all.forEachIndexed { i, v ->
        if (v == null) { open = false; return@forEachIndexed }
        if (!open) out += mutableListOf<Known>()
        out.last() += Known(i, v.first, v.second); open = true
    }
    return out
}

/** The control points of a curve that goes through every point and never overshoots, in fours: x, y, x, y. */
fun bends(xs: List<Float>, ys: List<Float>): List<FloatArray> {
    val n = xs.size
    if (n < 2) return emptyList()
    fun slope(i: Int) = (ys[i + 1] - ys[i]) / max(xs[i + 1] - xs[i], 0.0001f)
    val tangents = (0 until n).map { i ->
        if (i == 0) slope(0) else if (i == n - 1) slope(n - 2) else {
            val a = slope(i - 1); val b = slope(i)
            if (a * b <= 0) 0f else {
                val ha = xs[i] - xs[i - 1]; val hb = xs[i + 1] - xs[i]
                (sign(a) + sign(b)) * min(min(abs(a), abs(b)), 0.5f * abs((a * hb + b * ha) / (ha + hb)))
            }
        }
    }
    return (0 until n - 1).map { i ->
        val h = (xs[i + 1] - xs[i]) / 3
        floatArrayOf(xs[i] + h, ys[i] + tangents[i] * h, xs[i + 1] - h, ys[i + 1] - tangents[i + 1] * h)
    }
}

/** The angles of each slice in degrees, from the top and clockwise, for a sweep that has gone this far. */
fun sectors(values: List<Double>, sweep: Float = 1f): List<Pair<Float, Float>> {
    val total = max(values.sum(), 1e-12)
    var at = -90f
    return values.map { v -> val from = at; at += (v / total).toFloat() * 360 * sweep; from to at }
}
