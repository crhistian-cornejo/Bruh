// The pieces every screen uses.
package pe.corx.bruh.ui

import pe.corx.bruh.R
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.res.pluralStringResource
import android.content.ClipData
import android.content.ClipboardManager
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import pe.corx.bruh.Reach
import pe.corx.bruh.Store
import pe.corx.bruh.link.Changes
import pe.corx.bruh.link.Status

val Round = RoundedCornerShape(22.dp)
val Small = RoundedCornerShape(14.dp)

/** The box of a card or a group of rows. */
@Composable fun Card(modifier: Modifier = Modifier, padding: Dp = 16.dp, gap: Dp = 12.dp, content: @Composable ColumnScope.() -> Unit) =
    Column(modifier.fillMaxWidth().clip(Round).background(inks.card).padding(padding), Arrangement.spacedBy(gap), content = content)

@Composable fun Heading(text: String, modifier: Modifier = Modifier) =
    Text(text, modifier.padding(start = 16.dp).semantics { heading() }, style = MaterialTheme.typography.labelMedium, color = inks.soft)

/** Full of ink for what one came to do, and only its edge for the other. Its corners give under the finger and come back. */
@Composable fun Pill(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, filled: Boolean = false, enabled: Boolean = true, icon: ImageVector? = null,
    touch: MutableInteractionSource? = null) {
    val words: @Composable RowScope.() -> Unit = {
        if (icon != null) { Icon(icon, null, Modifier.size(ButtonDefaults.IconSize)); Spacer(Modifier.width(ButtonDefaults.IconSpacing)) }
        Text(text, style = MaterialTheme.typography.labelLarge, textAlign = TextAlign.Center)
    }
    val tall = modifier.heightIn(min = 48.dp)
    val padding = PaddingValues(horizontal = 18.dp, vertical = 8.dp)
    if (filled) Button(onClick, ButtonDefaults.shapes(), tall, enabled, contentPadding = padding, interactionSource = touch, content = words)
    else OutlinedButton(onClick, ButtonDefaults.shapes(), tall, enabled, border = BorderStroke(1.dp, inks.ink.copy(alpha = if (enabled) 0.24f else 0.12f)),
        colors = ButtonDefaults.outlinedButtonColors(contentColor = inks.ink), contentPadding = padding, interactionSource = touch, content = words)
}

/** A round button with only a sign, never smaller than a finger. */
@Composable fun Round(icon: ImageVector, name: String, onClick: () -> Unit, modifier: Modifier = Modifier, filled: Boolean = false, enabled: Boolean = true) {
    val sign = @Composable { Icon(icon, name, Modifier.size(22.dp)) }
    if (filled) FilledIconButton(onClick, IconButtonDefaults.shapes(), modifier, enabled, content = sign)
    else IconButton(onClick, IconButtonDefaults.shapes(), modifier, enabled, colors = IconButtonDefaults.iconButtonColors(contentColor = inks.ink), content = sign)
}

/** Waiting: Material's shape that turns into the next one. With the system's animations off it is a still shape. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable fun Loading(modifier: Modifier = Modifier) =
    if (LocalReduced.current) LoadingIndicator({ 1f }, modifier, inks.ink) else LoadingIndicator(modifier, inks.ink)

/** A row of a group that reads as one thing: the ends round, the corners inside small, and it rounds under the finger. */
@Composable fun segment(i: Int, count: Int) = ListItemDefaults.segmentedShapes(i, count)

/** The rows of a group are the white of a card, and the chosen one a grey of the ink. */
@Composable fun rows(container: Color = inks.card, chosen: Color = inks.ink.copy(alpha = 0.09f).compositeOver(inks.card)): ListItemColors {
    val ink = inks.ink
    return ListItemDefaults.segmentedColors(containerColor = container, contentColor = ink, leadingContentColor = ink, trailingContentColor = inks.soft, supportingContentColor = inks.soft,
        selectedContainerColor = chosen, selectedContentColor = ink, selectedLeadingContentColor = ink, selectedTrailingContentColor = inks.soft, selectedSupportingContentColor = inks.soft)
}

/** A menu in groups, which scrolls when the list is longer than the screen. */
@Composable fun Menu(open: Boolean, close: () -> Unit, content: @Composable ColumnScope.() -> Unit) =
    DropdownMenuPopup(open, close, Modifier.widthIn(max = 340.dp).verticalScroll(rememberScrollState()), content = content)

@Composable fun Group(index: Int, count: Int, content: @Composable ColumnScope.() -> Unit) {
    if (index > 0) Spacer(Modifier.height(MenuDefaults.GroupSpacing))
    DropdownMenuGroup(MenuDefaults.groupShape(index, count), content = content)
}

