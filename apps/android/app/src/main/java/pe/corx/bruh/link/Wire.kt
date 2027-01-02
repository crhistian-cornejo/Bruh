// The door to the link, which is the same Rust as the computer's (crates/link).
package pe.corx.bruh.link

import android.content.Context
import pe.corx.bruh.R
import androidx.annotation.Keep
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicLong
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.SendChannel
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.*

@Keep object Native {
    init { System.loadLibrary("bruh_link_android"); listen() }
    @JvmStatic private external fun listen()
    @JvmStatic external fun call(ask: String): String?
    /** What Rust itself says (the computer cannot be reached, the code is old) comes out in this language. */
    @JvmStatic external fun language(code: String)
    /** Rust calls it from its own threads. */
    @JvmStatic fun heard(news: String) = Wire.hear(news)
}

/** It carries words of the link or of the computer, or the name of the ones to say here. */
class Fault(val kind: Kind, message: String? = null, val say: Int = R.string.something_failed, val code: Code? = null, val needed: String? = null) : Exception(message) {
    enum class Kind { AWAY, STRANGER, REFUSED }
    enum class Code { LINK_MISSING, LINK_EXPIRED, LINK_ACCESS }
    fun words(context: Context) = message ?: context.getString(say)
}

/** By which address the computer answers and how long the round trip takes. */
@Serializable data class Health(val via: String = "", val ms: Int = 0)

sealed interface News {
    data class Looked(val room: Room) : News
    data class Read(val page: Page) : News
    data class Linked(val health: Health) : News
    data class Over(val why: Fault) : News
}

object Wire {
    private val watches = ConcurrentHashMap<Long, SendChannel<News>>()
    private val count = AtomicLong()

    private fun kind(text: String?, otherwise: Fault.Kind) = Fault.Kind.entries.find { it.name.equals(text, true) } ?: otherwise
    private fun code(text: String?) = Fault.Code.entries.find { it.name.equals(text, true) }

    private suspend fun call(order: JsonObjectBuilder.() -> Unit): JsonElement = withContext(Dispatchers.IO) {
        val raw = Native.call(buildJsonObject(order).toString())
        val reply = runCatching { Words.parseToJsonElement(raw!!).jsonObject }
            .getOrElse { throw Fault(Fault.Kind.REFUSED, say = R.string.not_understood) }
        if (reply["ok"]?.jsonPrimitive?.booleanOrNull != true)
            throw Fault(
                kind(reply["kind"]?.jsonPrimitive?.contentOrNull, Fault.Kind.REFUSED),
                reply["error"]?.jsonPrimitive?.contentOrNull,
                code = code(reply["code"]?.jsonPrimitive?.contentOrNull),
                needed = reply["needed"]?.jsonPrimitive?.contentOrNull,
            )
        reply["value"] ?: JsonNull
    }

    private fun JsonObjectBuilder.who(pairing: Pairing) {
        put("identity", Words.encodeToJsonElement(Identity.serializer(), pairing.identity))
        put("computer", Words.encodeToJsonElement(Computer.serializer(), pairing.computer))
    }

    suspend fun pair(code: String, name: String): Pairing =
        Words.decodeFromJsonElement(Pairing.serializer(), call { put("op", "pair"); put("code", code); put("name", name) })

    private suspend fun send(pairing: Pairing, ask: Ask) = call { put("op", "ask"); who(pairing); put("id", UUID.randomUUID().toString()); put("ask", ask.json()) }
    /** Answers with the conversation it opened, if it opened one. */
    suspend fun ask(pairing: Pairing, ask: Ask): String? = ((send(pairing, ask) as? JsonObject)?.get("talk") as? JsonPrimitive)?.contentOrNull
    /** Asks for typed data when a screen needs it (setup, skills, files, agent sheet, save result). */
    suspend fun <T> get(pairing: Pairing, ask: Ask, serializer: KSerializer<T>): T {
        val raw = send(pairing, ask)
        if (raw is JsonNull) throw Fault(Fault.Kind.REFUSED, say = R.string.not_understood)
        return runCatching { Words.decodeFromJsonElement(serializer, raw) }
            .getOrElse { throw Fault(Fault.Kind.REFUSED, say = R.string.not_understood) }
    }
    suspend fun room(pairing: Pairing): Room = Words.decodeFromJsonElement(Room.serializer(), send(pairing, Ask.State))

    /** Lets every connection go, and ends whatever was watching. */
    suspend fun sleep() {
        watches.values.forEach { it.close() }
        watches.clear()
        runCatching { call { put("op", "sleep") } }
    }

