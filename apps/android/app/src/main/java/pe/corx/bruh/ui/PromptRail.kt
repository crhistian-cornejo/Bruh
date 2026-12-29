// Quick index of user prompts on the right edge of long conversations, matching iOS (`PromptRail.swift`).
package pe.corx.bruh.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import pe.corx.bruh.R
import pe.corx.bruh.link.Item
import pe.corx.bruh.logic.promptBrief
import pe.corx.bruh.logic.railWindow

private const val RAIL_SEEN = 7
private val RAIL_STEP = 12.dp
private val RAIL_RIM = 10.dp

/** A vertical strip of short capsules—one per prompt, up to seven in sight—that scrubs through a long thread. */
@Composable
fun PromptRail(
    prompts: List<Item>,
    current: Int,
    onJump: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (prompts.size <= 1) return
    val reduced = LocalReduced.current
    val haptic = LocalHapticFeedback.current
    val density = LocalDensity.current
    val stepPx = with(density) { RAIL_STEP.toPx() }
    val rimPx = with(density) { RAIL_RIM.toPx() }

    var held by remember { mutableStateOf<Int?>(null) }
    val latestPrompts by rememberUpdatedState(prompts)
    val latestCurrent by rememberUpdatedState(current)
    val latestJump by rememberUpdatedState(onJump)

    val active = (held ?: current).coerceIn(0, prompts.lastIndex)
    val window = railWindow(prompts.size, active, RAIL_SEEN)
    val fallback = stringResource(R.string.prompt_attachment_fallback)
    val brief = promptBrief(prompts[active].text, fallback)
    val railLabel = stringResource(R.string.your_messages)
    val railState = stringResource(R.string.prompt_rail_state, active + 1, prompts.size, brief)

    LaunchedEffect(held) {
        if (held != null) haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
    }

    Box(modifier.wrapContentSize(Alignment.CenterEnd), contentAlignment = Alignment.CenterEnd) {
        AnimatedVisibility(
            visible = held != null,
            enter = if (reduced) fadeIn() else scaleIn(lively(), initialScale = 0.92f, transformOrigin = TransformOrigin(1f, 0.5f)) + fadeIn(soft()),
            exit = if (reduced) fadeOut() else scaleOut(soft(), targetScale = 0.94f, transformOrigin = TransformOrigin(1f, 0.5f)) + fadeOut(soft()),
            modifier = Modifier.padding(end = 36.dp),
        ) {
            Surface(
                modifier = Modifier.width(248.dp),
                shape = Round,
                color = inks.card,
                shadowElevation = 6.dp,
                border = BorderStroke(1.dp, inks.line),
            ) {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                    Text(brief, style = MaterialTheme.typography.bodyMedium, color = inks.ink, maxLines = 5, overflow = TextOverflow.Ellipsis)
                    Text(
                        stringResource(R.string.position, active + 1, prompts.size),
                        style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                        color = inks.soft,
                    )
                }
            }
        }

        Column(
            modifier = Modifier
                .width(32.dp)
                .padding(vertical = RAIL_RIM, horizontal = 4.dp)
                .semantics(mergeDescendants = true) {
                    contentDescription = railLabel
                    stateDescription = railState
                }
                .pointerInput(stepPx, rimPx) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        val count = latestPrompts.size
                        if (count <= 1) return@awaitEachGesture
                        val startWindow = railWindow(count, latestCurrent, RAIL_SEEN)
                        val startY = down.position.y
                        val base = (startWindow.first + ((startY - rimPx) / stepPx).toInt())
                            .coerceIn(startWindow.first, startWindow.last)
                        held = base
                        down.consume()

                        while (true) {
                            val event = awaitPointerEvent()
                            val change = event.changes.firstOrNull() ?: break
                            if (!change.pressed) {
                                val target = held
                                held = null
                                if (target != null && target in latestPrompts.indices) {
                                    latestJump(latestPrompts[target].id)
                                }
                                break
                            }
                            val dy = change.position.y - startY
                            val next = (base + (dy / stepPx).roundToInt()).coerceIn(0, latestPrompts.lastIndex)
                            if (next != held) held = next
                            change.consume()
                        }
                    }
                },
            horizontalAlignment = Alignment.End,
        ) {
            for (place in window) {
                val isCurrent = place == active
                val width by animateDpAsState(if (isCurrent) 14.dp else 8.dp, soft(), label = "railW")
                val tint by animateColorAsState(if (isCurrent) inks.ink else inks.faint.copy(alpha = 0.55f), soft(), label = "railC")
                Box(Modifier.height(RAIL_STEP), contentAlignment = Alignment.CenterEnd) {
                    Box(Modifier.width(width).height(2.5.dp).clip(CircleShape).background(tint))
                }
            }
        }
    }
}
