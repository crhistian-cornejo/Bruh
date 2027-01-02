//! Who an agent is, beside the bar while the pointer rests on it: its model, what it does, what it is at and the tokens it spends.
use super::{avatar, model_name, rail::first_line};
use crate::{feel::{Moving, ease_out, snappy}, look::*, room::Room, sides::{geometry::BAR, list::ago}, speech::{brand, shimmer}, typing::catalog};
use bruh_core::{crew::{Profile, Spent}, model::now};
use bruh_system::usage::short;
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc, time::Duration};

pub(super) const WIDE: f32 = 252.0;
/// How many tasks the drawing shows, and how tall it is.
const BARS: usize = 16;
const TALL: f32 = 36.0;

#[derive(Default)]
pub struct State {
    id: Option<String>, on: bool, trip: u64, under: Option<String>,
    /// Where the pointer was when it left the window: until it moves, the rows still believe it is there.
    away: Option<Point<Pixels>>,
    there: Moving, slide: Moving, rect: Rc<Cell<Bounds<Pixels>>>,
}

impl State {
    /// The pointer came over one: the trip that will show it, if nothing else happens before.
    fn enter(&mut self, id: &str) -> u64 { self.under = Some(id.into()); self.trip += 1; self.trip }
    /// It left it, also when its card had not come yet: a card that comes after nobody ever takes away.
    fn leave(&mut self, id: &str) { if self.under.as_deref() == Some(id) { self.clear() } }
    pub(crate) fn clear(&mut self) { (self.under, self.on) = (None, false); self.trip += 1; }
    fn due(&mut self, trip: u64) -> bool {
        if self.trip != trip || self.under.is_none() { return false; }
        (self.id, self.on) = (self.under.clone(), true);
        true
    }
    /// There is one in sight, or coming.
    pub(crate) fn up(&self) -> bool { self.id.is_some() || self.under.is_some() }
    /// Inside the row that it is of: says where that one is.
    pub(crate) fn spot(&self) -> AnyElement { let rect = self.rect.clone(); canvas(move |b, _, _| rect.set(b), |_, _, _, _| {}).absolute().inset_0().into_any_element() }
    /// Of whom it is, how high it goes and how much of it is seen. From one row to another it goes, it does not come again.
    pub(crate) fn place(&mut self, window: &mut Window, cx: &App) -> Option<(String, f32, f32)> {
        let id = self.id.clone()?;
        let still = cx.reduce_motion();
        // Behind another window nobody is pointing at anything.
        if !window.is_window_active() && !cfg!(feature = "puppet") { self.clear(); }
        let goal = f32::from(u8::from(self.on));
        let (top, hidden) = (f32::from(self.rect.get().top()), self.there.value() < 0.02);
        if self.there.goal() != goal { if still { self.there.jump(goal) } else { self.there.ease(goal, if self.on { 0.18 } else { 0.12 }, ease_out) } }
        if hidden || still { self.slide.jump(top) } else if self.on && (self.slide.goal() - top).abs() > 0.5 { self.slide.to(top, snappy(0.22)) }
        let moving = self.there.moving() || self.slide.moving();
        if moving { window.request_animation_frame(); }
        if !self.on && !moving { self.id = None; return None; }
        Some((id, self.slide.value(), self.there.value().clamp(0.0, 1.0)))
    }
}

/// Whether the pointer went out of the window from right where it is said to be.
pub fn gone(room: &Room, window: &Window) -> bool { room.parts.crew.rail.about.away == Some(window.mouse_position()) }
/// It moved again: the same spot counts once more.
pub fn back(room: &mut Room) { room.parts.crew.rail.about.away = None; }
/// The pointer came over one of them, or left it.
pub fn over(room: &mut Room, id: &str, on: bool, cx: &mut Context<Room>) { rest(room, |room| &mut room.parts.crew.rail.about, id, on, cx) }
/// The same for any list of the bar with its `State`. From one to the next the card does not wait.
pub(crate) fn rest(room: &mut Room, of: fn(&mut Room) -> &mut State, id: &str, on: bool, cx: &mut Context<Room>) {
    let s = of(room);
    if !on { return s.leave(id); }
    s.away = None;
    let trip = s.enter(id);
    let wait = if s.there.value() > 0.05 { 40 } else { 380 };
    cx.spawn(async move |room, cx| {
        cx.background_executor().timer(Duration::from_millis(wait)).await;
        let _ = room.update(cx, |room, cx| if of(room).due(trip) { cx.notify(); });
    }).detach();
}
/// Shows the hover card immediately for a given agent in puppet screenshot scripts.
#[cfg(feature = "puppet")]
pub fn show_for_puppet(room: &mut Room, id: &str, top: f32) {
    let s = &mut room.parts.crew.rail.about;
    s.id = Some(id.into());
    s.under = Some(id.into());
    s.on = true;
    s.there.jump(1.0);
    s.slide.jump(top);
    s.rect.set(Bounds::new(point(px(0.0), px(top)), size(px(BAR), px(33.0))));
}
/// It was pressed: who it is is no longer the question.
pub fn hush(room: &mut Room, cx: &mut Context<Room>) { room.parts.crew.rail.about.clear(); cx.notify(); }

