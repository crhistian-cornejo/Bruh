//! The arrow of what folds.
use crate::{icons::icon, motion::{Moving, fold, smooth}, theme::Look};
use gpui::{prelude::*, *};

/// An arrow that turns when what it opens does. It points to the right when shut and down when open, unless told other angles.
#[derive(IntoElement)]
pub struct Chevron { id: SharedString, open: bool, size: f32, ink: Option<Hsla>, turn: (f32, f32), quick: bool }
impl Chevron {
    pub fn new(id: impl Into<SharedString>, open: bool) -> Chevron { Chevron { id: id.into(), open, size: 12.0, ink: None, turn: (0.0, 90.0), quick: false } }
    pub fn size(mut self, points: f32) -> Chevron { self.size = points; self }
    pub fn ink(mut self, ink: Hsla) -> Chevron { self.ink = Some(ink); self }
    /// How turned it is shut and open, in degrees. A negative one is of the arrow that points down, and the rest of the one that
    /// points to the right.
    pub fn turn(mut self, shut: f32, open: f32) -> Chevron { self.turn = (shut, open); self }
    /// Points down when shut and up when open, for what unfolds under a line of its own.
    pub fn down(self) -> Chevron { self.turn(0.0, -180.0) }
    /// For a line that answers at once, faster than what folds.
    pub fn quick(mut self) -> Chevron { self.quick = true; self }
}
impl RenderOnce for Chevron {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (shut, open) = self.turn;
        let goal = if self.open { open } else { shut };
        let angle = window.use_keyed_state(ElementId::Name(format!("turn {}", self.id).into()), cx, |_, _| Moving::new(goal));
        let still = cx.reduce_motion();
        let how = if self.quick { smooth(0.18) } else { fold(self.open) };
        let (value, moving) = angle.update(cx, |a, _| { if still { a.jump(goal) } else { a.to(goal, how) } (a.value(), a.moving()) });
        if moving { window.request_animation_frame(); }
        let name = if shut < 0.0 || open < 0.0 { "chevron-down" } else { "chevron-right" };
        icon(name).size(px(self.size)).text_color(self.ink.unwrap_or(Look::of(cx).soft)).rotate(radians(value.to_radians()))
    }
}
