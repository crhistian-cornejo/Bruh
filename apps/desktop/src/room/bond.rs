//! What ties the two conversations of a divided chat in the bar. A thread comes out of each row by the margin and they meet half
//! way; when the keyboard goes from one to the other, a light goes along it to where it is now. At rest it is only a line.
use super::*;
use crate::feel::{Moving, ease_in_out, mix};
use std::{cell::Cell, f32::consts::{FRAC_PI_2, PI}};

/// How far from the rows the thread goes down, in the margin of the bar, and how it turns.
const AWAY: f32 = 5.5;
const JOIN: f32 = 0.62;
const PART: f32 = 0.26;
const RUN: f32 = 0.6;
/// They touch here, and what is left of the way is for the glint.
const MEET: f32 = 0.82;
/// The light and what it leaves behind.
const TAIL: f32 = 26.0;

#[derive(Clone, Copy)]
pub(super) struct End { x: f32, y: f32, /** Its row is in sight, and not cut by the edge of the list. */ whole: bool }
pub(super) type Ends = Rc<Cell<[Option<End>; 2]>>;

#[derive(Default)]
pub(super) struct Bond { out: Moving, run: Moving, active: Option<String>, ends: Ends,
    /// How far the first one is under the other, and whether one of them was taken to another place since.
    gap: Rc<Cell<(f32, bool)>> }

/// Where a row is: the one with the keyboard is the first. One that is half out of the list ties from its edge.
pub(super) fn tie(ends: Ends, which: usize) -> impl IntoElement {
    canvas(move |b, window, _| {
        let seen = window.content_mask().bounds;
        let (y, top, bottom) = (f32::from(b.center().y), f32::from(seen.top()), f32::from(seen.bottom()));
        let mut all = ends.get();
        all[which] = Some(End { x: b.left().into(), y: y.clamp(top, bottom.max(top)), whole: y > top && y < bottom });
        ends.set(all);
    }, |_, _, _, _| {}).absolute().inset_0()
}

/// Out of a row, down the margin and into the other one.
fn way(a: End, b: End) -> Vec<Point<f32>> {
    let (x, down) = (a.x.min(b.x), if b.y >= a.y { 1.0 } else { -1.0 });
    let r = AWAY.min((b.y - a.y).abs() / 2.0);
    let turn = |y: f32, from: f32| (0..=8).map(move |i| { let t = from + i as f32 / 8.0 * FRAC_PI_2; point(x - AWAY + r - r * t.sin(), y - down * r * t.cos()) });
    let mut all = vec![point(a.x, a.y)];
    all.extend(turn(a.y + down * r, 0.0));
    all.extend(turn(b.y - down * r, FRAC_PI_2));
    all.push(point(b.x, b.y));
    all
}
fn long(way: &[Point<f32>]) -> f32 { way.windows(2).map(|p| (p[1].x - p[0].x).hypot(p[1].y - p[0].y)).sum() }
/// The part of it between two lengths.
fn cut(way: &[Point<f32>], from: f32, to: f32) -> Vec<Point<f32>> {
    let (mut gone, mut all) = (0.0, vec![]);
    for p in way.windows(2) {
        let step = (p[1].x - p[0].x).hypot(p[1].y - p[0].y);
        let at = |d: f32| { let t = ((d - gone) / step.max(0.0001)).clamp(0.0, 1.0); point(mix(p[0].x, p[1].x, t), mix(p[0].y, p[1].y, t)) };
        if gone + step >= from && gone <= to {
            if all.is_empty() { all.push(at(from)); }
            all.push(at(to));
        }
        gone += step;
    }
    all
}
fn stroke(way: &[Point<f32>], wide: f32, ink: Hsla, window: &mut Window) {
    if way.len() < 2 || ink.a <= 0.003 { return; }
    let mut path = PathBuilder::stroke(px(wide));
    path.move_to(point(px(way[0].x), px(way[0].y)));
    for p in &way[1..] { path.line_to(point(px(p.x), px(p.y))); }
    if let Ok(path) = path.build() { window.paint_path(path, ink); }
}
fn dot(at: Point<f32>, r: f32, ink: Hsla, window: &mut Window) {
    if r <= 0.0 || ink.a <= 0.003 { return; }
    window.paint_quad(fill(Bounds::new(point(px(at.x - r), px(at.y - r)), size(px(2.0 * r), px(2.0 * r))), ink).corner_radii(px(r)));
}

