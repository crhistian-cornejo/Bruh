//! Starry observatory: high alpine mountain peaks under a rich engraved celestial sky with subtle constellations, a ringed planet,
//! periodic shooting stars, and a classic astronomical observatory dome with a protruding telescope and warm control-room light.
//! Clicking the dome sends a faint star-tracking pulse into the sky and wakes a shooting star.
use super::{
    engrave::{self, Columns, GROUND, Piece, Sheet, Style, order},
    foliage::{self, Tone, tone},
    pet::rod,
    theme::{Cast, Dot, Put, Theme, Touched},
    world::{Land, NEAR, Tree, Tuft, hash, smooth},
};
use gpui::RenderImage;
use std::sync::Arc;

pub struct Observatory;

/// Subtle night-sky accents: warm control-room lamp, gentle red dome beacon, and starlight cyan/gold.
const LAMP: Tone = (0xF8C974, 0xD58F28);
const BEACON: Tone = (0xF06A5A, 0xC84234);
const STAR: Tone = (0xB4D4FF, 0x4876B8);

const DOME: u16 = 0;
const DISH: u16 = 1;
const SATURN: u16 = 2;

const DOME_SIZE: (i32, i32) = (64, 54);
const DISH_SIZE: (i32, i32) = (28, 30);
const SATURN_SIZE: (i32, i32) = (32, 18);

/// Where the main observatory dome stands on the near mountain crest.
fn dome_at(land: &Land) -> (f32, f32) {
    let x = if land.full { 226.0 } else { 64.0 };
    let root = (land.top(NEAR, x).unwrap_or(-18.0) + 5.0).min(-6.0).round();
    (x, root)
}

/// Secondary smaller radio dish / weather mast on the opposite ridge in the wide window.
fn dish_at(land: &Land) -> (f32, f32) {
    let x = -256.0;
    let root = (land.top(NEAR, x).unwrap_or(-16.0) + 4.0).min(-6.0).round();
    (x, root)
}

/// Classic hemispherical observatory dome with meridian ribs, open viewing slit, and protruding telescope tube.
fn draw_dome(s: &Style) -> Arc<RenderImage> {
    let (wide, tall) = DOME_SIZE;
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    let cx = 34.0f32;
    let base_y = 20.0f32;
    let r = 18.0f32;
    let inside_dome = |p: (f32, f32)| p.1 >= base_y && (p.0 - cx).hypot(p.1 - base_y) <= r;
    let inside_drum = |p: (f32, f32)| p.1 >= 0.0 && p.1 < base_y && (p.0 - cx).abs() <= r + 1.0;
    let inside_wing = |p: (f32, f32)| p.1 >= 0.0 && p.1 <= 14.0 && (4.0..cx - r + 2.0).contains(&p.0);

    for y in 0..tall {
        for x in 0..wide {
            let p = (x as f32 + 0.5, tall as f32 - y as f32 - 0.5);
            // Protruding telescope barrel angled up and left from the dome slit.
            let scope = rod(p, (cx - 4.0, base_y + 10.0), (cx - 24.0, base_y + 24.0), 2.1);
            let lens = rod(p, (cx - 23.0, base_y + 23.3), (cx - 25.5, base_y + 25.0), 2.7);
            if scope < 0.0 || lens < 0.0 {
                let top_lit = rod((p.0, p.1 + 1.0), (cx - 4.0, base_y + 10.0), (cx - 24.0, base_y + 24.0), 2.1) >= 0.0;
                sheet.set(x as usize, y as usize, if top_lit { if s.dark { 0.86 } else { 0.94 } } else { 0.54 });
                continue;
            }
            if inside_dome(p) {
                let dist = (p.0 - cx).hypot(p.1 - base_y);
                // Viewing slit cut on the left-upper meridian of the dome.
                let slit = (p.0 - (cx - 6.0)).abs() < 3.2 && p.1 > base_y + 2.0;
                if slit {
                    sheet.set(x as usize, y as usize, if s.dark { 0.08 } else { 0.82 });
                    continue;
                }
                let edge = dist > r - 1.2;
                let seam = ((p.0 - cx) / 7.5).abs().fract() < 0.14 || (p.1 - base_y) < 1.3;
                let lit = (p.0 - cx) > 0.0;
                let alpha = if edge {
                    if s.dark { 0.78 } else { 0.88 }
                } else if seam {
                    0.54
                } else if order(x, y) < if lit { 0.62 } else { 0.34 } {
                    0.38
                } else {
                    0.16
                };
                sheet.set(x as usize, y as usize, alpha);
            } else if inside_drum(p) || inside_wing(p) {
                let edge = !(inside_drum((p.0 - 1.0, p.1)) || inside_wing((p.0 - 1.0, p.1)))
                    || !(inside_drum((p.0 + 1.0, p.1)) || inside_wing((p.0 + 1.0, p.1)))
                    || !(inside_drum((p.0, p.1 + 1.0)) || inside_wing((p.0, p.1 + 1.0)));
                // Control-room window in the wing and small arched door in the drum.
                let window = (8.0..15.0).contains(&p.0) && (5.0..10.0).contains(&p.1);
                let door = (p.0 - (cx + 7.0)).abs() < 2.8 && p.1 < 9.5;
                if window {
                    sheet.set(x as usize, y as usize, if s.dark { 0.10 } else { 0.25 });
                } else if door {
                    sheet.set(x as usize, y as usize, if s.dark { 0.10 } else { 0.78 });
                } else {
                    let alpha = if edge {
                        if s.dark { 0.70 } else { 0.86 }
                    } else if y % 4 == 0 {
                        0.42
                    } else if order(x, y) < if p.0 > cx { 0.50 } else { 0.28 } {
                        0.32
                    } else {
                        0.15
                    };
                    sheet.set(x as usize, y as usize, alpha);
                }
            }
        }
    }
    sheet.image()
}

