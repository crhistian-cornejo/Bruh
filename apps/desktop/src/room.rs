//! The window: the conversations on the left, the one in hand in the middle and, on the right, what it touches. It keeps nothing
//! of its own that matters: it draws what the desk has, and asks the desk for what the user wants.
mod bond;
pub(crate) mod divide;
pub(crate) mod field;
pub(crate) use field::rim;
pub(crate) mod guide;
mod found;
pub(crate) mod panel;
pub mod settings;
#[cfg(feature = "puppet")]
pub mod puppet;
pub(crate) mod rail;
pub use rail::state_mark_shape;
pub(crate) use rail::{Carried, bruh_face, footer_icon};
pub(crate) use panel::lantern::Lantern;
#[cfg(feature = "puppet")]
pub use rail::hold_slide;
mod talk;
pub(crate) use talk::{attached, byline, code_changes, is_code_path, who};

use crate::{typing::enter::{self, Does}, pane, NewChat, StopTask, TogglePanel, body::{Body, News}, glass::Glass, look::*, remote::{Remote, name_of}, web::Web};
use bruh_core::{desk::{Desk, New, Prefs, Status}, door::Part, hand::Extra, model::*};
use bruh_figure::Talk;
use bruh_hands::Content;
use bruh_system::{chime::Chime, music::Music};
use bruh_voice::{Event, Heard, Phase};
use futures::{StreamExt, channel::mpsc};
use gpui::{prelude::*, *};
use gpui_component::{input::{InputContent, InputEvent, InputState, TextareaState}};
use serde_json::Value;
use std::{collections::{HashMap, HashSet}, rc::Rc, sync::{Arc, Mutex}, time::Duration};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side { Changes, Web, Routines, Settings, Home, Canvas, Terminal, Simulator, Computer, File, /** The files of the project. */ Files, /** The documents of the project. */ Library, Aside, Tasks, /** The conversations of the agent in front, or the threads of the one in front. */ Threads, Pulls, /** The pull request of what is in front. */ Pull, /** Live or historical subagent opened inside a right-sidebar tab. */ Subagent }
/// What a tool gave, as the door sends it.
fn parts(all: Vec<Content>) -> Vec<Part> { all.into_iter().map(|c| match c { Content::Text(t) => Part::Text(t), c => Part::Jpeg(c.json()["data"].as_str().unwrap_or("").into()) }).collect() }
/// What the tools of the agents ask of the window, from their own threads.
struct Job { /** The conversation whose agent asks. */ chat: String, tool: String, input: Value, reply: std::sync::mpsc::Sender<Result<Vec<Part>, String>> }

pub struct Fields {
    language: bruh_lang::Lang,
    pub text: Entity<TextareaState>, pub aim: Entity<InputState>, pub check: Entity<InputState>, pub message: Entity<InputState>, pub title: Entity<InputState>, pub body: Entity<TextareaState>,
    /// The key of a service, hidden, and the balance of the calls.
    pub phonic: Entity<InputState>, pub gemini: Entity<InputState>, pub balance: Entity<InputState>,
    /// A fact the user writes by hand for the memory.
    pub fact: Entity<InputState>,
    pub address: Entity<InputState>, pub name: Entity<InputState>, pub prompt: Entity<TextareaState>,
    /// Single-use `bruh:...` pairing code pasted to link another Bruh computer/server.
    pub peer_code: Entity<InputState>,
}
impl Fields {
    /// Puts words in the field and leaves the caret after them. By itself the field leaves it before, and what is typed next would go first.
    /// Plain words keep the chips of what they did not change; a draft that was put away brings its own.
    pub fn write(&self, words: impl Into<InputContent>, window: &mut Window, cx: &mut App) {
        let words = words.into();
        self.text.update(cx, |f, cx| {
            let words = if words.tokens().is_empty() { crate::typing::voice::kept(&f.content(), words.text().clone()) } else { words };
            let end = words.text().len();
            f.set_value(words, window, cx);
            f.focus(window, cx);
            f.set_selected_range(end..end, cx);
        });
    }
}
/// Back in the window that started the task. `update_in` goes to the last window that drew anything of the room, which may be
/// another one: the usage panel, the notch or the small chat.
pub trait BackIn { fn back_in<R>(&self, cx: &mut AsyncWindowContext, what: impl FnOnce(&mut Room, &mut Window, &mut Context<Room>) -> R) -> gpui::Result<R>; }
impl BackIn for WeakEntity<Room> {
    fn back_in<R>(&self, cx: &mut AsyncWindowContext, what: impl FnOnce(&mut Room, &mut Window, &mut Context<Room>) -> R) -> gpui::Result<R> {
        cx.update(|window, cx| self.update(cx, |room, cx| what(room, window, cx)))?
    }
}
pub struct Room {
    pub parts: crate::parts::Parts,
    pub desk: Arc<Desk>, pub remote: Arc<Remote>, pub peers: Arc<crate::peers::Peers>, pub target_peer: Option<String>, pub chat: Option<String>, pub new: New, pub fields: Fields,
    pub(crate) list: ListState, shape: (Option<String>, usize, bool), seen: usize,
    pub side: Option<Side>, /** The page of each one. By itself, the one in front. */ pub web: crate::own::Owned<Web>,
    /// The steps the user opened, the message whose going back is being asked and the text of what went wrong.
    pub open: HashSet<String>, pub back: Option<String>, pub notice: Option<String>,
    pub goal: bool, /** The next message is looked into with Perplexity. */ pub dig: bool, pub compare: Vec<Engine>, pub comparing: bool, pub chosen: HashMap<(String, String), Vec<String>>, pub risky: Option<String>, /** A model is writing the message of what changed. */ pub proposing: bool, pub risky_archive: bool,
    pub files: Vec<String>, pub body: Arc<Body>, glass: Glass, pub page: settings::Page, pub music: Option<Music>,
    /// What is being dictated, the line of the call and what «Hey Bro» says of itself.
    pub dictated: Option<String>, pub line: CallLine, pub ear: (bool, String), pub reading: Option<String>, pub looking: String, before: Vec<(String, Status)>,
    /// What the search has already read of each conversation.
    pub found: std::cell::RefCell<found::Found>,
    /// The conversation in front as it was at that change: a frame that changes nothing copies nothing.
    front: std::cell::RefCell<(u64, Option<Rc<Chat>>)>,
    split: divide::Split,
    /// When the one that will answer was last told that a message is being written.
    foreseen: Option<std::time::Instant>,
    draft_files: HashMap<String, (Vec<String>, Option<crate::speech::Quote>)>,
    drafts: HashMap<String, InputContent>, _tasks: Vec<Task<()>>, _subs: Vec<Subscription>,
}

const THINKING: &str = mark!("Pensando…");

#[derive(Default)]
pub struct CallLine { pub mine: bool, pub text: String, pub phase: Option<Phase>, pub provider: String, pub notice: String, pub sound: bruh_voice::Sound }

