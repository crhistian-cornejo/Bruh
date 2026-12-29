// Where one writes, or speaks: floating card with /skills and @mentions autocomplete, highlighted tokens, extras menu and ModelPill.
package pe.corx.bruh.ui

import android.Manifest
import android.content.ClipboardManager
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.*
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.KeyboardActionHandler
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.EventNote
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import pe.corx.bruh.R
import pe.corx.bruh.Reach
import pe.corx.bruh.Store
import pe.corx.bruh.device.Dictation
import pe.corx.bruh.link.Engine
import pe.corx.bruh.link.Project
import pe.corx.bruh.link.Setup
import pe.corx.bruh.logic.Meter
import pe.corx.bruh.logic.activeToken
import pe.corx.bruh.logic.applySuggestion
import pe.corx.bruh.logic.closeness
import pe.corx.bruh.logic.markRanges

/** A plain field with its hint inside. `modifier` places it in its row; `box` is what is drawn around the words. */
@Composable fun Field(value: String, hint: String, change: (String) -> Unit, modifier: Modifier = Modifier, box: Modifier = Modifier, lines: Int = 6,
    options: KeyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences), action: KeyboardActionHandler? = null) {
    val state = rememberTextFieldState(value)
    // What is written from outside (dictation, a message that left, a code read) takes the place of what there was, with the
    // cursor at the end. What the fingers write is told at once by the transformation, so the two never disagree.
    SideEffect { if (state.text.toString() != value) state.setTextAndPlaceCursorAtEnd(value) }
    val tell by rememberUpdatedState(change)
    BasicTextField(state, modifier.semantics { contentDescription = hint }, textStyle = MaterialTheme.typography.bodyLarge.copy(color = inks.ink),
        inputTransformation = remember { InputTransformation { tell(asCharSequence().toString()) } },
        lineLimits = if (lines == 1) TextFieldLineLimits.SingleLine else TextFieldLineLimits.MultiLine(maxHeightInLines = lines),
        keyboardOptions = options, onKeyboardAction = action, cursorBrush = SolidColor(inks.ink), decorator = { inner ->
            Box(box.fillMaxWidth()) {
                if (state.text.isEmpty()) Text(hint, style = MaterialTheme.typography.bodyLarge, color = inks.faint, maxLines = 1, overflow = TextOverflow.Ellipsis)
                inner()
            }
        })
}

private sealed interface SuggestionSign {
    data class Symbol(val icon: ImageVector) : SuggestionSign
    data class AgentHeadSign(val colors: List<Long>, val client: String?) : SuggestionSign
    data class App(val name: String) : SuggestionSign
}

private data class SuggestionItem(
    val sign: SuggestionSign,
    val title: String,
    val detail: String,
    val insert: String,
) {
    val id: String get() = "$insert|$detail"
}

/** Paints known /skills and @mentions inline without altering cursor offsets. */
private class MarkVisualTransformation(
    private val marks: List<String>,
    private val tint: Color,
) : VisualTransformation {
    override fun filter(text: AnnotatedString): TransformedText {
        val raw = text.text
        val ranges = markRanges(raw, marks)
        if (ranges.isEmpty()) return TransformedText(text, OffsetMapping.Identity)
        val styled = buildAnnotatedString {
            append(raw)
            val style = SpanStyle(color = tint, background = tint.copy(alpha = 0.14f), fontWeight = FontWeight.Medium)
            for (range in ranges) {
                addStyle(style, range.first, range.last + 1)
            }
        }
        return TransformedText(styled, OffsetMapping.Identity)
    }

    override fun equals(other: Any?): Boolean =
        other is MarkVisualTransformation && marks == other.marks && tint == other.tint

    override fun hashCode(): Int = 31 * marks.hashCode() + tint.hashCode()
}

