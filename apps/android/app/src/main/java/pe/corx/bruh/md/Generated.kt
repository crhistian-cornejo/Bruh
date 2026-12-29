// The blocks the model writes to be drawn (docs/generated-ui.md). No interface here: text in, data or a reason out.
package pe.corx.bruh.md

import pe.corx.bruh.R
import pe.corx.bruh.link.Item
import pe.corx.bruh.logic.Say
import kotlinx.serialization.json.*

/** Why a block cannot be drawn, to be said to the user. */
class Problem(val why: Say) : Exception() {
    constructor(id: Int, vararg args: Any) : this(Say(id, args.toList()))
}

sealed interface Generated

data class Spot(
    val name: String, val lat: Double?, val lon: Double?, val address: String?, val category: String, val rating: Double?, val reviews: Int?,
    val price: String?, val hours: String?, val phone: String?, val url: String?, val image: String?, val note: String?,
) { val mapped get() = lat != null && lon != null }
/** Where one leaves from: a name of its own, or none. */
data class Start(val name: String?, val lat: Double, val lon: Double)
data class Places(val title: String?, val places: List<Spot>, val more: Int, val from: Start? = null, val walk: Boolean = false) : Generated

data class Offer(
    val title: String, val subtitle: String?, val image: String?, val price: String?, val before: String?, val rating: Double?,
    val badge: String?, val facts: List<Pair<String, String>>, val url: String?,
)
data class Cards(val title: String?, val cards: List<Offer>, val more: Int) : Generated

data class Step(val time: String?, val title: String, val detail: String?, val lat: Double?, val lon: Double?, val done: Boolean)
data class Timeline(val title: String?, val steps: List<Step>, val more: Int) : Generated

enum class Asks { ONE, MANY, RANGE, TEXT }
/** What one field of a question holds. */
sealed interface Said {
    data class One(val option: Int?) : Said
    data class Many(val options: Set<Int>) : Said
    data class Range(val value: Double) : Said
    data class Text(val words: String) : Said
}
data class Field(
    val id: String, val label: String, val kind: Asks, val options: List<String>,
    /** Why one would choose each option, in the same order. */
    val details: List<String>,
    val min: Double, val max: Double, val step: Double, val unit: String?, val value: Said?,
) {
    /** The question as it is written, with no colon left over. */
    val asked get() = label.trimEnd(':', ' ')
    /** What it starts with: what the model proposed, and for a range its middle. */
    val start: Said get() = value ?: when (kind) {
        Asks.ONE -> Said.One(null); Asks.MANY -> Said.Many(emptySet()); Asks.TEXT -> Said.Text("")
        Asks.RANGE -> Said.Range(snap((min + max) / 2, min, max, step))
    }
}
data class Form(val title: String?, val fields: List<Field>, val send: String?) : Generated

const val LIMIT = 24
val KINDS = setOf("chart", "places", "cards", "timeline", "weather", "ask")
/** Drawn too, but it is not JSON: the Rust of the link reads it. */
const val MERMAID = "mermaid"

/** The nearest step inside the range. */
fun snap(value: Double, min: Double, max: Double, step: Double): Double {
    val v = min + Math.round((value.coerceIn(min, max) - min) / step) * step
    return (Math.round(v * 1e6) / 1e6).coerceIn(min, max)
}

private val MONEY_BEFORE = setOf("S/", "S/.", "$", "US$", "£", "¥", "MX$", "R$", "₹")
/** «S/ 80», «80 km» or «80»: letter by letter as the computer writes it, since it also reads it back. */
fun amount(value: Double, unit: String?): String {
    val n = if (value == Math.rint(value)) value.toLong().toString() else written(Math.round(value * 100) / 100.0).replace('.', ',')
    val sign = unit.orEmpty().trim()
    return if (sign.isEmpty()) n else if (sign in MONEY_BEFORE) "$sign $n" else "$n $sign"
}

/** To one question alone, what was answered and nothing else, as anyone would write it: who asked knows what it asked. To
 *  several, each on its line with its name: «Zona: Barranco». What was left blank is not said. The same as `Ask::compose`. */
fun compose(form: Form, said: List<Said>): String = form.fields.zip(said).mapNotNull { (field, one) ->
    val words = when (one) {
        is Said.One -> one.option?.let(field.options::getOrNull).orEmpty()
        // In the order they are shown, not in the order they were touched.
        is Said.Many -> one.options.sorted().mapNotNull(field.options::getOrNull).joinToString(", ")
        is Said.Range -> amount(one.value, field.unit)
        is Said.Text -> flat(one.words)
    }
    if (words.isEmpty()) null else if (form.fields.size == 1) words else head(field) + words
}.joinToString("\n")
private fun head(field: Field) = if (field.asked.endsWith('?')) "${field.asked} " else "${field.asked}: "
private fun flat(text: String) = text.split(SPACES).filter { it.isNotEmpty() }.joinToString(" ")
private val SPACES = Regex("\\s+")