impl Room {
    pub fn new(desk: Arc<Desk>, window: &mut Window, cx: &mut Context<Self>) -> Room {
        let line = |hint: &'static str, window: &mut Window, cx: &mut Context<Self>| cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let fields = Fields {
            language: bruh_lang::now(),
            text: cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 5).submit_on_enter(true).placeholder(t!("Escribe a Bruh"))),
            aim: line(t!("Qué tiene que ser verdad al terminar"), window, cx), check: line(t!("Orden que lo comprueba, como «cargo test» (opcional)"), window, cx),
            message: line(t!("Qué cambia"), window, cx), title: line(t!("Título de la pull request"), window, cx), body: cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 6).placeholder(t!("Descripción"))),
            phonic: cx.new(|cx| InputState::new(window, cx).placeholder(t!("Pega la clave")).masked(true)), gemini: cx.new(|cx| InputState::new(window, cx).placeholder(t!("Pega la clave")).masked(true)), balance: line("$0.00", window, cx), fact: line(t!("Prefiero respuestas cortas"), window, cx),
            address: line("localhost:3000", window, cx), name: line(t!("Ponle un nombre"), window, cx), prompt: cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 12).placeholder(t!("Por ejemplo: busca las 5 noticias de IA más importantes"))),
            peer_code: line(t!("Pega el código del otro equipo"), window, cx),
        };
        let subs = vec![
            cx.subscribe_in(&fields.text, window, |room, _, event: &InputEvent, window, cx| match event {
                // With ⌘, or Ctrl in Windows, it waits for the end instead of going into the task.
                InputEvent::PressEnter { shift: false, secondary } => { let does = enter::does(room, if *secondary { enter::With::Main } else { enter::With::Nothing }); room.send_as(does, window, cx) }
                InputEvent::Change => {
                    let (text, cursor) = {
                        let f = room.fields.text.read(cx);
                        (f.value().to_string(), f.cursor())
                    };
                    room.parts.typing.rage.observe(&text, cursor, std::time::Instant::now());
                    room.parts.typing.scene.observe(&text, cursor);
                    room.foresee(text, cx);
                    cx.notify();
                }
                _ => {}
            }),
            cx.subscribe_in(&fields.address, window, |room, field, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => { let to = field.read(cx).value().to_string(); room.visit(&to, window, cx); }
                InputEvent::Change => { room.web.error = None; cx.notify(); }
                _ => {}
            }),
            cx.subscribe_in(&fields.fact, window, |room, _, event: &InputEvent, window, cx| match event { InputEvent::PressEnter { .. } => room.remember(window, cx), InputEvent::Change => cx.notify(), _ => {} }),
            // The form of an automation: its ideas leave with the first letter, and what was missing is forgotten.
            cx.subscribe(&fields.prompt, |room, _, event: &InputEvent, cx| if matches!(event, InputEvent::Change) { room.typed_routine(cx) }),
            cx.subscribe(&fields.name, |room, _, event: &InputEvent, cx| if matches!(event, InputEvent::Change) { room.typed_routine(cx) }),
            cx.observe_window_activation(window, |room, window, _cx| { if window.is_window_active() { room.see(); crate::crew::badge::see(room, window); } }),
        ];
        let prefs = desk.read(|s| s.prefs.clone());
        let remote = Remote::new(desk.clone(), computer(), crate::remote::keychain());
        let peers = crate::peers::Peers::open(desk.clone(), computer());

        // The desk rings from any thread. Many rings in a moment are one drawing.
        let (ring, mut rung) = mpsc::unbounded();
        let computers = { let ring = ring.clone(); crate::computer::Shared::new(&desk.home, move || { let _ = ring.unbounded_send(()); }) };
        desk.listen(move || { let _ = ring.unbounded_send(()); });
        let (tell, mut news) = mpsc::unbounded::<(String, String, String)>();
        desk.announce(move |chat, title, line| { let _ = tell.unbounded_send((chat.into(), title.into(), line.into())); });
        let (jobs, mut asked) = mpsc::unbounded::<Job>();
        let (say, mut alive) = mpsc::unbounded::<News>();
        let body = Body::new(desk.clone(), say, cx.reduce_motion());
        let (web, mut told) = Web::new(body.hands.browser().clone());
        remote.whole(body.prefs.on("verbose", false));
        let hands = body.clone();
        let phone = Arc::downgrade(&remote);
        let peer_mesh = Arc::downgrade(&peers);
        let machines = computers.clone();
        let door: bruh_core::door::Page = Arc::new(move |chat, tool, input| {
            if tool == "my_location" { return crate::cards::my_location(&*phone.upgrade().ok_or("Bruh se está cerrando.")?, chat); }
            if tool == "request_phone_link" { return crate::cards::request_phone_link(&*phone.upgrade().ok_or("Bruh se está cerrando.")?, &hands.desk, chat, input); }
            if matches!(tool, "list_peers" | "remote_thread") { return peer_mesh.upgrade().ok_or("Bruh se está cerrando.")?.agent_tool(chat, tool, input); }
            #[cfg(target_os = "macos")]
            if tool == "places_search" { return crate::cards::search_places(input); }
            if tool == crate::computer::NAME { return machines.act(&hands, chat, input).map(parts); }
            // The phones have a line of their own: they are slow, and one does not wait for the other.
            if tool.starts_with("phone_") && tool != "phone_open" { return crate::simulator::ask(chat, tool, input); }
            let canvas = crate::canvas::tools::answers(tool);
            if canvas && !hands.may(chat).is_some_and(|m| !m.2) { return Err("Esa tarea ya terminó.".into()); }
            if !canvas && !tool.starts_with("web_") && tool != "phone_open" { return hands.act(chat, tool, input).map(parts); }
            let (reply, answer) = std::sync::mpsc::channel();
            jobs.unbounded_send(Job { chat: chat.into(), tool: tool.into(), input: input.clone(), reply }).map_err(|_| "La ventana de Bruh está cerrada.")?;
            // A page of outside or a login may wait for the yes of the user.
            answer.recv_timeout(Duration::from_secs(if tool.starts_with("web_") { 600 } else { 40 })).map_err(|_| "La página tardó demasiado en contestar.".to_owned())?
        });
        body.answered_by(door.clone());
        let opened = desk.browser(&crate::body::tools(), door);
        // What was cut the last time goes on once the window is there, and not while it is being made.
        let back = desk.clone();
        cx.background_executor().spawn({ let wait = cx.background_executor().timer(Duration::from_secs(2)); async move { wait.await; back.revive(); } }).detach();
        let tasks = vec![
            cx.spawn_in(window, async move |this, cx| while rung.next().await.is_some() {
                // The first news is shown at once and what comes behind it waits its turn: an answer does not lose a moment, and a
                // hundred pieces of it are not a hundred drawings. It waits for the instant at which what blinks moves, and one drawing
                // serves both. Where nobody sees it, fewer.
                while rung.try_recv().is_ok() {}
                let Ok(wait) = this.back_in(cx, |room, window, cx| {
                    room.changed(window, cx);
                    if crate::scenery::beat::seen(window) { crate::scenery::beat::wait(24.0, window) } else { Duration::from_millis(150) }
                }) else { return };
                cx.background_executor().timer(wait).await;
            }),
            cx.spawn_in(window, async move |this, cx| while let Some((chat, title, line)) = news.next().await {
                let _ = this.back_in(cx, |room, window, cx| {
                    crate::life::announce(room, chat, title, line, window, cx);
                });
            }),
            cx.spawn_in(window, async move |this, cx| while let Some(job) = asked.next().await {
                let Job { chat, tool, input, reply } = job;
                // A phone takes long to start: the pages do not wait for it.
                if tool == "phone_open" {
                    let this = this.clone();
                    cx.spawn(async move |cx| { let _ = reply.send(crate::simulator::answer(&this, cx, &chat, &input).await.map(|said| vec![Part::Text(said)])); }).detach();
                    continue;
                }
                // What waits for the user waits apart: the other pages do not wait with it.
                if tool.starts_with("web_") && this.update(cx, |room, _| crate::web::logins::asks(room, &chat, &tool, &input)).unwrap_or(false) {
                    let this = this.clone();
                    cx.spawn(async move |cx| { let _ = reply.send(crate::web::tools::answer(&this, cx, &chat, &tool, &input).await); }).detach();
                    continue;
                }
                let _ = reply.send(if crate::canvas::tools::answers(&tool) { crate::canvas::tools::answer(&this, cx, &chat, &tool, &input).await } else { crate::web::tools::answer(&this, cx, &chat, &tool, &input).await });
            }),
            cx.spawn_in(window, async move |this, cx| while let Some(news) = alive.next().await { if this.back_in(cx, |room, window, cx| room.felt(news, window, cx)).is_err() { return; } }),
            cx.spawn_in(window, async move |this, cx| while let Some((n, what)) = told.next().await {
                let _ = this.back_in(cx, |room, window, cx| crate::web::told(room, n, what, window, cx));
            }),
        ];
        let me = cx.weak_entity();
        let handle = window.window_handle();
        cx.on_system_notification_response(move |said, cx| { let chat = said.tag.to_string(); let _ = handle.update(cx, |_, window, cx| { let _ = me.update(cx, |room, cx| {
            if crate::inbox::pressed(room, &chat, window, cx) { return; }
            // What an automation asks or tells is answered in its page.
            if chat == bruh_core::routine::cloud::CARD { return settings::automations::page::visit(room, window, cx); }
            room.show(Some(chat), window, cx); crate::stage::open(room, crate::stage::Page::Chat, window, cx) }); }); });
        let mut room = Room {
            parts: crate::parts::Parts { computer: crate::computer::State::new(computers), ..Default::default() },
            new: fresh(&prefs), desk, remote, peers, target_peer: None, chat: None, fields, list: ListState::new(0, ListAlignment::Bottom, px(600.0)), shape: (None, 0, false), seen: 0, side: None, web,
            open: HashSet::new(), back: None, notice: opened.err(), goal: false, dig: false, compare: vec![], comparing: false, chosen: HashMap::new(), risky: None, proposing: false, risky_archive: false, files: vec![], foreseen: None, body, glass: Glass::new(), page: settings::Page::General, music: None, dictated: None, line: CallLine::default(), ear: (false, String::new()), reading: None, looking: String::new(), before: vec![], found: Default::default(), front: Default::default(), split: Default::default(), draft_files: HashMap::new(), drafts: HashMap::new(), _tasks: tasks, _subs: subs,
        };
        room.fields.text.update(cx, |f, cx| f.focus(window, cx));
        if room.body.prefs.on("wake", false) { room.body.voice().need_wake(true); room.body.voice().toggle(); }
        crate::owner::load(cx);
        crate::parts::start(&mut room, window, cx);
        room.changed(window, cx);
        room
    }
    /// The fields are made once: after a change of language their hints are said again.
    pub(crate) fn placeholders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fields.language = bruh_lang::now();
        let f = &self.fields;
        for (field, words) in [(&f.aim, t!("Qué tiene que ser verdad al terminar")), (&f.check, t!("Orden que lo comprueba, como «cargo test» (opcional)")), (&f.message, t!("Qué cambia")),
            (&f.title, t!("Título de la pull request")), (&f.phonic, t!("Pega la clave")), (&f.gemini, t!("Pega la clave")), (&f.name, t!("Noticias de IA")), (&f.peer_code, t!("Pega el código del otro equipo"))] {
            field.update(cx, |f, cx| f.set_placeholder(words, window, cx));
        }
        for (field, words) in [(&f.text, t!("Escribe a Bruh")), (&f.body, t!("Descripción")), (&f.prompt, t!("Por ejemplo: busca las 5 noticias de IA más importantes"))] {
            field.update(cx, |f, cx| f.set_placeholder(words, window, cx));
        }
        self.parts.typing.prompts.hiding_placeholder = false;
    }
    pub fn current(&self) -> Option<Chat> { self.chat.as_ref().and_then(|id| self.desk.read(|s| s.chat(id).cloned())) }
    pub fn front(&self) -> Option<Rc<Chat>> {
        let id = self.chat.as_ref()?;
        let mut kept = self.front.borrow_mut();
        // Copied again only when a conversation changed: with every piece of an answer it would cost megabytes a second.
        let old = kept.1.as_ref().filter(|c| c.id == *id).map(|_| kept.0);
        if let Some(new) = self.desk.read(|s| (old != Some(s.touched)).then(|| (s.touched, s.chat(id).cloned()))) { *kept = (new.0, new.1.map(Rc::new)); }
        kept.1.clone()
    }
    /// Looks at the conversation in front without copying it: drawing asks several times a frame and a long one weighs megabytes.
    pub fn of<R>(&self, look: impl FnOnce(&Chat) -> R) -> Option<R> { let id = self.chat.as_ref()?; self.desk.read(|s| s.chat(id).map(look)) }
    /// Whether his pointer is out on the screen.
    pub fn pointing(&self, cx: &App) -> bool { self.glass.pointing(cx) }
    /// Something is being answered here, by the model of the conversation or by the agents of its group.
    pub fn answering_here(&self) -> bool { self.live() || self.chat.as_ref().is_some_and(|id| self.desk.read(|s| s.is_band(id) && s.crew.at(id).next().is_some())) }
    pub fn live(&self) -> bool { self.chat.as_ref().is_some_and(|id| self.desk.read(|s| s.live.contains_key(id))) }
    pub fn say(&mut self, what: Result<(), String>, cx: &mut Context<Self>) { self.notice = what.err(); cx.notify(); }
    /// What the user answers to something that waits for them, from wherever they do it.
    pub fn decide(&mut self, ask: &str, answer: bruh_core::model::Answer, cx: &mut Context<Self>) {
        use bruh_core::model::Answer;
        let chime = match &answer { Answer::Deny => Chime::Deny, Answer::Chosen(_) => Chime::Send, _ => Chime::Allow };
        let done = self.desk.decide(ask, answer, false);
        if done.is_ok() { self.body.chimes.play(chime); }
        self.say(done, cx);
    }

    /// Keeps Bruh's pointer in sync with active work and internal drags.
    fn sync_cursor(&self, cx: &App) {
        let busy = self.live()
            || !self.parts.typing.coming.is_empty()
            || self.parts.speech.undoing.is_some()
            || self.parts.social.pending.iter().any(|p| p.loading)
            || self.of(|c| !c.ship.busy.is_empty()).unwrap_or(false)
            || self.chat.as_deref().is_some_and(|id| self.desk.read(|s| crate::crew::busy_for(s, id)));
        crate::cursor::set_loading(busy);
        crate::cursor::set_dragging(cx.has_active_drag());
    }
    /// A phone that may come in counts for keeping the computer awake.
    pub(crate) fn keep_reachable(&self) {
        self.body.reachable.store(self.remote.on(), std::sync::atomic::Ordering::Relaxed);
        self.body.hold_awake();
    }
    /// Something of the desk changed: the rows of the list follow it, and so does the face.
    pub(crate) fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.is_window_active() { self.see() }
        self.settle_own();
        self.forget_own();
        let (count, tail) = self.chat.as_ref().map(|id| self.desk.read(|s| (s.chat(id).map(|c| c.items.len()).unwrap_or(0), s.live.contains_key(id) || s.quick.get(id).is_some_and(|q| !q.is_empty()) || crate::crew::busy_for(s, id)))).unwrap_or_default();
        let tail = tail || self.chat.as_deref().is_some_and(|id| crate::speech::keeps(self, id));
        let shape = (self.chat.clone(), count, tail);
        // The last row is always there: with nothing at work it is only the margin under the conversation.
        let rows = count + usize::from(self.chat.is_some());
        if shape.0 != self.shape.0 || rows < self.seen { self.list.reset(rows); }
        else if shape != self.shape { let keep = self.shape.1.min(count); self.list.splice(keep..self.seen, rows - keep); }
        else if tail { self.list.remeasure_items(count..rows); }
        (self.shape, self.seen) = (shape, rows);
        self.sync_split();
        self.keep_reachable();
        if let Some(sound) = self.body.settle(&mut self.before) { self.body.chimes.play(sound); }
        if self.remote.joined.swap(false, std::sync::atomic::Ordering::Relaxed) { self.body.chimes.play(Chime::Link); }
        if let Some(why) = self.remote.untold() { self.notice = Some(why); }
        self.mood(cx);
        self.sync_cursor(cx);
        crate::parts::changed(self, window, cx);
        // More of the same answer is only for its column: the rest of the window is drawn again when its own words change.
        let outline = self.outline();
        let same = std::mem::replace(&mut self.parts.panes.outline, outline) == outline;
        let s = &self.parts.sides;
        let alone = !self.divided() && same && self.parts.stage.roomy() && self.side.is_none() && s.panel.value() <= 0.0 && s.place_in.value() <= 0.0 && !s.floating && !s.hides_room();
        if alone { crate::pane::words(self, cx) } else { cx.notify(); }
    }
    /// What the bar, the header and the field say of the work, in one number. What it leaves out is seen two seconds later at most.
    fn outline(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut all = DefaultHasher::new();
        self.chat.hash(&mut all);
        self.desk.read(|s| {
            for c in &s.chats { (&c.title, c.updated.to_bits(), c.items.len()).hash(&mut all); }
            let mut live: Vec<_> = s.live.iter().map(|(id, l)| (id, l.doing())).collect();
            live.sort();
            if let Some(id) = &self.chat {
                for t in s.todos.get(id).into_iter().flatten() { (&t.text, t.state as u8).hash(&mut all); }
                if let Some(c) = s.chat(id) { format!("{:?} {:?} {:?} {:?}", c.engine, c.access, c.goal, c.swarm).hash(&mut all); }
                s.pace.queue_counts(&bruh_core::pace::list_of(id)).hash(&mut all);
                (s.adding.get(id).map(Vec::len), s.quick.get(id).map(|all| (all.len(), all.iter().filter(|q| q.pending).count())), s.prompts.get(id).map(|p| (p.rev, p.loading, p.dismissed, p.text.is_some())), s.handed.get(id).map(Vec::len), s.coming.get(id).map(Vec::len), s.status(id) as u8).hash(&mut all);
            }
            // The ones at work for it are in the environment, over the field and as a number in the bar.
            for (who, h) in s.crew.helpers.working.iter().flat_map(|(who, all)| all.iter().map(move |h| (who, h))) { let near = self.chat.as_ref() == Some(who); (&h.id, h.state as u8, near.then(|| h.doing())).hash(&mut all); }
            let mut crew: Vec<_> = s.crew.live.keys().collect();
            crew.sort();
            (crew, s.jobs.len(), s.jobs.iter().filter(|j| j.working()).count()).hash(&mut all);
            (live, s.approvals.len(), s.routines.len(), s.archived.len(), s.queue.values().map(Vec::len).sum::<usize>()).hash(&mut all);
        });
        all.finish()
    }
    /// The call as he hears it, for the one on the desktop.
    fn mood(&self, cx: &mut Context<Self>) {
        let talk = self.body.calling().then(|| Talk { level: self.line.sound.level, his: self.line.sound.his, bars: self.line.sound.bars });
        crate::float::spoke(self, talk, cx);
    }

    // MARK: What the user does

    pub fn show(&mut self, chat: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        // A question beside another is seen beside it, whoever asks to see it.
        if chat.as_ref().is_some_and(|id| crate::aside::reveal(self, id, window, cx)) { return; }
        self.parts.aside.over = false;
        if let Some(id) = &chat { crate::recent::used(self, id); }
        // Choosing one puts the list and the connectors away.
        (self.parts.stage.browsing, self.parts.stage.choosing) = (false, false);
        // From the page of an agent or the music it comes to the chat, also when it is the same one.
        if self.parts.stage.page != crate::stage::Page::Chat {
            self.parts.stage.page = crate::stage::Page::Chat;
            self.body.chimes.play(Chime::Page);
            if self.chat == chat { self.fields.text.update(cx, |f, cx| f.focus(window, cx)); }
            cx.notify();
        }
        if self.chat == chat {
            if chat.is_none() { self.shut_panel(cx); }
            return;
        }
        crate::life::hush(self, false);
        // Each conversation keeps what was half written in it.
        let old = self.fields.text.read(cx).content();
        self.drafts.insert(self.chat.clone().unwrap_or_default(), old);
        let text = self.drafts.remove(&chat.clone().unwrap_or_default()).unwrap_or_else(|| InputContent::new(""));
        let swapped = self.swap_lists(&chat);
        if !self.files.is_empty() || self.parts.speech.quote.is_some() {
            self.draft_files.insert(self.chat.clone().unwrap_or_default(), (std::mem::take(&mut self.files), self.parts.speech.quote.take()));
        }
        let (files, quote) = self.draft_files.remove(chat.as_deref().unwrap_or("")).unwrap_or_default();
        self.files = files;
        self.parts.social.switch(self.chat.as_deref(), chat.as_deref());
        for id in [self.chat.clone(), chat.clone()].into_iter().flatten() { self.used(&id); }
        self.settle_own();
        self.save_panel();
        crate::simulator::leave(self);
        self.chat = chat;
        self.turn_own();
        self.parts.crew.inside = None;
        crate::stage::talks(self, cx);
        (self.back, self.notice, self.risky, self.risky_archive, self.goal, self.comparing, self.dig, self.parts.swarm.active) = (None, None, None, false, false, false, false, false);
        self.parts.sides.unread = None;
        if let Some(id) = &self.chat { self.desk.seen(id); self.desk.look(id); } else { self.new = fresh(&self.desk.read(|s| s.prefs.clone())); }
        self.parts.typing.rage.reset(text.text());
        self.parts.typing.scene.reset(text.text());
        self.fields.write(text, window, cx);
        self.changed(window, cx);
        self.parts.speech.quote = quote;
        if swapped {
            self.parts.speech.follow = false;
            self.parts.speech.down = None;
            self.parts.speech.page = None;
        }
        self.switch_panel(cx);
    }
    /// It is open: it does not go to «Hechas» for an hour. One that is there already stays, or it would jump away from the pointer.
    pub fn used(&mut self, id: &str) {
        if self.entries("").iter().any(|e| e.id == id && e.done.is_none()) { self.parts.sides.touch(id); }
    }
    pub fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) { self.send_as(Does::Add, window, cx) }
    /// The one that will answer gets ready while the message is written. Now and then, not with each letter, and out of the window's thread.
    fn foresee(&mut self, words: String, cx: &mut Context<Self>) {
        const EVERY: std::time::Duration = std::time::Duration::from_secs(2);
        if words.trim().is_empty() || self.live() || self.comparing || self.foreseen.is_some_and(|t| t.elapsed() < EVERY) { return; }
        self.foreseen = Some(std::time::Instant::now());
        let (desk, chat, new, files) = (self.desk.clone(), self.chat.clone(), self.new.clone(), self.files.clone());
        cx.background_executor().spawn(async move { match chat { Some(id) => desk.foresee(&id, &words, &files), None => desk.foresee_new(&new, &words, &files) }; }).detach();
    }
    /// `does` says how it goes with the task at work, if there is one.
    pub fn send_as(&mut self, does: Does, window: &mut Window, cx: &mut Context<Self>) {
        let words = self.fields.text.read(cx).value().trim().to_string();
        let words = crate::pulls::field::told(self, words, cx);
        let aim = if self.goal { self.fields.aim.read(cx).value().trim().to_string() } else { String::new() };
        if words.is_empty() && aim.is_empty() && self.files.is_empty() && self.parts.typing.coming.is_empty() && !self.parts.social.has_pending() && !crate::speech::holds(self) && crate::canvas::pointed(self).is_none() { return; }
        if crate::typing::dig::held(self, cx) { return; }
        // Read in the middle of a task it would be told to none: it is a task of its own.
        let does = if self.dig && does == Does::Add { Does::Queue } else { does };
        // It goes with what is still being copied, as soon as it is here.
        if crate::typing::coming::waits(self, does, window, cx) { return; }
        // With a place of the canvas to fill, the words are what goes in it.
        if aim.is_empty() && crate::canvas::told(self, &words, window, cx) { return self.body.chimes.play(Chime::Send); }
        if !self.dig && (crate::float::told(self, &words, cx) || crate::life::told(self, &words, window, cx)) { self.clean(window, cx); return; }
        if !crate::links::there(self, cx) { return; }
        // Asked beside, the conversation is left as it is.
        if aim.is_empty() && let Some(words) = crate::aside::told(&words) {
            let words = crate::speech::quoted(self, words.to_owned());
            self.clean(window, cx);
            return crate::aside::ask(self, &words, window, cx);
        }
        if aim.is_empty() && let Some(words) = crate::threads::told(&words) {
            let words = crate::speech::quoted(self, words.to_owned());
            self.clean(window, cx);
            return crate::threads::ask(self, &words, cx);
        }
        if aim.is_empty() && let Some(parsed) = crate::swarm::told(&words) {
            let files = std::mem::take(&mut self.files);
            let words = crate::speech::quoted(self, words);
            return crate::swarm::launch(self, Some(parsed), words, files, window, cx);
        }
        if aim.is_empty() && self.parts.swarm.active {
            let files = std::mem::take(&mut self.files);
            let words = crate::speech::quoted(self, words);
            return crate::swarm::launch(self, None, words, files, window, cx);
        }
        // Extract any social post URLs written directly in the prompt and merge with pasted post cards.
        let mut posts = std::mem::take(&mut self.parts.social.pending);
        let (inline_posts, words) = bruh_core::social::extract(&words);
        let mut newly_inline = Vec::new();
        for mut post in inline_posts {
            let key = post.key();
            if !posts.iter().any(|p| p.key() == key) && posts.len() < 4 {
                post.loading = true;
                newly_inline.push(post.clone());
                posts.push(post);
            }
        }
        // What was quoted goes with it.
        let words = crate::canvas::pointed_take(self, words);
        let words = crate::speech::quoted(self, words);
        self.body.chimes.play(if self.live() { Chime::Queue } else { Chime::Send });
        if crate::crew::mention::send(self, &words, window, cx) { return; }
        if self.comparing && self.chat.is_none() {
            let Some(project) = self.new.project.clone() else { self.notice = Some(t!("Elige un proyecto para comparar.").into()); cx.notify(); return };
            let compare_words = if posts.is_empty() { words.clone() } else {
                let block = bruh_core::social::prompt_block(&posts);
                if words.is_empty() { block } else { format!("{block}\n\n{words}") }
            };
            match self.desk.compare(&project, &compare_words, &self.compare, self.new.access) {
                Ok(all) => { self.clean(window, cx); self.show(all.into_iter().next(), window, cx); }
                Err(why) => { self.notice = Some(why); cx.notify(); }
            }
            return;
        }
        if self.chat.is_none() && let Some(peer_id) = self.target_peer.clone() {
            let peer_name = self.peers.find(&peer_id).map(|p| p.name).unwrap_or_else(|| peer_id.clone());
            let peers = self.peers.clone();
            let text_out = words.clone();
            self.clean(window, cx);
            self.notice = Some(tf!("Enviando a «{name}»…", name = peer_name));
            let sent = cx.background_executor().spawn(async move {
                peers.new_talk(&peer_id, "", &text_out, "", "", "", true)
            });
            cx.spawn_in(window, async move |room, cx| {
                let result = sent.await;
                let _ = room.update_in(cx, |room, _, cx| {
                    match result {
                        Ok(_talk_id) => {
                            room.body.chimes.play(Chime::Allow);
                            room.notice = Some(tf!("Iniciado en «{name}».", name = peer_name));
                        }
                        Err(fault) => {
                            room.notice = Some(fault.error);
                        }
                    }
                    cx.notify();
                });
            }).detach();
            cx.notify();
            return;
        }
        let id = match &self.chat {
            Some(id) => id.clone(),
            None => {
                let key = self.new.project.as_deref().unwrap_or("").to_owned();
                if self.parts.sides.marks.folded.remove(&key) { self.parts.sides.keep(); }
                let id = self.desk.start(self.new.clone());
                self.chat = Some(id.clone());
                crate::stage::talks(self, cx);
                crate::simulator::born(self, &id);
                id
            }
        };
        self.notice = None;
        self.parts.usage.told.clear();
        crate::typing::scene::leaves(self, cx);
        let files = std::mem::take(&mut self.files);
        if aim.is_empty() {
            let source = self.parts.links.chosen.take();
            self.parts.social.track_sent(&id, &posts);
            crate::pulls::field::sent(self, &id, &words);
            crate::typing::linked::sent(self, &id, &words);
            crate::outputs::sent(self, &id, &words, &files);
            crate::typing::dig::sent(self, &id, &words);
            let turn = self.desk.read(|s| s.live.get(&id).map(|l| l.turn.clone()));
            self.desk.send_posts(&id, &words, files, posts, source, matches!(does, Does::Queue | Does::Cut));
            if let Some(turn) = turn.filter(|_| does == Does::Cut) { self.desk.cut_in(&id, &turn); }
            for post in newly_inline {
                crate::social::resolve_async(self, post, Some(id.clone()), cx);
            }
        } else {
            let check = self.fields.check.read(cx).value().to_string();
            let extra = if posts.is_empty() { words } else {
                let block = bruh_core::social::prompt_block(&posts);
                if words.is_empty() { block } else { format!("{block}\n\n{words}") }
            };
            self.desk.aim(&id, &if extra.is_empty() { aim } else { format!("{aim}\n\n{extra}") }, &check, 12);
            self.goal = false;
            for f in [&self.fields.aim, &self.fields.check] { f.update(cx, |f, cx| f.set_value("", window, cx)); }
        }
        self.clean(window, cx);
        self.list.scroll_to_end();
        self.changed(window, cx);
    }
    /// What was waiting when a task was stopped goes back to where it was written, wherever that was.
    fn recover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let crate::crew::At::Chat(id) = self.parts.crew.at.clone() {
            let all = self.desk.take_back(&format!("{}{id}", bruh_core::crew::ASKS));
            if !all.is_empty() { crate::crew::recover(self, &id, all, window, cx); }
        }
        if let Some(id) = crate::aside::shown(self) { let all = self.desk.take_back(&id); if !all.is_empty() { crate::aside::recover(self, all, window, cx); } }
        let Some(id) = self.chat.clone() else { return };
        let all = self.desk.take_back(&id);
        if !all.is_empty() { self.rewrite(all, window, cx); }
    }
    /// Those words again in the field, over what was being written, with their files.
    pub(crate) fn rewrite(&mut self, all: Vec<Extra>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(source) = all.iter().find_map(|e| e.source.clone()) { self.parts.links.chosen = Some(source); }
        let posts: Vec<bruh_core::social::Post> = all.iter().flat_map(|e| e.posts.clone()).collect();
        let (quote, words, files) = unsaid(all);
        let words = crate::pulls::field::back(self, &words);
        if quote.is_some() { self.parts.speech.quote = quote; }
        self.files.extend(files);
        for post in posts {
            let key = post.key();
            if !self.parts.social.pending.iter().any(|p| p.key() == key) {
                self.parts.social.pending.push(post);
            }
        }
        let old = self.fields.text.read(cx).value().trim().to_string();
        self.fields.write([words, old].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n"), window, cx);
        cx.notify();
    }
    pub(crate) fn clean(&mut self, window: &mut Window, cx: &mut Context<Self>) { self.parts.typing.rage.reset(""); self.parts.typing.scene.reset(""); self.parts.typing.prompts.accepted = None; self.fields.text.update(cx, |f, cx| f.set_value("", window, cx)); }
    /// What the user picks or drops, with a copy of its own.
    pub fn attach(&mut self, paths: &[std::path::PathBuf], cx: &mut Context<Self>) {
        for path in paths {
            if self.files.len() + self.parts.typing.coming.len() >= 10 { self.notice = Some(t!("Puedes adjuntar hasta 10 archivos.").into()); break; }
            // What is at hand is copied before the next frame. The rest may take a while, and the window does not wait for it.
            if self.desk.near(path) { match self.desk.attach(path) { Ok(p) => { self.files.push(p); self.body.chimes.play(Chime::Attach); } Err(why) => self.notice = Some(why) } }
            else { match self.desk.spot(path) { Ok(to) => { crate::typing::coming::bring(self, path.clone(), bruh_core::coming::Coming::new(to), cx); self.body.chimes.play(Chime::Attach); } Err(why) => self.notice = Some(why) } }
        }
        cx.notify();
    }
    pub fn choose_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions { files: true, directories: cfg!(target_os = "macos"), multiple: true, prompt: Some(t!("Adjuntar").into()) });
        cx.spawn_in(window, async move |this, cx| { if let Ok(Ok(Some(paths))) = paths.await { let _ = this.update(cx, |room, cx| room.attach(&paths, cx)); } }).detach();
    }
    pub fn stop(&mut self, cx: &mut Context<Self>) { crate::life::hush(self, true); if let Some(id) = &self.chat { self.desk.stop(id); } cx.notify(); }
    // MARK: The voice, the hands and the music

    fn felt(&mut self, news: News, window: &mut Window, cx: &mut Context<Self>) {
        match news {
            News::Cue(bruh_hands::Cue::Looking { text }) => self.looking = text,
            News::Cue(cue) => {
                // From his head, or from the window if he is not on the desktop.
                let origin = crate::float::spot(self, cx).map(|s| point(px(s.head.0 / s.unit), px(s.head.1 / s.unit))).unwrap_or_else(|| window.bounds().center());
                let hands = self.body.hands.clone();
                if let Some((round, wait)) = self.glass.cue(cue, origin, move |w| hands.ghosts(w), cx) {
                    cx.spawn(async move |this, cx| { cx.background_executor().timer(wait).await; let _ = this.update(cx, |room, cx| room.glass.rest(round, cx)); }).detach();
                }
            }
            News::Heard(Heard::Status { on, text }) => {
                if on && !self.ear.0 { crate::float::react(self, bruh_figure::Mood::Listening, cx); }
                self.ear = (on, text);
            }
            News::Heard(Heard::Dictation(text)) => {
                if text.is_some() && self.dictated.is_none() {
                    self.body.chimes.play(Chime::Listen);
                    self.parts.typing.born = std::time::Instant::now();
                    self.parts.typing.dictation_end = Default::default();
                    self.parts.typing.voice_stream.reset();
                    crate::typing::voice::cancel_swell(self);
                } else if text.is_none() {
                    self.parts.typing.voice_stream.reset();
                }
                if let Some(raw) = &text { self.parts.typing.review.listen(raw, cx); }
                self.dictated = text;
            }
            News::Heard(Heard::Dictated(text)) => {
                self.dictated = None; self.body.chimes.play(Chime::Heard);
                let end = std::mem::take(&mut self.parts.typing.dictation_end);
                self.parts.typing.voice_stream.reset();
                let review = std::mem::take(&mut self.parts.typing.review);
                if end == crate::typing::voice::End::Drop || text.trim().is_empty() {
                    crate::typing::voice::cancel_swell(self);
                } else {
                    let (words, chips) = review.finish(&text);
                    let board = crate::canvas::dictating(self);
                    match &board { Some(field) => crate::canvas::write(field, &words, window, cx), None => self.put(&words, window, cx) }
                    crate::typing::voice::place(board.as_ref().unwrap_or(&self.fields.text), &words, &chips, cx);
                    if end == crate::typing::voice::End::Send { if board.is_some() { crate::canvas::send(self, window, cx) } else { self.send(window, cx) } }
                    crate::typing::voice::trigger_swell(self, cx);
                }
            }
            News::Heard(Heard::Lost(text)) => {
                self.dictated = None;
                self.parts.typing.voice_stream.reset();
                self.parts.typing.review = Default::default();
                crate::typing::voice::cancel_swell(self);
                match crate::canvas::dictating(self) { Some(field) => crate::canvas::write(&field, &text, window, cx), None => self.put(&text, window, cx) }
            }
            // His own announcement, wherever the user is.
            News::Rang(label) => {
                self.body.chimes.play(Chime::Timer);
                crate::float::react(self, bruh_figure::Mood::Delighted, cx);
                let chat = self.chat.clone().unwrap_or_default();
                cx.show_system_notification(SystemNotification { tag: chat.into(), title: "Bruh".into(), body: tf!("⏰ {label}: terminó el tiempo.", label = label).into(), actions: vec![] });
            }
            News::Heard(Heard::Command(text)) => { self.put(&text, window, cx); self.send(window, cx); }
            News::Heard(Heard::Reading { on, id }) => { self.reading = id.filter(|_| on); }
            News::Call(event) => match event {
                Event::Phase(p) => self.line.phase = Some(p),
                Event::Provider(p) => self.line.provider = format!("{p:?}"),
                Event::Chat(why) => { self.line.provider = self.body.voice_model(); self.line.notice = why; }
                Event::Caption { mine, text, .. } => { if !mine && self.looking == bruh_lang::tr(THINKING) { self.looking.clear(); } (self.line.mine, self.line.text) = (mine, text) }
                // The chat takes a moment: the card says so instead of «Te escucho».
                Event::Turn { .. } => self.looking = bruh_lang::tr(THINKING).into(),
                Event::Interrupted => self.looking.clear(),
                Event::Level(sound) => { self.line.sound = sound; self.mood(cx); }
                Event::Notice(text) => self.line.notice = text,
                Event::Ended { reason } => { crate::callcard::ended(self, &reason); self.looking.clear(); self.line = CallLine::default(); self.body.hang(); if !reason.is_empty() { self.notice = Some(reason); } self.body.chimes.play(Chime::Hang); self.mood(cx); }
                _ => {}
            },
            News::Aide(wish) => crate::aide::answer(self, wish, window, cx),
            News::Reads { chat, path, asked } => crate::outputs::read(self, &chat, &path, asked, cx),
            News::Filled(path) => crate::outputs::filled(self, &path, cx),
            News::Tune(asked) => crate::tunes::asked(self, asked, cx),
            News::Music => {
                if let Some(m) = &mut self.music { let news = m.poll(); crate::tunes::news(self, news, cx); }
            }
        }
        cx.notify();
    }
    fn put(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        let words = words.trim();
        if words.is_empty() { return; }
        let old = self.fields.text.read(cx).value().trim_end().to_string();
        self.fields.write(if old.is_empty() { words.to_owned() } else { format!("{old} {words}") }, window, cx);
    }
    pub fn dictate(&mut self, cx: &mut Context<Self>) {
        if self.dictated.is_some() { self.body.voice().end_dictation(); } else { self.parts.canvas.ui.dictates = false; crate::typing::voice::start(self, cx); }
        cx.notify();
    }
    /// Begins the live conversation, or ends it. It is one of all of Bruh, or of the chat in front when the user chose that.
    pub fn talk_aloud(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.body.calling() { self.body.hang(); return; }
        let id = crate::callcard::begin(self, window, cx);
        self.line = CallLine { phase: Some(Phase::Connecting), ..CallLine::default() };
        match self.body.ring(id) { Ok(()) => self.body.chimes.play(Chime::Call), Err(why) => { self.line = CallLine::default(); self.notice = Some(why); (self.side, self.page) = (Some(Side::Settings), settings::Page::Live); } }
        cx.notify();
    }
    pub fn tune(&mut self, on: bool, cx: &mut Context<Self>) {
        self.body.prefs.set("music", on);
        if !on { if let Some(m) = &mut self.music { m.stop(true); m.show(false); } self.music = None; crate::tunes::quiet(self, cx); }
        else if self.music.is_none() { let mut m = self.body.music(); m.listen(); m.show(true); self.music = Some(m); self.beat(cx); }
        cx.notify();
    }
    /// While there is music he follows it, adapting cadence to whether any window, floating avatar, notch or phone consumes it.
    pub fn beat(&mut self, cx: &mut Context<Self>) {
        let generation = self.parts.tunes.beat.start();
        let task = cx.spawn(async move |this, cx| loop {
            let Ok(wait) = this.update(cx, |room, cx| {
                if !room.parts.tunes.beat.current(generation) { return None; }
                let phone = room.remote.watching();
                let float_on = crate::float::visible(room, cx);
                let previewing = crate::tunes::previewing(room);
                let Some(m) = room.music.as_mut() else {
                    room.parts.tunes.beat.stop();
                    room.remote.tune(None);
                    return None;
                };
                m.remote(phone);
                let news = m.poll();
                let active = m.view.active;
                let consumed = active || previewing || float_on || phone || m.visible() || m.following();
                let wait = m.beat_wait_ms(float_on, previewing);
                if consumed {
                    let rhythm = m.frame();
                    if phone { room.remote.tune(crate::remote::tune_of(&m.view, rhythm.tempo)); }
                    if float_on || active || previewing { crate::float::heard(room, &rhythm, active, cx); }
                }
                crate::tunes::news(room, news, cx);
                let lyrics_wait = if float_on || active || previewing { crate::tunes::beat(room, cx) } else { None };
                Some(lyrics_wait.unwrap_or(wait))
            }) else { return };
            let Some(wait) = wait else { return };
            cx.background_executor().timer(Duration::from_millis(wait)).await;
        });
        self.parts.tunes.beat.keep(generation, task);
    }
    pub fn rewind(&mut self, item: &str, files: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.chat.clone() else { return };
        self.back = None;
        cx.notify();
        // With files it is git that works, and a big project takes its time: the window does not wait for it.
        let (desk, item, at) = (self.desk.clone(), item.to_owned(), id.clone());
        let done = cx.background_executor().spawn(async move { desk.rewind(&at, &item, files) });
        cx.spawn_in(window, async move |this, cx| {
            let done = done.await;
            this.back_in(cx, |room, window, cx| {
                if done.is_ok() { room.body.chimes.play(Chime::Undo); }
                match done {
                    // Another conversation may be in front by now, with something half written.
                    Ok((words, _)) if room.chat.as_ref() == Some(&id) => { room.notice = None; room.fields.write(words, window, cx); }
                    Ok((words, _)) => { room.drafts.insert(id, words.into()); }
                    Err(why) => room.notice = Some(why),
                }
                room.changed(window, cx);
            }).ok();
        }).detach();
    }
    /// What is in front of the user is read, unless they left it for later themselves.
    fn see(&self) { if let Some(c) = &self.chat { if self.parts.sides.unread.as_ref() != Some(c) { self.desk.seen(c); } } }
    pub fn turn_to(&mut self, side: Side, cx: &mut Context<Self>) {
        self.side = if self.side == Some(side) { None } else { Some(side) };
        if self.side == Some(Side::Changes) { if let Some(id) = &self.chat { self.desk.look(id); } }
        cx.notify();
    }
    /// The browser in the panel. With no page yet, the caret waits where its address is written.
    pub fn open_web(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.side = Some(Side::Web);
        if !self.web.opened() { self.fields.address.update(cx, |f, cx| f.focus(window, cx)); }
        cx.notify();
    }
    /// A model opened a page for its conversation: the user sees it there, now or on coming back to it. Only the first time in each
    /// one, so that a panel they shut stays shut.
    pub fn show_web(&mut self, chat: &str) {
        // The one of an agent or a subagent waits to be looked at.
        if self.whose_tools(chat) != chat || std::mem::replace(&mut self.web_of(chat).seen, true) { return; }
        if self.whose() == chat { self.side = Some(Side::Web); } else { self.parts.sides.panels.entry(chat.to_owned()).or_insert(Side::Web); }
    }
    pub fn visit(&mut self, to: &str, window: &mut Window, cx: &mut Context<Self>) {
        match self.web.open(to, window) {
            Ok(()) => self.side = Some(Side::Web),
            Err(why) if self.side == Some(Side::Web) => self.web.error = Some(why),
            Err(why) => self.say(Err(why), cx),
        }
        cx.notify();
    }
    /// What the user pointed at in the page goes to the message, after what was already written.
    pub(crate) fn picked(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        let old = self.fields.text.read(cx).value().trim_end().to_string();
        self.fields.write(if old.is_empty() { words.to_owned() } else { format!("{old}\n\n{words}") }, window, cx);
        cx.notify();
    }
    /// Work that takes a while goes to another thread, and what went wrong comes back here.
    pub fn later(&mut self, cx: &mut Context<Self>, work: impl FnOnce(&Arc<Desk>) -> Result<String, String> + Send + 'static) {
        let desk = self.desk.clone();
        cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { work(&desk) }).await;
            let _ = this.update(cx, |room, cx| { room.notice = match done { Ok(said) => (!said.is_empty()).then_some(said), Err(why) => Some(why) }; cx.notify(); });
        }).detach();
    }
}

