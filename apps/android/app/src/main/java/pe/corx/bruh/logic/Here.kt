// When this phone may say where it is. The computer asks every phone; only the one the user wrote from answers, and once.
package pe.corx.bruh.logic

import pe.corx.bruh.link.Agent
import pe.corx.bruh.link.Item
import pe.corx.bruh.link.Locate

/** The first level of a computer that understands the answer. */
const val LOCATES = 5

/** What was last written from here in each conversation, and what was already answered. Only in memory: a phone that does not
 *  remember writing does not answer. */
class Whereabouts {
    private val said = mutableMapOf<String, String>()
    private val told = mutableSetOf<String>()

    /** The user wrote this here. The agents it names get it too, and they may be the ones that ask. */
    fun wrote(talk: String, words: String, agents: List<Agent> = emptyList()) {
        said[talk] = words
        named(words, agents).forEach { said[it.id] = words }
    }

    /** It did not leave after all: whatever was written before is no longer known to be the last. */
    fun unsaid(words: String) { said.entries.removeAll { it.value == words } }

    /** Whether the last thing the user said there came from this phone. `items` is what is known of the conversation: once ours
     *  is seen in it, nothing of theirs may come after. */
    private fun mine(talk: String, items: List<Item>): Boolean {
        val words = said[talk]?.trim() ?: return false
        val theirs = items.filter { it.mine }
        val seen = theirs.indexOfLast { words in it.text }
        return seen < 0 || seen == theirs.lastIndex
    }

    /** What has to be answered now, or null. It says so once for each id: call it when the answer is about to be got. */
    fun due(asked: Locate?, level: Int, items: List<Item>): Locate? =
        asked?.takeIf { level >= LOCATES && it.id.isNotEmpty() && it.id !in told && mine(it.talk, items) }
    /** True the first time only. */
    fun answered(id: String) = told.add(id)
    fun forget() { said.clear(); told.clear() }
}

/** The agents a message names, as the computer finds them: «@name», alone or after an opening sign. */
fun named(words: String, agents: List<Agent>): List<Agent> = words.split(Regex("\\s+")).mapNotNull { word ->
    val at = word.indexOf('@')
    if (at < 0 || word.take(at).any { it !in OPENING }) return@mapNotNull null
    val name = word.drop(at + 1).takeWhile { it.isLetterOrDigit() || it == '-' || it == '_' }
    agents.find { name.isNotEmpty() && foldText(it.name) == foldText(name) }
}.distinct()
private const val OPENING = "\u00bf\u00a1([\u00ab\"'"
