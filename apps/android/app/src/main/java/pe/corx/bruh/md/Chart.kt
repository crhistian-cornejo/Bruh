// A chart the model asks for in a ```chart block, read and made whole. The same rules and reasons as app/src/cards/spec.rs.
package pe.corx.bruh.md

import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.abs
import kotlinx.serialization.json.*
import pe.corx.bruh.R

/** One series: its values with a gap where one is not known and, in a `scatter`, its loose points. */
data class Series(val name: String, val values: List<Double?>, val color: String?, val points: List<Dot> = emptyList())
data class Dot(val x: Double, val y: Double, val label: String)
data class Slice(val label: String, val value: Double, val color: String?)
/** One of the figures of `stats`. */
data class Figure(val label: String, val value: Double, val unit: String?, val delta: Double?, val caption: String?, val falls: Boolean)
/** A line to reach or to compare with. Without a name of its own, the app gives it one. */
data class Target(val value: Double, val label: String?)
/** Where the points lie: in time (seconds), on a scale of numbers, or by name. */
sealed interface Axis {
    data class Dates(val at: List<Double>) : Axis
    data class Numbers(val at: List<Double>) : Axis
    data object Names : Axis
}

data class Chart(
    val kind: String, val title: String? = null, val subtitle: String? = null, val unit: String? = null, val labels: List<String> = emptyList(),
    val series: List<Series> = emptyList(), val slices: List<Slice> = emptyList(), val stacked: Boolean = false, val horizontal: Boolean = false,
    val curve: String = "", val markers: Boolean = false, val value: Double? = null, val delta: Double? = null, val caption: String? = null,
    /** Going down is the good news: a cost, a delay. */
    val falls: Boolean = false,
    val target: Target? = null, val xunit: String? = null, val figures: List<Figure> = emptyList(),
    /** What the small slices that went together were. The last slice, with no name of its own, stands for them. */
    val folded: List<Slice> = emptyList(),
) : Generated {
    val sideways get() = kind == "bar" && horizontal
    /** Whether it is drawn on axes. */
    val plotted get() = kind in setOf("line", "area", "bar", "scatter")
    val round get() = kind == "pie" || kind == "donut"
    /** Whether that slice is the one of the small ones: it is drawn in grey, not as one more. */
    fun rest(i: Int) = folded.isNotEmpty() && i == slices.lastIndex
    /** Bars always go by name. */
    val axis: Axis by lazy {
        if (kind == "bar" || labels.isEmpty()) return@lazy Axis.Names
        val dates = labels.map(::date)
        if (dates.all { it != null }) return@lazy Axis.Dates(dates.filterNotNull())
        val numbers = labels.map { it.replace(',', '.').toDoubleOrNull() }
        if (numbers.all { it != null } && numbers.filterNotNull().zipWithNext().all { (a, b) -> a <= b }) Axis.Numbers(numbers.filterNotNull()) else Axis.Names
    }
    val timed get() = labels.any { ':' in it }
    fun format(n: Double, short: Boolean = false) = shown(n, unit, short)
    /** What a point is called where there is room for all of it. */
    fun caption(i: Int) = (axis as? Axis.Dates)?.let { day(it.at[i], timed, true) } ?: labels.getOrElse(i) { "" }
    /** The series that still have something to draw. */
    val alive get() = series.indices.filter { s -> series[s].values.any { it != null } }
    /** Only that series: the figures of the others go, and with them their room in the axis and among the bars. */
    fun only(one: Int?): Chart = if (one == null) this else copy(series = series.mapIndexed { i, s -> if (i == one) s else s.copy(values = s.values.map { null }, points = emptyList()) })
}

val CHART_KINDS = listOf("line", "area", "bar", "pie", "donut", "sparkline", "stat", "scatter", "stats")
private val ALIASES = mapOf(
    "doughnut" to "donut", "dona" to "donut", "column" to "bar", "columns" to "bar", "barras" to "bar", "linea" to "line",
    "línea" to "line", "área" to "area", "pastel" to "pie", "tarta" to "pie", "kpi" to "stat", "metric" to "stat", "number" to "stat",
    "puntos" to "scatter", "dispersion" to "scatter", "dispersión" to "scatter", "kpis" to "stats",
)
const val LIMIT_SERIES = 8
const val LIMIT_POINTS = 2000
const val LIMIT_SLICES = 200
private const val LIMIT_FIGURES = 8
/** More parts than these are not told apart: the smallest go together. */
const val PARTS = 7
/** Signs that go before the figure. The euro goes after it in Spanish, as prices are written there, and so do the codes everywhere. */
private val MONEY = setOf("$", "£", "¥", "S/", "S/.", "US$", "MX$", "R$", "₹", "₩")
private val CODES = setOf("€", "EUR", "USD", "PEN")

