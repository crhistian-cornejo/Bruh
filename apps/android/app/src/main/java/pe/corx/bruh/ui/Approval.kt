// Something that waits for the user: what it is, exactly what would be done, and the answer.
package pe.corx.bruh.ui

import pe.corx.bruh.R
import androidx.compose.ui.res.stringResource
import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.*
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import pe.corx.bruh.logic.ready
import pe.corx.bruh.Store
import pe.corx.bruh.link.Approval
import pe.corx.bruh.link.Question

/** `low` is for a screen with little height: the same things closer together. */
@Composable fun ApprovalCard(
    store: Store,
    approval: Approval,
    task: String? = null,
    place: String? = null,
    low: Boolean = false,
    onOpenTalk: (() -> Unit)? = null,
) = Card(padding = if (low) 12.dp else 16.dp, gap = if (low) 8.dp else 12.dp) {
    val reply = store.reply(approval.id)
    val app = approval.app.orEmpty()
    LaunchedEffect(app) {
        if (app.isNotEmpty() && store.setup == null) store.loadSetup()
    }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        val signIcon = if (approval.delicate) Icons.Rounded.Lock else if (approval.questions.isEmpty()) Icons.Rounded.PanTool else Icons.Rounded.QuestionAnswer
        if (app.isNotEmpty()) {
            AppMark(name = app, setup = store.setup, size = 30.dp)
        } else {
            Icon(signIcon, null, Modifier.size(18.dp), inks.ink)
        }
        Text(approval.title, Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
        if (app.isNotEmpty() && approval.delicate) {
            Icon(Icons.Rounded.Lock, null, Modifier.size(16.dp), inks.soft)
        }
        place?.let { Text(it, style = MaterialTheme.typography.labelSmall, color = inks.soft) }
    }
    task?.let { title ->
        if (onOpenTalk != null) {
            Row(
                Modifier.clip(Small).clickable(onClickLabel = stringResource(R.string.open_conversation), onClick = onOpenTalk)
                    .padding(vertical = 2.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(title, Modifier.weight(1f, false), style = MaterialTheme.typography.bodyMedium, color = inks.soft, maxLines = if (low) 1 else 2, overflow = TextOverflow.Ellipsis)
                Icon(Icons.Rounded.ChevronRight, null, Modifier.size(16.dp), inks.faint)
            }
        } else {
            Text(title, style = MaterialTheme.typography.bodyMedium, color = inks.soft, maxLines = if (low) 1 else 2, overflow = TextOverflow.Ellipsis)
        }
    }
    // All of it can be read: a long one scrolls in its place.
    if (approval.detail.isNotEmpty()) Box(Modifier.fillMaxWidth().heightIn(max = if (low) 52.dp else 150.dp).clip(Small).background(inks.fill).verticalScroll(rememberScrollState())) {
        SelectionContainer { Text(approval.detail, Modifier.padding(if (low) 8.dp else 12.dp), style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace)) }
    }
    approval.questions.forEachIndexed { i, question -> Asked(store, approval.id, i, question) }
    // A delicate one is told by its lock and its title; whoever paired the phone answers it here as on the computer.
    run {
        val plain = approval.questions.isEmpty()
        val no = @Composable { m: Modifier, touch: MutableInteractionSource? -> Pill(stringResource(if (plain) R.string.no else R.string.skip), { store.answer(approval, false) }, m, touch = touch) }
        val yes = @Composable { m: Modifier, touch: MutableInteractionSource? ->
            // What is about to happen, when the computer has a better word for it than allowing.
            Pill(if (plain && approval.yes.isNotEmpty()) approval.yes else stringResource(if (plain) R.string.allow_once else R.string.reply), { store.answer(approval, true, if (plain) emptyList() else reply.answers(approval)) }, m, filled = true, enabled = approval.ready(reply), touch = touch)
        }
        // With large text, one over the other: what is being allowed is never cut.
        if (LocalDensity.current.fontScale >= 1.3f) Column(verticalArrangement = Arrangement.spacedBy(10.dp)) { no(Modifier.fillMaxWidth(), null); yes(Modifier.fillMaxWidth(), null) }
        else {
            // The one under the finger takes a little of the other's room.
            val left = remember { MutableInteractionSource() }
            val right = remember { MutableInteractionSource() }
            ButtonGroup({ }, Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                customItem({ no(Modifier.weight(1f).animateWidth(left), left) }, { })
                customItem({ yes(Modifier.weight(1f).animateWidth(right), right) }, { })
            }
        }
    }
}

