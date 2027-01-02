//! The user's agents in the window (`Sources/Agents`, `Room/RailCrew.swift`): their page, the chat and the form of each, their
//! rows in the bar, the helpers a task launches and the @ of the composer. What they do is in `core/src/crew`.
pub(crate) mod avatar;
pub mod badge;
pub mod bands;
mod board;
mod board_view;
pub(crate) mod bits;
mod chat;
#[cfg(feature = "puppet")]
mod demo;
pub(crate) mod dock;
mod form;
pub mod forms;
mod gifs;
pub mod helpers;
mod hovercard;
mod list;
mod loom;
pub mod squad;
pub mod team;
mod solid;
mod typist;
pub(crate) mod templates;
pub mod mention;
pub(crate) mod panel;
pub mod pending;
pub(crate) mod about;
pub(crate) mod access;
pub mod rail;
#[cfg(test)]
mod tests;

pub use avatar::face;
pub use panel::{leave, page as helper_page};
pub use chat::recover;

use crate::{feel::{Moving, smooth}, room::Room, sides::{self, geometry::CORNER}, speech::tip::{Edge, tip}, stage};
use bruh_core::{crew::Profile, model::Client};
use bruh_figure::Mood;
use bruh_system::chime::{Chime, Timbre};
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use std::collections::{HashMap, HashSet};

/// How far a page comes from: the list is on the left and what it opens, on the right.
const AWAY: f32 = 38.0;
/// The widest the column of these pages gets in the big window.
const WIDE: f32 = 560.0;
/// The templates go in a grid, which takes more.
const GRID: f32 = 780.0;

#[derive(Clone, Default, PartialEq, Debug)]
pub enum At { #[default] List, Chat(String), Helper(String), Form, /// The form of a group.
    Band }

pub struct Fields {
    search: Entity<InputState>,
    template_search: Entity<InputState>,
    pub message: Entity<TextareaState>, pub name: Entity<InputState>, pub role: Entity<TextareaState>, pub limits: Entity<TextareaState>, pub soul: Entity<TextareaState>, pub word: Entity<TextareaState>,
    /// The word to one of the ones at work, in its row.
    tell: Entity<InputState>,
    /// The name of a group.
    band: Entity<InputState>,
    /// What it remembers, and what it is for.
    memory: Entity<TextareaState>, goal: Entity<TextareaState>,
}

/// Where a page that grows is. Each page has its own: the chat of an agent and its helper are seen side by side, and with one
/// place for both the shorter one dragged the other up to where it ended, at every frame.
#[derive(Default)]
struct End { scroll: ScrollHandle, held: Option<(usize, usize)>,
    /// How far down each message of the user is, by its id, as it was last drawn: the guide of the chat reads it.
    spots: std::rc::Rc<std::cell::RefCell<HashMap<String, f32>>>,
    /// The message to go to once it is drawn, and how many frames it is waited for.
    going: Option<(String, u8)> }
impl End {
    /// Goes to the end when what it holds changed and the end was already in sight, or when `mine`: who reads further up stays there.
    fn follow(&mut self, held: (usize, usize), mine: bool) -> ScrollHandle {
        if self.held != Some(held) {
            let left = f32::from(self.scroll.max_offset().y) + f32::from(self.scroll.offset().y);
            if to_end(self.held, held, mine, left) { self.scroll.scroll_to_bottom(); }
            self.held = Some(held);
        }
        self.scroll.clone()
    }
}
/// How far from its end a page still counts as being there.
const NEAR: f32 = 60.0;
/// `was` and `now` are what the page holds: its messages and the length of the last one. `left` is what there is under what is seen.
fn to_end(was: Option<(usize, usize)>, now: (usize, usize), mine: bool, left: f32) -> bool {
    was.is_none_or(|was| was != now && (mine && was.0 < now.0 || left < NEAR))
}
#[cfg(test)]
mod scroll_tests {
    use super::to_end;
    #[test]
    fn a_page_goes_to_its_end_only_when_that_is_where_one_is() {
        // Just opened.
        assert!(to_end(None, (4, 100), false, 900.0));
        // It writes: with the end in sight it is followed, and who reads further up is left there.
        assert!(to_end(Some((4, 100)), (4, 180), false, 10.0));
        assert!(!to_end(Some((4, 100)), (4, 180), false, 300.0));
        // Its answer, or that of its helper, does not take one down either; one's own message does.
        assert!(!to_end(Some((4, 100)), (5, 40), false, 300.0));
        assert!(to_end(Some((4, 100)), (5, 40), true, 300.0));
        // The last message is still one's own while it thinks: moving the wheel is not fought.
        assert!(!to_end(Some((5, 40)), (5, 60), true, 300.0));
        assert!(!to_end(Some((5, 40)), (5, 40), true, 0.0));
    }
}

