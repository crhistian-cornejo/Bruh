//! `⌘ K`: one field for everything. What is written finds agents, conversations by their name or by what was said in them, pull
//! requests, automations, files of the project, pages of the settings and what Bruh can do. The arrows at the sides go through its
//! pages; with nothing written, what is at hand.
mod rows;

use crate::{crew::mention::Files, feel::{Moving, glide}, look::*, room::{Room, divide::Edge, settings::automations}};
use bruh_core::desk::Status;
use bruh_figure::Mood;
use bruh_ui::components::fading;
use gpui::{prelude::*, *};
use gpui_component::{Sizable as _, input::{Input, InputEvent, InputState}};
use rows::{Go, Here, Row, Tab, heading};

actions!(palette, [Open]);

const WIDE: f32 = 720.0;
/// How tall each row is, the line over each group, the field, the pages and the foot.
const TALL: f32 = 40.0;
const HEAD: f32 = 32.0;
const FIELD: f32 = 46.0;
const TABS: f32 = 46.0;
const FOOT: f32 = 41.0;
/// The list keeps its height whatever is found: the card does not jump from a page to another.
const LIST: f32 = 390.0;
/// Narrower, the foot only says how to open and how to close.
const TIGHT: f32 = 600.0;

#[derive(Default)]
pub struct State { open: Option<Sheet> }
impl State {
    pub fn shown(&self) -> bool { self.open.is_some() }
    fn files(&mut self) -> Option<&mut Files> { self.open.as_mut().map(|s| &mut s.files) }
}
struct Sheet { field: Entity<InputState>, rows: Vec<Row>, tab: Tab, /** Nothing is written, and the groups say their names. What is found goes by how well it answers. */ grouped: bool, at: usize, spot: Moving, list: ScrollHandle, tabs: ScrollHandle,
    files: Files, /** What had come of files and pull requests when its rows were made: they are read apart and arrive later. */ had: (usize, usize) }

/// How far down the list the row at `at` starts.
fn place(rows: &[Row], at: usize, grouped: bool) -> f32 {
    let heads = if grouped { (0..=at).filter(|i| heading(rows, *i).is_some()).count() } else { 0 };
    at as f32 * TALL + heads as f32 * HEAD
}

