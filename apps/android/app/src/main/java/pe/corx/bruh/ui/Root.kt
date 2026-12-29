// The app: pairing until connected, then four floating destinations (Chats, Tasks, Limits, Notices) with Settings apart.
package pe.corx.bruh.ui

import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlin.coroutines.cancellation.CancellationException
import pe.corx.bruh.R
import pe.corx.bruh.Store
import pe.corx.bruh.scenery.BackdropView
import pe.corx.bruh.scenery.SceneryTouch
import pe.corx.bruh.scenery.observeSceneryTouch

enum class Tab(val title: Int) {
    CHATS(R.string.tab_chats),
    TASKS(R.string.tab_tasks),
    LIMITS(R.string.tab_limits),
    NOTICES(R.string.tab_notices),
}

@Composable fun Root(store: Store) {
    val haptic = LocalHapticFeedback.current
    var waiting by remember { mutableIntStateOf(store.approvals.size) }
    LaunchedEffect(store.approvals.size) {
        if (store.approvals.size > waiting) haptic.performHapticFeedback(HapticFeedbackType.LongPress)
        waiting = store.approvals.size
    }
    Box(Modifier.fillMaxSize().background(inks.paper)) {
        Crossfade(store.pairing == null, animationSpec = soft(), label = "paired") { unpaired ->
            if (unpaired) {
                if (store.welcomed) PairView(store) else WelcomeView(store)
            } else {
                Shell(store)
            }
        }
        Locating(store)
        NoticeView(store, Modifier.align(Alignment.TopCenter))
    }
}

private const val BACK_MS = 300

