// The first screen: he says hello and asks for the code.
package pe.corx.bruh.ui

import pe.corx.bruh.R
import androidx.compose.ui.res.stringResource
import pe.corx.bruh.link.Fault
import android.content.ClipboardManager
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import pe.corx.bruh.Store
import pe.corx.bruh.device.Network

@Composable fun PairView(
    store: Store,
    onClose: (() -> Unit)? = null,
    onPaired: (() -> Unit)? = null,
) {
    var scanning by rememberSaveable { mutableStateOf(false) }
    var code by rememberSaveable { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val context = LocalContext.current
    val resources = LocalResources.current
    val focus = LocalFocusManager.current
    val haptic = LocalHapticFeedback.current
    // The code read with another camera. It only fills the field: who pairs is the user, not a link.
    LaunchedEffect(store.offered) { store.offered?.let { code = it; problem = null; store.offered = null } }
    var waiting by rememberSaveable { mutableStateOf("") }
    fun send(text: String) {
        busy = true; problem = null
        store.later {
            try {
                store.pair(text)
                onPaired?.invoke()
            } catch (why: Exception) {
                problem = if (!Network.allowed(context)) resources.getString(R.string.network_blocked)
                    else (why as? Fault)?.words(context) ?: why.message ?: resources.getString(R.string.pair_failed)
                haptic.performHapticFeedback(HapticFeedbackType.Reject)
            }
            busy = false
        }
    }
    // Asked when it is about to be needed. Without it the link is tried all the same: a VPN may not need it.
    val network = rememberNetworkPermission { send(waiting) }
    fun go(text: String) { focus.clearFocus(); waiting = text; network() }
    if (scanning) return ScanView({ scanning = false }) { scanning = false; go(it) }
    val him: @Composable ColumnScope.() -> Unit = {
        Face(if (busy) Mood.THINKING else if (problem == null) Mood.WARM else Mood.UNSURE, 132.dp, working = busy)
        Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(stringResource(R.string.hello), Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineLarge)
            Text(stringResource(R.string.pair_about), color = inks.soft, textAlign = TextAlign.Center, style = MaterialTheme.typography.bodyLarge)
        }
    }
    val doing: @Composable ColumnScope.() -> Unit = {
        val steps = listOf(R.string.pair_step_open, R.string.pair_step_press, R.string.pair_step_scan)
        val colors = rows()
        Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
            steps.forEachIndexed { i, step ->
                SegmentedListItem(segment(i, steps.size), Modifier.fillMaxWidth().semantics(mergeDescendants = true) { }, colors = colors, leadingContent = {
                    Box(Modifier.size(28.dp).clip(CircleShape).background(inks.fill), Alignment.Center) { Text("${i + 1}", style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Bold)) }
                }) { Text(stringResource(step), style = MaterialTheme.typography.bodyMedium) }
            }
        }
        Pill(stringResource(R.string.scan_code), { problem = null; scanning = true }, Modifier.fillMaxWidth(), filled = true, enabled = !busy, icon = Icons.Rounded.QrCodeScanner)
        Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                Field(code, stringResource(R.string.or_paste), { code = it }, Modifier.weight(1f), Modifier.clip(CircleShape).background(inks.card).heightIn(min = 48.dp).padding(horizontal = 16.dp, vertical = 13.dp), lines = 1,
                    options = KeyboardOptions(keyboardType = KeyboardType.Password, autoCorrectEnabled = false, imeAction = ImeAction.Go), action = { go(code) })
                if (code.isEmpty()) Pill(stringResource(R.string.paste), {
                    val text = context.getSystemService(ClipboardManager::class.java).primaryClip?.getItemAt(0)?.coerceToText(context)?.toString().orEmpty()
                    if (text.isBlank()) problem = resources.getString(R.string.nothing_copied) else { code = text; go(text) }
                }, enabled = !busy) else Pill(stringResource(R.string.pair), { go(code) }, enabled = !busy)
            }
            problem?.let {
                Row(Modifier.semantics { liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(8.dp)) {
                    Icon(Icons.Rounded.ErrorOutline, null, Modifier.size(18.dp), inks.ink)
                    Text(it, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
        Text(stringResource(R.string.pair_private),
            style = MaterialTheme.typography.bodySmall, color = inks.soft, textAlign = TextAlign.Center)
    }
    BoxWithConstraints(Modifier.fillMaxSize().systemBarsPadding().imePadding()) {
        val apart = Arrangement.spacedBy(22.dp)
        // Lying down there is no height for all of it: he and his hello on one side, what to do on the other.
        if (maxWidth >= 600.dp && maxWidth > maxHeight) Row(Modifier.fillMaxSize().padding(horizontal = 24.dp), Arrangement.spacedBy(32.dp, Alignment.CenterHorizontally)) {
            Column(Modifier.weight(1f, false).widthIn(max = 420.dp).fillMaxWidth().fillMaxHeight().verticalScroll(rememberScrollState()).padding(vertical = 16.dp), Arrangement.spacedBy(22.dp, Alignment.CenterVertically), Alignment.CenterHorizontally, content = him)
            Column(Modifier.weight(1f, false).widthIn(max = 520.dp).fillMaxWidth().fillMaxHeight().verticalScroll(rememberScrollState()).padding(vertical = 16.dp), apart, Alignment.CenterHorizontally, content = doing)
        } else Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 24.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Column(Modifier.widthIn(max = 520.dp).fillMaxWidth().padding(top = if (onClose != null) 48.dp else 28.dp, bottom = 32.dp), apart, Alignment.CenterHorizontally) { him(); doing() }
        }
        if (onClose != null) {
            Round(Icons.Rounded.Close, stringResource(R.string.close), onClose, Modifier.align(Alignment.TopEnd).padding(8.dp))
        }
    }
}
