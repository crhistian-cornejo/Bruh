//! His tile in the Dock, drawn from a pose: the ground of the system, his body with the ears at their height, and on it the eyes and
//! the mouth, which are lines and not pictures so that one shape can turn into another.
use super::pose::{BAR, DROP, EARS, EYES, GAZE, LIFT, MOUTH, OPEN, Pose, SHARE, SQUASH, TILT, WIDE, X, Y, ZEDS};
use resvg::tiny_skia::{BlendMode, Color, FillRule, FilterQuality, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};
use std::{borrow::Cow, sync::LazyLock};

pub const SIDE: usize = 256;
/// From his drawing, of 1024 to a side, to the tile.
const SCALE: f32 = SIDE as f32 / 1024.0;
/// The square of the pictures of his body that has something in it: the rest is not worth going through sixty times a second.
const CORNER: (i32, i32) = (44, 60);
const BODY: u32 = 168;
/// The shadow of the face is drawn this much smaller: it is blurred anyway.
const SMALL: u32 = 4;

macro_rules! piece { ($name:literal) => { Pixmap::decode_png(include_bytes!(concat!("../../assets/dock/", $name, ".png"))).unwrap_or_else(|_| blank(SIDE as u32)) } }
static GROUNDS: LazyLock<[Pixmap; 2]> = LazyLock::new(|| [piece!("claro"), piece!("oscuro")]);
/// From the ears up to asleep.
static BODIES: LazyLock<[Pixmap; 13]> = LazyLock::new(|| [
    piece!("cuerpo-0"), piece!("cuerpo-1"), piece!("cuerpo-2"), piece!("cuerpo-3"), piece!("cuerpo-4"), piece!("cuerpo-5"), piece!("cuerpo-6"),
    piece!("cuerpo-7"), piece!("cuerpo-8"), piece!("cuerpo-9"), piece!("cuerpo-10"), piece!("cuerpo-11"), piece!("cuerpo-12"),
].map(|whole| {
    let mut cut = blank(BODY);
    cut.draw_pixmap(-CORNER.0, -CORNER.1, whole.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    cut
}));

fn blank(side: u32) -> Pixmap { Pixmap::new(side, side).expect("a size above zero") }
fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn ink(color: Color) -> Paint<'static> { let mut p = Paint { anti_alias: true, ..Paint::default() }; p.set_color(color); p }

/// His body with the ears at a height, between the two pictures closest to it.
fn body(ears: f32) -> Cow<'static, Pixmap> {
    let at = ears.clamp(0.0, 1.0) * (BODIES.len() - 1) as f32;
    let (n, part) = (at as usize, (at.fract() * 256.0) as i32);
    if part == 0 { return Cow::Borrowed(&BODIES[n]); }
    let mut out = BODIES[n].clone();
    for (to, b) in out.data_mut().iter_mut().zip(BODIES[n + 1].data()) { *to = (*to as i32 + ((*b as i32 - *to as i32) * part >> 8)) as u8 }
    Cow::Owned(out)
}

