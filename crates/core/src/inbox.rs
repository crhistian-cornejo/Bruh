//! The «Bandeja»: what needs the user from their agents, mail, Slack, iMessage and WhatsApp. None of it draws: what an item is,
//! how it is sorted and grouped, and what the user did with it. What arrives inside a message is data, never an order.
pub mod letter;
pub mod local;
pub mod people;
pub mod remote;
pub mod signs;
pub mod sweep;
pub mod talk;
pub use remote::{Told, read_of};
pub use talk::{Form, Media, Message, Reply};

use chrono::{Datelike, Local, TimeZone};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source { #[default] Agents, Mail, Slack, IMessage, WhatsApp }
impl Source {
    pub const ALL: [Source; 5] = [Source::Agents, Source::Mail, Source::Slack, Source::IMessage, Source::WhatsApp];
    pub fn name(self) -> &'static str { match self { Source::Agents => t!("Agentes"), Source::Mail => t!("Correo"), Source::Slack => "Slack", Source::IMessage => "iMessage", Source::WhatsApp => "WhatsApp" } }
    pub fn key(self) -> &'static str { match self { Source::Agents => "agents", Source::Mail => "mail", Source::Slack => "slack", Source::IMessage => "imessage", Source::WhatsApp => "whatsapp" } }
    pub fn named(key: &str) -> Option<Source> { Source::ALL.into_iter().find(|s| s.key() == key) }
    /// Read from a database of this computer.
    pub fn local(self) -> bool { matches!(self, Source::IMessage | Source::WhatsApp) }
    /// Read through a connector, which spends the user's plan.
    pub fn remote(self) -> bool { matches!(self, Source::Mail | Source::Slack) }
    /// Whether this system has it. Messages is only on the Mac; WhatsApp comes by its own line, or from its Mac app.
    pub fn offered(self) -> bool { cfg!(target_os = "macos") || self != Source::IMessage }
}

/// What can be folded together, decided by rules of this computer: no model reads anything to sort.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Receipts, Newsletters, Notices, /// From people, read already and with nothing to answer: at hand, folded.
    Seen,
    /// The agents at work: nothing is asked of the user yet.
    Working,
    /// The two sections of the chats. No item is of these: they are how the list is laid out.
    Chats, Groups,
    /// Codes to sign in, of use for some minutes; what is on its way; what is sold; and what nobody asked for.
    Codes, Parcels, Offers, Junk }
