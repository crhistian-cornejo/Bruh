//! Rounded country, for the lands that are not mountains: a hill is one smooth line, and what models it is cut along its back, as
//! strokes that follow the slope or as the plots of a tilled valley. The signs and the order of the dots are those of `engrave.rs`.
use super::{engrave::{Piece, Sheet, Style, TILE, order, sign}, world::{Land, cloud, hash, noise, smooth}};

/// A dot of what stands on the land: in the ink, or in a colour of its own.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mark { Ink(f32), Tint(u32, f32) }
/// What stands behind the crest of a hill, asked at `x`, `d`, and how high it reaches.
pub struct Work<'a> { pub at: &'a dyn Fn(f32, f32) -> Option<Mark>, pub top: f32 }
/// How the face of a hill is worked.
#[derive(Clone, Copy, PartialEq)]
pub enum Face { Pasture, Plots }
pub struct Hill<'a> {
    pub ink: f32, pub mist: f32, pub seed: i32, pub face: Face,
    /// The crest, and where the hill stops: at the meadow or at a nearer one.
    pub top: &'a dyn Fn(f32) -> f32, pub cut: &'a dyn Fn(f32) -> f32,
    /// What of the land's own stands in front.
    pub hidden: &'a dyn Fn(f32, f32) -> bool,
    /// What is cut on its face instead of the strokes, by how strong it is: water.
    pub over: Option<&'a dyn Fn(f32, f32) -> Option<f32>>,
    pub work: Option<Work<'a>>,
}

/// A long soft swell between 0 and 1.
pub fn swell(x: f32, span: f32, seed: i32) -> f32 { 0.62 * noise(x / span, seed) + 0.38 * noise(x / (span * 0.46) + 5.3, seed + 1) }
/// Where the meadow takes over from the hills.
pub fn foot(x: f32) -> f32 { let (edge, blade) = Land::edge(x); edge - blade }

/// Strokes along the back of the hill, farther apart the lower they are, broken where the light falls.
fn pasture(x: i32, d: i32, deep: f32, lit: f32, seed: i32) -> Option<f32> {
    let fx = x as f32 + 0.5;
    let row = (deep * 1.15 + 2.6 * noise(fx / 31.0, seed + 5)).powf(0.78) / 2.1;
    let before = ((deep - 1.0).max(0.0) * 1.15 + 2.6 * noise(fx / 31.0, seed + 5)).powf(0.78) / 2.1;
    if deep > 2.0 && row.floor() != before.floor() && noise(fx / 19.0 + row.floor() * 3.7, seed + 6) > 0.30 + 0.34 * lit { return Some(0.95); }
    sign(x, d, 0.10 + 0.34 * (1.0 - lit) + 0.26 * cloud(fx / 24.0, deep / 9.0, seed + 7)).then_some(0.62)
}
/// Tilled plots with a hedge around each, narrower the farther they are: furrows one way or the other, stubble, or fallow.
fn plots(x: i32, d: i32, deep: f32, seed: i32) -> Option<f32> {
    let fx = x as f32 + 0.5;
    let tier = |deep: f32| (deep.max(0.0) / 3.6).sqrt() + 0.35 * noise(fx / 70.0, seed + 11);
    let row = tier(deep).floor();
    let r = row as i32;
    let wide = 30.0 + 13.0 * row;
    let lean = (hash(r, seed + 12) - 0.5) * 2.2;
    let across = (fx + lean * deep) / wide + 7.0 * hash(r, seed + 13);
    let own = hash(across.floor() as i32 * 7 + r * 131, seed + 14);
    // The hedge, one dot wide and not whole.
    if deep > 1.5 && (tier(deep - 1.0).floor() != row || across.rem_euclid(1.0) * wide < 1.1) { return (noise(fx / 3.1 + deep, seed + 15) > 0.22).then_some(1.25); }
    match own {
        v if v < 0.20 => None,
        v if v < 0.44 => ((fx * 0.55 + deep).rem_euclid(3.0) < 1.0).then_some(0.72),
        v if v < 0.66 => ((fx * 0.55 - deep).rem_euclid(3.0) < 1.0).then_some(0.72),
        v if v < 0.82 => (d.rem_euclid(3) == 0 && noise(fx / 5.0 + d as f32 * 2.3, seed + 16) > 0.30).then_some(0.66),
        _ => sign(x, d, 0.44).then_some(0.70),
    }
}

/// One piece of a hill, with what stands behind it.
pub fn print(s: &Style, at: i32, hill: &Hill) -> Option<Piece> {
    let from = at * TILE;
    let xs = from..from + TILE;
    let tops: Vec<f32> = (from - 7..from + TILE + 7).map(|x| (hill.top)(x as f32 + 0.5)).collect();
    let crest = |x: i32| tops[(x - from + 7) as usize];
    let highest = xs.clone().map(crest).fold(f32::MAX, f32::min);
    let top = hill.work.as_ref().map_or(highest, |w| w.top.min(highest)).floor() as i32 - 1;
    let low = xs.clone().map(|x| (hill.cut)(x as f32 + 0.5)).fold(f32::MIN, f32::max).ceil() as i32 + 1;
    if low <= top { return None; }
    let mut sheet = Sheet::new(TILE as usize, (low - top) as usize, s.ink, s.dark, s.scale);
    for x in xs {
        let fx = x as f32 + 0.5;
        let (line, cut) = (crest(x), (hill.cut)(fx));
        // The light comes from the right, as on every land.
        let lit = ((crest(x + 6) - crest(x - 6)) / 12.0 * 1.6).clamp(-1.0, 1.0) * 0.5 + 0.5;
        for d in top..low {
            let fd = d as f32 + 0.5;
            if fd >= cut { break; }
            let (px, py) = ((x - from) as usize, (d - top) as usize);
            if fd < line {
                match hill.work.as_ref().and_then(|w| (w.at)(fx, fd)) {
                    Some(Mark::Ink(alpha)) => sheet.set(px, py, alpha * s.quiet(fx, fd)),
                    Some(Mark::Tint(colour, alpha)) => sheet.tint(px, py, colour, alpha * s.quiet(fx, fd)),
                    None => {}
                }
                continue;
            }
            if (hill.hidden)(fx, fd) { continue; }
            let deep = fd - line;
            let alpha = if let Some(level) = hill.over.and_then(|over| over(fx, fd)) { hill.ink * level } else if deep < 1.0 { hill.ink * 1.35 } else {
                let mist = (-(deep / hill.mist).powf(1.4)).exp();
                // Fewer strokes into the mist, not only fainter ones.
                if order(x, d) > 0.12 + mist * 1.1 { continue; }
                let Some(cutting) = (match hill.face { Face::Pasture => pasture(x, d, deep, lit, hill.seed), Face::Plots => plots(x, d, deep, hill.seed) }) else { continue };
                hill.ink * cutting * (0.35 + 0.65 * smooth(mist))
            };
            sheet.set(px, py, alpha * s.quiet(fx, fd));
        }
    }
    Some(Piece { image: sheet.image(), d: top, tall: low - top })
}
