// The ```chart block: the nine kinds the computer draws, with its same colours and the same sums (logic/Plot.kt).
package pe.corx.bruh.ui

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ShowChart
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.*
import pe.corx.bruh.R
import pe.corx.bruh.logic.runs
import pe.corx.bruh.logic.sectors
import pe.corx.bruh.md.*

/** How many lying bars are drawn: past these, its data has them all. */
private const val LYING = 60
/** Slow at both ends, for what draws itself along; the bars go on a spring. */
private val REVEAL = CubicBezierEasing(0.85f, 0f, 0.15f, 1f)

/** From 0 to 1 the first time it is seen, and only then: scrolling back to it does not draw it again. */
@Composable private fun entrance(bars: Boolean = false, long: Int = 1100): State<Float> {
    val reduced = LocalReduced.current
    var came by rememberSaveable { mutableStateOf(false) }
    val at = remember { Animatable(if (came || reduced) 1f else 0f) }
    LaunchedEffect(Unit) {
        came = true
        if (at.value < 1f) at.animateTo(1f, if (bars) spring(0.9f, 60f) else tween(long, easing = REVEAL))
    }
    return at.asState()
}

/** The words the drawing needs that the chart does not bring. */
data class Terms(val target: String, val others: String, val total: String, val value: String, val series: String)
@Composable private fun terms(chart: Chart) = Terms(stringResource(R.string.chart_target), stringResource(R.string.chart_others, chart.folded.size),
    stringResource(R.string.chart_total), stringResource(R.string.chart_value), stringResource(R.string.chart_series))
fun Chart.part(i: Int, terms: Terms) = if (rest(i)) terms.others else slices[i].label
private fun share(part: Double, total: Double) = number(part / total * 100, 1) + "\u00a0%"

/** The same in words, for whoever cannot see the drawing. */
@Composable private fun spoken(chart: Chart, terms: Terms): String {
    val name = chart.title ?: stringResource(R.string.chart_spoken)
    fun of(s: Series) = s.values.filterNotNull().let { it.min() to it.max() }
    val points = chart.labels.size
    return when (chart.kind) {
        "stats" -> stringResource(R.string.spoken_figure, name, chart.figures.joinToString("; ") { "${it.label} ${shown(it.value, it.unit ?: chart.unit)}" })
        "stat" -> stringResource(R.string.spoken_figure, name, listOfNotNull(chart.format(chart.value ?: 0.0), chart.delta?.let(::change)).joinToString("; "))
        "pie", "donut" -> chart.slices.sumOf { it.value }.let { total -> stringResource(R.string.spoken_figure, name, chart.slices.indices.joinToString("; ") { "${chart.part(it, terms)} ${share(chart.slices[it].value, total)}" }) }
        "scatter" -> chart.series.sumOf { it.points.size }.let { pluralStringResource(R.plurals.spoken_dots, it, name, it) }
        else -> {
            val each = chart.alive.map { s -> val (low, high) = of(chart.series[s]); stringResource(R.string.spoken_reach, chart.series[s].name, chart.format(low), chart.format(high)).trim() }
            pluralStringResource(when (chart.kind) { "bar" -> R.plurals.spoken_bars; "area" -> R.plurals.spoken_areas; else -> R.plurals.spoken_lines }, points, name, points) + ": " + each.joinToString("; ")
        }
    }
}

