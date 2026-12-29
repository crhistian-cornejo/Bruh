// Interactive code changes list and line-by-line diff viewer (protocol level 4), with native syntax highlighting.
package pe.corx.bruh.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.WrapText
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.zIndex
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import pe.corx.bruh.R
import pe.corx.bruh.Store
import pe.corx.bruh.link.*

/**
 * Interactive «N archivos +X −Y» pill on messages and task details: tapping opens the changed-files list
 * and line-by-line diff viewer when the computer supports level 4; on older computers it stays a plain figure.
 */
@Composable fun ChangesButton(
    store: Store,
    talk: String,
    item: String,
    changes: Changes,
    modifier: Modifier = Modifier,
) {
    var open by remember { mutableStateOf(false) }
    val haptic = LocalHapticFeedback.current
    if (store.reviews) {
        Surface(
            onClick = {
                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                open = true
            },
            modifier = modifier.heightIn(min = 38.dp),
            shape = CircleShape,
            color = inks.fill,
        ) {
            Box(Modifier.padding(horizontal = 14.dp, vertical = 8.dp), contentAlignment = Alignment.Center) {
                ChangesLabel(changes, opens = true)
            }
        }
        if (open) {
            ChangesDialog(store = store, talk = talk, item = item, onDismiss = { open = false })
        }
    } else {
        ChangesLabel(changes, opens = false)
    }
}

private data class DiffLine(
    val id: Int,
    val row: DiffRow,
    val text: AnnotatedString,
    val hidden: Int = 0,
)

