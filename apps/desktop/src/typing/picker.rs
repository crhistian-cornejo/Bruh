//! The model that answers, in sight beside the send button, and the card it opens: a rail with the logo of each family, its
//! models beside it and the effort below; comparing, several can be chosen, as in the canvas. From `ModelMenu.swift` and
//! `ModelPicker.swift`.
use crate::speech::tip::Named as _;
use super::{catalog, controls, effort, favourites, menu, pareto, since};
use crate::feel::{Moving, glide, tap};
use crate::look::{Look, icon};
use crate::room::Room;
use bruh_core::model::{Client, Engine};
use super::catalog::ModelOption;
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};
use gpui_component::input::Input;
use std::{cell::Cell, f32::consts::PI, rc::Rc, time::Instant};

pub const WIDE: f32 = 320.0;
/// The row of buttons of the field, that the menu never covers.
const FOOT: f32 = 42.0;
/// The accent of the system, which Swift uses for words that act.
const ACCENT: u32 = 0x0A84FF;

/// Beside the figure the chat is small: only what is needed to choose. The index and its chart are for the big chat.
pub fn roomy(room: &Room) -> bool { f32::from(field_at(room).size.width) > 520.0 }
/// The field it stands over.
fn field_at(room: &Room) -> Bounds<Pixels> { if on_board(room) { room.parts.canvas.ui.box_at.get() } else { room.parts.typing.composer_at.get() } }
/// A family whose plan is used up.
fn spent(room: &Room, client: Client) -> bool { room.desk.read(|s| s.plans.get(&client).is_some_and(|p| p.windows.iter().any(|w| w.1 >= 1.0))) }
/// The same for one model. What Antigravity lends from Anthropic has a limit of its own («Semana · Otros»), so it may go on
/// when Gemini is used up, and stop while Gemini still has room.
fn spent_model(room: &Room, client: Client, model: &str) -> bool {
    if !bruh_core::catalog::lent(client, model) { return spent(room, client); }
    crate::usage::reported(client).and_then(|c| room.parts.usage.data.plans.get(&c)).is_some_and(|p| p.quotas.iter().any(|q| q.scoped && q.name.ends_with("· Otros") && q.current() && q.used >= 100.0))
}

/// The card while it is open, or going.
pub struct Picker {
    pub opened: Instant,
    leaving: Option<(Instant, f32, f32)>,
    shown: Client,
    /// The ones kept at hand are shown, and not a family.
    kept: bool,
    pub hot: Option<String>,
    /// The mark beside the family shown, which travels from one to the next.
    marker: Moving,
    tall: Rc<Cell<f32>>,
    /// The families scroll when there are more than fit with room to breathe.
    rail: ScrollHandle,
    /// The family to bring into sight, once.
    reach: Rc<Cell<Option<usize>>>,
    /// The conversation it was opened in and who answered there, to know on closing whether that changed.
    before: Option<(String, Engine)>,
    /// Opened from the box of the canvas: what is chosen, one or several, draws there.
    board: bool,
    _keys: Subscription,
}

/// Goes to a family, and brings it into sight in the rail.
fn show(room: &mut Room, client: Client) {
    let at = seat(room, Some(client));
    if let Some(p) = room.parts.typing.picker.as_mut() { (p.shown, p.kept) = (client, false); p.reach.set(Some(at)); }
}
/// The group of those kept at hand, at the head of the rail. It is there once there is one.
fn show_kept(room: &mut Room) { if let Some(p) = room.parts.typing.picker.as_mut() { p.kept = true; p.reach.set(Some(0)); } }
/// Whoever answers, or all those that are compared.
pub fn selected(room: &Room) -> Vec<Engine> {
    if room.comparing && room.chat.is_none() { return room.compare.clone(); }
    vec![room.of(|c| c.engine.clone()).unwrap_or_else(|| room.new.engine.clone())]
}
fn on_board(room: &Room) -> bool { room.parts.typing.picker.as_ref().is_some_and(|p| p.board) }
/// Those who draw in the canvas.
fn drawing(room: &Room) -> Vec<Engine> { room.parts.canvas.studio.as_ref().map(|s| s.engines.clone()).unwrap_or_default() }
/// Those marked in the card.
fn marked(room: &Room) -> Vec<Engine> { if on_board(room) { drawing(room) } else { selected(room) } }
fn several(room: &Room) -> bool { on_board(room) || room.comparing && room.chat.is_none() }
/// The list the card changes when several can be chosen.
fn engines(room: &mut Room) -> &mut Vec<Engine> {
    if on_board(room) && room.parts.canvas.studio.is_some() { return &mut room.parts.canvas.studio.as_mut().unwrap().engines; }
    &mut room.compare
}

