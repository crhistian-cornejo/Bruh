//! Provider portraits and pixel art for the empty chat.
use super::{cat::{self, Pose, Shape}, fraction};
use bruh_core::model::Client;
use gpui::RenderImage;
use std::{f32::consts::TAU, sync::Arc};

pub const WIDE: f32 = 66.0;
pub const TALL: f32 = 50.0;
/// Frames in a complete walking cycle.
pub const STEPS: usize = 12;
pub const STRIDE: f32 = 16.0;
/// The postures of resting: three idle positions, and the eyes closed.
pub(super) const BLINK: usize = 3;

/// Which posture it rests in at second `t`: it stirs now and then, and it blinks.
pub fn rest(t: f32) -> usize {
    let idle = match fraction(t / 5.2) { v if v < 0.07 => 1, v if v < 0.17 => 2, v if v < 0.24 => 1, _ => 0 };
    if fraction((t + 1.0) / 4.3) < 0.04 { BLINK } else { idle }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind { Cat, Antigravity, Opencode, Grok, Cursor, Devin }

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Pet { Clawd, Codex, Roaming(Kind) }

/// A comparison within one family still has a mark. Mixed families keep Bruh's cat.
pub fn single(mut clients: impl Iterator<Item = Client>) -> Pet {
    let cat = Pet::Roaming(Kind::Cat);
    let Some(first) = clients.next() else { return cat };
    if clients.any(|c| c != first) { return cat; }
    match first {
        Client::Claude => Pet::Clawd,
        Client::Codex => Pet::Codex,
        Client::Antigravity => Pet::Roaming(Kind::Antigravity),
        Client::Opencode => Pet::Roaming(Kind::Opencode),
        Client::Grok => Pet::Roaming(Kind::Grok),
        Client::Cursor => Pet::Roaming(Kind::Cursor),
        Client::Devin => Pet::Roaming(Kind::Devin),
        Client::Perplexity => cat,
    }
}

/// Everything that changes the pixels of a cached pose, independent of the terrain.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Style { kind: Kind, ink: [u8; 3], dark: bool, dot: usize }
impl Style {
    pub fn new(kind: Kind, ink: [u8; 3], dark: bool, scale: f32) -> Self {
        Self { kind, ink, dark, dot: scale.round().clamp(1.0, 3.0) as usize }
    }
}

pub(super) type P = (f32, f32);
pub(super) fn rod(p: P, a: P, b: P, r: f32) -> f32 {
    let (pa, ba) = ((p.0 - a.0, p.1 - a.1), (b.0 - a.0, b.1 - a.1));
    let h = ((pa.0 * ba.0 + pa.1 * ba.1) / (ba.0 * ba.0 + ba.1 * ba.1).max(0.001)).clamp(0.0, 1.0);
    (pa.0 - ba.0 * h).hypot(pa.1 - ba.1 * h) - r
}

/// One stride per cycle. A planted foot moves back while the other swings forward.
struct Step { reach: f32, lift: f32, bob: f32, glance: f32, blink: bool }
impl Step {
    fn new(walk: bool, pose: usize) -> Self {
        if walk {
            let t = pose as f32 / STEPS as f32;
            let sin = (TAU * t).sin();
            Step { reach: STRIDE * (0.25 - (t - 0.5).abs()), lift: 4.0 * sin, bob: 2.0 * sin.abs(), glance: 3.0, blink: false }
        } else {
            let up = if pose == BLINK { 0.0 } else { pose as f32 };
            Step { reach: 0.0, lift: 0.0, bob: up, glance: 1.0 + up, blink: pose == BLINK }
        }
    }

    // The gaze turns independently of the light and the asymmetric marks.
    fn eyes(&self, (x, y): P, spacing: f32, ink: u32) -> Option<u32> {
        let dx = (x - self.glance * 0.6).abs() - spacing;
        if self.blink { return (dx.abs() < 2.4 && (y - 1.0).abs() < 0.95).then_some(ink); }
        if dx.abs() >= 1.9 || y.abs() >= 3.2 { return None; }
        Some(if y < -1.0 && dx < 0.0 { 0xffffff } else { ink })
    }

    fn boots(&self, p: P, near: u32, far: u32) -> Option<u32> {
        for (side, color) in [(-1.0, near), (1.0, far)] {
            let hip = (side * 7.5, 30.0 - self.bob);
            let toe = (hip.0 + self.reach * side, 46.0 - (side * self.lift).max(0.0));
            if rod(p, toe, (toe.0 + 2.5, toe.1), 2.7) < 0.0 {
                return Some(if p.1 > toe.1 + 1.0 { 0x242529 } else if p.1 < toe.1 - 1.0 { 0xd2d2d2 } else { color });
            }
            if rod(p, hip, toe, 2.0) < 0.0 { return Some(far); }
        }
        None
    }
}

/// The full-colour arch has a warm crown, green on the left and blue at the tips.
fn antigravity((x, y): P, step: &Step) -> Option<u32> {
    let u = x.abs();
    let outer = if y < -10.0 { (100.0 - (y + 10.0).powi(2)).max(0.0).sqrt() }
        else { 10.0 + (y + 10.0) * 0.25 + 0.027 * (y - 5.0).max(0.0).powi(2) };
    let inner = 2.0 + 0.14 * u.min(6.0).powi(2) + 1.65 * (u - 6.0).max(0.0);
    if u >= outer || y >= inner || y >= 20.0 - (u - 20.0).abs() * 0.35 {
        // Two small glints drift opposite the floating body.
        let dy = (y + 6.0 + x.signum() * (4.0 - step.bob) - step.bob * 2.0).abs();
        let dx = (u - 20.0).abs();
        return (dx + dy < 4.0 && dx.min(dy) < 1.25).then_some(if x > 0.0 { 0xffe432 } else { 0x749bff });
    }
    if let Some(eye) = step.eyes((x, y + 5.5), 4.5, 0x101d43) { return Some(eye); }
    if (x - step.glance * 0.6).abs() < 2.0 && (y + 1.0).abs() < 0.9 { return Some(0x101d43); }
    Some(if y > inner - 2.5 { 0x185abc }
        else if y > -11.0 + 0.027 * (x - 4.0).powi(2) { if u > outer - 1.8 { 0x749bff } else { 0x3186ff } }
        else if x < -4.0 - (y + 14.0) * 0.34 { 0x00b95c }
        else if x > 3.0 + (y + 14.0) * 0.75 { 0xfc413d }
        else if y < -16.0 { 0xffe432 } else { 0xfbbc04 })
}

/// The recessed display leaves the square O readable even over the trees.
fn opencode((x, y): P, step: &Step, dark: bool) -> Option<u32> {
    let (u, v) = (x.abs(), y.abs());
    if u < 10.0 && v < 11.0 {
        if let Some(eye) = step.eyes((x, y + 1.0), 4.5, 0xeeeeee) { return Some(eye); }
        if (x - step.glance * 0.6).abs() < 2.0 && (y - 5.0).abs() < 1.0 { return Some(0xaeaeae); }
        return Some(if y < -8.0 || x < -8.0 { 0x101010 } else { 0x1f1f1f });
    }
    if u < 15.0 && v < 17.0 && u + v < 30.0 {
        return Some(if y > 14.0 || x > 13.0 { 0x626262 }
            else if y > 11.0 || x > 10.0 { 0xaeaeae }
            else if y < -15.0 || x < -13.0 { 0xffffff }
            else if dark { 0xeeeeee } else { 0xd2d2d2 });
    }
    let hand = y - 4.0 - x.signum() * step.reach * 0.6;
    if (15.0..21.0).contains(&u) && hand.abs() < 6.0 && u + hand.abs() < 25.0 {
        return Some(if hand < 2.0 { 0x626262 } else { 0xd2d2d2 });
    }
    None
}

/// The diagonal stays fixed as the eyes turn. A cobalt satellite rides the broken ring.
fn grok((x, y): P, step: &Step, dark: bool) -> Option<u32> {
    let r = x.hypot(y);
    if r < 13.5 {
        if let Some(eye) = step.eyes((x, y), 5.0, 0xffffff) { return Some(eye); }
        return Some(if r > 11.0 && x + y < -5.0 { 0x33363c } else { 0x000000 });
    }
    let slash = (x + y * 1.15).abs();
    let satellite = (x + 16.0 - step.bob, y + 9.0 + step.bob);
    if satellite.0.hypot(satellite.1) < 3.6 {
        return Some(if satellite.0 < 0.0 && satellite.1 < 0.0 { 0x87b6ff } else { 0x0055ff });
    }
    if slash < 2.1 && x.abs() < 22.0 || (15.0..18.0).contains(&r) && slash > 5.0 {
        return Some(if !dark { 0x000000 } else if y > 10.0 { 0xe0e1e2 } else { 0xffffff });
    }
    None
}

/// A folded cube, with the warm accent from Cursor's interface in the scarf.
fn cursor((x, y): P, step: &Step) -> Option<u32> {
    let u = x.abs();
    if u <= 17.0 && y.abs() + u * 0.55 <= 19.0 {
        if y < -9.5 + u * 0.56 { return Some(if y < -16.0 + u * 0.56 { 0xffffff } else { 0xf7f7f4 }); }
        let folded = x > 0.0 && y < 18.5 - x * 1.7;
        if rod((x, y), (-6.0, 3.0), (6.0, 3.0), 5.6) < 0.0 {
            return Some(step.eyes((x, y - 3.0), 5.0, 0xf7f7f4).unwrap_or(0x14120b));
        }
        return Some(if folded { 0x14120b } else if x < 0.0 { 0xd7d6d5 } else { 0x78766e });
    }
    let hem = y + u * 0.55;
    if u < 14.0 && (18.0..21.0).contains(&hem) { return Some(0xf54e00); }
    let x = x * step.glance.signum();
    let trail = y - 12.0 - (x + 13.0) * (0.35 + step.bob * 0.12);
    if (-24.0..-10.0).contains(&x) && trail.abs() < 2.5 { return Some(if trail < 0.0 { 0xf54e00 } else { 0xb03a00 }); }
    None
}

/// Three interlocking hexagons surround a small blue display.
fn devin((x, y): P, step: &Step, dark: bool) -> Option<u32> {
    let hex = |dx: f32, dy: f32| dx.abs().max(dy.abs() * 0.866 + dx.abs() * 0.5);
    let lobe = hex(x + 9.0, y.abs() - 9.5).min(hex(x - 10.0, y));
    if y.abs() < 7.0 && x.abs() < 12.0 && x.abs() + y.abs() < 16.0 {
        if let Some(eye) = step.eyes((x, y), 5.0, 0xffffff) { return Some(eye); }
        return Some(if y < -4.5 { 0x1656b9 } else { 0x3080ff });
    }
    if (5.0..14.0).contains(&y) && x.abs() < 10.5 {
        return Some(if y < 10.5 { 0x1656b9 } else { 0x103779 });
    }
    if lobe > 8.7 { return None; }
    let side = if x > 0.0 { y } else { y - y.signum() * 9.5 };
    Some(if side > 4.0 { 0x9099a4 } else if side < -3.5 { 0xffffff } else if dark { 0xe6e6e6 } else { 0xc8c8c8 })
}

fn pixel(style: Style, point: P, step: &Step, right: bool) -> [u8; 4] {
    let (x, y) = (point.0 - WIDE / 2.0, point.1);
    let p = (x, y - 25.0 + step.bob);
    let feet = (if right { x } else { -x }, y);
    let color = match style.kind {
        // Drawn whole by `cat::draw`.
        Kind::Cat => None,
        Kind::Antigravity => antigravity(p, step),
        Kind::Opencode => opencode(p, step, style.dark).or_else(|| step.boots(feet, 0xeeeeee, 0x626262)),
        Kind::Grok => grok(p, step, style.dark).or_else(|| step.boots(feet, 0xffffff, 0x8c9299)),
        Kind::Cursor => cursor(p, step).or_else(|| step.boots(feet, 0xf7f7f4, 0x78766e)),
        Kind::Devin => devin(p, step, style.dark).or_else(|| step.boots(feet, 0x3080ff, 0x626b78)),
    };
    // GPUI expects straight alpha in BGRA order on both platforms.
    if let Some(rgb) = color { return (0xff000000 | rgb).to_le_bytes(); }
    if style.kind == Kind::Antigravity && (x / (11.0 - step.bob)).powi(2) + ((y - 47.5) / 1.5).powi(2) < 1.0 {
        return if style.dark { [255, 134, 49, 95] } else { [67, 29, 16, 65] };
    }
    [0; 4]
}

/// Whether a click at `(x, y)`, in points from the corner of `pose`, falls on what is drawn of it: a little forgiveness around
/// its pixels, without treating the whole box as the pet.
pub fn touches(pose: &RenderImage, x: f32, y: f32) -> bool {
    let Some(bytes) = pose.as_bytes(0) else { return false };
    let size = pose.size(0);
    let (w, h) = (usize::from(size.width), usize::from(size.height));
    let around = |p: f32, span: f32, n: usize| {
        let scale = n as f32 / span;
        ((p - 3.0) * scale) as usize..(((p + 3.0) * scale).ceil() as usize).min(n)
    };
    around(y, TALL, h).any(|row| around(x, WIDE, w).any(|col| bytes[4 * (row * w + col) + 3] > 0))
}

pub fn draw(style: Style, pose: Pose) -> Arc<RenderImage> {
    let Style { kind, ink, dark, dot } = style;
    // The cat is set in the ink of the land, opaque so the hills are not read through it.
    if kind == Kind::Cat { return cat::draw(pose, ink, dark, dot); }
    let (walk, right) = (pose.shape == Shape::Walk, pose.right);
    let (w, h) = (WIDE as usize * dot, TALL as usize * dot);
    let mut step = Step::new(walk, pose.frame);
    if !right { step.glance = -step.glance; }
    let mut dots = [[[0; 4]; WIDE as usize]; TALL as usize];
    for (y, row) in dots.iter_mut().enumerate() {
        for (x, color) in row.iter_mut().enumerate() {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            *color = pixel(style, p, &step, right);
        }
    }

    // A one-point border keeps the lighter faces separate from the mountains.
    let mut bytes = vec![0u8; w * h * 4];
    for y in 0..TALL as usize { for x in 0..WIDE as usize {
        let mut color = dots[y][x];
        if color[3] == 0 {
            if x == 0 || y == 0 || x + 1 == WIDE as usize || y + 1 == TALL as usize { continue; }
            if [dots[y][x - 1], dots[y][x + 1], dots[y - 1][x], dots[y + 1][x]].iter().all(|c| c[3] < 255) { continue; }
            color = [23, 18, 16, if dark { 180 } else { 155 }];
        }
        for py in y * dot..(y + 1) * dot { for px in x * dot..(x + 1) * dot {
            let start = (py * w + px) * 4;
            bytes[start..start + 4].copy_from_slice(&color);
        } }
    } }
    let picture = image::RgbaImage::from_raw(w as u32, h as u32, bytes).unwrap_or_else(|| image::RgbaImage::new(1, 1));
    Arc::new(RenderImage::new(vec![image::Frame::new(picture)]))
}

#[cfg(test)]
mod tests {
    use super::{BLINK, Client, Kind, Pet, Pose, STEPS, Shape, Style, TALL, WIDE, draw, rest, single, touches};
    fn posture(shape: Shape, frame: usize, right: bool, up: bool) -> Pose { Pose { shape, frame, right, up, blink: false } }

    #[test]
    fn one_family_keeps_its_pet_and_mixed_comparisons_get_the_cat() {
        use Client::{Claude, Codex};
        assert_eq!(single([].into_iter()), Pet::Roaming(Kind::Cat));
        assert_eq!(single([Claude].into_iter()), Pet::Clawd);
        assert_eq!(single([Codex, Codex].into_iter()), Pet::Codex);
        assert_eq!(single([Claude, Codex].into_iter()), Pet::Roaming(Kind::Cat));
        assert_eq!(single([Client::Antigravity].into_iter()), Pet::Roaming(Kind::Antigravity));
    }

    #[test]
    fn palettes_survive_both_themes_and_directions() {
        for (kind, swatches) in [
            (Kind::Antigravity, &[0xfc413d, 0xffe432, 0x00b95c, 0x3186ff][..]),
            (Kind::Opencode, &[0x1f1f1f, 0xeeeeee][..]),
            (Kind::Grok, &[0x000000, 0x0055ff][..]),
            (Kind::Cursor, &[0xf7f7f4, 0xf54e00][..]),
            (Kind::Devin, &[0xffffff, 0x3080ff][..]),
        ] {
            for dark in [true, false] { for right in [true, false] {
                let frame = draw(Style::new(kind, [255; 3], dark, 2.0), posture(Shape::Sit, 0, right, false));
                let bytes = frame.as_bytes(0).unwrap();
                for &rgb in swatches {
                    let pixel = (0xff000000u32 | rgb).to_le_bytes();
                    assert!(bytes.chunks_exact(4).any(|p| p == pixel), "{kind:?} {rgb:06x}");
                }
            } }
        }
    }

    #[test]
    fn clicks_follow_the_visible_pose_at_each_scale() {
        for scale in [1.0, 2.0, 3.0] {
            let pose = draw(Style::new(Kind::Cat, [255; 3], true, scale), posture(Shape::Sit, 0, true, false));
            assert!(touches(&pose, 40.0, 14.0));
            assert!(!touches(&pose, 40.0, -18.0));
            assert!(!touches(&pose, 60.0, 14.0));
            assert!(!touches(&pose, -12.0, 30.0));
        }
    }

    #[test]
    fn every_posture_fits_and_stands_on_the_ground() {
        let (w, h) = (WIDE as usize, TALL as usize);
        let mut faces = std::collections::HashSet::new();
        for kind in [Kind::Cat, Kind::Antigravity, Kind::Opencode, Kind::Grok, Kind::Cursor, Kind::Devin] {
            let mut all: Vec<(Shape, usize, bool)> = (0..STEPS).map(|n| (Shape::Walk, n, false)).chain((0..=BLINK).map(|n| (Shape::Sit, n, false))).collect();
            // What only the cat does.
            if kind == Kind::Cat { all.extend([(Shape::Sit, 0, true), (Shape::Crouch, 0, false), (Shape::Groom, 0, false), (Shape::Groom, 1, false)]); }
            for (shape, pose, up) in all {
                for right in [true, false] {
                    let frame = draw(Style::new(kind, [255; 3], true, 1.0), posture(shape, pose, right, up));
                    let bytes = frame.as_bytes(0).unwrap();
                    let on = |x, y| bytes[(y * w + x) * 4 + 3] > 0;
                    assert!((0..h).all(|y| !on(0, y) && !on(w - 1, y)) && (0..w).all(|x| !on(x, 0)), "{kind:?} {shape:?} {pose}");
                    assert!((0..w).any(|x| on(x, h - 3)), "{kind:?} {shape:?} {pose}");
                    if kind == Kind::Cat && right {
                        let left = draw(Style::new(kind, [255; 3], true, 1.0), posture(shape, pose, false, up));
                        let left = left.as_bytes(0).unwrap();
                        assert!((0..h).all(|y| (0..w).all(|x| on(x, y) == (left[(y * w + w - 1 - x) * 4 + 3] > 0))));
                    }
                    if shape == Shape::Sit && pose == 0 && !up && right { assert!(faces.insert(bytes.to_vec()), "{kind:?}"); }
                }
            }
        }
        assert!((0..400).map(|n| rest(n as f32 * 0.1)).all(|p| p <= BLINK));
    }
}
