//! The snowmen: three balls of snow with a hat, a scarf, twigs for arms and a carrot. In the dark the snow is the ink; by day it is
//! the paper, with its shade at the side away from the sun. Only the scarf, the band of the hat and the carrot have a colour.
use crate::landscape::{engrave::{Sheet, Style, order}, pet::rod};
use gpui::RenderImage;
use std::sync::Arc;

/// At rest, an arm up, the arm up on the other side, and that with the hat in the air.
pub const POSES: u16 = 4;
/// The pose at `g` of a greeting, from 0 to 1: the arm goes up, waves with the hat off and comes down.
pub fn waving(g: f32) -> u16 { if !(0.12..0.88).contains(&g) { 1 } else if (g * 7.0).fract() < 0.5 { 2 } else { 3 } }

pub fn size(big: bool) -> (i32, i32) { if big { (38, 50) } else { (24, 31) } }
/// How many points of the drawing a point of the big one is.
fn part(big: bool) -> f32 { if big { 1.0 } else { 0.62 } }
/// The balls, from the head down, in the points of the big one.
const BALLS: [(f32, f32, f32); 3] = [(19.0, 16.0, 5.6), (19.0, 26.0, 7.6), (19.0, 40.0, 10.6)];
/// How deep inside of the snow a point is, and in which ball.
fn body(p: (f32, f32)) -> (f32, usize) {
    // The nearest to the eye is the one above, which rests on the one below.
    BALLS.iter().enumerate().map(|(n, b)| (b.2 - (p.0 - b.0).hypot((p.1 - b.1) * if n == 2 { 1.08 } else { 1.0 }), n)).find(|b| b.0 > 0.0).unwrap_or((-1.0, 0))
}
pub fn hides(big: bool, x: f32, y: f32) -> bool { let k = part(big); body((x / k, y / k)).0 > 0.0 || (x / k - 19.0).abs() < 4.5 && (4.0..11.0).contains(&(y / k)) }

