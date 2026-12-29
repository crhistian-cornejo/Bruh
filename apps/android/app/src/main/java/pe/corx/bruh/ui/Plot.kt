// The drawing of a chart on its axes: lines, areas, bars and loose points. As app/src/cards/chart.rs paints it.
package pe.corx.bruh.ui

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.text.font.FontWeight
import kotlin.math.*
import pe.corx.bruh.logic.*
import pe.corx.bruh.md.*

/** The lines of the grid are thin and whole, behind everything. The one of zero stands out where something rests on it. */
private const val GRID = 0.09f
private const val ZERO = 0.32f
/** How thick a bar gets, and the air between two that touch. */
private const val BAR = 26f
private const val AIR = 2f
private const val MARK = 10.5f

/** How tall its plot is, in dp. */
fun Chart.tall(): Float {
    if (kind == "scatter") return 230f
    if (!sideways) return 190f
    val n = series.size
    return max(110f, labels.size * (if (n == 1 || stacked) 40f else 14f * n + 26) + 24)
}

/** Where everything lies in a plot of this size: it is asked by who draws and by who has to know what is under the finger. */
class Frame(private val sheet: Sheet, val chart: Chart, target: String, val area: Rect) {
    val marks = if (chart.kind == "scatter") reach { it.y }.let { ticks(it.first, it.second, 5) } else chart.domain()
    private val lying = chart.sideways
    private val alone = chart.alive.singleOrNull()?.takeIf { lying }
    /** With the figure at the end of each bar the scale has nothing more to say: the longest one takes all the room. */
    val bare = alone != null && chart.target == null
    val across = if (chart.kind == "scatter") reach { it.x }.let { ticks(it.first, it.second, 6) } else emptyList()
    private val ends = if (bare) chart.series[alone!!].values.filterNotNull().let { listOf(min(0.0, it.min()), max(0.0, it.max())) } else marks
    val low = ends.first(); private val high = ends.last().let { if (it > low) it else low + 1 }
    private val side = if (lying) (if (alone == null) 0f else chart.series[alone].values.filterNotNull().maxOf { sheet.wide(chart.format(it), MARK) } + sheet.px(8f))
        else marks.maxOf { sheet.wide(chart.format(it, true), MARK) } + sheet.px(8f)
    val left = area.left + if (chart.kind == "scatter") sheet.px(6f) else 0f
    val wide = area.right - side - left
    /** The room of the letters under the plot, or over each bar that lies. */
    val foot = sheet.words("0", MARK).size.height + sheet.px(4f)
    val top = area.top + if (lying) sheet.px(4f) else sheet.px(8f)
    val high0 = area.bottom - top - if (lying) sheet.px(4f) else foot
    /** The height of each row of lying bars. */
    val band = high0 / max(1, chart.labels.size)
    val xs = if (lying || chart.kind == "scatter") emptyList() else chart.across(wide / sheet.px(1f)).map { left + it * wide }
    val aim = chart.target?.let { "${it.label ?: target} ${chart.format(it.value, true)}" }

    private fun reach(of: (Dot) -> Double) = chart.series.flatMap { it.points }.map(of).let { it.min() to it.max() }
    fun y(v: Double) = top + high0 * (1 - ((v - marks.first()) / (marks.last() - marks.first()))).toFloat()
    fun x(v: Double) = if (lying) left + wide * ((v - low) / (high - low)).toFloat() else left + wide * ((v - across.first()) / (across.last() - across.first())).toFloat()
    /** Every loose point in one row: its series, its place in it and where it is. */
    val spots = if (chart.kind != "scatter") emptyList() else chart.series.flatMapIndexed { s, all -> all.points.mapIndexed { i, p -> Triple(s, i, Offset(x(p.x), y(p.y))) } }
    val count get() = if (chart.kind == "scatter") spots.size else chart.labels.size

    /** What is nearest to the finger. */
    fun under(at: Offset): Int? = when {
        chart.kind == "scatter" -> spots.indices.minByOrNull { (spots[it].third - at).getDistance() }?.takeIf { (spots[it].third - at).getDistance() < sheet.px(36f) }
        lying -> ((at.y - top) / band).toInt().coerceIn(0, max(0, count - 1))
        else -> xs.indices.minByOrNull { abs(xs[it] - at.x) }
    }
    /** Where the card of values goes: beside the point, across and down. */
    fun beside(i: Int): Offset = when {
        chart.kind == "scatter" -> spots[i].third
        lying -> Offset(area.right, top + band * (i + 0.5f))
        else -> Offset(xs[i], area.top)
    }
}

fun Sheet.plot(f: Frame, shown: Float = 1f, hot: Int? = null) = when {
    f.chart.kind == "scatter" -> dots(f, shown, hot)
    f.chart.sideways -> lying(f, shown, hot)
    else -> standing(f, shown, hot)
}

