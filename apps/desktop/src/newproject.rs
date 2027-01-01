//! A new project: an empty folder under git, or a repository brought from GitHub. Both are cards that come out at the side of their
//! row in the menus of projects.
use crate::{life::projects, room::Room, typing::menu::{self, Entry, Panel}};
use bruh_core::create::{self, Going, Repo};
use gpui::{prelude::*, *};
use std::{collections::HashMap, time::{Duration, Instant}};

mod blank;
mod clone;
#[cfg(feature = "puppet")]
mod puppet;
#[cfg(feature = "puppet")]
pub use puppet::order;

// Both cards align the field, the two lines of text and the controls on the same inset.
const INSET: f32 = 14.0;
const FIELD: f32 = 36.0;
const DETAILS: f32 = menu::ROOMY_ROW + 14.0;

/// The two rows, for whoever has a menu of projects.
pub fn entries(room: &WeakEntity<Room>) -> [Entry; 2] {
    let me = room.clone();
    [blank_entry(room, t!("Proyecto en blanco")).icon("plus"), Entry::panel(t!("Clonar de GitHub"), move |window, cx| clone::Cloner::open(&me, window, cx)).icon("git-branch-plus")].map(Entry::roomy)
}
pub fn blank_entry(room: &WeakEntity<Room>, words: &'static str) -> Entry {
    let me = room.clone();
    Entry::panel(words, move |window, cx| -> Panel { blank::Namer::open(&me, window, cx) })
}

/// What is known of GitHub and what is being brought from it. It outlives the card: the list is there at once the next time, and a
/// clone goes on with the card closed.
#[derive(Default)]
pub struct Hub {
    list: Option<Vec<Repo>>,
    asking: bool,
    asked: Option<Instant>,
    /// Why the last time there was no list.
    trouble: Option<String>,
    /// The ones that are already in this computer, and where.
    here: HashMap<String, String>,
    works: Vec<Work>,
    /// The card that is looking.
    card: Option<WeakEntity<clone::Cloner>>,
}
/// One that is on its way, or that could not come.
struct Work { repo: Repo, going: Going, shown: u32, failed: Option<String> }
struct Kept(Entity<Hub>);
impl Global for Kept {}

/// A list this fresh is not asked for again only because the card opens.
const FRESH: Duration = Duration::from_secs(30);

