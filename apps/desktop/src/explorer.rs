//! The files of the project beside the chat, as a tree: each folder is read when it is opened, and what git says of each thing is
//! seen in its colour. What is chosen opens in the page of the results, with the tree at its right. Reading the disk and asking git
//! is of `bruh_core::tree`; here it is only shown.
pub mod icons;
mod languages;

use crate::{look::*, outputs, room::{Room, Side}, sides::action, typing::menu::{self, Entry}};
use bruh_core::{files, languages::Share, tree::{self, Mark, Marks, Row, Tree}};
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState};
use std::{ops::Range, path::{Path, PathBuf}, rc::Rc, time::{Duration, Instant}};

const ROW: f32 = 26.0;
/// What each folder goes in, and where the first one starts.
const STEP: f32 = 14.0;
const EDGE: f32 = 6.0;
/// The width of the tree beside a file, and the least the panel needs for both.
const COLUMN: (f32, f32) = (200.0, 270.0);
const BOTH: f32 = 500.0;
/// The panel with a file and the tree, until the user says another width.
pub const WIDE: f32 = 760.0;
/// How often the disk and git are looked at again while the tree is in sight.
const AGAIN: Duration = Duration::from_secs(5);
/// How often what it is written in is counted again: it looks at every file, and hardly changes.
const COUNTED: Duration = Duration::from_secs(60);
/// The most files a search brings.
const MOST: usize = 300;

#[derive(Default)]
pub struct State {
    folder: Option<PathBuf>, tree: Tree, marks: Marks, rows: Rc<Vec<Row>>,
    /// What the project is written in, and when it was counted.
    shares: Vec<Share>, counted: Option<Instant>,
    /// Someone is looking at the disk now and then.
    watch: Option<Task<()>>,
    /// It is seen beside the file that is open.
    beside: bool,
    /// The row the keys are on, and whether it has to be brought into sight.
    at: Option<String>, reach: bool,
    /// The file that was in front the last time, to follow the one that comes.
    file: Option<PathBuf>,
    field: Option<(Entity<InputState>, Subscription)>, said: String, found: Option<Rc<Vec<Row>>>, turn: u64,
    list: UniformListScrollHandle, focus: Option<FocusHandle>,
}

/// The folder in front: the copy the conversation works in, or its project.
fn folder(room: &Room) -> Option<PathBuf> { room.front().map_or_else(|| room.new.folder(), |c| c.copy.as_ref().map(|k| k.path.clone()).or_else(|| c.project.clone())).map(PathBuf::from) }
/// Another conversation comes to the front: its tree is as it left it, with its own search.
pub fn hand_over(room: &mut Room, who: &str) {
    let s = &mut room.parts.explorer;
    s.watch = None;
    let turn = s.turn;
    s.turn(who, |_| State::default());
    // What was being looked for in the one before does not land in this one.
    s.turn = s.turn.max(turn) + 1;
}
/// Another project has its own tree.
fn follow(room: &mut Room, cx: &mut Context<Room>) {
    let folder = folder(room);
    let s = &mut room.parts.explorer;
    if s.folder != folder {
        let (field, focus, turn) = (s.field.take(), s.focus.take(), s.turn + 1);
        **s = State { folder, field, focus, turn, ..State::default() };
    }
    if s.folder.is_some() && s.watch.is_none() { watch(room, cx); }
}
/// Whether the tree of this folder was seen: then it has a tab to come back to.
pub fn used(room: &Room) -> bool { room.parts.explorer.folder.is_some() && room.parts.explorer.folder == folder(room) }
/// Whether the page of the results has the tree at its side.
pub fn beside(room: &Room) -> bool { room.parts.explorer.beside && outputs::reading_one(room) && used(room) }
/// Something is about to open in the page of the results. From the tree, the tree goes with it; from anywhere else, it does not.
pub fn leaving(room: &mut Room) { if room.side != Some(Side::File) { room.parts.explorer.beside = room.side == Some(Side::Files); } }
pub fn put_away(room: &mut Room) { room.parts.explorer.beside = false; }
pub fn open(room: &mut Room, cx: &mut Context<Room>) { room.side = Some(Side::Files); cx.notify(); }