@Composable fun Composer(
    store: Store,
    hint: String,
    draft: String,
    modifier: Modifier = Modifier,
    talk: String = "",
    working: Boolean = false,
    stop: (() -> Unit)? = null,
    project: String? = null,
    onProjectChange: ((String) -> Unit)? = null,
    engine: Engine? = null,
    onEngineChange: ((Engine?) -> Unit)? = null,
    /** The voice that is being heard, for whoever looks at the user meanwhile. */
    hears: (Meter?) -> Unit = {},
    send: suspend (String) -> Boolean,
) {
    val context = LocalContext.current
    val resources = LocalResources.current
    val haptic = LocalHapticFeedback.current
    val focus = LocalFocusManager.current
    val inputFocus = remember { FocusRequester() }

    var busy by remember { mutableStateOf(false) }
    var writing by remember { mutableStateOf(false) }
    var files by remember { mutableStateOf(emptyList<String>()) }
    var looking by remember { mutableStateOf(false) }
    var picked by remember(draft) { mutableStateOf(emptyList<String>()) }
    var extrasOpen by remember { mutableStateOf(false) }
    var projectsOpen by remember { mutableStateOf(false) }

    val text = store.drafts[draft].orEmpty()
    var fieldValue by remember(draft) { mutableStateOf(TextFieldValue(text, TextRange(text.length))) }
    if (fieldValue.text != text) {
        fieldValue = TextFieldValue(text, TextRange(text.length))
    }

    val empty = text.isBlank()
    val dictation = remember(draft) { Dictation(context, { store.drafts[draft] = it }, { store.notice = it }) }
    DisposableEffect(dictation) { onDispose { dictation.stop(); hears(null) } }
    LaunchedEffect(dictation.on) { hears(dictation.meter.takeIf { dictation.on }) }
    val permit = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) dictation.start(store.drafts[draft].orEmpty()) else store.notice = resources.getString(R.string.allow_microphone)
    }

    val token = remember(fieldValue.text, fieldValue.selection, writing, store.editable) {
        if (writing && store.editable) activeToken(fieldValue.text, fieldValue.selection.end) else null
    }

    // Fetch setup when editable so ModelPill and connectors are immediately ready.
    LaunchedEffect(store.editable) {
        if (store.editable && store.setup == null) store.loadSetup()
    }
    // Load skills or setup lazily the first time '/' or '@' is typed.
    LaunchedEffect(token?.kind) {
        if (token?.kind == '/' && store.skills == null) store.loadSkills()
        if (token?.kind == '@' && store.setup == null) store.loadSetup()
    }
    // Debounced file search for '@' mentions.
    val fileKey = token?.takeIf { it.kind == '@' }?.let { "${project.orEmpty()}\n${it.query}" }
    LaunchedEffect(fileKey) {
        if (fileKey == null || token == null) {
            files = emptyList()
            looking = false
            return@LaunchedEffect
        }
        looking = true
        delay(180)
        val found = store.files(talk, project.orEmpty(), token.query)
        files = found.take(20)
        looking = false
    }

    val marks = remember(store.skills, store.agents, store.setup, picked) {
        buildList {
            store.skills.orEmpty().forEach { add("/${it.name}") }
            store.agents.forEach { add("@${it.name}") }
            store.setup?.connectors.orEmpty().forEach { add("@$it") }
            addAll(picked)
        }
    }

    val connectorLabel = stringResource(R.string.connector_label)
    val suggestions = remember(token, store.skills, store.agents, store.setup, files, connectorLabel) {
        val active = token ?: return@remember emptyList<SuggestionItem>()
        if (active.kind == '/') {
            store.skills.orEmpty()
                .mapNotNull { skill -> closeness(skill.name, active.query)?.let { rank -> skill to rank } }
                .sortedWith(compareBy<Pair<pe.corx.bruh.link.Skill, Int>> { it.second }.thenBy { it.first.name })
                .take(30)
                .map { (skill, _) ->
                    SuggestionItem(
                        sign = SuggestionSign.Symbol(Icons.Rounded.AutoAwesome),
                        title = skill.name,
                        detail = skill.detail,
                        insert = "/${skill.name}",
                    )
                }
        } else {
            buildList {
                store.agents.forEach { agent ->
                    if (closeness(agent.name, active.query) != null) {
                        add(
                            SuggestionItem(
                                sign = SuggestionSign.AgentHeadSign(agent.colors, agent.client),
                                title = agent.name,
                                detail = resources.getString(R.string.agent_with_model, agent.model),
                                insert = "@${agent.name}",
                            ),
                        )
                    }
                }
                store.setup?.connectors.orEmpty().forEach { name ->
                    if (closeness(name, active.query) != null) {
                        add(
                            SuggestionItem(
                                sign = SuggestionSign.App(name),
                                title = name,
                                detail = connectorLabel,
                                insert = "@$name",
                            ),
                        )
                    }
                }
                files.forEach { path ->
                    val parts = path.split('/')
                    val fileName = parts.lastOrNull().orEmpty()
                    val parent = parts.dropLast(1).joinToString("/")
                    val inserted = if (' ' in path) "@\"$path\"" else "@$path"
                    add(
                        SuggestionItem(
                            sign = SuggestionSign.Symbol(Icons.Rounded.Description),
                            title = fileName,
                            detail = parent,
                            insert = inserted,
                        ),
                    )
                }
            }
        }
    }

    val showSuggestions = token != null && !(token.kind == '@' && suggestions.isEmpty() && !looking)
    val highlightColor = inks.outgoing
    val visual = remember(marks, highlightColor) { MarkVisualTransformation(marks, highlightColor) }

    fun setDraftWithCursor(newText: String, cursor: Int) {
        val safe = cursor.coerceIn(0, newText.length)
        store.drafts[draft] = newText
        fieldValue = TextFieldValue(newText, TextRange(safe))
    }

    fun pick(item: SuggestionItem) {
        val active = token ?: return
        val (updated, cursor) = applySuggestion(fieldValue.text, active, item.insert)
        if (item.insert.startsWith("@")) picked = (picked + item.insert).distinct()
        setDraftWithCursor(updated, cursor)
        files = emptyList()
        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
    }

    fun beginToken(sign: String) {
        val space = if (text.isEmpty() || text.endsWith(" ")) "" else " "
        val next = text + space + sign
        setDraftWithCursor(next, next.length)
        writing = true
        runCatching { inputFocus.requestFocus() }
    }

    fun writePrompt(words: String) {
        val next = if (empty) words else "$text $words"
        setDraftWithCursor(next, next.length)
        writing = true
        runCatching { inputFocus.requestFocus() }
    }

    fun talkAloud() {
        haptic.performHapticFeedback(if (dictation.on) HapticFeedbackType.ToggleOff else HapticFeedbackType.ToggleOn)
        if (dictation.on) return dictation.stop()
        focus.clearFocus()
        if (context.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) dictation.start(text)
        else permit.launch(Manifest.permission.RECORD_AUDIO)
    }

    fun go() {
        dictation.stop()
        val words = text.trim()
        if (words.isEmpty()) return
        val saved = text
        busy = true
        // Clear at once for optimistic feel; restore if the computer refuses or is unreachable.
        store.drafts.remove(draft)
        fieldValue = TextFieldValue("", TextRange.Zero)
        haptic.performHapticFeedback(HapticFeedbackType.Confirm)
        // What was written is on its way: the keyboard leaves with it, and the answer has the whole screen.
        focus.clearFocus()
        // On the store's scope: the message leaves even if this screen does.
        store.later {
            val ok = send(words)
            if (!ok && store.drafts[draft].isNullOrEmpty()) store.drafts[draft] = saved
            busy = false
        }
    }

    val projects = store.room?.projects.orEmpty()
    val chosenProject = project?.let { pid -> projects.find { it.id == pid } }
    val stopping = working && empty && !dictation.on && stop != null
    val placeholder = if (dictation.on) stringResource(R.string.listening) else hint

    val shape = RoundedCornerShape(28.dp)
    Column(
        modifier
            .fillMaxWidth()
            .voiceGlow(dictation.meter.takeIf { dictation.on }, 28.dp)
            .shadow(6.dp, shape)
            .clip(shape)
            .background(inks.card)
            .padding(6.dp),
    ) {
        // Autocomplete panel for /skills and @mentions above the text field.
        AnimatedVisibility(
            visible = showSuggestions,
            enter = expandVertically(soft()) + fadeIn(soft()),
            exit = shrinkVertically(soft()) + fadeOut(soft()),
        ) {
            if (token != null) {
                SuggestionPanel(
                    title = stringResource(if (token.kind == '/') R.string.skills_title else R.string.mention_title),
                    items = suggestions,
                    loading = if (token.kind == '/') store.skills == null else looking,
                    setup = store.setup,
                    onPick = ::pick,
                )
            }
        }

        // What is being answered, inside the card and over the words.
        store.quotes[draft]?.let { cite ->
            Row(
                Modifier.fillMaxWidth().padding(start = 12.dp, top = 4.dp, bottom = 2.dp).height(IntrinsicSize.Min),
                Arrangement.spacedBy(10.dp),
                Alignment.CenterVertically,
            ) {
                Box(Modifier.width(3.dp).fillMaxHeight().clip(CircleShape).background(inks.ink))
                val replying = stringResource(R.string.replying_to, cite.author)
                Column(Modifier.weight(1f).semantics(mergeDescendants = true) { contentDescription = replying }) {
                    Text(cite.author, style = MaterialTheme.typography.labelSmall)
                    Text(cite.text, style = MaterialTheme.typography.bodySmall, color = inks.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                Round(Icons.Rounded.Close, stringResource(R.string.dont_quote), { store.quotes.remove(draft) })
            }
        }

        // Top input field with inline mark highlighting.
        BasicTextField(
            value = fieldValue,
            onValueChange = { updated ->
                fieldValue = updated
                if (updated.text != text) store.drafts[draft] = updated.text
            },
            modifier = Modifier
                .fillMaxWidth()
                .focusRequester(inputFocus)
                .onFocusChanged { writing = it.isFocused }
                .testTag("composer")
                .semantics { contentDescription = placeholder },
            textStyle = MaterialTheme.typography.bodyLarge.copy(color = inks.ink),
            maxLines = 6,
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
            cursorBrush = SolidColor(inks.ink),
            visualTransformation = visual,
            decorationBox = { inner ->
                Box(
                    Modifier
                        .fillMaxWidth()
                        .heightIn(min = 42.dp)
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    if (fieldValue.text.isEmpty()) {
                        Text(placeholder, style = MaterialTheme.typography.bodyLarge, color = inks.faint, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    inner()
                }
            },
        )

        // While one dictates: throw it away, the voice, leave it written or send it, as on the computer.
        if (dictation.on) Row(Modifier.fillMaxWidth().padding(top = 2.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            Round(Icons.Rounded.Close, stringResource(R.string.discard_voice), { val before = dictation.before; dictation.stop(); setDraftWithCursor(before, before.length) }, Modifier.size(40.dp))
            VoiceWave(dictation.meter, Modifier.weight(1f))
            Round(Icons.Rounded.Check, stringResource(R.string.keep_voice), { haptic.performHapticFeedback(HapticFeedbackType.ToggleOff); dictation.stop() }, Modifier.size(40.dp))
            val canSend = !empty && !busy && store.reach == Reach.Here
            Round(Icons.Rounded.ArrowUpward, stringResource(R.string.send), ::go, Modifier.size(40.dp), canSend, canSend)
        }
        else Row(
            Modifier.fillMaxWidth().padding(top = 2.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // '+' Extras menu (Skills, Mention, quick visual prompts, Paste).
            Box {
                IconButton(
                    onClick = { extrasOpen = true },
                    shapes = IconButtonDefaults.shapes(),
                    modifier = Modifier.size(40.dp).testTag("composer_extras"),
                    colors = IconButtonDefaults.iconButtonColors(
                        containerColor = inks.fill,
                        contentColor = inks.ink,
                    ),
                ) {
                    Icon(Icons.Rounded.Add, stringResource(R.string.add_more), Modifier.size(20.dp))
                }
                val mapText = stringResource(R.string.prompt_map_text)
                val chartText = stringResource(R.string.prompt_chart_text)
                val planText = stringResource(R.string.prompt_plan_text)
                Menu(extrasOpen, { extrasOpen = false }) {
                    val groups = if (store.editable) 3 else 2
                    var idx = 0
                    if (store.editable) {
                        Group(idx++, groups) {
                            DropdownMenuItem(
                                text = { Text(stringResource(R.string.skills_title)) },
                                onClick = { extrasOpen = false; beginToken("/") },
                                shape = MenuDefaults.itemShape(0, 2).shape,
                                leadingIcon = { Icon(Icons.Rounded.AutoAwesome, null) },
                            )
                            DropdownMenuItem(
                                text = { Text(stringResource(R.string.mention_title)) },
                                onClick = { extrasOpen = false; beginToken("@") },
                                shape = MenuDefaults.itemShape(1, 2).shape,
                                leadingIcon = { Icon(Icons.Rounded.AlternateEmail, null) },
                            )
                        }
                    }
                    Group(idx++, groups) {
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.prompt_map_title)) },
                            onClick = { extrasOpen = false; writePrompt(mapText) },
                            shape = MenuDefaults.itemShape(0, 3).shape,
                            leadingIcon = { Icon(Icons.Rounded.Map, null) },
                        )
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.prompt_chart_title)) },
                            onClick = { extrasOpen = false; writePrompt(chartText) },
                            shape = MenuDefaults.itemShape(1, 3).shape,
                            leadingIcon = { Icon(Icons.Rounded.BarChart, null) },
                        )
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.prompt_plan_title)) },
                            onClick = { extrasOpen = false; writePrompt(planText) },
                            shape = MenuDefaults.itemShape(2, 3).shape,
                            leadingIcon = { Icon(Icons.AutoMirrored.Rounded.EventNote, null) },
                        )
                    }
                    Group(idx, groups) {
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.paste)) },
                            onClick = {
                                extrasOpen = false
                                val clip = context.getSystemService(ClipboardManager::class.java)
                                    ?.primaryClip?.getItemAt(0)?.coerceToText(context)?.toString()
                                if (!clip.isNullOrEmpty()) writePrompt(clip)
                                else store.notice = resources.getString(R.string.nothing_copied)
                            },
                            shape = MenuDefaults.itemShape(0, 1).shape,
                            leadingIcon = { Icon(Icons.Rounded.ContentPaste, null) },
                        )
                    }
                }
            }

            // Project chip (for new chats) + ModelPill share all available space between '+' and mic/send.
            Row(
                Modifier.weight(1f),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (project != null && onProjectChange != null && projects.isNotEmpty()) {
                    Box {
                        val label = chosenProject?.name ?: stringResource(R.string.no_project)
                        Row(
                            Modifier
                                .heightIn(min = 36.dp)
                                .widthIn(max = 132.dp)
                                .clip(CircleShape)
                                .background(inks.ink.copy(alpha = 0.07f))
                                .clickable(role = Role.Button) { projectsOpen = true }
                                .semantics(mergeDescendants = true) { contentDescription = resources.getString(R.string.project, label) }
                                .padding(horizontal = 10.dp, vertical = 7.dp),
                            horizontalArrangement = Arrangement.spacedBy(5.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(if (chosenProject == null) Icons.Rounded.Inbox else Icons.Rounded.Folder, null, Modifier.size(14.dp), inks.ink)
                            Text(label, style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold), color = inks.ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        val all = listOf(Project("", stringResource(R.string.no_project))) + projects
                        Menu(projectsOpen, { projectsOpen = false }) {
                            Group(0, 1) {
                                all.forEachIndexed { i, p ->
                                    SelectableDropdownMenuItem(
                                        selected = p.id == project,
                                        onClick = { onProjectChange(p.id); projectsOpen = false },
                                        text = { Text(p.name) },
                                        shapes = MenuDefaults.itemShape(i, all.size),
                                        selectedLeadingIcon = { Icon(Icons.Rounded.Check, stringResource(R.string.chosen)) },
                                    )
                                }
                            }
                        }
                    }
                }

                ModelPill(
                    store = store,
                    talk = talk,
                    draft = engine,
                    onDraftChange = { onEngineChange?.invoke(it) },
                    working = working,
                    modifier = Modifier.weight(1f, fill = false),
                )
            }

            if (stopping) {
                Round(Icons.Rounded.Stop, stringResource(R.string.stop), stop, filled = true)
            } else {
                Round(Icons.Rounded.Mic, stringResource(R.string.dictate), ::talkAloud, Modifier.size(40.dp))
                val canSend = !empty && !busy && store.reach == Reach.Here
                Round(
                    icon = Icons.Rounded.ArrowUpward,
                    name = stringResource(R.string.send),
                    onClick = ::go,
                    modifier = Modifier.size(40.dp),
                    filled = canSend,
                    enabled = canSend,
                )
            }
        }
    }
}

