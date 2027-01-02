//! The «Bandeja»: one page with what needs the user from their agents, mail, Slack, iMessage and WhatsApp. The sorting is in
//! `bruh_core::inbox`; here is what the window keeps of it, where each thing is read and what each button does.
mod bubble;
mod chat;
pub(crate) use chat::day_words;
mod compose;
mod detail;
mod heed;
pub mod letter;
#[cfg(feature = "puppet")]
mod demo;
mod motion;
pub mod note;
mod page;
mod paint;
mod pictures;
mod post;
mod rows;
mod sweep;
mod told;
mod wa;
mod watch;
pub use heed::pressed;
pub use wa::attend;
use crate::alive::Alive;

use crate::{hotkeys::{self, Act}, look::*, room::Room, stage::{self, Page}};
use bruh_core::{desk::Status as Work, hand::Hand, inbox::{self as core, Deed, Item, Kind, Marks, Source, Tab, local, remote::Reply}, model::now};
use bruh_system::daily::{self, Answer, Daily};
use futures::{StreamExt, channel::mpsc};
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, TextareaState};
use motion::{Move, Motion};
use std::{collections::{BTreeMap, BTreeSet, HashMap, HashSet}, path::PathBuf, sync::Arc, time::{Duration, Instant}};

/// What is going on with a source.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Reading { #[default] Never, Loading, Read, NeedsAccess, Missing, NotConnected, Failed(String) }

/// The words of the last deed, with the way back: what it changed, the last first, and the rows that left. `failed`, that not all of
/// it could be done.
pub struct Toast { pub words: String, pub undo: Option<(Vec<core::Before>, Vec<String>)>, pub failed: bool, pub shown: Motion, pub number: u64 }

/// What is being asked about some, and what came back.
pub struct Ask { pub ids: Vec<String>, pub field: Entity<TextareaState>, pub busy: bool, pub answer: Option<Result<Reply, String>>, hand: Arc<Hand>, pub open: Motion, _typed: Subscription }

/// One thing or one kind, each with its card.
pub struct Detail {
    pub kind: Option<Kind>, pub ids: Vec<String>, pub turn: Motion,
    pub drafts: HashMap<String, (Entity<TextareaState>, Subscription)>,
    /// What went wrong with one, and the ones being written, each with the hand that cancels it.
    pub errors: HashMap<String, String>, pub writing: HashMap<String, Arc<Hand>>,
    /// «Enviar 3» asks once more before it goes.
    pub sure: bool,
    /// Opened by itself because there was room beside the list: without that room it gives the page back.
    pub auto: bool,
}

#[derive(Default)]
pub struct State {
    pub marks: Marks, loaded: bool, file: PathBuf,
    /// What each source brought the last time.
    pub found: BTreeMap<Source, Vec<Item>>,
    pub reading: BTreeMap<Source, Reading>,
    reads: HashMap<Source, Arc<Hand>>,
    /// When mail and Slack were last read.
    pub when: HashMap<Source, Instant>,
    /// Made up data for the photos: nothing is read.
    pub fake: bool,
    pub tab: Tab, pub only: Option<Source>,
    pub open: BTreeSet<Kind>, pub folds: HashMap<Kind, Motion>,
    pub checked: BTreeSet<String>,
    /// The rows that are leaving or coming back.
    pub moves: HashMap<String, Move>,
    pub toast: Option<Toast>, toasts: u64,
    /// The arrow that sends, as in the chat.
    pub send: crate::typing::send::Send,
    pub ask: Option<Ask>,
    pub detail: Option<Detail>,
    /// «Limpiar», from what it would take away to how it went.
    pub sweep: Option<sweep::Sweep>,
    /// The mails whole, and the page of the one in sight.
    pub mails: letter::Mails,
    pub choosing: Option<Motion>,
    pub sending: HashSet<String>,
    /// What is on its way by Messages.
    pub post: post::Post,
    /// The notices of what comes, and whether the names of the contacts are still to be allowed.
    pub heed: heed::Heed, pub nameless: bool,
    /// Sent from here since the window opened: its card says so instead of offering to send again.
    pub sent: HashSet<String>,
    /// Of those, the ones WhatsApp did not say it has.
    pub unsure: HashSet<String>,
    /// Until something newer than what was answered comes to that conversation.
    pub sent_at: HashMap<String, f64>,
    /// The fields Bruh is writing in, by item, and «Preguntar»'s; and whether their frames are being asked for.
    pub alive: HashMap<String, Alive>, beating: bool,
    /// The conversation open message by message, and when each database of chats was last seen written.
    pub chat: Option<chat::Open>,
    stamps: HashMap<Source, watch::Stamp>, eyes: watch::Eyes,
    /// Written again while they were being read: they are read once more.
    again: HashSet<Source>,
    /// The line of Bruh's to WhatsApp.
    pub wa: wa::Wa,
    /// Made up databases of a script, read in place of those of the Mac.
    pub dbs: HashMap<Source, PathBuf>,
    pub focus: Option<FocusHandle>,
    pub view: page::Kept,
    pub clock: motion::Clock,
    /// Where a script held the clock.
    #[cfg(feature = "puppet")]
    pub held: Option<Instant>,
}

/// Once, with the window just made.
pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let focus = cx.focus_handle();
    let s = &mut room.parts.inbox;
    s.focus = Some(focus);
    s.file = room.desk.home.join("bandeja.json");
    s.marks = Marks::read(&s.file);
    s.loaded = true;
    // Before the first read: it says which messages of WhatsApp are read.
    wa::start(room, window, cx);
    read_local(room, cx);
    #[cfg(feature = "puppet")]
    demo::unseen(cx);
    watch::start(cx);
    // Its clock: the databases of the Mac when they were written, and mail and Slack as often as the user chose. At rest it asks for nothing.
    cx.spawn(async move |this, cx| loop {
        cx.background_executor().timer(Duration::from_secs(60)).await;
        let alive = this.update(cx, |room, cx| {
            watch::check(room, cx);
            // A code that has just expired goes to its place without anything else happening.
            let time = now();
            if room.parts.inbox.found.values().flatten().any(|i| i.ends > 0.0 && i.ends <= time && i.ends > time - 65.0) { cx.notify(); }
            let every = u64::from(room.parts.inbox.marks.every) * 60;
            if every == 0 { return; }
            for source in [Source::Mail, Source::Slack] {
                let s = &room.parts.inbox;
                if s.marks.shows(source) && s.when.get(&source).is_none_or(|at| at.elapsed().as_secs() + 30 >= every) { fetch(room, source, cx); }
            }
        });
        if alive.is_err() { return; }
    }).detach();
}

