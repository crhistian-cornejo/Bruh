//! Terminal pane body and header action: each shell session lives as its own top-level tab in `pane_header`
//! so there is never a duplicate nested terminal tab strip.
use super::{screen, tabs::MOST};
use crate::{feel::tap, look::*, room::Room, speech::{Edge, tip}};
use gpui::{prelude::*, *};

/// Compact 28×28 button for opening another terminal tab directly in `pane_header`.
pub(crate) fn add_button(room: &Room, pane_idx: usize, cx: &mut Context<Room>) -> AnyElement {
    let (l, full) = (Look::of(cx), room.parts.terminal.tabs.full());
    let add = tap(SharedString::from(format!("terminal-add-inline-{pane_idx}")), move |p, _, _| {
        div()
            .size(px(28.0 * p.scale))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.0))
            .bg(l.ink.opacity(if p.held { 0.11 } else { 0.06 * p.light }))
            .child(glyph("circle-plus", 15.0 * p.scale, l.ink.opacity(0.62 + 0.38 * p.light)))
    })
    .size(px(28.0))
    .flex_none()
    .aria_label(t!("Abrir otra terminal"))
    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    .when(!full, |d| d.on_click(cx.listener(move |room, _, _, cx| super::add_in_panel(room, pane_idx, cx))));
    tip(
        SharedString::from(format!("terminal-another-inline-{pane_idx}")),
        if full { tf!("Ya hay {n} terminales", n = MOST) } else { t!("Otra terminal").into() },
    )
    .keys(if full { "" } else if cfg!(target_os = "macos") { "⌘ T" } else { t!("Ctrl+Mayús+T") })
    .edge(Edge::Trailing)
    .below()
    .child(div().flex_none().when(full, |d| d.opacity(0.35)).child(add))
    .into_any_element()
}

/// Terminal body directly under `pane_header` (zero redundant nested sub-tab bar).
/// When two terminal tabs are split side-by-side, the focused pane owns interactive input while the sibling previews its own session.
pub fn stage(room: &mut Room, id: Option<u64>, pane_idx: usize, interactive: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let body = if interactive {
        screen::view(room, window, cx)
    } else {
        screen::preview(room, id, pane_idx, window, cx)
    };
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .pt(px(6.0))
        .child(body)
        .into_any_element()
}