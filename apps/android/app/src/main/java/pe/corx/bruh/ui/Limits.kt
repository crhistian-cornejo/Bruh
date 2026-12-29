// Limits tab: what is left of each plan, grouped by provider, with time-window filter and expected-pace gauge.
package pe.corx.bruh.ui

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.BarChart
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import pe.corx.bruh.R
import pe.corx.bruh.Reach
import pe.corx.bruh.Store
import pe.corx.bruh.link.Usage
import pe.corx.bruh.logic.even
import pe.corx.bruh.logic.left
import pe.corx.bruh.logic.relative

@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable fun LimitsScreen(
    store: Store,
    bottomInset: Dp,
    onOpenSettings: () -> Unit,
) {
    val usage = store.room?.usage.orEmpty()
    val spans = remember(usage) { usage.map { it.span }.filter { it.isNotEmpty() }.distinct() }
    var span by rememberSaveable { mutableStateOf("") }
    val activeSpan = if (span.isEmpty() || span in spans) span else ""
    val shown = remember(usage, activeSpan) {
        usage.filter { activeSpan.isEmpty() || it.span == activeSpan }
    }
    val names = remember(shown) { shown.map { it.name }.distinct() }
    val pull = rememberPullToRefreshState()

    PullToRefreshBox(
        isRefreshing = false,
        onRefresh = { store.look() },
        modifier = Modifier.fillMaxSize(),
        state = pull,
        indicator = { PullToRefreshDefaults.LoadingIndicator(pull, false, Modifier.align(Alignment.TopCenter), containerColor = inks.card, color = inks.ink) },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = bottomInset + 24.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            item("header") {
                Box(Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(bottom = 14.dp)) {
                    Text(stringResource(R.string.tab_limits), Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineLarge)
                }
            }
            if (store.room != null && store.reach != Reach.Here) {
                item("reach") { ReachLine(store, Modifier.widthIn(max = 640.dp).fillMaxWidth()) }
            }
            if (store.room == null) {
                item("waiting") { WaitingView(store, onOpenSettings, Modifier.widthIn(max = 640.dp)) }
            } else if (usage.isEmpty()) {
                item("empty") {
                    Empty(
                        Icons.Rounded.BarChart,
                        stringResource(R.string.limits_empty_title),
                        stringResource(R.string.limits_empty_text),
                        Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(top = 72.dp),
                    )
                }
            } else {
                if (spans.size > 1) {
                    item("filter") {
                        SpanFilter(
                            spans = listOf("") + spans,
                            selected = activeSpan,
                            onSelect = { span = it },
                            modifier = Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(bottom = 18.dp),
                        )
                    }
                }
                names.forEach { name ->
                    val meters = shown.filter { it.name == name }
                    val plan = meters.firstOrNull { it.plan.isNotEmpty() }?.plan.orEmpty()
                    item("prov-$name") {
                        Row(
                            Modifier
                                .widthIn(max = 640.dp)
                                .fillMaxWidth()
                                .animateItem()
                                .padding(start = 8.dp, top = 8.dp, bottom = 10.dp)
                                .semantics(mergeDescendants = true) { heading() },
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            ProviderLogo(name, 26.dp)
                            Text(name, style = MaterialTheme.typography.titleLarge)
                            if (plan.isNotEmpty()) {
                                Text(plan, style = MaterialTheme.typography.bodyMedium, color = inks.soft)
                            }
                        }
                    }
                    items(meters, key = { "m-${it.name}-${it.span}" }) { meter ->
                        Box(Modifier.widthIn(max = 640.dp).fillMaxWidth().animateItem().padding(bottom = 14.dp)) {
                            LimitMeterCard(meter)
                        }
                    }
                }
            }
        }
    }
}

