//! Who an agent is, over whatever names it, a moment after the pointer or the keyboard rests there. `wrap` takes the id of the agent
//! and the element that names it, so any list of agents can have it. It only tells: it takes neither clicks nor the pointer.
use super::{about, access, avatar, rail::first_line};
use crate::{feel::{Moving, ease_out}, look::*, room::Room, sides::list::ago, speech::shimmer, typing::menu};
use bruh_core::model::now;
use bruh_figure::Mood;
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc, time::{Duration, Instant}};

/// Under this the window is one column, and a card would cover what is being looked at.
const NARROW: f32 = 640.0;
/// About the most it takes: with less than this over and under the row, and no room beside it, it would end up on top of it.
const HIGH: f32 = 260.0;
const GAP: f32 = 8.0;
const MARGIN: f32 = 10.0;

pub fn fits(window: &Window) -> bool { f32::from(window.viewport_size().width) >= NARROW }

struct Rest {
    over: bool,
    /// Pressed: who it is is no longer the question, until the pointer leaves.
    pressed: bool,
    asked: bool, due: bool, trip: u64, there: Moving,
    rect: Rc<Cell<Bounds<Pixels>>>,
    focus: FocusHandle,
}
/// When a card was last in sight: the next one then comes without waiting.
struct Seen(Instant);
impl Global for Seen {}

/// Where it goes and by which corner: beside the row, or else on the side of it with more room. Never on it.
fn beside(row: Bounds<Pixels>, view: Size<Pixels>) -> Option<(Anchor, Point<Pixels>)> {
    let (wide, gap, margin) = (px(about::WIDE), px(GAP), px(MARGIN));
    if row.right() + gap + wide + margin <= view.width { return Some((Anchor::TopLeft, point(row.right() + gap, row.top()))); }
    if row.left() - gap - wide >= margin { return Some((Anchor::TopRight, point(row.left() - gap, row.top()))); }
    let (under, over) = (view.height - row.bottom(), row.top());
    if under.max(over) < px(HIGH) { return None; }
    Some(if under >= over { (Anchor::TopRight, point(row.right(), row.bottom() + gap)) } else { (Anchor::BottomRight, point(row.right(), row.top() - gap)) })
}

/// The agent whose card a photograph script wants in sight.
#[cfg(feature = "puppet")]
struct Forced(String);
#[cfg(feature = "puppet")]
impl Global for Forced {}
#[cfg(feature = "puppet")]
pub fn show_for_puppet(agent: String, cx: &mut App) { cx.set_global(Forced(agent)) }
fn forced(_agent: &str, _cx: &App) -> bool {
    #[cfg(feature = "puppet")]
    if _cx.try_global::<Forced>().is_some_and(|f| f.0 == _agent) { return true; }
    false
}

/// `row` with the card of that agent. It shows while the pointer is on it, or while the keyboard has something inside it.
pub fn wrap(room: &mut Room, agent: &str, row: impl IntoElement, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let key = SharedString::from(format!("hovercard-{agent}"));
    let state = window.use_keyed_state(key.clone(), cx, |_, cx| Rest { over: false, pressed: false, asked: false, due: false, trip: 0, there: Moving::new(0.0), rect: Rc::default(), focus: cx.focus_handle() });
    let (focus, rect, under) = { let s = state.read(cx); (s.focus.clone(), s.rect.clone(), s.over && !s.pressed) };
    let keys = window.last_input_was_keyboard() && focus.contains_focused(window, cx);
    let forced = forced(agent, cx);
    let wanted = fits(window) && (forced || (under || keys) && window.is_window_active() && !menu::is_open(cx));
    let soon = cx.try_global::<Seen>().is_some_and(|s| s.0.elapsed() < Duration::from_millis(300));
    let still = cx.reduce_motion();
    let (t, moving) = state.update(cx, |s, cx| {
        if s.asked != wanted {
            (s.asked, s.due) = (wanted, false);
            s.trip += 1;
            if wanted {
                let (trip, wait) = (s.trip, Duration::from_millis(if soon { 40 } else { 350 }));
                cx.spawn(async move |s, cx| {
                    cx.background_executor().timer(wait).await;
                    let _ = s.update(cx, |s, cx| if s.trip == trip { s.due = true; cx.notify(); });
                }).detach();
            }
        }
        let goal = f32::from(u8::from(wanted && (s.due || forced)));
        if s.there.goal() != goal { if still || forced { s.there.jump(goal) } else { s.there.ease(goal, if goal > 0.0 { 0.16 } else { 0.1 }, ease_out) } }
        (s.there.value().clamp(0.0, 1.0), s.there.moving())
    });
    if moving { window.request_animation_frame(); }
    let card = (t > 0.0 || moving).then(|| beside(rect.get(), window.viewport_size())).flatten().and_then(|(corner, spot)| {
        let inside = card(room, agent, window, cx)?;
        cx.set_global(Seen(Instant::now()));
        Some(deferred(anchored().anchor(corner).position(spot).snap_to_window_with_margin(px(MARGIN)).child(inside.opacity(t))).with_priority(3))
    });
    let (hover, press, left) = (state.clone(), state.clone(), state);
    div().id(key).relative().flex_none().track_focus(&focus)
        .on_hover(move |on, _, cx| hover.update(cx, |s, cx| { s.over = *on; if !on { s.pressed = false; } cx.notify(); }))
        .capture_any_mouse_down(move |_, _, cx| press.update(cx, |s, cx| { s.pressed = true; cx.notify(); }))
        .child(row)
        // Out of the window the pointer moves no more for it, and the row never hears that it left.
        .child(canvas(move |b, _, _| rect.set(b), move |_, _, window, _| window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture && left.read(cx).over { left.update(cx, |s, cx| { s.over = false; cx.notify(); }); }
        })).absolute().inset_0())
        .children(card).into_any_element()
}