fn keep(s: &State, cx: &App) {
    if !s.loaded || s.fake { return; }
    let (marks, file) = (s.marks.clone(), s.file.clone());
    cx.background_executor().spawn(async move { let _ = marks.keep(&file); }).detach();
}

/// Where the database of a source is. A script reads only the one it is given, never the ones of this computer.
fn database(source: Source) -> Option<PathBuf> {
    if cfg!(feature = "puppet") { return std::env::var_os(format!("BRUH_INBOX_{}", source.key().to_uppercase())).map(PathBuf::from); }
    local::database(source)
}

/// The app as Finder shows it, to be chosen in the list of System Settings.
fn bundle() -> Option<PathBuf> {
    let me = std::env::current_exe().ok()?;
    Some(me.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map_or(me.clone(), PathBuf::from))
}
/// The pane where the user gives the access, by hand. System Settings already open on another page keeps it and stays behind unless
/// it is asked by name, so the system's own `open` does it, which also brings it to the front.
fn open_access(cx: &mut App) { settings("x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_AllFiles", cx) }
fn settings(pane: &'static str, cx: &mut App) {
    cx.background_executor().spawn(async move { let _ = std::process::Command::new("/usr/bin/open").args(["-b", "com.apple.systempreferences", pane]).status(); }).detach();
}

/// Reads iMessage and WhatsApp again, away from the window. It says something only if something changed.
pub fn read_local(room: &mut Room, cx: &mut Context<Room>) {
    for source in [Source::IMessage, Source::WhatsApp] { read_one(room, source, cx); }
}
fn read_one(room: &mut Room, source: Source, cx: &mut Context<Room>) {
        if room.parts.inbox.fake || !room.parts.inbox.marks.shows(source) { return; }
        if room.parts.inbox.reading.get(&source) == Some(&Reading::Loading) { room.parts.inbox.again.insert(source); return; }
        let Some(path) = database(source) else {
            // Without its Mac app there is only Bruh's line.
            if source == Source::WhatsApp && wa::offered(room) { room.parts.inbox.reading.insert(source, Reading::Missing); cx.notify(); }
            return;
        };
        let (direct, kept, left) = (source == Source::WhatsApp && local::lined(), room.parts.inbox.wa.kept(), room.parts.inbox.post.left());
        let written = path.clone();
        let before = room.parts.inbox.reading.insert(source, Reading::Loading).unwrap_or_default();
        cx.spawn(async move |this, cx| {
            let (nameless, read) = cx.background_executor().spawn(async move { (heed::names(), local::read(source, &path, now())) }).await;
            let _ = this.update(cx, |room, cx| {
                let s = &mut room.parts.inbox;
                if !s.marks.shows(source) || s.fake { return; }
                let asks = std::mem::replace(&mut s.nameless, nameless) != nameless;
                let (items, state) = match read {
                    Ok(mut items) => {
                        if direct { for item in &mut items { item.direct = true; } s.wa.settle(&mut items, &kept); }
                        if source == Source::IMessage { s.post.settle(&mut items, &left); }
                        s.marks.place(&mut items, now());
                        (items, Reading::Read)
                    }
                    // Just linked: nothing has come yet.
                    Err(local::Trouble::Missing) if direct => (vec![], Reading::Read),
                    Err(local::Trouble::Access) => (vec![], Reading::NeedsAccess),
                    Err(local::Trouble::Missing) => (vec![], Reading::Missing),
                    Err(local::Trouble::Failed(why)) => (vec![], Reading::Failed(why)),
                };
                let changed = asks || state != before || s.found.get(&source) != Some(&items);
                s.found.insert(source, items);
                s.reading.insert(source, state);
                if changed { heed::told(room, source, cx); reading_now(room, cx); cx.notify(); }
                // From the first time it can be read, it is known the moment it is written.
                if room.parts.inbox.reading.get(&source) == Some(&Reading::Read) { watch::follow(room, source, &written, cx); }
                if room.parts.inbox.again.remove(&source) { read_one(room, source, cx); }
            });
        }).detach();
}

/// Reads mail or Slack through its connector. It spends the user's plan.
pub fn fetch(room: &mut Room, source: Source, cx: &mut Context<Room>) {
    let s = &mut room.parts.inbox;
    if s.fake || !s.marks.shows(source) || s.reading.get(&source) == Some(&Reading::Loading) { return; }
    if room.desk.inbox_connector(source).is_none() { s.reading.insert(source, Reading::NotConnected); return cx.notify(); }
    let hand = Arc::new(Hand::default());
    s.reads.insert(source, hand.clone());
    s.reading.insert(source, Reading::Loading);
    s.when.insert(source, Instant::now());
    let desk = room.desk.clone();
    cx.spawn(async move |this, cx| {
        let read = cx.background_executor().spawn(async move { desk.inbox_fetch(source, &hand) }).await;
        let _ = this.update(cx, |room, cx| {
            let s = &mut room.parts.inbox;
            s.reads.remove(&source);
            if !s.marks.shows(source) { return; }
            match read {
                Ok(mut items) => {
                    // With what the user did before: whom they spared and what they opened here.
                    s.marks.place(&mut items, now());
                    s.found.insert(source, items);
                    s.reading.insert(source, Reading::Read);
                }
                // What was read before stays in sight.
                Err(why) => { s.reading.insert(source, Reading::Failed(why)); }
            }
            cx.notify();
        });
    }).detach();
    cx.notify();
}

/// «Actualizar»: everything that is on.
pub fn refresh(room: &mut Room, cx: &mut Context<Room>) {
    read_local(room, cx);
    for source in [Source::Mail, Source::Slack] { fetch(room, source, cx); }
}

