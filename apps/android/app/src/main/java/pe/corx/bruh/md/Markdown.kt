// The text of an answer, read into blocks. No interface here, so it is tried on the JVM.
package pe.corx.bruh.md

import pe.corx.bruh.logic.Say
import java.net.URLDecoder
import org.commonmark.ext.autolink.AutolinkExtension
import org.commonmark.ext.gfm.strikethrough.Strikethrough
import org.commonmark.ext.gfm.strikethrough.StrikethroughExtension
import org.commonmark.ext.gfm.tables.*
import org.commonmark.ext.task.list.items.TaskListItemMarker
import org.commonmark.ext.task.list.items.TaskListItemsExtension
import org.commonmark.node.*
import org.commonmark.parser.Parser

/** Where something in a document is said. On the phone it only says where from. */
data class Cite(val label: String, val file: String, val page: Int?, val sheet: String?, val cell: String?)

data class Span(
    val text: String, val bold: Boolean = false, val italic: Boolean = false, val code: Boolean = false, val strike: Boolean = false,
    val link: String? = null, val cite: Cite? = null,
)

data class Entry(val blocks: List<Block>, val done: Boolean? = null)

sealed interface Block {
    data class Para(val spans: List<Span>) : Block
    data class Heading(val level: Int, val spans: List<Span>) : Block
    data class Items(val ordered: Boolean, val start: Int, val entries: List<Entry>) : Block
    data class Code(val lang: String, val text: String) : Block
    data class Quote(val blocks: List<Block>) : Block
    data class Table(val right: List<Boolean>, val head: List<List<Span>>, val rows: List<List<List<Span>>>) : Block
    data object Rule : Block
    data class Made(val value: Generated) : Block
    /** A block of interface still being written. */
    data class Pending(val kind: String) : Block
    /** A diagram in Mermaid: only its text, since who draws it is not here. */
    data class Mermaid(val source: String) : Block
    data class Broken(val kind: String, val why: Say, val source: String) : Block
}

private val extensions = listOf(TablesExtension.create(), StrikethroughExtension.create(), TaskListItemsExtension.create(), AutolinkExtension.create())
private val parser = Parser.builder().extensions(extensions).build()

/** LRU cache for finished answers so scrolling and recompositions never re-parse unchanged Markdown. */
private const val CACHE_LIMIT = 160
private val cacheLock = Any()
private val blockCache = object : LinkedHashMap<String, List<Block>>(CACHE_LIMIT, 0.75f, true) {
    override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, List<Block>>?): Boolean = size > CACHE_LIMIT
}

/** `writing`: the answer is still arriving, so an open block of interface is a gap and not a mistake. `picture` names one
 *  that has no words of its own. */
fun read(text: String, writing: Boolean = false, picture: String = "▤"): List<Block> = blocks(parser.parse(text).also { name(it, picture) }, writing)

/** Same as `read`, reusing parsed blocks from an LRU cache for finished messages (`writing == false`). */
fun readCached(text: String, writing: Boolean = false, picture: String = "▤"): List<Block> {
    // Live drafts change many times a second; keeping them would evict closed messages.
    if (writing) return read(text, writing = true, picture = picture)
    val key = "$picture\u0000$text"
    synchronized(cacheLock) { blockCache[key] }?.let { return it }
    val parsed = read(text, writing = false, picture = picture)
    synchronized(cacheLock) { blockCache[key] = parsed }
    return parsed
}

/** Visible for tests. */
internal fun clearMarkdownCache() {
    synchronized(cacheLock) { blockCache.clear() }
}

/** An empty picture gets its name before the reading, so that it does not have to be passed all the way down. */
private fun name(node: Node, picture: String) {
    if (node is Image && node.firstChild == null) node.appendChild(Text(picture))
    node.children().forEach { name(it, picture) }
}

private fun Node.children(): Sequence<Node> = generateSequence(firstChild) { it.next }

private fun blocks(node: Node, writing: Boolean): List<Block> = node.children().mapNotNull { block(it, writing) }.toList()

