//! The two sides of the window: the list of conversations and the panels, and how the room opens and changes. The list is drawn in
//! `room/rail.rs` and the panels in `room/panel.rs`; here is what they keep and how it moves, from `Sources/Room/`.
pub mod dust;
pub mod doors;
pub mod geometry;
pub mod lights;
pub mod list;
pub mod logo;
pub mod marks;
pub mod shell;
pub mod trail;
pub use lights::{LIGHTS, lights};
pub use crate::room::state_mark_shape;

use crate::speech::tip::Named as _;
use crate::{hotkeys::{self, Act}, feel::{Moving, RowLight}, look::*, room::{Room, Side}};
use bruh_core::desk::Status;
use futures::{StreamExt, channel::mpsc};
use gpui::{prelude::*, *};
use gpui_component::{input::{InputEvent, InputState}};
use dust::{CALM, LONG};
use std::{cell::Cell, collections::{HashMap, HashSet}, path::PathBuf, rc::Rc, sync::Arc, time::{Duration, Instant}};

actions!(sides, [ToggleRail, SwapLane, ShowChanges, OpenSettings]);

/// A conversation that was erased and is still leaving: the picture of its question, if it could be drawn in time.
#[derive(Clone)]
pub struct Gone { pub entry: list::Entry, pub since: Instant, pub dust: Option<Arc<dust::Dust>>, /// The room it had, to close it.
    pub tall: f32, /// It was asked in the page of the chat, not in the bar.
    pub page: bool, /// Held at one moment, to look at it.
    pub fixed: Option<f32> }
impl Gone {
    pub fn progress(&self, still: bool) -> f32 { self.fixed.unwrap_or_else(|| (self.since.elapsed().as_secs_f32() / if still || self.dust.is_none() { CALM } else { LONG }).clamp(0.0, 1.0)) }
}
/// The change of the desk, the words and the moment; then the line under each conversation.
type Paged = ((u64, String, i64), Rc<HashMap<String, SharedString>>);

/// Cached sidebar projection keyed by version, query and ordering so unchanged frames avoid re-scanning and sorting.
#[derive(Default)]
pub struct RailCache {
    pub entries_key: u64,
    pub entries: Rc<Vec<list::Entry>>,
    pub cut: usize,
    pub recent_key: u64,
    pub held: Rc<Vec<list::Entry>>,
    pub newest: Rc<Vec<list::Entry>>,
    pub groups_key: u64,
    pub groups: Rc<Vec<(Option<String>, Vec<list::Entry>)>>,
}

/// The strip of the bar: where it is, since when a hand has it and how fast it goes.
#[derive(Default)]
pub struct Slide { pub at: Moving, pub held: Option<Instant>, pub speed: f32, pub spent: Option<Instant>, pub fixed: bool }
/// Whether it lands on the music: a push decides it, and without one the nearest does. `speed` is in points an event.
pub fn lands(at: f32, speed: f32) -> bool { if speed.abs() > 5.0 { speed > 0.0 } else { at > 0.5 } }

/// Interactive state of the Context card inside the Environment column.
#[derive(Default)]
pub struct ContextUi {
    /// Chat id the interaction state belongs to (cleared when switching threads).
    pub chat: Option<String>,
    /// What the pointer is on, in the grid or in the list.
    pub hovered: Option<bruh_core::makeup::Fill>,
    /// The one that shows what it is made of.
    pub opened: Option<bruh_core::makeup::Fill>,
    /// Subtle collapsed mode: keeps only the header and the grid visible.
    pub collapsed: bool,
}

/// Active tab inside the full-page `View all threads` (`Page::Threads`) browser.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThreadsTab { #[default] Mine, All, Archived }

/// Brief undo banner shown after manually settling or reopening a thread.
#[derive(Clone, Debug)]
pub struct SettledToast {
    pub chat_id: String,
    pub title: String,
    pub settled: bool,
    pub seq: u64,
}

/// What a row of the list of threads opens beside it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Front { Talk(String), Agent(String) }
/// The one that is in front now, if it is one of those.
pub fn front(room: &Room) -> Option<Front> {
    use crate::{crew::At, stage::Page};
    match (room.parts.stage.page, &room.parts.crew.at) {
        (Page::Chat, _) => room.chat.clone().map(Front::Talk),
        (Page::Agents, At::Chat(id)) => Some(Front::Agent(bruh_core::crew::owner(id).to_owned())),
        _ => None,
    }
}
/// Whether the list of threads stands beside the one in front: only while it is the one that was opened from it.
pub fn list_beside(room: &Room) -> bool { room.parts.sides.listed.is_some() && room.parts.sides.listed == front(room) }
/// How wide the page is, without the bar nor the frame.
fn page_width(window: &Window, room: &Room) -> f32 {
    let s = &room.parts.sides;
    let taken = if s.rail_on() && !s.floating { geometry::BAR + geometry::inset() } else { 2.0 * geometry::inset() };
    f32::from(window.viewport_size().width) - taken
}
/// Opens one of the page of the threads at the side of its list. In a window with no room for both it has the page for itself.
pub fn open_beside(room: &mut Room, who: Front, window: &mut Window, cx: &mut Context<Room>) {
    use crate::stage::Page;
    let wide = page_width(window, room);
    let whole = room.parts.stage.page == Page::Threads;
    if room.divided() && matches!(who, Front::Talk(_)) { room.join(cx); }
    match &who {
        Front::Talk(id) => room.show(Some(id.clone()), window, cx),
        Front::Agent(id) => crate::crew::open(room, id.clone(), window, cx),
    }
    if geometry::list_width(wide, false) <= 0.0 { room.parts.sides.listed = None; return cx.notify(); }
    // The panel it had waits where there is no room for the three, and is not taken as shut by the user.
    room.follow_front(cx);
    if room.side.is_some() && geometry::list_width(wide, true) <= 0.0 { room.parts.sides.waits = true; room.side = None; }
    crate::card::land(room);
    let s = &mut room.parts.sides;
    s.listed = Some(who);
    // The list had the whole page: it gives way to the one that comes.
    if whole { s.list.jump(wide); }
    cx.notify();
}
/// The one in front has the page for itself again, with the panel it had.
pub fn alone_again(room: &mut Room, cx: &mut Context<Room>) {
    if room.parts.sides.listed.take().is_none() { return; }
    if std::mem::take(&mut room.parts.sides.waits) { room.switch_panel(cx); }
    cx.notify();
}
/// The surroundings do not fit beside the list and its thread.
pub fn place_waits(room: &Room, window: &Window) -> bool { list_beside(room) && geometry::list_width(page_width(window, room), true) <= 0.0 }

