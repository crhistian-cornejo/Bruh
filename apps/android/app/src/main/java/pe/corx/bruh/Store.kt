// What the screens look at. The computer is the one that knows: here there is only the last thing it said.
package pe.corx.bruh

import android.content.res.Configuration
import android.app.Application
import android.content.Context
import android.os.Build
import android.provider.Settings
import android.util.Base64
import android.util.LruCache
import pe.corx.bruh.device.Network
import pe.corx.bruh.device.Sounds
import androidx.compose.runtime.*
import java.util.concurrent.CompletableFuture
import kotlin.concurrent.thread
import kotlinx.coroutines.*
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import pe.corx.bruh.link.*
import pe.corx.bruh.logic.Cite
import pe.corx.bruh.logic.LOCATES
import pe.corx.bruh.logic.Sorting
import pe.corx.bruh.logic.Reply
import pe.corx.bruh.logic.Whereabouts
import pe.corx.bruh.scenery.Backdrop
import pe.corx.bruh.ui.ThemeMode

class App : Application() {
    lateinit var store: Store
    override fun onCreate() {
        super.onCreate()
        // The library of the link takes a while to load and the first screen does not need it: whoever calls it before waits for it.
        val lang = getString(R.string.lang)
        thread(name = "bruh-link") { Native.language(lang) }
        store = Store(this)
    }
    // The language of the app may change while it lives.
    override fun onConfigurationChanged(config: Configuration) { super.onConfigurationChanged(config); Native.language(getString(R.string.lang)) }
}

sealed interface Reach {
    data object Finding : Reach
    data object Here : Reach
    data class Away(val why: String) : Reach
    data class Expired(val why: String) : Reach
    data object Stranger : Reach
    /** Away, and Android has not let the app into the network. */
    data object Blocked : Reach
}

class Store(private val context: Context) {
    private val vault = Vault(context)
    /** The keystore answers slowly: it is asked at once and apart, while Android prepares the screen. */
    private val found = CompletableFuture.supplyAsync { vault.read() }
    private val kept = context.getSharedPreferences("bruh", Context.MODE_PRIVATE)
    private val scope = MainScope()
    val notices = Notices(context)
    val sounds = Sounds(context)

    fun play(kind: Sounds.Kind, always: Boolean = false) = sounds.play(kind, enabled = soundOn, always = always)
    fun playAgent(sound: String?, tone: Int, always: Boolean = false) = sounds.playAgent(sound, tone, enabled = soundOn, always = always)

    private val paired by lazy { mutableStateOf(found.join()) }
    var pairing: Pairing? get() = paired.value; private set(new) { paired.value = new }
    var reach by mutableStateOf<Reach>(Reach.Finding); private set
    var link by mutableStateOf<Health?>(null); private set
    var room by mutableStateOf<Room?>(null); private set
    val pages = mutableStateMapOf<String, Page>()
    /** What went wrong with the last thing the user did. */
    var notice by mutableStateOf<String?>(null)
    /** The approvals already answered from here, until the computer takes them away. */
    private var answered by mutableStateOf(emptySet<String>())
    /** The conversation of the first tab. */
    var main by mutableStateOf(kept.getString("main", null)); private set
    /** Conversations pinned on this phone. */
    var pins by mutableStateOf(kept.getStringSet("pins", emptySet()).orEmpty().toSet()); private set
    /** How the list goes: of this phone, as the computer has its own. */
    var order by mutableStateOf(Sorting.fromKey(kept.getString("order", null))); private set
    fun arrange(by: Sorting) { order = by; kept.edit().putString("order", by.key).apply() }
    /** Chosen backdrop behind the main lists. */
    var backdrop by mutableStateOf(Backdrop.fromKey(kept.getString("backdrop", null))); private set
    /** Whether the engraved landscape + cat appear behind conversations. */
    var landscape by mutableStateOf(kept.getBoolean("landscape", true)); private set
    /** Light/dark/system preference for the app. */
    var themeMode by mutableStateOf(ThemeMode.fromKey(kept.getString("theme", null))); private set
    /** Whether code lines wrap in the diff viewer. */
    var diffWrap by mutableStateOf(kept.getBoolean("diff.wrap", false)); private set
    /** Whether UI/event sounds are enabled. */
    var soundOn by mutableStateOf(kept.getBoolean("sounds", true)); private set
    /** Whether the user has already seen or skipped the welcome tour. */
    var welcomed by mutableStateOf(kept.getBoolean("welcomed", false) || pairing != null); private set
    /** Painted theme colours received from the computer, kept locally so the app opens already painted. */
    var computerTheme by mutableStateOf(
        kept.getString("paint", null)?.let { runCatching { Words.decodeFromString(RoomTheme.serializer(), it) }.getOrNull() },
    ); private set
    /** What is half written in each conversation, and half answered in each question. */
    val drafts = mutableStateMapOf<String, String>()
    val replies = mutableStateMapOf<String, Reply>()
    fun reply(approval: String) = replies[approval] ?: Reply()
    /** The one shown because nobody chose: it stays while the user looks, whatever moves in the others. */
    private var held by mutableStateOf<String?>(null)
    /** Goes up when he has to look happy for a moment. */
    var cheers by mutableIntStateOf(0); private set
    /** A code that came from a link. It only fills the field: who pairs is the user. */
    var offered by mutableStateOf<String?>(null)