/// Says where the one under the pointer is.
pub fn place(room: &Room, id: &str) -> AnyElement {
    let s = &room.parts.crew.rail.about;
    if room.parts.crew.rail.hot() != Some(id) { return div().into_any_element(); }
    s.spot()
}

/// Out of the window the pointer moves no more for it, and the row never hears that it left. It listens also before the card comes.
pub fn gate(cx: &mut Context<Room>) -> AnyElement {
    let me = cx.weak_entity();
    canvas(|_, _, _| {}, move |_, _, window, _| window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture { return; }
        let at = window.mouse_position();
        let _ = me.update(cx, |room, cx| if room.parts.crew.rail.hot().is_some() {
            room.parts.crew.rail.quiet();
            hush(room, cx);
            room.parts.crew.rail.about.away = Some(at);
        });
    })).absolute().size_0().into_any_element()
}

struct Facts { profile: Profile, doing: Option<&'static str>, task: Option<(f64, String)>, spent: Vec<Spent>, live: Option<u64> }

pub fn card(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let (id, y, t) = room.parts.crew.rail.about.place(window, cx)?;
    let facts = room.desk.read(|s| s.crew.member(&id).map(|m| {
        let run = s.crew.at_work(&id);
        Facts {
            profile: m.profile.clone(), doing: run.map(|r| r.activity()), live: run.map(|r| r.tokens), spent: m.spent.clone(),
            task: run.map(|r| (r.started, r.task.about().to_owned())).or_else(|| m.items.iter().rev().find(|i| i.mine).map(|i| (i.created, i.text.clone()))),
        }
    }))?;
    let l = Look::of(cx);
    Some(beside(y, t, face(&l, facts, cx)))
}
/// A card beside the bar, at that height, as much as it has come in.
pub(crate) fn beside(y: f32, t: f32, face: Div) -> AnyElement {
    let spot = point(px(BAR + 8.0 - 8.0 * (1.0 - t)), px(y));
    deferred(anchored().anchor(Anchor::TopLeft).position(spot).snap_to_window_with_margin(px(10.0)).child(face.opacity(t))).with_priority(3).into_any_element()
}

/// The card of an agent, with the grain of its colours in its corner: this one and the one over its row (`hovercard`).
pub(super) fn sheet(l: &Look, id: String, guise: usize, cx: &App) -> Div {
    let dark = avatar::dark(cx);
    floating(l, 13.0, 0.11).relative().overflow_hidden().w(px(WIDE)).p(px(12.0)).flex().flex_col().gap(px(9.0)).shadow(vec![shadow(0.2, 18.0, 6.0)]).text_color(l.ink)
        .child(crate::scenery::grain::paint_popover_corner(id.into(), avatar::wash_stops(guise, dark), dark, px(13.0)))
}
/// Its name, over what it runs on.
pub(super) fn title(l: &Look, p: &Profile) -> Div {
    let mut model = model_name(p.client, &p.model);
    if !p.effort.is_empty() { model = format!("{model} · {}", catalog::label(&p.effort)); }
    div().min_w_0().flex().flex_col().gap(px(4.0))
        .child(div().text_size(px(13.5)).line_height(px(17.0)).font_weight(FontWeight::SEMIBOLD).truncate().child(p.name.clone()))
        .child(div().text_size(px(11.0)).line_height(px(14.0)).flex().items_center().gap(px(5.0)).text_color(l.soft)
            .child(brand::maker(Some(p.client), &p.model, 12.0)).child(div().min_w_0().truncate().child(model)))
}

fn face(l: &Look, f: Facts, cx: &App) -> Div {
    let p = &f.profile;
    let small = |d: Div| d.text_size(px(11.0)).line_height(px(14.0));
    let guise = avatar::guise(p);
    let tone = avatar::ink(guise, cx);
    let said = f.task.map(|(at, text)| (ago(at, now()), first_line(&text))).filter(|t| !t.1.is_empty());
    let line = || div().h(px(1.0)).bg(l.ink.opacity(0.08));
    sheet(l, format!("about-{}", p.id), guise, cx)
        .child(title(l, p))
        .when(!p.role.is_empty(), |d| d.child(div().text_size(px(12.0)).line_height(px(16.0)).line_clamp(3).text_ellipsis().child(p.role.clone())))
        .when(!p.limits.trim().is_empty(), |d| d.child(small(div()).flex().items_start().gap(px(5.0)).text_color(l.soft)
            .child(div().flex_none().pt(px(1.5)).child(glyph("ban", 11.0, l.soft)))
            .child(div().min_w_0().line_clamp(2).text_ellipsis().child(p.limits.trim().to_owned()))))
        .when(f.doing.is_some() || said.is_some(), |d| d.child(line()).child(small(div()).flex().flex_col().gap(px(2.0))
            .child(div().flex().justify_between().text_color(l.soft)
                .child(match f.doing { Some(doing) => div().font_weight(FontWeight::MEDIUM).child(shimmer(bruh_lang::tr(doing))), None => div().child(t!("Última tarea")) })
                .children(said.as_ref().map(|s| div().text_color(l.faint).child(s.0.clone()))))
            .children(said.map(|s| div().line_clamp(2).text_ellipsis().child(s.1)))))
        .child(line()).child(tokens(l, &f.spent, f.live, tone))
}

/// One bar for each task, the last one in the colour of the agent; the one at work grows as it spends.
fn tokens(l: &Look, spent: &[Spent], live: Option<u64>, tone: Hsla) -> Div {
    let small = |d: Div| d.text_size(px(11.0)).line_height(px(14.0));
    let mut all: Vec<u64> = spent.iter().map(Spent::total).collect();
    let tasks = all.len();
    all.extend(live);
    let sum: u64 = all.iter().sum();
    let head = small(div()).flex().justify_between().child(div().text_color(l.soft).child("Tokens"));
    if sum == 0 { return head.child(div().text_color(l.faint).child(if live.is_some() { t!("Contando…") } else { t!("Aún sin gasto") })); }
    let last = *all.last().unwrap_or(&0);
    let shown = all[all.len().saturating_sub(BARS)..].to_vec();
    let (rest, base) = (l.ink.opacity(0.2), l.ink.opacity(0.1));
    let bars = canvas(|_, _, _| {}, move |b, _, window, _| {
        let most = shown.iter().copied().max().unwrap_or(1).max(1) as f32;
        let (step, foot) = (f32::from(b.size.width) / BARS as f32, b.bottom() - px(1.0));
        window.paint_quad(fill(Bounds::new(point(b.left(), foot), size(b.size.width, px(1.0))), base));
        for (i, n) in shown.iter().enumerate() {
            // From the left, as they came.
            let tall = heights(*n as f32, most);
            let at = Bounds::new(point(b.left() + px(i as f32 * step), foot - px(tall)), size(px(step - 2.0), px(tall)));
            window.paint_quad(fill(at, if i + 1 == shown.len() { tone } else { rest }).corner_radii(Corners { top_left: px(3.0), top_right: px(3.0), bottom_left: px(0.0), bottom_right: px(0.0) }));
        }
    }).w_full().h(px(TALL));
    div().flex().flex_col().gap(px(6.0))
        .child(head.child(div().font_weight(FontWeight::SEMIBOLD).child(short(sum as i64))))
        .child(bars)
        .child(small(div()).flex().justify_between().text_color(l.soft)
            .child(div().flex().items_center().gap(px(5.0)).child(div().size(px(6.0)).rounded_full().bg(tone)).child(format!("{} {}", if live.is_some() { t!("Ahora") } else { t!("Última") }, short(last as i64))))
            .child(match tasks { 0 => String::new(), 1 => t!("1 tarea").into(), n => tf!("{n} tareas", n = n) }))
}
/// Never less than what is seen.
fn heights(n: f32, most: f32) -> f32 { if n <= 0.0 { 0.0 } else { (n / most * (TALL - 2.0)).max(3.0) } }

#[cfg(test)]
mod tests {
    use super::State;
    #[test]
    fn a_pointer_that_only_passes_leaves_no_card() {
        let mut s = State::default();
        let trip = s.enter("luna");
        s.leave("luna");
        assert!(!s.due(trip) && !s.on);
        // From one to the next the late goodbye of the first changes nothing.
        s.enter("luna");
        let next = s.enter("ana");
        s.leave("luna");
        assert!(s.due(next) && s.on && s.id.as_deref() == Some("ana"));
        // With its card out, to another one and away before that one comes.
        let last = s.enter("luna");
        s.leave("luna");
        assert!(!s.due(last) && !s.on);
    }
    #[test]
    fn a_small_task_is_still_seen() { assert_eq!((super::heights(0.0, 10.0), super::heights(1.0, 1e6), super::heights(10.0, 10.0)), (0.0, 3.0, super::TALL - 2.0)); }
}
