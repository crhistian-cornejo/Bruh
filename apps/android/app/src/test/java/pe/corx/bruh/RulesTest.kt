package pe.corx.bruh

import org.junit.Assert.*
import org.junit.Test
import pe.corx.bruh.link.*
import pe.corx.bruh.logic.*

class RulesTest {
    private val ask = Approval(id = "a", questions = listOf(Question("q", listOf(Choice("uno"), Choice("dos")), several = false), Question("r", listOf(Choice("x"), Choice("y")), several = true)))

    @Test fun answersGoInTheOrderShownAndAllAreNeeded() {
        var reply = Reply().toggle(0, "dos", false).toggle(0, "uno", false)
        assertFalse(ask.ready(reply))
        reply = reply.toggle(1, "y", true).toggle(1, "x", true).write(1, " otra ", true)
        assertEquals(listOf(listOf("uno"), listOf("x", "y", "otra")), reply.answers(ask))
        assertTrue(ask.ready(reply))
        // One at a time: what is written by hand replaces the choice, and the other way round.
        assertEquals(listOf("mía"), reply.write(0, "mía", false).answers(ask)[0])
        assertEquals(listOf("dos"), reply.write(0, "mía", false).toggle(0, "dos", false).answers(ask)[0])
        // A plain yes needs nothing.
        assertTrue(Approval(id = "b").ready(Reply()))
    }

    @Test fun whatAsksMostGoesFirst() {
        val talks = listOf(Talk("1", status = Status.IDLE, at = 1), Talk("2", status = Status.WORKING, at = 2), Talk("3", status = Status.WORKING, at = 3))
        assertEquals(listOf("3", "2"), group(talks, Status.WORKING).map { it.id })
        assertEquals(Say(R.plurals.headline_busy, listOf(2), 2), headline(0, talks))
        assertEquals(Say(R.plurals.headline_needs, listOf(1), 1), headline(1, talks))
    }

    @Test fun aMapIsAskedByItsPointOrByItsName() {
        val encode = { t: String -> t.replace(' ', '+') }
        assertEquals("geo:0,0?q=a+b", geo(null, null, "a b", encode))
        assertEquals("geo:-12.1,-77.0?q=-12.1,-77.0(a+b)", geo(-12.1, -77.0, "a b", encode))
    }

    @Test fun timesAreRound() {
        assertEquals(Say(R.string.now), relative(100, 130))
        assertEquals(Say.of(R.string.ago_min, 3), relative(0, 200))
        assertEquals(Say.of(R.string.ago_h, 3), relative(0, 3 * 3600 + 20))
        assertEquals(Say.of(R.string.in_h, 2), relative(7_300, 0))
        assertEquals(Say(R.plurals.ago_days, listOf(1), 1), relative(0, 90_000))
    }

    @Test fun onlyThePhotosOfKnownSitesLoadByThemselves() {
        assertTrue(photoFree("https://upload.wikimedia.org/a.jpg") && photoFree("https://is1-ssl.mzstatic.com/x"))
        listOf("https://evil.example/a.png?dato=secreto", "https://notmzstatic.com/x", "https://i.ytimg.com.evil.example/x", "http://upload.wikimedia.org/a.jpg",
            "https://upload.wikimedia.org@evil.example/a", "https://evil.example\\@i.ytimg.com/a", "file:///etc/passwd").forEach { assertFalse(it, photoFree(it)) }
        // Once the user asks for them, those of that site go.
        assertTrue(photoFree("https://evil.example/a.png", setOf("evil.example")))
        assertNull(photoSite("https://a@i.ytimg.com/x"))
    }

    @Test fun whatIsOldOrNewSaysTheSame() {
        val old = Words.decodeFromString(Room.serializer(), """{"talks":[{"id":"a","status":"ready"}],"usage":[{"name":"Claude","used":0.5}]}""")
        assertTrue(old.level == 0 && old.agents.isEmpty() && old.talks[0].unread && old.usage[0].plan.isEmpty())
        // What a computer from before refuses is not sent without need.
        assertEquals("""{"op":"send","talk":"a","text":"x"}""", Ask.Send("a", "x").json().toString())
        assertEquals("""{"op":"send","talk":"a","text":"x","reply":"m1"}""", Ask.Send("a", "x", "m1").json().toString())
    }

