//! The «Pull requests» page: those of each project, one in full and what can be done with it. GitHub is read and written in
//! `bruh_core::pulls`; here is what the window keeps of it, when each thing is asked and what each button does.
mod detail;
mod diff;
pub(crate) mod field;
pub(crate) mod kit;
pub(crate) mod known;
pub(crate) mod links;
mod list;
mod overview;
#[cfg(feature = "puppet")]
mod demo;

use crate::{look::*, room::{Room, Side}, sides, speech::tip::{Edge, Named as _, tip}, stage::{self, Page, Shape}};
use bruh_core::pulls::{self as core, Act, Detail, Kept, List, Method, Patch, Repo, Sift, Trouble};
use bruh_lang::Lang;
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use kit::{BUTTON, EDGE, HEAD, PAD, amiss, blank, button, choices, face, ground, sign, takes};
use std::{cell::Cell, collections::HashMap, path::{Path, PathBuf}, rc::Rc, sync::Arc, time::Duration};

/// The least the list and what is read take side by side. With less there is room for one.
const LIST: f32 = 400.0;
const READ: f32 = 400.0;
/// How old what is in sight may get before it is read again, and what was just opened.
const EVERY: Duration = Duration::from_secs(300);
const JUST: Duration = Duration::from_secs(60);

type At = (Repo, u64);

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Tab { #[default] Summary, Changes }
/// What is seen of what was said.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Talk { #[default] All, Comments, Reviews }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Comment, Approve, Changes, Ready, Merge, Close }

/// What is about to leave this computer, waiting for a yes.
pub struct Ask {
    at: At, kind: Kind, field: Option<Entity<TextareaState>>,
    /// The ways of merging, the one chosen and the commit that was in sight when it was asked.
    methods: Vec<Method>, method: Option<Method>, head: String,
    sending: bool, why: Option<String>,
}

#[derive(Default)]
pub struct State {
    /// The project of what the chat has in front, for the panel beside it.
    folder: Option<String>,
    /// The only project the page shows. With none, all of them.
    only: Option<String>,
    sift: Sift,
    /// Groups with all of theirs in sight.
    long: std::collections::HashSet<String>,
    /// What is read has the page for itself.
    lone: bool,
    searching: bool,
    lists: HashMap<(String, bool), Kept<List>>,
    chosen: Option<At>,
    details: HashMap<At, Kept<Detail>>,
    patches: HashMap<At, Kept<Arc<Patch>>>,
    tab: Tab,
    talk: Talk,
    /// Parts of the summary that are folded.
    shut: std::collections::HashSet<String>,
    ask: Option<Ask>,
    /// What was just done, said at the foot of the one it was done to.
    done: Option<(At, &'static str)>,
    search: Option<Entity<InputState>>,
    said: Option<Lang>,
    diff: diff::Diff,
    width: Rc<Cell<f32>>,
    list_scroll: ScrollHandle,
    read_scroll: ScrollHandle,
    focus: Option<FocusHandle>,
    watch: Option<Task<()>>,
    /// The conversation or the agent the panel was last drawn for. With another one, its project and its pull request are chosen.
    of: Option<String>,
    /// The ones that wait for a review of the user in their projects, known without opening the page.
    waiting: Vec<String>,
    lookout: Option<Task<()>>,
    field: field::State,
    /// An agent was at work the last time it was looked at: what it does to them shows as soon as it ends.
    busy: bool,
    /// Made up for a picture: GitHub is neither read nor written.
    demo: bool,
}
impl State {
    fn split(&self) -> bool { self.width.get() >= LIST + READ }
    /// A folder of the repository it is in: where `gh` is asked from, and where an agent works on it.
    fn home(&self, at: &At) -> Option<String> {
        let found = |open: bool| self.lists.iter().find(|(key, kept)| key.1 != open && kept.value.as_ref().is_some_and(|l| l.repo == at.0)).map(|(key, _)| key.0.clone());
        // The one of the chat serves until its list says that it is of another repository.
        let other = |f: &String| self.lists.iter().any(|(key, kept)| key.0 == *f && kept.value.as_ref().is_some_and(|l| l.repo != at.0));
        found(true).or_else(|| found(false)).or_else(|| self.folder.clone().filter(|f| !other(f)))
    }
    /// Where `gh` is run for it. One that came in a link may be of a repository that is in no project: any folder will do, as each
    /// order names its repository.
    fn place(&self, at: &At) -> PathBuf { self.home(at).map_or_else(std::env::temp_dir, PathBuf::from) }
    fn detail(&self) -> Option<&Detail> { self.details.get(self.chosen.as_ref()?)?.value.as_ref() }
}

/// The projects in sight: in the page all of them, or the one that was asked for, and in the panel the one of the chat.
fn scope(room: &Room) -> Vec<String> {
    let s = &room.parts.pulls;
    if in_panel(room) { return s.folder.iter().cloned().collect(); }
    let mut all = if s.demo { let mut all: Vec<String> = s.lists.keys().map(|k| k.0.clone()).collect(); all.sort(); all.dedup(); all } else { room.desk.read(|s| s.prefs.projects.clone()) };
    if let Some(only) = s.only.as_ref().filter(|f| all.contains(f)) { all = vec![only.clone()]; }
    all
}
/// The lists there are of what is in sight, read or not.
fn lists<'a>(room: &'a Room, scope: &[String]) -> Vec<&'a Kept<List>> {
    let s = &room.parts.pulls;
    scope.iter().flat_map(|f| s.sift.view.reads().iter().filter_map(|closed| s.lists.get(&(f.clone(), *closed)))).collect()
}