@Composable private fun Asked(store: Store, approval: String, index: Int, question: Question) = Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
    val haptic = LocalHapticFeedback.current
    val chosen = store.replies[approval]?.chosen?.get(index).orEmpty()
    Text(question.text, style = MaterialTheme.typography.titleSmall)
    val tone = inks.ink.copy(alpha = 0.04f).compositeOver(inks.card)
    val colors = rows(container = tone, chosen = inks.ink.copy(alpha = 0.10f).compositeOver(inks.card))
    Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
        question.choices.forEachIndexed { i, choice ->
            val on = choice.label in chosen
            val pick = {
                haptic.performHapticFeedback(if (on && question.several) HapticFeedbackType.ToggleOff else HapticFeedbackType.ToggleOn)
                store.replies[approval] = store.reply(approval).toggle(index, choice.label, question.several)
            }
            val sign: @Composable () -> Unit = { Icon(if (on) Icons.Rounded.CheckCircle else Icons.Rounded.RadioButtonUnchecked, null, Modifier.size(20.dp), if (on) inks.ink else inks.faint) }
            val detail: (@Composable () -> Unit)? = if (choice.detail.isEmpty()) null else ({ Text(choice.detail, style = MaterialTheme.typography.bodySmall) })
            val label: @Composable () -> Unit = { Text(choice.label, style = MaterialTheme.typography.labelLarge) }
            if (question.several) SegmentedListItem(on, { _ -> pick() }, segment(i, question.choices.size), Modifier.fillMaxWidth(), leadingContent = sign, supportingContent = detail, colors = colors, content = label)
            else SegmentedListItem(on, pick, segment(i, question.choices.size), Modifier.fillMaxWidth(), leadingContent = sign, supportingContent = detail, colors = colors, content = label)
        }
    }
    val own = store.reply(approval).own[index].orEmpty()
    Field(own, stringResource(R.string.another_answer), { store.replies[approval] = store.reply(approval).write(index, it, question.several) },
        Modifier.fillMaxWidth(), Modifier.clip(Small).background(inks.ink.copy(alpha = 0.04f)).padding(horizontal = 12.dp, vertical = 14.dp), lines = 3)
}

/** The cards that wait, one beside the other, «1 de 3». A taller one scrolls in its place, so its buttons are always reachable. */
@Composable fun Deck(store: Store, approvals: List<Approval>, limit: Dp, titled: Boolean = false) {
    val pager = rememberPagerState { approvals.size }
    HorizontalPager(pager, Modifier.fillMaxWidth().animateContentSize(soft()), contentPadding = PaddingValues(horizontal = 16.dp), pageSpacing = 10.dp,
        verticalAlignment = Alignment.Bottom, key = { approvals.getOrNull(it)?.id ?: it }) { i ->
        val approval = approvals.getOrNull(i) ?: return@HorizontalPager
        // Little room for the text there is: a phone on its side, or a small one with large text.
        val low = limit < 250.dp * LocalDensity.current.fontScale
        Box(Modifier.padding(top = 8.dp, bottom = 8.dp).shadow(6.dp, Round).clip(Round).heightIn(max = maxOf(limit, 180.dp)).verticalScroll(rememberScrollState())) {
            ApprovalCard(store, approval, if (titled && !low) store.talk(approval.talk)?.title else null, if (approvals.size > 1) stringResource(R.string.position, i + 1, approvals.size) else null, low)
        }
    }
}