    @Test fun aQuoteIsShortAndPlain() {
        assertEquals("Total con tarjeta: ver la nota", cut("## Total `con` **tarjeta**:\n```ts\nx\n```\n[ver la nota](https://a.b)"))
        assertTrue(cut("a".repeat(100)).length == 71)
    }

    @Test fun searchIgnoresCaseAndAccents() {
        assertTrue(matchesQuery("portada oscuro", "Pasar la portada a modo oscuro", "tienda-web", ""))
        assertTrue(matchesQuery("podcast", "Nombres para el pódcast", "", ""))
        assertFalse(matchesQuery("factura", "Pasar la portada a modo oscuro", "tienda-web", ""))
    }

    @Test fun usagePaceCalculatesExpectedRemaining() {
        val u = Usage(name = "Claude", span = "5 horas", used = 0.40, resets = 10_000L + 9_000L, minutes = 300)
        assertEquals(0.60, u.left, 0.001)
        assertEquals(0.50, u.even(10_000L)!!, 0.001)
        val week = Usage(name = "Claude", span = "Semana", used = 0.70, resets = 10_000L + 3 * 86_400L, minutes = 0)
        assertEquals(3.0 / 7.0, week.even(10_000L)!!, 0.01)
    }

    @Test fun promptRailBriefAndSlidingWindow() {
        assertEquals("Un archivo", promptBrief("   \n\t ", "Un archivo"))
        assertEquals("Hola mundo con espacios", promptBrief("Hola   mundo\ncon\tespacios", "Un archivo"))
        val long = promptBrief("a".repeat(200), "Un archivo")
        assertEquals(150, long.length)
        assertTrue(long.endsWith("…"))

        assertEquals(0..3, railWindow(4, 2, seen = 7))
        assertEquals(0..6, railWindow(12, 1, seen = 7))
        assertEquals(3..9, railWindow(12, 6, seen = 7))
        assertEquals(5..11, railWindow(12, 11, seen = 7))
        assertEquals(IntRange.EMPTY, railWindow(0, 0, seen = 7))
    }

    @Test fun pendingSentMatchesOnlyNewServerCopy() {
        val sent = PendingSent(text = "hola", before = setOf("m1", "m2"), atMs = 1_000L)
        assertFalse(sent.matches(Item(id = "m1", mine = true, text = "hola")))
        assertFalse(sent.matches(Item(id = "m3", mine = false, text = "hola")))
        assertFalse(sent.matches(Item(id = "m3", mine = true, text = "otra cosa")))
        assertTrue(sent.matches(Item(id = "m3", mine = true, text = "hola")))
    }

    @Test fun markdownCacheReusesClosedMessagesAndSkipsLiveDrafts() {
        pe.corx.bruh.md.clearMarkdownCache()
        val first = pe.corx.bruh.md.readCached("Hola **mundo**", writing = false)
        val second = pe.corx.bruh.md.readCached("Hola **mundo**", writing = false)
        assertSame(first, second)
        val draftA = pe.corx.bruh.md.readCached("Hola **mundo**", writing = true)
        val draftB = pe.corx.bruh.md.readCached("Hola **mundo**", writing = true)
        assertNotSame(draftA, draftB)
        assertEquals(first, draftA)
    }

    @Test fun activeTokenDetectsSkillsAndMentionsButSkipsPaths() {
        assertEquals(ComposerToken('/', "rev", 5, 9), activeToken("hola /rev", 9))
        assertEquals(ComposerToken('@', "ana", 0, 4), activeToken("@ana revisa", 4))
        assertEquals(ComposerToken('@', "", 5, 6), activeToken("hola @", 6))
        assertNull(activeToken("ruta /src/main.kt", 17))
        assertNull(activeToken("hola mundo", 10))
    }

