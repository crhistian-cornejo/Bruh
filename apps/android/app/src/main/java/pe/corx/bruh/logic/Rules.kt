// What the screens decide, with no interface: another design can be put on top without touching it.
package pe.corx.bruh.logic

import pe.corx.bruh.R
import kotlin.math.*
import pe.corx.bruh.link.*

/** What is half answered in a question. */
data class Reply(val chosen: Map<Int, Set<String>> = emptyMap(), val own: Map<Int, String> = emptyMap()) {
    /** A choice made or taken back. With only one at a time, choosing also clears what was written by hand. */
    fun toggle(question: Int, label: String, several: Boolean): Reply {
        val had = chosen[question].orEmpty()
        val next = if (label in had) had - label else if (several) had + label else setOf(label)
        return Reply(chosen + (question to next), if (several) own else own - question)
    }

    fun write(question: Int, text: String, several: Boolean) =
        Reply(if (text.isNotEmpty() && !several) chosen - question else chosen, own + (question to text))

    /** As the computer wants them: in the order they are shown, with what was written by hand at the end. */
    fun answers(approval: Approval): List<List<String>> = approval.questions.mapIndexed { i, q ->
        q.choices.map { it.label }.filter { it in chosen[i].orEmpty() } + listOfNotNull(own[i]?.trim()?.takeIf { it.isNotEmpty() })
    }
}

/** A yes always goes; a question needs every one of its answers. */
fun Approval.ready(reply: Reply) = reply.answers(this).none { it.isEmpty() }

/** The groups of the list, what asks most of the user first. */
val ORDER = listOf(Status.NEEDS, Status.WORKING, Status.READY, Status.IDLE)
fun group(talks: List<Talk>, status: Status) = talks.filter { it.status == status }.sortedByDescending { it.at }.let { if (status == Status.IDLE) it.take(30) else it }

/** The one line that says how things are. */
fun headline(asks: Int, talks: List<Talk>): Say {
    val busy = talks.count { it.status == Status.WORKING }
    val done = talks.count { it.status == Status.READY }
    fun many(id: Int, n: Int) = Say(id, listOf(n), n)
    return when {
        asks > 0 -> many(R.plurals.headline_needs, asks)
        busy > 0 -> many(R.plurals.headline_busy, busy)
        done > 0 -> many(R.plurals.headline_ready, done)
        else -> Say(R.string.headline_calm)
    }
}

/** «ahora», «5 min», «3 h», and «dentro de 2 h» for what is to come. Seconds since 1970. */
fun relative(at: Long, now: Long): Say {
    val gap = abs(now - at)
    val past = at <= now
    return when {
        gap < 60 -> Say(R.string.now)
        gap < 3600 -> Say.of(if (past) R.string.ago_min else R.string.in_min, (gap / 60).toInt())
        gap < 86_400 -> Say.of(if (past) R.string.ago_h else R.string.in_h, (gap / 3600).toInt())
        else -> (gap / 86_400).toInt().let { Say(if (past) R.plurals.ago_days else R.plurals.in_days, listOf(it), it) }
    }
}

/** Big homes of public photos: what is asked of them is not seen by who wrote the address. The same list and rule as the
 *  computer's (`app/src/cards/frame.rs`). */
val KNOWN_PHOTOS = listOf("upload.wikimedia.org", "images.unsplash.com", "i.scdn.co", "mzstatic.com", "i.ytimg.com", "googleusercontent.com", "media-cdn.tripadvisor.com", "m.media-amazon.com", "cdn.shopify.com")
/** The site a photo comes from; null for what is never loaded. */
fun photoSite(url: String): String? {
    if (!url.startsWith("https://", ignoreCase = true)) return null
    val host = url.substring(8).takeWhile { it !in "/?#\\" }
    return host.lowercase().takeIf { it.isNotEmpty() && '@' !in it }
}
/** An address may carry out what the conversation knows, so a photo of any other site waits for a touch of the user. */
fun photoFree(url: String, allowed: Set<String> = emptySet()): Boolean {
    val site = photoSite(url) ?: return false
    return KNOWN_PHOTOS.any { site == it || site.endsWith(".$it") } || site in allowed
}

