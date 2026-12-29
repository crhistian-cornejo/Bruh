// What can be done with a conversation or a project, and what is asked before doing it.
package pe.corx.bruh.ui

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.OpenInNew
import androidx.compose.material.icons.automirrored.rounded.Undo
import androidx.compose.material.icons.outlined.PushPin
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import pe.corx.bruh.R
import pe.corx.bruh.Store
import pe.corx.bruh.link.*

/** Putting one away asks nothing, unless something would be lost (`LEAVING`). */
enum class Deed { RENAME, ERASE, RISK, LEAVING }

/** One at work, or that waits for an answer, is stopped before it is put away. */
val Talk.closable get() = status != Status.WORKING && status != Status.NEEDS

/** Whether to do it, in the ink of the text, and what it takes with it. */
@Composable fun Sure(title: String, text: String, yes: String, close: () -> Unit, run: () -> Unit) = AlertDialog(
    onDismissRequest = close, containerColor = inks.card, titleContentColor = inks.ink, textContentColor = inks.soft,
    title = { Text(title) }, text = { Text(text) },
    confirmButton = { TextButton({ close(); run() }) { Text(yes, color = inks.rose, fontWeight = FontWeight.SemiBold) } },
    dismissButton = { TextButton(close) { Text(stringResource(R.string.cancel), color = inks.ink) } },
)

@Composable fun TalkDeeds(store: Store, talk: Talk, deed: Deed?, turn: (Deed?) -> Unit, gone: () -> Unit = {}) {
    val erase = { force: Boolean -> store.later { when (store.erase(talk.id, force)) { 0 -> gone(); null -> Unit; else -> turn(Deed.RISK) } }; Unit }
    val away = { store.later { if (store.putAway(talk.id, true) == 0) gone() }; Unit }
    when (deed) {
        null -> Unit
        Deed.RENAME -> {
            var name by remember { mutableStateOf(talk.title) }
            val focus = remember { FocusRequester() }
            LaunchedEffect(Unit) { focus.requestFocus() }
            AlertDialog(
                onDismissRequest = { turn(null) }, containerColor = inks.card, titleContentColor = inks.ink,
                title = { Text(stringResource(R.string.rename_talk)) },
                text = { OutlinedTextField(name, { name = it.take(200) }, Modifier.fillMaxWidth().focusRequester(focus), singleLine = true, keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences)) },
                confirmButton = {
                    val words = name.trim()
                    TextButton({ turn(null); if (words != talk.title) store.later { store.ask(Ask.Rename(talk.id, words)) } }, enabled = words.isNotEmpty()) { Text(stringResource(R.string.save_action)) }
                },
                dismissButton = { TextButton({ turn(null) }) { Text(stringResource(R.string.cancel), color = inks.ink) } },
            )
        }
        Deed.ERASE -> Sure(stringResource(R.string.erase_talk_sure), stringResource(R.string.erase_talk_text), stringResource(R.string.erase_talk), { turn(null) }) { erase(false) }
        Deed.RISK -> Sure(stringResource(R.string.unsaved_title), stringResource(R.string.unsaved_text), stringResource(R.string.erase_anyway), { turn(null) }) { erase(true) }
        Deed.LEAVING -> Sure(stringResource(R.string.unsaved_title), stringResource(R.string.archive_text), stringResource(R.string.archive_anyway), { turn(null) }, away)
    }
}

/** Puts it away at once; the question comes only when its copy has work that is nowhere else. */
fun archive(store: Store, talk: Talk, turn: (Deed?) -> Unit, gone: () -> Unit = {}) {
    store.later { when (store.putAway(talk.id, false)) { 0 -> gone(); null -> Unit; else -> turn(Deed.LEAVING) } }
}

/** One that was put away, touched or held. It cannot be read here until it is back. */
@Composable fun StoredActions(store: Store, stored: Stored, modifier: Modifier = Modifier, open: (String) -> Unit, row: @Composable (openMenu: () -> Unit) -> Unit) {
    var menu by remember { mutableStateOf(false) }
    var deed by remember { mutableStateOf<Deed?>(null) }
    val bring = { then: Boolean -> store.later { store.restore(stored)?.let { if (then) open(it) } }; Unit }
    val go = Line(stringResource(R.string.unarchive_open), Icons.AutoMirrored.Rounded.OpenInNew) { bring(true) }
    val back = Line(stringResource(R.string.unarchive), Icons.Rounded.Unarchive) { bring(false) }
    val erase = Line(stringResource(R.string.erase_talk), Icons.Rounded.DeleteOutline) { deed = Deed.ERASE }
    SwipeRow("stored/${stored.id}", emptyList(), listOf(SwipeAct(back.name, back.icon, run = back.run), SwipeAct(erase.name, erase.icon, true, erase.run)), modifier) {
        row { menu = true }
        Menu(menu, { menu = false }) { Lines(listOf(listOf(go, back), listOf(erase))) { menu = false } }
    }
    TalkDeeds(store, stored.talk, deed, { deed = it })
}

