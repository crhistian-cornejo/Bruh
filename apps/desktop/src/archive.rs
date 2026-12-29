//! Archived conversations: the sidebar row, the dedicated «Archivadas» page (with search, compression savings summary,
//! read-only preview, one-click unarchive and permanent delete) and a brief undo toast right after archiving.
use crate::{cards::files::weight, feel::{RowLight, row, rows as lit_rows}, look::*, room::{BackIn as _, Carried, Room, Side, settings}, sides::{self, geometry::{CORNER, EDGE, ICON, ROW}, list::{ago, fold, place}, marks::Marks}, speech::tip::{Edge, tip}, stage::{self, Page}};
use bruh_core::{archive::{Archived, Summary}, desk::{Desk, State as DeskState, Status}, model::{Chat, now}};
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};
use gpui_component::input::{Input, InputEvent, InputState};
use std::{cell::Cell, collections::HashSet, rc::Rc, sync::Arc, time::Duration};

pub const RAIL_ROW: f32 = ROW;
/// Preference key storing the inactivity window in hours (`0` disables auto-archiving).
pub const AUTO_KEY: &str = "autoArchiveHours";
/// Whether the loose chats, those of no folder, go away on their own too. Nobody asked them to: off until the user says so.
pub const CHATS_KEY: &str = "autoArchiveChats";
/// Default auto-archive window: 2 hours without activity.
pub const DEFAULT_AUTO_HOURS: u64 = 2;
const PAD: f32 = 14.0;
const WIDE: f32 = 720.0;
const COLUMN: f32 = 660.0;

fn top(roomy: bool) -> f32 { if roomy { crate::sides::geometry::ROUND } else { PAD } }
fn list_width(width: f32) -> f32 { (width * 0.44).clamp(300.0, 400.0) }

/// Configured inactivity threshold in hours (`0` disables auto-archiving).
pub fn auto_hours(room: &Room) -> u64 {
    let raw = room.body.prefs.text(AUTO_KEY);
    if raw.is_empty() { DEFAULT_AUTO_HOURS } else { raw.parse::<u64>().unwrap_or(DEFAULT_AUTO_HOURS) }
}

pub fn chats_too(room: &Room) -> bool { room.body.prefs.on(CHATS_KEY, false) }

/// Choices shown in Settings → General for the auto-archive inactivity window.
pub fn auto_options() -> Vec<(SharedString, SharedString)> {
    vec![
        ("1".into(), t!("1 hora").into()),
        ("2".into(), t!("2 horas").into()),
        ("6".into(), t!("6 horas").into()),
        ("12".into(), t!("12 horas").into()),
        ("24".into(), t!("24 horas").into()),
        ("72".into(), t!("3 días").into()),
        ("168".into(), t!("7 días").into()),
        ("0".into(), t!("Nunca").into()),
    ]
}

/// Human-readable label for a given inactivity threshold in hours.
pub fn auto_window_label(hours: u64) -> String {
    match hours {
        0 => t!("Nunca").into(),
        1 => t!("1 hora").into(),
        24 => t!("24 horas").into(),
        72 => t!("3 días").into(),
        168 => t!("7 días").into(),
        h => tf!("{h} horas", h = h),
    }
}

pub struct Toast {
    pub text: String,
    pub undo: Option<String>,
    pub number: u64,
}

#[derive(Clone, Debug)]
pub struct AutoNotice {
    pub id: String,
    pub title: String,
}

pub struct State {
    pub search: Option<Entity<InputState>>,
    pub selected: Option<(String, Arc<Chat>)>,
    pub confirming: Option<String>,
    pub toast: Option<Toast>,
    toasts: u64,
    pub auto_notice: Vec<AutoNotice>,
    pub auto_open: bool,
    pub auto_unread: bool,
    /// Which showing of the card this is: only its own clock takes it away.
    shown: u64,
    pub width: Rc<Cell<f32>>,
    pub list: ListState,
    pub detail_list: ListState,
    index: Arc<Vec<Archived>>,
    index_version: u64,
    summary: Summary,
    filter_key: (u64, String),
    filtered: Arc<Vec<usize>>,
    list_sig: (u64, String, usize, bool),
    light: Option<Entity<RowLight>>,
    said: Option<bruh_lang::Lang>,
    /// Conversations with an in-flight background archive/unarchive/delete operation.
    busy: HashSet<String>,
    /// True while an inactivity sweep is running on the background executor.
    sweeping: bool,
    /// Monotonic token so stale async preview responses never overwrite a newer selection.
    preview_seq: u64,
}
impl Default for State {
    fn default() -> Self {
        Self {
            search: None,
            selected: None,
            confirming: None,
            toast: None,
            toasts: 0,
            auto_notice: Vec::new(),
            auto_open: false,
            auto_unread: false,
            shown: 0,
            width: Rc::default(),
            list: ListState::new(0, ListAlignment::Top, px(600.0)),
            detail_list: ListState::new(0, ListAlignment::Top, px(600.0)),
            index: Arc::default(),
            index_version: 0,
            summary: Summary::default(),
            filter_key: (0, String::new()),
            filtered: Arc::default(),
            list_sig: (0, String::new(), 0, false),
            light: None,
            said: None,
            busy: HashSet::new(),
            sweeping: false,
            preview_seq: 0,
        }
    }
}

/// Filters the archived index by folded query, returning matching indices into `all`.
fn filter_indices(all: &[Archived], wanted: &str) -> Vec<usize> {
    if wanted.is_empty() {
        return (0..all.len()).collect();
    }
    all.iter()
        .enumerate()
        .filter(|(_, a)| {
            fold(&a.title).contains(wanted)
                || fold(&a.preview).contains(wanted)
                || a.project.as_deref().is_some_and(|p| fold(&place(Some(p))).contains(wanted))
        })
        .map(|(i, _)| i)
        .collect()
}

/// Synchronizes the cached `Arc<Vec<Archived>>`, summary and filtered indices without cloning the index on every frame.
fn sync_index(room: &mut Room, wanted: &str) -> (u64, Arc<Vec<Archived>>, Arc<Vec<usize>>, Summary) {
    let cur = room.parts.archive.index_version;
    let (version, fresh) = room.desk.read(|s| {
        let v = s.archived_version;
        (v, (v != cur).then(|| s.archived.clone()))
    });
    let s = &mut room.parts.archive;
    if let Some(all) = fresh {
        s.summary = Summary::of(&all);
        s.index = all;
        s.index_version = version;
    }
    if s.filter_key.0 != version || s.filter_key.1 != wanted {
        s.filtered = Arc::new(filter_indices(&s.index, wanted));
        s.filter_key = (version, wanted.to_owned());
    }
    (version, s.index.clone(), s.filtered.clone(), s.summary)
}

/// Number of unread auto-archived threads to display as a badge on Bruh's face.
pub fn auto_badge(room: &Room) -> usize {
    if room.parts.archive.auto_unread { room.parts.archive.auto_notice.len() } else { 0 }
}

/// Total threads in the current inactivity auto-archive notice (even after dismissing the badge).
pub fn auto_count(room: &Room) -> usize { room.parts.archive.auto_notice.len() }

/// Opens the inactivity auto-archive popover over Bruh's face.
pub fn open_auto_notice(room: &mut Room, cx: &mut Context<Room>) {
    if room.parts.archive.auto_notice.is_empty() { return; }
    show_auto_notice(room, cx);
    room.parts.archive.auto_unread = false;
}

/// The card stays this long. What was not looked at stays counted on Bruh's face.
const STAYS: Duration = Duration::from_secs(10);
fn show_auto_notice(room: &mut Room, cx: &mut Context<Room>) {
    room.parts.archive.auto_open = true;
    room.parts.archive.shown += 1;
    let number = room.parts.archive.shown;
    cx.spawn(async move |room, cx| {
        cx.background_executor().timer(STAYS).await;
        let _ = room.update(cx, |room, cx| if room.parts.archive.shown == number && room.parts.archive.auto_open { room.parts.archive.auto_open = false; cx.notify(); });
    }).detach();
    cx.notify();
}