/// Looks at the disk while the tree is in sight, and lets go when it no longer is.
fn watch(room: &mut Room, cx: &mut Context<Room>) {
    room.parts.explorer.watch = Some(cx.spawn(async move |this, cx| loop {
        let asked = this.update(cx, |room, _| {
            let who = room.whose();
            let in_split = room.side.is_some() && room.parts.sides.deck.is_side_visible(&who, Side::Files);
            let seen = room.parts.sides.shows(Side::Files) || beside(room) && room.parts.sides.shows(Side::File) || room.side == Some(Side::Files) || in_split;
            let s = &mut room.parts.explorer;
            if !seen { s.watch = None; return None; }
            s.folder.clone().map(|f| (f, s.tree.wanted()))
        });
        let Ok(Some((folder, wanted))) = asked else { return };
        // The folders come at once, and git when it can.
        let at = folder.clone();
        let read = cx.background_executor().spawn(async move { tree::read(&at, wanted) }).await;
        if this.update(cx, |room, cx| learn(room, &folder, read, cx)).is_err() { return; }
        let at = folder.clone();
        let marks = cx.background_executor().spawn(async move { Marks::of(&at) }).await;
        let told = this.update(cx, |room, cx| {
            let s = &mut room.parts.explorer;
            if s.folder.as_ref() == Some(&folder) && s.marks != marks { s.marks = marks; cx.notify(); }
        });
        if told.is_err() { return; }
        let due = this.update(cx, |room, _| room.parts.explorer.counted.is_none_or(|t| t.elapsed() >= COUNTED)).unwrap_or(false);
        if due {
            let at = folder.clone();
            let shares = cx.background_executor().spawn(async move { bruh_core::languages::of(&at) }).await;
            let told = this.update(cx, |room, cx| {
                let s = &mut room.parts.explorer;
                if s.folder.as_ref() != Some(&folder) { return; }
                s.counted = Some(Instant::now());
                if s.shares != shares { s.shares = shares; cx.notify(); }
            });
            if told.is_err() { return; }
        }
        cx.background_executor().timer(AGAIN).await;
    }));
}
fn learn(room: &mut Room, folder: &Path, read: Vec<(String, Option<Vec<tree::Entry>>)>, cx: &mut Context<Room>) {
    let s = &mut room.parts.explorer;
    if s.folder.as_deref() != Some(folder) { return; }
    if s.tree.learn(read) { s.rows = Rc::new(s.tree.rows()); cx.notify(); }
}
/// Reads now the folders that were just opened, without waiting for the next look.
fn read(room: &mut Room, folders: Vec<String>, cx: &mut Context<Room>) {
    let s = &mut room.parts.explorer;
    // What was read before is seen at once, and corrected if it changed.
    s.rows = Rc::new(s.tree.rows());
    cx.notify();
    let Some(folder) = s.folder.clone().filter(|_| !folders.is_empty()) else { return };
    cx.spawn(async move |this, cx| {
        let at = folder.clone();
        let read = cx.background_executor().spawn(async move { tree::read(&at, folders) }).await;
        let _ = this.update(cx, |room, cx| learn(room, &folder, read, cx));
    }).detach();
}
fn turn(room: &mut Room, path: &str, cx: &mut Context<Room>) {
    let tree = &mut room.parts.explorer.tree;
    let opens = !tree.is_open(path);
    if opens { tree.open(path) } else { tree.shut(path) }
    read(room, if opens { vec![path.to_owned()] } else { vec![] }, cx);
}
fn press(room: &mut Room, row: &Row, cx: &mut Context<Room>) {
    room.parts.explorer.at = Some(row.path.clone());
    if row.folder { return turn(room, &row.path, cx); }
    let Some(path) = room.parts.explorer.folder.as_ref().map(|f| f.join(&row.path)) else { return };
    room.parts.explorer.file = Some(path.clone());
    outputs::open_at(room, path, Default::default(), cx);
}
/// The file that came to the front by another way, a tab or a link, is found in the tree.
fn find_open(room: &mut Room, cx: &mut Context<Room>) {
    let file = outputs::reading(room);
    let s = &mut room.parts.explorer;
    if s.file == file { return; }
    s.file = file;
    let Some(path) = s.file.as_ref().zip(s.folder.as_ref()).and_then(|(file, folder)| file.strip_prefix(folder).ok()).map(|p| p.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")) else { return };
    (s.at, s.reach) = (Some(path.clone()), true);
    s.tree.reveal(&path);
    let folders = s.tree.wanted();
    read(room, folders, cx);
}

fn look(room: &mut Room, wait: u64, cx: &mut Context<Room>) {
    let s = &mut room.parts.explorer;
    s.turn += 1;
    let (turn, what) = (s.turn, s.said.clone());
    let Some(folder) = s.folder.clone().filter(|_| !what.is_empty()) else { s.found = None; s.reach = true; return cx.notify() };
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(Duration::from_millis(wait)).await;
        if this.update(cx, |room, _| room.parts.explorer.turn != turn).unwrap_or(true) { return; }
        let found = cx.background_executor().spawn(async move { files::list(&folder, &what, MOST) }).await;
        let _ = this.update(cx, |room, cx| {
            let s = &mut room.parts.explorer;
            if s.turn != turn { return; }
            s.found = Some(Rc::new(found.into_iter().map(|path| Row { name: path.rsplit('/').next().unwrap_or(&path).to_owned(), path, folder: false, depth: 0, open: false }).collect()));
            s.list.scroll_to_item(0, ScrollStrategy::Top);
            cx.notify();
        });
    }).detach();
}