fn read_lists(room: &mut Room, force: bool, cx: &mut Context<Room>) {
    if room.parts.pulls.demo { return; }
    for folder in scope(room) { for closed in room.parts.pulls.sift.view.reads() { read_list(room, folder.clone(), *closed, force, cx); } }
}
fn read_list(room: &mut Room, folder: String, closed: bool, force: bool, cx: &mut Context<Room>) {
    let s = &mut room.parts.pulls;
    let key = (folder.clone(), closed);
    // The two lists of a folder are of the same repository: it is asked once.
    let known = s.lists.get(&key).and_then(|k| k.value.as_ref()).or_else(|| s.lists.get(&(folder.clone(), !closed)).and_then(|k| k.value.as_ref())).map(|l| l.repo.clone());
    let kept = s.lists.entry(key.clone()).or_default();
    if kept.loading || !(force || kept.due(EVERY)) { return; }
    kept.loading = true;
    let work = cx.background_executor().spawn(async move {
        let folder = Path::new(&folder);
        let repo = match known { Some(repo) => repo, None => core::repo_of(folder)? };
        core::list(folder, &repo, closed)
    });
    cx.spawn(async move |this, cx| {
        let got = work.await;
        let _ = this.update(cx, |room, cx| { if let Ok(list) = &got { known::tell(&list.repo, &list.pulls, cx); } room.parts.pulls.lists.entry(key).or_default().land(got); cx.notify(); });
    }).detach();
    cx.notify();
}
fn read_detail(room: &mut Room, older: Duration, cx: &mut Context<Room>) {
    let s = &mut room.parts.pulls;
    let (false, Some(at)) = (s.demo, s.chosen.clone()) else { return };
    let folder = s.place(&at);
    let kept = s.details.entry(at.clone()).or_default();
    if !kept.due(older) { return; }
    kept.loading = true;
    let (repo, number) = at.clone();
    let work = cx.background_executor().spawn(async move { core::detail(&folder, &repo, number) });
    cx.spawn(async move |this, cx| {
        let got = work.await;
        let _ = this.update(cx, |room, cx| {
            if let Ok(d) = &got { known::tell(&at.0, [&d.pull], cx); }
            let s = &mut room.parts.pulls;
            let kept = s.details.entry(at.clone()).or_default();
            // With new commits, the lines that were read are no longer the ones there are.
            if got.as_ref().is_ok_and(|new| kept.value.as_ref().is_some_and(|old| old.head != new.head)) { if let Some(patch) = s.patches.get_mut(&at) { patch.forget(); } }
            kept.land(got);
            // What was said on its lines is among them.
            s.diff.measure();
            cx.notify();
        });
    }).detach();
    cx.notify();
}
/// The lines are only asked for when they are looked at: they can weigh a lot.
fn read_patch(room: &mut Room, older: Duration, cx: &mut Context<Room>) {
    let s = &mut room.parts.pulls;
    let (false, Tab::Changes, Some(at)) = (s.demo, s.tab, s.chosen.clone()) else { return };
    let folder = s.place(&at);
    let kept = s.patches.entry(at.clone()).or_default();
    if !kept.due(older) { return; }
    kept.loading = true;
    let (repo, number) = at.clone();
    let work = cx.background_executor().spawn(async move { core::diff(&folder, &repo, number).map(Arc::new) });
    cx.spawn(async move |this, cx| {
        let got = work.await;
        let _ = this.update(cx, |room, cx| { room.parts.pulls.patches.entry(at).or_default().land(got); cx.notify(); });
    }).detach();
    cx.notify();
}
/// Asked by the user, or by the page coming up.
fn refresh(room: &mut Room, cx: &mut Context<Room>) {
    read_lists(room, true, cx);
    read_detail(room, Duration::ZERO, cx);
    read_patch(room, EVERY, cx);
}

/// Whether it is the panel beside the chat that shows them, and not their page.
fn in_panel(room: &Room) -> bool { matches!(room.side, Some(Side::Pulls | Side::Pull)) && !sides::alone(room) }
fn visible(room: &Room) -> bool { (room.parts.stage.page == Page::Pulls || in_panel(room)) && room.parts.stage.shape != Shape::Away && room.side != Some(Side::Settings) }
/// While the page is in sight, and only then, what gets old is read again.
fn watch(room: &mut Room, cx: &mut Context<Room>) {
    if room.parts.pulls.watch.is_some() { return; }
    room.parts.pulls.watch = Some(cx.spawn(async move |this, cx| loop {
        cx.background_executor().timer(Duration::from_secs(30)).await;
        let on = this.update(cx, |room, cx| {
            if !visible(room) { room.parts.pulls.watch = None; return false; }
            // While an agent works it may comment, merge or close them: what is in sight follows it closely.
            let busy = room.desk.read(|s| !s.crew.live.is_empty());
            let ended = std::mem::replace(&mut room.parts.pulls.busy, busy) && !busy;
            read_lists(room, ended, cx);
            read_detail(room, if ended { Duration::ZERO } else if busy { JUST } else { EVERY }, cx);
            true
        });
        if !matches!(on, Ok(true)) { break; }
    }));
}

