// A conversation: its messages, what it is doing, its list of steps, prompt rail and smooth motion.
package pe.corx.bruh.ui

import android.text.format.DateFormat
import androidx.compose.animation.*
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.DragInteraction
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.Reply
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import pe.corx.bruh.R
import pe.corx.bruh.Reach
import pe.corx.bruh.Store
import pe.corx.bruh.device.Voice
import pe.corx.bruh.link.*
import pe.corx.bruh.logic.Cite
import pe.corx.bruh.logic.PendingSent
import pe.corx.bruh.logic.cut
import pe.corx.bruh.logic.handoffAfter
import pe.corx.bruh.md.touched

/** Follows the conversation while it is on the screen, and tells the computer it was seen. */
@Composable fun Follow(store: Store, talk: Talk) {
    LaunchedEffect(talk.id) { store.follow(talk.id) }
    LaunchedEffect(talk.id, talk.unread) { if (talk.unread) { delay(1_500); store.ask(Ask.Seen(talk.id)) } }
    DisposableEffect(talk.id) { onDispose { Voice.stop() } }
}

@Composable fun TalkView(
    store: Store,
    talk: Talk,
    modifier: Modifier = Modifier,
    pending: PendingSent? = null,
    surge: Surge = Surge(),
    /** What floats over its head, which the first message leaves free. */
    top: Dp = 0.dp,
) {
    val page = store.pages[talk.id]
    val reduced = LocalReduced.current
    if (page == null && pending == null) {
        return Box(modifier.fillMaxSize(), Alignment.Center) { Loading(Modifier.size(56.dp)) }
    }

    // Upside down, so what is last stays in sight as it grows; while the user reads above, nothing moves it from there.
    val list = rememberLazyListState()
    val focus = LocalFocusManager.current
    var follow by remember { mutableStateOf(true) }
    val nearBottom by remember {
        derivedStateOf { list.firstVisibleItemIndex == 0 && list.firstVisibleItemScrollOffset < 120 }
    }
    LaunchedEffect(list) {
        list.interactionSource.interactions.collect { if (it is DragInteraction.Start) { follow = false; focus.clearFocus() } }
    }
    LaunchedEffect(list.isScrollInProgress) {
        if (!list.isScrollInProgress) follow = nearBottom
    }
    // Sending a new message brings the bottom back into sight immediately.
    LaunchedEffect(pending) {
        if (pending != null) {
            follow = true
            if (reduced) list.scrollToItem(0) else list.animateScrollToItem(0)
        }
    }
    SideEffect { if (follow && !list.isScrollInProgress) list.requestScrollToItem(0) }

    val scope = rememberCoroutineScope()
    /** The message one was taken to, lit for a moment. */
    var lit by remember { mutableStateOf<String?>(null) }

    // Hide the server copy while the optimistic bubble finishes its landing flight so it is never shown twice.
    val visibleItems = remember(page?.items, pending) {
        val raw = page?.items.orEmpty()
        if (pending == null) raw else raw.filterNot { pending.matches(it) }
    }
    // What was only touched in a card is already told by the card.
    val seenItems = remember(visibleItems) { visibleItems.filterIndexed { i, _ -> !touched(visibleItems, i) } }
    val reversedItems = remember(seenItems) { seenItems.asReversed() }
    val prompts = remember(seenItems) { seenItems.filter { it.mine } }
    val apart = remember(page?.quick, pending) { page?.quick.orEmpty().filterNot { pending?.matches(it) == true } }

    // While it works its list stays in sight over the field (`PinnedSteps`); once over, it is one more piece of the conversation.
    val folded = page?.todos?.isNotEmpty() == true && !talk.busy
    // Number of dynamic header rows at the bottom (index 0..before-1 because reverseLayout = true).
    val beforeCount = listOf(
        talk.status == Status.WORKING,
        page?.draft?.isNotEmpty() == true,
        folded,
        pending != null,
    ).count { it } + apart.size

    // Scroll to a referenced message (reply quote or prompt rail) and briefly highlight it.
    val go = { to: String ->
        val at = reversedItems.indexOfFirst { it.id == to }
        if (at >= 0) {
            follow = false
            scope.launch {
                if (reduced) list.scrollToItem(beforeCount + at)
                else list.animateScrollToItem(beforeCount + at)
                lit = to
                delay(1_400)
                if (lit == to) lit = null
            }
        }
    }

    // Current prompt index for the prompt rail, derived from the topmost visible message.
    val currentPrompt by remember(seenItems, prompts) {
        derivedStateOf {
            if (prompts.isEmpty()) 0
            else if (nearBottom) prompts.lastIndex
            else {
                val visibleKeys = list.layoutInfo.visibleItemsInfo.mapNotNull { it.key as? String }.toSet()
                val topChrono = seenItems.indexOfFirst { it.id in visibleKeys }
                if (topChrono < 0) prompts.lastIndex
                else (seenItems.take(topChrono + 1).count { it.mine } - 1).coerceIn(0, prompts.lastIndex)
            }
        }
    }

    CompositionLocalProvider(
        LocalAnswer provides { store.respond(talk, it) },
        LocalSay provides { store.notice = it },
    ) {
        // Touching what is said puts the keyboard away: the buttons keep their own touch.
        Box(modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { focus.clearFocus() } }) {
            WaveField(surge = surge, modifier = Modifier.matchParentSize())

            LazyColumn(
                modifier = Modifier.fillMaxSize().fadingUp(),
                state = list,
                reverseLayout = true,
                contentPadding = PaddingValues(
                    start = 16.dp,
                    end = if (prompts.size > 1) 28.dp else 16.dp,
                    top = top + 12.dp,
                    bottom = 16.dp,
                ),
                verticalArrangement = Arrangement.spacedBy(18.dp, Alignment.Top),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                val column = Modifier.widthIn(max = 720.dp).fillMaxWidth()
                // What was asked meanwhile and answered apart, under the work. It goes with the answer when that is done.
                items(apart.asReversed(), key = { "quick-${it.id}" }) { QuickCard(store, it, talk.id, column) }
                if (talk.status == Status.WORKING) item("work") {
                    Row(column.semantics(mergeDescendants = true) { }, Arrangement.spacedBy(9.dp), Alignment.CenterVertically) {
                        // The face of an agent already says it works.
                        val agent = store.agent(talk.id)
                        if (agent != null && !reduced) AgentHead(agent.colors, 24.dp, work = store.reach == Reach.Here) else StatusSign(Status.WORKING)
                        val lineText = talk.line.ifEmpty { stringResource(R.string.status_working) }
                        AnimatedContent(
                            targetState = lineText,
                            transitionSpec = { fadeIn(soft()) togetherWith fadeOut(soft()) },
                            label = "workLine",
                        ) { text ->
                            Text(text, Modifier.shimmer(), style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                }
                if (page?.draft?.isNotEmpty() == true) item("draft") {
                    Prose(page.draft, writing = true, modifier = column)
                }
                if (folded) item("todos") {
                    Steps(page?.todos.orEmpty(), column)
                }
                if (pending != null) item("pending-${pending.atMs}") {
                    PendingBubble(pending, column.launched(reduced))
                }
                itemsIndexed(reversedItems, key = { _, it -> it.id }) { revIndex, item ->
                    val seenIndex = seenItems.lastIndex - revIndex
                    val chronoIndex = remember(visibleItems, item.id) { visibleItems.indexOfFirst { it.id == item.id } }
                    val prevAt = seenItems.getOrNull(seenIndex - 1)?.at ?: 0L
                    val showStamp = item.at > 0L && (seenIndex == 0 || item.at - prevAt > 3_600L)
                    val handoff = remember(visibleItems, chronoIndex) { handoffAfter(visibleItems, chronoIndex) ?: if (touched(visibleItems, chronoIndex - 1)) handoffAfter(visibleItems, chronoIndex - 1) else null }
                    val place = if (surge.rising) revIndex else seenIndex
                    val back by animateColorAsState(if (lit == item.id) inks.fill else Color.Transparent, soft(), label = "lit")
                    Column(
                        column.swell(surge, place = place, reduced = reduced),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        if (showStamp) TimeStamp(item.at)
                        handoff?.let { HandoffDivider(it.client, it.model) }
                        // What was said next answers the questions of this one.
                        val next = if (item.mine) null else remember(visibleItems, chronoIndex) { visibleItems.drop(chronoIndex + 1).firstOrNull { it.mine }?.text }
                        CompositionLocalProvider(LocalNext provides next) { Bubble(store, talk.id, item, Modifier.fillMaxWidth().clip(Small).background(back), go) }
                    }
                }
                if (visibleItems.isEmpty() && pending == null) store.agent(talk.id)?.let { agent ->
                    item("hello") {
                        Column(column.padding(vertical = 48.dp), Arrangement.spacedBy(8.dp), Alignment.CenterHorizontally) {
                            Text(stringResource(R.string.write_to_title, agent.name), style = MaterialTheme.typography.titleLarge)
                            if (agent.role.isNotEmpty()) Text(agent.role, style = MaterialTheme.typography.bodyMedium, color = inks.soft, textAlign = TextAlign.Center)
                        }
                    }
                }
            }

            if (prompts.size > 1) {
                PromptRail(
                    prompts = prompts,
                    current = currentPrompt,
                    onJump = go,
                    modifier = Modifier.align(Alignment.CenterEnd).padding(end = 2.dp),
                )
            }

            // Floating "scroll to bottom" button when the user has scrolled up to read earlier messages.
            val showJumpDown = !follow && !nearBottom
            AnimatedVisibility(
                visible = showJumpDown,
                modifier = Modifier.align(Alignment.BottomCenter).padding(bottom = 12.dp),
                enter = if (reduced) fadeIn() else scaleIn(lively(), initialScale = 0.8f) + fadeIn(soft()),
                exit = if (reduced) fadeOut() else scaleOut(soft(), targetScale = 0.85f) + fadeOut(soft()),
            ) {
                val haptic = LocalHapticFeedback.current
                Surface(
                    onClick = {
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        follow = true
                        scope.launch { if (reduced) list.scrollToItem(0) else list.animateScrollToItem(0) }
                    },
                    shape = CircleShape,
                    color = inks.card,
                    shadowElevation = 6.dp,
                    border = BorderStroke(1.dp, inks.line),
                    modifier = Modifier.size(42.dp),
                ) {
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Icon(Icons.Rounded.ArrowDownward, stringResource(R.string.jump_to_bottom), Modifier.size(20.dp), inks.ink)
                    }
                }
            }
        }
    }
}

/** Optimistically rendered user bubble before the computer confirms receipt. */
@Composable private fun PendingBubble(sent: PendingSent, modifier: Modifier) {
    Column(modifier.padding(start = 44.dp), Arrangement.spacedBy(6.dp), Alignment.End) {
        sent.reply?.let { Cited(it, go = {}) }
        if (sent.text.isNotEmpty()) {
            Text(
                sent.text,
                Modifier.clip(Round).background(inks.ink.copy(alpha = 0.08f)).padding(horizontal = 16.dp, vertical = 11.dp),
                style = MaterialTheme.typography.bodyLarge,
            )
        }
    }
}

/** Day and hour separator between stretches of messages more than an hour apart. */
@Composable private fun TimeStamp(atSeconds: Long) {
    val context = LocalContext.current
    val today = stringResource(R.string.today)
    val yesterday = stringResource(R.string.yesterday)
    val formatted = remember(atSeconds, today, yesterday) {
        val date = Date(atSeconds * 1000L)
        val target = Calendar.getInstance().apply { time = date }
        val now = Calendar.getInstance()
        val prev = Calendar.getInstance().apply { add(Calendar.DAY_OF_YEAR, -1) }
        val sameDay = { a: Calendar, b: Calendar ->
            a.get(Calendar.YEAR) == b.get(Calendar.YEAR) && a.get(Calendar.DAY_OF_YEAR) == b.get(Calendar.DAY_OF_YEAR)
        }
        val day = when {
            sameDay(target, now) -> today
            sameDay(target, prev) -> yesterday
            else -> SimpleDateFormat("d MMM", Locale.getDefault()).format(date)
        }
        val hour = DateFormat.getTimeFormat(context).format(date)
        "$day $hour"
    }
    Text(
        formatted,
        Modifier.fillMaxWidth().padding(top = 4.dp),
        style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
        color = inks.faint,
        textAlign = TextAlign.Center,
    )
}

/** Subtle divider shown when another model takes over mid-conversation. */
@Composable private fun HandoffDivider(client: String, model: String) {
    val spoken = stringResource(R.string.continues_with, model)
    Row(
        Modifier.fillMaxWidth().padding(vertical = 4.dp).semantics(mergeDescendants = true) { contentDescription = spoken },
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        HorizontalDivider(Modifier.weight(1f), color = inks.line)
        Row(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(stringResource(R.string.continues_with_prefix), style = MaterialTheme.typography.labelSmall, color = inks.soft)
            if (client.isNotEmpty()) ClientMark(client, 13.dp)
            Text(model, style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Medium), color = inks.soft, maxLines = 1)
        }
        HorizontalDivider(Modifier.weight(1f), color = inks.line)
    }
}