/// Dismisses the inactivity popover, optionally clearing the recorded list.
pub fn dismiss_auto_notice(room: &mut Room, clear: bool, cx: &mut Context<Room>) {
    room.parts.archive.auto_open = false;
    room.parts.archive.auto_unread = false;
    if clear { room.parts.archive.auto_notice.clear(); }
    cx.notify();
}

/// Selects idle, unpinned conversations eligible for auto-archiving without doing any disk I/O.
fn due_for_auto_archive(state: &DeskState, marks: &Marks, typing_in: Option<&str>, busy: &HashSet<String>, chats: bool, cutoff_secs: f64, now_secs: f64) -> Vec<String> {
    state.talks().filter(|c| {
        if !chats && c.project.is_none() { return false; }
        if busy.contains(&c.id) { return false; }
        if marks.pins.iter().any(|p| p == &c.id) { return false; }
        if typing_in == Some(c.id.as_str()) { return false; }
        if !state.can_auto_archive(&c.id) { return false; }
        let last = [&marks.used, &marks.kept].iter().filter_map(|m| m.get(&c.id)).fold(c.updated, |a, b| a.max(*b));
        now_secs - last >= cutoff_secs
    }).map(|c| c.id.clone()).collect()
}

/// Archives and compresses every idle, unpinned conversation that has had no activity for longer than the configured window:
/// those of a folder, and the loose chats only when the user asked for it.
/// All compression, git worktree checks and disk syncs run off the GPUI main thread.
pub fn sweep_inactive(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> usize {
    if room.parts.archive.sweeping { return 0; }
    let hours = auto_hours(room);
    if hours == 0 { return 0; }
    let cutoff = hours as f64 * 3600.0;
    let time = now();
    let typing_in = (!room.fields.text.read(cx).value().trim().is_empty()).then(|| room.chat.clone()).flatten();
    let marks = &room.parts.sides.marks;
    let (busy, chats) = (&room.parts.archive.busy, chats_too(room));
    let due = room.desk.read(|s| due_for_auto_archive(s, marks, typing_in.as_deref(), busy, chats, cutoff, time));
    if due.is_empty() { return 0; }
    let queued = due.len();
    room.parts.archive.sweeping = true;
    for id in &due { room.parts.archive.busy.insert(id.clone()); }
    let desk = room.desk.clone();
    let candidates = due.clone();
    cx.spawn_in(window, async move |this, cx| {
        let archived: Vec<AutoNotice> = cx.background_executor().spawn(async move {
            let mut done = Vec::new();
            for id in candidates {
                // `auto_archive` re-verifies live jobs, pending continuations, and worktree state under lock.
                if let Ok(meta) = desk.auto_archive(&id) {
                    done.push(AutoNotice { id: meta.id, title: meta.title });
                }
            }
            done
        }).await;
        let _ = this.back_in(cx, |room, window, cx| {
            room.parts.archive.sweeping = false;
            for id in &due { room.parts.archive.busy.remove(id); }
            if archived.is_empty() { return; }
            let mut closed_open = false;
            for item in &archived {
                room.parts.sides.marks.forget(&item.id);
                if room.chat.as_deref() == Some(item.id.as_str()) { closed_open = true; }
            }
            if closed_open {
                room.show(None, window, cx);
            }
            for item in archived.into_iter().rev() {
                room.parts.archive.auto_notice.retain(|n| n.id != item.id);
                room.parts.archive.auto_notice.insert(0, item);
            }
            room.parts.archive.auto_notice.truncate(20);
            room.parts.archive.auto_unread = true;
            show_auto_notice(room, cx);
            room.parts.sides.keep();
            room.changed(window, cx);
            room.remote.stir();
            cx.notify();
        });
    }).detach();
    queued
}

/// Closes the preview if open, or leaves the Archived page back to Chat. Returns `true` if handled.
pub fn back(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if room.parts.stage.page != Page::Archived { return false; }
    if room.parts.archive.selected.take().is_some() {
        room.parts.archive.confirming = None;
        cx.notify();
        return true;
    }
    stage::open(room, Page::Chat, window, cx);
    true
}

/// Shows a transient bottom toast with an optional one-click undo action.
fn show_toast(room: &mut Room, text: String, undo: Option<String>, cx: &mut Context<Room>) {
    let s = &mut room.parts.archive;
    s.toasts += 1;
    let number = s.toasts;
    s.toast = Some(Toast { text, undo, number });
    cx.notify();
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(Duration::from_secs(6)).await;
        let _ = this.update(cx, |room, cx| {
            if room.parts.archive.toast.as_ref().is_some_and(|t| t.number == number) {
                room.parts.archive.toast = None;
                cx.notify();
            }
        });
    }).detach();
}

/// Archives, optimizes and compresses a single conversation off the GPUI main thread.
pub fn archive_chat(room: &mut Room, id: &str, force: bool, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let working = room.desk.read(|s| matches!(s.status(id), Status::Working | Status::Waiting));
    if working { return false; }
    if !room.parts.archive.busy.insert(id.to_owned()) { return false; }
    let (desk, id_bg, id_ui) = (room.desk.clone(), id.to_owned(), id.to_owned());
    cx.spawn_in(window, async move |this, cx| {
        let done = cx.background_executor().spawn(async move { desk.archive(&id_bg, force) }).await;
        let _ = this.back_in(cx, |room, window, cx| {
            room.parts.archive.busy.remove(&id_ui);
            match done {
                Ok(meta) => {
                    room.body.chimes.play(Chime::Archive);
                    room.risky = None;
                    room.risky_archive = false;
                    room.parts.sides.erasing = None;
                    room.parts.sides.asking = None;
                    room.parts.sides.marks.forget(&id_ui);
                    room.parts.sides.keep();
                    if room.chat.as_deref() == Some(id_ui.as_str()) {
                        room.show(None, window, cx);
                    } else {
                        room.changed(window, cx);
                    }
                    room.remote.stir();
                    let pct = meta.saved_percent();
                    let text = if pct > 0 {
                        tf!("Archivada · {before} → {after} (-{pct}%)", before = weight(meta.raw_bytes), after = weight(meta.compressed_bytes), pct = pct)
                    } else {
                        t!("Conversación archivada").into()
                    };
                    show_toast(room, text, Some(meta.id), cx);
                }
                Err(why) if Desk::risky(&why) => {
                    room.risky = Some(id_ui);
                    room.risky_archive = true;
                    cx.notify();
                }
                Err(why) => {
                    room.notice = Some(why);
                    cx.notify();
                }
            }
        });
    }).detach();
    true
}

/// Decompresses and restores an archived conversation back into active conversations off the GPUI main thread.
pub fn unarchive_chat(room: &mut Room, id: &str, open: bool, window: &mut Window, cx: &mut Context<Room>) {
    if !room.parts.archive.busy.insert(id.to_owned()) { return; }
    let (desk, id_bg, id_ui) = (room.desk.clone(), id.to_owned(), id.to_owned());
    cx.spawn_in(window, async move |this, cx| {
        let done = cx.background_executor().spawn(async move { desk.unarchive(&id_bg) }).await;
        let _ = this.back_in(cx, |room, window, cx| {
            room.parts.archive.busy.remove(&id_ui);
            match done {
                Ok(chat_id) => {
                    room.body.chimes.play(Chime::Restore);
                    room.parts.sides.marks.reopen(&chat_id, now());
                    room.parts.sides.keep();
                    room.parts.archive.auto_notice.retain(|n| n.id != id_ui);
                    if room.parts.archive.auto_notice.is_empty() {
                        room.parts.archive.auto_open = false;
                        room.parts.archive.auto_unread = false;
                    }
                    if room.parts.archive.selected.as_ref().is_some_and(|(s, _)| s == &id_ui) {
                        room.parts.archive.selected = None;
                    }
                    if room.parts.archive.confirming.as_deref() == Some(id_ui.as_str()) {
                        room.parts.archive.confirming = None;
                    }
                    if room.parts.archive.toast.as_ref().and_then(|t| t.undo.as_deref()) == Some(id_ui.as_str()) {
                        room.parts.archive.toast = None;
                    }
                    if open {
                        room.show(Some(chat_id), window, cx);
                    } else {
                        room.changed(window, cx);
                    }
                    room.remote.stir();
                    cx.notify();
                }
                Err(why) => {
                    room.notice = Some(why);
                    cx.notify();
                }
            }
        });
    }).detach();
}