/// Came to it: the keyboard is for the page, and what there was is read again.
pub fn shown(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let focus = room.parts.pulls.focus.get_or_insert_with(|| cx.focus_handle()).clone();
    focus.focus(window, cx);
    refresh(room, cx);
}

fn choose(room: &mut Room, at: Option<At>, cx: &mut Context<Room>) {
    let s = &mut room.parts.pulls;
    if s.chosen == at { return; }
    (s.chosen, s.tab, s.done, s.diff) = (at, Tab::Summary, None, diff::Diff::default());
    if s.ask.as_ref().is_some_and(|a| !a.sending) { s.ask = None; }
    s.read_scroll.set_offset(point(px(0.0), px(0.0)));
    read_detail(room, JUST, cx);
    cx.notify();
}
fn turn(room: &mut Room, tab: Tab, cx: &mut Context<Room>) {
    room.parts.pulls.tab = tab;
    room.parts.pulls.read_scroll.set_offset(point(px(0.0), px(0.0)));
    read_patch(room, EVERY, cx);
    cx.notify();
}
/// Whether one of them is open, and back from it to the list.
pub fn reading(room: &Room) -> bool { room.parts.pulls.chosen.is_some() }
pub fn up(room: &mut Room, cx: &mut Context<Room>) { room.parts.pulls.lone = false; choose(room, None, cx); }
/// Escape and the way back: the question first, then what is being read when there is room for one thing only.
pub fn back(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let page = room.parts.stage.page == Page::Pulls;
    if !page && !in_panel(room) { return false; }
    let s = &mut room.parts.pulls;
    if s.ask.as_ref().is_some_and(|a| !a.sending) { s.ask = None; cx.notify(); return true; }
    if !page { return false; }
    if s.lone && s.split() { s.lone = false; cx.notify(); return true; }
    if s.searching { search(room, false, window, cx); return true; }
    if s.chosen.is_some() { choose(room, None, cx); return true; }
    false
}

/// A new conversation in the project with the request for the agent of pull requests written and not sent. The user sees only who
/// gets it and which one it is; how to do it goes along when it is sent.
fn hand_over(room: &mut Room, fix: bool, window: &mut Window, cx: &mut Context<Room>) {
    let s = &room.parts.pulls;
    let (Some(at), Some(d)) = (s.chosen.clone(), s.detail().cloned()) else { return };
    // Nobody is sent to work on it in the folder of another repository.
    let folder = s.home(&at).filter(|f| known::home(f, cx).is_none_or(|r| r == at.0));
    // What it finds is repaired by another, which gives it back to be looked at again.
    let who = crate::crew::templates::looks_after_pulls(room);
    let mate = crate::crew::templates::repairs(room).filter(|m| who.as_ref() != Some(m));
    let brief = if fix { core::brief::fix(&at.0, &d, mate.as_deref()) } else { core::brief::review(&at.0, &d, mate.as_deref()) };
    let line = if fix { tf!("Corrige PR #{n}", n = at.1) } else { tf!("Revisa PR #{n}", n = at.1) };
    // Its number does not go to the next row without what it is.
    let line = line.replace(" #", "\u{00A0}#");
    room.show(None, window, cx);
    crate::typing::additions::set_project(room, folder, window, cx);
    field::ready(room, &line, at.1, &d.pull.url, brief);
    let words = who.map_or(line.clone(), |name| format!("@{name} {line}"));
    // What was half written there stays, over the request.
    let before = room.fields.text.read(cx).value().to_string();
    room.fields.write(if before.trim().is_empty() { words } else { format!("{}\n\n{words}", before.trim_end()) }, window, cx);
    cx.notify();
}

