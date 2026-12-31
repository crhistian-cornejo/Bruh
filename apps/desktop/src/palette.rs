//! `⌘ K`: one field for everything. What is written finds conversations, by their name or by what was said in them, projects, files
//! of the open conversation, pages of the settings and what Bruh can do, each with its keys. With nothing written, the last ones.
use crate::{feel::{Moving, glide}, hotkeys::{self, Act, INSIDE}, look::*, room::{Room, settings}, sides::list};
use bruh_core::{desk::Status, model::now};
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState};
use std::path::PathBuf;

actions!(palette, [Open]);

/// How tall each row is, with its gap; how many are drawn and how many of them are conversations before anything is written.
const TALL: f32 = 34.0;
/// The line over each group.
const HEAD: f32 = 26.0;
const MOST: usize = 30;
const LAST: usize = 6;

#[derive(Default)]
pub struct State { open: Option<Sheet> }
impl State { pub fn shown(&self) -> bool { self.open.is_some() } }
struct Sheet { field: Entity<InputState>, rows: Vec<Row>, /** Nothing is written: the last conversations and what can be done go apart. What is found goes by how well it answers. */ grouped: bool, at: usize, spot: Moving, list: ScrollHandle }
#[derive(Clone, Debug, PartialEq)]
enum Go { Chat(String), Do(Act), Page(settings::Page), Part(settings::Page, &'static str), Project(String), File(PathBuf), Wrap, Archived, ArchiveCurrent, Automations, Pulls, Usage }
#[derive(Clone, Debug, PartialEq)]
struct Row { go: Go, icon: &'static str, words: String, note: String, keys: String }

/// How well a name answers to what was written: it begins so, one of its words does, it has it inside.
fn rank(wanted: &str, name: &str) -> Option<u8> {
    let name = list::fold(name);
    if wanted.is_empty() || name.starts_with(wanted) { return Some(0); }
    if name.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(wanted)) { return Some(1); }
    name.contains(wanted).then_some(2)
}
/// What is named so goes before what only says it, and each group keeps its order.
fn found(wanted: &str, named: Vec<Row>, said: Vec<Row>) -> Vec<Row> {
    let mut all: Vec<(u8, Row)> = named.into_iter().filter_map(|r| rank(wanted, &r.words).map(|n| (n, r))).collect();
    all.sort_by_key(|(n, _)| *n);
    let mut all: Vec<Row> = all.into_iter().map(|(_, r)| r).collect();
    for row in said { if !all.iter().any(|r| r.go == row.go) { all.push(row); } }
    all.truncate(MOST);
    all
}
fn rows(room: &Room, query: &str) -> Vec<Row> {
    let wanted = list::fold(query.trim());
    let time = now();
    let mut chats = room.entries(query);
    chats.sort_by(|a, b| b.updated.total_cmp(&a.updated));
    let chats: Vec<Row> = chats.into_iter().map(|e| Row {
        icon: "message-circle",
        note: [e.project.as_deref().map(crate::remote::name_of).unwrap_or_default(), list::ago(e.updated, time)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · "),
        words: e.title, go: Go::Chat(e.id), keys: String::new(),
    }).collect();
    let acts = INSIDE.iter().filter(|a| !matches!(a, Act::Search | Act::Recent) && (**a != Act::Stop || room.live())).map(|&act| Row { go: Go::Do(act), icon: symbol(act), words: act.name().into(), note: String::new(), keys: hotkeys::of(act).map(|k| k.caps()).unwrap_or_default() });
    let archived_count = room.desk.read(|s| s.archived.len());
    let archived_row = Row {
        go: Go::Archived,
        icon: "archive",
        words: t!("Archivadas").into(),
        note: if archived_count == 0 { String::new() } else if archived_count == 1 { t!("1 conversación").into() } else { tf!("{n} conversaciones", n = archived_count) },
        keys: String::new(),
    };
    let automations_row = Row { go: Go::Automations, icon: "calendar-clock", words: t!("Automatizaciones").into(), note: String::new(), keys: String::new() };
    let pulls_row = Row { go: Go::Pulls, icon: "git-pull-request", words: t!("Pull requests").into(), note: String::new(), keys: String::new() };
    let usage_row = Row { go: Go::Usage, icon: "gauge", words: t!("Uso y tokens").into(), note: String::new(), keys: String::new() };
    let can_archive = room.chat.as_ref().is_some_and(|id| room.desk.read(|s| s.chat(id).is_some_and(|c| !c.items.is_empty() && c.aside.is_none()) && s.status(id) != Status::Working));
    let archive_current = can_archive.then(|| Row { go: Go::ArchiveCurrent, icon: "archive", words: t!("Archivar conversación").into(), note: String::new(), keys: String::new() });
    // The open one is already in front.
    let wrap = Row { go: Go::Wrap, icon: "text-wrap", words: if crate::cards::code::wraps() { t!("No ajustar las líneas") } else { t!("Ajustar las líneas") }.into(), note: String::new(), keys: String::new() };
    if wanted.is_empty() { return chats.into_iter().filter(|r| !matches!(&r.go, Go::Chat(id) if room.chat.as_ref() == Some(id))).take(LAST).chain(acts).chain(archive_current).chain([usage_row, pulls_row, automations_row, archived_row]).collect(); }
    let projects = room.desk.read(|s| s.prefs.projects.clone()).into_iter().map(|p| Row { icon: "folder", words: crate::remote::name_of(&p), note: t!("Conversación nueva en el proyecto").into(), keys: String::new(), go: Go::Project(p) });
    let files = room.parts.outputs.files().into_iter().map(|p| Row { icon: "file-text", words: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), note: t!("Archivo").into(), keys: String::new(), go: Go::File(p) });
    let pages = std::iter::once(settings::Page::Accounts).chain(settings::GROUPS.iter().flat_map(|g| g.1.iter().copied())).map(|p| Row { icon: p.symbol(), words: p.title().into(), note: t!("Ajustes").into(), keys: String::new(), go: Go::Page(p) })
        .chain(settings::PARTS.map(|(name, icon, page, lit)| Row { icon, words: bruh_lang::tr(name).into(), note: page.title().into(), keys: String::new(), go: Go::Part(page, lit) }));
    let named = acts.chain(archive_current).chain([usage_row, pulls_row, automations_row, archived_row, wrap]).chain(chats.iter().cloned()).chain(files).chain(projects).chain(pages).collect();
    found(&wanted, named, chats)
}
/// What is said over the row at `i`, when it is the first of its group.
fn heading(rows: &[Row], i: usize) -> Option<&'static str> {
    let chat = |r: &Row| matches!(r.go, Go::Chat(_));
    let now = chat(rows.get(i)?);
    if i > 0 && chat(&rows[i - 1]) == now { return None; }
    Some(if now { t!("Recientes") } else { t!("Acciones") })
}
/// How far down the list the row at `at` starts.
fn place(rows: &[Row], at: usize, grouped: bool) -> f32 {
    let heads = if grouped { (0..=at).filter(|i| heading(rows, *i).is_some()).count() } else { 0 };
    at as f32 * TALL + heads as f32 * HEAD
}
fn symbol(act: Act) -> &'static str {
    match act {
        Act::New => "square-pen", Act::Stop => "circle-stop", Act::Done => "check", Act::Rail => "panel-left", Act::Panel => "panel-right", Act::Canvas => "shapes", Act::Inbox => "inbox",
        Act::Changes => "diff", Act::Terminal => "terminal", Act::Settings => "settings", _ => "search",
    }
}