fn card(room: &mut Room, agent: &str, window: &mut Window, cx: &mut Context<Room>) -> Option<Div> {
    let (p, doing, task, waiting, last) = room.desk.read(|s| s.crew.member(agent).map(|m| {
        let run = s.crew.at_work(agent);
        let task = run.map(|r| r.task.about().to_owned()).or_else(|| m.items.iter().rev().find(|i| i.mine).map(|i| i.text.clone())).map(|t| first_line(&t)).unwrap_or_default();
        let last = m.items.iter().rev().find(|i| !i.mine).map(|i| (i.created, i.failed, first_line(&i.text))).filter(|l| !l.2.is_empty());
        (m.profile.clone(), run.map(|r| r.activity()), task, s.crew.behind(agent), last)
    }))?;
    let l = Look::of(cx);
    let guise = avatar::guise(&p);
    let mood = if doing.is_some() { Mood::Thinking } else if last.as_ref().is_some_and(|l| l.1) { Mood::Unsure } else { Mood::Warm };
    let picture = super::avatar::lively(room, guise, mood, 40.0, None, window, cx);
    let small = || div().text_size(px(11.0)).line_height(px(14.0));
    let words = || div().text_size(px(12.0)).line_height(px(16.0));
    let line = || div().flex_none().h(px(1.0)).bg(l.ink.opacity(0.08));
    let folder = p.folder.as_ref().map_or_else(|| t!("Proyecto del chat").to_owned(), |f| format!("#{}", crate::remote::name_of(f)));
    let may = tf!("Permisos: {name}", name = access::title(access::level(&p)));
    Some(about::sheet(&l, format!("hover-{}", p.id), guise, cx)
        .child(div().flex().items_center().gap(px(10.0)).child(picture).child(about::title(&l, &p).flex_1()))
        .when(!p.role.is_empty(), |d| d.child(words().line_clamp(2).text_ellipsis().child(p.role.clone())))
        .child(small().flex().items_center().gap(px(5.0)).text_color(l.soft).child(glyph("shield-check", 11.0, l.soft))
            .child(div().min_w_0().truncate().child(format!("{may} · {folder}"))))
        .child(line())
        .child(div().flex().flex_col().gap(px(2.0))
            .child(small().flex().justify_between().font_weight(FontWeight::MEDIUM)
                .child(match doing { Some(doing) => div().child(shimmer(bruh_lang::tr(doing))), None => div().child(t!("Disponible")) })
                .when(waiting > 0, |d| d.child(div().text_color(l.faint).child(tf!("+{} en espera", waiting)))))
            .when(!task.is_empty(), |d| d
                .when(doing.is_none(), |d| d.child(small().text_color(l.soft).child(t!("Última tarea"))))
                .child(words().line_clamp(2).text_ellipsis().child(task))))
        .child(div().flex().flex_col().gap(px(2.0))
            .child(small().flex().justify_between().text_color(l.soft)
                .child(t!("Última respuesta"))
                .children(last.as_ref().map(|l_| div().text_color(l.faint).child(ago(l_.0, now())))))
            .child(match last { Some(last) => words().truncate().child(last.2), None => words().text_color(l.faint).child(t!("Aún sin respuestas")) })))
}

#[cfg(test)]
mod tests {
    use super::beside;
    // Not `super::*`: GPUI brings a `test` of its own.
    use gpui::{Anchor, Bounds, point, px, size};
    #[test]
    fn the_card_never_lands_on_its_row() {
        let row = |x: f32, y: f32| Bounds::new(point(px(x), px(y)), size(px(500.0), px(50.0)));
        let view = size(px(1200.0), px(800.0));
        // Room on its right, then on its left, then under it, then over it.
        assert_eq!(beside(row(200.0, 100.0), view).unwrap().0, Anchor::TopLeft);
        assert_eq!(beside(row(600.0, 100.0), view).unwrap(), (Anchor::TopRight, point(px(592.0), px(100.0))));
        let middle = size(px(700.0), px(800.0));
        assert_eq!(beside(row(100.0, 100.0), middle).unwrap(), (Anchor::TopRight, point(px(600.0), px(158.0))));
        assert_eq!(beside(row(100.0, 700.0), middle).unwrap(), (Anchor::BottomRight, point(px(600.0), px(692.0))));
        // Nowhere to put it: better none.
        assert!(beside(row(100.0, 200.0), size(px(700.0), px(460.0))).is_none());
    }
}
