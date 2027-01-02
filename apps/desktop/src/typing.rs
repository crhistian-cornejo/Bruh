//! The composer: its menus, the models and their effort, the project, the access, the files and the arrow that sends.
//! `room/field.rs` puts it on the screen; this is what it is made of and what it remembers.
pub mod acts;
pub mod additions;
pub(crate) mod catalog;
pub mod controls;
mod create;
pub mod dig;
pub(crate) mod effort;
pub(crate) mod favourites;
pub mod enter;
pub(crate) mod git;
pub(crate) use git::read as read_head;
mod pareto;
pub mod places;
pub mod picker;
pub mod pill;
pub mod prompts;
pub mod rage;
pub mod scene;
pub mod scores;
pub mod send;
pub mod coming;
pub mod hand;
pub mod images;
pub mod linked;
pub mod sheets;
pub mod offer;
pub mod suggest;
pub mod tasks;
pub mod touch;
pub mod tray;
pub mod voice;

use crate::room::Room;
use bruh_core::model::Client;
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState};
use std::{borrow::Cow, cell::Cell, path::PathBuf, rc::Rc, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

/// The pictures of this part, inside the program, and then those of the icon set.
pub struct Assets;
macro_rules! own { ($($name:literal),*) => { &[$(($name, include_bytes!(concat!("../assets/", $name)) as &[u8])),*] }; }
const OWN: &[(&str, &[u8])] = own!("providers/claude.svg", "providers/codex.svg", "formats/pdf.svg", "formats/word.svg", "formats/excel.svg", "formats/powerpoint.svg");
impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = OWN.iter().find(|(name, _)| *name == path) { return Ok(Some(Cow::Borrowed(*bytes))); }
        if let Some(logo) = crate::speech::brand::asset(path) { return Ok(Some(Cow::Borrowed(logo))); }
        if let Some(icon) = crate::explorer::icons::asset(path) { return Ok(Some(Cow::Borrowed(icon))); }
        if let Some(drawn) = crate::symbols::load(path) { return Ok(Some(drawn)); }
        gpui_kit_assets::AllAssets.load(path)
    }
    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut all = gpui_kit_assets::AllAssets.list(path)?;
        all.extend(OWN.iter().filter(|(name, _)| name.starts_with(path)).map(|(name, _)| SharedString::from(*name)));
        Ok(all)
    }
}

pub use bruh_ui::{beat::since, components::menu};
fn now() -> f64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) }

/// The height of the field goes to its new size with a spring, and what is inside is cut meanwhile.
#[derive(Default)]
pub struct Grow { seen: Rc<Cell<f32>>, high: crate::feel::Moving, born: bool }
impl Grow {
    pub fn around(&mut self, inner: impl IntoElement, window: &mut Window, cx: &App) -> Div {
        let target = self.seen.get();
        if target > 0.0 {
            if !self.born || cx.reduce_motion() { self.high.jump(target); self.born = true; } else { self.high.to(target, crate::feel::smooth(0.2)); }
        }
        if self.high.moving() { window.request_animation_frame(); }
        let seen = self.seen.clone();
        let inside = div().relative().child(inner).child(canvas(move |b, window, _| {
            let high = f32::from(b.size.height);
            if (seen.get() - high).abs() > 0.5 { seen.set(high); window.request_animation_frame(); }
        }, |_, _, _, _| {}).absolute().inset_0());
        div().flex_none().overflow_hidden().when(self.born, |d| d.h(px(self.high.value()))).child(inside)
    }
}