/** Full-screen modal viewer for changed files and their line-by-line diffs. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable fun ChangesDialog(
    store: Store,
    talk: String,
    item: String,
    onDismiss: () -> Unit,
) {
    var selected by remember { mutableStateOf<ChangedFile?>(null) }
    var told by remember { mutableStateOf<ChangedFiles?>(null) }
    var failed by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()

    suspend fun loadFiles() {
        failed = false
        val found = store.changes(talk, item)
        told = found
        failed = found == null
    }

    LaunchedEffect(talk, item) { loadFiles() }

    Dialog(
        onDismissRequest = { if (selected != null) selected = null else onDismiss() },
        properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        Surface(Modifier.fillMaxSize(), color = inks.paper, contentColor = inks.ink) {
            BackHandler(enabled = selected != null) { selected = null }
            Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing)) {
                AnimatedContent(
                    targetState = selected,
                    transitionSpec = {
                        if (targetState != null) {
                            (slideInHorizontally(soft()) { it / 3 } + fadeIn(soft())) togetherWith fadeOut(soft())
                        } else {
                            fadeIn(soft()) togetherWith (slideOutHorizontally(soft()) { it / 3 } + fadeOut(soft()))
                        }
                    },
                    label = "changesNav",
                ) { file ->
                    if (file == null) {
                        FilesPage(
                            told = told,
                            failed = failed,
                            onRetry = { scope.launch { loadFiles() } },
                            onPick = { selected = it },
                            onClose = onDismiss,
                        )
                    } else {
                        DiffPage(
                            store = store,
                            talk = talk,
                            item = item,
                            file = file,
                            onBack = { selected = null },
                        )
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable private fun FilesPage(
    told: ChangedFiles?,
    failed: Boolean,
    onRetry: () -> Unit,
    onPick: (ChangedFile) -> Unit,
    onClose: () -> Unit,
) {
    Column(Modifier.fillMaxSize()) {
        Row(
            Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(start = 20.dp, end = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                stringResource(R.string.changes_label),
                Modifier.weight(1f).semantics { heading() },
                style = MaterialTheme.typography.titleLarge,
            )
            TextButton(onClick = onClose, shapes = ButtonDefaults.shapes()) {
                Text(stringResource(R.string.done_action), style = MaterialTheme.typography.labelLarge)
            }
        }
        HorizontalDivider(color = inks.line)
        when {
            told != null -> {
                val totalFiles = told.files.size + told.more
                val totalAdded = told.files.sumOf { it.added }
                val totalRemoved = told.files.sumOf { it.removed }
                LazyColumn(
                    Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    item("summary") {
                        Row(
                            Modifier.widthIn(max = 680.dp).fillMaxWidth().padding(horizontal = 8.dp, vertical = 6.dp)
                                .semantics(mergeDescendants = true) { },
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                pluralStringResource(R.plurals.files, totalFiles, totalFiles),
                                style = MaterialTheme.typography.labelMedium,
                                color = inks.soft,
                            )
                            Counts(totalAdded, totalRemoved, style = MaterialTheme.typography.labelMedium)
                        }
                    }
                    if (told.undone) {
                        item("undone") {
                            Text(
                                stringResource(R.string.changes_undone),
                                Modifier.widthIn(max = 680.dp).fillMaxWidth().padding(horizontal = 8.dp, vertical = 8.dp),
                                style = MaterialTheme.typography.bodySmall,
                                color = inks.soft,
                            )
                        }
                    }
                    items(told.files.indices.toList(), key = { told.files[it].path }) { idx ->
                        val file = told.files[idx]
                        Box(
                            Modifier.widthIn(max = 680.dp).fillMaxWidth()
                                .padding(bottom = if (idx == told.files.lastIndex) 12.dp else ListItemDefaults.SegmentedGap),
                        ) {
                            ChangedFileRow(
                                file = file,
                                shapes = segment(idx, told.files.size),
                                onClick = { onPick(file) },
                            )
                        }
                    }
                    if (told.more > 0) {
                        item("more") {
                            Text(
                                pluralStringResource(R.plurals.more_files_on_computer, told.more, told.more),
                                Modifier.widthIn(max = 680.dp).fillMaxWidth().padding(horizontal = 8.dp, vertical = 8.dp),
                                style = MaterialTheme.typography.bodySmall,
                                color = inks.soft,
                            )
                        }
                    }
                }
            }
            failed -> MissedChanges(onRetry)
            else -> Box(Modifier.fillMaxSize(), Alignment.Center) { Loading(Modifier.size(48.dp)) }
        }
    }
}

@Composable private fun ChangedFileRow(
    file: ChangedFile,
    shapes: ListItemShapes,
    onClick: () -> Unit,
) {
    val slash = file.path.lastIndexOf('/')
    val name = if (slash >= 0) file.path.substring(slash + 1) else file.path
    val folder = if (slash > 0) file.path.substring(0, slash) else ""
    val state = when (file.kind) {
        "A" -> stringResource(R.string.file_new)
        "D" -> stringResource(R.string.file_deleted)
        else -> ""
    }
    val under = listOf(state, folder).filter { it.isNotEmpty() }.joinToString(" · ")
    val stacked = LocalDensity.current.fontScale >= 1.35f

    SegmentedListItem(
        onClick = onClick,
        shapes = shapes,
        modifier = Modifier.fillMaxWidth().semantics(mergeDescendants = true) { },
        colors = rows(),
        leadingContent = { LanguageMark(file.path, 28.dp) },
        supportingContent = if (under.isNotEmpty() || stacked) {
            {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    if (under.isNotEmpty()) {
                        Text(under, style = MaterialTheme.typography.bodySmall, color = inks.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    if (stacked) Counts(file.added, file.removed)
                }
            }
        } else null,
        trailingContent = {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                if (!stacked) Counts(file.added, file.removed, style = MaterialTheme.typography.labelMedium)
                Icon(Icons.Rounded.ChevronRight, null, Modifier.size(18.dp), inks.faint)
            }
        },
    ) {
        Text(
            name,
            style = MaterialTheme.typography.bodyLarge.copy(
                textDecoration = if (file.kind == "D") TextDecoration.LineThrough else null,
            ),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable private fun MissedChanges(onRetry: () -> Unit) {
    Column(
        Modifier.fillMaxSize().padding(horizontal = 36.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(14.dp, Alignment.CenterVertically),
    ) {
        Icon(Icons.Rounded.WifiOff, null, Modifier.size(32.dp), inks.faint)
        Text(
            stringResource(R.string.could_not_read_changes),
            style = MaterialTheme.typography.bodyMedium,
            color = inks.soft,
            textAlign = TextAlign.Center,
        )
        Pill(stringResource(R.string.retry), onRetry)
    }
}

/** Line-by-line syntax-highlighted diff viewer with pinned line numbers, horizontal scroll or wrap, and expandable gaps. */
@Composable private fun DiffPage(
    store: Store,
    talk: String,
    item: String,
    file: ChangedFile,
    onBack: () -> Unit,
) {
    val name = remember(file.path) { file.path.substringAfterLast('/') }
    val c = inks
    val dark = LocalDark.current
    val haptic = LocalHapticFeedback.current
    val wrap = store.diffWrap
    var lines by remember(file.path) { mutableStateOf<List<DiffLine>?>(null) }
    var longer by remember(file.path) { mutableStateOf(false) }
    var note by remember(file.path) { mutableStateOf("") }
    var whole by remember(file.path) { mutableStateOf(false) }
    var failed by remember(file.path) { mutableStateOf(false) }
    var reveal by remember(file.path) { mutableIntStateOf(0) }
    var tries by remember(file.path) { mutableIntStateOf(0) }
    val listState = rememberLazyListState()
    val hScroll = rememberScrollState()

    LaunchedEffect(file.path, whole, tries, dark) {
        failed = false
        val diff = store.diff(talk, item, file.path, whole)
        if (diff == null) {
            failed = lines == null
            return@LaunchedEffect
        }
        val built = withContext(Dispatchers.Default) {
            val spans = Wire.ink(diff.rows, file.path)
            var last = 0
            diff.rows.mapIndexed { at, row ->
                val tint = when (row.kind) {
                    1 -> c.good
                    2 -> c.rose
                    else -> null
                }
                val rowSpans = if (row.kind == 3 || at >= spans.size) emptyList() else spans[at]
                val hidden = if (row.kind == 3) (row.new - last - 1).coerceAtLeast(0) else 0
                if (row.kind != 3 && row.new > 0) last = row.new
                DiffLine(
                    id = at,
                    row = row,
                    text = Painted.paint(row.text, rowSpans, dark = dark, softInk = c.soft, mark = row.mark, tint = tint),
                    hidden = hidden,
                )
            }
        }
        lines = built
        longer = diff.longer
        note = diff.note
        if (reveal > 8) {
            val idx = built.indexOfFirst { it.row.new >= reveal }
            if (idx >= 0) listState.scrollToItem((idx - 3).coerceAtLeast(0))
            reveal = 0
        }
    }

    Column(Modifier.fillMaxSize()) {
        Row(
            Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Round(Icons.AutoMirrored.Rounded.ArrowBack, stringResource(R.string.back), onBack)
            Column(Modifier.weight(1f).padding(horizontal = 4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Text(name, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Counts(file.added, file.removed, style = MaterialTheme.typography.labelSmall)
            }
            Round(
                icon = if (wrap) Icons.Rounded.SwapHoriz else Icons.AutoMirrored.Rounded.WrapText,
                name = stringResource(if (wrap) R.string.diff_unwrap else R.string.diff_wrap),
                onClick = {
                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    store.toggleDiffWrap(!wrap)
                },
            )
        }
        HorizontalDivider(color = inks.line)

        val shown = lines
        when {
            shown != null -> {
                val maxNum = remember(shown) { shown.maxOfOrNull { maxOf(it.row.old, it.row.new) } ?: 1 }
                val digitCount = remember(maxNum) { maxNum.toString().length.coerceAtLeast(2) }
                val longestCols = remember(shown) { shown.filter { it.row.kind != 3 }.maxOfOrNull { visualColumns(it.row.text) } ?: 0 }
                val density = LocalDensity.current
                val fontSp = 12.5f
                val charWidthDp = with(density) { (fontSp * 0.62f * fontScale).dp }
                val digitsWidth = charWidthDp * digitCount
                val gutterWidth = digitsWidth + charWidthDp + 22.dp

                BoxWithConstraints(Modifier.fillMaxSize()) {
                    val contentWidth = if (wrap) maxWidth else maxOf(maxWidth, gutterWidth + charWidthDp * longestCols + 32.dp)
                    val scrollMod = if (wrap) Modifier.fillMaxSize() else Modifier.fillMaxSize().horizontalScroll(hScroll)
                    Box(scrollMod) {
                        LazyColumn(
                            state = listState,
                            modifier = Modifier.width(contentWidth).fillMaxHeight(),
                            contentPadding = PaddingValues(vertical = 6.dp),
                        ) {
                            items(shown, key = { it.id }) { line ->
                                if (line.row.kind == 3) {
                                    DiffGapRow(
                                        line = line,
                                        pinOffsetPx = if (wrap) 0f else hScroll.value.toFloat(),
                                        onExpand = {
                                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                            reveal = (line.row.new - line.hidden).coerceAtLeast(1)
                                            whole = true
                                        },
                                    )
                                } else {
                                    DiffCodeRow(
                                        line = line,
                                        digitsWidth = digitsWidth,
                                        signWidth = charWidthDp + 2.dp,
                                        fontSp = fontSp,
                                        wrap = wrap,
                                        pinOffsetPx = if (wrap) 0f else hScroll.value.toFloat(),
                                    )
                                }
                            }
                            if (note.isNotEmpty()) {
                                item("note") {
                                    Text(
                                        note,
                                        Modifier.padding(16.dp).graphicsLayer { translationX = if (wrap) 0f else hScroll.value.toFloat() },
                                        style = MaterialTheme.typography.bodySmall,
                                        color = inks.soft,
                                    )
                                }
                            }
                            if (longer) {
                                item("longer") {
                                    Text(
                                        stringResource(R.string.diff_continues),
                                        Modifier.padding(16.dp).graphicsLayer { translationX = if (wrap) 0f else hScroll.value.toFloat() },
                                        style = MaterialTheme.typography.bodySmall,
                                        color = inks.soft,
                                    )
                                }
                            }
                        }
                    }
                }
            }
            failed -> MissedChanges { tries++ }
            else -> Box(Modifier.fillMaxSize(), Alignment.Center) { Loading(Modifier.size(48.dp)) }
        }
    }
}

@Composable private fun DiffCodeRow(
    line: DiffLine,
    digitsWidth: Dp,
    signWidth: Dp,
    fontSp: Float,
    wrap: Boolean,
    pinOffsetPx: Float,
) {
    val row = line.row
    val tint = when (row.kind) {
        1 -> inks.good
        2 -> inks.rose
        else -> null
    }
    val rowBg = tint?.copy(alpha = 0.11f) ?: Color.Transparent
    val number = if (row.kind == 2) row.old else row.new
    val sign = when (row.kind) {
        1 -> "+"
        2 -> "−"
        else -> " "
    }
    val kindWord = when (row.kind) {
        1 -> stringResource(R.string.diff_line_added)
        2 -> stringResource(R.string.diff_line_removed)
        else -> stringResource(R.string.diff_line_context)
    }
    val mono = MaterialTheme.typography.bodySmall.copy(
        fontFamily = FontFamily.Monospace,
        fontSize = fontSp.sp,
        lineHeight = (fontSp * 1.45f).sp,
        fontFeatureSettings = "tnum",
    )

    Row(
        Modifier
            .fillMaxWidth()
            .height(IntrinsicSize.Min)
            .background(rowBg)
            .semantics(mergeDescendants = true) { contentDescription = "$kindWord $number: ${row.text}" },
        verticalAlignment = Alignment.Top,
    ) {
        // Pinned gutter: solid paper + subtle row tint so scrolling code passes cleanly underneath.
        Box(
            Modifier
                .fillMaxHeight()
                .graphicsLayer { translationX = pinOffsetPx }
                .zIndex(1f)
                .background(inks.paper)
                .background(rowBg),
        ) {
            if (tint != null) {
                Box(Modifier.align(Alignment.CenterStart).fillMaxHeight().width(3.dp).background(tint.copy(alpha = 0.8f)))
            }
            Row(
                Modifier.padding(start = 8.dp, end = 6.dp, top = 2.dp, bottom = 2.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Text(
                    if (number > 0) "$number" else "",
                    Modifier.width(digitsWidth),
                    style = mono,
                    color = tint ?: inks.faint,
                    textAlign = TextAlign.End,
                    maxLines = 1,
                )
                Text(
                    sign,
                    Modifier.width(signWidth),
                    style = mono.copy(fontWeight = FontWeight.Medium),
                    color = tint ?: inks.faint,
                    textAlign = TextAlign.Center,
                    maxLines = 1,
                )
            }
        }
        SelectionContainer(Modifier.weight(1f)) {
            Text(
                line.text,
                Modifier.fillMaxWidth().padding(top = 2.dp, bottom = 2.dp, end = 12.dp),
                style = mono,
                color = inks.ink,
                softWrap = wrap,
            )
        }
    }
}

@Composable private fun DiffGapRow(
    line: DiffLine,
    pinOffsetPx: Float,
    onExpand: () -> Unit,
) {
    val hiddenLabel = if (line.hidden > 0) pluralStringResource(R.plurals.unchanged_lines, line.hidden, line.hidden) else ""
    val header = line.row.text.trim()
    val words = listOf(hiddenLabel, header).filter { it.isNotEmpty() }.joinToString("  ·  ").ifEmpty { "···" }
    val expandable = line.hidden > 0
    val hint = if (expandable) stringResource(R.string.view_whole_file) else null

    Box(
        Modifier
            .fillMaxWidth()
            .heightIn(min = if (expandable) 42.dp else 30.dp)
            .background(inks.ink.copy(alpha = 0.045f))
            .then(if (expandable) Modifier.clickable(onClickLabel = hint, onClick = onExpand) else Modifier),
        contentAlignment = Alignment.CenterStart,
    ) {
        Row(
            Modifier
                .padding(horizontal = 12.dp, vertical = 6.dp)
                .graphicsLayer { translationX = pinOffsetPx },
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (expandable) Icon(Icons.Rounded.UnfoldMore, null, Modifier.size(16.dp), inks.soft)
            Text(words, style = MaterialTheme.typography.labelSmall, color = inks.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

private fun visualColumns(text: String): Int {
    var count = 0
    for (ch in text) count += if (ch.code < 0x1100) 1 else 2
    return count
}
