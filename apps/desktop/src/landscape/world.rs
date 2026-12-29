//! Where everything is. The world has its own coordinates and nothing in it asks how wide the window is: `x` counts points from the
//! middle of the chat and `d` from the line the cat walks on (negative is up). A wider window only shows more of it, so nothing moves,
//! is born again or changes shape when the bar, the panel or the window do.

pub fn smooth(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
pub fn fraction(v: f32) -> f32 { v - v.floor() }
pub fn hash(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    n = (n ^ (n >> 15)).wrapping_mul(0xC2B2_AE3D); n ^= n >> 13; n = n.wrapping_mul(0x27D4_EB2F);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}
pub fn noise(x: f32, seed: i32) -> f32 { let (i, f) = (x.floor(), smooth(fraction(x))); hash(i as i32, seed) * (1.0 - f) + hash(i as i32 + 1, seed) * f }
pub fn cloud(x: f32, y: f32, seed: i32) -> f32 {
    let (ix, iy, fx, fy) = (x.floor() as i32, y.floor() as i32, smooth(fraction(x)), smooth(fraction(y)));
    let at = |dx, dy| hash(ix + dx + seed * 131, iy + dy);
    (at(0, 0) * (1.0 - fx) + at(1, 0) * fx) * (1.0 - fy) + (at(0, 1) * (1.0 - fx) + at(1, 1) * fx) * fy
}
/// A line of mountains: sharp tops, and smaller ones on their backs.
fn crest(x: f32, long: f32, seed: i32) -> f32 {
    let (mut sum, mut size, mut step) = (0.0, 0.56, 1.0);
    for n in 0..5 { sum += size * (1.0 - (2.0 * noise(x / long * step + n as f32 * 7.3, seed + n) - 1.0).abs()); size *= 0.48; step *= 2.1; }
    sum
}

/// The ranges, from the farthest.
pub const FAR: usize = 0;
pub const NEAR: usize = 2;

#[derive(Clone, Copy)]
pub struct Ridge { base: f32, high: f32, long: f32, pub seed: i32, pub ink: f32, pub mist: f32 }

/// The land of one kind of window: the big one has three ranges, the small chat two low ones. `k` shrinks it in a low window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Land {
    pub full: bool, pub k: f32,
    /// A column so narrow that what a land is about has to come to its middle.
    pub close: bool,
}
impl Land {
    /// `k` goes by steps: a window being made taller must not ask for new mountains at every point.
    pub fn new(full: bool, foot: f32) -> Land {
        // The greeting and its buttons hang some way above the field: in a low window the summits must stay under them.
        Land { full, k: if full { (((foot - 200.0) / 330.0).clamp(0.35, 1.0) * 10.0).round() / 10.0 } else { 1.0 }, close: false }
    }
    pub fn ridge(&self, n: usize) -> Option<Ridge> {
        let k = self.k;
        if !self.full {
            return match n { 1 => Some(Ridge { base: 30.0, high: 70.0, long: 150.0, seed: 21, ink: 0.21, mist: 36.0 }), 2 => Some(Ridge { base: 9.0, high: 34.0, long: 90.0, seed: 47, ink: 0.27, mist: 20.0 }), _ => None };
        }
        Some(match n {
            0 => Ridge { base: 100.0 * k, high: 180.0 * k, long: 330.0, seed: 3, ink: 0.21, mist: 92.0 * k },
            1 => Ridge { base: 50.0 * k, high: 128.0 * k, long: 236.0, seed: 33, ink: 0.26, mist: 58.0 * k },
            _ => Ridge { base: 14.0 * k, high: 60.0 * k, long: 176.0, seed: 61, ink: 0.32, mist: 40.0 * k },
        })
    }
    /// How high a ridge is at `x`, as `d`. It opens in the middle, where the words are, and has a summit at each side.
    pub fn top(&self, n: usize, x: f32) -> Option<f32> {
        let r = self.ridge(n)?;
        let open = 0.46 + 0.54 * smooth(x.abs() / if self.full { 500.0 } else { 190.0 });
        let summit = if self.full && n == FAR { let bump = |at: f32, wide: f32| (-((x - at) / wide).powi(2)).exp(); 1.0 + 0.24 * bump(-370.0, 110.0) + 0.42 * bump(340.0, 120.0) } else { 1.0 };
        Some(-(r.base + r.high * open * summit * crest(x + 900.0, r.long, r.seed)))
    }
    /// Where the meadow begins, and how far its short blades stand over it.
    pub fn edge(x: f32) -> (f32, f32) {
        let edge = -5.0 + 2.0 * noise(x / 60.0, 91);
        (edge, 8.0 * (noise(x / 1.9, 92) - 0.55).max(0.0) * 2.0 * (0.3 + 0.7 * noise(x / 70.0, 93)))
    }
    /// The trees whose foot is between `from` and `to`, on the nearest hill, the ones behind first.
    pub fn trees(&self, from: f32, to: f32) -> Vec<Tree> {
        const APART: f32 = 11.0;
        let mut all: Vec<Tree> = ((from / APART).floor() as i32..=(to / APART).ceil() as i32).filter_map(|n| {
            let x = ((n as f32 + 0.5 + (hash(n, 77) - 0.5) * 0.8) * APART).round();
            if x < from || x > to { return None; }
            // They crowd in groves at the sides and leave the middle open, but for one here and there.
            let out = smooth((x.abs() - if self.full { 170.0 } else { 80.0 }) / if self.full { 230.0 } else { 90.0 });
            let grove = noise(x / 90.0, 81);
            let crowd = out * (0.25 + 0.75 * smooth((grove - 0.2) / 0.6));
            let lone = hash(n, 82) > 0.93;
            if hash(n, 78) > 0.06 + 0.95 * crowd && !lone { return None; }
            let tall = (13.0 + 46.0 * crowd * (0.5 + 0.5 * hash(n, 79))) * if self.full { 1.0 } else { 0.62 };
            let pick = hash(n, 83);
            // Mostly pines; among them a few others, more of them out in the open.
            let kind = if lone && crowd < 0.3 { if pick < 0.5 { Kind::Round } else { Kind::Bare } } else if pick < 0.46 { Kind::Spruce } else if pick < 0.72 { Kind::Fir } else if pick < 0.86 { Kind::Young } else if pick < 0.93 { Kind::Round } else { Kind::Bare };
            let tall = match kind { Kind::Young => tall * 0.62, Kind::Fir => tall * 1.12, Kind::Round => (tall * 0.74).max(14.0), Kind::Bare => (tall * 0.8).max(16.0), Kind::Spruce => tall };
            let root = self.top(NEAR, x).unwrap_or(0.0) + 6.0 + (hash(n, 84) * 3.0).floor();
            // By twos, so that the drawings are shared.
            Some(Tree { x, root: root.min(-2.0).round(), tall: (tall / 3.0).round() * 3.0, kind, seed: (hash(n, 85) * 4.0) as u8 })
        }).collect();
        all.sort_by(|a, b| a.root.total_cmp(&b.root));
        all
    }
    /// The tufts of grass that stand out of the meadow and lean with the wind.
    pub fn tufts(&self, from: f32, to: f32) -> Vec<Tuft> {
        const APART: f32 = 15.0;
        ((from / APART).floor() as i32..=(to / APART).ceil() as i32).filter_map(|n| {
            let x = ((n as f32 + 0.5 + (hash(n, 95) - 0.5) * 0.9) * APART).round();
            if x < from || x > to || hash(n, 96) > 0.3 + 0.6 * noise(x / 120.0, 97) { return None; }
            let kind = (hash(n, 98) * 5.0) as u8;
            Some(Tuft { x, root: (Land::edge(x).0 + 1.0 + (hash(n, 99) * 7.0).floor()).round(), kind })
        }).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind { Spruce, Fir, Young, Round, Bare }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tree { pub x: f32, pub root: f32, pub tall: f32, pub kind: Kind, pub seed: u8 }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tuft { pub x: f32, pub root: f32, pub kind: u8 }

impl Tree {
    /// Half of its widest.
    pub fn spread(kind: Kind, tall: f32) -> f32 { (match kind { Kind::Spruce => tall * 0.25, Kind::Fir => tall * 0.16, Kind::Young => tall * 0.34, Kind::Round => tall * 0.40, Kind::Bare => tall * 0.42 }) + 1.5 }
    /// How deep inside the tree a point is, in points: `dx` from its trunk, `t` from the tip (0) to the root (1). `None` is outside.
    pub fn inside(kind: Kind, seed: u8, tall: f32, dx: f32, t: f32) -> Option<f32> {
        if !(0.0..=1.0).contains(&t) { return None; }
        let y = t * tall;
        let trunk = |from: f32, wide: f32| if t > from { wide - dx.abs() } else { -1.0 };
        let deep = match kind {
            // Branches: each floor of them opens and comes back.
            Kind::Spruce | Kind::Fir | Kind::Young => {
                let floors = (tall / match kind { Kind::Young => 5.0, Kind::Fir => 5.5, _ => 7.0 }).round().max(3.0);
                let open = fraction(t * floors + seed as f32 * 0.17);
                let wide = match kind { Kind::Spruce => 0.25 * t.powf(0.9), Kind::Fir => 0.16 * t.powf(0.7), _ => 0.34 * t };
                let half = if t < 0.93 { tall * wide * (0.48 + 0.52 * open) + 0.55 } else { 0.9 };
                half - dx.abs()
            }
            Kind::Round => {
                // Three crowns that run into each other, with a ragged edge.
                let ball = |cx: f32, cy: f32, r: f32| r * tall - (dx - cx * tall).hypot(y - cy * tall);
                let lean = if seed.is_multiple_of(2) { 1.0 } else { -1.0 };
                let crown = ball(0.0, 0.30, 0.29).max(ball(0.14 * lean, 0.44, 0.23)).max(ball(-0.17 * lean, 0.46, 0.20));
                (crown - 1.6 * noise((dx + y * 1.7) / 2.3, 87 + seed as i32)).max(trunk(0.55, 0.9))
            }
            Kind::Bare => {
                let mut deep = trunk(0.04, 0.55 + 0.5 * t);
                // Branches that leave the trunk going up, by turns.
                for n in 0..5 {
                    let from = 0.28 + 0.12 * n as f32;
                    let long = (0.16 + 0.05 * n as f32 + 0.06 * hash(n, 88 + seed as i32)) * tall;
                    let side = if (n + seed as i32) % 2 == 0 { 1.0 } else { -1.0 };
                    let (ax, ay, bx, by) = (0.0, from * tall, side * long, (from - 0.17) * tall);
                    let h = (((dx - ax) * (bx - ax) + (y - ay) * (by - ay)) / ((bx - ax).powi(2) + (by - ay).powi(2)).max(0.01)).clamp(0.0, 1.0);
                    deep = deep.max(0.62 - (dx - ax - (bx - ax) * h).hypot(y - ay - (by - ay) * h));
                }
                deep
            }
        };
        (deep > 0.0).then_some(deep)
    }
    /// Whether this point of the world is behind the part of the tree that hardly moves: what is farther is cut there.
    pub fn hides(&self, x: f32, d: f32) -> bool {
        let t = (d - (self.root - self.tall)) / self.tall;
        t > 0.4 && (x - self.x).abs() < Tree::spread(self.kind, self.tall) && Tree::inside(self.kind, self.seed, self.tall, x - self.x, t).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::{Land, Tree};
    #[test]
    fn the_same_place_whoever_looks() {
        let land = Land::new(true, 650.0);
        assert_eq!(land, Land::new(true, 900.0));
        // A narrow look and a wide one see the same trees where both look.
        let (narrow, wide) = (land.trees(-300.0, 300.0), land.trees(-900.0, 900.0));
        assert!(!narrow.is_empty() && narrow.iter().all(|t| wide.contains(t)));
        assert_eq!(wide.iter().filter(|t| t.x.abs() <= 300.0).count(), narrow.len());
        assert!(land.tufts(-200.0, 200.0).iter().all(|t| land.tufts(-800.0, 800.0).contains(t)));
        // The middle is open: few and low.
        let mean = |all: &[Tree]| all.iter().map(|t| t.tall).sum::<f32>() / all.len() as f32;
        assert!(mean(&land.trees(350.0, 900.0)) > mean(&land.trees(-150.0, 150.0)));
    }
    #[test]
    fn a_low_window_has_lower_mountains_and_the_small_chat_two() {
        assert!(Land::new(true, 330.0).k < 0.8);
        assert!(Land::new(false, 400.0).top(super::FAR, 0.0).is_none());
    }
}