@Composable fun ChartCard(chart: Chart) = Card(padding = 14.dp, gap = 6.dp) {
    var listed by rememberSaveable { mutableStateOf(false) }
    /** The series that is alone, with a touch of its name. */
    var alone by rememberSaveable { mutableStateOf<Int?>(null) }
    val terms = terms(chart)
    val seen = remember(chart, alone) { chart.only(alone) }
    val said = spoken(chart, terms)
    // These say their own title, beside their figure.
    val titled = chart.kind != "stat" && chart.kind != "sparkline"
    Row(verticalAlignment = Alignment.Top) {
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            if (titled) {
                chart.title?.let { Text(it, style = MaterialTheme.typography.titleSmall) }
                chart.subtitle?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = inks.soft) }
            } else Lone(chart)
        }
        Options(chart, seen, listed, { listed = !listed }, terms)
    }
    if (!listed && chart.plotted && chart.series.size > 1) Legend(chart, alone) { alone = if (alone == it) null else it }
    if (listed) Figures(chart.rows(terms.value, terms.series), if (chart.kind == "scatter") 2 else 1)
    else Column(Modifier.semantics { contentDescription = said }, Arrangement.spacedBy(10.dp)) {
        when (chart.kind) {
            "stat" -> chart.series.firstOrNull()?.let { Spark(it.values, chart.delta?.let { d -> look().change(good(d, chart.falls)) } ?: inks.ink, Modifier.fillMaxWidth().height(48.dp)) }
            "stats" -> Stats(chart)
            "pie", "donut" -> Pie(chart, terms)
            "sparkline" -> Sparks(chart)
            else -> Plotted(seen, terms)
        }
    }
    if (chart.kind != "stat") chart.caption?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = inks.soft) }
}

/** What can be done with a chart. Its figures are always at hand: a colour or a height alone is not for everyone. */
@Composable private fun Options(chart: Chart, seen: Chart, listed: Boolean, list: () -> Unit, terms: Terms) {
    val context = LocalContext.current
    val copied = stringResource(R.string.copied)
    val say = LocalSay.current
    val shoot = shooter(chart.title ?: stringResource(R.string.chart_spoken))
    val look = look()
    val listable = chart.kind != "stat" && chart.kind != "stats"
    More(stringResource(R.string.chart_options)) { close ->
        val items = buildList<@Composable (MenuItemShapes) -> Unit> {
            if (listable) add { Choice(if (listed) Icons.AutoMirrored.Rounded.ShowChart else Icons.Rounded.TableChart, stringResource(if (listed) R.string.see_chart else R.string.see_data), it) { close(); list() } }
            add { Choice(Icons.Rounded.ContentCopy, stringResource(R.string.copy_data), it) { close(); copy(context, chart.rows(terms.value, terms.series).tabbed()); say(copied) } }
            if (chart.plotted || chart.round) shots { share -> close(); val page = page(seen, look, terms); if (share) shoot.share(page) else shoot.save(page) }.forEach(::add)
        }
        items.forEachIndexed { i, item -> item(MenuDefaults.itemShape(i, items.size)) }
    }
}

