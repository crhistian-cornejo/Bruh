//! A continuous position for each drum, separate from its value. Going from 59 to 00
//! travels one row, and reversing a gesture keeps the spring's current velocity.
use super::super::*;
use super::{Form, form::EVERY};
use crate::feel::{self, Moving};
use std::cell::Cell;

const STEP: f32 = 32.0;
pub(super) const HEIGHT: f32 = STEP * 5.0;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Wheel { Hour, Minute, Frequency, Until }
use Wheel::*;

#[derive(Default)]
pub(super) struct Roll {
    position: Moving,
    target: i32,
    partial: f32,
    drag: Option<(Pixels, f32, i32)>,
}

impl Roll {
    fn shift(&mut self, delta: i32, direct: Option<f32>, still: bool) {
        self.target += delta;
        if still { self.position.jump(self.target as f32); }
        else if let Some(at) = direct { self.position.jump(at); }
        else { self.position.to(self.target as f32, feel::snappy(0.25)); }
    }
}

pub(super) fn intervals(every: u32) -> Vec<u32> {
    let mut options: Vec<_> = EVERY.iter().map(|e| e.0).collect();
    // The assistant can have saved an interval outside the usual choices.
    if let Err(at) = options.binary_search(&every) { options.insert(at, every); }
    options
}

pub(super) fn frequency(every: u32) -> String {
    EVERY.iter().find(|e| e.0 == every).map(|e| bruh_lang::tr(e.1).to_owned()).unwrap_or_else(|| tf!("Cada {} horas", every))
}

impl Wheel {
    fn range(self, form: &Form, cx: &App) -> (i32, i32) {
        let (h, m) = form.clock(cx).unwrap_or((form.hour, form.minute));
        match self {
            Hour => (h as i32, 24),
            Minute => (m as i32, 60),
            Frequency => (form.intervals.iter().position(|v| *v == form.item.every).unwrap_or(0) as i32, form.intervals.len() as i32),
            Until => (form.item.until.max(h) as i32 - h as i32, 24 - h as i32),
        }
    }

    /// The time wraps at midnight. A list of intervals or end times has hard stops.
    fn selection(self, now: i32, count: i32, steps: i32) -> (i32, u32) {
        let delta = if matches!(self, Hour | Minute) { steps } else { (now + steps).clamp(0, count - 1) - now };
        (delta, (now + delta).rem_euclid(count) as u32)
    }

    fn change(self, form: &mut Form, steps: i32, direct: Option<f32>, window: &mut Window, cx: &mut Context<Room>) {
        let (now, count) = self.range(form, cx);
        let cyclic = matches!(self, Hour | Minute);
        let (delta, value) = self.selection(now, count, steps);
        let roll = &mut form.rolls[self as usize];
        let direct = direct.map(|p| if cyclic { p } else { p.clamp((roll.target - now) as f32, (roll.target - now + count - 1) as f32) });
        roll.shift(delta, direct, cx.reduce_motion());
        if delta != 0 {
            let (h, m) = form.clock(cx).unwrap_or((form.hour, form.minute));
            match self {
                Hour | Minute => {
                    let (h, m) = if self == Hour { (value, m) } else { (h, value) };
                    (form.hour, form.minute) = (h, m);
                    form.time.update(cx, |f, cx| f.set_value(format!("{h:02}:{m:02}"), window, cx));
                }
                Frequency => form.item.every = form.intervals[value as usize],
                Until => form.item.until = h + value,
            }
            form.problem.clear();
        }
        cx.notify();
    }

    fn drag(self, room: &mut Room, y: Pixels, end: bool, window: &mut Window, cx: &mut Context<Room>) {
        let Some(form) = &mut room.parts.sides.nav.auto.form else { return };
        let roll = &mut form.rolls[self as usize];
        let Some((start, origin, tap)) = roll.drag else { return };
        let distance = f32::from(start - y);
        let at = origin + distance / STEP;
        let clicked = distance.abs() < 4.0;
        if !end && clicked { return; }
        if end { roll.drag = None; }
        let delta = if clicked { tap } else { at.round() as i32 - roll.target };
        self.change(form, delta, (!end).then_some(at), window, cx);
        if end && clicked && tap != 0 { room.body.chimes.play(Chime::Pick); }
    }

