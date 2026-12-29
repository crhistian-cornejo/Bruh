//! Files kept in the notch: one is dragged up to it, waits there, and is dragged out to another app or handed to a chat. Only
//! where each one is gets kept, so nothing here ever copies, moves or deletes what is the user's.
use super::{draw::Stage, island::Notch, paint::*, platform, rules::*};
use crate::{feel::{self, Moving}, look::icon};
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};
use std::path::{Path, PathBuf};

const KEY: &str = "notchFiles";
/// More would be a folder.
pub const MOST: usize = 24;

/// What is being dragged out: one of them, or all.
#[derive(Clone)]
pub struct Carried(pub Vec<PathBuf>);
/// What goes with the pointer until the system takes over.
struct Ghost(Carried);
impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let many = self.0.0.len();
        div().relative().size(px(52.0)).opacity(0.9).children(self.0.0.first().map(|p| crate::cards::preview(p, 48.0, cx)))
            .when(many > 1, |d| d.child(div().absolute().right_0().bottom_0().min_w(px(18.0)).h(px(18.0)).px(px(5.0)).flex().items_center().justify_center().rounded_full().bg(white()).text_color(black()).text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).child(many.to_string())))
    }
}

#[derive(Default)]
pub struct Tray {
    pub files: Vec<PathBuf>, pub open: bool,
    /// How much of it there is over what plays.
    pub ink: Moving,
    /// Files are over it right now, and whether it was their coming that opened it.
    pub over: bool, pub lured: bool,
    /// Something was being dragged at the last draw.
    pub dragging: bool, hot: Option<PathBuf>,
}

pub fn wanted(room: &crate::room::Room, cx: &App) -> bool { room.body.prefs.on("notchTray", super::wanted(room, cx)) }
/// What was kept and is still there.
pub fn kept(room: &crate::room::Room) -> Vec<PathBuf> { room.body.prefs.get::<Vec<PathBuf>>(KEY).unwrap_or_default().into_iter().filter(|p| p.exists()).collect() }
/// The ones there were and the ones that come, each once and the newest first.
pub fn joined(old: &[PathBuf], new: &[PathBuf]) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = vec![];
    for path in new.iter().chain(old) { if !all.contains(path) { all.push(path.clone()); } }
    all.truncate(MOST);
    all
}
fn name(path: &Path) -> String { path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned()) }