    private var looking: Job? = null
    private var resting: Job? = null
    private var away = false

    val talks get() = room?.talks.orEmpty().filter { it.id !in erased }
    val approvals get() = room?.approvals.orEmpty().filter { it.id !in answered }
    fun approvals(talk: String) = approvals.filter { it.talk == talk }
    val agents get() = room?.agents.orEmpty()
    /** By its conversation or by the name it signs with. */
    fun agent(key: String?) = if (key.isNullOrEmpty()) null else agents.find { it.id == key || it.name == key }
    fun talk(id: String?) = talks.find { it.id == id } ?: agents.find { it.id == id }?.talk
    /** The computer keeps replies and reactions. */
    val synced get() = (room?.level ?: 0) >= 1
    /** Lists skills and files, accepts a model for new chats, and edits agents. */
    val editable get() = (room?.level ?: 0) >= 2
    /** Tells who answers in each conversation and accepts switching it. */
    val chooses get() = (room?.level ?: 0) >= 3
    /** Shows changed files, diffs and message pictures. */
    val reviews get() = (room?.level ?: 0) >= 4
    /** Erases, renames and closes conversations, and lets projects go. */
    val orders get() = (room?.level ?: 0) >= 6
    /** Keeps conversations put away, and passes to the task what was answered apart. */
    val stores get() = (room?.level ?: 0) >= 8
    /** There is some automation, or something one of them left. */
    val automates get() = room?.automations?.isNotEmpty() == true || talks.any { it.auto }
    /** The conversations put away; null until they are looked at. */
    var archive by mutableStateOf<Archive?>(null); private set
    suspend fun loadArchive() { fetch(Ask.Archived, Archive.serializer(), minLevel = 8)?.let { archive = it } }
    /** Puts a conversation away. It answers as `erase`: 1 when its copy has work that is nowhere else. */
    suspend fun putAway(talk: String, force: Boolean): Int? {
        val kept = fetch(Ask.PutAway(talk, force), KeptBox.serializer(), minLevel = 8)?.kept
        if (kept == 0) {
            erased = erased + talk
            play(Sounds.Kind.CLOSE)
            if (talk in pins) togglePin(talk); if (main == talk) choose(null); quotes.remove(talk)
            // The list is asked for again when it is looked at.
            archive = null
            notice = context.getString(R.string.talk_archived)
        }
        return kept
    }
    @Serializable private data class BackBox(val talk: String = "")
    /** Brings one back; the conversation it is now, or null with the reason in `notice`. */
    suspend fun restore(stored: Stored): String? {
        val back = fetch(Ask.Restore(stored.id), BackBox.serializer(), minLevel = 8)?.talk?.takeIf { it.isNotEmpty() } ?: return null
        play(Sounds.Kind.OPEN)
        erased = erased - back
        archive = archive?.let { all -> all.copy(talks = all.talks.filter { it.id != stored.id }) }
        return back
    }
    /** Erased from here: they leave the lists at once, without waiting for the computer to say so. */
    private var erased by mutableStateOf(emptySet<String>())
    @Serializable private data class KeptBox(val kept: Int = 0)
    /** How many stayed because they have work that is nowhere else; null when the computer refused. */
    suspend fun erase(talk: String, force: Boolean): Int? {
        erased = erased + talk
        val kept = fetch(Ask.Erase(talk, force), KeptBox.serializer(), minLevel = 6)?.kept
        if (kept != 0) erased = erased - talk
        else { if (talk in pins) togglePin(talk); if (main == talk) choose(null); drafts.remove(talk); quotes.remove(talk)
            // It may have been one of those put away.
            archive = archive?.let { all -> all.copy(talks = all.talks.filter { it.id != talk }) }
        }
        return kept
    }
    suspend fun unlink(project: Project, erase: Boolean, force: Boolean): Int? =
        fetch(Ask.Unlink(project.id, project.name, erase, force), KeptBox.serializer(), minLevel = 6)?.kept
    fun close(talk: Talk) { scope.launch { ask(Ask.Close(talk.id, !talk.done)) } }
    private val pictureCache = LruCache<String, ByteArray>(24)
    /** What a new conversation and an agent can be set with, and the skills of the computer; asked when needed. */
    var setup by mutableStateOf<Setup?>(null); private set
    var skills by mutableStateOf<List<Skill>?>(null); private set
    /** Optimistic engine choices not yet reflected by the computer, keyed by talk id. */
    val choosing = mutableStateMapOf<String, Engine>()
    /** Who was chosen in a conversation, or for a new one when empty. */
    fun engine(talk: String): Engine {
        if (talk.isEmpty()) return room?.engine?.takeUnless { it.client.isEmpty() } ?: setup?.engine ?: Engine()
        return choosing[talk] ?: talk(talk)?.engine ?: Engine()
    }
    fun chooseEngine(talk: String, engine: Engine) {
        choosing[talk] = engine
        scope.launch {
            val taken = ask(Ask.EngineChoice(talk, engine))
            if (!taken) { choosing.remove(talk); return@launch }
            delay(4_000)
            if (choosing[talk] == engine) choosing.remove(talk)
        }
    }
    /** What is about to be answered in each conversation. */
    val quotes = mutableStateMapOf<String, Cite>()
    /** Reactions given here that the conversation does not show yet, by conversation and message; empty is taking it off. */
    val feeling = mutableStateMapOf<String, String>()
    fun react(talk: String, item: String, emoji: String) {
        val key = "$talk/$item"
        feeling[key] = emoji
        // A refusal leaves things as the computer has them.
        scope.launch { if (!ask(Ask.React(talk, item, emoji))) feeling.remove(key) }
    }
    /** What is written, answering what was chosen. A computer from before gets the quote inside the words, as Markdown. */
    suspend fun send(talk: String, text: String): Boolean {
        val cite = quotes[talk]
        val sent = ask(if (cite == null) Ask.Send(talk, text) else if (synced) Ask.Send(talk, text, cite.id) else Ask.Send(talk, "> ${cite.text}\n\n$text"))
        if (sent) quotes.remove(talk)
        return sent
    }
    /** What was answered to a question of the conversation. What is half written, and what it quotes, stay for the next message. */
    suspend fun respond(talk: Talk, words: String): Boolean {
        play(if (talk.status == Status.WORKING) Sounds.Kind.QUEUE else Sounds.Kind.SEND)
        return ask(Ask.Send(talk.id, words))
    }