private fun block(node: Node, writing: Boolean): Block? = when (node) {
    is Paragraph -> Block.Para(spans(node))
    is Heading -> Block.Heading(node.level, spans(node))
    is BulletList -> Block.Items(false, 1, entries(node, writing))
    is OrderedList -> Block.Items(true, node.markerStartNumber ?: 1, entries(node, writing))
    is FencedCodeBlock -> fence(node, writing)
    is IndentedCodeBlock -> Block.Code("", node.literal.trimEnd('\n'))
    is BlockQuote -> Block.Quote(blocks(node, writing))
    is ThematicBreak -> Block.Rule
    is HtmlBlock -> Block.Code("html", node.literal.trimEnd('\n'))
    is TableBlock -> table(node)
    else -> null
}

private fun entries(list: Node, writing: Boolean) = list.children().map { item ->
    val mark = item.children().filterIsInstance<TaskListItemMarker>().firstOrNull()
    Entry(blocks(item, writing), mark?.isChecked)
}.toList()

private fun fence(node: FencedCodeBlock, writing: Boolean): Block {
    val kind = node.info.orEmpty().trim().substringBefore(' ').lowercase()
    val source = node.literal.trimEnd('\n')
    if (kind !in KINDS && kind != MERMAID) return Block.Code(kind, source)
    if (writing && node.closingFenceLength == null) return Block.Pending(kind)
    if (kind == MERMAID) return Block.Mermaid(source)
    return try { Block.Made(generated(kind, source)) } catch (why: Problem) { Block.Broken(kind, why.why, source) }
}

private fun table(node: TableBlock): Block {
    val rows = node.children().flatMap { it.children() }.filterIsInstance<TableRow>().map { row -> row.children().filterIsInstance<TableCell>().toList() }.toList()
    val head = rows.firstOrNull().orEmpty()
    return Block.Table(head.map { it.alignment == TableCell.Alignment.RIGHT }, head.map { spans(it) }, rows.drop(1).map { row -> row.map { spans(it) } })
}

private fun spans(node: Node, style: Span = Span("")): List<Span> = node.children().flatMap { child ->
    when (child) {
        is Text -> listOf(style.copy(text = child.literal))
        is Code -> listOf(style.copy(text = child.literal, code = true))
        // As in a chat: a new line is a new line.
        is SoftLineBreak, is HardLineBreak -> listOf(style.copy(text = "\n"))
        is StrongEmphasis -> spans(child, style.copy(bold = true))
        is Emphasis -> spans(child, style.copy(italic = true))
        is Strikethrough -> spans(child, style.copy(strike = true))
        is Link -> linked(child.destination, spans(child, style), style)
        // A picture in Markdown is never fetched: it stays a link to open by hand.
        is Image -> linked(child.destination, spans(child, style), style)
        is HtmlInline -> listOf(style.copy(text = child.literal))
        is TaskListItemMarker -> emptyList()
        else -> spans(child, style)
    }.asSequence()
}.toList()

private fun linked(to: String, words: List<Span>, style: Span): List<Span> {
    if (to.startsWith("file:", true)) {
        val cite = cite(words.joinToString("") { it.text }, to)
        return listOf(style.copy(text = cite.label, cite = cite))
    }
    val open = to.startsWith("https://", true) || to.startsWith("http://", true) || to.startsWith("mailto:", true)
    return if (open) words.map { it.copy(link = to) } else words
}

private fun decode(text: String) = runCatching { URLDecoder.decode(text.replace("+", "%2B"), "UTF-8") }.getOrDefault(text)

fun cite(label: String, to: String): Cite {
    val path = to.substringAfter(':').trimStart('/').substringBefore('#')
    val marks = to.substringAfter('#', "").split('&').mapNotNull { it.split('=', limit = 2).takeIf { p -> p.size == 2 }?.let { p -> p[0] to decode(p[1]) } }.toMap()
    val file = decode(path).substringAfterLast('/')
    return Cite(label.ifBlank { file }, file, marks["page"]?.toIntOrNull(), marks["sheet"], marks["cell"])
}

/** The same answer in plain words, for copying. */
fun plain(spans: List<Span>) = spans.joinToString("") { it.text }
