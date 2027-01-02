//! The colour on the notch's right: a single continuous solid grain wash hugging the right edge and shoulder flare, softly
//! diffusing like blurred light behind text and controls so there are never carved-out gaps or hard borders. Slow silk-like
//! light drifts beneath the static surface grain while something plays or runs, and rests still otherwise.
use super::rules::{Contour, ISLAND_REST, SEAM, WING};
use bruh_system::music::Pair;
use gpui::*;
use std::sync::Arc;

/// How far in it reaches beside what plays, and in the pill at rest, clear of his eyes.
const REACH: f32 = 148.0;
const RESTING: f32 = 42.0;
/// In an open panel, a wide soft reach so the blurred wash dissolves smoothly without boxing the cover or rows.
const PLAYER: f32 = 176.0;
/// How many times a second the silk takes a step. It crosses a fold in some fifteen seconds: more often nobody sees it.
const DRIFT: f32 = 12.0;
/// Extra points past the nominal reach so the dispersed grain tail never hits a hard clip.
const TAIL_PAD: f32 = 12.0;

fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

/// Fast deterministic hash in [0, 1] anchored to physical pixel coordinates so the grain belongs to the surface and never flickers.
#[inline]
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ seed;
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb_352d);
    n = (n ^ (n >> 15)).wrapping_mul(0x846c_a68b);
    ((n ^ (n >> 16)) >> 8) as f32 * (1.0 / 16_777_215.0)
}

/// Triangular-distributed grain in [-1, 1], peaked near zero like film or risograph paper grain.
#[inline]
fn grit(x: i32, y: i32, seed: u32) -> f32 {
    let fine = hash(x, y, seed) + hash(x, y, seed ^ 0x517c_c1b7) - 1.0;
    // A light 2px micro-clump gives fine tactile tooth at Retina density without looking blocky.
    let tooth = hash(x >> 1, y >> 1, seed ^ 0x94d0_49bb) + hash(x >> 1, y >> 1, seed ^ 0x2545_f491) - 1.0;
    fine * 0.72 + tooth * 0.28
}

/// How far in from the right edge it reaches, in the wing beside the camera or in a pill, and once the panel is `open`.
pub fn reach(width: f32, camera: Option<f32>, open: f32) -> f32 {
    let closed = match camera {
        Some(wide) => (width - wide).max(0.0) / 2.0 / WING * REACH,
        None => RESTING + (REACH - RESTING) * smooth(ISLAND_REST.0, 2.0 * WING + SEAM, width),
    };
    closed.min(REACH) + (PLAYER - closed.min(REACH)) * open.clamp(0.0, 1.0)
}

/// Soft vertical calming behind the song line and equalizer on closed wings, broad enough that it never reads as a dark trench.
pub fn hush(y: f32, height: f32, spread: f32, open: f32) -> f32 {
    let off = (y - height / 2.0).abs();
    1.0 - 0.52 * (1.0 - smooth(2.0, 15.0, off)) * spread.clamp(0.0, 1.0) * (1.0 - open.clamp(0.0, 1.0))
}

/// How much of the open panel's lower content zone (behind rows, timestamps and controls) a point lies in, from 0 to 1.
/// Smoothly widens and softens the wash there instead of carving a black gap out of it.
pub fn veil(y: f32, end: f32, open: f32) -> f32 {
    smooth(end - 56.0, end + 34.0, y) * open.clamp(0.0, 1.0)
}

