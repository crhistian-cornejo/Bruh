//! The dots in order (Bayer), the colours of each agent and the matrix that holds the place of a picture while it is drawn.
#![allow(dead_code)]
use super::beat;
use crate::look::Look;
use gpui::{prelude::*, *};
use std::time::Instant;

/// The 8 by 8 matrix of Bayer, as a threshold from 0 to 1.
pub fn bayer(x: usize, y: usize) -> f32 {
    const M: [[u8; 8]; 8] = table();
    (M[y % 8][x % 8] as f32 + 0.5) / 64.0
}
const fn table() -> [[u8; 8]; 8] {
    let mut m = [[0u8; 8]; 8];
    let mut n = 1;
    while n < 8 {
        let mut y = 0;
        while y < n {
            let mut x = 0;
            while x < n {
                let v = m[y][x] * 4;
                (m[y][x], m[y][x + n], m[y + n][x], m[y + n][x + n]) = (v, v + 2, v + 3, v + 1);
                x += 1;
            }
            y += 1;
        }
        n *= 2;
    }
    m
}

pub const HUES: [f32; 10] = [0.60, 0.07, 0.38, 0.91, 0.74, 0.145, 0.49, 0.0, 0.27, 0.82];
/// HSB, as the Swift app counts it.
fn hsb(h: f32, s: f32, b: f32) -> Hsla {
    let l = b * (1.0 - s / 2.0);
    let sl = if l <= 0.0 || l >= 1.0 { 0.0 } else { (b - l) / l.min(1.0 - l) };
    hsla(h.rem_euclid(1.0), sl.clamp(0.0, 1.0), l.clamp(0.0, 1.0), 1.0)
}
/// Hue, how deep it is and how much colour it has, for the agent at `index`. The first thirty follow a plan; then the golden turn.
fn of(index: usize) -> (f32, f32, f32) {
    let band = index / 10;
    let hue = if band < 3 { HUES[index % 10] + band as f32 * 0.033 } else { (index as f32 * 0.618_03).fract() };
    (hue, [1.0, 0.76, 0.92][band % 3], [1.0, 1.0, 0.62][band % 3])
}
/// The seven tones of an agent, from the palest.
pub fn colors(index: usize) -> [Hsla; 7] {
    let (hue, depth, wash) = of(index);
    [(0.0, 0.14, 1.0), (-0.02, 0.52, 0.98), (0.0, 0.78, 0.94), (0.035, 0.66, 1.0), (0.07, 0.36, 1.0), (-0.05, 0.64, 0.84), (0.05, 0.20, 1.0)]
        .map(|(shift, sat, light)| hsb(hue + shift, sat * wash, light * depth))
}
/// Its colour for words and icons, in the dark and in the light.
pub fn ink(index: usize, dark: bool) -> Hsla { let h = of(index).0; if dark { hsb(h, 0.70, 0.96) } else { hsb(h, 0.84, 0.66) } }
pub fn first_free(used: &[usize]) -> usize { (0..).find(|i| !used.contains(i)).unwrap_or(0) }

/// How much light a cell gets, before the matrix decides. Coordinates go from -1 to 1.
pub fn lit(x: f64, y: f64, t: f64) -> f64 {
    let a = (-2.3 * ((x - 0.45 * (t * 0.41).sin()).powi(2) + (y - 0.38 * (t * 0.33).cos()).powi(2))).exp();
    let b = (-3.2 * ((x + 0.55 * (t * 0.29).cos()).powi(2) + (y + 0.5 * (t * 0.47).sin()).powi(2))).exp();
    let band = 0.5 + 0.5 * (2.4 * x + 1.7 * y - t * 0.8).sin();
    (0.62 * a + 0.48 * b + 0.22 * band).clamp(0.03, 1.0)
}
/// Which of the `count` tones a cell takes.
pub fn tone(x: f64, y: f64, t: f64, threshold: f64, count: usize) -> usize {
    let flow = 0.5 + 0.36 * y + 0.16 * (1.9 * x + t * 0.5).sin() + 0.06 * (t * 0.35).cos();
    (((flow.clamp(0.0, 1.0) * (count - 1) as f64 + threshold) as usize).min(count - 1)).max(0)
}