fn fresh(prefs: &Prefs) -> New { New { project: prefs.project.clone().filter(|p| std::path::Path::new(p).is_dir()), engine: prefs.engine.clone(), access: prefs.access, apart: prefs.apart, ..New::default() } }
fn computer() -> String {
    static NAME: Mutex<Option<String>> = Mutex::new(None);
    NAME.lock().unwrap().get_or_insert_with(|| {
        let ask = if cfg!(target_os = "macos") { ("scutil", &["--get", "ComputerName"][..]) } else { ("hostname", &[][..]) };
        bruh_core::process::run(ask.0, ask.1, &bruh_core::process::home(), 3).map(|r| r.text().trim().to_owned()).ok().filter(|n| !n.is_empty()).unwrap_or(t!("Mi ordenador").into())
    }).clone()
}

/// What was sent, as it was before: what it quoted, its words and its files. Of several, the words are one text.
pub(crate) fn unsaid(all: Vec<Extra>) -> (Option<crate::speech::Quote>, String, Vec<String>) {
    let (one, mut quote, mut words, mut files) = (all.len() == 1, None, vec![], vec![]);
    for e in all {
        let bare = !e.files.is_empty() && e.text == t!("Mira lo que adjunto.");
        files.extend(e.files);
        if bare { continue; }
        match crate::speech::Quote::unwrap(&e.text).or_else(|| crate::canvas::pointed_sent(&e.text)).filter(|_| one) { Some((q, rest)) => { quote = Some(q); words.push(rest) } None => words.push(e.text) }
    }
    (quote, words.into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join("\n\n"), files)
}
impl Room {
    /// What one column of the big window shows.
    pub(crate) fn pane(&mut self, kind: pane::Kind, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let chat = self.front();
        match kind {
            pane::Kind::Rail => self.rail_body(window, cx),
            pane::Kind::Column => { let roomy = self.parts.stage.roomy(); crate::card::column(self, chat.as_deref(), roomy, window, cx) }
            pane::Kind::Head => crate::card::header(self, crate::stage::View::Chat, chat.as_deref(), true, window, cx),
            pane::Kind::Talk => { let talk = crate::card::talk(self, chat.as_deref(), true, window, cx); div().size_full().flex().flex_col().child(talk).into_any_element() }
            pane::Kind::Field => self.composer(chat.as_deref(), window, cx).into_any_element(),
            pane::Kind::Place => self.surroundings(window, cx),
            pane::Kind::Dock => crate::crew::dock::body(self, window, cx),
            pane::Kind::List => self.threads_page(true, window, cx),
            pane::Kind::Panel => match self.parts.sides.drawn { Some(side) => { let wide = if self.panel_under(window) { self.half_width() } else { self.parts.sides.width.value() }; self.panel(side, chat.as_deref(), wide, window, cx) } None => Empty.into_any_element() },
        }
    }
}
impl Render for Room {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The language menu can belong to a different window. Update the persistent
        // inputs in the chat's own window, without replacing their drafts.
        if self.fields.language != bruh_lang::now() {
            cx.defer_in(window, |room, window, cx| room.placeholders(window, cx));
        }
        if self.desk.read(|s| !s.back.is_empty()) { cx.defer_in(window, |room, window, cx| room.recover(window, cx)); }
        use crate::stage::{self, Shape};
        let l = Look::of(cx);
        let s = &self.parts.stage;
        let (roomy, card, glow, lay, arrow) = (s.roomy(), s.shape != Shape::Room, s.glow, s.lay, s.arrow);
        crate::crew::mention::gather(self, window, cx);
        stage::frost(self, cx);
        crate::scenery::shaped(card, window, cx);
        // Put away it only keeps what it had: nothing is laid out for nobody.
        self.sync_cursor(cx);
        let chat = self.front();
        let frame = div().id("room").size_full().relative().overflow_hidden().text_color(l.ink).text_size(px(14.0))
            .capture_any_mouse_down(cx.listener(|room, _, _, cx| stage::clicked(room, cx)))
            .on_drop(cx.listener(|room, paths: &ExternalPaths, _, cx| { let paths = paths.paths().to_vec(); room.attach(&paths, cx) }))
            .on_action(cx.listener(|room, _: &NewChat, window, cx| crate::card::new_chat(room, window, cx)))
            .on_action(cx.listener(|room, _: &TogglePanel, _, cx| if room.parts.stage.roomy() && room.side != Some(Side::Settings) { crate::outputs::toggle(room, cx) }))
            .on_action(cx.listener(|room, _: &StopTask, window, cx| room.halt(window, cx)))
            .on_modifiers_changed(cx.listener(|room, e: &ModifiersChangedEvent, window, cx| crate::recent::loosened(room, e.modifiers, window, cx)))
            .on_action(cx.listener(|room, _: &stage::Shut, window, cx| stage::away(room, window, cx)))
            .on_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" && !e.keystroke.modifiers.modified() { stage::escape(room, window, cx) }));
        if card {
            (self.parts.panes.lifted, self.parts.panes.parted) = (false, false);
            let what = crate::card::column(self, chat.as_deref(), false, window, cx);
            let over = crate::parts::over(self, window, cx);
            // The ground goes on to the end of the arrow, whose outline cuts the window: by itself the arrow was only the glass of the
            // system, and took the colour of the desktop beside a card with the one of the theme.
            use stage::geometry::Side as At;
            let (around, corner) = (px(stage::geometry::rim()), px(stage::geometry::corner()));
            let rim = |side: At| if arrow.is_some_and(|a| a.side == side) { px(0.0) } else { around };
            let ground = div().absolute().top(rim(At::Top)).bottom(rim(At::Bottom)).left(rim(At::Left)).right(rim(At::Right)).rounded(corner).overflow_hidden()
                .bg(crate::scenery::card_ground(cx)).child(crate::scenery::behind(self, window, cx));
            return frame.child(ground).child(div().absolute().top(around).bottom(around).left(around).right(around).rounded(corner).overflow_hidden().child(self.parts.card.menus.measure()).child(what))
                .child(stage::rim(arrow, cx)).children(stage::edges(self, cx)).children(over);
        }
        let over = crate::parts::over(self, window, cx);
        // A page of the browser goes over everything the window draws: it is seen only while its panel is.
        if !self.parts.sides.shows_web() || lay.is_some() || crate::parts::covered(self, cx) { self.web.hide(); }
        if lay.is_some() { crate::simulator::hide(self); }
        // The settings have the whole window, and what is under them would show through.
        let hides_room = self.parts.sides.hides_room();
        let hosted = !hides_room && crate::canvas::hosts(self);
        let embedded = !hides_room && !hosted;
        // The classic one has no frame: the page is the window.
        let framed = embedded && crate::interface::new();
        let body = (!hides_room).then(|| {
            pane::begin(self, window);
            let reading = !crate::card::bare(self, chat.as_deref());
            let land = crate::card::lift(self, chat.as_deref(), roomy, cx).then(|| crate::landscape::behind(self, reading, window, cx)).flatten();
            let rail = self.rail(cx);
            // Over the whole canvas the chat is drawn by it.
            self.parts.panes.hosted = hosted;
            let what = if hosted { div().size_full().into_any_element() } else { self.workspace(pane::of(self, pane::Kind::Column, cx), window, cx) };
            let dock = crate::crew::dock::slot(self, window, cx);
            let expanded = self.panel_expanded();
            let place = self.place_slot(cx);
            let panel = self.panel_slot(window, cx);
            let main = (!expanded).then(|| div().flex_1().min_w_0().h_full().overflow_hidden().relative().children(land).child(what).children(dock));
            let workspace: AnyElement = if !framed {
                let list = (embedded && !expanded).then(|| self.threads_slot(cx)).flatten();
                div().flex_1().min_w_0().h_full().flex().children(list).children(main).children(place).child(panel).into_any_element()
            } else {
                // The backdrop is painted inside the page, and the frame over them all: its curve is what rounds it.
                let backdrop = crate::scenery::behind(self, window, cx);
                let inset = px(crate::sides::geometry::SHELL_INSET);
                let list = (!expanded).then(|| self.threads_slot(cx)).flatten();
                let left = crate::sides::shell::starts(self) - if self.parts.sides.floating { 0.0 } else { crate::sides::geometry::BAR * self.parts.sides.rail.value() };
                div().flex_1().min_w_0().h_full().relative()
                    .child(div().absolute().top(inset).bottom(inset).right(inset).left(px(left)).overflow_hidden().when_some(crate::scenery::page_ground(true, cx), |d, ground| d.bg(ground))
                        .child(backdrop)
                        // What it holds leaves the line of the frame free.
                        .child(div().size_full().p(px(1.0)).flex().children(list).children(main).children(place).child(panel))
                        .child(crate::sides::shell::frame(self, cx)))
                    .into_any_element()
            };
            let tools = embedded.then(|| crate::sides::shell::tools(self, cx)).flatten();
            div().size_full().relative().flex().when(framed, |d| d.bg(crate::scenery::shell_chrome(cx))).child(rail).child(workspace).children(tools)
        });
        // While the window goes over it, it is as big as it will be, in the middle and against the top, so nothing in it moves.
        let view = window.viewport_size();
        let size = lay.unwrap_or(view);
        let onboarding_open = self.parts.scenery.onboarding.is_some();
        let lights = if cfg!(windows) && crate::cards::zoomed(cx) {
            deferred(crate::sides::lights(window, cx)).with_priority(3).into_any_element()
        } else {
            crate::sides::lights(window, cx)
        };
        // During in-app onboarding, keep the window's traffic lights in the blurred app layer behind
        // the modal overlay so they never overlap the onboarding card's top-left corner.
        let mut layer = div().absolute().top_0().left((view.width - size.width) / 2.0).w(size.width).h(size.height).opacity(glow).children(body);
        layer = if onboarding_open { layer.child(lights).children(over) } else { layer.children(over).child(lights) };
        // The settings bring their own page, inside of the same frame.
        if framed || hides_room && crate::interface::new() {
            frame.bg(crate::scenery::shell_chrome(cx)).child(layer)
        } else {
            frame.when_some(crate::scenery::page_ground(false, cx), |d, ground| d.bg(ground)).child(crate::scenery::behind(self, window, cx)).child(div().absolute().inset_0().bg(crate::scenery::ground(cx))).child(layer)
        }
    }
}
