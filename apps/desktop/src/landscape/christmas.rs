//! Christmas: the same engraving in winter. Snow on the ranges and the firs, a hamlet with lit windows and smoke, a fir with a
//! garland and a star, snow falling in three depths and, very rarely, a sleigh across the moon. The only colour is the warm one of
//! those lamps, of the star and of what the snowmen wear; all the rest is the ink, so by day the snow is the paper and by night it is what shines.
//!
//! Where everything stands is here; how it is drawn, in `christmas/art.rs`.
pub(super) mod art;
mod snowman;
use super::{engrave::{self, Piece, Style}, theme::{Cast, Dot, Put, Theme, Touched}, world::{Kind, Land, Tree, Tuft, hash, smooth}};
use gpui::RenderImage;
use std::sync::Arc;

pub struct Christmas;

/// The lamps, by night and by day: amber for the windows, ember among the garland, pale gold for the star.
const AMBER: (u32, u32) = (0xF2B462, 0xC07A2C);
const EMBER: (u32, u32) = (0xE5825A, 0xAE4F34);
const GOLD: (u32, u32) = (0xF6D27E, 0xB4861F);
fn warm(pair: (u32, u32), dark: bool) -> u32 { if dark { pair.0 } else { pair.1 } }
/// The white of the paper, for the snow by day.
const PAPER: u32 = 0xFFFFFF;

/// A bit of snow. By night it is the ink, which is light; by day the paper, with its little shade under it.
fn snow(dots: &mut Vec<Dot>, dark: bool, x: f32, d: f32, size: f32, level: f32) {
    if level <= 0.015 { return; }
    if dark { dots.push(Dot { x, d, size: [size, size], colour: None, level: level.min(1.0), round: true }); return; }
    dots.push(Dot { x: x + 0.5, d: d + 1.0, size: [size, size], colour: None, level: level * 0.36, round: true });
    dots.push(Dot { x, d, size: [size, size], colour: Some(PAPER), level: (level * 1.9).min(0.98), round: true });
}

/// What a house looks like: its long side, its gable, or the church.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form { Side, Gable, Church }
/// A house: the middle of its foot (`x`, `root` as `d`) and the size of its walls and of its roof.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct House { pub x: f32, pub root: f32, pub form: Form, pub wide: i32, pub wall: i32, pub roof: i32, pub chimney: bool }
pub const fn house(x: f32, root: f32, form: Form, wide: i32, wall: i32, roof: i32, chimney: bool) -> House { House { x, root, form, wide, wall, roof, chimney } }
/// Two hamlets at the sides of the pet's ground, and a few more that only a wide window reaches. The ones higher up are farther.
const VILLAGE: [House; 15] = [
    // Two small ones up the hill near the middle, so that a narrow window has its village too.
    house(-112.0, -23.0, Form::Gable, 18, 10, 10, false),
    house(88.0, -22.0, Form::Side, 22, 10, 10, true),
    house(-294.0, -20.0, Form::Church, 40, 15, 12, false),
    house(-240.0, -8.0, Form::Side, 36, 17, 15, true),
    house(-192.0, -20.0, Form::Gable, 22, 12, 12, false),
    house(-368.0, -12.0, Form::Gable, 28, 15, 16, true),
    house(254.0, -11.0, Form::Gable, 30, 17, 17, true),
    house(299.0, -23.0, Form::Side, 30, 12, 12, false),
    house(350.0, -8.0, Form::Side, 40, 16, 15, true),
    house(-566.0, -10.0, Form::Side, 34, 15, 14, true),
    house(-616.0, -19.0, Form::Gable, 22, 12, 13, false),
    house(530.0, -10.0, Form::Side, 34, 15, 14, true),
    house(578.0, -20.0, Form::Gable, 22, 12, 13, false),
    house(-762.0, -12.0, Form::Gable, 28, 15, 15, true),
    house(744.0, -13.0, Form::Gable, 26, 14, 14, true),
];
/// The small chat has less ground: two houses at one side of the tree and three at the other.
const HAMLET: [House; 5] = [
    house(-142.0, -8.0, Form::Side, 30, 14, 13, true),
    house(-104.0, -16.0, Form::Gable, 20, 11, 11, false),
    house(62.0, -8.0, Form::Side, 30, 14, 13, true),
    house(152.0, -12.0, Form::Gable, 20, 12, 12, false),
    house(188.0, -7.0, Form::Gable, 18, 10, 10, false),
];
/// Firs of its own, behind and between the houses: the usual woods stand where the village is now. `x`, root, height and kind.
type Fir = (f32, f32, f32, Kind);
const GROVE: [Fir; 17] = [
    (-700.0, -9.0, 44.0, Kind::Fir), (-520.0, -12.0, 50.0, Kind::Spruce), (-428.0, -8.0, 54.0, Kind::Spruce), (-408.0, -5.0, 32.0, Kind::Fir),
    (-328.0, -23.0, 46.0, Kind::Fir), (-268.0, -23.0, 34.0, Kind::Spruce), (-212.0, -20.0, 40.0, Kind::Spruce), (-168.0, -9.0, 50.0, Kind::Fir),
    (-148.0, -5.0, 22.0, Kind::Young), (196.0, -12.0, 40.0, Kind::Fir), (210.0, -6.0, 22.0, Kind::Young), (230.0, -21.0, 46.0, Kind::Spruce),
    (322.0, -20.0, 46.0, Kind::Fir), (390.0, -10.0, 56.0, Kind::Spruce), (408.0, -6.0, 34.0, Kind::Fir), (482.0, -9.0, 48.0, Kind::Spruce), (664.0, -11.0, 46.0, Kind::Fir),
];
const COPSE: [Fir; 7] = [
    (-190.0, -7.0, 30.0, Kind::Fir), (-168.0, -5.0, 20.0, Kind::Young), (-84.0, -10.0, 40.0, Kind::Spruce), (-68.0, -5.0, 22.0, Kind::Fir),
    (41.0, -10.0, 32.0, Kind::Spruce), (78.0, -13.0, 26.0, Kind::Fir), (170.0, -13.0, 34.0, Kind::Fir),
];
pub fn village(full: bool) -> &'static [House] { if full { &VILLAGE } else { &HAMLET } }

