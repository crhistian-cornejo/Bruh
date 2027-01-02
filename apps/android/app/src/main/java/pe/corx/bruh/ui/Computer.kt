// Settings sheet: paired computer, agents, notifications, sounds, appearance, welcome tour, version and unpairing.
package pe.corx.bruh.ui

import android.Manifest
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.RequiresApi
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import pe.corx.bruh.R
import pe.corx.bruh.Reach
import pe.corx.bruh.Store
import pe.corx.bruh.device.Sounds
import pe.corx.bruh.link.Notices
import pe.corx.bruh.logic.isRelay
import pe.corx.bruh.logic.isTailscale
import pe.corx.bruh.scenery.BackdropPicker

private enum class SettingsPage { MAIN, BACKDROP, SOUNDS }

@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable fun SettingsSheet(
    store: Store,
    onShowWelcome: () -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var page by rememberSaveable { mutableStateOf(SettingsPage.MAIN) }
    var pairing by rememberSaveable { mutableStateOf(false) }
    var editingAgentId by rememberSaveable { mutableStateOf<String?>(null) }

    LaunchedEffect(Unit) { store.play(Sounds.Kind.OPEN) }

    ModalBottomSheet(
        onDismissRequest = { store.play(Sounds.Kind.CLOSE); onDismiss() },
        sheetState = sheetState,
        containerColor = inks.paper,
        contentColor = inks.ink,
    ) {
        BackHandler(enabled = page != SettingsPage.MAIN) { page = SettingsPage.MAIN }
        AnimatedContent(
            targetState = page,
            transitionSpec = {
                if (targetState != SettingsPage.MAIN) {
                    (slideInHorizontally(soft()) { it / 3 } + fadeIn(soft())) togetherWith fadeOut(soft())
                } else {
                    fadeIn(soft()) togetherWith (slideOutHorizontally(soft()) { it / 3 } + fadeOut(soft()))
                }
            },
            label = "settingsPage",
        ) { current ->
            when (current) {
                SettingsPage.MAIN -> SettingsContent(
                    store = store,
                    onOpenBackdrop = { page = SettingsPage.BACKDROP },
                    onOpenSounds = { page = SettingsPage.SOUNDS },
                    onPairAnother = { pairing = true },
                    onEditAgent = { editingAgentId = it },
                    onShowWelcome = {
                        onDismiss()
                        onShowWelcome()
                    },
                    onDismiss = { store.play(Sounds.Kind.CLOSE); onDismiss() },
                )
                SettingsPage.BACKDROP -> BackdropPicker(
                    selected = store.backdrop,
                    onSelect = {
                        store.play(Sounds.Kind.PICK)
                        store.chooseBackdrop(it)
                    },
                    onBack = { page = SettingsPage.MAIN },
                )
                SettingsPage.SOUNDS -> SoundListPage(
                    store = store,
                    onBack = { page = SettingsPage.MAIN },
                )
            }
        }
    }

    if (pairing) {
        Dialog(
            onDismissRequest = { pairing = false },
            properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
        ) {
            Surface(Modifier.fillMaxSize(), color = inks.paper, contentColor = inks.ink) {
                PairView(store = store, onClose = { pairing = false }, onPaired = { pairing = false })
            }
        }
    }

    editingAgentId?.let { id ->
        AgentEditorDialog(
            store = store,
            id = id,
            onDismiss = { editingAgentId = null },
        )
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable private fun SettingsContent(
    store: Store,
    onOpenBackdrop: () -> Unit,
    onOpenSounds: () -> Unit,
    onPairAnother: () -> Unit,
    onEditAgent: (String) -> Unit,
    onShowWelcome: () -> Unit,
    onDismiss: () -> Unit,
) {
    var leaving by remember { mutableStateOf(false) }
    val here = store.reach == Reach.Here
    val name = store.pairing?.computer?.name.orEmpty()
    var blocked by remember { mutableStateOf(false) }
    var pendingLevel by remember { mutableStateOf<Notices.Level?>(null) }
    var pendingTest by remember { mutableStateOf(false) }
    val permit = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        blocked = !ok
        pendingLevel?.let { wanted ->
            store.notices.choose(if (ok) wanted else Notices.Level.NONE)
            pendingLevel = null
        }
        if (pendingTest) {
            pendingTest = false
            if (ok) store.notices.test()
        }
    }
    val context = LocalContext.current
    val haptic = LocalHapticFeedback.current
    val appVersion = remember(context) {
        runCatching { context.packageManager.getPackageInfo(context.packageName, 0).versionName.orEmpty() }.getOrDefault("")
    }

    val linkSubtitle = when (val r = store.reach) {
        Reach.Here -> {
            val via = store.link?.via?.takeIf { it.isNotEmpty() }?.let {
                if (isTailscale(it)) "Tailscale" else stringResource(if (isRelay(it)) R.string.from_anywhere else R.string.on_this_network)
            }
            val base = stringResource(R.string.connected)
            if (via != null) "$base · $via" else base
        }
        Reach.Finding -> stringResource(R.string.searching)
        is Reach.Away -> r.why
        is Reach.Expired -> r.why
        Reach.Stranger -> stringResource(R.string.stranger_here)
        Reach.Blocked -> stringResource(R.string.network_blocked)
    }

    Column(Modifier.fillMaxWidth().navigationBarsPadding()) {
        Row(
            Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(stringResource(R.string.settings), Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.headlineSmall)
            TextButton(onClick = onDismiss, shapes = ButtonDefaults.shapes()) {
                Text(stringResource(R.string.done_action), style = MaterialTheme.typography.labelLarge)
            }
        }
        Column(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(22.dp),
        ) {
            // 1. Computer & pairing
            Section(stringResource(R.string.tab_computer)) {
                Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                    SegmentedListItem(
                        onClick = { store.look() },
                        shapes = segment(0, 2),
                        modifier = Modifier.fillMaxWidth(),
                        colors = rows(),
                        leadingContent = {
                            Icon(if (here) Icons.Rounded.Computer else Icons.Rounded.DesktopAccessDisabled, null, Modifier.size(24.dp), inks.ink)
                        },
                        supportingContent = {
                            Text(linkSubtitle, style = MaterialTheme.typography.bodySmall, color = if (here) inks.good else inks.soft)
                        },
                        trailingContent = {
                            if (store.reach == Reach.Finding) Loading(Modifier.size(24.dp))
                            else Icon(if (here) Icons.Rounded.Check else Icons.Rounded.Refresh, null, Modifier.size(20.dp), if (here) inks.good else inks.soft)
                        },
                    ) {
                        Text(name.ifEmpty { stringResource(R.string.this_computer) }, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }

                    SegmentedListItem(
                        onClick = onPairAnother,
                        shapes = segment(1, 2),
                        modifier = Modifier.fillMaxWidth(),
                        colors = rows(),
                        leadingContent = { Icon(Icons.Rounded.QrCodeScanner, null, Modifier.size(22.dp)) },
                        trailingContent = { Icon(Icons.Rounded.ChevronRight, null, Modifier.size(18.dp), inks.faint) },
                    ) { Text(stringResource(R.string.pair_computer_action), style = MaterialTheme.typography.bodyLarge) }
                }
                if (store.reach == Reach.Blocked) AllowNetwork(store)
            }

            // 2. Agents (level 2+)
            if (store.editable) {
                Section(stringResource(R.string.agents)) {
                    val agents = store.agents
                    val total = agents.size + 1
                    Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                        agents.forEachIndexed { idx, agent ->
                            SegmentedListItem(
                                onClick = { onEditAgent(agent.id) },
                                shapes = segment(idx, total),
                                modifier = Modifier.fillMaxWidth(),
                                colors = rows(),
                                leadingContent = { AgentAvatar(agent, 28.dp) },
                                trailingContent = { Icon(Icons.Rounded.ChevronRight, null, Modifier.size(18.dp), inks.faint) },
                            ) { Text(agent.name, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis) }
                        }
                        SegmentedListItem(
                            onClick = { onEditAgent("") },
                            shapes = segment(total - 1, total),
                            modifier = Modifier.fillMaxWidth(),
                            colors = rows(),
                            leadingContent = { Icon(Icons.Rounded.Add, null, Modifier.size(22.dp)) },
                        ) { Text(stringResource(R.string.new_agent), style = MaterialTheme.typography.bodyLarge) }
                    }
                }
            }

            // 3. Notifications
            Section(stringResource(R.string.notices)) {
                Card(gap = 12.dp) {
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(if (store.notices.on) Icons.Rounded.Notifications else Icons.Rounded.NotificationsOff, null, Modifier.size(20.dp), inks.ink)
                        Text(stringResource(R.string.notify_me), style = MaterialTheme.typography.bodyLarge)
                    }
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween),
                    ) {
                        val levels = Notices.Level.entries
                        levels.forEachIndexed { index, level ->
                            val selected = store.notices.level == level
                            ToggleButton(
                                checked = selected,
                                onCheckedChange = {
                                    if (!selected) {
                                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                        store.play(Sounds.Kind.PICK)
                                        if (level != Notices.Level.NONE && !store.notices.allowed()) {
                                            pendingLevel = level
                                            permit.launch(Manifest.permission.POST_NOTIFICATIONS)
                                        } else {
                                            store.notices.choose(level)
                                        }
                                    }
                                },
                                modifier = Modifier.weight(1f),
                                shapes = when (index) {
                                    0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                                    levels.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                                    else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                                },
                                colors = ToggleButtonDefaults.colors(
                                    containerColor = inks.fill,
                                    contentColor = inks.ink,
                                    checkedContainerColor = inks.ink,
                                    checkedContentColor = inks.card,
                                ),
                                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 8.dp),
                            ) {
                                Text(stringResource(level.label), maxLines = 1, overflow = TextOverflow.Ellipsis)
                            }
                        }
                    }
                    Text(stringResource(if (blocked) R.string.notices_blocked else R.string.notices_about), style = MaterialTheme.typography.bodySmall, color = inks.soft)
                }

                val hasAway = (store.room?.level ?: 0) >= 2
                val noticeRows = (if (hasAway) 1 else 0) + 1 + (if (blocked) 1 else 0)
                var rowIdx = 0
                Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                    if (hasAway) {
                        SegmentedListItem(
                            onClick = {
                                if (store.notices.on) {
                                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    val next = !store.notices.onlyAway
                                    store.notices.toggleOnlyAway(next)
                                    store.play(if (next) Sounds.Kind.ON else Sounds.Kind.OFF)
                                }
                            },
                            shapes = segment(rowIdx++, noticeRows),
                            modifier = Modifier.fillMaxWidth(),
                            enabled = store.notices.on,
                            colors = rows(),
                            leadingContent = { Icon(Icons.Rounded.DirectionsWalk, null, Modifier.size(22.dp)) },
                            trailingContent = {
                                Switch(
                                    checked = store.notices.onlyAway,
                                    onCheckedChange = null,
                                    enabled = store.notices.on,
                                    thumbContent = if (store.notices.onlyAway) ({ Icon(Icons.Rounded.Check, null, Modifier.size(SwitchDefaults.IconSize)) }) else null,
                                )
                            },
                        ) { Text(stringResource(R.string.notices_only_away), style = MaterialTheme.typography.bodyLarge) }
                    }

                    SegmentedListItem(
                        onClick = {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            if (!store.notices.allowed()) {
                                pendingTest = true
                                permit.launch(Manifest.permission.POST_NOTIFICATIONS)
                            } else if (!store.notices.test()) {
                                blocked = true
                            }
                        },
                        shapes = segment(rowIdx++, noticeRows),
                        modifier = Modifier.fillMaxWidth(),
                        colors = rows(),
                        leadingContent = { Icon(Icons.Rounded.Send, null, Modifier.size(22.dp)) },
                    ) { Text(stringResource(R.string.notices_send_test), style = MaterialTheme.typography.bodyLarge) }

                    if (blocked) {
                        SegmentedListItem(
                            onClick = {
                                val intent = Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
                                context.startActivity(intent)
                            },
                            shapes = segment(rowIdx, noticeRows),
                            modifier = Modifier.fillMaxWidth(),
                            colors = rows(),
                            leadingContent = { Icon(Icons.Rounded.Settings, null, Modifier.size(22.dp)) },
                            trailingContent = { Icon(Icons.Rounded.ChevronRight, null, Modifier.size(18.dp), inks.faint) },
                        ) { Text(stringResource(R.string.notices_open_settings), style = MaterialTheme.typography.bodyLarge) }
                    }
                }
            }

            // 4. Sounds
            Section(stringResource(R.string.sounds_section)) {
                Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                    SegmentedListItem(
                        onClick = {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            store.toggleSound(!store.soundOn)
                        },
                        shapes = segment(0, 2),
                        modifier = Modifier.fillMaxWidth(),
                        colors = rows(),
                        leadingContent = { Icon(if (store.soundOn) Icons.Rounded.VolumeUp else Icons.Rounded.VolumeOff, null, Modifier.size(22.dp)) },
                        trailingContent = {
                            Switch(
                                checked = store.soundOn,
                                onCheckedChange = null,
                                thumbContent = if (store.soundOn) ({ Icon(Icons.Rounded.Check, null, Modifier.size(SwitchDefaults.IconSize)) }) else null,
                            )
                        },
                    ) { Text(stringResource(R.string.sounds_section), style = MaterialTheme.typography.bodyLarge) }

                    SegmentedListItem(
                        onClick = onOpenSounds,
                        shapes = segment(1, 2),
                        modifier = Modifier.fillMaxWidth(),
                        colors = rows(),
                        leadingContent = { Icon(Icons.Rounded.QueueMusic, null, Modifier.size(22.dp)) },
                        trailingContent = { Icon(Icons.Rounded.ChevronRight, null, Modifier.size(18.dp), inks.faint) },
                    ) { Text(stringResource(R.string.sounds_preview_each), style = MaterialTheme.typography.bodyLarge) }
                }
            }

            // 5. Appearance
            Section(stringResource(R.string.appearance)) {
                val hasLanguage = Build.VERSION.SDK_INT >= 33
                val count = if (hasLanguage) 3 else 2
                Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                    SegmentedListItem(
                        onClick = onOpenBackdrop,
                        shapes = segment(0, count),
                        modifier = Modifier.fillMaxWidth(),
                        colors = rows(),
                        leadingContent = { Icon(Icons.Rounded.Wallpaper, null, Modifier.size(22.dp)) },
                        trailingContent = {
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                Text(stringResource(store.backdrop.label), style = MaterialTheme.typography.bodyMedium, color = inks.soft)
                                Icon(Icons.Rounded.ChevronRight, null, Modifier.size(18.dp), inks.faint)
                            }
                        },
                    ) { Text(stringResource(R.string.backdrop_title), style = MaterialTheme.typography.bodyLarge) }

                    SegmentedListItem(
                        onClick = {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            val next = !store.landscape
                            store.toggleLandscape(next)
                            store.play(if (next) Sounds.Kind.ON else Sounds.Kind.OFF)
                        },
                        shapes = segment(1, count),
                        modifier = Modifier.fillMaxWidth(),
                        colors = rows(),
                        leadingContent = { Icon(Icons.Rounded.Landscape, null, Modifier.size(22.dp)) },
                        trailingContent = {
                            Switch(
                                checked = store.landscape,
                                onCheckedChange = null,
                                thumbContent = if (store.landscape) ({ Icon(Icons.Rounded.Check, null, Modifier.size(SwitchDefaults.IconSize)) }) else null,
                            )
                        },
                    ) { Text(stringResource(R.string.landscape_in_chat), style = MaterialTheme.typography.bodyLarge) }

                    if (hasLanguage) LanguageRow(index = 2, count = count)
                }

                Card(gap = 10.dp) {
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Icons.Rounded.Contrast, null, Modifier.size(20.dp), inks.ink)
                        Text(stringResource(R.string.theme_label), style = MaterialTheme.typography.bodyLarge)
                    }
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween),
                    ) {
                        val modes = ThemeMode.entries
                        modes.forEachIndexed { index, mode ->
                            val selected = store.themeMode == mode
                            ToggleButton(
                                checked = selected,
                                onCheckedChange = {
                                    if (!selected) {
                                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                        store.play(Sounds.Kind.PICK)
                                        store.chooseTheme(mode)
                                    }
                                },
                                modifier = Modifier.weight(1f),
                                shapes = when (index) {
                                    0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                                    modes.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                                    else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                                },
                                colors = ToggleButtonDefaults.colors(
                                    containerColor = inks.fill,
                                    contentColor = inks.ink,
                                    checkedContainerColor = inks.ink,
                                    checkedContentColor = inks.card,
                                ),
                            ) {
                                Text(stringResource(mode.label), maxLines = 1, overflow = TextOverflow.Ellipsis)
                            }
                        }
                    }
                }
            }

            // 6. About + Welcome tour
            val computerVersion = store.room?.version.orEmpty()
            Section(stringResource(R.string.about)) {
                val rowsCount = (if (appVersion.isNotEmpty()) 1 else 0) + (if (computerVersion.isNotEmpty()) 1 else 0) + 1
                var i = 0
                Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                    if (appVersion.isNotEmpty()) {
                        SegmentedListItem(
                            shapes = segment(i++, rowsCount),
                            modifier = Modifier.fillMaxWidth(),
                            colors = rows(),
                            leadingContent = { Icon(Icons.Rounded.Info, null, Modifier.size(22.dp)) },
                            trailingContent = { Text(appVersion, style = MaterialTheme.typography.bodyMedium, color = inks.soft) },
                        ) { Text(stringResource(R.string.version_label), style = MaterialTheme.typography.bodyLarge) }
                    }
                    if (computerVersion.isNotEmpty()) {
                        SegmentedListItem(
                            shapes = segment(i++, rowsCount),
                            modifier = Modifier.fillMaxWidth(),
                            colors = rows(),
                            leadingContent = { Icon(Icons.Rounded.Computer, null, Modifier.size(22.dp)) },
                            trailingContent = { Text(computerVersion, style = MaterialTheme.typography.bodyMedium, color = inks.soft) },
                        ) { Text(stringResource(R.string.on_computer), style = MaterialTheme.typography.bodyLarge) }
                    }
                    SegmentedListItem(
                        onClick = onShowWelcome,
                        shapes = segment(i, rowsCount),
                        modifier = Modifier.fillMaxWidth(),
                        colors = rows(),
                        leadingContent = { Icon(Icons.Rounded.WavingHand, null, Modifier.size(22.dp)) },
                        trailingContent = { Icon(Icons.Rounded.ChevronRight, null, Modifier.size(18.dp), inks.faint) },
                    ) { Text(stringResource(R.string.view_welcome), style = MaterialTheme.typography.bodyLarge) }
                }
            }

            // 7. Disconnect
            Section(stringResource(R.string.connection)) {
                Card(gap = 14.dp) {
                    Text(stringResource(R.string.connection_about), style = MaterialTheme.typography.bodySmall, color = inks.soft)
                    Pill(stringResource(R.string.remove_computer), { leaving = true })
                }
            }
            Spacer(Modifier.height(12.dp))
        }
    }

    if (leaving) AlertDialog(
        onDismissRequest = { leaving = false },
        confirmButton = {
            TextButton({ leaving = false; onDismiss(); store.forget() }, ButtonDefaults.shapes()) {
                Text(stringResource(R.string.remove))
            }
        },
        dismissButton = {
            TextButton({ leaving = false }, ButtonDefaults.shapes()) {
                Text(stringResource(R.string.cancel))
            }
        },
        title = { Text(stringResource(R.string.remove_named, name.ifEmpty { stringResource(R.string.this_computer) })) },
        text = { Text(stringResource(R.string.remove_about)) },
    )
}