    private val whereabouts = Whereabouts()
    /** The computer wants to know where this phone is, and it is this phone that has to say it. The screen asks the user. */
    var locating by mutableStateOf<Locate?>(null); private set
    private fun locate(new: Room) { locating = whereabouts.due(new.locate, new.level, pages[new.locate?.talk]?.items.orEmpty()) }
    /** From here on that question is taken: it is gone from the screen at once, without waiting for the computer to stop asking,
     *  so that a no is not asked again when the permission closes. */
    fun located(asked: Locate): Boolean {
        val first = whereabouts.answered(asked.id)
        locating = null
        return first
    }
    /** Where it is goes out and is not kept, here or anywhere. Without a place, the user did not want to say it. */
    fun tell(asked: Locate, lat: Double? = null, lon: Double? = null, accuracy: Double = 0.0) {
        if ((room?.level ?: 0) < LOCATES) return
        scope.launch { ask(if (lat == null || lon == null) Ask.Here(asked.id, refused = true) else Ask.Here(asked.id, lat, lon, accuracy)) }
    }
    /** The chosen one while it exists; if not, the last with something in it. */
    val current get() = talk(main) ?: talk(held) ?: talks.maxByOrNull { it.at }

    fun choose(talk: String?) { main = talk; kept.edit().putString("main", talk).apply() }

