// Syntax-highlighted code and diff lines using the computer's own Rust highlighter (`crates/code`).
package pe.corx.bruh.ui

import android.util.LruCache
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import pe.corx.bruh.link.Wire

object Painted {
    private val cache = LruCache<String, AnnotatedString>(200)

    /** Returns syntax-highlighted [AnnotatedString] for a code block, cached by language, mode and text. */
    fun text(text: String, language: String, dark: Boolean, softInk: Color): AnnotatedString {
        if (language.isEmpty() || text.isEmpty()) return AnnotatedString(text)
        val key = "${if (dark) 'D' else 'L'}:$language\n$text"
        cache.get(key)?.let { return it }
        val spans = Wire.ink(text, language)
        val painted = paint(text, spans, dark = dark, softInk = softInk)
        cache.put(key, painted)
        return painted
    }

    /**
     * Builds an [AnnotatedString] from UTF-8 byte-offset spans `[start, end, lightHex, darkHex]` and an optional
     * inline changed-byte range `mark = [start, end]` tinted with `tint`.
     */
    fun paint(
        text: String,
        spans: List<IntArray>,
        dark: Boolean,
        softInk: Color,
        mark: List<Int> = emptyList(),
        tint: Color? = null,
    ): AnnotatedString {
        if (text.isEmpty()) return AnnotatedString("")
        if (spans.isEmpty() && (mark.size != 2 || tint == null)) return AnnotatedString(text)
        val bytes = text.toByteArray(Charsets.UTF_8)
        val total = bytes.size
        val edges = HashSet<Int>(spans.size * 2 + 4)
        edges.add(0)
        edges.add(total)
        for (span in spans) {
            if (span.size == 4) {
                if (span[0] in 0..total) edges.add(span[0])
                if (span[1] in 0..total) edges.add(span[1])
            }
        }
        val hasMark = mark.size == 2 && tint != null
        val markStart = if (hasMark) mark[0].coerceIn(0, total) else -1
        val markEnd = if (hasMark) mark[1].coerceIn(0, total) else -1
        if (hasMark && markStart < markEnd) {
            edges.add(markStart)
            edges.add(markEnd)
        }
        val cuts = edges.sorted()
        return buildAnnotatedString {
            var next = 0
            for (i in 0 until cuts.lastIndex) {
                val from = cuts[i]
                val to = cuts[i + 1]
                if (to <= from) continue
                val piece = String(bytes, from, to - from, Charsets.UTF_8)
                while (next < spans.size && (spans[next].size != 4 || spans[next][1] <= from)) next++
                var fg = Color.Unspecified
                if (next < spans.size && spans[next].size == 4 && spans[next][0] <= from && to <= spans[next][1]) {
                    val day = spans[next][2]
                    val night = spans[next][3]
                    fg = if (day < 0 || night < 0) softInk else Color((if (dark) night else day).toLong() or 0xFF000000L)
                }
                val bg = if (hasMark && tint != null && markStart <= from && to <= markEnd) tint.copy(alpha = 0.32f) else Color.Unspecified
                if (fg != Color.Unspecified || bg != Color.Unspecified) {
                    pushStyle(SpanStyle(color = fg, background = bg))
                    append(piece)
                    pop()
                } else {
                    append(piece)
                }
            }
        }
    }
}