/// Turns a source on or off. Turning on mail or Slack reads nothing yet: that is what «Actualizar» is for, since it costs.
pub fn turn(room: &mut Room, source: Source, on: bool, cx: &mut Context<Room>) {
    let s = &mut room.parts.inbox;
    if on { s.marks.on.insert(source); } else {
        s.marks.on.remove(&source);
        if let Some(hand) = s.reads.remove(&source) { hand.stop(); }
        s.found.remove(&source);
        s.reading.remove(&source);
        s.heed.forget(source);
        s.eyes.shut(source);
        if s.only == Some(source) { s.only = None; }
        if source == Source::Mail { letter::forget(room, cx); }
    }
    keep(&room.parts.inbox, cx);
    if source == Source::WhatsApp { wa::turned(room, on, cx); }
    if on && source.local() { read_local(room, cx); }
    if on && source.remote() && room.desk.inbox_connector(source).is_none() { room.parts.inbox.reading.insert(source, Reading::NotConnected); }
    cx.notify();
}
/// «Ahora no» to linking WhatsApp.
pub fn quiet(room: &mut Room, cx: &mut Context<Room>) { room.parts.inbox.marks.quiet = true; keep(&room.parts.inbox, cx); cx.notify(); }
pub fn every(room: &mut Room, minutes: u32, cx: &mut Context<Room>) { room.parts.inbox.marks.every = minutes; keep(&room.parts.inbox, cx); cx.notify(); }

/// The conversations of Bruh that wait, that ended unseen and that are at work, and the agents that ask for something.
fn agents(room: &Room) -> Vec<Item> {
    if room.parts.inbox.fake { return vec![]; }
    let fake = &room.parts.sides.fake;
    room.desk.read(|s| {
        let mut all: Vec<Item> = s.talks().filter_map(|c| {
            let status = fake.get(&c.id).cloned().unwrap_or_else(|| s.status_of(c));
            let asked = s.approvals.iter().find(|a| a.chat == c.id);
            let last = || c.items.iter().rev().find(|i| !i.mine && !i.text.trim().is_empty()).map(|i| i.text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(240).collect::<String>()).unwrap_or_default();
            let title = if c.title.is_empty() { t!("Conversación").to_owned() } else { c.title.clone() };
            // A question is read by itself; anything else is named by its conversation.
            let (subject, detail, weight, running) = match status {
                Work::Waiting => asked.map_or_else(|| (title.clone(), t!("Te espera").to_owned(), 3, false), |a| (a.title.clone(), if a.detail.is_empty() { a.reason.clone() } else { a.detail.lines().next().unwrap_or("").to_owned() }, 3, false)),
                Work::Working => (title.clone(), s.live.get(&c.id).and_then(|l| l.steps.last().map(|st| if st.title.is_empty() { bruh_lang::tr(st.doing()).to_owned() } else { crate::speech::shown(&st.title) })).unwrap_or_default(), 1, true),
                Work::Failed => (title.clone(), tf!("Se detuvo. {last}", last = last()).trim().to_owned(), 3, false),
                _ if c.news => (title.clone(), last(), 2, false),
                _ => return None,
            };
            let client = c.items.iter().rev().find_map(|i| i.client).unwrap_or(c.engine.client);
            // Who: the agent that answered, else the folder it works in, else the model.
            let who = c.items.iter().rev().find(|i| !i.mine && !i.agent.is_empty()).map(|i| i.agent.clone())
                .or_else(|| c.project.as_deref().and_then(|p| std::path::Path::new(p).file_name()).map(|n| n.to_string_lossy().into_owned()))
                .unwrap_or_else(|| client.brand().to_owned());
            Some(Item { id: format!("chat:{}", c.id), source: Source::Agents, who, address: c.id.clone(), thread: client.command().into(), subject, detail, body: last(), date: c.updated, read: !c.news && weight < 3, weight, running, group: running.then_some(Kind::Working), ..Item::default() })
        }).collect();
        // The agents of the user ask in their own name.
        all.extend(s.approvals.iter().filter_map(|a| {
            let agent = a.chat.strip_prefix(bruh_core::crew::ASKS)?;
            let m = s.crew.member(agent)?;
            Some(Item { id: format!("agent:{}", a.id), source: Source::Agents, who: m.profile.name.clone(), thread: m.profile.client.command().into(), subject: a.title.clone(), detail: a.reason.clone(), body: a.detail.clone(), date: now(), weight: 3, ..Item::default() })
        }));
        all
    })
}
/// All there is from every source that is on, the agents first.
pub fn all(room: &Room) -> Vec<Item> {
    let s = &room.parts.inbox;
    let mut all = agents(room);
    all.extend(s.found.iter().filter(|(source, _)| s.fake || s.marks.shows(**source)).flat_map(|(_, items)| items.iter().cloned()));
    all
}
/// What can really be cleaned now where it lives. A script pretends it can, to show the same places, and touches none.
pub fn capabilities(room: &Room) -> core::sweep::Capabilities {
    let fake = room.parts.inbox.fake;
    core::sweep::Capabilities { mail_real: fake || room.desk.inbox_mail_real(), whatsapp_direct: fake || wa::linked(room) }
}
/// Each to its group again, after the user changed what is thought of who sends it.
fn re_place(room: &mut Room) {
    let (time, State { marks, found, .. }) = (now(), &mut room.parts.inbox);
    for items in found.values_mut() { marks.place(items, time); }
}
/// How many are not read yet, and the agents that wait. What calls for nobody is not counted.
pub fn waiting(room: &Room) -> usize {
    let (s, time) = (&room.parts.inbox, now());
    // Asked on every frame of every page: nothing is copied to count it.
    let found_count = s
        .found
        .iter()
        .filter(|(source, _)| s.fake || s.marks.shows(**source))
        .flat_map(|(_, items)| items)
        .filter(|i| {
            !i.past
                && !i.quiet(time)
                && s.marks.unread(i, time)
                && (s.marks.tab(i, time) == Tab::Needs
                    || s.moves.get(&i.id).is_some_and(|m| m.still_there(&s.clock) && m.from == Tab::Needs))
        })
        .count();
    if s.fake { return found_count; }
    let fake = &room.parts.sides.fake;
    let agent_count = room.desk.read(|desk| {
        let mut count = 0usize;
        let counts = |id: &str, sender: &str, date: f64, read: bool| -> bool {
            let unread = s.marks.later.get(id).is_some_and(|&u| u <= time)
                || (!read && s.marks.read.get(id).is_none_or(|&at| at < date));
            if !unread { return false; }
            let closed = s.marks.muted.contains_key(sender)
                || s.marks.done.get(id).is_some_and(|&at| at >= date)
                || s.marks.later.get(id).is_some_and(|&u| u > time);
            !closed || s.moves.get(id).is_some_and(|m| m.still_there(&s.clock) && m.from == Tab::Needs)
        };
        for c in desk.talks() {
            let status = fake.get(&c.id).cloned().unwrap_or_else(|| desk.status_of(c));
            let weight = match status {
                Work::Waiting | Work::Failed => 3u8,
                Work::Working => continue,
                _ if c.news => 2u8,
                _ => continue,
            };
            let id = format!("chat:{}", c.id);
            let sender = format!("agents:{}", c.id).to_lowercase();
            let read = !c.news && weight < 3;
            if counts(&id, &sender, c.updated, read) { count += 1; }
        }
        for a in &desk.approvals {
            let Some(agent) = a.chat.strip_prefix(bruh_core::crew::ASKS) else { continue };
            let Some(m) = desk.crew.member(agent) else { continue };
            let id = format!("agent:{}", a.id);
            let sender = format!("agents:{}", m.profile.name).to_lowercase();
            if counts(&id, &sender, time, false) { count += 1; }
        }
        count
    });
    found_count + agent_count
}
/// Whether it has a place in the list: what waits for nothing only with its source chosen, or where it was closed by hand.
pub fn listed(s: &State, item: &Item, time: f64) -> bool { item.listed(s.only) || s.marks.tab(item, time) != Tab::Needs }