/// What this part keeps in the window.
pub struct State {
    /// Where the composer is, so that the menu of models stands over its button.
    pub composer_at: Rc<Cell<Bounds<Pixels>>>,
    /// Where the button of the model is, which the menu stands over when it is under the field.
    pub model_at: Rc<Cell<Bounds<Pixels>>>,
    /// The field being made is the one of the half of a divided chat without the keyboard.
    pub drawn_aside: bool,
    /// What the documents behind the field cover of the conversation.
    pub cover: sheets::Cover,
    pub picker: Option<picker::Picker>,
    pub query: Option<Entity<InputState>>,
    /// The language the search field was last written in: it is made once and has to follow.
    said: Option<bruh_lang::Lang>,
    pub scores: scores::Scores,
    /// The models Codex lists, in its order.
    pub knob: Option<Entity<effort::Knob>>,
    pub send: send::Send,
    pub grow: Grow,
    pub images: images::State,
    pub rage: rage::Rage,
    pub scene: scene::Scene,
    pub suggest: suggest::Suggest,
    pub prompts: prompts::State,
    /// The other conversations named in what is written.
    pub linked: linked::State,
    /// The draft whose suggestions were closed with Escape.
    pub dismissed: Option<String>,
    /// The documents of an answer that were taken from behind the field, with their conversation.
    pub put_away: std::collections::HashSet<(String, String)>,
    /// The documents of the conversation, to be named again.
    pub hand: hand::State,
    /// What was attached and is still being copied, and the message that waits for it.
    pub coming: Vec<bruh_core::coming::Coming>,
    pub held: Option<coming::Held>,
    /// The folder of the project in sight and what git says of it.
    pub head: (PathBuf, git::Head),
    /// The orders of git that are over in the answer under way, and one more while there is an answer.
    gits: usize,
    /// What is being done with git, and in which folder: one thing at a time.
    pub acting: Option<(PathBuf, bruh_core::git::next::Act)>,
    /// A union that clashed, until somebody settles it or it is left.
    pub clash: Option<(PathBuf, bruh_core::git::next::Act, String)>,
    turn: crate::feel::Moving,
    /// The conversation whose model was changed with its task at work: the new one answers what comes after.
    pub after: Option<String>,
    pub dictation_end: voice::End,
    pub review: voice::Review,
    pub voice_stream: voice::Stream,
    pub voice_swell: Option<Instant>,
    /// The loudness of the call, a bar for each step, and whether its frames are being asked.
    pub heard: Vec<bruh_voice::Bar>,
    pub waving: bool,
    pub born: Instant,
    /// The conversation and how many messages of its own it had, to see one leave.
    counted: (Option<String>, usize),
    _subs: Vec<Subscription>,
}
impl Default for State {
    fn default() -> Self {
        State { composer_at: Rc::default(), model_at: Rc::default(), drawn_aside: false, cover: Default::default(), picker: None, query: None, said: None, scores: scores::Scores::default(), knob: None, send: send::Send::default(), images: Default::default(), grow: Grow { seen: Rc::default(), high: crate::feel::Moving::new(0.0), born: false },
            rage: rage::Rage::default(), scene: scene::Scene::default(), suggest: suggest::Suggest::default(), prompts: prompts::State::default(), linked: Default::default(), dismissed: None, put_away: Default::default(), hand: Default::default(), coming: vec![], held: None, head: Default::default(), gits: 0, acting: None, clash: None, turn: crate::feel::Moving::new(0.0), after: None, dictation_end: voice::End::Write, review: Default::default(), voice_stream: voice::Stream::default(), voice_swell: None, heard: vec![], waving: false, born: Instant::now(), counted: (None, 0), _subs: vec![] }
    }
}
impl State {
    /// How far round the arrow of the model button is, from 0 to 1.
    pub fn chevron(&mut self, open: bool, still: bool) -> f32 {
        let goal = if open { 1.0 } else { 0.0 };
        if still { self.turn.jump(goal) } else { self.turn.to(goal, crate::feel::snappy(0.25)) }
        self.turn.value()
    }
    pub fn turning(&self) -> bool { self.turn.moving() }
    pub fn knob(&mut self, cx: &mut App) -> Entity<effort::Knob> { self.knob.get_or_insert_with(|| cx.new(|_| effort::Knob::default())).clone() }
}