@Composable private fun SuggestionPanel(
    title: String,
    items: List<SuggestionItem>,
    loading: Boolean,
    setup: Setup?,
    onPick: (SuggestionItem) -> Unit,
) {
    Column(Modifier.fillMaxWidth().testTag("suggestions")) {
        Text(
            title,
            style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
            color = inks.soft,
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
        )
        if (items.isEmpty()) {
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (loading) {
                    CircularProgressIndicator(Modifier.size(16.dp), strokeWidth = 2.dp, color = inks.soft)
                }
                Text(
                    stringResource(if (loading) R.string.searching_short else R.string.no_matches),
                    style = MaterialTheme.typography.bodyMedium,
                    color = inks.soft,
                )
            }
        } else {
            Column(
                Modifier
                    .fillMaxWidth()
                    .heightIn(max = 248.dp)
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 4.dp),
            ) {
                items.forEach { item ->
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .clip(Small)
                            .clickable(role = Role.Button) { onPick(item) }
                            .padding(horizontal = 10.dp, vertical = 9.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(Modifier.size(28.dp), contentAlignment = Alignment.Center) {
                            when (val sign = item.sign) {
                                is SuggestionSign.Symbol -> Icon(sign.icon, null, Modifier.size(19.dp), inks.ink)
                                is SuggestionSign.AgentHeadSign -> AgentAvatar(sign.colors, sign.client, 26.dp)
                                is SuggestionSign.App -> AppMark(sign.name, setup, 26.dp)
                            }
                        }
                        Text(
                            item.title,
                            style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                            color = inks.ink,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.widthIn(max = 175.dp),
                        )
                        if (item.detail.isNotEmpty()) {
                            Text(
                                item.detail,
                                style = MaterialTheme.typography.labelSmall,
                                color = inks.soft,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                textAlign = TextAlign.End,
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                }
            }
        }
        HorizontalDivider(Modifier.padding(horizontal = 10.dp, vertical = 4.dp), color = inks.line)
    }
}