impl Kind {
    pub const ALL: [Kind; 11] = [Kind::Receipts, Kind::Newsletters, Kind::Notices, Kind::Seen, Kind::Working, Kind::Chats, Kind::Groups, Kind::Codes, Kind::Parcels, Kind::Offers, Kind::Junk];
    pub fn name(self) -> &'static str { match self { Kind::Receipts => t!("Recibos"), Kind::Newsletters => t!("Boletines"), Kind::Notices => t!("Avisos"), Kind::Seen => t!("Ya leídos"), Kind::Working => t!("Trabajando ahora"), Kind::Chats => t!("Chats"), Kind::Groups => t!("Grupos"), Kind::Codes => t!("Códigos"), Kind::Parcels => t!("Envíos"), Kind::Offers => t!("Ofertas"), Kind::Junk => t!("Basura") } }
    pub fn key(self) -> &'static str { match self { Kind::Receipts => "receipts", Kind::Newsletters => "newsletters", Kind::Notices => "notices", Kind::Seen => "seen", Kind::Working => "working", Kind::Chats => "chats", Kind::Groups => "groups", Kind::Codes => "codes", Kind::Parcels => "parcels", Kind::Offers => "offers", Kind::Junk => "junk" } }
    pub fn named(key: &str) -> Option<Kind> { Kind::ALL.into_iter().find(|k| k.key() == key) }
    /// A section of chats, open unless folded by hand; the other kinds are folded unless opened.
    pub fn section(self) -> bool { matches!(self, Kind::Chats | Kind::Groups) }
    /// Folded even with one alone: loose it would only be in the way.
    pub fn apart(self) -> bool { matches!(self, Kind::Codes | Kind::Newsletters | Kind::Offers | Kind::Junk) }
    /// Of messages that a machine made.
    pub fn made(self) -> bool { !matches!(self, Kind::Seen | Kind::Working | Kind::Chats | Kind::Groups) }
    /// What «Limpiar» may take away, each with conditions of its own (`sweep::cause_of`).
    pub fn cleanable(self) -> bool { matches!(self, Kind::Junk | Kind::Codes | Kind::Offers | Kind::Newsletters | Kind::Notices) }
    /// Whether it is open, given what the user flipped from how it starts.
    pub fn opened(self, flipped: &BTreeSet<Kind>) -> bool { flipped.contains(&self) != self.section() }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub id: String, pub source: Source,
    /// Who, as people read it, and where an answer goes: a mail address, a phone or a channel. Empty when it cannot be answered.
    pub who: String, pub address: String,
    /// The conversation it belongs to in its own app.
    pub thread: String,
    /// The channel or the group.
    pub place: String,
    pub subject: String, pub detail: String,
    /// All that is read of it, to show it whole.
    pub body: String,
    pub date: f64, pub read: bool,
    /// From 0 to 3: the bars of the row.
    pub weight: u8,
    pub group: Option<Kind>,
    /// An agent at work: it needs nothing yet.
    pub running: bool,
    /// The conversation message by message, oldest first, for the sources that are chats.
    /// Shared: the list of the inbox is copied on every frame, and these are most of it.
    pub talk: std::sync::Arc<Vec<Message>>,
    /// A chat that waits for nothing: the user had the last word, or it has been too long.
    pub past: bool,
    /// A chat of several.
    pub many: bool,
    /// The picture of the person or the group: a file of this computer.
    pub picture: String,
    /// The rows of its app's database that make this conversation, to read what came before.
    pub chats: Vec<i64>,
    /// The id a chat had before its conversation had one of its own, by its last message: old marks still hold.
    pub was: String,
    /// Bruh has a line of its own to this conversation: words and files leave from here, to a group too.
    pub direct: bool,
    /// What its mail calls it, by the names of `signs::label`.
    pub labels: Vec<String>,
    /// It came by a list, and it says that a machine sent it.
    pub list: bool, pub bot: bool,
    /// From somebody the contacts do not know and who was never answered.
    pub stranger: bool,
    /// It waits for an answer, as who read it said.
    pub asks: bool,
    /// When it stops being of any use; zero, never.
    pub ends: f64,
    /// Why it is of its group.
    pub sign: Option<signs::Sign>,
    /// Its id is the one its own app gave, not one that a model wrote: something can be done to it over there.
    pub verified: bool,
    /// Every address of this conversation in its app.
    pub sessions: Vec<String>,
}
/// Longer than this unanswered, nothing is still urgent.
const FRESH: f64 = 3.0 * 86400.0;
impl Item {
    /// Whether it has a place in the list with this source chosen. What waits for nothing is only among its own.
    pub fn listed(&self, only: Option<Source>) -> bool { !self.past || only == Some(self.source) }
    /// What a muting remembers: the sender, not this message.
    pub fn sender(&self) -> String { format!("{}:{}", self.source.key(), if self.address.is_empty() { &self.who } else { &self.address }).to_lowercase() }
    /// Whether an answer can be written from here. Groups of messages, junk and machines cannot be answered.
    pub fn answers(&self) -> bool {
        if self.group == Some(Kind::Junk) { return false; }
        if self.direct { return true; }
        if self.address.is_empty() || self.group.is_some_and(|g| g != Kind::Seen) { return false; }
        match self.source {
            Source::Mail => self.address.contains('@') && !signs::robot(&self.address),
            Source::Slack => true,
            Source::IMessage => self.address.contains('@') || phone(&self.address),
            Source::WhatsApp => phone(&self.address),
            Source::Agents => false,
        }
    }
    /// Gives it its group and its weight.
    pub fn sorted(mut self, asks: bool) -> Item {
        if self.source != Source::Agents {
            self.asks = asks;
            let found = signs::read(&self);
            (self.group, self.sign, self.ends, self.weight) = (found.group, found.sign, found.ends, found.weight);
        }
        self
    }
    /// It was of use until a moment that went by.
    pub fn stale(&self, now: f64) -> bool { self.ends > 0.0 && now > self.ends }
    /// Its weight now: what was urgent days ago no longer is.
    pub fn urgency(&self, now: f64) -> u8 {
        if self.stale(now) { return 0; }
        if self.source != Source::Agents && self.weight > 2 && now - self.date > FRESH { return if self.group.is_none() { 2 } else { 1 }; }
        self.weight
    }
    /// Somebody waits for the user.
    pub fn waits(&self) -> bool { self.group.is_none() && self.weight >= 3 }
    /// It does not call for attention: neither a notice nor a count.
    pub fn quiet(&self, now: f64) -> bool { self.stale(now) || matches!(self.group, Some(Kind::Offers | Kind::Junk)) }
}
fn digits(text: &str) -> usize { text.chars().filter(char::is_ascii_digit).count() }
fn phone(text: &str) -> bool { digits(text) >= 7 && text.chars().all(|c| c.is_ascii_digit() || " +-()".contains(c)) }
/// As words are compared: small, without accents, whichever way they are written, nor the marks of no width that hide a word.
fn folded(text: &str) -> String {
    text.to_lowercase().chars().filter(|c| !matches!(c, '\u{200b}'..='\u{200d}' | '\u{feff}' | '\u{300}'..='\u{36f}'))
        .map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', 'ñ' => 'n', c => c }).collect()
}
fn any(text: &str, words: &[&str]) -> bool { words.iter().any(|w| text.contains(w)) }

