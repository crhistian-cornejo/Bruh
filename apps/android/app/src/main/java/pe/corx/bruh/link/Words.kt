// What the computer says, as in crates/link/src/words.rs. All of it comes from the computer: the phone keeps nothing.
package pe.corx.bruh.link

import pe.corx.bruh.R
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.*

@Serializable enum class Status {
    @SerialName("working") WORKING, @SerialName("needs") NEEDS, @SerialName("ready") READY, @SerialName("idle") IDLE;
    val title get() = when (this) { WORKING -> R.string.status_working; NEEDS -> R.string.status_needs; READY -> R.string.status_ready; IDLE -> R.string.status_idle }
}

@Serializable data class Changes(val files: Int = 0, val added: Int = 0, val removed: Int = 0)

/** A thing to pick: what travels back and what is read. */
@Serializable data class Named(val id: String = "", val name: String = "")

/** A model of one of the computer's clients, with how hard it can think. */
@Serializable data class ModelChoice(
    val id: String = "", val name: String = "", val levels: List<Named> = emptyList(),
    val about: String = "", val preferred: String = "",
) {
    /** The effort it answers with if chosen now: the one there was when it has it, else high, else its preferred, else first. */
    fun keep(effort: String): String {
        for (wanted in listOf(effort, "high", preferred)) {
            if (wanted.isNotEmpty() && levels.any { it.id == wanted }) return wanted
        }
        return levels.firstOrNull()?.id.orEmpty()
    }
}

/** A client of the computer and its models. */
@Serializable data class Family(val id: String = "", val name: String = "", val models: List<ModelChoice> = emptyList())

/** Who answers and how hard it thinks; all empty is what the computer chooses by itself. */
@Serializable data class Engine(val client: String = "", val model: String = "", val effort: String = "") {
    /** Nothing chosen; "auto" asks for automatic when the computer has a default of its own for new conversations. */
    val automatic: Boolean get() = client.isEmpty() || client == "auto"
}

/** What a new conversation and an agent can be set with. */
/** A colour an agent can be given, with the seven of its face. */
@Serializable data class Skin(val id: String = "", val name: String = "", val colors: List<Long> = emptyList())
@Serializable data class Setup(
    val families: List<Family> = emptyList(),
    val engine: Engine = Engine(),
    val connectors: List<String> = emptyList(),
    val keys: Map<String, String> = emptyMap(),
    val icons: Map<String, String> = emptyMap(),
    val sounds: List<Named> = emptyList(),
    /** The silhouettes and the colours an agent can be given; a computer from before offers none. */
    val shapes: List<Named> = emptyList(), val skins: List<Skin> = emptyList(),
) {
    fun key(app: String): String = keys[app] ?: app.lowercase()
    fun family(id: String): Family? = families.find { it.id == id }
    /** Matches by exact id, Claude's long prefix, or Antigravity's effort-stripped stem. */
    fun model(engine: Engine): ModelChoice? {
        val models = family(engine.client)?.models ?: return null
        if (engine.model.isEmpty()) return null
        fun stem(id: String) = id.substringBeforeLast('-', id)
        return models.find { it.id == engine.model }
            ?: models.find { engine.client == "claude" && engine.model.startsWith("claude-${it.id}") }
            ?: models.find { (engine.client == "antigravity" || engine.client == "devin") && stem(it.id) == stem(engine.model) }
    }
}

/** An agent as its editor shows it, matching `crates/link/src/words.rs`. */
@Serializable data class Sheet(
    val id: String = "", val name: String = "", val role: String = "", val soul: String = "",
    val client: String = "claude", val model: String = "", val effort: String = "",
    val folder: String = "", @SerialName("folder_name") val folderName: String = "",
    @SerialName("can_edit") val canEdit: Boolean = true, val sound: String = "",
    val apps: List<String>? = null, @SerialName("all_apps") val allApps: Boolean = false,
    val tone: Int = 0, val colors: List<Long> = emptyList(),
    /** The silhouette and the colour chosen for it; empty are the ones of its tone, and a computer from before says nothing. */
    val shape: String? = null, val skin: String? = null,
)

/** A skill that "/" offers, with where it comes from. */
@Serializable data class Skill(val name: String = "", val detail: String = "") {
    val id: String get() = "$name/$detail"
}

