//! Other conversations named in what is written: dragged from the bar, chosen with «@» or said as «el hilo …». The text is all there
//! is to know which ones go, so a draft that comes back brings them; here is only what the text cannot say.
use super::controls;
use crate::{look::*, pulls::field::Spot, room::Room, speech::tip::Named as _};
use bruh_core::{crew, desk::Status, model::{Linked, Role}};
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};
use gpui_component::input::TextDecoration;
use std::{collections::HashMap, ops::Range};

#[derive(Default)]
pub struct State {
    /// What was written for each one that was chosen: two may be called the same.
    picked: HashMap<String, String>,
    /// The ones the user said whether to wait for.
    wait: HashMap<String, bool>,
    spots: Vec<Spot>,
}
/// One of them in the text. `under` is the sign that gives its place to the icon.
struct Found { range: Range<usize>, under: Option<Range<usize>>, id: String, title: String }

/// The longest a name gets in the text: whole words.
const LONG: usize = 40;
/// How a conversation is called in a message.
pub fn label(title: &str) -> String {
    let clean = title.replace('@', "").split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= LONG { return clean; }
    let head: String = clean.chars().take(LONG).collect();
    let head = head.rsplit_once(' ').map_or(head.as_str(), |h| h.0);
    head.trim_end_matches([',', '.', ':', ';', '(', '-']).trim_end().to_owned()
}
/// Where what follows «el hilo», «la sesión» or «el thread» begins.
fn spoken(text: &str) -> Vec<usize> {
    const WORDS: [&str; 10] = ["hilo", "sesion", "conversacion", "thread", "tread", "session", "conversation", "chat", "会话", "对话"];
    text.split_word_bounds_by_space().filter(|(_, w)| WORDS.contains(&crew::key(w).as_str())).filter_map(|(at, w)| {
        let rest = &text[at + w.len()..];
        let gap = rest.len() - rest.trim_start_matches([' ', '\u{a0}']).len();
        (gap > 0 && gap < rest.len()).then_some(at + w.len() + gap)
    }).collect()
}
trait Words { fn split_word_bounds_by_space(&self) -> impl Iterator<Item = (usize, &str)>; }
impl Words for str {
    fn split_word_bounds_by_space(&self) -> impl Iterator<Item = (usize, &str)> { self.split_whitespace().map(move |w| (w.as_ptr() as usize - self.as_ptr() as usize, w)) }
}
const OPENS: [char; 6] = ['«', '"', '“', '\'', '‘', '「'];
const CLOSES: [char; 6] = ['»', '"', '”', '\'', '’', '」'];
/// How much of the text that name takes, if it begins with it as whole words.
fn begins(text: &str, name: &str) -> Option<usize> {
    let mut rest = text.char_indices();
    for wanted in name.chars() { if crew::key(&rest.next()?.1.to_string()) != crew::key(&wanted.to_string()) { return None; } }
    let (end, next) = rest.next().map_or((text.len(), None), |(n, c)| (n, Some(c)));
    next.is_none_or(|c| !c.is_alphanumeric()).then_some(end)
}
/// The names said after those words, with quotes or without. Each is the place of one of `names`.
fn said(text: &str, names: &[String]) -> Vec<(Range<usize>, usize)> {
    spoken(text).into_iter().filter_map(|from| {
        let rest = &text[from..];
        let first = rest.chars().next()?;
        if OPENS.contains(&first) {
            let inside = &rest[first.len_utf8()..];
            let (end, close) = inside.char_indices().find(|(_, c)| CLOSES.contains(c) || *c == '\n').filter(|(_, c)| *c != '\n')?;
            let wanted = crew::key(inside[..end].trim());
            // Part of the name is enough when nobody else has it.
            let whole = names.iter().position(|n| crew::key(n) == wanted);
            let one = whole.or_else(|| { let mut like = names.iter().enumerate().filter(|(_, n)| wanted.chars().count() > 3 && crew::key(n).contains(&wanted)); like.next().filter(|_| like.next().is_none()).map(|n| n.0) })?;
            return Some((from..from + first.len_utf8() + end + close.len_utf8(), one));
        }
        names.iter().enumerate().filter(|(_, n)| n.chars().count() > 3).filter_map(|(i, n)| Some((begins(rest, n)?, i))).max_by_key(|f| f.0).map(|(end, i)| (from..from + end, i))
    }).collect()
}
/// What is being typed after «el hilo», while it is not a whole name yet: where it begins and what there is of it.
fn typing(text: &str) -> Option<(usize, &str)> {
    let from = *spoken(text).last()?;
    let typed = text[from..].strip_prefix(OPENS).unwrap_or(&text[from..]);
    (typed.chars().count() > 1 && typed.chars().count() <= LONG && !typed.contains(CLOSES) && !typed.contains(['\n', '@', '/', '#']) && !typed.ends_with(' ')).then_some((from, typed))
}