/// What this part keeps in the window.
pub struct State {
    pub marks: marks::Marks, saver: Option<mpsc::UnboundedSender<marks::Marks>>,
    /// How much of the bar and of the panel has come in, and how wide the panel is.
    /// Where the user was when the bar was called over the chat, while it is there.
    peek: Option<(Option<String>, crate::stage::Page)>,
    pub rail: Moving, pub panel: Moving, pub width: Moving,
    /// Where the strip of the bar is, from the conversations to the music.
    pub slide: Slide,
    /// How much of the surroundings has come in.
    pub place_in: Moving,
    /// The surroundings of a divided chat, which float over their thread.
    pub lantern: crate::room::Lantern,
    /// What the panel draws. Closing, it stays in sight until it is gone.
    pub drawn: Option<Side>, seen: Option<Side>,
    /// The line of the panel is held, this far from its edge.
    pub dragging: Option<f32>,
    /// How far past its limit the edge of the panel is being pushed, and at what height the pointer is.
    pub past: f32, pub past_at: f32,
    pub floating: bool, /// The canvas has the whole window, and the bar is away.
    whole: bool,
    /// What was beside the chat when the music or the inbox took the window.
    pub hushed: Option<Option<Side>>,
    /// The language its fields were last written in: they are made once and have to follow.
    said: Option<bruh_lang::Lang>,
    /// The card of the conversation under the pointer.
    pub about: crate::crew::about::State,
    pub hot: Option<String>, pub searching: bool, pub search: Option<Entity<InputState>>,
    pub rename: Option<Entity<InputState>>, pub renaming: Option<String>, /// It is being written in the title of the chat, not in its row.
    pub heading: bool, /// The open one, marked as not read: it stays so until it is opened again.
    pub unread: Option<String>, pub erasing: Option<String>, pub gone: Vec<Gone>,
    /// Active sidebar thread filters (`Project`, `PR status`, `Settled`).
    pub filters: list::ThreadFilters,
    /// Inline input for creating or renaming a custom sidebar folder.
    pub creating_folder: bool,
    pub renaming_folder: Option<String>,
    pub folder_input: Option<Entity<InputState>>,
    /// Brief undo toast shown after manually marking a thread as Settled / Reopened.
    pub settled_toast: Option<SettledToast>,
    pub settled_toast_seq: u64,
    /// State for the full-page `View all threads` (`Page::Threads`) screen.
    pub threads_tab: ThreadsTab,
    pub threads_hide_auto: bool,
    pub threads_searching: bool,
    pub threads_search: Option<Entity<InputState>>,
    pub threads_folded: HashSet<String>,
    /// The one that was opened from the list of threads, which stays beside it, how wide the list is there and whether the panel
    /// of that one waits for room.
    pub listed: Option<Front>, pub list: Moving, pub waits: bool,
    /// The way back and forward.
    pub trail: trail::Trail,
    /// The projects and parts that show all they have.
    pub wide: HashSet<String>,
    /// The folded projects that keep in sight what is at work in them.
    pub tucked: HashSet<String>,
    /// When each of those was last seen open.
    pub lately: std::collections::HashMap<String, std::time::Instant>,
    /// The picture of the question being asked, by conversation and by whether it is the narrow one.
    pub ready: Option<(String, bool, Arc<dust::Dust>)>, pub drawing: Option<(String, bool, u32)>,
    /// The conversation the page of the chat asks about before erasing.
    pub asking: Option<String>,
    /// Where the conversation being carried would go.
    pub target: Option<String>,
    /// How wide each question was drawn, where the grains of the list being made are drawn, and the field of the page.
    pub slim_width: Rc<Cell<f32>>, pub page_width: Rc<Cell<f32>>, pub ash: dust::Ash, pub page_search: Option<Entity<InputState>>,
    /// What the page of conversations found, and the question it answers.
    pub paged: std::cell::RefCell<Option<Paged>>,
    /// Cached sidebar entries and list projections keyed by desk version, query and ordering.
    pub rail_cache: std::cell::RefCell<RailCache>,
    pub lights: HashMap<String, Entity<RowLight>>,
    /// The picture of each project, once looked for.
    pub logos: HashMap<String, Option<std::sync::Arc<RenderImage>>>,
    
    /// The changes of the open project, for the home of the panel: files, added and removed.
    pub counts: Option<(String, u32, u32, u32)>, counting: Option<String>,
    /// Where the open conversation works, as the home of the panel tells it.
    pub place: Option<Place>,
    /// What goes on in the background, under them.
    pub jobs: crate::room::panel::jobs::Open,
    /// Which right-side panel each conversation last had open (removed when closed on that thread).
    pub panels: HashMap<String, Side>,
    /// Another conversation has just come to the front: its panel is there at once, without sliding in with what the other one had.
    pub turned: bool,
    /// The agent whose chat is in front. The panel is of what is in front: of an agent it shows its conversations, and of a conversation what it touches.
    pub agent: Option<String>,
    /// Groups of the list of threads that are folded.
    pub shut: HashSet<&'static str>,
    /// Capy-style right sidebar deck: tabs, split panes, closed history and launcher search per thread/agent.
    pub deck: crate::room::panel::deck::Deck,
    /// Interactive hover/selection state of the Context card inside Environment.
    pub context_ui: ContextUi,
    /// The settings, over the whole window.
    pub nav: crate::room::settings::Nav, covered: bool,
    /// Statuses made up to look at the list.
    pub fake: HashMap<String, Status>,
    /// The project being carried to another place.
    pub carried: Option<String>,
}
impl Default for State {
    fn default() -> State {
        State { whole: false, peek: None, about: Default::default(), said: None, slide: Slide::default(), marks: Default::default(), saver: None, rail: Moving::new(1.0), panel: Moving::new(0.0), place_in: Moving::new(0.0), lantern: Default::default(), width: Moving::new(372.0), drawn: None, seen: None, dragging: None, past: 0.0, past_at: 0.0, floating: false,
            hot: None, searching: false, search: None, rename: None, renaming: None, heading: false, unread: None, erasing: None, gone: vec![],
            filters: list::ThreadFilters::default(), creating_folder: false, renaming_folder: None, folder_input: None, settled_toast: None, settled_toast_seq: 0,
            threads_tab: ThreadsTab::Mine, threads_hide_auto: true, threads_searching: false, threads_search: None, threads_folded: HashSet::from(["settled".to_owned()]), listed: None, list: Moving::new(0.0), waits: false, trail: Default::default(),
            nav: Default::default(), covered: false, wide: HashSet::new(), tucked: HashSet::new(), lately: Default::default(), ready: None, drawing: None, asking: None, target: None, slim_width: Default::default(), page_width: Default::default(), ash: Default::default(), page_search: None, paged: Default::default(), rail_cache: Default::default(), lights: HashMap::new(), logos: HashMap::new(),
            counts: None, counting: None, place: None, hushed: None, jobs: Default::default(), panels: HashMap::new(), turned: false, agent: None, shut: HashSet::new(), deck: Default::default(), context_ui: ContextUi::default(), fake: HashMap::new(), carried: None }
    }
}
impl State {
    /// Keeps what changed, off the thread of the window.
    /// This conversation is in use: its hour begins again.
    pub fn touch(&mut self, id: &str) { self.marks.touch(id, bruh_core::model::now()); self.keep(); }
    /// Whether the bar is out. Over the chat it only comes when it is called, and that is not what the user chose for a wide window.
    pub fn rail_on(&self) -> bool { !self.whole && if self.floating { self.peek.is_some() } else { self.marks.rail } }
    pub fn keep(&mut self) { if let Some(s) = &self.saver { let _ = s.unbounded_send(self.marks.clone()); } }
    /// The surroundings are not in the panel: they go away on their own, also when they float over a divided chat.
    pub fn shut_place(&mut self) {
        self.lantern.open = false;
        if self.marks.place { self.marks.place = false; self.keep(); }
    }
    /// Hydrate per-thread and per-captain right-sidebar workspaces loaded from `barra.json`.
    fn loaded(&mut self, mut marks: marks::Marks, saver: mpsc::UnboundedSender<marks::Marks>, fresh: bool) {
        if fresh { marks.place = self.marks.place; }
        self.place_in.jump(if marks.place { 1.0 } else { 0.0 });
        self.deck.hydrate(&marks.workspaces);
        for (who, ws) in &marks.workspaces {
            if ws.open {
                self.panels.entry(who.clone()).or_insert_with(|| ws.active_side());
            }
        }
        let early = std::mem::replace(&mut self.marks, marks).used;
        self.saver = Some(saver);
        if !early.is_empty() { self.marks.used.extend(early); self.keep(); }
    }
    /// Keeps each project in its place. Not before what was kept is here, or it would be seated again from nothing.
    pub fn seat(&mut self, shown: &[String]) { if self.saver.is_some() && self.marks.seat(shown) { self.keep(); } }
    pub fn light(&mut self, key: &str, cx: &mut App) -> Entity<RowLight> { self.lights.entry(key.into()).or_insert_with(|| cx.new(|_| RowLight::new(9.0))).clone() }
    /// Whether a folded project only puts away what rests. Once something was at work in it this lasts until it is unfolded, so that
    /// the last one to end closes its own row and does not bring the others back.
    pub fn tuck(&mut self, key: &str, folded: bool, busy: bool) -> bool {
        if !folded { self.tucked.remove(key); return false; }
        if busy { self.tucked.insert(key.into()); }
        self.tucked.contains(key)
    }
    /// The settings that cover the window give back a chat with nothing beside it.
    pub fn forget_beside(&mut self) { self.put_beside(None); }
    /// What will be beside the chat once the settings leave.
    pub fn put_beside(&mut self, side: Option<Side>) { (self.seen, self.drawn) = (side, side); }
    /// What is beside the chat while the settings cover the window.
    pub fn beside(&self) -> Option<Side> { self.seen }
    /// A page of the browser goes over all that is drawn: it shows only while its panel is in sight, going with it.
    /// The settings take the whole window: what is under them is not drawn, since the window is glass and it would show through.
    pub fn hides_room(&self) -> bool { self.covered }
    /// Whether nothing of the sides goes over the page in the middle.
    pub fn clear(&self) -> bool { !self.covered && !(self.floating && self.rail.value() > 0.0) }
    pub fn shows_web(&self) -> bool { self.shows(Side::Web) }
    /// Whether that panel is drawn and nothing of the window goes over it: a view of the system would cover it.
    pub fn shows(&self, side: Side) -> bool { self.drawn == Some(side) && !self.covered && !(self.floating && self.rail.value() > 0.0) && self.panel.value() > 0.02 }
}