/// Decompresses an archived conversation into memory for read-only preview off the GPUI main thread.
pub fn preview(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    if room.parts.archive.selected.as_ref().is_some_and(|(s, _)| s == id) { return; }
    room.parts.archive.preview_seq += 1;
    let seq = room.parts.archive.preview_seq;
    let (desk, id_bg, id_ui) = (room.desk.clone(), id.to_owned(), id.to_owned());
    cx.spawn(async move |this, cx| {
        let done = cx.background_executor().spawn(async move { desk.read_archived(&id_bg) }).await;
        let _ = this.update(cx, |room, cx| {
            if room.parts.archive.preview_seq != seq { return; }
            match done {
                Ok(chat) => {
                    if !room.desk.read(|s| s.archived.iter().any(|a| a.id == id_ui)) { return; }
                    let count = chat.items.len();
                    room.parts.archive.selected = Some((id_ui, Arc::new(chat)));
                    room.parts.archive.confirming = None;
                    room.parts.archive.detail_list.reset(count);
                    cx.notify();
                }
                Err(why) => {
                    room.notice = Some(why);
                    cx.notify();
                }
            }
        });
    }).detach();
}

/// Permanently deletes an archived conversation off the GPUI main thread.
pub fn delete_archived(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    if !room.parts.archive.busy.insert(id.to_owned()) { return; }
    let (desk, id_bg, id_ui) = (room.desk.clone(), id.to_owned(), id.to_owned());
    cx.spawn(async move |this, cx| {
        let done = cx.background_executor().spawn(async move { desk.delete_archived(&id_bg) }).await;
        let _ = this.update(cx, |room, cx| {
            room.parts.archive.busy.remove(&id_ui);
            match done {
                Ok(()) => {
                    room.body.chimes.play(Chime::Erase);
                    room.parts.archive.auto_notice.retain(|n| n.id != id_ui);
                    if room.parts.archive.auto_notice.is_empty() {
                        room.parts.archive.auto_open = false;
                        room.parts.archive.auto_unread = false;
                    }
                    if room.parts.archive.selected.as_ref().is_some_and(|(s, _)| s == &id_ui) {
                        room.parts.archive.selected = None;
                    }
                    if room.parts.archive.confirming.as_deref() == Some(id_ui.as_str()) {
                        room.parts.archive.confirming = None;
                    }
                    cx.notify();
                }
                Err(why) => {
                    room.notice = Some(why);
                    cx.notify();
                }
            }
        });
    }).detach();
}

/// Compact row in the sidebar leading to «Archivadas». Also accepts dragged conversations to archive them directly.
pub fn rail_row(room: &mut Room, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let on = room.parts.stage.page == Page::Archived;
    let count = room.desk.read(|s| s.archived.len());
    let aimed = room.aimed("archive", cx);
    let words = if on { t!("Volver al chat") } else { t!("Ver archivadas") };
    crate::feel::stir("rail-archive-stir", div().id("rail-archive").relative().h(px(RAIL_ROW)).flex_none().flex().items_center().gap(px(EDGE)).px(px(EDGE)).rounded(corner::ROW).cursor_pointer().aria_label(words)
        .when(on || aimed, |d| d.bg(l.ink.opacity(0.085))).when(!on && !aimed, |d| d.hover(|d| d.bg(l.ink.opacity(0.055))))
        .on_drag_move::<Carried>(cx.listener(|room, ev: &DragMoveEvent<Carried>, _, cx| room.aim("archive", ev, cx)))
        .on_drop(cx.listener(|room, held: &Carried, window, cx| {
            room.parts.sides.target = None;
            archive_chat(room, &held.id, false, window, cx);
        }))
        .child(div().w(px(ICON)).flex().flex_none().justify_center().child(glyph("archive", 16.0, if on || aimed { l.ink } else { l.soft })))
        .child(div().flex_1().min_w_0().truncate().text_size(text::BODY).font_weight(if on { FontWeight::MEDIUM } else { FontWeight::NORMAL }).text_color(if on || aimed { l.ink } else { l.soft }).child(t!("Archivadas")))
        .when(count > 0, |d| d.child(div().text_size(text::SMALL).text_color(l.faint).child(count.to_string())))
        .on_click(cx.listener(move |room, _, window, cx| stage::open(room, if on { Page::Chat } else { Page::Archived }, window, cx)))).into_any_element()
}

