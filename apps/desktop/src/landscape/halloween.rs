//! Halloween: bare crooked trees, an old house on its hill with lamps that tremble, pumpkins with a candle inside, a small graveyard
//! from which a ghost comes out now and then, and bats across a moon that is always full. A click on a pumpkin blows it out or
//! lights it; on a grave, wakes who is there; on the house, all its bats.
use super::{christmas::lit, engrave::{self, ORB, Piece, Sheet, Style, order}, foliage::{self, Dress, Old, Tone, tone}, pet::rod, theme::{Cast, Put, Theme, Touched}, world::{Kind, Land, NEAR, Tree, cloud, hash, noise, smooth}};
use gpui::RenderImage;
use std::{f32::consts::{PI, TAU}, sync::Arc};

pub struct Halloween;
const CANDLE: Tone = (0xF7B04E, 0xE58A1F);
const HOT: Tone = (0xFFE39A, 0xF6B23C);
const RIND: [Tone; 2] = [(0xDC7332, 0xD2661F), (0xA94D1F, 0xA3440F)];

fn hanger(full: bool) -> Old { if full { Old { x: 268.0, root: -4.0, tall: 118.0, seed: 21, lean: -0.22 } } else { Old { x: 128.0, root: -4.0, tall: 74.0, seed: 21, lean: -0.22 } } }
/// The pumpkins: the middle, the root and how wide.
type Gourd = (f32, f32, i32);
const PATCH: [Gourd; 9] = [(148.0, -3.0, 26), (173.0, -3.0, 18), (126.0, -3.0, 14), (-352.0, -3.0, 20), (-334.0, -3.0, 14), (-118.0, -3.0, 16), (340.0, -3.0, 22), (-470.0, -3.0, 18), (520.0, -3.0, 22)];
const THREE: [Gourd; 4] = [(76.0, -3.0, 20), (94.0, -3.0, 14), (-46.0, -3.0, 16), (-160.0, -3.0, 14)];
fn patch(full: bool) -> &'static [Gourd] { if full { &PATCH } else { &THREE } }
fn gourd_tall(wide: i32) -> i32 { (wide as f32 * 0.86).round() as i32 + 2 }
/// The graves: the middle and which stone.
const YARD: [(f32, u16); 6] = [(-300.0, 0), (-276.0, 1), (-250.0, 2), (-222.0, 0), (420.0, 1), (446.0, 2)];
const PLOT: [(f32, u16); 2] = [(-132.0, 0), (-110.0, 1)];
fn yard(full: bool) -> &'static [(f32, u16)] { if full { &YARD } else { &PLOT } }
/// The house: the middle of its foot. It stands on the nearest hill.
fn manor(land: &Land) -> (f32, f32) { let x = if land.full { -176.0 } else { -84.0 }; (x, (land.top(NEAR, x).unwrap_or(-12.0) + 7.0).min(-4.0).round()) }

