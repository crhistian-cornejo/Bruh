// First-launch interactive welcome tour (matching `WelcomeView.swift` & `WelcomeArt.swift`):
// three illustrated steps over the parallax panorama + walking cat, flowing directly into pairing.
package pe.corx.bruh.ui

import androidx.compose.animation.*
import androidx.compose.foundation.*
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import pe.corx.bruh.R
import pe.corx.bruh.Store
import pe.corx.bruh.device.Sounds
import pe.corx.bruh.link.Status
import pe.corx.bruh.scenery.Engraving
import pe.corx.bruh.scenery.PanoramaView
import pe.corx.bruh.scenery.SceneryTouch
import pe.corx.bruh.scenery.observeSceneryTouch

private val SAMPLE_ANA = listOf(0xffeadbL, 0xfa9f78L, 0xf08335L, 0xffc157L, 0xfff0a3L, 0xd65e4dL, 0xfff1ccL)
private const val SAMPLE_AGENT = "Ana"
private const val SAMPLE_CMD = "git push origin main"

/**
 * Interactive onboarding: 3 story steps + pairing (when `onClose == null`), or 3 replayable steps (from Settings).
 */
@Composable fun WelcomeView(
    store: Store,
    onClose: (() -> Unit)? = null,
) {
    val steps = if (onClose == null) 4 else 3
    val pager = rememberPagerState(initialPage = 0) { steps }
    val scope = rememberCoroutineScope()
    val haptic = LocalHapticFeedback.current
    val reduced = LocalReduced.current
    var touch by remember { mutableStateOf<SceneryTouch?>(null) }
    var pokes by remember { mutableIntStateOf(0) }
    var sampleAnswer by remember { mutableStateOf<Boolean?>(null) }

    val progress by remember {
        derivedStateOf { (pager.currentPage + pager.currentPageOffsetFraction).toDouble().coerceIn(0.0, (steps - 1).toDouble()) }
    }
    val step = pager.currentPage
    val leaving = if (onClose == null) Engraving.smooth(progress - 2.0).toFloat() else 0f

    LaunchedEffect(step) {
        if (step == 0) sampleAnswer = null
        if (step == 3) store.markWelcomed()
        if (step > 0) haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
    }

    val titles = listOf(R.string.welcome_title_0, R.string.welcome_title_1, R.string.welcome_title_2)
    val lines = listOf(R.string.welcome_line_0, R.string.welcome_line_1, R.string.welcome_line_2)

    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .background(inks.paper)
            .observeSceneryTouch { touch = it },
    ) {
        val wide = maxWidth > maxHeight
        // Parallax engraved mountains + sky + walking cat behind the pages
        PanoramaView(
            progress = progress,
            riseDp = if (wide) 76f else 116f,
            orbTopDp = if (wide) 52f else 210f,
            skyAlpha = 1f - leaving,
            paused = leaving > 0.99f,
            touch = touch,
            modifier = Modifier
                .matchParentSize()
                .graphicsLayer {
                    alpha = 1f - 0.66f * leaving
                    translationY = if (reduced) 0f else 120.dp.toPx() * leaving
                },
        )

        HorizontalPager(
            state = pager,
            modifier = Modifier.fillMaxSize(),
        ) { page ->
            if (page == 3) {
                PairView(store = store)
            } else {
                val pageAlpha = max(0f, 1f - 1.4f * abs(progress - page).toFloat())
                Column(
                    Modifier
                        .fillMaxSize()
                        .statusBarsPadding()
                        .navigationBarsPadding()
                        .padding(top = 56.dp, bottom = if (wide) 76.dp else 126.dp, start = 24.dp, end = 24.dp)
                        .verticalScroll(rememberScrollState()),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(24.dp, Alignment.CenterVertically),
                ) {
                    Column(
                        Modifier
                            .widthIn(max = 520.dp)
                            .graphicsLayer { alpha = pageAlpha },
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Text(
                            stringResource(titles[page]),
                            Modifier.semantics { heading() },
                            style = MaterialTheme.typography.headlineLarge.copy(fontWeight = FontWeight.Bold),
                            textAlign = TextAlign.Center,
                        )
                        Text(
                            stringResource(lines[page]),
                            style = MaterialTheme.typography.bodyLarge,
                            color = inks.soft,
                            textAlign = TextAlign.Center,
                        )
                    }

                    Box(
                        Modifier.widthIn(max = 420.dp).fillMaxWidth(),
                        contentAlignment = Alignment.Center,
                    ) {
                        when (page) {
                            0 -> {
                                Box(
                                    Modifier
                                        .size(180.dp)
                                        .clip(CircleShape)
                                        .clickable(
                                            interactionSource = remember { MutableInteractionSource() },
                                            indication = null,
                                        ) {
                                            pokes++
                                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                            store.play(Sounds.Kind.TAP)
                                        }
                                        .semantics { contentDescription = "Bruh" },
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Face(mood = Mood.WARM, size = 168.dp, poked = pokes)
                                }
                            }
                            1 -> TasksSample(
                                answer = sampleAnswer,
                                live = step == 1,
                                pokes = pokes,
                                onPoke = {
                                    pokes++
                                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    store.play(Sounds.Kind.TAP)
                                },
                                onAnswer = { chosen ->
                                    sampleAnswer = chosen
                                    if (chosen == true) {
                                        haptic.performHapticFeedback(HapticFeedbackType.Confirm)
                                        store.play(Sounds.Kind.RECEIVE)
                                    } else {
                                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                        store.play(Sounds.Kind.PICK)
                                    }
                                },
                            )
                            else -> LinkSample(
                                live = step == 2 && !reduced,
                                pokes = pokes,
                                onPoke = {
                                    pokes++
                                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    store.play(Sounds.Kind.TAP)
                                },
                            )
                        }
                    }
                }
            }
        }

        // Top-right corner: Saltar (first run) or Close (replayed from Settings)
        if (leaving < 0.95f) {
            Box(
                Modifier
                    .align(Alignment.TopEnd)
                    .statusBarsPadding()
                    .padding(horizontal = 16.dp, vertical = 10.dp)
                    .graphicsLayer { alpha = 1f - leaving },
            ) {
                if (onClose != null) {
                    Surface(
                        onClick = onClose,
                        shape = CircleShape,
                        color = inks.card,
                        shadowElevation = 2.dp,
                        border = BorderStroke(1.dp, inks.line),
                        modifier = Modifier.size(40.dp),
                    ) {
                        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                            Icon(Icons.Rounded.Close, stringResource(R.string.close), Modifier.size(20.dp), inks.ink)
                        }
                    }
                } else {
                    Surface(
                        onClick = {
                            store.markWelcomed()
                            scope.launch {
                                if (reduced) pager.scrollToPage(steps - 1)
                                else pager.animateScrollToPage(steps - 1)
                            }
                        },
                        shape = CircleShape,
                        color = inks.card,
                        shadowElevation = 2.dp,
                        border = BorderStroke(1.dp, inks.line),
                    ) {
                        Text(
                            stringResource(R.string.welcome_skip),
                            Modifier.padding(horizontal = 16.dp, vertical = 9.dp),
                            style = MaterialTheme.typography.labelLarge,
                        )
                    }
                }
            }
        }

        // Bottom controls: stretching page dots + primary button
        if (leaving < 0.95f) {
            val buttonLabel = when {
                step == 0 -> stringResource(R.string.welcome_start)
                onClose != null && step == steps - 1 -> stringResource(R.string.done_action)
                else -> stringResource(R.string.welcome_next)
            }
            Column(
                Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .padding(horizontal = 24.dp, vertical = 16.dp)
                    .graphicsLayer {
                        alpha = 1f - leaving
                        translationY = if (reduced) 0f else 36.dp.toPx() * leaving
                    },
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                val stepDesc = stringResource(R.string.position, step + 1, steps)
                Row(
                    Modifier.semantics { contentDescription = stepDesc },
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    for (i in 0 until steps) {
                        val near = max(0f, 1f - abs(progress - i).toFloat())
                        Box(
                            Modifier
                                .width((6f + 14f * near).dp)
                                .height(6.dp)
                                .clip(CircleShape)
                                .background(inks.ink.copy(alpha = 0.22f + 0.78f * near)),
                        )
                    }
                }
                Pill(
                    text = buttonLabel,
                    onClick = {
                        if (step < steps - 1) {
                            scope.launch {
                                if (reduced) pager.scrollToPage(step + 1)
                                else pager.animateScrollToPage(step + 1)
                            }
                        } else {
                            onClose?.invoke()
                        }
                    },
                    modifier = Modifier.widthIn(max = 420.dp).fillMaxWidth(),
                    filled = true,
                )
            }
        }
    }
}