/// The decorated fir: the middle of its foot and how tall it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Grand { pub x: f32, pub root: f32, pub tall: i32 }
pub fn grand(full: bool) -> Grand { if full { Grand { x: 150.0, root: -5.0, tall: 104 } } else { Grand { x: 108.0, root: -4.0, tall: 66 } } }

/// The snowmen: the middle of the foot, the root and how big. A big one and a little one beside it, and in a wide window two more.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Snowman { pub x: f32, pub root: f32, pub big: bool }
const FAMILY: [Snowman; 4] = [Snowman { x: -66.0, root: -4.0, big: true }, Snowman { x: -40.0, root: -4.0, big: false }, Snowman { x: 434.0, root: -4.0, big: true }, Snowman { x: -472.0, root: -4.0, big: false }];
const COUPLE: [Snowman; 2] = [Snowman { x: -54.0, root: -4.0, big: true }, Snowman { x: 133.0, root: -4.0, big: false }];
pub fn snowmen(full: bool) -> &'static [Snowman] { if full { &FAMILY } else { &COUPLE } }
impl Snowman {
    fn left(&self) -> f32 { self.x - snowman::size(self.big).0 as f32 / 2.0 }
    fn top(&self) -> f32 { self.root - snowman::size(self.big).1 as f32 }
    fn half(&self) -> f32 { if self.big { 11.0 } else { 7.5 } }
    fn hides(&self, x: f32, d: f32) -> bool { (x - self.x).abs() < self.half() && snowman::hides(self.big, x - self.left(), d - self.top()) }
    fn under(&self, x: f32, d: f32) -> bool { (x - self.x).abs() <= self.half() + 2.0 && (self.top()..=self.root + 2.0).contains(&d) }
}
/// How long one greets who clicks it, and every how long it does so by itself.
const GREETS: f32 = 2.2;
const CALLS: f32 = 23.0;
/// How far into its greeting snowman `n` is at second `t`, from 0 to 1.
fn greeting(n: usize, t: f32, touched: Option<&(u32, f32)>) -> Option<f32> {
    if let Some(ago) = touched.map(|&(_, when)| t - when).filter(|ago| (0.0..GREETS).contains(ago)) { return Some(ago / GREETS); }
    let own = (t + 9.0 * n as f32 - 4.0).rem_euclid(CALLS);
    (t > 4.0 && own < GREETS).then_some(own / GREETS)
}

/// The props, by number: the houses from 0, the tree, the puffs of smoke and the two inks of the sleigh.
const TREE: u16 = 100;
pub const PUFF: u16 = 200;
const PUFFS: u16 = 6;
const SLEIGH: u16 = 300;
/// The same over the moon, where it is a shadow.
const SHADOW: u16 = 301;
/// The snowmen, big and little, each in all its poses.
const SNOWMAN: u16 = 400;

/// How much a lamp is lit at `night`: each has its own moment of the dusk, so they come on one by one.
pub fn lamp(night: f32, own: f32) -> f32 { smooth((night - (0.22 + 0.62 * own)) / 0.14) }

