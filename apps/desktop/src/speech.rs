//! How a conversation moves: the text that arrives, the steps of the work, the balloons and the cards that ask.
//! What other parts may use: `tip` (the name of a control under the pointer) and `Edge`.
#![allow(dead_code)]
mod aloud;
pub(crate) use aloud::Spoken;
pub(crate) mod ask;
mod belt;
pub(crate) use ask::{joined, sign};
mod blocks;
pub(crate) mod compacted;
pub mod brand;
pub(crate) mod cites;
pub(crate) mod webs;
#[cfg(feature = "puppet")]
mod demo;
mod doing;
pub(crate) mod matrix;
mod menu;
mod pick;
mod pills;
mod popup;
mod reply;
pub(crate) mod replies;
pub(crate) mod reveal;
pub(crate) mod rows;
pub(crate) mod said;
pub(crate) mod hour;
mod secret;
pub(crate) mod sights;
mod steady;
pub(crate) use steady::HAND;
mod steps;
pub(crate) mod swap;
pub(crate) mod tip;
mod words;

#[allow(unused_imports)]
pub use blocks::{fence, indented, noted, plain};
#[allow(unused_imports)]
pub use bruh_ui::{beat::pace as beat, components::{fading, shimmer, sweep}};
pub use menu::Entry;
pub use pick::{Pick, Quote};
pub(crate) use reply::{Prose, formulas};
pub use reveal::Reveal;
pub use said::{split, split_item};
pub(crate) use said::{answers, gathered, sentence, shown, visible};
pub(crate) use words::{MONO, PILLED, Words};
pub(crate) use sights::{slides, told_once};
pub use said::Passage;
#[allow(unused_imports)]
pub use steps::{Doing, IN_ONE, List, Whole, chevron};
pub(crate) use doing::ticker;
#[allow(unused_imports)]
pub use tip::{Edge, Tip, tip};

use crate::{feel::{Moving, smooth}, room::Room};
use bruh_core::model::{Approval, Step};
use gpui::*;
use gpui_component::input::{InputEvent, InputState};
use std::{collections::{HashMap, HashSet}, time::Instant};

/// The turn being written, from the desk or from the script of the pictures.
#[derive(Clone, Default)]
pub struct Now { pub turn: String, pub started: f64, pub draft: String, pub steps: Vec<Step>, pub phase: String, pub compacting: bool }

/// What this part keeps in the window.
#[derive(Default)]
pub struct State {
    /// The language the local ear was last listening in.
    tongue: Option<bruh_lang::Lang>,
    pub(crate) docs: HashMap<String, reply::Doc>,
    /// The answers being written or draining, by turn and then by the item they became.
    pub reveals: HashMap<String, Reveal>,
    /// Rows that just came in.
    pub born: HashMap<String, Instant>,
    /// The conversation in sight, its items and the turn at work.
    chat: Option<String>, known: HashSet<String>, turn: Option<String>,
    pub page: Option<Moving>,
    /// A message of the user just went: the list goes to the end again.
    pub follow: bool,
    /// The way to the end, and how much of it was walked.
    pub down: Option<(Moving, f32)>,
    /// Until when what was opened by hand keeps its place, and grows downwards.
    pub held: Option<std::time::Instant>,
    /// What the end of the list leaves for the documents that float over it.
    pub foot: f32,
    pick: Option<Entity<Pick>>, pub quote: Option<Quote>, pub lit: Option<(String, std::time::Instant)>, answer: Option<Entity<InputState>>,
    /// Lists and rows the user opened or folded, and long texts seen whole.
    pub opened: HashSet<String>, pub folded: HashMap<String, Instant>, pub full: HashSet<String>,
    /// Which question of each permission is in sight.
    turns: HashMap<String, crate::quiz::Turn>,
    pub(crate) others: HashMap<(String, String), (Entity<InputState>, Subscription)>,
    asked: Vec<Approval>, pub leaving: Vec<(Approval, Instant)>,
    pub copied: HashMap<String, Instant>,
    /// The open menu, the light of the rows of the start and the changes it asks to undo.
    /// The scripts photograph the small card's list by asking for it.
    #[cfg(feature = "puppet")]
    pub narrow: bool,
    pub(crate) menu: Option<menu::Open>, pub lamp: Option<Entity<crate::feel::RowLight>>, pub asking_undo: Option<String>,
    /// The card being put back, and why the last try of each one failed.
    pub(crate) undoing: Option<String>, pub(crate) undo_failed: HashMap<String, String>,
    /// The work whose steps are moving or open, by its first step; and the room each conversation at work keeps.
    belts: HashMap<String, belt::Belt>, steady: HashMap<String, steady::Steady>, /** The sentence of its thinking in sight, and since when. */ thoughts: HashMap<String, (String, Instant)>,
    /// The pointer as if it rested on the last answer: for the pictures.
    pub hover: bool,
    pub demo: Option<(String, Now)>,
    _subs: Vec<Subscription>,
}
/// How the key of a selection begins when it is of a document beside the chat, and not of an answer.
pub const PDF: &str = "pdf ";
/// The same selection, for the answers that are done: they are views of their own.
pub struct Picked(pub Entity<Pick>);
impl Global for Picked {}
impl State {
    /// The selection, there from `start` on.
    pub fn pick(&self) -> Entity<Pick> { self.pick.clone().expect("speech started") }
}

