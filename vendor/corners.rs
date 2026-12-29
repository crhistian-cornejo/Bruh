//! Bruh: how round the corners of everything are, as the user chose. The app writes each box with its usual radius; here, as a
//! frame goes to the graphics card, all of them grow or shrink together. A circle and a capsule are a shape and not a corner, so
//! they stay. The turn itself, gentler than a circle, is in the shaders (`soften`). One file for the two renderers.
use gpui::{Bounds, Corners, Edges, PolychromeSprite, Quad, ScaledPixels, Shadow};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// In percent of the usual.
static PART: AtomicU32 = AtomicU32::new(100);
pub fn choose(percent: u32) { PART.store(percent.min(300), Relaxed); }
/// Whether there is anything to change: usually the frame goes as it is, without a copy.
pub(crate) fn chosen() -> bool { PART.load(Relaxed) != 100 }

/// The radius of a corner of that box now.
pub(crate) fn radius(usual: f32, of: Bounds<ScaledPixels>) -> f32 {
    let most = of.size.width.0.min(of.size.height.0) / 2.0;
    if usual <= 0.0 || usual >= most - 0.5 { return usual; }
    (usual * PART.load(Relaxed) as f32 / 100.0).min(most)
}
fn all(c: Corners<ScaledPixels>, of: Bounds<ScaledPixels>) -> Corners<ScaledPixels> { c.map(|r| ScaledPixels(radius(r.0, of))) }
/// What GPUI leaves as the middle of a box, from its left, top, right and bottom: it sends a box in five parts, this one without
/// corners and four strips around it. The same sum as its `largest_border_interior`, for the parts to be told apart.
fn middle(of: Bounds<ScaledPixels>, c: &Corners<ScaledPixels>, w: &Edges<ScaledPixels>) -> [f32; 4] {
    let (wide, high) = (of.size.width.0, of.size.height.0);
    let long = (wide * wide + high * high).sqrt().max(f32::MIN_POSITIVE);
    let (cos, sin) = (high / long, wide / long);
    let x = |r: ScaledPixels, w: ScaledPixels| w.0.max(r.0 - (r.0 - w.0) * cos);
    let y = |r: ScaledPixels, w: ScaledPixels| w.0.max(r.0 - (r.0 - w.0) * sin);
    [
        of.origin.x.0 + x(c.top_left, w.left).max(x(c.bottom_left, w.left)) + 1.0,
        of.origin.y.0 + y(c.top_left, w.top).max(y(c.top_right, w.top)) + 1.0,
        of.origin.x.0 + wide - x(c.top_right, w.right).max(x(c.bottom_right, w.right)) - 1.0,
        of.origin.y.0 + high - y(c.bottom_left, w.bottom).max(y(c.bottom_right, w.bottom)) - 1.0,
    ]
}
/// A part keeps its place around the middle when the middle shrinks: each side that was on it goes with it.
fn follow(part: &mut Quad, was: [f32; 4], now: [f32; 4]) {
    let m = &mut part.content_mask.bounds;
    let mut sides = [m.origin.x.0, m.origin.y.0, m.origin.x.0 + m.size.width.0, m.origin.y.0 + m.size.height.0];
    for (i, side) in sides.iter_mut().enumerate() {
        // A strip begins where the middle ends, so each side may be on either of the two of its direction.
        for at in [i % 2, i % 2 + 2] { if (*side - was[at]).abs() < 0.01 { *side = now[at]; break; } }
    }
    m.origin = gpui::point(ScaledPixels(sides[0]), ScaledPixels(sides[1]));
    m.size = gpui::size(ScaledPixels((sides[2] - sides[0]).max(0.0)), ScaledPixels((sides[3] - sides[1]).max(0.0)));
}
fn key(b: Bounds<ScaledPixels>) -> [u32; 4] { [b.origin.x.0, b.origin.y.0, b.size.width.0, b.size.height.0].map(f32::to_bits) }