impl Hub {
    pub fn of(cx: &mut App) -> Entity<Hub> {
        if let Some(kept) = cx.try_global::<Kept>() { return kept.0.clone(); }
        let hub = cx.new(|_| Hub::default());
        cx.set_global(Kept(hub.clone()));
        hub
    }
    /// Asks for the list again behind the one that is in sight.
    fn ask(&mut self, wanted: bool, cx: &mut Context<Self>) {
        // Never under a script: its pictures must not show the repositories of anyone.
        if self.asking || std::env::var_os("BRUH_SCRIPT").is_some() { return; }
        if !wanted && self.list.is_some() && self.trouble.is_none() && self.asked.is_some_and(|at| at.elapsed() < FRESH) { return; }
        self.asking = true;
        let work = cx.background_executor().spawn(async move { create::repos() });
        cx.spawn(async move |this, cx| {
            let all = work.await;
            let _ = this.update(cx, |hub, cx| {
                (hub.asking, hub.asked) = (false, Some(Instant::now()));
                // What was there is still good when it cannot be asked again.
                match all { Ok(list) => (hub.list, hub.trouble) = (Some(list), None), Err(why) => hub.trouble = Some(why) }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }
    /// Looks which ones are already in the folders of projects.
    fn look(&mut self, folders: Vec<String>, cx: &mut Context<Self>) {
        let work = cx.background_executor().spawn(async move { create::cloned(&folders) });
        cx.spawn(async move |this, cx| {
            let here = work.await;
            let _ = this.update(cx, |hub, cx| if hub.here != here { hub.here = here; cx.notify(); });
        }).detach();
    }
    fn stop(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(at) = self.works.iter().position(|w| w.repo.name == name) { self.works.remove(at).going.stop(); cx.notify(); }
    }
}

/// Brings one. It goes on whatever happens to the card.
fn bring(room: &WeakEntity<Room>, repo: Repo, (url, folder): (String, String), window: &mut Window, cx: &mut App) {
    let Some(parent) = room.upgrade().and_then(|r| projects::for_new(r.read(cx))) else { return };
    let (hub, going, name) = (Hub::of(cx), Going::default(), repo.name.clone());
    let started = hub.update(cx, |hub, cx| {
        if hub.works.iter().any(|w| w.repo.name == name && w.failed.is_none()) { return false; }
        hub.works.retain(|w| w.repo.name != name);
        hub.works.push(Work { repo, going: going.clone(), shown: 0, failed: None });
        cx.notify();
        true
    });
    if !started { return; }
    let told = going.clone();
    let work = cx.background_executor().spawn(async move { create::clone(&url, &parent, &folder, &told) });
    // Git says how far it is on its own thread: the card looks a few times a second, and only while there is one on its way.
    let (seen, watched) = (hub.clone(), going.clone());
    let watch = cx.spawn(async move |cx| loop {
        cx.background_executor().timer(Duration::from_millis(120)).await;
        seen.update(cx, |hub, cx| {
            let part = (watched.part() * 100.0) as u32;
            if let Some(w) = hub.works.iter_mut().find(|w| w.going.is(&watched)).filter(|w| w.shown != part) { w.shown = part; cx.notify(); }
        });
    });
    let room = room.clone();
    window.spawn(cx, async move |cx| {
        let done = work.await;
        drop(watch);
        // Whoever stopped it already knows.
        if going.stopped() { return; }
        let _ = cx.update(|window, cx| {
            let looked = menu::is_open(cx) && hub.read(cx).card.as_ref().is_some_and(|c| c.upgrade().is_some());
            let (path, why) = match done { Ok(path) => (Some(path.to_string_lossy().into_owned()), None), Err(why) => (None, Some(why)) };
            let more = hub.update(cx, |hub, cx| {
                match (&path, &why) {
                    (Some(path), _) => { hub.works.retain(|w| !w.going.is(&going)); hub.here.insert(name.to_lowercase(), path.clone()); }
                    // With the card closed it is said once, and the next time the list is clean.
                    (None, why) => if looked { if let Some(w) = hub.works.iter_mut().find(|w| w.going.is(&going)) { w.failed = why.clone(); } } else { hub.works.retain(|w| !w.going.is(&going)); },
                }
                cx.notify();
                hub.works.iter().any(|w| w.failed.is_none())
            });
            let _ = room.update(cx, |room, cx| {
                match (path, why) {
                    (Some(path), _) => {
                        room.desk.keep_space(&path);
                        // Closed while it worked: it joins the list, and nobody is taken away from what they are doing. With others
                        // on their way the card stays for them, and this one says that it can be opened.
                        if looked && !more { enter(room, path, window, cx) }
                        else if !looked { room.notice = Some(tf!("Se clonó {name}. Elígelo en el proyecto.", name = name)); }
                    }
                    (None, Some(why)) if !looked => room.notice = Some(tf!("No pude clonar {name}: {why}", name = name, why = why)),
                    _ => {}
                }
                cx.notify();
            });
        });
    }).detach();
}
/// What comes next is of this project, and what is written goes to its field.
fn enter(room: &mut Room, path: String, window: &mut Window, cx: &mut Context<Room>) {
    menu::close(cx);
    crate::typing::additions::set_project(room, Some(path), window, cx);
    room.fields.text.clone().update(cx, |f, cx| f.focus(window, cx));
    cx.notify();
}
/// Where it would go, as it is written for a person.
fn place(room: &WeakEntity<Room>, name: &str, cx: &App) -> Option<String> {
    let parent = projects::for_new(room.upgrade()?.read(cx))?;
    let at = if name.is_empty() { parent } else { parent.join(name) };
    Some(crate::typing::git::shortened(&at, &bruh_core::process::home()))
}