    fn column(self, form: &Form, window: &mut Window, cx: &mut Context<Room>) -> Stateful<Div> {
        let l = Look::of(cx);
        let (now, count) = self.range(form, cx);
        let roll = &form.rolls[self as usize];
        let moving = roll.position.moving() && !cx.reduce_motion();
        if moving { window.request_animation_frame(); }
        let offset = if moving || roll.drag.is_some() { roll.position.value() - roll.target as f32 } else { 0.0 };
        let (h, m) = form.clock(cx).unwrap_or((form.hour, form.minute));
        let number = matches!(self, Hour | Minute);
        let label = |i: i32| match self {
            Hour | Minute => format!("{:02}", i.rem_euclid(count)),
            Frequency => frequency(form.intervals[i as usize]),
            Until => format!("{:02}:{m:02}", h + i as u32),
        };
        let title = match self { Hour => t!("Hora"), Minute => t!("Minutos"), Frequency => t!("Frecuencia"), Until => t!("Hasta") };
        let mid = Rc::new(Cell::new(px(0.0)));
        let (seen, me) = (mid.clone(), cx.entity().downgrade());
        let first = offset.round() as i32 - 3;
        div().id(("routine-wheel", self as usize)).relative().w(px(if number { 66.0 } else { 256.0 })).h(px(HEIGHT)).overflow_hidden()
            .focusable().tab_stop(true).aria_label(format!("{title} {}", label(now))).cursor_pointer()
            .focus_visible(move |s| s.rounded(px(12.0)).bg(l.ink.opacity(0.04)))
            .child(canvas(move |b, _, _| seen.set(b.center().y), move |_, _, window, _| {
                // From the window: a drag goes on past the edges of the drum.
                let done = me.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| if phase == DispatchPhase::Capture {
                    // Without the button it was let go where nobody could tell.
                    let end = e.pressed_button != Some(MouseButton::Left);
                    let _ = me.update(cx, |room, cx| self.drag(room, e.position.y, end, window, cx));
                });
                window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| if phase == DispatchPhase::Capture && e.button == MouseButton::Left {
                    let _ = done.update(cx, |room, cx| self.drag(room, e.position.y, true, window, cx));
                });
            }).absolute().inset_0())
            .children((first..first + 7).filter_map(|i| {
                if !number && !(0..count).contains(&(now + i)) { return None; }
                let distance = i as f32 - offset;
                let depth = distance.abs();
                let scale = (1.0 - depth * 0.14).max(0.5);
                let y = distance * STEP * (1.0 - 0.035 * depth);
                Some(div().absolute().top(px(2.0 * STEP + y)).w_full().h(px(STEP)).flex().items_center().justify_center()
                    .text_color(l.ink.opacity((1.0 - depth * 0.415).clamp(0.0, 1.0))).font_weight(FontWeight::MEDIUM)
                    .text_size(px(if number { 25.0 } else { 17.0 } * scale)).child(label(now + i)))
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(move |room, e: &MouseDownEvent, _, cx| {
                let Some(form) = &mut room.parts.sides.nav.auto.form else { return };
                let roll = &mut form.rolls[self as usize];
                roll.partial = 0.0;
                let tap = (f32::from(e.position.y - mid.get()) / STEP).round() as i32;
                roll.drag = Some((e.position.y, roll.position.value(), tap));
                cx.notify();
            }))
            .on_key_down(cx.listener(move |room, e: &KeyDownEvent, window, cx| {
                let step = match e.keystroke.key.as_str() { "up" => -1, "down" => 1, _ => return };
                if let Some(form) = &mut room.parts.sides.nav.auto.form { self.change(form, step, None, window, cx); cx.stop_propagation(); }
            }))
            .on_scroll(cx.listener(move |room, e: &ScrollEvent, window, cx| {
                let Some(form) = &mut room.parts.sides.nav.auto.form else { return };
                cx.stop_propagation();
                let roll = &mut form.rolls[self as usize];
                roll.partial -= f32::from(e.delta.pixel_delta(px(STEP)).y) / STEP;
                let steps = roll.partial.trunc() as i32;
                roll.partial -= steps as f32;
                if steps != 0 { self.change(form, steps, None, window, cx); }
            }))
    }

    pub(super) fn picker(self, form: &Form, window: &mut Window, cx: &mut Context<Room>) -> Div {
        let l = Look::of(cx);
        let clock = self == Hour;
        div().relative().flex_none().h(px(HEIGHT)).w_full().flex().items_center().justify_center()
            .font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
            .child(div().absolute().top(px(2.0 * STEP - 1.0)).h(px(STEP + 2.0)).w(px(if clock { 184.0 } else { 256.0 })).rounded(px(11.0)).bg(l.ink.opacity(0.075)))
            .child(self.column(form, window, cx))
            .when(clock, |d| d.child(div().text_size(px(23.0)).font_weight(FontWeight::MEDIUM).child(":")).child(Minute.column(form, window, cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::{Roll, Wheel::*, intervals};

    #[test]
    fn only_time_columns_wrap() {
        assert_eq!(Hour.selection(23, 24, 1), (1, 0));
        assert_eq!(Minute.selection(0, 60, -1), (-1, 59));
        assert_eq!(Minute.selection(5, 60, -67), (-67, 58));
        assert_eq!(Frequency.selection(0, 6, -1), (0, 0));
        assert_eq!(Until.selection(2, 4, 8), (1, 3));
        assert_eq!(Until.selection(0, 1, 1), (0, 0));
        assert_eq!(intervals(5), vec![0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(intervals(0), vec![0, 1, 2, 3, 4, 6]);
    }

    #[test]
    fn clock_wraps_by_one_row_and_can_reverse_mid_slide() {
        let mut roll = Roll::default();
        roll.shift(1, None, false);
        assert_eq!((59 + roll.target).rem_euclid(60), 0);
        assert_eq!(roll.position.goal(), 1.0);
        roll.shift(-1, None, false);
        assert_eq!(roll.position.goal(), 0.0);
        roll.shift(-1, None, true);
        assert_eq!(roll.position.value(), -1.0);
    }
}
