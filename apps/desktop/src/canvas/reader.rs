//! Long code to read, select and search (`CodeText` in `CanvasOpen.swift`): the library's editor, which only draws the lines
//! that are seen, without writing in it and with the colours of the code of the answers.
use crate::{cards::{Tone, colour, ink, mono}, look::Look};
use gpui::{prelude::*, *};
use gpui_component::input::{Editor, EditorState, FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter, Rope};
use std::{ops::Range, rc::Rc};

struct Painted { language: SharedString, spans: Rc<Vec<(Range<usize>, Hsla)>> }
impl InputHighlighter for Painted {
    fn language(&self) -> SharedString { self.language.clone() }
    /// Nobody writes in it.
    fn update(&mut self, _: Option<InputEdit>, _: &Rope, _: bool, _: &mut Window, _: &mut Context<EditorState>) {}
    fn styles(&self, range: &Range<usize>, _: &dyn HighlightStyleResolver) -> Vec<(Range<usize>, HighlightStyle)> { runs(&self.spans, range) }
    fn fold_ranges(&self, _: &Rope) -> Vec<FoldRange> { vec![] }
}
/// The whole of `range`, in order: the coloured pieces and what is between them.
fn runs(spans: &[(Range<usize>, Hsla)], range: &Range<usize>) -> Vec<(Range<usize>, HighlightStyle)> {
    let (mut all, mut at) = (vec![], range.start);
    for (span, color) in &spans[spans.partition_point(|s| s.0.end <= range.start)..] {
        let (from, to) = (span.start.max(at), span.end.min(range.end));
        if from >= range.end { break; }
        if from >= to { continue; }
        if from > at { all.push((at..from, HighlightStyle::default())); }
        all.push((from..to, HighlightStyle { color: Some(*color), ..Default::default() }));
        at = to;
    }
    if at < range.end { all.push((at..range.end, HighlightStyle::default())); }
    all
}

pub fn state(text: SharedString, language: &'static str, window: &mut Window, cx: &mut App) -> Entity<EditorState> {
    let l = Look::of(cx);
    let dark = l.paper.l < 0.5;
    let spans: Vec<(Range<usize>, Tone)> = ink(&text, language, 120_000);
    let spans = Rc::new(spans.into_iter().map(|(r, tone)| (r, colour(tone, dark, l))).collect::<Vec<_>>());
    cx.new(|cx| {
        let mut state = EditorState::new(window, cx).language(language).line_number(false).folding(false).soft_wrap(false).indent_guides(false).default_value(text);
        state.set_highlighter_factory(Rc::new(move |name| Some(Box::new(Painted { language: name.to_owned().into(), spans: spans.clone() }) as Box<dyn InputHighlighter>)), cx);
        state
    })
}
pub fn draw(state: &Entity<EditorState>) -> impl IntoElement {
    Editor::new(state).readonly(true).appearance(false).bordered(false).aria_label(t!("Código")).size_full().px(px(16.0)).py(px(6.0)).font_family(mono()).text_size(px(crate::coding::sized(12.0))).line_height(px(crate::coding::sized(17.0)))
}

#[cfg(test)]
mod tests {
    use super::runs;
    use gpui::hsla;
    use std::ops::Range;
    #[test]
    fn the_runs_cover_what_is_asked() {
        let (a, b) = (hsla(0.1, 1.0, 0.5, 1.0), hsla(0.6, 1.0, 0.5, 1.0));
        let spans = [(2..5, a), (5..8, b), (12..15, a)];
        let seen = |r: Range<usize>| runs(&spans, &r).into_iter().map(|(r, s)| (r, s.color)).collect::<Vec<_>>();
        assert_eq!(seen(0..20), [(0..2, None), (2..5, Some(a)), (5..8, Some(b)), (8..12, None), (12..15, Some(a)), (15..20, None)]);
        assert_eq!(seen(3..6), [(3..5, Some(a)), (5..6, Some(b))]);
        assert_eq!(seen(8..12), [(8..12, None)]);
        assert!(seen(4..4).is_empty());
    }
}
