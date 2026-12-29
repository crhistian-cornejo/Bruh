//! Articulated poses from the supplied artwork. Both sources have four pixels per point.
//! Keep that resolution in the cache, including on a low-density display.
use super::{cat::{Pose, Shape}, pet::{STEPS, TALL, WIDE}};
use gpui::RenderImage;
use image::{GenericImageView, RgbaImage, imageops};
use resvg::{tiny_skia, usvg};
use std::{f32::consts::TAU, sync::{Arc, LazyLock}};

pub(super) const STRIDE: f32 = 12.0;
static CLAWD: LazyLock<RgbaImage> = LazyLock::new(|| {
    let svg = usvg::Tree::from_data(include_bytes!("../../assets/mascots/clawd.svg"), &usvg::Options::default()).expect("bundled Clawd SVG");
    let mut pixmap = tiny_skia::Pixmap::new(204, 120).unwrap();
    resvg::render(&svg, tiny_skia::Transform::identity(), &mut pixmap.as_mut());
    RgbaImage::from_raw(204, 120, pixmap.take()).unwrap()
});
static CODEX: LazyLock<RgbaImage> = LazyLock::new(|| {
    image::load_from_memory(include_bytes!("../../assets/mascots/codex.png")).expect("bundled Codex PNG").into_rgba8()
});

#[derive(Default)]
struct Motion { reach: i32, lift: i32, bob: i32, look: i32, raise: i32, tuck: i32 }

impl Motion {
    fn new(pose: Pose) -> Self {
        let dir = if pose.right { 1 } else { -1 };
        let n = pose.frame as i32;
        match pose.shape {
            // Its eyes go to the pointer.
            Shape::Look => Self { look: dir * 6, ..Self::default() },
            Shape::Sit | Shape::Crouch | Shape::Groom => Self { raise: if pose.blink { 0 } else { n * 2 }, ..Self::default() },
            Shape::Hop => Self { raise: n * 8, tuck: n * 4, ..Self::default() },
            Shape::Walk => {
                // Half a stride on the ground. The other foot passes it in the air.
                let phase = n as f32 / STEPS as f32;
                let wave = (phase * TAU).sin();
                let reach = STRIDE * 4.0 * (0.25 - (phase - 0.5).abs());
                Self { reach: dir * reach.round() as i32, lift: (wave * 10.0).round() as i32,
                    bob: (wave.abs() * 4.0).round() as i32, look: dir * 4, ..Self::default() }
            }
        }
    }
}

struct Sprite {
    source: &'static RgbaImage,
    canvas: RgbaImage,
    x: i32,
    y: i32,
}

impl Sprite {
    fn new(source: &'static RgbaImage, x: i32, y: i32) -> Self {
        Self { source, canvas: RgbaImage::new(WIDE as u32 * 4, TALL as u32 * 4), x, y }
    }

    // Offsets are relative to the part's original location, so zero is always the exact resting pose.
    fn part(&mut self, [x, y, w, h]: [u32; 4], dx: i32, dy: i32) {
        let patch = self.source.view(x, y, w, h);
        imageops::overlay(&mut self.canvas, &*patch, (self.x + x as i32 + dx).into(), (self.y + y as i32 + dy).into());
    }

    fn finish(mut self) -> Arc<RenderImage> {
        for pixel in self.canvas.pixels_mut() { pixel.0.swap(0, 2); }
        Arc::new(RenderImage::new(vec![image::Frame::new(self.canvas)]))
    }
}

pub(super) fn clawd(pose: Pose) -> Arc<RenderImage> {
    let m = Motion::new(pose);
    let mut s = Sprite::new(&CLAWD, 28, 76);
    for side in [-1, 1] {
        let base = if side < 0 { 24 } else { 144 };
        let up = (side * m.lift).max(0) + m.tuck;
        // Keep each pair attached at the hip, shifting the lower rows into the step.
        for leg in [base, base + 24] {
            for row in 0..24 + m.bob - up {
                let shift = side * (m.reach + m.tuck) * (row / 4 + 1) / 6;
                s.part([leg, 96, 12, 1], shift, row - m.bob);
            }
        }
        let arm = if side < 0 { 0 } else { 180 };
        s.part([arm, 48, 24, 24], 0, side * m.reach / 2 - m.bob - m.raise);
    }
    s.part([24, 0, 156, 96], 0, -m.bob);
    if pose.blink || m.look != 0 {
        for x in [48, 144] {
            // Blank the eye with its neighbouring fill, then place the original pupil.
            s.part([x - 12, 24, 12, 24], 12, -m.bob);
            let h = if pose.blink { 6 } else { 24 };
            s.part([x, 24, 12, h], m.look, 24 - h as i32 - m.bob);
        }
    }
    s.finish()
}

