// What a table of an answer can do, with no interface: order by a column, and see which hold marks. As app/src/cards/table.rs.
package pe.corx.bruh.logic

/** The column it is in order of, and whether from the greatest down. */
data class Order(val column: Int, val down: Boolean = false)
/** From this many rows on there is something to put in order. */
const val SORTED = 3
/** First up, then down, then as it was written. */
fun turned(now: Order?, column: Int): Order? = when { now?.column != column -> Order(column); now.down -> null; else -> Order(column, true) }

private val GONE = setOf("", "-", "—", "–", "n/a")
private val FIGURE = Regex("^[^\\d+−-]{0,4}([+−-]?)[^\\d]{0,4}(\\d[\\d.,\\s\\u00a0]*)\\s?(?:/\\s?\\d+|[^\\d]{0,8})$")
/** The figure of a cell as it is written: «1.234,5 €», «−3 %», «7/10». */
fun cellFigure(cell: String): Double? {
    val m = FIGURE.find(cell.trim()) ?: return null
    val text = m.groupValues[2].filterNot { it.isWhitespace() || it == '\u00a0' }.trimEnd('.', ',')
    val last = text.lastIndexOfAny(charArrayOf('.', ','))
    // One sign with three figures after it is of thousands; any other, of decimals.
    val both = '.' in text && ',' in text
    val many = !both && text.count { it in ".," } > 1
    val whole = { t: String -> t.filterNot { it in ".," } }
    val decimal = last >= 0 && (both || !many && text.length - last != 4 || text.startsWith("0") && !many)
    val n = (if (decimal) "${whole(text.take(last))}.${text.drop(last + 1)}" else whole(text)).toDoubleOrNull() ?: return null
    return if (m.groupValues[1] in setOf("-", "−")) -n else n
}

private fun List<List<String>>.column(j: Int) = mapNotNull { it.getOrNull(j)?.trim() }.filter { it.lowercase() !in GONE }

/** The places of the rows as they are seen. What is not known stays at the end either way. `rows` go without their head. */
fun ordered(rows: List<List<String>>, order: Order?): List<Int> {
    if (order == null) return rows.indices.toList()
    val cells = rows.column(order.column)
    // The same unit in all: 2 GB and 900 MB are not put in order by their figures.
    val unit = { c: String -> c.filter(Char::isLetter) }
    val numbers = cells.isNotEmpty() && cells.all { cellFigure(it) != null && unit(it) == unit(cells[0]) }
    val (known, gone) = rows.indices.partition { rows[it].getOrNull(order.column)?.trim()?.lowercase().orEmpty() !in GONE }
    val by: Comparator<Int> = if (numbers) compareBy { cellFigure(rows[it][order.column]) } else compareBy { foldText(rows[it][order.column].trim()) }
    return known.sortedWith(if (order.down) by.reversed() else by) + gone
}

private val SCORE = Regex("^(\\d{1,3}(?:[.,]\\d+)?)\\s?(?:%|/\\s?(5|10|20|100))$")
/** A mark out of its maximum, from 0 to 1: «82 %», «7/10» or «4,5 / 5». */
fun score(text: String): Float? {
    val m = SCORE.find(text.trim().replace('\u00a0', ' ')) ?: return null
    val value = m.groupValues[1].replace(',', '.').toDouble()
    val most = m.groupValues[2].toDoubleOrNull() ?: 100.0
    return if (value <= most) (value / most).toFloat() else null
}

/** The titles that say a percentage is progress or a mark, with no accents. */
private val MARKED = Regex("avance|progres|complet|puntua|puntaje|\\bnotas?\\b|score|rating|valoraci|calificaci|cobertura|coverage|acierto|accuracy|calidad|quality|bateria|battery|satisfac|cumplim|进度|完成|评分")
/** The columns whose figures are a mark out of a maximum. «15 %» alone may be a growth or a discount, where more is not better:
 *  a percentage counts only under a title that says it is one. */
fun marks(head: List<String>, rows: List<List<String>>): List<Boolean> = head.indices.map { j ->
    val cells = rows.column(j)
    val titled = MARKED.containsMatchIn(foldText(head[j]))
    cells.isNotEmpty() && cells.all { score(it) != null && (!it.endsWith('%') || titled) }
}

private val NUMBER = Regex("^[~≈<>+−-]?\\s?(?:US)?[$€£¥]?\\s?\\d[\\d.,\\s\\u00a0]*(?:\\s?(?:%|[$€£¥]|[\\p{L}/]{1,4}))?$")
/** The columns of figures, which go to the right so that they can be compared. */
fun figures(head: List<String>, rows: List<List<String>>): List<Boolean> {
    val marks = marks(head, rows)
    return head.indices.map { j -> !marks[j] && rows.column(j).let { all -> all.isNotEmpty() && all.all(NUMBER::matches) } }
}
/** How many of the ten steps of a meter are lit. */
fun steps(score: Float) = Math.round(score * 10)