pub fn install(cx: &mut App) { cx.on_action(|_: &Open, cx| crate::shortcuts::ask(cx, toggle)); }
pub fn toggle(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if leave(room, window, cx) { return; }
    room.body.chimes.play(bruh_system::chime::Chime::Search);
    let field = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Busca conversaciones, archivos o acciones")));
    cx.subscribe(&field, |room, field, e: &InputEvent, cx| if matches!(e, InputEvent::Change) {
        let query = field.read(cx).value().to_string();
        let all = rows(room, &query);
        if let Some(s) = &mut room.parts.palette.open { (s.rows, s.at, s.grouped) = (all, 0, query.trim().is_empty()); s.spot.jump(place(&s.rows, 0, s.grouped)); s.list.scroll_to_item(1); }
        cx.notify();
    }).detach();
    field.update(cx, |f, cx| f.focus(window, cx));
    room.parts.palette.open = Some(Sheet { spot: Moving::new(HEAD), rows: rows(room, ""), grouped: true, field, at: 0, list: ScrollHandle::new() });
    cx.notify();
}
/// `true` when there was something to put away. The keyboard goes back to where one writes.
pub fn leave(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if room.parts.palette.open.take().is_none() { return false; }
    // What was read to find is only kept while looking.
    if !room.parts.sides.searching { room.found.get_mut().clear(); }
    room.fields.text.clone().update(cx, |f, cx| f.focus(window, cx));
    cx.notify();
    true
}
fn take(room: &mut Room, at: usize, window: &mut Window, cx: &mut Context<Room>) {
    let Some(row) = room.parts.palette.open.as_ref().and_then(|s| s.rows.get(at)).cloned() else { return };
    leave(room, window, cx);
    match row.go {
        Go::Chat(id) => { if room.side == Some(crate::room::Side::Settings) { room.side = None; } room.show(Some(id), window, cx) }
        Go::Do(act) => if let Some(action) = act.action() { window.dispatch_action(action, cx) },
        Go::Wrap => crate::cards::code::turn_wrap(room, cx),
        Go::Page(page) => room.configure(Some(page), window, cx),
        Go::Part(page, name) => room.configure_setting(name, page, window, cx),
        Go::Project(path) => { room.show(None, window, cx); crate::typing::additions::set_project(room, Some(path), window, cx) }
        Go::File(path) => crate::outputs::open_at(room, path, Default::default(), cx),
        Go::Archived => { if room.side == Some(crate::room::Side::Settings) { room.side = None; } crate::stage::open(room, crate::stage::Page::Archived, window, cx) }
        Go::Automations => { if room.side == Some(crate::room::Side::Settings) { room.side = None; } crate::stage::open(room, crate::stage::Page::Automations, window, cx) }
        Go::Pulls => { if room.side == Some(crate::room::Side::Settings) { room.side = None; } crate::stage::open(room, crate::stage::Page::Pulls, window, cx) }
        Go::Usage => { if room.side == Some(crate::room::Side::Settings) { room.side = None; } crate::stage::open(room, crate::stage::Page::Usage, window, cx) }
        Go::ArchiveCurrent => { if let Some(id) = room.chat.clone() { room.archive_chat(&id, false, window, cx); } }
    }
    cx.notify();
}
fn step(room: &mut Room, back: bool, cx: &mut Context<Room>) {
    let Some(s) = room.parts.palette.open.as_mut().filter(|s| !s.rows.is_empty()) else { return };
    s.at = (s.at + if back { s.rows.len() - 1 } else { 1 }) % s.rows.len();
    // The light is the first thing in the list.
    s.list.scroll_to_item(s.at + 1);
    cx.notify();
}

pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    let s = room.parts.palette.open.as_mut()?;
    let goal = place(&s.rows, s.at, s.grouped);
    if cx.reduce_motion() { s.spot.jump(goal) } else { s.spot.to(goal, glide()) }
    if s.spot.moving() { window.request_animation_frame(); }
    let (spot, at, field) = (s.spot.value(), s.at, s.field.clone());
    let rows_snapshot = s.rows.clone();
    let empty = rows_snapshot.is_empty();
    let heads: Vec<Option<&str>> = (0..rows_snapshot.len()).map(|i| heading(&rows_snapshot, i).filter(|_| s.grouped)).collect();
    let scroll = s.list.clone();
    // Resolve live status and matrix shape for each conversation row so active threads show their monochrome state matrix.
    let statuses: Vec<Option<(Status, crate::speech::matrix::Shape)>> = rows_snapshot.iter().map(|r| match &r.go {
        Go::Chat(id) => Some(room.desk.read(|st| {
            let status = room.parts.sides.fake.get(id).cloned().unwrap_or_else(|| st.status(id));
            let shape = if status == Status::Working { crate::speech::matrix::Shape::from_chat(st, id) } else { crate::speech::matrix::Shape::Thinking };
            (status, shape)
        })),
        _ => None,
    }).collect();
    let lines: Vec<AnyElement> = rows_snapshot.into_iter().enumerate().map(|(i, r)| {
        let state = statuses[i].clone();
        let status = state.as_ref().map(|(st, _)| st.clone());
        let leading: AnyElement = match (&r.go, &state) {
            (Go::Chat(id), Some((st, shape))) if *st != Status::Idle => crate::sides::state_mark_shape(&format!("palette-{id}"), st, *shape, cx),
            _ => glyph(r.icon, 16.0, if i == at { l.ink } else { l.soft }).into_any_element(),
        };
        let (trailing, trailing_color) = if !r.keys.is_empty() {
            (r.keys, l.soft)
        } else if status == Some(Status::Working) {
            let label = match r.note.split_once(" · ") {
                Some((place, _)) if !place.is_empty() => tf!("{place} · en curso", place = place),
                _ => t!("En curso").into(),
            };
            (label, l.good)
        } else if status == Some(Status::Waiting) {
            let label = match r.note.split_once(" · ") {
                Some((place, _)) if !place.is_empty() => tf!("{place} · espera", place = place),
                _ => t!("Espera respuesta").into(),
            };
            (label, l.ink)
        } else {
            (r.note, l.soft)
        };
        let row = crate::feel::stir(("palette", i), div().id(("palette", i)).h(px(TALL)).px(px(10.0)).flex().flex_none().items_center().gap(px(10.0)).cursor_pointer()
            .child(div().w(px(18.0)).flex_none().flex().justify_center().items_center().child(leading))
            .child(div().flex_1().min_w_0().truncate().text_size(text::BODY).child(r.words))
            .child(div().flex_none().max_w(px(190.0)).truncate().text_size(text::NOTE).text_color(trailing_color).child(trailing))
            .on_mouse_move(cx.listener(move |room, _, _, cx| if let Some(s) = room.parts.palette.open.as_mut().filter(|s| s.at != i) { s.at = i; cx.notify(); }))
            .on_click(cx.listener(move |room, _, window, cx| take(room, i, window, cx))));
        div().flex().flex_none().flex_col()
            .children(heads[i].map(|words| div().h(px(HEAD)).flex_none().px(px(10.0)).pb(px(4.0)).flex().items_end().text_size(text::SMALL).line_height(px(14.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(words)))
            .child(row).into_any_element()
    }).collect();
    let list = div().id("palette-list").w_full().max_h(px(TALL * 9.5)).overflow_y_scroll().track_scroll(&scroll).relative()
        .when(!empty, |d| d.child(div().absolute().left_0().w_full().top(px(spot)).h(px(TALL)).rounded(corner::ROW).bg(l.ink.opacity(0.09))))
        .children(lines);
    // The row that does not fit whole fades, instead of being cut.
    let list = crate::frost::fade_edges(list, move |_| {
        let at = f32::from(-scroll.offset().y);
        (px(if at > 2.0 { 16.0 } else { 0.0 }), px(if f32::from(scroll.max_offset().y) - at > 2.0 { 28.0 } else { 0.0 }))
    });
    let card = sheet(&l).w_full().max_w(px(560.0)).occlude()
        .child(SearchField::new(&field, cx).sign(18.0).words(12.25).h(px(36.0)).gap(px(10.0)).bg(transparent_black()))
        .child(div().h(px(1.0)).mx(px(-8.0)).bg(l.ink.opacity(0.08)))
        .child(if empty { div().h(px(TALL * 2.0)).flex().items_center().justify_center().text_size(text::BODY).text_color(l.soft).child(t!("Nada con ese nombre")).into_any_element() } else { list.into_any_element() })
        // Before the field, which has its own use for the arrows and Enter.
        .capture_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| {
            match e.keystroke.key.as_str() {
                "down" => step(room, false, cx), "up" => step(room, true, cx), "tab" => step(room, e.keystroke.modifiers.shift, cx),
                "enter" => { let at = room.parts.palette.open.as_ref().map_or(0, |s| s.at); take(room, at, window, cx) }
                "escape" => { leave(room, window, cx); }
                _ => return,
            }
            cx.stop_propagation();
        }));
    let high = f32::from(window.viewport_size().height);
    Some(Dialog::new("palette", card, cx).top(px((high * 0.14).min(120.0))).dim(0.0).on_leave(cx.listener(|room, _, window, cx| { leave(room, window, cx); })).into_any_element())
}