/// The conversations that can be named here, the last one that moved first.
fn others(room: &Room) -> Vec<(String, String)> {
    room.desk.read(|s| {
        let mut all: Vec<(f64, String, String)> = s.talks().filter(|c| room.chat.as_ref() != Some(&c.id) && !c.title.trim().is_empty()).map(|c| (c.updated, c.id.clone(), c.title.clone())).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all.into_iter().map(|c| (c.1, c.2)).collect()
    })
}
/// Those that are offered: what was typed is only of a conversation when it comes after «el hilo».
pub struct Offered { pub id: String, pub name: String, pub detail: String }
pub fn offered(room: &Room, typed: &str) -> Vec<Offered> {
    // With nothing typed there are enough with the last ones.
    let most = if typed.is_empty() { 5 } else { usize::MAX };
    others(room).into_iter().take(most).map(|(id, title)| { let detail = tf!("Hilo · {state}", state = state(room, &id)); Offered { name: label(&title), id, detail } }).collect()
}
/// What is typed after «el hilo», if some name goes on like that and is not whole.
pub fn typed(room: &Room, text: &str) -> Option<String> {
    let (_, typed) = typing(text)?;
    let wanted = crew::key(typed);
    let names: Vec<String> = others(room).iter().map(|o| crew::key(&label(&o.1))).collect();
    let goes_on = |n: &String| *n != wanted && n.match_indices(&wanted).any(|(at, _)| !n[..at].chars().next_back().is_some_and(char::is_alphanumeric));
    (!names.contains(&wanted) && names.iter().any(goes_on)).then(|| typed.to_owned())
}
/// The draft with what was being typed changed for that one.
pub fn chosen(room: &mut Room, text: &str, id: &str) -> Option<String> {
    let name = label(&room.desk.read(|s| s.chat(id).map(|c| c.title.clone()))?);
    room.parts.typing.linked.picked.insert(name.clone(), id.to_owned());
    Some(match typing(text).filter(|_| crate::crew::mention::token(text).is_none()) { Some((from, _)) => format!("{}@{name} ", &text[..from]), None => crate::crew::mention::chosen(text, &name) })
}
/// Dropped on the field.
pub fn drop(room: &mut Room, id: &str, window: &mut Window, cx: &mut Context<Room>) {
    room.parts.sides.target = None;
    if room.chat.as_deref() == Some(id) { return cx.notify(); }
    let text = room.fields.text.read(cx).value().to_string();
    let Some(title) = room.desk.read(|s| s.chat(id).map(|c| c.title.clone())) else { return };
    if !found(room, &text).iter().any(|f| f.id == id) {
        let name = label(&title);
        room.parts.typing.linked.picked.insert(name.clone(), id.to_owned());
        room.body.chimes.play(Chime::Attach);
        room.fields.write(format!("{}{}@{name} ", text, if text.is_empty() || text.ends_with(char::is_whitespace) { "" } else { " " }), window, cx);
        super::touch::align();
    } else { room.fields.text.update(cx, |f, cx| f.focus(window, cx)); }
    cx.notify();
}