    /**
     * Syntax highlighting spans from the computer's own Rust highlighter (`bruh_code`), built into the app:
     * `[startByte, endByte, lightHex, darkHex]`, where -1 means soft ink (comments). Purely local; touches no network.
     */
    fun ink(text: String, language: String): List<IntArray> {
        if (text.isEmpty() || language.isEmpty()) return emptyList()
        val raw = runCatching {
            Native.call(buildJsonObject { put("op", "ink"); put("language", language); put("text", text) }.toString())
        }.getOrNull() ?: return emptyList()
        val array = runCatching { Words.parseToJsonElement(raw).jsonObject["value"]?.jsonArray }.getOrNull() ?: return emptyList()
        return parseSpans(array)
    }

    /** Syntax highlighting spans for all rows of a diff, coloured by whole blocks on the old/new columns. */
    fun ink(rows: List<DiffRow>, path: String): List<List<IntArray>> {
        if (rows.isEmpty()) return emptyList()
        val raw = runCatching {
            Native.call(
                buildJsonObject {
                    put("op", "ink")
                    put("path", path)
                    putJsonArray("lines") { rows.forEach { add(it.text) } }
                    putJsonArray("kinds") { rows.forEach { add(it.kind) } }
                }.toString(),
            )
        }.getOrNull() ?: return emptyList()
        val outer = runCatching { Words.parseToJsonElement(raw).jsonObject["value"]?.jsonArray }.getOrNull() ?: return emptyList()
        return outer.map { elem -> (elem as? JsonArray)?.let(::parseSpans).orEmpty() }
    }

    /**
     * A diagram of Mermaid with every box and line in its place, by the computer's own Rust (`bruh_diagram`) built into the app;
     * null when it cannot be drawn. Purely local; touches no network.
     */
    fun diagram(text: String): Drawing? {
        val raw = runCatching { Native.call(buildJsonObject { put("op", "diagram"); put("text", text) }.toString()) }.getOrNull() ?: return null
        return runCatching { Words.parseToJsonElement(raw).jsonObject["value"]?.let(::drawing) }.getOrNull()
    }

    private fun parseSpans(array: JsonArray): List<IntArray> = array.mapNotNull { elem ->
        val nums = (elem as? JsonArray) ?: return@mapNotNull null
        if (nums.size != 4) return@mapNotNull null
        val a = nums[0].jsonPrimitive.intOrNull ?: return@mapNotNull null
        val b = nums[1].jsonPrimitive.intOrNull ?: return@mapNotNull null
        val c = nums[2].jsonPrimitive.intOrNull ?: return@mapNotNull null
        val d = nums[3].jsonPrimitive.intOrNull ?: return@mapNotNull null
        intArrayOf(a, b, c, d)
    }

    internal fun hear(text: String) {
        val told = runCatching { Words.parseToJsonElement(text).jsonObject }.getOrNull() ?: return
        val stream = watches[told["watch"]?.jsonPrimitive?.longOrNull ?: return] ?: return
        runCatching {
            told["state"]?.let { stream.trySend(News.Looked(Words.decodeFromJsonElement(Room.serializer(), it))) }
            told["page"]?.let { stream.trySend(News.Read(Words.decodeFromJsonElement(Page.serializer(), it))) }
            told["link"]?.let { stream.trySend(News.Linked(Words.decodeFromJsonElement(Health.serializer(), it))) }
        }
        told["over"]?.jsonPrimitive?.contentOrNull?.let {
            stream.trySend(News.Over(Fault(
                kind(told["kind"]?.jsonPrimitive?.contentOrNull, Fault.Kind.AWAY),
                it,
                code = code(told["code"]?.jsonPrimitive?.contentOrNull),
                needed = told["needed"]?.jsonPrimitive?.contentOrNull,
            )))
            stream.close()
        }
    }

    /** The list or, with a conversation, its page: first as it is and then each change. It ends with the reason. */
    fun watch(pairing: Pairing, talk: String? = null, notices: Boolean? = null): Flow<News> = callbackFlow {
        val number = count.incrementAndGet()
        watches[number] = channel
        launch {
            try { call { put("op", "watch"); who(pairing); talk?.let { put("talk", it) }; put("watch", number); notices?.let { put("notices", it) } } }
            catch (fault: Fault) { channel.trySend(News.Over(fault)); channel.close() }
        }
        awaitClose {
            watches.remove(number)
            // Not on the flow's own scope, which is already gone.
            Thread { Native.call("""{"op":"close","watch":$number}""") }.start()
        }
        // Only the last one matters: what the screen did not get to draw is old.
    }.conflate()
}