/** Step 2 interactive miniature: live agent card, tryable permission prompt, and a short chat exchange. */
@Composable private fun TasksSample(
    answer: Boolean?,
    live: Boolean,
    pokes: Int,
    onPoke: () -> Unit,
    onAnswer: (Boolean?) -> Unit,
) {
    Column(Modifier.widthIn(max = 360.dp).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        // Working agent row
        Surface(shape = Round, color = inks.card, shadowElevation = 2.dp, border = BorderStroke(1.dp, inks.line)) {
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                AgentHead(SAMPLE_ANA, 32.dp)
                Column(Modifier.weight(1f)) {
                    Text(SAMPLE_AGENT, style = MaterialTheme.typography.titleSmall)
                    Text(stringResource(R.string.welcome_sample_tests), style = MaterialTheme.typography.bodySmall, color = inks.soft)
                }
                if (live) StatusSign(Status.WORKING) else StatusSign(Status.IDLE)
            }
        }

        // Interactive approval card
        Surface(shape = Round, color = inks.card, shadowElevation = 2.dp, border = BorderStroke(1.dp, inks.line)) {
            Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Icon(Icons.Rounded.PanTool, null, Modifier.size(16.dp), inks.ink)
                    Text(stringResource(R.string.welcome_sample_push), style = MaterialTheme.typography.titleMedium)
                }
                Box(Modifier.fillMaxWidth().clip(Small).background(inks.fill).padding(horizontal = 12.dp, vertical = 10.dp)) {
                    Text(SAMPLE_CMD, style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace))
                }
                AnimatedContent(targetState = answer, label = "sampleAnswer") { chosen ->
                    if (chosen != null) {
                        Row(
                            Modifier
                                .fillMaxWidth()
                                .clip(Small)
                                .clickable { onAnswer(null) }
                                .heightIn(min = 44.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(
                                if (chosen) Icons.Rounded.CheckCircle else Icons.Rounded.Cancel,
                                null,
                                Modifier.size(18.dp),
                                if (chosen) inks.good else inks.soft,
                            )
                            Text(
                                stringResource(if (chosen) R.string.welcome_allowed else R.string.welcome_denied),
                                style = MaterialTheme.typography.labelLarge,
                            )
                        }
                    } else {
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            Pill(stringResource(R.string.no), { onAnswer(false) }, Modifier.weight(1f))
                            Pill(stringResource(R.string.allow_once), { onAnswer(true) }, Modifier.weight(1f), filled = true)
                        }
                    }
                }
            }
        }

        // User bubble
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
            Box(Modifier.clip(Round).background(inks.ink).padding(horizontal = 16.dp, vertical = 10.dp)) {
                Text(stringResource(R.string.welcome_sample_q), style = MaterialTheme.typography.bodyMedium, color = inks.card)
            }
        }

        // Bruh reply with mood reacting to permission answer
        Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val mood = when (answer) {
                true -> Mood.DELIGHTED
                false -> Mood.UNSURE
                null -> Mood.CURIOUS
            }
            Box(Modifier.clip(CircleShape).clickable(onClick = onPoke)) {
                Face(mood = mood, size = 44.dp, lookTarget = Offset(0.5f, -0.1f), poked = pokes)
            }
            Surface(shape = Round, color = inks.card, shadowElevation = 2.dp, border = BorderStroke(1.dp, inks.line)) {
                Text(
                    stringResource(R.string.welcome_sample_a),
                    Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        }
    }
}