const HOUSE: (i32, i32) = (74, 78);
/// Its lamps: left, bottom over the foot, wide and tall.
const PANES: [[f32; 4]; 7] = [[19.0, 8.0, 5.0, 8.0], [39.0, 8.0, 5.0, 8.0], [20.0, 25.0, 5.0, 8.0], [36.0, 25.0, 5.0, 8.0], [54.0, 13.0, 5.0, 7.0], [54.0, 33.0, 5.0, 8.0], [28.0, 43.0, 4.0, 5.0]];
/// Which part of the house a point is of, over its foot: 1 wall, 2 roof, 3 wood that is only a line.
fn part(p: (f32, f32)) -> u8 {
    // Nothing in it is upright any more.
    let q = (p.0 - (p.1 / 78.0).powi(2) * 5.0 * (p.0 / 37.0 - 1.0).signum() * 0.5, p.1);
    let roof = |mid: f32, half: f32, eave: f32, high: f32| { let u = (q.1 - eave) / high; (0.0..1.0).contains(&u) && (q.0 - mid).abs() < half * (1.0 - u).powf(1.55) + 0.5 };
    if roof(31.0, 23.0, 37.0, 25.0) || roof(56.5, 12.5, 46.0, 29.0) { return 2; }
    if (14.0..48.0).contains(&q.0) && (0.0..38.0).contains(&q.1) || (47.0..66.0).contains(&q.0) && (0.0..47.0).contains(&q.1) { return 1; }
    // A chimney, a porch on two posts, its vane.
    if (16.0..21.0).contains(&q.0) && (42.0..56.0).contains(&q.1) { return 1; }
    if (7.0..15.0).contains(&q.0) && (18.0..20.0).contains(&q.1) || (8.0..9.2).contains(&q.0) && (0.0..18.0).contains(&q.1) || (q.0 - 56.5).abs() < 0.5 && (74.0..77.5).contains(&q.1) { return 3; }
    0
}
fn house(s: &Style) -> Arc<RenderImage> {
    let (wide, tall) = HOUSE;
    let by = |night: f32, day: f32| if s.dark { night } else { day };
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    for y in 0..tall {
        for x in 0..wide {
            let p = (x as f32 + 0.5, tall as f32 - y as f32 - 0.5);
            let what = part(p);
            if what == 0 { continue; }
            let edge = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0)].iter().any(|o| part((p.0 + o.0, p.1 + o.1)) != what);
            let pane = |grow: f32| PANES.iter().any(|w| p.0 > w[0] - grow && p.0 < w[0] + w[2] + grow && p.1 > w[1] - grow && p.1 < w[1] + w[3] + grow);
            if pane(0.0) { sheet.set(x as usize, y as usize, by(0.06, 0.88)); continue; }
            let door = (29.0..35.0).contains(&p.0) && p.1 < 13.0 - ((p.0 - 32.0) / 3.0).powi(2) * 2.0;
            let alpha = if pane(1.0) { 0.62 } else if door { by(0.10, 0.90) } else if what == 3 { 0.60 } else if edge { by(0.58, 0.84) } else if what == 2 {
                // Shingles, some of them gone.
                if (y + (x / 5) % 2) % 4 == 0 { by(0.42, 0.74) } else if cloud(p.0 / 4.0, p.1 / 3.0, 1201) > 0.74 { by(0.06, 0.24) } else if order(x, y) < 0.5 { by(0.24, 0.56) } else { by(0.14, 0.42) }
            } else if y % 3 == 0 && noise(p.0 / 6.0 + y as f32, 1202) > 0.22 { by(0.32, 0.54) } else if order(x, y) < if p.0 > 47.0 { 0.42 } else { 0.24 } { by(0.20, 0.40) } else { by(0.08, 0.26) };
            sheet.set(x as usize, y as usize, alpha);
        }
    }
    sheet.image()
}

