// Conversations tab: Bruh settings button, expandable search, waiting banner, agents, collapsible projects, pinned, active and done threads.
package pe.corx.bruh.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.*
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.PushPin
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import pe.corx.bruh.R
import pe.corx.bruh.Reach
import pe.corx.bruh.Store
import pe.corx.bruh.link.*
import pe.corx.bruh.logic.matchesQuery
import pe.corx.bruh.logic.ordered
import pe.corx.bruh.logic.relative
import pe.corx.bruh.logic.shelves
import pe.corx.bruh.logic.shortTokens

/** One deterministic face per folder, and its own for threads without a folder. */
fun talkSeed(talk: Talk): String = talk.project.ifEmpty { talk.id }

@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable fun HomeScreen(
    store: Store,
    bottomInset: Dp,
    selected: String?,
    onOpenTalk: (String) -> Unit,
    onNewChat: (projectId: String) -> Unit,
    onOpenNotices: () -> Unit,
    onOpenSettings: () -> Unit,
) {
    var searching by rememberSaveable { mutableStateOf(false) }
    var query by rememberSaveable { mutableStateOf("") }
    var openFolder by rememberSaveable { mutableStateOf<String?>(null) }
    var agentsOpen by rememberSaveable { mutableStateOf(true) }
    var projectsOpen by rememberSaveable { mutableStateOf(true) }
    var pinnedOpen by rememberSaveable { mutableStateOf(true) }
    /** The parts of the list that are folded: all of them start open. */
    var folded by rememberSaveable { mutableStateOf(emptyList<String>()) }
    val fold = { key: String -> folded = if (key in folded) folded - key else folded + key }
    var shown by rememberSaveable { mutableStateOf(Shown.ALL) }
    var shownStored by rememberSaveable { mutableIntStateOf(30) }
    var asked by remember { mutableStateOf(false) }
    var doneOpen by rememberSaveable { mutableStateOf(false) }
    var shownActive by rememberSaveable { mutableIntStateOf(30) }
    var shownDone by rememberSaveable { mutableIntStateOf(30) }
    var previewAgentId by remember { mutableStateOf<String?>(null) }
    var editingAgentId by rememberSaveable { mutableStateOf<String?>(null) }

    val focus = remember { FocusRequester() }
    val pull = rememberPullToRefreshState()

    BackHandler(enabled = searching) {
        searching = false
        query = ""
    }
    LaunchedEffect(searching) {
        if (searching) focus.requestFocus()
    }

    val pinned = remember(store.talks, store.pins) {
        store.talks.filter { it.id in store.pins }.sortedByDescending { it.at }
    }
    val unpinned = remember(store.talks, store.pins) {
        store.talks.filter { it.id !in store.pins }.sortedByDescending { it.at }
    }
    val active = remember(unpinned) { unpinned.filter { !it.done } }
    val completed = remember(unpinned) { unpinned.filter { it.done } }
    val projects = store.room?.projects.orEmpty()
    // By the day of now, so that what was today is yesterday after midnight.
    val today = java.time.LocalDate.now()
    val parts = remember(active, store.order, today) { ordered(active, store.order) }
    val opened = remember(store.talks) { store.talks.filter { it.auto }.sortedByDescending { it.at } }

    // What there is no more of is not looked at any longer.
    LaunchedEffect(store.automates, store.stores) { if (shown == Shown.AUTO && !store.automates || shown == Shown.ARCHIVED && !store.stores) shown = Shown.ALL }
    LaunchedEffect(store.order) { shownActive = 30 }
    // Asked for each time they are looked at.
    LaunchedEffect(shown, store.reach == Reach.Here) { if (shown == Shown.ARCHIVED && store.reach == Reach.Here) { asked = false; store.loadArchive(); asked = true } }
    BackHandler(enabled = shown != Shown.ALL && !searching) { shown = Shown.ALL }

    Column(Modifier.fillMaxSize()) {
        HomeTopBar(
            store = store,
            searching = searching,
            query = query,
            focus = focus,
            onQueryChange = { query = it },
            onToggleSearch = {
                searching = !searching
                if (!searching) query = ""
            },
            onOpenSettings = onOpenSettings,
        )

        PullToRefreshBox(
            isRefreshing = false,
            onRefresh = { store.look() },
            modifier = Modifier.weight(1f).fillMaxWidth(),
            state = pull,
            indicator = { PullToRefreshDefaults.LoadingIndicator(pull, false, Modifier.align(Alignment.TopCenter), containerColor = inks.card, color = inks.ink) },
        ) {
            /** The first ones, and the way to more. */
            fun LazyListScope.talks(name: String, all: List<Talk>) {
                val visible = all.take(shownActive)
                itemsIndexed(visible, key = { _, t -> "$name-${t.id}" }) { i, talk ->
                    Box(Modifier.widthIn(max = 640.dp).fillMaxWidth().animateItem().padding(bottom = if (i == visible.lastIndex) 12.dp else ListItemDefaults.SegmentedGap)) {
                        HomeTalkRow(
                            store = store,
                            talk = talk,
                            shapes = segment(i, visible.size),
                            selected = selected?.let { it == talk.id },
                            onClick = { onOpenTalk(talk.id) },
                        )
                    }
                }
                if (all.size > shownActive) item("$name-more") {
                    Box(Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(bottom = 12.dp), contentAlignment = Alignment.Center) {
                        Pill(stringResource(R.string.show_more), { shownActive += 30 })
                    }
                }
            }
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 4.dp, bottom = bottomInset + 24.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                if (store.room != null && store.reach != Reach.Here) {
                    item("reach") { ReachLine(store, Modifier.widthIn(max = 640.dp).fillMaxWidth()) }
                }

                if (store.room == null) {
                    item("waiting") { WaitingView(store, onOpenSettings, Modifier.widthIn(max = 640.dp)) }
                } else if (searching && query.isNotBlank()) {
                    val foundAgents = store.agents.filter { matchesQuery(query, it.name, it.role) }
                    val foundShelves = shelves(store.talks, query)

                    if (foundAgents.isNotEmpty()) {
                        item("sr-agents-h") {
                            Heading(stringResource(R.string.agents), Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(top = 8.dp, bottom = 6.dp))
                        }
                        itemsIndexed(foundAgents, key = { _, a -> "sr-a-${a.id}" }) { i, agent ->
                            Box(Modifier.widthIn(max = 640.dp).fillMaxWidth().animateItem().padding(bottom = if (i == foundAgents.lastIndex) 14.dp else ListItemDefaults.SegmentedGap)) {
                                HomeAgentRow(
                                    agent = agent,
                                    shapes = segment(i, foundAgents.size),
                                    selected = selected?.let { it == agent.id },
                                    onClick = { onOpenTalk(agent.id) },
                                    onLongClick = { previewAgentId = agent.id },
                                )
                            }
                        }
                    }

                    foundShelves.forEach { shelf ->
                        item("sr-h-${shelf.title}") {
                            Heading(stringResource(shelf.title), Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(top = 8.dp, bottom = 6.dp))
                        }
                        itemsIndexed(shelf.talks, key = { _, t -> "sr-t-${t.id}" }) { i, talk ->
                            Box(Modifier.widthIn(max = 640.dp).fillMaxWidth().animateItem().padding(bottom = if (i == shelf.talks.lastIndex) 14.dp else ListItemDefaults.SegmentedGap)) {
                                HomeTalkRow(
                                    store = store,
                                    talk = talk,
                                    shapes = segment(i, shelf.talks.size),
                                    selected = selected?.let { it == talk.id },
                                    onClick = { onOpenTalk(talk.id) },
                                )
                            }
                        }
                    }

                    if (foundAgents.isEmpty() && foundShelves.isEmpty()) {
                        item("sr-empty") {
                            Empty(
                                Icons.Rounded.SearchOff,
                                stringResource(R.string.nothing_found_title, query.trim()),
                                stringResource(R.string.nothing_found_text),
                                Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(top = 64.dp),
                            )
                        }
                    }
                } else {
                    if (store.approvals.isNotEmpty()) {
                        item("asks") {
                            Box(Modifier.widthIn(max = 640.dp).fillMaxWidth().animateItem().padding(bottom = 14.dp)) {
                                WaitingBanner(store = store, onView = onOpenNotices)
                            }
                        }
                    }

                    if (shown == Shown.ALL && store.talks.isEmpty() && store.agents.isEmpty()) {
                        item("empty") {
                            Column(
                                Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(top = 60.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                Empty(Icons.Rounded.AutoAwesome, stringResource(R.string.what_shall_we_do), stringResource(R.string.write_below))
                                Pill(stringResource(R.string.new_conversation), { onNewChat("") }, filled = true)
                            }
                        }
                    }

                    if (store.talks.isNotEmpty() || store.stores || store.automates) item("shelf-bar") {
                        ShelfBar(store, shown, { shown = it }, Modifier.widthIn(max = 640.dp).padding(bottom = 10.dp))
                    }

                    if (shown == Shown.AUTO) {
                        automations(store, "autos" !in folded) { fold("autos") }
                        if (opened.isNotEmpty()) {
                            item("opened-h") { FoldHeader(stringResource(R.string.automations_opened), "opened" !in folded, { fold("opened") }, Modifier.widthIn(max = 640.dp), opened.size) }
                            if ("opened" !in folded) talks("opened", opened)
                        }
                        return@LazyColumn
                    }
                    if (shown == Shown.ARCHIVED) {
                        archived(store, asked, shownStored, { shownStored += 30 }, onOpenTalk)
                        return@LazyColumn
                    }

                    if (store.agents.isNotEmpty() || store.editable) {
                        item("agents-h") {
                            FoldHeader(
                                title = stringResource(R.string.agents),
                                expanded = agentsOpen,
                                onToggle = { agentsOpen = !agentsOpen },
                                modifier = Modifier.widthIn(max = 640.dp),
                                count = store.agents.size.takeIf { it > 0 },
                                trailing = if (store.editable) {
                                    { Round(Icons.Rounded.Add, stringResource(R.string.new_agent), { editingAgentId = "" }) }
                                } else null,
                            )
                        }
                        if (agentsOpen) {
                            itemsIndexed(store.agents, key = { _, a -> "agent-${a.id}" }) { i, agent ->
                                Box(Modifier.widthIn(max = 640.dp).fillMaxWidth().animateItem().padding(bottom = if (i == store.agents.lastIndex) 12.dp else ListItemDefaults.SegmentedGap)) {
                                    HomeAgentRow(
                                        agent = agent,
                                        shapes = segment(i, store.agents.size),
                                        selected = selected?.let { it == agent.id },
                                        onClick = { onOpenTalk(agent.id) },
                                        onLongClick = { previewAgentId = agent.id },
                                    )
                                }
                            }
                        }
                    }

                    val tune = store.room?.tune?.takeIf { it.playing && store.reach == Reach.Here && !it.over(System.currentTimeMillis() / 1000.0) }
                    if (tune != null) item("tune") {
                        Box(Modifier.widthIn(max = 640.dp).fillMaxWidth().animateItem().padding(top = 4.dp, bottom = 10.dp)) { SongStrip(tune) }
                    }

                    if (projects.isNotEmpty()) {
                        item("projects-h") {
                            FoldHeader(
                                title = stringResource(R.string.projects),
                                expanded = projectsOpen,
                                onToggle = { projectsOpen = !projectsOpen },
                                modifier = Modifier.widthIn(max = 640.dp),
                                count = projects.size,
                            )
                        }
                        if (projectsOpen) {
                            projects.forEachIndexed { idx, project ->
                                val inside = store.talks.filter { it.project == project.name }.sortedByDescending { it.at }
                                val unfolded = openFolder == project.id
                                item("proj-${project.id}") {
                                    Box(
                                        Modifier.widthIn(max = 640.dp).fillMaxWidth().animateItem()
                                            .padding(bottom = if (!unfolded && idx == projects.lastIndex) 12.dp else ListItemDefaults.SegmentedGap),
                                    ) {
                                        ProjectActions(store, project, inside.size, { onNewChat(project.id) }) { hold -> ProjectRow(
                                            onLongClick = hold,
                                            project = project,
                                            count = inside.size,
                                            expanded = unfolded,
                                            shapes = segment(idx, projects.size),
                                            onToggle = { openFolder = if (unfolded) null else project.id },
                                        ) }
                                    }
                                }
                                if (unfolded) {
                                    val totalRows = inside.size + 1
                                    itemsIndexed(inside, key = { _, t -> "proj-${project.id}-${t.id}" }) { i, talk ->
                                        Box(
                                            Modifier.widthIn(max = 640.dp).fillMaxWidth().animateItem()
                                                .padding(start = 18.dp, bottom = ListItemDefaults.SegmentedGap),
                                        ) {
                                            HomeTalkRow(
                                                store = store,
                                                talk = talk,
                                                shapes = segment(i, totalRows),
                                                selected = selected?.let { it == talk.id },
                                                onClick = { onOpenTalk(talk.id) },
                                            )
                                        }
                                    }
                                    item("proj-new-${project.id}") {
                                        Box(
                                            Modifier.widthIn(max = 640.dp).fillMaxWidth().animateItem()
                                                .padding(start = 18.dp, bottom = if (idx == projects.lastIndex) 12.dp else 8.dp),
                                        ) {
                                            SegmentedListItem(
                                                onClick = { onNewChat(project.id) },
                                                shapes = segment(totalRows - 1, totalRows),
                                                modifier = Modifier.fillMaxWidth(),
                                                colors = rows(),
                                                leadingContent = { Icon(Icons.Rounded.Add, null, Modifier.size(20.dp), inks.soft) },
                                            ) {
                                                Text(stringResource(R.string.new_in_folder), style = MaterialTheme.typography.bodyMedium, color = inks.soft)
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    if (pinned.isNotEmpty()) {
                        item("pinned-h") {
                            FoldHeader(
                                title = stringResource(R.string.pinned),
                                expanded = pinnedOpen,
                                onToggle = { pinnedOpen = !pinnedOpen },
                                modifier = Modifier.widthIn(max = 640.dp),
                                count = pinned.size,
                            )
                        }
                        if (pinnedOpen) {
                            itemsIndexed(pinned, key = { _, t -> "pin-${t.id}" }) { i, talk ->
                                Box(Modifier.widthIn(max = 640.dp).fillMaxWidth().animateItem().padding(bottom = if (i == pinned.lastIndex) 12.dp else ListItemDefaults.SegmentedGap)) {
                                    HomeTalkRow(
                                        store = store,
                                        talk = talk,
                                        shapes = segment(i, pinned.size),
                                        selected = selected?.let { it == talk.id },
                                        onClick = { onOpenTalk(talk.id) },
                                    )
                                }
                            }
                        }
                    }

                    if (store.talks.isNotEmpty()) {
                        val add: @Composable () -> Unit = { Round(Icons.Rounded.EditNote, stringResource(R.string.new_conversation), { onNewChat("") }) }
                        if (active.isEmpty()) {
                            item("active-h") { FoldHeader(stringResource(R.string.active), "active" !in folded, { fold("active") }, Modifier.widthIn(max = 640.dp), 0, add) }
                            if ("active" !in folded) item("active-done") {
                                Text(
                                    stringResource(R.string.everything_done),
                                    Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = inks.soft,
                                )
                            }
                        }
                        parts.forEachIndexed { i, part ->
                            item("${part.key}-h") {
                                // The way to a new one stays at the top of them all.
                                FoldHeader(part.project.ifEmpty { stringResource(part.title) }, part.key !in folded, { fold(part.key) }, Modifier.widthIn(max = 640.dp), part.talks.size, if (i == 0) add else null)
                            }
                            if (part.key !in folded) talks(part.key, part.talks)
                        }

                        if (completed.isNotEmpty()) {
                            item("done-h") {
                                FoldHeader(
                                    title = stringResource(R.string.completed_talks),
                                    expanded = doneOpen,
                                    onToggle = { doneOpen = !doneOpen },
                                    modifier = Modifier.widthIn(max = 640.dp),
                                    count = completed.size,
                                )
                            }
                            if (doneOpen) {
                                val visibleDone = completed.take(shownDone)
                                itemsIndexed(visibleDone, key = { _, t -> "done-${t.id}" }) { i, talk ->
                                    Box(Modifier.widthIn(max = 640.dp).fillMaxWidth().animateItem().padding(bottom = if (i == visibleDone.lastIndex) 12.dp else ListItemDefaults.SegmentedGap)) {
                                        HomeTalkRow(
                                            store = store,
                                            talk = talk,
                                            shapes = segment(i, visibleDone.size),
                                            selected = selected?.let { it == talk.id },
                                            onClick = { onOpenTalk(talk.id) },
                                        )
                                    }
                                }
                                if (completed.size > shownDone) {
                                    item("done-more") {
                                        Box(Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(bottom = 12.dp), contentAlignment = Alignment.Center) {
                                            Pill(stringResource(R.string.show_more), { shownDone += 30 })
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    val previewAgent = previewAgentId?.let { id -> store.agents.find { it.id == id } }
    if (previewAgent != null) {
        AgentPreviewSheet(
            agent = previewAgent,
            editable = store.editable,
            onOpen = {
                previewAgentId = null
                onOpenTalk(previewAgent.id)
            },
            onEdit = {
                previewAgentId = null
                editingAgentId = previewAgent.id
            },
            onDismiss = { previewAgentId = null },
        )
    }

    editingAgentId?.let { editId ->
        AgentEditorDialog(
            store = store,
            id = editId,
            onDismiss = { editingAgentId = null },
        )
    }
}

@Composable private fun HomeTopBar(
    store: Store,
    searching: Boolean,
    query: String,
    focus: FocusRequester,
    onQueryChange: (String) -> Unit,
    onToggleSearch: () -> Unit,
    onOpenSettings: () -> Unit,
) {
    Box(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp), contentAlignment = Alignment.Center) {
        AnimatedContent(
            targetState = searching,
            modifier = Modifier.widthIn(max = 640.dp).fillMaxWidth(),
            transitionSpec = { fadeIn(soft()) togetherWith fadeOut(soft()) },
            label = "homeTopBar",
        ) { active ->
            if (active) {
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Surface(
                        modifier = Modifier.weight(1f).height(46.dp),
                        shape = CircleShape,
                        color = inks.card,
                        shadowElevation = 2.dp,
                        border = BorderStroke(1.dp, inks.line),
                    ) {
                        Row(
                            Modifier.fillMaxSize().padding(start = 16.dp, end = 6.dp),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(Icons.Rounded.Search, null, Modifier.size(20.dp), inks.soft)
                            Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                                if (query.isEmpty()) {
                                    Text(stringResource(R.string.search), style = MaterialTheme.typography.bodyLarge, color = inks.faint)
                                }
                                BasicTextField(
                                    value = query,
                                    onValueChange = onQueryChange,
                                    modifier = Modifier.fillMaxWidth().focusRequester(focus),
                                    singleLine = true,
                                    textStyle = MaterialTheme.typography.bodyLarge.copy(color = inks.ink),
                                    cursorBrush = SolidColor(inks.ink),
                                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                                    keyboardActions = KeyboardActions(onSearch = {}),
                                )
                            }
                            if (query.isNotEmpty()) {
                                IconButton(onClick = { onQueryChange("") }, modifier = Modifier.size(36.dp)) {
                                    Icon(Icons.Rounded.Cancel, stringResource(R.string.clear_search), Modifier.size(18.dp), inks.soft)
                                }
                            }
                        }
                    }
                    Surface(
                        onClick = onToggleSearch,
                        shape = CircleShape,
                        color = inks.card,
                        shadowElevation = 2.dp,
                        border = BorderStroke(1.dp, inks.line),
                        modifier = Modifier.size(46.dp),
                    ) {
                        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                            Icon(Icons.Rounded.Close, stringResource(R.string.close_search), Modifier.size(20.dp), inks.ink)
                        }
                    }
                }
            } else {
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    SettingsButton(store = store, onClick = onOpenSettings)
                    Text(
                        stringResource(R.string.conversations),
                        Modifier.weight(1f).semantics { heading() },
                        style = MaterialTheme.typography.titleLarge,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Surface(
                        onClick = onToggleSearch,
                        shape = CircleShape,
                        color = inks.card,
                        shadowElevation = 2.dp,
                        border = BorderStroke(1.dp, inks.line),
                        modifier = Modifier.size(46.dp),
                    ) {
                        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                            Icon(Icons.Rounded.Search, stringResource(R.string.search), Modifier.size(22.dp), inks.ink)
                        }
                    }
                }
            }
        }
    }
}

/** Top banner summarizing pending approvals with overlapping avatars and a View action pill. */
@Composable private fun WaitingBanner(store: Store, onView: () -> Unit) {
    val count = store.approvals.size
    val talkIds = remember(store.approvals) { store.approvals.map { it.talk }.distinct().take(3) }
    val shape = RoundedCornerShape(28.dp)
    Surface(
        onClick = onView,
        modifier = Modifier.fillMaxWidth(),
        shape = shape,
        color = inks.card,
        shadowElevation = 2.dp,
        border = BorderStroke(1.dp, inks.line),
    ) {
        Row(
            Modifier.fillMaxWidth().padding(start = 10.dp, end = 12.dp, top = 11.dp, bottom = 11.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy((-10).dp), verticalAlignment = Alignment.CenterVertically) {
                talkIds.forEach { id ->
                    val agent = store.agent(id)
                    if (agent != null) {
                        Box(Modifier.background(inks.card, CircleShape).padding(2.dp)) {
                            AgentAvatar(agent, 32.dp)
                        }
                    } else {
                        val seed = store.talk(id)?.let(::talkSeed) ?: id
                        Box(Modifier.background(inks.card, RoundedCornerShape(14.dp)).padding(2.dp)) {
                            AgentFace(seed, 32.dp)
                        }
                    }
                }
            }
            AnimatedContent(
                targetState = count,
                modifier = Modifier.weight(1f),
                transitionSpec = { fadeIn(soft()) togetherWith fadeOut(soft()) },
                label = "waitingCount",
            ) { n ->
                Text(
                    pluralStringResource(R.plurals.waiting_things, n, n),
                    style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Box(
                Modifier.clip(CircleShape).background(inks.ink).padding(horizontal = 18.dp, vertical = 9.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(stringResource(R.string.view), style = MaterialTheme.typography.labelLarge, color = inks.card)
            }
        }
    }
}

@Composable private fun ProjectRow(
    project: Project,
    count: Int,
    expanded: Boolean,
    shapes: ListItemShapes,
    onLongClick: () -> Unit,
    onToggle: () -> Unit,
) {
    val turn by animateFloatAsState(if (expanded) 90f else 0f, soft(), label = "projTurn")
    val state = stringResource(if (expanded) R.string.folder_open else R.string.folder_closed)
    SegmentedListItem(
        onClick = onToggle,
        onLongClick = onLongClick,
        onLongClickLabel = stringResource(R.string.more_options),
        shapes = shapes,
        modifier = Modifier.fillMaxWidth().semantics(mergeDescendants = true) { stateDescription = state },
        colors = rows(),
        leadingContent = {
            Icon(if (expanded) Icons.Rounded.FolderOpen else Icons.Rounded.Folder, null, Modifier.size(22.dp), inks.ink)
        },
        trailingContent = {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                if (count > 0) {
                    Text("$count", style = MaterialTheme.typography.bodyMedium.copy(fontFeatureSettings = "tnum"), color = inks.soft)
                }
                Icon(Icons.Rounded.ChevronRight, null, Modifier.size(18.dp).graphicsLayer { rotationZ = turn }, inks.soft)
            }
        },
    ) {
        Text(project.name, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** Conversation row for Chats & Notices with avatar, status indicator, unread dot, time and long-press menu (Pin / Stop). */
@Composable fun HomeTalkRow(
    store: Store,
    talk: Talk,
    shapes: ListItemShapes,
    modifier: Modifier = Modifier,
    selected: Boolean? = null,
    colors: ListItemColors = rows(),
    onClick: () -> Unit,
) {
    val haptic = LocalHapticFeedback.current
    val state = stringResource(if (talk.failed) R.string.part_failed else talk.status.title) + if (talk.news && talk.status != Status.READY) stringResource(R.string.and_unread) else ""
    val longLabel = stringResource(R.string.more_options)

    val leading: @Composable () -> Unit = {
        AgentFace(talkSeed(talk), 30.dp)
    }
    val trailing: @Composable () -> Unit = {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            if (talk.status == Status.WORKING || talk.status == Status.NEEDS) StatusSign(talk.status) else if (talk.failed) FailedSign()
            if (talk.unread) Box(Modifier.size(8.dp).clip(CircleShape).background(inks.ink))
            Text(
                relative(talk.at, System.currentTimeMillis() / 1000).words(LocalResources.current),
                style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                color = inks.faint,
            )
        }
    }
    val content: @Composable () -> Unit = {
        Text(
            talk.title,
            style = MaterialTheme.typography.bodyLarge.copy(fontWeight = if (talk.unread) FontWeight.SemiBold else FontWeight.Normal),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }

    TalkActions(store, talk, modifier) { hold ->
        val openMenu = { haptic.performHapticFeedback(HapticFeedbackType.LongPress); hold() }
        val rowMod = Modifier.fillMaxWidth().semantics(mergeDescendants = true) { stateDescription = state }
        if (selected == null) {
            SegmentedListItem(
                onClick = onClick,
                shapes = shapes,
                modifier = rowMod,
                leadingContent = leading,
                trailingContent = trailing,
                onLongClick = openMenu,
                onLongClickLabel = longLabel,
                colors = colors,
                content = content,
            )
        } else {
            SegmentedListItem(
                selected = selected,
                onClick = onClick,
                shapes = shapes,
                modifier = rowMod,
                leadingContent = leading,
                trailingContent = trailing,
                onLongClick = openMenu,
                onLongClickLabel = longLabel,
                colors = colors,
                content = content,
            )
        }
    }
}

/** Agent row with avatar + provider mark badge, live status line or role, and long-press preview trigger. */
@Composable fun HomeAgentRow(
    agent: Agent,
    shapes: ListItemShapes,
    modifier: Modifier = Modifier,
    selected: Boolean? = null,
    colors: ListItemColors = rows(),
    onClick: () -> Unit,
    onLongClick: () -> Unit,
) {
    val haptic = LocalHapticFeedback.current
    val state = stringResource(agent.status.title)
    val longLabel = stringResource(R.string.more_options)
    val second = if (agent.status != Status.IDLE && agent.line.isNotEmpty()) agent.line else agent.role.ifEmpty { agent.model }
    val needsColor = if (agent.status == Status.NEEDS) inks.ink else inks.soft
    // Its face says it works; with no motion, a sign does.
    val sign: (@Composable () -> Unit)? = if (agent.status == Status.WORKING && LocalReduced.current || agent.status == Status.NEEDS) ({ StatusSign(agent.status) }) else null
    val leading: @Composable () -> Unit = { AgentAvatar(agent, 36.dp, work = agent.status == Status.WORKING) }
    val below: @Composable () -> Unit = { Text(second, style = MaterialTheme.typography.bodySmall, color = needsColor, maxLines = 1, overflow = TextOverflow.Ellipsis) }
    val words: @Composable () -> Unit = { Text(agent.name, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis) }
    val triggerLong = {
        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
        onLongClick()
    }
    val rowMod = modifier.fillMaxWidth().semantics(mergeDescendants = true) { if (agent.status != Status.IDLE) stateDescription = state }
    if (selected == null) {
        SegmentedListItem(
            onClick = onClick,
            shapes = shapes,
            modifier = rowMod,
            leadingContent = leading,
            trailingContent = sign,
            supportingContent = below,
            onLongClick = triggerLong,
            onLongClickLabel = longLabel,
            colors = colors,
            content = words,
        )
    } else {
        SegmentedListItem(
            selected = selected,
            onClick = onClick,
            shapes = shapes,
            modifier = rowMod,
            leadingContent = leading,
            trailingContent = sign,
            supportingContent = below,
            onLongClick = triggerLong,
            onLongClickLabel = longLabel,
            colors = colors,
            content = words,
        )
    }
}

/** Long-press preview sheet for an agent: avatar, model, role, recent token spending bars, Edit and Open chat CTAs. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable private fun AgentPreviewSheet(
    agent: Agent,
    editable: Boolean,
    onOpen: () -> Unit,
    onEdit: () -> Unit,
    onDismiss: () -> Unit,
) {
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = inks.card,
        contentColor = inks.ink,
    ) {
        Column(
            Modifier.fillMaxWidth().navigationBarsPadding().padding(horizontal = 24.dp).padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                AgentAvatar(agent, 48.dp)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(agent.name, style = MaterialTheme.typography.titleLarge)
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                        agent.client?.takeIf { it.isNotEmpty() }?.let { ClientMark(it, 15.dp) }
                        Text(agent.model, style = MaterialTheme.typography.bodySmall, color = inks.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
            if (agent.role.isNotEmpty()) {
                Text(agent.role, style = MaterialTheme.typography.bodyMedium, color = inks.soft)
            }
            HorizontalDivider(color = inks.line)
            AgentTokensBar(agent.spent ?: Spending())
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                if (editable) {
                    Pill(stringResource(R.string.edit_action), onEdit, Modifier.weight(1f), icon = Icons.Rounded.Tune)
                }
                Pill(stringResource(R.string.open_chat), onOpen, Modifier.weight(1f), filled = true, icon = Icons.Rounded.ChatBubble)
            }
        }
    }
}

@Composable private fun AgentTokensBar(spent: Spending) {
    val bars = spent.bars
    val most = (bars.maxOrNull() ?: 1).coerceAtLeast(1)
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(stringResource(R.string.tokens), Modifier.weight(1f), style = MaterialTheme.typography.labelMedium, color = inks.soft)
            if (spent.total > 0) {
                Text(shortTokens(spent.total), style = MaterialTheme.typography.labelLarge.copy(fontFeatureSettings = "tnum"))
            } else {
                Text(stringResource(if (spent.now) R.string.counting else R.string.no_spend_yet), style = MaterialTheme.typography.labelMedium, color = inks.faint)
            }
        }
        if (spent.total > 0 && bars.isNotEmpty()) {
            val slots = 16
            val lineColor = inks.line
            Row(
                Modifier.fillMaxWidth().height(54.dp).drawBehind {
                    drawLine(lineColor, androidx.compose.ui.geometry.Offset(0f, size.height), androidx.compose.ui.geometry.Offset(size.width, size.height), strokeWidth = 1.dp.toPx())
                }.padding(bottom = 2.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalAlignment = Alignment.Bottom,
            ) {
                bars.takeLast(slots).forEachIndexed { i, value ->
                    val last = i == bars.takeLast(slots).lastIndex
                    val frac = (value.toFloat() / most.toFloat()).coerceIn(0.06f, 1f)
                    Box(
                        Modifier.weight(1f).fillMaxHeight(frac)
                            .clip(RoundedCornerShape(topStart = 3.dp, topEnd = 3.dp))
                            .background(if (last) inks.ink else inks.ink.copy(alpha = 0.18f)),
                    )
                }
                val empty = (slots - bars.size).coerceAtLeast(0)
                repeat(empty) { Spacer(Modifier.weight(1f)) }
            }
            if (spent.tasks > 0) {
                Text(
                    pluralStringResource(R.plurals.agent_tasks, spent.tasks, spent.tasks),
                    style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                    color = inks.soft,
                )
            }
        }
    }
}