/** The message about to be answered, while the field is being written. */
data class Cite(val id: String, val author: String, val text: String)
/** A piece of a message, short and without the marks of Markdown. What is inside a fence says nothing when quoted. */
fun cut(text: String): String {
    var fenced = false
    val flat = text.lineSequence().filter { line -> if (line.startsWith("```")) { fenced = !fenced; false } else !fenced && !line.startsWith(">") }
        .joinToString(" ").replace("**", "").replace("`", "").replace(Regex("\\[([^\\]]*)]\\([^)]*\\)"), "$1")
        .replace(Regex("\\s+"), " ").trim { it in "#-* " }
    return if (flat.length > 70) flat.take(70).trimEnd() + "…" else flat
}

private val COMBINING = Regex("\\p{Mn}+")
/** Lowercase without accents, for search and window names. */
fun foldText(text: String): String =
    COMBINING.replace(java.text.Normalizer.normalize(text, java.text.Normalizer.Form.NFD), "").lowercase()

/** Every word of the query appears in at least one of the fields, ignoring case and accents. */
fun matchesQuery(query: String, vararg fields: String): Boolean {
    val words = foldText(query).trim().split(Regex("\\s+")).filter { it.isNotEmpty() }
    if (words.isEmpty()) return true
    val folded = fields.map(::foldText)
    return words.all { word -> folded.any { it.contains(word) } }
}

/** Length of a quota window in seconds; null when neither `minutes` nor its name tells. */
fun Usage.windowSeconds(): Double? {
    if (minutes > 0) return minutes * 60.0
    val words = foldText(span).trim()
    if (words.startsWith("semana") || words.startsWith("week")) return 7.0 * 86_400
    if (words.startsWith("dia") || words.startsWith("day")) return 86_400.0
    val parts = words.split(Regex("\\s+"))
    val count = parts.firstOrNull()?.toDoubleOrNull() ?: return null
    val unit = parts.getOrNull(1) ?: return null
    return when {
        unit.startsWith("h") -> count * 3600.0
        unit.startsWith("dia") || unit.startsWith("day") -> count * 86_400.0
        else -> null
    }
}

/** Fraction of quota left, clamped to 0..1. */
val Usage.left: Double get() = (1.0 - used).coerceIn(0.0, 1.0)

/** What would be left at `nowSec` if spent evenly across the window; null when unknown. */
fun Usage.even(nowSec: Long): Double? {
    val length = windowSeconds() ?: return null
    val reset = resets ?: return null
    return ((reset - nowSec) / length).coerceIn(0.0, 1.0)
}

/** A group of search results, newest first. */
data class Shelf(val title: Int, val talks: List<Talk>)

/** Groups matching talks by urgency and recency, as on iOS (`Shelf.swift`). */
fun shelves(talks: List<Talk>, query: String, nowMs: Long = System.currentTimeMillis()): List<Shelf> {
    val found = talks.filter { matchesQuery(query, it.title, it.project, it.line) }.sortedByDescending { it.at }
    if (found.isEmpty()) return emptyList()
    val cal = java.util.Calendar.getInstance().apply {
        timeInMillis = nowMs
        set(java.util.Calendar.HOUR_OF_DAY, 0)
        set(java.util.Calendar.MINUTE, 0)
        set(java.util.Calendar.SECOND, 0)
        set(java.util.Calendar.MILLISECOND, 0)
    }
    val today = cal.timeInMillis / 1000
    val yesterday = today - 86_400
    val week = today - 7 * 86_400
    val grouped = found.groupBy { talk ->
        when (talk.status) {
            Status.NEEDS -> R.string.status_needs
            Status.WORKING -> R.string.status_working
            Status.READY -> R.string.status_ready
            Status.IDLE -> when {
                talk.at >= today -> R.string.today
                talk.at >= yesterday -> R.string.yesterday
                talk.at >= week -> R.string.this_week
                else -> R.string.before_week
            }
        }
    }
    val order = listOf(
        R.string.status_needs, R.string.status_working, R.string.status_ready,
        R.string.today, R.string.yesterday, R.string.this_week, R.string.before_week,
    )
    return order.mapNotNull { key -> grouped[key]?.let { Shelf(key, it) } }
}