@Serializable data class Talk(
    val id: String = "", val title: String = "", val project: String = "", val model: String = "",
    val status: Status = Status.IDLE, val line: String = "", val at: Long = 0, val changes: Changes? = null,
    val news: Boolean = false, val engine: Engine? = null, val done: Boolean = false,
    /** An automation opened it, and not the user. */
    val auto: Boolean = false,
    /** It ended badly and nobody has looked; its status says no more than that it ended. */
    val failed: Boolean = false,
) {
    /** Something in it that has not been looked at. A computer from before only says it with its status. */
    val unread get() = news || status == Status.READY
}

/** A conversation that was put away: it is not in the list, and it is whole again when it is brought back. */
@Serializable data class Stored(
    val id: String = "", val title: String = "", val project: String = "", val client: String = "", val line: String = "", val at: Long = 0, val messages: Int = 0,
) {
    /** For the questions that are asked about any conversation. */
    val talk get() = Talk(id, title, project, line = line, at = at)
}
/** The last put away first, and how many are not listed. */
@Serializable data class Archive(val talks: List<Stored> = emptyList(), val more: Int = 0)

/** A short question answered apart while a task works. Without a question it only says that the message it goes with was heard;
 *  without a client, the computer answered by itself. */
@Serializable data class Quick(
    val id: String = "", val question: String = "", val answer: String = "", val model: String = "", val client: String = "", val pending: Boolean = false,
)

/** A task that starts by itself on the computer. Here it is only looked at. `whenIt` is in the words of the computer, and there is no
 *  `next` when it is paused or waits for something to happen. */
@Serializable data class Automation(
    val id: String = "", val name: String = "", @SerialName("when") val whenIt: String = "", val agent: String = "", val next: Long? = null,
    val on: Boolean = false, val failed: Boolean = false, val cloud: Boolean = false,
)

/** The piece of another message that one answers, as the computer cut it. */
@Serializable data class Quote(val to: String = "", val author: String = "", val text: String = "")
/** An emoji on a message. Without a name it is the user's. */
@Serializable data class Reaction(val by: String = "", val emoji: String = "")
/** The tokens of an agent's last tasks, the newest at the end; with `now` the last one is the task at work. */
@Serializable data class Spending(val bars: List<Int> = emptyList(), val tasks: Int = 0, val total: Int = 0, val now: Boolean = false)

/** One of the agents of the user. Its `id` is the name of its conversation, which is used as any other. */
@Serializable data class Agent(
    val id: String = "", val name: String = "", val tone: Int = 0, val colors: List<Long> = emptyList(), val role: String = "",
    val model: String = "", val status: Status = Status.IDLE, val line: String = "", val at: Long = 0,
    val client: String? = null, val engine: Engine? = null, val sound: String? = null, val spent: Spending? = null,
) {
    /** Its conversation, for the screens that show conversations. */
    val talk get() = Talk(id, name, "", model, status, line, at, engine = engine)
}

@Serializable data class Item(
    val id: String = "", val mine: Boolean = false, val text: String = "", val model: String = "", val at: Long = 0,
    val steps: List<String> = emptyList(), val changes: Changes? = null, val failed: Boolean = false,
    val agent: String = "", val client: String = "", val reply: Quote? = null, val reactions: List<Reaction> = emptyList(),
    val waiting: Boolean = false, val pictures: List<String> = emptyList(),
    /** In an answer, what was asked apart while it was made; in one that waits, that it was heard. */
    val quick: List<Quick> = emptyList(),
)

/** One file an answer changed; the path is inside its project. */
@Serializable data class ChangedFile(val path: String = "", val added: Int = 0, val removed: Int = 0, val kind: String = "")
@Serializable data class ChangedFiles(val files: List<ChangedFile> = emptyList(), val more: Int = 0, val undone: Boolean = false)
/** One line of a changed file: 0 the same, 1 added, 2 removed, 3 where lines are left out. */
@Serializable data class DiffRow(val kind: Int = 0, val old: Int = 0, val new: Int = 0, val text: String = "", val mark: List<Int> = emptyList())
@Serializable data class Diff(val rows: List<DiffRow> = emptyList(), val longer: Boolean = false, val note: String = "")

@Serializable data class Todo(val text: String = "", val done: Boolean = false, val now: Boolean = false)
@Serializable data class Page(val id: String = "", val items: List<Item> = emptyList(), val todos: List<Todo> = emptyList(), val draft: String = "",
    /** What is asked and answered apart while it works; a computer from before says none. */
    val quick: List<Quick> = emptyList())
@Serializable data class Choice(val label: String = "", val detail: String = "")
@Serializable data class Question(val text: String = "", val choices: List<Choice> = emptyList(), val several: Boolean = false)