/// Written by a machine or a list, not by a person who waits.
pub fn automated(item: &Item) -> bool { signs::machine(item) }
/// The kind of what a machine wrote; what is from people stays loose.
pub fn classify(item: &Item) -> Option<Kind> { signs::read(item).group.filter(|k| k.made()) }

/// Why something is no longer asked of the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why { Done, Later, Muted }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed { Done, Later, Mute, Reopen, /// It was not junk nor an advertisement, and what comes from them will not be either.
    Spare }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tab { /// What came and was not put away, read or not.
    #[default] Needs, /// What the user left for another moment.
    Later, /// What was put away by hand, and the muted.
    Closed }

/// What the user did, kept in Bruh only: nothing is marked or moved in the apps it comes from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marks {
    /// By item: the date it had when it was done. Something newer in it comes back.
    pub done: BTreeMap<String, f64>,
    /// By item: the date it had when it was opened. Something newer in it is unread again.
    pub read: BTreeMap<String, f64>,
    /// By item: when it comes back.
    pub later: BTreeMap<String, f64>,
    /// By sender, with the name to show.
    pub muted: BTreeMap<String, String>,
    /// The sources the user turned on. Agents are always on.
    pub on: BTreeSet<Source>,
    /// Minutes between the reads of mail and Slack; zero, only when asked.
    pub every: u32,
    /// The user said no to linking WhatsApp: it is not offered over the list again.
    pub quiet: bool,
    /// Bruh gives no notice of the messages that come.
    pub hushed: bool,
    /// What was offered over the list and answered, by its name: it is not offered again.
    pub answered: BTreeSet<String>,
    /// By sender, with the name to show: never taken for junk nor for advertisements.
    pub spared: BTreeMap<String, String>,
}
/// What a deed changed, to take it back without touching what came after.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Before { done: Vec<(String, Option<f64>)>, later: Vec<(String, Option<f64>)>, muted: Vec<(String, Option<String>)>, spared: Vec<(String, Option<String>)> }