/** Step 3 illustration: the user's computer and phone connected by an encrypted dotted arc. */
@Composable private fun LinkSample(
    live: Boolean,
    pokes: Int,
    onPoke: () -> Unit,
) {
    var turn by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(live) {
        if (!live) return@LaunchedEffect
        val start = System.currentTimeMillis()
        while (true) {
            turn = (((System.currentTimeMillis() - start) / 1000.0) * 0.4 % 1.0).toFloat()
            delay(83L)
        }
    }

    val c = inks
    Box(Modifier.size(width = 320.dp, height = 216.dp)) {
        // Dotted encrypted arc from computer to phone
        Canvas(Modifier.matchParentSize()) {
            val sx = size.width / 320f
            val sy = size.height / 216f
            fun along(t: Float): Offset {
                val u = 1f - t
                val x = (u * u * 124f + 2f * u * t * 206f + t * t * 276f) * sx
                val y = (u * u * 74f + 2f * u * t * (-18f) + t * t * 80f) * sy
                return Offset(x, y)
            }
            for (n in 0..22) {
                val t = n / 22f
                val at = along(t)
                val swell = if (live) max(0f, max(1f - abs(t - turn) * 8f, 1f - abs(t - (1f - turn)) * 8f)) else 0f
                val radius = (1.6f + 1.4f * swell) * sx
                drawCircle(c.ink.copy(alpha = 0.28f + 0.72f * swell), radius, at)
            }
        }

        // Computer laptop silhouette with Bruh inside
        Column(
            Modifier.align(Alignment.BottomStart).padding(start = 10.dp, bottom = 6.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Surface(
                modifier = Modifier.size(width = 186.dp, height = 122.dp),
                shape = RoundedCornerShape(18.dp),
                color = c.card,
                shadowElevation = 3.dp,
                border = BorderStroke(2.5.dp, c.ink),
            ) {
                Box(Modifier.fillMaxSize().clickable(onClick = onPoke), contentAlignment = Alignment.Center) {
                    Face(mood = Mood.CALM, size = 66.dp, lookTarget = Offset(0.75f, 0.15f), poked = pokes)
                }
            }
            Box(
                Modifier
                    .width(214.dp)
                    .height(8.dp)
                    .clip(RoundedCornerShape(bottomStart = 8.dp, bottomEnd = 8.dp))
                    .background(c.ink),
            )
        }

        // Phone silhouette
        Surface(
            modifier = Modifier.align(Alignment.BottomEnd).padding(end = 12.dp, bottom = 8.dp).size(width = 68.dp, height = 128.dp),
            shape = RoundedCornerShape(18.dp),
            color = c.card,
            shadowElevation = 3.dp,
            border = BorderStroke(2.5.dp, c.ink),
        ) {
            Column(
                Modifier.fillMaxSize().padding(horizontal = 8.dp, vertical = 9.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.SpaceBetween,
            ) {
                Box(Modifier.size(width = 22.dp, height = 5.dp).clip(CircleShape).background(c.ink))
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically) {
                        AgentHead(SAMPLE_ANA, 16.dp)
                        Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                            Box(Modifier.size(width = 24.dp, height = 5.dp).clip(CircleShape).background(c.ink.copy(alpha = 0.16f)))
                            Box(Modifier.size(width = 17.dp, height = 5.dp).clip(CircleShape).background(c.ink.copy(alpha = 0.16f)))
                        }
                    }
                    Box(Modifier.size(width = 44.dp, height = 5.dp).clip(CircleShape).background(c.ink.copy(alpha = 0.16f)))
                    Box(Modifier.size(width = 34.dp, height = 5.dp).clip(CircleShape).background(c.ink.copy(alpha = 0.16f)))
                }
                Box(Modifier.size(width = 42.dp, height = 13.dp).clip(CircleShape).background(c.ink))
            }
        }

        // Floating lock badge at midpoint of the arc
        Surface(
            modifier = Modifier.align(Alignment.TopCenter).padding(top = 12.dp, start = 82.dp).size(38.dp),
            shape = CircleShape,
            color = c.card,
            shadowElevation = 4.dp,
            border = BorderStroke(1.dp, c.line),
        ) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Icon(Icons.Rounded.Lock, null, Modifier.size(17.dp), c.ink)
            }
        }
    }
}
