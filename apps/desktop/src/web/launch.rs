//! The webs of the project in front, each with the button that starts it and opens it here. They are looked for when there is somewhere
//! to show them, off the thread that draws, and what serves one is a job of the conversation like any other.
use crate::{feel::tap, look::*, room::{BackIn as _, Room}, speech::tip::Named as _};
use bruh_core::{desk::sites::{Served, folder}, sites::{self, Site}};
use gpui::{prelude::*, *};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, time::{Duration, Instant}};

/// While they are in sight, one made meanwhile shows up after this.
const AGAIN: Duration = Duration::from_secs(15);
/// How long one may take to say where it is; the first time, it also downloads.
const PATIENCE: (Duration, Duration) = (Duration::from_secs(90), Duration::from_secs(600));

#[derive(Default)]
pub struct State {
    folder: Option<PathBuf>, looked: Option<Instant>, sites: Vec<Site>,
    /// The jobs that are being waited for, and where the ones that answered are.
    starting: HashSet<String>, places: HashMap<String, String>,
}

fn here(room: &Room) -> Option<PathBuf> { match room.front() { Some(chat) => folder(&chat), None => room.new.folder().map(PathBuf::from) } }

fn follow(room: &mut Room, cx: &mut Context<Room>) {
    let now = here(room);
    let s = &mut room.parts.launch;
    if s.folder != now { (s.folder, s.sites, s.looked) = (now.clone(), vec![], None); }
    let Some(root) = now.filter(|_| s.looked.is_none_or(|t| t.elapsed() > AGAIN)) else { return };
    s.looked = Some(Instant::now());
    cx.spawn(async move |this, cx| {
        let at = root.clone();
        let found = cx.background_executor().spawn(async move { sites::find(&at) }).await;
        let _ = this.update(cx, |room, cx| {
            let s = &mut room.parts.launch;
            if s.folder.as_ref() == Some(&root) && s.sites != found { s.sites = found; cx.notify(); }
        });
    }).detach();
}

/// Its first page may take a while to come: meanwhile the bar already says where it is.
fn open(room: &mut Room, at: &str, window: &mut Window, cx: &mut Context<Room>) {
    room.visit(at, window, cx);
    let at = room.web.address.clone();
    room.fields.address.update(cx, |f, cx| f.set_value(at, window, cx));
}
/// Starts it, or goes to it when it is already there.
fn go(room: &mut Room, root: &Path, site: &Site, window: &mut Window, cx: &mut Context<Room>) {
    let running = room.desk.read(|s| s.serving(root, site).map(|j| j.id.clone()));
    if let Some(at) = running.as_ref().and_then(|id| room.parts.launch.places.get(id)).cloned() { return open(room, &at, window, cx); }
    // What serves it is of a conversation: with none yet, it is the one that begins here.
    let chat = match &room.chat { Some(id) => id.clone(), None => { let id = room.desk.start(room.new.clone()); room.chat = Some(id.clone()); room.changed(window, cx); id } };
    let id = match room.desk.serve(&chat, root, site) { Ok(id) => id, Err(why) => return room.say(Err(why), cx) };
    if !room.parts.launch.starting.insert(id.clone()) { return; }
    // It is opened beside who asked for it, also if somebody else is in front by then.
    let who = room.whose();
    let (desk, name, most) = (room.desk.clone(), site.name.clone(), if site.fresh { PATIENCE.1 } else { PATIENCE.0 });
    cx.spawn_in(window, async move |this, cx| {
        let began = Instant::now();
        let end = loop {
            cx.background_executor().timer(Duration::from_millis(200)).await;
            let (desk, id) = (desk.clone(), id.clone());
            match cx.background_executor().spawn(async move { desk.served(&id) }).await { Served::Starting if began.elapsed() < most => {} end => break end }
        };
        let _ = this.back_in(cx, |room, window, cx| {
            let s = &mut room.parts.launch;
            s.starting.remove(&id);
            if let Served::At(at) = &end { s.places.insert(id, at.clone()); }
            let near = room.whose() == who;
            match end {
                Served::At(at) if near => open(room, &at, window, cx),
                Served::At(at) => if room.web.of_mut(&who, super::Web::another).open(&at, window).is_ok() { room.parts.sides.panels.insert(who, crate::room::Side::Web); super::rest(room); },
                _ if near => room.say(Err(tf!("{name} no arrancó. En Tareas está lo que dijo.", name = name)), cx),
                _ => {}
            }
            cx.notify();
        });
    }).detach();
    cx.notify();
}

/// One row for each. `roomy`: in the page of the browser, where they are what there is to press; if not, a line of the surroundings.
pub fn rows(room: &mut Room, roomy: bool, cx: &mut Context<Room>) -> Vec<AnyElement> {
    follow(room, cx);
    let l = Look::of(cx);
    let s = &room.parts.launch;
    let Some(root) = s.folder.clone() else { return vec![] };
    s.sites.iter().enumerate().map(|(n, site)| {
        let id = room.desk.read(|d| d.serving(&root, site).map(|j| j.id.clone()));
        let waits = id.as_ref().is_some_and(|id| s.starting.contains(id));
        let place = id.as_ref().and_then(|id| s.places.get(id));
        let words = if waits { if site.fresh { t!("Instalando y arrancando…").to_owned() } else { t!("Arrancando…").to_owned() } } else if place.is_some() { tf!("Abrir {}", site.name) } else { tf!("Lanzar {}", site.name) };
        let note = place.map_or(site.made.to_owned(), |at| at.split("://").nth(1).unwrap_or(at).trim_end_matches('/').to_owned());
        let sign = if waits { crate::speech::matrix::dots("matrix", l.ink, crate::speech::matrix::Shape::Running).into_any_element() } else { glyph(if place.is_some() { "globe" } else { "play" }, 16.0, if roomy { l.ink } else { l.soft }).into_any_element() };
        let sign = std::cell::RefCell::new(Some(sign));
        let (tall, side, gap) = if roomy { (40.0, 12.0, 10.0) } else { (32.0, 8.0, 10.0) };
        let (label, about, site, root) = (words.clone(), site.command.clone(), site.clone(), root.clone());
        tap(SharedString::from(format!("launch-{roomy}-{n}")), move |p, _, _| div().w_full().h(px(tall)).px(px(side)).flex().items_center().gap(px(gap)).rounded(px(if roomy { 10.0 } else { 8.0 }))
            .text_size(px(13.0)).line_height(px(17.0)).bg(l.ink.opacity(if roomy { 0.055 + 0.045 * p.light } else { 0.06 * p.light })).when(p.held, |d| d.opacity(0.82))
            .child(div().w(px(18.0)).flex_none().flex().justify_center().children(sign.borrow_mut().take()))
            .child(div().min_w_0().truncate().when(roomy, |d| d.font_weight(FontWeight::MEDIUM)).child(words.clone())).child(div().flex_1())
            .child(div().flex_none().max_w(px(150.0)).truncate().text_size(px(12.0)).text_color(l.soft).child(note.clone())))
            .w_full().h(px(tall)).flex_none().says(about, "").aria_label(label)
            .on_click(cx.listener(move |room, _, window, cx| go(room, &root, &site, window, cx))).into_any_element()
    }).collect()
}

/// Puppet: `web-launch 0` presses the first one.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, n: usize, window: &mut Window, cx: &mut Context<Room>) {
    let s = &room.parts.launch;
    match (s.folder.clone(), s.sites.get(n).cloned()) { (Some(root), Some(site)) => go(room, &root, &site, window, cx), _ => eprintln!("no hay web que lanzar") }
}