fn found(room: &Room, text: &str) -> Vec<Found> {
    if !text.contains('@') && spoken(text).is_empty() { return vec![]; }
    let mut all = others(room);
    // The one that was chosen goes before another of the same name.
    let picked = &room.parts.typing.linked.picked;
    all.sort_by_key(|(id, title)| picked.get(&label(title)) != Some(id));
    let names: Vec<String> = all.iter().map(|o| label(&o.1)).collect();
    let mut found: Vec<Found> = vec![];
    let mut add = |range: Range<usize>, under: Option<Range<usize>>, i: usize| if !found.iter().any(|f| f.range.start < range.end && range.start < f.range.end) { found.push(Found { range, under, id: all[i].0.clone(), title: all[i].1.clone() }); };
    if text.contains('@') {
        // An agent, a connector or an app of that name goes first, unless the conversation was chosen from the list.
        let taken: Vec<String> = room.desk.read(|s| s.crew.members.iter().map(|m| crew::key(&m.profile.name)).collect::<Vec<_>>()).into_iter()
            .chain(room.desk.connections.connectors().into_iter().map(|c| crew::key(&c.name))).chain(room.body.hands.installed().into_iter().map(|a| crew::key(&a.name))).collect();
        for (range, i) in crate::crew::mention::marks(text, &names) { if picked.contains_key(&names[i]) || !taken.contains(&crew::key(&names[i])) { add(range.clone(), Some(range.start..range.start + 1), i); } }
    }
    // A quote is too narrow to give its place to the icon.
    for (range, i) in said(text, &names) { add(range, None, i); }
    found.sort_by_key(|f| f.range.start);
    found
}
/// The ones that go with those words, each once. None go with what is not a message for the one that answers here.
pub fn all(room: &Room, text: &str) -> Vec<Linked> {
    if room.goal || room.comparing || room.parts.swarm.active || crate::aside::told(text).is_some() || crate::threads::told(text).is_some() || crate::swarm::told(text).is_some() { return vec![]; }
    let found = found(room, text);
    if found.is_empty() || room.desk.read(|s| !s.crew.mentioned(text).is_empty()) { return vec![]; }
    let mut all: Vec<Linked> = vec![];
    for f in found {
        if all.iter().any(|l| l.id == f.id) { continue; }
        let wait = room.parts.typing.linked.wait.get(&f.id).copied().unwrap_or(true) && may_wait(room, &f.id);
        all.push(Linked::new(&f.id, &f.title, if wait { Role::Wait } else { Role::Read }));
    }
    all
}
fn may_wait(room: &Room, id: &str) -> bool { room.desk.read(|s| s.may_wait(room.chat.as_deref(), id)) }
/// The message goes: they go with it.
pub fn sent(room: &mut Room, chat: &str, words: &str) {
    let all = all(room, words);
    for t in &all { room.parts.typing.linked.wait.remove(&t.id); }
    room.desk.bring_threads(chat, words, all);
}

/// How their letters are painted in the field: a pill with its icon in the place of the sign.
pub fn marks(room: &mut Room, text: &str, cx: &App) -> Vec<TextDecoration> {
    let l = Look::of(cx);
    let found = if room.goal || room.comparing { vec![] } else { found(room, text) };
    room.parts.typing.linked.spots = found.iter().map(|f| Spot::new(f.range.clone(), f.under.clone(), "message-circle", l.ink)).collect();
    found.into_iter().flat_map(|f| {
        let from = f.under.as_ref().map_or(f.range.start, |u| u.end);
        let gone = f.under.map(|u| TextDecoration::new(u, HighlightStyle { fade_out: Some(1.0), ..HighlightStyle::default() }));
        gone.into_iter().chain([TextDecoration::new(from..f.range.end, HighlightStyle { color: Some(l.ink), ..HighlightStyle::default() })])
    }).collect()
}
pub fn spots(room: &Room) -> Vec<Spot> { room.parts.typing.linked.spots.clone() }