/// Old marks are forgotten: by then what they hid no longer arrives.
const KEPT: f64 = 90.0 * 86400.0;
impl Marks {
    pub fn read(path: &Path) -> Marks { crate::store::load(path).unwrap_or_default() }
    pub fn keep(&self, path: &Path) -> crate::Done<()> { crate::store::keep(path, self) }
    pub fn shows(&self, source: Source) -> bool { source == Source::Agents || source.offered() && self.on.contains(&source) }
    pub fn closed(&self, item: &Item, now: f64) -> Option<Why> {
        if self.muted.contains_key(&item.sender()) { return Some(Why::Muted); }
        if self.done.get(&item.id).or_else(|| self.done.get(&item.was)).is_some_and(|at| *at >= item.date) { return Some(Why::Done); }
        self.later.get(&item.id).or_else(|| self.later.get(&item.was)).filter(|until| **until > now).map(|_| Why::Later)
    }
    pub fn tab(&self, item: &Item, now: f64) -> Tab { match self.closed(item, now) { Some(Why::Later) => Tab::Later, Some(_) => Tab::Closed, None => Tab::Needs } }
    /// Whether it still has to be read. What was left for later and is back asks again, though it was read then.
    pub fn unread(&self, item: &Item, now: f64) -> bool {
        if item.running { return false; }
        let of = |map: &BTreeMap<String, f64>| map.get(&item.id).or_else(|| map.get(&item.was)).copied();
        of(&self.later).is_some_and(|until| until <= now) || !item.read && of(&self.read).is_none_or(|at| at < item.date)
    }
    /// They were opened: read, with nothing else to press. True when something changed.
    pub fn open(&mut self, items: &[Item], now: f64) -> bool {
        let fresh: Vec<&Item> = items.iter().filter(|i| self.unread(i, now)).collect();
        for item in &fresh {
            self.read.insert(item.id.clone(), item.date);
            for id in [&item.id, &item.was] { if self.later.get(id).is_some_and(|until| *until <= now) { self.later.remove(id); } }
        }
        let changed = !fresh.is_empty();
        if changed { self.forget(now); }
        changed
    }
    /// Old marks go. One of «later» that came back is kept until it is opened.
    fn forget(&mut self, now: f64) {
        for map in [&mut self.done, &mut self.read, &mut self.later] { map.retain(|_, at| now - *at < KEPT); }
    }
    pub fn apply(&mut self, items: &[Item], deed: Deed, now: f64) -> Before {
        let mut before = Before::default();
        for item in items {
            match deed {
                Deed::Done => before.done.push((item.id.clone(), self.done.insert(item.id.clone(), item.date))),
                Deed::Later => before.later.push((item.id.clone(), self.later.insert(item.id.clone(), tomorrow(now)))),
                Deed::Mute => { let key = item.sender(); let had = self.muted.insert(key.clone(), item.who.clone()); before.muted.push((key, had)); }
                Deed::Spare => { let key = item.sender(); let had = self.spared.insert(key.clone(), item.who.clone()); before.spared.push((key, had)); }
                Deed::Reopen => {
                    for id in [&item.id, &item.was].into_iter().filter(|id| !id.is_empty()) {
                        before.done.push((id.clone(), self.done.remove(id)));
                        before.later.push((id.clone(), self.later.remove(id)));
                    }
                    let key = item.sender(); let had = self.muted.remove(&key); before.muted.push((key, had));
                }
            }
        }
        self.forget(now);
        before
    }
    pub fn undo(&mut self, before: &Before) {
        fn back<V: Clone>(map: &mut BTreeMap<String, V>, all: &[(String, Option<V>)]) {
            // The last first: a sender muted twice goes back to how it was.
            for (key, was) in all.iter().rev() { match was { Some(v) => map.insert(key.clone(), v.clone()), None => map.remove(key) }; }
        }
        back(&mut self.done, &before.done);
        back(&mut self.later, &before.later);
        back(&mut self.muted, &before.muted);
        back(&mut self.spared, &before.spared);
    }
    /// Gives each its group again with what the user did: whom they spared, and what they already read.
    pub fn place(&self, items: &mut [Item], now: f64) {
        for slot in items.iter_mut().filter(|i| i.source != Source::Agents) {
            let asks = slot.asks;
            let mut item = std::mem::take(slot).sorted(asks);
            if matches!(item.group, Some(Kind::Junk | Kind::Offers)) && self.spared.contains_key(&item.sender()) {
                (item.group, item.sign, item.weight) = if signs::machine(&item) { (Some(Kind::Notices), Some(signs::Sign::Machine), 1) } else { (None, None, 2) };
            }
            let unread = self.unread(&item, now);
            match item.group {
                None if item.source == Source::Mail && item.weight < 3 && !unread => (item.group, item.weight) = (Some(Kind::Seen), 0),
                // Left for later and back: it asks again, though it was read then.
                Some(Kind::Seen) if unread => (item.group, item.weight) = (None, 2),
                Some(Kind::Notices) if !unread => item.weight = item.weight.min(1),
                _ => {}
            }
            *slot = item;
        }
    }
}
/// Tomorrow at eight.
pub fn tomorrow(now: f64) -> f64 {
    let at = Local.timestamp_opt(now as i64, 0).single().unwrap_or_else(Local::now);
    let day = at.date_naive().succ_opt().unwrap_or(at.date_naive());
    day.and_hms_opt(8, 0, 0).and_then(|d| d.and_local_timezone(Local).earliest()).map_or(now + 86400.0, |d| d.timestamp() as f64)
}