/// What of a pumpkin a point is, in its own measure (from -1 to 1 each way, up is up): 0 out, 1 rind, 2 what is cut out of it, 3 stalk.
fn gourd_at(u: f32, v: f32, face: u16) -> u8 {
    if (u - 0.10 * (v - 0.8)).abs() < 0.11 && (0.70..1.08).contains(&v) { return 3; }
    // Five lobes: its outline goes in between them.
    let lobes = [(0.0f32, 0.44f32), (-0.36, 0.42), (0.36, 0.42), (-0.62, 0.36), (0.62, 0.36)];
    if !lobes.iter().any(|&(at, r)| ((u - at) / r).powi(2) + ((v + 0.08) / (0.80 - 0.16 * at.abs())).powi(2) < 1.0) { return 0; }
    let eye = |at: f32| { let (dx, dy) = ((u - at).abs(), v - 0.02); (0.0..0.36).contains(&dy) && dx < 0.20 * (1.0 - dy / 0.40) };
    let nose = u.abs() < 0.08 * (1.0 - (v + 0.16) / 0.14) && (-0.16..-0.02).contains(&v);
    // The mouth is a curve with teeth; one grins and the other is afraid.
    let curve = if face == 0 { -0.44 + 0.62 * u * u } else { -0.30 - 0.36 * u * u };
    let tooth = ((u * 5.6 + 0.5).floor() as i32).rem_euclid(3) == 0;
    let mouth = u.abs() < 0.58 && (v - curve).abs() < 0.13 * (1.0 - (u / 0.62).powi(2)) + 0.03 && !(tooth && v > curve - 0.01);
    if eye(-0.32) || eye(0.32) || nose || mouth { 2 } else { 1 }
}
fn gourd_uv(wide: i32, x: i32, y: i32) -> (f32, f32) { let (w, h) = (wide as f32, gourd_tall(wide) as f32); ((x as f32 + 0.5 - w / 2.0) / (w / 2.0), 1.0 - (y as f32 + 0.5) / h * 1.92) }
fn gourd(s: &Style, wide: i32, face: u16) -> Arc<RenderImage> {
    let tall = gourd_tall(wide);
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    for y in 0..tall {
        for x in 0..wide {
            let (u, v) = gourd_uv(wide, x, y);
            match gourd_at(u, v, face) {
                0 => {}
                3 => sheet.set(x as usize, y as usize, 0.70),
                2 => sheet.tint(x as usize, y as usize, if s.dark { 0x2A1608 } else { 0x3A1C08 }, 0.90),
                _ => {
                    let edge = [(-1, 0), (1, 0), (0, 1)].iter().any(|o| { let (u, v) = gourd_uv(wide, x + o.0, y + o.1); gourd_at(u, v, face) == 0 });
                    let groove = [-0.52f32, -0.19, 0.19, 0.52].iter().any(|g| (u - g * (1.0 - 0.25 * (v + 0.08).powi(2) * 2.0)).abs() < 0.9 / wide as f32);
                    let light = 0.55 + 0.45 * (u * 0.5 + v * 0.6);
                    let colour = if edge || groove || order(x, y) > light { RIND[1] } else { RIND[0] };
                    sheet.tint(x as usize, y as usize, tone(colour, s.dark), 0.92);
                }
            }
        }
    }
    sheet.image()
}