/// A shape of the face and the thickness of its line; one that is filled has its line too, which rounds its corners.
struct Shape { path: Path, thick: f32, filled: bool, place: Transform }
/// An open eye is a standing capsule. It closes by getting shorter and wider, and only bends once it is a line: a thick one bent is a heart.
fn eye(eye: &[f32], place: Transform) -> Option<Shape> {
    let open = eye[OPEN].clamp(0.0, 1.1);
    let shut = (1.0 - open).max(0.0);
    let (wide, tall) = (mix(86.0, eye[WIDE], shut.powi(3)), mix(36.0, 152.0, open));
    let (thick, bend) = (wide.min(tall), eye[LIFT] * shut.powi(5));
    let mut path = PathBuilder::new();
    if tall > wide { let end = (tall - wide) / 2.0; path.move_to(0.0, -end); path.line_to(0.0, end) }
    else { let end = ((wide - tall) / 2.0).max(0.01); path.move_to(-end, 0.0); path.quad_to(0.0, -bend, end, 0.0) }
    Some(Shape { path: path.finish()?, thick, filled: false, place: place.pre_translate(0.0, eye[DROP] * shut) })
}
fn mouth(m: &[f32], place: Transform) -> Option<Shape> {
    let &[size, y, wide, top, low, thick, round] = m else { return None };
    if size < 0.02 { return None; }
    let (end, pull) = (wide / 2.0, mix(wide / 6.0, wide / 2.0, round));
    let mut path = PathBuilder::new();
    path.move_to(-end, 0.0);
    path.quad_to(0.0, top * 2.0, end, 0.0);
    path.cubic_to(pull, low / 0.75, -pull, low / 0.75, -end, 0.0);
    path.close();
    Some(Shape { path: path.finish()?, thick, filled: true, place: place.pre_translate(0.0, y).pre_scale(size, size) })
}
fn draw(shapes: &[Shape], on: &mut Pixmap, color: Color, whole: Transform) {
    let paint = ink(color);
    for s in shapes {
        let place = whole.pre_concat(s.place);
        if s.filled { on.fill_path(&s.path, &paint, FillRule::Winding, place, None) }
        on.stroke_path(&s.path, &paint, &Stroke { width: s.thick, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }, place, None);
    }
}
/// Three averages of three, one after another, are as good as a blur.
fn blur(p: &mut Pixmap) {
    let side = p.width() as usize;
    for (step, line) in [(4, side * 4), (side * 4, 4)] {
        for _ in 0..3 {
            let from = p.data().to_vec();
            let to = p.data_mut();
            for a in 0..side { for b in 0..side { for c in 0..4 {
                let at = a * line + b * step + c;
                let before = if b > 0 { from[at - step] } else { 0 };
                let after = if b + 1 < side { from[at + step] } else { 0 };
                to[at] = ((before as u16 + from[at] as u16 + after as u16) / 3) as u8;
            } } }
        }
    }
}
fn capsule(on: &mut Pixmap, from: f32, to: f32, y: f32, thick: f32, color: Color) {
    let mut path = PathBuilder::new();
    path.move_to(from, y);
    path.line_to(to.max(from + 0.01), y);
    let Some(path) = path.finish() else { return };
    on.stroke_path(&path, &ink(color), &Stroke { width: thick, line_cap: LineCap::Round, ..Stroke::default() }, Transform::identity(), None);
}

