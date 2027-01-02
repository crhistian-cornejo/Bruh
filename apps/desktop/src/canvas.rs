//! The canvas (`Sources/Canvas/*`): designs, pictures, videos and characters on one surface, connected to each other, with
//! the layers at the left and the inspector at the right. Each conversation has its own, turned on from the message field: the
//! chat stays beside it or floats over it, and it is the models of the chat who draw (`tools.rs`, seen by `live.rs` as they write). What it holds is in `canvas/studio.rs`; this is how the window calls it.
mod bar;
mod camera;
mod clipboard;
mod composer;
mod editor;
mod fills;
mod glow;
mod float;
mod gesture;
mod handles;
mod header;
mod carry;
mod hand;
mod inspector;
mod machines;
mod parts;
mod layers;
mod making;
mod menus;
mod desks;
mod open;
mod pointed;
mod refs;
mod sharp;
mod shot;
pub mod studio;
mod surface;
mod view;
mod marks;
mod live;
mod team;
pub mod tools;
mod rail;
mod reader;
#[cfg(feature = "puppet")]
mod sample;

use crate::{room::{Room, Side}, sides::geometry};
use bruh_core::board::{self, store::{self, Card}};
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState, TextareaState};
pub use rail::{any_loose, board_row, extra, found, line, section};
use std::time::Duration;
pub use shot::picture;
pub use studio::Studio;
pub(crate) use desks::{bring, load, making, on, wanted, within};
pub(crate) use float::hush;
pub use making::check_flow;
pub use pointed::{chip as pointed_chip, get as pointed, sent as pointed_sent, take as pointed_take};

actions!(canvas, [ToggleCanvas]);

/// The chat beside the canvas is this wide unless the user drags the line.
pub const BESIDE: f32 = 400.0;
/// The canvas never gets narrower than this.
const TIGHT: f32 = 420.0;

/// Whether the bar fits beside the canvas: it gives up its width first, down to 300, before the bar goes over the chat.
pub fn floating(window: f32, lone: bool) -> bool { window - geometry::BAR < if lone { TIGHT } else { geometry::LEAST + SQUEEZED } }
fn bar_takes(window: f32, lone: bool) -> f32 { if floating(window, lone) { 0.0 } else { geometry::BAR } }
/// What the window has to be for the canvas to open at all.
fn needs(lone: bool) -> f32 { if lone { TIGHT } else { geometry::LEAST + TIGHT } }
const SQUEEZED: f32 = 300.0;

/// The width of the panel with the canvas in it: what the chat leaves. Alone, all the room.
pub fn width(beside: f32, window: f32, rail: bool, lone: bool) -> f32 {
    let room = window - if rail { bar_takes(window, lone) } else { 0.0 };
    if lone { return room.round(); }
    (room - beside.min(room - TIGHT).max(geometry::LEAST)).max(geometry::NARROW).round()
}
/// The chat that the user leaves beside it when the line is dragged until the canvas takes `side`.
pub fn pulled(side: f32, window: f32, rail: bool) -> f32 {
    let room = window - if rail { bar_takes(window, false) } else { 0.0 };
    (room - side).min(room - TIGHT).max(geometry::LEAST).round()
}