/// The sleigh: every so often, and only for a while. Where it is of its way, from 0 to 1.
const EVERY: f32 = 283.0;
const FIRST: f32 = 27.0;
const TAKES: f32 = 15.0;
pub fn crossing(t: f32) -> Option<f32> {
    let at = (t - FIRST).rem_euclid(EVERY) / TAKES;
    (t >= FIRST && at < 1.0).then_some(at)
}

/// How long the garland takes to run once.
const RUNS: f32 = 1.9;

/// Snow in the air in three depths: how many over 2400 points, how fast down, how big, how strong by night and by day, how far it
/// sways and how much the wind takes it.
pub struct Fall { count: i32, speed: f32, size: f32, dark: f32, light: f32, sway: f32, blown: f32 }
const FALLS: [Fall; 3] = [
    Fall { count: 300, speed: 7.0, size: 1.5, dark: 0.46, light: 0.34, sway: 3.0, blown: 0.8 },
    Fall { count: 190, speed: 12.0, size: 2.5, dark: 0.66, light: 0.48, sway: 6.0, blown: 1.8 },
    Fall { count: 80, speed: 19.0, size: 3.0, dark: 0.88, light: 0.62, sway: 9.0, blown: 3.4 },
];
/// How far under the line of the pet a flake goes before it is gone.
const LANDS: f32 = 30.0;
/// The flakes at second `t` between `from` and `to`, over a sky `top` points high: where, how big, how strong and whether it is one
/// of the near ones that show their arms. `blow` is what the wind does at an `x`.
pub fn flakes(t: f32, from: f32, to: f32, top: f32, dark: bool, blow: impl Fn(f32) -> f32) -> impl Iterator<Item = (f32, f32, f32, f32, bool)> {
    let high = LANDS - top;
    let blow = std::rc::Rc::new(blow);
    FALLS.iter().enumerate().flat_map(move |(layer, f)| {
        let (seed, blow) = (401 + 20 * layer as i32, blow.clone());
        (0..f.count).filter_map(move |n| {
            let own = |salt: i32| hash(n, seed + salt);
            // Each has its place in points from the middle, the same in any window.
            let home = (own(0) - 0.5) * 2400.0;
            if home < from - 40.0 || home > to + 40.0 { return None; }
            let pace = f.speed * (0.8 + 0.4 * own(2));
            let d = top + (own(1) + t * pace / high).rem_euclid(1.0) * high;
            let x = home + f.sway * (t * (0.5 + 0.5 * own(3)) + own(4) * 6.3).sin() + blow(home) * f.blown;
            let fade = smooth((LANDS - d) / 26.0) * smooth((d - top) / 40.0);
            let level = if dark { f.dark } else { f.light } * (0.65 + 0.35 * own(5)) * fade;
            (level > 0.02 && x >= from && x <= to).then_some((x, d, f.size, level, layer == 2 && own(6) > 0.4))
        })
    })
}

impl House {
    /// The size of its drawing.
    pub fn size(&self) -> (i32, i32) { art::house_size(self) }
    pub fn left(&self) -> f32 { (self.x - self.size().0 as f32 / 2.0).round() }
    pub fn top(&self) -> f32 { self.root - self.size().1 as f32 }
    /// Whether a point of the world is behind it.
    pub fn hides(&self, x: f32, d: f32) -> bool { art::house_hides(self, x - self.left(), d - self.top()) }
    /// Whether a click there is on it.
    pub fn under(&self, x: f32, d: f32) -> bool { (x - self.x).abs() <= self.size().0 as f32 / 2.0 && (self.top() - 2.0..=self.root + 3.0).contains(&d) }
}
impl Grand {
    fn half(&self) -> f32 { self.tall as f32 * 0.29 }
    fn left(&self) -> f32 { self.x - art::grand_wide(self.tall) as f32 / 2.0 }
    fn top(&self) -> f32 { self.root - self.tall as f32 }
    fn hides(&self, x: f32, d: f32) -> bool { art::grand_hides(self.tall, x - self.left(), d - self.top()) }
    fn under(&self, x: f32, d: f32) -> bool { (x - self.x).abs() <= self.half() && (self.top() - 6.0..=self.root).contains(&d) }
}

