//! What fills the marks of a chart: dots in the order of Bayer, dense at the end that says the figure and loose towards its base.
//! The end itself is drawn whole, so that the measure is read as exactly as on a plain bar.
use super::{chart::bends, ink::{Dot, Sheet}};
use crate::scenery::dither::bayer;
use gpui::*;

/// Each dot and its air, in points: whole pixels also on a screen of a single one per point.
const CELL: f32 = 3.0;
const DOT: f32 = 2.0;
/// A bar thinner than this has no room for dots.
const THIN: f32 = 7.0;
const CAP: f32 = 3.0;

/// The dots of a box. `column` is asked once for each column, at its middle, and what it gives says at the middle of each dot how
/// much of it there is (from 0 to 1) and its ink.
pub fn fill<L: Fn(f32) -> Option<(f32, Hsla)>>(sheet: &mut Sheet, area: Bounds<Pixels>, column: impl Fn(f32) -> L) {
    let (left, top) = (f32::from(area.origin.x), f32::from(area.origin.y));
    let (columns, rows) = ((f32::from(area.size.width) / CELL) as usize, (f32::from(area.size.height) / CELL) as usize);
    let dots = (0..columns).flat_map(|c| {
        let x = left + c as f32 * CELL;
        let light = column(x + CELL / 2.0);
        (0..rows).filter_map(move |r| {
            let y = top + r as f32 * CELL;
            light(y + CELL / 2.0).filter(|l| l.0 > bayer(c, r)).map(|l| ((x + (CELL - DOT) / 2.0, y + (CELL - DOT) / 2.0), l.1))
        })
    });
    sheet.dots(dots, DOT);
}

/// Which side of a bar says its figure.
#[derive(Clone, Copy, PartialEq)]
pub enum End { Top, Foot, Left, Right }
pub fn bar(sheet: &mut Sheet, area: Bounds<Pixels>, end: End, round: bool, ink: Hsla) {
    let (x, y, w, h) = (f32::from(area.origin.x), f32::from(area.origin.y), f32::from(area.size.width), f32::from(area.size.height));
    if w <= 0.0 || h <= 0.0 { return; }
    let r = if round { 2.0 } else { 0.0 };
    let corners = match end { End::Top => [r, r, 0.0, 0.0], End::Foot => [0.0, 0.0, r, r], End::Left => [r, 0.0, 0.0, r], End::Right => [0.0, r, r, 0.0] };
    let upright = matches!(end, End::Top | End::Foot);
    let (long, thick) = if upright { (h, w) } else { (w, h) };
    if thick < THIN || long <= CAP + CELL { return sheet.slab(area, corners, ink, None); }
    sheet.slab(area, corners, ink.opacity(ink.a * 0.2), None);
    // The rest of the thickness is shared by both sides, and the rows start at the end that says the figure.
    let air = (thick % CELL) / 2.0;
    let run = ((long - CAP) / CELL).floor() * CELL;
    let inner = match end {
        End::Top => (x + air, y + CAP, w - 2.0 * air, run), End::Foot => (x + air, y + h - CAP - run, w - 2.0 * air, run),
        End::Left => (x + CAP, y + air, run, h - 2.0 * air), End::Right => (x + w - CAP - run, y + air, run, h - 2.0 * air),
    };
    fill(sheet, boxed(inner.0, inner.1, inner.2 + 0.01, inner.3 + 0.01), |px| move |py| {
        let far = match end { End::Top => py - y, End::Foot => y + h - py, End::Left => px - x, End::Right => x + w - px } / long;
        Some((1.0 - 0.72 * far, ink))
    });
    let cap = match end { End::Top => (x, y, w, CAP), End::Foot => (x, y + h - CAP, w, CAP), End::Left => (x, y, CAP, h), End::Right => (x + w - CAP, y, CAP, h) };
    sheet.slab(boxed(cap.0, cap.1, cap.2, cap.3), corners, ink, None);
}
pub fn boxed(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> { Bounds::new(point(px(x), px(y)), size(px(w), px(h))) }

/// A stretch of an area: its line, what it stands on and its ink.
pub struct Band { pub line: Vec<Dot>, pub base: Vec<Dot>, pub ink: Hsla }
/// The areas of a plot. Where several lie over one another each dot is of the line it is nearest to: mixed they would be mud.
pub fn areas(sheet: &mut Sheet, plot: Bounds<Pixels>, bands: &[Band], kind: &str) {
    let curves: Vec<_> = bands.iter().map(|b| (Curve::new(&b.line, kind), Curve::new(&b.base, kind), b.ink)).collect();
    fill(sheet, plot, |x| {
        let here: Vec<(f32, f32, Hsla)> = curves.iter().filter_map(|(line, base, ink)| Some((line.at(x)?, base.at(x)?, *ink))).collect();
        move |y| {
        let (far, long, ink) = here.iter().filter_map(|&(line, base, ink)| {
            (y > line.min(base) && y < line.max(base)).then_some(((y - line).abs(), (base - line).abs(), ink))
        }).min_by(|a, b| a.0.total_cmp(&b.0))?;
        Some((0.04 + 0.78 * (1.0 - far / long.max(1.0)).powf(1.4), ink))
        }
    });
}

/// The height of a line anywhere along it, as `Path::follow` draws it.
struct Curve<'a> { points: &'a [Dot], bends: Vec<(Dot, Dot)>, step: bool }
impl Curve<'_> {
    fn new<'a>(points: &'a [Dot], kind: &str) -> Curve<'a> {
        Curve { points, bends: if matches!(kind, "linear" | "step") { vec![] } else { bends(points, kind == "natural") }, step: kind == "step" }
    }
    fn at(&self, x: f32) -> Option<f32> {
        let next = self.points.partition_point(|p| p.0 <= x);
        if next == 0 || next >= self.points.len() { return None; }
        let (a, b) = (self.points[next - 1], self.points[next]);
        // The handles are at thirds of the way, so along the curve the distance goes at an even pace.
        let t = (x - a.0) / (b.0 - a.0).max(0.0001);
        if self.step { return Some(if t < 0.5 { a.1 } else { b.1 }); }
        let Some((c, d)) = self.bends.get(next - 1) else { return Some(a.1 + (b.1 - a.1) * t) };
        let u = 1.0 - t;
        Some(u * u * u * a.1 + 3.0 * u * u * t * c.1 + 3.0 * u * t * t * d.1 + t * t * t * b.1)
    }
}

#[cfg(test)]
mod tests {
    use super::Curve;
    #[test]
    fn a_height_is_where_the_line_is_drawn() {
        let points = [(0.0, 0.0), (10.0, 20.0), (30.0, 20.0)];
        let at = |kind: &str, x: f32| Curve::new(&points, kind).at(x);
        assert_eq!((at("linear", 5.0), at("step", 4.0), at("step", 6.0)), (Some(10.0), Some(0.0), Some(20.0)));
        assert_eq!((at("", 10.0), at("", 20.0)), (Some(20.0), Some(20.0)));
        assert!(at("", 5.0).is_some_and(|y| (5.0..20.0).contains(&y)));
        assert_eq!((at("", -1.0), at("", 31.0)), (None, None));
    }
}