const STONE: (i32, i32) = (18, 22);
fn stone(s: &Style, which: u16) -> Arc<RenderImage> {
    let (wide, tall) = STONE;
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    let lean = [0.10f32, -0.13, 0.05][which as usize % 3];
    let inside = |x: f32, up: f32| {
        let q = (x - 9.0 - up * lean, up);
        match which { 0 => q.0.abs() < 6.0 && (q.1 < 11.0 || q.0.hypot(q.1 - 11.0) < 6.0), 1 => (q.0.abs() < 1.7 && q.1 < 19.0) || (q.0.abs() < 6.0 && (11.0..14.4).contains(&q.1)) || (q.0.abs() < 4.6 && q.1 < 2.6), _ => q.0.abs() < 5.4 && q.1 < 14.0 - (q.0 * 0.9 + 2.0).max(0.0) * 0.5 }
    };
    for y in 0..tall {
        for x in 0..wide {
            let (fx, up) = (x as f32 + 0.5, tall as f32 - y as f32 - 0.5);
            if !inside(fx, up) { continue; }
            let edge = !inside(fx + 1.0, up) || !inside(fx - 1.0, up) || !inside(fx, up + 1.0);
            let words = which == 0 && [11, 8].contains(&(up as i32)) && (fx - 9.0 - up * lean).abs() < if up > 10.0 { 3.4 } else { 2.2 };
            let crack = which == 2 && (fx - 8.0 - 1.6 * (up * 0.9).sin()).abs() < 0.6 && up > 4.0;
            sheet.set(x as usize, y as usize, if edge { if s.dark { 0.62 } else { 0.78 } } else if words || crack { if s.dark { 0.05 } else { 0.80 } } else if order(x, y) < 0.4 { 0.36 } else { if s.dark { 0.18 } else { 0.22 } });
        }
    }
    sheet.image()
}
const SPIRIT: (i32, i32) = (24, 32);
/// How many strengths a ghost is drawn in, and how many ways its hem waves.
const FAINT: u16 = 5;
const HEMS: u16 = 4;
fn spirit(s: &Style, faint: u16, hem: u16) -> Arc<RenderImage> {
    let (wide, tall) = SPIRIT;
    let mut sheet = Sheet::new(wide as usize, tall as usize, s.ink, s.dark, s.scale);
    let strong = (faint + 1) as f32 / FAINT as f32;
    let wave = hem as f32 / HEMS as f32 * TAU;
    let inside = |x: f32, y: f32| {
        let q = x - 12.0 - 1.6 * (y / 7.0 + wave).sin() * smooth((y - 12.0) / 14.0);
        let half = if y < 10.0 { (1.0 - ((10.0 - y) / 8.4).powi(2)).max(0.0).sqrt() * 7.0 } else { 7.0 + 1.5 * (y - 10.0) / 18.0 };
        let arms = (rod((q.abs(), y), (6.0, 14.6), (9.2, 12.2), 1.5)) < 0.0;
        (q.abs() < half && y < 27.0 + 2.2 * (q * 0.95 + wave).sin() && y > 1.4) || arms
    };
    for y in 0..tall {
        for x in 0..wide {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            if !inside(fx, fy) { continue; }
            let q = fx - 12.0;
            let face = [-2.8f32, 2.8].iter().any(|e| ((q - e) / 1.4).hypot((fy - 9.0) / 2.0) < 1.0) || (q / 1.5).hypot((fy - 14.0) / 2.1) < 1.0;
            let edge = !inside(fx + 1.0, fy) || !inside(fx - 1.0, fy) || !inside(fx, fy - 1.0) || !inside(fx, fy + 1.0);
            // It is not all there: its weave opens towards the hem.
            let alpha = if face { if s.dark { 0.04 } else { 0.95 } } else if edge { if s.dark { 0.86 } else { 0.70 } } else if order(x, y) < 0.86 - 0.62 * smooth((fy - 8.0) / 20.0) { if s.dark { 0.68 } else { 0.10 } } else { if s.dark { 0.24 } else { 0.03 } };
            sheet.set(x as usize, y as usize, alpha * strong);
        }
    }
    sheet.image()
}
const BAT: [f32; 2] = [17.0, 9.0];
fn bat(s: &Style, pose: u16) -> Arc<RenderImage> {
    let rows: [[&str; 9]; 3] = [
        ["##             ##", "####         ####", " #####  #  ##### ", "  ############# ", "   ###########   ", "    ## ### ##    ", "       ###       ", "        #        ", "                 "],
        ["                 ", "       # #       ", "  ##   ###   ##  ", " ############### ", "#################", "### ## ### ## ###", "#      ###      #", "        #        ", "                 "],
        ["                 ", "       # #       ", "       ###       ", "    #########    ", "  #############  ", " ####  ###  #### ", "###    ###    ###", "##      #      ##", "#               #"],
    ];
    let mut sheet = Sheet::new(BAT[0] as usize, BAT[1] as usize, s.ink, s.dark, s.scale);
    // Against the moon it must be a shadow, and against the sky a shape: a dark body by day, a light one by night.
    for (y, row) in rows[pose as usize % 3].iter().enumerate() { for (x, b) in row.bytes().enumerate().take(17) { if b == b'#' { sheet.set(x, y, if s.dark { 0.70 } else { 0.84 }); } } }
    sheet.image()
}
/// The same in the tone of the paper of night, for the ones that cross the moon.
fn shade(s: &Style, pose: u16) -> Arc<RenderImage> { if s.dark { bat(&Style { ink: [26, 24, 22], ..s.clone() }, pose) } else { bat(s, pose) } }

const MANOR: u16 = 0;
const TREE: u16 = 1;
const GOURD: u16 = 100;
const STONES: u16 = 200;
const GHOST: u16 = 300;
const BATS: u16 = 400;
/// How long a ghost stays out, and every how long one comes by itself.
const HAUNTS: f32 = 9.0;
const NIGHTS: f32 = 34.0;
/// How long the bats of the house fly after a click.
const SWARM: f32 = 6.0;
/// How strong a ghost is `ago` seconds after it woke.
fn haunting(ago: f32) -> f32 { smooth(ago / 1.6) * smooth((HAUNTS - ago) / 2.4) }

