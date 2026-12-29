package pe.corx.bruh

import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.*
import org.junit.Test
import pe.corx.bruh.device.Network
import pe.corx.bruh.link.*

/** `check.sh` starts `link/examples/mac.rs` and passes its code. One story, in order: a code is good only once. */
class LinkTest {
    private suspend fun <T : Any> wait(news: Flow<News>, pick: (News) -> T?): T = withTimeout(20_000) { news.mapNotNull(pick).first() }
    private suspend fun refused(block: suspend () -> Unit): Fault? = try { block(); null } catch (fault: Fault) { fault }

    private suspend fun archive(pairing: Pairing) = Wire.get(pairing, Ask.Archived, Archive.serializer())

    @Test fun thePhoneAndTheComputerTalk() = runBlocking {
        val code = InstrumentationRegistry.getArguments().getString("code")
        assertNotNull("Run it with ./check.sh", code)
        // From Android 17 the computer is out of reach until this is granted, and nobody is there to be asked.
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        Network.permission?.let { instrumentation.uiAutomation.grantRuntimePermission(instrumentation.targetContext.packageName, it) }
        assertNotNull(refused { Wire.pair("bruh:nada", "x") })
        val pairing = Wire.pair(code!!, "Android de prueba")
        assertEquals("Mac de prueba", pairing.computer.name)
        assertNotNull("The code is good once", refused { Wire.pair(code, "Otro") })

        // Kept sealed, and read back as it was.
        val vault = Vault(instrumentation.targetContext)
        assertTrue(vault.write(pairing))
        assertEquals(pairing, vault.read())
        assertTrue(vault.write(null))
        assertNull(vault.read())

        val room = wait(Wire.watch(pairing)) { (it as? News.Looked)?.room }
        assertEquals(9, room.talks.size); assertEquals(4, room.approvals.size)
        assertEquals(listOf("Ana", "Rui"), room.agents.map { it.name }); assertEquals(10, room.level)
        val ana = wait(Wire.watch(pairing, "agente:ana")) { (it as? News.Read)?.page }
        assertEquals("Ana", ana.items.last().agent)
        Wire.ask(pairing, Ask.React("tienda", "t4", "❤️"))
        val felt = wait(Wire.watch(pairing, "tienda")) { news -> (news as? News.Read)?.page?.items?.find { it.id == "t4" }?.reactions?.takeIf { it.isNotEmpty() } }
        assertEquals(listOf(Reaction("", "❤️")), felt)
        Wire.ask(pairing, Ask.Send("agente:ana", "Publícala", "a2"))
        val quoted = wait(Wire.watch(pairing, "agente:ana")) { news -> (news as? News.Read)?.page?.items?.find { it.mine && it.text == "Publícala" }?.reply }
        assertEquals("a2", quoted.to)
        assertEquals(7, room.usage.size); assertEquals(2, room.projects.size)

        // What the computer of now adds.
        assertEquals(listOf("copia"), room.talks.filter { it.failed }.map { it.id }); assertTrue(room.talks.any { it.auto })
        assertEquals(listOf("ventas", "correo", "precios"), room.automations.map { it.id })
        assertEquals("Ana", room.automations[0].agent); assertNotNull(room.automations[0].next); assertTrue(room.automations[1].failed); assertTrue(room.automations[2].cloud && !room.automations[2].on)
        assertTrue(room.approvals.any { it.yes == "Publicar" })

        // A question while it works goes apart, and may go into the task later, once.
        val asides = Wire.watch(pairing, "web")
        Wire.ask(pairing, Ask.Send("web", "¿Cómo va?"))
        val aside = wait(asides) { news -> (news as? News.Read)?.page?.takeIf { page -> page.items.none { it.text == "¿Cómo va?" } }?.quick?.find { !it.pending } }
        assertEquals("¿Cómo va?", aside.question); assertTrue(aside.answer.isNotEmpty())
        Wire.ask(pairing, Ask.Promote("web", aside.id))
        val passed = wait(Wire.watch(pairing, "web")) { news -> (news as? News.Read)?.page?.takeIf { it.quick.isEmpty() }?.items?.lastOrNull() }
        assertEquals("¿Cómo va?", passed.text); assertTrue(passed.waiting); assertTrue(passed.quick.isNotEmpty())
        assertEquals(Fault.Kind.REFUSED, refused { Wire.ask(pairing, Ask.Promote("web", aside.id)) }?.kind)

        val pages = Wire.watch(pairing, "web")
        Wire.ask(pairing, Ask.Send("web", "Sigue con el pie"))
        val reply = wait(pages) { news ->
            val items = (news as? News.Read)?.page?.items.orEmpty()
            items.lastOrNull()?.takeIf { !it.mine && items.any { item -> item.mine && item.text == "Sigue con el pie" } }?.text
        }
        assertTrue(reply, reply.endsWith("cuando esté."))

        Wire.ask(pairing, Ask.Answer("pruebas", true))
        assertTrue(Wire.room(pairing).approvals.none { it.id == "pruebas" })
        // The delicate one is answered from the phone too, and only once.
        Wire.ask(pairing, Ask.Answer("subir", true))
        assertTrue(Wire.room(pairing).approvals.none { it.id == "subir" })
        val again = refused { Wire.ask(pairing, Ask.Answer("subir", true)) }
        assertEquals(Fault.Kind.REFUSED, again?.kind)
        assertNotNull(refused { Wire.ask(pairing, Ask.Answer("fotos", true, listOf(emptyList()))) })
        assertNotNull(refused { Wire.ask(pairing, Ask.New("/", "hola")) })
        assertFalse(Wire.ask(pairing, Ask.New(room.projects[1].id, "Haz el de diciembre")).isNullOrEmpty())
        Wire.ask(pairing, Ask.Stop("web"))
        Wire.ask(pairing, Ask.Seen("informe"))

        // Put away and brought back. The first time it says that work would be lost.
        val none = archive(pairing)
        assertTrue(Wire.ask(pairing, Ask.PutAway("informe")).isNullOrEmpty())
        assertTrue(Wire.room(pairing).talks.any { it.id == "informe" })
        Wire.ask(pairing, Ask.PutAway("informe", force = true))
        assertTrue(Wire.room(pairing).talks.none { it.id == "informe" })
        assertEquals(listOf("informe") + none.talks.map { it.id }, archive(pairing).talks.map { it.id })
        assertEquals("informe", Wire.ask(pairing, Ask.Restore("informe")))
        assertTrue(Wire.room(pairing).talks.any { it.id == "informe" }); assertEquals(none.talks, archive(pairing).talks)

        Wire.sleep()
        assertEquals("It comes back after sleeping", 10, Wire.room(pairing).talks.size)
    }
}
