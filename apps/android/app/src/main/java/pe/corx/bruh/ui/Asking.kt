// The ```ask block: questions answered by touching, one at a time. The last button sends the answer to who asked; what was half
// written in the conversation stays as it is.
package pe.corx.bruh.ui

import androidx.compose.animation.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.HelpOutline
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import pe.corx.bruh.R
import pe.corx.bruh.md.*

/** Sends an answer to who asked. It hears whether it left. Null where there is nobody to send it to. */
val LocalAnswer = staticCompositionLocalOf<(suspend (String) -> Boolean)?> { null }
/** What the user said after the message this is in, if the conversation went on. */
val LocalNext = compositionLocalOf<String?> { null }

/** What is half answered: what was touched and, in place of an option or with them, what was written. */
@Stable private class Half(val form: Form, touched: List<Said>, own: List<String>) {
    val touched = mutableStateListOf<Said>().apply { addAll(touched) }
    val own = mutableStateListOf<String>().apply { addAll(own) }

    /** What each question is answered with: words of one's own take the place of an option, or go after the ones chosen. */
    fun said(i: Int): Said {
        val words = own[i].trim(); val now = touched[i]
        return when {
            words.isEmpty() || now is Said.Range || now is Said.Text -> now
            now is Said.Many -> Said.Text((now.options.sorted().map { form.fields[i].options[it] } + words).joinToString(", "))
            else -> Said.Text(words)
        }
    }
    val words get() = compose(form, form.fields.indices.map(::said))
    fun blank(i: Int) = when (val s = said(i)) { is Said.One -> s.option == null; is Said.Many -> s.options.isEmpty(); is Said.Text -> s.words.isBlank(); is Said.Range -> false }

    /** Touching an option chooses it; touching it again takes it back. True if something was chosen. */
    fun touch(i: Int, k: Int): Boolean {
        val next = when (val now = touched[i]) {
            is Said.One -> { own[i] = ""; Said.One(k.takeIf { it != now.option }) }
            is Said.Many -> Said.Many(if (k in now.options) now.options - k else now.options + k)
            else -> now
        }
        touched[i] = next
        return next != Said.One(null)
    }
    fun write(i: Int, words: String) {
        if (form.fields[i].kind == Asks.TEXT) { touched[i] = Said.Text(words); return }
        own[i] = words
        if (words.isNotBlank() && touched[i] is Said.One) touched[i] = Said.One(null)
    }

    companion object {
        /** As plain values, so that turning the phone or scrolling far away loses nothing. */
        fun saver(form: Form) = listSaver<Half, Any>({ half ->
            listOf(ArrayList(half.touched.map { s -> when (s) { is Said.One -> "${s.option ?: ""}"; is Said.Many -> s.options.joinToString(","); is Said.Range -> "${s.value}"; is Said.Text -> s.words } }), ArrayList(half.own))
        }) { kept ->
            @Suppress("UNCHECKED_CAST") val touched = kept[0] as List<String>
            @Suppress("UNCHECKED_CAST") val own = kept[1] as List<String>
            if (touched.size != form.fields.size) null else Half(form, form.fields.zip(touched) { f, t ->
                when (f.kind) { Asks.ONE -> Said.One(t.toIntOrNull()); Asks.MANY -> Said.Many(t.split(',').mapNotNull { it.toIntOrNull() }.toSet()); Asks.RANGE -> Said.Range(t.toDoubleOrNull() ?: f.min); Asks.TEXT -> Said.Text(t) }
            }, own)
        }
    }
}