fn woods(land: &Land, from: f32, to: f32) -> Vec<Tree> {
    let mut clear = vec![(manor(land).0, HOUSE.0 as f32 * 0.46), (hanger(land.full).x, hanger(land.full).tall * 0.30)];
    clear.extend(yard(land.full).iter().map(|y| (y.0, 7.0)));
    clear.extend(patch(land.full).iter().map(|g| (g.0, g.2 as f32 / 2.0)));
    foliage::woods(land, from, to, &clear, |t, own| if own < 0.62 || t.kind == Kind::Round { foliage::into(t, Kind::Bare) })
}

impl Theme for Halloween {
    fn key(&self) -> &'static str { "halloween" }
    fn title(&self) -> &'static str { mark!("Halloween") }
    fn view(&self) -> f32 { -76.0 }
    fn piece(&self, s: &Style, layer: usize, at: i32) -> Option<Piece> {
        let (from, to, land) = ((at * engrave::TILE) as f32 - 40.0, ((at + 1) * engrave::TILE) as f32 + 40.0, s.land);
        let (tree, m) = (hanger(land.full).hides(false), manor(&land));
        foliage::piece(s, layer, at, &woods(&land, from, to), &|x, d| tree(x, d)
            || part((x - m.0 + HOUSE.0 as f32 / 2.0, m.1 - d)) > 0
            || yard(land.full).iter().any(|y| (x - y.0).abs() < 6.0 && (-17.0..0.0).contains(&d))
            || patch(land.full).iter().any(|g| ((x - g.0) / (g.2 as f32 / 2.0)).powi(2) + ((d - g.1 + g.2 as f32 * 0.42) / (g.2 as f32 * 0.42)).powi(2) < 1.0))
    }
    fn trees(&self, land: &Land, from: f32, to: f32) -> Vec<Tree> { woods(land, from, to) }
    /// Always full, and bigger; by day it is there too, printed pale.
    fn orb(&self, s: &Style, _night: bool) -> Arc<RenderImage> {
        let n = ORB as i32;
        let mut sheet = Sheet::new(n as usize, n as usize, s.ink, s.dark, s.scale);
        let round = 31.0;
        for y in 0..n {
            for x in 0..n {
                let (dx, dy) = (x as f32 + 0.5 - ORB / 2.0, y as f32 + 0.5 - ORB / 2.0);
                let far = dx.hypot(dy);
                let glow = (1.0 - (far - round) / (ORB / 2.0 - round)).clamp(0.0, 1.0);
                if far < round {
                    let sea = smooth((cloud((dx + 60.0) / 10.0, (dy + 60.0) / 10.0, 1231) - 0.48) * 3.4);
                    let crater = [(-9.0f32, 12.0f32, 5.0f32), (13.0, -8.0, 4.0), (5.0, 17.0, 3.0), (-15.0, -9.0, 3.4)].iter().any(|c| ((dx - c.0).hypot(dy - c.1) - c.2).abs() < 0.6);
                    let alpha = if s.dark { if far > round - 1.0 { 0.66 } else if crater { 0.26 } else if order(x, y) < 0.92 - 0.46 * sea - 0.16 * smooth((far / round - 0.6) * 2.5) { 0.58 } else { 0.28 } }
                        else if far > round - 1.0 { 0.50 } else if crater { 0.34 } else if order(x, y) < 0.06 + 0.44 * sea + 0.20 * smooth((far / round - 0.55) * 2.2) { 0.26 } else { 0.03 };
                    sheet.set(x as usize, y as usize, alpha);
                } else if far > round + 1.5 && order(x, y) < glow * glow * 0.62 { sheet.tint(x as usize, y as usize, tone(CANDLE, s.dark), 0.10 + 0.18 * glow); }
            }
        }
        sheet.image()
    }
    fn fair(&self) -> bool { false }
    fn busy(&self, t: f32, touched: &Touched) -> bool { touched.get(&MANOR).is_some_and(|&(_, when)| t - when < SWARM) }
    fn prop(&self, s: &Style, n: u16) -> Arc<RenderImage> {
        match n {
            MANOR => house(s),
            TREE => foliage::old(s, &hanger(s.land.full), &Dress::Bare),
            n if n >= BATS + 10 => shade(s, n - BATS - 10),
            n if n >= BATS => bat(s, n - BATS),
            n if n >= GHOST => spirit(s, (n - GHOST) / HEMS, (n - GHOST) % HEMS),
            n if n >= STONES => stone(s, n - STONES),
            n => gourd(s, patch(s.land.full)[(n - GOURD) as usize].2, (n - GOURD) % 2),
        }
    }
    fn touched(&self, land: &Land, x: f32, d: f32) -> Option<u16> {
        if let Some(n) = patch(land.full).iter().position(|g| (x - g.0).abs() < g.2 as f32 / 2.0 + 1.0 && (g.1 - gourd_tall(g.2) as f32..g.1 + 3.0).contains(&d)) { return Some(GOURD + n as u16); }
        if let Some(n) = yard(land.full).iter().position(|y| (x - y.0).abs() < 10.0 && (-26.0..2.0).contains(&d)) { return Some(STONES + n as u16); }
        let m = manor(land);
        ((x - m.0).abs() < 34.0 && (m.1 - 74.0..m.1).contains(&d)).then_some(MANOR)
    }

