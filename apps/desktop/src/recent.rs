//! `⌃ Tab`: a tap goes back to the conversation before this one; held, the ones used last are seen with what each says, and
//! letting go opens the one lit.
use crate::{feel::{Moving, glide}, hotkeys::{self, Act, Keys}, look::*, room::Room, stage::Page};
use bruh_core::{desk::Status, model::{Client, now}};
use gpui::{prelude::*, *};
use std::time::{Duration, Instant};

actions!(recent, [Next, Back]);

/// How many are offered, and how tall each is with its gap.
const MOST: usize = 7;
const TALL: f32 = 48.0;
/// A tap ends before this, so nothing flashes for it.
const WAIT: Duration = Duration::from_millis(170);

#[derive(Default)]
pub struct State { used: Vec<String>, open: Option<Open> }
#[derive(Clone, PartialEq)]
struct Row { id: String, title: String, line: String, place: Option<String>, updated: f64, status: Status, client: Client }
impl State { pub fn shown(&self) -> bool { self.open.as_ref().is_some_and(|o| o.seen) } }
struct Open { all: Vec<Row>, at: usize, since: Instant, spot: Moving, seen: bool, /// Shown for a picture: no key is held.
    fixed: bool }

/// The open one goes before the others.
pub fn used(room: &mut Room, id: &str) { let all = &mut room.parts.recent.used; all.retain(|u| u != id); all.insert(0, id.into()); all.truncate(40); }

/// The ones used in this session in their order, and then the rest by when they were last written.
fn order(used: &[String], mut all: Vec<Row>) -> Vec<Row> {
    let place = |r: &Row| used.iter().position(|u| *u == r.id).unwrap_or(usize::MAX);
    all.sort_by(|a, b| place(a).cmp(&place(b)).then(b.updated.total_cmp(&a.updated)));
    all.truncate(MOST);
    all
}
fn rows(room: &Room) -> Vec<Row> {
    let all = room.desk.read(|s| s.talks().map(|c| {
        let last = c.items.iter().rev().find(|i| !i.text.trim().is_empty());
        // What it is doing says more than what it said before.
        let live = s.live.get(&c.id).and_then(|l| if l.draft.trim().is_empty() { l.steps.iter().rev().find(|s| !s.title.is_empty()).map(|s| s.title.clone()) } else { Some(l.draft.clone()) });
        let line = live.or_else(|| last.map(|i| i.text.clone())).unwrap_or_default();
        Row {
            id: c.id.clone(), title: if c.title.is_empty() { t!("Conversación").into() } else { c.title.clone() }, line: plain(&line),
            place: c.project.as_deref().map(crate::remote::name_of), updated: c.updated, status: s.status_of(c), client: last.and_then(|i| i.client).unwrap_or(c.engine.client),
        }
    }).collect());
    order(&room.parts.recent.used, all)
}
/// One line without the marks of the text.
fn plain(text: &str) -> String {
    let line = text.lines().map(|l| l.trim_start_matches(['#', '>', '-', '*', ' '])).find(|l| !l.trim().is_empty() && !l.starts_with("```")).unwrap_or("");
    line.replace(['*', '`'], "").chars().take(160).collect()
}
/// Where the light starts: the one before the open one, or the open one when another page covers it.
fn first(count: usize, on: Option<usize>, covered: bool, back: bool) -> usize {
    if back { return count - 1; }
    if covered || on.is_none() { 0 } else { 1 % count }
}

fn press(room: &mut Room, back: bool, window: &mut Window, cx: &mut Context<Room>) {
    if let Some(open) = &mut room.parts.recent.open {
        open.at = (open.at + if back { open.all.len() - 1 } else { 1 }) % open.all.len();
        open.seen = true;
        return cx.notify();
    }
    let all = rows(room);
    if all.is_empty() { return; }
    let on = room.chat.as_ref().and_then(|id| all.iter().position(|r| r.id == *id));
    let at = first(all.len(), on, room.parts.stage.page != Page::Chat, back);
    room.parts.recent.open = Some(Open { spot: Moving::new(at as f32 * TALL), all, at, since: Instant::now(), seen: false, fixed: false });
    // Some keys with nothing to hold, as F6: then there is only the tap.
    if !held(window.modifiers()) { return take(room, window, cx); }
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(WAIT).await;
        let _ = this.update(cx, |room, cx| if let Some(open) = room.parts.recent.open.as_mut().filter(|o| o.since.elapsed() >= WAIT) { open.seen = true; cx.notify(); });
    }).detach();
}
fn held(now: Modifiers) -> bool {
    let Some(Keys { ctrl, alt, cmd, .. }) = hotkeys::of(Act::Recent) else { return false };
    ctrl && now.control || alt && now.alt || cmd && now.platform
}
fn take(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some(open) = room.parts.recent.open.take() else { return };
    if let Some(row) = open.all.get(open.at) { room.show(Some(row.id.clone()), window, cx); }
    cx.notify();
}
/// Letting go of the keys opens the one lit.
pub fn loosened(room: &mut Room, now: Modifiers, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.recent.open.as_ref().is_some_and(|o| !o.fixed) && !held(now) { take(room, window, cx); }
}
/// Escape leaves everything as it was. `true` when there was something to leave.
pub fn leave(room: &mut Room, cx: &mut Context<Room>) -> bool { let was = room.parts.recent.open.take().is_some(); if was { cx.notify(); } was }

