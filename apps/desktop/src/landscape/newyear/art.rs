//! The boats of New Year and who is in them: shapes against the light of the lanterns, with a line where it falls on them.
use crate::landscape::{engrave::{Sheet, Style, order}, pet::rod, world::noise};
use gpui::RenderImage;
use std::sync::Arc;

/// What the arms do: down, around the lantern overhead, or wide open.
pub const ARMS: u16 = 3;
pub const REST: u16 = 0;
pub const HOLD: u16 = 1;
pub const WAVE: u16 = 2;

/// The size of a hull, whose foot is the water line.
pub fn hull(big: bool) -> (i32, i32) { if big { (132, 24) } else { (64, 11) } }
/// The rail at `u` of its half, from the top of its drawing: it curls up at both ends, more at the bow.
fn rail(big: bool, u: f32) -> f32 {
    let tall = hull(big).1 as f32;
    let up = if u < 0.0 { 0.62 * u.abs().powf(2.6) } else { 0.44 * u.powf(3.0) };
    tall * (0.56 - up).max(0.0)
}
fn inside(big: bool, x: f32, y: f32) -> Option<f32> {
    let (wide, tall) = hull(big);
    let half = wide as f32 / 2.0;
    let u = (x - half) / half;
    // The keel leaves the water before the ends do.
    let keel = tall as f32 * (1.0 - 0.78 * u.abs().powf(3.4));
    let top = rail(big, u);
    (u.abs() < 0.985 && y >= top && y <= keel.max(top + 1.5)).then_some(y - top)
}
pub fn hull_hides(big: bool, x: f32, y: f32) -> bool { inside(big, x, y).is_some() }
/// Where one stands at `x` from the middle: the rail there, from the top of the drawing.
pub fn deck(big: bool, x: f32) -> f32 { rail(big, x / (hull(big).0 as f32 / 2.0)).round() }

pub fn boat(s: &Style, big: bool) -> Arc<RenderImage> {
    let (wide, tall) = hull(big);
    let by = |night: f32, day: f32| if s.dark { night } else { day };
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    for y in 0..tall {
        for x in 0..wide {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let Some(deep) = inside(big, fx, fy) else { continue };
            let edge = inside(big, fx, fy + 1.0).is_none() || inside(big, fx - 1.0, fy).is_none() || inside(big, fx + 1.0, fy).is_none();
            let alpha = if deep < 1.0 { by(0.66, 0.78) }
                else if big && deep < 3.0 { by(0.10, 0.20) }
                else if edge { by(0.46, 0.66) }
                // Planks along it, with their grain, and the frames that cross them.
                else if (deep / if big { 3.6 } else { 3.0 }).fract() < if big { 0.28 } else { 0.34 } { by(0.36, 0.52) }
                else if big && (x - 6) % 15 == 0 { by(0.30, 0.44) }
                else if order(x, y) < 0.20 + 0.34 * noise(fx / 9.0, 881 + (deep / 3.6) as i32) { by(0.20, 0.40) }
                else { by(0.05, 0.16) };
            sheet.set(x as usize, y as usize, alpha);
        }
    }
    sheet.image()
}

/// Who is in it: where from its middle, and which one.
pub fn crew(big: bool) -> &'static [(f32, u16)] { if big { &[(-41.0, 0), (-23.0, 1), (-6.0, 2), (13.0, 3), (33.0, 1)] } else { &[(-13.0, 0), (1.0, 1), (14.0, 3)] } }
pub fn person_size(big: bool) -> (i32, i32) { if big { (24, 26) } else { (13, 14) } }
fn part(big: bool) -> f32 { if big { 1.0 } else { 0.54 } }
/// How tall each stands over the rail, in the points of the big one: a man with a hat, a woman, a child and an old one.
const TALL: [f32; 4] = [18.0, 17.0, 12.5, 17.5];
/// How high over the rail the hands are when they hold a lantern: its mouth rests there.
pub fn reach(big: bool, kind: u16) -> f32 { (TALL[kind as usize] + 5.0) * part(big) }