/// Ensures the search input exists and matches the current language.
fn search_field(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Entity<InputState> {
    let lang = bruh_lang::now();
    if let Some(f) = room.parts.archive.search.clone() {
        if room.parts.archive.said != Some(lang) {
            room.parts.archive.said = Some(lang);
            f.update(cx, |f, cx| f.set_placeholder(t!("Buscar en archivadas"), window, cx));
        }
        return f;
    }
    let field = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Buscar en archivadas")));
    cx.subscribe(&field, |_, _, e: &InputEvent, cx| if matches!(e, InputEvent::Change) { cx.notify() }).detach();
    room.parts.archive.said = Some(lang);
    room.parts.archive.search = Some(field.clone());
    field
}

/// The full «Archivadas» page, responsive across wide (split list + preview) and narrow (stacked) layouts.
pub fn page(room: &mut Room, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let field = search_field(room, window, cx);
    let query = field.read(cx).value().to_string();
    let wanted = fold(query.trim());
    let (version, all, filtered, summary) = sync_index(room, &wanted);

    // Clear stale selection if that archive was removed.
    let selected_idx = room.parts.archive.selected.as_ref().and_then(|(id, _)| all.iter().position(|a| a.id == *id));
    if room.parts.archive.selected.is_some() && selected_idx.is_none() {
        room.parts.archive.selected = None;
    }

    let kept = room.parts.archive.width.clone();
    let width = if kept.get() > 0.0 { kept.get() } else { 720.0 };
    let wide = width >= WIDE;
    let selected_chat = room.parts.archive.selected.as_ref().map(|(_, c)| Arc::clone(c));
    let split = wide && selected_chat.is_some();

    let sig = (version, wanted, filtered.len(), split);
    if room.parts.archive.list_sig != sig {
        if room.parts.archive.list_sig.0 == sig.0 && room.parts.archive.list_sig.1 == sig.1 && room.parts.archive.list_sig.2 == sig.2 {
            room.parts.archive.list.remeasure();
        } else {
            room.parts.archive.list.reset(filtered.len());
        }
        room.parts.archive.list_sig = sig;
    }

    let head = head(room, roomy, wide, selected_chat.is_some(), summary.count, cx);
    let body = if split {
        let lw = list_width(width);
        let left = list_column(room, all.clone(), filtered, summary, &field, &query, true, cx);
        let right = detail_pane(room, all, selected_idx.unwrap(), selected_chat.unwrap(), true, cx);
        div().flex_1().min_h_0().w_full().flex()
            .child(div().w(px(lw)).flex_none().h_full().flex().flex_col().child(left))
            .child(div().flex_1().min_w_0().h_full().flex().flex_col().pr(px(PAD)).pb(px(PAD)).pt(px(6.0)).child(right))
    } else if let (Some(idx), Some(chat)) = (selected_idx, selected_chat) {
        let right = detail_pane(room, all, idx, chat, false, cx);
        div().flex_1().min_h_0().w_full().flex().justify_center()
            .child(div().w_full().max_w(px(COLUMN)).h_full().px(px(PAD)).pb(px(PAD)).pt(px(6.0)).flex().flex_col().child(right))
    } else {
        let left = list_column(room, all, filtered, summary, &field, &query, false, cx);
        div().flex_1().min_h_0().w_full().flex().justify_center()
            .child(div().w_full().max_w(px(COLUMN)).h_full().flex().flex_col().child(left))
    };

    div().id("archivadas").size_full().relative().flex().flex_col().pt(px(top(roomy))).text_color(l.ink)
        .child(canvas(move |b, window, _| {
            let w = f32::from(b.size.width);
            if (kept.get() - w).abs() > 0.5 { kept.set(w); window.request_animation_frame(); }
        }, |_, _, _, _| {}).absolute().inset_0())
        .child(head)
        .child(body)
        .into_any_element()
}

fn head(room: &mut Room, roomy: bool, wide: bool, reading: bool, count: usize, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let (left, right) = crate::crew::margins(room, roomy);
    let up = !wide && reading;
    let says = if up { t!("Volver a archivadas") } else { t!("Volver al chat") };
    let back_btn = tip("tip archive-back", says).edge(Edge::Leading).below()
        .child(sides::back("archive-back", says, cx).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |room, _, window, cx| {
                if up { room.parts.archive.selected = None; cx.notify(); } else { stage::open(room, Page::Chat, window, cx); }
            })));
    let hours = auto_hours(room);
    let auto_chip = (!up).then(|| {
        let label = if hours == 0 {
            t!("Autoarchivo: nunca").to_owned()
        } else {
            tf!("Autoarchivo: {time}", time = auto_window_label(hours))
        };
        chip("archive-auto-config", "clock", label, false, cx)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|room, _, window, cx| room.configure_setting("Archivar por inactividad", settings::Page::General, window, cx)))
    });
    let subtitle = (count > 0 && !up).then(|| {
        let label = if count == 1 { t!("1 conversación").to_owned() } else { tf!("{n} conversaciones", n = count) };
        div().text_size(text::SMALL).line_height(px(13.0)).text_color(l.soft).child(label)
    });
    let line = div().id("archive-head").h(px(30.0)).flex_none().w_full().relative().flex().items_center().gap(px(8.0)).pl(px(PAD + left)).pr(px(PAD + right.min(CORNER)));
    let line = if roomy { line.window_control_area(WindowControlArea::Drag).on_mouse_down(MouseButton::Left, |e, window, _| if e.click_count == 2 { window.titlebar_double_click() } else { window.start_window_move() }) } else { line };
    line.child(div().absolute().top_0().bottom_0().left_0().right_0().flex().flex_col().items_center().justify_center()
            .child(div().text_size(text::BODY).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Archivadas")))
            .children(subtitle))
        .child(back_btn)
        .child(div().flex_1())
        .children(auto_chip)
        .into_any_element()
}

fn list_column(room: &mut Room, all: Arc<Vec<Archived>>, filtered: Arc<Vec<usize>>, summary: Summary, field: &Entity<InputState>, query: &str, split: bool, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let px_side = if split { 10.0 } else { PAD };

    if summary.count == 0 {
        return empty_state(auto_hours(room), chats_too(room), &l, cx);
    }

    let summary_card = storage_card(summary, &l);
    let written = !query.is_empty();
    let search_bar = div().h(px(32.0)).flex_none().flex().items_center().gap(px(7.0)).px(px(10.0)).rounded_full().bg(l.ink.opacity(0.06))
        .on_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" {
            if let Some(f) = room.parts.archive.search.clone() {
                if !f.read(cx).value().is_empty() {
                    cx.stop_propagation();
                    f.update(cx, |f, cx| f.set_value("", window, cx));
                    cx.notify();
                }
            }
        }))
        .child(glyph("search", 15.0, l.soft))
        .child(div().flex_1().min_w_0().text_size(text::BODY).child(Input::new(field).appearance(false).px_0().text_size(text::BODY)))
        .when(written, |d| d.child(crate::feel::stir("archive-unsearch", div().id("archive-unsearch").flex_none().cursor_pointer()
            .child(glyph("circle-x", 16.0, l.soft))
            .on_click(cx.listener(|room, _, window, cx| {
                if let Some(f) = room.parts.archive.search.clone() { f.update(cx, |f, cx| f.set_value("", window, cx)); }
                cx.notify();
            })))));

    let light = room.parts.archive.light.get_or_insert_with(|| cx.new(|_| RowLight::new(11.0))).clone();
    let list_state = room.parts.archive.list.clone();
    let list_body = if filtered.is_empty() {
        div().flex_1().flex().items_center().justify_center().py(px(36.0)).text_size(text::NOTE).text_color(l.soft).child(t!("Sin coincidencias")).into_any_element()
    } else {
        let count = filtered.len();
        let time = now();
        let row_light = light.clone();
        let rows = gpui::list(list_state.clone(), cx.processor(move |room, at, _, cx| {
            let Some(&idx) = filtered.get(at) else { return div().into_any_element() };
            let Some(item) = all.get(idx) else { return div().into_any_element() };
            let row = archived_row(room, item, at, time, split, &row_light, cx);
            div().w_full().when(at == 0, |d| d.pt(px(2.0))).pb(px(if at + 1 == count { 20.0 } else { 4.0 })).child(row).into_any_element()
        })).size_full();
        crate::frost::fade_edges(
            lit_rows(&light, l.ink.opacity(0.045)).id("archive-list").flex_1().min_h_0().w_full().child(rows),
            move |_| {
                let off = f32::from(-list_state.scroll_px_offset_for_scrollbar().y);
                let below = f32::from(list_state.max_offset_for_scrollbar().y + list_state.scroll_px_offset_for_scrollbar().y);
                (px(if off > 2.0 { 14.0 } else { 0.0 }), px(if below > 2.0 { 20.0 } else { 0.0 }))
            },
        ).flex_1().min_h_0().flex().flex_col().into_any_element()
    };

    div().size_full().flex().flex_col().gap(px(8.0)).px(px(px_side)).pt(px(8.0))
        .child(summary_card)
        .child(search_bar)
        .child(list_body)
        .into_any_element()
}

fn storage_card(summary: Summary, l: &Look) -> AnyElement {
    let saved = summary.saved_bytes();
    let pct = summary.saved_percent();
    let detail = if summary.raw_bytes > 0 {
        tf!("{before} → {after} comprimidos", before = weight(summary.raw_bytes), after = weight(summary.compressed_bytes))
    } else {
        t!("Optimizadas y comprimidas").into()
    };
    let badge = (saved > 0 && pct > 0).then(|| {
        div().flex_none().px(px(8.0)).py(px(3.0)).rounded_full().bg(l.good.opacity(0.14)).text_size(text::SMALL).font_weight(FontWeight::SEMIBOLD).text_color(l.good)
            .child(tf!("-{pct}% · {saved}", pct = pct, saved = weight(saved)))
    });
    div().flex_none().w_full().px(px(11.0)).py(px(9.0)).rounded(corner::TILE).bg(l.ink.opacity(0.038)).border_1().border_color(l.ink.opacity(0.08))
        .flex().items_center().gap(px(10.0))
        .child(div().size(px(28.0)).flex_none().rounded(px(8.0)).bg(l.ink.opacity(0.07)).flex().items_center().justify_center().child(glyph("file-archive", 16.0, l.ink)))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0))
            .child(div().text_size(text::NOTE).font_weight(FontWeight::SEMIBOLD).child(t!("Espacio optimizado")))
            .child(div().text_size(text::SMALL).text_color(l.soft).truncate().child(detail)))
        .children(badge)
        .into_any_element()
}