fn file(room: &Room) -> PathBuf { room.desk.home.join("barra.json") }

/// Once, with the window just made.
pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    // Once a minute, auto-archive any idle unpinned conversations past the configured inactivity window.
    cx.spawn_in(window, async move |this, cx| {
        use crate::room::BackIn as _;
        loop {
            cx.background_executor().timer(Duration::from_secs(60)).await;
            let alive = this.back_in(cx, |room, window, cx| {
                crate::archive::sweep_inactive(room, window, cx);
            });
            if alive.is_err() { return; }
        }
    }).detach();
    let me = cx.weak_entity();
    App::on_action(cx, move |_: &ToggleRail, cx| { let _ = me.update(cx, |room, cx| toggle_rail(room, cx)); });
    let me = cx.weak_entity();
    // With both in sight there is nothing to change, and the key writes what it writes.
    App::on_action(cx, move |_: &SwapLane, cx| if !me.update(cx, |room, cx| room.parts.stage.roomy() && room.swap_lane(cx)).unwrap_or(false) { cx.propagate(); });
    let me = cx.weak_entity();
    App::on_action(cx, move |_: &ShowChanges, cx| { let _ = me.update(cx, |room, cx| room.turn_to(Side::Changes, cx)); });

    let (me, main) = (cx.weak_entity(), window.window_handle());
    App::on_action(cx, move |_: &OpenSettings, cx| { let me = me.clone(); cx.defer(move |cx| { let _ = main.update(cx, |_, window, cx| me.update(cx, |room, cx| room.configure(None, window, cx))); }); });

    let search = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Buscar")));
    let rename = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Nombre")));
    let folder_input = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Nombre de la carpeta")));
    let threads_search = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Buscar hilos")));
    cx.subscribe(&search, |_, _, e: &InputEvent, cx| if matches!(e, InputEvent::Change) { cx.notify() }).detach();
    cx.subscribe(&threads_search, |_, _, e: &InputEvent, cx| if matches!(e, InputEvent::Change) { cx.notify() }).detach();
    cx.subscribe(&folder_input, |room, field, e: &InputEvent, cx| if matches!(e, InputEvent::PressEnter { .. } | InputEvent::Blur) {
        let name: String = field.read(cx).value().trim().chars().take(60).collect();
        let renaming = room.parts.sides.renaming_folder.take();
        let creating = std::mem::take(&mut room.parts.sides.creating_folder);
        if !name.is_empty() {
            if let Some(fid) = renaming {
                room.parts.sides.marks.rename_folder(&fid, &name);
                room.parts.sides.keep();
            } else if creating {
                if room.parts.sides.marks.create_folder(&name).is_some() {
                    room.parts.sides.marks.set_grouping(marks::GroupBy::Folders);
                    room.parts.sides.keep();
                }
            }
        }
        cx.notify();
    }).detach();
    // A name is kept with Enter and also on leaving its field.
    cx.subscribe(&rename, |room, field, e: &InputEvent, cx| if matches!(e, InputEvent::PressEnter { .. } | InputEvent::Blur) {
        let Some(id) = room.parts.sides.renaming.take() else { return };
        let name: String = field.read(cx).value().trim().chars().take(80).collect();
        if crate::canvas::named(room, &id, &name, cx) { return cx.notify(); }
        if !name.is_empty() { room.desk.edit(&id, |c| (c.title, c.named) = (name, true)); }
        cx.notify();
    }).detach();

    let at = file(room);
    let (save, mut saved) = mpsc::unbounded::<marks::Marks>();
    let (from, to) = (at.clone(), at);
    cx.background_executor().spawn(async move { while let Some(mut last) = saved.next().await { while let Ok(newer) = saved.try_recv() { last = newer; } last.write(&to); } }).detach();
    cx.spawn_in(window, async move |this, cx| {
        use crate::room::BackIn as _;
        let marks = cx.background_executor().spawn(async move { marks::Marks::read(&from) }).await;
        let _ = this.back_in(cx, |room, window, cx| {
            let fresh = room.chat.is_none();
            let s = &mut room.parts.sides;
            s.rail.jump(if marks.rail { 1.0 } else { 0.0 });
            s.loaded(marks, save, fresh);
            if room.chat.is_some() || room.parts.sides.agent.is_some() {
                room.parts.sides.turned = true;
                room.switch_panel(cx);
            }
            room.remote.marks(&room.parts.sides.marks);
            crate::archive::sweep_inactive(room, window, cx);
            cx.notify();
        });
    }).detach();
    let s = &mut room.parts.sides;
    (s.search, s.rename, s.folder_input, s.threads_search) = (Some(search), Some(rename), Some(folder_input), Some(threads_search));
    // What the phone opens is used, as what is opened here: the window keeps the hours.
    let (tell, mut deeds) = mpsc::unbounded::<crate::remote::Deed>();
    room.remote.on_deed(move |deed| { let _ = tell.unbounded_send(deed); });
    cx.spawn(async move |this, cx| while let Some(deed) = deeds.next().await {
        use crate::remote::Deed;
        let done = this.update(cx, |room, cx| {
            let (now, marks) = (bruh_core::model::now(), &mut room.parts.sides.marks);
            match deed {
                Deed::Used(id) => room.used(&id),
                Deed::Closed(id, true) => { marks.close(&id, now); room.parts.sides.keep(); }
                Deed::Closed(id, false) => {
                    marks.reopen(&id, now);
                    room.parts.sides.keep();
                    // It may be back from the archive: the notice that put it away no longer counts it.
                    room.parts.archive.auto_notice.retain(|n| n.id != id);
                }
                Deed::Gone(id) => { marks.forget(&id); room.parts.sides.keep(); }
            }
            cx.notify();
        });
        if done.is_err() { return; }
    }).detach();
    // A change of the marks is always followed by a drawing: from there the phone takes them.
    cx.observe_self(|room, _| room.remote.marks(&room.parts.sides.marks)).detach();
}

/// Something of the desk changed.
pub fn changed(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    // The open one was erased from the phone: nothing of it is left on screen.
    let lost = room.chat.as_deref().is_some_and(|id| !id.starts_with(bruh_core::crew::ASKS) && room.desk.read(|s| s.chat(id).is_none()));
    if lost { room.show(None, window, cx); }
}