fn scores_file() -> PathBuf { bruh_core::store::home().join("artificial-analysis.json") }
/// One page, asked with the program every computer has. Nothing of the user goes in it.
fn download(path: String) -> Vec<scores::Point> {
    let url = format!("https://artificialanalysis.ai/{path}");
    let agent = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";
    bruh_core::process::run("curl", &["-sSfL", "--max-time", "20", "-A", agent, &url], &bruh_core::process::home(), 25).ok().filter(|r| r.ok).map(|r| scores::parse(&r.text())).unwrap_or_default()
}
fn fetch(room: &mut Room, page: String, cx: &mut Context<Room>) {
    // A script that only looks at the window stays off the network.
    if cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some() { return; }
    let at = now();
    if !room.parts.typing.scores.wants(&page, at) { return; }
    let path = if page.is_empty() || page.starts_with("providers/") { page.clone() } else { format!("models/{page}") };
    cx.spawn(async move |this, cx| {
        let found = cx.background_executor().spawn(async move { download(path) }).await;
        let _ = this.update(cx, |room, cx| {
            if found.is_empty() { room.parts.typing.scores.failed(&page); return; }
            for more in room.parts.typing.scores.took(&page, found, at) { fetch(room, more, cx); }
            let saved = room.parts.typing.scores.saved();
            cx.background_executor().spawn(async move { if let Ok(text) = serde_json::to_vec(&saved) { let _ = std::fs::write(scores_file(), text); } }).detach();
            cx.notify();
        });
    }).detach();
}
/// What the menu of a client needs: the list of its models and the page of each.
pub fn refresh_scores(room: &mut Room, client: Client, cx: &mut Context<Room>) {
    fetch(room, String::new(), cx);
    let Some(house) = scores::house(client) else { return };
    fetch(room, format!("providers/{house}"), cx);
    for release in scores::newest(&room.parts.typing.scores.releases(house), "") { fetch(room, release, cx); }
    // What Antigravity lends is measured among the models of its maker, and there it may not be the newest.
    let lent: Vec<String> = bruh_core::catalog::offered(client, &room.parts.clients.lists).into_iter().filter(|m| bruh_core::catalog::lent(client, &m.id)).map(|m| m.id).collect();
    if let (false, Some(maker)) = (lent.is_empty(), scores::house(Client::Claude)) {
        fetch(room, format!("providers/{maker}"), cx);
        for release in lent.iter().filter_map(|m| room.parts.typing.scores.release(m)).collect::<Vec<_>>() { fetch(room, release, cx); }
    }
}