/// Small radio dish silhouette on the far ridge.
fn draw_dish(s: &Style) -> Arc<RenderImage> {
    let (wide, tall) = DISH_SIZE;
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    for y in 0..tall {
        for x in 0..wide {
            let p = (x as f32 + 0.5, tall as f32 - y as f32 - 0.5);
            let leg1 = rod(p, (10.0, 0.0), (14.0, 12.0), 0.9) < 0.0;
            let leg2 = rod(p, (18.0, 0.0), (14.0, 12.0), 0.9) < 0.0;
            let feed = rod(p, (14.0, 16.0), (20.0, 23.0), 0.5) < 0.0;
            // Tilted parabolic dish arc.
            let (dx, dy) = (p.0 - 14.0, p.1 - 16.0);
            let rx = dx * 0.76 - dy * 0.65;
            let ry = dx * 0.65 + dy * 0.76;
            let bowl = rx.abs() < 9.5 && (ry - (0.045 * rx * rx - 2.0)).abs() < 1.3;
            if leg1 || leg2 || feed || bowl {
                sheet.set(x as usize, y as usize, if bowl { if s.dark { 0.68 } else { 0.80 } } else { 0.54 });
            }
        }
    }
    sheet.image()
}

/// Tiny engraved ringed planet (Saturn) floating in the clear mountain sky.
fn draw_saturn(s: &Style) -> Arc<RenderImage> {
    let (wide, tall) = SATURN_SIZE;
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    let (cx, cy) = (wide as f32 / 2.0, tall as f32 / 2.0);
    for y in 0..tall {
        for x in 0..wide {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let planet = dx.hypot(dy) < 4.8;
            // Tilted elliptical rings.
            let rx = dx * 0.92 + dy * 0.38;
            let ry = -dx * 0.38 + dy * 0.92;
            let ring_r = (rx / 12.5).hypot(ry / 3.0);
            let ring = (0.74..1.02).contains(&ring_r) && !(planet && ry < 0.0);
            if ring {
                sheet.set(x as usize, y as usize, if s.dark { 0.56 } else { 0.62 });
            } else if planet {
                let lit = dx > -0.5;
                let alpha = if dx.hypot(dy) > 3.9 { 0.64 } else if order(x, y) < if lit { 0.68 } else { 0.30 } { 0.44 } else { 0.16 };
                sheet.set(x as usize, y as usize, alpha);
            }
        }
    }
    sheet.image()
}