/// What the user opened is read, without anything to press. In an agent's conversation, its news too.
pub fn opened(room: &mut Room, ids: &[String], cx: &mut Context<Room>) {
    if ids.is_empty() { return; }
    let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut items: Vec<Item> = Vec::with_capacity(ids.len());
    {
        let s = &room.parts.inbox;
        for (source, list) in &s.found {
            if !(s.fake || s.marks.shows(*source)) { continue; }
            for item in list {
                if wanted.contains(item.id.as_str()) { items.push(item.clone()); }
            }
        }
    }
    let need_desk = !room.parts.inbox.fake && ids.iter().any(|id| id.starts_with("chat:") || id.starts_with("agent:"));
    if need_desk {
        let time = now();
        let fake = &room.parts.sides.fake;
        room.desk.read(|desk| {
            for id in ids {
                if let Some(chat_id) = id.strip_prefix("chat:") {
                    let Some(c) = desk.chat(chat_id).filter(|c| c.aside.is_none() && !c.items.is_empty()) else { continue };
                    let status = fake.get(&c.id).cloned().unwrap_or_else(|| desk.status_of(c));
                    let (weight, running) = match status {
                        Work::Waiting | Work::Failed => (3u8, false),
                        Work::Working => (1u8, true),
                        _ if c.news => (2u8, false),
                        _ => continue,
                    };
                    items.push(Item { id: id.clone(), source: Source::Agents, address: c.id.clone(), date: c.updated, read: !c.news && weight < 3, weight, running, ..Item::default() });
                } else if let Some(app_id) = id.strip_prefix("agent:") {
                    let Some(a) = desk.approvals.iter().find(|a| a.id == app_id) else { continue };
                    let Some(agent) = a.chat.strip_prefix(bruh_core::crew::ASKS) else { continue };
                    let Some(m) = desk.crew.member(agent) else { continue };
                    items.push(Item { id: id.clone(), source: Source::Agents, who: m.profile.name.clone(), date: time, weight: 3, ..Item::default() });
                }
            }
        });
    }
    if room.parts.inbox.marks.open(&items, now()) { keep(&room.parts.inbox, cx); cx.notify(); }
    heed::seen(room, ids, cx);
}
/// What comes to the conversation being read is read as it comes, while the user is in the window.
fn reading_now(room: &mut Room, cx: &mut Context<Room>) {
    if room.parts.stage.page != Page::Inbox || cx.active_window().is_none() { return; }
    let Some(ids) = room.parts.inbox.detail.as_ref().filter(|d| !d.auto && d.kind.is_none() && d.ids.len() == 1).map(|d| d.ids.clone()) else { return };
    opened(room, &ids, cx);
}