/** What each question was answered, read back from what `compose` wrote, now or when it put them all in one line with their
 *  full stops. Empty if it was answered in other words. The same as `Ask::heard`. */
fun heard(form: Form, words: String): List<Pair<String, String>> {
    data class Found(val at: Int, val from: Int, val label: String)
    val found = mutableListOf<Found>()
    for (field in form.fields) {
        val head = head(field)
        // It has to start the message or follow the end of the answer before.
        var at = words.indexOf(head, found.lastOrNull()?.from ?: 0)
        while (at > 0 && !words.startsWith(". ", at - 2) && words[at - 1] != '\n') at = words.indexOf(head, at + 1)
        if (at >= 0) found += Found(at, at + head.length, field.asked)
    }
    if (found.firstOrNull()?.at != 0) {
        // What follows one question alone, when it is short, is its answer.
        val short = words.trim()
        return if (form.fields.size == 1 && short.isNotEmpty() && '\n' !in short && short.length <= 160) listOf(form.fields[0].asked to short) else emptyList()
    }
    // The stop at the end is of the old way only.
    val old = '\n' !in words && words.endsWith('.')
    return found.mapIndexed { i, one ->
        val answer = words.substring(one.from, found.getOrNull(i + 1)?.at ?: words.length).trim()
        one.label to if (old) answer.trimEnd('.') else answer
    }
}

/** Whether those words are what a touch on this card sends, and not something the user wrote that merely follows it. */
private fun sent(form: Form, words: String): Boolean {
    val offered = { field: Field -> words in field.options || words.split(", ").all { it in field.options } }
    return (form.fields.any { words.startsWith(head(it)) } || form.fields.size == 1 && offered(form.fields[0])) && heard(form, words).isNotEmpty()
}
/** Whether that message is only what was touched in the card just before it. The card already shows it, so the chat does not repeat
 *  it as something the user wrote; with a picture or a reaction on it, it is seen. As `touched` in `core/src/ui.rs`. */
fun touched(items: List<Item>, at: Int): Boolean {
    val one = items.getOrNull(at) ?: return false
    val words = one.text.trim()
    if (!one.mine || one.waiting || one.pictures.isNotEmpty() || one.reactions.isNotEmpty() || one.reply != null || words.isEmpty()) return false
    // Only the first thing said after a card is what the card shows.
    return items.subList(0, at).asReversed().takeWhile { !it.mine }.any { before ->
        "```ask" in before.text && readCached(before.text).any { block -> ((block as? Block.Made)?.value as? Form)?.let { sent(it, words) } == true }
    }
}

// Lenient with what is optional, since a model writes it: a field of the wrong kind is left out, never invented.
internal fun line(v: JsonElement?): String? = (v as? JsonPrimitive)?.takeIf { it !is JsonNull && (it.isString || it.doubleOrNull != null) }
    ?.let { flat(it.content).take(400) }?.takeIf { it.isNotEmpty() }
private fun JsonObject.text(key: String) = line(this[key])
private fun JsonObject.num(key: String): Double? = (this[key] as? JsonPrimitive)?.takeIf { it !is JsonNull }?.content?.trim()?.replace(',', '.')?.toDoubleOrNull()?.takeIf { it.isFinite() }
private fun JsonObject.flag(key: String) = (this[key] as? JsonPrimitive)?.booleanOrNull == true
/** Only `https` with a host, and nothing that hides another one. */
private fun JsonObject.web(key: String) = (this[key] as? JsonPrimitive)?.takeIf { it.isString }?.content?.takeIf { url ->
    val host = url.removePrefix("https://").takeWhile { it !in "/?#" }
    url.startsWith("https://") && url.length <= 2000 && host.isNotEmpty() && host.none { it in "@\\" } && url.none { it.isWhitespace() || it.isISOControl() }
}
private fun JsonObject.stars() = num("rating")?.takeIf { it in 0.0..5.0 }

/** At most `LIMIT` items and how many more there were; the ones without what is required are left out. */
private fun <T : Any> JsonObject.items(key: String, need: String, make: (JsonObject) -> T?): Pair<List<T>, Int> {
    val all = this[key] as? JsonArray ?: throw Problem(R.string.bad_missing_list, key)
    if (all.isEmpty()) throw Problem(R.string.bad_empty_list, key)
    val good = all.mapNotNull { (it as? JsonObject)?.let(make) }
    if (good.isEmpty()) throw Problem(R.string.bad_none, key, need)
    return good.take(LIMIT) to maxOf(0, good.size - LIMIT)
}