pub fn is_open(room: &Room) -> bool { room.parts.typing.picker.as_ref().is_some_and(|p| p.leaving.is_none()) }
#[cfg(feature = "puppet")]
pub fn toggle(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) { toggle_for(room, false, window, cx) }
/// The one of the chat, or the one of the canvas (`board`).
pub fn toggle_for(room: &mut Room, board: bool, window: &mut Window, cx: &mut Context<Room>) { if is_open(room) { close(room, cx) } else { open(room, board, window, cx) } }
fn open(room: &mut Room, board: bool, window: &mut Window, cx: &mut Context<Room>) {
    menu::close(cx);
    room.body.perplexity.refresh(300.0);
    let shown = if board { drawing(room) } else { selected(room) }.first().map(|e| room.desk.expected(e).client).filter(|c| Client::PICKER.contains(c)).unwrap_or_default();
    // Who answers is one of those kept at hand: the picker opens there.
    let kept = { let now = if board { drawing(room) } else { selected(room) }; now.first().is_some_and(|e| favourites::has(room, e)) };
    let at = seat(room, (!kept).then_some(shown));
    let weak = cx.weak_entity();
    let keys = cx.intercept_keystrokes(move |event, window, cx| { let _ = weak.update(cx, |room, cx| if key(room, &event.keystroke, window, cx) { cx.stop_propagation(); }); });
    if let Some(q) = &room.parts.typing.query { q.clone().update(cx, |q, cx| q.set_value("", window, cx)); }
    room.parts.typing.picker = Some(Picker { opened: Instant::now(), leaving: None, shown, kept, hot: None, marker: Moving::new(at as f32), tall: Rc::default(), rail: ScrollHandle::new(), reach: Rc::new(Cell::new(Some(at))), before: room.chat.clone().filter(|_| !board).zip(room.of(|c| c.engine.clone())), board, _keys: keys });
    super::refresh_scores(room, shown, cx);
    cx.notify();
}
pub fn close(room: &mut Room, cx: &mut Context<Room>) {
    let reduced = cx.reduce_motion();
    if let Some(p) = room.parts.typing.picker.as_mut().filter(|p| p.leaving.is_none()) {
        let (size, seen) = menu::entrance(since(p.opened), reduced);
        p.leaving = Some((Instant::now(), size, seen));
        p.hot = None;
        // Its keys go back to the field at once.
        p._keys = Subscription::new(|| {});
        // Only now is the choice made: the effort is often chosen after the model. What the one before left with no answer goes on.
        if let Some((chat, was)) = p.before.take() { if room.desk.read(|s| s.chat(&chat).is_some_and(|c| c.engine != was)) { room.desk.carry_on(&chat); } }
        // Gone from sight, it goes for good.
        let gone = cx.background_executor().timer(std::time::Duration::from_millis(230));
        cx.spawn(async move |this, cx| { gone.await; let _ = this.update(cx, |room, cx| { if room.parts.typing.picker.as_ref().is_some_and(|p| p.leaving.is_some_and(|l| since(l.0) >= menu::OUT)) { room.parts.typing.picker = None; } cx.notify(); }); }).detach();
    }
    cx.notify();
}

/// The groups at the left: the ones kept at hand, if any, and each family.
fn rail(room: &Room) -> Vec<Option<Client>> {
    let kept = (!favourites::rows(room).is_empty()).then_some(None);
    kept.into_iter().chain(catalog::rail(&room.parts.clients.lists, &room.parts.clients.missing).into_iter().map(Some)).collect()
}
fn seat(room: &Room, of: Option<Client>) -> usize { rail(room).iter().position(|c| *c == of).unwrap_or(0) }
/// The group in sight. With the last one kept taken out, its family is back.
fn group(room: &Room) -> Option<Client> {
    let p = room.parts.typing.picker.as_ref();
    if p.is_some_and(|p| p.kept) && !favourites::rows(room).is_empty() { None } else { Some(p.map(|p| p.shown).unwrap_or_default()) }
}
/// The name of an engine's model, as the button and the rows say it.
fn named(room: &Room, e: &Engine) -> String { catalog::short(&e.model, e.client, &room.parts.clients.lists) }
/// A model to choose. One kept at hand brings its effort.
type Row = (Client, ModelOption, Option<String>);
/// What a row is called while the pointer is on it.
fn key_of((client, model, effort): &Row) -> String { format!("{}{}{}", client.program(), model.id, effort.as_ref().map(|e| format!("@{e}")).unwrap_or_default()) }
fn engine_of((client, model, effort): &Row, now: &Engine) -> Engine { match effort { Some(e) => Engine::new(*client, &model.id, e), None => catalog::choose(*client, model, now) } }
/// Whether that row is what this one says.
fn is_of((client, model, effort): &Row, e: &Engine, lists: &catalog::Lists) -> bool { catalog::chosen(e, *client, model, lists) && effort.as_ref().is_none_or(|x| *x == catalog::effort(e)) }
/// The rows in sight: those of the group shown, or what the search finds in all.
fn rows(room: &Room, cx: &App) -> Vec<Row> {
    let query = room.parts.typing.query.as_ref().map(|q| q.read(cx).value().to_string()).unwrap_or_default();
    let (shown, lists) = (group(room), &room.parts.clients.lists);
    if shown.is_none() && query.trim().is_empty() { return favourites::rows(room); }
    catalog::offered(lists, &room.parts.clients.missing).into_iter().filter(|(client, model)| if query.trim().is_empty() { Some(*client) == shown } else { catalog::found(&query, *client, &catalog::short(&model.id, *client, lists)) }).map(|(c, m)| (c, m, None)).collect()
}
/// One alone: it answers from now on.
fn pick(room: &mut Room, row: &Row, window: &mut Window, cx: &mut Context<Room>) {
    let (client, kept) = (row.0, row.2.is_some());
    let chosen = marked(room).first().cloned().unwrap_or_default();
    let engine = engine_of(row, &chosen);
    if !on_board(room) && room.live() && (engine.client, engine.model.as_str()) != (chosen.client, chosen.model.as_str()) { room.parts.typing.after = room.chat.clone(); }
    if several(room) { *engines(room) = vec![engine]; cx.notify(); } else { room.set(cx, |e, _, _| *e = engine.clone()); }
    if kept { show_kept(room) } else { show(room, client) }
    if let Some(q) = &room.parts.typing.query { q.clone().update(cx, |q, cx| q.set_value("", window, cx)); }
    super::refresh_scores(room, client, cx);
    room.body.chimes.play(Chime::Pick);
}
/// Into the comparison or out of it: never fewer than one. The canvas has room for as many designs as are asked for.
fn flip(room: &mut Room, row: &Row, cx: &mut Context<Room>) {
    let now = marked(room);
    if let Some(at) = now.iter().position(|e| is_of(row, e, &room.parts.clients.lists)) { if now.len() < 2 { return; } engines(room).remove(at); }
    else if on_board(room) || now.len() < 4 {
        let effort = now.first().cloned().unwrap_or_default();
        engines(room).push(engine_of(row, &effort));
    }
    room.body.chimes.play(Chime::Pick);
    cx.notify();
}
fn key(room: &mut Room, stroke: &Keystroke, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if !is_open(room) || menu::is_open(cx) { return false; }
    let command = if cfg!(target_os = "macos") { stroke.modifiers.platform } else { stroke.modifiers.control };
    if stroke.key == "escape" { close(room, cx); return true; }
    if command { if let Some(n) = stroke.key.parse::<usize>().ok().filter(|n| *n > 0) { if let Some(row) = rows(room, cx).into_iter().nth(n - 1) { pick(room, &row, window, cx); return true; } } }
    false
}
/// Return in the search takes the first it found.
pub fn submit(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.typing.query.as_ref().is_none_or(|q| q.read(cx).value().trim().is_empty()) { return; }
    if let Some(row) = rows(room, cx).into_iter().next() { pick(room, &row, window, cx); }
}
fn set_effort(room: &mut Room, level: String, cx: &mut Context<Room>) {
    if several(room) { let lists = room.parts.clients.lists.clone(); for e in engines(room) { if catalog::levels(e, &lists).contains(&level) { e.effort = level.clone(); } } cx.notify(); }
    else { room.set(cx, |e, _, _| e.effort = level.clone()); }
}

