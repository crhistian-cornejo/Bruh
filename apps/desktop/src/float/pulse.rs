//! What the tab shows of a song, its outline and the picture of its layers: TabStage.swift, painted here by hand because
//! GPUI has neither round gradients nor masks. All in points; `scale` turns them into pixels.
use crate::scenery::grain::{grit, smooth};
use bruh_figure::Rhythm;
use std::f64::consts::PI;

/// Each beat strikes at once, as it does in the figure, and fades before the next one.
#[derive(Default)]
pub struct Pulse {
    /// From 0, silence, to 1.
    pub presence: f64,
    pub beat: f64,
    pub sway: f64,
    pub level: f64,
    /// Turns once every two beats, so the lights move at the speed of the song.
    pub phase: f64,
    last: Option<f64>, last_beat: Option<u32>, side: f64, usual: f64,
}
pub fn hears(rhythm: &Rhythm, intensity: f64) -> bool { intensity > 0.0 && rhythm.level > 0.003 }
impl Pulse {
    pub fn tick(&mut self, rhythm: &Rhythm, intensity: f64, now: f64) {
        if self.side == 0.0 { self.side = 1.0 }
        let dt = (now - self.last.unwrap_or(now)).clamp(0.0, 0.1);
        self.last = Some(now);
        let ease = |value: &mut f64, goal: f64, speed: f64| *value += (goal - *value) * (1.0 - (-dt * speed).exp());
        let (on, strength) = (hears(rhythm, intensity), intensity.min(1.0));
        ease(&mut self.presence, if on { 1.0 } else { 0.0 }, if on { 7.0 } else { 3.0 });
        ease(&mut self.level, if on { (rhythm.level as f64 * 1.6).min(1.0) * strength } else { 0.0 }, 10.0);
        self.beat *= (-dt * 7.5).exp();
        if self.last_beat != Some(rhythm.beat) {
            self.last_beat = Some(rhythm.beat);
            // A beat that arrives late is not worth a strike.
            if on && rhythm.age < 0.18 {
                let drop = if rhythm.drop_age < 0.21 { rhythm.drop as f64 } else { 0.0 };
                let weight = 0.38 + rhythm.bass as f64 * 0.5 + rhythm.attack as f64 * 0.3 + drop * 0.25;
                self.usual = if self.usual == 0.0 { weight } else { self.usual + (weight - self.usual) * 0.16 };
                // A steady song keeps an even strike, and a peak stands out.
                self.beat = (weight / self.usual.max(0.5) * 0.72).min(1.0) * strength;
                self.side = if rhythm.beat % 4 == 1 || rhythm.beat % 7 != 0 { -self.side } else { self.side };
            }
        }
        if !on { self.beat = 0.0; self.usual = 0.0 }
        let lasting = (rhythm.age as f64) < (rhythm.period() as f64).max(0.3) * 1.5;
        let goal = if on && lasting { self.side * strength * (0.4 + rhythm.bass as f64 * 0.6).min(1.0) } else { 0.0 };
        ease(&mut self.sway, goal, 14.0);
        self.phase += dt * PI / (rhythm.period() as f64).max(0.28) * if on { 0.5 } else { 0.15 };
    }
}

/// How far from its edge the notch reaches at height `y`, for a notch `w` by `h`. Flush with the edge, with the same flared
/// corners as the one of the Mac.
pub fn reach(y: f32, w: f32, h: f32) -> f32 {
    if y < 0.0 || y > h { return 0.0; }
    let y = y.min(h - y);
    let (flare, round) = (9f32, 13f32.min(w - 1.0));
    let a = flare.min(w - round);
    if y < flare { let t = 1.0 - (1.0 - y / flare).sqrt(); a * t * t }
    else if y < flare + round { let t = ((y - flare) / round).sqrt(); w - round + round * (2.0 * t - t * t) }
    else { w }
}
/// The sizes of the notch: folded, at rest and under the pointer.
pub fn size(out: bool, hover: bool) -> (f32, f32) { (if !out { 1.0 } else if hover { 34.0 } else { 21.0 }, if !out { 46.0 } else if hover { 100.0 } else { 82.0 }) }

