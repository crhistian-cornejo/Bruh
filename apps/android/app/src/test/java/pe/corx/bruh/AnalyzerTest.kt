package pe.corx.bruh

import java.util.Locale
import org.junit.After
import org.junit.Before
import pe.corx.bruh.logic.Say
import org.junit.Assert.*
import org.junit.Test
import pe.corx.bruh.link.*
import pe.corx.bruh.md.*

class AnalyzerTest {
    private inline fun <reified T : Block> one(text: String, writing: Boolean = false): T = read(text, writing).single() as T
    private fun made(kind: String, json: String) = (one<Block.Made>("```$kind\n$json\n```").value)
    private fun broken(kind: String, json: String) = one<Block.Broken>("```$kind\n$json\n```").why
    private fun why(id: Int, vararg args: Any) = Say(id, args.toList())

    @Test fun markdownIsReadWhole() {
        val blocks = read("## Título\n\nUno **dos** *tres* `cuatro` ~~cinco~~\n\n1. a\n2. b\n   - c\n\n- [x] hecho\n- [ ] falta\n\n> cita\n\n---\n\n| A | B |\n|---|--:|\n| 1 | 2 |\n\n```kotlin\nval x = 1\n```")
        assertEquals(2, (blocks[0] as Block.Heading).level)
        val words = (blocks[1] as Block.Para).spans
        assertTrue(words.any { it.bold && it.text == "dos" } && words.any { it.italic && it.text == "tres" })
        assertTrue(words.any { it.code && it.text == "cuatro" } && words.any { it.strike && it.text == "cinco" })
        assertTrue((blocks[2] as Block.Items).ordered)
        assertEquals(listOf(true, false), (blocks[3] as Block.Items).entries.map { it.done })
        assertTrue(blocks[4] is Block.Quote && blocks[5] is Block.Rule)
        val table = blocks[6] as Block.Table
        assertEquals(listOf(false, true), table.right)
        assertEquals("2", plain(table.rows[0][1]))
        assertEquals(Block.Code("kotlin", "val x = 1"), blocks[7])
    }

    @Test fun halfWrittenBlockIsAGapAndOnlyWhileWriting() {
        assertEquals(Block.Pending("chart"), one<Block.Pending>("```chart\n{\"kind\":\"ba", writing = true))
        assertEquals(why(R.string.bad_json), one<Block.Broken>("```chart\n{\"kind\":\"ba").why)
        // Closed while still writing is drawn.
        assertTrue(read("```chart\n{\"kind\":\"stat\",\"value\":1}\n```\nY", writing = true)[0] is Block.Made)
        // Ordinary code is shown as it arrives.
        assertTrue(one<Block.Code>("```js\nlet", writing = true).text == "let")
    }

    @Test fun chartsFollowTheComputersRules() {
        val pie = made("chart", """{"kind":"dona","labels":["a","b"],"series":[{"name":"s","values":[1,3]}]}""") as Chart
        assertEquals("donut", pie.kind); assertEquals(3.0, pie.slices[1].value, 0.0)
        assertEquals(listOf("1", "2"), (made("chart", """{"kind":"bar","series":[{"name":"s","values":[1,null]}]}""") as Chart).labels)
        assertEquals(R.string.bad_chart_kind, broken("chart", """{"kind":"radar"}""").id)
        assertEquals(why(R.string.bad_stat), broken("chart", """{"kind":"stat"}"""))
        // A slip in a detail does not cost the chart.
        assertEquals("2", (made("chart", """{"kind":"stat","value":1,"title":2}""") as Chart).title)
        assertEquals(why(R.string.bad_empty), broken("chart", ""))
    }

    @Test fun placesInventNothingAndKeepOnlyHttps() {
        val places = made("places", """{"places":[{"name":"A","lat":-12.1,"lon":-77.0,"url":"http://x","image":"https://y/a.jpg","extra":1},{"name":"B","lat":500,"lon":1,"rating":9}]}""") as Places
        assertTrue(places.places[0].mapped); assertNull(places.places[0].url); assertNull(places.places[0].rating)
        assertEquals("https://y/a.jpg", places.places[0].image)
        assertFalse(places.places[1].mapped); assertNull(places.places[1].rating)
        assertEquals(why(R.string.bad_none, "places", "name"), broken("places", """{"places":[{}]}"""))
        val many = made("cards", """{"cards":[${List(30) { """{"title":"$it"}""" }.joinToString(",")}]}""") as Cards
        assertEquals(24, many.cards.size); assertEquals(6, many.more)
    }

    private val before = Locale.getDefault()
    // What a form writes has the numbers of the language of the app.
    @Before fun inSpanish() = Locale.setDefault(Locale.forLanguageTag("es-PE"))
    @After fun asItWas() = Locale.setDefault(before)

