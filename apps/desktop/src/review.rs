//! What changed, to look at and to talk about (`Review.swift`): every answer that changed files, what the project has not
//! committed, its whole branch and the whole conversation, one of them on the page, with the notes made on its lines. Git is only asked away from the interface.
pub(crate) mod list;
mod page;
mod quick;

use crate::room::BackIn as _;
use crate::{cards::{code::Tone, compare::{self, Small}}, room::{Room, Side}};
use bruh_core::{Done, desk::title as named, crew::ASKS, model::{Changed, Changes, Item, now}, review::{self, Kind, Note, Pair}, snapshot::{Album, Net}};
use bruh_system::chime::Chime;
use gpui::*;
use gpui_component::input::{InputEvent, TextareaState};
use std::{collections::{HashMap, HashSet}, ops::{Range, RangeInclusive}, path::{Path, PathBuf}, rc::Rc, sync::Arc};

pub use page::{counts, has_header, header, page};
use list::Columns;
/// The answer whose changes are on the page.
pub fn answer(room: &Room) -> Option<String> { room.parts.review.source.as_ref().and_then(|s| s.answer.as_ref().map(|a| a.1.clone())) }

/// How much is compared.
#[derive(Clone, PartialEq)]
pub enum Scope { /// One answer of Bruh.
    Answer, /// What the project's git has not committed.
    Loose, /// All since the branch left the one of the project, committed or not.
    Branch, /// What the answers of the conversation did in a folder, as one change.
    Talk(Arc<Vec<Changes>>) }
#[derive(Clone, PartialEq)]
pub struct Source {
    id: String, title: String, detail: String, folder: String, scope: Scope,
    /// The conversation and the answer. Nothing for the other scopes.
    answer: Option<(String, String)>,
    changes: Option<Changes>,
}
/// The lines selected in a file, on one side: from one row of its patch to another.
#[derive(Clone, PartialEq)]
pub struct Pick { path: String, old: bool, from: usize, to: usize }
impl Pick { fn rows(&self) -> RangeInclusive<usize> { self.from.min(self.to)..=self.from.max(self.to) } }
#[derive(Clone, Copy, PartialEq)]
pub enum Writing { Note, Question }
/// One row of the list. Files and pieces go by their place, which stays while the source does.
#[derive(Clone, Copy, PartialEq)]
pub enum Row { /// None of the copies is kept: said once at the head.
    Lost, File(usize), Wait(usize), /// The two versions of a picture.
    Picture(usize), Gap(usize, usize), Code(usize, usize), /// A line of one side, when the panel has no room for the two columns.
    One(usize, usize, bool), Note(usize, u64), Write(usize), /// What was asked about some lines, and its answer.
    Quick(usize) }
/// What was picked, told by its numbers and its code.
pub struct Picked { from: u32, to: u32, gone: bool, code: String }

pub struct State {
    sources: Vec<Source>, source: Option<Source>, files: Vec<Changed>,
    /// The folder in use, and where its branch left the project's: git says it away from the interface, so it may come later.
    project: Option<String>, fork: Option<(String, review::Fork)>,
    /// The commit the files on the page were compared with, when it is the whole branch.
    commit: Option<String>,
    /// The two columns of each open file.
    patches: HashMap<String, Rc<Vec<Pair>>>,
    /// The pictures that changed, small, and the reading they are of. The old one stays in sight while it is read again.
    pictures: HashMap<String, (u64, Option<Rc<Done<Small>>>)>,
    /// Files shown whole, after opening what was hidden between two changes.
    full: HashSet<String>,
    /// Closed files: only their name is shown, and they are read when opened.
    folded: HashSet<String>,
    pick: Option<Pick>, writing: Option<Writing>, notes: Vec<Note>,
    /// What each of the other conversations was looking at, and the notes it had not sent yet.
    kept: HashMap<String, (String, Vec<Note>)>,
    /// The file to bring to the top, once its row is there.
    target: Option<usize>, wanted: Option<String>, at: usize,
    loading: bool, empty: &'static str, problem: String, whole: bool, branch: String,
    /// A request sent from here: its result is shown as soon as it arrives.
    awaiting: bool,
    token: u64, last_note: u64,
    /// The language the placeholder of the comment was written in.
    lang: bruh_lang::Lang,
    list: ListState, rows: Rc<Vec<Row>>, stale: bool, /** How far the lines went sideways, when they do not wrap. */ across: f32, /** The panel has no room for all the words of its header. */ tight: bool, fits: bool,
    /// Too narrow for two columns: the old lines and the new ones go one over the other.
    one: bool,
    /// What the user chose about that.
    columns: Columns, /** How wide the panel was before two columns widened it. */ narrow: Option<f32>,
    /// The pointer is selecting: what there was before it was pressed, and whether it was on the number.
    drag: Option<(Option<Pick>, bool)>,
    /// The colours of each column of a file, and the patch they were made from.
    spans: HashMap<(String, bool), (Rc<Vec<Pair>>, Rc<Vec<Vec<(Range<usize>, Tone)>>>)>,
    draft: Option<Entity<TextareaState>>, comment: Option<Entity<TextareaState>>, focus: Option<FocusHandle>,
    /// The question answered beside its lines, without going to the chat.
    quick: Option<quick::Quick>,
    /// The branch and the pull request are shown instead of the lines.
    pub shipping: bool,
    /// What of the desk was looked at last: the conversation, its answers with changes and whether it works.
    seen: (Option<String>, usize, bool),
    _subs: Vec<Subscription>,
}
impl Default for State {
    fn default() -> State {
        State {
            kept: HashMap::new(), sources: vec![], source: None, files: vec![], project: None, fork: None, commit: None, patches: HashMap::new(), pictures: HashMap::new(), full: HashSet::new(), folded: HashSet::new(), pick: None, writing: None, notes: vec![],
            target: None, wanted: None, at: 0, loading: false, empty: "", problem: String::new(), whole: false, branch: String::new(), awaiting: false, token: 0, last_note: 0,
            list: ListState::new(0, ListAlignment::Top, px(600.0)), rows: Rc::default(), stale: true, across: 0.0, tight: true, fits: true, one: false, columns: Columns::Auto, narrow: None, drag: None, spans: HashMap::new(), draft: None, comment: None, focus: None,
            quick: None, lang: bruh_lang::now(), shipping: false, seen: (None, 0, false), _subs: vec![],
        }
    }
}

