package pe.corx.bruh

import java.util.Locale
import kotlinx.serialization.json.*
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test
import pe.corx.bruh.logic.*
import pe.corx.bruh.md.*

/** The same cases as app/src/cards/{spec,chart,table}.rs: a chart says the same on the phone and on the computer. */
class ChartTest {
    private val before = Locale.getDefault()
    @Before fun inSpanish() = Locale.setDefault(Locale.forLanguageTag("es-PE"))
    @After fun asItWas() = Locale.setDefault(before)
    private val space = "\u00a0"

    private fun block(json: String) = read("```chart\n$json\n```", false).single()
    private fun spec(json: String) = (block(json) as Block.Made).value as Chart
    private fun why(json: String) = (block(json) as Block.Broken).why

    @Test fun chartsAreReadAndMadeWhole() {
        val line = spec("""{"kind":"line","title":"Ventas","unit":"$","labels":["2026-01-01","2026-02-01","2026-03-01"],"series":[{"name":"2026","values":[120,null,180]}]}""")
        assertEquals(listOf(120.0, null, 180.0), line.series[0].values); assertEquals(3, (line.axis as Axis.Dates).at.size)
        assertEquals(listOf("$1.234", "-$3", "$21,5 mil"), listOf(line.format(1234.5), line.format(-3.0), line.format(21500.0, true)))
        assertEquals("donut", spec("""{"kind":"Doughnut","slices":[{"label":"A","value":3}]}""").kind)
        val bars = spec("""{"kind":"column","labels":[2024,2025],"series":[{"name":"x","values":[1,2]}]}""")
        assertEquals(Triple("bar", listOf("2024", "2025"), Axis.Names), Triple(bars.kind, bars.labels, bars.axis))
        assertEquals(Axis.Numbers(listOf(1.0, 2.0, 3.0)), spec("""{"kind":"area","labels":[1,2,3],"series":[{"name":"x","values":[1,2,3]}]}""").axis)
        assertEquals(listOf(1.0, 3.0), spec("""{"kind":"pie","labels":["A","B"],"series":[{"name":"x","values":[1,3]}]}""").slices.map { it.value })
        assertTrue(spec("""{"kind":"stat","value":42,"delta":-3.5,"series":[{"name":"t","values":[1]}]}""").series.isEmpty())
        assertEquals("linear", spec("""{"kind":"line","curve":"straight","series":[{"values":[1,2]}]}""").curve)
        assertEquals("\tGoles\nA\t3\nB\t", spec("""{"kind":"bar","labels":["A","B"],"series":[{"name":"Goles","values":[3,null]}]}""").rows("Valor", "Serie").tabbed())
    }

    @Test fun aSlipInADetailDoesNotCostTheChart() {
        val bars = spec("""{"kind":"bar","title":7,"stacked":"true","horizontal":3,"labels":["a","b","c","d"],"series":[{"values":["12","1.234,5","82 %",""]}]}""")
        assertEquals(listOf(12.0, 1234.5, 82.0, null), bars.series[0].values); assertTrue(bars.stacked); assertFalse(bars.horizontal)
        assertEquals(listOf(1234567.0, -3.5, -4.0, 0.125, 20.0, 20.5), listOf("$1,234,567", "-3,5 €", "−4", "0.125", "S/. 20", "S/.20,5").map { figure(JsonPrimitive(it)) })
        // It may be a thousand or one and a bit: it is not guessed.
        assertEquals(listOf(-3.0, -20.5, 1200.0, 1200.0), listOf("-$3", "-S/ 20,5", "1.200 €", "$1,200").map { figure(JsonPrimitive(it)) })
        val other = spec("""{"type":"bar","categories":["a","b","c"],"datasets":[{"label":"x","data":[1,2,3]},{"label":"y","data":[4]}]}""")
        assertEquals("y", other.series[1].name); assertEquals(listOf(4.0, null, null), other.series[1].values)
        assertNull(figure(JsonPrimitive("1.234"))); assertNull(figure(JsonPrimitive("doce")))
    }