#[derive(Default)]
pub struct State {
    pub at: At, from: At, to: At, turn: Moving,
    templates: bool, category: usize, gallery: templates::State,
    picking: bool, stickers: gifs::Stickers,
    fields: Option<Fields>, _subs: Vec<Subscription>,
    faces: avatar::Faces,
    /// The agent of the form: what the menus chose. The words are in the fields.
    pub draft: Profile,
    band: bands::Draft,
    /// The light of the rows of a group in the environment, and of the subagents of each of its agents.
    squad: Option<Entity<crate::feel::RowLight>>, squads: HashMap<String, Entity<crate::feel::RowLight>>,
    /// The light of what is pending.
    duties: Option<Entity<crate::feel::RowLight>>,
    problem: String, removing: bool,
    /// Whose full access is being explained before it is given.
    daring: Option<access::Whose>,
    clearing: bool,
    said: Option<bruh_lang::Lang>,
    /// The messages in sight of a chat, and where each page is.
    shown: usize, ends: HashMap<String, End>,
    /// What was half written to each agent and what was attached to it.
    drafts: HashMap<String, String>, files: HashMap<String, Vec<String>>,
    /// The message each one is being answered, and the message whose bar stays out while its menu is open.
    cited: HashMap<String, crate::speech::Quote>, barred: Option<String>,
    /// The message whose bar is out, and what takes it away a moment after the pointer leaves both.
    over: Option<String>, near: [bool; 2], leaving: Option<Task<()>>,
    rail: rail::State, dock: dock::State, board: board_view::State,
    /// The helper whose chat is in the place of its conversation.
    pub inside: Option<String>,
    /// It has the keyboard while it is there: the field that had it is not drawn, and Escape would reach nobody.
    seat: Option<FocusHandle>,
    /// The page a helper was opened from, and how wide its page was drawn.
    behind: Option<At>, wide: std::rc::Rc<std::cell::Cell<f32>>,
    pub team: team::State,
    pub mention: mention::State,
    working: HashSet<String>, offered: Option<[usize; 7]>,
}

impl State {
    pub fn dock_mouth(&self) -> sides::shell::Mouth { self.dock.mouth.clone() }
    pub fn fields(&self) -> Option<&Fields> { self.fields.as_ref() }
}

pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let area = |rows: (usize, usize), hint: &'static str, sends: bool, window: &mut Window, cx: &mut Context<Room>| cx.new(|cx| {
        let area = TextareaState::new(window, cx).auto_grow(rows.0, rows.1).placeholder(hint);
        if sends { area.submit_on_enter(true) } else { area }
    });
    let fields = Fields {
        template_search: cx.new(|cx| InputState::new(window, cx).placeholder(t!("Buscar plantillas"))),
        search: cx.new(|cx| InputState::new(window, cx).placeholder(t!("Buscar GIF"))),
        message: area((1, 3), t!("Mensaje"), true, window, cx),
        name: cx.new(|cx| InputState::new(window, cx).placeholder(t!("nombre"))),
        role: area((2, 4), "", false, window, cx),
        limits: area((2, 5), "", false, window, cx),
        soul: area((3, 10), "", false, window, cx),
        word: area((1, 4), t!("Decirle algo"), true, window, cx),
        tell: cx.new(|cx| InputState::new(window, cx).placeholder(t!("Decirle algo"))),
        band: cx.new(|cx| InputState::new(window, cx).placeholder(t!("Nombre del grupo"))),
        memory: area((2, 8), "", false, window, cx),
        goal: area((1, 5), "", false, window, cx),
    };
    let subs = vec![
        cx.subscribe_in(&fields.template_search, window, |_, _, event: &InputEvent, _, cx| if matches!(event, InputEvent::Change) { cx.notify(); }),
        cx.subscribe_in(&fields.search, window, |room, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => gifs::first(room, window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        }),
        cx.subscribe_in(&fields.message, window, |room, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { shift: false, .. } => chat::send(room, window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        }),
        cx.subscribe_in(&fields.name, window, |room, _, event: &InputEvent, window, cx| if matches!(event, InputEvent::PressEnter { .. }) { form::save(room, window, cx) }),
        cx.subscribe_in(&fields.band, window, |room, _, event: &InputEvent, window, cx| if matches!(event, InputEvent::PressEnter { .. }) { bands::save(room, window, cx) }),
        cx.subscribe_in(&fields.tell, window, |room, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => board_view::tell(room, window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        }),
        cx.subscribe_in(&fields.word, window, |room, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { shift: false, .. } => panel::tell(room, window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        }),
    ];
    let c = &mut room.parts.crew;
    (c.fields, c._subs, c.shown) = (Some(fields), subs, chat::PAGE);
    avatar::start(room, window, cx);
    offer(room);
}