    @Test fun timelineAndForm() {
        val line = made("timeline", """{"steps":[{"time":"09:00","title":"Plaza","done":true}]}""") as Timeline
        assertTrue(line.steps[0].done)
        // A choice with nothing to choose, or a range with no way to go, cannot be asked.
        assertEquals(why(R.string.bad_none, "fields", "label"), broken("ask", """{"fields":[{"label":"x","kind":"one"},{"label":"y","kind":"range","min":5,"max":5}]}"""))
    }

    private fun ask(json: String) = made("ask", json) as Form

    // The same cases as core/src/ui.rs.
    @Test fun aQuestionIsAnsweredAsTheComputerWritesIt() {
        val a = ask("""{"fields":[{"id":"zona","label":"Zona","kind":"one","options":["Barranco","Miraflores"]},{"label":"Te gusta:","kind":"many","options":["Ceviche","Parrilla"]},{"label":"Hasta","kind":"range","min":20,"max":200,"step":10,"unit":"S/","value":83},{"label":"¿Algo más?","kind":"text"}],"send":"Buscar"}""")
        assertEquals(Said.Range(80.0), a.fields[2].value)
        val said = listOf(Said.One(0), Said.Many(setOf(0)), a.fields[2].start, Said.Text(" terraza  "))
        assertEquals("Zona: Barranco\nTe gusta: Ceviche\nHasta: S/ 80\n¿Algo más? terraza", compose(a, said))
        assertEquals("Hasta: S/ 100", compose(a, listOf(Said.One(null), Said.Many(emptySet()), Said.Range(100.0), Said.Text(""))))
        assertEquals("Te gusta: Ceviche, Parrilla", compose(a, listOf(Said.One(null), Said.Many(setOf(1, 0)))))
        assertEquals(listOf("Zona" to "Barranco", "Te gusta" to "Ceviche", "Hasta" to "S/ 80", "¿Algo más?" to "terraza"), heard(a, compose(a, said)))
        // The way it was written before, all in one line with its stops.
        assertEquals(listOf("Zona" to "Barranco", "Te gusta" to "Ceviche", "Hasta" to "S/ 80"), heard(a, "Zona: Barranco. Te gusta: Ceviche. Hasta: S/ 80."))
        assertTrue(heard(a, "Mejor en Miraflores. Zona: tranquila.").isEmpty())
        val b = ask("""{"fields":[{"label":"x","options":["A",{"label":"B","detail":"la b"},"C"],"details":["la a","no",3]}]}""")
        assertEquals(listOf("A", "B", "C") to listOf("la a", "la b", "3"), b.fields[0].options to b.fields[0].details)
        assertEquals("2,5 km" to "3", amount(2.5, "km") to amount(3.0, null))
    }

    @Test fun oneQuestionAloneIsAnsweredWithItsAnswerOnly() {
        val a = ask("""{"fields":[{"label":"¿En qué distrito estás?","kind":"text"}]}""")
        assertEquals("surquillo", compose(a, listOf(Said.Text("surquillo"))))
        assertEquals(listOf("¿En qué distrito estás?" to "surquillo"), heard(a, "surquillo"))
        assertEquals(listOf("¿En qué distrito estás?" to "surquillo"), heard(a, "¿En qué distrito estás? surquillo."))
        assertTrue(heard(a, "Mejor cuéntame\notra cosa").isEmpty())
    }

    @Test fun oddFieldsAreLeftOutNeverInvented() {
        val p = made("places", """{"title":"  ","places":[{"name":"A","lat":"-12,1","lon":-77,"rating":"4,5","reviews":-3,"url":"http://x.com","image":"https://a@b.com/i","phone":123},{"lat":1}],"from":{"name":"Casa","lat":-12.1,"lon":-77},"by":"walk"}""") as Places
        val a = p.places.single()
        assertNull(p.title); assertEquals(-12.1, a.lat!!, 0.0); assertEquals(4.5, a.rating!!, 0.0); assertNull(a.reviews); assertNull(a.url); assertNull(a.image); assertEquals("123", a.phone)
        assertEquals(Start("Casa", -12.1, -77.0) to true, p.from to p.walk)
        assertNull((made("places", """{"places":[{"name":"a"}],"from":{"name":"Casa"}}""") as Places).from)
        assertEquals(listOf("Peso" to "1 kg", "1" to "2"), (made("cards", """{"cards":[{"title":"x","facts":[["Peso","1 kg"],["solo"],[1,2],"no"]}]}""") as Cards).cards[0].facts)
    }

    @Test fun aDiagramIsItsTextAndWaitsUntilItIsWhole() {
        assertEquals(Block.Mermaid("graph TD\nA-->B"), one<Block.Mermaid>("```mermaid\ngraph TD\nA-->B\n```"))
        assertEquals(Block.Pending("mermaid"), one<Block.Pending>("```mermaid\ngraph", writing = true))
        val made = drawing(Words.parseToJsonElement("""{"title":null,"width":90.5,"height":40,"groups":[],"edges":[{"points":[[1,2],[3,4.5]],"dashed":false,"thick":false,"curved":true,"start":"none","end":"arrow","label":["sí"],"at":[2,3]}],"nodes":[{"x":0,"y":0,"w":10,"h":10,"shape":"diamond","lines":["A"]}],"later":1}"""))!!
        assertEquals(listOf(3f, 4.5f) to "diamond", made.edges[0].points[1] to made.nodes[0].shape)
        assertNull(drawing(kotlinx.serialization.json.JsonNull))
    }