impl Room {
    pub(super) fn ends(&self) -> Ends { self.split.bond.ends.clone() }
    /// Over the list of the bar, and drawn after it: by then each row has said where it is.
    pub(super) fn bond(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let still = cx.reduce_motion();
        let tied = self.tied();
        let bond = &mut self.split.bond;
        if tied {
            // The rows say it again in this frame. Letting go, they no longer do, and it goes back from where they were.
            bond.ends.set([None; 2]);
            if bond.active != self.chat {
                let passes = bond.out.goal() > 0.5 && bond.active.is_some();
                bond.active = self.chat.clone();
                // The same two, told from the other side.
                bond.gap.set((-bond.gap.get().0, false));
                bond.run.jump(if passes && !still { 0.0 } else { 1.0 });
                bond.run.ease(1.0, RUN, ease_in_out);
            }
        } else { bond.active = None; bond.run.jump(1.0); bond.gap.set((0.0, false)); }
        let goal = if tied { 1.0 } else { 0.0 };
        // Moved in the list, they tie again from where they are now.
        if bond.gap.replace((bond.gap.get().0, false)).1 && tied && !still { bond.out.jump(0.0); }
        if still { bond.out.jump(goal) } else { bond.out.ease(goal, if tied { JOIN } else { PART }, ease_in_out) }
        let (out, run, ends) = (bond.out.value(), bond.run.value(), bond.ends.clone());
        if bond.out.moving() || bond.run.moving() { window.request_animation_frame(); }
        if out <= 0.001 { return None; }
        let hue = crate::scenery::thread(cx);
        let gap = bond.gap.clone();
        Some(canvas(|_, _, _| {}, move |_, _, window, _| {
            let [Some(a), Some(b)] = ends.get() else { return };
            let (now, before) = (a.y - b.y, gap.get().0);
            if a.whole && b.whole {
                // The list scrolls both at once and opens little by little: only a change of place takes one away at a stroke.
                let moved = tied && out >= 1.0 && before != 0.0 && (now - before).abs() > 30.0;
                gap.set((now, moved));
                if moved { window.request_animation_frame(); return; }
            }
            let way = way(a, b);
            let all = long(&way);
            if all < 1.0 { return; }
            // Each one goes half of it, and a glint says that they have met.
            let half = all / 2.0 * (out / MEET).min(1.0);
            stroke(&cut(&way, 0.0, half), 1.5, hue.opacity(0.5), window);
            stroke(&cut(&way, all - half, all), 1.5, hue.opacity(0.5), window);
            let met = if tied { (PI * ((out - MEET) / (1.0 - MEET)).clamp(0.0, 1.0)).sin() } else { 0.0 };
            if let Some(middle) = cut(&way, 0.0, all / 2.0).last() {
                dot(*middle, 5.0 * met, hue.opacity(0.18 * met), window);
                dot(*middle, 2.2 * met, hue.opacity(met), window);
            }
            // From where the keyboard was to where it is.
            if run < 1.0 {
                let head = all - (all + TAIL) * run;
                for i in 0..8 {
                    let (near, far) = (head + TAIL * i as f32 / 8.0, head + TAIL * (i + 1) as f32 / 8.0);
                    if far <= 0.0 || near >= all { continue; }
                    stroke(&cut(&way, near.max(0.0), far.min(all)), 2.2, hue.opacity(1.0 - i as f32 / 8.0), window);
                }
            }
            // The knot of the one in hand is larger, and grows as the light gets there.
            let there = ((run - 0.6) / 0.4).clamp(0.0, 1.0);
            let knot = (out / 0.2).clamp(0.0, 1.0);
            if a.whole { dot(point(a.x, a.y), mix(1.6, 2.6, there) * knot, hue, window); }
            if b.whole { dot(point(b.x, b.y), mix(2.6, 1.6, run) * knot, hue.opacity(mix(1.0, 0.7, run)), window); }
        }).absolute().inset_0().into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::{End, cut, long, way};
    #[test]
    fn it_goes_from_one_row_to_the_other_whichever_is_above() {
        let (top, low) = (End { x: 10.0, y: 40.0, whole: true }, End { x: 10.0, y: 200.0, whole: true });
        for (a, b) in [(top, low), (low, top)] {
            let w = way(a, b);
            assert_eq!((w[0].x, w[0].y, w[w.len() - 1].x, w[w.len() - 1].y), (a.x, a.y, b.x, b.y));
            assert!(w.iter().all(|p| p.x > 4.4 && p.x < 10.01 && p.y > 39.9 && p.y < 200.1));
            // Never back on itself: it is hardly longer than what there is between them.
            assert!(long(&w) > 160.0 && long(&w) < 172.0);
        }
    }
    #[test]
    fn the_two_halves_meet() {
        let w = way(End { x: 10.0, y: 40.0, whole: true }, End { x: 10.0, y: 87.0, whole: true });
        let all = long(&w);
        let (one, other) = (cut(&w, 0.0, all / 2.0), cut(&w, all / 2.0, all));
        assert!((one[one.len() - 1].y - other[0].y).abs() < 0.01 && (one[one.len() - 1].y - 63.5).abs() < 0.1);
        assert!((long(&one) + long(&other) - all).abs() < 0.01);
    }
}
