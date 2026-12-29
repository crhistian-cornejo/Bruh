//! What the seasons share: crowns with a colour of their own, the old tree that stands near the words with all its branches, and
//! what falls from them. The colour is only that of the leaves or the petals; wood, land and sky stay in the ink.
use super::{engrave::{self, GROUND, Piece, Sheet, Style, order, tree_half}, pet::rod, theme::{Cast, Dot, Put}, world::{Kind, Land, Tree, cloud, hash, smooth}};
use gpui::RenderImage;
use std::{f32::consts::{PI, TAU}, sync::Arc};

/// A colour by night and by day.
pub type Tone = (u32, u32);
pub fn tone(pair: Tone, dark: bool) -> u32 { if dark { pair.0 } else { pair.1 } }

/// How strong a dot of a crown is: denser and brighter where the light falls, a weave in the shade.
fn leaf(s: &Style, x: i32, y: i32, lit: f32, edge: bool) -> f32 {
    let weave = order(x, y);
    let (most, least) = if s.dark { (0.74, 0.26) } else { (0.78, 0.30) };
    if edge { least + (most - least) * (0.45 + 0.55 * lit) } else if weave < 0.30 + 0.62 * lit { most * (0.62 + 0.38 * lit) } else { least * 0.72 }
}
/// A round tree in leaf or in flower. The others are drawn as always.
pub fn crown(s: &Style, t: &Tree, tones: &[Tone; 3]) -> Arc<RenderImage> {
    if t.kind != Kind::Round { return engrave::tree(s, t.kind, t.seed, t.tall); }
    let (half, high) = (tree_half(t.kind, t.tall), t.tall as i32);
    let mut sheet = Sheet::new(half as usize * 2, high as usize, s.ink, s.dark, s.scale);
    for y in 0..high {
        let v = (y as f32 + 0.5) / t.tall;
        for x in 0..half * 2 {
            let dx = x as f32 + 0.5 - half as f32;
            let Some(deep) = Tree::inside(t.kind, t.seed, t.tall, dx, v) else { continue };
            if v > 0.68 { sheet.set(x as usize, y as usize, 0.40); continue; }
            let lit = (0.55 + dx / t.tall * 1.3 - (v - 0.32) * 1.5 + 0.35 * (cloud(x as f32 / 3.4, y as f32 / 2.8, 911 + t.seed as i32) - 0.5)).clamp(0.0, 1.0);
            let pick = (cloud(x as f32 / 4.5, y as f32 / 3.5, 917 + t.seed as i32) * 2.99) as usize;
            // Fainter than the old tree: it is farther.
            sheet.tint(x as usize, y as usize, tone(tones[pick.min(2)], s.dark), 0.78 * leaf(s, x, y, lit, deep < 1.0));
        }
    }
    sheet.image()
}

/// The trees of a land that is the usual one in another season: those that stand where something of its own is (`clear`, as a middle
/// and half a width) go, and `turn` may change the rest.
pub fn woods(land: &Land, from: f32, to: f32, clear: &[(f32, f32)], turn: impl Fn(&mut Tree, f32)) -> Vec<Tree> {
    let mut all = land.trees(from, to);
    for t in &mut all { let own = hash(t.x as i32, 921); turn(t, own); }
    all.retain(|t| clear.iter().all(|c| (t.x - c.0).abs() > c.1 + Tree::spread(t.kind, t.tall)));
    all
}
/// One that loses its needles for a crown, or for bare branches. In threes, as every height.
pub fn into(t: &mut Tree, kind: Kind) { if t.kind != kind { (t.kind, t.tall) = (kind, ((t.tall * 0.86).max(18.0) / 3.0).round() * 3.0); } }
/// A piece of the usual land with other things in front.
pub fn piece(s: &Style, layer: usize, at: i32, trees: &[Tree], hidden: &dyn Fn(f32, f32) -> bool) -> Option<Piece> {
    if layer == GROUND { return engrave::piece(s, layer, at); }
    engrave::range(s, layer, at, &engrave::Columns::cut, &|x, d| trees.iter().any(|t| t.hides(x, d)) || hidden(x, d))
}