/// Overlapping round logos for several models.
fn marks(engines: &[Engine], badge: f32, size: f32, l: &Look) -> Div {
    div().flex().flex_none().children(engines.iter().take(3).enumerate().map(|(i, e)| div().when(i > 0, |d| d.ml(px(-5.0))).size(px(badge)).rounded_full().bg(crate::look::ground(&l)).border(px(0.5)).border_color(l.ink.opacity(0.16)).flex().items_center().justify_center().child(controls::maker(e.client, &e.model, size))))
}

/// What the rest of the row of the composer takes: its edges, the five round buttons and the air between them; and what the
/// button of the model has besides its words.
pub const ROW: f32 = 16.0 + 5.0 * 28.0 + 7.0 * 5.0;
const CHROME: f32 = 52.0;
/// The least a family takes of the rail: its logo with air above and below.
const TAB: f32 = 32.0;
/// How wide the name may be and whether the effort goes beside it. The effort goes first and then the name is cut: what sends
/// never leaves the field.
fn share(room: f32, name: f32, level: f32) -> (f32, bool) {
    let most = room.max(0.0).min(150.0 + level);
    if level > 0.0 && name.min(150.0) + level <= most { (150.0, true) } else { (most.min(150.0), false) }
}
pub(crate) fn wide(text: &str, weight: FontWeight, window: &Window, cx: &App) -> f32 {
    let run = TextRun { len: text.len(), font: Font { weight, ..font(gpui_component::Theme::global(cx).font_family.clone()) }, color: black(), background_color: None, underline: None, strikethrough: None };
    f32::from(window.text_system().shape_line(text.to_owned().into(), px(12.0), &[run], None).width)
}

