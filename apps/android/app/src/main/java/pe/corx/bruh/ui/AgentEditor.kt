// Full-screen Material 3 Expressive editor to create, edit or remove an agent (`sheet`, `save`, `remove`).
package pe.corx.bruh.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.VolumeUp
import androidx.compose.material.icons.outlined.Circle
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlinx.coroutines.launch
import pe.corx.bruh.R
import pe.corx.bruh.Store
import pe.corx.bruh.link.Sheet

private enum class AppsMode(val title: Int) {
    ALL(R.string.apps_all),
    ROLE(R.string.apps_role),
    NONE(R.string.apps_none),
    THESE(R.string.apps_these),
}

/** Full-screen agent editor dialog: `id` empty creates a new agent; non-empty loads and edits an existing one. */
@Composable fun AgentEditorDialog(
    store: Store,
    id: String,
    onRemoved: () -> Unit = {},
    onDismiss: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val resources = LocalResources.current
    val haptic = LocalHapticFeedback.current

    var agent by remember(id) { mutableStateOf<Sheet?>(null) }
    var before by remember(id) { mutableStateOf<Sheet?>(null) }
    var busy by remember { mutableStateOf(false) }
    var confirmingDelete by remember { mutableStateOf(false) }
    var confirmingDiscard by remember { mutableStateOf(false) }

    LaunchedEffect(id) {
        if (store.setup == null) store.loadSetup()
        val loaded = if (id.isEmpty()) Sheet() else store.sheet(id)
        if (loaded != null) {
            before = loaded
            agent = loaded
        } else {
            onDismiss()
        }
    }

    val dirty = agent != null && agent != before

    fun tryClose() {
        if (dirty && !busy) confirmingDiscard = true else onDismiss()
    }

    fun save() {
        val current = agent ?: return
        busy = true
        scope.launch {
            val savedId = store.save(current)
            busy = false
            if (savedId != null) {
                haptic.performHapticFeedback(HapticFeedbackType.Confirm)
                store.notice = resources.getString(R.string.saved_notice)
                onDismiss()
            }
        }
    }

    fun remove() {
        busy = true
        scope.launch {
            val gone = store.removeAgent(id)
            busy = false
            if (gone) {
                haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                onDismiss()
                onRemoved()
            }
        }
    }

    Dialog(
        onDismissRequest = ::tryClose,
        properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        BackHandler(enabled = !busy, onBack = ::tryClose)
        Box(
            Modifier
                .fillMaxSize()
                .background(inks.paper)
                .statusBarsPadding()
                .navigationBarsPadding()
                .imePadding(),
        ) {
            Column(Modifier.fillMaxSize()) {
                // Top bar
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 58.dp).padding(horizontal = 8.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Round(Icons.Rounded.Close, stringResource(R.string.cancel), ::tryClose, enabled = !busy)
                    Text(
                        if (id.isEmpty()) stringResource(R.string.new_agent) else before?.name?.ifEmpty { null } ?: stringResource(R.string.agent_singular),
                        Modifier.weight(1f).padding(horizontal = 8.dp).semantics { heading() },
                        style = MaterialTheme.typography.titleMedium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    val canSave = !busy && agent?.name?.trim()?.isNotEmpty() == true
                    TextButton(onClick = ::save, enabled = canSave) {
                        Text(
                            stringResource(R.string.save_action),
                            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold),
                            color = if (canSave) inks.ink else inks.faint,
                        )
                    }
                }
                HorizontalDivider(color = inks.line)

                val current = agent
                if (current == null) {
                    Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                        Loading()
                    }
                } else {
                    AgentEditorForm(
                        store = store,
                        id = id,
                        sheet = current,
                        busy = busy,
                        onChange = { agent = it },
                        onRequestDelete = { confirmingDelete = true },
                        modifier = Modifier.weight(1f).fillMaxWidth(),
                    )
                }
            }

            // Surface validation or network errors inside the dialog as well.
            NoticeView(store, Modifier.align(Alignment.TopCenter))
        }
    }

    if (confirmingDiscard) {
        AlertDialog(
            onDismissRequest = { confirmingDiscard = false },
            containerColor = inks.card,
            titleContentColor = inks.ink,
            textContentColor = inks.soft,
            title = { Text(stringResource(R.string.discard_changes_title)) },
            confirmButton = {
                TextButton(onClick = { confirmingDiscard = false; onDismiss() }) {
                    Text(stringResource(R.string.discard_action), color = inks.rose)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmingDiscard = false }) {
                    Text(stringResource(R.string.keep_editing), color = inks.ink)
                }
            },
        )
    }

    if (confirmingDelete) {
        val targetName = before?.name?.takeIf { it.isNotEmpty() } ?: stringResource(R.string.this_agent)
        AlertDialog(
            onDismissRequest = { confirmingDelete = false },
            containerColor = inks.card,
            titleContentColor = inks.ink,
            textContentColor = inks.soft,
            title = { Text(stringResource(R.string.delete_agent_confirm, targetName)) },
            confirmButton = {
                TextButton(onClick = { confirmingDelete = false; remove() }) {
                    Text(stringResource(R.string.delete_action), color = inks.rose, fontWeight = FontWeight.SemiBold)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmingDelete = false }) {
                    Text(stringResource(R.string.cancel), color = inks.ink)
                }
            },
        )
    }
}