/// Continuous solid wash intensity from 0 to 1 at a point. `x` is points inward from the straight right wall (negative in the
/// concave flare), `y` from the top, `reach_w` the horizontal reach, `end` where lower text/controls begin, and `open` how far
/// the panel has opened.
pub fn wash(x: f32, y: f32, reach_w: f32, end: f32, open: f32, t: f32) -> f32 {
    let open = open.clamp(0.0, 1.0);
    // Slow silk-like drift along the right side: subtle living motion without hurrying.
    let sway = 0.58 * (x * 0.026 + y * 0.038 + t * 0.42).sin() + 0.42 * (x * 0.018 - y * 0.052 - t * 0.29).cos();
    let diffused = veil(y, end, open);
    // Slightly narrower toward the bottom of an open panel, always wide enough to feel like blurred ambient light, never a thin rim.
    let span = (reach_w * mix(1.0, 0.84, diffused) + sway * 11.0).max(12.0);
    let u = (x.max(0.0) / span).clamp(0.0, 1.0);
    // Broad Gaussian-like falloff: soft and atmospheric everywhere, and even softer / more blurred where it passes behind text.
    let tight = mix(2.25, 1.78, diffused);
    let bell = (-(u * tight).powi(2)).exp();
    let tail = (1.0 - smooth(0.0, 1.0, u)).powf(mix(1.75, 2.05, diffused));
    let across = (mix(0.56, 0.42, diffused) * bell + mix(0.44, 0.58, diffused) * tail) * (1.0 - smooth(0.84, 1.0, u));
    // Open panels stay continuously washed behind the lower text at a calm, subtle level (no dark cavity).
    // Closed dialogs with an explicit `end` (permissions, file tray) fade softly below `end`.
    let vertical = if open > 0.0 {
        let open_level = mix(1.0, 0.48, diffused);
        let closed_fade = 1.0 - smooth(end - 44.0, end + 18.0, y - sway * 4.0);
        mix(closed_fade, open_level, smooth(0.15, 0.85, open))
    } else {
        1.0 - smooth(end - 44.0, end + 18.0, y - sway * 4.0)
    };
    (across * vertical * (0.94 + 0.06 * sway)).clamp(0.0, 1.0)
}

/// Exact signed distance inward from the notch silhouette (in points; positive inside, negative outside).
/// `x` is points inward from the straight right wall (negative inside the top-right shoulder flare), `y` from the top.
pub fn silhouette_depth(contour: Contour, x: f32, y: f32, width: f32, height: f32) -> f32 {
    let r = contour.radius;
    let left = width - x;
    if contour.floating {
        let mut d = x.min(left).min(y).min(height - y);
        if x < r && y < r { d = d.min(r - (r - x).hypot(r - y)); }
        if x < r && y > height - r { d = d.min(r - (r - x).hypot(y - (height - r))); }
        if left < r && y < r { d = d.min(r - (r - left).hypot(r - y)); }
        if left < r && y > height - r { d = d.min(r - (r - left).hypot(y - (height - r))); }
        return d;
    }
    let s = contour.shoulder;
    let mut d = left.min(height - y);
    if y < 0.0 { return y; }
    // Concave shoulder flare: outside the circle of radius `s` centred at `(x = -s, y = s)`.
    if s > 0.0 && y < s {
        let flare = if x < -s { -(x + s).hypot(s - y) } else { (x + s).hypot(s - y) - s };
        d = d.min(flare);
    } else {
        d = d.min(x);
    }
    if x < r && y > height - r {
        d = d.min(r - (r - x).hypot(y - (height - r)));
    }
    d
}