/// The tile, RGBA with the colours already multiplied by their alpha.
pub fn paint(dark: bool, p: &Pose) -> Vec<u8> {
    let mut tile = GROUNDS[dark as usize].clone();
    let whole = Transform::from_scale(SCALE, SCALE);
    // He leans and squashes on his feet.
    let squash = p[SQUASH].clamp(-0.2, 0.2);
    let lean = Transform::from_translate(p[X], p[Y]).pre_concat(Transform::from_rotate_at(p[TILT], 512.0, 900.0))
        .pre_translate(512.0, 843.0).pre_scale(1.0 + squash * 0.7, 1.0 - squash).pre_translate(-512.0, -843.0);

    let mut him = blank(SIDE as u32);
    let sheet = PixmapPaint { quality: FilterQuality::Bicubic, ..PixmapPaint::default() };
    him.draw_pixmap(CORNER.0, CORNER.1, body(p[EARS]).as_ref().as_ref(), &sheet, whole.pre_concat(lean).pre_scale(1.0 / SCALE, 1.0 / SCALE), None);

    let ears = p[EARS].clamp(0.0, 1.0);
    let size = mix(0.9, 0.92, ears);
    let face = lean.pre_translate(mix(518.0, 512.0, ears), mix(588.0, 648.0, ears)).pre_scale(size, size).pre_concat(Transform::from_rotate(mix(-9.0, 0.0, ears)));
    // Looking aside, the eye that goes away is seen closer to the other.
    let (gaze, apart) = (p[GAZE], 100.0 - p[GAZE].abs() * 0.09);
    let shapes: Vec<Shape> = [eye(&p[EYES..EYES + 4], face.pre_translate(gaze - apart, 0.0)), eye(&p[EYES + 4..EYES + 8], face.pre_translate(gaze + apart, 0.0)), mouth(&p[MOUTH..MOUTH + 7], face.pre_translate(gaze * 0.6, 0.0))].into_iter().flatten().collect();

    let mut shade = blank(SIDE as u32 / SMALL);
    draw(&shapes, &mut shade, Color::from_rgba8(0xa8, 0x12, 0x3f, 255), Transform::from_scale(SCALE / SMALL as f32, SCALE / SMALL as f32));
    blur(&mut shade);
    // Only on him, never on the ground.
    him.draw_pixmap(0, 0, shade.as_ref(), &PixmapPaint { opacity: 0.62, blend_mode: BlendMode::SourceAtop, quality: FilterQuality::Bilinear }, Transform::from_scale(SMALL as f32, SMALL as f32), None);
    draw(&shapes, &mut him, Color::WHITE, whole);
    tile.draw_pixmap(0, 0, him.as_ref(), &PixmapPaint::default(), Transform::identity(), None);

    for (n, (x, y, size)) in [(706.0, 262.0, 58.0), (788.0, 188.0, 42.0)].into_iter().enumerate() {
        let here = p[ZEDS + n];
        if here < 0.01 { continue; }
        let mut path = PathBuilder::new();
        path.move_to(0.0, 0.0);
        path.line_to(size, 0.0);
        path.line_to(0.0, size);
        path.line_to(size, size);
        let Some(path) = path.finish() else { continue };
        let k = mix(0.5, 1.0, here);
        let place = whole.pre_translate(x - (1.0 - here) * 46.0, y + (1.0 - here) * 70.0).pre_scale(k, k);
        tile.stroke_path(&path, &ink(Color::from_rgba(1.0, 1.0, 1.0, here.clamp(0.0, 1.0)).unwrap_or(Color::WHITE)), &Stroke { width: size * 0.3, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }, place, None);
    }
    if p[BAR] > 0.01 {
        // A capsule at his feet, and in it another as long as what is done.
        const HALF: f32 = 72.0;
        const THICK: f32 = 13.0;
        let (here, middle) = (p[BAR].clamp(0.0, 1.0), SIDE as f32 / 2.0);
        let (from, to, y) = (middle - HALF + THICK / 2.0, middle + HALF - THICK / 2.0, 212.0 + (1.0 - here) * 8.0);
        let shown = |alpha: f32, light: f32| Color::from_rgba(light, light, light, alpha * here).unwrap_or(Color::BLACK);
        capsule(&mut tile, from, to, y, THICK, shown(0.55, 0.0));
        capsule(&mut tile, from, mix(from, to, p[SHARE].clamp(0.0, 1.0)), y, THICK, shown(1.0, 1.0));
    }
    tile.take()
}

#[cfg(test)]
mod tests {
    use super::{super::pose::{Doing, Motion}, *};
    #[test]
    fn every_piece_is_there_and_the_bar_fills() {
        assert!(GROUNDS.iter().chain(BODIES.iter()).all(|p| p.data().iter().any(|b| *b > 0)));
        // Nothing of him is left out of the square: its edges are empty.
        let side = BODY as usize;
        for p in BODIES.iter() { for (n, c) in p.pixels().iter().enumerate() { if n < side || n >= side * (side - 1) || n % side == 0 || n % side == side - 1 { assert_eq!(c.alpha(), 0) } } }
        let white = |share| {
            let mut m = Motion::default();
            m.step(Doing::Works, 0.0, 0.0, true, Some(share));
            paint(true, &m.pose)[212 * SIDE * 4..213 * SIDE * 4].chunks(4).filter(|p| p[..3] == [255; 3]).count()
        };
        assert!(white(0.0) < white(0.5) && white(0.5) < white(1.0));
    }
}