/// Done, later, mute, reopen or «it is not junk»: only inside Bruh. The rows leave one after another and a word offers the way back.
pub fn deed(room: &mut Room, ids: &[String], what: Deed, cx: &mut Context<Room>) {
    let items: Vec<Item> = { let all = all(room); ids.iter().filter_map(|id| all.iter().find(|i| &i.id == id).cloned()).collect() };
    if items.is_empty() { return; }
    let time = now();
    let s = &mut room.parts.inbox;
    let from: HashMap<String, Tab> = items.iter().map(|i| (i.id.clone(), s.marks.tab(i, time))).collect();
    let before = s.marks.apply(&items, what, time);
    // Muting a sender takes all they sent, not only what was chosen.
    let gone: Vec<(String, Tab)> = if what == Deed::Mute {
        let muted: HashSet<String> = items.iter().map(Item::sender).collect();
        let all = self::all(room);
        all.iter().filter(|i| muted.contains(&i.sender())).map(|i| (i.id.clone(), from.get(&i.id).copied().unwrap_or(Tab::Needs))).collect()
    } else { items.iter().map(|i| (i.id.clone(), from[&i.id])).collect() };
    if what == Deed::Done { for item in items.iter().filter(|i| i.source == Source::Agents) { room.desk.seen(&item.address); } }
    // Spared, they stay in the tab and only change their place in it.
    if what == Deed::Spare {
        re_place(room);
        // Read together with its kind, it leaves there: «Basura» would still be said over what no longer is.
        let State { detail, found, checked, .. } = &mut room.parts.inbox;
        for id in ids { checked.remove(id); }
        if let Some(d) = detail.as_mut().filter(|d| d.kind.is_some()) { d.ids.retain(|id| !ids.contains(id) || found.values().flatten().any(|i| &i.id == id && i.group == d.kind)); }
        let words = if items.len() == 1 { t!("Ya no es basura").into() } else { tf!("{n} ya no son basura", n = items.len()) };
        say(room, words, Some((vec![before], vec![])), cx);
        keep(&room.parts.inbox, cx);
        return cx.notify();
    }
    let still = cx.reduce_motion();
    let s = &mut room.parts.inbox;
    let count = gone.len();
    s.leave(&gone, still);
    for (id, _) in &gone { s.checked.remove(id); }
    let words = match (what, count) {
        (Deed::Done, 1) => t!("Archivado").into(), (Deed::Done, n) => tf!("{n} archivados", n = n),
        (Deed::Later, 1) => t!("Vuelve mañana").into(), (Deed::Later, n) => tf!("{n} vuelven mañana", n = n),
        (Deed::Mute, _) if items.iter().map(Item::sender).collect::<HashSet<_>>().len() == 1 => tf!("{who} silenciado", who = items[0].who),
        (Deed::Mute, n) => tf!("{n} silenciados", n = n),
        (Deed::Reopen, 1) => t!("De vuelta").into(), (Deed::Reopen, n) => tf!("{n} de vuelta", n = n),
        // Said above.
        (Deed::Spare, _) => String::new(),
    };
    say(room, words, Some((vec![before], gone.into_iter().map(|g| g.0).collect())), cx);
    keep(&room.parts.inbox, cx);
    cx.notify();
}

impl State {
    /// One of its cards is over the page: a mail, which is a view of the system and goes over all that is drawn, waits out of sight.
    fn sheeted(&self) -> bool { self.sweep.as_ref().is_some_and(|w| w.seen(&self.clock)) || self.wa.seen(&self.clock) }
    fn sheet_moves(&self) -> bool { self.sweep.as_ref().is_some_and(|w| w.moving(&self.clock)) || self.wa.moving(&self.clock) }
    fn leave(&mut self, gone: &[(String, Tab)], still: bool) {
        if still { return; }
        let (start, count) = (self.clock.now(), gone.len());
        for (n, (id, from)) in gone.iter().enumerate() { self.moves.insert(id.clone(), Move::leave(start, n, count, *from)); }
    }
}

/// A word at the foot, which goes away by itself.
pub fn say(room: &mut Room, words: String, undo: Option<(Vec<core::Before>, Vec<String>)>, cx: &mut Context<Room>) { tell(room, words, undo, false, cx) }
fn tell(room: &mut Room, words: String, undo: Option<(Vec<core::Before>, Vec<String>)>, failed: bool, cx: &mut Context<Room>) {
    let still = cx.reduce_motion();
    let s = &mut room.parts.inbox;
    s.toasts += 1;
    let (number, now) = (s.toasts, s.clock.now());
    s.toast = Some(Toast { words, undo, failed, shown: Motion::new(now, 0.0, 1.0, if still { 0.0 } else { 220.0 }), number });
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(Duration::from_secs(7)).await;
        let _ = this.update(cx, |room, cx| {
            let s = &mut room.parts.inbox;
            // Held still for a photo, it stays.
            if s.clock.held() { return; }
            let now = s.clock.now();
            if let Some(toast) = s.toast.as_mut().filter(|t| t.number == number) { toast.shown = Motion::new(now, 1.0, 0.0, if cx.reduce_motion() { 0.0 } else { 160.0 }); cx.notify(); }
        });
    }).detach();
}

/// «Deshacer»: what left comes back from wherever it is.
pub fn undo(room: &mut Room, cx: &mut Context<Room>) {
    let still = cx.reduce_motion();
    let s = &mut room.parts.inbox;
    let Some((before, ids)) = s.toast.as_mut().and_then(|t| t.undo.take()) else { return };
    s.toast = None;
    room.body.chimes.play(bruh_system::chime::Chime::Undo);
    for before in before.iter().rev() { s.marks.undo(before); }
    for (n, id) in ids.iter().enumerate() {
        if still { s.moves.remove(id); continue; }
        let back = Move::back(s.moves.get(id), &s.clock, n, ids.len());
        s.moves.insert(id.clone(), back);
    }
    keep(s, cx);
    re_place(room);
    cx.notify();
}

pub fn fold(room: &mut Room, kind: Kind, cx: &mut Context<Room>) {
    let still = cx.reduce_motion();
    let s = &mut room.parts.inbox;
    let open = !kind.opened(&s.open);
    let from = s.folds.get(&kind).map_or(if open { 0.0 } else { 1.0 }, |m| m.value(&s.clock));
    let now = s.clock.now();
    // What is kept is what the user flipped from how it starts.
    if !s.open.remove(&kind) { s.open.insert(kind); }
    s.folds.insert(kind, if open { Motion::spring(now, from, 1.0, if still { 0.0 } else { 320.0 }) } else { Motion::new(now, from, 0.0, if still { 0.0 } else { 220.0 }).smooth() });
    cx.notify();
}
/// Chooses or lets go of some. With room beside the list, the chosen are read and acted on there.
pub fn check(room: &mut Room, ids: &[String], window: &mut Window, cx: &mut Context<Room>) {
    let s = &mut room.parts.inbox;
    if ids.iter().all(|id| s.checked.contains(id)) { for id in ids { s.checked.remove(id); } } else { s.checked.extend(ids.iter().cloned()); }
    if s.view.wide() {
        if let Some(ask) = s.ask.take() { ask.hand.stop(); }
        let chosen: Vec<String> = s.checked.iter().cloned().collect();
        match chosen.len() {
            0 => (s.detail, s.view.fresh) = (None, true),
            _ => detail::show(room, None, chosen, window, cx),
        }
    }
    cx.notify();
}
pub fn tab(room: &mut Room, tab: Tab, cx: &mut Context<Room>) {
    let s = &mut room.parts.inbox;
    if s.tab != tab { s.tab = tab; s.checked.clear(); s.ask = None; s.detail = None; s.view.fresh = true; s.moves.clear(); s.view.scroll.set_offset(point(px(0.0), px(0.0))); }
    cx.notify();
}
pub fn only(room: &mut Room, source: Option<Source>, cx: &mut Context<Room>) {
    let s = &mut room.parts.inbox;
    s.only = source;
    s.checked.clear();
    (s.detail, s.view.fresh) = (None, true);
    cx.notify();
}

