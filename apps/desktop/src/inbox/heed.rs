//! Bruh gives the notice of what comes by iMessage and WhatsApp, the moment their databases are written, and takes it away once it
//! is read. No app may silence another's notices: turning off those of Messages is for the user, who is told where.
use super::*;

/// Before the id of a conversation, in the name of its notice.
const TAG: &str = "bandeja:";

#[derive(Default)]
pub struct Heed {
    /// Since when each source is listened to, and the last of theirs already known in each conversation.
    since: HashMap<Source, f64>, known: HashMap<String, f64>,
    /// The conversations with a notice in sight.
    rung: HashSet<String>,
    /// The one whose notice was pressed, until it can be opened.
    pub wanted: Option<String>,
}
impl Heed {
    /// Which of these have something new to tell. What was there when it began to listen is not news.
    fn fresh<'a>(&mut self, source: Source, items: &'a [Item], time: f64) -> Vec<&'a Item> {
        let first = !self.since.contains_key(&source);
        let since = *self.since.entry(source).or_insert(time);
        let mut out = vec![];
        for item in items {
            let Some(last) = item.talk.iter().rev().find(|m| !m.mine).map(|m| m.date) else { continue };
            let before = self.known.insert(item.id.clone(), last).unwrap_or(since);
            // Answered since, from here or from the phone, there is nothing to tell.
            if !first && last > before.max(since) && item.talk.last().is_some_and(|m| !m.mine) { out.push(item); }
        }
        out
    }
    /// Another account or another database: what it brings first is its past.
    pub fn forget(&mut self, source: Source) { self.since.remove(&source); }
}

/// After each read: what came is told, unless it is being read right now, was muted, has been read somewhere else or calls for
/// nobody, as an advertisement, junk or a code that expired.
pub fn told(room: &mut Room, source: Source, cx: &mut Context<Room>) {
    let time = now();
    let front = cx.active_window().is_some() && room.parts.stage.page == Page::Inbox;
    let s = &mut room.parts.inbox;
    let State { heed, found, marks, detail, .. } = s;
    let Some(items) = found.get(&source) else { return };
    let open = detail.as_ref().filter(|d| front && !d.auto && d.kind.is_none() && d.ids.len() == 1).map(|d| d.ids[0].as_str());
    // Which groups are muted on the phone is not known here, and those of WhatsApp talk all day: they only count in the list.
    let news: Vec<(String, String, String)> = heed.fresh(source, items, time).into_iter()
        .filter(|i| !(i.many && source == Source::WhatsApp) && !marks.hushed && open != Some(i.id.as_str()) && marks.closed(i, time) != Some(core::Why::Muted) && marks.unread(i, time) && !i.quiet(time))
        .map(|i| (i.id.clone(), i.who.clone(), i.subject.clone())).collect();
    let gone: Vec<String> = heed.rung.iter().filter(|id| items.iter().any(|i| &i.id == *id && !marks.unread(i, time))).cloned().collect();
    heed.rung.extend(news.iter().map(|n| n.0.clone()));
    for (id, who, words) in news { ring(&format!("{TAG}{id}"), &who, &words, cx); }
    seen(room, &gone, cx);
}
/// Read here or on another device: their notices go.
pub fn seen(room: &mut Room, ids: &[String], cx: &mut Context<Room>) {
    for id in ids { if room.parts.inbox.heed.rung.remove(id) && !cfg!(feature = "puppet") { cx.dismiss_system_notification(&format!("{TAG}{id}")).detach(); } }
}
fn ring(tag: &str, who: &str, words: &str, cx: &mut App) {
    // A script says it instead of showing it to whoever is at the computer.
    if cfg!(feature = "puppet") { let _ = cx; return eprintln!("aviso {tag} · {who} · {words}"); }
    #[cfg(target_os = "macos")]
    if crate::life::native_notices() { bruh_system::ring(tag, who, words); }
    #[cfg(not(target_os = "macos"))]
    cx.show_system_notification(SystemNotification { tag: tag.to_owned().into(), title: who.to_owned().into(), body: words.to_owned().into(), actions: vec![] });
}
/// The notice was pressed: whether it was one of these.
pub fn pressed(room: &mut Room, tag: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let Some(id) = tag.strip_prefix(TAG) else { return false };
    room.parts.inbox.heed.wanted = Some(id.to_owned());
    stage::open(room, Page::Inbox, window, cx);
    true
}
/// Opens it as soon as it has been read: the notice may be what opened the app.
pub fn answer(room: &mut Room, items: &[Item], window: &mut Window, cx: &mut Context<Room>) {
    let Some(item) = room.parts.inbox.heed.wanted.as_ref().and_then(|id| items.iter().find(|i| &i.id == id)) else { return };
    let s = &mut room.parts.inbox;
    s.heed.wanted = None;
    s.tab = s.marks.tab(item, now());
    if s.only.is_some_and(|o| o != item.source) { s.only = None; }
    detail::open(room, None, vec![item.id.clone()], window, cx);
    room.parts.inbox.view.fresh = false;
}

/// «Avisarme de mensajes nuevos».
pub fn turn(room: &mut Room, on: bool, cx: &mut Context<Room>) { room.parts.inbox.marks.hushed = !on; keep(&room.parts.inbox, cx); cx.notify(); }