/// What the conversation is doing now.
pub fn playing(room: &Room, chat: &str) -> Option<Now> {
    if let Some((id, demo)) = &room.parts.speech.demo { if id == chat { return Some(demo.clone()); } }
    room.desk.read(|s| s.live.get(chat).map(|l| Now { turn: l.turn.clone(), started: l.started, draft: l.draft.clone(), steps: l.steps.clone(), phase: l.phase.clone(), compacting: l.compacting }))
}
/// The last row of the list stays: an answer of the pictures, or a card on its way out.
pub fn keeps(room: &Room, chat: &str) -> bool {
    let s = &room.parts.speech;
    s.demo.as_ref().is_some_and(|d| d.0 == chat) || s.asked.iter().any(|a| a.chat == chat) || s.leaving.iter().any(|(a, at)| a.chat == chat && at.elapsed().as_millis() < 200)
}
/// A quote is waiting to go with the next message.
pub fn holds(room: &Room) -> bool { room.parts.speech.quote.is_some() }
/// The message with its quote, if there is one.
pub fn quoted(room: &mut Room, words: String) -> String { match room.parts.speech.quote.take() { Some(q) => q.wrap(&words), None => words } }

/// Once, with the window just made.
pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let pick = cx.new(|_| Pick::default());
    let answer = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Responder a Bruh")));
    let entered = cx.subscribe_in(&answer, window, |room, _, event: &InputEvent, window, cx| if matches!(event, InputEvent::PressEnter { .. }) { popup::send(room, window, cx) });
    // ⌘C takes what is selected in an answer; any other key lets it go.
    let (taken, field, me) = (pick.clone(), answer.clone(), cx.weak_entity());
    let shut = cx.weak_entity();
    let keys = cx.intercept_keystrokes(move |e, _, cx| {
        // Escape closes the open menu before anything else.
        if e.keystroke.key == "escape" && shut.update(cx, |room, cx| { let open = room.parts.speech.menu.is_some(); if open { room.close_menu(cx); } open }).unwrap_or(false) { cx.stop_propagation(); return; }
        if e.keystroke.key == "escape" && webs::out(cx) { webs::close(cx); cx.stop_propagation(); return; }
        if let Some(by) = match e.keystroke.key.as_str() { "left" => Some(-1), "right" => Some(1), _ => None } { if !e.keystroke.modifiers.modified() && webs::turn(by, cx) { cx.stop_propagation(); return; } }
        // Any other key goes on with something else: the card is not in its way.
        if webs::out(cx) && !matches!(e.keystroke.key.as_str(), "shift" | "control" | "alt" | "platform" | "function" | "") { webs::close(cx); }
        let p = taken.read(cx);
        if p.key.is_empty() { return; }
        let (key, m) = (e.keystroke.key.as_str(), e.keystroke.modifiers);
        let card = p.popup.is_some();
        if key == "c" && m.secondary(cx) && !(card && !field.read(cx).value().is_empty()) {
            if let Some(text) = p.selected() { cx.write_to_clipboard(ClipboardItem::new_string(text)); cx.stop_propagation(); }
        } else if key == "escape" || !card && !m.secondary(cx) {
            taken.update(cx, |p, _| p.clear());
            let _ = me.update(cx, |_, cx| cx.notify());
        }
    });
    let s = &mut room.parts.speech;
    (s.pick, s.answer) = (Some(pick.clone()), Some(answer));
    s._subs = vec![entered, keys];
    cx.set_global(Picked(pick));
}