/// The firs of the usual woods, but for those where something of the village stands, and its own.
fn woods(land: &Land, from: f32, to: f32) -> Vec<Tree> {
    let mut all = land.trees(from, to);
    all.retain(|t| {
        let room = Tree::spread(t.kind, t.tall) + 3.0;
        village(land.full).iter().all(|h| (t.x - h.x).abs() > h.size().0 as f32 / 2.0 + room) && (t.x - grand(land.full).x).abs() > grand(land.full).half() + room
            && snowmen(land.full).iter().all(|m| (t.x - m.x).abs() > m.half() + room)
    });
    // No full crowns in winter: young firs stand where they were.
    for t in &mut all { if t.kind == Kind::Round { t.kind = Kind::Young; } }
    let own = if land.full { &GROVE[..] } else { &COPSE[..] };
    all.extend(own.iter().filter(|f| f.0 >= from && f.0 <= to).map(|&(x, root, tall, kind)| Tree { x, root, tall, kind, seed: (x as i32).rem_euclid(251) as u8 }));
    // The higher the foot the farther it stands: those go first.
    all.sort_by(|a, b| a.root.total_cmp(&b.root));
    all
}

/// A dot of a lamp, square as the panes of a window are.
pub fn lit(dots: &mut Vec<Dot>, x: f32, d: f32, size: [f32; 2], colour: Option<u32>, level: f32) { if level > 0.015 { dots.push(Dot { x, d, size, colour, level: level.min(1.0), round: false }); } }

/// What lives in a house, the thing `n` of its theme: its lamps and its smoke, whose drawings are the props from `PUFF`.
pub fn hearth(c: &mut Cast, n: usize, h: &House) {
    let (t, night, still, dark, amber) = (c.t, c.night, c.still, c.style.dark, warm(AMBER, c.style.dark));
    let (left, top, dot) = (h.left(), h.top(), lit);
    // Its lamp follows the night, unless someone has put it the other way.
    let base = lamp(night, hash(n as i32, 441));
    let mut on = base;
    if let Some(&(times, when)) = c.touched.get(&(n as u16)) {
        let other = |odd: bool| if odd { if night > 0.5 { 0.0 } else { 1.0 } } else { base };
        let turning = if still { 1.0 } else { smooth((t - when) / 0.28) };
        on = other(times % 2 == 0) * (1.0 - turning) + other(times % 2 == 1) * turning;
    }
    if on > 0.01 {
        for (k, w) in art::windows(h).iter().enumerate() {
            let (x, d, [wide, tall]) = (left + w[0] as f32, top + w[1] as f32, [w[2] as f32, w[3] as f32]);
            let flicker = if still { 1.0 } else { 0.93 + 0.07 * (t * (1.7 + hash(n as i32, 443 + k as i32)) + k as f32 * 2.1).sin() };
            let strong = on * flicker;
            // Four panes with their cross between them.
            let (pw, ph) = (((wide - 1.0) / 2.0).floor().max(1.0), ((tall - 1.0) / 2.0).floor().max(1.0));
            for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                dot(&mut c.shots.dots, x + i as f32 * (wide - pw), d + j as f32 * (tall - ph), [pw, ph], Some(amber), strong * if dark { 0.88 } else { 0.8 });
            }
            // Its glow, engraved: dots that thin out round it, and a little light on the snow below.
            let (mx, my) = (x + wide / 2.0, d + tall / 2.0);
            for g in 0..18 {
                let of = |salt: i32| hash(g + 31 * (n as i32 * 4 + k as i32), salt);
                let (turn, far) = ((g as f32 + of(451)) / 18.0 * std::f32::consts::TAU, 0.6 + 6.5 * of(452));
                let (gx, gy) = ((mx + turn.cos() * (wide / 2.0 + far)).round(), (my + turn.sin() * (tall / 2.0 + far * 0.8)).round());
                dot(&mut c.shots.dots, gx, gy, [1.0, 1.0], Some(amber), strong * if dark { 0.34 * (1.0 - far / 7.6) } else { 0.16 * (1.0 - far / 7.6) });
            }
            if dark {
                for g in 0..9 {
                    let of = |salt: i32| hash(g + 17 * (n as i32 * 4 + k as i32), salt);
                    let down = of(453);
                    dot(&mut c.shots.dots, (mx + (of(454) - 0.5) * (6.0 + 12.0 * down)).round(), (h.root + 1.0 + 8.0 * down).round(), [2.0, 1.0], Some(amber), strong * 0.30 * (1.0 - down));
                }
            }
        }
    }
    if h.chimney {
        let (cx, cd) = art::chimney(h);
        let (cx, cd) = (left + cx, top + cd);
        // Puffs that go up one after another, lean with the wind and thin out.
        let lean = if still { 0.0 } else { c.wind.bend(cx, t) };
        for k in 0..5 {
            let p = (t / 7.5 + k as f32 / 5.0 + hash(n as i32, 461)).rem_euclid(1.0);
            let stage = ((p * PUFFS as f32) as u16).min(PUFFS - 1);
            let size = art::puff_size(stage);
            let x = cx + 15.0 * p * p + 2.0 * (p * 9.0 + n as f32).sin() + lean * p * 2.4;
            let d = cd - 3.0 - 34.0 * p;
            c.shots.air.push(Put::whole((c.prop)(PUFF + stage), x - size / 2.0, d - size / 2.0, size, size));
        }
    }
}