/** Its face: the silhouettes in its own colour, and the colours. The one above changes at once. */
@OptIn(ExperimentalLayoutApi::class)
@Composable private fun Looks(sheet: Sheet, setup: pe.corx.bruh.link.Setup, onChange: (Sheet) -> Unit) {
    val now = Stance.of(sheet.colors).shape
    fun named(id: String) = Silhouette.entries.find { it.name.lowercase() == id }
    Card(padding = 12.dp, gap = 10.dp) {
        Row(Modifier.fillMaxWidth()) {
            for (shape in setup.shapes) named(shape.id)?.let { form ->
                Box(
                    Modifier.weight(1f).clip(RoundedCornerShape(12.dp)).background(if (form == now) inks.ink.copy(alpha = 0.09f) else Color.Transparent)
                        .selectable(form == now, role = Role.RadioButton) { onChange(sheet.copy(shape = shape.id, colors = Stance.colors(sheet.colors, form))) }
                        .semantics { contentDescription = shape.name }.padding(vertical = 6.dp),
                    contentAlignment = Alignment.Center,
                ) { AgentHead(Stance.colors(sheet.colors, form), 36.dp) }
            }
        }
        FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalArrangement = Arrangement.spacedBy(4.dp), maxItemsInEachRow = 7) {
            for (skin in setup.skins) if (skin.colors.size == 7) {
                val on = skin.colors.drop(1) == sheet.colors.drop(1)
                Box(
                    Modifier.size(38.dp).clip(CircleShape).border(2.dp, if (on) inks.ink else Color.Transparent, CircleShape)
                        .selectable(on, role = Role.RadioButton) {
                            onChange(sheet.copy(skin = skin.id, shape = setup.shapes.find { named(it.id) == now }?.id ?: sheet.shape, colors = Stance.colors(skin.colors, now)))
                        }
                        .semantics { contentDescription = skin.name }.padding(6.dp).clip(CircleShape)
                        .background(Brush.linearGradient(listOf(Color(0xff000000 or skin.colors[1]), Color(0xff000000 or skin.colors[3])))),
                )
            }
        }
    }
}

