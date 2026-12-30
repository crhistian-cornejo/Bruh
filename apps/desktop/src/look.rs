//! The look of this window: the pieces of `bruh_ui`, with the colours of the background the user chose.
pub use bruh_ui::{components::{Avatar, Button, Chevron, Choices, Dialog, EmptyState, Frame, IconButton, Manner, Progress, SearchField, Slide, Slider, Skeleton, Spinner, Switch, Tabs, TextField, plain_area, plain_input, bone, drawer, sheet}, controls::*, icons::icon, theme::*};
use gpui::{prelude::*, *};
use gpui_component::{Theme, ThemeMode};

/// Follows the system, and gives the borrowed controls (fields, menus, text) the same colours.
pub fn dress(window: Option<&mut Window>, cx: &mut App) {
    let dark = match std::env::var("BRUH_LOOK").as_deref() { Ok("claro") => false, Ok("oscuro") => true, _ => matches!(window.as_ref().map(|w| w.appearance()).unwrap_or_else(|| cx.window_appearance()), WindowAppearance::Dark | WindowAppearance::VibrantDark) };
    let dark = crate::scenery::dark(dark, cx);
    let mut l = Look::new(dark);
    crate::scenery::dress(&mut l, cx);
    (l.main, l.on_main) = crate::scenery::main_colours_of(&l, cx);
    cx.set_global(l);
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, window, cx);
    Theme::update(cx, |t| {
        t.radius = px(10.0);
        t.font_size = px(14.0);
        t.font_family = crate::dressing::letter();
        let c = &mut t.colors;
        (c.background, c.foreground, c.border, c.input) = (l.paper, l.ink, l.line, l.line);
        (c.muted, c.muted_foreground, c.popover, c.sidebar) = (l.card, l.soft, l.card, l.rail);
        (c.accent, c.accent_foreground, c.primary, c.primary_foreground) = (l.lift, l.ink, l.ink, l.paper);
        // Bruh's links are ink with a line under them, never blue.
        (c.link, c.caret, c.ring, c.selection) = (l.ink, l.ink, l.line, l.ink.opacity(0.22));
    });
    crate::scenery::theme(cx);
    // The window is see-through: what is behind it is the glass of the system, not the ground of the borrowed controls.
    Theme::global_mut(cx).tokens.background = gpui::transparent_black().into();
}

/// The code, always dark on white: it is read by a camera.
pub fn square(qr: bruh_link::invite::Qr) -> impl IntoElement {
    div().p(px(12.0)).rounded(px(12.0)).bg(white()).child(canvas(|_, _, _| {}, move |b, _, window, _| {
        let one = f32::from(b.size.width) / qr.side as f32;
        for y in 0..qr.side { for x in 0..qr.side { if qr.at(x, y) { window.paint_quad(fill(Bounds::new(point(b.origin.x + px(x as f32 * one), b.origin.y + px(y as f32 * one)), size(px(one + 0.3), px(one + 0.3))), black())); } } }
    }).size(px(220.0)))
}