pub(super) fn codex(pose: Pose) -> Arc<RenderImage> {
    let m = Motion::new(pose);
    // The transparent top and bottom gutters of the PNG extend beyond the canvas.
    let mut s = Sprite::new(&CODEX, 36, -6);
    for side in [-1, 1] {
        let (foot, arm) = if side < 0 { (64, 40) } else { (96, 126) };
        let up = (side * m.lift).max(0) + m.tuck;
        let dx = side * (m.reach + m.tuck / 2);
        for row in up..m.bob { s.part([foot, 181, 32, 1], dx, -row - 1); }
        s.part([foot, 181, 32, 20], dx, -up);
        s.part([arm, 145, 26, 36], 0, side * m.reach / 2 - m.raise - m.bob);
    }
    s.part([66, 145, 60, 36], 0, -m.bob);
    s.part([0, 0, 192, 145], 0, -m.bob);
    if pose.blink || m.look != 0 {
        // Keep the terminal readable in either direction. Its two glyphs close to cursor strokes.
        for y in 88..116 { s.part([72, 86, 54, 1], 0, y - 86 - m.bob); }
        if pose.blink {
            for dx in [-28, 0] { s.part([106, 107, 18, 5], dx + m.look, -2 - m.bob); }
        } else {
            s.part([72, 88, 54, 28], m.look, -m.bob);
        }
    }
    s.finish()
}

#[cfg(test)]
mod tests {
    use super::{CLAWD, CODEX, Pose, Shape, Sprite, clawd, codex};
    use crate::landscape::{cat::Walker, pet::{Pet, STEPS, touches}};

    const REST: Pose = Pose { shape: Shape::Sit, frame: 0, right: true, up: false, blink: false };

    #[test]
    fn at_rest_every_visible_pixel_matches_the_original() {
        for (mut original, rendered) in [(Sprite::new(&CLAWD, 28, 76), clawd(REST)), (Sprite::new(&CODEX, 36, -6), codex(REST))] {
            let (w, h) = original.source.dimensions();
            original.part([0, 0, w, h], 0, 0);
            assert!(original.finish().as_bytes(0) == rendered.as_bytes(0));
            assert!(touches(&rendered, 33.0, 30.0));
            assert!(!touches(&rendered, 2.0, 2.0));
        }
    }

    #[test]
    fn both_companions_blink_walk_and_react_to_a_tap() {
        for pet in [Pet::Clawd, Pet::Codex] {
            let draw = if pet == Pet::Clawd { clawd } else { codex };
            let mut w = Walker::new();
            w.step(0.0, 0.0, 300.0, None);
            let still = draw(w.pose(2.0, pet));
            let blink = draw(w.pose(3.4, pet));
            assert!(still.as_bytes(0) != blink.as_bytes(0));
            w.call(w.x + 33.0, true);
            w.step(0.35, 0.0, 300.0, None);
            assert!(w.lift() > 15.0 && draw(w.pose(2.0, pet)).as_bytes(0) != still.as_bytes(0));
            for right in [true, false] {
                for frame in 0..STEPS {
                    let pose = Pose { shape: Shape::Walk, frame, right, up: false, blink: false };
                    let image = draw(pose);
                    let bytes = image.as_bytes(0).unwrap();
                    assert!(bytes != still.as_bytes(0).unwrap());
                    assert!(bytes.chunks_exact(264 * 4).nth(192).unwrap().chunks_exact(4).any(|p| p[3] > 0));
                }
            }
        }
    }
}