    @Test fun closenessRanksMatchesAndIgnoresAccents() {
        assertEquals(0, closeness("diseño", "diseno"))
        assertEquals(1, closeness("revisar", "rev"))
        assertEquals(2, closeness("frontend-design", "des"))
        assertEquals(3, closeness("publicar", "lica"))
        assertNull(closeness("pruebas", "xyz"))
    }

    @Test fun applySuggestionReplacesTokenAndKeepsEverySkill() {
        val t1 = activeToken("hola /rev", 9)!!
        val (s1, c1) = applySuggestion("hola /rev", t1, "/revisar")
        assertEquals("hola /revisar ", s1)
        assertEquals(s1.length, c1)

        val text2 = "/revisar ahora /pru"
        val t2 = activeToken(text2, text2.length)!!
        val (s2, c2) = applySuggestion(text2, t2, "/pruebas")
        assertEquals("/revisar ahora /pruebas ", s2)
        assertEquals(s2.length, c2)
    }

    @Test fun markRangesHighlightsOnlyStandaloneTokens() {
        val ranges = markRanges("usa /revisar con @Ana, no foo@Ana ni /revisar2", listOf("/revisar", "@Ana"))
        assertEquals(listOf(4..11, 17..20), ranges)
    }

    @Test fun setupModelMatchingAndEffortFallback() {
        val levels = listOf(Named("low", "Bajo"), Named("medium", "Medio"), Named("high", "Alto"))
        val opus = ModelChoice("opus", "Opus 5.6", levels = levels)
        val neon = ModelChoice("gemini-neon-high", "Gemini Neon", levels = levels, preferred = "medium")
        val setup = Setup(
            families = listOf(
                Family("claude", "Claude", listOf(opus)),
                Family("antigravity", "Gemini", listOf(neon)),
            ),
        )
        assertEquals(opus, setup.model(Engine("claude", "claude-opus-5-6")))
        assertEquals(neon, setup.model(Engine("antigravity", "gemini-neon-low")))
        assertEquals("medium", opus.keep("medium"))
        assertEquals("high", opus.keep("unknown"))
        assertEquals("medium", ModelChoice("x", "X", levels = listOf(Named("low", "Low"), Named("medium", "Med")), preferred = "medium").keep("max"))
    }

    @Test fun askLevel2And3JsonSerializesCleanly() {
        val plainNew = Ask.New("0", "hola").json()
        assertFalse("client" in plainNew)
        val modelNew = Ask.New("0", "hola", Engine("claude", "opus", "high")).json()
        assertEquals("\"claude\"", modelNew["client"].toString())
        assertEquals("\"opus\"", modelNew["model"].toString())
        assertEquals("\"high\"", modelNew["effort"].toString())

        val autoEngine = Ask.EngineChoice("t1", Engine()).json()
        assertFalse("client" in autoEngine)
        val pickedEngine = Ask.EngineChoice("t1", Engine("codex", "sol", "medium")).json()
        assertEquals("\"engine\"", pickedEngine["op"].toString())
        assertEquals("\"codex\"", pickedEngine["client"].toString())

        val saved = Ask.Save(Sheet(name = "Vera", role = "Revisa", canEdit = false, apps = emptyList())).json()
        assertEquals("\"save\"", saved["op"].toString())
        val agentObj = saved["agent"]!!.toString()
        assertTrue(agentObj.contains("\"can_edit\":false"))
        assertTrue(agentObj.contains("\"apps\":[]"))
    }