/// «Preguntar»: Bruh's composer asks about them, where one is writing.
pub fn ask(room: &mut Room, ids: Vec<String>, window: &mut Window, cx: &mut Context<Room>) {
    if ids.is_empty() { return; }
    let words = if ids.len() == 1 { t!("¿Qué hago con esto?").to_owned() } else { tf!("¿Qué hago con estos {n}?", n = ids.len()) };
    let field = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 5).submit_on_enter(true).placeholder(words));
    let typed = cx.subscribe_in(&field, window, |room, _, event: &InputEvent, window, cx| match event {
        InputEvent::PressEnter { shift: false, .. } => wish(room, window, cx),
        // Writing there again while he looks puts the light out; the question goes on.
        InputEvent::Change => { hush(room, ASK, cx); cx.notify(); }
        _ => {}
    });
    field.update(cx, |f, cx| f.focus(window, cx));
    let (still, now) = (cx.reduce_motion(), room.parts.inbox.clock.now());
    room.parts.inbox.ask = Some(Ask { ids, field, busy: false, answer: None, hand: Arc::default(), open: Motion::spring(now, 0.0, 1.0, if still { 0.0 } else { 300.0 }), _typed: typed });
    cx.notify();
}
pub fn unask(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    room.parts.inbox.alive.remove(ASK);
    if let Some(ask) = room.parts.inbox.ask.take() { ask.hand.stop(); }
    if let Some(focus) = room.parts.inbox.focus.clone() { focus.focus(window, cx); }
    cx.notify();
}
/// With what their files say.
fn asked(desk: &Arc<bruh_core::desk::Desk>, items: &[Item], words: &str, hand: &Arc<Hand>) -> Result<Reply, String> {
    let told = told::read(items);
    let answer = desk.inbox_ask(items, words, &told, hand);
    told::sweep(&told);
    answer
}
/// What was asked goes to a model that has no tools: it only answers, with drafts if they were asked for.
fn wish(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let all = all(room);
    let Some(ask) = room.parts.inbox.ask.as_mut() else { return };
    let words = ask.field.read(cx).value().trim().to_owned();
    if words.is_empty() || ask.busy { return; }
    let items: Vec<Item> = ask.ids.iter().filter_map(|id| all.iter().find(|i| &i.id == id).cloned()).collect();
    ask.busy = true;
    ask.answer = None;
    awake(room, ASK, cx);
    let Some(ask) = room.parts.inbox.ask.as_ref() else { return };
    let (desk, hand, ids) = (room.desk.clone(), ask.hand.clone(), ask.ids.clone());
    let fake = room.parts.inbox.fake;
    cx.spawn_in(window, async move |this, cx| {
        let answer = if fake { Err(t!("Con datos de muestra no se pregunta a nadie.").into()) } else {
            let items = told::gather(&this, items, cx).await;
            cx.background_executor().spawn(async move { asked(&desk, &items, &words, &hand) }).await
        };
        let _ = this.update_in(cx, |room, window, cx| answered(room, &ids, answer, window, cx));
    }).detach();
    cx.notify();
}
fn answered(room: &mut Room, ids: &[String], answer: Result<Reply, String>, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.inbox.ask.as_ref().is_none_or(|a| a.ids != ids) { return; }
    settle(room, ASK, 0, answer.is_ok(), cx);
    let Some(ask) = room.parts.inbox.ask.as_mut() else { return };
    ask.busy = false;
    ask.answer = Some(answer);
    // Its words are read with the keyboard free for «Escape».
    if let Some(focus) = room.parts.inbox.focus.clone() { focus.focus(window, cx); }
    cx.notify();
}
/// The drafts of the answer go to their cards, to be read and corrected before anything is sent.
pub fn review(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some(ask) = room.parts.inbox.ask.take() else { return };
    let Some(Ok(reply)) = ask.answer else { return };
    let ids: Vec<String> = reply.drafts.iter().map(|d| d.0.clone()).collect();
    if ids.is_empty() { return; }
    if room.parts.inbox.detail.is_none() { detail::open(room, None, ids, window, cx); }
    for (id, text) in &reply.drafts {
        awake(room, id, cx);
        detail::draft(room, id, text, window, cx);
        settle(room, id, crate::alive::words(text).len(), true, cx);
    }
    cx.notify();
}
/// «Borrador»: one short answer prepared for this one, only because it was pressed.
pub fn prepare(room: &mut Room, id: &str, window: &mut Window, cx: &mut Context<Room>) {
    let Some(item) = all(room).into_iter().find(|i| i.id == id) else { return };
    let Some(d) = room.parts.inbox.detail.as_mut() else { return };
    if d.writing.contains_key(&item.id) { return; }
    let hand = Arc::new(Hand::default());
    d.writing.insert(item.id.clone(), hand.clone());
    d.errors.remove(&item.id);
    awake(room, &item.id, cx);
    let (desk, fake) = (room.desk.clone(), room.parts.inbox.fake);
    let mine = hand.clone();
    cx.spawn_in(window, async move |this, cx| {
        let id = item.id.clone();
        let answer = if fake { cx.background_executor().timer(Duration::from_millis(300)).await; Err(t!("Con datos de muestra no se pregunta a nadie.").to_owned()) }
            else {
                let items = told::gather(&this, vec![item], cx).await;
                cx.background_executor().spawn(async move { asked(&desk, &items, "Prepara una respuesta breve y natural a este mensaje.", &hand) }).await
            };
        let _ = this.update_in(cx, |room, window, cx| prepared(room, &id, &mine, answer, window, cx));
    }).detach();
    cx.notify();
}

