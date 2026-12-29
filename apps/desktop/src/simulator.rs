//! The phones beside the chat: the simulator of iOS that Xcode brings, on a Mac, and the emulator of Android, on both. One of them, or the
//! two side by side, each with its name over it and under it what is done to it.
pub(crate) mod droid;
#[cfg(target_os = "macos")]
pub(crate) mod ios;
mod asked;
mod hands;
mod early;
mod point;
mod page;
#[cfg(target_os = "macos")]
mod work;
pub use asked::answer;
pub use hands::ask;
pub use page::{header, page, push, waiting};
#[cfg(all(target_os = "macos", feature = "puppet"))]
pub use ios::Phase;
use crate::{room::{Room, Side}, sides};
use gpui::*;
use std::{collections::HashMap, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family { Ios, Droid }
/// What takes a while, with the name of what it is done to.
pub enum Work { Building(String), Installing(String) }
impl Work { pub fn words(&self) -> String { match self { Work::Building(n) => tf!("Compilando {n}…", n = n), Work::Installing(n) => tf!("Instalando {n}…", n = n) } } }
pub struct Failure { pub title: String, pub lines: Vec<String> }

/// What this part keeps in the window. It outlives the panel, so an app open in a phone stays open with the panel closed.
#[derive(Default)]
pub struct State {
    #[cfg(target_os = "macos")]
    pub ios: ios::State,
    pub droid: droid::State,
    asked: asked::State,
    hands: hands::State,
    early: early::State,
    /// The picture on which the user points at something.
    point: Option<point::State>,
    /// The one that is alone, and whether both are seen.
    alone: Option<Family>,
    both: bool,
    /// How wide the panel was before it made room for two.
    narrow: Option<Option<f32>>,
    /// The project of the chat opens in the two at once.
    also: bool,
    /// How wide the panel is drawn.
    wide: f32,
    /// Which conversation has the phones, for each copy of a project and its branch. Another one of the same copy does not see them:
    /// it would be the same app. A new conversation has no id yet, and is «».
    owners: HashMap<Place, String>,
    /// How many agents wait for a phone to start, with the panel in sight or not.
    pub(in crate::simulator) wanted: usize,
    /// The window has been out of sight for a while: the pictures of the phone wait too.
    pub(in crate::simulator) resting: bool,
    sight: Option<Task<()>>,
}
impl State {
    pub fn shows(&self, which: Family) -> bool { self.both() || self.family() == which }
    pub fn both(&self) -> bool { self.both && cfg!(target_os = "macos") }
    pub fn family(&self) -> Family { if cfg!(target_os = "macos") { self.alone.unwrap_or(Family::Ios) } else { Family::Droid } }
}
/// The folder where the app is, and its branch.
type Place = (String, String);
fn place(room: &Room, chat: Option<&str>) -> Place {
    match chat {
        Some(id) => room.desk.read(|s| s.chat(id).map(|c| (c.copy.as_ref().map(|c| c.path.clone()).or_else(|| c.project.clone()).unwrap_or_default(), c.ship.git["branch"].as_str().unwrap_or("").to_owned()))).unwrap_or_default(),
        None => (room.new.folder().unwrap_or_default(), String::new()),
    }
}
/// The one that has them, if it is still there and in use.
fn owner<'a>(owners: &'a HashMap<Place, String>, place: &Place, lives: impl Fn(&str) -> bool) -> Option<&'a String> {
    // Before git is read a conversation has no branch: until then, the same folder is the same app.
    owners.iter().find(|((folder, branch), _)| *folder == place.0 && (*branch == place.1 || branch.is_empty() || place.1.is_empty())).map(|(_, id)| id).filter(|id| lives(id))
}
/// Whether the conversation in front may see the phones: nobody else has those of its copy.
pub fn allowed(room: &Room) -> bool {
    let me = room.chat.as_deref().unwrap_or("");
    owner(&room.parts.simulator.owners, &place(room, room.chat.as_deref()), |id| id.is_empty() || !room.parts.sides.marks.closed.contains_key(id) && room.desk.read(|s| s.chat(id).is_some())).is_none_or(|id| id == me)
}
fn claim(room: &mut Room, chat: Option<&str>) {
    let (at, id) = (place(room, chat), chat.unwrap_or("").to_owned());
    let s = &mut room.parts.simulator;
    // The one of before git was read is the same one.
    s.owners.retain(|(folder, branch), _| *folder != at.0 || !branch.is_empty() && !at.1.is_empty() && *branch != at.1);
    s.owners.insert(at, id);
}
/// Another conversation comes to the front: hide the native simulator surface until its conversation returns.
pub fn leave(room: &mut Room) {
    if room.side != Some(Side::Simulator) { return; }
    hide(room);
}
/// The new conversation has its id: what was of it still is.
pub fn born(room: &mut Room, id: &str) { for who in room.parts.simulator.owners.values_mut().filter(|w| w.is_empty()) { *who = id.to_owned(); } }
const BOTH: f32 = 660.0;
/// Narrower than this a phone is not of use: with no room for two of them, one is seen and the names over it go from one to the other.
const LEAST: f32 = 158.0;
fn other(which: Family) -> Family { match which { Family::Ios => Family::Droid, Family::Droid => Family::Ios } }
impl State {
    fn fits(&self) -> bool { self.wide < 1.0 || self.wide >= LEAST * 2.0 + 18.0 }
    /// Whether it is drawn now, and not only one of the two.
    pub fn drawn(&self, which: Family) -> bool { self.shows(which) && (self.fits() || !self.both() || self.family() == which) }
    fn project(&self, which: Family) -> bool { match which { #[cfg(target_os = "macos")] Family::Ios => self.ios.project.is_some(), #[cfg(not(target_os = "macos"))] Family::Ios => false, Family::Droid => self.droid.project.is_some() } }
    fn runs(&self, which: Family) -> bool {
        self.project(which) && match which {
            #[cfg(target_os = "macos")]
            Family::Ios => self.ios.link.is_some() && self.ios.device().is_some() && self.ios.work.is_none(),
            #[cfg(not(target_os = "macos"))]
            Family::Ios => false,
            Family::Droid => self.droid.device().is_some() && !self.droid.shut() && self.droid.work.is_none() && !self.droid.waits,
        }
    }
    /// Whether any phone of Bruh's panel is on or on its way.
    fn awake(&self) -> bool {
        #[cfg(target_os = "macos")]
        if self.ios.on() || self.ios.work.is_some() { return true; }
        self.wanted > 0 || self.droid.on() || self.droid.work.is_some()
    }
    fn also(&self) -> bool { self.also && self.both() && self.project(other(self.family())) }
}
/// Builds the project of the chat and opens it in the phone chosen, and in the other one when that was asked.
fn run(room: &mut Room, cx: &mut Context<Room>) {
    let s = &room.parts.simulator;
    let which = s.family();
    let to: Vec<Family> = [Some(which), s.also().then(|| other(which))].into_iter().flatten().filter(|w| s.runs(*w)).collect();
    for which in to { match which { #[cfg(target_os = "macos")] Family::Ios => work::run(room, cx), #[cfg(not(target_os = "macos"))] Family::Ios => {} Family::Droid => droid::run(room, cx) } }
}
/// Whether the project opens in the two. They are seen together to follow both.
fn join(room: &mut Room, on: bool, cx: &mut Context<Room>) {
    room.parts.simulator.also = on;
    if on { pair(room, true, cx); }
    keep(room);
    cx.notify();
}

/// Once, with the window just made.
pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    hands::start(cx);
    let (seen, chosen) = (room.body.prefs.text("simulatorShows"), room.body.prefs.text("simulatorAndroid"));
    let s = &mut room.parts.simulator;
    (s.alone, s.both) = (Some(if seen.starts_with("android") { Family::Droid } else { Family::Ios }), seen.contains(" both"));
    s.also = seen.ends_with("also");
    s.droid.chosen = Some(chosen).filter(|c| !c.is_empty());
    #[cfg(target_os = "macos")]
    ios::start(room, window, cx);
    cx.on_app_quit(|room, _| { droid::close(room); async {} }).detach();
    cx.observe_window_visibility(window, |room, _, window, cx| sight(room, window.is_visible(), cx)).detach();
}
/// Behind other windows nobody sees the phone. It goes on, with its app open, and only its pictures stop; a glance at another window is
/// not enough for that, and on coming back the last one is there until the next arrives.
fn sight(room: &mut Room, seen: bool, cx: &mut Context<Room>) {
    if crate::notch::scripted() { return; }
    if seen {
        room.parts.simulator.sight = None;
        if std::mem::take(&mut room.parts.simulator.resting) { droid::rest(room, false, cx); }
        return;
    }
    room.parts.simulator.sight = Some(cx.spawn(async move |room, cx| {
        cx.background_executor().timer(std::time::Duration::from_secs(5)).await;
        let _ = room.update(cx, |room, cx| { room.parts.simulator.resting = true; droid::rest(room, true, cx); });
    }));
}
pub fn changed(room: &mut Room, _: &mut Window, cx: &mut Context<Room>) { asked::watch(room, cx); }
/// Nothing goes over the window.
pub fn over(room: &mut Room, _: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let here = room.side == Some(Side::Simulator);
    // While it is in sight it is of who is in front, also once a new conversation has its id. Closed with no phone on, it is of nobody.
    if here { let chat = room.chat.clone(); claim(room, chat.as_deref()); }
    else if !room.parts.simulator.owners.is_empty() && !room.parts.simulator.awake() { let me = room.chat.clone().unwrap_or_default(); room.parts.simulator.owners.retain(|_, id| *id != me); }
    let folder = here.then(|| room.of(|c| c.copy.as_ref().map(|c| c.path.clone()).or_else(|| c.project.clone())).flatten().or_else(|| room.chat.is_none().then(|| room.new.folder()).flatten()).map(PathBuf::from)).flatten();
    early::follow(room, cx);
    if !here { room.parts.simulator.point = None; }
    #[cfg(target_os = "macos")]
    ios::over(room, folder.clone(), cx);
    droid::over(room, here, folder, cx);
    None
}
pub fn hide(_room: &mut Room) { #[cfg(target_os = "macos")] ios::hide(_room); }
/// Shows the panel; each phone that is in it looks for its tools when it is drawn.
pub fn show(room: &mut Room, cx: &mut Context<Room>) { room.side = Some(Side::Simulator); cx.notify(); }
/// The same for the conversation that asked: when it is not the one in front, the phone starts out of sight and is there on coming back.
/// An agent turned a phone on: its tab is offered to that conversation and the panel stays as the user left it.
fn claim_for(room: &mut Room, chat: &str, cx: &mut Context<Room>) {
    if !chat.is_empty() && room.desk.read(|s| s.chat(chat).is_some()) { claim(room, Some(chat)); }
    cx.notify();
}
impl Room { pub fn open_simulator(&mut self, cx: &mut Context<Self>) { show(self, cx) } }

fn keep(room: &Room) {
    let s = &room.parts.simulator;
    room.body.prefs.set("simulatorShows", format!("{}{}", if s.family() == Family::Droid { "android" } else { "ios" }, match (s.both, s.also) { (true, true) => " both also", (true, _) => " both", _ => "" }));
}
/// The phone of this family is the one chosen. With both in sight they stay.
fn turn_to(room: &mut Room, which: Family) { room.parts.simulator.alone = Some(which); keep(room); }
/// The two side by side, or only the one before. The panel makes room for two and gives it back.
pub fn pair(room: &mut Room, on: bool, cx: &mut Context<Room>) {
    if room.parts.simulator.both == on { return; }
    room.parts.simulator.both = on;
    if !on { room.parts.simulator.also = false; }
    let kind = sides::kind(Side::Simulator);
    let now = room.parts.sides.marks.widths.get(kind).copied();
    if on && now.unwrap_or_else(|| sides::usual(Side::Simulator)) < BOTH {
        room.parts.simulator.narrow = Some(now);
        room.parts.sides.marks.widths.insert(kind.into(), BOTH);
    } else if !on { if let Some(before) = room.parts.simulator.narrow.take() { match before { Some(w) => { room.parts.sides.marks.widths.insert(kind.into(), w); } None => { room.parts.sides.marks.widths.remove(kind); } } } }
    room.parts.sides.keep();
    keep(room);
    cx.notify();
}

/// Puppet: `simulator show` opens the panel, `simulator both|ios|android` chooses what is in it, `simulator android …` goes to that phone and
/// the rest is told to the one of iOS.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "simulator" { return false; }
    let (word, more) = rest.split_once(' ').unwrap_or((rest, ""));
    match word {
        "show" => show(room, cx),
        // `simulator ask {"system": "android"}`: what an agent gets when it asks for a phone.
        "ask" => { let input = serde_json::from_str(more).unwrap_or_default(); cx.spawn(async move |this, cx| eprintln!("teléfono: {:?}", answer(&this, cx, "", &input).await)).detach(); }
        "point" => point::order(room, more, window, cx),
        // `simulator hand phone_tap {"ref": "e2"}`: what a model gets when it uses the phone.
        "hand" => { let (tool, input) = more.split_once(' ').unwrap_or((more, "{}")); let (tool, input) = (tool.to_owned(), serde_json::from_str(input).unwrap_or_default()); std::thread::spawn(move || { let since = std::time::Instant::now(); let said = ask("", &tool, &input).map(|all| all.into_iter().map(|p| match p { bruh_core::door::Part::Text(t) => t, bruh_core::door::Part::Jpeg(b) => format!("(imagen, {} KB)", b.len() / 1365), _ => String::new() }).collect::<Vec<_>>().join("\n")); eprintln!("mano {tool} en {:.1} s: {}", since.elapsed().as_secs_f32(), said.unwrap_or_else(|e| format!("ERROR {e}"))); }); }
        "make" => match room.parts.simulator.family() { Family::Droid => droid::make(room, cx), #[cfg(target_os = "macos")] Family::Ios => work::make(room, cx), #[cfg(not(target_os = "macos"))] Family::Ios => {} },
        "both" => pair(room, more != "no", cx),
        "also" => join(room, more != "no", cx),
        "run" => run(room, cx),
        "wide" => { room.parts.sides.marks.widths.insert(sides::kind(Side::Simulator).into(), more.parse().unwrap_or(400.0)); }
        "ios" => turn_to(room, Family::Ios),
        "android" if more.is_empty() => turn_to(room, Family::Droid),
        "android" => droid::order(room, more, window, cx),
        #[cfg(target_os = "macos")]
        _ => ios::order(room, word, more, window),
        #[cfg(windows)]
        _ => {}
    }
    cx.notify();
    true
}

#[cfg(test)]
mod tests {
    use super::{Place, owner};
    use std::collections::HashMap;
    #[test]
    fn the_phones_are_of_one_conversation_unless_the_copy_or_the_branch_is_another() {
        let at = |folder: &str, branch: &str| -> Place { (folder.into(), branch.into()) };
        let owners = HashMap::from([(at("/app", "main"), "a".to_owned())]);
        let who = |place: Place| owner(&owners, &place, |_| true).cloned();
        assert_eq!((who(at("/app", "main")), who(at("/app", ""))), (Some("a".into()), Some("a".into())));
        // A worktree is another folder, and a new branch another app.
        assert_eq!((who(at("/copias/app-1", "main")), who(at("/app", "otra"))), (None, None));
        // Erased or done, it leaves them free.
        assert_eq!(owner(&owners, &at("/app", "main"), |_| false), None);
    }
}