    fn cast(&self, c: &mut Cast) {
        let (t, still, dark, full) = (if c.still { 3.0 } else { c.t }, c.still, c.style.dark, c.style.land.full);
        let (touched, clock) = (c.touched, c.t);
        let ago = |n: u16| touched.get(&n).map(|&(_, when)| clock - when).filter(|a| !still && *a >= 0.0);
        let light = if dark { 1.0 } else { 0.85 };

        // The house: its lamps tremble, and one of them goes out at times.
        let m = manor(&c.style.land);
        let (left, tall) = (m.0 - HOUSE.0 as f32 / 2.0, HOUSE.1 as f32);
        c.shots.stands.push(Put::whole((c.prop)(MANOR), left, m.1 - tall, HOUSE.0 as f32, tall));
        for (n, w) in PANES.iter().enumerate() {
            let own = hash(n as i32, 1211);
            if own < 0.16 { continue; }
            let steady = 0.72 + 0.18 * (t * (2.1 + own) + own * 20.0).sin() + 0.10 * (t * 7.3 + own * 9.0).sin();
            let out = if noise(t * 0.55 + n as f32 * 13.0, 1212) > 0.80 { 0.15 } else { 1.0 };
            let level = steady * out * light;
            let (x, d) = (left + w[0], m.1 - w[1] - w[3]);
            for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (pw, ph) = (((w[2] - 1.0) / 2.0).floor(), ((w[3] - 1.0) / 2.0).floor());
                lit(&mut c.shots.dots, x + i as f32 * (w[2] - pw), d + j as f32 * (w[3] - ph), [pw, ph], Some(tone(CANDLE, dark)), 0.92 * level);
            }
            if dark { foliage::glow(&mut c.shots.dots, x + w[2] / 2.0, d + w[3] / 2.0, 13.0, tone(CANDLE, dark), level); }
        }

        let tree = hanger(full);
        c.shots.stands.push(tree.put((c.prop)(TREE)));