    fun togglePin(talk: String) {
        val next = if (talk in pins) pins - talk else pins + talk
        pins = next
        kept.edit().putStringSet("pins", next).apply()
    }

    fun chooseBackdrop(kind: Backdrop) {
        backdrop = kind
        kept.edit().putString("backdrop", kind.key).apply()
    }

    fun toggleLandscape(on: Boolean) {
        landscape = on
        kept.edit().putBoolean("landscape", on).apply()
    }

    fun chooseTheme(mode: ThemeMode) {
        themeMode = mode
        kept.edit().putString("theme", mode.key).apply()
    }

    fun toggleDiffWrap(on: Boolean) {
        diffWrap = on
        kept.edit().putBoolean("diff.wrap", on).apply()
    }

    fun toggleSound(on: Boolean) {
        soundOn = on
        kept.edit().putBoolean("sounds", on).apply()
        play(if (on) Sounds.Kind.ON else Sounds.Kind.OFF, always = true)
    }

    fun markWelcomed() {
        if (welcomed) return
        welcomed = true
        kept.edit().putBoolean("welcomed", true).apply()
    }

    private fun applyComputerTheme(next: RoomTheme?) {
        if (next == computerTheme) return
        computerTheme = next
        kept.edit().apply {
            if (next == null) remove("paint")
            else putString("paint", Words.encodeToString(RoomTheme.serializer(), next))
        }.apply()
    }

    private fun blank() {
        room = null; link = null; pages.clear(); quotes.clear(); feeling.clear(); drafts.clear(); replies.clear()
        setup = null; skills = null; archive = null; choosing.clear(); pictureCache.evictAll()
        choose(null); held = null; answered = emptySet(); erased = emptySet()
        whereabouts.forget(); locating = null
    }

    private fun name() = Settings.Global.getString(context.contentResolver, Settings.Global.DEVICE_NAME)?.takeIf { it.isNotBlank() } ?: Build.MODEL

    suspend fun pair(code: String) {
        val made = Wire.pair(code, name())
        if (!vault.write(made)) throw Fault(Fault.Kind.REFUSED, say = R.string.key_not_kept)
        markWelcomed()
        blank(); pairing = made; reach = Reach.Finding
        look()
    }

    fun forget() {
        looking?.cancel()
        vault.write(null); notices.turn(false); notices.clear()
        applyComputerTheme(null)
        pairing = null; blank(); reach = Reach.Finding
        scope.launch { Wire.sleep() }
    }

    /** Keeps the list up to date, and comes back by itself when the network does. */
    fun look() {
        looking?.cancel()
        if (pairing == null) return
        if (room == null) reach = Reach.Finding
        looking = scope.launch {
            var wait = 1_000L
            while (isActive) {
                val who = pairing ?: return@launch
                var stranger = false
                Wire.watch(who, notices = notices.on).collect { news ->
                    when (news) {
                        is News.Looked -> { hear(news.room); wait = 1_000 }
                        is News.Read -> Unit
                        is News.Linked -> link = news.health
                        is News.Over -> {
                            link = null
                            if (news.why.kind == Fault.Kind.STRANGER) { reach = Reach.Stranger; stranger = true }
                            else if (news.why.code == Fault.Code.LINK_EXPIRED) reach = Reach.Expired(news.why.words(context))
                            else reach = if (Network.allowed(context)) Reach.Away(news.why.words(context)) else Reach.Blocked
                        }
                    }
                }
                if (stranger) return@launch
                delay(wait)
                wait = minOf(12_000, wait * 9 / 5)
            }
        }
    }

