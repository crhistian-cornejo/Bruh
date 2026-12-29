// An answer, drawn: Markdown and the blocks the model asks for.
package pe.corx.bruh.ui

import pe.corx.bruh.R
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.platform.LocalResources
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import pe.corx.bruh.logic.*
import pe.corx.bruh.md.*

/** Where a passing word is said, such as where a citation comes from. */
val LocalSay = staticCompositionLocalOf<(String) -> Unit> { {} }

@Composable fun Prose(text: String, writing: Boolean = false, modifier: Modifier = Modifier) {
    val picture = stringResource(R.string.image)
    val blocks = remember(text, writing, picture) { readCached(text, writing, picture) }
    Column(modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp)) {
        blocks.forEachIndexed { i, block ->
            val arriving = writing && i == blocks.lastIndex
            key(i) { One(block, arriving = arriving) }
        }
    }
}

@Composable private fun One(block: Block, arriving: Boolean = false) {
    when (block) {
        is Block.Para -> Words(block.spans, arriving = arriving)
        is Block.Heading -> Words(block.spans, Modifier.semantics { heading() }.padding(top = 4.dp), if (block.level <= 2) MaterialTheme.typography.titleLarge else MaterialTheme.typography.titleMedium, arriving = arriving)
        is Block.Items -> Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
            block.entries.forEachIndexed { i, entry ->
                val state = entry.done?.let { stringResource(if (it) R.string.done else R.string.pending) }
                Row(Modifier.semantics(mergeDescendants = true) { state?.let { stateDescription = it } }) {
                    Box(Modifier.widthIn(min = 24.dp).padding(end = 6.dp)) {
                        if (entry.done != null) Icon(if (entry.done) Icons.Rounded.CheckBox else Icons.Rounded.CheckBoxOutlineBlank, null, Modifier.size(19.dp), inks.ink)
                        else Text(if (block.ordered) "${block.start + i}." else "•", style = MaterialTheme.typography.bodyLarge.copy(fontFeatureSettings = "tnum"), color = inks.soft)
                    }
                    Column(Modifier.weight(1f), Arrangement.spacedBy(5.dp)) {
                        entry.blocks.forEachIndexed { j, inner ->
                            One(inner, arriving = arriving && i == block.entries.lastIndex && j == entry.blocks.lastIndex)
                        }
                    }
                }
            }
        }
        is Block.Code -> Mono(block.text, block.lang)
        is Block.Quote -> Row(Modifier.height(IntrinsicSize.Min)) {
            Box(Modifier.width(3.dp).fillMaxHeight().background(inks.line))
            Column(Modifier.padding(start = 12.dp), Arrangement.spacedBy(8.dp)) {
                block.blocks.forEachIndexed { j, inner -> One(inner, arriving = arriving && j == block.blocks.lastIndex) }
            }
        }
        is Block.Table -> Grid(block)
        Block.Rule -> HorizontalDivider()
        is Block.Made -> Made(block.value)
        is Block.Mermaid -> DiagramCard(block.source)
        is Block.Pending -> Gap(block.kind)
        is Block.Broken -> Card(padding = 12.dp, gap = 8.dp) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Icon(Icons.Rounded.ErrorOutline, null, Modifier.size(18.dp), inks.ink)
                Text(stringResource(R.string.no_draw, block.why.words(LocalResources.current)), style = MaterialTheme.typography.labelMedium)
            }
            Mono(block.source.take(4_000), block.kind)
        }
    }
}