pub fn install(cx: &mut App) { cx.on_action(|_: &Open, cx| crate::shortcuts::ask(cx, toggle)); }
pub fn toggle(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if leave(room, window, cx) { return; }
    room.body.chimes.play(bruh_system::chime::Chime::Search);
    let field = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Busca hilos, acciones, ajustes…")));
    cx.subscribe(&field, |room, _, e: &InputEvent, cx| if matches!(e, InputEvent::Change) { look(room, true, cx); }).detach();
    field.update(cx, |f, cx| f.focus(window, cx));
    room.parts.palette.open = Some(Sheet { spot: Moving::new(HEAD), rows: vec![], tab: Tab::All, grouped: true, field, at: 0, list: ScrollHandle::new(), tabs: ScrollHandle::new(), files: Files::default(), had: (0, 0) });
    look(room, true, cx);
}
/// Its rows, made again. `first` lights the one at the top; without it the light stays where it was.
fn look(room: &mut Room, first: bool, cx: &mut Context<Room>) {
    let Some(s) = &room.parts.palette.open else { return };
    let (query, tab) = (s.field.read(cx).value().to_string(), s.tab);
    let all = rows::rows(room, &query, tab, cx);
    let had = had(room, cx);
    let Some(s) = &mut room.parts.palette.open else { return };
    (s.rows, s.grouped, s.had) = (all, query.trim().is_empty(), had);
    if first { s.at = 0; s.spot.jump(place(&s.rows, 0, s.grouped)); s.list.scroll_to_item(1); } else { s.at = s.at.min(s.rows.len().saturating_sub(1)); }
    cx.notify();
}
fn had(room: &mut Room, cx: &mut Context<Room>) -> (usize, usize) {
    let wanted = room.parts.palette.open.as_ref().is_some_and(|s| s.tab == Tab::Pulls || s.tab == Tab::All && !s.grouped);
    (room.parts.palette.files().map_or(0, |f| f.turn), if wanted { crate::pulls::open_previews(room, cx).len() } else { 0 })
}
fn turn(room: &mut Room, tab: Tab, cx: &mut Context<Room>) {
    let Some(s) = room.parts.palette.open.as_mut().filter(|s| s.tab != tab) else { return };
    s.tab = tab;
    // Where they do not all fit, they go along with the chosen one.
    let along = Tab::ALL.iter().position(|t| *t == tab).unwrap_or(0) as f32 / (Tab::ALL.len() - 1) as f32;
    s.tabs.set_offset(point(-s.tabs.max_offset().x * along, px(0.0)));
    look(room, true, cx);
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
/// A new conversation that begins with what was written here.
fn begin(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let words = room.parts.palette.open.as_ref().map(|s| s.field.read(cx).value().trim().to_owned()).unwrap_or_default();
    leave(room, window, cx);
    uncover(room);
    room.show(None, window, cx);
    if !words.is_empty() { room.fields.text.update(cx, |f, cx| f.set_value(words, window, cx)); }
}
/// The settings cover the window, and what is asked for would stay behind them.
fn uncover(room: &mut Room) { if room.side == Some(crate::room::Side::Settings) { room.side = None; } }
/// `beside` leaves what is in front where it is, and opens the conversation next to it.
fn take(room: &mut Room, at: usize, beside: bool, window: &mut Window, cx: &mut Context<Room>) {
    use crate::stage::{self, Page};
    let Some(row) = room.parts.palette.open.as_ref().and_then(|s| s.rows.get(at)).cloned() else { return };
    leave(room, window, cx);
    if !matches!(row.go, Go::Page(_) | Go::Part(..) | Go::Do(_) | Go::Wrap) { uncover(room); }
    match row.go {
        Go::Agent(id) => crate::crew::open(room, id, window, cx),
        Go::Chat(id) => if beside && splits(room, &id) { room.divide(Some(&id), Edge::Right, cx) } else { room.show(Some(id), window, cx) },
        Go::Kept(id) => crate::archive::unarchive_chat(room, &id, true, window, cx),
        Go::This(here) => if let Some(id) = room.chat.clone() { this(room, here, &id, window, cx) },
        Go::Do(act) => if let Some(action) = act.action() { window.dispatch_action(action, cx) },
        Go::Wrap => crate::cards::code::turn_wrap(room, cx),
        Go::Page(page) => room.configure(Some(page), window, cx),
        Go::Part(page, name) => room.configure_setting(name, page, window, cx),
        Go::Project(path) => { room.show(None, window, cx); crate::typing::additions::set_project(room, Some(path), window, cx) }
        Go::File(path) => crate::outputs::open_at(room, path, Default::default(), cx),
        Go::Pull(repo, number) => crate::pulls::links::visit(room, repo, number, window, cx),
        Go::Routine(id) => { automations::page::visit(room, window, cx); let one = room.desk.found_routine(&id); room.open_form(one, window, cx); }
        Go::NewRoutine => { automations::page::visit(room, window, cx); room.open_form(None, window, cx); }
        Go::Archived => stage::open(room, Page::Archived, window, cx),
        Go::Automations => stage::open(room, Page::Automations, window, cx),
        Go::Pulls => stage::open(room, Page::Pulls, window, cx),
        Go::Usage => stage::open(room, Page::Usage, window, cx),
    }
    cx.notify();
}
fn this(room: &mut Room, here: Here, id: &str, window: &mut Window, cx: &mut Context<Room>) {
    match here {
        Here::Pin => room.pin(id, cx),
        // Where its name is in sight for sure: over the conversation.
        Here::Rename => { room.rename_start(id, window, cx); room.parts.sides.heading = true; }
        Here::Link => crate::shortcuts::copy(format!("bruh://thread/{id}"), cx),
        Here::News => if room.desk.read(|s| s.chat(id).is_some_and(|c| c.news)) || room.parts.sides.unread.as_deref() == Some(id) { room.parts.sides.unread = None; room.desk.seen(id); }
            else { room.parts.sides.unread = Some(id.into()); room.desk.edit(id, |c| c.news = true); },
        Here::Title => crate::life::name_again(room, id, cx),
        Here::Settle => { let done = room.entries("").iter().any(|e| e.id == id && e.done.is_some()); room.settle(id, !done, cx) }
        Here::Archive => { room.archive_chat(id, false, window, cx); }
    }
}
/// Whether that conversation can go beside what is in front.
fn splits(room: &Room, id: &str) -> bool { room.parts.stage.roomy() && room.parts.stage.view() == crate::stage::View::Chat && room.chat.as_deref().is_some_and(|c| c != id) }
fn step(room: &mut Room, back: bool, cx: &mut Context<Room>) {
    let Some(s) = room.parts.palette.open.as_mut().filter(|s| !s.rows.is_empty()) else { return };
    s.at = (s.at + if back { s.rows.len() - 1 } else { 1 }) % s.rows.len();
    // The light is the first thing in the list.
    s.list.scroll_to_item(s.at + 1);
    cx.notify();
}

/// A key as the foot shows it.
fn cap(words: impl Into<SharedString>, l: &Look) -> Div {
    div().h(px(18.0)).min_w(px(20.0)).px(px(5.0)).flex().flex_none().items_center().justify_center().rounded(px(5.0)).bg(l.ink.opacity(0.07)).text_size(text::SMALL).line_height(px(14.0)).text_color(l.soft).child(words.into())
}
fn hint(keys: &[&'static str], words: &'static str, l: &Look) -> Div {
    div().flex().flex_none().items_center().gap(px(6.0)).child(div().flex().gap(px(3.0)).children(keys.iter().map(|k| cap(*k, l)))).child(div().whitespace_nowrap().text_size(text::NOTE).text_color(l.soft).child(words))
}
/// One row: its picture, its name with what there is to say of it beside, and when it was.
fn line(room: &mut Room, i: usize, r: &Row, lit: bool, window: &mut Window, cx: &mut Context<Room>) -> Stateful<Div> {
    let l = Look::of(cx);
    // A conversation at work says it beside its name, as in the bar.
    let state = if let Go::Chat(id) = &r.go { Some(room.desk.read(|st| {
        let status = room.parts.sides.fake.get(id).cloned().unwrap_or_else(|| st.status(id));
        let shape = if status == Status::Working { crate::speech::matrix::Shape::from_chat(st, id) } else { crate::speech::matrix::Shape::Thinking };
        (status, shape)
    })).filter(|s| s.0 != Status::Idle) } else { None };
    let picture: AnyElement = match r.tone { Some(tone) => crate::crew::face(room, tone, Mood::Calm, 22.0, None, window, cx), None => glyph(r.icon, 16.0, if lit { l.ink } else { l.soft }).into_any_element() };
    div().id(("palette", i)).aria_label(r.words.clone()).h(px(TALL)).px(px(10.0)).flex().flex_none().items_center().gap(px(10.0)).cursor_pointer()
        .child(div().w(px(22.0)).flex_none().flex().justify_center().items_center().child(picture))
        .child(div().flex_1().min_w_0().flex().items_center().gap(px(8.0)).overflow_hidden()
            .child(div().flex_shrink_0().max_w_full().min_w_0().overflow_hidden().text_size(text::BODY).line_height(px(18.0)).child(fading(r.words.clone())))
            .children(state.map(|(st, shape)| div().flex_none().child(crate::sides::state_mark_shape(&format!("palette-{i}"), &st, shape, cx))))
            .when(!r.note.is_empty(), |d| d.child(div().flex_1().min_w_0().overflow_hidden().text_size(text::BODY).line_height(px(18.0)).text_color(l.soft).child(fading(r.note.clone())))))
        .when(!r.end.is_empty(), |d| d.child(div().flex_none().text_size(text::NOTE).text_color(l.soft).child(r.end.clone())))
}

pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let was = room.parts.palette.open.as_ref()?.had;
    if had(room, cx) != was { look(room, false, cx); }
    let l = Look::of(cx);
    let s = room.parts.palette.open.as_mut()?;
    let goal = place(&s.rows, s.at, s.grouped);
    if cx.reduce_motion() { s.spot.jump(goal) } else { s.spot.to(goal, glide()) }
    if s.spot.moving() { window.request_animation_frame(); }
    let (spot, at, tab, field, scroll, pages, all) = (s.spot.value(), s.at, s.tab, s.field.clone(), s.list.clone(), s.tabs.clone(), s.rows.clone());
    let heads: Vec<Option<&str>> = (0..all.len()).map(|i| heading(&all, i).filter(|_| s.grouped)).collect();
    let empty = all.is_empty();
    let (wide, high) = (f32::from(window.viewport_size().width) - 40.0, f32::from(window.viewport_size().height));
    let (tight, top) = (wide < TIGHT, (high * 0.12).min(110.0));
    let tall = LIST.min(high - top - FIELD - TABS - FOOT - 24.0).max(TALL * 2.0);
    let lines: Vec<AnyElement> = all.iter().enumerate().map(|(i, r)| {
        let row = line(room, i, r, i == at, window, cx)
            .on_mouse_move(cx.listener(move |room, _, _, cx| if let Some(s) = room.parts.palette.open.as_mut().filter(|s| s.at != i) { s.at = i; cx.notify(); }))
            .on_click(cx.listener(move |room, e: &ClickEvent, window, cx| { let beside = e.modifiers().secondary(cx); take(room, i, beside, window, cx) }));
        div().flex().flex_none().flex_col()
            .children(heads[i].map(|words| div().h(px(HEAD)).flex_none().px(px(10.0)).pb(px(6.0)).flex().items_end().text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(words)))
            .child(crate::feel::stir(("palette", i), row)).into_any_element()
    }).collect();
    let list = div().id("palette-list").w_full().h(px(tall)).px(px(6.0)).overflow_y_scroll().track_scroll(&scroll).relative()
        .when(!empty, |d| d.child(div().absolute().left(px(6.0)).right(px(6.0)).top(px(spot)).h(px(TALL)).rounded(corner::ROW).bg(l.ink.opacity(0.055))))
        .children(lines);
    // The row that does not fit whole fades, instead of being cut.
    let list = crate::frost::fade_edges(list, move |_| {
        let at = f32::from(-scroll.offset().y);
        (px(if at > 2.0 { 16.0 } else { 0.0 }), px(if f32::from(scroll.max_offset().y) - at > 2.0 { 28.0 } else { 0.0 }))
    });
    let rule = || div().h(px(1.0)).flex_none().bg(l.ink.opacity(0.08));
    let begins = crate::feel::stir("palette-new", div().id("palette-new").aria_label(t!("Hilo nuevo")).flex_none().h(px(28.0)).px(px(6.0)).mr(px(-6.0)).flex().items_center().gap(px(7.0)).rounded(crate::look::corner::ROW).cursor_pointer().hover(|s| s.bg(l.ink.opacity(0.05)))
        .child(div().text_size(text::BODY).text_color(l.soft).child(t!("Hilo nuevo"))).child(cap("⇥", &l)).on_click(cx.listener(|room, _, window, cx| begin(room, window, cx))));
    let search = div().h(px(FIELD)).flex_none().px(px(16.0)).flex().items_center().gap(px(10.0))
        .child(div().flex_1().min_w_0().text_size(px(15.0)).child(Input::new(&field).xsmall().appearance(false).bordered(false).px_0().text_size(px(15.0)).aria_label(t!("Buscar en todo")))).child(begins);
    let tabs = div().id("palette-tabs").h(px(TABS)).flex_none().px(px(6.0)).flex().items_center().overflow_x_scroll().track_scroll(&pages)
        .child(Choices::new(Tab::ALL.iter().map(|t| (SharedString::from(format!("palette-tab-{t:?}")), t.title().into(), *t == tab)).collect()).manner(Manner::Patched).air(10.0)
            .on_change(cx.listener(|room, i: &usize, _, cx| turn(room, Tab::ALL[*i], cx))));
    let apart = matches!(all.get(at).map(|r| &r.go), Some(Go::Chat(id)) if splits(room, id));
    let mac = cfg!(target_os = "macos");
    let foot = div().h(px(FOOT)).flex_none().pl(px(16.0)).pr(px(14.0)).flex().items_center().gap(px(16.0)).child(crate::room::bruh_face(18.0)).child(div().flex_1())
        .when(apart && !tight, |d| d.child(hint(if mac { &["⌘ ↩"] } else { &["Ctrl ↩"] }, t!("Abrir al lado"), &l)))
        .child(hint(&["↩"], t!("Abrir"), &l)).when(!tight, |d| d.child(hint(&["←", "→"], t!("Categoría"), &l))).child(hint(&["esc"], t!("Cerrar"), &l));
    let none = match tab { Tab::Pulls => t!("No hay pull requests abiertas"), Tab::Agents => t!("No hay agentes con ese nombre"), _ => t!("Nada con ese nombre") };
    // Solid and not of glass: what is behind is darkened, and it would darken the card too.
    let card = div().w_full().max_w(px(WIDE)).flex().flex_col().rounded(px(15.0)).border_1().border_color(l.ink.opacity(0.10)).bg(ground(&l)).shadow(vec![shadow(0.28, 24.0, 10.0)]).text_color(l.ink).occlude()
        .child(search).child(rule()).child(tabs)
        .child(div().h(px(tall)).flex_none().child(if empty { div().size_full().flex().items_center().justify_center().text_size(text::BODY).text_color(l.soft).child(none).into_any_element() } else { list.into_any_element() }))
        .child(rule()).child(foot)
        // Before the field, which has its own use for the arrows and Enter.
        .capture_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| {
            let m = e.keystroke.modifiers;
            match e.keystroke.key.as_str() {
                "down" => step(room, false, cx), "up" => step(room, true, cx),
                // With a key held they still go through the words of the field.
                "left" | "right" if !m.modified() => if let Some(s) = &room.parts.palette.open { let to = s.tab.next(e.keystroke.key == "left"); turn(room, to, cx) },
                "tab" if m.shift => step(room, true, cx),
                "tab" => begin(room, window, cx),
                "enter" => { let at = room.parts.palette.open.as_ref().map_or(0, |s| s.at); let beside = m.secondary(cx); take(room, at, beside, window, cx) }
                "escape" => { leave(room, window, cx); }
                _ => return,
            }
            cx.stop_propagation();
        }));
    Some(Dialog::new("palette", card, cx).top(px(top)).dim(if l.paper.l < 0.5 { 0.42 } else { 0.24 }).on_leave(cx.listener(|room, _, window, cx| { leave(room, window, cx); })).into_any_element())
}