/// The palette: six tones from the palest to the deepest, and two accents.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cloth([Rgba; 8]);
impl Default for Cloth {
    fn default() -> Self {
        Cloth([0xffe2b8, 0xffc46b, 0xff9a3d, 0xff6f2e, 0xf0473a, 0xd6305c, 0x35c2b4, 0x9a7bff].map(rgb))
    }
}
impl Cloth {
    /// The colours of the cover.
    pub fn of(pair: Pair) -> Cloth {
        let own = |hue: f32, drift: f32, soft: f32| {
            let thread = |turn: f32, s: f32, l: f32| Rgba::from(hsla((hue + turn).rem_euclid(1.0), s * soft, l, 1.0));
            // It walks round the wheel toward the other colour of the cover while it gets deeper.
            Cloth([
                thread(-drift * 0.3, 1.0, 0.86),
                thread(-drift * 0.15, 1.0, 0.74),
                thread(0.0, 1.0, 0.64),
                thread(drift * 0.35, 0.95, 0.58),
                thread(drift * 0.7, 0.85, 0.56),
                thread(drift, 0.72, 0.54),
                thread(0.45, 0.62, 0.6),
                thread(-0.3, 0.9, 0.72),
            ])
        };
        let hue = |t: bruh_system::music::Tone| Hsla::from(Rgba { r: t.r as f32, g: t.g as f32, b: t.b as f32, a: 1.0 });
        let (vivid, average) = (hue(pair.vivid), hue(pair.average));
        // The short way round to the average, never so far that the gradient looks split in two.
        let way = (average.h - vivid.h + 0.5).rem_euclid(1.0) - 0.5;
        let drift = if way.abs() < 0.03 { 0.1 } else { way.clamp(-0.16, 0.16) };
        // A black and white cover gives a silver wash.
        own(vivid.h, drift, (pair.vivid.saturation() as f32 * 1.5).clamp(0.04, 1.0))
    }
    /// The colours of who works, shared out from the palest tone to the deepest. Whoever has no colour of its own leaves the
    /// place to the others, and when nobody has one it is the palette of Bruh.
    pub fn crew(colours: &[Hsla]) -> Cloth {
        if colours.is_empty() { return Cloth::default(); }
        let of = |i: usize| colours[i % colours.len()];
        let thread = |c: Hsla, turn: f32, l: f32| Rgba::from(hsla((c.h + turn).rem_euclid(1.0), c.s.clamp(0.62, 0.88), l, 1.0));
        // One alone walks a little round the wheel as it gets deeper; several give the change of colour themselves.
        let walk = if colours.len() == 1 { 0.075 } else { 0.0 };
        let share = |i: usize| of(i * colours.len().min(6) / 6);
        Cloth([
            thread(share(0), walk, 0.86),
            thread(share(1), walk * 0.6, 0.78),
            thread(share(2), 0.0, 0.72),
            thread(share(3), 0.0, 0.67),
            thread(share(4), -walk * 0.6, 0.65),
            thread(share(5), -walk, 0.62),
            thread(of(1), 0.45, 0.6),
            thread(of(0), -0.3, 0.72),
        ])
    }
    /// A step from these colours toward others: `k` of the way.
    pub fn toward(self, other: Cloth, k: f32) -> Cloth {
        Cloth(std::array::from_fn(|i| {
            let (a, b) = (self.0[i], other.0[i]);
            let m = |x: f32, y: f32| if (y - x).abs() < 0.004 { y } else { x + (y - x) * k };
            Rgba { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: 1.0 }
        }))
    }
    fn quantised(self) -> [[u8; 3]; 8] {
        self.0.map(|c| [(c.r * 255.0).round() as u8, (c.g * 255.0).round() as u8, (c.b * 255.0).round() as u8])
    }
}

/// The six-stop gradient sampled once: a lookup per pixel instead of a curve.
const SHADES: usize = 512;
fn ramp(cloth: &Cloth) -> Vec<[f32; 3]> {
    (0..=SHADES).map(|n| {
        let p = n as f32 / SHADES as f32 * 5.0;
        let i = (p.floor() as usize).min(4);
        let f = smooth(0.0, 1.0, p - i as f32);
        let (a, b) = (cloth.0[i], cloth.0[i + 1]);
        [mix(a.r, b.r, f), mix(a.g, b.g, f), mix(a.b, b.b, f)]
    }).collect()
}

/// The two grains of every pixel. They never change, so they are made once and repeated every `GRAIN` pixels.
const GRAIN: usize = 256;
static GRAINS: std::sync::LazyLock<Vec<[f32; 2]>> = std::sync::LazyLock::new(|| {
    (0..GRAIN * GRAIN).map(|n| { let (x, y) = ((n % GRAIN) as i32, (n / GRAIN) as i32); [grit(x, y, 0x243f_6a88), grit(x, y, 0x85a3_08d3)] }).collect()
});