@Composable fun Words(spans: List<Span>, modifier: Modifier = Modifier, style: TextStyle = MaterialTheme.typography.bodyLarge, align: TextAlign? = null, arriving: Boolean = false) {
    val c = inks
    val say = LocalSay.current
    val resources = LocalResources.current
    val text = remember(spans, c, resources) {
        buildAnnotatedString {
            for (span in spans) {
                val look = SpanStyle(
                    fontWeight = if (span.bold) FontWeight.SemiBold else null, fontStyle = if (span.italic) FontStyle.Italic else null,
                    fontFamily = if (span.code) FontFamily.Monospace else null, background = if (span.code) c.fill else androidx.compose.ui.graphics.Color.Unspecified,
                    textDecoration = if (span.strike) TextDecoration.LineThrough else null,
                )
                val cite = span.cite
                when {
                    cite != null -> {
                        val where = listOfNotNull(cite.file, cite.page?.let { resources.getString(R.string.page, it) }, cite.sheet?.let { resources.getString(R.string.sheet, it) },
                            cite.cell?.let { resources.getString(R.string.cell, it) }).joinToString(resources.getString(R.string.list_separator))
                        val chip = TextLinkStyles(SpanStyle(background = c.ink.copy(alpha = 0.10f), fontWeight = FontWeight.Medium, fontSize = style.fontSize * 0.85f))
                        withLink(LinkAnnotation.Clickable("cite", chip) { say(resources.getString(R.string.from_where, where)) }) { append("\u00a0▤ ${span.text.replace(' ', '\u00a0')}\u00a0") }
                    }
                    span.link != null -> withLink(LinkAnnotation.Url(span.link, TextLinkStyles(SpanStyle(textDecoration = TextDecoration.Underline)))) { withStyle(look) { append(span.text) } }
                    else -> withStyle(look) { append(span.text) }
                }
            }
        }
    }
    if (arriving) ArrivingAnnotatedText(text, modifier, style = style, align = align)
    else Text(text, modifier, style = style, textAlign = align)
}

/** Columns as wide as their widest cell, rows as tall as their tallest; wider than the screen, it moves sideways. With enough
 *  rows, touching the name of a column puts the table in its order. */
@Composable private fun Grid(table: Block.Table) {
    val columns = table.head.size.coerceAtLeast(1)
    val (head, cells) = remember(table) { table.head.map { plain(it) } to table.rows.map { row -> row.map { plain(it).trim() } } }
    var order by remember(table.head) { mutableStateOf<Order?>(null) }
    val meters = remember(table) { marks(head, cells) }
    val right = remember(table) { figures(head, cells).mapIndexed { i, it -> it || table.right.getOrElse(i) { false } } }
    val rows = remember(table, order) { ordered(cells, order) }
    val sorts = table.rows.size >= SORTED
    val haptic = LocalHapticFeedback.current
    Box(Modifier.clip(Small).background(inks.fill).horizontalScroll(rememberScrollState())) {
        val line = inks.line
        Layout({
            for (col in 0 until columns) {
                val now = order?.takeIf { it.column == col }
                val said = now?.let { stringResource(if (it.down) R.string.sorted_down else R.string.sorted_up) }
                val touch = if (sorts) Modifier.clickable(onClickLabel = stringResource(R.string.sort_by)) { order = turned(order, col); haptic.performHapticFeedback(HapticFeedbackType.SegmentTick) }.semantics { said?.let { stateDescription = it } } else Modifier
                Row(Modifier.drawLineUnder(line).then(touch).heightIn(min = if (sorts) 44.dp else 0.dp).padding(horizontal = 12.dp, vertical = 8.dp),
                    if (right.getOrElse(col) { false }) Arrangement.End else Arrangement.Start, Alignment.CenterVertically) {
                    Words(table.head.getOrElse(col) { emptyList() }, Modifier.weight(1f, false), MaterialTheme.typography.labelMedium)
                    // Its room is always there, so that putting it in order moves no column.
                    if (sorts) Box(Modifier.padding(start = 3.dp).size(14.dp)) { now?.let { Icon(if (it.down) Icons.Rounded.ArrowDownward else Icons.Rounded.ArrowUpward, null, Modifier.fillMaxSize(), inks.ink) } }
                }
            }
            rows.forEach { r ->
                for (col in 0 until columns) Box(Modifier.drawLineUnder(line).padding(horizontal = 12.dp, vertical = 8.dp)) {
                    val part = if (meters.getOrElse(col) { false }) score(cells[r].getOrElse(col) { "" }) else null
                    if (part != null) Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Meter(part)
                        Text(cells[r][col], style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"), softWrap = false)
                    } else Words(table.rows[r].getOrElse(col) { emptyList() }, Modifier.fillMaxWidth(), if (right.getOrElse(col) { false }) MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum") else MaterialTheme.typography.bodySmall,
                        align = if (right.getOrElse(col) { false }) TextAlign.End else null)
                }
            }
        }) { all, _ ->
            val lines = rows.size + 1
            val wide = IntArray(columns) { col -> (0 until lines).maxOf { r -> minOf(all[r * columns + col].maxIntrinsicWidth(Constraints.Infinity), 240.dp.roundToPx()) } }
            val tall = IntArray(lines) { r -> (0 until columns).maxOf { col -> all[r * columns + col].minIntrinsicHeight(wide[col]) } }
            val placed = all.mapIndexed { i, cell -> cell.measure(Constraints.fixed(wide[i % columns], tall[i / columns])) }
            layout(wide.sum(), tall.sum()) {
                var y = 0
                for (r in 0 until lines) {
                    var x = 0
                    for (col in 0 until columns) { placed[r * columns + col].place(x, y); x += wide[col] }
                    y += tall[r]
                }
            }
        }
    }
}