internal fun spanish() = Locale.getDefault().language == "es"

/** A whole number without «.0», as it is written. */
fun written(n: Double): String = if (n == Math.rint(n) && abs(n) < 1e15) n.toLong().toString() else java.math.BigDecimal.valueOf(n).toPlainString()

/** Thousands with a point and decimals with a comma in Spanish, the other way round in the rest, at most `places` of them. A
 *  price has its thousands apart from four digits on (`from`), and anything else from five. */
fun number(n: Double, places: Int = 2, spanish: Boolean = spanish(), from: Int = 5): String {
    val (group, decimal) = if (spanish) "." to "," else "," to "."
    // A half goes to the even side and by its exact value, as Rust writes it: the phone and the computer say the same figure.
    val text = java.math.BigDecimal(abs(n)).setScale(places, java.math.RoundingMode.HALF_EVEN).toPlainString()
    val whole = text.substringBefore('.')
    val part = if ('.' in text) text.substringAfter('.').trimEnd('0') else ""
    val grouped = if (whole.length >= from) whole.reversed().chunked(3).joinToString(group).reversed() else whole
    val sign = if (n < 0 && (grouped != "0" || part.isNotEmpty())) "-" else ""
    return sign + grouped + if (part.isEmpty()) "" else "$decimal$part"
}

/** A figure with its unit, as it is written in the language of the app: «$1.234», «1.234 €», «82 %», «$21,5 mil». */
fun shown(n: Double, unit: String?, short: Boolean = false, spanish: Boolean = spanish()): String {
    val sign = unit.orEmpty().trim()
    val before = sign in MONEY || sign == "€" && !spanish
    val size = abs(n)
    val plain = if (before) size else n
    val text = if (short && size >= 10_000) {
        val (by, mark) = when {
            size >= 1e9 -> 1e9 to if (spanish) " mil M" else "B"
            size >= 1e6 -> 1e6 to if (spanish) " M" else "M"
            else -> 1e3 to if (spanish) " mil" else "K"
        }
        number(plain / by, 1, spanish) + mark
    } else number(plain, if (size < 10) 2 else if (size < 1000) 1 else 0, spanish, if (before || sign in CODES) 4 else 5)
    return when {
        sign.isEmpty() -> text
        // «S/ 12», as it is written there; the rest of the signs touch the figure.
        before -> (if (n < 0) "-" else "") + sign + (if (sign.startsWith("S/")) "\u00a0" else "") + text
        else -> "$text\u00a0$sign"
    }
}

private val DATE = Regex("(\\d{1,4})-(\\d{1,2})(?:-(\\d{1,2}))?(?:[T ](\\d{1,2}):(\\d{1,2})(?::(\\d{1,2}(?:\\.\\d+)?))?(?:Z|[+-].*)?)?")
/** Seconds since 1970 of «2026-01-31», «2026-01» or «2026-01-31T10:30». */
fun date(text: String): Double? {
    val said = text.trim()
    if (said.length < 7) return null
    val (y, m, d, h, min, s) = (DATE.matchEntire(said) ?: return null).destructured
    val day = runCatching { LocalDate.of(y.toInt(), m.toInt(), d.ifEmpty { "1" }.toInt()) }.getOrNull() ?: return null
    return day.toEpochDay() * 86_400.0 + (h.toIntOrNull() ?: 0) * 3600 + (min.toIntOrNull() ?: 0) * 60 + (s.toDoubleOrNull() ?: 0.0)
}
/** «1 ene» for an axis, «1 ene 2026» or «1 ene, 10:30» where the values are read. */
fun day(seconds: Double, timed: Boolean, year: Boolean): String {
    val locale = Locale.getDefault()
    val date = LocalDate.ofEpochDay(Math.floorDiv(seconds.toLong(), 86_400L))
    val whole = year && !timed
    val pattern = when (locale.language) {
        "es" -> if (whole) "d MMM y" else "d MMM"
        "zh" -> if (whole) "y年M月d日" else "M月d日"
        else -> if (whole) "MMM d, y" else "MMM d"
    }
    // Spanish puts a stop after the short month in some phones; the computer never does.
    val base = date.format(DateTimeFormatter.ofPattern(pattern, locale)).replace(".", "").replace("sept", "sep")
    if (!timed) return base
    val left = Math.floorMod(seconds.toLong(), 86_400L)
    return "$base, ${left / 3600}:${"%02d".format(Locale.ROOT, left / 60 % 60)}"
}