/** Gentle left-swipe gesture to quote a message, snapping back cleanly on release. */
@Composable private fun SwipeToQuote(enabled: Boolean, onQuote: () -> Unit, content: @Composable () -> Unit) {
    val reduced = LocalReduced.current
    if (!enabled || reduced) {
        content()
        return
    }
    val haptic = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val shift = remember { Animatable(0f) }
    val thresholdPx = with(LocalDensity.current) { 56.dp.toPx() }
    val maxDragPx = with(LocalDensity.current) { 72.dp.toPx() }
    var triggered by remember { mutableStateOf(false) }

    Box(
        Modifier
            .fillMaxWidth()
            .pointerInput(onQuote) {
                detectHorizontalDragGestures(
                    onDragStart = { triggered = false },
                    onDragEnd = {
                        if (triggered) onQuote()
                        scope.launch { shift.animateTo(0f, soft()) }
                    },
                    onDragCancel = {
                        triggered = false
                        scope.launch { shift.animateTo(0f, soft()) }
                    },
                    onHorizontalDrag = { _, dragAmount ->
                        val next = (shift.value + dragAmount).coerceIn(-maxDragPx, 0f)
                        scope.launch { shift.snapTo(next) }
                        if (!triggered && next <= -thresholdPx) {
                            triggered = true
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        }
                    },
                )
            },
    ) {
        val progress = (-shift.value / thresholdPx).coerceIn(0f, 1f)
        if (progress > 0.08f) {
            Box(
                Modifier
                    .align(Alignment.CenterEnd)
                    .padding(end = 8.dp)
                    .graphicsLayer { alpha = progress; scaleX = 0.75f + 0.25f * progress; scaleY = 0.75f + 0.25f * progress }
                    .size(32.dp)
                    .clip(CircleShape)
                    .background(inks.fill),
                contentAlignment = Alignment.Center,
            ) {
                Icon(Icons.AutoMirrored.Rounded.Reply, null, Modifier.size(16.dp), inks.ink)
            }
        }
        Box(Modifier.graphicsLayer { translationX = shift.value }) {
            content()
        }
    }
}