/// The fields that are written in, made when the canvas is first drawn.
pub struct Fields {
    /// The box of a design or of what is created, where Enter sends.
    pub ask: Entity<TextareaState>,
    /// The words of a note, where Enter is a new line.
    pub note: Entity<TextareaState>,
    /// The whole prompt a model wrote, to change it by hand.
    pub detail: Entity<TextareaState>,
    pub name: Entity<InputState>,
    pub link: Entity<InputState>,
    /// The name of a piece, written in its row of the list of layers.
    pub layer: Entity<InputState>,
    /// X, Y, width and height in the inspector.
    pub frame: [Entity<InputState>; 4],
    /// The arrows add in the fields of the inspector, before the field takes them.
    _keys: Subscription,
    /// The language the placeholders were written in.
    lang: bruh_lang::Lang,
}
/// What only the view needs: the camera, the hand, what is measured and what is being written.
#[derive(Default)]
pub struct Ui {
    pub camera: camera::Camera,
    /// Where the surface is in the window.
    pub bounds: Bounds<Pixels>,
    pub drag: Option<gesture::Drag>,
    pub tool: gesture::Tool,
    /// The handle of the selection under the pointer.
    pub grip: Option<bruh_core::board::arrange::Handle>,
    /// The panels as the user left them; without a word of theirs, the room decides. `over`: the one floating in a narrow canvas.
    pub layers: Option<bool>, pub inspect: Option<bool>, pub over: Option<view::Panel>,
    /// The width of the canvas the last time, what the list of layers pushes the surface by and whether the inspector is in sight.
    pub wide: f32, pub pushed: f32, pub inspecting: bool,
    /// What the chat that floats over the surface takes of its left.
    pub aside: f32,
    /// How everything was seen whole, and in which room: until the user moves the view, a room that changes frames it again.
    pub framed: Option<(camera::View, (f32, f32, f32))>,
    /// The piece whose name is being written in the list of layers.
    pub layer: Option<String>,
    pub typed: inspector::Typed,
    /// The system asks for less movement, as it was the last time it was drawn.
    pub calm: bool,
    /// The designs whose parts the user opened or closed in the list of layers.
    pub spread: std::collections::HashMap<String, bool>,
    /// The parts of the inspector that the user folded.
    pub folded: std::collections::HashSet<&'static str>,
    /// The fields that change an element of a design by hand.
    pub hand: Option<hand::Hand>,
    /// What is already made and is being asked for again from the chat.
    pub again: Option<String>,
    pub clip: Option<clipboard::Clip>,
    /// The connection under the pointer, which shows how to cut it.
    pub wire: Option<(String, String)>,
    /// The pages of the web being looked at, for references.
    pub pages: Vec<refs::Looking>,
    pub hover: Option<String>,
    /// Which of the things that can be asked for the empty canvas says now, and what will change it.
    pub offer: (usize, Option<Task<()>>),
    /// The element under the pointer, inside the selected design.
    pub aimed: Option<usize>,
    /// The chosen element and its source, for the chat.
    pub part: Option<(studio::Pick, String)>,
    pub space: bool,
    pub focus: Option<FocusHandle>,
    pub fields: Option<Fields>,
    /// What the box is about: the piece (none for a place), and whether it is a place.
    pub boxed: Option<(Option<String>, bool)>,
    /// The height of the box the last time it was drawn, to know where it fits.
    pub box_tall: f32, pub across: f32,
    /// Where the box is in the window, for the card of models over it; its arrow and its height as it is written in.
    pub box_at: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>, pub send: crate::typing::send::Send, pub grow: crate::typing::Grow,
    /// What is being dictated, or was the last time, is for the box and not for the chat.
    pub dictates: bool,
    /// The piece whose name is being written.
    pub naming: Option<String>,
    /// The whole prompt is open in the box, and whether it was just copied.
    pub detailed: bool, pub copied: bool,
    pub linking: bool,
    /// How far the row of ideas has been moved.
    pub ideas: ScrollHandle,
    pub shots: shot::Shots,
    pub open: open::State,
    pub film: editor::State,
}
#[derive(Default)]
pub struct State {
    pub studio: Option<Box<Studio>>,
    /// The chat that floats over it shows only its field.
    pub hushed: bool,
    /// The ones of other conversations, where what was being made goes on.
    pub parked: Vec<Box<Studio>>,
    /// The canvas of the conversation that has not been sent yet, kept while it is turned off and on again.
    pub draft: Option<String>,
    /// The canvases of the agents that draw for nobody.
    pub lent: std::collections::HashMap<String, String>,
    /// The conversation in front the last time, and whether its canvas was on screen.
    was: Option<(Option<String>, bool)>,
    /// What Flow said when it was asked from the settings; empty while it is being asked.
    pub flow: Option<String>,
    pub ui: Ui,
    /// The canvas has the window, without the chat.
    pub lone: bool,
    /// The canvases there are, for the list at the left.
    pub cards: Vec<Card>,
    saving: Option<Task<()>>,
    /// What the pointer is over in the list of the bar, and how that list stands.
    pub hot: Option<SharedString>,
    pub folded: bool,
    pub wide: bool,
    /// Whether it was on screen, and alone, the last time the window was drawn.
    up: Option<bool>,
}

/// The project of what is in front.
pub(crate) fn project(room: &Room) -> Option<String> {
    room.of(|c| c.project.clone()).flatten().or_else(|| room.chat.is_none().then(|| room.new.project.clone()).flatten()).map(|p| p.to_string())
}

pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let (me, main) = (cx.weak_entity(), window.window_handle());
    App::on_action(cx, move |_: &ToggleCanvas, cx| { let me = me.clone(); cx.defer(move |cx| { let _ = main.update(cx, |_, window, cx| me.update(cx, |room, cx| toggle(room, window, cx))); }); });
    reread(room, cx);
    let kept = store::base(&room.desk.home).join(".plegado");
    room.parts.canvas.ui.layers = room.body.prefs.get("canvas.layers");
    room.parts.canvas.lone = room.body.prefs.on("canvas.lone", false);
    cx.spawn(async move |this, cx| {
        let folded = cx.background_executor().spawn(async move { kept.exists() }).await;
        let _ = this.update(cx, |room, cx| { room.parts.canvas.folded = folded; cx.notify(); });
    }).detach();
    cx.on_app_quit(|room, _| { write_now(room); async {} }).detach();
}
/// The desk has news: what is being drawn goes on in its canvas.
pub fn changed(room: &mut Room, _: &mut Window, cx: &mut Context<Room>) { team::follow(room, cx); }
/// When the canvas is put away, what was open in it closes; what is being made goes on.
pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    desks::follow(room, cx);
    desks::settle(room, cx);
    let up = (room.side == Some(Side::Canvas) && room.parts.stage.roomy()).then_some(lone(room));
    // A window where it does not fit grows as it opens; after that it is the user's.
    if up != room.parts.canvas.up {
        room.parts.canvas.up = up;
        let now = window.viewport_size();
        if let Some(lone) = up && f32::from(now.width) < needs(lone) { window.resize(size(px(needs(lone)), now.height)); }
    }
    if up.is_none() {
        let state = &mut room.parts.canvas;
        if let Some(s) = &mut state.studio { if s.open.is_some() || s.pick.is_some() || !s.many.is_empty() || s.live.is_some() { s.stop_looking(); cx.notify(); } }
        (state.ui.drag, state.ui.space, state.ui.over) = (None, false, None);
    }
    // The pages that are really running follow the view, and go with it.
    open::sync(room, window, cx);
    editor::sync(room, up.is_some(), cx);
    if let Some(studio) = &room.parts.canvas.studio { if studio.dirty { keep(room, cx); } }
    None
}

pub(crate) fn fold(room: &mut Room, cx: &mut Context<Room>) {
    let folded = !room.parts.canvas.folded;
    room.parts.canvas.folded = folded;
    let home = room.desk.home.clone();
    cx.background_executor().spawn(async move { rail::keep_fold(home, folded) }).detach();
    cx.notify();
}
/// The list of canvases, read again.
pub(crate) fn reread(room: &mut Room, cx: &mut Context<Room>) {
    let home = room.desk.home.clone();
    cx.spawn(async move |this, cx| {
        let cards = cx.background_executor().spawn(async move { store::cards(&home) }).await;
        let _ = this.update(cx, |room, cx| if room.parts.canvas.cards != cards { room.parts.canvas.cards = cards; cx.notify(); });
    }).detach();
}
/// Writes it down a moment after the last change, off the thread of the window.
fn keep(room: &mut Room, cx: &mut Context<Room>) {
    let Some(studio) = &mut room.parts.canvas.studio else { return };
    studio.dirty = false;
    let (home, board) = (studio.home.clone(), studio.board.clone());
    room.parts.canvas.saving = Some(cx.spawn(async move |this, cx| {
        cx.background_executor().timer(Duration::from_millis(600)).await;
        let done = cx.background_executor().spawn(async move {
            store::save(&home, &board)?;
            if !board.pieces.is_empty() { store::remember(&home, &board.id); }
            Ok::<_, String>(store::cards(&home))
        }).await;
        let _ = this.update(cx, |room, cx| {
            match done { Ok(cards) => room.parts.canvas.cards = cards, Err(why) => if let Some(s) = &mut room.parts.canvas.studio { s.notice = tf!("No se pudo guardar el lienzo: {why}", why = why); } }
            cx.notify();
        });
    }));
}
/// Leaving the app, or the canvas for another, nothing waits.
fn write_now(room: &mut Room) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    if !s.ready { return; }
    s.dirty = false;
    if store::save(&s.home, &s.board).is_ok() {
        if !s.board.pieces.is_empty() { store::remember(&s.home, &s.board.id); }
    }
    room.parts.canvas.saving = None;
}