/** The mark of a series among loose points: each has its shape too, so that telling them apart does not hang on colour. */
fun Sheet.dot(series: Int, c: Offset, radius: Float, ink: Color, ring: Float = 0f) {
    val r = px(radius)
    val shape = Path()
    fun trace(vararg all: Float) { for (i in all.indices step 2) { val x = c.x + r * all[i]; val y = c.y + r * all[i + 1]; if (i == 0) shape.moveTo(x, y) else shape.lineTo(x, y) }; shape.close() }
    when (series % 4) {
        0 -> return disc(c, radius, ink, ring)
        1 -> trace(-0.9f, -0.9f, 0.9f, -0.9f, 0.9f, 0.9f, -0.9f, 0.9f)
        2 -> trace(0f, -1.2f, 1.2f, 0.96f, -1.2f, 0.96f)
        else -> trace(0f, -1.25f, 1.25f, 0f, 0f, 1.25f, -1.25f, 0f)
    }
    if (ring > 0) stroke(shape, ring * 2, look.paper)
    scope.drawPath(shape, ink)
}

/** The line to reach, with its name over a little of the paper so that nothing runs through it. */
private fun Sheet.aim(f: Frame, a: Offset, b: Offset) {
    val said = f.aim ?: return
    rule(a, b, 1.2f, look.over(0.62f), 4f)
    val set = words(said, 10f, FontWeight.Medium, look.over(0.8f))
    val standing = a.x == b.x
    val x = (if (standing) b.x + px(5f) else a.x + px(3f)).coerceAtMost(f.area.right - set.size.width - px(3f))
    val above = a.y - set.size.height - px(2f)
    val y = if (standing) b.y - set.size.height else if (above >= f.area.top) above else a.y + px(3f)
    slab(x - px(3f), y, x + set.size.width + px(3f), y + set.size.height, look.paper.copy(alpha = 0.86f), 3f)
    write(said, x, y, size = 10f, weight = FontWeight.Medium, ink = look.over(0.8f))
}

private fun Path.follow(xs: List<Float>, ys: List<Float>, curve: String) {
    when (curve) {
        "linear" -> for (i in 1 until xs.size) lineTo(xs[i], ys[i])
        "step" -> for (i in 1 until xs.size) { val mid = (xs[i - 1] + xs[i]) / 2; lineTo(mid, ys[i - 1]); lineTo(mid, ys[i]); lineTo(xs[i], ys[i]) }
        else -> bends(xs, ys).forEachIndexed { i, b -> cubicTo(b[0], b[1], b[2], b[3], xs[i + 1], ys[i + 1]) }
    }
}
/** The same curve seen from its other end. */
private fun Path.back(xs: List<Float>, ys: List<Float>, curve: String) {
    when (curve) {
        "linear" -> for (i in xs.lastIndex - 1 downTo 0) lineTo(xs[i], ys[i])
        "step" -> for (i in xs.lastIndex - 1 downTo 0) { val mid = (xs[i + 1] + xs[i]) / 2; lineTo(mid, ys[i + 1]); lineTo(mid, ys[i]); lineTo(xs[i], ys[i]) }
        else -> bends(xs, ys).let { all -> for (i in all.lastIndex downTo 0) cubicTo(all[i][2], all[i][3], all[i][0], all[i][1], xs[i], ys[i]) }
    }
}