/// Every box of the frame with its corners as chosen.
pub(crate) fn quads(usual: &[Quad]) -> Vec<Quad> {
    let grows = PART.load(Relaxed) > 100;
    // The middle does not say how round its box was: its strips do.
    let mut round: HashMap<[u32; 4], Vec<&Quad>> = HashMap::new();
    if grows {
        for q in usual.iter().filter(|q| q.corner_radii != Corners::default()) {
            let same = round.entry(key(q.bounds)).or_default();
            if !same.iter().any(|o| o.background == q.background && o.corner_radii == q.corner_radii && o.border_widths == q.border_widths) { same.push(q); }
        }
    }
    usual.iter().map(|q| {
        let mut new = Quad { corner_radii: all(q.corner_radii, q.bounds), ..q.clone() };
        // With smaller corners the parts still fit together as they are.
        if grows {
            let box_ = if q.corner_radii != Corners::default() { Some(q) } else if q.border_widths == Edges::default() && q.content_mask.bounds != q.bounds {
                round.get(&key(q.bounds)).and_then(|all| all.iter().find(|o| o.background == q.background).copied())
            } else { None };
            if let Some(o) = box_ {
                let (was, mut now) = (middle(o.bounds, &o.corner_radii, &o.border_widths), middle(o.bounds, &all(o.corner_radii, o.bounds), &o.border_widths));
                // With no middle left, the strips meet where it was.
                for i in 0..2 { if now[i] > now[i + 2] { let m = (now[i] + now[i + 2]) / 2.0; (now[i], now[i + 2]) = (m, m); } }
                if was[2] > was[0] && was[3] > was[1] { follow(&mut new, was, now); }
            }
        }
        new
    }).collect()
}
pub(crate) fn shadow(s: &Shadow) -> Shadow { Shadow { corner_radii: all(s.corner_radii, s.bounds), shape_corner_radii: all(s.shape_corner_radii, s.shape_bounds), ..s.clone() } }
pub(crate) fn sprite(s: &PolychromeSprite) -> PolychromeSprite { PolychromeSprite { corner_radii: all(s.corner_radii, s.bounds), ..s.clone() } }

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};
    #[test]
    fn a_card_changes_and_a_capsule_does_not() {
        let of = |w: f32, h: f32| Bounds { origin: point(ScaledPixels(0.0), ScaledPixels(0.0)), size: size(ScaledPixels(w), ScaledPixels(h)) };
        let (card, capsule) = (of(300.0, 200.0), of(120.0, 40.0));
        assert_eq!(radius(20.0, card), 20.0);
        choose(150);
        assert_eq!((radius(20.0, card), radius(90.0, card), radius(20.0, capsule), radius(0.0, card)), (30.0, 100.0, 20.0, 0.0));
        choose(0);
        assert_eq!((radius(20.0, card), radius(20.0, capsule)), (0.0, 20.0));
        choose(100);
        the_parts_of_a_box_still_cover_it();
    }
    /// Called by the other: the chosen percent is one for the whole program.
    fn the_parts_of_a_box_still_cover_it() {
        let at = |l: f32, t: f32, r: f32, b: f32| Bounds { origin: point(ScaledPixels(l), ScaledPixels(t)), size: size(ScaledPixels(r - l), ScaledPixels(b - t)) };
        let bounds = at(10.0, 20.0, 310.0, 220.0);
        let rounded = Quad { bounds, background: gpui::black().into(), corner_radii: Corners::all(ScaledPixels(20.0)), ..Quad::default() };
        let m = middle(bounds, &rounded.corner_radii, &rounded.border_widths);
        let part = |b: Bounds<ScaledPixels>, q: &Quad| { let mut q = q.clone(); q.content_mask.bounds = b; q };
        let parts = [part(at(m[0], m[1], m[2], m[3]), &Quad { corner_radii: Corners::default(), ..rounded.clone() }), part(at(10.0, 20.0, 310.0, m[1]), &rounded), part(at(10.0, m[3], 310.0, 220.0), &rounded), part(at(10.0, m[1], m[0], m[3]), &rounded), part(at(m[2], m[1], 310.0, m[3]), &rounded)];
        choose(200);
        let new = quads(&parts);
        let area: f32 = new.iter().map(|q| q.content_mask.bounds.size.width.0 * q.content_mask.bounds.size.height.0).sum();
        assert!((area - 300.0 * 200.0).abs() < 1.0, "{area}");
        assert!(new[0].content_mask.bounds.size.width.0 < parts[0].content_mask.bounds.size.width.0);
        choose(100);
    }
}