@OptIn(ExperimentalLayoutApi::class)
@Composable private fun Shell(store: Store) {
    var tab by rememberSaveable { mutableStateOf(Tab.CHATS) }
    var openTalk by rememberSaveable { mutableStateOf<String?>(null) }
    var newProject by rememberSaveable { mutableStateOf<String?>(null) }
    var fromTasks by rememberSaveable { mutableStateOf(false) }
    var settings by rememberSaveable { mutableStateOf(false) }
    var showWelcome by rememberSaveable { mutableStateOf(false) }
    var shellTouch by remember { mutableStateOf<SceneryTouch?>(null) }

    val openExisting: (String, Boolean) -> Unit = { id, inTasks ->
        openTalk = id
        newProject = null
        fromTasks = inTasks
        store.choose(id)
    }
    val openNew: (String) -> Unit = { projectId ->
        openTalk = null
        newProject = projectId
        fromTasks = false
    }
    val closeDetail: () -> Unit = {
        openTalk = null
        newProject = null
    }
    val goTab: (Tab) -> Unit = { next ->
        tab = next
    }

    val detailKey: String? = openTalk?.let { "talk:$it" } ?: newProject?.let { "new:$it" }
    val writing = WindowInsets.isImeVisible

    val tabIcon = @Composable { item: Tab ->
        val selected = item == tab
        BadgedBox(
            badge = {
                if (item == Tab.NOTICES && store.approvals.isNotEmpty()) {
                    Badge(containerColor = inks.ink, contentColor = inks.card) {
                        Text("${store.approvals.size}")
                    }
                }
            },
        ) {
            Icon(
                when (item) {
                    Tab.CHATS -> if (selected) Icons.Rounded.ChatBubble else Icons.Outlined.ChatBubbleOutline
                    Tab.TASKS -> if (selected) Icons.Rounded.CheckCircle else Icons.Outlined.CheckCircle
                    Tab.LIMITS -> Icons.Rounded.BarChart
                    Tab.NOTICES -> if (selected) Icons.Rounded.Notifications else Icons.Outlined.NotificationsNone
                },
                contentDescription = null,
            )
        }
    }

    BoxWithConstraints(Modifier.fillMaxSize()) {
        val wide = maxWidth >= 720.dp
        val bottomInset = if (wide) 0.dp else 92.dp
        val kept = rememberSaveableStateHolder()

        val listScreen: @Composable (Modifier) -> Unit = { modifier ->
            Box(modifier) {
                kept.SaveableStateProvider(tab.name) {
                    when (tab) {
                        Tab.CHATS -> HomeScreen(
                            store = store,
                            bottomInset = bottomInset,
                            selected = if (wide) openTalk else null,
                            onOpenTalk = { openExisting(it, false) },
                            onNewChat = { openNew(it) },
                            onOpenNotices = { goTab(Tab.NOTICES) },
                            onOpenSettings = { settings = true },
                        )
                        Tab.TASKS -> TasksScreen(
                            store = store,
                            bottomInset = bottomInset,
                            selected = if (wide) openTalk else null,
                            onOpenTalk = { openExisting(it, true) },
                            onNewTask = { openNew("") },
                            onOpenSettings = { settings = true },
                        )
                        Tab.LIMITS -> LimitsScreen(
                            store = store,
                            bottomInset = bottomInset,
                            onOpenSettings = { settings = true },
                        )
                        Tab.NOTICES -> NoticesScreen(
                            store = store,
                            bottomInset = bottomInset,
                            selected = if (wide) openTalk else null,
                            onOpenTalk = { openExisting(it, false) },
                            onOpenSettings = { settings = true },
                        )
                    }
                }
            }
        }

        if (wide) {
            Box(Modifier.fillMaxSize().observeSceneryTouch { shellTouch = it }) {
                BackdropView(kind = store.backdrop, touch = shellTouch, modifier = Modifier.matchParentSize())
                Row(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing)) {
                    WideNavigationRail(
                        colors = WideNavigationRailDefaults.colors(containerColor = Color.Transparent),
                        windowInsets = WindowInsets(0, 0, 0, 0),
                        header = {
                            Box(Modifier.padding(top = 12.dp, bottom = 16.dp), contentAlignment = Alignment.Center) {
                                SettingsButton(store, onClick = { settings = true })
                            }
                        },
                        arrangement = Arrangement.Center,
                    ) {
                        Tab.entries.forEach { item ->
                            WideNavigationRailItem(
                                selected = item == tab,
                                onClick = { goTab(item) },
                                icon = { tabIcon(item) },
                                label = { Text(stringResource(item.title)) },
                                railExpanded = false,
                            )
                        }
                    }
                    VerticalDivider()
                    if (tab == Tab.LIMITS) {
                        listScreen(Modifier.weight(1f).fillMaxHeight())
                    } else {
                        listScreen(Modifier.width(360.dp).fillMaxHeight())
                        VerticalDivider()
                        Box(Modifier.weight(1f).fillMaxHeight().imePadding()) {
                            val talkId = openTalk
                            val projectId = newProject
                            when {
                                talkId != null -> key(talkId) {
                                    ConversationDetail(
                                        store = store,
                                        first = talkId,
                                        alone = false,
                                        paged = fromTasks,
                                        onSelect = { openTalk = it; store.choose(it) },
                                        onClose = closeDetail,
                                    )
                                }
                                projectId != null -> key("new:$projectId") {
                                    NewChatDetail(
                                        store = store,
                                        initialProject = projectId,
                                        alone = false,
                                        onCreated = { id -> openExisting(id, false) },
                                        onClose = closeDetail,
                                    )
                                }
                                else -> Empty(
                                    Icons.Rounded.AutoAwesome,
                                    stringResource(R.string.choose_task),
                                    stringResource(R.string.inside_here),
                                    Modifier.fillMaxSize(),
                                )
                            }
                        }
                    }
                }
            }
        } else {
            val seek = remember { SeekableTransitionState(detailKey) }
            val reduced = LocalReduced.current
            LaunchedEffect(detailKey) { seek.animateTo(detailKey) }
            PredictiveBackHandler(detailKey != null) { progress ->
                try {
                    progress.collect { if (!reduced) seek.seekTo(it.progress, null) }
                    closeDetail()
                } catch (cancelled: CancellationException) {
                    seek.animateTo(detailKey)
                    throw cancelled
                }
            }
            val move = MaterialTheme.motionScheme.defaultSpatialSpec<IntOffset>()
            val fade = MaterialTheme.motionScheme.defaultEffectsSpec<Float>()

            Box(Modifier.fillMaxSize().background(inks.paper)) {
                rememberTransition(seek, "route").AnimatedContent(
                    modifier = Modifier.fillMaxSize(),
                    transitionSpec = {
                        if (targetState != null) {
                            (slideInHorizontally(move) { it / 4 } + fadeIn(fade)) togetherWith fadeOut(fade, targetAlpha = 0.6f)
                        } else {
                            ContentTransform(
                                fadeIn(tween(BACK_MS), initialAlpha = 0.6f),
                                slideOutHorizontally(tween(BACK_MS)) { it / 6 } +
                                    scaleOut(tween(BACK_MS), 0.9f) +
                                    fadeOut(tween(BACK_MS / 3, delayMillis = BACK_MS * 2 / 3)),
                                targetContentZIndex = -1f,
                            )
                        }
                    },
                    contentKey = { it != null },
                ) { active ->
                    val aside by transition.animateFloat({ tween(BACK_MS) }, "aside") {
                        if (it == EnterExitState.PostExit) 1f else 0f
                    }
                    if (active == null) {
                        Box(Modifier.fillMaxSize().observeSceneryTouch { shellTouch = it }) {
                            BackdropView(kind = store.backdrop, touch = shellTouch, modifier = Modifier.matchParentSize())
                            Box(Modifier.fillMaxSize().statusBarsPadding()) {
                                listScreen(Modifier.fillMaxSize())
                            }
                        }
                    } else {
                        Box(
                            Modifier
                                .fillMaxSize()
                                .graphicsLayer {
                                    shape = RoundedCornerShape(32.dp.toPx() * aside)
                                    clip = aside > 0f
                                    shadowElevation = 12.dp.toPx() * aside
                                }
                                .background(inks.paper)
                                .windowInsetsPadding(WindowInsets.safeDrawing.exclude(WindowInsets.ime))
                                .imePadding(),
                        ) {
                            when {
                                active.startsWith("talk:") -> {
                                    val id = active.removePrefix("talk:")
                                    ConversationDetail(
                                        store = store,
                                        first = id,
                                        alone = true,
                                        paged = fromTasks,
                                        onSelect = { openTalk = it; store.choose(it) },
                                        onClose = closeDetail,
                                    )
                                }
                                active.startsWith("new:") -> {
                                    val projectId = active.removePrefix("new:")
                                    NewChatDetail(
                                        store = store,
                                        initialProject = projectId,
                                        alone = true,
                                        onCreated = { id -> openExisting(id, false) },
                                        onClose = closeDetail,
                                    )
                                }
                            }
                        }
                    }
                }

                // Floating Material 3 navigation capsule over the four list screens; hides on detail or keyboard.
                val showBar = detailKey == null && !writing
                val spatial = MaterialTheme.motionScheme.defaultSpatialSpec<IntOffset>()
                AnimatedVisibility(
                    visible = showBar,
                    modifier = Modifier.align(Alignment.BottomCenter),
                    enter = slideInVertically(spatial) { it } + fadeIn(soft()),
                    exit = if (writing) ExitTransition.None else slideOutVertically(spatial) { it } + fadeOut(soft()),
                ) {
                    FloatingNavBar(
                        current = tab,
                        approvals = store.approvals.size,
                        onSelect = goTab,
                    )
                }
            }
        }
    }

    if (settings) {
        SettingsSheet(
            store = store,
            onShowWelcome = { showWelcome = true },
            onDismiss = { settings = false },
        )
    }

    if (showWelcome) {
        Dialog(
            onDismissRequest = { showWelcome = false },
            properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
        ) {
            WelcomeView(store = store, onClose = { showWelcome = false })
        }
    }
}