/// The logo of a client as the picture of a row of a menu.
pub(crate) fn mark(client: Client) -> Option<crate::typing::menu::Logo> { Some(std::rc::Rc::new(move |size, _, _| crate::typing::controls::logo(client, size * 0.9375).into_any_element())) }
/// The models offered of one client, or of all, with what each is called.
pub(crate) fn offered(room: &Room) -> Vec<(Client, bruh_core::catalog::ModelOption)> { crate::typing::catalog::offered(room.parts.clients.lists(), &room.parts.clients.missing) }
/// The ones a name can mean, as «Opus» or «astra». What Antigravity or Devin lends from other houses is chosen by hand in the picker:
/// by its name it would take the place of that house's own, with another client and another limit.
pub(crate) fn by_name(all: Vec<(Client, bruh_core::catalog::ModelOption)>) -> Vec<(Client, String)> {
    all.into_iter().filter(|(client, model)| {
        !bruh_core::catalog::lent(*client, &model.id)
            && !(*client == Client::Devin && ["claude-", "gpt-", "gemini-", "grok-"].iter().any(|p| model.id.to_lowercase().starts_with(p)))
    }).map(|(client, model)| (client, model.id)).collect()
}

/// Models are offered to the tool that launches helpers, once they are known.
fn offer(room: &mut Room) {
    let (lists, missing) = (room.parts.clients.lists(), &room.parts.clients.missing);
    // Working them out reads the lists, so it is done again only when one of them changed.
    let now = [lists.codex.len(), lists.grok.len(), lists.opencode.len(), lists.antigravity.len(), lists.devin.len(), lists.claude.len(), missing.len()];
    if room.parts.crew.offered == Some(now) { return; }
    let offered = by_name(crate::typing::catalog::offered(lists, missing));
    room.parts.crew.offered = Some(now);
    room.desk.offer_models(offered);
}