fn archived_row(room: &mut Room, a: &Archived, at: usize, time: f64, compact: bool, light: &Entity<RowLight>, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let id = a.id.clone();
    let selected = room.parts.archive.selected.as_ref().is_some_and(|(s, _)| s == &id);
    let confirming = room.parts.archive.confirming.as_deref() == Some(id.as_str());

    if confirming {
        let red = crate::sides::red(cx);
        let (del_id, cancel_id) = (id.clone(), id.clone());
        return div().w_full().min_h(px(52.0)).px(px(10.0)).py(px(8.0)).rounded(corner::TILE).bg(red.opacity(0.08)).border_1().border_color(red.opacity(0.22))
            .flex().items_center().gap(px(8.0))
            .child(div().flex_1().min_w_0().truncate().text_size(text::NOTE).font_weight(FontWeight::MEDIUM).child(t!("¿Borrar esta conversación para siempre?")))
            .child(div().id(SharedString::from(format!("arch-cancel-{cancel_id}"))).h(px(24.0)).px(px(9.0)).rounded_full().bg(l.ink.opacity(0.09)).hover(|s| s.bg(l.ink.opacity(0.14))).cursor_pointer()
                .flex().items_center().text_size(text::NOTE).font_weight(FontWeight::MEDIUM).child(t!("Cancelar"))
                .on_click(cx.listener(move |room, _, _, cx| {
                    room.parts.archive.confirming = None;
                    room.parts.archive.list.remeasure_items(at..at + 1);
                    cx.notify();
                })))
            .child(div().id(SharedString::from(format!("arch-del-{del_id}"))).h(px(24.0)).px(px(10.0)).rounded_full().bg(red).hover(|s| s.bg(red.opacity(0.86))).cursor_pointer()
                .flex().items_center().text_size(text::NOTE).font_weight(FontWeight::SEMIBOLD).text_color(white()).child(t!("Borrar"))
                .on_click(cx.listener(move |room, _, _, cx| delete_archived(room, &del_id, cx))))
            .into_any_element();
    }

    let msgs = if a.messages == 1 { t!("1 mensaje").to_owned() } else { tf!("{n} mensajes", n = a.messages) };
    let pct = a.saved_percent();
    let size_part = if pct > 0 {
        format!("{} → {} (-{pct}%)", weight(a.raw_bytes), weight(a.compressed_bytes))
    } else {
        weight(a.compressed_bytes)
    };
    let meta_line = [a.project.as_deref().map(|p| place(Some(p))), Some(msgs), Some(size_part)].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let badge_icon: AnyElement = match a.client {
        Some(client) => div().size(px(18.0)).flex_none().flex().items_center().justify_center().child(crate::speech::brand::logo(Some(client), 15.0)).into_any_element(),
        None => div().size(px(18.0)).flex_none().flex().items_center().justify_center().child(glyph("archive", 15.0, l.soft)).into_any_element(),
    };

    let (open_id, restore_id, ask_id) = (id.clone(), id.clone(), id.clone());
    let restore = tip(SharedString::from(format!("tip restore-{id}")), t!("Desarchivar y abrir"))
        .child(div().id(SharedString::from(format!("arch-restore-{id}"))).h(px(26.0))
            .map(|d| if compact { d.w(px(26.0)).justify_center() } else { d.px(px(9.0)).gap(px(5.0)) })
            .rounded_full().bg(l.ink.opacity(0.08)).hover(|s| s.bg(l.ink.opacity(0.14))).active(|s| s.opacity(0.75)).cursor_pointer()
            .flex().items_center().text_size(text::SMALL).font_weight(FontWeight::MEDIUM).text_color(l.ink)
            .child(glyph("undo-2", 13.0, l.ink))
            .when(!compact, |d| d.child(t!("Desarchivar")))
            .on_click(cx.listener(move |room, _, window, cx| { cx.stop_propagation(); unarchive_chat(room, &restore_id, true, window, cx); })));
    let bin = tip(SharedString::from(format!("tip arch-bin-{id}")), t!("Borrar para siempre"))
        .child(div().id(SharedString::from(format!("arch-bin-{id}"))).size(px(26.0)).rounded_full().hover(|s| s.bg(l.ink.opacity(0.10))).active(|s| s.opacity(0.75)).cursor_pointer()
            .flex().items_center().justify_center()
            .child(glyph("trash", 14.0, l.soft))
            .on_click(cx.listener(move |room, _, _, cx| {
                cx.stop_propagation();
                room.parts.archive.confirming = Some(ask_id.clone());
                room.parts.archive.list.remeasure();
                cx.notify();
            })));

    row(light, SharedString::from(format!("arch-row-{id}"))).w_full().px(px(10.0)).py(px(9.0)).rounded(corner::TILE).cursor_pointer()
        .bg(l.ink.opacity(if selected { 0.085 } else { 0.03 }))
        .border_1().border_color(l.ink.opacity(if selected { 0.14 } else { 0.0 }))
        .flex().items_center().gap(px(10.0))
        .on_click(cx.listener(move |room, _, _, cx| preview(room, &open_id, cx)))
        .child(badge_icon)
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
            .child(div().flex().items_center().gap(px(6.0))
                .child(div().flex_1().min_w_0().truncate().text_size(text::BODY).font_weight(FontWeight::MEDIUM).child(a.title.clone()))
                .child(div().flex_none().text_size(text::SMALL).text_color(l.faint).child(ago(a.archived_at, time))))
            .when(!a.preview.is_empty(), |d| d.child(div().text_size(text::SMALL).line_height(px(15.0)).text_color(l.soft).line_clamp(2).text_ellipsis().child(a.preview.clone())))
            .child(div().text_size(text::TINY).text_color(l.faint).truncate().child(meta_line)))
        .child(div().flex_none().flex().items_center().gap(px(4.0)).child(restore).child(bin))
        .into_any_element()
}

fn reaction_pills(item: &bruh_core::model::Item, over: Option<Hsla>, l: &Look) -> Option<Div> {
    if item.reactions.is_empty() { return None; }
    let dark = l.paper.l < 0.5;
    Some(div().flex().items_center().gap(px(4.0)).children(item.reactions.iter().map(|r| {
        div().h(px(23.0)).min_w(px(26.0)).px(px(7.0)).flex().items_center().justify_center().rounded(px(11.5)).text_size(px(13.0)).line_height(px(16.0)).bg(l.ink.opacity(0.085))
            .when_some(over, |d, ground| d.bg(ground).border_1().border_color(l.ink.opacity(0.14)).shadow(vec![shadow(if dark { 0.35 } else { 0.08 }, 4.0, 1.5)]))
            .child(r.emoji.clone())
    })))
}