@Composable private fun AgentEditorForm(
    store: Store,
    id: String,
    sheet: Sheet,
    busy: Boolean,
    onChange: (Sheet) -> Unit,
    onRequestDelete: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val haptic = LocalHapticFeedback.current
    val setup = store.setup
    val family = setup?.family(sheet.client)
    val model = family?.models?.find { it.id == sheet.model }
    val connectors = setup?.connectors.orEmpty()
    val supportsApps = connectors.isNotEmpty() && sheet.client != "devin" && sheet.client != "cursor"

    Column(
        modifier
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 16.dp, vertical = 18.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(
            Modifier.widthIn(max = 640.dp).fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(18.dp),
        ) {
            // Avatar header preview.
            Box(Modifier.fillMaxWidth().padding(vertical = 4.dp), contentAlignment = Alignment.Center) {
                if (sheet.colors.isEmpty()) {
                    Face(Mood.CALM, 82.dp)
                } else {
                    AgentAvatar(sheet.colors, sheet.client, 82.dp)
                }
            }

            if (sheet.colors.isNotEmpty()) store.setup?.takeIf { it.shapes.isNotEmpty() }?.let { Looks(sheet, it, onChange) }

            // Name & role card.
            Card(padding = 0.dp, gap = 0.dp) {
                Field(
                    value = sheet.name,
                    hint = stringResource(R.string.agent_name_hint),
                    change = { onChange(sheet.copy(name = it)) },
                    lines = 1,
                    options = KeyboardOptions(capitalization = KeyboardCapitalization.Words),
                    box = Modifier.padding(horizontal = 16.dp, vertical = 14.dp),
                )
                HorizontalDivider(Modifier.padding(horizontal = 16.dp), color = inks.line)
                Field(
                    value = sheet.role,
                    hint = stringResource(R.string.agent_role_hint),
                    change = { onChange(sheet.copy(role = it)) },
                    lines = 3,
                    box = Modifier.padding(horizontal = 16.dp, vertical = 14.dp),
                )
            }

            // Soul card.
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Heading(stringResource(R.string.agent_soul_title))
                Card(padding = 0.dp, gap = 0.dp) {
                    Field(
                        value = sheet.soul,
                        hint = stringResource(R.string.agent_soul_hint),
                        change = { onChange(sheet.copy(soul = it)) },
                        lines = 10,
                        box = Modifier.heightIn(min = 108.dp).padding(horizontal = 16.dp, vertical = 14.dp),
                    )
                }
            }

            // Model section: Client, Model, Effort.
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Heading(stringResource(R.string.model_label))
                val levels = model?.levels.orEmpty()
                val modelRows = if (levels.isNotEmpty()) 3 else 2
                Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                    // Client picker
                    val clientLabel = family?.name ?: sheet.client.replaceFirstChar { it.uppercase() }
                    val clientOptions = buildList {
                        setup?.families.orEmpty().forEach { add(it.id to it.name) }
                        if (family == null && sheet.client.isNotEmpty()) add(sheet.client to clientLabel)
                    }
                    PickerRow(
                        label = stringResource(R.string.client_label),
                        value = clientLabel,
                        shapes = segment(0, modelRows),
                        leading = {
                            if (hasClientMark(context, sheet.client)) ClientMark(sheet.client, 22.dp)
                            else Icon(Icons.Rounded.AutoAwesome, null, Modifier.size(20.dp), inks.ink)
                        },
                        options = clientOptions,
                        selectedId = sheet.client,
                        optionLeading = { cid ->
                            if (hasClientMark(context, cid)) ClientMark(cid, 18.dp)
                        },
                        onSelect = { cid ->
                            onChange(sheet.copy(client = cid, model = "", effort = ""))
                        },
                    )

                    // Model picker
                    val autoLabel = stringResource(R.string.model_auto)
                    val modelLabel = when {
                        sheet.model.isEmpty() -> autoLabel
                        model != null -> model.name
                        else -> sheet.model
                    }
                    val modelOptions = buildList {
                        add("" to autoLabel)
                        family?.models.orEmpty().forEach { add(it.id to it.name) }
                        if (sheet.model.isNotEmpty() && model == null) add(sheet.model to sheet.model)
                    }
                    PickerRow(
                        label = stringResource(R.string.model_label),
                        value = modelLabel,
                        shapes = segment(1, modelRows),
                        leading = { Icon(Icons.Rounded.Memory, null, Modifier.size(20.dp), inks.ink) },
                        options = modelOptions,
                        selectedId = sheet.model,
                        onSelect = { mid ->
                            onChange(sheet.copy(model = mid, effort = ""))
                        },
                    )

                    // Effort picker (when supported by selected model)
                    if (levels.isNotEmpty()) {
                        val normalLabel = stringResource(R.string.effort_normal)
                        val effortLabel = levels.find { it.id == sheet.effort }?.name ?: normalLabel
                        val effortOptions = listOf("" to normalLabel) + levels.map { it.id to it.name }
                        PickerRow(
                            label = stringResource(R.string.effort_label),
                            value = effortLabel,
                            shapes = segment(2, modelRows),
                            leading = { Icon(Icons.Rounded.Speed, null, Modifier.size(20.dp), inks.ink) },
                            options = effortOptions,
                            selectedId = sheet.effort,
                            onSelect = { eid ->
                                onChange(sheet.copy(effort = eid))
                            },
                        )
                    }
                }
            }

            // Folder, editing permission, sound.
            Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                val projects = store.room?.projects.orEmpty()
                val chatFolderLabel = stringResource(R.string.folder_of_chat)
                val folderLabel = when {
                    sheet.folder.isEmpty() -> chatFolderLabel
                    sheet.folder == "*" -> sheet.folderName.ifEmpty { chatFolderLabel }
                    else -> projects.find { it.id == sheet.folder }?.name ?: sheet.folderName.ifEmpty { sheet.folder }
                }
                val folderOptions = buildList {
                    add("" to chatFolderLabel)
                    projects.forEach { add(it.id to it.name) }
                    if (sheet.folder == "*" && sheet.folderName.isNotEmpty()) add("*" to sheet.folderName)
                }
                PickerRow(
                    label = stringResource(R.string.folder_label),
                    value = folderLabel,
                    shapes = segment(0, 3),
                    leading = { Icon(Icons.Rounded.Folder, null, Modifier.size(20.dp), inks.ink) },
                    options = folderOptions,
                    selectedId = sheet.folder,
                    onSelect = { fid ->
                        val fname = projects.find { it.id == fid }?.name.orEmpty()
                        onChange(sheet.copy(folder = fid, folderName = if (fid == "*") sheet.folderName else fname))
                    },
                )

                SegmentedListItem(
                    onClick = { onChange(sheet.copy(canEdit = !sheet.canEdit)) },
                    shapes = segment(1, 3),
                    modifier = Modifier.fillMaxWidth(),
                    colors = rows(),
                    leadingContent = { Icon(Icons.Rounded.Edit, null, Modifier.size(20.dp), inks.ink) },
                    trailingContent = {
                        Switch(
                            checked = sheet.canEdit,
                            onCheckedChange = { onChange(sheet.copy(canEdit = it)) },
                        )
                    },
                ) {
                    Text(stringResource(R.string.can_edit_files), style = MaterialTheme.typography.bodyLarge)
                }

                val ownSoundLabel = stringResource(R.string.sound_own)
                val sounds = setup?.sounds.orEmpty()
                val soundLabel = sounds.find { it.id == sheet.sound }?.name ?: ownSoundLabel
                val soundOptions = listOf("" to ownSoundLabel) + sounds.map { it.id to it.name }
                PickerRow(
                    label = stringResource(R.string.sound_label),
                    value = soundLabel,
                    shapes = segment(2, 3),
                    leading = { Icon(Icons.AutoMirrored.Rounded.VolumeUp, null, Modifier.size(20.dp), inks.ink) },
                    options = soundOptions,
                    selectedId = sheet.sound,
                    onSelect = { sid -> onChange(sheet.copy(sound = sid)) },
                )
            }

            // Apps / Connectors section.
            if (supportsApps) {
                val mode = when {
                    sheet.allApps -> AppsMode.ALL
                    sheet.apps == null -> AppsMode.ROLE
                    sheet.apps.isEmpty() -> AppsMode.NONE
                    else -> AppsMode.THESE
                }
                val modeOptions = AppsMode.entries.map { it.name to stringResource(it.title) }
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Heading(stringResource(R.string.apps_title))
                    val totalAppRows = if (mode == AppsMode.THESE) 1 + connectors.size else 1
                    Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                        PickerRow(
                            label = stringResource(R.string.apps_can_use),
                            value = stringResource(mode.title),
                            shapes = segment(0, totalAppRows),
                            leading = { Icon(Icons.Rounded.GridView, null, Modifier.size(20.dp), inks.ink) },
                            options = modeOptions,
                            selectedId = mode.name,
                            onSelect = { chosen ->
                                val next = AppsMode.valueOf(chosen)
                                val updated = when (next) {
                                    AppsMode.ALL -> sheet.copy(allApps = true, apps = null)
                                    AppsMode.ROLE -> sheet.copy(allApps = false, apps = null)
                                    AppsMode.NONE -> sheet.copy(allApps = false, apps = emptyList())
                                    AppsMode.THESE -> sheet.copy(allApps = false, apps = connectors.take(1))
                                }
                                onChange(updated)
                            },
                        )

                        AnimatedVisibility(
                            visible = mode == AppsMode.THESE,
                            enter = expandVertically(soft()) + fadeIn(soft()),
                            exit = shrinkVertically(soft()) + fadeOut(soft()),
                        ) {
                            Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                                connectors.forEachIndexed { idx, app ->
                                    val enabled = sheet.apps?.contains(app) == true
                                    SegmentedListItem(
                                        selected = enabled,
                                        onClick = {
                                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                            val list = sheet.apps.orEmpty().toMutableList()
                                            if (enabled) list.removeAll { it == app } else list.add(app)
                                            onChange(sheet.copy(apps = list))
                                        },
                                        shapes = segment(idx + 1, totalAppRows),
                                        modifier = Modifier.fillMaxWidth(),
                                        colors = rows(),
                                        leadingContent = { AppMark(app, setup, 28.dp) },
                                        trailingContent = {
                                            Icon(
                                                if (enabled) Icons.Rounded.CheckCircle else Icons.Outlined.Circle,
                                                null,
                                                Modifier.size(22.dp),
                                                if (enabled) inks.ink else inks.faint,
                                            )
                                        },
                                    ) {
                                        Text(app, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Delete agent button (existing agents only).
            if (id.isNotEmpty()) {
                SegmentedListItem(
                    onClick = { if (!busy) onRequestDelete() },
                    shapes = segment(0, 1),
                    modifier = Modifier.fillMaxWidth(),
                    colors = rows(),
                    leadingContent = { Icon(Icons.Rounded.DeleteOutline, null, Modifier.size(20.dp), inks.rose) },
                ) {
                    Text(
                        stringResource(R.string.delete_agent),
                        style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.Medium),
                        color = inks.rose,
                    )
                }
            }

            Spacer(Modifier.height(16.dp))
        }
    }
}

@Composable private fun PickerRow(
    label: String,
    value: String,
    shapes: ListItemShapes,
    leading: @Composable () -> Unit,
    options: List<Pair<String, String>>,
    selectedId: String,
    optionLeading: (@Composable (String) -> Unit)? = null,
    onSelect: (String) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    Box(Modifier.fillMaxWidth()) {
        SegmentedListItem(
            onClick = { if (options.isNotEmpty()) open = true },
            shapes = shapes,
            modifier = Modifier.fillMaxWidth(),
            colors = rows(),
            leadingContent = leading,
            trailingContent = {
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(value, style = MaterialTheme.typography.bodyMedium, color = inks.soft, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.widthIn(max = 170.dp))
                    Icon(Icons.Rounded.UnfoldMore, null, Modifier.size(18.dp), inks.faint)
                }
            },
        ) {
            Text(label, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Menu(open, { open = false }) {
            Group(0, 1) {
                options.forEachIndexed { i, (oid, name) ->
                    SelectableDropdownMenuItem(
                        selected = oid == selectedId,
                        onClick = { open = false; onSelect(oid) },
                        text = { Text(name) },
                        shapes = MenuDefaults.itemShape(i, options.size),
                        leadingIcon = optionLeading?.let { draw -> { draw(oid) } },
                        selectedLeadingIcon = { Icon(Icons.Rounded.Check, stringResource(R.string.chosen)) },
                    )
                }
            }
        }
    }
}
