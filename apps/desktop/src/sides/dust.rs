//! The goodbye of an erased conversation, as `Disintegration.swift`: a picture of its question goes away from right to left as
//! drifting grains taken from that very picture, and then its room closes. GPUI cannot photograph what it draws, so the card is
//! drawn once more as SVG, off the thread of the window, while the question is still being asked.
use bruh_ui::{components::{Coat, Cut, Key}, theme::Look};
use crate::scenery::dither::bayer;
use gpui::{prelude::*, *};
use std::{cell::RefCell, rc::Rc, sync::Arc};

// The times, the closing of the room and the dice are the same as for the card of Appearance.
pub use crate::scenery::disintegrate::{REDUCED as CALM, SECONDS as LONG, collapse, hash};
const STEP: f64 = 2.8;

fn noise(x: f64, y: f64) -> f64 {
    let (xi, yi) = (x.floor() as i64, y.floor() as i64);
    let (xf, yf) = (x - xi as f64, y - yi as f64);
    let (ux, uy) = (xf * xf * (3.0 - 2.0 * xf), yf * yf * (3.0 - 2.0 * yf));
    let at = |dx, dy| hash(xi + dx, yi + dy, 0x51A7, 0);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * ux;
    top + ((at(0, 1) + (at(1, 1) - at(0, 1)) * ux) - top) * uy
}
/// The same conversation always falls apart in the same way: from the bytes of its identifier.
pub fn seed(id: &str) -> u64 {
    match uuid_bytes(id) {
        Some(u) => u64::from_le_bytes(u[..8].try_into().unwrap()) ^ u64::from_le_bytes(u[8..].try_into().unwrap()).wrapping_mul(0x9E37_79B9_7F4A_7C15),
        None => id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)),
    }
}
fn uuid_bytes(id: &str) -> Option<[u8; 16]> {
    let digits: Vec<u8> = id.chars().filter(|c| *c != '-').map(|c| c.to_digit(16).map(|d| d as u8)).collect::<Option<_>>()?;
    if digits.len() != 32 { return None; }
    Some(std::array::from_fn(|i| digits[i * 2] << 4 | digits[i * 2 + 1]))
}

/// A square of the card and when it leaves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub delay: f32 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grain { pub x: f32, pub y: f32, pub size: f32, pub r: f32, pub g: f32, pub b: f32, pub a: f32, pub delay: f32, pub life: f32, pub vx: f32, pub vy: f32, pub amp: f32, pub freq: f32, pub phase: f32, pub spin: f32, pub accent: bool }