fn detail_message(room: &mut Room, meta_id: &str, item: &bruh_core::model::Item, idx: usize, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    if item.mine {
        let (quote, words) = match crate::speech::Quote::unwrap(&item.text).or_else(|| crate::canvas::pointed_sent(&item.text)) {
            Some((q, rest)) => (Some(q), rest),
            None => (None, item.text.clone()),
        };
        let words = if words.chars().count() > 3_000 { format!("{}…", words.chars().take(3_000).collect::<String>()) } else { words };
        let key = format!("au-{meta_id}-{idx}");
        room.author(&key, "Tú", cx);
        let card = div().min_w_0().max_w(relative(0.84)).flex().flex_col().items_start().gap(px(4.0))
            .px(px(13.0)).py(px(10.0)).rounded(px(18.0)).bg(l.ink.opacity(0.07))
            .text_size(px(14.0)).line_height(px(19.0))
            .when(item.auto, |d| d.child(div().text_size(px(10.0)).line_height(px(13.0)).font_weight(FontWeight::BOLD).opacity(0.85)
                .child(if bruh_core::handed(&item.text) { t!("Automático") } else { t!("Objetivo") })))
            .when(!item.files.is_empty(), |d| d.child(div().id(SharedString::from(format!("arch-files-{key}"))).max_w_full().overflow_x_scroll().flex().gap(px(6.0))
                .children((0..item.files.len()).map(|n| crate::room::attached(&format!("arch·{meta_id}·{idx}"), &item.files, n, cx)))))
            .when_some(quote, |d, q| d.child(div().max_w_full().min_w_0().flex()
                .child(crate::speech::replies::piece(SharedString::from(format!("arch-piece-{key}")), q.name().to_owned(), &q.text, l.ink, false))))
            .when(!words.is_empty(), |d| d.child(div().my(px(-1.0)).child(room.said(&key, &words, window, cx))));
        let felt = reaction_pills(item, Some(crate::look::ground(&l)), &l);
        let under = div().relative().max_w_full().flex().flex_col().items_end()
            .when(felt.is_some(), |d| d.pb(px(16.0)))
            .child(card)
            .children(felt.map(|f| f.absolute().bottom(px(0.0)).left(px(10.0))));
        div().id(("arch-msg", idx)).w_full().flex().justify_end().pl(px(28.0))
            .child(under)
            .into_any_element()
    } else {
        let (client, name) = if !item.agent.is_empty() {
            (item.client, item.agent.clone())
        } else {
            crate::room::who(item.client, &item.model)
        };
        let steps_note = (!item.steps.is_empty()).then(|| {
            let n = item.steps.len();
            if n == 1 { t!("1 paso").to_owned() } else { tf!("{n} pasos", n = n) }
        });
        let plan = item.proposal.clone();
        let (parts, rest) = if plan.is_empty() {
            crate::speech::split_item(item)
        } else {
            let mut said = item.clone();
            said.text = item.text.strip_suffix(plan.as_str()).unwrap_or(&item.text).trim_end().to_owned();
            said.part = true;
            crate::speech::split_item(&said)
        };
        let webs = crate::speech::webs::behind(&item.steps, &item.text, cx);
        let handed = crate::cards::given(item);
        let base_id = format!("arch:{meta_id}:{}", item.id);
        let passages: Vec<AnyElement> = parts.into_iter().filter_map(|p| match p {
            crate::speech::Passage::Words(pid, said) => {
                let cid = format!("{base_id}:{pid}");
                room.author(&format!("m{cid}"), &name, cx);
                Some(crate::cards::sourced(&said, &cid, false, &[], (&webs, false), window, cx))
            }
            crate::speech::Passage::Compacted(s) => Some(crate::speech::compacted::line(&s.id, &s.detail, s.ended, window, cx).into_any_element()),
            crate::speech::Passage::Work(_) => None,
        }).collect();
        room.author(&format!("m{base_id}"), &name, cx);
        let words = (!rest.is_empty() || !handed.is_empty()).then(|| {
            let body = crate::cards::sourced(&rest, &base_id, item.failed, &handed, (&webs, !item.part), window, cx);
            div().w_full().when(item.failed, |d| d.text_color(l.bad)).child(body)
        });
        let proposal = (!plan.is_empty()).then(|| {
            let body = crate::cards::answer(&plan, &format!("{base_id}:plan"), false, &[], window, cx);
            div().w_full().rounded(px(12.0)).bg(l.ink.opacity(0.03)).border_1().border_color(l.ink.opacity(0.11)).flex().flex_col()
                .child(div().h(px(32.0)).px(px(12.0)).flex().items_center().gap(px(7.0)).border_b_1().border_color(l.ink.opacity(0.08))
                    .child(glyph("clipboard-list", 15.0, l.soft))
                    .child(div().text_size(px(12.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(t!("Plan"))))
                .child(div().w_full().px(px(14.0)).py(px(12.0)).child(body))
        });
        div().id(("arch-msg", idx)).w_full().flex().flex_col().gap(px(7.0)).px(px(4.0))
            .child(div().flex().items_center().gap(px(8.0))
                .child(crate::room::byline(client, name))
                .children(steps_note.map(|s| div().px(px(6.0)).py(px(1.0)).rounded_full().bg(l.ink.opacity(0.06)).text_size(text::TINY).text_color(l.faint).child(s))))
            .children(item.reply.as_ref().map(|r| {
                div().w_full().flex().child(crate::speech::replies::piece(SharedString::from(format!("arch-reply-{base_id}")), r.author.clone(), &r.text, l.ink, false))
            }))
            .children(passages)
            .children(words)
            .children(proposal)
            .children(reaction_pills(item, None, &l))
            .into_any_element()
    }
}

fn detail_pane(room: &mut Room, all: Arc<Vec<Archived>>, meta_idx: usize, chat: Arc<Chat>, split: bool, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let meta = &all[meta_idx];
    let id = meta.id.clone();
    let (restore_id, del_id, msg_meta_id) = (id.clone(), id.clone(), id.clone());
    let pct = meta.saved_percent();
    let stats = if pct > 0 {
        format!("{} → {} (-{pct}%)", weight(meta.raw_bytes), weight(meta.compressed_bytes))
    } else {
        weight(meta.compressed_bytes)
    };
    let subtitle = [meta.project.as_deref().map(|p| place(Some(p))), Some(stats)].into_iter().flatten().collect::<Vec<_>>().join(" · ");

    let top_bar = div().flex_none().px(px(14.0)).py(px(10.0)).border_b_1().border_color(l.ink.opacity(0.08))
        .flex().items_center().gap(px(10.0))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
            .child(div().truncate().text_size(text::LEAD).font_weight(FontWeight::SEMIBOLD).child(meta.title.clone()))
            .child(div().truncate().text_size(text::SMALL).text_color(l.soft).child(subtitle)))
        .child(button("detail-unarchive", t!("Desarchivar"), true, cx).on_click(cx.listener(move |room, _, window, cx| unarchive_chat(room, &restore_id, true, window, cx))))
        .child(round("detail-delete", "trash", t!("Borrar para siempre"), cx).on_click(cx.listener(move |room, _, _, cx| {
            room.parts.archive.confirming = Some(del_id.clone());
            room.parts.archive.selected = None;
            room.parts.archive.list.remeasure();
            cx.notify();
        })))
        .when(split, |d| d.child(round("detail-close", "x", t!("Cerrar vista previa"), cx).on_click(cx.listener(|room, _, _, cx| {
            room.parts.archive.selected = None;
            cx.notify();
        }))));

    let banner = div().flex_none().px(px(14.0)).py(px(7.0)).bg(l.ink.opacity(0.03)).border_b_1().border_color(l.ink.opacity(0.06))
        .flex().items_center().gap(px(6.0)).text_size(text::SMALL).text_color(l.soft)
        .child(glyph("archive", 13.0, l.soft))
        .child(div().flex_1().min_w_0().truncate().child(t!("Vista previa de solo lectura · Desarchiva para continuar la conversación.")));

    let count = chat.items.len();
    if room.parts.archive.detail_list.item_count() != count {
        room.parts.archive.detail_list.reset(count);
    }
    let detail_list = room.parts.archive.detail_list.clone();
    let rows = gpui::list(detail_list.clone(), cx.processor(move |room, idx, window, cx| {
        let Some(item) = chat.items.get(idx) else { return div().into_any_element() };
        let msg = detail_message(room, &msg_meta_id, item, idx, window, cx);
        div().w_full().px(px(16.0)).when(idx == 0, |d| d.pt(px(16.0))).pb(px(16.0)).child(msg).into_any_element()
    })).size_full();

    let transcript = crate::frost::fade_edges(
        div().id("archive-detail-scroll").flex_1().min_h_0().w_full()
            .capture_any_mouse_down(cx.listener(|room, e: &MouseDownEvent, _, cx| if e.button == MouseButton::Left {
                let pick = room.parts.speech.pick();
                if !pick.read(cx).key.is_empty() { pick.update(cx, |p, _| p.clear()); cx.notify(); }
            }))
            .child(rows),
        move |_| {
            let off = f32::from(-detail_list.scroll_px_offset_for_scrollbar().y);
            let below = f32::from(detail_list.max_offset_for_scrollbar().y + detail_list.scroll_px_offset_for_scrollbar().y);
            (px(if off > 2.0 { 14.0 } else { 0.0 }), px(if below > 2.0 { 20.0 } else { 0.0 }))
        },
    );

    div().size_full().rounded(corner::PANEL).bg(l.ink.opacity(0.025)).border_1().border_color(l.ink.opacity(0.08)).overflow_hidden()
        .flex().flex_col()
        .child(top_bar)
        .child(banner)
        .child(transcript.flex_1().min_h_0().flex().flex_col())
        .into_any_element()
}

fn empty_state(hours: u64, chats: bool, l: &Look, cx: &mut Context<Room>) -> AnyElement {
    let body = if hours == 0 {
        t!("Las que archives se guardan comprimidas y puedes restaurarlas cuando quieras.").to_owned()
    } else if !chats {
        tf!("Tras {time} sin actividad, las conversaciones de tus carpetas se archivan aquí. Los chats sueltos, solo si tú los archivas.", time = auto_window_label(hours))
    } else {
        tf!("Tras {time} sin actividad, las conversaciones se archivan y comprimen aquí.", time = auto_window_label(hours))
    };
    div().flex_1().min_h_0().w_full().flex().flex_col().items_center().justify_center().px(px(PAD)).pb(px(40.0)).gap(px(6.0))
        .child(crate::scenery::Illustration::Archive.draw(82.0, l.ink))
        .child(div().pt(px(6.0)).text_size(text::LEAD).font_weight(FontWeight::SEMIBOLD).text_center().child(t!("No hay conversaciones archivadas")))
        .child(div().max_w(px(360.0)).text_size(text::NOTE).line_height(px(17.0)).text_color(l.soft).text_center().child(body))
        .child(div().pt(px(10.0)).child(button("archive-empty-settings", t!("Cambiar tiempo en Ajustes"), false, cx)
            .on_click(cx.listener(|room, _, window, cx| room.configure_setting("Archivar por inactividad", settings::Page::General, window, cx)))))
        .into_any_element()
}

/// Notification card anchored above Bruh's face in the bottom-left corner when threads are auto-archived for inactivity.
fn face_notice(room: &mut Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    if !room.parts.archive.auto_open || room.parts.archive.auto_notice.is_empty() { return None; }
    if room.side == Some(Side::Settings) || room.parts.scenery.onboarding.is_some() || crate::typing::menu::is_open(cx) { return None; }
    let l = Look::of(cx);
    let dark = l.paper.l < 0.5;
    let items = room.parts.archive.auto_notice.clone();
    let count = items.len();
    let headline = if count == 1 {
        t!("1 conversación archivada").to_owned()
    } else {
        tf!("{n} conversaciones archivadas", n = count)
    };
    let shown = 4usize;
    let extra = count.saturating_sub(shown);
    let rows: Vec<AnyElement> = items.iter().take(shown).map(|item| {
        let restore_id = item.id.clone();
        div().id(SharedString::from(format!("auto-row-{}", item.id))).h(px(28.0)).px(px(8.0)).rounded(px(7.0))
            .bg(l.ink.opacity(0.035)).hover(|s| s.bg(l.ink.opacity(0.07)))
            .flex().items_center().gap(px(6.0))
            .child(div().flex_1().min_w_0().truncate().text_size(text::NOTE).text_color(l.ink).child(item.title.clone()))
            .child(tip(SharedString::from(format!("tip auto-undo-{}", item.id)), t!("Desarchivar y abrir"))
                .child(div().id(SharedString::from(format!("auto-undo-{}", item.id))).size(px(22.0)).rounded_full()
                    .hover(|s| s.bg(l.ink.opacity(0.12))).active(|s| s.opacity(0.75)).cursor_pointer()
                    .flex().items_center().justify_center()
                    .child(glyph("undo-2", 12.0, l.soft))
                    .on_click(cx.listener(move |room, _, window, cx| { cx.stop_propagation(); unarchive_chat(room, &restore_id, true, window, cx); }))))
            .into_any_element()
    }).collect();

    let card = floating(&l, 14.0, 0.13).occlude().shadow(vec![shadow(if dark { 0.48 } else { 0.16 }, 20.0, 8.0)])
        .w(px(228.0)).p(px(10.0)).flex().flex_col().gap(px(7.0)).text_color(l.ink)
        .child(div().flex().items_center().gap(px(6.0))
            .child(div().flex_1().min_w_0().truncate().pl(px(2.0)).text_size(text::NOTE).font_weight(FontWeight::SEMIBOLD).child(headline))
            .child(div().id("auto-notice-close").size(px(20.0)).rounded_full().hover(|s| s.bg(l.ink.opacity(0.10))).cursor_pointer()
                .flex().items_center().justify_center().child(glyph("x", 11.0, l.soft))
                .on_click(cx.listener(|room, _, _, cx| dismiss_auto_notice(room, false, cx)))))
        .child(div().flex().flex_col().gap(px(3.0)).children(rows)
            .when(extra > 0, |d| d.child(div().px(px(8.0)).pt(px(2.0)).text_size(text::SMALL).text_color(l.faint).child(tf!("Y {n} más…", n = extra)))))
        .child(div().flex().items_center().gap(px(5.0))
            .child(div().id("auto-notice-settings").h(px(25.0)).px(px(8.0)).rounded(px(12.5)).bg(l.ink.opacity(0.07)).hover(|s| s.bg(l.ink.opacity(0.13))).cursor_pointer()
                .flex().items_center().justify_center().gap(px(4.0)).text_size(text::SMALL).font_weight(FontWeight::MEDIUM).text_color(l.ink)
                .child(glyph("settings", 12.0, l.soft)).child(t!("Ajustes"))
                .on_click(cx.listener(|room, _, window, cx| {
                    dismiss_auto_notice(room, false, cx);
                    room.configure_setting("Archivar por inactividad", settings::Page::General, window, cx);
                })))
            .child(div().id("auto-notice-open").flex_1().h(px(25.0)).px(px(8.0)).rounded(px(12.5)).bg(l.ink.opacity(0.12)).hover(|s| s.bg(l.ink.opacity(0.18))).cursor_pointer()
                .flex().items_center().justify_center().text_size(text::SMALL).font_weight(FontWeight::SEMIBOLD).text_color(l.ink)
                .child(t!("Ver archivadas"))
                .on_click(cx.listener(|room, _, window, cx| {
                    dismiss_auto_notice(room, true, cx);
                    stage::open(room, Page::Archived, window, cx);
                }))));

    // Over the face at the foot of the list. Without the list the field to write is down there, and it goes under the title.
    let beside = room.parts.stage.roomy() && room.parts.sides.rail_on();
    Some(deferred(div().absolute().left(px(8.0)).map(|d| if beside { d.bottom(px(50.0)) } else { d.top(px(52.0)) }).child(rise("archive-face-notice", card, cx))).with_priority(3).into_any_element())
}

/// Floating bottom toast shown briefly right after archiving, plus the Bruh-face auto-archive notification popover.
pub fn over(room: &mut Room, _window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let notice = face_notice(room, cx);
    let toast = room.parts.archive.toast.as_ref().map(|toast| {
        let l = Look::of(cx);
        let dark = l.paper.l < 0.5;
        let text = toast.text.clone();
        let undo = toast.undo.clone();
        let see = room.parts.stage.page != Page::Archived;
        // Exact half-height radius (34 / 2 = 17) keeps the 1px border smooth on Metal and D3D11.
        let pill = floating(&l, 17.0, 0.12).occlude().shadow(vec![shadow(if dark { 0.45 } else { 0.14 }, 16.0, 6.0)])
            .h(px(34.0)).pl(px(12.0)).pr(px(6.0)).flex().items_center().gap(px(8.0)).text_size(text::NOTE)
            .child(glyph("archive", 14.0, l.good))
            .child(div().font_weight(FontWeight::MEDIUM).child(text))
            .when(see, |d| d.child(div().id("arch-toast-see").h(px(24.0)).px(px(8.0)).rounded_full().bg(l.ink.opacity(0.08)).hover(|s| s.bg(l.ink.opacity(0.14))).cursor_pointer()
                .flex().items_center().text_size(text::SMALL).font_weight(FontWeight::MEDIUM).child(t!("Ver"))
                .on_click(cx.listener(|room, _, window, cx| { room.parts.archive.toast = None; stage::open(room, Page::Archived, window, cx); }))))
            .when_some(undo, |d, id| d.child(div().id("arch-toast-undo").h(px(24.0)).px(px(8.0)).rounded_full().bg(l.ink.opacity(0.08)).hover(|s| s.bg(l.ink.opacity(0.14))).cursor_pointer()
                .flex().items_center().text_size(text::SMALL).font_weight(FontWeight::MEDIUM).child(t!("Deshacer"))
                .on_click(cx.listener(move |room, _, window, cx| unarchive_chat(room, &id, true, window, cx)))))
            .child(div().id("arch-toast-close").size(px(22.0)).rounded_full().hover(|s| s.bg(l.ink.opacity(0.10))).cursor_pointer()
                .flex().items_center().justify_center().child(glyph("x", 12.0, l.soft))
                .on_click(cx.listener(|room, _, _, cx| { room.parts.archive.toast = None; cx.notify(); })));
        deferred(div().absolute().left_0().right_0().bottom(px(16.0)).flex().justify_center().child(rise("archive-toast", pill, cx))).with_priority(3).into_any_element()
    });
    match (notice, toast) {
        (None, None) => None,
        (Some(a), None) | (None, Some(a)) => Some(a),
        (Some(a), Some(b)) => Some(div().absolute().inset_0().child(a).child(b).into_any_element()),
    }
}

#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "archive" { return false; }
    let (cmd, arg) = rest.split_once(' ').unwrap_or((rest, ""));
    match cmd {
        "" | "open" => stage::open(room, Page::Archived, window, cx),
        "chat" => {
            let n = arg.parse().unwrap_or(0);
            if let Some(id) = room.desk.read(|s| s.talks().nth(n).map(|c| c.id.clone())) {
                archive_chat(room, &id, true, window, cx);
            }
        }
        "preview" => {
            let n = arg.parse().unwrap_or(0);
            if let Some(id) = room.desk.read(|s| s.archived.get(n).map(|a| a.id.clone())) {
                stage::open(room, Page::Archived, window, cx);
                preview(room, &id, cx);
            }
        }
        "unarchive" => {
            let n = arg.parse().unwrap_or(0);
            if let Some(id) = room.desk.read(|s| s.archived.get(n).map(|a| a.id.clone())) {
                unarchive_chat(room, &id, true, window, cx);
            }
        }
        "auto" => {
            // Simulate inactivity by pushing older threads past the threshold and running the real sweep.
            let cutoff = (auto_hours(room).max(1) as f64) * 3600.0 + 120.0;
            let old = now() - cutoff;
            let count = arg.parse::<usize>().unwrap_or(2);
            let ids: Vec<String> = room.desk.read(|s| s.talks().take(count).map(|c| c.id.clone()).collect());
            for id in &ids {
                room.desk.edit(id, |c| c.updated = old);
                room.parts.sides.marks.used.remove(id);
                room.parts.sides.marks.kept.remove(id);
                room.parts.sides.marks.pins.retain(|p| p != id);
            }
            sweep_inactive(room, window, cx);
        }
        "dismiss" => dismiss_auto_notice(room, false, cx),
        _ => return false,
    }
    true
}
#[cfg(test)]
mod tests {
    use super::{due_for_auto_archive, filter_indices};
    use crate::sides::marks::Marks;
    use bruh_core::{archive::{Archived, Summary}, crew::helpers::State as Work, desk::{State as DeskState, jobs::Job}, goal::{self, Goal}, hand::Extra, model::{Chat, Client, Item}};
    use std::{collections::HashSet, time::Instant};

