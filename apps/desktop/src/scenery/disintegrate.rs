//! A card that breaks into dust, from Disintegration.swift: a wave crosses it from right to left, the cells it takes become grains
//! that drift up, and its place in the list closes. GPUI cannot photograph what it draws, so the card is described (`Scrap`) and
//! drawn here; the grains take their colours from that description.
#![allow(dead_code)]
use super::dither::bayer;
use gpui::{prelude::*, *};
use std::{rc::Rc, time::Instant};

pub const SECONDS: f32 = 0.72;
pub const REDUCED: f32 = 0.20;
/// Room around the card, so that the dust is not cut.
const PAD: (f32, f32, f32) = (52.0, 34.0, 20.0);
const STEP: f32 = 2.8;

/// How much of its slot has closed: it starts once the card is gone.
pub fn collapse(progress: f32) -> f32 {
    if progress <= 0.56 { return 0.0; }
    let s = ((progress - 0.56) / 0.40).clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

/// What the card holds, in points from its top left.
#[derive(Clone)]
pub enum Part {
    Fill { x: f32, y: f32, width: f32, height: f32, radius: f32, colour: Hsla },
    Words { x: f32, y: f32, size: f32, weight: FontWeight, colour: Hsla, words: SharedString },
}
#[derive(Clone)]
pub struct Scrap { pub width: f32, pub height: f32, pub radius: f32, pub ground: Hsla, pub line: Option<Hsla>, pub parts: Vec<Part> }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grain { pub at: (f32, f32), pub size: f32, pub colour: [f32; 4], pub delay: f32, pub life: f32, pub v: (f32, f32), pub curl: (f32, f32, f32), pub accent: bool }

/// Where a grain is at `progress`, how big and how clear; nothing before it leaves or after it goes out.
pub fn fly(g: &Grain, progress: f32) -> Option<(f32, f32, f32, [f32; 4])> {
    let local = progress - g.delay;
    if local < 0.0 || local >= g.life { return None; }
    let age = local / g.life;
    let ease = 1.0 - (1.0 - age).powf(2.2);
    let (amp, freq, phase) = g.curl;
    let x = g.at.0 + g.v.0 * ease + (age * freq + phase).sin() * amp * age;
    let y = g.at.1 + g.v.1 * ease - 10.0 * age * age + (age * freq * 0.7 + phase).cos() * amp * 0.45 * age;
    let pop = if age < 0.12 { 1.0 + age / 0.12 * 0.12 } else { 1.12 - (age - 0.12) / 0.88 * 0.86 };
    let fade = if age < 0.22 { 1.0 } else { (1.0 - (age - 0.22) / 0.78).max(0.0).powf(1.45) };
    let alpha = g.colour[3] * fade;
    if alpha <= 0.008 { return None; }
    // A short flash as it comes off, warm for what is red.
    let spark = if age < 0.18 { (1.0 - age / 0.18) * if g.accent { 0.34 } else { 0.18 } } else { 0.0 };
    let [r, gr, b, _] = g.colour;
    let lift = |c: f32, k: f32| (c + (1.0 - c) * spark * k).min(1.0);
    Some((x, y, g.size * pop.max(0.22), [lift(r, 1.0), lift(gr, if g.accent { 0.45 } else { 1.0 }), lift(b, if g.accent { 0.35 } else { 1.0 }), alpha]))
}

pub fn hash(x: i64, y: i64, seed: u64, salt: u64) -> f64 {
    let mut k = seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    k ^= (x as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    k ^= (y as u64).wrapping_mul(0x94D0_49BB_1331_11EB);
    k ^= k >> 30; k = k.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    k ^= k >> 27; k = k.wrapping_mul(0x94D0_49BB_1331_11EB);
    k ^= k >> 31;
    (k & 0xFF_FFFF) as f64 / 0x100_0000 as f64
}
fn smooth_noise(x: f64, y: f64) -> f64 {
    let (xi, yi) = (x.floor(), y.floor());
    let (xf, yf) = (x - xi, y - yi);
    let (ux, uy) = (xf * xf * (3.0 - 2.0 * xf), yf * yf * (3.0 - 2.0 * yf));
    let at = |dx: i64, dy: i64| hash(xi as i64 + dx, yi as i64 + dy, 0x51A7, 0);
    let (a, b, c, d) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
    (a + (b - a) * ux) + ((c + (d - c) * ux) - (a + (b - a) * ux)) * uy
}

/// The grid of what is taken when, and the grains.
pub struct Dust { pub columns: usize, pub rows: usize, pub delays: Vec<f32>, pub grains: Vec<Grain> }

/// `pixels` are premultiplied RGBA, `wide` by `tall`, of a card of `size` points.
pub fn build(pixels: &[u8], wide: usize, tall: usize, size: (f32, f32), seed: u64) -> Dust {
    let columns = ((size.0 / STEP).ceil() as usize).max(1);
    let rows = ((size.1 / STEP).ceil() as usize).max(1);
    let (mut delays, mut grains) = (Vec::with_capacity(columns * rows), Vec::with_capacity(columns * rows));
    let (ox, oy) = ((seed & 0xFFFF) as f64 * 0.013 + 3.7, ((seed >> 16) & 0xFFFF) as f64 * 0.017 + 1.9);
    let (sx, sy) = (wide as f32 / size.0.max(1.0), tall as f32 / size.1.max(1.0));
    for gy in 0..rows {
        for gx in 0..columns {
            let (x0, y0) = (gx as f32 * STEP, gy as f32 * STEP);
            let (cw, ch) = (STEP.min(size.0 - x0), STEP.min(size.1 - y0));
            let (cx, cy) = (x0 + cw * 0.5, y0 + ch * 0.5);
            let (u, v) = ((cx / size.0) as f64, (cy / size.1) as f64);
            // From right to left, ragged by noise and the dots in order.
            let wave = (1.0 - u) * 0.56;
            let n1 = smooth_noise(gx as f64 * 0.14 + ox, gy as f64 * 0.18 + oy);
            let n2 = smooth_noise(gx as f64 * 0.36 + ox * 2.1, gy as f64 * 0.36 + oy * 2.1);
            let organic = (n1 * 0.68 + n2 * 0.32) * 0.28;
            let delay = ((wave + organic + bayer(gx, gy) as f64 * 0.14) * 0.52).clamp(0.0, 0.52) as f32;
            delays.push(delay);

            let px0 = ((x0 * sx).floor() as usize).min(wide - 1);
            let px1 = (((x0 + cw) * sx).ceil() as usize).saturating_sub(1).clamp(px0, wide - 1);
            let py0 = ((y0 * sy).floor() as usize).min(tall - 1);
            let py1 = (((y0 + ch) * sy).ceil() as usize).saturating_sub(1).clamp(py0, tall - 1);
            let (mut sum, mut peak, mut count) = ([0.0f64; 4], [0.0f64; 4], 0.0);
            for py in py0..=py1 {
                for column in px0..=px1 {
                    let i = (py * wide + column) * 4;
                    let c = [0, 1, 2, 3].map(|k| pixels[i + k] as f64 / 255.0);
                    for k in 0..4 { sum[k] += c[k]; }
                    count += 1.0;
                    if c[3] > peak[3] { peak = c; }
                }
            }
            let average = sum[3] / count;
            if peak[3] <= 0.014 { continue; }
            // Thin strokes cover part of a cell: towards the strongest, so that the letters become vivid dust.
            let strong = peak[3] > average * 1.35 && peak[3] > 0.25;
            let take = |k: usize| if strong { sum[k] / count * 0.35 + peak[k] * 0.65 } else { sum[k] / count };
            let alpha = take(3);
            let plain = |k: usize| if alpha > 0.001 { (take(k) / alpha).min(1.0) } else { 0.0 };
            let (r, g, b) = (plain(0), plain(1), plain(2));
            let h = |salt| hash(gx as i64, gy as i64, seed, salt);
            let subtle = alpha < 0.16;
            if subtle && h(0) > 0.60 { continue; }
            let shown = if subtle { (alpha * 2.3 + 0.07).min(0.32) } else { alpha.min(1.0) };
            grains.push(Grain {
                at: (cx, cy),
                size: if subtle { 1.6 + h(7) as f32 * 1.5 } else { 1.9 + h(7) as f32 * 1.8 },
                colour: [r as f32, g as f32, b as f32, shown as f32],
                delay,
                life: 0.36 + h(1) as f32 * 0.16,
                v: ((14.0 + h(2) * 36.0 + (1.0 - u) * 10.0) as f32, (-7.0 - h(3) * 22.0 + (v - 0.5) * 16.0) as f32),
                curl: (2.5 + h(4) as f32 * 6.0, 4.0 + h(5) as f32 * 4.5, h(6) as f32 * std::f32::consts::TAU),
                accent: r > 0.62 && g < 0.38 && b < 0.38,
            });
        }
    }
    Dust { columns, rows, delays, grains }
}

/// A rough picture of the card at twice its size: its ground and fills, and specks where its letters are.
pub fn sketch(scrap: &Scrap) -> (Vec<u8>, usize, usize) {
    const SCALE: f32 = 2.0;
    let (w, h) = (((scrap.width * SCALE) as usize).max(1), ((scrap.height * SCALE) as usize).max(1));
    let mut pixels = vec![0u8; w * h * 4];
    let mut put = |x0: f32, y0: f32, x1: f32, y1: f32, colour: Hsla, speck: bool| {
        let c: Rgba = colour.into();
        for y in ((y0 * SCALE).max(0.0) as usize)..((y1 * SCALE).max(0.0) as usize).min(h) {
            for x in ((x0 * SCALE).max(0.0) as usize)..((x1 * SCALE).max(0.0) as usize).min(w) {
                if speck && hash(x as i64 / 2, y as i64 / 2, 0x1E77, 0) < 0.55 { continue; }
                let at = &mut pixels[(y * w + x) * 4..][..4];
                let under = 1.0 - c.a;
                for (k, v) in [c.r, c.g, c.b].into_iter().enumerate() { at[k] = (v * c.a * 255.0 + at[k] as f32 * under).round() as u8; }
                at[3] = (c.a * 255.0 + at[3] as f32 * under).round() as u8;
            }
        }
    };
    put(0.0, 0.0, scrap.width, scrap.height, scrap.ground, false);
    if let Some(line) = scrap.line {
        for (x0, y0, x1, y1) in [(0.0, 0.0, scrap.width, 1.0), (0.0, scrap.height - 1.0, scrap.width, scrap.height), (0.0, 0.0, 1.0, scrap.height), (scrap.width - 1.0, 0.0, scrap.width, scrap.height)] { put(x0, y0, x1, y1, line, false); }
    }
    for part in &scrap.parts {
        match part {
            Part::Fill { x, y, width, height, colour, .. } => put(*x, *y, x + width, y + height, *colour, false),
            Part::Words { x, y, size, colour, words, .. } => {
                for (i, letter) in words.chars().enumerate() {
                    if letter.is_whitespace() { continue; }
                    let left = x + i as f32 * size * 0.52;
                    put(left, y + size * 0.28, left + size * 0.42, y + size * 1.02, *colour, true);
                }
            }
        }
    }
    (pixels, w, h)
}

pub fn disintegrate(id: impl Into<ElementId>, scrap: Scrap) -> Disintegration { Disintegration { id: id.into(), scrap, trailing: 0.0, held: None, gone: None } }

type Gone = Box<dyn FnOnce(&mut Window, &mut App)>;
#[derive(IntoElement)]
pub struct Disintegration { id: ElementId, scrap: Scrap, trailing: f32, held: Option<f32>, gone: Option<Gone> }
impl Disintegration {
    /// Space under the card that closes with it.
    pub fn trailing(mut self, space: f32) -> Self { self.trailing = space; self }
    /// Stays at this point, to be looked at.
    pub fn held(mut self, at: Option<f32>) -> Self { self.held = at; self }
    /// Called once, when nothing is left.
    pub fn on_gone(mut self, then: impl FnOnce(&mut Window, &mut App) + 'static) -> Self { self.gone = Some(Box::new(then)); self }
}

struct Going { start: Instant, dust: Rc<Dust>, told: bool }

impl RenderOnce for Disintegration {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scrap = self.scrap;
        let still = cx.reduce_motion();
        let going = window.use_keyed_state(self.id, cx, |_, _| {
            let (pixels, w, h) = sketch(&scrap);
            Going { start: Instant::now(), dust: Rc::new(build(&pixels, w, h, (scrap.width, scrap.height), 1)), told: false }
        });
        let (start, dust, told) = { let g = going.read(cx); (g.start, g.dust.clone(), g.told) };
        let progress = self.held.unwrap_or_else(|| (start.elapsed().as_secs_f32() / if still { REDUCED } else { SECONDS }).min(1.0));
        if self.held.is_none() {
            if progress < 1.0 { window.request_animation_frame(); } else if !told {
                going.update(cx, |g, _| g.told = true);
                if let Some(then) = self.gone { window.defer(cx, then); }
            }
        }
        let slot = ((scrap.height + self.trailing) * (1.0 - collapse(progress))).max(0.0);
        let (wide, tall) = (scrap.width + PAD.0 * 2.0, scrap.height + PAD.1 + PAD.2);
        let paint = canvas(|_, _, _| {}, move |b, _, window, cx| {
            let origin = b.origin + point(px(PAD.0), px(PAD.1));
            if still { draw_card(&scrap, origin, window, cx); return; }
            if progress < 0.56 {
                // What the wave has not reached: each row of cells in as few runs as it can.
                for row in 0..dust.rows {
                    let mut column = 0;
                    while column < dust.columns {
                        if dust.delays[row * dust.columns + column] <= progress { column += 1; continue; }
                        let from = column;
                        while column < dust.columns && dust.delays[row * dust.columns + column] > progress { column += 1; }
                        let (left, right) = (from as f32 * STEP, (column as f32 * STEP).min(scrap.width));
                        let run = Bounds::new(origin + point(px(left), px(row as f32 * STEP)), size(px((right - left).max(0.0)), px(STEP.min(scrap.height - row as f32 * STEP))));
                        window.with_content_mask(Some(ContentMask { bounds: run, ..Default::default() }), |window| draw_card(&scrap, origin, window, cx));
                    }
                }
            }
            for grain in &dust.grains {
                let Some((x, y, side, [r, g, bl, a])) = fly(grain, progress) else { continue };
                let at = Bounds::new(origin + point(px(x - side / 2.0), px(y - side / 2.0)), size(px(side), px(side)));
                let colour: Hsla = Rgba { r, g, b: bl, a }.into();
                window.paint_quad(fill(at, colour).corner_radii(px(if side >= 2.2 { side * 0.24 } else { 0.0 })));
            }
        }).absolute().left(px(-PAD.0)).top(px(-PAD.1)).w(px(wide)).h(px(tall));
        // With less motion it only fades.
        div().w(px(wide - PAD.0 * 2.0)).h(px(slot)).flex_none().relative().when(still, |d| d.opacity(1.0 - progress)).child(paint)
    }
}

fn draw_card(scrap: &Scrap, origin: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let whole = Bounds::new(origin, size(px(scrap.width), px(scrap.height)));
    window.paint_quad(fill(whole, scrap.ground).corner_radii(px(scrap.radius)));
    if let Some(line) = scrap.line { window.paint_quad(outline(whole, line, BorderStyle::Solid).corner_radii(px(scrap.radius))); }
    let font = window.text_style().font();
    for part in &scrap.parts {
        match part {
            Part::Fill { x, y, width, height, radius, colour } => window.paint_quad(fill(Bounds::new(origin + point(px(*x), px(*y)), size(px(*width), px(*height))), *colour).corner_radii(px(*radius))),
            Part::Words { x, y, size, weight, colour, words } => {
                let run = TextRun { len: words.len(), font: Font { weight: *weight, ..font.clone() }, color: *colour, background_color: None, underline: None, strikethrough: None };
                let line = window.text_system().shape_line(words.clone(), px(*size), &[run], None);
                let _ = line.paint(origin + point(px(*x), px(*y)), px(*size * 1.3), TextAlign::Left, None, window, cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Part, Scrap, build, collapse, fly, hash, sketch};
    use gpui::{FontWeight, rgb};
    fn card() -> Scrap { Scrap { width: 200.0, height: 40.0, radius: 10.0, ground: rgb(0x262626).into(), line: None, parts: vec![Part::Words { x: 12.0, y: 12.0, size: 13.0, weight: FontWeight::NORMAL, colour: rgb(0xececec).into(), words: "Borrar la conversación".into() }] } }
    #[test]
    fn the_slot_closes_after_the_card_is_gone() {
        assert_eq!([0.0, 0.56, 0.96, 1.0].map(collapse), [0.0, 0.0, 1.0, 1.0]);
        assert!(collapse(0.76) > 0.4 && collapse(0.76) < 0.6);
    }
    #[test]
    fn the_wave_goes_from_the_right_and_every_grain_goes_out() {
        let (pixels, w, h) = sketch(&card());
        let dust = build(&pixels, w, h, (200.0, 40.0), 1);
        assert_eq!((dust.columns, dust.rows, dust.delays.len()), (72, 15, 72 * 15));
        let mean = |from: usize| (0..dust.rows).map(|r| dust.delays[r * dust.columns + from]).sum::<f32>() / dust.rows as f32;
        assert!(mean(dust.columns - 1) + 0.15 < mean(0));
        assert!(dust.grains.len() > 500 && dust.delays.iter().all(|d| (0.0..=0.52).contains(d)));
        assert!(dust.grains.iter().all(|g| fly(g, g.delay + 0.001).is_some() && fly(g, 1.05).is_none()));
        // The same seed, the same dust.
        assert_eq!(build(&pixels, w, h, (200.0, 40.0), 1).grains, dust.grains);
        assert!(hash(3, 4, 1, 2) < 1.0 && hash(3, 4, 1, 2) != hash(4, 3, 1, 2));
    }
}