/// `palette` opens it, `palette texto` looks for that and `palette tab 3` turns to a page.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "palette" { return false; }
    if room.parts.palette.open.is_none() { toggle(room, window, cx); }
    if rest == "take" { take(room, 0, false, window, cx); return true; }
    if let Some(n) = rest.strip_prefix("tab ") { turn(room, Tab::ALL[n.parse::<usize>().unwrap_or(0) % Tab::ALL.len()], cx); return true; }
    if !rest.is_empty() && let Some(s) = &room.parts.palette.open { s.field.clone().update(cx, |f, cx| f.set_value(rest.to_owned(), window, cx)); look(room, true, cx); }
    true
}

#[cfg(test)]
mod tests {
    use super::{Go, HEAD, TALL, place, rows::{Group, Row}};
    #[test]
    fn a_group_moves_what_is_under_it() {
        let chat = |id: &str| Row::new(Group::Threads, Go::Chat(id.into()), "", "");
        let all = vec![chat("a"), chat("b"), Row::new(Group::Actions, Go::Usage, "", ""), Row::new(Group::Actions, Go::Pulls, "", "")];
        assert_eq!((place(&all, 1, true), place(&all, 3, true), place(&all, 3, false)), (TALL + HEAD, 3.0 * TALL + 2.0 * HEAD, 3.0 * TALL));
    }
}