/// A folder, the branch it is on and the files that tell the agents how to work in it.
#[derive(Clone, PartialEq)]
pub struct Place { pub folder: String, pub branch: String, pub rules: Vec<PathBuf>, /** What is to go up and to come down. */ pub up: usize, pub down: usize }
/// The folder the open conversation works in, or the one the new one will.
fn works_in(room: &Room) -> Option<String> { room.of(|c| c.copy.as_ref().map(|k| k.root.clone()).or_else(|| c.project.clone())).unwrap_or_else(|| room.new.folder()) }
/// A conversation with no folder: it has no surroundings to tell, and beside it goes only what it made. Those of a group are its agents.
pub fn loose(room: &Room) -> bool { room.parts.sides.agent.is_none() && works_in(room).is_none() && !crate::crew::bands::speaking(room) }
/// Whether it has surroundings to open. In the new interface every conversation has them: one with no folder chooses it there.
pub fn placed(room: &Room) -> bool { crate::interface::new() || !loose(room) }
/// Whether there is something for the button of the panel to open, or to shut.
/// Every conversation and agent can open the right-sidebar `+ New tab` launcher.
fn has_panel(_room: &Room) -> bool { true }
/// What the buttons of the corner take, when the panel and the surroundings are away.
pub fn corner_takes(room: &Room) -> f32 { (if has_panel(room) { geometry::CORNER } else { 0.0 }) + if placed(room) { geometry::SECOND } else { 0.0 } + if list_beside(room) { geometry::SECOND } else { 0.0 } }
/// The counts of the home of the panel and of the surroundings, looked for again every five seconds while one of them shows.
fn count_project(room: &mut Room, cx: &mut Context<Room>) {
    let folder = works_in(room);
    if room.parts.sides.counting == folder { return; }
    room.parts.sides.counting = folder.clone();
    let Some(folder) = folder else { return };
    cx.spawn(async move |this, cx| loop {
        let goes_on = this.update(cx, |room, _| {
            let s = &room.parts.sides;
            // Another project has its own count.
            if s.counting.as_ref() != Some(&folder) { return false; }
            let on = (s.drawn == Some(Side::Home) || s.lantern.open || s.place_in.goal() > 0.0) && works_in(room).as_ref() == Some(&folder);
            if !on { room.parts.sides.counting = None; }
            on
        });
        if !goes_on.unwrap_or(false) { return; }
        let of = folder.clone();
        // The same numbers as the tab over the field.
        let (said, rules) = cx.background_executor().spawn(async move {
            let of = std::path::Path::new(&of);
            (crate::typing::read_head(of), ["CLAUDE.md", "AGENTS.md", "GEMINI.md"].iter().map(|n| of.join(n)).filter(|p| p.is_file()).collect::<Vec<_>>())
        }).await;
        if this.update(cx, |room, cx| {
            let place = Some(Place { folder: folder.clone(), branch: said.branch.clone(), rules, up: said.up, down: said.down });
            if room.parts.sides.place != place { room.parts.sides.place = place; cx.notify(); }
            let next = Some((folder.clone(), said.files as u32, said.added as u32, said.removed as u32));
            if room.parts.sides.counts != next { room.parts.sides.counts = next; cx.notify(); }
        }).is_err() { return; }
        cx.background_executor().timer(Duration::from_secs(5)).await;
    }).detach();
}

/// The surroundings, on or off — independent column beside the chat (`place_slot`), never a tab in the right sidebar.
pub fn toggle_place(room: &mut Room, cx: &mut Context<Room>) {
    let who = room.whose();
    let s = &mut room.parts.sides;
    let opening = !s.marks.place;
    s.marks.surround(&who, opening);
    s.keep();
    if opening && room.side.is_some() {
        if let Some(ws) = room.parts.sides.deck.workspaces.get_mut(&who) {
            ws.expanded = None;
        }
        room.side = None;
    }
    cx.notify();
}
/// Open the independent `Entorno` column directly (e.g. from a pending ticket in the launcher).
pub fn open_place(room: &mut Room, cx: &mut Context<Room>) {
    let who = room.whose();
    let s = &mut room.parts.sides;
    s.marks.surround(&who, true);
    s.keep();
    if let Some(ws) = room.parts.sides.deck.workspaces.get_mut(&who) {
        ws.expanded = None;
    }
    room.side = None;
    cx.notify();
}
pub fn toggle_rail(room: &mut Room, cx: &mut Context<Room>) {
    // Over a canvas that has the whole window there is no bar: asking for it puts the chat beside the canvas, with the bar out.
    if crate::canvas::hosts(room) {
        crate::canvas::turn_lone(room, false, cx);
        room.parts.sides.whole = false;
        if room.parts.sides.rail_on() { return; }
    }
    let here = (room.chat.clone(), room.parts.stage.page);
    let s = &mut room.parts.sides;
    if s.floating { s.peek = if s.peek.is_some() { None } else { Some(here) } } else { s.marks.rail = !s.marks.rail; s.keep(); }
    let out = if s.floating { s.peek.is_some() } else { s.marks.rail };
    use bruh_system::chime::Chime;
    room.body.chimes.play(if out { Chime::Unfold } else { Chime::Fold });
    cx.notify();
}

fn chatting(room: &Room) -> bool { room.parts.stage.page == crate::stage::Page::Chat }
/// The pages with nothing beside them.
pub fn alone(room: &Room) -> bool { matches!(room.parts.stage.page, crate::stage::Page::Threads | crate::stage::Page::Music | crate::stage::Page::Inbox | crate::stage::Page::Automations | crate::stage::Page::Pulls | crate::stage::Page::Usage) }
/// Where everything is now. Called before the window is drawn.
fn tick(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let still = cx.reduce_motion();
    let total = f32::from(window.viewport_size().width);
    room.follow_front(cx);
    room.settle_own();
    let turned = std::mem::take(&mut room.parts.sides.turned);
    if turned { crate::web::address_of_front(room, window, cx); }
    // Automations live in the settings, and these cover the window: what is beside the chat stays as it was.
    if room.side == Some(Side::Routines) { (room.side, room.page) = (Some(Side::Settings), crate::room::settings::Page::Automations); }
    if !list_beside(room) { (room.parts.sides.listed, room.parts.sides.waits) = (None, false); }
    else if room.side.is_some() { room.parts.sides.waits = false; }
    trail::note(room);
    let placed = placed(room);
    let covered = room.side == Some(Side::Settings);
    room.parts.sides.covered = covered;
    // The music and the inbox have the window for themselves. What was beside the chat waits, and comes back with it; something opened from there, as
    // the terminal with its keys, takes the user to the chat, where it can be seen.
    let music = alone(room);
    if !music { room.parts.sides.hushed = None; }
    else if !covered {
        let before = *room.parts.sides.hushed.get_or_insert(room.side);
        if room.side.is_some() && room.side != before { room.parts.sides.hushed = None; room.parts.stage.page = crate::stage::Page::Chat; }
    }
    let music = alone(room);
    let side = if covered { room.parts.sides.seen } else if music { None } else { room.side };
    // Keep the active workspace's tab strip synchronized when `room.side` changes externally (shortcuts, links, puppet),
    // and persist per-thread / per-captain right-sidebar open/closed state, tabs, splits and folded sections.
    let who = room.whose();
    if let Some(s_side) = side.filter(|s| !matches!(s, Side::Settings | Side::Routines | Side::Canvas)) {
        let file = (s_side == Side::File).then(|| room.parts.outputs.file.clone()).flatten();
        let pull = (s_side == Side::Pull).then(|| crate::pulls::number(room)).flatten();
        let sub = (s_side == Side::Subagent).then(|| room.parts.sides.deck.subagent.clone()).flatten();
        let term = (s_side == Side::Terminal).then(|| crate::terminal::current_id(room));
        room.parts.sides.deck.of_mut(&who).sync_side(s_side, file, pull, sub, term);
    }
    if !covered && !music && room.parts.sides.saver.is_some() && !who.is_empty() {
        let open = side.is_some() && side != Some(Side::Canvas) || room.parts.sides.waits;
        if let Some(s_side) = side.filter(|s| !matches!(s, Side::Settings | Side::Routines | Side::Canvas)) {
            room.parts.sides.panels.insert(who.clone(), s_side);
        } else if side.is_none() && !room.parts.sides.waits {
            room.parts.sides.panels.remove(&who);
        }
        let existing_width = room.parts.sides.marks.workspaces.get(&who).and_then(|w| w.width);
        let should_store = open || room.parts.sides.deck.of(&who).is_some() || room.parts.sides.marks.workspaces.contains_key(&who);
        if should_store {
            let snap = room.parts.sides.deck.of(&who).map(|ws| ws.to_saved(open, existing_width))
                .unwrap_or_else(|| crate::room::panel::deck::Workspace::default().to_saved(open, existing_width));
            if room.parts.sides.marks.workspaces.get(&who) != Some(&snap) {
                room.parts.sides.marks.workspaces.insert(who.clone(), snap);
                room.parts.sides.keep();
            }
        }
    }
    // Before its width is asked for: with the bar away, what it took is of the canvas.
    room.parts.sides.whole = crate::canvas::hosts(room);
    let beside = if list_beside(room) { geometry::list_width(page_width(window, room), side.is_some()) } else { 0.0 };
    // To another page it goes with the one that leaves; and while the window is being pulled it keeps to its part at once.
    let gone = !matches!(room.parts.stage.page, crate::stage::Page::Chat | crate::stage::Page::Agents);
    let l = &mut room.parts.sides.list;
    let pulled = beside > 0.0 && !l.moving() && (l.value() - beside).abs() < 40.0;
    if still || gone || pulled { l.jump(beside) } else { l.ease(beside, geometry::TRIP, geometry::glide) }
    if l.moving() { window.request_animation_frame(); }
    let target = side.map(|side| room.side_width(side, window));
    let chatting = chatting(room);
    let waits = place_waits(room, window);
    let mut opened = false;
    let (divided, under, lone, whole) = (room.divided(), room.panel_under(window), crate::canvas::lone(room), room.parts.sides.whole);
    let s = &mut room.parts.sides;
    if side != s.seen {
        if let Some(to) = side {
            let from_nothing = s.seen.is_none() && s.panel.value() <= 0.0;
            s.drawn = Some(to);
            if let Some(w) = target { if from_nothing || still || turned { s.width.jump(w) } else { s.width.ease(w, geometry::TRIP, geometry::glide) } }
            opened = true;
        }
        s.seen = side;
    } else if let Some(w) = target { if s.width.goal() != w { s.width.jump(w) } }
    // What is opened in the panel takes the place of the surroundings; closing it brings them back if they were still on.
    let place = s.marks.place && placed && !divided && side.is_none() && !covered && chatting && !waits && geometry::place_fits(total);
    s.floating = !geometry::roomy(total, side.is_some() && !under || place);
    if side == Some(Side::Canvas) { s.floating = crate::canvas::floating(total, lone); }
    // Without room for both, the bar goes away by itself and leaves the chat in sight; called over it, it goes once something is chosen.
    if !s.floating || s.peek.as_ref().is_some_and(|from| *from != (room.chat.clone(), room.parts.stage.page)) { s.peek = None; }
    // A canvas with the whole window has it whole: the bar waits, as the user left it, for the chat to be beside it again.
    if whole { s.peek = None; }
    let (panel, rail) = (if side.is_some() { 1.0 } else { 0.0 }, if s.rail_on() { 1.0 } else { 0.0 });
    if still || turned { s.panel.jump(panel); } else { s.panel.ease(panel, geometry::TRIP, geometry::glide); }
    if still { s.rail.jump(rail); } else { s.rail.ease(rail, geometry::TRIP, geometry::glide); }
    if side.is_none() && !s.panel.moving() { s.drawn = None; }
    if still || turned { s.place_in.jump(if place { 1.0 } else { 0.0 }) } else { s.place_in.ease(if place { 1.0 } else { 0.0 }, geometry::TRIP, geometry::glide) }
    if s.panel.moving() || s.place_in.moving() || s.rail.moving() || s.width.moving() { window.request_animation_frame(); }
    if s.lantern.tick(divided && placed && !covered && chatting, still) { window.request_animation_frame(); }
    let told = s.lantern.open;
    sweep(room, window, cx);
    if opened && side == Some(Side::Home) || place || told { count_project(room, cx) }
}