    @Test fun askLevel4AndResponsesRoundTrip() {
        val changes = Ask.GetChanges("tienda", "t2").json()
        assertEquals("\"changes\"", changes["op"].toString())
        assertEquals("\"tienda\"", changes["talk"].toString())
        assertEquals("\"t2\"", changes["item"].toString())

        val diff = Ask.GetDiff("tienda", "t2", "src/checkout.ts", whole = true).json()
        assertEquals("\"diff\"", diff["op"].toString())
        assertEquals("\"src/checkout.ts\"", diff["path"].toString())
        assertEquals("true", diff["whole"].toString())

        val pic = Ask.GetPicture("tienda", "t2", 0).json()
        assertEquals("\"picture\"", pic["op"].toString())
        assertEquals("0", pic["index"].toString())

        val decodedFiles = Words.decodeFromString(
            ChangedFiles.serializer(),
            """{"files":[{"path":"src/checkout.ts","added":41,"removed":8,"kind":"M"}],"more":2,"undone":true}""",
        )
        assertEquals(1, decodedFiles.files.size)
        assertEquals("src/checkout.ts", decodedFiles.files.first().path)
        assertEquals(2, decodedFiles.more)
        assertTrue(decodedFiles.undone)

        val decodedDiff = Words.decodeFromString(
            Diff.serializer(),
            """{"rows":[{"kind":1,"old":0,"new":14,"text":"const x = 1;","mark":[6,7]}],"longer":true,"note":""}""",
        )
        assertEquals(1, decodedDiff.rows.size)
        assertEquals(listOf(6, 7), decodedDiff.rows.first().mark)
        assertTrue(decodedDiff.longer)

        val decodedRoom = Words.decodeFromString(Room.serializer(), """{"name":"Mac","level":4,"away":true}""")
        assertEquals(4, decodedRoom.level)
        assertTrue(decodedRoom.away)
    }

    @Test fun handoffSignalVoiceAndSoundLevelling() {
        val items = listOf(
            Item("1", mine = true, text = "hi"),
            Item("2", mine = false, text = "hey", model = "Opus 5.6", client = "claude"),
            Item("3", mine = true, text = "next"),
            Item("4", mine = false, text = "done", model = "GPT-6.2 Sol", client = "codex"),
        )
        assertNull(handoffAfter(items, 0))
        assertEquals("GPT-6.2 Sol", handoffAfter(items, 2)?.model)

        assertTrue(isTailscale("100.88.12.4:38427"))
        assertTrue(isTailscale("mac.tail1234.ts.net:38427"))
        assertFalse(isTailscale("192.168.1.15:38427"))
        assertTrue(isRelay("r-0123456789abcdef0123456789abcdef.relevo.ejemplo.workers.dev:443"))
        assertFalse(isRelay("192.168.1.15:38427"))
        assertEquals(4, signalBars(25))
        assertEquals(3, signalBars(110))
        assertEquals(2, signalBars(250))
        assertEquals(1, signalBars(600))

        val spoken = pe.corx.bruh.device.Voice.plain("# Title\n\nHello **world** [link](https://example.com)\n```ts\nconst x = 1;\n```\nEnd.")
        assertTrue(spoken.contains("Title"))
        assertTrue(spoken.contains("Hello world link"))
        assertFalse(spoken.contains("const x = 1"))
        assertEquals("ts", pe.corx.bruh.ui.fileEnding("src/pago/redondeo.ts"))

        // Synthetic 16-bit mono 44.1 kHz WAV (0.15s sine wave) levels cleanly to non-empty PCM.
        val sampleCount = 6615
        val wav = ByteArray(44 + sampleCount * 2)
        for (n in 0 until sampleCount) {
            val s = (kotlin.math.sin(2.0 * Math.PI * 440.0 * n / 44100.0) * 16000.0).toInt()
            wav[44 + n * 2] = (s and 0xFF).toByte()
            wav[44 + n * 2 + 1] = ((s shr 8) and 0xFF).toByte()
        }
        val pcm = pe.corx.bruh.device.Sounds.levelPcm(wav, -32.0)
        assertNotNull(pcm)
        assertEquals(sampleCount * 2, pcm!!.size)
    }

    private val utc = java.time.ZoneId.of("UTC")
    /** Ten in the morning, so that eleven hours ago was yesterday. */
    private val ten = java.time.LocalDateTime.of(2027, 1, 4, 10, 0).toEpochSecond(java.time.ZoneOffset.UTC)
    private fun parts(talks: List<Talk>, by: Sorting) = ordered(talks, by, ten * 1000, utc).map { part -> (part.project.ifEmpty { null } ?: part.title) to part.talks.map { it.id } }
    private fun old(id: String, hours: Int, status: Status = Status.IDLE, project: String = "") = Talk(id, project = project, status = status, at = ten - hours * 3600L)