/// Something of the desk changed: what ended is told, and what is gone is left.
pub fn changed(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    offer(room);
    badge::see(room, window);
    let now: HashSet<String> = room.desk.read(|s| s.crew.live.keys().cloned().collect());
    let ended: Vec<String> = room.parts.crew.working.difference(&now).cloned().collect();
    room.parts.crew.working = now;
    for id in ended {
        if let Some(tone) = room.desk.read(|s| s.crew.member(bruh_core::crew::owner(&id)).map(|m| avatar::guise(&m.profile))) { avatar::poke(room, tone); }
        // How it ended: the last thing it said.
        let last = room.desk.read(|s| s.crew.member(&id).and_then(|m| m.ended(&id).filter(|i| !i.mine && i.ran.as_ref().is_none_or(|r| r.quiet == 0)).map(|i| (i.failed, i.text.clone(), m.profile.sound.clone(), m.profile.tone.unwrap_or(0)))));
        let Some((failed, _, sound, tone)) = last.filter(|(_, text, ..)| text != "Tarea cancelada.") else { continue };
        if failed { room.body.chimes.play(Chime::Fail) } else if sound != bruh_core::crew::SILENT { room.body.chimes.play(Chime::Agent(Timbre::of(&sound, tone))) }
        crate::float::react(room, if failed { Mood::Unsure } else { Mood::Delighted }, cx);
    }
    if let At::Chat(id) = &room.parts.crew.at { if room.desk.read(|s| s.crew.member(id).is_none() || bruh_core::crew::talk_of(id).is_some_and(|t| s.chat(t).is_none())) { go(room, At::List, window, cx); } }
}
pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> { offer(room); follow(room, window, cx); None }
/// The fields keep the hint they were made with, so it is written again when the language changes.
fn follow(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let lang = bruh_lang::now();
    if room.parts.crew.said == Some(lang) { return; }
    let Some(fields) = &room.parts.crew.fields else { return };
    fields.template_search.update(cx, |f, cx| f.set_placeholder(t!("Buscar plantillas"), window, cx));
    fields.search.update(cx, |f, cx| f.set_placeholder(t!("Buscar GIF"), window, cx));
    fields.band.update(cx, |f, cx| f.set_placeholder(t!("Nombre del grupo"), window, cx));
    let (message, name, word) = (fields.message.clone(), fields.name.clone(), fields.word.clone());
    let hint: String = match &room.parts.crew.at {
        At::Chat(id) => { let who = room.desk.read(|s| s.crew.member(id).map(|m| m.profile.name.clone())).unwrap_or_default(); tf!("Mensaje para {name}", name = who) }
        _ => t!("Mensaje").into(),
    };
    room.parts.crew.said = Some(lang);
    message.update(cx, |f, cx| f.set_placeholder(hint, window, cx));
    name.update(cx, |f, cx| f.set_placeholder(t!("nombre"), window, cx));
    word.update(cx, |f, cx| f.set_placeholder(t!("Decirle algo"), window, cx));
}
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool { demo::order(room, what, rest, window, cx) }

/// Stops the agent or the helper in front. `true` when one was at work.
pub fn halt(room: &mut Room) -> bool {
    if let Some(id) = helpers::inside(room) { let works = room.desk.read(|s| s.crew.helpers.find(&id).is_some_and(|(_, h)| h.working())); if works { room.desk.stop_helper(&id); } return works; }
    match room.parts.crew.at.clone() {
        At::Chat(id) if room.desk.read(|s| s.crew.live.contains_key(&id)) => { room.desk.cancel_agent(&id); true }
        At::Helper(id) if room.desk.read(|s| s.crew.helpers.find(&id).is_some()) => { room.desk.stop_helper(&id); true }
        _ => false,
    }
}
/// Stops an agent everywhere it is.
pub(super) fn halt_all(room: &Room, agent: &str) {
    let all: Vec<String> = room.desk.read(|s| s.crew.runs(agent).map(|r| r.0.clone()).collect());
    for who in all { room.desk.cancel_agent(&who); }
}
/// Another page of the three.
pub fn go(room: &mut Room, at: At, window: &mut Window, cx: &mut Context<Room>) {
    let old = room.parts.crew.at.clone();
    if old != at {
        let Some(fields) = &room.parts.crew.fields else { return };
        let message = fields.message.clone();
        // Each agent keeps what was half written to it.
        if let At::Chat(id) = &old { let text = message.read(cx).value().to_string(); room.parts.crew.drafts.insert(id.clone(), text); }
        if let At::Chat(id) = &at {
            let text = room.parts.crew.drafts.remove(id).unwrap_or_default();
            let name = room.desk.read(|s| s.crew.member(id).map(|m| m.profile.name.clone())).unwrap_or_default();
            message.update(cx, |f, cx| { f.set_value(text, window, cx); f.set_placeholder(tf!("Mensaje para {name}", name = name), window, cx); f.focus(window, cx); });
            room.parts.crew.shown = chat::PAGE;
            // It opens at its end.
            for roomy in [true, false] { room.parts.crew.ends.remove(&chat::place(id, roomy)); }
        }
        let c = &mut room.parts.crew;
        c.picking = false;
        c.board.quiet();
        (c.problem, c.removing, c.clearing, c.daring, c.at) = (String::new(), false, false, None, at);
    }
    badge::see(room, window);
    cx.notify();
}

