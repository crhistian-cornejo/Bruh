// Model and effort picker: pill in the composer plus a Material 3 Expressive bottom sheet matching the computer's picker.
package pe.corx.bruh.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.Memory
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import pe.corx.bruh.R
import pe.corx.bruh.Reach
import pe.corx.bruh.Store
import pe.corx.bruh.link.Engine
import pe.corx.bruh.link.ModelChoice
import pe.corx.bruh.link.Named

/** Compact pill inside the composer showing the active client mark, model and effort; taps open the picker sheet. */
@Composable fun ModelPill(
    store: Store,
    talk: String,
    draft: Engine?,
    onDraftChange: (Engine?) -> Unit,
    working: Boolean = false,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val resources = LocalResources.current
    val haptic = LocalHapticFeedback.current
    var picking by remember { mutableStateOf(false) }

    val engine = if (talk.isEmpty()) draft ?: store.engine("") else store.engine(talk)
    val model = store.setup?.model(engine)
    val locked: String? = when {
        store.reach != Reach.Here -> resources.getString(R.string.model_offline_locked)
        if (talk.isEmpty()) !store.editable else !store.chooses -> resources.getString(R.string.model_update_locked)
        else -> null
    }
    val client = when {
        !engine.automatic -> engine.client
        !store.room?.auto.isNullOrEmpty() -> store.room?.auto.orEmpty()
        else -> store.agent(talk)?.client.orEmpty()
    }
    val autoShort = stringResource(R.string.model_auto_short)
    val name = when {
        !engine.automatic && engine.model.isNotEmpty() -> model?.name ?: store.talk(talk)?.model?.ifEmpty { engine.model } ?: engine.model
        store.chooses || talk.isEmpty() -> autoShort
        else -> store.talk(talk)?.model?.ifEmpty { autoShort } ?: autoShort
    }
    val effort = model?.levels?.find { it.id == engine.effort }?.name.orEmpty()
    val hasMark = remember(context, client) { hasClientMark(context, client) }
    val spokenLabel = stringResource(R.string.model_label)
    val spokenValue = listOf(name, effort).filter { it.isNotEmpty() }.joinToString(", ")

    BoxWithConstraints(modifier.testTag("model_pill")) {
        // With little horizontal room (e.g. beside a project chip), drop effort so the model name stays whole.
        val showEffort = effort.isNotEmpty() && maxWidth >= 158.dp
        Row(
            modifier = Modifier
                .heightIn(min = 36.dp)
                .clip(CircleShape)
                .background(inks.ink.copy(alpha = 0.07f))
                .alpha(if (locked == null) 1f else 0.42f)
                .clickable(role = Role.Button) {
                    if (locked != null) {
                        store.notice = locked
                    } else {
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        picking = true
                    }
                }
                .semantics(mergeDescendants = true) {
                    contentDescription = "$spokenLabel: $spokenValue"
                }
                .padding(horizontal = 10.dp, vertical = 7.dp),
            horizontalArrangement = Arrangement.spacedBy(5.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (hasMark) ClientMark(client, 15.dp)
            else Icon(Icons.Rounded.Memory, null, Modifier.size(15.dp), inks.ink)
            Text(
                name,
                style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                color = inks.ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            if (showEffort) {
                Text(
                    effort,
                    style = MaterialTheme.typography.labelMedium,
                    color = inks.soft,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Icon(Icons.Rounded.KeyboardArrowDown, null, Modifier.size(14.dp), inks.faint)
        }
    }

    if (picking) {
        ModelPickerSheet(
            store = store,
            talk = talk,
            draft = draft,
            onDraftChange = onDraftChange,
            working = working,
            onDismiss = { picking = false },
        )
    }
}

/** Bottom sheet for picking automatic mode, provider family, model, and reasoning effort. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable fun ModelPickerSheet(
    store: Store,
    talk: String,
    draft: Engine?,
    onDraftChange: (Engine?) -> Unit,
    working: Boolean = false,
    onDismiss: () -> Unit,
) {
    val haptic = LocalHapticFeedback.current
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var asked by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        store.loadSetup()
        asked = true
    }

    val agent = if (talk.isEmpty()) null else store.agent(talk)
    val chosen = if (talk.isEmpty()) draft ?: store.engine("") else store.engine(talk)
    val families = store.setup?.families.orEmpty()
    var shown by remember { mutableStateOf("") }
    LaunchedEffect(families.map { it.id }) {
        if (shown.isEmpty() && families.isNotEmpty()) {
            val initial = if (chosen.automatic) store.room?.auto.orEmpty() else chosen.client
            shown = families.find { it.id == initial }?.id ?: families.first().id
        }
    }
    val family = families.find { it.id == shown } ?: families.firstOrNull()
    val model = store.setup?.model(chosen)

    fun take(engine: Engine) {
        haptic.performHapticFeedback(HapticFeedbackType.Confirm)
        if (talk.isEmpty()) onDraftChange(engine) else store.chooseEngine(talk, engine)
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = inks.paper,
        contentColor = inks.ink,
    ) {
        Column(
            Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 24.dp)
                .navigationBarsPadding(),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Text(
                if (agent != null) stringResource(R.string.model_of_agent, agent.name) else stringResource(R.string.model_label),
                style = MaterialTheme.typography.titleLarge,
                modifier = Modifier.fillMaxWidth().semantics { heading() },
                textAlign = TextAlign.Center,
            )

            if (families.isEmpty()) {
                Box(Modifier.fillMaxWidth().height(160.dp), contentAlignment = Alignment.Center) {
                    if (asked) {
                        Text(
                            stringResource(R.string.models_read_failed),
                            style = MaterialTheme.typography.bodyMedium,
                            color = inks.soft,
                            textAlign = TextAlign.Center,
                        )
                    } else {
                        Loading()
                    }
                }
            } else {
                // An agent always has its own client, so Automatic only applies to regular conversations.
                if (agent == null) {
                    val autoOn = chosen.automatic
                    SegmentedListItem(
                        selected = autoOn,
                        onClick = {
                            val askAuto = talk.isEmpty() && !(store.room?.engine?.automatic ?: true)
                            take(Engine(client = if (askAuto) "auto" else ""))
                        },
                        shapes = segment(0, 1),
                        modifier = Modifier.fillMaxWidth(),
                        colors = rows(),
                        leadingContent = { Icon(Icons.Rounded.AutoAwesome, null, Modifier.size(20.dp), inks.ink) },
                        trailingContent = {
                            if (autoOn) Icon(Icons.Rounded.Check, stringResource(R.string.chosen), Modifier.size(20.dp), inks.ink)
                        },
                        supportingContent = { Text(stringResource(R.string.model_auto_about), style = MaterialTheme.typography.bodySmall, color = inks.soft) },
                    ) {
                        Text(
                            stringResource(R.string.model_auto),
                            style = MaterialTheme.typography.bodyLarge.copy(fontWeight = if (autoOn) FontWeight.SemiBold else FontWeight.Normal),
                        )
                    }
                }

                // Connected Material 3 Expressive family selector with provider marks.
                val groupColors = ToggleButtonDefaults.colors(
                    containerColor = inks.card,
                    contentColor = inks.soft,
                    checkedContainerColor = inks.ink,
                    checkedContentColor = inks.card,
                )
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween),
                ) {
                    families.forEachIndexed { i, one ->
                        val active = one.id == family?.id
                        val shapes = when {
                            families.size == 1 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                            i == 0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                            i == families.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                            else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                        }
                        ToggleButton(
                            checked = active,
                            onCheckedChange = {
                                if (!active) {
                                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    shown = one.id
                                }
                            },
                            modifier = Modifier.weight(1f).semantics { role = Role.RadioButton },
                            shapes = shapes,
                            colors = groupColors,
                            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 10.dp),
                        ) {
                            Column(
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                // Render client mark tinted to card when checked, or ink when unchecked.
                                CompositionLocalProvider(LocalInks provides if (active) inks.copy(ink = inks.card) else inks) {
                                    ClientMark(one.id, 20.dp)
                                }
                                Text(
                                    one.name,
                                    style = MaterialTheme.typography.labelMedium.copy(fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium),
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                }

                // Models in the chosen family.
                val list = family?.models.orEmpty()
                if (list.isEmpty()) {
                    Card {
                        Text(
                            stringResource(R.string.family_models_failed),
                            style = MaterialTheme.typography.bodyMedium,
                            color = inks.soft,
                            textAlign = TextAlign.Center,
                            modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
                        )
                    }
                } else {
                    Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                        list.forEachIndexed { i, one ->
                            val on = !chosen.automatic && chosen.client == family?.id && model?.id == one.id
                            SegmentedListItem(
                                selected = on,
                                onClick = {
                                    take(Engine(family?.id.orEmpty(), one.id, one.keep(chosen.effort)))
                                },
                                shapes = segment(i, list.size),
                                modifier = Modifier.fillMaxWidth(),
                                colors = rows(),
                                leadingContent = { ClientMark(family?.id.orEmpty(), 19.dp) },
                                trailingContent = {
                                    if (on) Icon(Icons.Rounded.Check, stringResource(R.string.chosen), Modifier.size(20.dp), inks.ink)
                                },
                                supportingContent = one.about.takeIf { it.isNotEmpty() }?.let { about ->
                                    { Text(about, style = MaterialTheme.typography.bodySmall, color = inks.soft, maxLines = 2, overflow = TextOverflow.Ellipsis) }
                                },
                            ) {
                                Text(
                                    one.name,
                                    style = MaterialTheme.typography.bodyLarge.copy(fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal),
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                }

                // Effort track when the active model exposes effort levels.
                if (model != null && model.levels.isNotEmpty()) {
                    EffortCard(
                        model = model,
                        chosenEffort = chosen.effort,
                        onSelect = { levelId ->
                            take(Engine(chosen.client, chosen.model, levelId))
                        },
                    )
                }

                if (working) {
                    Text(
                        stringResource(R.string.model_working_note),
                        style = MaterialTheme.typography.bodySmall,
                        color = inks.soft,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp),
                    )
                } else if (agent != null) {
                    Text(
                        stringResource(R.string.model_agent_note),
                        style = MaterialTheme.typography.bodySmall,
                        color = inks.soft,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp),
                    )
                }
            }
        }
    }
}

private val EFFORT_COLORS = listOf(
    Color(0xFF5A9BFF),
    Color(0xFF7B78FB),
    Color(0xFFC574EC),
    Color(0xFFFF7BA6),
    Color(0xFFFFA65C),
)

@Composable private fun EffortCard(
    model: ModelChoice,
    chosenEffort: String,
    onSelect: (String) -> Unit,
) {
    val levels = model.levels
    val currentIndex = levels.indexOfFirst { it.id == chosenEffort }
        .takeIf { it >= 0 }
        ?: levels.indexOfFirst { it.id == model.keep("") }.coerceAtLeast(0)
    var dragged by remember(model.id) { mutableStateOf<Int?>(null) }
    val active = (dragged ?: currentIndex).coerceIn(0, levels.lastIndex)
    val haptic = LocalHapticFeedback.current
    val autoShort = stringResource(R.string.model_auto_short)
    val currentName = levels.getOrNull(active)?.name ?: autoShort

    Card(padding = 16.dp, gap = 12.dp) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(stringResource(R.string.effort_label), Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium, color = inks.soft)
            AnimatedContent(
                targetState = currentName,
                transitionSpec = { fadeIn(soft()) togetherWith fadeOut(soft()) },
                label = "effortName",
            ) { label ->
                Text(label, style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold), color = inks.ink)
            }
        }

        EffortTrack(
            levels = levels,
            active = active,
            onPreview = { idx ->
                if (dragged != idx) {
                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    dragged = idx
                }
            },
            onCommit = { idx ->
                dragged = null
                levels.getOrNull(idx)?.let { onSelect(it.id) }
            },
        )

        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            levels.forEachIndexed { idx, level ->
                val isSelected = idx == active
                Text(
                    level.name,
                    style = MaterialTheme.typography.labelSmall.copy(fontWeight = if (isSelected) FontWeight.SemiBold else FontWeight.Normal),
                    color = if (isSelected) inks.ink else inks.faint,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier
                        .clip(CircleShape)
                        .clickable {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            onSelect(level.id)
                        }
                        .padding(horizontal = 4.dp, vertical = 2.dp),
                )
            }
        }
    }
}

@Composable private fun EffortTrack(
    levels: List<Named>,
    active: Int,
    onPreview: (Int) -> Unit,
    onCommit: (Int) -> Unit,
) {
    val trackBg = inks.ink.copy(alpha = 0.08f)
    val dotOff = inks.ink.copy(alpha = 0.24f)
    val label = stringResource(R.string.effort_label)
    val valueText = levels.getOrNull(active)?.name.orEmpty()
    var lastDragIndex by remember { mutableIntStateOf(active) }

    fun indexFor(x: Float, width: Float, thick: Float): Int {
        if (levels.size < 2) return 0
        val usable = (width - thick).coerceAtLeast(1f)
        return (((x - thick / 2f) / usable) * (levels.lastIndex)).roundToInt().coerceIn(0, levels.lastIndex)
    }

    Canvas(
        Modifier
            .fillMaxWidth()
            .height(42.dp)
            .semantics {
                contentDescription = "$label: $valueText"
            }
            .pointerInput(levels) {
                detectTapGestures { offset ->
                    val thick = 30.dp.toPx()
                    val idx = indexFor(offset.x, size.width.toFloat(), thick)
                    onCommit(idx)
                }
            }
            .pointerInput(levels) {
                detectHorizontalDragGestures(
                    onDragStart = { offset ->
                        val thick = 30.dp.toPx()
                        lastDragIndex = indexFor(offset.x, size.width.toFloat(), thick)
                        onPreview(lastDragIndex)
                    },
                    onHorizontalDrag = { change, _ ->
                        change.consume()
                        val thick = 30.dp.toPx()
                        lastDragIndex = indexFor(change.position.x, size.width.toFloat(), thick)
                        onPreview(lastDragIndex)
                    },
                    onDragEnd = { onCommit(lastDragIndex) },
                    onDragCancel = { onCommit(active) },
                )
            },
    ) {
        val thick = 30.dp.toPx()
        val top = (size.height - thick) / 2f
        val radius = CornerRadius(thick / 2f, thick / 2f)
        val step = if (levels.size < 2) 0f else (size.width - thick) / (levels.size - 1)
        val cx = thick / 2f + step * active

        drawRoundRect(color = trackBg, topLeft = Offset(0f, top), size = Size(size.width, thick), cornerRadius = radius)

        val fillPath = Path().apply {
            addRoundRect(RoundRect(0f, top, (cx + thick / 2f).coerceAtMost(size.width), top + thick, radius))
        }
        clipPath(fillPath) {
            drawRoundRect(
                brush = Brush.horizontalGradient(EFFORT_COLORS),
                topLeft = Offset(0f, top),
                size = Size(size.width, thick),
                cornerRadius = radius,
            )
        }

        val dotRadius = 2.6.dp.toPx()
        levels.indices.forEach { i ->
            val dx = thick / 2f + step * i
            drawCircle(
                color = if (i <= active) Color.White.copy(alpha = 0.72f) else dotOff,
                radius = dotRadius,
                center = Offset(dx, top + thick / 2f),
            )
        }

        // Subtle shadow + crisp white thumb.
        val thumbRadius = (thick - 5.dp.toPx()) / 2f
        drawCircle(color = Color.Black.copy(alpha = 0.18f), radius = thumbRadius + 1.dp.toPx(), center = Offset(cx, top + thick / 2f + 1.dp.toPx()))
        drawCircle(color = Color.White, radius = thumbRadius, center = Offset(cx, top + thick / 2f))
    }
}
