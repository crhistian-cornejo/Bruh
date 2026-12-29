// A row that slides to a side and shows what can be done with it.
package pe.corx.bruh.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.roundToInt

class SwipeAct(val name: String, val icon: ImageVector, val strong: Boolean = false, val run: () -> Unit)

/** Only one row is open at a time. */
object Swiped { var open by mutableStateOf<String?>(null) }

private val EACH = 58.dp

/** The buttons of the start side go under the finger that moves to the right, and those of the end under the one that moves to the
 *  left. Everything here is also in the menu of a long press, which is where a screen reader finds it. */
@Composable fun SwipeRow(id: String, leading: List<SwipeAct>, trailing: List<SwipeAct>, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val scope = rememberCoroutineScope()
    val haptic = LocalHapticFeedback.current
    val reduced = LocalReduced.current
    val shift = remember { Animatable(0f) }
    val each = with(LocalDensity.current) { EACH.toPx() }
    val low = -each * trailing.size
    val high = each * leading.size
    suspend fun rest(to: Float) { if (reduced) shift.snapTo(to) else shift.animateTo(to, soft()) }
    LaunchedEffect(Swiped.open) { if (Swiped.open != id && shift.value != 0f) rest(0f) }
    // An action that goes away takes its room with it.
    LaunchedEffect(low, high) { if (shift.value < low || shift.value > high) rest(shift.value.coerceIn(low, high)) }
    val drag = rememberDraggableState { by ->
        val now = shift.value + by
        // Past its end it gives, but less and less.
        val held = when { now < low -> low + (now - low) * 0.25f; now > high -> high + (now - high) * 0.25f; else -> now }
        scope.launch { shift.snapTo(held) }
    }
    val act: @Composable (SwipeAct) -> Unit = { one ->
        Box(Modifier.width(EACH), Alignment.Center) {
            Surface({ Swiped.open = null; scope.launch { rest(0f) }; one.run() }, Modifier.size(46.dp), shape = CircleShape,
                color = if (one.strong) inks.ink else inks.fill, contentColor = if (one.strong) inks.card else inks.ink) {
                Box(contentAlignment = Alignment.Center) { Icon(one.icon, one.name, Modifier.size(20.dp)) }
            }
        }
    }
    Box(modifier.fillMaxWidth().draggable(
        drag, Orientation.Horizontal, enabled = leading.isNotEmpty() || trailing.isNotEmpty(),
        onDragStarted = { Swiped.open = id },
        onDragStopped = { speed ->
            val aim = shift.value + speed * 0.12f
            val to = if (aim < low / 2 && low < 0) low else if (aim > high / 2 && high > 0) high else 0f
            if (to != 0f) haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove) else if (Swiped.open == id) Swiped.open = null
            rest(to)
        },
    )) {
        if (shift.value != 0f) Row(Modifier.matchParentSize().graphicsLayer { alpha = (abs(shift.value) / each).coerceIn(0f, 1f) }.clearAndSetSemantics { },
            if (shift.value > 0) Arrangement.Start else Arrangement.End, Alignment.CenterVertically) {
            (if (shift.value > 0) leading else trailing).forEach { act(it) }
        }
        Box(Modifier.offset { IntOffset(shift.value.roundToInt(), 0) }) { content() }
    }
}