/** A number, or one written between quotes: «12», «12,5», «$1.234,50», «82 %». When its only sign could be of thousands or of
 *  decimals («1.234») it is not guessed, except in a price, which has no three decimals. */
fun figure(v: JsonElement?): Double? {
    val one = v as? JsonPrimitive ?: return null
    if (one is JsonNull) return null
    if (!one.isString) return one.doubleOrNull?.takeIf { it.isFinite() }
    // The point of «S/. 20» is of its sign, not of the figure.
    val text = one.content.trim().replace("S/.", "S/")
    // The minus may go before the sign of the money: «-$3».
    val less = text.startsWith('-') || text.startsWith('−')
    var bare = (if (less) text.drop(1) else text).trimStart { it !in '0'..'9' && it !in "-−+.," }.trimEnd { it !in '0'..'9' }.filterNot { it.isWhitespace() }.replace('−', '-')
    if (less) bare = "-$bare"
    val points = bare.count { it == '.' }; val commas = bare.count { it == ',' }
    val clean = when {
        points + commas == 0 -> bare
        // Both: the last one is of the decimals.
        points > 0 && commas > 0 -> if (bare.lastIndexOf('.') > bare.lastIndexOf(',')) bare.replace(",", "") else bare.replace(".", "").replace(',', '.')
        points + commas > 1 -> bare.filterNot { it in ".," }
        else -> {
            val at = bare.indexOfFirst { it in ".," }
            val whole = bare.take(at).trimStart('-', '+')
            if (bare.length - at - 1 == 3 && whole.length in 1..3 && whole != "0") {
                if (PRICE.none { it in text }) return null
                bare.filterNot { it in ".," }
            } else bare.replace(',', '.')
        }
    }
    return clean.takeIf { it.matches(PLAIN) }?.toDoubleOrNull()?.takeIf { it.isFinite() }
}
private val PRICE = listOf("$", "£", "¥", "S/", "₹", "₩", "€", "EUR", "USD", "PEN")
private val PLAIN = Regex("[+-]?(\\d+\\.?\\d*|\\.\\d+)([eE][+-]?\\d+)?")
private val UNKNOWN = setOf("", "-", "—", "–", "null", "N/A")

// What is optional and comes of the wrong kind is left out: a slip in a detail does not cost the chart.
private fun JsonObject.words(key: String): String? = (this[key] as? JsonPrimitive)?.takeIf { it !is JsonNull }
    ?.let { if (it.isString) it.content.trim() else it.doubleOrNull?.let(::written) }?.takeIf { it.isNotEmpty() }
private fun JsonObject.num(key: String) = figure(this[key])
private fun JsonObject.flag(key: String) = (this[key] as? JsonPrimitive)?.content?.trim() == "true"
private fun JsonObject.must(key: String) = words(key) ?: throw Problem(R.string.bad_missing, key)
private fun JsonObject.value() = num("value") ?: throw Problem(R.string.bad_missing, "value")
private fun JsonObject.falls() = words("better") in setOf("down", "lower")
private fun wrong(key: String) = Problem(R.string.bad_type, key)
private fun <T> JsonObject.all(key: String, item: (JsonElement) -> T): List<T> = when (val v = this[key]) {
    null, JsonNull -> emptyList()
    is JsonArray -> v.map(item)
    else -> throw wrong(key)
}
private fun JsonElement.box(key: String) = this as? JsonObject ?: throw wrong(key)
private fun valueOf(v: JsonElement): Double? =
    if (v is JsonNull || v is JsonPrimitive && v.isString && v.content.trim() in UNKNOWN) null else figure(v) ?: throw wrong("series.values")