/** Subpage to audition every UI sound and every agent timbre. */
@Composable private fun SoundListPage(
    store: Store,
    onBack: () -> Unit,
) {
    val haptic = LocalHapticFeedback.current
    Column(Modifier.fillMaxWidth().navigationBarsPadding()) {
        Row(
            Modifier.fillMaxWidth().padding(start = 6.dp, end = 16.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Round(Icons.AutoMirrored.Rounded.ArrowBack, stringResource(R.string.back), onBack)
            Text(stringResource(R.string.sounds_section), Modifier.weight(1f).padding(start = 4.dp).semantics { heading() }, style = MaterialTheme.typography.titleLarge)
        }
        Column(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            val kinds = Sounds.Kind.entries
            Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                kinds.forEachIndexed { idx, kind ->
                    SegmentedListItem(
                        onClick = {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            store.play(kind, always = true)
                        },
                        shapes = segment(idx, kinds.size),
                        modifier = Modifier.fillMaxWidth(),
                        colors = rows(),
                        trailingContent = { Icon(Icons.Rounded.PlayArrow, null, Modifier.size(18.dp), inks.soft) },
                    ) { Text(stringResource(kind.label), style = MaterialTheme.typography.bodyLarge) }
                }
            }

            Section(stringResource(R.string.agents)) {
                val timbres = Sounds.TIMBRES
                Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                    timbres.forEachIndexed { idx, timbre ->
                        SegmentedListItem(
                            onClick = {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                store.playAgent(timbre.key, idx, always = true)
                            },
                            shapes = segment(idx, timbres.size),
                            modifier = Modifier.fillMaxWidth(),
                            colors = rows(),
                            trailingContent = { Icon(Icons.Rounded.PlayArrow, null, Modifier.size(18.dp), inks.soft) },
                        ) { Text(stringResource(timbre.label), style = MaterialTheme.typography.bodyLarge) }
                    }
                }
            }
            Spacer(Modifier.height(12.dp))
        }
    }
}

@RequiresApi(33)
@Composable private fun LanguageRow(index: Int, count: Int) {
    val context = LocalContext.current
    val open = { context.startActivity(Intent(Settings.ACTION_APP_LOCALE_SETTINGS, Uri.fromParts("package", context.packageName, null))) }
    SegmentedListItem(
        onClick = open,
        shapes = segment(index, count),
        modifier = Modifier.fillMaxWidth(),
        colors = rows(),
        leadingContent = { Icon(Icons.Rounded.Language, null, Modifier.size(22.dp)) },
        trailingContent = {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(stringResource(R.string.language_name), style = MaterialTheme.typography.bodyMedium, color = inks.soft)
                Icon(Icons.Rounded.ChevronRight, null, Modifier.size(18.dp), inks.faint)
            }
        },
    ) { Text(stringResource(R.string.language), style = MaterialTheme.typography.bodyLarge) }
}

@Composable private fun Section(title: String, content: @Composable () -> Unit) =
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) { Heading(title); content() }
