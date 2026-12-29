// What is asked while a task works and answered at once, without touching the task.
package pe.corx.bruh.ui

import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.*
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import pe.corx.bruh.R
import pe.corx.bruh.Store
import pe.corx.bruh.link.Ask
import pe.corx.bruh.link.Quick

/** Who answered apart: a model, or the computer by itself from what it sees of the task. */
@Composable private fun Apart(quick: Quick, modifier: Modifier = Modifier) = Row(modifier, Arrangement.spacedBy(5.dp), Alignment.CenterVertically) {
    if (quick.client.isEmpty()) Icon(Icons.Rounded.Bolt, null, Modifier.size(14.dp), inks.soft) else ClientMark(quick.client, 13.dp)
    // Until it is known who, nobody is named.
    if (quick.client.isNotEmpty() || !quick.pending) Text(quick.model.ifEmpty { stringResource(R.string.quick_live) }, style = MaterialTheme.typography.labelMedium, color = inks.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
}

/** The question and its answer, under the work. */
@Composable fun QuickCard(store: Store, quick: Quick, talk: String, modifier: Modifier = Modifier) = Column(modifier, Arrangement.spacedBy(8.dp), Alignment.End) {
    val type = MaterialTheme.typography
    val asked = stringResource(R.string.quick_you, quick.question)
    Text(quick.question, Modifier.padding(start = 48.dp).clip(Round).background(inks.fill).semantics { contentDescription = asked }.padding(horizontal = 14.dp, vertical = 9.dp), style = type.bodyMedium)
    Card(padding = 14.dp, gap = 8.dp) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Apart(quick, Modifier.weight(1f, fill = false))
            Text(stringResource(R.string.quick_while), Modifier.clip(CircleShape).background(inks.fill).padding(horizontal = 8.dp, vertical = 3.dp), style = type.labelSmall, color = inks.soft, maxLines = 1)
        }
        if (quick.answer.isEmpty()) Text(stringResource(R.string.quick_answering), Modifier.shimmer(), style = type.bodyMedium, color = inks.soft)
        else SelectionContainer { Prose(quick.answer, writing = quick.pending) }
        if (store.stores && !quick.pending) {
            var passing by remember(quick.id) { mutableStateOf(false) }
            // Refused, it can be tried again; taken, the card leaves with the next word of the computer.
            TextButton({ passing = true; store.later { if (!store.ask(Ask.Promote(talk, quick.id))) passing = false } }, Modifier.offset(x = (-12).dp), enabled = !passing) {
                Icon(Icons.AutoMirrored.Rounded.Redo, null, Modifier.size(17.dp), inks.ink)
                Spacer(Modifier.width(6.dp))
                Text(stringResource(R.string.quick_pass), style = type.labelLarge, color = inks.ink)
            }
        }
    }
}

/** The same ones once the answer is done, folded into one line. */
@Composable fun QuickNotes(quick: List<Quick>) {
    var open by remember { mutableStateOf(false) }
    val reduced = LocalReduced.current
    val turn by animateFloatAsState(if (open) 90f else 0f, if (reduced) snap() else soft(), label = "quickOpen")
    val type = MaterialTheme.typography
    Column(Modifier.animateContentSize(if (reduced) snap() else soft())) {
        Row(Modifier.clip(Small).clickable(onClickLabel = stringResource(if (open) R.string.section_collapse else R.string.section_expand)) { open = !open }.heightIn(min = 40.dp).padding(end = 8.dp),
            Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
            Text(pluralStringResource(R.plurals.quick_count, quick.size, quick.size), Modifier.weight(1f, fill = false), style = type.labelMedium, color = inks.soft)
            Icon(Icons.Rounded.ChevronRight, null, Modifier.size(16.dp).rotate(turn), inks.soft)
        }
        if (open) quick.forEach { one ->
            Column(Modifier.padding(start = 2.dp, bottom = 12.dp), Arrangement.spacedBy(4.dp)) {
                Text(one.question, style = type.bodyMedium.copy(fontWeight = FontWeight.Medium))
                Apart(one)
                SelectionContainer { Prose(one.answer) }
            }
        }
    }
}

/** Under a message that waits: somebody already said it was heard. */
@Composable fun Heard(quick: Quick) = Row(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically) {
    if (quick.client.isEmpty()) Icon(Icons.Rounded.Bolt, null, Modifier.size(12.dp), inks.soft) else ClientMark(quick.client, 12.dp)
    val style = MaterialTheme.typography.labelSmall
    if (quick.answer.isEmpty()) Text(stringResource(R.string.quick_noting), Modifier.shimmer(), style = style, color = inks.soft)
    else Text(quick.answer, style = style, color = inks.soft, textAlign = TextAlign.End)
}
