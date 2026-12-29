//! What leaves by Messages: it is in the conversation from the moment it is sent, one goes after another, and what could not leave
//! comes back to its field. Pressing send in that very conversation is the yes: nothing else is asked.
use super::*;
use bruh_core::inbox::Message;

/// One on its way.
struct Going { n: u64, item: String, message: Message, /// Messages has it: the next read brings it.
    left: bool }
struct Letter { n: u64, item: String, address: String, words: String }

#[derive(Default)]
pub struct Post {
    going: Vec<Going>, made: u64, line: Option<mpsc::UnboundedSender<Letter>>,
    /// The messages of the database that already stood for one of these.
    landed: HashSet<String>,
}
impl Post {
    /// Which of them Messages had before it was read again.
    pub fn left(&self) -> Vec<u64> { self.going.iter().filter(|g| g.left).map(|g| g.n).collect() }
    /// What was just read says some of them itself; the others are put in it.
    pub fn settle(&mut self, items: &mut [Item], left: &[u64]) {
        let landed = &mut self.landed;
        self.going.retain(|g| {
            if left.contains(&g.n) { return false; }
            let Some(item) = items.iter().find(|i| i.id == g.item) else { return true };
            let Some(m) = item.talk.iter().find(|m| m.mine && m.date >= g.message.date - 2.0 && m.text == g.message.text && !landed.contains(&m.id)) else { return true };
            landed.insert(m.id.clone());
            false
        });
        // Each at its time: after an answer that came meanwhile, it would look as if that had been answered.
        for g in &self.going { if let Some(item) = items.iter_mut().find(|i| i.id == g.item) {
            let talk = Arc::make_mut(&mut item.talk);
            let at = talk.iter().rposition(|m| m.date <= g.message.date).map_or(0, |i| i + 1);
            talk.insert(at, g.message.clone());
        } }
    }
}

pub fn send(room: &mut Room, item: &Item, window: &mut Window, cx: &mut Context<Room>) {
    let Some(field) = room.parts.inbox.detail.as_ref().and_then(|d| d.drafts.get(&item.id)).map(|d| d.0.clone()) else { return };
    let words = field.read(cx).value().trim().to_owned();
    if words.is_empty() || !item.answers() { return; }
    let line = room.parts.inbox.post.line.clone().unwrap_or_else(|| open(room, window, cx));
    field.update(cx, |f, cx| f.set_value("", window, cx));
    let s = &mut room.parts.inbox;
    if let Some(d) = s.detail.as_mut() { d.errors.remove(&item.id); d.auto = false; }
    s.post.made += 1;
    let n = s.post.made;
    // As the database will say it, so that one is known by the other.
    let message = Message { id: format!("yendo-{n}"), mine: true, text: local::clean(&words), date: now(), sms: item.talk.last().is_some_and(|m| m.sms), ..Message::default() };
    if let Some(item) = s.found.get_mut(&Source::IMessage).and_then(|all| all.iter_mut().find(|i| i.id == item.id)) { Arc::make_mut(&mut item.talk).push(message.clone()); }
    s.post.going.push(Going { n, item: item.id.clone(), message, left: false });
    // To the address of the conversation as Messages has it: a number told apart from its country could reach a stranger.
    let _ = line.unbounded_send(Letter { n, item: item.id.clone(), address: item.address.clone(), words });
    if s.marks.open(std::slice::from_ref(item), now()) { keep(&room.parts.inbox, cx); }
    cx.notify();
}

