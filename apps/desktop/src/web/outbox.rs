//! The way of the notes to the chat. They are read on the page, each at its own sign; in the bar there is only what sends them and, behind
//! the dots, what is done with all of them. They are sent from here and never from the page, which cannot be trusted with it.
use super::notes::{self, Mark};
use crate::{feel::tap, look::*, room::{Room, Side}, scenery::main_colours, speech::tip::Named as _, typing::menu::{self, Entry}};
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};

/// Nothing while there are no notes.
pub fn tools(room: &Room, cx: &mut Context<Room>) -> Vec<AnyElement> {
    if room.web.notes.is_empty() { return vec![]; }
    let waiting = room.web.notes.waiting().len();
    let mut all = vec![round("web-notes", "ellipsis", t!("Comentarios y cambios"), cx).on_click(cx.listener(|room, e: &ClickEvent, window, cx| {
        let at = Bounds::new(point(e.position().x - px(14.0), e.position().y - px(14.0)), size(px(28.0), px(28.0)));
        menu::open(entries(room, cx), at, true, window, cx);
    })).into_any_element()];
    if waiting > 0 { all.push(sender(waiting, cx).into_any_element()); }
    all
}
fn sender(waiting: usize, cx: &mut Context<Room>) -> impl IntoElement + use<> {
    let (fill, over) = main_colours(cx);
    tap("web-send", move |p, _, _| div().h(px(28.0 * p.scale)).pl(px(11.0 * p.scale)).pr(px(9.0 * p.scale)).flex().items_center().gap(px(6.0)).rounded(crate::look::corner::BUTTON).bg(fill.opacity(1.0 - 0.1 * p.light)).text_color(over).text_size(px(12.5 * p.scale)).font_weight(FontWeight::MEDIUM)
        .child(t!("Al chat")).child(div().text_color(over.opacity(0.65)).child(waiting.to_string())))
        .h(px(28.0)).says(t!("Dejarlos escritos en el mensaje"), "").aria_label(t!("Llevar al chat"))
        .on_click(cx.listener(|room, _, window, cx| leave(room, window, cx)))
}
/// What is done with all of them, and the ones that have no sign in sight: of another page, done, or whose element is gone.
fn entries(room: &Room, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.weak_entity();
    let row = |words: &str, act: fn(&mut Room, &mut Window, &mut Context<Room>)| { let me = me.clone(); Entry::row(words.to_owned(), move |window, cx| { let _ = me.update(cx, |room, cx| act(room, window, cx)); }) };
    let here = room.web.here();
    let mut all = vec![
        row(t!("Enviarlos ya"), |room, window, cx| { let all = room.web.notes.waiting(); send(room, all, window, cx) }).sf("paperplane", "send").enabled(!room.web.notes.waiting().is_empty()),
        row(t!("Deshacer todos los cambios"), |room, _, cx| { room.web.notes.undo_all(); after(room, cx); }).sf("arrow.uturn.backward", "undo-2").enabled(room.web.notes.counts().1 > 0),
    ];
    let listed = room.web.notes.listed(&here);
    let away: Vec<&&Mark> = listed.iter().filter(|m| !m.done && (m.lost || m.page != notes::page(&here))).collect();
    if !away.is_empty() { all.push(Entry::header(t!("Fuera de la vista"))); }
    all.extend(away.into_iter().map(|m| { let (me, n) = (me.clone(), m.n); Entry::row(title(m), move |window, cx| { let _ = me.update(cx, |room, cx| { let done = room.web.point(n, window); room.say(done, cx); }); }).note(if m.lost { t!("Ya no está en la página").to_owned() } else { m.page.clone() }) }));
    let done: Vec<&&Mark> = listed.iter().filter(|m| m.done).collect();
    if !done.is_empty() { all.push(Entry::more(t!("Resueltos"), done.into_iter().map(|m| { let (me, n) = (me.clone(), m.n); Entry::row(title(m), move |_, cx| { let _ = me.update(cx, |room, cx| { room.web.notes.resolve(n, false); after(room, cx); }); }).note(t!("Volver a abrirlo")) }).collect()).sf("checkmark", "check")); }
    all
}
fn title(m: &Mark) -> String {
    let said = if !m.comment.is_empty() { &m.comment } else if !m.name.is_empty() { &m.name } else { &m.tag };
    let short: String = said.chars().map(|c| if c == '\n' { ' ' } else { c }).take(44).collect();
    format!("{}. {short}{}", m.n, if said.chars().count() > 44 { "…" } else { "" })
}

/// The page follows what was done to its notes here.
fn after(room: &mut Room, cx: &mut Context<Room>) { room.web.show(None); cx.notify(); }
/// Sends them to the chat, or into a new one. What was being written in its field stays there.
pub fn send(room: &mut Room, these: Vec<u32>, window: &mut Window, cx: &mut Context<Room>) {
    if these.is_empty() { return; }
    let words = room.web.notes.request(&these);
    let id = match &room.chat { Some(id) => id.clone(), None => { let id = room.desk.start(room.new.clone()); room.chat = Some(id.clone()); id } };
    room.body.chimes.play(if room.live() { Chime::Queue } else { Chime::Send });
    room.desk.send_with(&id, &words, vec![]);
    room.web.notes.sent(&these);
    room.side = Some(Side::Web);
    after(room, cx);
    room.changed(window, cx);
}
/// Leaves them written in the field, to go on writing before sending.
pub fn leave(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let these = room.web.notes.waiting();
    write(room, &these, window, cx);
}
/// The button of the card: what is being pointed at goes to the field, with what was said of it or alone. It is only written there, so
/// a page that managed to press it would send nothing.
pub fn add(room: &mut Room, said: &serde_json::Value, window: &mut Window, cx: &mut Context<Room>) {
    room.web.notes.save(said);
    if let Some(n) = room.web.notes.of(said) { return write(room, &[n], window, cx); }
    let Some(bare) = notes::Mark::read(said) else { return };
    let words = notes::brief(&[&bare], &room.fields.text.read(cx).value());
    room.picked(&words, window, cx);
    after(room, cx);
}
fn write(room: &mut Room, these: &[u32], window: &mut Window, cx: &mut Context<Room>) {
    let all: Vec<&Mark> = these.iter().filter_map(|n| room.web.notes.get(*n)).collect();
    if all.is_empty() { return; }
    let words = notes::brief(&all, &room.fields.text.read(cx).value());
    room.picked(&words, window, cx);
    room.web.notes.sent(these);
    after(room, cx);
}
/// Puppet: the menu of the dots, where its button would leave it.
#[cfg(feature = "puppet")]
pub fn order(room: &Room, window: &mut Window, cx: &mut Context<Room>) { menu::open(entries(room, cx), Bounds::new(point(px(1050.0), px(48.0)), size(px(28.0), px(28.0))), true, window, cx) }