/// Everything the picture of the tab needs.
#[derive(Clone, PartialEq, Debug)]
pub struct Art {
    pub left: bool,
    /// The notch as it is now.
    pub wide: f32, pub tall: f32,
    /// The centre of the face from the side of the edge, and each eye.
    pub face: f32, pub eye: (f32, f32), pub eyes: f32,
    /// Where the face is pushed by the beat, how much it grows and how open the eyes are.
    pub push: (f32, f32), pub swell: f32, pub open: f32,
    /// How much of the light shows; where the middle of it is, from the side of the edge; each light (how far to the right of it,
    /// at what height and how big), its colour and the slow drift clock.
    pub light: f32, pub heart: f32, pub blobs: [(f32, f32, f32); 3], pub tones: [[f32; 3]; 3], pub drift: f32,
}

fn over(under: &mut [f32; 4], ink: [f32; 3], a: f32) {
    for i in 0..3 { under[i] = ink[i] * a + under[i] * (1.0 - a) }
    under[3] = a + under[3] * (1.0 - a);
}
/// BGRA with straight alpha, as GPUI takes its pictures, `size` points wide and tall at `scale`.
pub fn paint(art: &Art, size: (f32, f32), scale: f32) -> (Vec<u8>, u32, u32) {
    let (w, h) = ((size.0 * scale).round() as u32, (size.1 * scale).round() as u32);
    let mut out = vec![0u8; (w * h * 4) as usize];
    let top = (size.1 - art.tall) / 2.0;
    // How much of each pixel of a row the notch takes, from four lines of it.
    let mut cover = vec![0f32; w as usize];
    let edge = |x: f32| if art.left { x } else { size.0 - x };
    let (mid, eye) = (size.1 / 2.0, (art.eye.0 * art.swell, art.eye.1 * art.swell * art.open));
    let centre = edge(art.face) + if art.left { art.push.0 } else { -art.push.0 };
    let apart = (art.eye.1 / 2.0 + 3.5) * art.swell;
    for row in 0..h {
        cover.iter_mut().for_each(|c| *c = 0.0);
        for s in 0..4 {
            let y = (row as f32 + (s as f32 + 0.5) / 4.0) / scale - top;
            let far = reach(y, art.wide, art.tall) * scale;
            for (i, c) in cover.iter_mut().enumerate() {
                let near = if art.left { i as f32 } else { (w - 1 - i as u32) as f32 };
                *c += (far - near).clamp(0.0, 1.0) / 4.0;
            }
        }
        let y = (row as f32 + 0.5) / scale;
        for col in 0..w {
            let x = (col as f32 + 0.5) / scale;
            let mut p = [0f32; 4];
            let inside = cover[col as usize];
            if inside > 0.0 {
                p = [0.0, 0.0, 0.0, inside];
                if art.light > 0.002 {
                    // Continuous solid grain wash anchored to the screen edge, matching the top notch's tactile material.
                    let near_edge = if art.left { x } else { size.0 - x };
                    let t = art.drift;
                    let sway = 0.58 * (near_edge * 0.048 + y * 0.042 + t * 0.45).sin()
                        + 0.42 * (near_edge * 0.032 - y * 0.056 - t * 0.31).cos();
                    let mut lit = [0f32; 4];
                    for (i, (bx, by, swell)) in art.blobs.into_iter().enumerate() {
                        let radius = 31.0 * swell.max(0.01);
                        let d = (x - edge(art.heart) - bx).hypot(y - by) / radius;
                        if d >= 1.15 { continue; }
                        let bell = (-(d * 1.85).powi(2)).exp();
                        let tail = smooth(1.15, 0.0, d).powf(1.65);
                        let a = (0.58 * bell + 0.42 * tail).clamp(0.0, 1.0);
                        over(&mut lit, art.tones[i], a);
                    }
                    let level = (lit[3] * (0.92 + 0.08 * sway)).clamp(0.0, 1.0);
                    if level > 0.002 && lit[3] > 0.001 {
                        // Anchor physical pixel grain to the screen edge so widening on hover never shifts the texture.
                        let gx = if art.left { col as i32 } else { (w - 1 - col) as i32 };
                        let gy = row as i32;
                        let g_a = grit(gx, gy, 0x243f_6a88);
                        let g_b = grit(gx, gy, 0x85a3_08d3);
                        let edge_band = (1.0 - level).min(level * 2.8).clamp(0.0, 1.0);
                        let dispersed = (level + g_a * 0.17 * edge_band).clamp(0.0, 1.0);
                        let a = (smooth(0.02, 0.96, dispersed) * art.light * 0.88 * inside).clamp(0.0, 1.0);
                        if a > 0.002 {
                            let inv = 1.0 / lit[3];
                            let mut ink = [lit[0] * inv, lit[1] * inv, lit[2] * inv];
                            // Subtle silk fold sheen + fine film/paper grain tooth over the solid body.
                            let fold = 0.055 * (near_edge * 0.06 - y * 0.048 + t * 0.36).sin() + 0.025 * g_b;
                            let lum = 0.2126 * ink[0] + 0.7152 * ink[1] + 0.0722 * ink[2];
                            let grain = g_a * (0.048 + 0.056 * smooth(0.06, 0.55, lum)) + fold;
                            for i in 0..3 {
                                ink[i] = (ink[i] + grain).clamp(0.0, 1.0);
                                p[i] = ink[i] * a + p[i] * (1.0 - a);
                            }
                        }
                    }
                }
            }
            if art.eyes > 0.0 {
                for side in [-1.0f32, 1.0] {
                    let (cx, cy) = (centre, mid + art.push.1 + side * apart);
                    let r = eye.0.min(eye.1) / 2.0;
                    let (qx, qy) = ((x - cx).abs() - (eye.0 / 2.0 - r), (y - cy).abs() - (eye.1 / 2.0 - r));
                    let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
                    // Its light, a soft halo around, and then the eye itself.
                    if d < 9.0 && d > -r { let glow = 0.75 * (-(d.max(0.0) / 3.2).powi(2)).exp() * 0.5 * art.eyes; if glow > 0.004 { over(&mut p, [1.0; 3], glow) } }
                    let fill = (0.5 - d * scale).clamp(0.0, 1.0) * art.eyes;
                    if fill > 0.0 { over(&mut p, [1.0; 3], fill) }
                }
            }
            if p[3] <= 0.0 { continue; }
            let at = ((row * w + col) * 4) as usize;
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[at..at + 4].copy_from_slice(&[byte(p[2] / p[3]), byte(p[1] / p[3]), byte(p[0] / p[3]), byte(p[3])]);
        }
    }
    (out, w, h)
}