/** How the list goes, with the same four ways as on the computer. */
enum class Sorting(val key: String, val title: Int) {
    RECENT("recent", R.string.order_recent), DATE("date", R.string.order_date), STATUS("status", R.string.order_status), PROJECT("project", R.string.order_project);
    companion object { fun fromKey(key: String?) = entries.find { it.key == key } ?: RECENT }
}
/** A part of the list. A project goes by its own name, which is of no language. */
data class Part(val title: Int, val talks: List<Talk>, val project: String = "") { val key get() = if (project.isEmpty()) "part-$title" else "project-$project" }

/** The conversations in the parts of that order, the newest first in each. What is empty is left out. The rules are those of
 *  `app/src/sides/list.rs`: the days are of the calendar, so yesterday at night is yesterday though it was three hours ago. */
fun ordered(talks: List<Talk>, by: Sorting, nowMs: Long = System.currentTimeMillis(), zone: java.time.ZoneId = java.time.ZoneId.systemDefault()): List<Part> {
    // In each part, who waits goes first.
    val sorted = talks.sortedWith(compareByDescending<Talk> { it.status == Status.NEEDS }.thenByDescending { it.at })
    fun parts(vararg names: Int, place: (Talk) -> Int) = sorted.groupBy(place).let { all -> names.toList().mapIndexedNotNull { i, name -> all[i]?.let { Part(name, it) } } }
    return when (by) {
        Sorting.RECENT -> if (sorted.isEmpty()) emptyList() else listOf(Part(R.string.order_recent, sorted))
        Sorting.DATE -> {
            val today = java.time.Instant.ofEpochMilli(nowMs).atZone(zone).toLocalDate()
            fun start(days: Long) = today.minusDays(days).atStartOfDay(zone).toEpochSecond()
            val (now, yesterday, week) = Triple(start(0), start(1), start(6))
            parts(R.string.today, R.string.yesterday, R.string.part_week, R.string.part_older) { if (it.at >= now) 0 else if (it.at >= yesterday) 1 else if (it.at >= week) 2 else 3 }
        }
        Sorting.STATUS -> parts(R.string.part_needs, R.string.part_working, R.string.part_failed, R.string.part_unread, R.string.part_rest) {
            when (it.status) { Status.NEEDS -> 0; Status.WORKING -> 1; Status.READY, Status.IDLE -> if (it.failed) 2 else if (it.unread) 3 else 4 }
        }
        // The project that moved last goes first, and those of none at the end.
        Sorting.PROJECT -> sorted.groupBy { it.project }.let { all ->
            all.filterKeys { it.isNotEmpty() }.entries.sortedByDescending { (_, inside) -> inside.maxOf { it.at } }.map { (name, inside) -> Part(R.string.project_label, inside, name) } + listOfNotNull(all[""]?.let { Part(R.string.no_project, it) })
        }
    }
}

/** Short human form for token counts. */
fun shortTokens(n: Int): String = when {
    n < 1_000 -> "$n"
    n < 1_000_000 -> "${n / 1_000}k"
    else -> String.format(java.util.Locale.getDefault(), "%.1fM", n / 1_000_000.0)
}

/** A message sent from here that has not yet landed in the computer's list. */
data class PendingSent(
    val text: String,
    val reply: Quote? = null,
    val before: Set<String> = emptySet(),
    val atMs: Long = 0L,
) {
    /** True once the real copy from the computer arrives so it is never shown twice. */
    fun matches(item: Item): Boolean = item.mine && item.text == text && item.id !in before
    /** Or it was a question, and it is answered apart. */
    fun matches(quick: Quick): Boolean = quick.question == text.trim() && quick.id !in before
    fun landed(page: Page?): Boolean = page != null && (page.items.any(::matches) || page.quick.any(::matches))
}

/** Collapses a user prompt onto a compact preview for the prompt rail card. */
fun promptBrief(text: String, fallback: String): String {
    val flat = text.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }.joinToString(" ")
    return when {
        flat.isEmpty() -> fallback
        flat.length > 150 -> flat.take(149).trimEnd() + "…"
        else -> flat
    }
}