/// Constellation star points (normalized offsets around anchor) and connecting edges.
const CONSTELLATIONS: &[(&[(f32, f32)], &[(usize, usize)])] = &[
    // Big Dipper / Ursa Major motif.
    (&[(0.0, 12.0), (26.0, 4.0), (50.0, 8.0), (74.0, 18.0), (78.0, 42.0), (110.0, 40.0), (114.0, 14.0)], &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 3)]),
    // Cassiopeia W motif.
    (&[(0.0, 14.0), (22.0, 32.0), (44.0, 18.0), (66.0, 36.0), (88.0, 10.0)], &[(0, 1), (1, 2), (2, 3), (3, 4)]),
];

impl Theme for Observatory {
    fn key(&self) -> &'static str { "observatory" }
    fn title(&self) -> &'static str { mark!("Observatorio") }
    fn view(&self) -> f32 { 44.0 }
    fn fair(&self) -> bool { false }

    fn piece(&self, s: &Style, layer: usize, at: i32) -> Option<Piece> {
        if layer == GROUND { return engrave::piece(s, layer, at); }
        let (dx, dd) = dome_at(&s.land);
        let (rx, rd) = dish_at(&s.land);
        let full = s.land.full;
        engrave::range(s, layer, at, &Columns::cut, &|x, d| {
            ((x - dx).abs() < 24.0 && (dd - 40.0..=dd).contains(&d))
                || (full && (x - rx).abs() < 12.0 && (rd - 24.0..=rd).contains(&d))
        })
    }

    /// Keep the alpine summit mostly open, with sparse wind-stunted pines only low on the flanks.
    fn trees(&self, land: &Land, from: f32, to: f32) -> Vec<Tree> {
        let (dx, _) = dome_at(land);
        let (rx, _) = dish_at(land);
        land.trees(from, to).into_iter().filter(|t| {
            (t.x - dx).abs() > 54.0
                && (!land.full || (t.x - rx).abs() > 36.0)
                && hash(t.x as i32, 1611) < 0.45
        }).collect()
    }

    fn tufts(&self, land: &Land, from: f32, to: f32) -> Vec<Tuft> {
        land.tufts(from, to).into_iter().filter(|t| hash(t.x as i32, 1612) < 0.40).collect()
    }

    fn prop(&self, s: &Style, n: u16) -> Arc<RenderImage> {
        match n {
            DOME => draw_dome(s),
            DISH => draw_dish(s),
            SATURN => draw_saturn(s),
            _ => engrave::tuft(s, 0),
        }
    }

    fn touched(&self, land: &Land, x: f32, d: f32) -> Option<u16> {
        let (dx, dd) = dome_at(land);
        if (x - dx).abs() < 32.0 && (dd - 54.0..=dd + 4.0).contains(&d) { return Some(DOME); }
        None
    }

    fn busy(&self, t: f32, touched: &Touched) -> bool {
        touched.values().any(|&(_, when)| t - when < 3.4)
    }

