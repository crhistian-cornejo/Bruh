//! What stands where something is about to be.
use crate::theme::Look;
use gpui::{prelude::*, *};

/// A grey line in the place of one of words: what share of the width it takes and how tall it is. It does not move: many may be in
/// sight at once, and they are there for a moment.
pub fn bone(share: f32, tall: f32, ink: Hsla) -> Div { div().flex_none().h(px(tall)).w(relative(share)).rounded_full().bg(ink) }

/// The lines of a text on its way, one under another. Its place and the air between them are changed as those of any other element.
#[derive(IntoElement)]
pub struct Skeleton { base: Div, lines: Vec<f32>, tall: f32, ink: Option<Hsla> }
impl Skeleton {
    /// The share of the width that each line takes.
    pub fn new(lines: impl IntoIterator<Item = f32>) -> Skeleton { Skeleton { base: div().flex().flex_col().gap(px(8.0)), lines: lines.into_iter().collect(), tall: 9.0, ink: None } }
    pub fn tall(mut self, points: f32) -> Skeleton { self.tall = points; self }
    pub fn ink(mut self, ink: Hsla) -> Skeleton { self.ink = Some(ink); self }
}
impl Styled for Skeleton { fn style(&mut self) -> &mut StyleRefinement { self.base.style() } }
impl RenderOnce for Skeleton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ink = self.ink.unwrap_or_else(|| Look::of(cx).ink.opacity(0.07));
        self.base.children(self.lines.into_iter().map(|share| bone(share, self.tall, ink)))
    }
}