    @Test fun moneyGoesWhereItIsWritten() {
        assertEquals(listOf("2.200$space€", "$2.200", "S/${space}2.200", "2200${space}ms"), listOf("€", "$", "S/", "ms").map { shown(2200.0, it) })
        // The figure of a stat is written whole; from a million on, one of several is shortened.
        assertEquals("S/${space}12.450", spec("""{"kind":"stat","unit":"S/","value":12450}""").let { it.format(it.value!!) })
        assertEquals("€2,200", shown(2200.0, "€", spanish = false))
    }

    @Test fun smallSlicesGoTogetherAndAreStillCopied() {
        val pie = spec("""{"kind":"pie","slices":[${(0 until 10).joinToString(",") { """{"label":"${if (it == 0) "Otros" else "p$it"}","value":${it + 1}}""" }}]}""")
        assertEquals(listOf(5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 10.0), pie.slices.map { it.value })
        assertTrue(pie.rest(6) && !pie.rest(5)); assertEquals(4, pie.folded.size); assertEquals(10, pie.rows("", "").body.size)
    }

    @Test fun dotsFiguresAndTargets() {
        val dots = spec("""{"kind":"scatter","xunit":"kg","unit":"$","series":[{"name":"a","points":[[1,2],{"x":3,"y":4,"label":"tres"}]}]}""")
        assertEquals(listOf("tres", "a", "3", "4"), dots.rows("", "").body[1].map { it.bare })
        val two = spec("""{"kind":"stat","items":[{"label":"a","value":1},{"label":"b","value":"2","better":"down"}]}""")
        assertEquals("stats" to listOf(false, true), two.kind to two.figures.map { it.falls })
        assertEquals("Meta", spec("""{"kind":"bar","target":{"value":5,"label":"Meta"},"series":[{"values":[1]}]}""").target!!.label)
        assertEquals(R.string.bad_no_points, why("""{"kind":"scatter","series":[{"name":"a","values":[1]}]}""").id)
        assertEquals(R.string.bad_no_items, why("""{"kind":"stats"}""").id)
        assertEquals(Say(R.string.bad_missing, listOf("kind")), why("""{"title":"x"}"""))
    }

    @Test fun datesGoAndComeBack() {
        assertEquals(86400.0, date("1970-01-02")!!, 0.0)
        assertEquals("9 mar 2026", day(date("2026-03-09")!!, false, true))
        assertEquals("31 dic, 18:05", day(date("2026-12-31 18:05")!!, true, false))
    }

    @Test fun marksAreRoundAndCloseTheFigures() {
        assertEquals(listOf(0.0, 50.0, 100.0), ticks(0.0, 87.0, 4)); assertEquals(listOf(0.0, 10.0, 20.0), ticks(0.0, 17.0, 4))
        assertEquals(listOf(120.0, 140.0, 160.0, 180.0), ticks(120.0, 180.0, 4))
    }

    @Test fun placesAndStacks() {
        val c = spec("""{"kind":"bar","stacked":true,"labels":["a","b"],"series":[{"name":"x","values":[1,2]},{"name":"y","values":[3,4]}]}""")
        assertEquals(listOf(0.25f, 0.75f), c.across(100f)); assertEquals(2.0 to 6.0, c.span(1, 1))
    }

    @Test fun whatIsNotKnownLeavesAHole() {
        fun of(vararg v: Double?) = runs(v.map { it?.let { n -> 0.0 to n } }).map { r -> r.map { it.i } }
        assertEquals(listOf(listOf(0, 1), listOf(4)), of(1.0, 2.0, null, null, 3.0)); assertTrue(of(null, null).isEmpty())
    }

    @Test fun aSeriesAloneTakesItsScaleAndKeepsItsColour() {
        val c = spec("""{"kind":"bar","labels":["a"],"series":[{"name":"x","values":[1]},{"name":"y","values":[90]}]}""")
        assertEquals(listOf(0) to 1.0, c.only(0).let { it.alive to it.domain().last() })
        assertEquals(2, c.only(null).alive.size); assertEquals(listOf(1), c.only(1).alive)
    }