/// What came of «Borrador»: put in its field, unless it was cancelled meanwhile.
fn prepared(room: &mut Room, id: &str, hand: &Arc<Hand>, answer: Result<Reply, String>, window: &mut Window, cx: &mut Context<Room>) {
    let Some(d) = room.parts.inbox.detail.as_mut() else { return };
    if d.writing.get(id).is_none_or(|h| !Arc::ptr_eq(h, hand)) { return; }
    d.writing.remove(id);
    let found = answer.and_then(|reply| reply.drafts.iter().find(|d| d.0 == id).map(|d| d.1.clone())
        .ok_or_else(|| if reply.text.is_empty() { t!("No preparó ningún borrador.").to_owned() } else { reply.text }));
    match found {
        Ok(text) => {
            detail::draft(room, id, &text, window, cx);
            settle(room, id, crate::alive::words(&text).len(), true, cx);
        }
        Err(why) => {
            d.errors.insert(id.to_owned(), why);
            settle(room, id, 0, false, cx);
        }
    }
    cx.notify();
}

/// The key of «Preguntar»'s field among those alive.
pub const ASK: &str = "preguntar";

/// Bruh begins to write in that field.
pub fn awake(room: &mut Room, key: &str, cx: &mut Context<Room>) {
    let still = cx.reduce_motion();
    room.parts.inbox.alive.insert(key.to_owned(), Alive::writing(still));
    beat(room, cx);
    cx.notify();
}
/// It has its words, `words` of them; or it failed, and the light just goes.
fn settle(room: &mut Room, key: &str, words: usize, well: bool, cx: &mut Context<Room>) {
    let Some(alive) = room.parts.inbox.alive.get_mut(key) else { return };
    let at = alive.age();
    if well { alive.arrived(words, at) } else { alive.stop(at) }
    beat(room, cx);
    cx.notify();
}
/// The user began to write there: what Bruh was preparing for it is dropped, and the light goes.
pub fn hush(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    if let Some(d) = room.parts.inbox.detail.as_mut() && let Some(hand) = d.writing.remove(id) { hand.stop(); }
    if let Some(alive) = room.parts.inbox.alive.get_mut(id) { let at = alive.age(); alive.stop(at); beat(room, cx); cx.notify(); }
}
/// Asks for frames while something is alive and in sight, and ends with it.
fn beat(room: &mut Room, cx: &mut Context<Room>) {
    if std::mem::replace(&mut room.parts.inbox.beating, true) { return; }
    cx.spawn(async move |this, cx| {
        let mut wait = crate::alive::pace(true);
        loop {
            cx.background_executor().timer(wait).await;
            let next = this.update(cx, |room, cx| {
                let had = room.parts.inbox.alive.len();
                let s = &mut room.parts.inbox;
                // What was left or closed while he was writing has nobody to light.
                let (detail, asking) = (&s.detail, s.ask.as_ref().is_some_and(|a| a.busy));
                s.alive.retain(|key, a| a.frame(a.age()).is_some()
                    && (!a.busy() || if key == ASK { asking } else { detail.as_ref().is_some_and(|d| d.writing.contains_key(key)) }));
                // With less motion nothing moves: there is nothing to ask for until it ends.
                let moving = s.alive.values().any(|a| a.frame(a.age()).is_some_and(|f| f.clock >= 0.0));
                let seen = room.parts.stage.in_sight() && room.parts.stage.page == Page::Inbox;
                if (moving && seen) || s.alive.len() != had { cx.notify(); }
                if !moving { s.beating = false; return None; }
                Some(if seen { crate::alive::pace(s.alive.values().any(|a| a.quick(a.age()))) } else { Duration::from_millis(400) })
            });
            match next { Ok(Some(next)) => wait = next, _ => return }
        }
    }).detach();
}

