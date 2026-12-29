// The ```mermaid block: the Rust of the link says where each box and line goes, and here they are painted. As
// app/src/cards/diagram.rs. What it cannot draw stays as its code.
package pe.corx.bruh.ui

import android.util.LruCache
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.MenuItemShapes
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import pe.corx.bruh.R
import pe.corx.bruh.link.Drawing
import pe.corx.bruh.link.Wire
import pe.corx.bruh.md.MERMAID

/** The letters the boxes were made for, and how tall each line is. */
private const val LETTER = 12.5f
private const val LINE = 16f
private const val SMALL = 11f
/** Smaller than this its words are not read: from there on it is moved sideways. */
private const val LEAST = 0.8f

/** The ones already laid out, by their text; one that cannot be drawn is remembered too. */
private val made = LruCache<String, Array<Drawing?>>(32)
private fun drawn(source: String) = (made.get(source) ?: arrayOf(Wire.diagram(source)).also { made.put(source, it) })[0]

@Composable fun DiagramCard(source: String) {
    val drawing = remember(source) { drawn(source) } ?: return Mono(source, MERMAID)
    var coded by rememberSaveable { mutableStateOf(false) }
    val measure = rememberTextMeasurer(64)
    val look = look()
    val style = MaterialTheme.typography.labelSmall
    val said = stringResource(R.string.spoken_diagram, drawing.nodes.joinToString("; ") { it.lines.joinToString(" ") })
    val context = LocalContext.current
    val say = LocalSay.current
    val copied = stringResource(R.string.copied)
    val shoot = shooter(drawing.title ?: stringResource(R.string.diagram))
    Card(padding = 14.dp, gap = 8.dp) {
        Row(verticalAlignment = Alignment.Top) {
            Text(drawing.title.orEmpty(), Modifier.weight(1f), style = MaterialTheme.typography.titleSmall)
            More(stringResource(R.string.diagram_options)) { close ->
                val items = buildList<@Composable (MenuItemShapes) -> Unit> {
                    add { Choice(if (coded) Icons.Rounded.AccountTree else Icons.Rounded.Code, stringResource(if (coded) R.string.see_diagram else R.string.see_code), it) { close(); coded = !coded } }
                    add { Choice(Icons.Rounded.ContentCopy, stringResource(R.string.copy_code), it) { close(); copy(context, source); say(copied) } }
                    shots { share -> close(); val page = page(drawing, look); if (share) shoot.share(page) else shoot.save(page) }.forEach(::add)
                }
                items.forEachIndexed { i, item -> item(MenuDefaults.itemShape(i, items.size)) }
            }
        }
        if (coded) Mono(source, MERMAID) else BoxWithConstraints(Modifier.fillMaxWidth()) {
            val room = maxWidth
            val k = (room.value / drawing.width).coerceIn(LEAST, 1f)
            Box(Modifier.horizontalScroll(rememberScrollState())) {
                Box(Modifier.width(maxOf(room, (drawing.width * k).dp)), Alignment.Center) {
                    Canvas(Modifier.size((drawing.width * k).dp, (drawing.height * k).dp).semantics { contentDescription = said }) { Sheet(this, measure, look, style).diagram(drawing, Offset.Zero, k) }
                }
            }
        }
    }
}

/** All of it at its size. */
private fun page(d: Drawing, look: Look): Page {
    val top = if (d.title != null) 52f else 24f
    return Page(d.width + 48, look, { px(d.height + top + 24) }) {
        d.title?.let { write(it, px(24f), px(18f), size = 15f, weight = FontWeight.SemiBold, ink = look.ink, most = px(d.width)) }
        diagram(d, Offset(px(24f), px(top)), 1f)
    }
}