/// Opens the question about one of the things that leave the computer.
fn ask(room: &mut Room, kind: Kind, window: &mut Window, cx: &mut Context<Room>) {
    let s = &room.parts.pulls;
    if s.ask.as_ref().is_some_and(|a| a.sending) { return; }
    let (Some(at), Some(d)) = (s.chosen.clone(), s.detail()) else { return };
    let (methods, head) = (d.methods.clone(), d.head.clone());
    let hint = match kind { Kind::Comment => Some(t!("Escribe un comentario…")), Kind::Approve => Some(t!("Una nota, si quieres…")), Kind::Changes => Some(t!("Qué hay que cambiar…")), _ => None };
    let field = hint.map(|hint| cx.new(|cx| { let mut f = TextareaState::new(window, cx).auto_grow(2, 6); f.set_placeholder(hint, window, cx); f }));
    if let Some(field) = &field { field.update(cx, |f, cx| f.focus(window, cx)); }
    let s = &mut room.parts.pulls;
    (s.ask, s.done) = (Some(Ask { at, kind, field, method: methods.first().copied(), methods, head, sending: false, why: None }), None);
    cx.notify();
}
/// The yes: only from here does anything go to GitHub.
fn send(room: &mut Room, cx: &mut Context<Room>) {
    let s = &mut room.parts.pulls;
    let folder = s.ask.as_ref().map(|a| s.place(&a.at)).unwrap_or_default();
    let Some(ask) = s.ask.as_mut().filter(|a| !a.sending) else { return };
    let words = ask.field.as_ref().map(|f| f.read(cx).value().to_string()).unwrap_or_default();
    let (what, done) = match (ask.kind, ask.method) {
        (Kind::Comment, _) => (Act::Comment(words), t!("Comentario publicado")),
        (Kind::Approve, _) => (Act::Approve(words), t!("Aprobada")),
        (Kind::Changes, _) => (Act::RequestChanges(words), t!("Cambios pedidos")),
        (Kind::Ready, _) => (Act::Ready, t!("Marcada como lista")),
        (Kind::Merge, Some(method)) => (Act::Merge(method, ask.head.clone()), t!("Fusionada")),
        (Kind::Merge, None) => return,
        (Kind::Close, _) => (Act::Close, t!("Cerrada")),
    };
    let at = ask.at.clone();
    if let Err(why) = core::order(&at.0, at.1, &what) { ask.why = Some(why.words()); return cx.notify(); }
    if s.demo { (s.ask, s.done) = (None, Some((at, done))); return cx.notify(); }
    (ask.sending, ask.why) = (true, None);
    let (repo, number) = at.clone();
    let work = cx.background_executor().spawn(async move { core::act(&folder, &repo, number, &what) });
    cx.spawn(async move |this, cx| {
        let got = work.await;
        let _ = this.update(cx, |room, cx| { landed(room, at, done, got, cx) });
    }).detach();
    cx.notify();
}
fn landed(room: &mut Room, at: At, done: &'static str, got: Result<(), Trouble>, cx: &mut Context<Room>) {
    let s = &mut room.parts.pulls;
    match got {
        Ok(()) => {
            (s.ask, s.done) = (None, Some((at.clone(), done)));
            if let Some(kept) = s.details.get_mut(&at) { kept.forget(); }
            s.lists.values_mut().for_each(Kept::forget);
            read_lists(room, false, cx);
            read_detail(room, JUST, cx);
        }
        Err(why) => if let Some(ask) = s.ask.as_mut() { (ask.sending, ask.why) = (false, Some(why.words())); },
    }
    cx.notify();
}