/// The snow in the air, the one a gust shakes from these trees and the powder of a click.
pub fn weather(c: &mut Cast, trees: &[Tree]) {
    let (t, still, dark) = (c.t, c.still, c.style.dark);
    // The snow, behind the words quieter.
    let wind = c.wind;
    for (x, d, size, level, arms) in flakes(t, c.from, c.to, c.top, dark, |x| if still { 0.0 } else { wind.bend(x, t) }) {
        let level = level * (0.1 + 0.9 * c.style.quiet(x, d));
        if arms {
            // Six arms, as engravers cut a flake: white at night, inked by day.
            let strong = level * if dark { 0.85 } else { 0.8 };
            lit(&mut c.shots.dots, x - 0.5, d - 0.5, [2.0, 2.0], None, strong);
            for (dx, dy) in [(0.0, -3.0), (0.0, 3.0), (-2.5, -1.5), (2.5, -1.5), (-2.5, 1.5), (2.5, 1.5)] {
                lit(&mut c.shots.dots, x + dx - 0.5, d + dy - 0.5, [1.0, 1.0], None, strong * 0.75);
                lit(&mut c.shots.dots, x + dx * 0.5 - 0.5, d + dy * 0.5 - 0.5, [1.0, 1.0], None, strong * 0.75);
            }
        } else {
            snow(&mut c.shots.dots, dark, x, d, size, level);
        }
    }
    if still { return; }

    // A gust shakes the snow from the branches it reaches.
    let shaken = |x: f32, high: f32, root: f32, spread: f32, seed: i32, dots: &mut Vec<Dot>| {
        let Some((ago, push)) = c.wind.shaken(x, t) else { return };
        for k in 0..(10.0 + high / 4.0) as i32 {
            let of = |salt: i32| hash(k + seed * 53, salt);
            let ago = ago - 0.18 * of(491);
            if ago < 0.0 { continue; }
            let up = 0.25 + 0.65 * of(492);
            let from = x + (of(493) - 0.5) * 2.0 * spread * (1.0 - up);
            let d = root - high * up + 4.0 * ago + 26.0 * ago * ago;
            if d > root { continue; }
            let size = if of(494) > 0.6 { 2.5 } else { 1.5 };
            snow(dots, dark, from + push * 2.4 * ago + (of(495) - 0.5) * 9.0 * ago, d, size, (if dark { 0.8 } else { 0.6 }) * (1.0 - ago / 1.5).max(0.0) * smooth(ago / 0.1));
        }
    };
    for tree in trees { if tree.tall > 18.0 { shaken(tree.x, tree.tall, tree.root, Tree::spread(tree.kind, tree.tall), tree.x as i32, &mut c.shots.dots); } }
    // A click raises powder.
    if let Some((x, from, born)) = c.stir {
        let ago = t - born;
        if (0.0..0.9).contains(&ago) {
            for k in 0..30 {
                let of = |salt: i32| hash(k, salt);
                let (go, up, phase) = ((of(501) - 0.5) * 70.0, 6.0 + 30.0 * of(502), ago / 0.9);
                let size = if of(503) > 0.7 { 2.5 } else { 1.5 };
                snow(&mut c.shots.dots, dark, x + go * (1.0 - (1.0 - phase).powi(2)), from - up * (std::f32::consts::PI * phase * (0.7 + 0.3 * of(504))).sin().max(0.0), size, (if dark { 0.85 } else { 0.65 }) * (1.0 - phase));
            }
        }
    }
}

impl Theme for Christmas {
    fn key(&self) -> &'static str { "christmas" }
    fn title(&self) -> &'static str { mark!("Navidad") }
    fn view(&self) -> f32 { 108.0 }

    fn piece(&self, s: &Style, layer: usize, at: i32) -> Option<Piece> {
        let from = at * engrave::TILE;
        let (from_x, to_x) = (from as f32 - 40.0, (from + engrave::TILE) as f32 + 40.0);
        let trees = woods(&s.land, from_x, to_x);
        let houses: Vec<House> = village(s.land.full).iter().copied().filter(|h| h.x > from_x - 30.0 && h.x < to_x + 30.0).collect();
        let (tree, full) = (grand(s.land.full), s.land.full);
        let hidden = move |x: f32, d: f32| trees.iter().any(|t| t.hides(x, d)) || houses.iter().any(|h| h.hides(x, d)) || tree.hides(x, d) || snowmen(full).iter().any(|m| m.hides(x, d));
        art::piece(s, layer, from, &hidden)
    }
    fn trees(&self, land: &Land, from: f32, to: f32) -> Vec<Tree> { woods(land, from, to) }
    fn tree(&self, s: &Style, t: &Tree) -> Arc<RenderImage> { art::fir(s, t.kind, t.seed, t.tall) }
    /// Only some dry grass comes out of the snow.
    fn tufts(&self, land: &Land, from: f32, to: f32) -> Vec<Tuft> { land.tufts(from, to).into_iter().filter(|t| hash(t.x as i32, 431) < 0.34).collect() }