/// The cells and the grains of a card `w` by `h` points, from its picture in premultiplied RGBA of `pw` by `ph` pixels.
pub fn build(pixels: &[u8], pw: usize, ph: usize, w: f32, h: f32, seed: u64) -> (Vec<Cell>, Vec<Grain>) {
    let (w, h) = (w as f64, h as f64);
    let (cols, rows) = (((w / STEP).ceil() as usize).max(1), ((h / STEP).ceil() as usize).max(1));
    let (mut cells, mut grains) = (Vec::with_capacity(cols * rows), Vec::with_capacity(cols * rows));
    let (ox, oy) = ((seed & 0xFFFF) as f64 * 0.013 + 3.7, ((seed >> 16) & 0xFFFF) as f64 * 0.017 + 1.9);
    let (sx, sy) = (pw as f64 / w.max(1.0), ph as f64 / h.max(1.0));
    for gy in 0..rows {
        for gx in 0..cols {
            let (x0, y0) = (gx as f64 * STEP, gy as f64 * STEP);
            let (cw, ch) = (STEP.min(w - x0), STEP.min(h - y0));
            let (cx, cy) = (x0 + cw * 0.5, y0 + ch * 0.5);
            let (u, v) = (cx / w, cy / h);
            // The wave goes from right to left, from the button that says «Borrar», broken by noise and by the dots of Bayer.
            let organic = (noise(gx as f64 * 0.14 + ox, gy as f64 * 0.18 + oy) * 0.68 + noise(gx as f64 * 0.36 + ox * 2.1, gy as f64 * 0.36 + oy * 2.1) * 0.32) * 0.28;
            let delay = (((1.0 - u) * 0.56 + organic + bayer(gx, gy) as f64 * 0.14) * 0.52).clamp(0.0, 0.52) as f32;
            cells.push(Cell { x: x0 as f32, y: y0 as f32, w: cw as f32, h: ch as f32, delay });
            if pw == 0 || ph == 0 { continue; }
            let px0 = ((x0 * sx).floor() as usize).min(pw - 1);
            let px1 = (((x0 + cw) * sx).ceil() as usize).saturating_sub(1).clamp(px0, pw - 1);
            let py0 = ((y0 * sy).floor() as usize).min(ph - 1);
            let py1 = (((y0 + ch) * sy).ceil() as usize).saturating_sub(1).clamp(py0, ph - 1);
            let (mut sum, mut count, mut peak) = ([0.0f64; 4], 0.0, [0.0f64; 4]);
            for py in py0..=py1 {
                for px in px0..=px1 {
                    let i = (py * pw + px) * 4;
                    let p: [f64; 4] = std::array::from_fn(|k| pixels[i + k] as f64 / 255.0);
                    for k in 0..4 { sum[k] += p[k]; }
                    count += 1.0;
                    if p[3] > peak[3] { peak = p; }
                }
            }
            let mean: [f64; 4] = std::array::from_fn(|k| sum[k] / count);
            if peak[3] <= 0.014 { continue; }
            // Thin strokes of letters cover part of a cell: toward the strongest sample, so they become vivid dust.
            let thin = peak[3] > mean[3] * 1.35 && peak[3] > 0.25;
            let p: [f64; 4] = std::array::from_fn(|k| if thin { mean[k] * 0.35 + peak[k] * 0.65 } else { mean[k] });
            let part = |k: usize| if p[3] > 0.001 { (p[k] / p[3]).min(1.0) as f32 } else { 0.0 };
            let (r, g, b) = (part(0), part(1), part(2));
            let roll = |salt| hash(gx as i64, gy as i64, seed, salt);
            // The ground of the card stays airy; the words and the buttons, dense.
            let subtle = p[3] < 0.16;
            if subtle && roll(0) > 0.60 { continue; }
            grains.push(Grain {
                x: cx as f32, y: cy as f32, size: (if subtle { 1.6 + roll(7) * 1.5 } else { 1.9 + roll(7) * 1.8 }) as f32,
                r, g, b, a: (if subtle { (p[3] * 2.3 + 0.07).min(0.32) } else { p[3].min(1.0) }) as f32, delay,
                life: (0.36 + roll(1) * 0.16) as f32, vx: (14.0 + roll(2) * 36.0 + (1.0 - u) * 10.0) as f32, vy: (-7.0 - roll(3) * 22.0 + (v - 0.5) * 16.0) as f32,
                amp: (2.5 + roll(4) * 6.0) as f32, freq: (4.0 + roll(5) * 4.5) as f32, phase: (roll(6) * std::f64::consts::TAU) as f32, spin: ((roll(8) - 0.5) * 2.8) as f32,
                accent: r > 0.62 && g < 0.38 && b < 0.38,
            });
        }
    }
    (cells, grains)
}

/// A card ready to fall apart.
pub struct Dust { pub image: Arc<RenderImage>, pub w: f32, pub h: f32, cells: Vec<Cell>, grains: Vec<Grain> }

/// What the question looks like: what is needed to draw it again, with the widths of its words as the window measured them.
#[derive(Clone)]
pub struct Card { pub w: f32, pub h: f32, pub slim: bool, pub look: Look, pub ask: f32, pub keep: f32, pub erase: f32 }
pub const ASK: &str = mark!("¿Borrar conversación?");
pub const ASK_SLIM: &str = mark!("¿Borrar esta conversación?");