/** A position only if both halves are there and make sense. */
private fun JsonObject.position(): Pair<Double?, Double?> {
    val lat = num("lat"); val lon = num("lon")
    return if (lat != null && lon != null && lat in -85.0..85.0 && lon in -180.0..180.0) lat to lon else null to null
}

fun generated(kind: String, source: String): Generated {
    if (source.isBlank()) throw Problem(R.string.bad_empty)
    val box = runCatching { Json.parseToJsonElement(source.trim()) }.getOrElse { throw Problem(R.string.bad_json) } as? JsonObject
        ?: throw Problem(R.string.bad_object)
    val title = box.text("title")
    return when (kind) {
        "chart" -> chart(box)
        "places" -> box.items("places", "name") {
            val (lat, lon) = it.position()
            Spot(it.text("name") ?: return@items null, lat, lon, it.text("address"), it.text("category")?.lowercase() ?: "other", it.stars(), it.num("reviews")?.takeIf { n -> n >= 0 }?.toInt(),
                it.text("price"), it.text("hours"), it.text("phone"), it.web("url"), it.web("image"), it.text("note"))
        }.let { (list, more) ->
            val from = (box["from"] as? JsonObject)?.let { f -> f.position().let { (lat, lon) -> if (lat != null && lon != null) Start(f.text("name"), lat, lon) else null } }
            Places(title, list, more, from, box.text("by") == "walk")
        }
        "cards" -> box.items("cards", "title") { card ->
            val facts = (card["facts"] as? JsonArray).orEmpty().mapNotNull { fact ->
                val pair = fact as? JsonArray ?: return@mapNotNull null
                (line(pair.getOrNull(0)) ?: return@mapNotNull null) to (line(pair.getOrNull(1)) ?: return@mapNotNull null)
            }.take(8)
            Offer(card.text("title") ?: return@items null, card.text("subtitle"), card.web("image"), card.text("price"), card.text("before"), card.stars(), card.text("badge"), facts, card.web("url"))
        }.let { (list, more) -> Cards(title, list, more) }
        "timeline" -> box.items("steps", "title") {
            val (lat, lon) = it.position()
            Step(it.text("time"), it.text("title") ?: return@items null, it.text("detail"), lat, lon, it.flag("done"))
        }.let { (list, more) -> Timeline(title, list, more) }
        "weather" -> weather(box)
        "ask" -> Form(title, box.items("fields", "label", ::field).first, box.text("send"))
        else -> throw Problem(R.string.bad_block, kind)
    }
}

private fun field(it: JsonObject): Field? {
    val label = it.text("label") ?: return null
    // An option is its words, or its words and why: beside it, or in `details` by its place.
    val why = it["details"] as? JsonArray
    val all = (it["options"] as? JsonArray).orEmpty().mapIndexedNotNull { i, o ->
        val box = o as? JsonObject
        (line(o) ?: box?.text("label") ?: return@mapIndexedNotNull null) to (box?.text("detail") ?: box?.text("description") ?: line(why?.getOrNull(i))).orEmpty()
    }.take(LIMIT)
    val options = all.map { o -> o.first }
    val kind = when (it.text("kind")) {
        "one" -> Asks.ONE; "many" -> Asks.MANY; "range" -> Asks.RANGE; "text" -> Asks.TEXT
        else -> if (options.isEmpty()) Asks.TEXT else Asks.ONE
    }
    // A choice with nothing to choose cannot be asked.
    if (options.isEmpty() && (kind == Asks.ONE || kind == Asks.MANY)) return null
    var min = it.num("min") ?: 0.0
    var max = it.num("max") ?: 100.0
    if (max <= min) { if (kind == Asks.RANGE) return null; min = 0.0; max = 100.0 }
    val step = it.num("step")?.takeIf { s -> s > 0 && s <= max - min } ?: if (max - min > 20) 1.0 else (max - min) / 20
    val option = { v: JsonElement? -> (v as? JsonPrimitive)?.takeIf { p -> p.isString }?.let { p -> options.indexOf(p.content) }?.takeIf { i -> i >= 0 } }
    val value = when (kind) {
        Asks.ONE -> option(it["value"])?.let { i -> Said.One(i) }
        Asks.MANY -> (it["value"] as? JsonArray)?.let { v -> Said.Many(v.mapNotNull(option).toSet()) }
        Asks.RANGE -> it.num("value")?.let { v -> Said.Range(snap(v, min, max, step)) }
        Asks.TEXT -> (it["value"] as? JsonPrimitive)?.takeIf { v -> v.isString }?.let { v -> Said.Text(v.content) }
    }
    return Field(it.text("id") ?: label, label, kind, options, all.map { o -> o.second }, min, max, step, it.text("unit"), value)
}