/// How many wait for the user, in all that has been read. Two folders of one repository count once.
pub fn waiting(room: &Room) -> usize {
    let s = &room.parts.pulls;
    // A list that was read knows more of its repository than what was known of all.
    let read: Vec<&List> = s.lists.iter().filter(|(key, _)| !key.1).filter_map(|(_, k)| k.value.as_ref()).collect();
    let of = |url: &str| Repo::from_url(url).is_some_and(|r| read.iter().any(|l| l.repo == r));
    read.iter().flat_map(|l| l.pulls.iter().filter(|p| p.asked).map(|p| p.url.as_str())).chain(s.waiting.iter().map(String::as_str).filter(|u| !of(u))).collect::<std::collections::HashSet<_>>().len()
}
/// Every so often, one question for all the projects: whether someone waits for the user. Without `gh`, or without a session in it,
/// it is not asked again.
pub fn start(room: &mut Room, cx: &mut Context<Room>) {
    if cfg!(feature = "puppet") { return; }
    room.parts.pulls.lookout = Some(cx.spawn(async move |this, cx| {
        let mut wait = Duration::from_secs(45);
        loop {
            cx.background_executor().timer(wait).await;
            wait = Duration::from_secs(900);
            let Ok(folders) = this.read_with(cx, |room, _| room.desk.read(|s| s.prefs.projects.clone())) else { return };
            let found = cx.background_executor().spawn(async move {
                // One that was moved or is in a disk that is not there does not leave the others without an answer.
                let here: Vec<&Path> = folders.iter().map(Path::new).filter(|f| f.is_dir()).collect();
                let ours: Vec<Repo> = here.iter().filter_map(|f| core::remote_of(f)).collect();
                if ours.is_empty() { return Ok(vec![]); }
                core::awaiting(here[0]).map(|all| all.into_iter().filter(|url| Repo::from_url(url).is_some_and(|r| ours.contains(&r))).collect::<Vec<_>>())
            }).await;
            match found {
                Ok(all) => if this.update(cx, |room, cx| if room.parts.pulls.waiting != all { room.parts.pulls.waiting = all; cx.notify(); }).is_err() { return },
                // The user may put it or sign in at any moment, and Bruh stays open for days.
                Err(Trouble::NoGh | Trouble::NoSession) => wait = Duration::from_secs(3_600),
                Err(_) => {}
            }
        }
    }));
}
/// The conversations with work that has no pull request yet: choosing one opens where it is written and sent.
fn new_one(room: &mut Room, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Room>) {
    let me = cx.weak_entity();
    let ready: Vec<(String, String, String)> = room.desk.read(|s| s.chats.iter().filter(|c| {
        let git = &c.ship.git;
        git["remote"].as_str().is_some_and(|r| r.contains("github")) && c.ship.pull["state"] != "OPEN" && (git["dirty"].as_u64().unwrap_or(0) > 0 || git["branch"] != git["trunk"] && git["ahead"].as_u64().unwrap_or(0) > 0)
    }).take(12).map(|c| (c.id.clone(), c.title.clone(), c.ship.git["branch"].as_str().unwrap_or("").to_owned())).collect());
    let mut entries = vec![crate::typing::menu::Entry::header(t!("Abrir una pull request de…"))];
    if ready.is_empty() { entries.push(crate::typing::menu::Entry::row(t!("Ninguna conversación tiene cambios sin ella"), |_, _| {}).enabled(false)); }
    entries.extend(ready.into_iter().map(|(id, title, branch)| {
        let me = me.clone();
        crate::typing::menu::Entry::row(title, move |window, cx| { let _ = me.update(cx, |room, cx| { room.show(Some(id.clone()), window, cx); room.side = Some(Side::Changes); room.parts.review.shipping = true; cx.notify(); }); }).note(branch).icon("git-branch")
    }));
    crate::typing::menu::open(entries, Bounds::new(at, size(px(1.0), px(1.0))), true, window, cx);
}
pub fn rail_button(room: &Room, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let on = room.parts.stage.page == Page::Pulls;
    let count = waiting(room);
    let name = if count > 0 { format!("{} · {count}", t!("Pull requests")) } else { t!("Pull requests").to_owned() };
    let button = crate::room::footer_icon("rail-pulls", "git-pull-request", name, on,
        cx.listener(move |room, _, window, cx| stage::open(room, if on { Page::Chat } else { Page::Pulls }, window, cx)), cx);
    div().relative().flex_none().child(button)
        .when(count > 0, |d| d.child(div().absolute().top(px(-3.0)).right(px(-4.0)).min_w(px(14.0)).h(px(14.0)).px(px(3.0)).rounded_full().bg(l.ink).border(px(1.5)).border_color(l.paper)
            .flex().items_center().justify_center().text_size(text::TINY).line_height(px(11.0)).font_weight(FontWeight::BOLD).text_color(l.paper)
            .child(if count > 9 { "9+".to_owned() } else { count.to_string() })))
        .into_any_element()
}

/// The same for what GitHub would not give: with what gets out of it.
fn stuck(why: &Trouble, url: Option<String>, cx: &mut Context<Room>) -> AnyElement {
    let out = url.map(|url| button("pulls-out", "external-link", t!("Abrir en GitHub"), false, cx).on_click(move |_, _, cx| cx.open_url(&url)));
    let again = |cx: &mut Context<Room>| div().flex().flex_wrap().justify_center().gap(px(8.0)).child(button("pulls-again", "refresh-cw", t!("Reintentar"), false, cx).on_click(cx.listener(|room, _, _, cx| refresh(room, cx)))).children(out).into_any_element();
    match why {
        Trouble::NoGh => amiss("triangle-alert", why.words(), t!("Instálala y vuelve a intentarlo."), Some(div().flex().flex_wrap().justify_center().gap(px(8.0))
            .child(button("pulls-get-gh", "external-link", t!("Cómo instalarla"), true, cx).on_click(|_, _, cx| cx.open_url("https://cli.github.com"))).child(again(cx)).into_any_element()), cx),
        Trouble::NoSession => amiss("shield-alert", t!("Sin sesión en GitHub"), why.words(), Some(div().flex().flex_wrap().justify_center().gap(px(8.0))
            .child(button("pulls-copy-login", "copy", t!("Copiar la orden"), true, cx).on_click(|_, _, cx| crate::shortcuts::copy("gh auth login", cx))).child(again(cx)).into_any_element()), cx),
        Trouble::NoRepo => blank("git-branch", why.words(), t!("Elige otro proyecto o añade el repositorio remoto."), Some(again(cx)), cx),
        _ => { let more = again(cx); amiss("triangle-alert", t!("No pude leer GitHub"), why.words(), Some(more), cx) }
    }
}