/// The drawing of what has no picture worth seeing: a page of text this small is an empty dark sheet on the black.
pub fn sign(path: &Path) -> Option<&'static str> {
    use crate::cards::files::{Media, kind};
    if path.is_dir() { return Some("folder"); }
    match kind(path) {
        Media::Image | Media::Video => None,
        Media::Audio => Some("music"),
        Media::Other => {
            let end = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            (!["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "pages", "numbers", "key"].contains(&end.as_str())).then_some("file-text")
        }
    }
}

/// Cut in the middle, so that what kind of file it is stays in sight.
pub fn short(name: &str) -> String {
    const MOST: usize = 12;
    let letters: Vec<char> = name.chars().collect();
    if letters.len() <= MOST { return name.to_owned(); }
    let tail = letters.iter().rposition(|c| *c == '.').map_or(4, |dot| letters.len() - dot).clamp(4, 6);
    format!("{}…{}", letters[..MOST - 1 - tail].iter().collect::<String>().trim_end(), letters[letters.len() - tail..].iter().collect::<String>())
}

impl Notch {
    fn store(&mut self, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.tray.files = files.clone();
        if !self.staged { let _ = self.room.update(cx, |room, cx| { room.body.prefs.set(KEY, files); cx.notify(); }); }
        self.settle(cx);
    }
    fn chime(&self, chime: Chime, cx: &mut Context<Self>) { if !self.staged { let _ = self.room.update(cx, |room, _| room.body.chimes.play(chime)); } }
    pub fn keep(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        (self.tray.over, self.tray.lured) = (false, false);
        if paths.is_empty() { return self.settle(cx); }
        self.chime(Chime::Pick, cx);
        self.store(joined(&self.tray.files, paths), cx);
        self.set_tray(true, cx);
        self.close_when_outside(cx);
    }
    fn let_go(&mut self, path: &Path, cx: &mut Context<Self>) {
        let left: Vec<PathBuf> = self.tray.files.iter().filter(|p| *p != path).cloned().collect();
        let none = left.is_empty();
        self.tray.hot = None;
        self.store(left, cx);
        if none { self.set_tray(false, cx); }
    }
    pub fn set_tray(&mut self, open: bool, cx: &mut Context<Self>) {
        let open = open && !self.avatar_up && self.asked.all.is_empty();
        if self.tray.open == open { return; }
        if open { self.set_open(false, cx); self.set_work(false, cx); }
        self.tray.open = open;
        (self.hover, self.tray.hot) = (None, None);
        if open { let left: Vec<_> = self.tray.files.iter().filter(|p| p.exists() || self.staged).cloned().collect(); if left.len() != self.tray.files.len() { self.store(left, cx); } } else { (self.tray.over, self.tray.lured) = (false, false); }
        self.settle(cx);
    }
    /// Files dragged somewhere else on the screen come close, or go.
    pub fn lure(&mut self, near: bool, cx: &mut Context<Self>) {
        if near { if !self.tray.open { self.set_tray(true, cx); self.tray.lured = self.tray.open; } }
        else if self.tray.lured && !self.tray.over { self.set_tray(false, cx); }
    }
    /// Told of every move of a file over the window. Where there is nobody to watch the screen, this is what opens it.
    fn carried_over(&mut self, inside: bool, cx: &mut Context<Self>) {
        if inside && !self.tray.open { self.set_tray(true, cx); self.tray.lured = self.tray.open; }
        let over = inside && self.tray.open;
        if self.tray.over != over { self.tray.over = over; cx.notify(); }
    }
    /// The drag ended, wherever it was: what is open by it may fold.
    pub fn follow_drag(&mut self, cx: &mut Context<Self>) {
        let now = cx.has_active_drag();
        if std::mem::replace(&mut self.tray.dragging, now) && !now {
            self.tray.over = false;
            // Nobody else says there that the files went by.
            if self.watch.is_none() { self.tray.lured = false; }
            let me = cx.weak_entity();
            cx.defer(move |cx| { let _ = me.update(cx, |notch, cx| notch.close_when_outside(cx)); });
        }
    }
    /// To the chat that is open, or a new one, with all of them attached.
    fn hand_over(&mut self, cx: &mut Context<Self>) {
        let (files, room, main) = (self.tray.files.clone(), self.room.clone(), self.main);
        self.set_tray(false, cx);
        cx.defer(move |cx| { let _ = main.update(cx, |_, window, cx| { let _ = room.update(cx, |room, cx| { room.attach(&files, cx); crate::stage::open(room, crate::stage::Page::Chat, window, cx); }); }); });
    }
    /// Takes what is dropped on the island, and knows of it on its way.
    pub fn catches(&self, island: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        if !self.takes { return island; }
        island.on_drag_move(cx.listener(|n, e: &DragMoveEvent<ExternalPaths>, _, cx| n.carried_over(e.bounds.contains(&e.event.position), cx)))
            .on_drop(cx.listener(|n, paths: &ExternalPaths, _, cx| {
                cx.stop_propagation();
                n.keep(paths.paths(), cx);
                // GPUI brings the app forward with whatever is dropped on it; nobody asked to leave where they were.
                platform::back_to_front();
            }))
    }

    // MARK: Its drawing

    /// What the island says while it only keeps files: that there are some, and how many.
    pub fn keeping(&self, s: Stage) -> Div {
        let bar = frame(&self.display.screen, Shape::Kept).height;
        div().absolute().top_0().left_0().w_full().h(px(bar.min(s.island.height))).px(px(INSET)).flex().items_center().justify_between()
            .child(icon("files").size(px(18.0)).text_color(ink(0.9)))
            .child(div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(ink(0.95)).child(self.tray.files.len().to_string()))
    }
    pub fn tray(&mut self, s: Stage, shown: f32, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let width = frame(&self.display.screen, Shape::Tray).width;
        let space = s.island.height - s.top;
        let files = self.tray.files.clone();
        let over = feel::follow("notch-tray-over", if self.tray.over { 1.0 } else { 0.0 }, feel::smooth(0.16), window, cx);
        let count = match files.len() { 0 => t!("Suelta archivos aquí").to_owned(), 1 => t!("1 archivo").to_owned(), n => tf!("{n} archivos", n = n) };
        let key = |id: &'static str, label: &'static str, name: &'static str| div().id(id).aria_label(label).size(px(TRAY_HEAD)).flex_none().cursor_pointer()
            .child(feel::tap(SharedString::from(format!("{id}-face")), move |p, _, _| div().size(px(TRAY_HEAD * p.scale)).flex().items_center().justify_center().rounded_full().bg(ink(if p.held { 0.28 } else { lerp(0.1, 0.2, p.light) })).child(icon(name).size(px(16.0)).text_color(ink(0.85)))).size_full());
        let title = div().id("notch-all").flex().items_center().gap(px(7.0)).text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).text_color(ink(0.95))
            .child(icon("files").size(px(18.0)).text_color(ink(0.9))).child(count)
            // By the count one takes all of them.
            .when(files.len() > 1, |d| carry(d.cursor_grab(), Carried(files.clone())));
        let head = div().w_full().h(px(TRAY_HEAD)).flex().items_center().gap(px(7.0)).opacity(row_ink(space - TRAY_HEAD))
            .child(title).child(div().flex_1())
            .when(!files.is_empty(), |d| d
                .child(crate::feel::stir("notch-to-chat", div().id("notch-to-chat").h(px(TRAY_HEAD)).px(px(10.0)).flex().items_center().gap(px(5.0)).rounded_full().bg(ink(0.14)).hover(|s| s.bg(ink(0.22))).active(|s| s.bg(ink(0.3))).cursor_pointer().text_size(px(11.5)).font_weight(FontWeight::SEMIBOLD)
                    .child(icon("message-circle").size(px(14.0)).text_color(ink(0.9))).child(t!("Al chat"))
                    .on_click(cx.listener(|n, _, _, cx| { cx.stop_propagation(); n.hand_over(cx) }))))
                .child(key("notch-empty", t!("Vaciar"), "trash").on_click(cx.listener(|n, _, _, cx| { cx.stop_propagation(); n.chime(Chime::Erase, cx); n.store(vec![], cx); n.set_tray(false, cx) }))))
            .when(self.tune.is_some(), |d| d.child(key("notch-to-music", t!("Lo que suena"), "music").on_click(cx.listener(|n, _, _, cx| { cx.stop_propagation(); n.set_open(true, cx) }))));
        let row = div().id("notch-files").size_full().flex().items_center().gap(px(4.0)).px(px(4.0)).overflow_x_scroll().opacity(1.0 - 0.92 * over)
            .children(files.iter().enumerate().map(|(i, path)| self.kept_file(i, path, cx)).collect::<Vec<_>>());
        // The place for what comes: a line of dashes with nothing kept, brighter with files over it.
        let place = div().w_full().h(px(TRAY_ROW)).relative().rounded(px(12.0)).bg(ink(lerp(0.05, 0.12, over))).opacity(row_ink(space - TRAY_HEAD - TRAY_GAP - TRAY_ROW))
            .when(files.is_empty() || over > 0.01, |d| d.border_1().border_dashed().border_color(ink(lerp(0.22, 0.7, over))))
            .child(row)
            .when(files.is_empty() || over > 0.01, |d| d.child(div().absolute().inset_0().flex().items_center().justify_center().gap(px(7.0)).opacity(if files.is_empty() { lerp(0.6, 1.0, over) } else { over })
                .child(icon("files").size(px(18.0)).text_color(white())).child(div().text_size(px(12.0)).font_weight(FontWeight::MEDIUM).child(t!("Se quedan aquí hasta que los uses")))));
        div().absolute().left(px((s.island.width - width) / 2.0)).top(px(s.top + (1.0 - shown) * 7.0)).w(px(width)).px(px(PANEL_PAD)).opacity(shown)
            .flex().flex_col().gap(px(TRAY_GAP)).child(head).child(place).into_any_element()
    }
    fn kept_file(&self, i: usize, path: &Path, cx: &mut Context<Self>) -> AnyElement {
        let hot = self.tray.hot.as_deref() == Some(path);
        let (me, opens, goes) = (path.to_path_buf(), path.to_path_buf(), path.to_path_buf());
        let label = name(path);
        let body = div().id(("notch-file", i)).aria_label(label.clone()).flex_none().relative().w(px(76.0)).h(px(TRAY_ROW - 8.0)).pt(px(5.0)).flex().flex_col().items_center().gap(px(4.0)).rounded(px(9.0)).cursor_grab()
            .when(hot, |d| d.bg(ink(0.1)))
            .on_hover(cx.listener(move |n, on: &bool, _, cx| { if *on { n.tray.hot = Some(me.clone()) } else if n.tray.hot.as_ref() == Some(&me) { n.tray.hot = None } cx.notify(); }))
            .on_click(cx.listener(move |_, _, _, cx| { cx.stop_propagation(); cx.open_with_system(&opens); }))
            .child(match sign(path) { Some(sign) => div().size(px(44.0)).flex().items_center().justify_center().child(icon(sign).size(px(32.0)).text_color(ink(0.8))).into_any_element(), None => crate::cards::preview(path, 44.0, cx) })
            .child(div().w_full().px(px(2.0)).truncate().text_center().text_size(px(10.0)).line_height(px(13.0)).text_color(ink(if hot { 0.95 } else { 0.7 })).child(short(&label)));
        let body = carry(body, Carried(vec![path.to_path_buf()]));
        div().flex_none().relative().child(body)
            .when(hot && !self.tray.over, |d| d.child(crate::feel::stir(("notch-file-x", i), div().id(("notch-file-x", i)).aria_label(t!("Quitar")).absolute().top(px(1.0)).right(px(4.0)).size(px(17.0)).flex().items_center().justify_center().rounded_full().bg(rgb(0x3a3a3c)).hover(|s| s.bg(rgb(0x5a5a5e))).cursor_pointer().occlude()
                .on_hover(cx.listener({ let goes = goes.clone(); move |n, on: &bool, _, cx| { if *on { n.tray.hot = Some(goes.clone()); cx.notify(); } } }))
                .child(icon("x").size(px(12.0)).text_color(white()))
                .on_click(cx.listener(move |n, _, _, cx| { cx.stop_propagation(); n.let_go(&goes, cx) })))))
            .into_any_element()
    }
}
/// Can be dragged out: past the window the system takes it as files.
fn carry(from: Stateful<Div>, what: Carried) -> Stateful<Div> {
    from.on_drag(what, |what, _, _, cx| { let what = what.clone(); cx.new(|_| Ghost(what)) })
        .external_drag_payload(|what: &Carried, _, _| Some(ExternalDragPayload::Files(FileDragPaths::new(what.0.iter().filter(|p| p.exists()).map(|p| (p.clone(), p.is_dir()))))))
}