/// The studio in front: the one of the canvas that is on, or an empty one until there is any.
pub(crate) fn studio<'a>(room: &'a mut Room, cx: &mut Context<Room>) -> &'a mut Studio {
    if room.parts.canvas.studio.is_none() {
        let mut made = Studio::new(room.desk.home.clone(), project(room));
        made.ready = true;
        room.parts.canvas.studio = Some(Box::new(made));
        making::look_for_clients(cx);
    }
    room.parts.canvas.studio.as_mut().unwrap()
}

/// The canvas goes to the trash with its pictures, and its conversation is left without one.
pub(crate) fn throw_away(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    let home = room.desk.home.clone();
    let state = &mut room.parts.canvas;
    let front = state.studio.as_ref().is_some_and(|s| s.board.id == id);
    if front {
        if let Some(mut s) = state.studio.take() { s.stop_all(); }
        state.saving = None;
        if room.side == Some(Side::Canvas) { room.side = None; }
    }
    let state = &mut room.parts.canvas;
    if let Some(at) = state.parked.iter().position(|s| s.board.id == id) { state.parked.remove(at).stop_all(); }
    if state.draft.as_deref() == Some(id) { state.draft = None; }
    if room.new.canvas.as_deref() == Some(id) { room.new.canvas = None; }
    room.desk.forget_canvas(id);
    let id = id.to_owned();
    cx.notify();
    cx.spawn(async move |this, cx| {
        cx.background_executor().spawn(async move { refs::trash(&home, &id) }).await;
        let _ = this.update(cx, |room, cx| reread(room, cx));
    }).detach();
}

/// How the bar at the left tells a canvas from a conversation in the field where a name is written: both use the same one.
const NAMED: &str = "lienzo:";
/// The same in its row of the bar, whether or not it is the one open.
pub(crate) fn name_start(room: &mut Room, id: &str, window: &mut Window, cx: &mut Context<Room>) {
    let Some(name) = room.parts.canvas.cards.iter().find(|c| c.id == id).map(|c| c.title.clone()) else { return };
    let Some(field) = room.parts.sides.rename.clone() else { return };
    field.update(cx, |f, cx| { f.set_value(name, window, cx); f.focus(window, cx); });
    (room.parts.sides.renaming, room.parts.sides.heading) = (Some(format!("{NAMED}{id}")), false);
    cx.notify();
}
/// Whether that name being written in the bar is the one of this canvas.
fn naming(room: &Room, id: &str) -> bool { room.parts.sides.renaming.as_deref().and_then(|r| r.strip_prefix(NAMED)) == Some(id) }
/// What was written in the bar, if it was for a canvas. With no words it goes back to the name of its first piece.
pub(crate) fn named(room: &mut Room, key: &str, said: &str, cx: &mut Context<Room>) -> bool {
    let Some(id) = key.strip_prefix(NAMED).map(str::to_owned) else { return false };
    let said = store::name(said);
    if room.parts.canvas.cards.iter().any(|c| c.id == id && c.title == said) { return true; }
    // The one on the surface has changes that may not be on disk yet: it is named there, and can be undone.
    if let Some(s) = room.parts.canvas.studio.as_mut().filter(|s| s.ready && s.board.id == id) {
        s.edit(t!("Cambiar el nombre"), |b| b.name = said);
        keep(room, cx);
        return true;
    }
    let home = room.desk.home.clone();
    cx.spawn(async move |this, cx| {
        let done = cx.background_executor().spawn(async move { store::rename(&home, &id, &said).map(|()| store::cards(&home)) }).await;
        let _ = this.update(cx, |room, cx| {
            match done { Ok(cards) => room.parts.canvas.cards = cards, Err(why) => room.notice = Some(why) }
            cx.notify();
        });
    }).detach();
    true
}