    fn idle_chat(id: &str, updated: f64) -> Chat {
        Chat { id: id.into(), title: id.into(), project: Some("/tmp/web".into()), updated, items: vec![Item::mine("hola")], ..Chat::default() }
    }

    #[test]
    fn due_for_auto_archive_skips_live_jobs_continuations_pins_typing_and_busy() {
        let now_secs = 20_000.0;
        let cutoff = 7_200.0;
        let old = now_secs - cutoff - 100.0;
        let mut state = DeskState::default();
        for id in ["idle", "live-job", "queued", "wake", "goal", "pinned", "typing", "busy", "fresh"] {
            state.chats.push(idle_chat(id, if id == "fresh" { now_secs - 60.0 } else { old }));
        }
        state.jobs.push(Job::pretend("live-job", "srv", "sleep 10", Client::Claude, Work::Working, ""));
        state.queue.insert("queued".into(), vec![Extra::new("sigue", vec![])]);
        state.chats.iter_mut().find(|c| c.id == "wake").unwrap().wake = Some(now_secs + 300.0);
        state.chats.iter_mut().find(|c| c.id == "goal").unwrap().goal = Some(Goal { aim: "x".into(), state: goal::State::Active, ..Default::default() });

        let mut marks = Marks::default();
        marks.pins.push("pinned".into());
        let busy = HashSet::from(["busy".to_owned()]);

        let due = due_for_auto_archive(&state, &marks, Some("typing"), &busy, false, cutoff, now_secs);
        assert_eq!(due, vec!["idle".to_owned()]);
    }