/** The ones the computer has. */
private val FACES = listOf("👍", "❤️", "😂", "😮", "🎉", "👀")

/** The piece a message answers, over its words: a bar, who said it and two lines at most. Touching it goes there. */
@Composable private fun Cited(quote: Quote, modifier: Modifier = Modifier, go: (String) -> Unit) {
    val said = stringResource(R.string.in_reply_to, quote.author)
    Row(modifier.clip(Small).clickable(enabled = quote.to.isNotEmpty(), onClickLabel = stringResource(R.string.go_to_message)) { go(quote.to) }.semantics(mergeDescendants = true) { contentDescription = said }
        .padding(4.dp).height(IntrinsicSize.Min), Arrangement.spacedBy(10.dp)) {
        Box(Modifier.width(3.dp).fillMaxHeight().clip(CircleShape).background(inks.faint.copy(alpha = 0.5f)))
        Column {
            if (quote.author.isNotEmpty()) Text(quote.author, style = MaterialTheme.typography.labelSmall, color = inks.soft)
            Text(quote.text, style = MaterialTheme.typography.bodySmall, color = inks.soft, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** One each: the user's goes away with a touch, and whoever else reacted is named. */
@OptIn(ExperimentalLayoutApi::class)
@Composable private fun Pills(felt: List<Reaction>, modifier: Modifier = Modifier, take: () -> Unit) {
    FlowRow(modifier, horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        felt.forEach { one ->
            val own = one.by.isEmpty()
            val said = if (own) stringResource(R.string.your_reaction, one.emoji) else stringResource(R.string.reacted, one.by, one.emoji)
            Row(Modifier.clip(CircleShape).background(inks.card).border(1.dp, inks.line, CircleShape)
                .then(if (own) Modifier.clickable(onClickLabel = stringResource(R.string.remove_reaction), onClick = take) else Modifier)
                .semantics(mergeDescendants = true) { contentDescription = said }
                .padding(horizontal = 10.dp, vertical = 4.dp), Arrangement.spacedBy(5.dp), Alignment.CenterVertically) {
                Text(one.emoji, style = MaterialTheme.typography.bodySmall)
                if (!own) Text(one.by, style = MaterialTheme.typography.labelSmall, color = inks.soft)
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class, ExperimentalLayoutApi::class)
@Composable private fun Bubble(store: Store, talk: String, item: Item, modifier: Modifier, go: (String) -> Unit) {
    val context = LocalContext.current
    val resources = LocalResources.current
    var menu by remember { mutableStateOf(false) }
    val haptic = LocalHapticFeedback.current
    // What is being written is not a message yet.
    val made = !item.id.startsWith("vivo-")
    val mine = store.feeling["$talk/${item.id}"] ?: item.reactions.find { it.by.isEmpty() }?.emoji ?: ""
    val felt = item.reactions.filter { it.by.isNotEmpty() } + if (mine.isEmpty()) emptyList() else listOf(Reaction("", mine))
    val answer = {
        val author = if (item.mine) resources.getString(R.string.you) else item.agent.ifEmpty { item.model.ifEmpty { "Bruh" } }
        store.quotes[talk] = Cite(item.id, author, cut(item.text))
    }
    val faces = @Composable {
        Row(Modifier.padding(horizontal = 6.dp)) {
            FACES.forEach { face ->
                val on = face == mine
                val does = stringResource(if (on) R.string.remove else R.string.react)
                IconToggleButton(on, { haptic.performHapticFeedback(if (on) HapticFeedbackType.ToggleOff else HapticFeedbackType.ToggleOn); menu = false; store.react(talk, item.id, if (on) "" else face) },
                    IconButtonDefaults.toggleableShapes(), Modifier.size(44.dp).semantics { onClick(does, null) },
                    colors = IconButtonDefaults.iconToggleButtonColors(checkedContainerColor = inks.ink.copy(alpha = 0.10f))) {
                    Text(face, style = MaterialTheme.typography.titleLarge)
                }
            }
        }
    }
    val voiceKey = "$talk/${item.id}"
    val reading = Voice.reading == voiceKey
    val timeLabel = remember(item.at, context) {
        if (item.at > 0L) DateFormat.getTimeFormat(context).format(Date(item.at * 1000L)) else ""
    }
    SwipeToQuote(enabled = made, onQuote = answer) {
    if (item.mine) Column(modifier.padding(start = 44.dp), Arrangement.spacedBy(6.dp), Alignment.End) {
        if (item.pictures.isNotEmpty()) MessagePictures(store, talk, item)
        item.reply?.let { Cited(it, go = go) }
        Box {
            // A quote can go alone.
            if (item.text.isNotEmpty()) Text(item.text, Modifier.clip(Round).background(inks.ink.copy(alpha = if (item.waiting) 0.05f else 0.08f))
                .combinedClickable(onLongClickLabel = stringResource(R.string.quote_reply_copy), onLongClick = { menu = true }, onClick = {})
                .padding(horizontal = 16.dp, vertical = 11.dp), style = MaterialTheme.typography.bodyLarge, color = if (item.waiting) inks.soft else inks.ink)
            Menu(menu, { menu = false }) {
                Group(0, 1) {
                    if (store.synced && made) faces()
                    val count = if (made) 2 else 1
                    if (made) DropdownMenuItem({ menu = false; answer() }, { Text(stringResource(R.string.reply)) }, MenuDefaults.itemShape(0, count).shape, leadingIcon = { Icon(Icons.AutoMirrored.Rounded.Reply, null) })
                    DropdownMenuItem({ menu = false; copy(context, item.text) }, { Text(stringResource(R.string.copy)) }, MenuDefaults.itemShape(count - 1, count).shape, leadingIcon = { Icon(Icons.Rounded.ContentCopy, null) })
                }
            }
        }
        if (item.waiting) {
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Rounded.Schedule, null, Modifier.size(12.dp), inks.faint)
                Text(stringResource(R.string.queued_message), style = MaterialTheme.typography.labelSmall, color = inks.faint)
            }
            item.quick.lastOrNull()?.let { Heard(it) }
        }
        if (felt.isNotEmpty()) Pills(felt) { store.react(talk, item.id, "") }
    } else Column(modifier, Arrangement.spacedBy(10.dp)) {
        var open by remember { mutableStateOf(false) }
        if (item.agent.isNotEmpty()) Row(Modifier.semantics(mergeDescendants = true) { }, Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
            AgentHead(store.agent(item.agent)?.colors.orEmpty(), 32.dp)
            Column {
                Text(item.agent, style = MaterialTheme.typography.titleSmall)
                if (item.model.isNotEmpty()) Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (item.client.isNotEmpty()) ClientMark(item.client, 12.dp)
                    Text(item.model, style = MaterialTheme.typography.labelSmall, color = inks.soft)
                }
            }
        }
        item.reply?.let { Cited(it, go = go) }
        if (item.steps.isNotEmpty()) Column(Modifier.animateContentSize(soft())) {
            val turn by animateFloatAsState(if (open) 90f else 0f, soft(), label = "open")
            Row(Modifier.clip(Small).clickable(onClickLabel = if (open) stringResource(R.string.hide_steps) else stringResource(R.string.show_steps)) { open = !open }.heightIn(min = 40.dp).padding(end = 8.dp),
                Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
                Text(pluralStringResource(R.plurals.steps, item.steps.size, item.steps.size), style = MaterialTheme.typography.labelMedium, color = inks.soft)
                Icon(Icons.Rounded.ChevronRight, null, Modifier.size(16.dp).rotate(turn), inks.soft)
            }
            if (open) item.steps.forEach { Text(it, Modifier.padding(start = 2.dp, bottom = 6.dp), style = MaterialTheme.typography.bodySmall, color = inks.soft) }
        }
        item.quick.filter { it.question.isNotEmpty() }.takeIf { it.isNotEmpty() }?.let { QuickNotes(it) }
        SelectionContainer { Prose(item.text) }
        if (item.failed) Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Rounded.ErrorOutline, null, Modifier.size(16.dp), inks.ink)
            Text(stringResource(R.string.not_finished), style = MaterialTheme.typography.labelMedium)
        }
        if (item.pictures.isNotEmpty()) MessagePictures(store, talk, item)
        item.changes?.let { ChangesButton(store, talk, item.id, it) }
        if (felt.isNotEmpty()) Pills(felt) { store.react(talk, item.id, "") }
        var copied by remember { mutableStateOf(false) }
        LaunchedEffect(copied) { if (copied) { delay(1_500); copied = false } }
        // Under the answer, not in a long press: that one selects its words.
        if (made) Row(Modifier.offset(x = (-10).dp), verticalAlignment = Alignment.CenterVertically) {
            if (store.synced) Box {
                Quiet(Icons.Rounded.AddReaction, stringResource(R.string.react)) { menu = true }
                Menu(menu, { menu = false }) { Group(0, 1) { faces() } }
            }
            Quiet(Icons.AutoMirrored.Rounded.Reply, stringResource(R.string.reply), answer)
            Quiet(if (copied) Icons.Rounded.Check else Icons.Rounded.ContentCopy, if (copied) stringResource(R.string.copied) else stringResource(R.string.copy)) { copy(context, item.text); copied = true }
            if (item.text.isNotEmpty()) {
                Quiet(
                    if (reading) Icons.Rounded.Stop else Icons.Rounded.VolumeUp,
                    stringResource(if (reading) R.string.stop else R.string.listen_message),
                ) { Voice.toggle(context, voiceKey, item.text) }
            }
            if (timeLabel.isNotEmpty() || (item.model.isNotEmpty() && item.agent.isEmpty())) {
                Row(
                    Modifier.padding(start = 2.dp),
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (timeLabel.isNotEmpty()) {
                        Text(timeLabel, style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"), color = inks.faint, maxLines = 1)
                    }
                    if (item.model.isNotEmpty() && item.agent.isEmpty()) {
                        if (timeLabel.isNotEmpty()) Text("·", style = MaterialTheme.typography.labelSmall, color = inks.faint)
                        if (item.client.isNotEmpty()) ClientMark(item.client, 12.dp)
                        Text(item.model, style = MaterialTheme.typography.labelSmall, color = inks.faint, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        }
    }
    }
}

/** A sign that waits without calling for attention, as big as a finger. */
@Composable private fun Quiet(icon: ImageVector, name: String, onClick: () -> Unit) =
    IconButton(onClick, IconButtonDefaults.shapes(), Modifier.size(44.dp), colors = IconButtonDefaults.iconButtonColors(contentColor = inks.faint)) { Icon(icon, name, Modifier.size(18.dp)) }

@Composable private fun Steps(todos: List<Todo>, modifier: Modifier) = Card(modifier.animateContentSize(soft()), gap = 12.dp) {
    val done = todos.count { it.done }
    Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Text("$done", style = MaterialTheme.typography.headlineMedium.copy(fontFeatureSettings = "tnum"))
        Text(
            stringResource(R.string.steps_of_total, todos.size),
            Modifier.padding(bottom = 3.dp),
            style = MaterialTheme.typography.bodyMedium,
            color = inks.soft,
        )
    }
    Row(Modifier.fillMaxWidth().clearAndSetSemantics { }, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        todos.forEach { todo ->
            val barColor by animateColorAsState(
                when {
                    todo.done -> inks.ink
                    todo.now -> inks.faint
                    else -> inks.fill
                },
                soft(),
                label = "stepBar",
            )
            Box(Modifier.weight(1f).height(5.dp).clip(CircleShape).background(barColor))
        }
    }
    StepRows(todos)
}

@Composable private fun StepRows(todos: List<Todo>) {
    todos.forEach { todo ->
        val state = stringResource(if (todo.done) R.string.done else if (todo.now) R.string.doing else R.string.pending)
        Row(Modifier.semantics(mergeDescendants = true) { stateDescription = state }, Arrangement.spacedBy(10.dp)) {
            Icon(
                if (todo.done) Icons.Rounded.CheckCircle else if (todo.now) Icons.Rounded.Adjust else Icons.Rounded.RadioButtonUnchecked,
                null,
                Modifier.size(19.dp),
                if (todo.done || todo.now) inks.ink else inks.faint,
            )
            Text(
                todo.text,
                style = MaterialTheme.typography.bodyMedium.copy(fontWeight = if (todo.now) FontWeight.SemiBold else FontWeight.Normal),
                color = if (todo.done) inks.soft else inks.ink,
            )
        }
    }
}

private val Talk.busy get() = status == Status.WORKING || status == Status.NEEDS

/** What it goes through, always in sight over the field: the step it is on and how many are done, and the whole list when touched. */
@Composable fun PinnedSteps(store: Store, talk: Talk, modifier: Modifier = Modifier) {
    val todos = store.pages[talk.id]?.todos.orEmpty()
    AnimatedVisibility(todos.isNotEmpty() && talk.busy, modifier, fadeIn(soft()) + expandVertically(soft()), fadeOut(soft()) + shrinkVertically(soft())) {
        var open by rememberSaveable(talk.id) { mutableStateOf(false) }
        val done = todos.count { it.done }
        val now = todos.firstOrNull { it.now } ?: todos.firstOrNull { !it.done } ?: todos.lastOrNull()
        val share by animateFloatAsState(if (todos.isEmpty()) 0f else done.toFloat() / todos.size, soft(), label = "steps")
        val turn by animateFloatAsState(if (open) 180f else 0f, soft(), label = "stepsOpen")
        Column(Modifier.fillMaxWidth().clip(Round).background(inks.card).border(1.dp, inks.line, Round).animateContentSize(soft())) {
            Row(
                Modifier.fillMaxWidth().clickable(onClickLabel = stringResource(if (open) R.string.hide_steps else R.string.show_steps)) { open = !open }
                    .semantics(mergeDescendants = true) { }.heightIn(min = 46.dp).padding(horizontal = 14.dp),
                Arrangement.spacedBy(10.dp), Alignment.CenterVertically,
            ) {
                val ink = inks.ink
                Canvas(Modifier.size(18.dp).clearAndSetSemantics { }) {
                    val line = androidx.compose.ui.graphics.drawscope.Stroke(2.6.dp.toPx(), cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    drawCircle(ink.copy(alpha = 0.16f), size.minDimension / 2 - line.width / 2, style = line)
                    if (share > 0f) drawArc(ink, -90f, 360f * share, false, androidx.compose.ui.geometry.Offset(line.width / 2, line.width / 2),
                        androidx.compose.ui.geometry.Size(size.width - line.width, size.height - line.width), style = line)
                }
                AnimatedContent(now?.text.orEmpty(), Modifier.weight(1f), { fadeIn(soft()) togetherWith fadeOut(soft()) }, label = "stepNow") {
                    Text(it, style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium), maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                Text(stringResource(R.string.position, done, todos.size), style = MaterialTheme.typography.labelMedium.copy(fontFeatureSettings = "tnum"), color = inks.soft)
                Icon(Icons.Rounded.KeyboardArrowUp, null, Modifier.size(18.dp).rotate(turn), inks.soft)
            }
            if (open) Column(Modifier.heightIn(max = 260.dp).verticalScroll(rememberScrollState()).padding(start = 14.dp, end = 14.dp, bottom = 14.dp, top = 2.dp), Arrangement.spacedBy(12.dp)) { StepRows(todos) }
        }
    }
}