    fn cast(&self, c: &mut Cast) {
        let (t, still, dark, full) = (if c.still { 6.0 } else { c.t }, c.still, c.style.dark, c.style.land.full);
        let sky_strength = 0.28 + 0.72 * c.night;

        // Ringed planet tucked calmly in the sky.
        let (sx, sd) = if full { (-220.0, c.top * 0.78) } else { (12.0, -64.0) };
        let (sw, sh) = (SATURN_SIZE.0 as f32, SATURN_SIZE.1 as f32);
        if sx + sw > c.from && sx - sw < c.to && (c.night > 0.1 || !full) {
            c.shots.air.push(Put::whole((c.prop)(SATURN), (sx - sw / 2.0).round(), sd.round(), sw, sh));
        }

        // Engraved constellations: bright stars connected by ultra-faint dotted chart lines.
        let anchors: &[(usize, f32, f32, f32)] = if full {
            &[(0, -420.0, c.top * 0.84, 1.0), (1, 30.0, c.top * 0.86, 0.92)]
        } else {
            &[(1, -14.0, -76.0, 0.56)]
        };
        let star_tint = tone(STAR, dark);
        for &(which, ax, ad, scale) in anchors {
            let (pts, edges) = CONSTELLATIONS[which];
            for &(a, b) in edges {
                let (p0, p1) = ((ax + pts[a].0 * scale, ad + pts[a].1 * scale), (ax + pts[b].0 * scale, ad + pts[b].1 * scale));
                let steps = ((p1.0 - p0.0).hypot(p1.1 - p0.1) / 5.0).ceil().max(2.0) as i32;
                for k in 1..steps {
                    let u = k as f32 / steps as f32;
                    let (x, d) = (p0.0 + (p1.0 - p0.0) * u, p0.1 + (p1.1 - p0.1) * u);
                    if x < c.from || x > c.to || d < c.top { continue; }
                    let level = 0.17 * sky_strength * c.style.quiet(x, d);
                    if level > 0.02 {
                        c.shots.dots.push(Dot { x: x.round(), d: d.round(), size: [1.0, 1.0], colour: Some(star_tint), level, round: false });
                    }
                }
            }
            for (idx, &(px, py)) in pts.iter().enumerate() {
                let (x, d) = (ax + px * scale, ad + py * scale);
                if x < c.from || x > c.to || d < c.top { continue; }
                let twinkle = if still { 0.85 } else { 0.65 + 0.35 * (t * (1.2 + 0.3 * idx as f32) + idx as f32 * 1.9).sin() };
                let level = (0.76 * twinkle * sky_strength * c.style.quiet(x, d)).min(0.95);
                c.shots.dots.push(Dot { x: x.round(), d: d.round(), size: [2.0, 2.0], colour: Some(star_tint), level, round: true });
            }
        }

        // Observatory dome on its summit, plus warm control-room window and blinking beacon.
        let (dx, dd) = dome_at(&c.style.land);
        let (dw, dh) = (DOME_SIZE.0 as f32, DOME_SIZE.1 as f32);
        if dx + dw / 2.0 > c.from && dx - dw / 2.0 < c.to {
            let left = (dx - dw / 2.0).round();
            let top = dd - dh;
            c.shots.stands.push(Put::whole((c.prop)(DOME), left, top, dw, dh));

            // Warm control-room window glow.
            let (wx, wy) = (left + 11.5, dd - 7.5);
            let warmth = 0.40 + 0.60 * c.night;
            foliage::glow(&mut c.shots.dots, wx, wy, 12.0, tone(LAMP, dark), 0.70 * warmth);
            c.shots.dots.push(Dot { x: (left + 8.5).round(), d: (dd - 9.5).round(), size: [6.0, 4.0], colour: Some(tone(LAMP, dark)), level: 0.86 * warmth, round: false });

            // Gentle blinking red beacon atop the dome.
            let blink = if still { 1.0 } else { smooth(((t * 1.1).sin() + 0.25) * 2.0) };
            let (bx, by) = (left + 34.0, dd - 39.0);
            if blink > 0.08 {
                let red = tone(BEACON, dark);
                foliage::glow(&mut c.shots.dots, bx, by, 7.0, red, 0.55 * blink);
                c.shots.dots.push(Dot { x: (bx - 1.0).round(), d: (by - 1.0).round(), size: [2.0, 2.0], colour: Some(red), level: 0.90 * blink, round: true });
            }

            // Star-tracking beam from the telescope when clicked.
            if let Some(&(_, when)) = c.touched.get(&DOME) {
                let ago = t - when;
                if !still && (0.0..3.4).contains(&ago) {
                    let pulse = smooth(ago / 0.25) * smooth((3.4 - ago) / 1.1);
                    let (sx0, sy0) = (left + 9.0, dd - 44.0);
                    for k in 1..28 {
                        let dist = k as f32 * 5.5;
                        let bx = sx0 - dist * 0.82;
                        let by = sy0 - dist * 0.57;
                        if by < c.top || bx < c.from { break; }
                        let level = 0.42 * pulse * (1.0 - k as f32 / 30.0) * c.style.quiet(bx, by);
                        if level > 0.02 {
                            c.shots.dots.push(Dot { x: bx.round(), d: by.round(), size: [1.5, 1.5], colour: Some(star_tint), level, round: true });
                        }
                    }
                }
            }
        }

        // Secondary dish in full mode.
        if full {
            let (rx, rd) = dish_at(&c.style.land);
            let (rw, rh) = (DISH_SIZE.0 as f32, DISH_SIZE.1 as f32);
            if rx + rw > c.from && rx - rw < c.to {
                c.shots.stands.push(Put::whole((c.prop)(DISH), (rx - rw / 2.0).round(), rd - rh, rw, rh));
                let blink = if still { 0.8 } else { smooth(((t * 0.85 + 1.8).sin() + 0.3) * 2.0) };
                if blink > 0.1 {
                    c.shots.dots.push(Dot { x: (rx + 5.0).round(), d: (rd - 23.0).round(), size: [2.0, 2.0], colour: Some(tone(BEACON, dark)), level: 0.78 * blink, round: true });
                }
            }
        }

        // Periodic shooting stars (and an immediate one when the dome is clicked).
        let manual = c.touched.get(&DOME).map(|&(_, when)| t - when).filter(|a| !still && (0.15..1.35).contains(a)).map(|a| (999, (a - 0.15) / 1.2));
        let auto = if still {
            Some((1, 0.48))
        } else {
            let cycle = 15.0;
            let turn = (t / cycle).floor() as i32;
            let ago = t - turn as f32 * cycle - 2.0;
            (0.0..1.15).contains(&ago).then_some((turn, ago / 1.15))
        };
        for (seed, u) in auto.into_iter().chain(manual) {
            let start_x = if full { (hash(seed, 1651) - 0.5) * 900.0 } else { 78.0 };
            let start_d = if full { c.top * (0.72 + 0.18 * hash(seed, 1652)) } else { -72.0 };
            let dir = if full && hash(seed, 1653) > 0.5 { 1.0 } else { -1.0 };
            let hx = start_x + dir * if full { 145.0 } else { 52.0 } * u;
            let hd = start_d + if full { 52.0 } else { 20.0 } * u;
            let fade = smooth(u / 0.12) * smooth((1.0 - u) / 0.35) * sky_strength;
            for k in 0..9 {
                let tail = k as f32 * 0.045;
                let x = hx - dir * if full { 145.0 } else { 52.0 } * tail;
                let d = hd - if full { 52.0 } else { 20.0 } * tail;
                if x < c.from || x > c.to || d < c.top { continue; }
                let level = fade * (1.0 - k as f32 / 9.0) * 0.85 * c.style.quiet(x, d);
                if level > 0.03 {
                    c.shots.dots.push(Dot { x: x.round(), d: d.round(), size: if k == 0 { [2.0, 2.0] } else { [1.5, 1.0] }, colour: Some(star_tint), level, round: false });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn observatory_dome_and_sky_render_cleanly() {
        let land = Land::new(true, 650.0);
        let (dx, dd) = dome_at(&land);
        assert_eq!(Observatory.touched(&land, dx, dd - 20.0), Some(DOME));
        let s = Style { land, dark: true, ink: [255; 3], scale: 1, theme: super::super::theme::Landscape::Observatory, words: [0; 3], len: 128 };
        assert!(draw_dome(&s).as_bytes(0).unwrap().chunks(4).filter(|c| c[3] > 20).count() > 600);
        assert!(draw_saturn(&s).as_bytes(0).unwrap().chunks(4).filter(|c| c[3] > 20).count() > 40);
    }
}