/// They leave in the order they were written, each once the one before is known to have left or not.
fn open(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> mpsc::UnboundedSender<Letter> {
    let (line, mut waiting) = mpsc::unbounded::<Letter>();
    room.parts.inbox.post.line = Some(line.clone());
    cx.spawn_in(window, async move |this, cx| while let Some(letter) = waiting.next().await {
        let (words, address) = (letter.words.clone(), letter.address.clone());
        let done = cx.background_executor().spawn(async move {
            // A script never sends anything.
            if cfg!(feature = "puppet") { return if words.starts_with("falla") { Err("De prueba: no salió.".to_owned()) } else { Ok(false) }; }
            daily::desk().message(&words, &address)
        }).await;
        if this.update_in(cx, |room, window, cx| went(room, &letter, done, window, cx)).is_err() { return; }
    }).detach();
    line
}
fn went(room: &mut Room, letter: &Letter, done: Result<bool, String>, window: &mut Window, cx: &mut Context<Room>) {
    let s = &mut room.parts.inbox;
    match done {
        Ok(true) => {
            if let Some(g) = s.post.going.iter_mut().find(|g| g.n == letter.n) { g.left = true; }
            read_one(room, Source::IMessage, cx);
        }
        // It stays in sight as it was written, and is known to be there when the database says so.
        Ok(false) => if !cfg!(feature = "puppet") && s.post.going.iter().any(|g| g.n == letter.n) { say(room, t!("No pude comprobar que Mensajes lo enviara.").into(), None, cx); },
        Err(why) => {
            s.post.going.retain(|g| g.n != letter.n);
            let id = format!("yendo-{}", letter.n);
            if let Some(item) = s.found.get_mut(&Source::IMessage).and_then(|all| all.iter_mut().find(|i| i.id == letter.item)) { Arc::make_mut(&mut item.talk).retain(|m| m.id != id); }
            let mut told = false;
            if let Some(d) = s.detail.as_mut() {
                told = d.ids.contains(&letter.item);
                d.errors.insert(letter.item.clone(), why.clone());
                if let Some(field) = d.drafts.get(&letter.item).map(|d| d.0.clone()) {
                    // Before what was begun meanwhile, if anything was.
                    let now = field.read(cx).value().to_string();
                    let words = if now.trim().is_empty() { letter.words.clone() } else { format!("{}\n{now}", letter.words) };
                    field.update(cx, |f, cx| f.set_value(words, window, cx));
                }
            }
            if !told { say(room, why, None, cx); }
            read_one(room, Source::IMessage, cx);
        }
    }
    cx.notify();
}

#[cfg(test)]
mod tests {
    // Named one by one: a glob would bring the `test` of GPUI over the usual one.
    use super::{Going, Item, Message, Post, Source};
    fn mine(id: &str, text: &str, date: f64) -> Message { Message { id: id.into(), mine: true, text: text.into(), date, ..Message::default() } }
    fn read(talk: Vec<Message>) -> Vec<Item> { vec![Item { id: "imessage:a".into(), source: Source::IMessage, talk: talk.into(), ..Item::default() }] }
    fn texts(items: &[Item]) -> Vec<&str> { items[0].talk.iter().map(|m| m.id.as_str()).collect() }

    #[test]
    fn each_is_seen_once_while_it_goes_and_once_it_is_there() {
        let mut post = Post::default();
        for (n, at) in [(1, 100.0), (2, 101.0)] { post.going.push(Going { n, item: "imessage:a".into(), message: mine(&format!("yendo-{n}"), "ok", at), left: false }); }
        // An «ok» of long ago is not this one.
        let mut items = read(vec![mine("viejo", "ok", 10.0)]);
        post.settle(&mut items, &[]);
        assert_eq!(texts(&items), ["viejo", "yendo-1", "yendo-2"]);
        // The first is there: it does not stand for the second too, now nor when it is read again.
        for _ in 0..2 {
            let mut items = read(vec![mine("a", "ok", 100.4)]);
            post.settle(&mut items, &[]);
            assert_eq!(texts(&items), ["a", "yendo-2"]);
        }
        // What was answered meanwhile stays the last.
        let mut items = read(vec![mine("a", "ok", 100.4), Message { mine: false, ..mine("suyo", "bien", 105.0) }]);
        post.settle(&mut items, &[]);
        assert_eq!(texts(&items), ["a", "yendo-2", "suyo"]);
        // Messages had the second before this read: what was read already says it.
        post.going[0].left = true;
        let left = post.left();
        let mut items = read(vec![mine("a", "ok", 100.4), mine("b", "ok", 101.3)]);
        post.settle(&mut items, &left);
        assert_eq!((texts(&items), post.going.len()), (vec!["a", "b"], 0));
    }
}