        // The graves, and who comes out of them: each time from another one, or from the one that is clicked.
        let graves = yard(full);
        for &(x, which) in graves { c.shots.stands.push(Put::whole((c.prop)(STONES + which), x - 9.0, -4.0 - 22.0 + 1.0, 18.0, 22.0)); }
        let round = ((t - 5.0) / NIGHTS).floor();
        let own = (graves[(hash(round as i32, 1221) * graves.len().min(4) as f32) as usize % graves.len()].0, t - 5.0 - round * NIGHTS);
        let mut out: Vec<(f32, f32)> = graves.iter().enumerate().filter_map(|(n, g)| ago(STONES + n as u16).map(|a| (g.0, a))).collect();
        if still { out.push((graves[0].0, 4.6)); } else if t > 5.0 { out.push(own); }
        for (home, a) in out {
            let strong = haunting(a);
            if !(0.0..HAUNTS).contains(&a) || strong < 0.1 { continue; }
            let (w, h) = (SPIRIT.0 as f32, SPIRIT.1 as f32);
            let up = 10.0 + 34.0 * smooth(a / HAUNTS * 1.2) + 3.0 * (a * 1.5).sin();
            let x = home + 15.0 * (a * 0.8).sin() + a * 2.0;
            let level = ((strong * FAINT as f32) as u16).min(FAINT - 1);
            c.shots.air.push(Put::whole((c.prop)(GHOST + level * HEMS + (a * 5.0) as u16 % HEMS), (x - w / 2.0).round(), (-4.0 - h - up).round(), w, h));
        }

        // The pumpkins and the candle in each.
        for (n, &(x, root, wide)) in patch(full).iter().enumerate() {
            let tall = gourd_tall(wide);
            let (left, top) = (x - wide as f32 / 2.0, root - tall as f32);
            if left > c.to || left + (wide as f32) < c.from { continue; }
            c.shots.stands.push(Put::whole((c.prop)(GOURD + n as u16), left, top, wide as f32, tall as f32));
            let own = hash(n as i32, 1241);
            let mut burns = 1.0;
            if let Some(&(times, when)) = c.touched.get(&(GOURD + n as u16)) { let on = times % 2 == 0; let turn = smooth((c.t - when) / 0.35); burns = if on { turn } else { 1.0 - turn }; }
            if burns < 0.02 { continue; }
            let flame = if still { 1.0 } else { (0.80 + 0.14 * (t * (5.0 + 2.0 * own) + own * 30.0).sin() + 0.12 * (noise(t * 6.0 + own * 50.0, 1242) - 0.5)) * burns };
            // The candle is low in it: what is cut there is the brightest.
            for y in 0..tall {
                let mut run: Option<i32> = None;
                for px in 0..=wide {
                    let cut = px < wide && { let (u, v) = gourd_uv(wide, px, y); gourd_at(u, v, n as u16 % 2) == 2 };
                    match (cut, run) {
                        (true, None) => run = Some(px),
                        (false, Some(from)) => {
                            let low = y as f32 / tall as f32;
                            lit(&mut c.shots.dots, left + from as f32, top + y as f32, [(px - from) as f32, 1.0], Some(tone(if low > 0.62 { HOT } else { CANDLE }, dark)), flame * 0.96);
                            run = None;
                        }
                        _ => {}
                    }
                }
            }
            if dark {
                foliage::glow(&mut c.shots.dots, x, root - tall as f32 * 0.45, wide as f32 * 1.35, tone(CANDLE, dark), flame);
                for g in 0..16 { let of = |salt: i32| hash(g + 16 * n as i32, 1251 + salt); let far = (of(0) + of(1) - 1.0) * wide as f32 * 1.6; lit(&mut c.shots.dots, (x + far).round(), (root + 1.0 + 7.0 * of(2)).round(), [2.0, 1.0], Some(tone(CANDLE, dark)), flame * 0.30 * (1.0 - far.abs() / (wide as f32 * 1.7))); }
            }
        }

