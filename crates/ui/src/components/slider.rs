//! What goes from less to more.
use crate::theme::Look;
use gpui::{prelude::*, *};
use std::{ops::Range, rc::Rc};

/// Where a slider is taken, and whether the hand has let go.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Slide { pub value: f32, pub done: bool }
type Heard = Rc<dyn Fn(&Slide, &mut Window, &mut App)>;

/// A thin track with its part filled and a white knob, which follows the hand also out of it.
#[derive(IntoElement)]
pub struct Slider { id: ElementId, value: f32, range: Range<f32>, wide: f32, colour: Option<Hsla>, then: Option<Heard> }
impl Slider {
    pub fn new(id: impl Into<ElementId>, value: f32, range: Range<f32>) -> Slider { Slider { id: id.into(), value, range, wide: 170.0, colour: None, then: None } }
    pub fn wide(mut self, points: f32) -> Slider { self.wide = points; self }
    /// Of the part that is filled. Without one, the ink of the text.
    pub fn colour(mut self, colour: Hsla) -> Slider { self.colour = Some(colour); self }
    /// Told every step, and once more when it is let go.
    pub fn on_change(mut self, then: impl Fn(&Slide, &mut Window, &mut App) + 'static) -> Slider { self.then = Some(Rc::new(then)); self }
}
impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Slider { id, value, range: Range { start: from, end: to }, wide, colour, then } = self;
        let held = window.use_keyed_state(id, cx, |_, _| false);
        let l = Look::of(cx);
        let full = colour.unwrap_or(l.ink);
        let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
        canvas(|b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal), move |b, hitbox, window, _| {
            let middle = b.origin.y + b.size.height / 2.0;
            let bar = |wide: Pixels| Bounds::new(point(b.origin.x, middle - px(2.0)), size(wide, px(4.0)));
            window.paint_quad(fill(bar(b.size.width), l.ink.opacity(0.12)).corner_radii(px(2.0)));
            let x = b.origin.x + px(10.0) + (b.size.width - px(20.0)) * part;
            window.paint_quad(fill(bar(x - b.origin.x), if window.is_window_active() { full } else { l.ink.opacity(0.19) }).corner_radii(px(2.0)));
            let knob = Bounds::new(point(x - px(10.0), middle - px(8.0)), size(px(20.0), px(16.0)));
            window.paint_quad(quad(knob, px(8.0), white(), px(0.5), black().opacity(0.15), BorderStyle::Solid));
            let Some(then) = then else { return };
            let at = move |p: Point<Pixels>, done: bool| Slide { value: from + (to - from) * (f32::from(p.x - b.origin.x - px(10.0)) / f32::from(b.size.width - px(20.0))).clamp(0.0, 1.0), done };
            let (down, down_set) = (held.clone(), then.clone());
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && hitbox.is_hovered(window) { down.write(cx, true); down_set(&at(e.position, false), window, cx); });
            // Down and up can arrive before the next paint. Read the live state so a quick click is saved too.
            let (moved, up) = (then.clone(), held.clone());
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| if phase == DispatchPhase::Capture && *held.read(cx) { moved(&at(e.position, false), window, cx); });
            window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| if phase == DispatchPhase::Capture && e.button == MouseButton::Left && *up.read(cx) { up.write(cx, false); then(&at(e.position, true), window, cx); });
        }).w(px(wide)).h(px(20.0))
    }
}