/** Ten small steps, coloured by how high the mark is; the figure beside says the same. */
@Composable private fun Meter(part: Float) {
    val dark = LocalDark.current
    val ink = androidx.compose.ui.graphics.Color(if (part < 0.4f) (if (dark) 0xFFFF453A else 0xFFFF3B30) else if (part < 0.7f) (if (dark) 0xFFFF9F0A else 0xFFFF9500) else (if (dark) 0xFF30D158 else 0xFF28CD41))
    val off = inks.line
    Canvas(Modifier.size(width = 48.dp, height = 11.dp)) {
        val step = size.width / 10
        for (i in 0 until 10) drawRoundRect(if (i < steps(part)) ink else off, Offset(i * step, 0f), Size(step - 2.dp.toPx(), size.height), CornerRadius(1.dp.toPx()))
    }
}

private fun Modifier.drawLineUnder(color: androidx.compose.ui.graphics.Color) =
    drawBehind { drawLine(color, Offset(0f, size.height), Offset(size.width, size.height), 1.dp.toPx()) }

/** A block still arriving: its place, with a soft light going over it. */
@Composable private fun Gap(kind: String) {
    val drawing = stringResource(when (kind) { "chart" -> R.string.drawing_chart; "places" -> R.string.drawing_map; "cards" -> R.string.drawing_cards
        "timeline" -> R.string.drawing_timeline; "weather" -> R.string.drawing_weather; MERMAID -> R.string.drawing_diagram; else -> R.string.drawing_question })
    val at = if (LocalReduced.current) remember { mutableFloatStateOf(0.5f) }
        else rememberInfiniteTransition("gap").animateFloat(0f, 1f, infiniteRepeatable(tween(1400, easing = LinearEasing)), "light")
    val c = inks
    Box(
        Modifier.fillMaxWidth().height(140.dp).clip(Round).background(c.card)
            .drawBehind {
                val x = (at.value * 2f - 0.5f) * size.width
                drawRect(Brush.linearGradient(listOf(c.ink.copy(0.03f), c.ink.copy(0.10f), c.ink.copy(0.03f)), Offset(x - size.width / 3, 0f), Offset(x + size.width / 3, size.height)))
            }
            .semantics { contentDescription = drawing },
        Alignment.Center,
    ) { Text("$drawing…", style = MaterialTheme.typography.labelMedium, color = c.soft) }
}