/// What drifts, at a point: how strong the wash is, where the folds of the silk are and how much of the accent there is.
fn drift(x: f32, y: f32, reach_w: f32, end: f32, open: f32, t: f32) -> [f32; 3] {
    let warp = 0.55 * (y * 0.028 - t * 0.27).sin() + 0.45 * (x * 0.024 + t * 0.21).cos();
    let fold = 0.62 * (x * 0.036 - y * 0.044 + t * 0.36 + warp * 0.85).sin() + 0.38 * (x * 0.020 + y * 0.031 - t * 0.24).cos();
    let pool = (0.5 + 0.5 * (x * 0.028 + y * 0.040 - t * 0.31 + 1.1).sin()).powi(2);
    [wash(x, y, reach_w, end, open, t), fold, pool]
}

/// Colour of a pixel on the solid grain wash: smooth silk folds drifting slowly through the palette, deepening gently where
/// it sits behind text so foreground words and rings stay crisp.
#[inline]
fn shade(ramp: &[[f32; 3]], accent: Rgba, level: f32, diffused: f32, (fold, pool): (f32, f32), g_a: f32, g_b: f32) -> [f32; 3] {
    // Luminous near the outer shoulder/edge, smoothly deepening behind text and as it melts into pure black.
    let pos = (1.0 - level) * 3.4 + 0.85 + diffused * 1.1 + fold * 1.1 + g_b * 0.40;
    let mut c = ramp[(pos.clamp(0.0, 5.0) / 5.0 * SHADES as f32) as usize];
    // A whisper of the secondary accent in a drifting pool keeps single-hue covers rich and dimensional. Behind text the highlight
    // calms down so foreground ink never fights the backdrop.
    let (tint, calm) = (0.14 * pool * level, mix(1.0, 0.86, diffused));
    for (c, accent) in c.iter_mut().zip([accent.r, accent.g, accent.b]) { *c = (*c + (accent - *c) * tint) * calm; }
    // Tactile film/paper grain over the solid colour: rich in the lit body, finer and gentler behind text.
    let lum = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let grain = g_a * (0.045 + 0.058 * smooth(0.06, 0.55, lum)) * mix(1.0, 0.82, diffused);
    c.map(|c| (c + grain).clamp(0.0, 1.0))
}

#[derive(Clone, PartialEq)]
struct Key {
    pw: u32,
    ph: u32,
    scale: u16,
    width: i32,
    height: i32,
    radius: i32,
    shoulder: i32,
    floating: bool,
    reach: i32,
    spread: i32,
    open: i32,
    end: i32,
    tick: i32,
    cloth: [[u8; 3]; 8],
}

#[derive(Default)]
struct Cache {
    made: Option<(Key, Arc<RenderImage>)>,
}

/// Pixels between two points where what drifts is worked out; between them it goes straight. It is all soft waves many times wider,
/// and doing it for each pixel took longer than drawing the rest of the window.
const MESH: usize = 8;