/// Lets go of what has finished turning into dust, and keeps drawing while something still is.
pub fn sweep(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let still = cx.reduce_motion();
    let sides = &mut room.parts.sides;
    let gone = &mut sides.gone;
    if gone.is_empty() { return; }
    let marks = &mut sides.marks;
    let mut gone_for_good = false;
    gone.retain(|g| {
        let stays = g.fixed.is_some() || g.progress(still) < 1.0;
        if !stays {
            marks.forget(&g.entry.id);
            gone_for_good = true;
            if let Some(d) = &g.dust { let _ = window.drop_image(d.image.clone()); }
        }
        stays
    });
    if gone.iter().any(|g| g.fixed.is_none()) { window.request_animation_frame(); }
    if gone_for_good { room.parts.sides.keep(); cx.notify(); }
}
/// Draws the picture of the question about one conversation, off the thread of the window, to have it ready if the answer is yes.
pub fn prepare(room: &mut Room, id: &str, width: f32, slim: bool, window: &mut Window, cx: &mut Context<Room>) {
    let s = &mut room.parts.sides;
    let wanted = (id.to_owned(), slim, width.round() as u32);
    if cx.reduce_motion() || width < 40.0 || s.drawing.as_ref() == Some(&wanted) { return; }
    s.drawing = Some(wanted.clone());
    let l = Look::of(cx);
    let family = gpui_component::ActiveTheme::theme(&**cx).font_family.clone();
    let wide = |words: &str, size: f32, weight: FontWeight| {
        let mut face = font(family.clone());
        face.weight = weight;
        let run = TextRun { len: words.len(), font: face, color: black(), background_color: None, underline: None, strikethrough: None };
        f32::from(window.text_system().shape_line(words.to_owned().into(), px(size), &[run], None).width)
    };
    let card = dust::Card { w: width.round(), h: ASK_CARD, slim, look: l,
        ask: wide(bruh_lang::tr(if slim { dust::ASK_SLIM } else { dust::ASK }), 12.0, FontWeight::SEMIBOLD),
        keep: wide(t!("Cancelar"), 11.5, FontWeight::MEDIUM), erase: wide(t!("Borrar"), 11.5, FontWeight::SEMIBOLD) };
    let renderer = cx.svg_renderer();
    let seed = dust::seed(id);
    cx.spawn(async move |this, cx| {
        let drawn = cx.background_executor().spawn(async move { card.dust(&renderer, seed) }).await;
        let _ = this.update(cx, |room, cx| if let (Some(d), true) = (drawn, room.parts.sides.drawing.as_ref() == Some(&wanted)) { room.parts.sides.ready = Some((wanted.0, wanted.1, Arc::new(d))); cx.notify(); });
    }).detach();
}
/// The height of the question before erasing, in the bar and in the page: its frame, a line of words and its foot.
pub const ASK_CARD: f32 = 73.0;

/// A `ToolbarAction` that says its name under the pointer: what comes after two spaces in it are its keys.
pub fn action(id: impl Into<ElementId>, name: &str, tip: impl Into<SharedString>, active: bool, cx: &App) -> IconButton {
    let tip: SharedString = tip.into();
    let (words, keys) = tip.split_once("  ").unwrap_or((&tip, ""));
    bare(id, name, tip.clone(), active, cx).says(words.to_owned(), keys.to_owned())
}
/// The same with no name of its own, for the ones wrapped in `speech::tip`.
pub fn bare(id: impl Into<ElementId>, name: &str, label: impl Into<SharedString>, active: bool, _: &App) -> IconButton { IconButton::new(id, name.to_owned(), label).on(active) }
/// The round way back of a page, on glass (`.glassEffect(.regular,in:Circle())` over its `ToolbarAction`).
pub fn back(id: impl Into<ElementId>, label: impl Into<SharedString>, _: &App) -> IconButton { IconButton::new(id, "chevron-left", label).glass() }

/// A new conversation at hand while the bar is away, at the left of the header of the first thread. What brings the bar back is in
/// the tab of the frame (`shell`).
pub fn rail_button(room: &mut Room, cx: &mut Context<Room>) -> AnyElement {
    // The list of threads has its own.
    let away = if list_beside(room) { 0.0 } else { 1.0 - room.parts.sides.rail.value().clamp(0.0, 1.0) };
    if away <= 0.001 { return div().into_any_element(); }
    // It is this box that goes 4 to the left, not what is in it: that would cut the light of the first one.
    div().w(px(30.0 * away)).ml(px(-4.0 * away)).flex_none().overflow_hidden().opacity(away)
        .child(div().w(px(30.0)).flex()
            .child(action("rail-new", "square-pen", crate::speech::tip::named(t!("Nueva conversación"), &hotkeys::label(Act::New)), false, cx).on_click(cx.listener(|room, _, window, cx| room.new_in_corner(window, cx)))))
        .into_any_element()
}
/// The column of the chat fades in when it is another conversation, as `ChatBubble.swift` does.
pub fn switch(chat: Option<&str>, talk: AnyElement, cx: &App) -> AnyElement {
    let column = div().flex_1().min_h_0().flex().flex_col().child(talk);
    if cx.reduce_motion() { return column.into_any_element(); }
    column.with_animation(SharedString::from(format!("talk-{}", chat.unwrap_or("new"))), Animation::new(Duration::from_millis(200)).with_easing(crate::feel::ease_out), |e, t| e.opacity(t)).into_any_element()
}

