//! What is left from one turn to the next, in the environment of a conversation or a group and in the panel of an agent: what is
//! pending, what waits for the user, the alarms and the rounds. What is done with it is in `bruh_core::pace`.
use crate::{feel::{RowLight, row, rows as lit}, look::*, room::Room, sides, typing::menu::{self, Entry}};
use bruh_core::{crew::{ASKS, owner}, pace::{Duty, On, Stage, Wake}, routine};
use gpui::{prelude::*, *};

/// The list of what is in front: of an agent in its chat, or of the conversation.
pub fn list(room: &Room) -> Option<String> { room.parts.sides.agent.as_ref().map(|a| format!("{ASKS}{a}")).or_else(|| room.chat.clone()) }

/// Every how long, as it is chosen and as it is told.
pub(super) fn beat(minutes: u32) -> String {
    match minutes { 0 => t!("Nunca").into(), 60 => t!("Cada hora").into(), 1_440 => t!("Cada día").into(), m if m % 60 == 0 => tf!("Cada {n} horas", n = m / 60), m => tf!("Cada {n} minutos", n = m) }
}
/// The menu of the rounds, for the form of a group and the one of an agent.
pub(super) fn beats(now: u32, me: WeakEntity<Room>, set: fn(&mut Room, u32)) -> Vec<Entry> {
    bruh_core::pace::BEATS.into_iter().map(|m| { let me = me.clone(); Entry::row(beat(m), move |_, cx| { let _ = me.update(cx, |room, cx| { set(room, m); cx.notify(); }); }).on(m == now) }).collect()
}
/// An hour of today, or the day of another.
fn when(at: f64) -> String { let today = routine::midnight(); if (today..today + 86_400.0).contains(&at) { routine::at_hour(at) } else { routine::at_day(at) } }

struct Seen { duties: Vec<Duty>, wakes: Vec<Wake>, names: Vec<(String, String)>, beat: u32, paused: bool, can: bool }
fn read(room: &Room, list: &str) -> Seen {
    room.desk.read(|s| Seen {
        duties: s.pace.left(list).into_iter().cloned().collect(),
        wakes: s.pace.wakes.iter().filter(|w| bruh_core::pace::list_of(&w.who) == list).cloned().collect(),
        names: s.crew.members.iter().map(|m| (m.profile.id.clone(), m.profile.name.clone())).collect(),
        beat: s.beat_of(list), paused: s.paused(list), can: s.can_round(list),
    })
}
fn mark(d: &Duty) -> &'static str { match (&d.state, &d.on) { (Stage::Claimed, _) => "play", (Stage::Waiting, On::User) => "hand", (Stage::Waiting, _) => "hourglass", _ if d.every > 0 => "repeat", _ => "circle" } }

