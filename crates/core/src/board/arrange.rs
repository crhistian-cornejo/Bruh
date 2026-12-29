//! The geometry of what is arranged by hand on the canvas: boxes, lining up, sharing out, resizing, the lines that guide a move and
//! the order in which things are drawn. It draws nothing and knows nothing of the pieces.

/// x, y, wide, tall.
pub type Rect = (f64, f64, f64, f64);

/// The smallest a piece is left by the hand.
pub const LEAST: f64 = 40.0;

/// The box around all of them.
pub fn bounds(all: &[Rect]) -> Option<Rect> {
    let first = all.first()?;
    let (x, y, r, b) = all.iter().fold((first.0, first.1, first.0 + first.2, first.1 + first.3), |m, a| (m.0.min(a.0), m.1.min(a.1), m.2.max(a.0 + a.2), m.3.max(a.1 + a.3)));
    Some((x, y, r - x, b - y))
}
/// The box between two corners, pulled in any direction.
pub fn between(a: (f64, f64), b: (f64, f64)) -> Rect { (a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()) }
/// Whether they share any ground: a marquee takes what it touches, not only what it swallows.
pub fn touches(a: Rect, b: Rect) -> bool { a.0 < b.0 + b.2 && a.0 + a.2 > b.0 && a.1 < b.1 + b.3 && a.1 + a.3 > b.1 }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align { Left, Center, Right, Top, Middle, Bottom }
/// Where each one goes to line up with the box around all of them.
pub fn align(all: &[Rect], to: Align) -> Vec<(f64, f64)> {
    let Some((x, y, w, h)) = bounds(all) else { return vec![] };
    all.iter().map(|a| match to {
        Align::Left => (x, a.1),
        Align::Center => ((x + (w - a.2) / 2.0).round(), a.1),
        Align::Right => (x + w - a.2, a.1),
        Align::Top => (a.0, y),
        Align::Middle => (a.0, (y + (h - a.3) / 2.0).round()),
        Align::Bottom => (a.0, y + h - a.3),
    }).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis { X, Y }
/// The same air between one and the next. The first and the last stay where they are.
pub fn distribute(all: &[Rect], axis: Axis) -> Vec<(f64, f64)> {
    let mut at: Vec<(f64, f64)> = all.iter().map(|a| (a.0, a.1)).collect();
    if all.len() < 3 { return at; }
    let span = |a: &Rect| if axis == Axis::X { (a.0, a.2) } else { (a.1, a.3) };
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|&a, &b| { let (a, b) = (span(&all[a]), span(&all[b])); (a.0 + a.1 / 2.0).total_cmp(&(b.0 + b.1 / 2.0)) });
    let (first, last) = (span(&all[order[0]]), span(&all[order[all.len() - 1]]));
    let inner: f64 = order[1..all.len() - 1].iter().map(|&i| span(&all[i]).1).sum();
    let air = (last.0 - (first.0 + first.1) - inner) / (all.len() - 1) as f64;
    let mut next = first.0 + first.1 + air;
    for &i in &order[1..all.len() - 1] {
        if axis == Axis::X { at[i].0 = next.round() } else { at[i].1 = next.round() }
        next += span(&all[i]).1 + air;
    }
    at
}

