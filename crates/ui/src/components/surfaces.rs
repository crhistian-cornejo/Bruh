//! What others are put on, or between.
use crate::{glass::fade_edges, theme::Look};
use gpui::{prelude::*, *};

/// The room of a panel inside a form.
pub fn inset(l: &Look) -> Div { div().w_full().p(px(12.0)).rounded(px(17.0)).bg(l.ink.opacity(0.055)).border_1().border_color(l.ink.opacity(0.075)) }
/// The line between two things of a panel.
pub fn hairline(l: &Look) -> Div { div().w_full().h(px(1.0)).flex_none().bg(l.ink.opacity(0.1)) }

/// A page that scrolls over its foot: it fades out there instead of being cut, and only on the side where there is more.
pub fn faded(key: &'static str, list: Stateful<Div>, window: &mut Window, cx: &mut App) -> Div {
    let scroll = window.use_keyed_state(key, cx, |_, _| ScrollHandle::new()).read(cx).clone();
    let list = list.flex_1().min_h_0().overflow_y_scroll().track_scroll(&scroll);
    fade_edges(list, move |_| {
        let at = f32::from(-scroll.offset().y);
        let more = f32::from(scroll.max_offset().y) - at;
        (px(if at > 2.0 { 16.0 } else { 0.0 }), px(if more > 2.0 { 22.0 } else { 0.0 }))
    }).flex_1().min_h_0().flex().flex_col()
}