    private fun hear(new: Room) {
        val old = room
        val wasHere = reach == Reach.Here
        room = new; reach = Reach.Here
        if (!wasHere && old == null) play(Sounds.Kind.LINK)
        applyComputerTheme(new.theme)
        if (talk(held) == null) held = new.talks.maxByOrNull { it.at }?.id
        val waiting = new.approvals.map { it.id }.toSet()
        answered = answered intersect waiting
        erased = erased intersect new.talks.map { it.id }.toSet()
        replies.keys.filter { it !in waiting }.forEach { replies.remove(it) }
        choosing.entries.toList().forEach { (id, eng) ->
            val current = new.talks.find { it.id == id }?.engine ?: new.agents.find { it.id == id }?.engine
            if (current == eng) choosing.remove(id)
        }
        if (old != null) {
            val oldAsks = old.approvals.map { it.id }.toSet()
            val newAsk = new.approvals.any { it.id !in oldAsks }
            val was = old.talks.associate { it.id to it.status }
            // An agent has nothing left to review: when it ends it simply rests.
            val rested = old.agents.filter { it.status == Status.WORKING }.map { it.id }.toSet()
            val finishedTalk = new.talks.any { it.status == Status.READY && was[it.id] != Status.READY }
            val finishedAgent = new.agents.firstOrNull { it.status == Status.IDLE && it.id in rested }
            if (finishedTalk || finishedAgent != null) cheers++
            when {
                newAsk -> play(Sounds.Kind.ASK)
                finishedAgent != null -> playAgent(finishedAgent.sound, finishedAgent.tone)
                finishedTalk -> play(Sounds.Kind.RECEIVE)
            }
        }
        locate(new)
        notices.hear(new, away)
        val who = pairing ?: return
        // The router may give the computer another address tomorrow.
        if (new.addresses.isNotEmpty() && (who.computer.addresses != new.addresses || who.computer.name != new.name)) {
            val moved = who.copy(computer = who.computer.copy(addresses = new.addresses, name = new.name))
            pairing = moved
            vault.write(moved)
        }
    }

    /** The network has just been allowed: what was open was opened without it. */
    fun unblocked() { scope.launch { Wire.sleep(); look() } }

    /** Follows a conversation while its screen is there. */
    suspend fun follow(talk: String) {
        while (true) {
            val who = pairing ?: return
            if (reach == Reach.Here)                 Wire.watch(who, talk).collect { news ->
                    if (news !is News.Read) return@collect
                    pages[talk] = news.page
                    // What the computer already shows stops being remembered here.
                    news.page.items.forEach { item ->
                        val key = "$talk/${item.id}"
                        if (feeling[key] == (item.reactions.find { it.by.isEmpty() }?.emoji ?: "")) feeling.remove(key)
                    }
                }
            delay(1_200)
        }
    }

    /** True if the computer took it. If not, the reason is in `notice`. */
    suspend fun ask(ask: Ask) = opened(ask) != null

    private suspend fun opened(ask: Ask): String? {
        val who = pairing ?: return null
        // Before it leaves: the computer may ask where this is while the answer is still on its way back.
        if (ask is Ask.Send) whereabouts.wrote(ask.talk, ask.text, agents)
        return try { Wire.ask(who, ask).orEmpty().also { if (ask is Ask.New) whereabouts.wrote(it, ask.text, agents) } } catch (fault: Fault) {
            if (ask is Ask.Send) whereabouts.unsaid(ask.text)
            if (fault.kind == Fault.Kind.STRANGER) reach = Reach.Stranger
            else if (fault.code == Fault.Code.LINK_EXPIRED) reach = Reach.Expired(fault.words(context))
            notice = fault.words(context)
            null
        }
    }

    /** Asks the computer to show the one-click renewal or access elevation card. */
    fun requestAccess(access: String = "write", reason: String = "") {
        val who = pairing ?: return
        scope.launch {
            runCatching { Wire.ask(who, Ask.RequestAccess(access, reason)) }
                .onSuccess { notice = context.getString(R.string.access_requested) }
                .onFailure { notice = (it as? Fault)?.words(context) ?: context.getString(R.string.something_failed) }
        }
    }