/** How a task is, in a small sign: a matrix that shines, a hand, a tick. */
@Composable fun StatusSign(status: Status, modifier: Modifier = Modifier) {
    val box = modifier.size(20.dp).clearAndSetSemantics { }
    val ink = inks.ink
    when (status) {
        Status.WORKING -> {
            Matrix(box.padding(1.5.dp), ink)
        }
        Status.NEEDS -> Icon(Icons.Rounded.PanTool, null, box, ink)
        Status.READY -> Icon(Icons.Rounded.CheckCircle, null, box, ink)
        Status.IDLE -> Canvas(box.padding(2.dp)) { drawCircle(ink.copy(alpha = 0.24f), style = Stroke(1.6.dp.toPx())) }
    }
}

/** «+N −M» in the computer's green and red. */
@Composable fun Counts(added: Int, removed: Int, modifier: Modifier = Modifier, style: androidx.compose.ui.text.TextStyle = MaterialTheme.typography.labelSmall) {
    val num = style.copy(fontFeatureSettings = "tnum")
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically) {
        Text("+$added", style = num, color = inks.good, maxLines = 1)
        Text("−$removed", style = num, color = inks.rose, maxLines = 1)
    }
}

@Composable fun ChangesLabel(changes: Changes, opens: Boolean = false) {
    val files = pluralStringResource(R.plurals.files, changes.files, changes.files)
    val added = pluralStringResource(R.plurals.lines_added, changes.added, changes.added)
    val said = if (changes.removed > 0) stringResource(R.string.files_said_removed, files, added, pluralStringResource(R.plurals.lines_removed, changes.removed, changes.removed))
        else stringResource(R.string.files_said, files, added)
    Row(
        Modifier.clearAndSetSemantics { contentDescription = said },
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(files, style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"), color = inks.soft, maxLines = 1)
        if (changes.added > 0 || changes.removed > 0) {
            Counts(changes.added, changes.removed)
        }
        if (opens) Icon(Icons.Rounded.ChevronRight, null, Modifier.size(15.dp), inks.faint)
    }
}

/** What went wrong, or where something comes from, for a few seconds and out of the way. */
@Composable fun NoticeView(store: Store, modifier: Modifier = Modifier) {
    val text = store.notice
    var last by remember { mutableStateOf("") }
    if (text != null) last = text
    LaunchedEffect(text) { if (text != null) { delay(5_000); store.notice = null } }
    AnimatedVisibility(text != null, modifier, slideInVertically(soft()) { -it } + fadeIn(), slideOutVertically(soft()) { -it } + fadeOut()) {
        Surface({ store.notice = null }, Modifier.statusBarsPadding().padding(12.dp).semantics { liveRegion = LiveRegionMode.Polite }, shape = Round, color = inks.ink, shadowElevation = 6.dp) {
            Row(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
                Icon(Icons.Rounded.Info, null, Modifier.size(20.dp), inks.card)
                Text(last, style = MaterialTheme.typography.labelMedium, color = inks.card)
            }
        }
    }
}

/** The line that says the computer is not there. */
@Composable fun ReachLine(store: Store, modifier: Modifier = Modifier) {
    val (icon, text) = when (val reach = store.reach) {
        Reach.Here -> return
        Reach.Finding -> Icons.Rounded.Sensors to stringResource(R.string.finding_named, store.pairing?.computer?.name ?: stringResource(R.string.the_computer))
        is Reach.Away -> Icons.Rounded.WifiOff to reach.why
        is Reach.Expired -> Icons.Rounded.Schedule to reach.why
        Reach.Stranger -> Icons.Rounded.PhonelinkErase to stringResource(R.string.stranger_line)
        Reach.Blocked -> Icons.Rounded.WifiOff to stringResource(R.string.network_blocked)
    }
    Column(modifier.padding(horizontal = 24.dp, vertical = 6.dp), Arrangement.spacedBy(6.dp), Alignment.CenterHorizontally) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(icon, null, Modifier.size(16.dp), inks.soft)
            Text(text, style = MaterialTheme.typography.bodySmall, color = inks.soft)
        }
        if (store.reach == Reach.Blocked) AllowNetwork(store)
        if (store.reach is Reach.Expired) Pill(stringResource(R.string.request_renewal), { store.requestAccess("write", "") }, filled = true)
    }
}

fun copy(context: android.content.Context, text: String) =
    context.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Bruh", text))