/// The button in the row of the composer, `field` wide. `taken` is what else the row has.
pub fn button(room: &mut Room, field: f32, taken: f32, window: &Window, cx: &mut Context<Room>) -> Stateful<Div> { button_for(room, false, field, taken, window, cx) }
/// The same in the box of the canvas (`board`), where it says and changes who draws.
pub fn button_for(room: &mut Room, board: bool, field: f32, taken: f32, window: &Window, cx: &mut Context<Room>) -> Stateful<Div> {
    let l = Look::of(cx);
    let after = !board && room.live() && room.parts.typing.after == room.chat;
    let chosen = if board { drawing(room) } else { selected(room) };
    let open = is_open(room);
    let turn = room.parts.typing.chevron(open, cx.reduce_motion());
    // It is open for the conversation it was opened in, and the button of the other half of a divided chat stays as it was.
    let aside = room.parts.typing.picker.as_ref().and_then(|p| p.before.as_ref()).is_some_and(|b| Some(&b.0) != room.chat.as_ref());
    let elsewhere = room.parts.typing.picker.as_ref().is_some_and(|p| p.board != board);
    let (open, turn) = if aside || elsewhere { (false, 0.0) } else { (open, turn) };
    let (marked, name, level) = if chosen.len() > 1 {
        (marks(&chosen, 16.0, 10.5, &l), tf!("{} modelos", chosen.len()), String::new())
    } else if board && chosen.is_empty() {
        (crate::speech::brand::logo(None, 14.0), t!("Elegir modelo").to_owned(), String::new())
    } else {
        let e = chosen.first().cloned().unwrap_or_default();
        let answers = room.desk.expected(&e);
        (controls::maker(answers.client, &answers.model, 14.0), named(room, &e), if catalog::effort(&e).is_empty() || e.model.is_empty() { String::new() } else { catalog::label(&catalog::effort(&e)).to_owned() })
    };
    let faded = SharedString::from(format!("name-{name}{level}"));
    let beside = if level.is_empty() { 0.0 } else { 5.0 + wide(&level, FontWeight::MEDIUM, window, cx) };
    let free = if field > 0.0 { field - ROW - CHROME - taken - if after { 62.0 } else { 0.0 } } else { 400.0 };
    let (most, whole) = share(free, wide(&name, FontWeight::MEDIUM, window, cx).ceil() + 1.0, beside);
    let words = div().flex().items_center().gap(px(5.0)).child(marked)
        // With no room for a few letters its logo says it.
        .when(most >= 34.0, |d| d.child(div().max_w(px(most)).truncate().child(name.clone())))
        .when(whole, |d| d.child(div().flex_none().text_color(l.soft).child(level.clone())))
        .with_animation(faded, Animation::new(std::time::Duration::from_millis(200)), |d, t| d.opacity(t));
    let face = tap("model-face", move |p, _, _| div().relative().h(px(28.0 * p.scale)).px(px(9.0)).flex().items_center().gap(px(5.0)).rounded(crate::look::corner::BUTTON).text_size(px(12.0 * p.scale)).font_weight(FontWeight::MEDIUM).text_color(l.ink)
        .when(open, |d| d.bg(l.ink.opacity(0.11))).child(words)
        .when(after, |d| d.child(div().flex_none().text_size(px(10.0)).text_color(l.soft).child(t!("al terminar"))))
        .child(controls::sym("chevron-down", 12.0 * p.scale, l.soft).rotate(radians(turn * PI)))
        .child(controls::glow(p, l.ink))).h(px(28.0));
    let several = if board && chosen.len() > 1 { chosen.iter().map(|e| named(room, e)).collect::<Vec<_>>().join(", ") } else { String::new() };
    // Its face already says what it is: a label over it would only hide the last line of what is being written.
    let tip: Option<SharedString> = if open { None } else if !several.is_empty() { Some(tf!("Comparando: {models}", models = several).into()) } else if board && !chosen.is_empty() { Some(tf!("{model} · Cambia o compara modelos", model = name).into()) } else { after.then(|| t!("La tarea en curso sigue con su modelo; este contesta lo siguiente").into()) };
    let weak = cx.weak_entity();
    let auto = chosen.first().is_none_or(Engine::automatic);
    // The card stands over the button of the one in front: the other half of a divided chat is only drawn.
    let at: Rc<Cell<Bounds<Pixels>>> = if board || room.parts.typing.drawn_aside { Rc::default() } else { room.parts.typing.model_at.clone() };
    let seen = at.clone();
    div().id("model").relative().flex().flex_none().child(face).child(canvas(move |b, _, _| seen.set(b), |_, _, _, _| {}).absolute().inset_0())
        .when_some(tip, |d, words| d.says(words, "")).aria_label(SharedString::from(tf!("Modelo: {name}", name = name)))
        .on_click(cx.listener(move |room, _, window, cx| toggle_for(room, board, window, cx)))
        // The other click gives the choice back to the client.
        .when(!board, |d| d.on_mouse_down(MouseButton::Right, move |_, window, cx| {
            let weak = weak.clone();
            let entry = menu::Entry::row(t!("Elegir el modelo automáticamente"), move |_, cx| { let _ = weak.update(cx, |room, cx| if !auto { room.set(cx, |e, _, _| *e = Engine::default()); if let Some(chat) = room.chat.clone() { room.desk.carry_on(&chat); } }); }).on(auto);
            menu::open(vec![entry], at.get(), false, window, cx);
        }))
}

/// What goes over the window while it is open.
pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let reduced = cx.reduce_motion();
    let p = room.parts.typing.picker.as_ref()?;
    let (s, seen) = match p.leaving { Some((at, size, seen)) => menu::exit(since(at), size, seen, reduced), None => menu::entrance(since(p.opened), reduced) };
    if p.leaving.is_some() && since(p.leaving.map(|l| l.0).unwrap_or(p.opened)) > menu::OUT { room.parts.typing.picker = None; return None; }
    let (leaving, moving) = (p.leaving.is_some(), p.leaving.is_some() || since(p.opened) < 0.6 || p.marker.moving());
    if moving { window.request_animation_frame(); }
    let view = window.viewport_size();
    let at = field_at(room);
    let board = on_board(room);
    // Right over its button: it covers the project and the field, and never the row of buttons.
    // The composer is measured inside its border; the menu lines up with the outside.
    let (right, bottom) = (f32::from(view.width - at.right()) - 1.0, f32::from(view.height - at.bottom()) - 1.0 + FOOT);
    // Under the field of a conversation the button is at the left: the card begins where it does.
    let button = room.parts.typing.model_at.get();
    let (right, bottom) = if !board && button.top() > at.bottom() { ((f32::from(view.width - button.left()) - WIDE).max(6.0), f32::from(view.height - button.top()) + 4.0) } else { (right, bottom) };
    let room_for = (f32::from(view.height) - bottom - 46.0).min(WIDE);
    // The box of a piece can be near the top, where the card does not fit over it: there it keeps its size and comes down over the box.
    let card = card(room, s, if board { room_for.max(250.0) } else { room_for }, cx);
    let tall = room.parts.typing.picker.as_ref()?.tall.clone();
    let seen_tall = tall.get();
    let bottom = if board && seen_tall > 0.0 { bottom.min(f32::from(view.height) - seen_tall - 8.0) } else { bottom };
    let chart = chart(room, right, bottom, seen_tall, view, cx);
    let seat = div().absolute().right(px(right)).bottom(px(bottom)).opacity(seen)
        .child(card.child(canvas(move |b, _, _| tall.set(f32::from(b.size.height)), |_, _, _, _| {}).absolute().inset_0()));
    Some(deferred(div().absolute().inset_0()
        // The click that closes it does nothing else.
        .when(!leaving, |d| d.child(div().id("picker-away").absolute().inset_0().occlude().on_any_mouse_down(cx.listener(|room, _, window, cx| { cx.stop_propagation(); window.prevent_default(); close(room, cx) }))))
        .child(seat).children(chart.map(|c| c.opacity(seen)))).with_priority(2).into_any_element())
}