fn paint_of(c: Hsla) -> (String, f32) {
    let c: Rgba = c.into();
    (format!("#{:02x}{:02x}{:02x}", (c.r * 255.0).round() as u8, (c.g * 255.0).round() as u8, (c.b * 255.0).round() as u8), c.a)
}
impl Card {
    pub fn svg(&self) -> String {
        let (w, h, l, cut) = (self.w, self.h, &self.look, Cut::SMALL);
        let coat = Coat::of(l);
        let text = |x: f32, mid: f32, size: f32, wide: f32, color: Hsla, words: &str| { let (color, alpha) = paint_of(color);
            format!(r#"<text x="{x}" y="{}" font-family="Helvetica Neue, Segoe UI, Arial, PingFang SC, Microsoft YaHei" font-size="{size}" font-weight="600" fill="{color}" fill-opacity="{alpha}" textLength="{wide}" lengthAdjust="spacingAndGlyphs">{words}</text>"#, mid + size * 0.36) };
        let plate = |x: f32, y: f32, wide: f32, high: f32, round: f32, color: Hsla| { let (color, alpha) = paint_of(color); format!(r#"<rect x="{x}" y="{y}" width="{wide}" height="{high}" rx="{round}" fill="{color}" fill-opacity="{alpha}"/>"#) };
        let mut all = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"#);
        let ((frame, alpha), (line, thin)) = (paint_of(coat.frame), paint_of(coat.line));
        for shape in cut.outlines(w, h) {
            let points = shape.iter().map(|(x, y)| format!("{x:.2},{y:.2}")).collect::<Vec<_>>().join(" ");
            all += &format!(r#"<polygon points="{points}" fill="{frame}" fill-opacity="{alpha}" stroke="{line}" stroke-opacity="{thin}"/>"#);
        }
        let sunk = h - cut.foot - cut.rim;
        all += &plate(cut.rim, cut.rim, w - 2.0 * cut.rim, sunk, cut.round - cut.rim, coat.sunk);
        all += &text(cut.air, cut.rim + sunk / 2.0, 12.0, self.ask, l.ink, bruh_lang::tr(if self.slim { ASK_SLIM } else { ASK }));
        // The bin of its sign, as a few lines.
        let (red, alpha) = paint_of(l.bad);
        let (x, y) = (cut.air + cut.sign / 2.0, h - cut.tall() / 2.0);
        all += &format!(r#"<path d="M{} {}h11M{} {}v-2h4v2M{} {}v8.5h7.6v-8.5" fill="none" stroke="{red}" stroke-opacity="{alpha}" stroke-width="1.2" stroke-linejoin="round"/>"#, x - 5.5, y - 3.5, x - 2.0, y - 3.5, x - 3.8, y - 3.5);
        let (pad, top, mid) = (cut.key * 0.43, h - (cut.foot + cut.key) / 2.0, h - cut.foot / 2.0);
        let erase_at = w - cut.rim - 4.0 - (self.erase + 2.0 * pad);
        let keep_at = erase_at - 5.0 - (self.keep + 2.0 * pad);
        for (at, kind, wide, words) in [(keep_at, Key::Keep, self.keep, t!("Cancelar")), (erase_at, Key::Loses, self.erase, t!("Borrar"))] {
            let (ground, ink) = kind.paint(l);
            all += &plate(at, top, wide + 2.0 * pad, cut.key, cut.key * 0.29, ground);
            all += &text(at + pad, mid, 11.5, wide, ink, words);
        }
        all + "</svg>"
    }
    /// Draws it and takes it apart. Slow the first time, while the fonts are read: never on the thread of the window.
    pub fn dust(&self, renderer: &SvgRenderer, seed: u64) -> Option<Dust> {
        // At one, the renderer already draws two pixels for each point, as a Retina screen.
        let image = renderer.render_single_frame(self.svg().as_bytes(), 1.0).ok()?;
        let size = image.size(0);
        let (pw, ph) = (size.width.0 as usize, size.height.0 as usize);
        let mut pixels = image.as_bytes(0)?.to_vec();
        for p in pixels.chunks_exact_mut(4) {
            let a = p[3] as u32;
            let (b, g, r) = (p[0] as u32, p[1] as u32, p[2] as u32);
            (p[0], p[1], p[2]) = (((r * a + 127) / 255) as u8, ((g * a + 127) / 255) as u8, ((b * a + 127) / 255) as u8);
        }
        let (cells, grains) = build(&pixels, pw, ph, self.w, self.h, seed);
        Some(Dust { image, w: self.w, h: self.h, cells, grains })
    }
}

/// The card at `progress` of its way, with its corner at `origin`.
pub fn paint(window: &mut Window, origin: Point<Pixels>, progress: f32, dust: &Dust) {
    let at = |x: f32, y: f32, w: f32, h: f32| Bounds::new(origin + point(px(x), px(y)), size(px(w), px(h)));
    // What has not left yet: the picture, seen only through the cells still there, those of a line joined in runs.
    if progress < 0.56 {
        let whole = at(0.0, 0.0, dust.w, dust.h);
        let show = |window: &mut Window, (x, y, w, h): (f32, f32, f32, f32)| window.with_content_mask(Some(ContentMask { bounds: at(x, y, w, h), ..Default::default() }), |window| {
            let _ = window.paint_image(whole, whole, Corners::default(), dust.image.clone(), 0, false);
        });
        let mut run: Option<(f32, f32, f32, f32)> = None;
        for cell in &dust.cells {
            let stays = cell.delay > progress;
            match &mut run {
                Some(r) if stays && r.1 == cell.y && (r.0 + r.2 - cell.x).abs() < 0.01 => r.2 += cell.w,
                _ => { if let Some(r) = run.take() { show(window, r); } if stays { run = Some((cell.x, cell.y, cell.w, cell.h)); } }
            }
        }
        if let Some(r) = run { show(window, r); }
    }
    for p in &dust.grains {
        let local = progress - p.delay;
        if local < 0.0 || local >= p.life { continue; }
        let age = local / p.life;
        let ease = 1.0 - (1.0 - age).powf(2.2);
        let x = p.x + p.vx * ease + (age * p.freq + p.phase).sin() * p.amp * age;
        let y = p.y + p.vy * ease - 10.0 * age * age + (age * p.freq * 0.7 + p.phase).cos() * (p.amp * 0.45) * age;
        let pop = if age < 0.12 { 1.0 + age / 0.12 * 0.12 } else { 1.12 - (age - 0.12) / 0.88 * 0.86 };
        let side = p.size * pop.max(0.22);
        let fade = if age < 0.22 { 1.0 } else { (1.0 - (age - 0.22) / 0.78).max(0.0).powf(1.45) };
        let alpha = p.a * fade;
        if alpha <= 0.008 { continue; }
        // A short flash as it comes off, warmer on the red of the button.
        let spark = if age < 0.18 { (1.0 - age / 0.18) * if p.accent { 0.34 } else { 0.18 } } else { 0.0 };
        let color = Rgba { r: (p.r + (1.0 - p.r) * spark).min(1.0), g: (p.g + (1.0 - p.g) * spark * if p.accent { 0.45 } else { 1.0 }).min(1.0), b: (p.b + (1.0 - p.b) * spark * if p.accent { 0.35 } else { 1.0 }).min(1.0), a: alpha };
        let middle = origin + point(px(x), px(y));
        if side >= 2.2 {
            // Turned as it flies. Small as it is, its rounded corners would not be seen.
            let (sin, cos) = (p.spin * age).sin_cos();
            let h = side / 2.0;
            let corner = |dx: f32, dy: f32| middle + point(px(dx * cos - dy * sin), px(dx * sin + dy * cos));
            let mut path = PathBuilder::fill();
            path.move_to(corner(-h, -h));
            for (dx, dy) in [(h, -h), (h, h), (-h, h)] { path.line_to(corner(dx, dy)); }
            path.close();
            if let Ok(path) = path.build() { window.paint_path(path, color); }
        } else {
            window.paint_quad(fill(Bounds::new(middle - point(px(side / 2.0), px(side / 2.0)), size(px(side), px(side))), color));
        }
    }
}

/// The grains of one list, told by each leaving row and drawn over all of them, so that they drift over their neighbours.
pub type Ash = Rc<RefCell<Vec<(Point<Pixels>, Arc<Dust>, f32)>>>;
/// The room of an erased row, closing.
pub fn slot(ash: &Ash, dust: Arc<Dust>, progress: f32, room: f32) -> AnyElement {
    let ash = ash.clone();
    div().w_full().flex_none().h(px(room * (1.0 - collapse(progress))))
        .child(canvas(move |b, _, _| ash.borrow_mut().push((b.origin, dust, progress)), |_, _, _, _| {}).size_full()).into_any_element()
}
/// The last child of the list: what its rows told it.
pub fn layer(ash: &Ash) -> impl IntoElement {
    let ash = ash.clone();
    canvas(|_, _, _| {}, move |_, _, window, _| for (at, dust, progress) in ash.borrow_mut().drain(..) { paint(window, at, progress, &dust) }).absolute().size_0()
}