/// The folder the work happens in: the copy if there is one, else the project.
fn folder_of(room: &Room) -> Option<PathBuf> {
    room.of(|c| c.copy.as_ref().map(|c| c.path.clone()).or_else(|| c.project.clone())).unwrap_or_else(|| room.new.folder()).map(PathBuf::from)
}
fn look_at_git(room: &mut Room, cx: &mut Context<Room>) -> gpui::Task<()> {
    let Some(folder) = folder_of(room) else { return gpui::Task::ready(()) };
    let project = room.of(|c| c.project.clone()).unwrap_or_else(|| room.new.project.clone()).map(PathBuf::from);
    // The server is asked now and then while somebody is looking, at the pace of `git::server`: what is new in it is told in the next look.
    if cx.active_window().is_some() && room.desk.read(|s| s.prefs.git.fresh) {
        let at = folder.clone();
        cx.background_executor().spawn(async move { bruh_core::git::server::look(&at, 30); }).detach();
    }
    cx.spawn(async move |this, cx| {
        let seen = folder.clone();
        let head = cx.background_executor().spawn(async move { git::Head { places: project.map(|p| git::places(&p)).unwrap_or_default(), ..git::read(&seen) } }).await;
        let _ = this.update(cx, |room, cx| { 
            let next = (folder, head);
            // Of a divided chat the other thread keeps its own: what is read of its folder is not of the one in hand.
            let (mine, aside) = (room.parts.typing.head.0 == next.0, room.aside_head());
            let theirs = aside.0 == next.0;
            if theirs && *aside != next { *aside = next.clone(); cx.notify(); }
            if (mine || !theirs) && room.parts.typing.head != next { room.parts.typing.head = next; cx.notify(); }
        });
    })
}
/// Takes the conversation in front, or the one about to begin, to another branch or worktree of its project.
pub fn go(room: &mut Room, spot: bruh_core::desk::Spot, cx: &mut Context<Room>) {
    let (desk, chat) = (room.desk.clone(), room.chat.clone());
    let Some(project) = room.of(|c| c.project.clone()).unwrap_or_else(|| room.new.project.clone()) else { return };
    room.notice = None;
    cx.spawn(async move |this, cx| {
        let (at, of) = (chat.clone(), project.clone());
        let done = cx.background_executor().spawn(async move { match &at { Some(id) => desk.go(id, &spot).map(|()| None), None => desk.reach(&of, &spot) } }).await;
        let _ = this.update(cx, |room, cx| {
            let done = done.map(|copy| if chat.is_none() && room.new.project.as_ref() == Some(&project) { (room.new.copy, room.new.apart) = (copy, false); });
            room.say(done, cx);
            look_at_git(room, cx).detach();
        });
    }).detach();
}
/// Whether what comes next works in a worktree of its own or in the folder of the user. Going back to one it had returns to it, if it
/// still holds work.
pub fn apart(room: &mut Room, on: bool, cx: &mut Context<Room>) {
    use bruh_core::desk::Spot;
    // What was chosen last is what the next ones begin with.
    room.desk.prefer(|p| p.apart = on);
    room.new.apart = on;
    let Some((copy, left)) = room.of(|c| (c.copy.is_some(), c.left.last().map(|l| l.root.clone()))) else { room.new.copy = None; return cx.notify() };
    if on && copy { return cx.notify(); }
    if copy { return go(room, Spot::Folder, cx); }
    if let (true, Some(root)) = (on, left) { return go(room, Spot::Tree(root), cx); }
    if let Some(id) = &room.chat { room.desk.edit(id, |c| (c.apart, c.base) = (on, String::new())); }
    cx.notify();
}
/// The branch and the changes of the project in sight, asked again when it is another one.
pub fn head_of(room: &mut Room, folder: &std::path::Path, cx: &mut Context<Room>) -> git::Head {
    if room.parts.typing.head.0 != folder { room.parts.typing.head = (folder.to_owned(), git::Head::default()); look_at_git(room, cx).detach(); }
    room.parts.typing.head.1.clone()
}

/// The same for whatever is in front: its surroundings say it, and the field only looks after it.
pub fn follow_head(room: &mut Room, cx: &mut Context<Room>) { if let Some(folder) = folder_of(room) { head_of(room, &folder, cx); } }