/// Where the chart goes, from the right and the bottom of the window, and never over the menu: at its right, above it, at its left
/// or under the field. In a new conversation the field is halfway up, and over the menu there is no room.
fn place(right: f32, bottom: f32, tall: f32, needed: f32, (wide, high): (f32, f32)) -> Option<(f32, f32)> {
    let left = right + WIDE + 10.0;
    let under = bottom - FOOT - 10.0 - needed;
    [(right - pareto::WIDTH - 10.0, bottom), (right, bottom + tall + 10.0), (left, bottom), (right, under)].into_iter()
        .find(|(x, y)| *x >= 6.0f32.min(right) && x + pareto::WIDTH <= wide - 6.0 && *y >= 6.0 && y + needed <= high - 4.0)
}

/// Its place among the models of its maker, beside the menu; it follows the pointer and the effort.
fn chart(room: &Room, right: f32, bottom: f32, tall: f32, view: Size<Pixels>, cx: &App) -> Option<Div> {
    if !roomy(room) { return None; }
    let typing = &room.parts.typing;
    let p = typing.picker.as_ref()?;
    let chosen = marked(room);
    let lists = &room.parts.clients.lists;
    let offered: Vec<Row> = favourites::rows(room).into_iter().chain(catalog::offered(lists, &room.parts.clients.missing).into_iter().map(|(c, m)| (c, m, None))).collect();
    let pointed = p.hot.as_ref().and_then(|hot| { let hot = hot.strip_prefix("cmp.").unwrap_or(hot); offered.iter().find(|row| key_of(row) == hot) });
    let (client, model, name, level) = match pointed {
        Some(row) => (row.0, row.1.id.clone(), bruh_core::catalog::display(&row.1.id, row.0, lists), chosen.iter().find(|e| is_of(row, e, lists)).map(|e| e.effort.clone()).unwrap_or_else(|| engine_of(row, chosen.first().unwrap_or(&Engine::default())).effort)),
        // With nobody chosen, as a new conversation may begin, the one that will answer.
        None => { let e = room.desk.expected(chosen.first()?); (e.client, e.model.clone(), bruh_core::catalog::display(&e.model, e.client, lists), e.effort.clone()) }
    };
    let point = (!model.is_empty()).then(|| typing.scores.point(&model, &level).cloned()).flatten();
    let made_by = if bruh_core::catalog::lent(client, &model) { Client::Claude } else { client };
    let house = point.as_ref().and_then(|p| p.house.clone()).or_else(|| super::scores::house(made_by).map(str::to_owned))?;
    let lines = typing.scores.lines(&house, point.as_ref().map(|p| p.release.as_str()).unwrap_or(""));
    let needed = if lines.is_empty() { 80.0 } else { 262.0 };
    if tall <= 0.0 { return None; }
    let (x, y) = place(right, bottom, tall, needed, (f32::from(view.width), f32::from(view.height)))?;
    Some(div().absolute().right(px(x)).bottom(px(y)).child(pareto::card(name, point, lines, cx)))
}

/// Tells which row or mark is under the pointer.
fn watch(id: String, cx: &mut Context<Room>) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    cx.listener(move |room, on: &bool, _, cx| { if let Some(p) = room.parts.typing.picker.as_mut() { if *on { p.hot = Some(id.clone()); } else if p.hot.as_ref() == Some(&id) { p.hot = None; } } cx.notify(); })
}