pub fn draw(s: &Style, big: bool, pose: u16) -> Arc<RenderImage> {
    let (wide, tall) = size(big);
    let k = part(big);
    let by = |night: f32, day: f32| if s.dark { night } else { day };
    let (red, carrot) = if s.dark { (0xDB6A50, 0xF09A4E) } else { (0xB4442F, 0xC96B1E) };
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    let hat_up = if pose == 3 { 5.0 } else { 0.0 };
    let hand = match pose { 0 => (33.0, 28.5), 1 => (33.5, 17.5), 2 => (34.0, 13.4), _ => (31.0, 10.0) };
    for y in 0..tall {
        for x in 0..wide {
            let p = ((x as f32 + 0.5) / k, (y as f32 + 0.5) / k);
            let (dx, weave) = (p.0 - 19.0, order(x, y));
            let mut set = |alpha: f32| sheet.set(x as usize, y as usize, alpha);
            // The hat, a little to one side.
            let h = (dx + 0.12 * (p.1 - 11.0), p.1 + hat_up);
            let (brim, crown) = ((10.2..11.9).contains(&h.1) && h.0.abs() < 6.9, (3.0..10.4).contains(&h.1) && h.0.abs() < 4.3);
            if brim || crown {
                if crown && (8.0..10.0).contains(&h.1) { sheet.tint(x as usize, y as usize, red, 0.92); }
                else if brim || h.0.abs() > 4.3 - 1.0 / k || h.1 < 3.0 + 1.0 / k { set(by(0.62, 0.86)); }
                else { set(if s.dark { if weave < 0.25 { 0.20 } else { 0.0 } } else { 0.70 }); }
                continue;
            }
            // Its shade on the brow, or by night the hat and the head would be one.
            if (11.9..13.0).contains(&h.1) && h.0.abs() < 6.0 { set(by(0.0, 0.40)); continue; }
            // The scarf goes round the neck and one end of it hangs.
            let neck = (p.1 - 21.0 - 0.012 * dx * dx).abs() < 1.55 && dx.abs() < 6.4;
            let end = (3.0..6.0).contains(&dx) && (21.0..30.0).contains(&p.1);
            if neck || end {
                let stripe = if neck { ((dx + 20.0) / 3.0) as i32 % 2 == 0 } else { ((p.1 - 21.0) / 2.6) as i32 % 2 == 1 };
                sheet.tint(x as usize, y as usize, red, if stripe { 0.95 } else { 0.62 });
                continue;
            }
            if rod(p, (19.5, 16.6), (25.5, 17.8), 1.15 - 0.13 * (p.0 - 19.5).clamp(0.0, 6.0)) < 0.0 { sheet.tint(x as usize, y as usize, carrot, 1.0); continue; }
            // Two lumps of coal, a smile of crumbs and three buttons: holes in the light, ink on the paper.
            let coal = [(16.9, 14.4), (21.1, 14.4), (19.0, 25.0), (19.0, 29.0), (19.0, 35.5)].iter().any(|c: &(f32, f32)| (p.0 - c.0).hypot(p.1 - c.1) < if big { 0.95 } else { 0.85 })
                || big && [(16.4, 18.0), (17.8, 19.0), (19.6, 19.2)].iter().any(|c: &(f32, f32)| (p.0 - c.0).hypot(p.1 - c.1) < 0.6);
            if coal { if !s.dark { set(0.92); } continue; }
            let (deep, ball) = body(p);
            if deep > 0.0 {
                let b = BALLS[ball];
                // Lit from the right and from above.
                let lit = (((p.0 - b.0) - (p.1 - b.1) * 0.7) / b.2 * 0.5 + 0.5).clamp(0.0, 1.0);
                let under = ball > 0 && (p.1 - (BALLS[ball - 1].1 + BALLS[ball - 1].2)).abs() < 1.4 && dx.abs() < BALLS[ball - 1].2 * 0.8;
                set(if deep < 1.0 / k { by(0.66, 0.62) } else if under { by(0.12, 0.40) }
                    else if s.dark { if weave < 0.42 + 0.56 * lit { 0.60 } else { 0.30 } }
                    else if weave < 0.52 * (1.0 - lit).powf(1.4) { 0.34 } else { 0.0 });
                continue;
            }
            // Twigs, with two fingers each.
            let twig = |a: (f32, f32), b: (f32, f32)| {
                let (ux, uy) = ((b.0 - a.0) / 10.0, (b.1 - a.1) / 10.0);
                rod(p, a, b, 0.62 / k.sqrt()).min(rod(p, (b.0 - 2.0 * ux, b.1 - 2.0 * uy), (b.0 - 2.0 * ux - 2.4 * uy, b.1 - 2.0 * uy + 2.4 * ux), 0.5)).min(rod(p, (b.0 - 2.0 * ux, b.1 - 2.0 * uy), (b.0 - 2.0 * ux + 2.4 * uy, b.1 - 2.0 * uy - 2.4 * ux), 0.5))
            };
            if twig((12.5, 25.5), (4.5, 22.0)).min(twig((25.5, 25.5), hand)) < 0.0 { set(by(0.56, 0.78)); }
        }
    }
    sheet.image()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::landscape::{theme::Landscape, world::Land};
    #[test]
    fn every_pose_is_whole_inside_its_drawing() {
        for dark in [true, false] {
            let s = Style { land: Land::new(true, 650.0), dark, ink: [255; 3], scale: 1, theme: Landscape::Christmas, words: [0; 3], len: 128 };
            for big in [true, false] {
                let (w, h) = size(big);
                let all: Vec<Vec<u8>> = (0..POSES).map(|p| draw(&s, big, p).as_bytes(0).unwrap().chunks(4).map(|c| c[3]).collect()).collect();
                for a in &all { assert!((0..h).all(|y| a[(y * w) as usize] == 0 && a[(y * w + w - 1) as usize] == 0) && (0..w).any(|x| a[((h - 1) * w + x) as usize] > 0)); }
                assert!((1..all.len()).all(|n| all[n] != all[n - 1]));
            }
        }
    }
}