/// The moving dots, filling what it is put in. The first five tones are the ramp.
pub fn matrix(id: impl Into<ElementId>, colors: [Hsla; 7], cell: f32) -> Matrix { Matrix { id: id.into(), colors, cell } }
#[derive(IntoElement)]
pub struct Matrix { id: ElementId, colors: [Hsla; 7], cell: f32 }
impl RenderOnce for Matrix {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let still = cx.reduce_motion();
        if !still { beat::again(self.id, 14.0, window, cx); }
        let t = if still { 2.0 } else { beat::clock() % 7200.0 };
        let (colors, cell) = (self.colors, self.cell);
        canvas(|_, _, _| {}, move |b, _, window, _| {
            let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
            let (columns, rows) = (((w / cell) as usize).max(1), ((h / cell) as usize).max(1));
            let edge = b.origin + point(px((w - columns as f32 * cell) / 2.0), px((h - rows as f32 * cell) / 2.0));
            let side = size(px(cell * 0.82), px(cell * 0.82));
            for row in 0..rows {
                for column in 0..columns {
                    let x = (column as f64 + 0.5) / columns as f64 * 2.0 - 1.0;
                    let y = (row as f64 + 0.5) / rows as f64 * 2.0 - 1.0;
                    let threshold = bayer(column, row) as f64;
                    let colour = colors[tone(x, y, t, threshold, 5)];
                    let colour = if lit(x, y, t) > threshold { colour } else { colour.opacity(0.13) };
                    let at = edge + point(px(column as f32 * cell + cell * 0.09), px(row as f32 * cell + cell * 0.09));
                    window.paint_quad(fill(Bounds::new(at, side), colour));
                }
            }
        }).size_full()
    }
}

/// The size of the place kept for a picture of this shape (wide over tall).
pub fn frame(ratio: f32) -> (f32, f32) { ((250.0 * ratio).min(290.0), (290.0 / ratio).min(250.0)) }

/// Holds the place of a picture while a client draws it, with how long it has been.
pub fn image_in_progress(id: impl Into<ElementId>, colors: [Hsla; 7], since: Instant, ratio: f32, words: impl Into<SharedString>, cx: &App) -> Div {
    let l = Look::of(cx);
    let (w, h) = frame(ratio);
    let id = id.into();
    let seconds = since.elapsed().as_secs();
    let elapsed = if seconds < 60 { format!("{seconds} s") } else { format!("{}:{:02}", seconds / 60, seconds % 60) };
    div().relative().w(px(w)).h(px(h)).flex_none().rounded(px(14.0)).overflow_hidden().bg(black().opacity(0.28)).border_1().border_color(l.ink.opacity(0.10))
        .child(div().absolute().inset_0().child(matrix(id, colors, 5.0)))
        // `.ultraThinMaterial`: the dots under it, blurred, and a thin tint.
        .child(div().absolute().left(px(8.0)).bottom(px(8.0)).child(crate::frost::tinted(12.0, crate::look::ground(&l).opacity(0.6)))
            .child(div().relative().px(px(9.0)).py(px(5.0)).flex().gap(px(6.0)).text_size(px(11.5)).font_weight(FontWeight::MEDIUM).child(words.into()).child(div().text_color(l.soft).child(elapsed))))
}

#[cfg(test)]
mod tests {
    use super::{bayer, colors, first_free, frame, lit, tone};
    #[test]
    fn the_matrix_of_bayer_has_each_step_once() {
        let mut all: Vec<u32> = (0..8).flat_map(|y| (0..8).map(move |x| (bayer(x, y) * 64.0 - 0.5).round() as u32)).collect();
        all.sort_unstable();
        assert_eq!(all, (0..64).collect::<Vec<_>>());
        // The corner of 2 by 2 that Swift builds: 0, 2 / 3, 1 steps of the finest level.
        assert_eq!((bayer(0, 0), bayer(1, 0) > bayer(0, 0), bayer(1, 1) < bayer(0, 1)), (0.5 / 64.0, true, true));
    }
    #[test]
    fn light_and_tone_stay_in_range() {
        for i in 0..40 { let t = i as f64 * 7.3; assert!((0.03..=1.0).contains(&lit(0.4, -0.3, t))); assert!(tone(1.0, 1.0, t, 0.99, 5) < 5); }
        assert_eq!(first_free(&[0, 1, 3]), 2);
        assert_ne!(colors(0)[2], colors(10)[2]);
        assert_eq!((frame(1.0), frame(16.0 / 9.0).0), ((250.0, 250.0), 290.0));
    }
}