/// The lines are of another height: they are measured again.
pub fn stale(room: &mut Room) { room.parts.review.stale = true; }
fn whole_file(room: &Room) -> PathBuf { room.desk.home.join("repaso-entero") }
/// The placeholder is set once: it is written again when the language changes.
fn follow(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let s = &mut room.parts.review;
    if s.lang == bruh_lang::now() { return; }
    s.lang = bruh_lang::now();
    if let Some(field) = &s.comment { field.update(cx, |f, cx| f.set_placeholder(t!("Añade algo más, si quieres…"), window, cx)); }
}
pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    room.parts.review.lang = bruh_lang::now();
    let draft = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 8).submit_on_enter(true));
    let comment = cx.new(|cx| { let mut f = TextareaState::new(window, cx).auto_grow(1, 6).submit_on_enter(true); f.set_placeholder(t!("Añade algo más, si quieres…"), window, cx); f });
    let written = cx.subscribe_in(&draft, window, |room, _, event: &InputEvent, window, cx| match event {
        // With ⌘ it goes to the chat instead.
        InputEvent::PressEnter { secondary: true, .. } => match room.parts.review.writing { Some(_) => forward(room, window, cx), None => quick::onward(room, window, cx) },
        InputEvent::PressEnter { shift: false, .. } => match room.parts.review.writing { Some(Writing::Question) => question(room, window, cx), Some(Writing::Note) => add_note(room, cx), None => quick::again(room, window, cx) },
        // The row grows with what is written in it.
        InputEvent::Change => { let s = &room.parts.review; if let Some(at) = s.rows.iter().position(|r| matches!(r, Row::Write(_) | Row::Quick(_))) { s.list.remeasure_items(at..at + 1); } cx.notify(); }
        _ => {}
    });
    let sent = cx.subscribe_in(&comment, window, |room, _, event: &InputEvent, window, cx| match event {
        InputEvent::PressEnter { shift: false, .. } => send(room, window, cx),
        InputEvent::Change => cx.notify(),
        _ => {}
    });
    let s = &mut room.parts.review;
    (s.draft, s.comment, s.focus, s._subs) = (Some(draft), Some(comment), Some(cx.focus_handle()), vec![written, sent]);
    room.parts.review.columns = Columns::named(&room.body.prefs.text("reviewColumns"));
    let at = whole_file(room);
    cx.spawn(async move |this, cx| {
        let whole = cx.background_executor().spawn(async move { at.exists() }).await;
        let _ = this.update(cx, |room, _| room.parts.review.whole = whole);
    }).detach();
}
fn changed_files(i: &Item) -> bool { !i.mine && i.changes.as_ref().is_some_and(|c| !c.files.is_empty()) }
fn answers(room: &Room) -> usize {
    let front = room.front().map_or(0, |c| c.items.iter().filter(|i| changed_files(i)).count());
    front + room.desk.read(|s| s.crew.members.iter().map(|m| m.items.iter().filter(|i| changed_files(i)).count()).sum::<usize>())
}
pub fn changed(room: &mut Room, _: &mut Window, cx: &mut Context<Room>) {
    if room.side != Some(Side::Changes) || room.parts.review.source.is_none() { return; }
    let now = (room.chat.clone(), answers(room), room.live());
    let before = std::mem::replace(&mut room.parts.review.seen, now.clone());
    if before.0 == now.0 && before != now { settled(room, cx); }
}
/// Another conversation comes to the front, with its own changes and its own notes.
pub fn turn(room: &mut Room, from: &str) {
    let s = &mut room.parts.review;
    let notes = std::mem::take(&mut s.notes);
    if let Some(source) = s.source.take() { s.kept.insert(from.to_owned(), (source.id, notes)); }
    // Nobody: the changes are chosen again as soon as they are looked at.
    s.seen.0 = Some(String::new());
}
/// With the changes in front, the conversation on the screen is the one they are of.
pub fn over(room: &mut Room, _: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if room.side != Some(Side::Changes) {
        room.parts.review.shipping = false;
        return None;
    }
    let s = &room.parts.review;
    if s.source.is_none() && s.seen.0 != room.chat || s.source.is_some() && s.seen.0 != room.chat {
        open(room, None, None, cx);
    }
    None
}