/// What is offered over the list, one at a time and until it is answered.
#[derive(Clone, Copy, PartialEq)]
pub enum Offer { /// The names of the contacts, which macOS has not allowed yet.
    Names, /// That only Bruh gives notice: those of Messages are turned off in their settings.
    Alone }
impl Offer {
    fn key(self) -> &'static str { match self { Offer::Names => "nombres", Offer::Alone => "avisos" } }
    pub fn of(s: &State) -> Option<Offer> {
        if !cfg!(target_os = "macos") || !s.marks.shows(Source::IMessage) || !s.found.get(&Source::IMessage).is_some_and(|all| !all.is_empty()) { return None; }
        [(Offer::Names, s.nameless), (Offer::Alone, !s.marks.hushed)].into_iter().find(|(o, on)| *on && !s.marks.answered.contains(o.key())).map(|o| o.0)
    }
    pub fn words(self) -> (&'static str, &'static str) {
        match self { Offer::Names => (t!("Muestra los nombres de tus contactos."), t!("Permitir")), Offer::Alone => (t!("Evita avisos dobles de Mensajes."), t!("Abrir Ajustes")) }
    }
    pub fn dismiss(self, room: &mut Room, cx: &mut Context<Room>) { room.parts.inbox.marks.answered.insert(self.key().into()); keep(&room.parts.inbox, cx); cx.notify(); }
    pub fn take(self, room: &mut Room, cx: &mut Context<Room>) {
        if cfg!(feature = "puppet") { return self.dismiss(room, cx); }
        match self {
            // It stays until the names are there: the answer may be a no.
            Offer::Names => {
                #[cfg(target_os = "macos")]
                {
                    let (tell, mut told) = mpsc::unbounded();
                    bruh_system::ask_contacts_then(move || { let _ = tell.unbounded_send(()); });
                    cx.spawn(async move |this, cx| if told.next().await.is_some() { let _ = this.update(cx, |room, cx| read_local(room, cx)); }).detach();
                }
            }
            Offer::Alone => { settings("x-apple.systempreferences:com.apple.Notifications-Settings.extension?id=com.apple.MobileSMS", cx); self.dismiss(room, cx) }
        }
    }
}

/// Brings the names of the contacts up to date, away from the window. True when there are none because nobody allowed it.
pub fn names() -> bool {
    use bruh_core::inbox::people::{People, know};
    // A script has only those it is given: never the ones of this computer.
    if cfg!(feature = "puppet") {
        if let Some(all) = std::env::var_os("BRUH_INBOX_NAMES") { know(Some(People::of(all.to_string_lossy().split(';').filter_map(|p| p.split_once('=')).map(|(a, n)| (a.to_owned(), n.to_owned()))))); }
        return false;
    }
    #[cfg(target_os = "macos")]
    match bruh_system::contacts() {
        bruh_system::Contacts::Denied => { know(None); return true; }
        bruh_system::Contacts::Same => {}
        bruh_system::Contacts::Fresh(all) => know(Some(People::of(all))),
    }
    #[cfg(not(target_os = "macos"))]
    let _ = know;
    false
}

#[cfg(test)]
mod tests {
    // Named one by one: a glob would bring the `test` of GPUI over the usual one.
    use super::{Heed, Item, Source};
    use bruh_core::inbox::Message;
    fn chat(id: &str, said: &[(bool, f64)]) -> Item { Item { id: id.into(), source: Source::IMessage, talk: said.iter().map(|(mine, date)| Message { mine: *mine, date: *date, ..Message::default() }).collect::<Vec<_>>().into(), ..Item::default() } }
    fn ids(all: Vec<&Item>) -> Vec<&str> { all.into_iter().map(|i| i.id.as_str()).collect() }

    #[test]
    fn only_what_comes_after_is_told_and_once() {
        let mut heed = Heed::default();
        let old = [chat("a", &[(false, 90.0)]), chat("b", &[(false, 80.0)])];
        assert!(heed.fresh(Source::IMessage, &old, 100.0).is_empty());
        let new = [chat("a", &[(false, 90.0), (false, 110.0)]), chat("b", &[(false, 80.0)]), chat("c", &[(false, 111.0)])];
        assert_eq!(ids(heed.fresh(Source::IMessage, &new, 112.0)), ["a", "c"]);
        assert!(heed.fresh(Source::IMessage, &new, 113.0).is_empty());
        // One's own is not news, nor what was answered from the phone, nor a history that comes late.
        let more = [chat("a", &[(false, 110.0), (true, 120.0)]), chat("b", &[(false, 121.0), (true, 122.0)]), chat("d", &[(false, 50.0)])];
        assert!(heed.fresh(Source::IMessage, &more, 123.0).is_empty());
        // What took longer on its way than another is told too.
        assert_eq!(ids(heed.fresh(Source::IMessage, &[chat("a", &[(true, 120.0), (false, 130.0)]), chat("d", &[(false, 125.0)])], 131.0)), ["a", "d"]);
        // Linked again, its past is not news.
        heed.forget(Source::IMessage);
        assert!(heed.fresh(Source::IMessage, &[chat("a", &[(false, 140.0)])], 150.0).is_empty());
    }
}
