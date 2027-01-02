// Tasks tab: everything in progress grouped by urgency, plus the shared conversation and new-task detail views.
package pe.corx.bruh.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.Undo
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import pe.corx.bruh.R
import pe.corx.bruh.Reach
import pe.corx.bruh.Store
import pe.corx.bruh.device.Sounds
import pe.corx.bruh.link.*
import pe.corx.bruh.logic.ORDER
import pe.corx.bruh.logic.Meter
import pe.corx.bruh.logic.PendingSent
import pe.corx.bruh.logic.group
import pe.corx.bruh.logic.relative
import pe.corx.bruh.scenery.LandscapeView
import pe.corx.bruh.scenery.SceneryTouch
import pe.corx.bruh.scenery.observeSceneryTouch

@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable fun TasksScreen(
    store: Store,
    bottomInset: Dp,
    selected: String?,
    onOpenTalk: (String) -> Unit,
    onNewTask: () -> Unit,
    onOpenSettings: () -> Unit,
) {
    val pull = rememberPullToRefreshState()
    var earlierOpen by rememberSaveable { mutableStateOf(false) }

    PullToRefreshBox(
        isRefreshing = false,
        onRefresh = { store.look() },
        modifier = Modifier.fillMaxSize(),
        state = pull,
        indicator = { PullToRefreshDefaults.LoadingIndicator(pull, false, Modifier.align(Alignment.TopCenter), containerColor = inks.card, color = inks.ink) },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = bottomInset + 24.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            item("title") {
                Row(
                    Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(bottom = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(stringResource(R.string.tab_tasks), Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.headlineLarge)
                    Surface(
                        onClick = onNewTask,
                        shape = CircleShape,
                        color = inks.card,
                        shadowElevation = 2.dp,
                        border = BorderStroke(1.dp, inks.line),
                        modifier = Modifier.size(44.dp),
                    ) {
                        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                            Icon(Icons.Rounded.Add, stringResource(R.string.new_conversation), Modifier.size(22.dp), inks.ink)
                        }
                    }
                }
            }
            if (store.room != null && store.reach != Reach.Here) {
                item("reach") { ReachLine(store, Modifier.widthIn(max = 640.dp).fillMaxWidth()) }
            }
            if (store.room == null) {
                item("waiting") { WaitingView(store, onOpenSettings, Modifier.widthIn(max = 640.dp)) }
            } else if (store.talks.isEmpty()) {
                item("none") {
                    Column(
                        Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(top = 60.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Empty(Icons.Rounded.Checklist, stringResource(R.string.nothing_running), stringResource(R.string.write_a_task))
                        Pill(stringResource(R.string.new_conversation), onNewTask, filled = true)
                    }
                }
            } else {
                ORDER.forEach { status ->
                    val talks = group(store.talks, status)
                    if (talks.isEmpty()) return@forEach
                    val collapsible = status == Status.IDLE
                    val expanded = if (collapsible) earlierOpen else true
                    item("h$status") {
                        Box(Modifier.widthIn(max = 640.dp).fillMaxWidth().animateItem()) {
                            if (collapsible) {
                                FoldHeader(
                                    title = stringResource(R.string.earlier),
                                    expanded = earlierOpen,
                                    onToggle = { earlierOpen = !earlierOpen },
                                    count = talks.size,
                                )
                            } else {
                                Row(
                                    Modifier.fillMaxWidth().padding(start = 12.dp, top = 8.dp, bottom = 6.dp),
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(stringResource(status.title), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleSmall, color = inks.soft)
                                    Text(
                                        "${talks.size}",
                                        style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                                        color = inks.faint,
                                        modifier = Modifier.clip(CircleShape).background(inks.fill).padding(horizontal = 7.dp, vertical = 2.dp),
                                    )
                                }
                            }
                        }
                    }
                    if (expanded) {
                        itemsIndexed(talks, key = { _, t -> "task-${t.id}" }) { i, talk ->
                            Box(
                                Modifier
                                    .widthIn(max = 640.dp)
                                    .fillMaxWidth()
                                    .animateItem()
                                    .padding(bottom = if (i == talks.lastIndex) 16.dp else ListItemDefaults.SegmentedGap),
                            ) {
                                TaskTalkRow(
                                    store = store,
                                    talk = talk,
                                    shapes = segment(i, talks.size),
                                    selected = selected?.let { it == talk.id },
                                    onClick = { onOpenTalk(talk.id) },
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

/** A task row showing avatar, title, active line, project/diff tags and pending approval badge. */
@OptIn(ExperimentalLayoutApi::class)
@Composable private fun TaskTalkRow(
    store: Store,
    talk: Talk,
    shapes: ListItemShapes,
    modifier: Modifier = Modifier,
    selected: Boolean? = null,
    colors: ListItemColors = rows(),
    onClick: () -> Unit,
) {
    val asks = store.approvals(talk.id).size
    val state = stringResource(talk.status.title) + if (talk.news && talk.status != Status.READY) stringResource(R.string.and_unread) else ""
    val avatar: @Composable () -> Unit = {
        AgentFace(talkSeed(talk), 32.dp, Modifier.padding(top = 1.dp))
    }
    val more: @Composable () -> Unit = {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            if (talk.line.isNotEmpty()) Text(talk.line, style = MaterialTheme.typography.bodyMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (talk.project.isNotEmpty() || talk.changes != null) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    if (talk.project.isNotEmpty()) {
                        Row(
                            Modifier.clip(RoundedCornerShape(8.dp)).background(inks.fill).padding(horizontal = 8.dp, vertical = 3.dp),
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(Icons.Rounded.Folder, null, Modifier.size(12.dp), inks.soft)
                            Text(talk.project, style = MaterialTheme.typography.labelSmall, color = inks.soft)
                        }
                    }
                    talk.changes?.let { changes ->
                        Box(Modifier.clip(RoundedCornerShape(8.dp)).background(inks.fill).padding(horizontal = 8.dp, vertical = 3.dp)) {
                            ChangesLabel(changes)
                        }
                    }
                }
            }
        }
    }
    val below = more.takeIf { talk.line.isNotEmpty() || talk.project.isNotEmpty() || talk.changes != null }
    val trailing: @Composable () -> Unit = {
        if (asks > 0) {
            val spoken = pluralStringResource(R.plurals.approvals_pending, asks, asks)
            Box(
                Modifier.size(28.dp).clip(CircleShape).border(1.2.dp, inks.line, CircleShape)
                    .semantics { contentDescription = spoken },
                contentAlignment = Alignment.Center,
            ) {
                Text("$asks", style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold, fontFeatureSettings = "tnum"), color = inks.ink)
            }
        } else if (talk.status == Status.WORKING) {
            StatusSign(Status.WORKING)
        } else {
            Text(
                relative(talk.at, System.currentTimeMillis() / 1000).words(LocalResources.current),
                style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                color = inks.faint,
            )
        }
    }
    val words: @Composable () -> Unit = {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(
                talk.title,
                Modifier.weight(1f),
                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = if (talk.status == Status.IDLE && !talk.news) FontWeight.Normal else FontWeight.SemiBold),
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            if (talk.news && talk.status != Status.READY) Box(Modifier.size(8.dp).clip(CircleShape).background(inks.ink))
        }
    }
    val row = modifier.fillMaxWidth().semantics(mergeDescendants = true) { stateDescription = state }
    if (selected == null) SegmentedListItem(onClick, shapes, row, leadingContent = avatar, trailingContent = trailing, supportingContent = below, verticalAlignment = Alignment.Top, colors = colors, content = words)
    else SegmentedListItem(selected, onClick, shapes, row, leadingContent = avatar, trailingContent = trailing, supportingContent = below, verticalAlignment = Alignment.Top, colors = colors, content = words)
}

/** An agent's signature over its conversation: head, name and model. */
@Composable fun Signature(agent: Agent, working: Boolean, modifier: Modifier = Modifier) =
    Row(modifier.padding(vertical = 4.dp).semantics(mergeDescendants = true) { }, Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
        AgentAvatar(agent, 32.dp)
        Column {
            Text(agent.name, style = MaterialTheme.typography.titleSmall)
            Text(agent.model, style = MaterialTheme.typography.labelSmall, color = inks.soft)
        }
        if (working) StatusSign(Status.WORKING)
    }

/** Shared conversation screen: live face header, optimistic send, wave effects and details sheet. */
@OptIn(ExperimentalLayoutApi::class, ExperimentalMaterial3Api::class)
@Composable fun ConversationDetail(
    store: Store,
    first: String,
    alone: Boolean,
    paged: Boolean,
    onSelect: (String) -> Unit,
    onClose: () -> Unit,
) {
    val order = rememberSaveable(first, paged) {
        if (!paged) listOf(first)
        else (if (store.agent(first) != null) store.agents.map { it.id } else ORDER.flatMap { group(store.talks, it) }.map { it.id })
            .let { if (first in it) it else listOf(first) + it }
    }
    val pager = rememberPagerState(order.indexOf(first).coerceAtLeast(0)) { order.size }
    val id = order[pager.settledPage]
    val talk = store.talk(id)
    val agent = store.agent(id)
    val activePage = store.pages[id]
    val haptic = LocalHapticFeedback.current
    var moved by remember { mutableStateOf(false) }
    LaunchedEffect(id) {
        if (moved) {
            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
            onSelect(id)
        }
        moved = true
    }

    val pendingByTalk = remember { mutableStateMapOf<String, PendingSent>() }
    val surgeByTalk = remember { mutableStateMapOf<String, Surge>() }
    var cheering by remember(id) { mutableStateOf(false) }
    var lastStatus by remember(id) { mutableStateOf(talk?.status) }
    var showDetails by rememberSaveable(id) { mutableStateOf(false) }
    var editingAgent by rememberSaveable(id) { mutableStateOf(false) }

    // Celebrate with a falling colour wave and smiling eyes when a task finishes.
    LaunchedEffect(id, talk?.status) {
        val now = talk?.status
        val isAgent = store.agent(id) != null
        if (lastStatus == Status.WORKING && (now == Status.READY || (now == Status.IDLE && isAgent))) {
            surgeByTalk[id] = (surgeByTalk[id] ?: Surge()).let { it.copy(count = it.count + 1, rising = false) }
            haptic.performHapticFeedback(HapticFeedbackType.Confirm)
            cheering = true
            delay(2_600)
            cheering = false
        }
        lastStatus = now
    }

    // Clear the optimistic bubble once the real server item has landed and the flight finishes.
    val activePending = pendingByTalk[id]
    val landed = activePending != null && activePending.landed(activePage)
    LaunchedEffect(id, landed, activePending?.atMs) {
        val sent = pendingByTalk[id] ?: return@LaunchedEffect
        if (landed) {
            val remaining = (540L - (System.currentTimeMillis() - sent.atMs)).coerceAtLeast(0L)
            if (remaining > 0L) delay(remaining)
            if (pendingByTalk[id] == sent) pendingByTalk.remove(id)
        }
    }

    val writing = WindowInsets.isImeVisible
    var voice by remember(id) { mutableStateOf<Meter?>(null) }
    val faceMood = when (store.reach) {
        is Reach.Away, is Reach.Expired, Reach.Stranger, Reach.Blocked -> Mood.DEFLATED
        Reach.Finding -> Mood.CURIOUS
        Reach.Here -> when {
            cheering -> Mood.DELIGHTED
            talk?.status == Status.NEEDS -> Mood.LISTENING
            talk?.status == Status.WORKING && activePage?.draft.isNullOrEmpty() -> Mood.THINKING
            voice != null -> Mood.LISTENING
            writing -> Mood.CURIOUS
            else -> Mood.CALM
        }
    }
    val faceActivity = when {
        store.reach != Reach.Here || cheering -> null
        talk?.status == Status.NEEDS -> Activity.APPROVAL
        talk?.status == Status.WORKING -> if (activePage?.draft?.isNotEmpty() == true) Activity.WRITING else Activity.THINKING
        else -> null
    }
    // While he works or listens he does not dance.
    val song = store.room?.tune?.takeIf { faceActivity == null && voice == null && store.reach == Reach.Here }
    val faceSize by animateDpAsState(if (writing) 32.dp else 36.dp, soft(), label = "faceSize")
    var chatTouch by remember(id) { mutableStateOf<SceneryTouch?>(null) }
    var headBottomPx by remember { mutableFloatStateOf(0f) }
    var composerTopPx by remember { mutableFloatStateOf(0f) }
    val density = LocalDensity.current

    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .background(inks.paper)
            .observeSceneryTouch { chatTouch = it },
    ) {
        val limit = maxHeight * 0.52f
        val behind = rememberGraphicsLayer()
        val headTall = with(density) { headBottomPx.toDp() }
        Box(Modifier.matchParentSize().seenThrough(behind)) {
        if (store.landscape && composerTopPx > 0f) {
            val hasMessages = activePage?.items?.isNotEmpty() == true || activePending != null
            LandscapeView(
                footPx = composerTopPx + with(density) { 8.dp.toPx() },
                moonTopPx = headBottomPx + with(density) { 12.dp.toPx() },
                touch = chatTouch,
                alpha = if (hasMessages) 0.62f else 1f,
                modifier = Modifier.matchParentSize(),
            )
        }
        Column(Modifier.fillMaxSize()) {
            if (order.size > 1) {
                HorizontalPager(pager, Modifier.weight(1f), key = { order[it] }) { i ->
                    val pageId = order[i]
                    val one = store.talk(pageId)
                    if (one != null) {
                        TalkView(store, one, pending = pendingByTalk[pageId], surge = surgeByTalk[pageId] ?: Surge(), top = headTall)
                    } else {
                        Box(Modifier.fillMaxSize(), Alignment.Center) { Text(stringResource(R.string.gone), color = inks.soft) }
                    }
                }
            } else {
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    if (talk != null) key(talk.id) {
                        TalkView(store, talk, pending = pendingByTalk[talk.id], surge = surgeByTalk[talk.id] ?: Surge(), top = headTall)
                    } else {
                        Box(Modifier.fillMaxSize(), Alignment.Center) { Text(stringResource(R.string.gone), color = inks.soft) }
                    }
                }
            }

            if (talk != null) {
                Follow(store, talk)
                Column(
                    Modifier
                        .fillMaxWidth()
                        .onGloballyPositioned { coords -> composerTopPx = coords.positionInParent().y },
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    val asks = store.approvals(talk.id)
                    if (!writing) PinnedSteps(store, talk, Modifier.widthIn(max = 752.dp).padding(horizontal = 16.dp).padding(top = 8.dp))
                    if (asks.isNotEmpty() && !writing) Deck(store, asks, limit)
                    key(talk.id) {
                        Composer(
                            store = store,
                            hint = store.agent(talk.id)?.let { stringResource(R.string.write_to, it.name) } ?: stringResource(R.string.answer_task),
                            draft = talk.id,
                            modifier = Modifier.widthIn(max = 752.dp).padding(horizontal = 16.dp, vertical = 8.dp),
                            talk = talk.id,
                            working = talk.status == Status.WORKING,
                            stop = { store.play(Sounds.Kind.STOP); store.later { store.ask(Ask.Stop(talk.id)) } },
                            hears = { voice = it },
                        ) { words ->
                            val cite = store.quotes[talk.id]
                            val synced = store.synced
                            val finalText = if (cite == null || synced) words else "> ${cite.text}\n\n$words"
                            val replyQuote = if (cite != null && synced) Quote(cite.id, cite.author, cite.text) else null
                            val beforeIds = store.pages[talk.id]?.let { page -> page.items.map { it.id } + page.quick.map { it.id } }.orEmpty().toSet()
                            val sent = PendingSent(finalText, replyQuote, beforeIds, System.currentTimeMillis())
                            pendingByTalk[talk.id] = sent
                            surgeByTalk[talk.id] = (surgeByTalk[talk.id] ?: Surge()).let { it.copy(count = it.count + 1, rising = true) }
                            store.play(if (talk.status == Status.WORKING) Sounds.Kind.QUEUE else Sounds.Kind.SEND)
                            if (cite != null) store.quotes.remove(talk.id)
                            val ok = store.ask(
                                if (cite == null) Ask.Send(talk.id, words)
                                else if (synced) Ask.Send(talk.id, words, cite.id)
                                else Ask.Send(talk.id, finalText),
                            )
                            if (!ok) {
                                if (pendingByTalk[talk.id] == sent) pendingByTalk.remove(talk.id)
                                if (cite != null && store.quotes[talk.id] == null) store.quotes[talk.id] = cite
                            }
                            ok
                        }
                    }
                }
            }
        }
        }
        // Over the conversation, which is seen passing behind and between: only these pieces of glass cover it.
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 6.dp)
                    .onGloballyPositioned { coords ->
                        headBottomPx = coords.positionInParent().y + coords.size.height
                    },
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (alone) Round(Icons.AutoMirrored.Rounded.ArrowBack, stringResource(R.string.back), onClose, Modifier.glass(behind, CircleShape))
                else Spacer(Modifier.width(48.dp))

                Box(Modifier.weight(1f), Alignment.Center) { Row(
                    Modifier
                        .glass(behind, CircleShape)
                        .heightIn(min = 48.dp)
                        .clickable(enabled = talk != null, onClickLabel = stringResource(R.string.task_details)) { showDetails = true }
                        .padding(start = 6.dp, end = 16.dp, top = 4.dp, bottom = 4.dp)
                        .semantics(mergeDescendants = true) { heading() },
                    horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (agent != null) {
                        Box(contentAlignment = Alignment.Center) {
                            // Alive, as Bruh's own: he looks at what he does, listens and dances.
                            Face(
                                mood = faceMood, size = faceSize, working = agent.status == Status.WORKING, activity = faceActivity,
                                lookTarget = if (writing && faceActivity == null) Offset(0f, 0.7f) else Offset.Zero,
                                tints = agent.colors, meter = voice, tune = song,
                            )
                        }
                        Column(Modifier.weight(1f, fill = false)) {
                            Text(agent.name, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                                agent.client?.let { ClientMark(it, 12.dp) }
                                Text(agent.model, style = MaterialTheme.typography.labelSmall, color = inks.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            }
                        }
                    } else {
                        Box(contentAlignment = Alignment.Center) {
                            Face(
                                mood = faceMood,
                                size = faceSize,
                                working = talk?.status == Status.WORKING,
                                activity = faceActivity,
                                lookTarget = if (writing && faceActivity == null) Offset(0f, 0.7f) else Offset.Zero,
                                meter = voice, tune = song,
                            )
                            if (store.reach != Reach.Here) {
                                val dotColor by animateColorAsState(
                                    if (store.reach == Reach.Finding) inks.warn else inks.rose,
                                    soft(),
                                    label = "headerDot",
                                )
                                Box(
                                    Modifier.align(Alignment.BottomEnd).size(10.dp)
                                        .clip(CircleShape).background(dotColor).border(1.5.dp, inks.paper, CircleShape),
                                )
                            }
                        }
                        Column(Modifier.weight(1f, fill = false)) {
                            Row(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically) {
                                if (talk?.status == Status.NEEDS) Icon(Icons.Rounded.PanTool, null, Modifier.size(14.dp), inks.ink)
                                Text(talk?.title ?: stringResource(R.string.task), style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            }
                            val sub = listOfNotNull(
                                talk?.project?.takeIf { it.isNotEmpty() },
                                talk?.status?.takeIf { it != Status.IDLE }?.let { stringResource(it.title) },
                                if (paged && order.size > 1) stringResource(R.string.position, pager.settledPage + 1, order.size) else null,
                            ).joinToString(" · ")
                            if (sub.isNotEmpty()) Text(sub, style = MaterialTheme.typography.labelSmall, color = inks.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                } }

                if (talk != null) {
                    Round(Icons.Rounded.Info, stringResource(R.string.task_details), { showDetails = true }, Modifier.glass(behind, CircleShape))
                } else {
                    Spacer(Modifier.width(48.dp))
                }
            }
    }

    if (showDetails && talk != null) {
        TalkDetailsSheet(
            store = store,
            talk = talk,
            agent = agent,
            onEditAgent = {
                showDetails = false
                editingAgent = true
            },
            onGone = { showDetails = false; onClose() },
            onDismiss = { showDetails = false },
        )
    }

    if (editingAgent && agent != null) {
        AgentEditorDialog(
            store = store,
            id = agent.id,
            onRemoved = onClose,
            onDismiss = { editingAgent = false },
        )
    }
}

/** Conversation details bottom sheet: status, project, model, code changes, pin, edit agent and stop actions. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable private fun TalkDetailsSheet(
    store: Store,
    talk: Talk,
    agent: Agent?,
    onEditAgent: () -> Unit,
    onGone: () -> Unit,
    onDismiss: () -> Unit,
) {
    var deed by remember { mutableStateOf<Deed?>(null) }
    TalkDeeds(store, talk, deed, { deed = it }, onGone)
    val pinned = talk.id in store.pins
    val currentEngine = store.engine(talk.id)
    val resolvedModel = store.setup?.model(currentEngine)?.name ?: talk.model
    ModalBottomSheet(onDismissRequest = onDismiss, containerColor = inks.paper) {
        Column(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 8.dp).navigationBarsPadding(),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                if (agent != null) AgentAvatar(agent, 44.dp) else AgentFace(talkSeed(talk), 40.dp)
                Column(Modifier.weight(1f)) {
                    Text(talk.title, style = MaterialTheme.typography.titleLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    if (agent != null && agent.role.isNotEmpty()) {
                        Text(agent.role, style = MaterialTheme.typography.bodySmall, color = inks.soft)
                    }
                }
            }

            Card(gap = 0.dp, padding = 0.dp) {
                val statusText = if (agent != null && talk.status == Status.IDLE) stringResource(R.string.agent_free) else stringResource(talk.status.title)
                DetailRow(Icons.Rounded.RadioButtonChecked, stringResource(R.string.status_label), statusText)
                if (agent == null) {
                    HorizontalDivider(Modifier.padding(horizontal = 16.dp), color = inks.line)
                    DetailRow(Icons.Rounded.Folder, stringResource(R.string.project_label), talk.project.ifEmpty { stringResource(R.string.no_project) })
                }
                if (resolvedModel.isNotEmpty()) {
                    HorizontalDivider(Modifier.padding(horizontal = 16.dp), color = inks.line)
                    DetailRow(Icons.Rounded.Memory, stringResource(R.string.model_label), resolvedModel)
                }
                val computerName = store.pairing?.computer?.name.orEmpty()
                if (computerName.isNotEmpty()) {
                    HorizontalDivider(Modifier.padding(horizontal = 16.dp), color = inks.line)
                    DetailRow(Icons.Rounded.Computer, stringResource(R.string.on_computer), computerName)
                }
            }

            talk.changes?.let { changes ->
                Card {
                    Text(stringResource(R.string.changes_label), style = MaterialTheme.typography.labelMedium, color = inks.soft)
                    ChangesButton(store = store, talk = talk.id, item = "", changes = changes)
                }
            }

            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                if (talk.status == Status.WORKING) {
                    Pill(
                        text = stringResource(R.string.stop),
                        onClick = { store.later { store.ask(Ask.Stop(talk.id)) }; onDismiss() },
                        modifier = Modifier.fillMaxWidth(),
                        filled = true,
                        icon = Icons.Rounded.Stop,
                    )
                }
                if (agent != null && store.editable) {
                    Pill(
                        text = stringResource(R.string.edit_agent),
                        onClick = onEditAgent,
                        modifier = Modifier.fillMaxWidth(),
                        filled = talk.status != Status.WORKING,
                        icon = Icons.Rounded.Tune,
                    )
                }
                if (agent == null) {
                    Pill(
                        text = stringResource(if (pinned) R.string.unpin_talk else R.string.pin_talk),
                        onClick = { store.togglePin(talk.id); onDismiss() },
                        modifier = Modifier.fillMaxWidth(),
                        icon = Icons.Rounded.PushPin,
                    )
                    if (store.orders) {
                        Pill(stringResource(R.string.rename_talk), { deed = Deed.RENAME }, Modifier.fillMaxWidth(), icon = Icons.Rounded.Edit)
                        if (talk.closable) {
                            Pill(stringResource(if (talk.done) R.string.back_to_active else R.string.mark_done), { store.close(talk); onDismiss() }, Modifier.fillMaxWidth(), icon = if (talk.done) Icons.AutoMirrored.Rounded.Undo else Icons.Rounded.Check)
                            if (store.stores) Pill(stringResource(R.string.archive_talk), { archive(store, talk, { deed = it }, onGone) }, Modifier.fillMaxWidth(), icon = Icons.Rounded.Archive)
                            Pill(stringResource(R.string.erase_talk), { deed = Deed.ERASE }, Modifier.fillMaxWidth(), icon = Icons.Rounded.DeleteOutline)
                        }
                    }
                }
            }
            Spacer(Modifier.height(8.dp))
        }
    }
}

@Composable private fun DetailRow(icon: androidx.compose.ui.graphics.vector.ImageVector, label: String, value: String) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 13.dp).semantics(mergeDescendants = true) { },
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(icon, null, Modifier.size(18.dp), inks.soft)
        Text(label, style = MaterialTheme.typography.bodyMedium)
        Spacer(Modifier.weight(1f))
        Text(value, style = MaterialTheme.typography.bodyMedium, color = inks.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** Composing a brand new conversation, optionally pre-targeted to a project folder and model/effort. */
@OptIn(ExperimentalLayoutApi::class)
@Composable fun NewChatDetail(
    store: Store,
    initialProject: String,
    alone: Boolean,
    onCreated: (String) -> Unit,
    onClose: () -> Unit,
) {
    var project by rememberSaveable(initialProject) { mutableStateOf(initialProject) }
    var engine by remember(initialProject) { mutableStateOf<Engine?>(null) }
    val projects = store.room?.projects.orEmpty()
    val projectName = projects.find { it.id == project }?.name
    val writing = WindowInsets.isImeVisible
    var chatTouch by remember(initialProject) { mutableStateOf<SceneryTouch?>(null) }
    var headBottomPx by remember { mutableFloatStateOf(0f) }
    var composerTopPx by remember { mutableFloatStateOf(0f) }
    val density = LocalDensity.current

    Box(
        Modifier
            .fillMaxSize()
            .background(inks.paper)
            .observeSceneryTouch { chatTouch = it },
    ) {
        if (store.landscape && composerTopPx > 0f) {
            LandscapeView(
                footPx = composerTopPx + with(density) { 8.dp.toPx() },
                moonTopPx = headBottomPx + with(density) { 12.dp.toPx() },
                touch = chatTouch,
                alpha = 1f,
                modifier = Modifier.matchParentSize(),
            )
        }
        Column(Modifier.fillMaxSize()) {
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = 56.dp)
                    .padding(horizontal = 4.dp)
                    .onGloballyPositioned { coords ->
                        headBottomPx = coords.positionInParent().y + coords.size.height
                    },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (alone) Round(Icons.AutoMirrored.Rounded.ArrowBack, stringResource(R.string.back), onClose) else Spacer(Modifier.width(48.dp))
                Column(Modifier.weight(1f).semantics(mergeDescendants = true) { heading() }, horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(stringResource(R.string.new_conversation), style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    if (projectName != null) Text(projectName, style = MaterialTheme.typography.labelSmall, color = inks.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                Spacer(Modifier.width(48.dp))
            }
            Column(
                Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(32.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
            ) {
                Face(
                    mood = if (writing) Mood.CURIOUS else Mood.CALM,
                    size = 64.dp,
                    lookTarget = if (writing) Offset(0f, 0.7f) else Offset.Zero,
                )
                Text(stringResource(R.string.what_shall_we_do), style = MaterialTheme.typography.titleLarge)
                Text(stringResource(R.string.write_below), style = MaterialTheme.typography.bodyMedium, color = inks.soft)
                if (projectName != null) {
                    Row(
                        Modifier.clip(CircleShape).background(inks.card).border(1.dp, inks.line, CircleShape).padding(horizontal = 12.dp, vertical = 6.dp),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Icons.Rounded.Folder, null, Modifier.size(16.dp), inks.soft)
                        Text(projectName, style = MaterialTheme.typography.labelMedium, color = inks.soft)
                    }
                }
            }
            Box(
                Modifier
                    .fillMaxWidth()
                    .onGloballyPositioned { coords -> composerTopPx = coords.positionInParent().y },
                contentAlignment = Alignment.Center,
            ) {
                Composer(
                    store = store,
                    hint = stringResource(R.string.new_task),
                    draft = "new-$initialProject",
                    modifier = Modifier.widthIn(max = 752.dp).padding(horizontal = 16.dp, vertical = 8.dp),
                    talk = "",
                    project = project,
                    onProjectChange = { project = it },
                    engine = engine,
                    onEngineChange = { engine = it },
                ) { text ->
                    val id = store.start(text, project, engine ?: Engine())
                    if (id != null) onCreated(id)
                    id != null
                }
            }
        }
    }
}
