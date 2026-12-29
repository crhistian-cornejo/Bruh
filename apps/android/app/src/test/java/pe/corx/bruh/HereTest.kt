package pe.corx.bruh

import org.junit.Assert.*
import org.junit.Test
import pe.corx.bruh.link.*
import pe.corx.bruh.logic.*

/** Who says where the user is: only the phone they wrote from, only once, and only to a computer that understands it. */
class HereTest {
    private val asked = Locate("w1", "t")
    private fun mine(text: String) = Item(text = text, mine = true)
    private fun theirs(text: String) = Item(text = text)

    @Test fun onlyThePhoneItWasWrittenFrom() {
        val w = Whereabouts()
        assertNull(w.due(asked, 5, listOf(mine("¿Qué hay cerca?"))))
        w.wrote("t", "¿Qué hay cerca?")
        assertEquals(asked, w.due(asked, 5, emptyList()))
        assertEquals(asked, w.due(asked, 5, listOf(mine("hola"), theirs("Hola"), mine("¿Qué hay cerca?"), theirs("Miro"))))
        assertNull(w.due(Locate("w2", "otra"), 5, emptyList())); assertNull(w.due(null, 5, emptyList()))
    }

    @Test fun notIfSomethingWasSaidElsewhereLater() {
        val w = Whereabouts()
        w.wrote("t", "¿Qué hay cerca?")
        assertNull(w.due(asked, 5, listOf(mine("¿Qué hay cerca?"), theirs("Barranco"), mine("¿Y para cenar?"))))
    }

    @Test fun onceForEachQuestion() {
        val w = Whereabouts()
        w.wrote("t", "a")
        assertNotNull(w.due(asked, 5, emptyList()))
        assertTrue(w.answered("w1")); assertFalse(w.answered("w1"))
        assertNull(w.due(asked, 5, emptyList())); assertNotNull(w.due(Locate("w2", "t"), 5, emptyList()))
    }

    @Test fun notToAnOlderComputerNorAfterItFailed() {
        val w = Whereabouts()
        w.wrote("t", "a")
        assertNull(w.due(asked, 4, emptyList()))
        w.unsaid("a"); assertNull(w.due(asked, 5, emptyList()))
        w.wrote("t", "a"); w.forget(); assertNull(w.due(asked, 5, emptyList()))
    }

    @Test fun anAgentThatIsNamedMayAsk() {
        val agents = listOf(Agent("ag1", "Ana"), Agent("ag2", "Rui"))
        assertEquals(listOf("ag1"), named("Oye (@ana), escribe a x@rui.com", agents).map { it.id })
        val w = Whereabouts()
        w.wrote("t", "@Rui ¿qué hay cerca?", agents)
        assertNotNull(w.due(Locate("w", "ag2"), 5, emptyList())); assertNull(w.due(Locate("w", "ag1"), 5, emptyList()))
    }
}