/** Material 3 Expressive connected ToggleButton group for filtering quota windows. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable private fun SpanFilter(
    spans: List<String>,
    selected: String,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val haptic = LocalHapticFeedback.current
    val colors = ToggleButtonDefaults.colors(
        containerColor = inks.card,
        contentColor = inks.soft,
        checkedContainerColor = inks.ink,
        checkedContentColor = inks.card,
    )
    Row(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween),
    ) {
        spans.forEachIndexed { i, option ->
            val checked = option == selected
            val shapes = when (i) {
                0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                spans.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
            }
            ToggleButton(
                checked = checked,
                onCheckedChange = {
                    if (!checked) {
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        onSelect(option)
                    }
                },
                modifier = Modifier.weight(1f).semantics { role = Role.RadioButton },
                shapes = shapes,
                colors = colors,
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 10.dp),
            ) {
                Text(
                    if (option.isEmpty()) stringResource(R.string.all_spans) else option,
                    style = MaterialTheme.typography.labelLarge.copy(fontWeight = if (checked) FontWeight.SemiBold else FontWeight.Medium),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@Composable private fun LimitMeterCard(usage: Usage) {
    val reduced = LocalReduced.current
    var appeared by remember(usage.name, usage.span) { mutableStateOf(reduced) }
    LaunchedEffect(usage.name, usage.span) { appeared = true }
    val nowSec = System.currentTimeMillis() / 1000
    val left = usage.left
    val even = usage.even(nowSec)
    val shownLeft by animateFloatAsState(
        targetValue = if (appeared) left.toFloat() else 0f,
        animationSpec = if (reduced) tween(0) else tween(850, delayMillis = 50, easing = FastOutSlowInEasing),
        label = "limitLeft",
    )
    val goodPace = even == null || left + 0.02 >= even
    val paceWord = even?.let { stringResource(if (goodPace) R.string.pace_good else R.string.pace_fast) }

    Card(
        modifier = Modifier.semantics(mergeDescendants = true) {
            if (paceWord != null) stateDescription = paceWord
        },
        padding = 20.dp,
        gap = 10.dp,
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(usage.span, Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
                if (paceWord != null) {
                    Text(
                        paceWord,
                        style = MaterialTheme.typography.labelLarge,
                        color = if (goodPace) inks.soft else inks.rose,
                    )
                }
            }
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.Bottom,
            ) {
                Text(
                    stringResource(R.string.percent_value, (shownLeft * 100f).roundToInt()),
                    style = MaterialTheme.typography.displayMedium.copy(
                        fontWeight = FontWeight.Bold,
                        fontFeatureSettings = "tnum",
                    ),
                )
                Text(
                    stringResource(R.string.remaining_word),
                    Modifier.padding(bottom = 9.dp),
                    style = MaterialTheme.typography.bodyLarge,
                    color = inks.soft,
                )
            }
        }
        usage.resets?.let { resets ->
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Rounded.Refresh, null, Modifier.size(15.dp), inks.soft)
                Text(
                    stringResource(R.string.renews, relative(resets, nowSec).words(LocalResources.current)),
                    style = MaterialTheme.typography.bodySmall,
                    color = inks.soft,
                )
            }
        }
        PaceGauge(left = shownLeft, even = even?.toFloat(), modifier = Modifier.fillMaxWidth().padding(top = 4.dp))
    }
}

/** Thick quota bar: solid fill for what is left, diagonal stripes for what was spent, and a notch at expected pace. */
@Composable private fun PaceGauge(left: Float, even: Float?, modifier: Modifier = Modifier) {
    val stripeColor = inks.ink.copy(alpha = 0.16f)
    val fillColor = inks.ink.copy(alpha = 0.84f)
    val notchColor = inks.ink
    val haloColor = inks.card
    Box(modifier.height(42.dp).clearAndSetSemantics { }, contentAlignment = Alignment.Center) {
        Canvas(
            Modifier
                .fillMaxWidth()
                .height(34.dp)
                .clip(RoundedCornerShape(10.dp)),
        ) {
            val step = 8.dp.toPx()
            val stroke = 1.4.dp.toPx()
            var x = -size.height
            while (x <= size.width) {
                drawLine(stripeColor, Offset(x, size.height), Offset(x + size.height, 0f), strokeWidth = stroke)
                x += step
            }
            val filledW = size.width * left.coerceIn(0f, 1f)
            if (filledW > 0f) {
                drawRect(fillColor, topLeft = Offset.Zero, size = Size(filledW, size.height))
            }
        }
        if (even != null) {
            Canvas(Modifier.fillMaxWidth().height(42.dp)) {
                val barW = 3.dp.toPx()
                val haloW = 9.dp.toPx()
                val cx = (size.width * even.coerceIn(0f, 1f)).coerceIn(haloW / 2f, size.width - haloW / 2f)
                drawRect(haloColor, topLeft = Offset(cx - haloW / 2f, 2.dp.toPx()), size = Size(haloW, size.height - 4.dp.toPx()))
                drawRoundRect(
                    color = notchColor,
                    topLeft = Offset(cx - barW / 2f, 0f),
                    size = Size(barW, size.height),
                    cornerRadius = CornerRadius(barW / 2f, barW / 2f),
                )
            }
        }
    }
}