    fn orb(&self, s: &Style, night: bool) -> Arc<RenderImage> { art::orb(s, night) }
    fn sinks(&self) -> f32 { 40.0 }
    fn fair(&self) -> bool { false }
    fn busy(&self, t: f32, touched: &Touched) -> bool { crossing(t).is_some() || touched.iter().any(|(&n, &(_, when))| n >= SNOWMAN && t - when < GREETS) }

    fn prop(&self, s: &Style, n: u16) -> Arc<RenderImage> {
        match n {
            TREE => art::grand(s, grand(s.land.full).tall),
            SLEIGH => art::sleigh(s, false),
            SHADOW => art::sleigh(s, true),
            n if n >= SNOWMAN => snowman::draw(s, (n - SNOWMAN) / snowman::POSES < 1, (n - SNOWMAN) % snowman::POSES),
            n if n >= PUFF => art::puff(s, n - PUFF),
            n => art::house(s, &village(s.land.full)[n as usize]),
        }
    }
    fn touched(&self, land: &Land, x: f32, d: f32) -> Option<u16> {
        if grand(land.full).under(x, d) { return Some(TREE); }
        if let Some(n) = snowmen(land.full).iter().position(|m| m.under(x, d)) { return Some(SNOWMAN + n as u16); }
        village(land.full).iter().position(|h| h.under(x, d)).map(|n| n as u16)
    }