/// A handle of the selection, by the edges it moves: -1 the left or the top one, 0 none, 1 the right or the bottom one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Handle(pub i8, pub i8);
impl Handle {
    /// The corners first: where they overlap an edge they win.
    pub const ALL: [Handle; 8] = [Handle(-1, -1), Handle(1, -1), Handle(-1, 1), Handle(1, 1), Handle(0, -1), Handle(0, 1), Handle(-1, 0), Handle(1, 0)];
    /// Where it is on a box.
    pub fn at(self, r: Rect) -> (f64, f64) { (r.0 + r.2 * (self.0 as f64 + 1.0) / 2.0, r.1 + r.3 * (self.1 as f64 + 1.0) / 2.0) }
    pub fn corner(self) -> bool { self.0 != 0 && self.1 != 0 }
    /// The one under the point: a corner, else anywhere along an edge.
    pub fn under(r: Rect, p: (f64, f64), near: f64) -> Option<Handle> {
        let close = |a: f64, b: f64| (a - b).abs() <= near;
        let within = |v: f64, from: f64, long: f64| v >= from - near && v <= from + long + near;
        Handle::ALL.into_iter().find(|h| {
            let at = h.at(r);
            match (h.0, h.1) {
                (0, _) => close(p.1, at.1) && within(p.0, r.0, r.2),
                (_, 0) => close(p.0, at.0) && within(p.1, r.1, r.3),
                _ => close(p.0, at.0) && close(p.1, at.1),
            }
        })
    }
}
/// The box after a handle is pulled by `d`. The opposite corner stays; keeping the shape, an edge grows the other side about its
/// middle. It never turns inside out.
pub fn resize(r: Rect, h: Handle, d: (f64, f64), keep: bool, least: f64) -> Rect {
    let (mut w, mut t) = ((r.2 + d.0 * h.0 as f64).max(least), (r.3 + d.1 * h.1 as f64).max(least));
    if keep && r.2 > 0.0 && r.3 > 0.0 {
        let (sx, sy) = (w / r.2, t / r.3);
        let k = match (h.0, h.1) { (0, _) => sy, (_, 0) => sx, _ if (sx - 1.0).abs() >= (sy - 1.0).abs() => sx, _ => sy }.max(least / r.2).max(least / r.3);
        (w, t) = (r.2 * k, r.3 * k);
    }
    let (w, t) = (w.round(), t.round());
    let side = |at: f64, was: f64, now: f64, way: i8| match way { -1 => at + was - now, 1 => at, _ => (at + (was - now) / 2.0).round() };
    (side(r.0, r.2, w, h.0), side(r.1, r.3, t, h.1), w, t)
}
/// What is inside a box follows it when it changes: each keeps its share of the place.
pub fn scale(all: &[Rect], from: Rect, to: Rect) -> Vec<Rect> {
    let (kx, ky) = (to.2 / from.2.max(1.0), to.3 / from.3.max(1.0));
    all.iter().map(|a| ((to.0 + (a.0 - from.0) * kx).round(), (to.1 + (a.1 - from.1) * ky).round(), (a.2 * kx).round().max(1.0), (a.3 * ky).round().max(1.0))).collect()
}

/// A line that says what a move lined up with.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Guide { pub vertical: bool, pub at: f64, pub from: f64, pub to: f64 }
/// Lines a box up with the edges and the middles of the others when it is within `near`: where it goes, and the lines that say why.
pub fn snap(others: &[Rect], moving: Rect, near: f64) -> ((f64, f64), Vec<Guide>) {
    let marks = |start: f64, long: f64| [start, start + long / 2.0, start + long];
    let pull = |mine: [f64; 3], theirs: &mut dyn Iterator<Item = [f64; 3]>| -> f64 {
        theirs.flat_map(|t| t.into_iter().flat_map(move |t| mine.into_iter().map(move |m| t - m))).filter(|d| d.abs() <= near).min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(0.0)
    };
    let dx = pull(marks(moving.0, moving.2), &mut others.iter().map(|o| marks(o.0, o.2)));
    let dy = pull(marks(moving.1, moving.3), &mut others.iter().map(|o| marks(o.1, o.3)));
    let to = ((moving.0 + dx).round(), (moving.1 + dy).round());
    let mut guides: Vec<Guide> = vec![];
    for (vertical, mine) in [(true, marks(to.0, moving.2)), (false, marks(to.1, moving.3))] {
        for o in others {
            for theirs in if vertical { marks(o.0, o.2) } else { marks(o.1, o.3) } {
                // Half a unit of slack: a middle can fall between two whole numbers.
                if !mine.iter().any(|m| (m - theirs).abs() <= 0.6) { continue; }
                let (from, end) = if vertical { (to.1.min(o.1), (to.1 + moving.3).max(o.1 + o.3)) } else { (to.0.min(o.0), (to.0 + moving.2).max(o.0 + o.2)) };
                match guides.iter_mut().find(|g| g.vertical == vertical && (g.at - theirs).abs() <= 0.6) {
                    Some(g) => (g.from, g.to) = (g.from.min(from), g.to.max(end)),
                    None => guides.push(Guide { vertical, at: theirs, from, to: end }),
                }
            }
        }
    }
    (to, guides)
}