/** Exact text: a command or code. The long lines move sideways, never cut. */
@Composable fun Mono(text: String, label: String = "", copyable: Boolean = true) {
    val context = LocalContext.current
    val c = inks
    val dark = LocalDark.current
    val highlighted = remember(text, label, dark, c.soft) {
        if (label.isNotBlank()) Painted.text(text, label, dark, c.soft) else null
    }
    var copied by remember { mutableStateOf(false) }
    LaunchedEffect(copied) { if (copied) { delay(1_500); copied = false } }
    Column(Modifier.fillMaxWidth().clip(Small).background(c.fill)) {
        if (copyable) Row(Modifier.fillMaxWidth().padding(start = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(label.ifBlank { stringResource(R.string.code) }, Modifier.weight(1f), style = MaterialTheme.typography.labelSmall, color = c.soft)
            Round(if (copied) Icons.Rounded.Check else Icons.Rounded.ContentCopy, stringResource(if (copied) R.string.copied else R.string.copy_code), { copy(context, text); copied = true })
        }
        Box(Modifier.horizontalScroll(rememberScrollState()).padding(start = 12.dp, end = 12.dp, bottom = 12.dp, top = if (copyable) 0.dp else 12.dp)) {
            val style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace)
            if (highlighted != null) Text(highlighted, style = style, softWrap = false)
            else Text(text, style = style, softWrap = false)
        }
    }
}

@Composable fun Empty(icon: ImageVector, title: String, text: String, modifier: Modifier = Modifier) =
    Column(modifier.padding(32.dp), Arrangement.spacedBy(8.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
        Icon(icon, null, Modifier.size(36.dp), inks.faint)
        Text(title, style = MaterialTheme.typography.titleLarge, textAlign = TextAlign.Center)
        Text(text, style = MaterialTheme.typography.bodyMedium, color = inks.soft, textAlign = TextAlign.Center)
    }

/** Collapsible section header with animated chevron, optional count badge and trailing action. */
@Composable fun FoldHeader(
    title: String,
    expanded: Boolean,
    onToggle: () -> Unit,
    modifier: Modifier = Modifier,
    count: Int? = null,
    trailing: (@Composable () -> Unit)? = null,
) {
    val turn by animateFloatAsState(if (expanded) 90f else 0f, soft(), label = "fold")
    val actionLabel = stringResource(if (expanded) R.string.section_collapse else R.string.section_expand)
    Row(
        modifier.fillMaxWidth().padding(top = 6.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            Modifier.weight(1f).clip(Small)
                .clickable(onClickLabel = actionLabel, onClick = onToggle)
                .heightIn(min = 40.dp).padding(horizontal = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(Icons.Rounded.ChevronRight, null, Modifier.size(18.dp).graphicsLayer { rotationZ = turn }, inks.soft)
            Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleSmall, color = inks.soft)
            if (count != null) {
                Text(
                    "$count",
                    style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                    color = inks.faint,
                    modifier = Modifier.clip(CircleShape).background(inks.fill).padding(horizontal = 7.dp, vertical = 2.dp),
                )
            }
        }
        trailing?.invoke()
    }
}

/** Shown on list tabs while nothing has arrived from the computer yet. */
@Composable fun WaitingView(store: Store, onOpenSettings: () -> Unit, modifier: Modifier = Modifier) {
    val mood: Mood
    val title: String
    val text: String
    var action: Pair<String, () -> Unit>? = null
    when (val r = store.reach) {
        Reach.Finding -> {
            mood = Mood.CURIOUS
            title = stringResource(R.string.searching)
            text = store.pairing?.computer?.name.orEmpty()
        }
        is Reach.Away -> {
            mood = Mood.DEFLATED
            title = stringResource(R.string.disconnected)
            text = r.why
            action = stringResource(R.string.retry) to { store.look() }
        }
        Reach.Blocked -> {
            mood = Mood.DEFLATED
            title = stringResource(R.string.disconnected)
            text = stringResource(R.string.network_blocked)
        }
        is Reach.Expired -> {
            mood = Mood.UNSURE
            title = stringResource(R.string.expired_title)
            text = r.why
            action = stringResource(R.string.request_renewal) to { store.requestAccess("write", "") }
        }
        Reach.Stranger -> {
            mood = Mood.UNSURE
            title = stringResource(R.string.stranger_title)
            text = stringResource(R.string.stranger_here)
            action = stringResource(R.string.settings) to onOpenSettings
        }
        Reach.Here -> {
            mood = Mood.CALM
            title = stringResource(R.string.one_moment)
            text = stringResource(R.string.bringing_stuff)
        }
    }
    Column(
        modifier.fillMaxWidth().padding(horizontal = 32.dp, vertical = 72.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Face(mood, 64.dp, working = store.reach == Reach.Finding || store.reach == Reach.Here)
        Spacer(Modifier.height(4.dp))
        Text(title, style = MaterialTheme.typography.titleLarge, textAlign = TextAlign.Center)
        if (text.isNotEmpty()) Text(text, style = MaterialTheme.typography.bodyMedium, color = inks.soft, textAlign = TextAlign.Center)
        if (store.reach == Reach.Blocked) AllowNetwork(store)
        action?.let { (label, run) ->
            Spacer(Modifier.height(6.dp))
            Pill(label, run, filled = true)
        }
    }
}