/// Renders the right-hand solid grain wash into a BGRA8 image matching physical display pixels.
#[allow(clippy::too_many_arguments)]
fn render_strip(
    pw: u32,
    ph: u32,
    scale: f32,
    width: f32,
    height: f32,
    strip_inner_w: f32,
    contour: Contour,
    reach_w: f32,
    (spread, open): (f32, f32),
    end: f32,
    (t, cloth): (f32, Cloth),
) -> image::RgbaImage {
    let inv_scale = 1.0 / scale;
    let px_right_wall = (strip_inner_w * scale).round() as i32;
    // Keep a hair inside the black body so no coloured fringe ever leaks past the silhouette.
    let edge_inset = if contour.floating { inv_scale * 0.85 } else { inv_scale * 0.25 };
    let aa = inv_scale * 0.85;
    // Calibrated presence: calm over closed wings behind the lyrics, velvety and lush when open.
    let strength = mix(0.68, 0.82, open.clamp(0.0, 1.0));
    let mut bytes = vec![0u8; (pw * ph * 4) as usize];
    let (ramp, accent, grains) = (ramp(&cloth), cloth.0[7], &*GRAINS);
    // `x` is points inward from the straight right wall; negative in the top-right shoulder flare.
    let across = |px: f32| strip_inner_w - (px + 0.5) * inv_scale;
    let knots = pw as usize / MESH + 2;
    let line = |row: usize| -> Vec<[f32; 3]> { let y = ((row * MESH) as f32 + 0.5) * inv_scale; (0..knots).map(|n| drift(across((n * MESH) as f32), y, reach_w, end, open, t)).collect() };
    let (mut over, mut under) = (line(0), line(1));
    // Both of them at the height of the row, with what each grows by in a pixel.
    let mut here = vec![[0f32; 6]; knots - 1];
    // Farther than this from every wall a pixel is whole: no need to measure it.
    let safe = contour.radius.max(2.0);

    for (py, out) in bytes.chunks_exact_mut(pw as usize * 4).enumerate() {
        if py > 0 && py % MESH == 0 { over = std::mem::replace(&mut under, line(py / MESH + 1)); }
        let down = (py % MESH) as f32 / MESH as f32;
        for (n, here) in here.iter_mut().enumerate() {
            for k in 0..3 {
                let (from, to) = (mix(over[n][k], under[n][k], down), mix(over[n + 1][k], under[n + 1][k], down));
                (here[k], here[k + 3]) = (from, (to - from) / MESH as f32);
            }
        }
        let y = (py as f32 + 0.5) * inv_scale;
        let (quiet, diffused) = (hush(y, height, spread, open), veil(y, end, open));
        let level_row = y > contour.shoulder.max(if contour.floating { safe } else { 0.0 }) && y < height - safe;
        let grain_row = &grains[py % GRAIN * GRAIN..][..GRAIN];
        for (px, out) in out.chunks_exact_mut(4).enumerate() {
            let (drifts, along) = (&here[px / MESH], (px % MESH) as f32);
            let level = drifts[0] + drifts[3] * along;
            if level <= 0.002 { continue; }
            let x = across(px as f32);
            let cov = if level_row && x > safe && width - x > safe { 1.0 } else { smooth(edge_inset, edge_inset + aa, silhouette_depth(contour, x, y, width, height)) };
            if cov <= 0.001 { continue; }

            // Anchor grain to the right wall so the texture holds still while the notch widens or folds.
            let [g_a, g_b] = grain_row[(px_right_wall - px as i32).rem_euclid(GRAIN as i32) as usize];

            // Disperse the melt into black grain by grain, like ink mist on rough dark glass.
            let edge_band = (1.0 - level).min(level * 2.8).clamp(0.0, 1.0);
            let dispersed = (level + g_a * 0.16 * edge_band).clamp(0.0, 1.0);
            let alpha = (smooth(0.015, 0.96, dispersed) * strength * quiet * cov).clamp(0.0, 1.0);
            if alpha <= 0.003 { continue; }

            let [r, g, b] = shade(&ramp, accent, dispersed, diffused, (drifts[1] + drifts[4] * along, drifts[2] + drifts[5] * along), g_a, g_b);
            // GPUI reads RenderImage pixels in BGRA order with straight alpha.
            out.copy_from_slice(&[b, g, r, alpha].map(|v| (v * 255.0).round() as u8));
        }
    }
    image::RgbaImage::from_raw(pw, ph, bytes).expect("exact pixel buffer")
}