private fun Sheet.diagram(d: Drawing, from: Offset, k: Float) {
    fun at(x: Float, y: Float) = Offset(from.x + px(x * k), from.y + px(y * k))
    fun box(x: Float, y: Float, w: Float, h: Float, ink: Color, round: Float) { val a = at(x, y); val b = at(x + w, y + h); slab(a.x, a.y, b.x, b.y, ink, round * k) }
    /** With a border, one box over another: a whole colour each, so no line shows through. */
    fun framed(x: Float, y: Float, w: Float, h: Float, fill: Color, edge: Color, round: Float) { box(x, y, w, h, edge, round); val e = 1f / k; box(x + e, y + e, w - e * 2, h - e * 2, fill, round - e) }
    /** Centred on the height of its line, whatever the font gives it. */
    fun say(text: String, x: Float, y: Float, line: Float, side: Float, size: Float, weight: FontWeight, ink: Color) {
        val p = at(x, y)
        write(text, p.x, p.y + (px(line * k) - words(text, size * k, weight, fixed = true).size.height) / 2, side, size * k, weight, ink, fixed = true)
    }
    d.groups.forEach { g ->
        framed(g.x, g.y, g.w, g.h, look.over(0.035f), look.over(0.16f), 8f)
        say(g.title, g.x + 10, g.y + 5, 14f, 0f, SMALL, FontWeight.Medium, look.soft)
    }
    d.edges.forEach { e ->
        val points = e.points.filter { it.size == 2 }.map { at(it[0], it[1]) }
        if (points.size < 2) return@forEach
        val path = Path().apply { moveTo(points[0].x, points[0].y) }
        var next = points[1]; var before = points[points.lastIndex - 1]
        if (e.curved) {
            // It leaves and comes in along the way of the diagram.
            val a = points.first(); val z = points.last()
            val down = abs(z.y - a.y) >= abs(z.x - a.x) * 0.35f && points.zipWithNext().all { (p, q) -> (q.y - p.y) * (z.y - a.y) > 0 }
            points.zipWithNext().forEachIndexed { i, (p, q) ->
                val half = if (down) Offset(0f, (q.y - p.y) / 2) else Offset((q.x - p.x) / 2, 0f)
                val one = p + half; val two = q - half
                if (i == 0) next = one
                before = two
                path.cubicTo(one.x, one.y, two.x, two.y, q.x, q.y)
            }
        } else points.drop(1).forEach { path.lineTo(it.x, it.y) }
        // The lines of life of a conversation stay behind what is said.
        val quiet = e.dashed && e.end == "none" && e.label.isEmpty()
        stroke(path, (if (e.thick) 2.4f else 1.3f) * k.coerceAtLeast(0.8f), look.over(if (quiet) 0.22f else 0.55f), if (e.dashed) 4 * k else null)
        tip(e.end, before, points.last(), k); tip(e.start, next, points.first(), k)
    }
    d.nodes.forEach { n ->
        val x = n.x; val y = n.y; val w = n.w; val h = n.h
        val note = n.shape == "note"
        val fill = look.over(if (note) 0.12f else 0.07f); val edge = look.over(0.38f)
        fun shape(vararg all: Float) {
            val path = Path()
            for (i in all.indices step 2) at(all[i], all[i + 1]).let { if (i == 0) path.moveTo(it.x, it.y) else path.lineTo(it.x, it.y) }
            path.close(); scope.drawPath(path, fill); stroke(path, 1f, edge)
        }
        when (n.shape) {
            "diamond" -> shape(x + w / 2, y, x + w, y + h / 2, x + w / 2, y + h, x, y + h / 2)
            "hexagon" -> shape(x + 14, y, x + w - 14, y, x + w, y + h / 2, x + w - 14, y + h, x + 14, y + h, x, y + h / 2)
            "slant" -> shape(x + 14, y, x + w, y, x + w - 14, y + h, x, y + h)
            "store" -> {
                // A drum: its lid is seen from above.
                val lid = 7f
                fun Path.bend(to: Offset, by: Offset) = quadraticTo(by.x, by.y, to.x, to.y)
                fun Path.go(to: Offset) = moveTo(to.x, to.y)
                val drum = Path().apply {
                    go(at(x, y + lid)); bend(at(x + w / 2, y), at(x + w * 0.1f, y)); bend(at(x + w, y + lid), at(x + w * 0.9f, y))
                    at(x + w, y + h - lid).let { lineTo(it.x, it.y) }
                    bend(at(x + w / 2, y + h), at(x + w * 0.9f, y + h)); bend(at(x, y + h - lid), at(x + w * 0.1f, y + h)); close()
                }
                scope.drawPath(drum, fill); stroke(drum, 1f, edge)
                stroke(Path().apply { go(at(x, y + lid)); bend(at(x + w / 2, y + lid * 2), at(x + w * 0.1f, y + lid * 2)); bend(at(x + w, y + lid), at(x + w * 0.9f, y + lid * 2)) }, 1f, edge)
            }
            "note" -> box(x, y, w, h, fill, 4f)
            else -> framed(x, y, w, h, fill, edge, when (n.shape) { "pill", "circle" -> h / 2; "round" -> 12f; else -> 7f })
        }
        val (letter, line) = if (note) SMALL to 14f else LETTER to LINE
        val top = y + (h - n.lines.size * line) / 2 + if (n.shape == "store") 4 else 0
        n.lines.forEachIndexed { i, t -> say(t, x + w / 2, top + i * line, line, 0.5f, letter, if (note) FontWeight.Normal else FontWeight.Medium, look.ink) }
    }
    // Last, so that no line crosses the words of another.
    d.edges.filter { it.label.isNotEmpty() && it.at.size == 2 }.forEach { e ->
        val wide = e.label.maxOf { words(it, SMALL * k, fixed = true).size.width } + px(6f)
        val tall = e.label.size * 14f
        val c = at(e.at[0], e.at[1])
        if (e.curved) slab(c.x - wide / 2, c.y - px(tall * k / 2), c.x + wide / 2, c.y + px(tall * k / 2), look.paper, 3f)
        e.label.forEachIndexed { i, t -> say(t, e.at[0], e.at[1] - tall / 2 + i * 14, 14f, 0.5f, SMALL, FontWeight.Normal, look.soft) }
    }
}

/** The end of a line, looking where it goes. */
private fun Sheet.tip(kind: String, from: Offset, to: Offset, k: Float) {
    val way = to - from
    val long = way.getDistance()
    if (kind == "none" || long < 0.01f) return
    val u = way / long
    fun at(back: Float, side: Float) = Offset(to.x - px((u.x * back + u.y * side) * k), to.y - px((u.y * back - u.x * side) * k))
    val ink = look.over(0.75f)
    val path = Path()
    fun go(p: Offset) = path.moveTo(p.x, p.y)
    fun line(p: Offset) = path.lineTo(p.x, p.y)
    when (kind) {
        "arrow" -> { go(to); line(at(8f, 4f)); line(at(8f, -4f)); path.close(); scope.drawPath(path, ink) }
        "open" -> { go(at(8f, 4.5f)); line(to); line(at(8f, -4.5f)); stroke(path, 1.3f, ink) }
        "cross" -> { go(at(10f, 4f)); line(at(2f, -4f)); go(at(10f, -4f)); line(at(2f, 4f)); stroke(path, 1.5f, ink) }
        "dot" -> disc(at(4f, 0f), 4 * k, ink)
    }
}
