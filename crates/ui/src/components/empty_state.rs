//! What there is when there is nothing to show.
use crate::{controls::glyph, theme::Look};
use gpui::{prelude::*, *};

/// Says why there is nothing and what can be done: in the middle of a card, or of a whole page.
#[derive(IntoElement)]
pub struct EmptyState { icon: SharedString, title: SharedString, note: SharedString, action: Option<AnyElement>, art: Option<AnyElement>, page: bool }
impl EmptyState {
    pub fn new(icon: impl Into<SharedString>, title: impl Into<SharedString>) -> EmptyState { EmptyState { icon: icon.into(), title: title.into(), note: "".into(), action: None, art: None, page: false } }
    pub fn note(mut self, words: impl Into<SharedString>) -> EmptyState { self.note = words.into(); self }
    pub fn action(mut self, what: Option<AnyElement>) -> EmptyState { self.action = what; self }
    /// A picture of its own in the place of the icon.
    pub fn art(mut self, what: impl IntoElement) -> EmptyState { self.art = Some(what.into_any_element()); self }
    /// It takes all the room there is.
    pub fn page(mut self) -> EmptyState { self.page = true; self }
}
impl RenderOnce for EmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (l, EmptyState { icon, title, note, action, art, page }) = (Look::of(cx), self);
        let sign = |side: f32| art.unwrap_or_else(|| glyph(&icon, side, l.soft).into_any_element());
        let words = |most: f32, line: f32| div().max_w(px(most)).text_center().text_size(px(12.0)).line_height(px(line)).text_color(l.soft).child(note.clone());
        let all = div().flex().flex_col().items_center().px(px(24.0));
        if page {
            all.size_full().justify_center().gap(px(8.0)).text_center().child(sign(26.0)).child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(title))
                .when(!note.is_empty(), |d| d.child(words(320.0, 17.0))).children(action.map(|a| div().pt(px(4.0)).child(a)))
        } else {
            all.w_full().py(px(28.0)).gap(px(4.0)).child(sign(20.0)).child(div().pt(px(8.0)).text_size(px(13.0)).line_height(px(16.0)).child(title))
                .when(!note.is_empty(), |d| d.child(words(360.0, 16.0))).children(action.map(|a| div().pt(px(8.0)).child(a)))
        }
    }
}