    @Test fun citationsSayWhereFrom() {
        val spans = (one<Block.Para>("Sube [p. 12](file:///ruta/mi%20informe.pdf#page=12&find=texto%20exacto) y [Ventas!B7](file:///r/c.xlsx#sheet=Ventas&cell=B7).")).spans
        val cites = spans.mapNotNull { it.cite }
        assertEquals(Cite("p. 12", "mi informe.pdf", 12, null, null), cites[0])
        assertEquals(Cite("Ventas!B7", "c.xlsx", null, "Ventas", "B7"), cites[1])
        // Nothing that could run anything becomes a link.
        assertTrue((one<Block.Para>("[x](javascript:alert(1)) [y](intent://z)")).spans.all { it.link == null })
    }

    @Test fun numbersAsOnTheComputer() {
        assertEquals("1234", number(1234.0, spanish = true)); assertEquals("12.345,5", number(12345.5, spanish = true)); assertEquals("-0,25", number(-0.25, spanish = true))
        assertEquals("12,345.5", number(12345.5, spanish = false)); assertEquals("80 €", amount(80.0, "€"))
    }

    @Test fun asksUseTheExactWords() {
        assertEquals("""{"op":"send","talk":"1","text":"x"}""", Ask.Send("1", "x").json().toString())
        val here = Ask.Here("w", -12.5, -77.25, 20.0)
        assertEquals("""{"op":"here","id":"w","lat":-12.5,"lon":-77.25,"accuracy":20.0,"refused":false}""", here.json().toString())
        assertFalse("12.5" in "$here")
        assertEquals(Locate("w", "t"), Words.decodeFromString(Room.serializer(), """{"level":5,"locate":{"id":"w","talk":"t"}}""").locate)
        assertNull(Words.decodeFromString(Room.serializer(), """{"level":4}""").locate)
        assertEquals("""{"op":"answer","approval":"a","yes":true,"choices":[["b"]]}""", Ask.Answer("a", true, listOf(listOf("b"))).json().toString())
        // An approval that does not say is delicate, and a status from the future is not a crash.
        assertTrue(Words.decodeFromString(Approval.serializer(), """{"id":"1"}""").delicate)
        assertEquals(Status.IDLE, Words.decodeFromString(Talk.serializer(), """{"id":"1","status":"new"}""").status)
    }

    @Test fun theWeatherIsNeverGuessed() {
        fun weather(json: String) = read("```weather\n$json\n```", false).single()
        val whole = (weather("""{"location":"Lima","temp":"19","unit":"c","condition":"Cloudy","min":16,"max":22,"daily":[{"day":"Mon","min":15,"max":21},{"day":"Tue","min":60,"max":70,"unit":"F"},{"day":"Wed","min":25,"max":17,"condition":"Sun"},{"day":""}]}""") as Block.Made).value as Weather
        assertEquals("°C", whole.unit); assertEquals(19.0, whole.temp, 0.0); assertEquals(listOf("Mon", "Wed"), whole.days.map { it.day }); assertEquals(15.0..21.0, whole.scale)
        assertNull("One that is upside down says no figures", whole.days[1].min)
        listOf(
            """{"location":"Lima","temp":19,"condition":"Sun"}""", """{"temp":19,"unit":"C","condition":"Sun"}""",
            """{"location":"Lima","temp":900,"unit":"C","condition":"Sun"}""", """{"location":"Lima","temp":"66 °F","unit":"C","condition":"Sun"}""",
        ).forEach { assertTrue(it, weather(it) is Block.Broken) }
        assertEquals(Sky.RAIN, sky("https://x.com/a.png", "Rain")); assertEquals(Sky.UNKNOWN, sky(null, null))
    }
    @Test fun whatWasTouchedInACardIsNotSaidTwice() {
        val card = "Choose:\n```ask\n{\"fields\":[{\"label\":\"Area\",\"kind\":\"one\",\"options\":[\"North\",\"South\"]}]}\n```"
        fun items(said: String, felt: List<Reaction> = emptyList()) = listOf(Item("1", text = card), Item("2", mine = true, text = said, reactions = felt), Item("3", text = "Done"), Item("4", mine = true, text = "North"))
        assertTrue(touched(items("North"), 1))
        assertFalse(touched(items("better in the middle"), 1)); assertFalse(touched(items("North"), 3)); assertFalse(touched(items("North"), 0)); assertFalse(touched(items("North"), 9))
        assertFalse(touched(items("North", listOf(Reaction("", "+"))), 1))
    }
}