private fun Sheet.standing(f: Frame, shown: Float, hot: Int?) {
    val chart = f.chart
    val right = f.left + f.wide
    f.marks.forEach { mark ->
        hair(Offset(f.left, f.y(mark)), Offset(right, f.y(mark)), look.over(GRID))
        write(chart.format(mark, true), right + px(6f), f.y(mark) - (f.foot - px(4f)) / 2, size = MARK)
    }
    // As many labels as fit without touching. A long name is cut before it takes the place of the others.
    val count = chart.labels.size
    val dates = chart.axis as? Axis.Dates
    val said = { i: Int -> dates?.let { day(it.at[i], chart.timed, false) } ?: chart.labels[i] }
    val sample = (0 until count).let { all -> if (count > 60) all.step(count / 60) else all }
    val longest = min(sample.maxOf { wide(said(it), MARK) }, px(76f)) + px(10f)
    val every = if (chart.axis == Axis.Names) max(1, ceil(count * longest / f.wide).toInt()) else max(max(1, ceil(count / 6f).toInt()), ceil(count * longest / f.wide).toInt())
    var free = -Float.MAX_VALUE
    for (i in 0 until count step every) {
        val set = words(said(i), MARK, most = max(px(76f), f.wide / count * every - px(6f)))
        val x = (f.xs[i] - set.size.width / 2f).coerceIn(f.left, max(f.left, right - set.size.width))
        // Dates that are not evenly apart may fall close together.
        if (x < free) continue
        write(said(i), x, f.top + f.high0 + px(4f), size = MARK, most = max(px(76f), f.wide / count * every - px(6f)))
        free = x + set.size.width + px(6f)
    }
    val live = chart.alive
    if (live.isEmpty()) return
    val stacked = chart.stacked && live.size > 1
    val zero = f.marks.first() <= 0 && f.marks.last() >= 0
    if (chart.kind == "bar") {
        val n = if (stacked) 1 else live.size
        val thick = ((f.wide / count * 0.72f - px(AIR) * (n - 1)) / n).coerceIn(1f, px(BAR))
        val group = thick * n + px(AIR) * (n - 1)
        for (i in 0 until count) live.forEachIndexed { k, s ->
            val (from, to) = chart.span(s, i) ?: return@forEachIndexed
            val x = f.xs[i] - group / 2 + if (stacked) 0f else k * (thick + px(AIR))
            val a = f.y(from * shown); val z = f.y(to * shown)
            // Only the end that says the figure is round: the other rests on zero or on the one under it.
            val end = !stacked || live.drop(k + 1).all { (chart.series[it].values[i] ?: 0.0) == 0.0 }
            val gap = if (stacked && !end && abs(a - z) > px(AIR) + 1) px(AIR) else 0f
            val round = if (!end) floatArrayOf(0f) else if (to >= from) floatArrayOf(4f, 4f, 0f, 0f) else floatArrayOf(0f, 0f, 4f, 4f)
            slab(x, min(a, z) + gap, x + thick, max(a, z), look.series(s, chart.series[s].color).copy(alpha = if (hot == null || hot == i) 1f else 0.3f), *round)
        }
        if (zero) hair(Offset(f.left, f.y(0.0)), Offset(right, f.y(0.0)), look.over(ZERO))
    } else {
        if (f.marks.first() < 0 && f.marks.last() > 0) hair(Offset(f.left, f.y(0.0)), Offset(right, f.y(0.0)), look.over(ZERO))
        // Lines draw themselves from the left.
        scope.clipRect(f.left - px(40f), -Float.MAX_VALUE, f.left - px(40f) + (f.wide + px(80f)) * shown, Float.MAX_VALUE) { live.forEach { s -> line(f, s, stacked) } }
    }
    chart.target?.let { aim(f, Offset(f.left, f.y(it.value)), Offset(right, f.y(it.value))) }
    if (chart.kind != "bar" && hot != null && hot < count) {
        hair(Offset(f.xs[hot], f.top), Offset(f.xs[hot], f.top + f.high0), look.over(0.3f))
        live.forEach { s -> chart.span(s, hot)?.let { disc(Offset(f.xs[hot], f.y(it.second)), 4f, look.series(s, chart.series[s].color), 2f) } }
    }
}

private fun Sheet.line(f: Frame, s: Int, stacked: Boolean) {
    val chart = f.chart
    val ink = look.series(s, chart.series[s].color)
    val area = chart.kind == "area"
    runs(chart.labels.indices.map { chart.span(s, it) }).forEach { run ->
        val xs = run.map { f.xs[it.i] }; val ys = run.map { f.y(it.to) }
        // One alone between two holes is still a figure.
        if (run.size == 1) return@forEach disc(Offset(xs[0], ys[0]), 3f, ink)
        if (area) {
            val base = run.map { f.y(max(it.from, f.marks.first())) }
            val under = Path().apply { moveTo(xs[0], ys[0]); follow(xs, ys, chart.curve); lineTo(xs.last(), base.last()); back(xs, base, chart.curve); close() }
            val deep = if (stacked) 0.34f else 0.2f
            scope.drawPath(under, Brush.verticalGradient(listOf(ink.copy(alpha = deep), ink.copy(alpha = if (stacked) deep * 0.6f else 0.01f)), ys.min(), base.max()))
        }
        stroke(Path().apply { moveTo(xs[0], ys[0]); follow(xs, ys, chart.curve) }, if (area) 2f else 2.2f, ink)
        if (chart.markers) xs.indices.forEach { disc(Offset(xs[it], ys[it]), 3.5f, ink, 1.5f) }
    }
}