/// Something of the desk changed: what is new comes in, what is being written is fed and what is gone goes out softly.
pub fn changed(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    // Spoken to in another language, what listens on this computer starts again in it.
    let tongue = Some(bruh_lang::spoken());
    if std::mem::replace(&mut room.parts.speech.tongue, tongue) != tongue && let Some(voice) = room.body.awake_voice() { voice.follow_language(); }
    let chat = room.chat.clone();
    let live = chat.as_deref().and_then(|id| playing(room, id));
    let (items, asked) = chat.as_deref().map(|id| room.desk.read(|s| (
        s.chat(id).map(|c| c.items.iter().map(|i| (i.id.clone(), i.mine)).collect::<Vec<_>>()).unwrap_or_default(),
        s.approvals.iter().filter(|a| a.chat == id).cloned().collect::<Vec<_>>()))).unwrap_or_default();
    ask::fields(room, &asked, window, cx);
    // The one beside asks in its own place.
    if let Some(id) = crate::aside::shown(room) { let asks: Vec<Approval> = room.desk.read(|s| s.approvals.iter().filter(|a| a.chat == id).cloned().collect()); ask::fields(room, &asks, window, cx); }
    let turn = live.as_ref().map(|l| l.turn.clone());
    let now = Instant::now();
    // The first message of a new conversation also comes in.
    let first = room.parts.speech.chat.is_none() && items.len() == 1 && items[0].1;
    if let Some(l) = &live { if room.parts.speech.turn.as_deref() != Some(&l.turn) && (room.parts.speech.chat == chat || first) { room.parts.speech.born.insert(l.turn.clone(), now); } }
    if room.parts.speech.chat != chat {
        // Another conversation is another page: it fades in, and what was already there does not come in again.
        let still = cx.reduce_motion();
        // Divided, this is mostly the keyboard changing sides: what was opened on each stays as it was.
        let divided = room.divided();
        let s = &mut room.parts.speech;
        let mut page = Moving::new(if still { 1.0 } else { 0.0 });
        page.to(1.0, smooth(0.12));
        s.page = Some(page);
        s.docs.clear(); s.reveals.clear(); s.born.clear(); s.leaving.clear(); s.copied.clear();
        if !divided { s.opened.clear(); s.folded.clear(); s.full.clear(); }
        (s.menu, s.asking_undo) = (None, None);
        (s.quote, s.follow, s.hover) = (None, true, false);
        if let Some(pick) = &s.pick { pick.update(cx, |p, _| p.clear()); }
        if let Some(l) = &live { s.reveals.insert(l.turn.clone(), Reveal::new(&split(&l.steps, &l.draft, true).1)); }
        if first { s.born.insert(items[0].0.clone(), now); if let Some(l) = &live { s.born.insert(l.turn.clone(), now); } }
    } else {
        let new: Vec<(String, bool)> = items.iter().filter(|i| !room.parts.speech.known.contains(&i.0)).cloned().collect();
        let ended = room.parts.speech.turn.clone().filter(|t| Some(t) != turn.as_ref());
        for (id, mine) in &new {
            if *mine { room.parts.speech.follow = true; }
            // The answer that was being written goes on where it was, under its new name. So does what was cut by something added.
            let part = !mine && turn.is_some() && room.desk.read(|s| s.chat(chat.as_deref().unwrap_or_default()).is_some_and(|c| c.items.iter().any(|i| i.id == *id && i.part)));
            let carried = (!mine).then(|| if part { turn.as_ref() } else { ended.as_ref() }.and_then(|t| room.parts.speech.reveals.remove(t))).flatten();
            match carried {
                Some(mut r) => {
                    r.ended = true;
                    let rest = room.desk.read(|st| st.chat(chat.as_deref().unwrap_or_default()).and_then(|c| c.items.iter().find(|i| i.id == *id)).map(|i| split_item(i).1)).unwrap_or_default();
                    r.receive(&rest);
                    if !cx.reduce_motion() { room.parts.speech.reveals.insert(id.clone(), r); }
                }
                // It was already in sight.
                None if part => {}
                None => { room.parts.speech.born.insert(id.clone(), now); }
            }
        }
    }
    let s = &mut room.parts.speech;
    if let Some(l) = &live {
        let rest = split(&l.steps, &l.draft, true).1;
        s.reveals.entry(l.turn.clone()).or_insert_with(|| Reveal::new("")).receive(&rest);
    }
    // What asks comes in from below and goes out fading.
    let here = s.chat == chat;
    let gone: Vec<Approval> = s.asked.iter().filter(|a| here && !asked.iter().any(|b| b.id == a.id)).cloned().collect();
    for a in gone { s.others.retain(|k, _| k.0 != a.id); s.turns.remove(&a.id); s.leaving.push((a, now)); }
    for a in &asked { if here && !s.asked.iter().any(|b| b.id == a.id) { s.born.insert(a.id.clone(), now); } }
    s.leaving.retain(|(_, at)| at.elapsed().as_millis() < 250);
    (s.chat, s.turn, s.asked) = (chat, turn, asked);
    s.known = items.into_iter().map(|i| i.0).collect();
}
/// What goes over the whole window, if anything.
pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let card = popup::card(room, window, cx);
    let menu = menu::card(room, window, cx);
    // A name under the pointer would cover the menu that just came out of that button.
    let label = if menu.is_some() { None } else { tip::label(window, cx) };
    let cited = if menu.is_some() || card.is_some() { None } else { webs::card(window, cx) };
    (card.is_some() || menu.is_some() || label.is_some() || cited.is_some()).then(|| div().children(card).children(menu).children(cited).children(label).into_any_element())
}
/// An order of the script that looks at the window. `true` when it was for this part.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool { demo::order(room, what, rest, window, cx) }

/// Whether a piece of code is only the name of a file that has a logo.
pub fn file_name(code: &str) -> bool { blocks::named(code) }