pub fn person(s: &Style, big: bool, kind: u16, arms: u16) -> Arc<RenderImage> {
    let (wide, tall) = person_size(big);
    let k = part(big);
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    let high = TALL[kind as usize];
    // From the rail up: hips, shoulders and head.
    let (foot, neck, head) = (0.0, high - 5.6, high - 2.9);
    for y in 0..tall {
        for x in 0..wide {
            let p = ((x as f32 + 0.5 - wide as f32 / 2.0) / k, (tall as f32 - y as f32 - 0.5) / k);
            let thin = if big { 0.0 } else { 0.35 };
            let trunk = rod(p, (0.0, foot), (0.0, neck - 1.2), match kind { 2 => 1.7, 0 => 2.7, _ => 2.2 });
            // A skirt opens towards the rail; a poncho falls from the shoulders.
            let dress = match kind { 1 => (p.0.abs() - 2.0 - (neck - 3.0 - p.1).max(0.0) * 0.30).max(p.1 - neck + 1.0), 3 => (p.0.abs() - 0.8 - (neck + 0.6 - p.1).max(0.0) * 0.42).max(neck * 0.42 - p.1).max(p.1 - neck - 0.4), _ => 9.0 };
            let skull = p.0.hypot(p.1 - head) - if kind == 2 { 2.2 } else { 2.35 };
            let hair = match kind { 0 => ((p.0.abs() - 3.7).max((p.1 - head - 1.8).abs() - 0.5)).min((p.0.abs() - 2.1).max((p.1 - head - 2.7).abs() - 1.0)), 1 => rod(p, (-1.6, head + 0.6), (-2.4, neck - 2.5), 1.1), 3 => rod(p, (0.0, head + 2.5), (0.0, head + 2.9), 0.9), _ => 9.0 };
            let hand = |side: f32| match arms { HOLD => (side * 3.0, high + 4.4), WAVE => (side * 6.6, high + 2.6), _ => (side * 3.9, neck - 7.0) };
            let arm = [-1.0f32, 1.0].map(|side| { let (sh, h) = ((side * 1.9, neck - 0.8), hand(side)); let elbow = if arms == REST { (side * 3.6, neck - 4.0) } else { (side * 4.4, (sh.1 + h.1) / 2.0 - 0.6) }; rod(p, sh, elbow, 0.75 + thin).min(rod(p, elbow, h, 0.65 + thin)) }).into_iter().fold(9.0, f32::min);
            let body = trunk.min(dress).min(skull).min(hair);
            if body.min(arm) >= 0.0 { continue; }
            // Two legs, where no skirt covers them.
            if kind % 2 == 0 && p.0.abs() < 0.6 && p.1 < high * 0.34 { continue; }
            let light = body.min(arm) > -0.9 / k.sqrt();
            // By night a lit outline and a dark body; by day a shape in ink.
            let alpha = if s.dark { if light { 0.72 } else if order(x, y) < 0.5 { 0.44 } else { 0.26 } } else if light { 0.92 } else { 0.74 };
            sheet.set(x as usize, y as usize, alpha);
        }
    }
    sheet.image()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::landscape::{theme::Landscape, world::Land};
    #[test]
    fn everyone_stands_whole_in_their_drawing_and_moves_their_arms() {
        let s = Style { land: Land::new(true, 650.0), dark: true, ink: [255; 3], scale: 1, theme: Landscape::NewYear, words: [0; 3], len: 128 };
        for big in [true, false] {
            let (w, h) = person_size(big);
            for &(x, kind) in crew(big) {
                let all: Vec<Vec<u8>> = (0..ARMS).map(|a| person(&s, big, kind, a).as_bytes(0).unwrap().chunks(4).map(|c| c[3]).collect()).collect();
                for a in &all { assert!((0..h).all(|y| a[(y * w) as usize] == 0 && a[(y * w + w - 1) as usize] == 0) && (0..w).all(|x| a[x as usize] == 0), "{big} {kind}"); }
                assert!(all[0] != all[1] && all[1] != all[2] && deck(big, x) > 0.0 && deck(big, x) < hull(big).1 as f32);
            }
            let (w, h) = hull(big);
            assert!((0..w).filter(|&x| hull_hides(big, x as f32 + 0.5, h as f32 - 1.0)).count() as i32 > w / 3);
        }
    }
}
