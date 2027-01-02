//! The three buttons of the window, as `WindowLights.swift`: its own, on the line of the header. The same on Windows, whose window has no title bar of its own here.
use crate::speech::tip::Named as _;
use crate::{room::Room, stage};
use gpui::{prelude::*, *};

/// Where they end, with some air after them.
pub const LIGHTS: f32 = 80.0;
/// Close, back to the small chat and widen.
pub fn lights(window: &Window, cx: &mut Context<Room>) -> AnyElement {
    let active = window.is_window_active();
    let button = |id: &'static str, color: u32, sign: &'static str| {
        div().id(id).size(px(14.0)).rounded_full().flex().items_center().justify_center()
            .bg(if active { rgb(color) } else { rgb(0x808080) }).when(!active, |d| d.opacity(0.45))
            .border_1().border_color(black().opacity(0.12))
            .child(div().opacity(0.0).group_hover("lights", |s| s.opacity(1.0)).child(crate::look::glyph(sign, 12.0, black().opacity(0.6))))
    };
    div().absolute().top(px(super::geometry::line_top())).left(px(14.0)).h(px(super::geometry::LINE)).flex().items_center().gap(px(6.0)).group("lights")
        .child(button("light-close", 0xff5f57, "x").says(t!("Cerrar"), crate::speech::tip::hot("⌘W")).on_click(cx.listener(|room, _, window, cx| stage::away(room, window, cx))))
        .child(button("light-small", 0xfebc2e, "minus").says(t!("Chat pequeño"), crate::speech::tip::hot("")).on_click(cx.listener(|room, _, window, cx| stage::shrink(room, true, window, cx))))
        .child(button("light-zoom", 0x28c840, "plus").says(t!("Ampliar"), crate::speech::tip::hot("")).on_click(|_, window, _| window.zoom_window()))
        .into_any_element()
}