private fun dotOf(v: JsonElement): Dot {
    val (x, y, label) = when (v) {
        is JsonArray -> Triple(v.getOrNull(0), v.getOrNull(1), v.getOrNull(2))
        is JsonObject -> Triple(v["x"], v["y"], v["label"])
        else -> throw wrong("series.points")
    }
    return Dot(figure(x) ?: throw wrong("series.points"), figure(y) ?: throw wrong("series.points"), (label as? JsonPrimitive)?.takeIf { it.isString }?.content?.trim().orEmpty())
}

/** The names other charts give to the same fields. The one of here wins when both come. */
private fun JsonObject.called(vararg names: Pair<String, String>): JsonObject {
    val all = toMutableMap()
    for ((other, own) in names) if (own !in all) all.remove(other)?.let { all[own] = it }
    return JsonObject(all)
}
private fun known(chart: JsonObject): JsonObject {
    val v = chart.called("type" to "kind", "categories" to "labels", "datasets" to "series", "segments" to "slices", "stats" to "items", "goal" to "target").toMutableMap()
    val kind = (v["kind"] as? JsonPrimitive)?.content?.trim()?.lowercase()
    fun each(key: String, vararg names: Pair<String, String>) { (v[key] as? JsonArray)?.let { all -> v[key] = JsonArray(all.map { (it as? JsonObject)?.called(*names) ?: it }) } }
    each("series", "label" to "name", "data" to if ((ALIASES[kind] ?: kind) == "scatter") "points" else "values")
    each("slices", "name" to "label", "amount" to "value")
    each("items", "name" to "label", "amount" to "value")
    (v["target"] as? JsonObject)?.let { v["target"] = it.called("name" to "label") }
    return JsonObject(v)
}

internal fun chart(given: JsonObject): Chart {
    val v = known(given)
    val said = v.must("kind").lowercase()
    var kind = (ALIASES[said] ?: said).takeIf { it in CHART_KINDS } ?: throw Problem(R.string.bad_chart_kind, said, CHART_KINDS.joinToString(", "))
    val labels = v.all("labels") { l ->
        (l as? JsonPrimitive)?.takeIf { it !is JsonNull }?.let { if (it.isString) it.content else it.doubleOrNull?.let(::written) } ?: throw wrong("labels")
    }
    val series = v.all("series") { s ->
        val one = s.box("series")
        val points = if (kind == "scatter") one.all("points", ::dotOf) else emptyList()
        val values = when (val all = one["values"]) {
            is JsonArray -> all.map(::valueOf)
            null, JsonNull -> if (kind == "scatter") emptyList() else throw Problem(R.string.bad_missing, "values")
            else -> throw wrong("series.values")
        }
        // One series alone needs no name: the title says it.
        Series(one.words("name").orEmpty(), values, one.words("color"), points)
    }
    val slices = v.all("slices") { s -> s.box("slices").let { Slice(it.must("label"), it.value(), it.words("color")) } }
    val figures = v.all("items") { s -> s.box("items").let { Figure(it.must("label"), it.value(), it.words("unit"), it.num("delta"), it.words("caption"), it.falls()) } }
    if (kind == "stat" && figures.isNotEmpty()) kind = "stats"
    val target = figure(v["target"])?.let { Target(it, null) } ?: (v["target"] as? JsonObject)?.let { t -> t.num("value")?.let { Target(it, t.words("label")) } }
    return Chart(
        kind, v.words("title"), v.words("subtitle"), v.words("unit"), labels, series, slices, v.flag("stacked"), v.flag("horizontal"),
        v.words("curve").orEmpty().let { if (it == "straight") "linear" else it }, v.flag("markers"), v.num("value"), v.num("delta"), v.words("caption"),
        v.falls(), target, v.words("xunit"), figures,
    ).checked()
}