@Composable fun FormCard(form: Form) {
    val send = LocalAnswer.current
    val next = LocalNext.current
    val haptic = LocalHapticFeedback.current
    val reduced = LocalReduced.current
    val half = rememberSaveable(form, saver = Half.saver(form)) { Half(form, form.fields.map { it.start }, form.fields.map { "" }) }
    var page by rememberSaveable(form) { mutableIntStateOf(0) }
    /** What was just sent, until it is seen in the conversation; and whether the user opened it again. */
    var sent by rememberSaveable(form) { mutableStateOf<String?>(null) }
    var again by rememberSaveable(form) { mutableStateOf(false) }
    var going by remember { mutableStateOf<String?>(null) }
    /** An option just chosen: a moment to see it, and on to the next question. */
    var chosen by remember { mutableStateOf<Int?>(null) }
    LaunchedEffect(chosen) { chosen?.let { delay(220); if (page == it && it < form.fields.lastIndex) page = it + 1; chosen = null } }
    LaunchedEffect(going) {
        val words = going ?: return@LaunchedEffect
        // It folds at once; if it did not leave, it comes back as it was.
        sent = words; again = false
        if (send?.invoke(words) != true) sent = null
        going = null
    }
    val past = if (again) null else sent ?: next
    AnimatedContent(past, transitionSpec = { (fadeIn(soft()) togetherWith fadeOut(soft())).using(SizeTransform(clip = false) { _, _ -> if (reduced) androidx.compose.animation.core.snap() else soft() }) }, label = "asked") { told ->
        if (told != null) return@AnimatedContent Past(form, told) { again = true; page = 0 }
        val last = page == form.fields.lastIndex
        val field = form.fields[page.coerceIn(form.fields.indices)]
        Card(padding = 14.dp, gap = 10.dp) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (page > 0) IconButton({ page-- }, Modifier.offset(x = (-10).dp).size(40.dp)) { Icon(Icons.AutoMirrored.Rounded.ArrowBack, stringResource(R.string.ask_before), Modifier.size(20.dp), inks.ink) }
                Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
                    form.title?.let { Text(it, style = MaterialTheme.typography.labelMedium, color = inks.soft) }
                    Text(field.asked, Modifier.semantics { heading(); liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.titleMedium)
                }
                if (form.fields.size > 1) Text(stringResource(R.string.position, page + 1, form.fields.size), Modifier.padding(start = 10.dp), style = MaterialTheme.typography.labelSmall, color = inks.soft)
            }
            AnimatedContent(page, transitionSpec = {
                val way = if (targetState > initialState) 1 else -1
                (if (reduced) fadeIn() togetherWith fadeOut() else (slideInHorizontally(soft()) { it / 6 * way } + fadeIn(soft())) togetherWith (slideOutHorizontally(soft()) { -it / 6 * way } + fadeOut(soft())))
                    .using(SizeTransform(clip = false) { _, _ -> if (reduced) androidx.compose.animation.core.snap() else soft() })
            }, label = "question") { i ->
                Question(form.fields[i], half.touched[i], half.own[i], { half.write(i, it) }, { half.touched[i] = it }) { k ->
                    haptic.performHapticFeedback(HapticFeedbackType.SegmentTick)
                    if (half.touch(i, k) && form.fields[i].kind == Asks.ONE) chosen = i
                }
            }
            val blank = half.blank(page)
            Pill(if (last) form.send ?: stringResource(R.string.reply) else stringResource(if (blank) R.string.ask_skip else R.string.ask_next), {
                if (!last) page++ else { haptic.performHapticFeedback(HapticFeedbackType.Confirm); going = half.words }
            }, Modifier.fillMaxWidth(), filled = last || !blank, enabled = !last || half.words.isNotEmpty() && send != null && going == null)
        }
    }
}

/** Once answered it takes little: each question with its answer. Touching it opens it again. */
@Composable private fun Past(form: Form, words: String, open: () -> Unit) {
    val heard = remember(form, words) { heard(form, words) }
    // The conversation went on in other words: only what was asked.
    val rows = heard.ifEmpty { form.fields.map { it.asked to "" } }
    Column(Modifier.fillMaxWidth().clip(Round).background(inks.card).clickable(onClickLabel = stringResource(R.string.ask_again), onClick = open).padding(horizontal = 16.dp, vertical = 12.dp), Arrangement.spacedBy(8.dp)) {
        rows.forEach { (question, answer) ->
            Row(Modifier.semantics(mergeDescendants = true) { }, Arrangement.spacedBy(10.dp)) {
                Icon(if (answer.isEmpty()) Icons.AutoMirrored.Rounded.HelpOutline else Icons.Rounded.Check, null, Modifier.padding(top = 2.dp).size(16.dp), inks.soft)
                Column(Modifier.weight(1f)) {
                    Text(question, style = MaterialTheme.typography.bodySmall, color = inks.soft)
                    if (answer.isNotEmpty()) Text(answer, style = MaterialTheme.typography.titleSmall)
                }
            }
        }
    }
}