/// The form, with that agent in it or with a new one.
pub fn edit(room: &mut Room, profile: Profile, window: &mut Window, cx: &mut Context<Room>) {
    let Some(f) = &room.parts.crew.fields else { return };
    let new = room.desk.read(|s| s.crew.member(&profile.id).is_none());
    for (field, text) in [(&f.role, &profile.role), (&f.limits, &profile.limits), (&f.soul, &profile.soul)] { let text = text.clone(); field.update(cx, |f, cx| f.set_value(text, window, cx)); }
    let name = profile.name.clone();
    f.name.clone().update(cx, |f, cx| { f.set_value(name, window, cx); if new { f.focus(window, cx); } });
    room.parts.crew.draft = profile;
    crate::clients::load_skills(room, false, cx);
    // From the form of one agent to that of another, the page starts over.
    if room.parts.crew.at == At::Form { room.parts.crew.at = At::List; }
    go(room, At::Form, window, cx);
}

/// The chat where what is done in that place is told: an automation has none of its own.
pub fn front(who: &str) -> String { if bruh_core::crew::routine_of(who).is_some() { bruh_core::crew::owner(who).to_owned() } else { who.to_owned() } }
/// The agents' page, on that agent.
pub fn open(room: &mut Room, id: String, window: &mut Window, cx: &mut Context<Room>) {
    go(room, At::Chat(front(&id)), window, cx);
    stage::open(room, stage::Page::Agents, window, cx);
    badge::see(room, window);
}

impl Room {
    /// The agents' page, on their list.
    pub fn show_agents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The bar goes with the page.
        if self.bar_divided() { self.take_lane(crate::room::rail::split::Lane::Agents, cx); }
        go(self, At::List, window, cx);
        stage::open(self, stage::Page::Agents, window, cx);
    }
    /// The form of a new agent.
    pub fn create_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        edit(self, Profile::default(), window, cx);
        stage::open(self, stage::Page::Agents, window, cx);
    }
}

/// «Claude · Automático», «Claude Opus 5.6», «GPT-6.2 Sol».
pub fn model_name(client: Client, model: &str) -> String {
    if model.is_empty() { return tf!("{client} · Automático", client = client.name()); }
    let name = bruh_core::model::nice(model);
    if client == Client::Claude && !name.starts_with("Claude") { format!("Claude {name}") } else { name }
}
/// What is asked in that conversation: what it asks itself, and what the agents called from it ask.
pub fn asked_in(s: &bruh_core::desk::State, a: &bruh_core::model::Approval, chat: &str) -> bool {
    a.chat == chat || a.chat.strip_prefix(bruh_core::crew::ASKS).is_some_and(|agent| s.crew.live.get(agent.split('/').next().unwrap_or(agent)).is_some_and(|r| r.task.talk.as_deref() == Some(chat)))
}
/// Something is still going on in the conversation besides its own turn.
pub fn busy_for(s: &bruh_core::desk::State, chat: &str) -> bool { s.crew.live.values().any(|r| r.task.talk.as_deref() == Some(chat)) || s.approvals.iter().any(|a| asked_in(s, a, chat)) }
/// What it is doing in one word, as the head of its chat and the rail say it.
pub fn doing_word(activity: &str) -> &str {
    match activity { "Pensando" | "Escribiendo" => activity, other => crate::float::acting(other).title() }
}
/// What it runs on and where, in a line.
pub fn summary(p: &Profile) -> String {
    let mut all = vec![model_name(p.client, &p.model)];
    if !p.effort.is_empty() { all.push(crate::typing::catalog::label(&p.effort).into()); }
    all.push(match &p.folder { Some(f) => format!("#{}", crate::remote::name_of(f)), None => t!("Proyecto del chat").into() });
    if !p.can_edit { all.push(t!("Solo lectura").into()); } else if let Some(access) = p.access { all.push(access.name().into()); }
    all.join(" · ")
}