@Serializable data class Approval(
    val id: String = "", val talk: String = "", val title: String = "", val who: String = "", val detail: String = "",
    // The same careful answer as the computer's when nobody says.
    val delicate: Boolean = true, val questions: List<Question> = emptyList(), val app: String? = null,
    /** What the button of the yes says when allowing is not the word. */
    val yes: String = "",
)

@Serializable data class Usage(val name: String = "", val span: String = "", val used: Double = 0.0, val resets: Long? = null, val plan: String = "", val minutes: Int = 0)
@Serializable data class Project(val id: String = "", val name: String = "")

/** The colours of the computer's backdrop, as 0xRRGGBB; nothing keeps the phone's own. */
@Serializable data class Tone(val accent: Long? = null, val ground: Long? = null)
@Serializable data class RoomTheme(val light: Tone = Tone(), val dark: Tone = Tone())

@Serializable data class LinkCapabilities(
    @SerialName("typed_errors") val typedErrors: Boolean = false,
    @SerialName("access_request") val accessRequest: Boolean = false,
    @SerialName("link_health") val linkHealth: Boolean = false,
)

@Serializable data class LinkPermit(
    val access: String = "all",
    val until: Long? = null,
    val days: Int = 0,
    val health: String = "idle",
)

@Serializable data class Room(
    val name: String = "", val version: String = "", val talks: List<Talk> = emptyList(), val approvals: List<Approval> = emptyList(),
    val usage: List<Usage> = emptyList(), val projects: List<Project> = emptyList(), val addresses: List<String> = emptyList(),
    val agents: List<Agent> = emptyList(),
    /** What the computer understands: from 1, replies/reactions/agents; from 2, setup/skills/files/agents editor; from 3, engine; from 4, changes/diff/pictures; from 5, where this phone is; from 6, putting conversations and projects in order; from 8, the ones put away and what is answered apart. */
    val level: Int = 0,
    val engine: Engine = Engine(),
    val auto: String = "",
    val away: Boolean = false,
    val theme: RoomTheme? = null,
    /** It wants to know where the phone the user wrote from is. Every phone hears it, and it is said again until one answers. */
    val locate: Locate? = null,
    /** What plays on the computer. */
    val tune: Tune? = null,
    val automations: List<Automation> = emptyList(),
    val capabilities: LinkCapabilities = LinkCapabilities(),
    val permit: LinkPermit? = null,
)

/** The song of the computer: when its first second was, in seconds since 1970, or the one it stopped at. */
@Serializable data class Tune(
    val title: String = "", val artist: String = "", val playing: Boolean = false, val began: Double = 0.0, val at: Double = 0.0,
    val duration: Double = 0.0, val tempo: Int = 0, val colors: List<Long> = emptyList(),
) {
    fun time(now: Double) = maxOf(0.0, if (playing) now - began else at)
    /** It may have ended with nobody to say so. */
    fun over(now: Double) = playing && duration > 0 && time(now) > duration + 4
    /** Beats a minute; without the computer's, a quiet one of his own. */
    val beats get() = if (tempo > 0) tempo.toDouble() else 104.0
}

/** Where the phone is, asked for one conversation. */
@Serializable data class Locate(val id: String = "", val talk: String = "")

@Serializable data class Identity(val certificate: String, val key: String)
@Serializable data class Computer(val pin: String = "", val name: String = "", val addresses: List<String> = emptyList())

/** What this phone keeps, sealed: its own key and how to find the computer. */
@Serializable data class Pairing(val identity: Identity, val computer: Computer)

/** What the phone asks for. The computer refuses any field it does not know, so these names are exact. */
sealed interface Ask {
    data object State : Ask
    data class Seen(val talk: String) : Ask
    data class Stop(val talk: String) : Ask
    data class Send(val talk: String, val text: String, val reply: String = "") : Ask
    data class React(val talk: String, val item: String, val emoji: String) : Ask
    data class New(val project: String, val text: String, val engine: Engine = Engine()) : Ask
    data class EngineChoice(val talk: String, val engine: Engine) : Ask
    data class Answer(val approval: String, val yes: Boolean, val choices: List<List<String>> = emptyList()) : Ask
    // Level 2 asks.
    data object Setup : Ask
    data object Skills : Ask
    data class Files(val talk: String, val project: String, val query: String) : Ask
    data class GetSheet(val id: String) : Ask
    data class Save(val agent: Sheet) : Ask
    data class Remove(val id: String) : Ask
    // Level 4 asks. Without an item, the last answer of the conversation.
    data class GetChanges(val talk: String, val item: String = "") : Ask
    data class GetDiff(val talk: String, val item: String = "", val path: String, val whole: Boolean = false) : Ask
    data class GetPicture(val talk: String, val item: String, val index: Int = 0) : Ask
    // Level 5 asks.
    /** Degrees and metres, or that the user does not want to say it. It is never written anywhere, so it does not say itself either. */
    class Here(val id: String, val lat: Double = 0.0, val lon: Double = 0.0, val accuracy: Double = 0.0, val refused: Boolean = false) : Ask {
        override fun toString() = "Here"
    }