private class Line(val name: String, val icon: androidx.compose.ui.graphics.vector.ImageVector, val run: () -> Unit)
@Composable private fun Lines(groups: List<List<Line>>, close: () -> Unit) = groups.filter { it.isNotEmpty() }.let { full ->
    full.forEachIndexed { g, lines ->
        Group(g, full.size) { lines.forEachIndexed { i, one -> Choice(one.icon, one.name, MenuDefaults.itemShape(i, lines.size)) { close(); one.run() } } }
    }
}

/** The row of a conversation with everything that can be done with it: sliding it, or holding it. */
@Composable fun TalkActions(store: Store, talk: Talk, modifier: Modifier = Modifier, row: @Composable (openMenu: () -> Unit) -> Unit) {
    var menu by remember { mutableStateOf(false) }
    var deed by remember { mutableStateOf<Deed?>(null) }
    val pinned = talk.id in store.pins
    val pin = Line(stringResource(if (pinned) R.string.unpin_talk else R.string.pin_talk), if (pinned) Icons.Outlined.PushPin else Icons.Rounded.PushPin) { store.togglePin(talk.id) }
    val done = Line(stringResource(if (talk.done) R.string.back_to_active else R.string.mark_done), if (talk.done) Icons.AutoMirrored.Rounded.Undo else Icons.Rounded.Check) { store.close(talk) }
    val stop = Line(stringResource(R.string.stop), Icons.Rounded.Stop) { store.later { store.ask(Ask.Stop(talk.id)) } }
    val erase = Line(stringResource(R.string.erase_talk), Icons.Rounded.DeleteOutline) { deed = Deed.ERASE }
    val rename = Line(stringResource(R.string.rename_talk), Icons.Rounded.Edit) { deed = Deed.RENAME }
    val putAway = Line(stringResource(R.string.archive_talk), Icons.Rounded.Archive) { archive(store, talk, { deed = it }) }
    fun act(line: Line, strong: Boolean = false) = SwipeAct(line.name, line.icon, strong, line.run)
    val trailing = when {
        talk.status == Status.WORKING -> listOf(act(stop))
        store.orders && talk.closable -> listOf(act(done), act(erase, strong = true))
        else -> emptyList()
    }
    SwipeRow(talk.id, listOf(act(pin)), trailing, modifier) {
        row { menu = true }
        Menu(menu, { menu = false }) {
            Lines(listOf(
                buildList { add(pin); if (store.orders) { add(rename); if (talk.closable) add(done) }; if (talk.status == Status.WORKING) add(stop); if (store.stores && talk.closable) add(putAway) },
                if (store.orders && talk.closable) listOf(erase) else emptyList(),
            )) { menu = false }
        }
    }
    TalkDeeds(store, talk, deed, { deed = it })
}

/** The same for a project. Its folder is never touched, and the questions say so. */
@Composable fun ProjectActions(store: Store, project: Project, count: Int, new: () -> Unit, row: @Composable (openMenu: () -> Unit) -> Unit) {
    var menu by remember { mutableStateOf(false) }
    var letting by remember { mutableStateOf(false) }
    var erasing by remember { mutableStateOf(false) }
    var risky by remember { mutableIntStateOf(0) }
    val go = { erase: Boolean, force: Boolean -> store.later { risky = store.unlink(project, erase, force) ?: 0 }; Unit }
    val let = Line(stringResource(R.string.unlink_project), Icons.Rounded.LinkOff) { letting = true }
    val drop = Line(stringResource(R.string.erase_project), Icons.Rounded.DeleteOutline) { erasing = true }
    SwipeRow("project/${project.id}", emptyList(), if (store.orders) listOf(SwipeAct(let.name, let.icon, run = let.run), SwipeAct(drop.name, drop.icon, true, drop.run)) else emptyList()) {
        row { menu = true }
        Menu(menu, { menu = false }) {
            Lines(listOf(listOf(Line(stringResource(R.string.new_in_folder), Icons.Rounded.Add, new)), if (store.orders) listOf(let, drop) else emptyList())) { menu = false }
        }
    }
    if (letting) Sure(stringResource(R.string.unlink_sure, project.name), stringResource(R.string.unlink_text), let.name, { letting = false }) { go(false, false) }
    if (erasing) Sure(stringResource(R.string.erase_project_sure, project.name), pluralStringResource(R.plurals.erase_project_text, count, count), drop.name, { erasing = false }) { go(true, false) }
    if (risky > 0) Sure(stringResource(R.string.unsaved_title), pluralStringResource(R.plurals.unsaved_project_text, risky, risky), stringResource(R.string.erase_anyway), { risky = 0 }) { go(true, true) }
}