@Composable private fun Question(field: Field, said: Said, own: String, write: (String) -> Unit, slide: (Said) -> Unit, touch: (Int) -> Unit) {
    val box = Modifier.clip(Small).background(inks.fill).padding(horizontal = 14.dp, vertical = 14.dp)
    when (field.kind) {
        Asks.TEXT -> Field((said as Said.Text).words, stringResource(R.string.ask_write), write, Modifier.fillMaxWidth(), box, lines = 4)
        Asks.RANGE -> {
            val value = (said as Said.Range).value
            Column {
                Text(amount(value, field.unit), style = MaterialTheme.typography.headlineSmall)
                val slider = remember(field) { SliderState(value.toFloat(), trackRange = field.min.toFloat()..field.max.toFloat()) }
                val haptic = LocalHapticFeedback.current
                // It moves in the form's own steps, without drawing a dot for each.
                Slider(slider, { raw ->
                    val snapped = snap(raw.toDouble(), field.min, field.max, field.step)
                    slider.value = snapped.toFloat()
                    if (snapped != value) { haptic.performHapticFeedback(HapticFeedbackType.SegmentFrequentTick); slide(Said.Range(snapped)) }
                }, Modifier.semantics { contentDescription = field.asked; stateDescription = amount(value, field.unit) },
                    colors = SliderDefaults.colors(thumbColor = inks.ink, activeTrackColor = inks.ink, inactiveTrackColor = inks.line))
                Row {
                    Text(amount(field.min, field.unit), Modifier.weight(1f), style = MaterialTheme.typography.labelSmall, color = inks.soft)
                    Text(amount(field.max, field.unit), style = MaterialTheme.typography.labelSmall, color = inks.soft)
                }
            }
        }
        else -> Column(Modifier.selectableGroup(), Arrangement.spacedBy(4.dp)) {
            val many = field.kind == Asks.MANY
            field.options.forEachIndexed { k, option ->
                val on = when (said) { is Said.One -> said.option == k; is Said.Many -> k in said.options; else -> false }
                val back by animateColorAsState(if (on) inks.ink.copy(alpha = 0.10f) else inks.ink.copy(alpha = 0f), soft(), label = "option")
                Row(Modifier.fillMaxWidth().clip(Small).background(back)
                    .then(if (many) Modifier.toggleable(on, role = androidx.compose.ui.semantics.Role.Checkbox) { touch(k) } else Modifier.selectable(on, role = androidx.compose.ui.semantics.Role.RadioButton) { touch(k) })
                    .heightIn(min = 48.dp).padding(horizontal = 10.dp, vertical = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                    Box(Modifier.size(26.dp).clip(if (many) androidx.compose.foundation.shape.RoundedCornerShape(8.dp) else CircleShape).background(if (on) inks.ink else inks.fill), Alignment.Center) {
                        if (on) Icon(Icons.Rounded.Check, null, Modifier.size(16.dp), inks.card) else Text("${k + 1}", style = MaterialTheme.typography.labelMedium, color = inks.soft)
                    }
                    Column(Modifier.weight(1f)) {
                        Text(option, style = MaterialTheme.typography.bodyLarge)
                        field.details.getOrNull(k)?.takeIf { it.isNotEmpty() }?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = inks.soft) }
                    }
                }
            }
            Field(own, stringResource(R.string.another_answer), write, Modifier.fillMaxWidth().padding(top = 4.dp), box, lines = 3)
        }
    }
}
