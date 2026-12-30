//! How far something is.
use crate::{motion::{follow, smooth}, theme::Look};
use gpui::{prelude::*, *};

/// A strip that fills from its left. As wide as its place and four points high: its height, its corners and its place are changed as
/// those of any other element.
#[derive(IntoElement)]
pub struct Progress { base: Div, part: f32, ink: Option<Hsla>, track: Option<Hsla>, least: f32, square: bool, moves: Option<ElementId> }
impl Progress {
    /// `part` goes from 0 to 1.
    pub fn new(part: f32) -> Progress { Progress { base: div().w_full().h(px(4.0)), part, ink: None, track: None, least: 0.0, square: false, moves: None } }
    /// What fills it. Without one, the ink of the text.
    pub fn ink(mut self, ink: Hsla) -> Progress { self.ink = Some(ink); self }
    /// What is under it: transparent for one that is only its line.
    pub fn track(mut self, track: Hsla) -> Progress { self.track = Some(track); self }
    /// How wide what fills it is as soon as there is something.
    pub fn least(mut self, points: f32) -> Progress { self.least = points; self }
    /// With no round ends, for one that goes from edge to edge.
    pub fn square(mut self) -> Progress { self.square = true; self }
    /// It glides to each new part, under this name, instead of jumping. Not for what a finger moves or a clock tells.
    pub fn glides(mut self, id: impl Into<ElementId>) -> Progress { self.moves = Some(id.into()); self }
}
impl Styled for Progress { fn style(&mut self) -> &mut StyleRefinement { self.base.style() } }
/// How much of the strip is filled, whatever is told.
fn share(part: f32) -> f32 { if part.is_finite() { part.clamp(0.0, 1.0) } else { 0.0 } }
impl RenderOnce for Progress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (l, Progress { base, part, ink, track, least, square, moves }) = (Look::of(cx), self);
        let part = match moves { Some(id) => share(follow(id, share(part), smooth(0.35), window, cx)), None => share(part) };
        let round = move |d: Div| if square { d } else { d.rounded_full() };
        round(base).bg(track.unwrap_or(l.ink.opacity(0.09)))
            .when(part > 0.0, |d| d.child(round(div().h_full().min_w(px(least)).w(relative(part)).bg(ink.unwrap_or(l.ink.opacity(0.75))))))
    }
}

#[cfg(test)]
mod tests {
    use super::share;
    #[test]
    fn it_never_leaves_its_track() { assert_eq!([share(-1.0), share(0.4), share(7.0), share(f32::NAN)], [0.0, 0.4, 1.0, 0.0]); }
}