/// Turns on the canvas of the conversation in front, or of the one that is about to begin, and shows it beside the chat.
pub fn show(room: &mut Room, cx: &mut Context<Room>) {
    room.parts.stage.page = crate::stage::Page::Chat;
    let place = project(room);
    let board = match room.chat.clone() {
        Some(id) => { room.desk.turn_canvas(&id, true, bruh_core::model::id); room.desk.canvas_of(&id).map(|k| k.board) }
        None => {
            let id = room.new.canvas.clone().or_else(|| room.parts.canvas.draft.clone()).unwrap_or_else(bruh_core::model::id);
            (room.new.canvas, room.parts.canvas.draft) = (Some(id.clone()), Some(id.clone()));
            Some(id)
        }
    };
    let Some(board) = board else { return };
    bring(room, &board, place, cx);
    room.side = Some(Side::Canvas);
    cx.notify();
}
/// A new conversation with its canvas, of a project or free.
pub fn start_one(room: &mut Room, place: Option<String>, window: &mut Window, cx: &mut Context<Room>) {
    room.begin_in(place, window, cx);
    (room.new.canvas, room.parts.canvas.draft) = (None, None);
    show(room, cx);
}
/// The one of the conversation in front, from wherever it is asked: a small window grows first.
pub fn begin(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if !room.parts.stage.roomy() { crate::stage::grow(room, window, cx); }
    show(room, cx);
}
pub fn toggle(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if !room.parts.stage.roomy() { return begin(room, window, cx); }
    if room.side == Some(Side::Canvas) { room.side = None; cx.notify(); } else { show(room, cx) }
}
/// Opens one by name, with its conversation. One that has none gets a new one.
pub(crate) fn open_board(room: &mut Room, id: &str, window: &mut Window, cx: &mut Context<Room>) {
    if let Some(chat) = room.desk.chat_of_board(id) { room.show(Some(chat), window, cx); }
    else {
        let place = room.parts.canvas.cards.iter().find(|c| c.id == id).and_then(|c| c.project.clone());
        room.begin_in(place, window, cx);
        (room.new.canvas, room.parts.canvas.draft) = (Some(id.to_owned()), Some(id.to_owned()));
    }
    show(room, cx);
}
/// The one used last, with its conversation; with none, the one of the conversation in front.
pub(crate) fn open_last(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let last = room.parts.canvas.cards.iter().max_by(|a, b| a.updated.total_cmp(&b.updated)).map(|c| c.id.clone());
    match last { Some(id) => open_board(room, &id, window, cx), None => show(room, cx) }
}
/// The canvas with the whole window and the chat over it, or beside the chat.
pub(crate) fn turn_lone(room: &mut Room, on: bool, cx: &mut Context<Room>) {
    room.parts.canvas.lone = on;
    room.body.prefs.set("canvas.lone", on);
    // The room it has is another: what is on it is framed again.
    if let Some(s) = &mut room.parts.canvas.studio { s.aim = Some(studio::Aim::Fit(true)); }
    cx.notify();
}

/// Whether it has the window: a divided chat needs its room.
pub(crate) fn lone(room: &Room) -> bool { room.parts.canvas.lone && !room.divided() }
/// The chat floats over the canvas, and its column is not drawn.
pub(crate) fn hosts(room: &Room) -> bool { room.side == Some(Side::Canvas) && lone(room) && room.parts.stage.roomy() && room.parts.stage.view() == crate::stage::View::Chat }

impl Room {
    /// The canvas of the conversation in front.
    pub fn open_canvas(&mut self, cx: &mut Context<Room>) { show(self, cx) }
    /// A new conversation with a canvas, of the project in front.
    pub fn new_canvas(&mut self, window: &mut Window, cx: &mut Context<Room>) { let place = project(self); start_one(self, place, window, cx) }
}

/// The field of the box while what is dictated is for it.
pub(crate) fn dictating(room: &Room) -> Option<Entity<TextareaState>> {
    if !room.parts.canvas.ui.dictates || room.side != Some(Side::Canvas) || !room.parts.stage.roomy() { return None; }
    composer::field(room)
}
/// Puts words after the ones the field has, with the cursor behind them.
pub(crate) fn write(field: &Entity<TextareaState>, words: &str, window: &mut Window, cx: &mut App) {
    let words = words.trim();
    if words.is_empty() { return; }
    field.update(cx, |f, cx| {
        let old = f.value().trim_end().to_string();
        let all = crate::typing::voice::kept(&f.content(), if old.is_empty() { words.to_owned() } else { format!("{old} {words}") }.into());
        let end = all.text().len();
        f.set_value(all, window, cx);
        f.focus(window, cx);
        f.set_selected_range(end..end, cx);
    });
}
pub(crate) use composer::{asking, send, told};

/// The panel with the canvas in it.
pub fn panel(room: &mut Room, wide: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    if let Some(board) = wanted(room) { let place = project(room); bring(room, &board, place, cx); }
    studio(room, cx);
    fields(room, window, cx);
    view::draw(room, wide, window, cx)
}