/** Touching a name leaves that series alone; touching it again brings the others back. */
@Composable private fun Legend(chart: Chart, alone: Int?, pick: (Int) -> Unit) {
    val measure = rememberTextMeasurer()
    val look = look()
    val haptic = LocalHapticFeedback.current
    val style = MaterialTheme.typography.labelMedium
    FlowRow(Modifier.offset(x = (-8).dp).padding(top = if (chart.title == null) 0.dp else 2.dp)) {
        chart.series.forEachIndexed { i, s ->
            val off = alone != null && alone != i
            Row(Modifier.clip(CircleShape).selectable(alone == i, role = androidx.compose.ui.semantics.Role.Button) { haptic.performHapticFeedback(HapticFeedbackType.SegmentTick); pick(i) }
                .heightIn(min = 32.dp).padding(horizontal = 8.dp), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
                val ink = if (off) look.over(0.25f) else look.series(i, s.color)
                Canvas(Modifier.size(10.dp)) { Sheet(this, measure, look, style).dot(if (chart.kind == "scatter") i else 0, center, 4f, ink) }
                Text(s.name.ifEmpty { "${i + 1}" }, style = style, color = if (off) inks.faint else inks.ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

/** On axes. A touch, or a finger going across, reads the figures of each place. */
@Composable private fun Plotted(whole: Chart, terms: Terms) {
    val chart = remember(whole) { if (whole.sideways && whole.labels.size > LYING) whole.copy(labels = whole.labels.take(LYING), series = whole.series.map { it.copy(values = it.values.take(LYING)) }) else whole }
    val measure = rememberTextMeasurer(64)
    val look = look()
    val style = MaterialTheme.typography.labelSmall
    val shown by entrance(chart.kind == "bar")
    val haptic = LocalHapticFeedback.current
    var hot by remember(chart) { mutableStateOf<Int?>(null) }
    /** Where things were in the last frame, to know what is under the finger. */
    val last = remember(chart) { arrayOfNulls<Frame>(1) }
    val point = { at: Offset, again: Boolean ->
        val found = last[0]?.under(at)
        val next = if (again && found == hot) null else found
        if (next != hot) { hot = next; haptic.performHapticFeedback(HapticFeedbackType.SegmentTick) }
    }
    Box {
        Canvas(Modifier.fillMaxWidth().height(chart.tall().dp)
            .pointerInput(chart) { detectTapGestures { point(it, true) } }
            .pointerInput(chart) { if (!chart.sideways) detectHorizontalDragGestures { change, _ -> change.consume(); point(change.position, false) } }) {
            val sheet = Sheet(this, measure, look, style)
            val f = last[0]?.takeIf { it.area.size == size } ?: Frame(sheet, chart, terms.target, size.toRect()).also { last[0] = it }
            sheet.plot(f, shown, hot)
        }
        hot?.takeIf { it < (last[0]?.count ?: 0) }?.let { i -> last[0]?.let { Values(it, i, look) } }
    }
    if (whole !== chart) Text(stringResource(R.string.and_more, whole.labels.size - LYING), style = style, color = inks.soft)
}

/** The figures of a place, in a card that keeps to the side of the finger where there is room. */
@Composable private fun Values(f: Frame, i: Int, look: Look) {
    val chart = f.chart
    val (head, lines) = if (chart.kind == "scatter") {
        val (s, k) = f.spots[i]
        val p = chart.series[s].points[k]
        p.label.ifEmpty { chart.series[s].name } to listOf(Triple(s, stringResource(R.string.across), shown(p.x, chart.xunit)), Triple(null, stringResource(R.string.up), chart.format(p.y)))
    } else chart.caption(i) to chart.alive.map { s -> Triple(s, if (chart.series.size > 1) chart.series[s].name else "", chart.series[s].values[i]?.let { chart.format(it) } ?: "—") }
    val at = f.beside(i)
    Column(Modifier.layout { child, limits ->
        val card = child.measure(limits.copy(minWidth = 0, minHeight = 0, maxWidth = limits.maxWidth * 2 / 3))
        val air = 12.dp.roundToPx()
        val x = if (at.x + air + card.width <= limits.maxWidth) at.x + air else at.x - air - card.width
        val y = if (chart.sideways || chart.kind == "scatter") at.y - card.height / 2 else 0f
        layout(0, 0) { card.place(x.roundToInt().coerceIn(0, max(0, limits.maxWidth - card.width)), y.roundToInt().coerceIn(0, max(0, f.area.height.roundToInt() - card.height)), 1f) }
    }.shadow(6.dp, Small).clip(Small).background(inks.card).border(1.dp, inks.line, Small).width(IntrinsicSize.Max).padding(horizontal = 11.dp, vertical = 8.dp).semantics { liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(3.dp)) {
        if (head.isNotEmpty()) Text(head, style = MaterialTheme.typography.labelSmall, color = inks.soft, maxLines = 2, overflow = TextOverflow.Ellipsis)
        lines.forEach { (s, name, value) ->
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
                Box(Modifier.size(7.dp).clip(CircleShape).background(s?.let { look.series(it, chart.series[it].color) } ?: Color.Transparent))
                Text(name, Modifier.weight(1f), style = MaterialTheme.typography.bodySmall, color = inks.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(value, style = MaterialTheme.typography.labelLarge.copy(fontFeatureSettings = "tnum"))
            }
        }
    }
}

/** One slice with its corners rounded and a hair of air at each side. Angles in degrees. */
private fun Sheet.sector(c: Offset, inner: Float, outer: Float, from: Float, to: Float, corner: Float, ink: Color) {
    fun at(r: Float, a: Float) = Offset(c.x + r * cos(a), c.y + r * sin(a))
    val air = px(1.2f)
    val a = Math.toRadians(from.toDouble()).toFloat(); val b = Math.toRadians(to.toDouble()).toFloat()
    // All of it is one slice: it has no sides.
    if (b - a > 2 * PI.toFloat() - 0.001f) return scope.drawCircle(ink, if (inner > 0) (inner + outer) / 2 else outer, c, style = if (inner > 0) drawStroke(outer - inner) else androidx.compose.ui.graphics.drawscope.Fill)
    val o0 = a + air / outer; val o1 = b - air / outer
    if (o1 - o0 <= 0.001f) return
    val round = min(px(corner), min((outer - inner) / 3, (o1 - o0) * outer / 3))
    val turn = round / outer
    val path = Path()
    fun to(p: Offset) = path.lineTo(p.x, p.y)
    fun bend(p: Offset, by: Offset) = path.quadraticTo(by.x, by.y, p.x, p.y)
    fun arc(r: Float, p: Float, q: Float) = path.arcTo(Rect(c, r), Math.toDegrees(p.toDouble()).toFloat(), Math.toDegrees((q - p).toDouble()).toFloat(), false)
    at(outer, o0 + turn).let { path.moveTo(it.x, it.y) }
    arc(outer, o0 + turn, o1 - turn)
    bend(at(outer - round, o1), at(outer, o1))
    val i0 = if (inner > 0) a + air / inner else a; val i1 = if (inner > 0) b - air / inner else b
    if (inner > 0 && i1 > i0) {
        val back = min(round / inner, (i1 - i0) / 2)
        to(at(inner + round, i1)); bend(at(inner, i1 - back), at(inner, i1))
        arc(inner, i1 - back, i0 + back)
        bend(at(inner + round, i0), at(inner, i0))
    } else to(if (inner > 0) at(inner, (a + b) / 2) else c)
    to(at(outer - round, o0)); bend(at(outer, o0 + turn), at(outer, o0))
    path.close()
    scope.drawPath(path, ink)
}
private fun drawStroke(width: Float) = androidx.compose.ui.graphics.drawscope.Stroke(width)
private const val HOLE = 0.64f

private fun Sheet.pie(chart: Chart, c: Offset, radius: Float, sweep: Float = 1f, hot: Int? = null) {
    val donut = chart.kind == "donut"
    sectors(chart.slices.map { it.value }, sweep).forEachIndexed { i, (from, to) ->
        sector(c, if (donut) radius * HOLE else 0f, radius, from, to, if (donut) 4f else 2f, look.slice(chart, i).copy(alpha = if (hot == null || hot == i) 1f else 0.35f))
    }
}

@Composable private fun Pie(chart: Chart, terms: Terms) = BoxWithConstraints {
    val measure = rememberTextMeasurer()
    val look = look()
    val style = MaterialTheme.typography.labelSmall
    val sweep by entrance(long = 900)
    val haptic = LocalHapticFeedback.current
    var hot by rememberSaveable { mutableStateOf<Int?>(null) }
    val pick = { i: Int? -> hot = if (i == hot) null else i; haptic.performHapticFeedback(HapticFeedbackType.SegmentTick) }
    val total = chart.slices.sumOf { it.value }
    val most = chart.slices.maxOf { it.value }.coerceAtLeast(1e-12)
    val donut = chart.kind == "donut"
    val round = @Composable { modifier: Modifier ->
        Box(modifier.size(168.dp), Alignment.Center) {
            Canvas(Modifier.fillMaxSize().pointerInput(chart) {
                detectTapGestures { at ->
                    val from = at - Offset(size.width / 2f, size.height / 2f)
                    val far = from.getDistance() / (size.width / 2f)
                    val angle = ((Math.toDegrees(atan2(from.y, from.x).toDouble()) + 450) % 360 - 90).toFloat()
                    pick(if (far > 1 || donut && far < HOLE) null else sectors(chart.slices.map { it.value }).indexOfFirst { angle >= it.first && angle <= it.second }.takeIf { it >= 0 })
                }
            }) { Sheet(this, measure, look, style).pie(chart, center, size.minDimension / 2, sweep, hot) }
            if (donut) Column(Modifier.width(98.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Text(hot?.let { chart.part(it, terms) } ?: terms.total, style = style, color = inks.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(chart.format(hot?.let { chart.slices[it].value } ?: total, true), style = MaterialTheme.typography.titleMedium, maxLines = 1)
            }
        }
    }
    // With large letters or little width the names need that room more.
    val roomy = maxWidth / LocalDensity.current.fontScale > 270.dp
    val parts = @Composable { modifier: Modifier ->
        Column(modifier) {
            chart.slices.forEachIndexed { i, s ->
                val ink = look.slice(chart, i)
                Row(Modifier.fillMaxWidth().clip(Small).selectable(hot == i, role = androidx.compose.ui.semantics.Role.Button) { pick(i) }.heightIn(min = 36.dp).padding(horizontal = 4.dp).alpha(if (hot == null || hot == i) 1f else 0.4f),
                    Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                    Box(Modifier.size(10.dp).clip(androidx.compose.foundation.shape.RoundedCornerShape(3.dp)).background(ink))
                    Text(chart.part(i, terms), Modifier.weight(1.1f), style = MaterialTheme.typography.bodySmall, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    // It compares them better than the round does.
                    if (roomy) Box(Modifier.weight(1f).height(4.dp)) { Box(Modifier.fillMaxHeight().fillMaxWidth((s.value / most).toFloat().coerceIn(0.02f, 1f)).clip(CircleShape).background(ink.copy(alpha = 0.55f))) }
                    val figures = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum")
                    Text(chart.format(s.value, true), Modifier.widthIn(min = 52.dp), style = figures, color = inks.soft, textAlign = TextAlign.End)
                    Text(share(s.value, total), Modifier.widthIn(min = 50.dp), style = figures.copy(fontWeight = FontWeight.SemiBold), textAlign = TextAlign.End)
                }
            }
        }
    }
    if (maxWidth < 460.dp) Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterHorizontally) { round(Modifier); parts(Modifier.fillMaxWidth()) }
    else Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(20.dp), Alignment.CenterVertically) { round(Modifier); parts(Modifier.weight(1f)) }
}

/** A small line with no axes, for a trend at a glance. */
@Composable private fun Spark(values: List<Double?>, ink: Color, modifier: Modifier) {
    val shown by entrance(long = 900)
    Canvas(modifier) {
        val seen = values.filterNotNull()
        if (seen.isEmpty()) return@Canvas
        val low = seen.min(); val high = seen.max()
        val pad = 3.dp.toPx(); val tall = size.height - pad * 2
        fun at(i: Int, v: Double) = Offset(pad + (size.width - pad * 2) * i / max(1, values.lastIndex), pad + tall * if (high > low) (1 - (v - low) / (high - low)).toFloat() else 0.5f)
        clipRect(right = size.width * shown) {
            runs(values.map { it?.let { v -> 0.0 to v } }).forEach { run ->
                val points = run.map { at(it.i, it.to) }
                if (points.size == 1) return@forEach drawCircle(ink, 2.dp.toPx(), points[0])
                val line = Path().apply { moveTo(points[0].x, points[0].y); curve(points) }
                val under = Path().apply { addPath(line); lineTo(points.last().x, size.height); lineTo(points[0].x, size.height); close() }
                drawPath(under, Brush.verticalGradient(listOf(ink.copy(alpha = 0.2f), ink.copy(alpha = 0f))))
                drawPath(line, ink, style = androidx.compose.ui.graphics.drawscope.Stroke(1.8.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
            }
        }
    }
}
private fun Path.curve(points: List<Offset>) = pe.corx.bruh.logic.bends(points.map { it.x }, points.map { it.y }).forEachIndexed { i, b -> cubicTo(b[0], b[1], b[2], b[3], points[i + 1].x, points[i + 1].y) }

/** A name, the last value and its line beside. */
@Composable private fun Sparks(chart: Chart) {
    val look = look()
    chart.series.forEachIndexed { i, s ->
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
            Column(Modifier.widthIn(min = 92.dp, max = 140.dp)) {
                if (chart.series.size > 1 || chart.title == null) Text(s.name, style = MaterialTheme.typography.bodySmall, color = inks.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
                s.values.lastOrNull { it != null }?.let { Text(chart.format(it), style = MaterialTheme.typography.titleMedium) }
            }
            Spark(s.values, look.series(i, s.color), Modifier.weight(1f).height(36.dp))
        }
    }
}

private fun change(delta: Double) = (if (delta >= 0) "+" else "") + number(delta, 1) + "\u00a0%"
/** A cost that goes down is good news. */
private fun good(delta: Double, falls: Boolean) = delta == 0.0 || (delta > 0) != falls
/** The change of a figure, with its arrow: green and red alone are not told apart by everyone. */
@Composable private fun Change(delta: Double, falls: Boolean) {
    val ink = look().change(good(delta, falls))
    Row(Modifier.clip(CircleShape).background(ink.copy(alpha = 0.14f)).padding(horizontal = 8.dp, vertical = 3.dp), Arrangement.spacedBy(3.dp), Alignment.CenterVertically) {
        Icon(Icons.Rounded.ArrowUpward, null, Modifier.size(12.dp).rotate(if (delta >= 0) 45f else 135f), ink)
        // The letters stay in the ink: on their own light the colours are hard to read.
        Text(change(delta), style = MaterialTheme.typography.labelMedium)
    }
}

/** What goes over the line of a `stat` or a `sparkline`: its title and, for the first, its figure. */
@Composable private fun Lone(chart: Chart) {
    chart.title?.let { Text(it, style = MaterialTheme.typography.labelMedium, color = inks.soft) }
    if (chart.kind != "stat") { chart.subtitle?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = inks.soft) }; return }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), itemVerticalAlignment = Alignment.CenterVertically) {
        Text(chart.format(chart.value ?: 0.0), style = MaterialTheme.typography.headlineLarge)
        chart.delta?.let { Change(it, chart.falls) }
    }
    (chart.caption ?: chart.subtitle)?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = inks.soft) }
}

/** Several figures side by side, as many in a row as fit. */
@Composable private fun Stats(chart: Chart) = BoxWithConstraints {
    val across = (maxWidth / 136.dp).toInt().coerceIn(1, min(4, chart.figures.size))
    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        chart.figures.chunked(across).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                row.forEach { f ->
                    Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
                        Text(f.label, style = MaterialTheme.typography.labelMedium, color = inks.soft, maxLines = 2, overflow = TextOverflow.Ellipsis)
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(7.dp), itemVerticalAlignment = Alignment.CenterVertically) {
                            Text(shown(f.value, f.unit ?: chart.unit, abs(f.value) >= 1e6), style = MaterialTheme.typography.titleLarge)
                            f.delta?.let { Change(it, f.falls) }
                        }
                        f.caption?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = inks.soft) }
                    }
                }
                repeat(across - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
}