fn ready_search(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let lang = bruh_lang::now();
    if room.parts.pulls.search.is_none() || room.parts.pulls.said != Some(lang) {
        let field = room.parts.pulls.search.clone().unwrap_or_else(|| {
            let field = cx.new(|cx| InputState::new(window, cx));
            cx.subscribe(&field, |_, _, e: &InputEvent, cx| if matches!(e, InputEvent::Change) { cx.notify() }).detach();
            field
        });
        field.update(cx, |f, cx| f.set_placeholder(t!("Buscar pull requests"), window, cx));
        (room.parts.pulls.search, room.parts.pulls.said) = (Some(field), Some(lang));
    }
}
/// The key of what the chat has in front, its project and the pull request it is about.
fn front(room: &Room) -> (String, Option<String>, Option<At>) {
    if let Some(agent) = &room.parts.sides.agent {
        let folder = room.desk.read(|s| s.crew.member(agent).and_then(|m| m.profile.folder.clone()).or_else(|| s.prefs.project.clone()));
        return (format!("agent {agent}"), folder, None);
    }
    let own = room.of(|c| (c.project.clone(), Repo::from_url(c.ship.pull["url"].as_str().unwrap_or("")).zip(c.ship.pull["number"].as_u64())));
    let (folder, own) = own.unwrap_or_else(|| (room.new.project.clone(), None));
    (room.chat.clone().unwrap_or_default(), folder, own)
}
/// Lightweight summary of an open pull request for the right-sidebar `+ New tab` launcher.
#[derive(Clone)]
pub struct Preview {
    pub repo: Repo,
    pub number: u64,
    pub title: String,
    pub state: core::State,
    pub draft: bool,
    pub failing: bool,
    pub updated: f64,
}

/// Open pull requests of the project in front (sorted with failing checks first, then most recently updated).
/// Triggers a background fetch on first look when the project has not been read yet.
pub fn open_previews(room: &mut Room, cx: &mut Context<Room>) -> Vec<Preview> {
    let Some(folder) = folder(room) else { return Vec::new() };
    if !room.parts.pulls.demo && !room.parts.pulls.lists.contains_key(&(folder.clone(), false)) {
        read_list(room, folder.clone(), false, false, cx);
    }
    let Some(list) = room.parts.pulls.lists.get(&(folder, false)).and_then(|k| k.value.as_ref()) else {
        return Vec::new();
    };
    let mut out: Vec<Preview> = list
        .pulls
        .iter()
        .filter(|p| p.state == core::State::Open)
        .map(|p| Preview {
            repo: list.repo.clone(),
            number: p.number,
            title: p.title.clone(),
            state: p.state,
            draft: p.draft,
            failing: p.checks == core::Checks::Failed || p.conflict,
            updated: p.updated,
        })
        .collect();
    out.sort_by(|a, b| b.failing.cmp(&a.failing).then_with(|| b.updated.total_cmp(&a.updated)));
    out
}

/// Open a specific pull request in the right sidebar panel.
pub fn open_in_panel(room: &mut Room, repo: Repo, number: u64, cx: &mut Context<Room>) {
    let (of, folder, _) = front(room);
    if !room.parts.pulls.demo {
        room.parts.pulls.folder = folder;
    }
    room.parts.pulls.of = Some(of);
    choose(room, Some((repo, number)), cx);
    room.side = Some(Side::Pull);
    cx.notify();
}

/// Open the project's pull requests panel pre-filtered by `query`.
pub fn search_in_panel(room: &mut Room, query: String, window: &mut Window, cx: &mut Context<Room>) {
    ready_search(room, window, cx);
    if let Some(field) = room.parts.pulls.search.clone() {
        field.update(cx, |f, cx| f.set_value(query, window, cx));
    }
    room.side = Some(Side::Pulls);
    cx.notify();
}

/// The project whose pull requests go beside what is in front.
pub fn folder(room: &Room) -> Option<String> { if room.parts.pulls.demo { return room.parts.pulls.folder.clone(); } front(room).1 }
/// The one its tab names: the one being read, or else that of the conversation in front.
pub fn number(room: &Room) -> Option<u64> { named(room).map(|at| at.1) }
/// The colour its state gives to its sign, once it was read.
pub fn tint_of(room: &Room, cx: &App) -> Option<Hsla> {
    let at = named(room)?;
    let l = Look::of(cx);
    Some(room.parts.pulls.details.get(&at).and_then(|k| k.value.as_ref()).map_or(l.soft, |d| sign(&d.pull, &l).1))
}
fn named(room: &Room) -> Option<At> {
    let (of, _, own) = front(room);
    let s = &room.parts.pulls;
    if s.of.as_ref() == Some(&of) { if let Some(at) = &s.chosen { return Some(at.clone()); } }
    own
}
/// In the panel beside the chat: the list of the project, or one of them. It goes with the conversation or the agent in front.
pub fn beside(room: &mut Room, reading: bool, wide: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let (of, folder, own) = front(room);
    if room.parts.pulls.of.as_ref() != Some(&of) {
        if !room.parts.pulls.demo && room.parts.pulls.folder != folder { room.parts.pulls.folder = folder; choose(room, None, cx); }
        choose(room, own, cx);
        room.parts.pulls.of = Some(of);
    }
    // It may have been opened just now, by the model or from the changes.
    else if room.parts.pulls.chosen.is_none() && own.is_some() { choose(room, own, cx); }
    watch(room, cx);
    ready_search(room, window, cx);
    if room.parts.pulls.folder.is_none() { return blank("folder", t!("Sin proyecto"), t!("Con un proyecto, aquí salen sus pull requests."), None, cx); }
    if !reading { read_lists(room, false, cx); return list::column(room, wide, cx); }
    if room.parts.pulls.chosen.is_none() { return blank("git-pull-request", t!("Elige una pull request"), "", None, cx); }
    detail::read(room, wide, cx)
}