fn fields(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if let Some(f) = &mut room.parts.canvas.ui.fields {
        // Placeholders are set once: they are written again when the language changes.
        if f.lang != bruh_lang::now() {
            f.lang = bruh_lang::now();
            f.name.update(cx, |i, cx| i.set_placeholder(t!("Nombre"), window, cx));
            f.link.update(cx, |i, cx| i.set_placeholder(t!("Pega el enlace de una web y pulsa Intro"), window, cx));
            f.layer.update(cx, |i, cx| i.set_placeholder(t!("Nombre"), window, cx));
        }
        return;
    }
    let ask = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 7).submit_on_enter(true));
    let note = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 7));
    let detail = cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 10));
    let name = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Nombre")));
    let link = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Pega el enlace de una web y pulsa Intro")));
    let layer = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Nombre")));
    cx.subscribe(&layer, |room, _, e: &InputEvent, cx| if matches!(e, InputEvent::PressEnter { .. } | InputEvent::Blur) { layers::named(room, cx) }).detach();
    let frame = [(); 4].map(|_| cx.new(|cx| InputState::new(window, cx)));
    for field in &frame { cx.subscribe(field, |room, _, e: &InputEvent, cx| if matches!(e, InputEvent::PressEnter { .. } | InputEvent::Blur) { inspector::commit(room, cx) }).detach(); }
    let me = cx.entity().downgrade();
    let keys = cx.intercept_keystrokes(move |e, window, cx| {
        let _ = me.update(cx, |room, cx| if inspector::arrows(room, &e.keystroke.key, e.keystroke.modifiers.shift, window, cx) { cx.stop_propagation(); });
    });
    cx.subscribe_in(&ask, window, |room, field, e: &InputEvent, window, cx| match e {
        InputEvent::PressEnter { shift: false, .. } => composer::send(room, window, cx),
        InputEvent::Change => {
            // What a picture or a clip is going to be stays with it, although the user goes elsewhere before making it.
            let words = field.read(cx).value().trim().to_string();
            if let Some((Some(id), _)) = room.parts.canvas.ui.boxed.clone() {
                let s = studio(room, cx);
                if s.board.piece(&id).is_some_and(|p| p.made() && p.prompt != words) { s.update(&id, None, |p| p.prompt = words); }
            }
            cx.notify()
        }
        _ => {}
    }).detach();
    cx.subscribe(&detail, |room, field, e: &InputEvent, cx| if matches!(e, InputEvent::Change) {
        let words = field.read(cx).value().to_string();
        let Some((Some(id), _)) = room.parts.canvas.ui.boxed.clone() else { return };
        let s = studio(room, cx);
        if s.board.piece(&id).is_some_and(|p| p.made() && p.detail != words) { s.update(&id, None, |p| p.detail = words); }
        cx.notify();
    }).detach();
    cx.subscribe(&note, |room, field, e: &InputEvent, cx| if matches!(e, InputEvent::Change) {
        let words = field.read(cx).value().to_string();
        let Some((Some(id), _)) = room.parts.canvas.ui.boxed.clone() else { return };
        let s = studio(room, cx);
        if s.board.piece(&id).is_some_and(|p| p.kind == board::Kind::Text && p.prompt != words) { s.update(&id, None, |p| p.prompt = words); }
        cx.notify();
    }).detach();
    cx.subscribe(&name, |room, field, e: &InputEvent, cx| if matches!(e, InputEvent::PressEnter { .. } | InputEvent::Blur) {
        let Some(id) = room.parts.canvas.ui.naming.take() else { return };
        let said = field.read(cx).value().trim().to_string();
        let s = studio(room, cx);
        // The one of the header is the canvas; the others, a piece.
        if id == s.board.id { let said = store::name(&said); if said != s.board.title() { s.edit(t!("Cambiar el nombre"), |b| b.name = said); } }
        else if !said.is_empty() { s.update(&id, Some(t!("Cambiar el nombre")), |p| p.name = said); }
        cx.notify();
    }).detach();
    cx.subscribe_in(&link, window, |room, _, e: &InputEvent, window, cx| if matches!(e, InputEvent::PressEnter { .. }) { refs::add_link(room, window, cx) }).detach();
    room.parts.canvas.ui.focus = Some(cx.focus_handle());
    room.parts.canvas.ui.fields = Some(Fields { ask, note, detail, name, link, layer, frame, _keys: keys, lang: bruh_lang::now() });
}

/// An order of the script that looks at the window. `true` when it was for this part.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "canvas" { return false; }
    let (verb, more) = rest.split_once(' ').unwrap_or((rest, ""));
    view::order(room, verb, more, window, cx);
    cx.notify();
    true
}