/// What goes over the whole window: the button of the panel, the bar over the chat when it does not fit and the held line.
pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if room.parts.sides.said != Some(bruh_lang::now()) {
        room.parts.sides.said = Some(bruh_lang::now());
        if let Some(field) = room.parts.sides.search.clone() { field.update(cx, |f, cx| f.set_placeholder(t!("Buscar"), window, cx)); }
        if let Some(field) = room.parts.sides.rename.clone() { field.update(cx, |f, cx| f.set_placeholder(t!("Nombre"), window, cx)); }
        if let Some(field) = room.parts.sides.folder_input.clone() { field.update(cx, |f, cx| f.set_placeholder(t!("Nombre de la carpeta"), window, cx)); }
        if let Some(field) = room.parts.sides.threads_search.clone() { field.update(cx, |f, cx| f.set_placeholder(t!("Buscar hilos"), window, cx)); }
    }
    // The small card has no sides.
    if !room.parts.stage.roomy() { return None; }
    tick(room, window, cx);
    let s = &room.parts.sides;
    let (side, floating, shown, dragging, covered) = (room.side, s.floating, s.rail.value(), s.dragging, s.covered);
    let tip = if side.is_some() { t!("Ocultar el panel") } else if room.parts.outputs.all.is_empty() { t!("Abrir el panel") } else { t!("Ver los resultados") };
    let mut all = div().absolute().inset_0();
    // Not under the settings, which have no ground of their own: both would be read at once.
    if floating && shown > 0.001 && !covered {
        // Solid, the chat dimmed behind it, and a click there closes it.
        all = all.child(div().id("scrim").absolute().inset_0().occlude().bg(black().opacity(0.22 * shown)).on_click(cx.listener(|room, _, _, cx| if room.parts.sides.rail_on() { toggle_rail(room, cx) })));
        let body = room.rail_body(window, cx);
        all = all.child(div().absolute().top_0().bottom_0().left(px(geometry::BAR * (shown - 1.0))).w(px(geometry::BAR)).occlude().bg(crate::scenery::shell_chrome(cx))
            .shadow(vec![BoxShadow { color: black().opacity(0.13), offset: point(px(4.0), px(0.0)), blur_radius: px(32.0), spread_radius: px(0.0), inset: false }]).child(body));
    }
    // Corner buttons when the right sidebar is closed (inset cleanly inside the embedded workspace card).
    let inset = if crate::canvas::hosts(room) { 0.0 } else { geometry::inset() };
    let away = room.parts.sides.panel.value().clamp(0.0, 1.0);
    if !covered && list_beside(room) && away < 0.999 {
        let agent = matches!(room.parts.sides.listed, Some(Front::Agent(_)));
        let at = if agent || !placed(room) || place_waits(room, window) { 1.0 } else { 2.0 };
        all = all.child(div().absolute().top(px(geometry::ROUND + inset)).right(px(12.0 + inset + at * geometry::SECOND)).opacity(1.0 - away)
            .child(action("list-away", "maximize-2", t!("Ampliar"), false, cx).on_click(cx.listener(|room, _, _, cx| alone_again(room, cx)))));
    }
    if !covered && room.parts.stage.page == crate::stage::Page::Chat && away < 0.999 && !room.divided() && placed(room) && !place_waits(room, window) {
        let on = room.parts.sides.marks.place;
        all = all.child(div().absolute().top(px(geometry::ROUND + inset)).right(px(12.0 + inset + geometry::SECOND)).opacity(1.0 - away)
            .child(action("place-button", "layout-list", if on { t!("Ocultar el entorno") } else { t!("Entorno") }, on, cx).on_click(cx.listener(|room, _, _, cx| if room.side.is_none() { toggle_place(room, cx) }))));
    }
    // A divided chat has it in the header of the thread it is of; when the right panel is open beside the chat, its own header carries the close button.
    let own = room.divided() && (room.side.is_none() || room.panel_under(window));
    let header_owns = side.is_some() && !room.panel_under(window) && side != Some(Side::Canvas);
    all = all.when(!covered && !alone(room) && !own && !header_owns && has_panel(room) && room.side != Some(Side::Canvas), |d| {
        d.child(div().absolute().top(px(geometry::ROUND + inset)).right(px(12.0 + inset)).opacity(if side.is_none() { 1.0 - away } else { 1.0 })
            .child(action("panel-button", "panel-right", crate::speech::tip::named(tip, &hotkeys::label(Act::Panel)), side.is_some(), cx).on_click(cx.listener(|room, _, _, cx| crate::outputs::toggle(room, cx)))))
    });
    // Brief undo toast shown when manually settling or reopening a thread.
    if let Some(toast) = room.parts.sides.settled_toast.clone() {
        let l = Look::of(cx);
        let dark = l.paper.l < 0.5;
        let undo_id = toast.chat_id.clone();
        let undo_back = !toast.settled;
        let label = if toast.settled {
            tf!("«{title}» marcado como resuelto", title = toast.title)
        } else {
            tf!("«{title}» reabierto", title = toast.title)
        };
        all = all.child(
            div().absolute().bottom(px(18.0)).right(px(22.0))
                .child(
                    div().occlude().h(px(36.0)).pl(px(14.0)).pr(px(8.0)).rounded(crate::look::corner::TILE)
                        .bg(if dark { rgb(0x28282b).into() } else { l.ink })
                        .text_color(if dark { l.ink } else { l.paper })
                        .shadow(vec![shadow(0.24, 14.0, 4.0)])
                        .flex().items_center().gap(px(10.0)).text_size(px(12.5))
                        .child(div().max_w(px(280.0)).truncate().child(label))
                        .child(
                            div().id("settled-undo").h(px(24.0)).px(px(10.0)).rounded(crate::look::corner::BUTTON).cursor_pointer()
                                .bg(if dark { l.ink.opacity(0.14) } else { l.paper.opacity(0.18) })
                                .hover(move |s| s.bg(if dark { l.ink.opacity(0.22) } else { l.paper.opacity(0.28) }))
                                .flex().items_center().font_weight(FontWeight::SEMIBOLD)
                                .child(t!("Deshacer"))
                                .on_click(cx.listener(move |room, _, _, cx| {
                                    room.parts.sides.settled_toast = None;
                                    room.settle(&undo_id, undo_back, cx);
                                })),
                        ),
                ),
        );
    }
    if let Some(offset) = dragging {
        let me = cx.entity().downgrade();
        all = all.child(canvas(|_, _, _| {}, move |_, _, window, _| {
            let held = me.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| if phase == DispatchPhase::Capture {
                let total = f32::from(window.viewport_size().width);
                let _ = held.update(cx, |room, cx| { room.parts.sides.past_at = f32::from(e.position.y); pull_to(room, total - f32::from(e.position.x) + offset, total, cx) });
            });
            let done = me.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| if phase == DispatchPhase::Capture { let _ = done.update(cx, |room, cx| { room.parts.sides.dragging = None; room.parts.sides.keep(); cx.notify(); }); });
        }).absolute().size_0())
        .child(div().absolute().inset_0().cursor_col_resize());
    }
    all = all.children(room.lantern(window, cx));
    // The settings take the whole window, and the buttons of the window are over everything.
    all = all.children(room.settings_view(window, cx));
    Some(all.into_any_element())
}
/// The buttons of the corner in the header of a thread, when the chat is divided: they are of that thread and not of the window.
pub fn own_corner(room: &Room, window: &Window, cx: &mut Context<Room>) -> AnyElement {
    let (neck, on) = (room.parts.sides.lantern.neck.clone(), room.parts.sides.lantern.open);
    let place = placed(room).then(|| div().relative().child(action("place-button", "layout-list", if on { t!("Ocultar el entorno") } else { t!("Entorno") }, on, cx).on_click(cx.listener(|room, _, _, cx| room.toggle_lantern(cx))))
        .child(canvas(move |b, _, _| neck.set(b), |_, _, _, _| {}).absolute().inset_0()));
    let tip = if room.side.is_some() { t!("Ocultar el panel") } else { t!("Abrir el panel") };
    let panel = (has_panel(room) && (room.side.is_none() || room.panel_under(window))).then(|| action("panel-button", if room.panel_under(window) { "split-bottom" } else { "panel-right" }, crate::speech::tip::named(tip, &hotkeys::label(Act::Panel)), room.side.is_some(), cx)
        .on_click(cx.listener(|room, _, _, cx| crate::outputs::toggle(room, cx))));
    div().flex_none().flex().items_center().gap(px(2.0)).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).children(place).children(panel).into_any_element()
}
/// The width a panel is remembered by: a file with the tree beside it is another panel than the file alone.
pub fn kept_as(room: &Room, side: Side) -> &'static str { if side == Side::File && crate::explorer::beside(room) { "file+tree" } else { kind(side) } }
/// Which width is remembered for what is in the panel.
pub fn kind(side: Side) -> &'static str { match side { Side::Changes => "changes", Side::Web => "web", Side::Aside => "aside", Side::Canvas => "beside", Side::Terminal => "terminal", Side::Simulator => "simulator", Side::Computer => "computer", Side::Tasks => "tasks", Side::Threads => "threads", Side::Files => "files", Side::Library => "library", Side::Pulls | Side::Pull => "pulls", Side::Subagent => "subagent", _ => "page" } }
pub fn usual(side: Side) -> f32 { match side { Side::Changes | Side::Web => 560.0, Side::Aside => 420.0, Side::Canvas => crate::canvas::BESIDE, Side::Terminal => 460.0, Side::Simulator => 400.0, Side::Computer => 560.0, Side::Tasks => 420.0, Side::Threads => 420.0, Side::Files => 360.0, Side::Library => 420.0, Side::Pulls | Side::Pull => 480.0, Side::Subagent => 460.0, _ => 440.0 } }
pub fn pull_to(room: &mut Room, wanted: f32, total: f32, cx: &mut Context<Room>) {
    let Some(side) = room.side else { return };
    let rail = room.parts.sides.rail_on();
    // Of the canvas what is kept is the chat beside it.
    let kept = if side == Side::Canvas { crate::canvas::turn_lone(room, false, cx); crate::canvas::pulled(wanted, total, rail) } else { geometry::pull(wanted, total - room.parts.sides.list.goal(), rail) };
    // Of the canvas the pointer pushes the chat, not the panel.
    let free = if side == Side::Canvas { total - if rail { geometry::bar_takes(total, false) } else { 0.0 } - wanted } else { wanted };
    room.parts.sides.past = free - kept;
    let key = kept_as(room, side);
    let who = room.whose();
    room.parts.sides.marks.widths.insert(key.into(), kept);
    if side != Side::Canvas && !who.is_empty() {
        let snap = room.parts.sides.deck.of(&who)
            .map(|ws| ws.to_saved(true, Some(kept)))
            .unwrap_or_else(|| crate::room::panel::deck::Workspace::default().to_saved(true, Some(kept)));
        room.parts.sides.marks.workspaces.insert(who, snap);
    }
    cx.notify();
}


