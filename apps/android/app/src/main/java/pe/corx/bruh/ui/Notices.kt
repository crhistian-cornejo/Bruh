// Notices tab: everything waiting for an answer and conversations ready for review.
package pe.corx.bruh.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.NotificationsNone
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import pe.corx.bruh.R
import pe.corx.bruh.Reach
import pe.corx.bruh.Store
import pe.corx.bruh.link.Status

@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable fun NoticesScreen(
    store: Store,
    bottomInset: Dp,
    selected: String?,
    onOpenTalk: (String) -> Unit,
    onOpenSettings: () -> Unit,
) {
    val pull = rememberPullToRefreshState()
    var readyOpen by rememberSaveable { mutableStateOf(true) }
    val asks = store.approvals
    val ready = remember(store.talks) { store.talks.filter { it.status == Status.READY }.sortedByDescending { it.at } }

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
                    Text(stringResource(R.string.tab_notices), Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineLarge)
                }
            }
            if (store.room != null && store.reach != Reach.Here) {
                item("reach") { ReachLine(store, Modifier.widthIn(max = 640.dp).fillMaxWidth()) }
            }
            if (store.room == null) {
                item("waiting") { WaitingView(store, onOpenSettings, Modifier.widthIn(max = 640.dp)) }
            } else if (asks.isEmpty() && ready.isEmpty()) {
                item("empty") {
                    Empty(
                        Icons.Rounded.NotificationsNone,
                        stringResource(R.string.notices_empty_title),
                        stringResource(R.string.notices_empty_text),
                        Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(top = 72.dp),
                    )
                }
            } else {
                if (asks.isNotEmpty()) {
                    items(asks, key = { "ask-${it.id}" }) { approval ->
                        Box(Modifier.widthIn(max = 640.dp).fillMaxWidth().animateItem().padding(bottom = 14.dp)) {
                            ApprovalCard(
                                store = store,
                                approval = approval,
                                task = store.talk(approval.talk)?.title,
                                onOpenTalk = { onOpenTalk(approval.talk) },
                            )
                        }
                    }
                }
                if (ready.isNotEmpty()) {
                    item("ready-header") {
                        FoldHeader(
                            title = stringResource(R.string.status_ready),
                            expanded = readyOpen,
                            onToggle = { readyOpen = !readyOpen },
                            modifier = Modifier.widthIn(max = 640.dp).padding(top = if (asks.isNotEmpty()) 8.dp else 0.dp),
                            count = ready.size,
                        )
                    }
                    if (readyOpen) {
                        itemsIndexed(ready, key = { _, t -> "ready-${t.id}" }) { i, talk ->
                            Box(Modifier.widthIn(max = 640.dp).fillMaxWidth().animateItem().padding(bottom = ListItemDefaults.SegmentedGap)) {
                                HomeTalkRow(
                                    store = store,
                                    talk = talk,
                                    shapes = segment(i, ready.size),
                                    selected = selected?.let { it == talk.id },
                                    onClick = { onOpenTalk(talk.id) },
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