    fn cast(&self, c: &mut Cast) {
        let (t, night, still, dark, full) = (c.t, c.night, c.still, c.style.dark, c.style.land.full);
        let (amber, ember, gold) = (warm(AMBER, dark), warm(EMBER, dark), warm(GOLD, dark));
        let (first, last) = (c.from, c.to);
        let seen = |x: f32, wide: f32| x + wide >= first && x <= last;
        let dot = |dots: &mut Vec<Dot>, x: f32, d: f32, size: [f32; 2], colour: Option<u32>, level: f32| if level > 0.015 { dots.push(Dot { x, d, size, colour, level, round: false }) };

        // The houses, their lamps and their smoke.
        for (n, h) in village(full).iter().enumerate() {
            let (wide, tall) = h.size();
            let (left, top) = (h.left(), h.top());
            if !seen(left - 30.0, wide as f32 + 60.0) { continue; }
            c.shots.stands.push(Put::whole((c.prop)(n as u16), left, top, wide as f32, tall as f32));

            hearth(c, n, h);
        }

        // The decorated fir: its garland, its star, and the garland running when it is clicked.
        let tree = grand(full);
        if seen(tree.left(), art::grand_wide(tree.tall) as f32) {
            let (left, top, wide) = (tree.left().round(), tree.top(), art::grand_wide(tree.tall) as f32);
            c.shots.stands.push(Put::whole((c.prop)(TREE), left, top, wide, tree.tall as f32));
            let ran = c.touched.get(&TREE).map(|&(_, when)| t - when).filter(|ago| !still && (0.0..RUNS).contains(ago));
            for (k, &(bx, by)) in art::garland(tree.tall).iter().enumerate() {
                let own = hash(k as i32, 471);
                let colour = if k % 3 == 2 { ember } else { amber };
                let twinkle = if still { 1.0 } else { 0.58 + 0.42 * (t * (1.0 + 1.5 * hash(k as i32, 472)) + own * 31.0).sin() };
                let mut lit = lamp(night, own) * twinkle;
                // The wave of a click goes down the tree, by day too.
                if let Some(ago) = ran {
                    let at = by / tree.tall as f32;
                    let front = ago / (RUNS - 0.5);
                    lit = lit * smooth(1.0 - ago / 0.2).max(smooth((ago - RUNS + 0.5) / 0.5)) + (-((at - front) / 0.11).powi(2)).exp() + 0.45 * smooth((front - at) / 0.1) * smooth((RUNS - ago) / 0.5);
                }
                let lit = lit.min(1.0);
                let (x, d) = (left + bx, top + by);
                dot(&mut c.shots.dots, x - 0.25, d - 0.25, [2.5, 2.5], Some(colour), lit);
                if lit > 0.05 { for (gx, gy) in [(-1.5, 0.5), (2.5, 0.5), (0.5, -1.5), (0.5, 2.5), (-1.0, -1.0), (2.0, 2.0), (2.0, -1.0), (-1.0, 2.0)] { dot(&mut c.shots.dots, x + gx, d + gy, [1.0, 1.0], Some(colour), lit * 0.30); } }
            }
            let shine = if still { 1.0 } else { 0.88 + 0.12 * (t * 1.3).sin() } + ran.map_or(0.0, |ago| 0.2 * smooth(1.0 - (ago - RUNS + 0.6).abs() / 0.6));
            let (sx, sd) = (left + wide / 2.0, top + art::STAR);
            for &(x, y, w, h, level) in &art::STAR_SHAPE { dot(&mut c.shots.dots, sx + x, sd + y, [w, h], Some(gold), (level * shine * (0.72 + 0.28 * night)).min(1.0)); }
            for g in 0..22 {
                let (turn, far) = ((g as f32 + hash(g, 481)) / 22.0 * std::f32::consts::TAU, 6.0 + 9.0 * hash(g, 482));
                dot(&mut c.shots.dots, (sx + turn.cos() * far).round(), (sd + turn.sin() * far).round(), [1.0, 1.0], Some(gold), night * shine * 0.30 * (1.0 - far / 16.0));
            }
        }

        // The snowmen: now and then, or when one is clicked, they wave and take off the hat, with a little hop at the start.
        for (n, m) in snowmen(full).iter().enumerate() {
            let (wide, tall) = snowman::size(m.big);
            if !seen(m.left(), wide as f32) { continue; }
            let greets = if still { None } else { greeting(n, t, c.touched.get(&(SNOWMAN + n as u16))) };
            let (pose, up) = greets.map_or((0, 0.0), |g| (snowman::waving(g), if g < 0.2 { 3.0 * (std::f32::consts::PI * g / 0.2).sin() } else { 0.0 }));
            let first = SNOWMAN + if m.big { 0 } else { snowman::POSES };
            c.shots.stands.push(Put::whole((c.prop)(first + pose), m.left().round(), (m.top() - up).round(), wide as f32, tall as f32));
        }

        // The sleigh crosses the moon from the right, on a low arc.
        if let (false, Some((mx, md)), Some(at)) = (still, c.moon, crossing(t)) && night > 0.5 {
            let [wide, tall] = art::SLEIGH_SIZE;
            let x = (mx + 190.0 - 380.0 * at - wide / 2.0).round();
            let d = (md - tall / 2.0 + 30.0 * (2.0 * at - 1.0).powi(2) - 6.0 + 1.5 * (t * 2.6).sin()).round();
            // It comes out of the dark and goes back into it.
            if at > 0.06 && at < 0.94 {
                c.shots.sky.push(Put::whole((c.prop)(SLEIGH), x, d, wide, tall));
                // Against the moon it is a shadow: the same drawing in the other tone, cut to the disc row by row.
                let shadow = (c.prop)(SHADOW);
                for row in (-20..20).step_by(2) {
                    let half = (421.0 - (row as f32 + 1.0).powi(2)).max(0.0).sqrt();
                    let part = [mx - half, md + row as f32, 2.0 * half, 2.0];
                    if part[1] + 2.0 > d && part[1] < d + tall && part[0] + part[2] > x && part[0] < x + wide { c.shots.sky.push(Put { image: shadow.clone(), x, d, wide, tall, part: Some(part) }); }
                }
            }
        }

        let mut trees = woods(&c.style.land, c.from, c.to);
        // The decorated one sheds its snow as any other.
        trees.push(Tree { x: tree.x, root: tree.root, tall: tree.tall as f32, kind: Kind::Spruce, seed: 0 });
        weather(c, &trees);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_houses_stand_apart_on_the_ground_and_leave_the_middle_to_the_pet() {
        for full in [true, false] {
            let (mut spans, tree): (Vec<(f32, f32)>, _) = (village(full).iter().map(|h| (h.x - h.size().0 as f32 / 2.0, h.x + h.size().0 as f32 / 2.0)).collect(), grand(full));
            spans.push((tree.x - tree.half(), tree.x + tree.half()));
            spans.sort_by(|a, b| a.0.total_cmp(&b.0));
            // Hamlets crowd, but none hides another more than an eave.
            assert!(spans.windows(2).all(|w| w[0].1 <= w[1].0 + 6.0), "{spans:?}");
            assert!(village(full).iter().all(|h| (-24.0..=-5.0).contains(&h.root) && h.top() > -84.0));
            assert!(village(full).iter().all(|h| h.x.abs() > 55.0));
            assert!(tree.tall as f32 - tree.root < 120.0);
            // No snowman hides more of a house or of the tree than the end of an eave.
            assert!(snowmen(full).iter().all(|m| spans.iter().all(|s| m.x + m.half() <= s.0 + 2.0 || m.x - m.half() >= s.1 - 2.0)), "{spans:?}");
        }
    }
    #[test]
    fn no_fir_grows_through_a_house() {
        let land = Land::new(true, 650.0);
        let trees = woods(&land, -900.0, 900.0);
        assert!(trees.len() > 30 && trees.iter().all(|t| t.kind != Kind::Round));
        // What stands where a house does is farther than it, and is drawn behind.
        for t in &trees { assert!(VILLAGE.iter().all(|h| (t.x - h.x).abs() > h.size().0 as f32 / 2.0 || t.root <= h.root), "{t:?}"); }
        // The rest are the woods of always.
        assert!(trees.iter().all(|t| GROVE.iter().any(|g| g.0 == t.x) || land.trees(-900.0, 900.0).iter().any(|u| u.x == t.x && u.tall == t.tall)));
    }
    #[test]
    fn the_lamps_come_on_one_by_one_as_night_falls() {
        assert!((0..50).all(|n| lamp(0.0, n as f32 / 50.0) == 0.0 && lamp(1.0, n as f32 / 50.0) == 1.0));
        let on = |night: f32| (0..20).filter(|&n| lamp(night, n as f32 / 20.0) > 0.5).count();
        assert!(on(0.2) == 0 && on(0.45) > 0 && on(0.45) < on(0.7) && on(0.7) < 20 && on(1.0) == 20);
    }
    #[test]
    fn the_sleigh_is_rare() {
        assert_eq!(crossing(0.0), None);
        assert!(crossing(FIRST + 1.0).is_some() && crossing(FIRST + TAKES + 1.0).is_none() && crossing(FIRST + EVERY + 1.0).is_some());
        let seen = (0..10_000).filter(|&n| crossing(n as f32 * 0.1).is_some()).count();
        assert!(seen > 0 && seen < 1600);
    }
    #[test]
    fn a_snowman_greets_when_clicked_and_now_and_then() {
        assert_eq!(greeting(0, 0.0, None), None);
        assert!(greeting(0, 100.5, Some(&(1, 100.0))).is_some() && greeting(1, 15.0, Some(&(1, 1.0))).is_none());
        let seen = (0..10_000).filter(|&n| greeting(1, n as f32 * 0.1, None).is_some()).count();
        assert!(seen > 100 && seen < 1500, "{seen}");
        // It ends as it began.
        assert_eq!((snowman::waving(0.0), snowman::waving(0.999)), (1, 1));
    }
    #[test]
    fn snow_falls_in_the_window_and_only_there() {
        let all: Vec<_> = flakes(12.0, -600.0, 600.0, -500.0, true, |_| 0.0).collect();
        assert!(all.len() > 150 && all.len() < 420, "{}", all.len());
        assert!(all.iter().all(|f| f.0.abs() <= 600.0 && (-500.0..=LANDS).contains(&f.1) && f.3 <= 0.9));
        // It goes down, and the wind takes the near ones farthest.
        let later: Vec<_> = flakes(12.1, -600.0, 600.0, -500.0, true, |_| 0.0).collect();
        assert!(all.iter().filter(|a| later.iter().any(|b| (b.0 - a.0).abs() < 1.5 && b.1 > a.1 && b.1 - a.1 < 3.0)).count() > all.len() * 8 / 10);
        let blown: Vec<_> = flakes(12.0, -600.0, 600.0, -500.0, true, |_| 5.0).collect();
        assert!(blown.iter().map(|f| f.0).sum::<f32>() / blown.len() as f32 > all.iter().map(|f| f.0).sum::<f32>() / all.len() as f32);
    }
    #[test]
    fn a_click_finds_the_tree_and_each_house() {
        for full in [true, false] {
            let land = Land::new(full, 650.0);
            let tree = grand(full);
            assert_eq!(Christmas.touched(&land, tree.x, tree.root - 30.0), Some(TREE));
            for (n, h) in village(full).iter().enumerate() { assert_eq!(Christmas.touched(&land, h.x, h.root - 6.0), Some(n as u16)); }
            for (n, m) in snowmen(full).iter().enumerate() { assert_eq!(Christmas.touched(&land, m.x, m.root - 8.0), Some(SNOWMAN + n as u16)); }
            assert_eq!(Christmas.touched(&land, 0.0, -10.0), None);
            assert_eq!(Christmas.touched(&land, tree.x, -300.0), None);
        }
    }
}