/// A step in the order of drawing: the last is on top.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step { Forward, Backward, Front, Back }
/// Moves the chosen ones in the order. Together they keep theirs.
pub fn restack<T>(all: &mut Vec<T>, chosen: impl Fn(&T) -> bool, step: Step) {
    match step {
        Step::Forward => for i in (0..all.len().saturating_sub(1)).rev() { if chosen(&all[i]) && !chosen(&all[i + 1]) { all.swap(i, i + 1); } },
        Step::Backward => for i in 1..all.len() { if chosen(&all[i]) && !chosen(&all[i - 1]) { all.swap(i, i - 1); } },
        Step::Front => all.sort_by_key(|a| chosen(a)),
        Step::Back => all.sort_by_key(|a| !chosen(a)),
    }
}
/// Carries one to the place of another, which steps aside toward where it came from.
pub fn carry<T>(all: &mut Vec<T>, from: usize, to: usize) {
    if from >= all.len() || to >= all.len() || from == to { return; }
    let one = all.remove(from);
    all.insert(to, one);
}

/// How far a pasted group goes from where it was copied: a step aside while it is still in sight, else to the middle of what is seen.
pub fn paste_shift(group: Rect, seen: Rect, step: f64) -> (f64, f64) {
    if touches(group, seen) { return (step, step); }
    ((seen.0 + (seen.2 - group.2) / 2.0 - group.0).round(), (seen.1 + (seen.3 - group.3) / 2.0 - group.1).round())
}