/** Floating Material 3 Expressive capsule navigation bar with four destinations and an approval badge on Notices. */
@Composable private fun FloatingNavBar(
    current: Tab,
    approvals: Int,
    onSelect: (Tab) -> Unit,
) {
    val haptic = LocalHapticFeedback.current
    Box(
        Modifier
            .fillMaxWidth()
            .background(Brush.verticalGradient(listOf(Color.Transparent, inks.paper.copy(alpha = 0.68f), inks.paper.copy(alpha = 0.92f))))
            .navigationBarsPadding()
            .padding(horizontal = 16.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Surface(
            modifier = Modifier.widthIn(max = 420.dp),
            shape = CircleShape,
            color = inks.card,
            shadowElevation = 8.dp,
            border = BorderStroke(1.dp, inks.line),
        ) {
            Row(
                Modifier.padding(horizontal = 6.dp, vertical = 5.dp),
                horizontalArrangement = Arrangement.spacedBy(2.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Tab.entries.forEach { item ->
                    val selected = item == current
                    val pillColor by animateColorAsState(
                        if (selected) inks.ink.copy(alpha = 0.09f) else Color.Transparent,
                        soft(),
                        label = "tabPill",
                    )
                    val tint by animateColorAsState(
                        if (selected) inks.ink else inks.soft,
                        soft(),
                        label = "tabTint",
                    )
                    val scale by animateFloatAsState(if (selected) 1.04f else 1f, lively(), label = "tabScale")
                    val title = stringResource(item.title)
                    Box(
                        Modifier
                            .weight(1f)
                            .clip(CircleShape)
                            .background(pillColor)
                            .clickable(
                                interactionSource = remember { MutableInteractionSource() },
                                indication = ripple(bounded = true),
                                role = Role.Tab,
                                onClick = {
                                    if (!selected) {
                                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                        onSelect(item)
                                    }
                                },
                            )
                            .semantics {
                                this.selected = selected
                                contentDescription = title
                            }
                            .padding(vertical = 8.dp, horizontal = 4.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(2.dp),
                        ) {
                            Box(Modifier.graphicsLayer { scaleX = scale; scaleY = scale }) {
                                BadgedBox(
                                    badge = {
                                        if (item == Tab.NOTICES && approvals > 0) {
                                            Badge(containerColor = inks.ink, contentColor = inks.card) {
                                                Text("$approvals")
                                            }
                                        }
                                    },
                                ) {
                                    Icon(
                                        when (item) {
                                            Tab.CHATS -> if (selected) Icons.Rounded.ChatBubble else Icons.Outlined.ChatBubbleOutline
                                            Tab.TASKS -> if (selected) Icons.Rounded.CheckCircle else Icons.Outlined.CheckCircle
                                            Tab.LIMITS -> Icons.Rounded.BarChart
                                            Tab.NOTICES -> if (selected) Icons.Rounded.Notifications else Icons.Outlined.NotificationsNone
                                        },
                                        contentDescription = null,
                                        modifier = Modifier.size(21.dp),
                                        tint = tint,
                                    )
                                }
                            }
                            Text(
                                title,
                                style = MaterialTheme.typography.labelSmall.copy(
                                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                                ),
                                color = tint,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
        }
    }
}