/// The page in the card and in the big window, crossing with the one that leaves.
pub fn page(room: &mut Room, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let still = cx.reduce_motion();
    let c = &mut room.parts.crew;
    if c.at != c.to {
        c.from = std::mem::replace(&mut c.to, c.at.clone());
        c.turn.jump(0.0);
        if still { c.turn.jump(1.0) } else { c.turn.to(1.0, smooth(0.2)) }
    }
    let t = if c.turn.goal() == 0.0 { 1.0 } else { c.turn.value().clamp(0.0, 1.0) };
    let moving = c.turn.moving() && t < 0.999;
    if moving { window.request_animation_frame(); }
    let (from, to) = (c.from.clone(), c.to.clone());
    let side = |at: &At| if *at == At::List { -1.0 } else { 1.0 };
    let mut body = div().relative().size_full().overflow_hidden();
    if moving {
        let old = sheet(room, &from, roomy, window, cx);
        body = body.child(div().absolute().top_0().bottom_0().w_full().left(px(if still { 0.0 } else { side(&from) * AWAY * t })).opacity(1.0 - t).child(old));
    }
    let now = sheet(room, &to, roomy, window, cx);
    body.child(div().absolute().top_0().bottom_0().w_full().left(px(if still || !moving { 0.0 } else { side(&to) * AWAY * (1.0 - t) })).opacity(if moving { t } else { 1.0 }).child(now)).into_any_element()
}

fn sheet(room: &mut Room, at: &At, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    // The chat of an agent has its face over it instead of a header.
    if let At::Chat(id) = at { return chat::page(room, id, roomy, window, cx); }
    if let At::Helper(id) = at { return panel::page(room, id, window, cx); }
    let head = header(room, at, roomy, cx);
    let content = match at { At::List => list::page(room, window, cx), At::Band => bands::form(room, window, cx), _ => form::page(room, window, cx) };
    div().size_full().flex().flex_col().p(px(14.0)).pt(px(if roomy { crate::sides::geometry::ROUND } else { 14.0 })).child(head)
        .child(div().flex_1().min_h_0().pt(px(10.0)).flex().flex_col().items_center().child(div().w_full().max_w(px(if roomy && *at == At::List && room.parts.crew.templates { GRID } else if roomy { WIDE } else { 4000.0 })).flex_1().min_h_0().flex().flex_col().child(content)))
        .into_any_element()
}

/// The room the buttons of the window take at each side of a header, in the big one.
pub fn margins(room: &Room, roomy: bool) -> (f32, f32) {
    // Over the music and the inbox there is no panel, nor its button.
    let button = if crate::sides::alone(room) { 0.0 } else { 1.0 - room.parts.sides.panel.value().clamp(0.0, 1.0) };
    let beside = if sides::list_beside(room) { sides::geometry::SECOND } else { 0.0 };
    if roomy { (sides::shell::lead(room), (CORNER + beside) * button) } else { (0.0, 0.0) }
}

fn header(room: &mut Room, at: &At, roomy: bool, cx: &mut Context<Room>) -> AnyElement {
    let (left, right) = margins(room, roomy);
    let list = *at == At::List;
    let says = if list { t!("Volver al chat") } else { t!("Volver a Agentes") };
    let back = tip("tip agents-back", says).edge(Edge::Leading).below().child(crate::sides::back("agents-back", says, cx).on_click(cx.listener(move |room, _, window, cx| if list { stage::open(room, stage::Page::Chat, window, cx) } else { go(room, At::List, window, cx) })));
    let line = div().id("agents-head").h(px(30.0)).flex_none().w_full().relative().flex().items_center().justify_center().pl(px(left)).pr(px(right));
    let line = if roomy { line.window_control_area(WindowControlArea::Drag).on_mouse_down(MouseButton::Left, |e, window, _| if e.click_count == 2 { window.titlebar_double_click() } else { window.start_window_move() }) } else { line };
    // With no way back at its left, the name goes where that of every page is; with it, in the middle whatever is at its sides.
    if sides::trail::alone(room) { return line.justify_start().child(div().text_size(crate::look::text::LEAD).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Agentes"))).into_any_element(); }
    line.when(!sides::trail::alone(room), |d| d.child(div().absolute().left(px(left)).child(back))).child(div().absolute().inset_0().flex().items_center().justify_center().text_size(px(13.0)).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Agentes"))).into_any_element()
}

