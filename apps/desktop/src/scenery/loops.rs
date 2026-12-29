//! What turns, blinks or shines while something is at work, as Loops.swift draws it: the matrix of an answer on its way, the
//! comet of a task and the text with a light that crosses it. Still for who asked for less motion.
#![allow(dead_code)]
use super::beat;
use crate::look::Look;
use gpui::{prelude::*, *};
use std::f32::consts::TAU;

/// How lit a diagonal of the matrix is, from its place in the turn.
pub fn light(turn: f32, band: usize) -> f32 {
    let wave = 0.5 + 0.5 * ((turn - (band + 1) as f32 / 5.0) * TAU).cos();
    0.14 + 0.62 * wave * wave
}

/// Five by five dots with a soft diagonal sweep. `dot` is the side of each cell (4 in the Swift app).
pub fn reply_matrix(id: impl Into<ElementId>, tint: Hsla, dot: f32) -> ReplyMatrix { ReplyMatrix { id: id.into(), tint, dot } }
#[derive(IntoElement)]
pub struct ReplyMatrix { id: ElementId, tint: Hsla, dot: f32 }
impl RenderOnce for ReplyMatrix {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let still = cx.reduce_motion();
        if !still { beat::again(self.id.clone(), 20.0, window, cx); }
        let (tint, dot, turn) = (self.tint, self.dot, if still { 0.0 } else { beat::turn(2.0) });
        canvas(|_, _, _| {}, move |b, _, window, _| {
            let (inset, side) = (dot * 0.19, dot - dot * 0.38);
            for row in 0..5 {
                for column in 0..5 {
                    let at = b.origin + point(px(column as f32 * dot + inset), px(row as f32 * dot + inset));
                    let alpha = light(turn, (row + column) % 5);
                    window.paint_quad(fill(Bounds::new(at, size(px(side), px(side))), tint.opacity(alpha)).corner_radii(px(side / 2.0)));
                }
            }
        }).size(px(dot * 5.0)).flex_none()
    }
}

/// The alpha of the comet along its turn (0 is to the right, growing clockwise).
pub fn comet(at: f32) -> f32 {
    const STOPS: [(f32, f32); 5] = [(0.14, 0.0), (0.42, 0.35), (0.70, 0.82), (0.85, 1.0), (0.94, 1.0)];
    if at <= STOPS[0].0 { return STOPS[0].1; }
    for pair in STOPS.windows(2) {
        let ((a, x), (b, y)) = (pair[0], pair[1]);
        if at <= b { return x + (y - x) * (at - a) / (b - a); }
    }
    1.0
}

/// A comet-arc ring that turns while work is in progress: 13 points, a line of 1.8.
pub fn spinner(id: impl Into<ElementId>, tint: Hsla) -> Spinner { Spinner { id: id.into(), tint, size: 13.0, line: 1.8 } }
#[derive(IntoElement)]
pub struct Spinner { id: ElementId, tint: Hsla, size: f32, line: f32 }
impl Spinner {
    pub fn sized(mut self, size: f32, line: f32) -> Spinner { (self.size, self.line) = (size, line); self }
}
impl RenderOnce for Spinner {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Spinner { id, tint, size: size_, line } = self;
        let track = Look::of(cx).ink.opacity(0.13);
        canvas(|_, _, _| {}, move |b, _, window, cx| crate::pane::spark::paint(b, window, cx, move |b, window, cx| {
            let still = cx.reduce_motion();
            if !still { beat::again(id.clone(), 30.0, window, cx); }
            let turn = if still { 0.0 } else { beat::turn(1.05) };
            let radius = ((size_ - line) / 2.0).max(1.0);
            let mid = b.origin + point(px(size_ / 2.0), px(size_ / 2.0));
            let at = |angle: f32| mid + point(px(radius * angle.cos()), px(radius * angle.sin()));
            let arc = |from: f32, to: f32, colour: Hsla, window: &mut Window| {
                let mut path = PathBuilder::stroke(px(line));
                path.move_to(at(from));
                path.arc_to(point(px(radius), px(radius)), px(0.0), to - from > std::f32::consts::PI, true, at(to));
                if let Ok(path) = path.build() { window.paint_path(path, colour); }
            };
            arc(0.0, TAU * 0.5, track, window);
            arc(TAU * 0.5, TAU, track, window);
            // The arc from 50° to 306° in short pieces, each with the light of its place.
            let (start, end, pieces) = (50f32.to_radians(), 306f32.to_radians(), 24);
            let spin = turn * TAU;
            for i in 0..pieces {
                let (a, z) = (start + (end - start) * i as f32 / pieces as f32, start + (end - start) * (i + 1) as f32 / pieces as f32);
                arc(a + spin, z + spin + 0.01, tint.opacity(tint.a * comet((a + z) / 2.0 / TAU)), window);
            }
            // The round tip.
            let tip = at(end + spin) - point(px(line / 2.0), px(line / 2.0));
            window.paint_quad(fill(Bounds::new(tip, size(px(line), px(line))), tint).corner_radii(px(line / 2.0)));
        })).size(px(size_)).flex_none()
    }
}

/// How much of the soft text shows at `x` (0 to 1 along it) when the light is at `centre`.
pub fn shine(x: f32, centre: f32) -> f32 { 0.42 + 0.58 * (1.0 - (x - centre).abs() / 0.38).max(0.0) }

/// Text with a soft light that crosses it while something runs.
pub fn shimmer(id: impl Into<ElementId>, words: impl Into<SharedString>) -> Shimmer { Shimmer { id: id.into(), words: words.into() } }
#[derive(IntoElement)]
pub struct Shimmer { id: ElementId, words: SharedString }
impl RenderOnce for Shimmer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let soft = Look::of(cx).soft;
        let text = div().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().text_color(soft);
        if cx.reduce_motion() { return text.child(self.words); }
        beat::again(self.id, 30.0, window, cx);
        // It comes from before the start and leaves after the end.
        let centre = -0.45 + 1.9 * beat::turn(1.9);
        let count = self.words.chars().count().max(1) as f32;
        let marks: Vec<_> = self.words.char_indices().enumerate().map(|(i, (at, c))| (at..at + c.len_utf8(), HighlightStyle { color: Some(soft.opacity(soft.a * shine((i as f32 + 0.5) / count, centre))), ..HighlightStyle::default() })).collect();
        text.child(StyledText::new(self.words).with_highlights(marks))
    }
}

#[cfg(test)]
mod tests {
    use super::{comet, light, shine};
    #[test]
    fn the_numbers_of_the_swift_app() {
        // Its brightest is when the turn is at its diagonal.
        assert!((light(0.2, 0) - 0.76).abs() < 1e-5 && (light(0.7, 0) - 0.14).abs() < 1e-5);
        assert_eq!([0.0, 0.14, 0.85, 1.0].map(comet), [0.0, 0.0, 1.0, 1.0]);
        assert!((comet(0.56) - 0.585).abs() < 1e-3);
        assert!((shine(0.5, 0.5) - 1.0).abs() < 1e-6 && (shine(0.0, 0.5) - 0.42).abs() < 1e-6);
    }
}