/// The colours turn slowly from one to the next.
pub fn tones(colours: &[[f32; 3]], time: f64) -> [[f32; 3]; 3] {
    let n = colours.len();
    std::array::from_fn(|i| {
        if n == 0 { return [1.0; 3]; }
        let place = (i as f64 / 3.0 + time * 0.08).rem_euclid(1.0) * n as f64;
        let (a, t) = (place as usize % n, place.fract() as f32);
        std::array::from_fn(|k| colours[a][k] + (colours[(a + 1) % n][k] - colours[a][k]) * t)
    })
}
/// Three lights drift up and down slowly and swell with each beat.
pub fn blobs(pulse: &Pulse, beat: f64, sway: f64, still: bool, wide: f32, tall: f32, mid: f32) -> [(f32, f32, f32); 3] {
    std::array::from_fn(|i| {
        let phase = if still { 0.0 } else { pulse.phase } * (0.8 + 0.25 * i as f64) + i as f64 * 2.1;
        let x = (phase * 1.3).cos() as f32 * wide * 0.22;
        let y = mid + phase.sin() as f32 * tall * 0.3 + if i == 1 { sway as f32 * 4.0 } else { 0.0 };
        (x, y, (0.68 + 0.3 * pulse.level + beat * if i == 0 { 0.85 } else { 0.5 }) as f32)
    })
}
/// The blink: from open to a line and back in 0.24 s.
pub fn blink(t: f32) -> f32 {
    let t = t / 0.24;
    if !(0.0..1.0).contains(&t) { 1.0 } else if t < 0.35 { 1.0 - 0.86 * t / 0.35 } else if t < 0.48 { 0.14 } else { 0.14 + 0.86 * (t - 0.48) / 0.52 }
}
/// The four characters that fall while there is work: which one and how bright, at the `n`th step of 0.14 s.
pub const SIGNS: [char; 14] = ['ｱ', 'ｳ', 'ｴ', 'ｶ', 'ｷ', 'ｹ', 'ｻ', 'ｽ', 'ﾅ', 'ﾊ', '0', '1', '3', '7'];
pub fn falling(n: u64) -> [(char, f32); 4] {
    std::array::from_fn(|i| {
        let i = i as u64;
        (SIGNS[((n / (i + 2) * 7 + i * 5) % SIGNS.len() as u64) as usize], 0.35 + 0.65 * ((i + 4 - n % 4) % 4) as f32 / 3.0)
    })
}