/// The field takes the place of the name while something is looked for. Closing it brings everything back.
fn search(room: &mut Room, on: bool, window: &mut Window, cx: &mut Context<Room>) {
    ready_search(room, window, cx);
    let s = &mut room.parts.pulls;
    s.searching = on;
    if let Some(field) = s.search.clone() { field.update(cx, |f, cx| if on { f.focus(window, cx) } else { f.set_value("", window, cx) }); }
    if !on { if let Some(focus) = room.parts.pulls.focus.clone() { focus.focus(window, cx); } }
    cx.notify();
}
/// The one before or after the one being read, as they are seen.
fn step(room: &mut Room, by: isize, cx: &mut Context<Room>) {
    let all = list::order(room, cx);
    let now = room.parts.pulls.chosen.as_ref().and_then(|at| all.iter().position(|a| a == at));
    let next = match now { Some(i) => i.checked_add_signed(by).filter(|i| *i < all.len()), None if by > 0 => Some(0), None => all.len().checked_sub(1) };
    if let Some(at) = next.and_then(|i| all.get(i).cloned()) { choose(room, Some(at), cx); }
}

pub fn page(room: &mut Room, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    watch(room, cx);
    read_lists(room, false, cx);
    ready_search(room, window, cx);
    let kept = room.parts.pulls.width.clone();
    let width = if kept.get() > 0.0 { kept.get() } else { 390.0 };
    let reading = room.parts.pulls.chosen.is_some();
    // Nothing chosen, the list is a table with all the width. With one in sight, they share it.
    let split = reading && !scope(room).is_empty() && !room.parts.pulls.lone && width >= LIST + READ;
    let list = if split { (width * 0.42).clamp(LIST, 480.0) } else { width };
    // One that came in a link is read even with no project.
    let body = if scope(room).is_empty() && !reading {
        let add = button("pulls-add-project", "folder-plus", t!("Ir al chat"), false, cx).on_click(cx.listener(|room, _, window, cx| stage::open(room, Page::Chat, window, cx))).into_any_element();
        div().size_full().flex().flex_col().child(head(room, roomy, cx)).child(div().flex_1().min_h_0().child(blank("folder", t!("Sin proyecto"), t!("Añade un proyecto desde el chat y aquí verás sus pull requests."), Some(add), cx)))
    } else {
        div().size_full().flex()
            .when(!reading || split, |d| { let (head, column) = (head(room, roomy, cx), list::column(room, list, cx)); d.child(div().w(px(list)).h_full().flex_none().flex().flex_col().child(head).child(div().flex_1().min_h_0().child(column))) })
            .when(reading, |d| {
                let (head, read) = (reading_head(room, roomy, split, width, cx), detail::read(room, if split { width - list - 1.0 } else { width }, cx));
                d.child(div().flex_1().min_w_0().h_full().flex().flex_col().when(split, |d| d.border_l_1().border_color(kit::rule(&l))).child(head).child(div().flex_1().min_h_0().child(read)))
            })
    };
    let focus = room.parts.pulls.focus.get_or_insert_with(|| cx.focus_handle()).clone();
    div().id("pulls-page").track_focus(&focus).size_full().relative().text_color(l.ink)
        .on_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| {
            // Only what nobody else took: what is written in a field stays in it.
            if e.keystroke.modifiers.modified() || room.parts.pulls.ask.is_some() || room.parts.pulls.search.as_ref().is_some_and(|f| f.read(cx).focus_handle(cx).is_focused(window)) { return; }
            match e.keystroke.key.as_str() { "down" | "j" => step(room, 1, cx), "up" | "k" => step(room, -1, cx), "/" => search(room, true, window, cx), _ => return }
            cx.stop_propagation();
        }))
        .child(canvas(move |b, window, _| {
            let w = f32::from(b.size.width);
            if (kept.get() - w).abs() > 0.5 { kept.set(w); window.request_animation_frame(); }
        }, |_, _, _, _| {}).absolute().inset_0())
        .child(body)
        .into_any_element()
}