/// Paints the solid grain gradient over the black of an island `bounds` wide, at the moment `t`. `spread` and `open` are
/// how far its wings are out and how far the panel is open, and `end` where the lower text/controls begin.
pub fn paint(
    bounds: Bounds<Pixels>,
    contour: Contour,
    camera: Option<f32>,
    (spread, open): (f32, f32),
    end: f32,
    (t, cloth): (f32, Cloth),
    window: &mut Window,
    cx: &mut App,
) {
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let reach_w = reach(width, camera, open);
    if reach_w < 8.0 || width <= 1.0 || height <= 1.0 { return; }

    let strip_inner_w = (reach_w + TAIL_PAD).min(width);
    let strip_w = strip_inner_w + contour.shoulder;
    let strip_h = if open > 0.01 { height } else { height.min(end + 28.0) };
    if strip_w <= 1.0 || strip_h <= 1.0 { return; }

    let scale = window.scale_factor().clamp(1.0, 3.0);
    let pw = (strip_w * scale).ceil().max(1.0) as u32;
    let ph = (strip_h * scale).ceil().max(1.0) as u32;
    let q = |v: f32| (v * 4.0).round() as i32;
    let key = Key {
        pw,
        ph,
        scale: (scale * 100.0).round() as u16,
        width: q(width),
        height: q(height),
        radius: q(contour.radius),
        shoulder: q(contour.shoulder),
        floating: contour.floating,
        reach: q(reach_w),
        spread: (spread * 100.0).round() as i32,
        open: (open * 100.0).round() as i32,
        end: q(end),
        tick: (t * DRIFT).round() as i32,
        cloth: cloth.quantised(),
    };

    let state = window.use_keyed_state("notch-grain", cx, |_, _| Cache::default());
    let (image, old) = state.update(cx, |cache, _| {
        if let Some((saved, img)) = &cache.made && *saved == key {
            return (img.clone(), None);
        }
        let rgba = render_strip(pw, ph, scale, width, height, strip_inner_w, contour, reach_w, (spread, open), end, (t, cloth));
        let img = Arc::new(RenderImage::new(vec![image::Frame::new(rgba)]));
        let old = cache.made.replace((key, img.clone())).map(|(_, prev)| prev);
        (img, old)
    });

    let strip_bounds = Bounds::new(
        bounds.origin + point(px(width - strip_inner_w), px(0.0)),
        size(px(pw as f32 / scale), px(ph as f32 / scale)),
    );
    let _ = window.paint_image(strip_bounds, strip_bounds, Corners::default(), image, 0, false);
    if let Some(old) = old { let _ = window.drop_image(old); }
}

#[cfg(test)]
mod tests {
    use gpui::{Hsla, rgb};
    use super::{Cloth, Contour, ISLAND_REST, PLAYER, REACH, RESTING, hush, reach, render_strip, silhouette_depth, wash};