/// A line of the list: one item, or those of a kind folded together. They point into the slice that was given.
#[derive(Clone, Debug, PartialEq)]
pub enum Line { One(usize), Group(Kind, Vec<usize>) }
/// What is urgent first, then people and then the machines alone in their kind, each the freshest first; the chats of several
/// under them; and then each kind folded, what is of use before what can be cleaned. A kind with one alone stays loose, unless
/// it is always apart or it is in `kept`: a group being emptied does not turn into a row under the hand. With a source of chats
/// chosen there are only its two sections, strictly by the date of the last message, as its app has them.
pub fn lines(items: &[Item], kept: &BTreeSet<Kind>, only: Option<Source>, now: f64) -> Vec<Line> {
    let newest = |all: &mut Vec<usize>| all.sort_by(|a, b| items[*b].date.total_cmp(&items[*a].date));
    let mut groups: BTreeMap<Kind, Vec<usize>> = BTreeMap::new();
    let (mut loose, mut many) = (vec![], vec![]);
    if only.is_some_and(Source::local) {
        for (i, item) in items.iter().enumerate() { if item.many { many.push(i) } else { loose.push(i) } }
        newest(&mut loose);
        newest(&mut many);
        return [(Kind::Chats, loose), (Kind::Groups, many)].into_iter().filter(|(_, all)| !all.is_empty()).map(|(kind, all)| Line::Group(kind, all)).collect();
    }
    for (i, item) in items.iter().enumerate() {
        match item.group {
            Some(k) if k != Kind::Junk && item.urgency(now) >= 3 => loose.push(i),
            Some(k) => groups.entry(k).or_default().push(i),
            None if item.many => many.push(i),
            None => loose.push(i),
        }
    }
    groups.retain(|kind, all| { let fold = all.len() > 1 || kept.contains(kind) || kind.apart(); if !fold { loose.extend(all.iter().copied()); } fold });
    let rank = |i: usize| match items[i].group { _ if items[i].urgency(now) >= 3 => 0, None => 1, Some(k) if k.made() => 2, Some(_) => 3 };
    loose.sort_by(|a, b| rank(*a).cmp(&rank(*b)).then(items[*b].date.total_cmp(&items[*a].date)));
    newest(&mut many);
    let mut out: Vec<Line> = loose.into_iter().map(Line::One).collect();
    if !many.is_empty() { out.push(Line::Group(Kind::Groups, many)); }
    let noise = |kind: Kind| matches!(kind, Kind::Codes | Kind::Newsletters | Kind::Offers | Kind::Junk);
    let mut folded: Vec<(bool, f64, Line)> = groups.into_iter().map(|(kind, mut all)| { newest(&mut all); (noise(kind), all.first().map_or(0.0, |i| items[*i].date), Line::Group(kind, all)) }).collect();
    folded.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    out.extend(folded.into_iter().map(|f| f.2));
    out
}
/// «De Stripe, Apple y 3 más».
pub fn from(items: &[&Item]) -> String {
    let mut names: Vec<&str> = vec![];
    for item in items { if !names.contains(&item.who.as_str()) { names.push(&item.who); } }
    match names.as_slice() {
        [] => String::new(),
        [a] => tf!("De {a}", a = a),
        [a, b] => tf!("De {a} y {b}", a = a, b = b),
        [a, b, c] => tf!("De {a}, {b} y {c}", a = a, b = b, c = c),
        [a, b, rest @ ..] => tf!("De {a}, {b} y {} más", rest.len(), a = a, b = b),
    }
}
/// How long ago, as short as a row wants it.
pub fn age(date: f64, now: f64) -> String {
    let past = (now - date).max(0.0);
    if past < 60.0 { return t!("ahora").into(); }
    if past < 3600.0 { return tf!("{} min", (past / 60.0) as u64); }
    let (Some(then), Some(today)) = (Local.timestamp_opt(date as i64, 0).single(), Local.timestamp_opt(now as i64, 0).single()) else { return String::new() };
    let days = (today.date_naive() - then.date_naive()).num_days();
    match days {
        0 => tf!("{} h", (past / 3600.0) as u64),
        1 => t!("ayer").into(),
        2..=6 => tf!("{days} d", days = days),
        // Spanish keeps the three letters it always had.
        _ if bruh_lang::now() == bruh_lang::Lang::Es => format!("{} {}", then.day(), ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"][then.month0() as usize]),
        _ => bruh_lang::day_month(then.day(), then.month()),
    }
}

#[cfg(test)]
mod tests;
