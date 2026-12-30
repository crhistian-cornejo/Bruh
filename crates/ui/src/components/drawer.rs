//! What folds.
use crate::motion::{Moving, fold};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};

/// Like a drawer: what is in it stays still and keeps its size, and what changes is how much of it is seen. What is around goes with it.
/// It is only there while something of it shows, so a closed one costs nothing.
pub fn drawer(id: impl Into<ElementId>, open: bool, what: impl FnOnce(&mut Window, &mut App) -> AnyElement + 'static) -> Drawer { Drawer { id: id.into(), open, what: Box::new(what) } }
#[derive(IntoElement)]
pub struct Drawer { id: ElementId, open: bool, what: Box<dyn FnOnce(&mut Window, &mut App) -> AnyElement> }
impl RenderOnce for Drawer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Born open, it does not play its opening.
        let share = window.use_keyed_state(self.id.clone(), cx, |_, _| Moving::new(if self.open { 1.0 } else { 0.0 }));
        let still = cx.reduce_motion();
        let (value, moving) = share.update(cx, |s, _| { let goal = if self.open { 1.0 } else { 0.0 }; if still { s.jump(goal) } else { s.to(goal, fold(self.open)) } (s.value(), s.moving()) });
        if moving { window.request_animation_frame(); }
        if value <= 0.001 && !self.open { return div().into_any_element(); }
        let inside = (self.what)(window, cx);
        // How tall it all is, as last seen. Kept from one frame to the next: it cannot be asked while the window lays out.
        let tall = window.use_keyed_state(ElementId::Name(format!("tall {:?}", self.id).into()), cx, |_, _| Rc::new(Cell::new(0.0f32))).read(cx).clone();
        if value >= 0.999 && !moving { return div().w_full().flex_none().on_children_prepainted(move |all, _, _| if let Some(b) = all.first() { tall.set(f32::from(b.size.height)) }).child(inside).into_any_element(); }
        // It is laid out by itself while it moves: without this, a column takes only what its words need and widens all at once at the end.
        let inside = div().w_full().child(inside).into_any_element();
        div().w_full().flex_none().opacity((value * 1.25 - 0.1).clamp(0.0, 1.0)).child(Cut { share: value.max(0.0), inside, tall }).into_any_element()
    }
}
/// Shows only a share of the height of what it holds, from the top.
struct Cut { share: f32, inside: AnyElement, tall: Rc<Cell<f32>> }
impl Element for Cut {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> { None }
    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        // A very long list opens as one that fills the window.
        style.size.height = px(self.tall.get().min(900.0) * self.share).into();
        style.flex_shrink = 0.0;
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, b: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        let all = f32::from(self.inside.layout_as_root(size(AvailableSpace::Definite(b.size.width), AvailableSpace::MinContent), window, cx).height);
        if (all - self.tall.get()).abs() > 0.5 { self.tall.set(all); window.request_animation_frame(); }
        window.with_content_mask(Some(ContentMask { bounds: b, ..Default::default() }), |window| self.inside.prepaint_at(b.origin, window, cx));
    }
    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, b: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        window.with_content_mask(Some(ContentMask { bounds: b, ..Default::default() }), |window| self.inside.paint(window, cx));
    }
}