/** Ready to draw: a pie's slices from its labels and first series, and every count checked. */
private fun Chart.checked(): Chart {
    when (kind) {
        "pie", "donut" -> {
            val first = series.firstOrNull()
            val parts = slices.ifEmpty { if (first != null && labels.size == first.values.size) labels.zip(first.values).mapNotNull { (l, n) -> n?.let { Slice(l, it, null) } } else emptyList() }
            if (parts.isEmpty()) throw Problem(R.string.bad_no_slices, kind)
            if (parts.size > LIMIT_SLICES) throw Problem(R.string.bad_many_slices, LIMIT_SLICES)
            if (parts.any { it.value < 0 }) throw Problem(R.string.bad_negative)
            if (parts.sumOf { it.value } <= 0) throw Problem(R.string.bad_zero)
            return copy(slices = parts).fold()
        }
        "stats" -> {
            if (figures.isEmpty()) throw Problem(R.string.bad_no_items)
            return copy(figures = figures.take(LIMIT_FIGURES))
        }
        "scatter" -> {
            if (series.all { it.points.isEmpty() }) throw Problem(R.string.bad_no_points)
            if (series.size > LIMIT_SERIES) throw Problem(R.string.bad_many_series, LIMIT_SERIES)
            if (series.sumOf { it.points.size } > LIMIT_POINTS) throw Problem(R.string.bad_many_points, LIMIT_POINTS)
            return this
        }
        "stat" -> {
            if (value == null) throw Problem(R.string.bad_stat)
            // A trend needs two points at least.
            return if ((series.firstOrNull()?.values?.count { it != null } ?: 0) < 2) copy(series = emptyList()) else this
        }
    }
    if (series.isEmpty()) throw Problem(R.string.bad_no_series, kind)
    // Lists of different length: what is missing at the end is not known, and is a hole as any other.
    val count = maxOf(labels.size, series.maxOf { it.values.size })
    if (series.size > LIMIT_SERIES) throw Problem(R.string.bad_many_series, LIMIT_SERIES)
    if (count == 0) throw Problem(R.string.bad_serie_empty, series[0].name)
    if (count > LIMIT_POINTS) throw Problem(R.string.bad_many_points, LIMIT_POINTS)
    if (alive.isEmpty()) throw Problem(R.string.bad_no_numbers)
    return copy(
        labels = labels + (labels.size + 1..count).map { "$it" },
        series = series.map { it.copy(values = it.values + List(count - it.values.size) { null }) },
    )
}

private val REST = setOf("otros", "otras", "other", "others", "resto", "其他")
/** The smallest slices go together once there are more than can be told apart. The ones that stay keep their order. */
private fun Chart.fold(): Chart {
    if (slices.size <= PARTS) return this
    // What the model already called «Otros» goes in first.
    val order = slices.indices.sortedWith(compareBy<Int> { slices[it].label.lowercase() in REST }.thenByDescending { slices[it].value })
    val small = order.drop(PARTS - 1).toSet()
    val (rest, kept) = slices.withIndex().partition { it.index in small }
    return copy(slices = kept.map { it.value } + Slice("", rest.sumOf { it.value.value }, null), folded = rest.map { it.value })
}

/** The figures as a table, to read them or to paste them in a spreadsheet. `null` is what is not known; the first row is the head. */
data class Rows(val head: List<String>, val body: List<List<Cell>>)
data class Cell(val text: String, val value: Double? = null, val unit: String? = null, val figure: Boolean = false) {
    /** As it is read, and as it is copied: the second has no unit, so a spreadsheet takes it for a number. */
    val seen get() = if (!figure) text else value?.let { shown(it, unit) } ?: "—"
    val bare get() = if (!figure) text else value?.let(::written).orEmpty()
}
fun Rows.tabbed() = (listOf(head) + body.map { row -> row.map { it.bare } }).joinToString("\n") { row -> row.joinToString("\t") { it.replace('\t', ' ').replace('\n', ' ') } }

/** `value` and `series` are the words for a column with no name of its own. */
fun Chart.rows(value: String, series: String): Rows {
    fun figure(n: Double?, unit: String? = this.unit) = Cell("", n, unit, true)
    val name = title ?: value
    return when {
        figures.isNotEmpty() -> Rows(listOf("", name), figures.map { listOf(Cell(it.label), figure(it.value, it.unit ?: unit)) })
        kind == "scatter" -> Rows(listOf("", series, xunit ?: "x", unit ?: "y"), this.series.flatMap { s -> s.points.map { listOf(Cell(it.label), Cell(s.name), figure(it.x, xunit), figure(it.y)) } })
        slices.isNotEmpty() -> Rows(listOf("", name), ((if (folded.isEmpty()) slices else slices.dropLast(1)) + folded).map { listOf(Cell(it.label), figure(it.value)) })
        this.series.isEmpty() -> Rows(listOf("", name), listOf(listOf(Cell(""), figure(this.value))))
        else -> Rows(listOf("") + this.series.map { it.name.ifEmpty { name } }, labels.indices.map { i -> listOf(Cell(labels[i])) + this.series.map { figure(it.values.getOrNull(i)) } })
    }
}
