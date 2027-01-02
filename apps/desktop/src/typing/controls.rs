//! The controls of the composer: the face of `HoverStyle` of Swift (a capsule of ink that comes on, sinks when pressed and says
//! its name in a small label of its own).
use crate::feel::{Press, Tap, tap};
use crate::look::Look;
use gpui::{prelude::*, *};

/// What goes over the face of a control: lit under the pointer, more when pressed.
pub use crate::speech::tip::fit;
pub fn glow(p: Press, ink: Hsla) -> Div { div().absolute().inset_0().rounded(crate::look::corner::BUTTON).bg(ink.opacity(if p.held { 0.20 } else { 0.12 * p.light })) }
/// One of the composer icons, rendered through the global Phosphor set at a uniform square size.
pub fn sym(name: &str, size: f32, color: Hsla) -> crate::symbols::Symbol { crate::look::glyph(name, size, color) }
/// The logo of a client, as `Logo` draws it.
pub fn logo(client: bruh_core::model::Client, size: f32) -> Div { crate::speech::brand::logo(Some(client), size) }
/// The logo of who made a model, which is not always its client.
pub fn maker(client: bruh_core::model::Client, model: &str, size: f32) -> Div { crate::speech::brand::maker(Some(client), model, size) }
/// A button that sinks and lights, `w` by 28, with subtle hover microinteraction.
pub fn hover<E: IntoElement>(id: impl Into<ElementId>, w: f32, ground: Hsla, face: impl FnOnce(Press) -> E + 'static, cx: &App) -> Tap {
    let ink = Look::of(cx).ink;
    tap(id, move |p, _, _| div().relative().w(px(w * p.scale)).h(px(28.0 * p.scale)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(ground).child(face(p)).child(glow(p, ink))).w(px(w)).h(px(28.0))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_long_name_keeps_both_ends() {
        assert_eq!(super::fit("abc", 10), "abc");
        assert_eq!(super::fit("abcdefghij", 7), "ab…ghij");
    }
}