/// How long ago, as the system says it by name.
fn ago(at: f64, now: f64) -> String {
    let (seconds, day) = ((now - at).max(0.0) as u64, 86_400);
        match seconds {
        0..60 => t!("ahora").into(),
        60..3600 => if seconds / 60 <= 1 { t!("hace 1 minuto").into() } else { tf!("hace {n} minutos", n = seconds / 60) },
        _ if seconds < day => if seconds / 3600 <= 1 { t!("hace 1 hora").into() } else { tf!("hace {n} horas", n = seconds / 3600) },
        _ => match seconds / day {
            1 => t!("ayer").into(), 2 => t!("anteayer").into(), d @ 3..7 => tf!("hace {n} días", n = d),
            7..14 => t!("la semana pasada").into(), d @ 14..30 => tf!("hace {n} semanas", n = d / 7),
            30..60 => t!("el mes pasado").into(), d @ 60..365 => tf!("hace {n} meses", n = d / 30),
            365..730 => t!("el año pasado").into(), d => tf!("hace {n} años", n = d / 365),
        },
    }
}
pub fn leaf(path: &str) -> &str { path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(path) }
/// The folder the conversation in front works in.
fn workspace(room: &Room) -> Option<String> {
    match room.front() { Some(c) => c.copy.as_ref().map(|k| k.path.clone()).or_else(|| c.project.clone()), None => room.new.folder() }
}
/// Every answer that changed files, of the agents and of every conversation. An agent's is also in the conversation that
/// asked for it, with the same id: it is listed once, as the agent's.
fn found(state: &bruh_core::desk::State, front: Option<&String>, at: f64) -> Vec<(f64, Source)> {
    let mut seen = HashSet::new();
    let agents = state.crew.members.iter().map(|m| (format!("{ASKS}{}", m.profile.id), format!("@{}", m.profile.name), &m.items));
    let chats = state.chats.iter().map(|c| (c.id.clone(), if front == Some(&c.id) { String::new() } else { c.title.clone() }, &c.items));
    let mut found = vec![];
    for (key, place, items) in agents.chain(chats) {
        for (n, item) in items.iter().enumerate() {
            let Some(changes) = item.changes.as_ref().filter(|_| changed_files(item)) else { continue };
            if !seen.insert(item.id.clone()) { continue; }
            let asked = items[..n].iter().rev().find(|i| i.mine).map_or(&item.text, |i| &i.text);
            let detail = [place.clone(), format!("#{}", leaf(&changes.folder)), ago(item.created, at)].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ");
            found.push((item.created, Source { id: item.id.clone(), title: named(asked), detail, folder: changes.folder.clone(), scope: Scope::Answer, answer: Some((key.clone(), item.id.clone())), changes: Some(changes.clone()) }));
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found
}
/// The conversation in front as one change, for each folder its answers changed: the last one changed goes first.
fn whole_talk(room: &Room) -> Vec<Source> {
    let Some(chat) = room.front() else { return vec![] };
    let mut folders: Vec<(String, Vec<Changes>)> = vec![];
    for changes in chat.items.iter().filter(|i| changed_files(i)).filter_map(|i| i.changes.as_ref()).filter(|c| !c.undone) {
        let mut turns = folders.iter().position(|f| f.0 == changes.folder).map(|at| folders.remove(at).1).unwrap_or_default();
        turns.push(changes.clone());
        folders.insert(0, (changes.folder.clone(), turns));
    }
    folders.into_iter().map(|(folder, turns)| {
        let many = if turns.len() == 1 { t!("1 respuesta").to_owned() } else { tf!("{n} respuestas", n = turns.len()) };
        Source { id: format!("talk:{}:{folder}", chat.id), title: t!("Esta conversación").into(), detail: format!("#{} · {many}", leaf(&folder)), folder, scope: Scope::Talk(Arc::new(turns)), answer: None, changes: None }
    }).collect()
}
fn branch_of(folder: &str, base: &str) -> Source {
    let detail = [format!("#{}", leaf(folder)), if base.is_empty() { String::new() } else { tf!("desde {base}", base = base) }].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ");
    Source { id: format!("branch:{folder}"), title: t!("Toda la rama").into(), detail, folder: folder.into(), scope: Scope::Branch, answer: None, changes: None }
}
/// The whole branch is among the scopes only while git says there is one.
fn list_branch(s: &mut State) {
    s.sources.retain(|n| n.scope != Scope::Branch);
    if let Some((folder, fork)) = s.fork.as_ref().filter(|f| Some(&f.0) == s.project.as_ref()) { s.sources.push(branch_of(folder, &fork.base)); }
}
/// Asks git whether the folder in use has a branch to look at whole.
fn offer(room: &mut Room, cx: &mut Context<Room>) {
    let Some(folder) = room.parts.review.project.clone() else { return };
    cx.spawn(async move |this, cx| {
        let (folder, fork) = cx.background_executor().spawn(async move { let fork = review::fork(Path::new(&folder)); (folder, fork) }).await;
        let _ = this.update(cx, |room, _| {
            let s = &mut room.parts.review;
            if s.project.as_ref() != Some(&folder) { return; }
            s.fork = fork.map(|f| (folder, f));
            list_branch(s);
        });
    }).detach();
}
/// Every answer that changed files, newest first, the project in use and the whole conversation.
fn gather(room: &mut Room) {
    let (front, at) = (room.chat.clone(), now());
    let mut sources: Vec<Source> = room.desk.read(|s| found(s, front.as_ref(), at)).into_iter().take(40).map(|f| f.1).collect();
    let folder = workspace(room);
    let folder = folder.filter(|f| Album::suits(Path::new(f)));
    if let Some(folder) = folder.clone() {
        sources.push(Source { id: format!("git:{folder}"), title: t!("Sin confirmar en git").into(), detail: format!("#{}", leaf(&folder)), folder, scope: Scope::Loose, answer: None, changes: None });
    }
    sources.extend(whole_talk(room));
    let s = &mut room.parts.review;
    (s.sources, s.project) = (sources, folder);
    list_branch(s);
    room.parts.review.seen = (room.chat.clone(), answers(room), room.live());
}
/// Opens an answer, the newest one of this conversation or, without any, the project.
pub fn open(room: &mut Room, item: Option<String>, path: Option<String>, cx: &mut Context<Room>) {
    gather(room);
    // What an agent answered in this conversation counts as of this conversation.
    let here: HashSet<String> = room.front().map(|c| c.items.iter().map(|i| i.id.clone()).collect()).unwrap_or_default();
    let s = &room.parts.review;
    // What it was looking at before another one came to the front.
    let left = s.kept.get(&room.whose()).map(|k| k.0.clone());
    let next = s.sources.iter().find(|s| item.is_some() && s.answer.as_ref().map(|a| &a.1) == item.as_ref())
        .or_else(|| s.sources.iter().find(|s| item.is_none() && left.as_ref() == Some(&s.id)))
        .or_else(|| s.sources.iter().find(|s| s.answer.as_ref().is_some_and(|a| here.contains(&a.1))))
        .or_else(|| s.sources.iter().find(|s| s.scope == Scope::Loose)).cloned();
    room.side = Some(Side::Changes);
    match next {
        Some(next) => choose(room, next, path, cx),
        None => { let s = &mut room.parts.review; (s.source, s.files, s.pick, s.stale, s.loading) = (None, vec![], None, true, false); s.patches.clear(); cx.notify(); }
    }
}
/// What is not committed yet in the project in use.
pub fn open_project(room: &mut Room, cx: &mut Context<Room>) {
    gather(room);
    match room.parts.review.sources.iter().find(|s| s.scope == Scope::Loose).cloned() {
        Some(git) => { room.side = Some(Side::Changes); choose(room, git, None, cx); }
        None => open(room, None, None, cx),
    }
}
fn choose(room: &mut Room, next: Source, path: Option<String>, cx: &mut Context<Room>) {
    let who = room.whose();
    let s = &mut room.parts.review;
    let left = s.kept.remove(&who).filter(|(id, _)| *id == next.id);
    if s.source.as_ref().map(|s| &s.id) != Some(&next.id) {
        for one in s.pictures.drain().filter_map(|p| p.1.1) { if let Ok(small) = &*one { small.drop(cx); } }
        s.notes.clear(); s.quick = None; s.files.clear(); s.patches.clear(); s.folded.clear(); s.full.clear(); s.target = None; s.at = 0;
        (s.rows, s.stale) = (Rc::default(), true);
        s.list.reset(0);
        if let Some((_, notes)) = left { s.notes = notes; }
    }
    (s.pick, s.writing, s.wanted, s.shipping) = (None, None, path, false);
    s.problem.clear(); s.branch.clear(); s.commit = None;
    s.source = Some(next.clone());
    s.token += 1;
    let token = s.token;
    // The branch asks for itself below.
    if next.scope != Scope::Branch { offer(room, cx); }
    let s = &mut room.parts.review;
    match (next.scope, next.changes) {
        // What was saved before the kind of each change was kept is asked again.
        (Scope::Answer, Some(changes)) if changes.files.iter().any(|f| f.kind.is_empty()) => {
            s.loading = true;
            let home = room.desk.home.clone();
            cx.spawn(async move |this, cx| {
                let files = cx.background_executor().spawn(async move {
                    Album::open(&home, Path::new(&changes.folder)).and_then(|a| a.between(&changes.before, &changes.after)).unwrap_or(changes.files)
                }).await;
                let _ = this.update(cx, |room, cx| if room.parts.review.token == token { show(room, files, cx) });
            }).detach();
        }
        (Scope::Answer, Some(changes)) => show(room, changes.files, cx),
        (Scope::Talk(turns), _) => {
            s.loading = true;
            let home = room.desk.home.clone();
            cx.spawn(async move |this, cx| {
                let files = cx.background_executor().spawn(async move { Net::of(&home, Path::new(&next.folder), &turns).files() }).await;
                let _ = this.update(cx, |room, cx| if room.parts.review.token == token {
                    room.parts.review.empty = mark!("Todo quedó como estaba.");
                    show(room, files, cx);
                });
            }).detach();
        }
        (Scope::Branch, _) => {
            s.loading = true;
            cx.spawn(async move |this, cx| {
                let (folder, found) = cx.background_executor().spawn(async move {
                    let at = Path::new(&next.folder);
                    let found = review::fork(at).map(|fork| { let (branch, files) = review::since(at, Some(&fork.commit)); (fork, branch, files) });
                    (next.folder, found)
                }).await;
                let _ = this.update(cx, |room, cx| if room.parts.review.token == token {
                    let s = &mut room.parts.review;
                    let Some((fork, branch, files)) = found else {
                        // The folder went to the project's own branch meanwhile: there is only what is not committed.
                        s.fork = None;
                        list_branch(s);
                        return open_project(room, cx);
                    };
                    (s.branch, s.empty, s.commit) = (branch, mark!("Esta rama aún no cambia nada."), Some(fork.commit.clone()));
                    s.source = Some(branch_of(&folder, &fork.base));
                    s.fork = Some((folder, fork));
                    list_branch(s);
                    show(room, files.unwrap_or_default(), cx);
                });
            }).detach();
        }
        _ => {
            s.loading = true;
            cx.spawn(async move |this, cx| {
                let (branch, files) = cx.background_executor().spawn(async move { review::uncommitted(Path::new(&next.folder)) }).await;
                let _ = this.update(cx, |room, cx| if room.parts.review.token == token {
                    let s = &mut room.parts.review;
                    (s.branch, s.empty) = (branch, if files.is_none() { mark!("Esta carpeta no usa git.") } else { mark!("No hay nada sin confirmar.") });
                    show(room, files.unwrap_or_default(), cx);
                });
            }).detach();
        }
    }
    cx.notify();
}
/// Room for two columns of code: a panel narrower than this grows when they are asked for.
const ROOMY: f32 = 760.0;
/// One column or two, whatever the width. The panel makes room for two and gives it back.
pub(crate) fn set_columns(room: &mut Room, to: Columns, cx: &mut Context<Room>) {
    room.parts.review.columns = to;
    room.body.prefs.set("reviewColumns", to.key());
    let key = crate::sides::kind(Side::Changes);
    let now = room.parts.sides.marks.widths.get(key).copied().unwrap_or_else(|| crate::sides::usual(Side::Changes));
    if to == Columns::Two && now < ROOMY { room.parts.review.narrow = Some(now); room.parts.sides.marks.widths.insert(key.into(), ROOMY); room.parts.sides.keep(); }
    else if to != Columns::Two && let Some(before) = room.parts.review.narrow.take() && now == ROOMY { room.parts.sides.marks.widths.insert(key.into(), before); room.parts.sides.keep(); }
    cx.notify();
}
fn show(room: &mut Room, list: Vec<Changed>, cx: &mut Context<Room>) {
    let s = &mut room.parts.review;
    // Long files and those far down start closed, so any set opens at once.
    if s.files.is_empty() { s.folded = list.iter().enumerate().filter(|(i, f)| *i >= 40 || f.added + f.removed > 800 || f.kind == "D").map(|f| f.1.path.clone()).collect(); }
    s.files = list;
    s.stale = true;
    if let Some(path) = &s.wanted { s.folded.remove(path); }
    load(room, cx);
}
/// What it takes to read the patch of a file away from the window.
#[derive(Clone)]
struct Reading { home: PathBuf, folder: String, scope: Scope, changes: Option<Changes>, commit: Option<String> }
impl Reading {
    fn texts(&self, files: &[Changed], context: u32) -> HashMap<String, String> {
        if let Scope::Talk(turns) = &self.scope { return Net::of(&self.home, Path::new(&self.folder), turns).texts(files, context); }
        match &self.changes {
            Some(c) => Album::open(&self.home, Path::new(&c.folder)).map(|a| a.texts(&c.before, &c.after, &files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), context)).unwrap_or_default(),
            None => review::since_texts(Path::new(&self.folder), self.commit.as_deref(), files, context),
        }
    }
    /// Both versions whole, for a picture.
    fn sides(&self, file: &Changed) -> Done<review::Sides> {
        if let Scope::Talk(turns) = &self.scope { return Net::of(&self.home, Path::new(&self.folder), turns).sides(file); }
        match &self.changes {
            Some(c) => Album::open(&self.home, Path::new(&c.folder))?.sides(&c.before, &c.after, &file.path, &file.kind),
            None => review::since_sides(Path::new(&self.folder), self.commit.as_deref(), file),
        }
    }
    fn text(&self, file: &Changed, context: u32, most: usize) -> String {
        if let Scope::Talk(turns) = &self.scope { return Net::of(&self.home, Path::new(&self.folder), turns).text(&file.path, context, most); }
        match &self.changes {
            Some(c) => Album::open(&self.home, Path::new(&c.folder)).map(|a| a.text(&c.before, &c.after, &file.path, context, most)).unwrap_or_else(|_| t!("Ya no guardo esta copia.").into()),
            None => review::since_text(Path::new(&self.folder), self.commit.as_deref(), file, context),
        }
    }
}
fn reading(room: &Room) -> Option<Reading> {
    let source = room.parts.review.source.as_ref()?;
    Some(Reading { home: room.desk.home.clone(), folder: source.folder.clone(), scope: source.scope.clone(), changes: source.changes.clone(), commit: room.parts.review.commit.clone() })
}
const ALL: u32 = 100_000;
/// All the open files arrive together, so nothing moves while it is read.
fn load(room: &mut Room, cx: &mut Context<Room>) {
    let Some(from) = reading(room) else { return };
    let s = &mut room.parts.review;
    s.token += 1;
    s.pick = None;
    let (token, context) = (s.token, if s.whole { ALL } else { 3 });
    let open: Vec<(Changed, bool)> = s.files.iter().filter(|f| !s.folded.contains(&f.path)).map(|f| (f.clone(), s.full.contains(&f.path))).collect();
    s.loading = !open.is_empty();
    cx.spawn(async move |this, cx| {
        let found = cx.background_executor().spawn(async move {
            let files: Vec<Changed> = open.iter().map(|f| f.0.clone()).collect();
            let mut texts = if files.is_empty() { HashMap::new() } else { from.texts(&files, context) };
            // New to git, not text, too long or shown whole: one by one.
            open.into_iter().map(|(file, full)| {
                let text = texts.remove(&file.path).filter(|_| !full).unwrap_or_else(|| from.text(&file, if full { ALL } else { context }, review::LARGE));
                (file.path, review::pairs_of(&text))
            }).collect::<Vec<_>>()
        }).await;
        let _ = this.update(cx, |room, cx| {
            let s = &mut room.parts.review;
            if s.token != token { return; }
            s.patches = found.into_iter().map(|(path, rows)| (path, Rc::new(rows))).collect();
            (s.loading, s.stale) = (false, true);
            if let Some(path) = s.wanted.take() { jump(room, &path, cx); }
            cx.notify();
        });
    }).detach();
}
/// How both versions of a picture are read.
fn versions(room: &Room, path: &str) -> Option<compare::Read> {
    let (from, file) = (reading(room)?, room.parts.review.files.iter().find(|f| f.path == path)?.clone());
    Some(Box::new(move || from.sides(&file)))
}
/// The small ones of a file, asked for when its row is first seen: a hundred pictures are not read for the three in sight.
fn picture(room: &mut Room, path: &str, cx: &mut Context<Room>) -> Option<Rc<Done<Small>>> {
    let token = room.parts.review.token;
    let kept = room.parts.review.pictures.get(path).cloned();
    if let Some((of, small)) = &kept { if *of == token { return small.clone(); } }
    let old = kept.and_then(|k| k.1);
    let read = versions(room, path)?;
    room.parts.review.pictures.insert(path.to_owned(), (token, old.clone()));
    let (path, svg) = (path.to_owned(), cx.svg_renderer());
    cx.spawn(async move |this, cx| {
        let (path, found) = cx.background_executor().spawn(async move { let found = Small::read(read, &path, &svg); (path, found) }).await;
        let _ = this.update(cx, |room, cx| {
            let free = |one: &Done<Small>, cx: &mut Context<Room>| if let Ok(small) = one { small.drop(cx) };
            let s = &mut room.parts.review;
            match s.pictures.get_mut(&path).filter(|p| p.0 == token) {
                Some(place) => { if let Some(old) = place.1.replace(Rc::new(found)) { free(&old, cx); } cx.notify(); }
                None => free(&found, cx),
            }
        });
    }).detach();
    old
}
/// The picture large, both versions of it.
fn look_at(room: &mut Room, path: &str, window: &mut Window, cx: &mut Context<Room>) {
    if let Some(read) = versions(room, path) { crate::cards::weigh(path.to_owned(), read, window, cx); }
}
/// Reads one file and puts it in its place.
fn read(room: &mut Room, path: &str, cx: &mut Context<Room>) {
    let s = &room.parts.review;
    let Some(file) = s.files.iter().find(|f| f.path == path).cloned() else { return };
    let (token, context) = (s.token, if s.whole || s.full.contains(path) { ALL } else { 3 });
    let Some(from) = reading(room) else { return };
    cx.spawn(async move |this, cx| {
        let (path, rows) = cx.background_executor().spawn(async move { let text = from.text(&file, context, review::LARGE); (file.path, review::pairs_of(&text)) }).await;
        let _ = this.update(cx, |room, cx| if room.parts.review.token == token {
            let s = &mut room.parts.review;
            s.patches.insert(path, Rc::new(rows));
            s.stale = true;
            cx.notify();
        });
    }).detach();
}
/// Shows what was hidden between the changes of a file.
fn expand(room: &mut Room, path: &str, cx: &mut Context<Room>) {
    let s = &mut room.parts.review;
    if !s.full.insert(path.to_owned()) { return; }
    s.pick = None;
    read(room, path, cx);
}
fn fold(room: &mut Room, path: &str, cx: &mut Context<Room>) {
    let s = &mut room.parts.review;
    if s.pick.as_ref().is_some_and(|p| p.path == path) { (s.pick, s.writing) = (None, None); }
    s.stale = true;
    if !s.folded.remove(path) { s.folded.insert(path.to_owned()); } else if !s.patches.contains_key(path) { read(room, path, cx); }
    cx.notify();
}
fn fold_all(room: &mut Room, closed: bool, cx: &mut Context<Room>) {
    let s = &mut room.parts.review;
    (s.pick, s.writing, s.stale) = (None, None, true);
    if closed { s.folded = s.files.iter().map(|f| f.path.clone()).collect(); } else { s.folded.clear(); load(room, cx); }
    cx.notify();
}
fn jump(room: &mut Room, path: &str, cx: &mut Context<Room>) {
    let s = &room.parts.review;
    let Some(at) = s.files.iter().position(|f| f.path == path) else { return };
    if s.folded.contains(path) { fold(room, path, cx); }
    let s = &mut room.parts.review;
    (s.target, s.at) = (Some(at), at);
    cx.notify();
}
/// The file after the last one visited, or before it.
fn step(room: &mut Room, by: isize, cx: &mut Context<Room>) {
    let s = &room.parts.review;
    if s.files.is_empty() { return; }
    let next = (s.at as isize + by).clamp(0, s.files.len() as isize - 1) as usize;
    jump(room, &s.files[next].path.clone(), cx);
}
/// After every turn: an answer asked for here opens on its own.
fn settled(room: &mut Room, cx: &mut Context<Room>) {
    let s = &room.parts.review;
    let (old, before, awaiting): (Option<Source>, HashSet<String>, bool) = (s.source.clone(), s.sources.iter().map(|s| s.id.clone()).collect(), s.awaiting);
    gather(room);
    let s = &mut room.parts.review;
    if awaiting && let Some(next) = s.sources.iter().find(|n| n.answer.is_some() && !before.contains(&n.id) && old.as_ref().is_some_and(|o| o.folder == n.folder)).cloned() {
        s.awaiting = false;
        return choose(room, next, None, cx);
    }
    match old.and_then(|old| s.sources.iter().find(|n| n.id == old.id).cloned().map(|same| (old, same))) {
        // The project is read again; answers only when they are not as they were (one more, undone, or some of it).
        Some((old, same)) => if matches!(same.scope, Scope::Loose | Scope::Branch) || same.scope != old.scope || same.changes != old.changes { choose(room, same, None, cx) } else { offer(room, cx) },
        None => open(room, None, None, cx),
    }
}

// MARK: The selected lines

fn picked(s: &State) -> Option<Picked> {
    let pick = s.pick.as_ref()?;
    let rows = s.patches.get(&pick.path)?.get(pick.rows())?;
    let lines: Vec<_> = rows.iter().filter(|p| !p.gap()).filter_map(|p| if pick.old { p.left.as_ref() } else { p.right.as_ref() }).collect();
    let gone = pick.old && lines.iter().any(|l| l.kind == Kind::Removed);
    // Lines that did not change are told by their number of now, unless one that is gone is among them.
    let numbers = || lines.iter().filter_map(|l| if gone || pick.old && l.new.is_none() { l.old } else { l.new });
    Some(Picked { from: numbers().min()?, to: numbers().max()?, gone, code: lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n") })
}
fn select(room: &mut Room, pick: Option<Pick>, cx: &mut Context<Room>) {
    let s = &mut room.parts.review;
    if s.pick != pick { if s.writing.take().is_some() { s.stale = true; } s.pick = pick; cx.notify(); }
}
fn write(room: &mut Room, kind: Option<Writing>, window: &mut Window, cx: &mut Context<Room>) {
    let s = &mut room.parts.review;
    let Some(draft) = s.draft.clone() else { return };
    s.stale = true;
    let Some((kind, picked)) = kind.and_then(|k| Some((k, picked(s)?))) else {
        s.writing = None;
        // Under an answer the same field goes on asking.
        draft.update(cx, |f, cx| { f.set_value("", window, cx); f.set_placeholder(t!("Sigue preguntando…"), window, cx); });
        if let Some(focus) = &s.focus { window.focus(focus, cx); }
        return cx.notify();
    };
    s.writing = Some(kind);
    let place = if picked.from == picked.to { tf!("la línea {n}", n = picked.from) } else { tf!("las líneas {a}–{b}", a = picked.from, b = picked.to) };
    draft.update(cx, |f, cx| {
        f.set_placeholder(if kind == Writing::Question { tf!("Pregunta sobre {place}…", place = place) } else { tf!("Comenta {place}…", place = place) }, window, cx);
        f.focus(window, cx);
    });
    cx.notify();
}
fn drafted(room: &Room, cx: &App) -> String { room.parts.review.draft.as_ref().map(|d| d.read(cx).value().trim().to_string()).unwrap_or_default() }
fn add_note(room: &mut Room, cx: &mut Context<Room>) {
    let text = drafted(room, cx);
    let s = &mut room.parts.review;
    let (Some(pick), Some(picked)) = (s.pick.clone(), picked(s)) else { return };
    if text.is_empty() { return; }
    s.last_note += 1;
    s.notes.push(Note { id: s.last_note, path: pick.path, line: picked.from, last: (picked.to > picked.from).then_some(picked.to), gone: picked.gone, code: picked.code, text });
    (s.pick, s.writing, s.stale) = (None, None, true);
    room.body.chimes.play(Chime::Pick);
    // The field is emptied for the next one, which the window does on its own turn.
    let draft = room.parts.review.draft.clone();
    cx.defer(move |cx| if let (Some(draft), Some(window)) = (draft, cx.active_window()) { let _ = window.update(cx, |_, window, cx| draft.update(cx, |f, cx| f.set_value("", window, cx))); });
    cx.notify();
}
/// The selection as a quote of its file, the same card as a piece of a document.
fn fragment(room: &Room) -> Option<crate::speech::Quote> {
    let s = &room.parts.review;
    let (pick, picked) = (s.pick.as_ref()?, picked(s)?);
    let place = if picked.from == picked.to { picked.from.to_string() } else { format!("{}–{}", picked.from, picked.to) };
    Some(crate::speech::Quote { author: format!("{}:{place}{}", pick.path, if picked.gone { t!(" (antes de los cambios)") } else { "" }), text: picked.code })
}
/// Goes to a conversation that works in that folder: the one in front, or a new one. The changes may be of another project.
fn enter(room: &mut Room, folder: &str, window: &mut Window, cx: &mut Context<Room>) {
    if workspace(room).as_deref() == Some(folder) { return; }
    if room.chat.is_some() { room.show(None, window, cx); }
    room.new.project = Some(folder.to_owned());
}
/// Sends a message about a folder. With `reads` it only looks.
fn ask(room: &mut Room, folder: &str, words: &str, reads: bool, files: Vec<String>, window: &mut Window, cx: &mut Context<Room>) {
    enter(room, folder, window, cx);
    let id = match &room.chat { Some(id) => id.clone(), None => { let id = room.desk.start(room.new.clone()); room.chat = Some(id.clone()); id } };
    if reads { room.desk.send_reading(&id, words, files); } else { room.desk.send_with(&id, words, files); }
    // The panel stays with what was being looked at.
    room.parts.review.seen.0 = room.chat.clone();
    room.side = Some(Side::Changes);
    crate::outputs::stay(room);
    cx.notify();
}
/// Answers the question beside the lines, whatever the chat is doing.
fn question(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let text = drafted(room, cx);
    if !text.is_empty() { quick::ask(room, text, window, cx); }
}
/// Sends the question to the chat. It only looks: to change something there are the comments.
fn forward(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let text = drafted(room, cx);
    let (Some(source), Some(quote)) = (room.parts.review.source.clone(), fragment(room)) else { return };
    // With nothing written, or a task under way, it is left in the field of the chat.
    if text.is_empty() || room.live() { return carry(room, window, cx); }
    write(room, None, window, cx);
    room.parts.review.pick = None;
    ask(room, &source.folder, &quote.wrap(&text), true, vec![], window, cx);
}
/// Takes the lines to the chat, to go on writing there.
fn carry(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let (Some(source), Some(quote)) = (room.parts.review.source.clone(), fragment(room)) else { return };
    let text = drafted(room, cx);
    write(room, None, window, cx);
    room.parts.review.pick = None;
    enter(room, &source.folder, window, cx);
    room.parts.review.seen.0 = room.chat.clone();
    room.parts.speech.quote = Some(quote);
    if text.is_empty() { room.fields.text.update(cx, |f, cx| f.focus(window, cx)); } else { room.fields.write(text, window, cx); }
    cx.notify();
}
fn copy(room: &mut Room, cx: &mut Context<Room>) {
    if let Some(picked) = picked(&room.parts.review) { crate::shortcuts::copy(picked.code, cx); }
}
fn commented(room: &Room, cx: &App) -> String { room.parts.review.comment.as_ref().map(|d| d.read(cx).value().trim().to_string()).unwrap_or_default() }
fn ready(room: &Room, cx: &App) -> bool {
    let s = &room.parts.review;
    !(s.notes.is_empty() && commented(room, cx).is_empty()) && s.source.is_some() && !room.live()
}
fn send(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if !ready(room, cx) { return; }
    let comment = commented(room, cx);
    let s = &mut room.parts.review;
    let Some(source) = s.source.clone() else { return };
    let words = review::request(&s.notes, &comment, &s.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>());
    s.notes.clear();
    (s.awaiting, s.stale) = (true, true);
    if let Some(field) = s.comment.clone() { field.update(cx, |f, cx| f.set_value("", window, cx)); }
    ask(room, &source.folder, &words, false, vec![], window, cx);
}
/// Sends the whole patch to the chosen model, which can read the project but not change it.
fn examine(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let busy = room.live();
    let s = &mut room.parts.review;
    let Some(source) = s.source.clone() else { return };
    if s.files.is_empty() || busy { return; }
    s.loading = true;
    let list: Vec<Changed> = s.files.iter().filter(|f| !review::secret(&f.path)).cloned().collect();
    let Some(from) = reading(room) else { return };
    let desk = room.desk.clone();
    cx.spawn_in(window, async move |this, cx| {
        let made = cx.background_executor().spawn(async move {
            let patch = list.iter().take(80).map(|f| {
                let text = from.text(f, 6, 200_000);
                format!("diff {} {}\n{}\n", f.kind, f.path, text.split('\n').take(3000).collect::<Vec<_>>().join("\n"))
            }).collect::<Vec<_>>().join("\n");
            let part = list.len() > 80 || patch.chars().count() > 600_000;
            let folder = std::env::temp_dir().join(format!("bruh-repaso-{}", bruh_core::model::id()));
            let file = folder.join("cambios.diff");
            let done = std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(&file, patch.chars().take(600_000).collect::<String>())).ok().and_then(|_| desk.attach(&file).ok());
            let _ = std::fs::remove_dir_all(folder);
            done.map(|copy| (copy, part))
        }).await;
        let _ = this.back_in(cx, |room, window, cx| {
            room.parts.review.loading = false;
            let Some((copy, part)) = made else { room.parts.review.problem = t!("No pude preparar los cambios.").into(); return cx.notify() };
            let words = tf!("Revisa estos cambios. Busca errores, casos sin cubrir y código que sobre. Para cada hallazgo di el archivo, la línea, qué falla y cómo lo arreglarías, del más grave al menos grave. Si están bien, dilo en una frase.{}",
                if part { t!(" Son muchos cambios: el adjunto trae solo una parte. Dilo al empezar y revisa el resto en el proyecto.") } else { "" });
            ask(room, &source.folder, &words, true, vec![copy], window, cx);
        });
    }).detach();
}
/// Somebody is working in that folder: undoing now would mix both.
fn working(room: &Room, folder: &str) -> bool { room.desk.working_in(Path::new(folder)) }
fn undo(room: &mut Room, path: Option<String>, cx: &mut Context<Room>) {
    let Some((chat, item)) = room.parts.review.source.as_ref().and_then(|s| s.answer.clone()) else { return };
    let desk = room.desk.clone();
    cx.spawn(async move |this, cx| {
        let done = cx.background_executor().spawn(async move {
            let done = match &path { Some(path) => desk.undo_file(&chat, &item, path), None => desk.undo(&chat, &item) };
            desk.look(&chat);
            done
        }).await;
        let _ = this.update(cx, |room, cx| {
            if done.is_ok() { room.body.chimes.play(Chime::Undo); }
            room.parts.review.problem = done.err().unwrap_or_default();
            gather(room);
            let s = &mut room.parts.review;
            if let Some(same) = s.source.as_ref().and_then(|old| s.sources.iter().find(|n| n.id == old.id)).cloned() { s.source = Some(same); }
            cx.notify();
        });
    }).detach();
}
/// The answer says it was put back, all of it or that file.
fn back(s: &State, path: &str) -> bool { s.source.as_ref().and_then(|s| s.changes.as_ref()).is_some_and(|c| c.undone || c.back.iter().any(|b| b == path)) }

#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let (first, more) = rest.split_once(' ').unwrap_or((rest, ""));
    if what != "review" { return false; }
    let number = |t: &str| t.parse::<usize>().unwrap_or(0);
    let path = |room: &Room, n: usize| room.parts.review.files.get(n).map(|f| f.path.clone()).unwrap_or_default();
    match first {
        "open" => open(room, (!more.is_empty()).then(|| more.to_owned()), None, cx),
        "project" => open_project(room, cx),
        // `loose`, `branch` or `talk`. The branch does not wait for git to have said there is one.
        "scope" => {
            gather(room);
            let s = &room.parts.review;
            let next = match more {
                "branch" => s.project.as_ref().map(|f| branch_of(f, "")),
                "talk" => s.sources.iter().find(|s| matches!(s.scope, Scope::Talk(_))).cloned(),
                _ => s.sources.iter().find(|s| s.scope == Scope::Loose).cloned(),
            };
            match next { Some(next) => { room.side = Some(Side::Changes); choose(room, next, None, cx) } None => eprintln!("review: no scope {more}") }
        }
        "fold" => { let p = path(room, number(more)); fold(room, &p, cx) }
        "jump" => { let p = path(room, number(more)); jump(room, &p, cx) }
        "expand" => { let p = path(room, number(more)); expand(room, &p, cx) }
        "picture" => { let p = path(room, number(more)); look_at(room, &p, window, cx) }
        // Lines from one row to another of a file, on one side.
        "pick" => {
            let all: Vec<&str> = more.split(' ').collect();
            let p = path(room, number(all.first().copied().unwrap_or("0")));
            select(room, Some(Pick { path: p, old: all.get(3) == Some(&"old"), from: number(all.get(1).copied().unwrap_or("0")), to: number(all.get(2).copied().unwrap_or("0")) }), cx)
        }
        "columns" => set_columns(room, Columns::named(more), cx),
        "wide" => { room.parts.sides.marks.widths.insert(crate::sides::kind(Side::Changes).into(), more.parse().unwrap_or(376.0)); cx.notify(); }
        "write" => write(room, Some(if more == "question" { Writing::Question } else { Writing::Note }), window, cx),
        "type" => { if let Some(d) = room.parts.review.draft.clone() { d.update(cx, |f, cx| f.set_value(more.to_owned(), window, cx)) } }
        "note" => add_note(room, cx),
        // An answer of its own words, or a real one.
        "quick" => quick::sample(room, more, window, cx),
        "ask" => question(room, window, cx),
        "undo" => undo(room, None, cx),
        "carry" => carry(room, window, cx),
        "ship" => { room.parts.review.shipping = true; cx.notify(); }
        "say" => {
            let s = &room.parts.review;
            eprintln!("review: scopes={:?} names={:?}", s.sources.iter().filter(|s| s.scope != Scope::Answer).map(|s| format!("{} ({})", s.title, s.detail)).collect::<Vec<_>>(), s.files.iter().map(|f| format!("{} {}", f.kind, f.path)).collect::<Vec<_>>());
            eprintln!("review: source={:?} files={} patches={} rows={} loading={} picked={:?}", s.source.as_ref().map(|s| &s.title), s.files.len(), s.patches.len(), s.rows.len(), s.loading, picked(s).map(|p| (p.from, p.to, p.gone, p.code)));
        }
        _ => {}
    }
    true
}