        // Bats: some go round the moon and others cross the sky in jerks; a click on the house sends out all it had.
        let beat = |n: i32| if still { (n % 3) as u16 } else { [0, 1, 2, 1][((t * (4.4 + hash(n, 1261)) + hash(n, 1262) * 4.0) as usize) % 4] };
        let [w, h] = BAT;
        let fly = |c: &mut Cast, n: i32, x: f32, d: f32| {
            if x < c.from + 24.0 || x > c.to - 24.0 || d < c.top + 6.0 { return; }
            let over = c.orb.is_some_and(|o| (x - o.0).hypot(d - o.1) < 31.0);
            let put = Put::whole((c.prop)(BATS + beat(n) + if over { 10 } else { 0 }), (x - w / 2.0).round(), (d - h / 2.0).round(), w, h);
            if c.style.quiet(x, d) > 0.75 { c.shots.sky.push(put); }
        };
        if let Some(orb) = c.orb {
            for n in 0..6 {
                let own = |salt: i32| hash(n, 1271 + salt);
                let turn = t * (0.30 + 0.20 * own(0)) * if n % 2 == 0 { 1.0 } else { -1.0 } + own(1) * TAU;
                let far = 30.0 + 48.0 * own(2) + 9.0 * (t * 0.9 + own(3) * TAU).sin();
                fly(c, n, orb.0 + turn.cos() * far * 1.35, orb.1 + turn.sin() * far * 0.62 + 4.0 * (t * 3.1 + own(4) * TAU).sin());
            }
        }
        for n in 0..if full { 6 } else { 3 } {
            let own = |salt: i32| hash(n, 1281 + salt);
            let span = c.to - c.from + 120.0;
            let x = c.from - 60.0 + (own(0) * span + t * (24.0 + 14.0 * own(1))).rem_euclid(span) + 16.0 * (t * 1.1 + own(2) * TAU).sin();
            fly(c, 10 + n, if n % 2 == 0 { x } else { c.from + c.to - x }, c.top * (0.62 + 0.26 * own(3)) + 13.0 * (t * 1.7 + own(4) * TAU).sin());
        }
        if let Some(a) = ago(MANOR).filter(|a| *a < SWARM) {
            for n in 0..16 {
                let own = |salt: i32| hash(n, 1291 + salt);
                let a = a - 0.7 * own(0);
                if a < 0.0 { continue; }
                let go = 1.0 - (-a * 0.55).exp();
                let turn = -PI * (0.12 + 0.76 * own(1));
                let (x, d) = (m.0 + turn.cos() * 620.0 * go + 12.0 * (a * 5.0 + own(2) * TAU).sin(), m.1 - 44.0 + turn.sin() * 560.0 * go + 9.0 * (a * 6.1 + own(3) * TAU).cos());
                if x < c.from + 24.0 || x > c.to - 24.0 || d < c.top + 6.0 || a > SWARM - 1.2 { continue; }
                c.shots.sky.push(Put::whole((c.prop)(BATS + beat(40 + n)), (x - w / 2.0).round(), (d - h / 2.0).round(), w, h));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_click_finds_the_pumpkins_the_graves_and_the_house() {
        for full in [true, false] {
            let land = Land::new(full, 650.0);
            for (n, g) in patch(full).iter().enumerate() { assert_eq!(Halloween.touched(&land, g.0, -8.0), Some(GOURD + n as u16)); }
            for (n, y) in yard(full).iter().enumerate() { assert_eq!(Halloween.touched(&land, y.0, -12.0), Some(STONES + n as u16)); }
            let m = manor(&land);
            assert_eq!(Halloween.touched(&land, m.0, m.1 - 50.0), Some(MANOR));
        }
        assert_eq!(Halloween.touched(&Land::new(true, 650.0), 0.0, -300.0), None);
    }
    #[test]
    fn a_ghost_comes_slowly_and_leaves_nothing() {
        assert!(haunting(0.0) == 0.0 && haunting(4.0) == 1.0 && haunting(HAUNTS) == 0.0 && haunting(0.4) < 0.3);
    }
    #[test]
    fn a_pumpkin_has_a_face_and_fits() {
        for wide in [14, 18, 26] { for face in [0, 1] {
            let count = |what: u8| (0..gourd_tall(wide)).flat_map(|y| (0..wide).map(move |x| (x, y))).filter(|&(x, y)| { let (u, v) = gourd_uv(wide, x, y); gourd_at(u, v, face) == what }).count();
            assert!(count(2) * 14 > count(1) && count(2) * 2 < count(1) && count(3) > 0, "{wide} {face}: {} {}", count(1), count(2));
        } }
    }
}