pub fn install(cx: &mut App) {
    cx.on_action(|_: &Next, cx| crate::shortcuts::ask(cx, |room, window, cx| press(room, false, window, cx)));
    cx.on_action(|_: &Back, cx| crate::shortcuts::ask(cx, |room, window, cx| press(room, true, window, cx)));
}

pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    // Another app took the keyboard: the keys are let go of there, and here nobody hears it.
    if room.parts.recent.open.as_ref().is_some_and(|o| !o.fixed) && !window.is_window_active() { room.parts.recent.open = None; }
    let open = room.parts.recent.open.as_mut().filter(|o| o.seen)?;
    let goal = open.at as f32 * TALL;
    if cx.reduce_motion() { open.spot.jump(goal) } else { open.spot.to(goal, glide()) }
    if open.spot.moving() { window.request_animation_frame(); }
    let (spot, all, at, time) = (open.spot.value(), open.all.clone(), open.at, now());
    let lines: Vec<AnyElement> = all.into_iter().enumerate().map(|(i, r)| {
        let mark = if r.status == Status::Idle {
            crate::speech::brand::logo(Some(r.client), 16.0).into_any_element()
        } else {
            let shape = if r.status == Status::Working { room.desk.read(|s| crate::speech::matrix::Shape::from_chat(s, &r.id)) } else { crate::speech::matrix::Shape::Thinking };
            crate::sides::state_mark_shape(&format!("recent {}", r.id), &r.status, shape, cx)
        };
        div().id(("recent", i)).h(px(TALL - 2.0)).px(px(10.0)).flex().flex_none().items_center().gap(px(10.0)).cursor_pointer()
            .child(div().w(px(18.0)).flex_none().flex().justify_center().child(mark))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
                .child(div().flex().items_center().gap(px(6.0)).child(div().min_w_0().truncate().text_size(px(13.0)).line_height(px(16.0)).font_weight(if i == at { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).child(r.title))
                    .children(r.place.map(|p| div().flex_shrink(3.0).min_w_0().truncate().text_size(px(11.0)).line_height(px(16.0)).text_color(l.soft).child(p))))
                .child(div().truncate().text_size(px(11.5)).line_height(px(15.0)).text_color(l.soft).child(r.line)))
            .child(div().flex_none().text_size(px(10.5)).text_color(l.soft).child(crate::sides::list::ago(r.updated, time)))
            .on_mouse_move(cx.listener(move |room, _, _, cx| if let Some(o) = room.parts.recent.open.as_mut().filter(|o| o.at != i) { o.at = i; cx.notify(); }))
            .on_mouse_down(MouseButton::Left, cx.listener(move |room, _, window, cx| { if let Some(o) = &mut room.parts.recent.open { o.at = i; } take(room, window, cx) }))
            .into_any_element()
    }).collect();
    let list = div().relative().flex().flex_col().gap(px(2.0))
        .child(div().absolute().left_0().w_full().top(px(spot)).h(px(TALL - 2.0)).rounded(px(10.0)).bg(l.ink.opacity(0.1)))
        .children(lines);
    let sheet = crate::typing::suggest::sheet(&l).w_full().max_w(px(440.0)).child(list);
    Some(deferred(div().absolute().inset_0().flex().items_center().justify_center().px(px(20.0)).child(rise("recent", sheet, cx))).with_priority(3).into_any_element())
}

#[cfg(feature = "puppet")]
pub fn order_of(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "last" { return false; }
    match rest {
        // As a tap, and as held at the nth.
        "tap" => { press(room, false, window, cx); if room.parts.recent.open.is_some() { take(room, window, cx); } }
        _ => { let all = rows(room); let at = rest.parse().unwrap_or(1).min(all.len().saturating_sub(1)); if !all.is_empty() { room.parts.recent.open = Some(Open { spot: Moving::new(at as f32 * TALL), all, at, since: Instant::now(), seen: true, fixed: true }); } cx.notify(); }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{MOST, Row, first, order, plain};
    use bruh_core::{desk::Status, model::Client};
    fn row(id: &str, updated: f64) -> Row { Row { id: id.into(), title: String::new(), line: String::new(), place: None, updated, status: Status::Idle, client: Client::Claude } }
    #[test]
    fn the_used_ones_go_first_and_then_the_newest() {
        let all = vec![row("a", 1.0), row("b", 9.0), row("c", 5.0), row("d", 7.0)];
        let ids = |used: &[&str]| order(&used.iter().map(|u| u.to_string()).collect::<Vec<_>>(), all.clone()).into_iter().map(|r| r.id).collect::<String>();
        assert_eq!((ids(&["a", "c", "gone"]), ids(&[])), ("acbd".into(), "bdca".into()));
        assert_eq!(order(&[], (0..20).map(|n| row(&n.to_string(), n as f64)).collect()).len(), MOST);
    }
    #[test]
    fn a_tap_goes_to_the_one_before() {
        assert_eq!((first(3, Some(0), false, false), first(1, Some(0), false, false)), (1, 0));
        // A new conversation is not in the list, and a page over the chat hides the open one.
        assert_eq!((first(3, None, false, false), first(3, Some(0), true, false), first(3, Some(0), false, true)), (0, 0, 2));
    }
    #[test]
    fn what_it_says_is_one_plain_line() { assert_eq!(plain("\n## **Hecho**: `main.rs`\nmás"), "Hecho: main.rs"); }
}