    @Test fun theListGoesByTheDaysOfTheCalendar() {
        val days = listOf(old("old", 24 * 30), old("today", 1), old("yesterday", 11), old("six", 24 * 6), old("seven", 24 * 7), old("now", 0))
        assertEquals(
            listOf(R.string.today to listOf("now", "today"), R.string.yesterday to listOf("yesterday"), R.string.part_week to listOf("six"), R.string.part_older to listOf("seven", "old")),
            parts(days, Sorting.DATE),
        )
        assertTrue(Sorting.entries.all { parts(emptyList(), it).isEmpty() })
    }
    @Test fun theListGoesByHowEachOneIs() {
        val all = listOf(old("done", 5), old("news", 4, Status.READY).copy(news = true), old("bad", 3, Status.READY).copy(failed = true, news = true), old("work", 2, Status.WORKING), old("asks", 1, Status.NEEDS))
        assertEquals(
            listOf(R.string.part_needs to listOf("asks"), R.string.part_working to listOf("work"), R.string.part_failed to listOf("bad"), R.string.part_unread to listOf("news"), R.string.part_rest to listOf("done")),
            parts(all, Sorting.STATUS),
        )
    }
    @Test fun theListGoesByProjectAndWhoWaitsGoesFirst() {
        val all = listOf(old("a", 3, project = "Web"), old("b", 2), old("c", 1, project = "Reports"), old("d", 9, Status.NEEDS, "Reports"))
        assertEquals(listOf("Reports" to listOf("d", "c"), "Web" to listOf("a"), R.string.no_project to listOf("b")), parts(all, Sorting.PROJECT))
        assertEquals(listOf(R.string.order_recent to listOf("d", "c", "b", "a")), parts(all, Sorting.RECENT))
        assertEquals(Sorting.RECENT, Sorting.fromKey("odd")); assertEquals(Sorting.STATUS, Sorting.fromKey(Sorting.STATUS.key))
    }
    @Test fun aQuestionAnsweredApartHasLandedToo() {
        val sent = PendingSent(text = " How is it? ", before = setOf("q1"))
        assertFalse(sent.landed(Page(quick = listOf(Quick("q1", "How is it?")))))
        assertTrue(sent.landed(Page(quick = listOf(Quick("q1", "How is it?"), Quick("q2", "How is it?")))))
        assertFalse(sent.landed(null))
    }
    @Test fun askLevel8GoesInItsWordsAndAnOlderComputerLacksNothing() {
        assertEquals("""{"op":"archived"}""", Ask.Archived.json().toString())
        assertEquals("""{"op":"archive","talk":"a","force":true}""", Ask.PutAway("a", true).json().toString())
        assertEquals("""{"op":"restore","id":"a"}""", Ask.Restore("a").json().toString())
        assertEquals("""{"op":"promote","talk":"a","id":"q"}""", Ask.Promote("a", "q").json().toString())
        val room = Words.decodeFromString(Room.serializer(), """{"level":7,"talks":[{"id":"a"}]}""")
        assertTrue(room.automations.isEmpty() && !room.talks[0].auto && !room.talks[0].failed)
        val page = Words.decodeFromString(Page.serializer(), """{"id":"a","items":[{"id":"1","text":"x"}]}""")
        assertTrue(page.quick.isEmpty() && page.items[0].quick.isEmpty())
        val one = Words.decodeFromString(Automation.serializer(), """{"id":"a","name":"Sales","when":"Every day","on":true,"next":12}""")
        assertEquals("Every day", one.whenIt); assertEquals(12L, one.next)
    }
    @Test fun aFaceAtWorkReadsThinksAndBlinksWithoutASeam() {
        val face = pe.corx.bruh.ui.AtWork
        assertEquals(face.gaze(0f).first, face.gaze(0.9999f).first, 0.01f); assertEquals(face.gaze(0f).second, face.gaze(0.9999f).second, 0.01f)
        assertTrue("It looks down at the page and up to think", face.gaze(0.3f).second > 0.3f && face.gaze(0.7f).second < -0.5f)
        assertTrue(face.open(0.575f) < 0.1f); assertEquals(1f, face.open(0.3f), 0f)
    }
}
