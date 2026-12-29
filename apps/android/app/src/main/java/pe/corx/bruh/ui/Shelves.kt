// How the list of conversations goes and what it shows: its order, what the automations opened and what was put away.
package pe.corx.bruh.ui

import android.text.format.DateUtils
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.List
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import pe.corx.bruh.R
import pe.corx.bruh.Reach
import pe.corx.bruh.Store
import pe.corx.bruh.link.Automation
import pe.corx.bruh.link.Stored
import pe.corx.bruh.logic.Sorting
import pe.corx.bruh.logic.relative

/** What the list shows. */
enum class Shown(val title: Int, val icon: ImageVector) {
    ALL(R.string.filter_all, Icons.AutoMirrored.Rounded.List), AUTO(R.string.automations, Icons.Rounded.EventRepeat), ARCHIVED(R.string.archived_talks, Icons.Rounded.Archive)
}
private val Sorting.icon get() = when (this) {
    Sorting.RECENT -> Icons.Rounded.History; Sorting.DATE -> Icons.Rounded.CalendarToday; Sorting.STATUS -> Icons.Rounded.Pending; Sorting.PROJECT -> Icons.Rounded.Folder
}

/** The order, only by its sign, and what there is to look at. A computer without automations nor conversations put away shows none. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable fun ShelfBar(store: Store, shown: Shown, onShow: (Shown) -> Unit, modifier: Modifier = Modifier) {
    val haptic = LocalHapticFeedback.current
    var open by remember { mutableStateOf(false) }
    val some = Shown.entries.filter { it == Shown.ALL || it == Shown.AUTO && store.automates || it == Shown.ARCHIVED && store.stores }
    val sorting = stringResource(R.string.sort_talks)
    val sorted = stringResource(store.order.title)
    Row(modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        Box {
            Capsule(false, { open = true }, Modifier.semantics { contentDescription = sorting; stateDescription = sorted; role = Role.DropdownList }) { Icon(Icons.Rounded.SwapVert, null, Modifier.size(19.dp)) }
            Menu(open, { open = false }) {
                Group(0, 1) {
                    Sorting.entries.forEachIndexed { i, one ->
                        SelectableDropdownMenuItem(
                            selected = one == store.order,
                            onClick = { open = false; if (one != store.order) { haptic.performHapticFeedback(HapticFeedbackType.SegmentTick); store.arrange(one) } },
                            text = { Text(stringResource(one.title)) },
                            shapes = MenuDefaults.itemShape(i, Sorting.entries.size),
                            leadingIcon = { Icon(one.icon, null) },
                            selectedLeadingIcon = { Icon(Icons.Rounded.Check, stringResource(R.string.chosen)) },
                        )
                    }
                }
            }
        }
        if (some.size > 1) Row(Modifier.selectableGroup(), Arrangement.spacedBy(8.dp)) {
            some.forEach { one ->
                Capsule(one == shown, { if (one != shown) { haptic.performHapticFeedback(HapticFeedbackType.SegmentTick); onShow(one) } }, Modifier.semantics { role = Role.Tab }) {
                    Icon(one.icon, null, Modifier.size(17.dp))
                    Text(stringResource(one.title), style = MaterialTheme.typography.labelLarge, maxLines = 1)
                }
            }
        }
    }
}
@Composable private fun Capsule(chosen: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier, content: @Composable RowScope.() -> Unit) =
    Surface(chosen, onClick, modifier.heightIn(min = 40.dp), shape = CircleShape, color = if (chosen) inks.ink else inks.card, contentColor = if (chosen) inks.card else inks.ink,
        border = if (chosen) null else BorderStroke(1.dp, inks.line)) {
        Row(Modifier.padding(horizontal = 14.dp, vertical = 8.dp), Arrangement.spacedBy(7.dp, Alignment.CenterHorizontally), Alignment.CenterVertically, content)
    }

private val wide = Modifier.widthIn(max = 640.dp).fillMaxWidth()
/** A line that says something of the list. */
@Composable private fun Aside(text: String) = Text(text, wide.padding(horizontal = 16.dp, vertical = 10.dp), style = MaterialTheme.typography.bodyMedium, color = inks.soft)