/// Nothing when nothing is left there.
pub fn place(room: &mut Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    let list = list(room)?;
    let seen = read(room, &list);
    if seen.duties.is_empty() && seen.wakes.is_empty() { return None; }
    let l = Look::of(cx);
    let light = room.parts.crew.duties.get_or_insert_with(|| cx.new(|_| RowLight::new(f32::from(crate::look::corner::ROW)))).clone();
    let name = |id: &str| seen.names.iter().find(|n| n.0 == id).map(|n| n.1.clone()).unwrap_or_default();
    let now_list = list.clone();
    let head = div().h(px(29.0)).flex().items_center().px(px(8.0)).text_size(px(13.0)).line_height(px(17.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Pendientes")).child(div().flex_1())
        .when(seen.can, |d| d.child(sides::action("pending-round", "refresh-cw", t!("Hacer una ronda ahora"), false, cx).size(px(24.0)).mr(px(-4.0)).on_click(cx.listener(move |room, _, _, cx| { room.desk.round_now(&now_list); cx.notify(); }))));
    let line = |id: SharedString, icon: &'static str, strong: bool, title: String, under: String, whole: String| {
        use crate::speech::tip::Named as _;
        row(&light, id).w_full().flex_none().min_h(px(if under.is_empty() { 34.0 } else { 46.0 })).py(px(5.0)).px(px(8.0)).flex().items_start().gap(px(10.0)).rounded(crate::look::corner::ROW).cursor_pointer().active(move |s| s.bg(l.ink.opacity(0.1)))
            .child(div().w(px(18.0)).h(px(18.0)).flex_none().flex().items_center().justify_center().child(glyph(icon, 15.0, if strong { l.ink } else { l.soft })))
            .child(div().flex_1().min_w_0().flex().flex_col()
                .child(div().text_size(px(13.0)).line_height(px(17.0)).line_clamp(2).text_ellipsis().when(strong, |d| d.font_weight(FontWeight::MEDIUM)).child(title))
                .children((!under.is_empty()).then(|| div().min_w_0().truncate().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(under))))
            .when(!whole.is_empty(), |d| d.says(whole, ""))
    };
    let mut all: Vec<AnyElement> = vec![];
    for d in &seen.duties {
        let mine = d.needs_user();
        let claimed = d.claimed();
        let state = match (&d.state, &d.on) {
            (Stage::Claimed, _) if !d.review.is_empty() => tf!("En revisión por {who}", who = d.review),
            (Stage::Claimed, _) if !d.owner.is_empty() => tf!("Reclamado por {who}", who = d.owner),
            (Stage::Claimed, _) => t!("Reclamado").to_owned(),
            (Stage::Waiting, On::User) => t!("Te espera").to_owned(),
            (Stage::Waiting, On::Agent(a)) => tf!("Espera a {names}", names = name(a)),
            (Stage::Waiting, On::Outside) => t!("En espera").into(),
            _ if d.every > 0 => beat(d.every),
            _ => String::new(),
        };
        let who = if d.agent.is_empty() { String::new() } else { name(&d.agent) };
        let urgent = if d.high { t!("Urgente") } else { "" };
        let under = [who.as_str(), state.as_str(), urgent].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ");
        let (to, key) = (list.clone(), d.id.clone());
        all.push(line(SharedString::from(format!("duty-{}", d.id)), mark(d), mine || claimed || d.high, d.title.clone(), under, if d.title.chars().count() > 56 { format!("{}\n{}", d.title, d.note).trim().to_owned() } else { d.note.clone() }).on_click(cx.listener(move |_, e: &ClickEvent, window, cx| {
            let me = cx.weak_entity();
            let set = |words: &'static str, icon: &'static str, state: Stage| { let (me, to, key) = (me.clone(), to.clone(), key.clone()); Entry::row(words, move |_, cx| { let _ = me.update(cx, |room, cx| { room.desk.settle_duty(&to, &key, state); cx.notify(); }); }).sf(icon, icon) };
            // What the user had to do is done by the user, and what it held up goes on.
            let goes = { let (me, to, key) = (me.clone(), to.clone(), key.clone()); Entry::row(t!("Ya lo hice, sigue"), move |_, cx| { let _ = me.update(cx, |room, cx| { room.desk.resume_duty(&to, &key); cx.notify(); }); }).sf("play", "play") };
            let release = { let (me, to, key) = (me.clone(), to.clone(), key.clone()); Entry::row(t!("Liberar"), move |_, cx| { let _ = me.update(cx, |room, cx| { room.desk.release_duty(&to, &key); cx.notify(); }); }).sf("undo", "rotate-ccw") };
            let mut rows = if mine { vec![goes] } else if claimed { vec![release] } else { vec![] };
            rows.extend([set(t!("Hecho"), "check", Stage::Done), set(t!("Descartar"), "x", Stage::Dropped)]);
            menu::open(rows, Bounds::new(e.position(), size(px(1.0), px(1.0))), true, window, cx);
        })).into_any_element());
    }
    for w in &seen.wakes {
        let who = w.who.strip_prefix(ASKS).map(owner).filter(|_| !list.starts_with(ASKS)).map(name).unwrap_or_default();
        let under = [who, when(w.at)].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ");
        let key = w.id.clone();
        all.push(line(SharedString::from(format!("wake-{}", w.id)), "clock", false, w.note.clone(), under, String::new()).on_click(cx.listener(move |_, e: &ClickEvent, window, cx| {
            let (me, key) = (cx.weak_entity(), key.clone());
            menu::open(vec![Entry::row(t!("Quitar la alarma"), move |_, cx| { let _ = me.update(cx, |room, cx| { room.desk.drop_alarm(&key); cx.notify(); }); }).sf("x", "x")], Bounds::new(e.position(), size(px(1.0), px(1.0))), true, window, cx);
        })).into_any_element());
    }
    let foot = (seen.beat > 0).then(|| div().px(px(8.0)).pt(px(4.0)).text_size(px(11.0)).line_height(px(15.0)).text_color(l.soft)
        .child(if seen.paused { t!("Rondas en pausa hasta que escribas").to_owned() } else { tf!("Ronda: {when}", when = beat(seen.beat).to_lowercase()) }));
    Some(div().w_full().flex_none().flex().flex_col().child(head).child(lit(&light, l.ink.opacity(0.06)).w_full().flex().flex_col().children(all)).children(foot).into_any_element())
}
#[cfg(test)]
mod tests {
    use super::{Duty, On, Stage, mark};
    #[test]
    fn what_waits_for_the_user_has_a_mark_of_its_own() {
        let duty = |state, on, every| Duty { state, on, every, ..Duty::default() };
        assert_eq!([duty(Stage::Waiting, On::User, 0), duty(Stage::Waiting, On::Outside, 0), duty(Stage::Open, On::Outside, 60), duty(Stage::Open, On::Outside, 0)].each_ref().map(mark), ["hand", "hourglass", "repeat", "circle"]);
    }
}
