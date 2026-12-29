//! What folds in the list. `feel::drawer` lays its contents out while the window is being laid out, which GPUI does not allow and
//! closes the app, so this one measures them as they are drawn and opens the height it measured the frame before.
use crate::feel::{Moving, fold};
use gpui::{prelude::*, *};

pub fn drawer(id: impl Into<SharedString>, open: bool, what: impl FnOnce() -> AnyElement + 'static) -> Drawer { Drawer { id: id.into(), open, what: Box::new(what) } }
#[derive(IntoElement)]
pub struct Drawer { id: SharedString, open: bool, what: Box<dyn FnOnce() -> AnyElement> }
impl RenderOnce for Drawer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Born open, it does not play its opening.
        let share = window.use_keyed_state(ElementId::Name(self.id.clone()), cx, |_, _| Moving::new(if self.open { 1.0 } else { 0.0 }));
        let natural = window.use_keyed_state(ElementId::Name(format!("{}-h", self.id).into()), cx, |_, _| 0.0f32);
        let still = cx.reduce_motion();
        let (value, moving) = share.update(cx, |s, _| { let goal = if self.open { 1.0 } else { 0.0 }; if still { s.jump(goal) } else { s.to(goal, fold(self.open)) } (s.value(), s.moving()) });
        if moving { window.request_animation_frame(); }
        if value <= 0.001 && !self.open && !moving { return div().flex_none(); }
        let tall = *natural.read(cx);
        let measure = canvas(move |b, _, cx| { let h = f32::from(b.size.height); natural.update(cx, |n, cx| if (*n - h).abs() > 0.5 { *n = h; cx.notify(); }); }, |_, _, _, _| {}).absolute().inset_0();
        let inside = div().w_full().flex_none().relative().child((self.what)()).child(measure);
        let all = div().w_full().flex_none().flex().flex_col();
        if value >= 0.999 && !moving { return all.child(inside); }
        // A very long list opens as one that fills the window.
        all.h(px(tall.min(900.0) * value.max(0.0))).overflow_hidden().opacity((value * 1.25 - 0.1).clamp(0.0, 1.0)).child(inside)
    }
}