#[cfg(test)]
mod tests {
    use super::*;
    const THREE: [Rect; 3] = [(0.0, 0.0, 100.0, 100.0), (130.0, 40.0, 40.0, 40.0), (400.0, 10.0, 100.0, 200.0)];
    #[test]
    fn the_box_around_and_the_marquee() {
        assert_eq!(bounds(&THREE), Some((0.0, 0.0, 500.0, 210.0)));
        assert_eq!(bounds(&[]), None);
        assert_eq!(between((10.0, 50.0), (-5.0, 20.0)), (-5.0, 20.0, 15.0, 30.0));
        assert!(touches((90.0, 90.0, 50.0, 50.0), THREE[0]) && !touches((100.0, 0.0, 30.0, 30.0), THREE[0]));
    }
    #[test]
    fn they_line_up_with_the_box_around_them_in_six_ways() {
        assert_eq!(align(&THREE, Align::Left), [(0.0, 0.0), (0.0, 40.0), (0.0, 10.0)]);
        assert_eq!(align(&THREE, Align::Center), [(200.0, 0.0), (230.0, 40.0), (200.0, 10.0)]);
        assert_eq!(align(&THREE, Align::Right), [(400.0, 0.0), (460.0, 40.0), (400.0, 10.0)]);
        assert_eq!(align(&THREE, Align::Top), [(0.0, 0.0), (130.0, 0.0), (400.0, 0.0)]);
        assert_eq!(align(&THREE, Align::Middle), [(0.0, 55.0), (130.0, 85.0), (400.0, 5.0)]);
        assert_eq!(align(&THREE, Align::Bottom), [(0.0, 110.0), (130.0, 170.0), (400.0, 10.0)]);
    }
    #[test]
    fn the_air_between_them_is_made_equal_and_the_ends_stay() {
        // 100 to 400 has 300 of room, the middle one takes 40: 130 of air at each side.
        assert_eq!(distribute(&THREE, Axis::X), [(0.0, 0.0), (230.0, 40.0), (400.0, 10.0)]);
        // In the other axis the order is another: the first, the second and then the tall one.
        let down = distribute(&[(0.0, 300.0, 10.0, 10.0), (0.0, 0.0, 10.0, 10.0), (0.0, 40.0, 10.0, 10.0)], Axis::Y);
        assert_eq!(down, [(0.0, 300.0), (0.0, 0.0), (0.0, 150.0)]);
        assert_eq!(distribute(&THREE[..2], Axis::X), [(0.0, 0.0), (130.0, 40.0)]);
    }
    #[test]
    fn a_handle_moves_its_edges_and_leaves_the_others() {
        let r = (100.0, 100.0, 200.0, 100.0);
        assert_eq!(resize(r, Handle(1, 1), (50.0, 20.0), false, 40.0), (100.0, 100.0, 250.0, 120.0));
        assert_eq!(resize(r, Handle(-1, -1), (50.0, 20.0), false, 40.0), (150.0, 120.0, 150.0, 80.0));
        assert_eq!(resize(r, Handle(0, 1), (999.0, 20.0), false, 40.0), (100.0, 100.0, 200.0, 120.0));
        // Never inside out.
        assert_eq!(resize(r, Handle(-1, 0), (900.0, 0.0), false, 40.0), (260.0, 100.0, 40.0, 100.0));
        // Keeping the shape: the side pulled further decides, and an edge grows the other about its middle.
        assert_eq!(resize(r, Handle(1, 1), (100.0, 10.0), true, 40.0), (100.0, 100.0, 300.0, 150.0));
        assert_eq!(resize(r, Handle(1, 0), (100.0, 0.0), true, 40.0), (100.0, 75.0, 300.0, 150.0));
        assert_eq!(resize(r, Handle(1, 1), (-500.0, -500.0), true, 40.0), (100.0, 100.0, 80.0, 40.0));
    }
    #[test]
    fn a_handle_is_found_at_the_corners_and_along_the_edges() {
        let r = (0.0, 0.0, 100.0, 60.0);
        assert_eq!(Handle::under(r, (2.0, -3.0), 5.0), Some(Handle(-1, -1)));
        assert_eq!(Handle::under(r, (40.0, 62.0), 5.0), Some(Handle(0, 1)));
        assert_eq!(Handle::under(r, (103.0, 20.0), 5.0), Some(Handle(1, 0)));
        assert_eq!(Handle::under(r, (50.0, 30.0), 5.0), None);
    }
    #[test]
    fn what_is_inside_follows_its_box() {
        let inside = [(0.0, 0.0, 10.0, 10.0), (90.0, 90.0, 10.0, 10.0)];
        assert_eq!(scale(&inside, (0.0, 0.0, 100.0, 100.0), (50.0, 0.0, 200.0, 100.0)), [(50.0, 0.0, 20.0, 10.0), (230.0, 90.0, 20.0, 10.0)]);
    }
    #[test]
    fn a_move_snaps_to_edges_and_middles_and_says_where() {
        let others = [(0.0, 0.0, 100.0, 100.0)];
        let (to, guides) = snap(&others, (5.0, 300.0, 50.0, 50.0), 7.0);
        assert_eq!(to, (0.0, 300.0));
        // Its left edge on the left one, and its right edge on the middle: both lines are shown.
        assert_eq!(guides, [Guide { vertical: true, at: 0.0, from: 0.0, to: 350.0 }, Guide { vertical: true, at: 50.0, from: 0.0, to: 350.0 }]);
        // Middle with middle.
        assert_eq!(snap(&others, (28.0, 300.0, 50.0, 50.0), 7.0).0, (25.0, 300.0));
        // Beside it, its left edge on the right one of the other, and both tops.
        let (to, guides) = snap(&others, (103.0, 4.0, 50.0, 50.0), 7.0);
        assert_eq!(to, (100.0, 0.0));
        assert!(guides.iter().any(|g| g.vertical && g.at == 100.0) && guides.iter().any(|g| !g.vertical && g.at == 0.0));
        assert_eq!(snap(&others, (300.0, 300.0, 50.0, 50.0), 7.0), ((300.0, 300.0), vec![]));
    }
    #[test]
    fn the_order_of_drawing_moves_a_step_or_to_an_end() {
        let run = |step, chosen: &str| { let mut all = vec!['a', 'b', 'c', 'd']; restack(&mut all, |c| chosen.contains(*c), step); all.iter().collect::<String>() };
        assert_eq!(run(Step::Forward, "b"), "acbd");
        assert_eq!(run(Step::Forward, "cd"), "abcd");
        assert_eq!(run(Step::Forward, "ab"), "cabd");
        assert_eq!(run(Step::Backward, "cd"), "acdb");
        assert_eq!(run(Step::Front, "ac"), "bdac");
        assert_eq!(run(Step::Back, "bd"), "bdac");
        let mut all = vec![1, 2, 3, 4];
        carry(&mut all, 0, 2);
        assert_eq!(all, [2, 3, 1, 4]);
        carry(&mut all, 3, 0);
        assert_eq!(all, [4, 2, 3, 1]);
        carry(&mut all, 9, 0);
        assert_eq!(all, [4, 2, 3, 1]);
    }
    #[test]
    fn what_is_pasted_is_seen() {
        let seen = (0.0, 0.0, 1000.0, 800.0);
        assert_eq!(paste_shift((10.0, 10.0, 100.0, 100.0), seen, 32.0), (32.0, 32.0));
        assert_eq!(paste_shift((5000.0, 5000.0, 100.0, 100.0), seen, 32.0), (-4550.0, -4650.0));
    }
}