#[cfg(test)]
mod tests {
    use super::{Art, Pulse, Rhythm, blink, falling, paint, reach};
    #[test]
    fn the_notch_has_the_corners_of_swift() {
        assert_eq!(reach(0.0, 21.0, 82.0), 0.0);
        // Where the flare ends it is as wide as `w - round` allows.
        assert!((reach(8.999, 21.0, 82.0) - 8.0).abs() < 0.3, "{}", reach(8.999, 21.0, 82.0));
        assert_eq!(reach(41.0, 21.0, 82.0), 21.0);
        assert_eq!(reach(23.0, 1.0, 46.0), 1.0);
        assert!((reach(10.0, 34.0, 100.0) - reach(90.0, 34.0, 100.0)).abs() < 1e-4);
    }
    #[test]
    fn a_beat_strikes_and_fades_and_silence_is_dark() {
        let mut p = Pulse::default();
        for i in 0..90 { p.tick(&Rhythm::example(i as f32 / 60.0, 0), 1.0, i as f64 / 60.0) }
        assert!(p.presence > 0.99 && p.level > 0.3);
        for i in 90..300 { p.tick(&Rhythm::default(), 0.0, i as f64 / 60.0) }
        assert!(p.presence < 0.001 && p.beat == 0.0);
    }
    #[test]
    fn the_tab_is_black_at_its_edge_with_white_eyes() {
        let art = Art { left: false, wide: 21.0, tall: 82.0, face: 10.5, eye: (7.5, 10.0), eyes: 1.0, push: (0.0, 0.0), swell: 1.0, open: 1.0, light: 0.0, heart: 10.5, blobs: [(0.0, 0.0, 1.0); 3], tones: [[1.0; 3]; 3], drift: 0.0 };
        let (pixels, w, h) = paint(&art, (46.0, 112.0), 2.0);
        let at = |x: u32, y: u32| { let i = ((y * w + x) * 4) as usize; [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]] };
        assert_eq!((w, h), (92, 224));
        assert_eq!(at(w - 1, h / 2), [0, 0, 0, 255]);
        assert_eq!(at(0, h / 2)[3], 0);
        assert_eq!(at(w - 21, h / 2 - 17)[..3], [255, 255, 255]);
    }
    #[test]
    fn the_tab_grain_wash_drifts_subtly_inside_the_silhouette() {
        let base = Art {
            left: false, wide: 21.0, tall: 82.0, face: 10.5, eye: (7.5, 10.0), eyes: 1.0,
            push: (0.0, 0.0), swell: 1.0, open: 1.0, light: 0.85, heart: 10.5,
            blobs: [(0.0, 44.0, 1.0), (-2.0, 62.0, 0.9), (1.0, 74.0, 0.95)],
            tones: [[1.0, 0.55, 0.25], [0.95, 0.30, 0.45], [0.55, 0.45, 0.98]],
            drift: 0.0,
        };
        let (a, w, h) = paint(&base, (46.0, 112.0), 2.0);
        let (b, _, _) = paint(&Art { drift: 2.8, ..base }, (46.0, 112.0), 2.0);
        // Outside stays strictly transparent.
        assert_eq!(a[(((h / 2) * w) * 4 + 3) as usize], 0);
        let diff = a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(p, q)| p != q).count();
        assert!(diff > 200, "expected subtle drift across frames, got {diff}");
    }
    #[test]
    fn eyes_blink_and_characters_fall() {
        assert_eq!(blink(0.3), 1.0);
        assert!((blink(0.1) - 0.14).abs() < 1e-6);
        let now = falling(9);
        assert_eq!(now.len(), 4);
        assert!(now[1].1 < now[2].1);
    }
}