    @Test fun aCurveNeverGoesPastItsPoints() {
        bends(listOf(0f, 1f, 2f, 3f), listOf(0f, 10f, 10f, 0f)).forEach { assertTrue(it[1] in 0f..10f && it[3] in 0f..10f) }
    }

    @Test fun coloursAreNotRepeated() {
        for (dark in listOf(false, true)) {
            val all = (0 until LIMIT_SERIES).map { tint(it, null, if (dark) 0x1c1c1e else 0xffffff, dark) }
            assertEquals(all.size, all.toSet().size)
        }
    }

    @Test fun slicesCloseTheRound() {
        val all = sectors(listOf(1.0, 3.0))
        assertEquals(-90f, all[0].first, 0.01f); assertEquals(0f, all[0].second, 0.01f); assertEquals(270f, all[1].second, 0.01f)
    }

    @Test fun aColumnPutsTheTableInOrder() {
        val rows = listOf(listOf("b", "1.200 €"), listOf("Á", "—"), listOf("c", "90 €"), listOf("d", "1.050,5 €"))
        fun names(o: Order?) = ordered(rows, o).joinToString("") { rows[it][0] }
        val up = turned(null, 1); val down = turned(up, 1)
        assertEquals(listOf("cdbÁ", "bdcÁ", "bÁcd", "Ábcd"), listOf(names(up), names(down), names(turned(down, 1)), names(turned(null, 0))))
        assertEquals(listOf(7.0, -3.5, 1234.5, 0.125, 3.0, null), listOf("7/10", "−3,5 %", "$1,234.50", "0.125", "3 kg", "ayer").map(::cellFigure))
    }

    @Test fun onlyAMarkHasAMeter() {
        fun of(title: String, vararg cells: String) = marks(listOf(title), cells.map { listOf(it) })[0]
        assertTrue(of("Avance", "82 %", "—", "40 %") && of("Lo que sea", "7/10", "9/10"))
        assertFalse(of("Cambio", "15 %", "18 %") || of("Progreso", "15 %", "-3 %") || of("Descuento", "20 %"))
        assertEquals(listOf(0.82f, 0.7f, 0.9f), listOf("82 %", "7/10", "4,5 / 5").map(::score))
        assertTrue(listOf("12/10", "120 %", "7", "7/3", "hace 3 %").all { score(it) == null })
        assertEquals(listOf(false, true, true, false, false), figures(listOf("Plan", "Precio", "Peso", "Avance", "Fecha"), listOf(listOf("Uno", "1.250,00 €", "3 kg", "82 %", "3 de mayo"), listOf("Dos", "—", "12 kg", "40 %", "2026-01-02"))))
        assertEquals(listOf(0, 4, 10), listOf(0.04f, 0.42f, 1f).map(::steps))
    }

    @Test fun aMapHoldsEveryPointAndMovesUnderTheFinger() {
        val points = listOf(Mark(-12.148, -77.021), Mark(-12.150, -77.025), Mark(-12.140, -77.010))
        val eye = Eye.around(points, 300f, 200f)!!
        points.map { eye.place(it, 300f, 200f) }.forEach { (x, y) -> assertTrue(x in 0f..300f && y in 0f..200f) }
        // North is up, and what is under the finger stays under it.
        assertTrue(eye.place(points[2], 300f, 200f).second < eye.place(points[1], 300f, 200f).second)
        val at = eye.place(points[0], 300f, 200f)
        val near = eye.closer(3f, at.first, at.second, 300f, 200f).place(points[0], 300f, 200f)
        assertEquals(at.first, near.first, 0.5f); assertEquals(at.second, near.second, 0.5f)
        val moved = eye.moved(10f, -5f, 300f).place(points[0], 300f, 200f)
        assertEquals(at.first + 10, moved.first, 0.5f); assertEquals(at.second - 5, moved.second, 0.5f)
        assertEquals(-12.145, eye.centre.lat, 0.001); assertNull(Eye.around(emptyList(), 1f, 1f))
        assertEquals(559_000.0, apart(Mark(0.0, 0.0), Mark(3.0, 4.03)), 2_000.0)
        assertTrue(eye.geo().startsWith("geo:-12.14"))
    }
}