fn card(room: &mut Room, s: f32, height: f32, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let z = move |v: f32| px(v * s);
    let (compact, small) = (height < 250.0, height < 178.0);
    let row_high = if height < 205.0 { 22.0 } else if compact { 25.0 } else { 28.0 };
    let list_high = row_high * 4.0 + 3.0;
    let top_high = if small { 0.0 } else { 29.0 };
    let query = room.parts.typing.query.clone();
    let asked = query.as_ref().map(|q| q.read(cx).value().to_string()).unwrap_or_default();
    let searching = !asked.trim().is_empty();
    let (chosen, many) = (marked(room), several(room));
    let shown_rows = rows(room, cx);
    let hot = room.parts.typing.picker.as_ref().and_then(|p| p.hot.clone());
    let shown = group(room);
    let still = cx.reduce_motion();
    let families = rail(room);
    let marker = room.parts.typing.picker.as_mut().map(|p| { let at = families.iter().position(|c| *c == shown).unwrap_or(0) as f32; if still { p.marker.jump(at) } else { p.marker.to(at, glide()) } p.marker.value() }).unwrap_or(0.0);
    let line = || div().h(px(1.0)).flex_none().bg(l.ink.opacity(0.09));

    let columns_high = top_high + list_high + 2.0;
    // They share the height while they fit; with more, each keeps its room and the rail scrolls, leaving one half seen.
    let tab_high = (columns_high / families.len() as f32).max(if compact { 26.0 } else { TAB });
    let (logo_size, mark_high) = (18.0, 15.0);
    let (track, reach) = room.parts.typing.picker.as_ref().map(|p| (p.rail.clone(), p.reach.clone())).unwrap_or_default();
    let tabs = families.iter().copied().map(|of| {
        let (on, id) = (shown == of && !searching, match of { Some(client) => format!("rail.{}", client.program()), None => "rail.kept".into() });
        let lit = hot.as_ref() == Some(&id);
        let used = of.is_some_and(|client| spent(room, client));
        let says = of.map_or(t!("Favoritos"), catalog::title);
        let sign = match of { Some(client) => controls::logo(client, logo_size * s), None => div().child(icon("star").size(z(logo_size)).text_color(l.ink)) };
        div().id(SharedString::from(id.clone())).h(z(tab_high)).flex_none().flex().items_center().justify_center().cursor_pointer()
            .child(div().w(z(32.0)).h(z(30.0f32.min(tab_high - 2.0))).flex().items_center().justify_center().rounded(z(8.0)).bg(l.ink.opacity(if on { 0.14 } else if lit { 0.12 } else { 0.0 }))
                .child(sign.opacity(if used { 0.45 } else if on || lit { 1.0 } else { 0.75 })))
            .on_hover(watch(id, cx)).says(format!("{says}{}", if used { t!(" · sin cupo") } else { "" }), "").aria_label(says)
            .on_click(cx.listener(move |room, _, window, cx| {
                if let Some(q) = &room.parts.typing.query { q.clone().update(cx, |q, cx| q.set_value("", window, cx)); }
                match of { Some(client) => { show(room, client); super::refresh_scores(room, client, cx) } None => show_kept(room) }
                cx.notify();
            }))
    }).collect::<Vec<_>>();
    let tabs = div().id("picker-rail").size_full().overflow_y_scroll().track_scroll(&track)
        .child(div().relative().flex().flex_col().children(tabs)
            .when(!searching, |d| d.child(div().absolute().right_0().top(z(marker * tab_high + (tab_high - mark_high) / 2.0)).w(z(2.5)).h(z(mark_high)).rounded_full().bg(l.ink))));
    let seen = track.clone();
    let rail = crate::frost::fade_edges(tabs, move |_| {
        let at = f32::from(-seen.offset().y);
        let more = f32::from(seen.max_offset().y) - at;
        (px(at.clamp(0.0, 14.0)), px(more.clamp(0.0, 14.0)))
    }).w(z(40.0)).h_full().flex_none()
        // The one shown is brought into sight when the card opens or another is chosen: its place is known once it is laid out.
        .child(canvas(move |_, window, _| if let Some(at) = reach.take() {
            let (top, high) = (at as f32 * tab_high * s, f32::from(track.bounds().size.height));
            let most = f32::from(track.max_offset().y);
            let now = f32::from(-track.offset().y);
            let to = if top < now + 14.0 { top - 14.0 } else if top + tab_high * s > now + high - 14.0 { top + tab_high * s - high + 14.0 } else { now }.clamp(0.0, most.max(0.0));
            if (to - now).abs() > 0.5 { track.set_offset(point(px(0.0), px(-to))); window.on_next_frame(|window, _| window.refresh()); }
        }, |_, _, _, _| ()).absolute().size_0());

    let search = div().h(z(26.0)).px(z(8.0)).flex().items_center().gap(z(6.0))
        .child(icon("search").size(z(14.0)).text_color(l.soft))
        .children(query.as_ref().map(|q| div().flex_1().min_w_0().text_size(z(12.0)).child(Input::new(q).appearance(false).bordered(false).px_0().h(z(22.0)).text_size(z(12.0)))))
        .when(searching, |d| d.child(tap("search-clear", move |_, _, _| icon("circle-x").size(z(14.0)).text_color(l.soft)).on_click(cx.listener(|room, _, window, cx| { if let Some(q) = &room.parts.typing.query { q.clone().update(cx, |q, cx| q.set_value("", window, cx)); } cx.notify(); }))));

    let big = roomy(room);
    let lists = room.parts.clients.lists.clone();
    let listed = shown_rows.iter().enumerate().map(|(n, row_of)| {
        let (client, model) = (row_of.0, row_of.1.clone());
        let used = spent_model(room, client, &model.id);
        let name_of = catalog::short(&model.id, client, &lists);
        // A limit of this one model: «Semana · Fable».
        let family = format!("· {}", name_of.split(' ').next().unwrap_or(""));
        // What is lent says it of itself: the mark of the family is about Gemini.
        let blocked = if bruh_core::catalog::lent(client, &model.id) { used } else { room.desk.read(|s| s.plans.get(&client).is_some_and(|p| p.windows.iter().any(|w| w.1 >= 1.0 && w.0.ends_with(&family)))) };
        let kept = row_of.2.as_ref().map(|e| catalog::label(e).to_owned()).unwrap_or_default();
        let (about, warn) = if !kept.is_empty() && !blocked { (kept, false) } else if blocked { (t!("Sin cupo").to_owned(), true) } else if used && client != Client::Opencode { (String::new(), false) } else { (catalog::detail(client, &model.id).to_owned(), false) };
        let on = chosen.iter().any(|e| is_of(row_of, e, &lists));
        let (id, add) = (key_of(row_of), format!("cmp.{}", key_of(row_of)));
        let lit = hot.as_ref() == Some(&id) || hot.as_ref() == Some(&add);
        let level = chosen.iter().find(|e| is_of(row_of, e, &lists)).map(|e| e.effort.clone()).unwrap_or_else(|| engine_of(row_of, chosen.first().unwrap_or(&Engine::default())).effort);
        let score = (lit && big).then(|| room.parts.typing.scores.point(&model.id, &level).map(|p| p.index)).flatten();
        let badge = |words: String, color: Hsla, ground: f32| div().flex_none().px(z(5.0)).h(z(16.0)).flex().items_center().rounded(z(4.0)).bg(l.ink.opacity(ground)).text_size(z(10.0)).text_color(color).child(words);
        let name = div().flex().items_center().gap(z(7.0))
            .child(div().size(z(18.0)).flex_none().flex().items_center().justify_center().child(controls::maker(client, &model.id, 15.0 * s)))
            .child(div().min_w_0().truncate().text_size(z(12.5)).font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL }).child(name_of.clone()))
            .when(on && !many, |d| d.child(controls::sym("check", 14.0 * s, l.ink)))
            // What a row is for takes the room that is left, at the far side: behind a spacer of its own, a long name cut it eleven points sooner.
            .map(|d| if lit {
                d.child(div().flex_1().min_w(z(4.0))).children(score.map(|v| badge(tf!("IA {}", v.round() as i64), l.soft, 0.07).font_weight(FontWeight::SEMIBOLD)))
                    .when(!many && n < 9, |d| d.child(badge(format!("{}{}", if cfg!(target_os = "macos") { "⌘" } else { "Ctrl " }, n + 1), l.soft, 0.10).font_weight(FontWeight::MEDIUM)))
            } else { d.child(div().flex_1().min_w_0().truncate().text_right().text_size(z(10.5)).text_color(if warn { l.wait } else { l.soft }).child(about)) });
        let face = |name: Div| tap(SharedString::from(format!("row-{id}")), move |p, _, _| name.w_full().h(z(row_high)).opacity(if used && !on { 0.62 } else if p.held { 0.9 } else { 1.0 }).pl(z(7.0)).pr(z(if many { 4.0 } else { 7.0 }))).flex_1().min_w_0().h(z(row_high));
        let row = div().id(SharedString::from(format!("line-{id}"))).flex().items_center().flex_none().h(z(row_high)).rounded(z(8.0)).bg(l.ink.opacity(if lit { if many { 0.13 } else { 0.15 } } else if on { 0.06 } else { 0.0 }));
        let (one, other, third) = (row_of.clone(), row_of.clone(), row_of.clone());
        if !many {
            row.child(face(name)).on_hover(watch(id.clone(), cx)).on_click(cx.listener(move |room, _, window, cx| pick(room, &one, window, cx)))
        } else {
            let only = chosen.len() > 1;
            let pointed = hot.as_ref() == Some(&add);
            let (symbol, shade) = if on { if only && pointed { ("circle-minus", 0.55) } else { ("circle-check", 1.0) } } else if pointed { ("circle-plus", 1.0) } else if lit { ("circle-plus", 0.72) } else { ("circle-plus", 0.28) };
            let use_it = if on { tf!("Usar solo {name_of}", name_of = name_of) } else { tf!("Elegir {name_of} (⇧ clic para comparar)", name_of = name_of) };
            let compare = if !on { t!("Añadir para comparar") } else if only { t!("Quitar de la comparación") } else { t!("Modelo activo") };
            row.pr(z(2.0))
                .child(div().id(SharedString::from(format!("use-{id}"))).flex_1().min_w_0().child(face(name)).on_hover(watch(id.clone(), cx)).says(use_it, "")
                    .on_click(cx.listener(move |room, e: &ClickEvent, window, cx| if e.modifiers().shift { flip(room, &one, cx) } else { pick(room, &other, window, cx) })))
                .child(crate::feel::stir(SharedString::from(add.clone()), div().id(SharedString::from(add.clone())).w(z(24.0)).h(z(row_high)).flex().flex_none().items_center().justify_center().cursor_pointer()
                    .child(icon(symbol).size(z(18.0)).text_color(l.ink.opacity(shade))).on_hover(watch(add, cx)).says(compare, "").on_click(cx.listener(move |room, _, _, cx| flip(room, &third, cx)))))
        }
    }).collect::<Vec<_>>();
    let nothing = if searching { t!("Sin coincidencias").to_owned() } else if let Some(shown) = shown.filter(|c| room.parts.clients.missing.contains(c)) { tf!("{} no está instalado", shown.brand()) } else { t!("No pude leer sus modelos. Revisa la sesión en Ajustes → Cuentas.").to_owned() };
    let empty = shown_rows.is_empty();
    let list = div().id(SharedString::from(if searching { "models-found".to_owned() } else { format!("models-{}", shown.map_or("kept", Client::program)) })).h(z(list_high)).overflow_y_scroll().flex().flex_col().gap(z(1.0))
        .children(listed).when(empty, |d| d.child(div().w_full().p(z(12.0)).text_center().text_size(z(11.0)).line_height(z(14.0)).text_color(l.soft).child(nothing)));
    // The models of one family fade into the ones of the next, in the same place.
    let list = div().pt(z(2.0)).child(list.with_animation(SharedString::from(format!("fade-{searching}-{}", shown.map_or("kept", Client::program))), Animation::new(std::time::Duration::from_millis(200)), |d, t| d.opacity(t)));

    let columns = div().flex().gap(z(5.0)).h(z(columns_high))
        .child(rail).child(div().w(px(1.0)).h_full().bg(l.ink.opacity(0.09)))
        .child(div().flex_1().min_w_0().flex().flex_col().when(!small, |d| d.child(search).child(line().mx(z(2.0)))).child(list));

    // The effort of the one chosen, or the levels of all those compared, led by the one with most.
    let levels_of = |e: &Engine| if e.model.is_empty() { vec![] } else { catalog::levels(e, &lists) };
    let called = |e: &Engine| if e.model.is_empty() { String::new() } else { catalog::short(&e.model, e.client, &lists) };
    let capable: Vec<(&Engine, Vec<String>)> = chosen.iter().map(|e| (e, levels_of(e))).filter(|(_, l)| !l.is_empty()).collect();
    let (who, levels, level) = match (chosen.len(), capable.as_slice()) {
        (0, _) => (String::new(), vec![], String::new()),
        (1, _) => (called(&chosen[0]), levels_of(&chosen[0]), catalog::effort(&chosen[0])),
        (n, []) => (tf!("{n} modelos", n = n), vec![], String::new()),
        (_, [(e, l)]) => (called(e), l.clone(), catalog::effort(e)),
        (n, many) => {
            let union: Vec<String> = catalog::LEVELS.iter().filter(|x| many.iter().any(|(_, l)| l.iter().any(|y| y == *x))).map(|x| x.to_string()).collect();
            let lead = many.iter().max_by_key(|(_, l)| l.len()).map(|(e, _)| catalog::effort(e)).unwrap_or_default();
            (tf!("{n} modelos", n = n), union, lead)
        }
    };
    let knob = room.parts.typing.knob(cx);
    let room_entity = cx.weak_entity();
    let slider = effort::slider(knob, who, levels, level, move |level, _, cx| { let _ = room_entity.update(cx, |room, cx| set_effort(room, level, cx)); }, s, cx);
    let rule = move || div().px(z(2.0)).py(z(if compact { 2.0 } else { 3.0 })).child(div().h(px(1.0)).bg(l.ink.opacity(0.09)));
    // Keeps at hand the one chosen, with its effort.
    let keep = chosen.first().filter(|e| chosen.len() == 1 && !compact && favourites::may(room, e)).cloned().map(|e| {
        let (on, edge) = (favourites::has(room, &e), l.ink);
        let (sign, words) = if on { ("check", t!("En favoritos")) } else { ("plus", t!("Añadir a favoritos")) };
        tap("keep-model", move |p, _, _| div().w_full().h(z(28.0)).flex().items_center().justify_center().gap(z(6.0)).rounded(z(f32::from(crate::look::corner::ROW))).bg(edge.opacity(if p.held { 0.13 } else { 0.06 + 0.05 * p.light }))
            .text_size(z(12.0)).font_weight(FontWeight::MEDIUM).text_color(if on { l.soft } else { l.ink }).child(controls::sym(sign, 13.0 * s, if on { l.soft } else { l.ink })).child(words)).w_full().h(z(28.0))
            .aria_label(if on { t!("Quitar de favoritos") } else { words }).when(on, |d| d.says(t!("Quitar de favoritos"), ""))
            .on_click(cx.listener(move |room, _, _, cx| {
                favourites::flip(room, &e);
                // The families move one place: what was in sight stays.
                let at = seat(room, group(room));
                if let Some(p) = room.parts.typing.picker.as_mut() { p.marker.jump(at as f32); }
                room.body.chimes.play(Chime::Pick);
                cx.notify();
            }))
    });
    let footer = div().flex().flex_col().gap(z(1.0))
        .when(many && chosen.len() > 1, |d| {
            let first = chosen[0].clone();
            d.child(rule()).child(div().h(z(22.0)).px(z(8.0)).flex().items_center().gap(z(6.0))
                .child(marks(&chosen, 15.0 * s, 9.5 * s, &l))
                .child(div().flex_1().min_w_0().truncate().text_size(z(11.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(tf!("Comparando {} modelos", chosen.len())))
                .child(tap("solo", move |_, _, _| div().text_size(z(10.5)).font_weight(FontWeight::MEDIUM).text_color(rgb(ACCENT)).child(t!("Solo 1"))).on_click(cx.listener(move |room, _, _, cx| { *engines(room) = vec![first.clone()]; cx.notify(); }))))
        })
        .child(rule()).child(slider).children(keep);

    // Six points of air, one of them the border.
    div().w(z(WIDE)).p(z(5.0)).flex().flex_col().gap(z(1.0)).rounded(z(17.0)).bg(crate::look::ground(&l)).border_1().border_color(l.ink.opacity(0.11)).shadow(crate::finish::seated(crate::look::shadow(0.22, 14.0, 5.0))).text_color(l.ink).occlude()
        .child(columns).child(footer)
        .child(crate::finish::lip(17.0 * s, -1.0, crate::finish::edge_light(&l)))
}

#[cfg(test)]
mod room_tests {
    use super::{FOOT, WIDE, pareto, place, share};
    #[test]
    fn a_long_name_never_pushes_out_what_sends() {
        assert_eq!(share(400.0, 109.0, 40.0), (150.0, true));
        // The small card: the effort goes and the name stays whole.
        assert_eq!(share(118.0, 109.0, 40.0), (118.0, false));
        assert_eq!(share(60.0, 109.0, 0.0), (60.0, false));
        assert_eq!(share(-20.0, 109.0, 40.0), (0.0, false));
        assert_eq!(share(400.0, 300.0, 40.0), (150.0, true));
    }
    /// What the chart needs with its curves, and how tall the menu is.
    const NEEDS: f32 = 262.0;
    const MENU: f32 = 250.0;

    #[test]
    fn the_chart_finds_room_wherever_the_field_is() {
        // A long conversation, with the field below: beside the menu, or over it when the window ends there.
        assert_eq!(place(400.0, 60.0, MENU, NEEDS, (1400.0, 900.0)), Some((90.0, 60.0)));
        assert_eq!(place(40.0, 60.0, MENU, NEEDS, (1000.0, 900.0)), Some((40.0, 320.0)));
        // A new one, with the field halfway up: at the left, and under the field when there is no left either.
        assert_eq!(place(200.0, 400.0, MENU, NEEDS, (1100.0, 800.0)), Some((530.0, 400.0)));
        assert_eq!(place(60.0, 400.0, MENU, NEEDS, (640.0, 800.0)), Some((60.0, 86.0)));
        assert_eq!(place(60.0, 200.0, MENU, NEEDS, (640.0, 500.0)), None);
    }
    #[test]
    fn the_chart_never_covers_the_menu_nor_leaves_the_window() {
        for wide in (560..1800).step_by(40) { for high in (420..1200).step_by(40) { for right in (8..400).step_by(28) { for bottom in (50..600).step_by(30) {
            let (w, h, right, bottom) = (wide as f32, high as f32, right as f32, bottom as f32);
            let Some((x, y)) = place(right, bottom, MENU, NEEDS, (w, h)) else { continue };
            assert!(x >= 0.0 && x + pareto::WIDTH <= w && y >= 0.0 && y + NEEDS <= h);
            let apart = x + pareto::WIDTH <= right || x >= right + WIDE || y >= bottom + MENU || y + NEEDS <= bottom - FOOT;
            assert!(apart, "{right} {bottom} in {w}x{h}: {x} {y}");
        } } } }
    }
}