/** The figures of the chart, for who wants to read each one. `lead` columns are names; the rest, figures. */
@Composable private fun Figures(rows: Rows, lead: Int) {
    val style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum")
    // Wider than the screen, it moves sideways whole: the figures never lose their column.
    BoxWithConstraints {
        val column: Dp = maxOf(92.dp, maxWidth / rows.head.size)
        val row = @Composable { cells: List<String>, head: Boolean ->
            Row(Modifier.width(column * cells.size).semantics(mergeDescendants = true) { if (head) heading() }.padding(vertical = 7.dp)) {
                cells.forEachIndexed { j, cell ->
                    Text(cell, Modifier.width(column).padding(end = if (j < cells.lastIndex) 10.dp else 0.dp), if (head) inks.soft else inks.ink, style = if (head) MaterialTheme.typography.labelSmall else style,
                        textAlign = if (j >= lead) TextAlign.End else TextAlign.Start, maxLines = 2, overflow = TextOverflow.Ellipsis)
                }
            }
        }
        Column(Modifier.horizontalScroll(rememberScrollState())) {
            row(rows.head, true)
            LazyColumn(Modifier.heightIn(max = 300.dp)) {
                itemsIndexed(rows.body) { _, cells -> Column { HorizontalDivider(Modifier.width(column * cells.size)); row(cells.map { it.seen }, false) } }
            }
        }
    }
}