/// How that one is, in a word or two.
pub fn state(room: &Room, id: &str) -> &'static str {
    use bruh_core::model::Ended;
    room.desk.read(|s| match (s.status(id), s.over(id)) {
        (Status::Working, _) => t!("Trabajando"),
        (Status::Waiting, _) => t!("Te necesita"),
        (_, None) => t!("Tiene algo pendiente"),
        (_, Some(Ended::Well)) => t!("Terminó"),
        (_, Some(Ended::Badly)) => t!("No pudo terminar"),
        (_, Some(Ended::Stopped)) => t!("Se detuvo"),
        (_, Some(Ended::Gone)) => t!("Ya no está"),
    })
}
/// Over the field, one line for each: what it is and whether it is waited for.
pub fn view(room: &Room, text: &str, cx: &mut Context<Room>) -> Option<Div> {
    let all = all(room, text);
    if all.is_empty() { return None; }
    let l = Look::of(cx);
    let wide = f32::from(room.parts.typing.composer_at.get().size.width);
    let tight = wide > 0.0 && wide < 600.0;
    Some(div().flex().flex_col().gap(px(2.0)).pb(px(2.0)).children(all.into_iter().map(|t| {
        let me = cx.entity().downgrade();
        let (id, gone) = (t.id.clone(), t.id.clone());
        let how: AnyElement = if may_wait(room, &t.id) {
            let wait = t.role == Role::Wait;
            Choices::new(vec![
                (format!("link-wait {id}").into(), if tight { t!("Esperar") } else { t!("Esperar a que termine") }.into(), wait),
                (format!("link-read {id}").into(), if tight { t!("Leer") } else { t!("Solo leerlo") }.into(), !wait),
            ]).on_change(move |n, _, cx| { let _ = me.update(cx, |room, cx| { room.parts.typing.linked.wait.insert(id.clone(), *n == 0); cx.notify(); }); }).into_any_element()
        } else { div().flex_none().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(t!("Se lee")).into_any_element() };
        div().h(px(28.0)).pl(px(4.0)).flex().items_center().gap(px(7.0))
            .child(glyph("message-circle", 15.0, l.ink))
            .child(div().min_w_0().truncate().text_size(px(12.5)).line_height(px(16.0)).font_weight(FontWeight::MEDIUM).child(t.title.clone()))
            .child(div().flex_none().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(state(room, &t.id)))
            .child(div().flex_1()).child(how)
            .child(controls::hover(SharedString::from(format!("unlink {gone}")), 22.0, transparent_black(), move |p| controls::sym("x", 13.0 * p.scale, l.soft), cx).says(t!("Quitar"), "").aria_label(SharedString::from(tf!("Quitar {name}", name = t.title)))
                .on_click(cx.listener(move |room, _, window, cx| take_out(room, &gone, window, cx))))
    })))
}
/// Its name goes from the text, wherever it is.
fn take_out(room: &mut Room, id: &str, window: &mut Window, cx: &mut Context<Room>) {
    let mut text = room.fields.text.read(cx).value().to_string();
    for f in found(room, &text).into_iter().rev().filter(|f| f.id == id) {
        let end = f.range.end + text[f.range.end..].starts_with(' ') as usize;
        text.replace_range(f.range.start..end, "");
    }
    room.fields.write(text, window, cx);
    cx.notify();
}

#[cfg(test)]
mod tests {
    use super::{label, said, typing};
    #[test]
    fn a_name_is_whole_words_and_not_too_long() {
        assert_eq!(label("Medidor  del\nmicrófono"), "Medidor del micrófono");
        assert_eq!(label("Corregir el foco del campo (y también, el salto de línea)"), "Corregir el foco del campo (y también");
        assert_eq!(label("avisa a @ana"), "avisa a ana");
    }
    #[test]
    fn it_is_named_after_saying_that_it_is_a_thread() {
        let names = ["Medidor del micrófono", "Medidor", "Ondas"].map(String::from);
        let found = |text: &str| said(text, &names).into_iter().map(|(r, i)| (text[r].to_owned(), i)).collect::<Vec<_>>();
        assert_eq!(found("espera a que acabe el hilo «medidor del microfono» y corre"), [("«medidor del microfono»".to_owned(), 0)]);
        assert_eq!(found("el tread \"ondas\""), [("\"ondas\"".to_owned(), 2)]);
        assert_eq!(found("la sesión Medidor del micrófono, cuando termine"), [("Medidor del micrófono".to_owned(), 0)]);
        assert_eq!(found("la sesión «del micrófono»"), [("«del micrófono»".to_owned(), 0)], "una parte que solo tiene ese");
        assert!(found("el hilo «medi»").is_empty(), "dos empiezan así");
        assert!(found("cose con hilo rojo").is_empty() && found("Medidor").is_empty() && found("el hilo Medidores").is_empty() && found("el hilo «sin cerrar").is_empty());
    }
    #[test]
    fn what_follows_is_what_is_being_typed() {
        assert_eq!((typing("espera al hilo med"), typing("el hilo «med")), (Some((15, "med")), Some((8, "med"))));
        assert_eq!((typing("el hilo "), typing("el hilo m"), typing("el hilo «med»"), typing("el hilo med "), typing("nada")), (None, None, None, None, None));
    }
}