/// «Enviar», with the words in sight: pressing it there is the yes, and nothing else is asked. What a model wants to send does ask,
/// by its own way. iMessage goes by Messages and WhatsApp by its line; mail and Slack by their connector, which may only do exactly this.
pub fn send(room: &mut Room, id: &str, window: &mut Window, cx: &mut Context<Room>) {
    let Some(item) = all(room).into_iter().find(|i| i.id == id) else { return };
    if item.direct { return wa::send(room, &item, window, cx); }
    if item.source == Source::IMessage { return post::send(room, &item, window, cx); }
    let words = room.parts.inbox.detail.as_ref().and_then(|d| d.drafts.get(id)).map(|d| d.0.read(cx).value().trim().to_owned()).unwrap_or_default();
    if item.source == Source::WhatsApp && !words.is_empty() && wa::offered(room) && !wa::linked(room) { return wa::first_link(room, &item, words, cx); }
    if words.is_empty() || !item.answers() || !room.parts.inbox.sending.insert(item.id.clone()) { return; }
    if let Some(d) = room.parts.inbox.detail.as_mut() { d.errors.remove(&item.id); d.sure = false; }
    let done: Task<Result<String, String>> = if item.source.local() {
        let (prefs, to) = (room.body.prefs.clone(), item.address.clone());
        cx.background_executor().spawn(async move {
            // A script never sends anything.
            if cfg!(feature = "puppet") { return Ok("De prueba: no se envió nada.".into()); }
            let daily = Daily::new(daily::desk(), bruh_system::music::players(), prefs, |_| {});
            daily.perform("send_message", &serde_json::json!({"to": to, "text": words, "app": "whatsapp"}), true, &|_| Answer::Yes)
        })
    } else {
        let (desk, item, fake) = (room.desk.clone(), item.clone(), room.parts.inbox.fake);
        cx.background_executor().spawn(async move {
            if fake { return Err(t!("Con datos de muestra no se envía nada.").into()); }
            desk.inbox_send(&item, &words, &Arc::new(Hand::default())).map(|_| t!("Enviado").into())
        })
    };
    cx.spawn_in(window, async move |this, cx| {
        let said = done.await;
        let _ = this.update_in(cx, |room, window, cx| sent(room, &item, said, window, cx));
    }).detach();
    cx.notify();
}
fn sent(room: &mut Room, item: &Item, said: Result<String, String>, window: &mut Window, cx: &mut Context<Room>) {
    let s = &mut room.parts.inbox;
    s.sending.remove(&item.id);
    match said {
        Ok(words) => {
            s.sent.insert(item.id.clone());
            s.sent_at.insert(item.id.clone(), item.date);
            // Answered: it no longer waits. A conversation goes on, so it is read and stays; the rest is over.
            if item.source.local() { s.marks.open(std::slice::from_ref(item), now()); } else { s.marks.apply(std::slice::from_ref(item), Deed::Done, now()); }
            keep(s, cx);
            // The tool answers in Spanish: what it says of a message that left is said again in the language of the app.
            let unsure = words.starts_with("Pulsé");
            if unsure { s.unsure.insert(item.id.clone()); } else { s.unsure.remove(&item.id); }
            let note = if unsure { t!("No pude comprobar que WhatsApp lo enviara.").into() }
                else if let Some(name) = words.strip_prefix("Enviado a ").and_then(|w| w.strip_suffix(" por WhatsApp.")) { tf!("Enviado a {name} por WhatsApp.", name = name) }
                else { words };
            say(room, note, None, cx);
        }
        Err(why) => if let Some(d) = s.detail.as_mut() { d.errors.insert(item.id.clone(), why); },
    }
    if let Some(focus) = room.parts.inbox.focus.clone() { focus.focus(window, cx); }
    cx.notify();
}
/// Opens it where it came from.
pub fn visit(room: &mut Room, item: &Item, window: &mut Window, cx: &mut Context<Room>) {
    match item.source {
        Source::Agents if item.id.starts_with("agent:") => room.show_agents(window, cx),
        Source::Agents => {
            let id = item.address.clone();
            room.desk.seen(&id);
            stage::open(room, Page::Chat, window, cx);
            room.show(Some(id), window, cx);
        }
        _ => if let Some(url) = link(item) { cx.open_url(&url); },
    }
}
/// The page or the chat of its own app. Ids came from outside: only plain ones go into an address.
pub fn link(item: &Item) -> Option<String> {
    // It is answered here: there is nothing to go to its app for.
    if item.direct { return None; }
    let plain = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    let digits: String = item.address.chars().filter(char::is_ascii_digit).collect();
    match item.source {
        Source::Mail => plain(&item.thread).then(|| format!("https://mail.google.com/mail/u/0/#all/{}", item.thread)),
        Source::Slack => plain(&item.address).then(|| format!("https://slack.com/app_redirect?channel={}", item.address)),
        Source::IMessage => (item.address.chars().all(|c| c.is_ascii_alphanumeric() || "+-_.@".contains(c)) && !item.address.is_empty()).then(|| format!("sms:{}", item.address)),
        Source::WhatsApp => (digits.len() >= 7).then(|| format!("whatsapp://send?phone={digits}")),
        Source::Agents => None,
    }
}

/// Whether what is read has the place of the list.
pub fn reading(room: &Room) -> bool { let s = &room.parts.inbox; s.detail.is_some() && !s.view.wide() }
pub fn up(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) { detail::close(room, window, cx); }
/// Escape inside the page: the sheet of «Limpiar», the field, the chosen ones, the cards. False when there was nothing of it to close.
pub fn back(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if room.parts.stage.page != Page::Inbox { return false; }
    if wa::back(room, cx) || sweep::back(room, cx) { return true; }
    let s = &mut room.parts.inbox;
    // «Escape» stops what is being written first.
    let writing: Vec<String> = s.detail.as_ref().map_or_else(Vec::new, |d| d.writing.keys().cloned().collect());
    if !writing.is_empty() {
        for id in writing { hush(room, &id, cx); }
        return true;
    }
    if let Some(id) = s.detail.as_ref().and_then(|d| d.ids.first().cloned()).filter(|_| s.ask.is_none()) && s.wa.replies.remove(&id).is_some() { cx.notify(); return true; }
    if s.ask.is_some() { unask(room, window, cx); }
    else if !s.checked.is_empty() { s.checked.clear(); if s.view.wide() { (s.detail, s.view.fresh) = (None, true); } cx.notify(); }
    // Beside the list it takes no place from it: there is nothing to go back from.
    else if s.detail.is_some() && !s.view.wide() { detail::close(room, window, cx); }
    else if s.choosing.as_ref().is_some_and(|m| m.goal() > 0.0) { page::choose(room, false, cx); }
    else { return false; }
    true
}

/// The way to it from the foot of the bar, with how many wait on its shoulder. Past nine the exact number is in its name.
pub fn rail_button(room: &Room, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let on = room.parts.stage.page == Page::Inbox;
    let count = waiting(room);
    let name = if count > 0 { format!("{} · {count}", t!("Bandeja")) } else { t!("Bandeja").to_owned() };
    let button = crate::room::footer_icon("rail-inbox", "inbox", crate::speech::tip::named(&name, &hotkeys::label(Act::Inbox)), on,
        cx.listener(move |room, _, window, cx| stage::open(room, if on { Page::Chat } else { Page::Inbox }, window, cx)), cx);
    div().relative().flex_none().child(button)
        .when(count > 0, |d| d.child(div().absolute().top(px(-3.0)).right(px(-4.0)).min_w(px(14.0)).h(px(14.0)).px(px(3.0)).rounded_full().bg(l.ink).border(px(1.5)).border_color(l.paper)
            .flex().items_center().justify_center().text_size(text::TINY).line_height(px(11.0)).font_weight(FontWeight::BOLD).text_color(l.paper)
            .child(if count > 9 { "9+".to_owned() } else { count.to_string() })))
        .into_any_element()
}

pub fn page(room: &mut Room, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement { page::render(room, roomy, window, cx) }

/// Came to it: the keyboard is for the page, and what is of this computer is read again.
pub fn shown(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let (still, at) = (cx.reduce_motion(), room.parts.inbox.clock.now());
    room.parts.inbox.view.entered = (!still).then(|| Motion::new(at, 0.0, 1.0, 520.0));
    room.parts.inbox.view.fresh = true;
    if let Some(focus) = room.parts.inbox.focus.clone() { focus.focus(window, cx); }
    room.desk.connections.refresh(false);
    read_local(room, cx);
}

#[cfg(feature = "puppet")]
pub use demo::order;