/// The arrows go through the rows, open and shut folders; Return and Space do what a click does.
fn key(room: &mut Room, e: &KeyDownEvent, cx: &mut Context<Room>) {
    if e.keystroke.modifiers.modified() { return; }
    let s = &mut room.parts.explorer;
    let rows = s.found.clone().filter(|_| !s.said.is_empty()).unwrap_or_else(|| s.rows.clone());
    if rows.is_empty() { return; }
    let now = s.at.as_ref().and_then(|at| rows.iter().position(|r| r.path == *at));
    let row = now.map(|n| rows[n].clone());
    let to = match (e.keystroke.key.as_str(), &row) {
        ("down", _) => Some(now.map_or(0, |n| (n + 1).min(rows.len() - 1))),
        ("up", _) => Some(now.map_or(rows.len() - 1, |n| n.saturating_sub(1))),
        ("home", _) => Some(0),
        ("end", _) => Some(rows.len() - 1),
        ("right", Some(r)) if r.folder && r.open => now.map(|n| (n + 1).min(rows.len() - 1)),
        ("left", Some(r)) if !r.open => r.path.rsplit_once('/').and_then(|(over, _)| rows.iter().position(|r| r.path == over)),
        ("right", Some(r)) if r.folder => { turn(room, &r.path, cx); None }
        ("left", Some(r)) => { turn(room, &r.path, cx); None }
        ("enter" | "space", Some(r)) => { press(room, r, cx); None }
        _ => return,
    };
    cx.stop_propagation();
    if let Some(n) = to { let s = &mut room.parts.explorer; s.at = Some(rows[n].path.clone()); s.list.scroll_to_item(n, ScrollStrategy::Nearest); cx.notify(); }
}

fn row_menu(room: &Room, row: &Row, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Room>) {
    let Some(path) = room.parts.explorer.folder.as_ref().map(|f| f.join(&row.path)) else { return };
    let (open, show, whole, short) = (path.clone(), path.clone(), path.clone(), row.path.clone());
    let mut all = vec![];
    if !row.folder { all.push(Entry::row(t!("Abrir en su app"), move |_, cx| crate::cards::files::open(&open, cx)).icon("external-link")); }
    all.push(Entry::row(crate::cards::files::folder_tip(), move |_, cx| cx.reveal_path(&show)).icon("folder-open"));
    all.push(Entry::row(t!("Copiar la ruta"), move |_, cx| crate::shortcuts::copy(whole.to_string_lossy().into_owned(), cx)).icon("copy"));
    all.push(Entry::row(t!("Copiar la ruta en el proyecto"), move |_, cx| crate::shortcuts::copy(short.clone(), cx)).icon("copy"));
    if !row.folder { all.extend([Entry::line(), Entry::row(t!("Preguntar sobre este archivo"), move |window, cx| outputs::ask_about(&path, window, cx)).icon("message-circle-question-mark")]); }
    menu::open(all, Bounds::new(at, size(px(1.0), px(1.0))), true, window, cx);
}