    #[test]
    fn it_fills_toward_the_edge_and_softens_continuously_behind_text() {
        for i in 0..40 {
            let t = i as f32 * 1.3;
            // Fades to pure black toward the middle of the notch.
            assert_eq!(wash(PLAYER + 14.0, 20.0, PLAYER, 84.0, 1.0, t), 0.0);
            // Rich at the top-right edge.
            assert!(wash(4.0, 14.0, PLAYER, 84.0, 1.0, t) > 0.75);
            // Behind lower text/rows in an open panel it stays continuous (no black cutout!) while calmer than the top.
            let behind_row = wash(28.0, 125.0, PLAYER, 48.0, 1.0, t);
            assert!(behind_row > 0.16 && behind_row < 0.55, "behind_row={behind_row} at t={t}");
            // Monotonically fades inward from the right edge behind rows — never a dark hole next to a bright pipe.
            let near_edge = wash(6.0, 125.0, PLAYER, 48.0, 1.0, t);
            let mid_text = wash(48.0, 125.0, PLAYER, 48.0, 1.0, t);
            let far_left = wash(110.0, 125.0, PLAYER, 48.0, 1.0, t);
            assert!(near_edge > mid_text && mid_text > far_left, "{near_edge} > {mid_text} > {far_left}");
        }
    }
    #[test]
    fn each_song_has_its_own_threads() {
        use bruh_system::music::{Pair, Tone};
        let cover = |r, g, b| Cloth::of(Pair { vivid: Tone { r, g, b }, average: Tone { r: 0.4, g: 0.4, b: 0.45 } });
        let (red, blue, grey) = (cover(0.9, 0.1, 0.1), cover(0.1, 0.2, 0.9), cover(0.6, 0.6, 0.6));
        assert!(red.0[2].r > red.0[2].b && blue.0[2].b > blue.0[2].r);
        assert!((grey.0[2].r - grey.0[2].b).abs() < 0.08);
        let named = |name| Cloth::of(super::super::feed::named(name));
        assert_ne!(named("Faro"), named("Marea"));
        assert_eq!(named("Faro"), named("Faro"));
        assert_eq!((0..80).fold(red, |c, _| c.toward(blue, 0.12)), blue);
    }
    #[test]
    fn who_works_gives_its_threads() {
        let (orange, violet) = (Hsla::from(rgb(0xd97857)), Hsla::from(rgb(0x7a80fa)));
        assert_eq!(Cloth::crew(&[]), Cloth::default());
        let one = Cloth::crew(&[orange]);
        assert!(one.0[..6].iter().all(|c| c.r > c.b));
        let two = Cloth::crew(&[orange, violet]);
        assert!(two.0[1].r > two.0[1].b && two.0[4].b > two.0[4].r);
    }
    #[test]
    fn it_keeps_to_the_wing_and_never_jumps() {
        assert_eq!(reach(179.0, Some(179.0), 0.0), 0.0);
        assert_eq!((reach(479.0, Some(179.0), 0.0), reach(392.0, Some(179.0), 1.0)), (REACH, PLAYER));
        assert_eq!(reach(ISLAND_REST.0, None, 0.0), RESTING);
        const { assert!(RESTING < ISLAND_REST.0 / 2.0 - 22.0) };
        for camera in [Some(179.0), None] {
            let steps: Vec<f32> = (179..480).map(|w| reach(w as f32, camera, 0.0)).collect();
            assert!(steps.windows(2).all(|w| w[1] >= w[0] && w[1] - w[0] < 1.5));
        }
    }
    #[test]
    fn it_dims_gently_behind_the_closed_wing_words() {
        assert!(hush(16.0, 32.0, 1.0, 0.0) < 0.72);
        assert_eq!((hush(0.5, 32.0, 1.0, 0.0), hush(16.0, 32.0, 0.0, 0.0), hush(16.0, 32.0, 1.0, 1.0)), (1.0, 1.0, 1.0));
    }
    #[test]
    fn the_silhouette_follows_the_flare_and_clips_every_corner() {
        let notch = Contour { radius: 24.0, shoulder: 16.0, floating: false };
        assert!(silhouette_depth(notch, -6.0, 2.0, 392.0, 180.0) > 0.0);
        assert!(silhouette_depth(notch, -6.0, 12.0, 392.0, 180.0) < 0.0);
        assert!(silhouette_depth(notch, 2.0, 178.0, 392.0, 180.0) < 0.0);
        assert!(silhouette_depth(notch, 16.0, 164.0, 392.0, 180.0) > 0.0);
        let pill = Contour { shoulder: 0.0, floating: true, ..notch };
        assert!(silhouette_depth(pill, -1.0, 2.0, 392.0, 180.0) < 0.0);
        assert!(silhouette_depth(pill, 2.0, 2.0, 392.0, 180.0) < 0.0);
    }
    #[test]
    fn the_solid_grain_moves_subtly_and_stays_inside_the_notch() {
        let notch = Contour { radius: 24.0, shoulder: 16.0, floating: false };
        let a = render_strip(408, 360, 2.0, 392.0, 180.0, 188.0, notch, PLAYER, (1.0, 1.0), 108.0, (0.0, Cloth::default()));
        let b = render_strip(408, 360, 2.0, 392.0, 180.0, 188.0, notch, PLAYER, (1.0, 1.0), 108.0, (3.2, Cloth::default()));
        // Outside the bottom-right corner stays strictly transparent.
        assert_eq!(a.get_pixel(375, 359).0[3], 0);
        // Inside the top-right flare is visibly painted.
        assert!(a.get_pixel(384, 3).0[3] > 140);
        // Subtle movement changes pixel values smoothly over time without wiping the image.
        let diff: usize = a.as_raw().chunks_exact(4).zip(b.as_raw().chunks_exact(4)).filter(|(p, q)| p != q).count();
        assert!(diff > 500, "expected subtle movement across frames, got {diff} changed pixels");
    }
}