    suspend fun start(text: String, project: String, engine: Engine = Engine()): String? {
        // A computer of level 2 takes a model, but not "auto".
        val asked = if (!editable || (engine.client == "auto" && !chooses)) Engine() else engine
        return opened(Ask.New(project, text, asked))
    }

    @Serializable private data class SkillsBox(val skills: List<Skill> = emptyList())
    @Serializable private data class FilesBox(val files: List<String> = emptyList())
    @Serializable private data class SavedAgent(val agent: String = "")
    @Serializable private data class PictureBox(val data: String = "")

    private suspend fun <T> fetch(ask: Ask, serializer: KSerializer<T>, quiet: Boolean = false, minLevel: Int = 2): T? {
        val who = pairing ?: return null
        if ((room?.level ?: 0) < minLevel) return null
        return try { Wire.get(who, ask, serializer) } catch (fault: Fault) {
            if (!quiet) {
                if (fault.kind == Fault.Kind.STRANGER) reach = Reach.Stranger
                else if (fault.code == Fault.Code.LINK_EXPIRED) reach = Reach.Expired(fault.words(context))
                notice = fault.words(context)
            }
            null
        }
    }

    suspend fun loadSetup() { fetch(Ask.Setup, Setup.serializer(), quiet = true)?.let { setup = it } }
    suspend fun loadSkills() { fetch(Ask.Skills, SkillsBox.serializer(), quiet = true)?.let { skills = it.skills } }
    suspend fun files(talk: String, project: String, query: String): List<String> =
        fetch(Ask.Files(talk, project, query), FilesBox.serializer(), quiet = true)?.files.orEmpty()
    suspend fun sheet(id: String): Sheet? = fetch(Ask.GetSheet(id), Sheet.serializer())
    suspend fun save(sheet: Sheet): String? = fetch(Ask.Save(sheet), SavedAgent.serializer())?.agent?.takeIf { it.isNotEmpty() }
    suspend fun removeAgent(id: String): Boolean = ask(Ask.Remove(id))
    suspend fun changes(talk: String, item: String = ""): ChangedFiles? =
        fetch(Ask.GetChanges(talk, item), ChangedFiles.serializer(), quiet = true, minLevel = 4)
    suspend fun diff(talk: String, item: String = "", path: String, whole: Boolean = false): Diff? =
        fetch(Ask.GetDiff(talk, item, path, whole), Diff.serializer(), quiet = true, minLevel = 4)
    suspend fun picture(talk: String, item: String, index: Int): ByteArray? {
        val key = "$talk/$item/$index"
        pictureCache.get(key)?.let { return it }
        val encoded = fetch(Ask.GetPicture(talk, item, index), PictureBox.serializer(), quiet = true, minLevel = 4)?.data
            ?.takeIf { it.isNotEmpty() } ?: return null
        val bytes = runCatching { Base64.decode(encoded, Base64.DEFAULT) }.getOrNull() ?: return null
        if (bytes.isEmpty()) return null
        pictureCache.put(key, bytes)
        return bytes
    }

    /** On the store's own scope: the card that was pressed goes away, and the answer must still leave. */
    fun answer(approval: Approval, yes: Boolean, choices: List<List<String>> = emptyList()) {
        answered = answered + approval.id
        scope.launch { if (!ask(Ask.Answer(approval.id, yes, choices))) answered = answered - approval.id }
    }

    fun later(work: suspend () -> Unit) = scope.launch { work() }

    fun enter() {
        val back = away || looking == null || looking?.isActive != true
        away = false; held = null
        resting?.cancel()
        notices.clear()
        if (back) look()
    }

    /** It goes on looking for a few seconds. After that it only wakes when the system wants, so nothing here is a promise. */
    fun leave() {
        if (pairing == null) return
        away = true
        notices.schedule()
        resting?.cancel()
        resting = scope.launch {
            delay(25_000)
            looking?.cancel(); looking = null
            reach = Reach.Finding
            Wire.sleep()
        }
    }
}