pub fn page(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    follow(room, cx);
    if room.parts.explorer.folder.is_none() { return EmptyState::new("folder", t!("Sin proyecto")).note(t!("Elige una carpeta para la conversación y aquí verás sus archivos.")).art(crate::scenery::cloth::Sign::page("folder")).page().into_any_element(); }
    if room.parts.explorer.field.is_none() {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Buscar un archivo")));
        let sub = cx.subscribe_in(&field, window, |room: &mut Room, field, e: &InputEvent, _, cx| if let InputEvent::Change = e {
            let said = field.read(cx).value().trim().to_owned();
            if room.parts.explorer.said == said { return; }
            room.parts.explorer.said = said;
            look(room, 100, cx);
        });
        room.parts.explorer.field = Some((field, sub));
    }
    find_open(room, cx);
    let l = Look::of(cx);
    let s = &mut room.parts.explorer;
    let focus = s.focus.get_or_insert_with(|| cx.focus_handle()).clone();
    let field = s.field.as_ref().expect("made above").0.clone();
    let asked = !s.said.is_empty();
    let found = s.found.clone().filter(|_| asked);
    let (rows, flat) = (found.clone().unwrap_or_else(|| s.rows.clone()), found.is_some());
    if s.reach && !flat && let Some(n) = rows.iter().position(|r| Some(&r.path) == s.at.as_ref()) { s.reach = false; s.list.scroll_to_item(n, ScrollStrategy::Center); }
    let name = s.folder.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let words = if !flat { name } else if rows.is_empty() { String::new() } else if rows.len() == 1 { t!("1 resultado").into() } else if rows.len() == MOST { tf!("Los {} primeros resultados", MOST) } else { tf!("{} resultados", rows.len()) };
    let (known, any) = (s.tree.known(), s.tree.any_open());
    let search = div().flex_none().px(px(12.0)).pt(px(8.0)).child(SearchField::new(&field, cx).h(px(34.0)).rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.055)).clearable("explorer-unsearch").escapes());
    let head = div().flex_none().h(px(30.0)).pl(px(16.0)).pr(px(12.0)).flex().items_center().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft)
        .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(words))
        .when(any && !flat, |d| d.child(action("explorer-shut", "fold-vertical", t!("Cerrar las carpetas"), false, cx).size(px(26.0)).on_click(cx.listener(|room, _, _, cx| { room.parts.explorer.tree.shut_all(); read(room, vec![], cx) }))));
    let body = match rows.is_empty() {
        false => div().id("explorer").track_focus(&focus).on_key_down(cx.listener(|room, e: &KeyDownEvent, _, cx| key(room, e, cx))).flex_1().min_h_0().flex().flex_col().child(list(room, rows, flat, focus, cx)).into_any_element(),
        true if flat => EmptyState::new("search", t!("Sin resultados")).art(crate::scenery::cloth::Sign::small("search")).into_any_element(),
        true if known => EmptyState::new("folder", t!("Esta carpeta está vacía")).art(crate::scenery::cloth::Sign::small("folder")).into_any_element(),
        true => div().into_any_element(),
    };
    div().size_full().flex().flex_col().text_color(l.ink).child(search).child(head).child(div().flex_1().min_h_0().flex().flex_col().child(body)).children(languages::bar(&room.parts.explorer.shares, cx)).into_any_element()
}
/// The tree at the right of a file, and how wide it is. In a narrow panel the file goes alone, and the tree waits in its tab.
pub fn column(room: &mut Room, wide: f32, window: &mut Window, cx: &mut Context<Room>) -> Option<(f32, AnyElement)> {
    if wide < BOTH || !beside(room) { return None; }
    let l = Look::of(cx);
    let own = (wide * 0.34).clamp(COLUMN.0, COLUMN.1).round();
    Some((own, div().w(px(own)).h_full().flex_none().border_l_1().border_color(l.ink.opacity(0.08)).child(page(room, window, cx)).into_any_element()))
}

