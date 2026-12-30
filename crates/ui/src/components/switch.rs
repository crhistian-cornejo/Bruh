//! What is on or off.
use crate::{motion::{Moving, ease_out, lift, tint}, theme::Look};
use gpui::{prelude::*, *};
use gpui_component::ActiveTheme as _;

/// The measures of a switch: its track, its knob and the air around it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shape { pub wide: f32, pub tall: f32, pub knob: (f32, f32), pub air: f32, /** How dark the shadow of its knob is, and how far it goes. */ pub shade: (f32, f32) }
impl Shape {
    /// The one of the Mac in its small size.
    pub const MAC: Shape = Shape { wide: 44.0, tall: 20.0, knob: (24.0, 16.0), air: 2.0, shade: (0.16, 3.0) };
    /// The same with a knob that fills it.
    pub const FULL: Shape = Shape { knob: (26.0, 18.0), air: 1.0, ..Shape::MAC };
    /// Rounder, for the first time Bruh opens.
    pub const FIRST: Shape = Shape { wide: 38.0, tall: 22.0, knob: (18.0, 18.0), air: 2.0, shade: (0.22, 3.0) };
    /// For a list or a panel, where the words are small.
    pub const SMALL: Shape = Shape { wide: 28.0, tall: 16.0, knob: (12.0, 12.0), air: 2.0, shade: (0.1, 1.0) };
    pub const HELLO: Shape = Shape { wide: 40.0, tall: 24.0, knob: (19.0, 19.0), air: 2.5, shade: (0.3, 4.0) };
    /// How far the knob goes.
    fn way(&self) -> f32 { self.wide - self.knob.0 - 2.0 * self.air }
}
/// The drawing of a switch with its knob `at` a point of its way, from 0 to 1: for who moves it by hand.
pub fn lever(shape: Shape, at: f32, track: Hsla, knob: Hsla) -> Div {
    div().w(px(shape.wide)).h(px(shape.tall)).flex_none().relative().rounded_full().bg(track)
        .child(div().absolute().top(px(shape.air)).left(px(shape.air + shape.way() * at)).w(px(shape.knob.0)).h(px(shape.knob.1)).rounded_full().bg(knob)
            .shadow(vec![BoxShadow { color: black().opacity(shape.shade.0), offset: point(px(0.0), px(1.0)), blur_radius: px(shape.shade.1), spread_radius: px(0.0), inset: false }]))
}

/// A switch whose knob slides when it changes. It says to who reads the screen that it is one, and whether it is on.
#[derive(IntoElement)]
pub struct Switch { base: Stateful<Div>, id: ElementId, on: bool, colour: Option<Hsla>, small: bool, label: Option<SharedString> }
impl Switch {
    pub fn new(id: impl Into<ElementId>, on: bool) -> Switch {
        let id = id.into();
        Switch { base: div().id(id.clone()).flex_none().rounded_full().cursor_pointer().role(Role::Switch).aria_toggled(if on { Toggled::True } else { Toggled::False }), id, on, colour: None, small: false, label: None }
    }
    /// Its track when it is on. Without one, it is in the ink of the text and its knob is larger.
    pub fn colour(mut self, colour: Hsla) -> Switch { self.colour = Some(colour); self }
    /// The one for a list or a panel. It takes the colour of the theme and is reached with Tab.
    pub fn small(mut self, cx: &App) -> Switch { self.small = true; self.colour(cx.theme().primary).reached(cx) }
    /// Its words at its side: they turn it too.
    pub fn label(mut self, words: impl Into<SharedString>) -> Switch { let words = words.into(); self.label = Some(words.clone()); self.base = self.base.aria_label(words); self }
    /// It is reached with Tab.
    pub fn reached(mut self, cx: &App) -> Switch { let hue = Look::of(cx).hue; self.base = self.base.focusable().tab_stop(true).focus_visible(move |s| s.bg(hue)); self }
    /// Told what it is to be.
    pub fn on_change(mut self, then: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Switch {
        let next = !self.on;
        self.base = self.base.on_click(move |_, window, cx| then(&next, window, cx));
        self
    }
}
impl Styled for Switch { fn style(&mut self) -> &mut StyleRefinement { self.base.style() } }
impl InteractiveElement for Switch { fn interactivity(&mut self) -> &mut Interactivity { self.base.interactivity() } }
impl StatefulInteractiveElement for Switch {}
impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (l, goal, still) = (Look::of(cx), if self.on { 1.0 } else { 0.0 }, cx.reduce_motion());
        let knob = window.use_keyed_state(ElementId::Name(format!("knob {}", self.id).into()), cx, |_, _| Moving::new(goal));
        let slides = self.colour.is_some();
        let (at, moving) = knob.update(cx, |k, _| { if still { k.jump(goal) } else if slides { k.ease(goal, 0.16, ease_out) } else { k.to(goal, lift()) } (k.value(), k.moving()) });
        if moving { window.request_animation_frame(); }
        let share = at.clamp(0.0, 1.0);
        let row = |d: Stateful<Div>| if self.label.is_some() { d.flex().items_center().gap(px(7.0)) } else { d };
        row(self.base).child(match self.colour {
            Some(colour) if self.small => lever(Shape::SMALL, at, tint(cx.theme().switch, colour, share), cx.theme().switch_thumb),
            // As every control of the Mac, it only has colour in the window in use.
            Some(colour) => lever(Shape::MAC, at, tint(l.ink.opacity(0.14), if window.is_window_active() { colour } else { l.ink.opacity(0.19) }, share), white()),
            None => lever(Shape::FULL, at, l.ink.opacity(0.10 + 0.10 * share), if l.ink.l > 0.5 { l.ink } else { l.paper }),
        }).children(self.label)
    }
}

#[cfg(test)]
mod tests {
    use super::Shape;
    #[test]
    fn a_knob_stays_inside_its_track() {
        for s in [Shape::MAC, Shape::FULL, Shape::SMALL, Shape::FIRST, Shape::HELLO] {
            assert_eq!(s.knob.1 + 2.0 * s.air, s.tall, "{s:?}");
            assert!(s.way() > 0.0 && s.knob.0 + s.way() + 2.0 * s.air == s.wide, "{s:?}");
        }
    }
}