/** What starts by itself. It is only looked at: it is made and changed on the computer. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
fun LazyListScope.automations(store: Store, open: Boolean, toggle: () -> Unit) {
    val all = store.room?.automations.orEmpty()
    if (all.isEmpty()) return
    item("autos-h") { FoldHeader(stringResource(R.string.scheduled), open, toggle, Modifier.widthIn(max = 640.dp), all.size) }
    if (!open) return
    itemsIndexed(all, key = { _, one -> "auto-${one.id}" }) { i, one ->
        Box(wide.animateItem().padding(bottom = ListItemDefaults.SegmentedGap)) { AutomationRow(store, one, i, all.size) }
    }
    item("autos-made") { Aside(stringResource(R.string.automations_made)) }
}
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable private fun AutomationRow(store: Store, one: Automation, i: Int, count: Int) {
    val faded = if (one.on) 1f else 0.45f
    val under = listOf(one.whenIt, one.agent, if (one.cloud) stringResource(R.string.in_cloud) else "").filter { it.isNotEmpty() }.joinToString(" · ")
    // It is not touched, so it is no button: the same row, with nothing to press.
    Surface(Modifier.fillMaxWidth().semantics(mergeDescendants = true) { }, shape = segment(i, count).shape, color = inks.card, contentColor = inks.ink) {
        Row(Modifier.padding(horizontal = 16.dp, vertical = 10.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            val agent = store.agents.find { it.name == one.agent }
            Box(Modifier.size(32.dp).alpha(faded), Alignment.Center) { if (agent != null) AgentHead(agent.colors, 30.dp) else Icon(Icons.Rounded.EventRepeat, null, Modifier.size(22.dp)) }
            Column(Modifier.weight(1f)) {
                Text(one.name, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(under, style = MaterialTheme.typography.bodySmall, color = inks.soft, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
            if (one.failed) FailedSign()
            val next = one.next
            val side = if (!one.on) stringResource(R.string.paused) else if (next != null) at(next) else ""
            if (side.isNotEmpty()) Text(side, Modifier.widthIn(max = 104.dp), style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"), color = inks.soft, textAlign = androidx.compose.ui.text.style.TextAlign.End)
        }
    }
}
/** «mañana, 9:00», in the words of the system. */
@Composable private fun at(seconds: Long): String =
    DateUtils.getRelativeDateTimeString(LocalContext.current, seconds * 1000, DateUtils.DAY_IN_MILLIS, DateUtils.WEEK_IN_MILLIS, 0).toString()

/** It ended badly, said with a sign and not with a colour. */
@Composable fun FailedSign() = Icon(Icons.Rounded.ErrorOutline, stringResource(R.string.part_failed), Modifier.size(18.dp), inks.ink)

/** The conversations put away, the last one first. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
fun LazyListScope.archived(store: Store, asked: Boolean, limit: Int, more: () -> Unit, open: (String) -> Unit) {
    val archive = store.archive
    if (archive == null) {
        // They are asked for, and the list of the computer does not carry them.
        item("stored-wait") {
            if (store.reach == Reach.Here && !asked) Box(wide.padding(vertical = 24.dp), Alignment.Center) { LoadingIndicator(color = inks.ink) }
            else Aside(stringResource(R.string.archive_waits))
        }
        return
    }
    if (archive.talks.isEmpty()) return item("stored-none") { Aside(stringResource(R.string.archive_empty)) }
    val seen = archive.talks.take(limit)
    itemsIndexed(seen, key = { _, one -> "stored-${one.id}" }) { i, one ->
        Box(wide.animateItem().padding(bottom = if (i == seen.lastIndex) 12.dp else ListItemDefaults.SegmentedGap)) { StoredRow(store, one, i, seen.size, open) }
    }
    if (archive.talks.size > limit) item("stored-more") { Box(wide.padding(bottom = 12.dp), Alignment.Center) { Pill(stringResource(R.string.show_more), more) } }
    else if (archive.more > 0) item("stored-rest") { Aside(stringResource(R.string.archive_more, archive.more)) }
}
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable private fun StoredRow(store: Store, one: Stored, i: Int, count: Int, open: (String) -> Unit) = StoredActions(store, one, open = open) { menu ->
    val under = listOf(one.project, one.line).filter { it.isNotEmpty() }.joinToString(" · ")
    SegmentedListItem(
        onClick = menu, shapes = segment(i, count), modifier = Modifier.fillMaxWidth().semantics(mergeDescendants = true) { }, onLongClick = menu, onLongClickLabel = stringResource(R.string.more_options), colors = rows(),
        leadingContent = { AgentFace(talkSeed(one.talk), 30.dp, Modifier.alpha(0.6f)) },
        supportingContent = if (under.isEmpty()) null else ({ Text(under, style = MaterialTheme.typography.bodySmall, color = inks.soft, maxLines = 1, overflow = TextOverflow.Ellipsis) }),
        trailingContent = { Text(relative(one.at, System.currentTimeMillis() / 1000).words(LocalResources.current), style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"), color = inks.faint) },
    ) { Text(one.title, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis) }
}