/** The chart on a page of its own, with its title and its legend: what is saved and what is sent. */
private fun page(chart: Chart, look: Look, terms: Terms): Page {
    val edge = 24f
    val wide = 720f
    fun Sheet.lay(draw: Boolean): Float {
        val right = px(wide - edge)
        var top = px(20f)
        chart.title?.let { if (draw) write(it, px(edge), top, size = 16f, weight = FontWeight.SemiBold, ink = look.ink, most = right - px(edge)); top += px(24f) }
        chart.subtitle?.let { if (draw) write(it, px(edge), top, size = 12.5f, most = right - px(edge)); top += px(20f) }
        if (chart.plotted && chart.series.size > 1) {
            var x = px(edge)
            chart.series.forEachIndexed { i, s ->
                // A series put away is not in the picture either.
                if (s.values.none { it != null } && s.points.isEmpty()) return@forEachIndexed
                val long = wide(s.name, 12f) + px(28f)
                if (x + long > right && x > px(edge)) { x = px(edge); top += px(19f) }
                if (draw) { dot(if (chart.kind == "scatter") i else 0, Offset(x + px(4f), top + px(9f)), 4f, look.series(i, s.color)); write(s.name, x + px(13f), top, size = 12f) }
                x += long
            }
            top += px(22f)
        }
        top += px(8f)
        if (chart.plotted) {
            val tall = px(chart.tall() * if (chart.sideways) 1f else 1.35f)
            if (draw) plot(Frame(this, chart, terms.target, Rect(px(edge), top, right, top + tall)))
            top += tall
        } else {
            val tall = px(max(190f, chart.slices.size * 26f + 8))
            if (draw) plate(chart, Rect(px(edge), top, right, top + tall), terms)
            top += tall
        }
        return top + px(20f)
    }
    return Page(wide, look, { lay(false) }) { lay(true) }
}

/** The round at the left and its parts beside. */
private fun Sheet.plate(chart: Chart, area: Rect, terms: Terms) {
    val radius = px(90f)
    val c = Offset(area.left + radius, area.center.y)
    val total = chart.slices.sumOf { it.value }
    pie(chart, c, radius)
    if (chart.kind == "donut") {
        write(terms.total, c.x, c.y - px(20f), 0.5f, 11f)
        write(chart.format(total, true), c.x, c.y - px(5f), 0.5f, 18f, FontWeight.SemiBold, look.ink)
    }
    val left = c.x + radius + px(36f)
    chart.slices.forEachIndexed { i, s ->
        val y = c.y + px((i - chart.slices.size / 2f) * 26)
        slab(left, y + px(6f), left + px(10f), y + px(16f), look.slice(chart, i), 2.5f)
        write(chart.part(i, terms), left + px(18f), y + px(2f), size = 13f, ink = look.ink, most = area.right - px(150f) - left - px(18f))
        write(chart.format(s.value, true), area.right - px(64f), y + px(2f), 1f, 12.5f)
        write(share(s.value, total), area.right, y + px(2f), 1f, 12.5f, FontWeight.SemiBold, look.ink)
    }
}