fn list(room: &Room, rows: Rc<Vec<Row>>, flat: bool, focus: FocusHandle, cx: &mut Context<Room>) -> AnyElement {
    let handle = room.parts.explorer.list.clone();
    uniform_list("explorer-rows", rows.len(), cx.processor(move |room: &mut Room, range: Range<usize>, window, cx| {
        let keys = focus.is_focused(window);
        range.map(|n| line(room, n, &rows[n], flat, keys, &focus, cx)).collect::<Vec<_>>()
    })).track_scroll(&handle).flex_1().into_any_element()
}
fn line(room: &Room, n: usize, row: &Row, flat: bool, keys: bool, focus: &FocusHandle, cx: &mut Context<Room>) -> AnyElement {
    let (l, s) = (Look::of(cx), &room.parts.explorer);
    let mark = s.marks.mark(&row.path);
    let on = s.at.as_ref() == Some(&row.path);
    let ink = match mark { Some(Mark::New) => l.good, Some(Mark::Changed) => l.wait, Some(Mark::Ignored) => l.ink.opacity(0.45), None => l.ink };
    // The letters are the ones of git: the colour alone would not tell everyone.
    let sign = match mark {
        Some(Mark::New) if !row.folder => Some(div().text_color(ink).child("A").into_any_element()),
        Some(Mark::Changed) if !row.folder => Some(div().text_color(ink).child("M").into_any_element()),
        _ if row.folder && mark != Some(Mark::Ignored) && (mark.is_some() || s.marks.stirred(&row.path)) => Some(div().size(px(5.0)).mr(px(2.0)).rounded_full().bg(if mark == Some(Mark::New) { l.good } else { l.wait }).into_any_element()),
        _ => None,
    };
    let guides = (0..row.depth).map(|d| div().absolute().top_0().bottom_0().left(px(EDGE + 6.0 + d as f32 * STEP)).w(px(1.0)).bg(l.ink.opacity(0.08)));
    let arrow = div().w(px(13.0)).flex_none().flex().justify_center().when(row.folder, |d| d.child(Chevron::new(format!("explorer {}", row.path), row.open).size(10.0).ink(l.soft).quick()));
    let icon = img(icons::path(&row.name, row.folder, row.open, l.paper.l < 0.5)).size(px(16.0)).flex_none().when(mark == Some(Mark::Ignored), |d| d.opacity(0.5));
    let over = flat.then(|| row.path.rsplit_once('/').map(|p| p.0.to_owned())).flatten();
    let (press_row, asked, focus) = (row.clone(), row.clone(), focus.clone());
    div().w_full().h(px(ROW)).px(px(8.0)).child(div().id(("explorer-row", n)).relative().size_full().pl(px(if flat { EDGE } else { EDGE + row.depth as f32 * STEP })).pr(px(8.0)).flex().items_center().gap(px(5.0)).rounded(px(6.0)).cursor_pointer()
        .text_size(px(13.0)).line_height(px(17.0)).text_color(ink)
        .map(|d| if on { d.bg(l.ink.opacity(if keys { 0.11 } else { 0.075 })) } else { d.hover(|s| s.bg(l.ink.opacity(0.045))) })
        .aria_label(row.name.clone())
        .children(guides).when(!flat, |d| d.child(arrow)).child(icon)
        .child(div().min_w_0().truncate().when(over.is_none(), |d| d.flex_1()).child(row.name.clone()))
        .children(over.map(|over| div().flex_1().min_w(px(30.0)).truncate().text_size(px(11.0)).text_color(l.soft).child(over)))
        .children(sign.map(|sign| div().flex_none().text_size(px(11.0)).font_weight(FontWeight::MEDIUM).child(sign)))
        .on_click(cx.listener(move |room, _, window, cx| { focus.focus(window, cx); press(room, &press_row, cx) }))
        .on_mouse_down(MouseButton::Right, cx.listener(move |room, e: &MouseDownEvent, window, cx| { room.parts.explorer.at = Some(asked.path.clone()); row_menu(room, &asked, e.position, window, cx); cx.notify() }))).into_any_element()
}

/// `explorer open`, `explorer press crates/core`, `explorer find palabras`, `explorer key down`.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "explorer" { return false; }
    match rest.split_once(' ') {
        None if rest == "unfind" => if let Some((field, _)) = &room.parts.explorer.field { field.clone().update(cx, |f, cx| f.set_value("", window, cx)); room.parts.explorer.said.clear(); look(room, 0, cx); },
        Some(("press", path)) => { let row = room.parts.explorer.rows.iter().find(|r| r.path == path).cloned(); match row { Some(row) => press(room, &row, cx), None => eprintln!("explorer: no está {path}") } }
        Some(("find", words)) => if let Some((field, _)) = &room.parts.explorer.field { field.clone().update(cx, |f, cx| f.set_value(words.to_owned(), window, cx)); room.parts.explorer.said = words.into(); look(room, 0, cx); },
        Some(("key", name)) => { key(room, &KeyDownEvent { keystroke: Keystroke { key: name.into(), ..Default::default() }, is_held: false, prefer_character_input: false }, cx); eprintln!("explorer: {:?}", room.parts.explorer.at); }
        _ => open(room, cx),
    }
    true
}
