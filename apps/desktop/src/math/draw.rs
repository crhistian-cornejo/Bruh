//! A formula on the screen: inked in the colour of the words, sharp at any scale.
use super::{Formula, ROOM, set};
use crate::cards::{code, copy};
use gpui::{prelude::*, *};

/// With `at` at the start of its baseline, and `size` the pixels of its em.
pub fn paint(formula: &Formula, at: Point<Pixels>, size: f32, color: Hsla, window: &mut Window, cx: &App) {
    let air = ROOM * size;
    let bounds = Bounds::new(point(at.x - px(air), at.y - px(formula.height * size + air)), gpui::size(px(formula.width * size + 2.0 * air), px((formula.height + formula.depth) * size + 2.0 * air)));
    let _ = window.paint_svg(bounds, formula.key.clone(), Some(&formula.svg), TransformationMatrix::unit(), color, cx);
}

/// A formula on its own line, centred, that moves sideways in its place when it does not fit, with a button that copies its
/// LaTeX. One that cannot be read is shown as it was written.
pub fn display(id: impl Into<SharedString>, tex: &str, size: f32, cx: &App) -> AnyElement {
    let id: SharedString = id.into();
    let Some(formula) = set(tex, true) else { return code::plain(id, "LaTeX", tex, cx) };
    let size = size * super::INLINE * 1.06;
    let air = ROOM * size;
    let (wide, high) = (formula.width * size + 2.0 * air, (formula.height + formula.depth) * size + 2.0 * air);
    let group = SharedString::from(format!("math {id}"));
    let drawn = canvas(|_, _, _| {}, move |bounds, _, window, cx| {
        let color = window.text_style().color;
        paint(&formula, bounds.origin + point(px(air), px(air + formula.height * size)), size, color, window, cx);
    }).flex_none().w(px(wide)).h(px(high));
    // The button has a margin of its own, so a wide formula never passes under it; the other side keeps it centred.
    div().relative().w_full().px(px(28.0)).group(group.clone())
        .child(div().id(SharedString::from(format!("scroll {id}"))).w_full().flex().overflow_x_scroll().restrict_scroll_to_axis()
            .child(div().flex_none().min_w_full().flex().justify_center().py(px(5.0)).child(drawn)))
        .child(copy::corner(format!("copy {id}"), group, t!("Copiar la fórmula"), tex.to_owned(), cx))
        .into_any_element()
}