/** Bars lying down: the name over each one and the value at its end. */
private fun Sheet.lying(f: Frame, shown: Float, hot: Int?) {
    val chart = f.chart
    val live = chart.alive
    if (live.isEmpty()) return
    val stacked = chart.stacked && live.size > 1
    val n = if (stacked) 1 else live.size
    val single = live.size == 1
    val bottom = f.top + f.band * chart.labels.size
    // With each figure at the end of its bar there is no scale to read, so no lines for it either.
    if (!single) f.marks.forEach { hair(Offset(f.x(it), f.top), Offset(f.x(it), bottom), look.over(GRID)) }
    val figures = mutableListOf<Triple<String, Float, Float>>()
    chart.labels.forEachIndexed { i, label ->
        val inner = f.band - f.foot - px(2f)
        val thick = min(if (n == 1) min(f.band * 0.5f, inner) else min(f.band * 0.7f / n, inner / n), px(BAR))
        val start = f.top + i * f.band + f.foot
        write(label, f.left, start - f.foot, size = 11f, most = f.area.right - f.left)
        live.forEachIndexed { k, s ->
            val (from, to) = chart.span(s, i) ?: return@forEachIndexed
            val y = start + if (stacked) 0f else k * thick
            val a = f.x(from * shown); val z = f.x(to * shown)
            val end = !stacked || live.drop(k + 1).all { (chart.series[it].values[i] ?: 0.0) == 0.0 }
            val gap = if (stacked && !end && abs(z - a) > px(AIR) + 1) px(AIR) else 0f
            val round = if (!end) floatArrayOf(0f) else if (to >= from) floatArrayOf(0f, 4f, 4f, 0f) else floatArrayOf(4f, 0f, 0f, 4f)
            slab(min(a, z), y, max(a, z) - gap, y + thick - if (n > 1) px(AIR) else 0f, look.series(s, chart.series[s].color).copy(alpha = if (hot == null || hot == i) 1f else 0.3f), *round)
            if (single) figures += Triple(chart.format(to), max(a, z) + px(6f), y + (thick - f.foot + px(4f)) / 2)
        }
    }
    if (f.low < 0 || !single) hair(Offset(f.x(0.0), f.top + f.foot), Offset(f.x(0.0), bottom), look.over(ZERO))
    chart.target?.let { aim(f, Offset(f.x(it.value), f.top + f.foot), Offset(f.x(it.value), bottom)) }
    // Over a little of the paper: the line to reach does not cross them out.
    figures.forEach { (said, x, y) ->
        if (chart.target != null) slab(x - px(2f), y, x + wide(said, MARK) + px(3f), y + f.foot - px(4f), look.paper, 3f)
        write(said, x, y, size = MARK, weight = FontWeight.Medium, ink = look.soft.copy(alpha = shown.coerceIn(0f, 1f)))
    }
}

private fun Sheet.dots(f: Frame, shown: Float, hot: Int?) {
    val chart = f.chart
    val right = f.left + f.wide; val bottom = f.top + f.high0
    f.marks.forEach { v ->
        hair(Offset(f.left, f.y(v)), Offset(right, f.y(v)), look.over(GRID))
        write(chart.format(v, true), right + px(6f), f.y(v) - (f.foot - px(4f)) / 2, size = MARK)
    }
    var free = -Float.MAX_VALUE
    f.across.forEachIndexed { i, v ->
        hair(Offset(f.x(v), f.top), Offset(f.x(v), bottom), look.over(GRID))
        val said = shown(v, chart.xunit, true)
        val long = wide(said, MARK)
        val x = (f.x(v) - long * if (i == 0) 0f else 0.5f).coerceAtMost(right - long)
        if (x >= free) { write(said, x, bottom + px(4f), size = MARK); free = x + long + px(6f) }
    }
    f.spots.forEachIndexed { k, (s, _, at) ->
        dot(s, at, 4.5f * shown.coerceIn(0f, 1f) + if (hot == k) 1.5f else 0f, look.series(s, chart.series[s].color).copy(alpha = if (hot == null || hot == k) 1f else 0.45f), 1.5f)
    }
    // Their names, while they are few and none falls on another.
    val named = f.spots.filter { (s, i, _) -> chart.series[s].points[i].label.isNotEmpty() }
    if (named.size > 16 || shown < 0.9f) return
    val taken = f.spots.map { (_, _, at) -> Rect(at, px(6f)) }.toMutableList()
    named.forEach { (s, i, at) ->
        val words = chart.series[s].points[i].label
        val set = words(words, MARK)
        val w = set.size.width.toFloat(); val h = set.size.height.toFloat()
        val spot = listOf(Offset(at.x + px(8f), at.y - h / 2), Offset(at.x - px(8f) - w, at.y - h / 2)).map { Rect(it, androidx.compose.ui.geometry.Size(w, h)) }
            .firstOrNull { r -> r.left >= f.left && r.right <= right && taken.none { it.overlaps(r) } } ?: return@forEach
        write(words, spot.left, spot.top, size = MARK)
        taken += spot
    }
}