/// What is offered for the word being typed, if any.
pub fn suggestions(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<Div> {
    images::follow(room, window, cx);
    crate::crew::mention::mark(room, cx);
    if let Some(agents) = crate::crew::mention::suggestions(room, window, cx) { return Some(agents); }
    let text = room.fields.text.read(cx).value().to_string();
    let typed = suggest::token(&text).filter(|_| room.parts.typing.dismissed.as_deref() != Some(text.as_str()));
    let Some((mark, typed)) = typed else { room.parts.typing.suggest.items.clear(); return None };
    if mark == '/' && room.parts.typing.suggest.mark != Some('/') || mark == '/' && !room.parts.typing.suggest.items.iter().any(|e| matches!(e, suggest::Entry::Skill(_))) { crate::clients::load_skills(room, false, cx); }
    // A «#» just written looks again, as `Brain.typed` does.
    if mark == '#' && typed.is_empty() { crate::life::projects::look(room, false, cx); }
    let all: Vec<suggest::Entry> = if mark == '#' { room.desk.read(|s| s.prefs.projects.iter().map(|p| suggest::Entry::Project(p.into())).collect()) }
        else {
            // Built-in commands go first, and only at the start of the message.
            let mut beside = vec![];
            if suggest::without(&text).trim().is_empty() {
                beside.push(suggest::Entry::Swarm);
                if crate::aside::can(room) { beside.extend([suggest::Entry::Aside, suggest::Entry::Thread]); }
            }
            beside.into_iter().chain(skills(room).into_iter().map(suggest::Entry::Skill)).collect()
        };
    let items = suggest::search(typed, all);
    let loading = room.parts.clients.loading_skills();
    let s = &mut room.parts.typing.suggest;
    if s.mark != Some(mark) || s.items != items { (s.mark, s.items) = (Some(mark), items); s.light.first(); }
    let from = suggest::without(&text).len();
    Some(suggest::view(room, from, loading, window, cx))
}
/// Those there are to choose from here: the installed ones and those of the project.
pub fn skills(room: &Room) -> Vec<bruh_core::skills::Skill> {
    let folder = match room.front() { Some(c) => c.copy.as_ref().map(|k| k.path.clone()).or(c.project.clone()), None => room.new.project.clone() };
    folder.filter(|f| !f.is_empty()).map_or_else(|| room.desk.skills(), |f| room.desk.skills_of(std::path::Path::new(&f)))
}
pub fn take_suggestion(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some(entry) = room.parts.typing.suggest.items.get(room.parts.typing.suggest.light.at).cloned() else { return };
    let mut rest = suggest::without(&room.fields.text.read(cx).value()).to_owned();
    room.body.chimes.play(bruh_system::chime::Chime::Pick);
    match &entry {
        suggest::Entry::Project(path) => {
            let path = path.to_string_lossy().into_owned();
            room.desk.prefer(|p| p.project = Some(path.clone()));
            // A conversation that began stays where it was: the project opens a new one, as in `Brain.enter`.
            if room.front().is_some_and(|c| !c.items.is_empty()) {
                // What was written goes with the new one, not into the draft of the old.
                room.fields.text.update(cx, |f, cx| f.set_value("", window, cx));
                room.show(None, window, cx);
            }
            room.new.project = Some(path);
        }
        // What it asks comes after it.
        suggest::Entry::Aside => rest = "/side ".into(),
        suggest::Entry::Thread => rest = "/hilo ".into(),
        suggest::Entry::Swarm => rest = "/swarm ".into(),
        // It stays written in the message, after the ones already chosen.
        suggest::Entry::Skill(skill) => {
            if rest.chars().next_back().is_some_and(|c| !c.is_whitespace()) { rest.push(' '); }
            rest.push_str(&format!("/{} ", skill.short()));
        }
    }
    room.parts.typing.suggest.items.clear();
    room.fields.write(rest, window, cx);
    touch::align();
    cx.notify();
}
/// The keys of the dictation and of the suggestions, before anything else takes them.
fn suggest_key(room: &mut Room, stroke: &Keystroke, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let m = &stroke.modifiers;
    // With the menu of a term open, those keys are the menu's.
    if room.dictated.is_some() && !menu::is_open(cx) && !(m.platform || m.control || m.alt) {
        // Escape throws it away and Return writes it, as their buttons say.
        match stroke.key.as_str() { "escape" => voice::end(room, voice::End::Drop, cx), "enter" => voice::end(room, voice::End::Write, cx), _ => return false }
        return true;
    }
    if crate::crew::mention::key(room, stroke, window, cx) { return true; }
    if room.parts.typing.suggest.items.is_empty() || menu::is_open(cx) || picker::is_open(room) || m.platform || m.control || m.alt || m.shift || !room.fields.text.focus_handle(cx).is_focused(window) {
        return prompts::key(room, stroke, window, cx);
    }
    // What was closed or sent is no longer offered, whatever was left in the list.
    if suggest::token(&room.fields.text.read(cx).value()).is_none() {
        return prompts::key(room, stroke, window, cx);
    }
    match stroke.key.as_str() {
        "up" => room.parts.typing.suggest.light.step(-1),
        "down" => room.parts.typing.suggest.light.step(1),
        "tab" | "enter" => take_suggestion(room, window, cx),
        "escape" => { room.parts.typing.dismissed = Some(room.fields.text.read(cx).value().to_string()); room.parts.typing.suggest.items.clear(); }
        _ => return false,
    }
    cx.notify();
    true
}

/// Once, with the window just made.
pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let query = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Buscar modelo")));
    let typed = cx.subscribe_in(&query, window, |room, _, event: &InputEvent, window, cx| match event {
        InputEvent::PressEnter { .. } => picker::submit(room, window, cx),
        InputEvent::Change => cx.notify(),
        _ => {}
    });
    let weak = cx.weak_entity();
    // Every field of text sounds as it is written in, wherever it is; a shortcut does not, nor the terminal.
    let keys = cx.intercept_keystrokes(move |event, window, cx| { let _ = weak.update(cx, |room, cx| {
        let held = event.keystroke.modifiers;
        if !held.platform && !held.control && !held.function && event.context_stack.iter().any(|c| c.contains("Input")) { room.body.chimes.strike(&event.keystroke.key); }
        if suggest_key(room, &event.keystroke, window, cx) || enter::key(room, &event.keystroke, window, cx) { cx.stop_propagation(); }
    }); });
    let counted = count(room);
    let t = &mut room.parts.typing;
    (t.query, t._subs, t.counted) = (Some(query), vec![typed, keys], counted);
    cx.spawn(async move |this, cx| {
        let saved = cx.background_executor().spawn(async move { std::fs::read(scores_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }).await;
        let _ = this.update(cx, |room, cx| { room.parts.typing.scores = scores::Scores::load(saved); cx.notify(); });
        // The branch and what is not committed change from outside: they are asked every few seconds.
        loop {
            // The next one waits for this one: on a busy computer they would pile up and make it slower still.
            let Ok(look) = this.update(cx, |room, cx| look_at_git(room, cx)) else { return };
            let began = Instant::now();
            look.await;
            // Where asking is slow it is asked less often, so it never takes more than a small part of the computer.
            cx.background_executor().timer((began.elapsed() * 8).clamp(Duration::from_secs(5), Duration::from_secs(60))).await;
        }
    }).detach();
}
fn count(room: &Room) -> (Option<String>, usize) {
    let n = room.chat.as_ref().map_or(0, |id| room.desk.read(|s| {
        s.chat(id).map_or(0, |c| c.items.iter().filter(|i| i.mine).count())
            + [&s.adding, &s.queue].iter().map(|q| q.get(id).map_or(0, Vec::len)).sum::<usize>()
            + s.quick.get(id).map_or(0, |all| all.iter().filter(|q| q.kind == bruh_core::quick::QuickKind::Answer).count())
    }));
    (room.chat.clone(), n)
}
/// Something of the desk changed.
pub fn changed(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    coming::tell(room);
    prompts::changed(room, window, cx);
    if !room.live() && room.parts.typing.after == room.chat { room.parts.typing.after = None; }
    // What it does with git is seen at once over the field, and not at the next look.
    let gits = room.chat.as_ref().and_then(|id| room.desk.read(|s| s.live.get(id).map(|l| l.steps.iter().filter(|t| !t.running && t.kind == bruh_core::model::Kind::Command && t.detail.contains("git ")).count() + 1))).unwrap_or(0);
    if std::mem::replace(&mut room.parts.typing.gits, gits) != gits { look_at_git(room, cx).detach(); }
    let next = count(room);
    let was = std::mem::replace(&mut room.parts.typing.counted, next.clone());
    // One more of the user's in the same conversation, or the first of a new one: the arrow leaves.
    if next.1 == was.1 + 1 && (next.0 == was.0 || was.0.is_none()) { room.parts.typing.send.sent = Some(Instant::now()); }
}
/// What goes over the whole window, if anything.
pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if room.parts.typing.turning() { window.request_animation_frame(); }
    if room.parts.typing.said != Some(bruh_lang::now()) {
        room.parts.typing.said = Some(bruh_lang::now());
        if let Some(field) = room.parts.typing.query.clone() { field.update(cx, |f, cx| f.set_placeholder(t!("Buscar modelo"), window, cx)); }
    }
    let picker = picker::over(room, window, cx);
    let menus = menu::layer(cx);
    if picker.is_none() && menus.is_none() { return None; }
    Some(div().absolute().inset_0().children(picker).children(menus).into_any_element())
}
/// An order of the script that looks at the window. `true` when it was for this part.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool { puppet::order(room, what, rest, window, cx) }
#[cfg(feature = "puppet")]
mod puppet;