/// Reads it again, and while it does, says so.
pub fn again(room: &Room, cx: &mut Context<Room>) -> Div {
    let s = &room.parts.pulls;
    let busy = s.lists.values().any(|k| k.loading) || s.chosen.as_ref().is_some_and(|at| s.details.get(at).is_some_and(|k| k.loading) || s.patches.get(at).is_some_and(|k| k.loading));
    let l = Look::of(cx);
    div().size(px(28.0)).flex_none().flex().items_center().justify_center().map(|d| if busy { d.child(Spinner::new(l.soft)) } else {
        d.child(crate::room::panel::header_icon("pulls-refresh", "refresh-cw", t!("Actualizar"), false, cx.listener(|room, _, _, cx| refresh(room, cx)), cx))
    })
}
/// The line of the names: it moves the window, and under it goes the rule that both columns share.
fn bar(id: &'static str, roomy: bool, left: f32, right: f32, cx: &App) -> Stateful<Div> {
    let l = Look::of(cx);
    // In the big window its middle is that of the buttons of the window.
    let line = div().id(id).h(px(HEAD)).flex_none().w_full().flex().items_center().gap(px(8.0)).pl(px(PAD + left)).pr(px(PAD + right)).border_b_1().border_color(kit::rule(&l));
    if roomy { line.window_control_area(WindowControlArea::Drag).on_mouse_down(MouseButton::Left, |e, window, _| if e.click_count == 2 { window.titlebar_double_click() } else { window.start_window_move() }) } else { line }
}
/// A round button of that line: pressing it does not move the window.
fn still(button: IconButton) -> IconButton { button.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()) }
fn head(room: &mut Room, roomy: bool, cx: &mut Context<Room>) -> AnyElement {
    let (left, _) = crate::crew::margins(room, roomy);
    let l = Look::of(cx);
    let back = tip("tip pulls-back", t!("Volver al chat")).edge(Edge::Leading).below()
        .child(still(sides::back("pulls-back", t!("Volver al chat"), cx)).on_click(cx.listener(|room, _, window, cx| stage::open(room, Page::Chat, window, cx))));
    let searching = room.parts.pulls.searching;
    let field = room.parts.pulls.search.clone().filter(|_| searching);
    let line = bar("pulls-head", roomy, left, 0.0, cx).when(!sides::trail::alone(room), |d| d.child(back));
    let line = match field {
        Some(field) => line.child(SearchField::new(&field, cx).flex_1().min_w_0().h(px(BUTTON)).rounded(EDGE).bg(ground(&l)).border_1().border_color(l.ink.opacity(0.11)).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())),
        None => line.child(div().flex_1().min_w_0().truncate().text_size(text::LEAD).font_weight(FontWeight::SEMIBOLD).child(t!("Pull requests"))),
    };
    let look = if searching { ("x", t!("Cerrar la búsqueda")) } else { ("search", t!("Buscar")) };
    line.child(div().flex_none().flex().items_center().gap(px(2.0))
        .child(still(sides::bare("pulls-search", look.0, look.1, false, cx).says(look.1, if searching { "" } else { "/" })).size(px(30.0)).on_click(cx.listener(move |room, _, window, cx| search(room, !searching, window, cx))))
        .child(again(room, cx))
        .child(still(sides::bare("pulls-new", "plus", t!("Abrir una pull request"), false, cx).says(t!("Abrir una pull request"), "")).size(px(30.0)).on_click(cx.listener(|room, e: &ClickEvent, window, cx| new_one(room, e.position(), window, cx))))).into_any_element()
}
/// The same line over what is read: which one it is, and how much of the page it takes.
fn reading_head(room: &mut Room, roomy: bool, split: bool, width: f32, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let left = if split { 0.0 } else { crate::crew::margins(room, roomy).0 };
    let s = &room.parts.pulls;
    let lone = s.lone;
    let pull = s.detail().map(|d| &d.pull).or_else(|| { let at = s.chosen.as_ref()?; s.lists.values().filter_map(|k| k.value.as_ref()).filter(|l| l.repo == at.0).find_map(|l| l.pulls.iter().find(|p| p.number == at.1)) });
    let (icon, ink) = pull.map_or(("git-pull-request", l.soft), |p| sign(p, &l));
    let title = pull.map(|p| p.title.clone()).unwrap_or_default();
    let line = bar("pull-head", roomy, left, 0.0, cx)
        .when(!split && !sides::trail::alone(room), |d| d.child(tip("tip pull-up", t!("Volver a la lista")).edge(Edge::Leading).below().child(still(sides::back("pull-up", t!("Volver a la lista"), cx)).on_click(cx.listener(|room, _, _, cx| { room.parts.pulls.lone = false; choose(room, None, cx); })))))
        .child(div().flex_1().min_w_0().flex().items_center().gap(px(9.0)).child(glyph(icon, kit::ICON, ink)).child(div().min_w_0().truncate().text_size(text::LEAD).font_weight(FontWeight::MEDIUM).child(title)));
    let grow = if lone { ("minimize-2", t!("Mostrar la lista")) } else { ("maximize-2", t!("Ampliar")) };
    line.child(div().flex_none().flex().items_center().gap(px(2.0))
        .when(!split && !lone, |d| d.child(again(room, cx)))
        .when(width >= LIST + READ, |d| d.child(still(sides::bare("pull-grow", grow.0, grow.1, false, cx).says(grow.1, "")).size(px(30.0)).on_click(cx.listener(|room, _, _, cx| { room.parts.pulls.lone ^= true; cx.notify(); }))))
        .when(split, |d| d.child(still(sides::bare("pull-close", "x", t!("Cerrar"), false, cx).says(t!("Cerrar"), "")).size(px(30.0)).on_click(cx.listener(|room, _, _, cx| choose(room, None, cx)))))).into_any_element()
}

#[cfg(feature = "puppet")]
pub use demo::order;