/// `palette` opens it and `palette texto` looks for that.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "palette" { return false; }
    if room.parts.palette.open.is_none() { toggle(room, window, cx); }
    if rest == "take" { take(room, 0, window, cx); return true; }
    if !rest.is_empty() {
        let all = rows(room, rest);
        if let Some(s) = &mut room.parts.palette.open { s.rows = all; s.at = 0; s.grouped = false; s.field.clone().update(cx, |f, cx| f.set_value(rest.to_owned(), window, cx)); }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{Act, Go, HEAD, Row, TALL, found, heading, place, rank};
    fn row(id: &str, words: &str) -> Row { Row { go: Go::Chat(id.into()), icon: "", words: words.into(), note: String::new(), keys: String::new() } }
    #[test]
    fn what_begins_so_goes_before_what_has_it_inside() {
        assert_eq!((rank("ter", "Terminal"), rank("ter", "Abrir Términal"), rank("min", "Terminal"), rank("zzz", "Terminal")), (Some(0), Some(1), Some(2), None));
    }
    #[test]
    fn what_only_says_it_goes_last_and_nothing_comes_twice() {
        let named = vec![row("a", "Mi paisaje"), row("b", "Paisajes"), row("c", "Otra")];
        let said = vec![row("a", "Mi paisaje"), row("c", "Otra")];
        assert_eq!(found("pais", named, said).iter().map(|r| match &r.go { Go::Chat(id) => id.as_str(), _ => "" }).collect::<String>(), "bac");
    }
    #[test]
    fn each_group_says_its_name_once_and_moves_what_is_under_it() {
        let act = Row { go: Go::Do(Act::New), icon: "", words: String::new(), note: String::new(), keys: String::new() };
        let all = vec![row("a", "Una"), row("b", "Otra"), act.clone(), act.clone()];
        assert_eq!((0..4).map(|i| heading(&all, i).is_some()).collect::<Vec<_>>(), [true, false, true, false]);
        assert_eq!((place(&all, 1, true), place(&all, 3, true), place(&all, 3, false)), (TALL + HEAD, 3.0 * TALL + 2.0 * HEAD, 3.0 * TALL));
        // With no conversations yet there is only one.
        assert_eq!(place(&[act], 0, true), HEAD);
    }
}