/** Visible slice of up to `seen` ticks on the prompt rail, centred around `active`. */
fun railWindow(count: Int, active: Int, seen: Int = 7): IntRange {
    if (count <= 0) return IntRange.EMPTY
    val shown = minOf(count, seen)
    val clamped = active.coerceIn(0, count - 1)
    val start = (clamped - seen / 2).coerceIn(0, (count - shown).coerceAtLeast(0))
    return start until (start + shown)
}

/** The word being typed up to `cursor` when it begins with '/' or '@'. */
data class ComposerToken(val kind: Char, val query: String, val start: Int, val end: Int)

/** Finds the active '/' skill or '@' mention token immediately before `cursor`. */
fun activeToken(text: String, cursor: Int): ComposerToken? {
    val end = cursor.coerceIn(0, text.length)
    var start = end
    while (start > 0 && !text[start - 1].isWhitespace()) start--
    if (start >= end) return null
    val first = text[start]
    if (first != '/' && first != '@') return null
    val rest = text.substring(start + 1, end)
    // A path is not a skill.
    if (first == '/' && rest.any { it == '/' || it == '#' || it == '@' }) return null
    return ComposerToken(first, rest, start, end)
}

/** How close `name` is to `query` (0 exact, 1 prefix/empty, 2 word-start, 3 contains, null no match). */
fun closeness(name: String, query: String): Int? {
    if (query.isEmpty()) return 1
    val n = foldText(name)
    val q = foldText(query)
    if (n == q) return 0
    if (n.startsWith(q)) return 1
    if (n.split('-', '_', ' ', ':').any { it.startsWith(q) }) return 2
    return if (n.contains(q)) 3 else null
}

/** Replaces `token` with `insert` + space. Skills chosen before stay. */
fun applySuggestion(text: String, token: ComposerToken, insert: String): Pair<String, Int> =
    text.substring(0, token.start) + insert + " " + text.substring(token.end) to token.start + insert.length + 1

private fun isMarkBoundary(text: String, index: Int): Boolean {
    if (index < 0 || index >= text.length) return true
    val ch = text[index]
    return ch.isWhitespace() || ch in ",.;:!?)" || ch == '('
}

/** Finds non-overlapping standalone ranges of known skill/mention marks in `text`. */
fun markRanges(text: String, marks: List<String>): List<IntRange> {
    if (text.isEmpty() || marks.isEmpty()) return emptyList()
    val found = mutableListOf<IntRange>()
    for (mark in marks.distinct().sortedByDescending { it.length }) {
        if (mark.length < 2) continue
        var from = 0
        while (from <= text.length - mark.length) {
            val idx = text.indexOf(mark, from)
            if (idx < 0) break
            val end = idx + mark.length
            if (isMarkBoundary(text, idx - 1) && isMarkBoundary(text, end)) {
                val range = idx until end
                if (found.none { it.first < range.last + 1 && range.first < it.last + 1 }) {
                    found += range
                }
            }
            from = end
        }
    }
    return found.sortedBy { it.first }
}

/** Finds the model taking over at user message `index` when a different model answers than before. */
fun handoffAfter(items: List<Item>, index: Int): Item? {
    if (index !in items.indices || !items[index].mine) return null
    val speaks: (Item) -> Boolean = { !it.mine && it.model.isNotEmpty() && it.agent.isEmpty() }
    val before = items.subList(0, index).lastOrNull(speaks) ?: return null
    val next = items.subList(index + 1, items.size).takeWhile { !it.mine }.firstOrNull(speaks) ?: return null
    return if (next.model == before.model) null else next
}

/** True when `address` is a Tailscale address (100.64.0.0/10 or `.ts.net`). */
fun isTailscale(address: String): Boolean {
    if (address.contains(".ts.net", ignoreCase = true)) return true
    val host = address.substringBefore(':')
    val parts = host.split('.').mapNotNull { it.toIntOrNull() }
    return parts.size == 4 && parts[0] == 100 && parts[1] in 64..127
}

/** True when `address` is a room of the user's own relay, as `link/src/relay.rs` writes it. */
fun isRelay(address: String): Boolean = address.startsWith("r-")

/** Signal bars (1..4) from round-trip latency in milliseconds, matching iOS `LineBadge`. */
fun signalBars(ms: Int): Int = when {
    ms < 60 -> 4
    ms < 150 -> 3
    ms < 400 -> 2
    else -> 1
}