#[cfg(feature = "puppet")]
fn titled(room: &Room, start: &str) -> Option<String> { room.desk.read(|s| s.chats.iter().find(|c| c.title.starts_with(start)).map(|c| c.id.clone())) }
/// An order of the script that looks at the window. `true` when it was for this part.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let (first, more) = rest.split_once(' ').unwrap_or((rest, ""));
    let nth = |room: &Room| room.desk.read(|s| s.chats.iter().filter(|c| !c.items.is_empty()).nth(first.parse().unwrap_or(0)).map(|c| c.id.clone()));
    match what {
        "rail" => { if (rest == "on") != room.parts.sides.rail_on() { toggle_rail(room, cx); } }
        "home" => room.side = Some(Side::Home),
        "beside" => room.side = Some(match rest { "pulls" => Side::Pulls, "pull" => Side::Pull, _ => Side::Threads }),
        "plus" => {
            let who = room.whose();
            if rest == "off" {
                room.side = None;
            } else {
                room.parts.sides.deck.of_mut(&who).open_new_tab(0);
                room.side = Some(Side::Home);
                count_project(room, cx);
            }
        }
        "split" => {
            let who = room.whose();
            let axis = if rest == "down" { crate::room::panel::deck::Axis::Vertical } else { crate::room::panel::deck::Axis::Horizontal };
            let ws = room.parts.sides.deck.of_mut(&who);
            if let Some(id) = ws.primary.active_entry().map(|e| e.id) {
                let active = ws.split_tab(0, id, axis);
                room.side = Some(active.side());
            }
        }
        "expand" => {
            let who = room.whose();
            let ws = room.parts.sides.deck.of_mut(&who);
            ws.toggle_expand(0);
            if let Some(tab) = ws.active_tab() {
                room.side = Some(tab.side());
            }
        }
        "flota" => room.toggle_lantern(cx),
        // Divided without a drag, which a hand on the real mouse breaks: `dividir 1`, with that conversation at the right.
        "dividir" => { let id = nth(room); room.split_with(id.as_deref(), cx); }
        "entorno" => if (rest != "no") != room.parts.sides.marks.place { toggle_place(room, cx) },
        "context" => {
            use bruh_core::{makeup::{Fill, Makeup, Part}, model::{Client, Compaction, Head, Item, Kind, Step}};
            let mode = first;
            let compacting = mode == "compacting";
            let reading = mode == "reading";
            let id = room.chat.clone().unwrap_or_else(|| {
                let id = room.desk.start(room.new.clone());
                room.show(Some(id.clone()), window, cx);
                id
            });
            room.desk.edit(&id, |c| {
                // The figures of a real conversation, as each client gives them.
                let of = |all: &[(&str, u64)]| all.iter().map(|(n, t)| (n.to_string(), *t)).collect::<Vec<_>>();
                let part = |kind, tokens, all: &[(&str, u64)]| Part { kind, tokens, of: of(all) };
                let (used, window, client) = match mode { "codex" => (98_400, 272_000, Client::Codex), "gemini" => (61_300, 1_000_000, Client::Antigravity), "grok" => (52_700, 256_000, Client::Grok), "compacted" => (71_364, 1_000_000, Client::Claude), "more" => (258_926, 1_000_000, Client::Claude), "full" => (352_000, 1_000_000, Client::Claude), _ => (214_926, 1_000_000, Client::Claude) };
                c.context = Some(Head { used, window });
                c.makeup = match client {
                    Client::Codex => Some(Makeup::read(client, [81_900, 12_600, 1_700, 2_200])),
                    Client::Antigravity => None,
                    Client::Grok => Some(Makeup { client, limit: 204_800, idle: 0, parts: vec![part(Fill::System, 14_200, &[("@tools", 11_100), ("@words", 3_100)]), part(Fill::Skills, 2_300, &[("Skills", 2_300)]), part(Fill::Memory, 900, &[("AGENTS.md", 900)]), part(Fill::Messages, 35_300, &[])] }),
                    _ => Some(Makeup { client, limit: 367_000, idle: 832, parts: vec![
                        part(Fill::System, 13_675, &[("@tools", 10_697), ("@words", 2_978)]), part(Fill::Apps, 22_069, &[("bruh", 14_430), ("@orders", 7_639)]),
                        part(Fill::Skills, 9_948, &[("dataviz", 482), ("code-review", 480), ("earshot", 446), ("@rest", 8_540)]),
                        part(Fill::Memory, 1_686, &[("/Bruh/CLAUDE.md", 1_350), ("/memory/MEMORY.md", 170), ("/.claude/CLAUDE.md", 166)]), part(Fill::Agents, 227, &[]), part(Fill::Messages, 167_321, &[])] }),
                };
                c.compaction = (mode == "compacted").then(|| Compaction { up_to: "a1".into(), before: 368_018, after: 71_364, at: 1.0, auto: true, ..Compaction::default() });
                c.items = vec![
                    Item { id: "u1".into(), mine: true, text: "Revisa pricing.md y validators.ts para validar las cuotas.".into(), ..Item::default() },
                    Item { id: "a1".into(), text: "Listo, revisé ambos archivos.".into(), client: Some(client), ..Item::default() },
                ];
            });
            room.desk.stand(|s| {
                if compacting {
                    let mut live = bruh_core::desk::Live::pretend("", vec![]);
                    live.compacting = true;
                    live.phase = t!("Compactando el contexto…").into();
                    s.live.insert(id.clone(), live);
                } else if reading {
                    let live = bruh_core::desk::Live::pretend(
                        "",
                        vec![Step { kind: Kind::Tool, tool: "read_file".into(), detail: "src/validators.ts".into(), running: true, ..Step::default() }],
                    );
                    s.live.insert(id.clone(), live);
                } else {
                    s.live.remove(&id);
                }
            });
            room.parts.sides.context_ui.chat = Some(id.clone());
            let named = |default| [Fill::System, Fill::Apps, Fill::Skills, Fill::Memory, Fill::Agents, Fill::Messages].into_iter().find(|f| f.key() == more).unwrap_or(default);
            room.parts.sides.context_ui.hovered = (mode == "hover").then(|| named(Fill::Apps));
            room.parts.sides.context_ui.opened = (mode == "open").then(|| named(Fill::Apps));
            room.parts.sides.context_ui.collapsed = mode == "collapsed";
            room.side = None;
            if !room.parts.sides.marks.place { toggle_place(room, cx); }
            room.parts.sides.place_in.jump(1.0);
        }
        "ajustes" => room.configure_named(rest, window, cx),
        "salir" => room.leave_settings(window, cx),
        "find" => { if let Some(f) = room.parts.sides.nav.search.clone() { f.update(cx, |f, cx| f.set_value(rest.to_owned(), window, cx)); } }
        "scroll" => room.parts.sides.nav.scroll.set_offset(point(px(0.0), px(-rest.parse().unwrap_or(0.0)))),
        "shut" => room.side = None,
        "flat" | "recent" => room.parts.sides.marks.gather(rest != "no"),
        "by" => { let m = &mut room.parts.sides.marks; if rest == "project" { m.gather(false); } m.by = match rest { "date" => marks::By::Date, "state" => marks::By::State, _ => marks::By::Recent }; }
        "since" => room.parts.sides.marks.since = match rest { "hours" => marks::Since::Hours, "day" => marks::Since::Day, "week" => marks::Since::Week, _ => marks::Since::All },
        // A project by the name of its folder, or `pins` and `done`.
        "fold" => match rest {
            "pins" => room.parts.sides.marks.pins_folded ^= true,
            "done" => room.parts.sides.marks.done_folded ^= true,
            "spaces" => room.parts.sides.marks.flip("part:spaces"),
            "chats" => room.parts.sides.marks.flip("part:chats"),
            name => { let key = room.desk.read(|s| s.chats.iter().filter_map(|c| c.project.clone()).find(|p| p.ends_with(name))); room.parts.sides.marks.flip(&key.unwrap_or_default()); }
        },
        "more" => { if !room.parts.sides.wide.remove(rest) { room.parts.sides.wide.insert(rest.into()); } }
        "pin" => { if let Some(id) = nth(room) { room.pin(&id, cx); } }
        "close" | "settle" => { if let Some(id) = nth(room) { room.settle(&id, true, cx); } }
        "unsettle" => { if let Some(id) = nth(room) { room.settle(&id, false, cx); } }
        "density" => {
            room.parts.sides.marks.density = if rest == "compact" { marks::Density::Compact } else { marks::Density::Detailed };
            room.parts.sides.keep();
        }
        "groupby" => {
            let g = match rest { "none" => marks::GroupBy::None, "folders" => marks::GroupBy::Folders, _ => marks::GroupBy::Projects };
            room.parts.sides.marks.set_grouping(g);
            room.parts.sides.keep();
        }
        "folder" => {
            if !rest.is_empty() {
                if let Some(fid) = room.parts.sides.marks.create_folder(rest) {
                    if let Some(id) = nth(room) { room.parts.sides.marks.set_folder(&id, Some(&fid)); }
                    room.parts.sides.keep();
                }
            }
        }
        "threads" => crate::stage::open(room, crate::stage::Page::Threads, window, cx),
        "threads-menu" => {
            let entries = room.threads_menu_entries(cx);
            crate::typing::menu::open(entries, Bounds::new(point(px(210.0), px(155.0)), size(px(28.0), px(28.0))), true, window, cx);
        }
        "me-menu" => {
            let entries = room.me_menu_entries(cx);
            let h = f32::from(window.viewport_size().height);
            crate::typing::menu::open(entries, Bounds::new(point(px(14.0), px((h - 42.0).max(40.0))), size(px(28.0), px(28.0))), false, window, cx);
        }
        "renaming" => { if let Some(id) = nth(room) { room.rename_start(&id, window, cx); } }
        "confirm" => room.parts.sides.erasing = nth(room),
        "erase" => { if let Some(id) = nth(room) { room.start_erase(&id, window, cx); } }
        "hot" => room.parts.sides.hot = nth(room),
        // A conversation of that project, to look at the groups: `thread /path|title|model|hours ago|branch`.
        "thread" => if let [project, title, model, hours, branch] = rest.split('|').collect::<Vec<_>>()[..] {
            use bruh_core::{desk::New, model::{Client, Copy, Item, now}};
            let (client, at) = (if model.starts_with("gpt") { Client::Codex } else { Client::Claude }, now() - hours.parse::<f64>().unwrap_or(0.0) * 3600.0);
            let id = room.desk.start(New { title: title.into(), project: (!project.is_empty()).then(|| project.into()), ..New::default() });
            room.desk.edit(&id, |c| {
                c.items.extend([Item::mine(title), Item { client: Some(client), model: model.into(), created: at, ..Item::note("Listo.", false) }]);
                if !branch.is_empty() { c.copy = Some(Copy { branch: branch.into(), ..Default::default() }); }
                c.updated = at;
            });
            room.parts.sides.fake.insert(id.clone(), Status::Idle);
            room.settle(&id, false, cx);
        },
        "search" => { room.parts.sides.searching = true; if let Some(f) = room.parts.sides.search.clone() { f.update(cx, |f, cx| f.set_value(rest.to_owned(), window, cx)); } }
        "state" => { if let Some(id) = nth(room) { room.parts.sides.fake.insert(id, match more { "working" => Status::Working, "waiting" => Status::Waiting, "failed" => Status::Failed, _ => Status::Ready }); } }
        "drag" => { let total = f32::from(window.viewport_size().width); pull_to(room, rest.parse().unwrap_or(560.0), total, cx); }
        // The question before erasing, in the page or in the bar, the erasing and its dust held at one moment. By the title.
        "askpage" => { let id = titled(room, rest); room.parts.sides.asking = id; }
        "askrail" => { let id = titled(room, rest); room.parts.sides.erasing = id; }
        "throw" => { if let Some(id) = titled(room, rest) { room.start_erase(&id, window, cx); } }
        "fix" => { let at = rest.parse().ok(); for g in &mut room.parts.sides.gone { g.fixed = at; } }
        // The right button, where the pointer would be.
        "right" => { let mut n = rest.split(' ').filter_map(|v| v.parse::<f32>().ok()); let position = point(px(n.next().unwrap_or(0.0)), px(n.next().unwrap_or(0.0)));
            window.defer(cx, move |window, cx| { window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Right, position, modifiers: Modifiers::default(), click_count: 1, first_mouse: false }), cx); }); }
        // Held and carried: `carry x y x2 y2`, then `release x2 y2`.
        "carry" => { let n: Vec<f32> = rest.split(' ').filter_map(|v| v.parse().ok()).collect(); if let [x, y, x2, y2] = n[..] {
            let held = |x: f32, y: f32| PlatformInput::MouseMove(MouseMoveEvent { position: point(px(x), px(y)), pressed_button: Some(MouseButton::Left), modifiers: Modifiers::default() });
            let down = PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position: point(px(x), px(y)), modifiers: Modifiers::default(), click_count: 1, first_mouse: false });
            let events = [down, held(x, y + 6.0), held(x2, y2), held(x2 + 1.0, y2)];
            window.defer(cx, move |window, cx| for event in events { window.dispatch_event(event, cx); }); } }
        "seek" => { if let Some(f) = room.parts.sides.page_search.clone() { f.update(cx, |f, cx| f.set_value(rest.to_owned(), window, cx)); } }
        // A picture so many milliseconds after what was just asked, to look at a movement half way.
        "snap" => {
            let (ms, path) = (first.parse::<u64>().unwrap_or(100), more.to_owned());
            cx.spawn_in(window, async move |_, cx| {
                let _ = cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(cx); });
                cx.background_executor().timer(Duration::from_millis(ms)).await;
                let _ = cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(cx); match window.render_to_image() { Ok(i) => { let _ = i.save(&path); eprintln!("foto {path}"); } Err(e) => eprintln!("sin foto: {e}") } });
            }).detach();
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests;