    #[test]
    fn a_loose_chat_only_goes_when_the_user_asked_for_it() {
        let mut state = DeskState::default();
        state.chats.push(idle_chat("folder", 0.0));
        state.chats.push(Chat { project: None, ..idle_chat("loose", 0.0) });
        let due = |chats| due_for_auto_archive(&state, &Marks::default(), None, &HashSet::new(), chats, 7_200.0, 20_000.0);
        assert_eq!(due(false), ["folder"]);
        assert_eq!(due(true), ["folder", "loose"]);
    }

    #[test]
    fn filter_indices_scales_with_many_archived_threads() {
        let all: Vec<Archived> = (0..1_000)
            .map(|i| Archived {
                id: format!("arch-{i}"),
                title: if i % 50 == 0 { format!("Migración de caché #{i}") } else { format!("Hilo general #{i}") },
                project: Some(format!("/Users/dev/proyecto-{}", i % 12)),
                preview: format!("Resumen breve del hilo {i}"),
                raw_bytes: 20_000,
                compressed_bytes: 2_000,
                archived_at: i as f64,
                ..Archived::default()
            })
            .collect();
        let summary = Summary::of(&all);
        assert_eq!(summary.count, 1_000);
        assert_eq!(summary.saved_percent(), 90);

        assert_eq!(filter_indices(&all, "").len(), 1_000);
        let t0 = Instant::now();
        let hits = filter_indices(&all, "migracion");
        let elapsed = t0.elapsed();
        assert_eq!(hits.len(), 20);
        assert!(elapsed.as_millis() < 150, "filtering 1000 archived items took {elapsed:?}");

        let proj_hits = filter_indices(&all, "proyecto-3");
        assert!(proj_hits.iter().all(|&idx| all[idx].project.as_deref() == Some("/Users/dev/proyecto-3")));
    }
}