    // Level 6 asks. What would be lost with work that is nowhere else is only erased with `force`.
    data class Erase(val talk: String, val force: Boolean = false) : Ask
    data class Rename(val talk: String, val title: String) : Ask
    data class Close(val talk: String, val done: Boolean) : Ask
    data class Unlink(val project: String, val name: String, val erase: Boolean, val force: Boolean = false) : Ask
    // Level 8 asks.
    data object Archived : Ask
    data class PutAway(val talk: String, val force: Boolean = false) : Ask
    data class Restore(val id: String) : Ask
    /** A question that was answered apart goes into the task after all. */
    data class Promote(val talk: String, val id: String) : Ask
    // Level 11 asks.
    /** Asks the computer to show the one-click renewal or elevation card. */
    data class RequestAccess(val access: String = "all", val reason: String = "") : Ask

    fun json(): JsonObject = buildJsonObject {
        when (this@Ask) {
            State -> put("op", "state")
            is Seen -> { put("op", "seen"); put("talk", talk) }
            is Stop -> { put("op", "stop"); put("talk", talk) }
            // Left out when there is none: a computer from before refuses what it does not know.
            is Send -> { put("op", "send"); put("talk", talk); put("text", text); if (reply.isNotEmpty()) put("reply", reply) }
            is React -> { put("op", "react"); put("talk", talk); put("item", item); put("emoji", emoji) }
            is New -> {
                put("op", "new"); put("project", project); put("text", text)
                if (engine.client.isNotEmpty()) {
                    put("client", engine.client)
                    if (engine.model.isNotEmpty()) put("model", engine.model)
                    if (engine.effort.isNotEmpty()) put("effort", engine.effort)
                }
            }
            is EngineChoice -> {
                put("op", "engine"); put("talk", talk)
                if (!engine.automatic) {
                    put("client", engine.client)
                    if (engine.model.isNotEmpty()) put("model", engine.model)
                    if (engine.effort.isNotEmpty()) put("effort", engine.effort)
                }
            }
            is Answer -> {
                put("op", "answer"); put("approval", approval); put("yes", yes)
                putJsonArray("choices") { choices.forEach { words -> addJsonArray { words.forEach { add(it) } } } }
            }
            Setup -> put("op", "setup")
            Skills -> put("op", "skills")
            is Files -> { put("op", "files"); put("talk", talk); put("project", project); put("query", query) }
            is GetSheet -> { put("op", "sheet"); put("id", id) }
            is Save -> { put("op", "save"); put("agent", Words.encodeToJsonElement(Sheet.serializer(), agent)) }
            is Remove -> { put("op", "remove"); put("id", id) }
            is GetChanges -> { put("op", "changes"); put("talk", talk); put("item", item) }
            is GetDiff -> { put("op", "diff"); put("talk", talk); put("item", item); put("path", path); put("whole", whole) }
            is GetPicture -> { put("op", "picture"); put("talk", talk); put("item", item); put("index", index) }
            is Erase -> { put("op", "erase"); put("talk", talk); put("force", force) }
            is Rename -> { put("op", "rename"); put("talk", talk); put("title", title) }
            is Close -> { put("op", "close"); put("talk", talk); put("done", done) }
            is Unlink -> { put("op", "unlink"); put("project", project); put("name", name); put("erase", erase); put("force", force) }
            Archived -> put("op", "archived")
            is PutAway -> { put("op", "archive"); put("talk", talk); put("force", force) }
            is Restore -> { put("op", "restore"); put("id", id) }
            is Promote -> { put("op", "promote"); put("talk", talk); put("id", id) }
            is RequestAccess -> { put("op", "request_access"); put("access", access); if (reason.isNotEmpty()) put("reason", reason) }
            is Here -> { put("op", "here"); put("id", id); put("lat", lat); put("lon", lon); put("accuracy", accuracy); put("refused", refused) }
        }
    }
}

val Words = Json { ignoreUnknownKeys = true; coerceInputValues = true; explicitNulls = false }