/// An old tree: the middle of its foot, how tall it is, which one and how much it leans.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Old { pub x: f32, pub root: f32, pub tall: f32, pub seed: i32, pub lean: f32 }
type Limb = ((f32, f32), (f32, f32), f32);
/// What it wears: nothing, or leaves of three tones, so many of each hundred.
pub enum Dress<'a> { Bare, Leaves(&'a [Tone; 3], f32) }
impl Old {
    pub fn size(&self) -> (i32, i32) { ((self.tall * 1.36 / 2.0).round() as i32 * 2, self.tall as i32) }
    pub fn left(&self) -> f32 { self.x - self.size().0 as f32 / 2.0 }
    pub fn top(&self) -> f32 { self.root - self.tall }
    pub fn under(&self, x: f32, d: f32) -> bool { (x - self.x).abs() < self.tall * 0.5 && (self.top()..=self.root).contains(&d) }
    pub fn put(&self, image: Arc<RenderImage>) -> Put { let (w, h) = self.size(); Put::whole(image, self.left().round(), self.top(), w as f32, h as f32) }
    /// Its branches, from its foot up, in points; and where the last ones end.
    fn grow(&self) -> (Vec<Limb>, Vec<(f32, f32)>) {
        let (mut limbs, mut tips, mut next) = (Vec::new(), Vec::new(), vec![((0.0f32, 0.0f32), self.lean, 0.27f32, 0.040f32, 5, 1)]);
        while let Some((from, turn, long, thick, left, id)) = next.pop() {
            let own = |salt: i32| hash(id + self.seed * 977, salt);
            // An elbow half way: no branch is straight.
            let knee = turn + (own(931) - 0.5) * 0.55;
            let mid = (from.0 + knee.sin() * long * 0.5, from.1 + knee.cos() * long * 0.5);
            let end = (mid.0 + turn.sin() * long * 0.5, mid.1 + turn.cos() * long * 0.5);
            let part = |p: (f32, f32)| (p.0 * self.tall, p.1 * self.tall);
            limbs.push((part(from), part(mid), thick * self.tall));
            limbs.push((part(mid), part(end), thick * 0.86 * self.tall));
            if left <= 2 { tips.push(part(end)); }
            if left == 0 { continue; }
            let open = 0.34 + 0.30 * own(932);
            let bias = (own(933) - 0.5) * 0.3;
            for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                next.push((end, (turn * 0.86 + side * open + bias).clamp(-1.75, 1.75), long * (0.70 + 0.14 * own(934 + k as i32)), thick * 0.68, left - 1, id * 2 + k as i32));
            }
        }
        // However its branches went, it is as tall as it says with its leaves on.
        let high = tips.iter().map(|t| t.1).fold(1.0, f32::max);
        let k = self.tall * 0.90 / high;
        for t in &mut tips { *t = (t.0 * k, t.1 * k); }
        for l in &mut limbs { *l = ((l.0.0 * k, l.0.1 * k), (l.1.0 * k, l.1.1 * k), l.2); }
        (limbs, tips)
    }
    /// Whether a point of the world is behind its wood or its crown.
    pub fn hides(&self, dressed: bool) -> impl Fn(f32, f32) -> bool + use<> {
        let (me, (limbs, tips)) = (*self, self.grow());
        move |x, d| {
            let p = (x - me.x, me.root - d);
            if p.0.abs() > me.tall * 0.68 || !(0.0..me.tall).contains(&p.1) { return false; }
            limbs.iter().take(24).any(|l| rod(p, l.0, l.1, l.2.max(0.5)) < 0.6) || (dressed && tips.iter().any(|t| (p.0 - t.0).hypot(p.1 - t.1) < me.tall * 0.085))
        }
    }
}
pub fn old(s: &Style, o: &Old, dress: &Dress) -> Arc<RenderImage> {
    let (wide, high) = o.size();
    let (limbs, tips) = o.grow();
    let mut sheet = Sheet::new(wide as usize, high as usize, s.ink, s.dark, s.scale);
    let puff = o.tall * 0.098;
    for y in 0..high {
        for x in 1..wide - 1 {
            let p = (x as f32 + 0.5 - wide as f32 / 2.0, high as f32 - y as f32 - 0.5);
            // The leaves, in heaps round the ends of the branches.
            if let (Dress::Leaves(tones, much), true) = (dress, y > 0) {
                let ragged = 2.6 * cloud(p.0 / 2.6 + 90.0, p.1 / 2.6 + 90.0, 941 + o.seed) + 2.0 * cloud(p.0 / 7.0 + 90.0, p.1 / 7.0 + 90.0, 943 + o.seed);
                let near = tips.iter().map(|t| (puff - (p.0 - t.0).hypot(p.1 - t.1), *t)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((-9.0, (0.0, 0.0)));
                let deep = near.0 - ragged + 1.4;
                if deep > 0.0 && cloud(p.0 / 3.1 + 60.0, p.1 / 3.1 + 60.0, 945 + o.seed) < *much {
                    // Each heap has its light and the whole crown has it too.
                    let lit = (0.50 + ((p.0 - near.1.0) + (p.1 - near.1.1)) / puff * 0.30 + p.0 / o.tall * 0.55 + (p.1 / o.tall - 0.68) * 0.8).clamp(0.0, 1.0);
                    let pick = ((cloud(p.0 / 5.0 + 70.0, p.1 / 4.0 + 70.0, 947 + o.seed) * 1.5 - 0.25 + 0.3 * (lit - 0.5)).clamp(0.0, 0.99) * 3.0) as usize;
                    sheet.tint(x as usize, y as usize, tone(tones[pick], s.dark), leaf(s, x, y, lit, deep < 1.0));
                    continue;
                }
            }
            // The wood: a lit side and bark in the shade.
            let (deep, thick) = limbs.iter().map(|l| (-rod(p, l.0, l.1, l.2.max(0.5)), l.2)).fold((-9.0, 0.0), |a: (f32, f32), b| if b.0 > a.0 { b } else { a });
            if deep <= 0.0 { continue; }
            let right = -limbs.iter().map(|l| rod((p.0 + 1.0, p.1), l.0, l.1, l.2.max(0.5))).fold(9.0, f32::min) <= 0.0;
            let alpha = if thick < 1.0 { 0.50 } else if right { 0.66 } else if deep < 1.0 { 0.46 } else if order(x, y / 2) < 0.42 { 0.40 } else { 0.24 };
            sheet.set(x as usize, y as usize, if s.dark { alpha } else { alpha * 1.15 });
        }
    }
    sheet.image()
}

/// What comes down through the whole air: how many over 2400 points, how fast, how far it sways, how much it goes aside and how big.
pub struct Drift { pub count: i32, pub speed: f32, pub sway: f32, pub aside: f32, pub size: f32, pub level: f32 }
/// A petal or a leaf seen from one side or the other as it turns.
fn flutter(dots: &mut Vec<Dot>, x: f32, d: f32, turn: f32, size: f32, colour: u32, level: f32) {
    if level < 0.03 { return; }
    let flat = turn.sin();
    let [w, h] = if flat > 0.45 { [size, size * 0.5] } else if flat > -0.45 { [size * 0.75, size * 0.75] } else { [size * 0.5, size] };
    let half = |v: f32| (v * 2.0).round() / 2.0;
    dots.push(Dot { x: half(x - w / 2.0), d: half(d - h / 2.0), size: [half(w).max(1.0), half(h).max(1.0)], colour: Some(colour), level: level.min(1.0), round: false });
}
pub fn falling(c: &mut Cast, f: &Drift, tones: &[Tone; 3]) {
    let (t, dark, still) = (if c.still { 0.0 } else { c.t }, c.style.dark, c.still);
    let high = 8.0 - c.top;
    for n in 0..f.count {
        let own = |salt: i32| hash(n, 951 + salt);
        let life = (own(0) + t * f.speed * (0.7 + 0.6 * own(1)) / high).rem_euclid(1.0);
        let home = ((own(2) - 0.5) * 2400.0 + life * f.aside * (0.6 + 0.8 * own(3)) + 1200.0).rem_euclid(2400.0) - 1200.0;
        let beat = t * (0.7 + 0.7 * own(4)) + own(5) * TAU;
        let blown = if still { 0.0 } else { c.wind.bend(home, t) * 3.0 };
        let (x, d) = (home + f.sway * beat.sin() + blown, c.top + life * high - f.sway * 0.35 * (beat * 2.0).cos());
        if x < c.from || x > c.to { continue; }
        let level = f.level * (0.6 + 0.4 * own(6)) * smooth(life / 0.08) * smooth((1.0 - life) / 0.06) * c.style.quiet(x, d);
        flutter(&mut c.shots.dots, x, d, beat * 2.3, f.size * (0.75 + 0.5 * own(7)), tone(tones[(own(8) * 2.99) as usize], dark), level);
    }
}
/// The ones that leave the old tree, one after another; more when a gust or a click shakes it. They end on the ground around it.
pub fn shed(c: &mut Cast, o: &Old, count: i32, size: f32, tones: &[Tone; 3], shaken: Option<f32>) {
    let (t, dark) = (c.t, c.style.dark);
    // Those already down, thinner the farther they are.
    for n in 0..count * 3 {
        let own = |salt: i32| hash(n + o.seed * 31, 961 + salt);
        let far = (own(0) + own(1) - 1.0) * o.tall * 1.25;
        let x = o.x + far;
        if x < c.from || x > c.to { continue; }
        flutter(&mut c.shots.dots, x.round(), (Land::edge(x).0 + 1.0 + 9.0 * own(2)).round(), 1.0, size * (0.8 + 0.4 * own(3)), tone(tones[(own(4) * 2.99) as usize], dark), (0.40 + 0.35 * own(5)) * c.style.quiet(x, -4.0));
    }
    if c.still { return; }
    let mut fall = |n: i32, life: f32, lasts: f32, push: f32| {
        let own = |salt: i32| hash(n + o.seed * 37, 971 + salt);
        let turn = own(0) * TAU;
        let r = own(1).sqrt() * 0.40;
        let from = (o.x + turn.cos() * r * o.tall, o.root - o.tall * (0.66 + 0.26 * turn.sin() * own(1).sqrt()));
        let e = life * life * 0.35 + life * 0.65;
        let beat = life * lasts * 1.5 + own(2) * TAU;
        let (x, d) = (from.0 + (14.0 + 30.0 * own(3)) * life + push * life + 7.0 * beat.sin() * smooth(life * 4.0), from.1 + (o.root + 4.0 - from.1) * e);
        flutter(&mut c.shots.dots, x, d, beat * 2.1, size, tone(tones[(own(4) * 2.99) as usize], dark), 0.92 * smooth(life / 0.06) * smooth((1.0 - life) / 0.05) * c.style.quiet(x, d));
    };
    for n in 0..count {
        let lasts = 7.0 + 5.0 * hash(n, 981);
        let at = t / lasts + hash(n, 982);
        fall(n + 100 * (at.floor() as i32 % 50), at.fract(), lasts, 0.0);
    }
    let gust = c.wind.shaken(o.x, t);
    for (ago, push, many) in gust.map(|(ago, push)| (ago, push * 9.0, 26)).into_iter().chain(shaken.map(|ago| (ago, 0.0, 70))) {
        for n in 0..many { let lasts = 2.6 + 2.4 * hash(n, 983); let life = (ago - 0.35 * hash(n, 984)) / lasts; if (0.0..1.0).contains(&life) { fall(6000 + n, life, lasts, push); } }
    }
}
/// How long after a click what it shook is still in the air.
pub const SHAKES: f32 = 5.4;

/// The light around a flame, in steps too faint to be told apart.
pub fn glow(dots: &mut Vec<Dot>, x: f32, d: f32, r: f32, colour: u32, level: f32) {
    // One more for each few points, or the edge of each would be seen.
    let steps = (r / 3.6).ceil().clamp(6.0, 16.0) as i32;
    for n in 0..steps {
        let far = (n + 1) as f32 / steps as f32;
        let r = r * (0.22 + 0.78 * far);
        dots.push(Dot { x: x - r, d: d - r, size: [2.0 * r; 2], colour: Some(colour), level: level * 0.40 / steps as f32 * (1.45 - far), round: true });
    }
}
/// A line of dots from `a` to `b` that hangs `slack` points in its middle.
pub fn thread(dots: &mut Vec<Dot>, a: (f32, f32), b: (f32, f32), slack: f32, level: impl Fn(f32, f32) -> f32) {
    let steps = ((a.0 - b.0).hypot(a.1 - b.1) / 3.0).ceil().max(1.0) as i32;
    for n in 0..=steps {
        let u = n as f32 / steps as f32;
        let (x, d) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u + slack * (PI * u).sin());
        dots.push(Dot { x: (x * 2.0).round() / 2.0, d: (d * 2.0).round() / 2.0, size: [1.0, 1.0], colour: None, level: level(x, d), round: false });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::landscape::theme::Landscape;
    #[test]
    fn an_old_tree_fits_its_picture_and_wears_what_it_is_given() {
        let s = Style { land: Land::new(true, 650.0), dark: true, ink: [255; 3], scale: 1, theme: Landscape::Usual, words: [0; 3], len: 128 };
        for (seed, tall) in [(1, 112.0), (2, 66.0), (5, 96.0)] {
            let o = Old { x: 0.0, root: -4.0, tall, seed, lean: 0.05 };
            let ink = |dress: &Dress| old(&s, &o, dress).as_bytes(0).unwrap().chunks(4).filter(|c| c[3] > 0).count();
            let tones = [(0xFF8080, 0x803030); 3];
            assert!(ink(&Dress::Leaves(&tones, 1.0)) > ink(&Dress::Leaves(&tones, 0.4)) && ink(&Dress::Leaves(&tones, 0.4)) > ink(&Dress::Bare));
            let (limbs, tips) = o.grow();
            assert!(tips.len() > 30 && limbs.iter().all(|l| l.1.1 < tall && l.1.0.abs() < tall * 0.68), "{seed}");
            assert!(o.hides(false)(0.0, -6.0) && !o.hides(true)(tall * 0.6, -6.0));
        }
    }
}
