//! The ring that turns while something works.
use crate::{beat, spark, theme::Look};
use gpui::{prelude::*, *};
use std::f32::consts::TAU;

/// Where the comet of the ring begins and how bright it is from there, as fractions of the circle (0 is to the right, clockwise).
const STOPS: [(f32, f32); 5] = [(0.14, 0.0), (0.42, 0.35), (0.70, 0.82), (0.85, 1.0), (0.94, 1.0)];
/// How bright the ring is along its turn.
pub fn comet(at: f32) -> f32 {
    if at <= STOPS[0].0 { return STOPS[0].1; }
    for pair in STOPS.windows(2) {
        let ((a, x), (b, y)) = (pair[0], pair[1]);
        if at <= b { return x + (y - x) * (at - a) / (b - a); }
    }
    1.0
}

/// A comet that goes round a track: 13 points, with a line of 1.8, unless told otherwise. All of them are at the same point of their
/// turn, and only the ring is drawn again at each step, not the column it is in.
#[derive(IntoElement)]
pub struct Spinner { ink: Hsla, size: f32, line: f32, track: Option<Hsla> }
impl Spinner {
    pub fn new(ink: Hsla) -> Spinner { Spinner { ink, size: 13.0, line: 1.8, track: None } }
    pub fn sized(mut self, size: f32, line: f32) -> Spinner { (self.size, self.line) = (size, line); self }
    /// The ring it goes round.
    pub fn track(mut self, track: Hsla) -> Spinner { self.track = Some(track); self }
}
impl RenderOnce for Spinner {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Spinner { ink, size: side, line, track } = self;
        let track = track.unwrap_or(Look::of(cx).ink.opacity(0.13));
        canvas(|_, _, _| {}, move |b, _, window, cx| spark::paint(b, window, cx, move |b, window, cx| {
            let turn = if cx.reduce_motion() { 0.0 } else { beat::turn(1.05) };
            let radius = ((side - line) / 2.0).max(1.0);
            let mid = b.origin + point(px(side / 2.0), px(side / 2.0));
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
                arc(a + spin, z + spin + 0.01, ink.opacity(comet((a + z) / 2.0 / TAU)), window);
            }
            // The round tip.
            let tip = at(end + spin) - point(px(line / 2.0), px(line / 2.0));
            window.paint_quad(fill(Bounds::new(tip, size(px(line), px(line))), ink).corner_radii(px(line / 2.0)));
            beat::pace(30, window, cx);
        })).size(px(side)).flex_none()
    }
}

#[cfg(test)]
mod tests {
    use super::comet;
    #[test]
    fn the_comet_has_a_dark_tail_and_a_bright_head() {
        assert_eq!([0.0, 0.14, 0.85, 1.0].map(comet), [0.0, 0.0, 1.0, 1.0]);
        assert!((comet(0.56) - 0.585).abs() < 1e-3);
        assert!(comet(0.8) > comet(0.5) && comet(0.2) < 0.2);
    }
}
