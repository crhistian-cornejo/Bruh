//! The surroundings of a divided chat. There is no column to give them, so they float over their own thread, and they come out of
//! their button and go back to it as the menu of what is still running does: the same smoke, with the rows riding on it.
use super::super::*;
use crate::{feel::Moving, sides::geometry::PLACE, typing::menu::{GENIE_IN, GENIE_OUT, Lamp, Rect, smoke}};
use std::cell::Cell;

const AIR: f32 = 8.0;
const GAP: f32 = 6.0;

#[derive(Default)]
pub struct Lantern {
    pub open: bool,
    /// How far out of the button they are.
    out: Moving,
    /// The button, where it was last drawn.
    pub neck: Rc<Cell<Bounds<Pixels>>>,
    /// How tall what they say is. Nothing comes out before it is known.
    tall: Rc<Cell<f32>>,
}
impl Lantern {
    /// Where they are now. `false` once there is nothing left to move.
    pub fn tick(&mut self, may: bool, still: bool) -> bool {
        self.open &= may;
        let goal = if self.open && self.tall.get() > 0.0 { 1.0 } else { 0.0 };
        if still || !may { self.out.jump(goal) } else { self.out.ease(goal, if goal > 0.5 { GENIE_IN } else { GENIE_OUT }, |t| t) }
        self.out.moving() || self.open && goal < 0.5
    }
}

/// A row carried by the smoke: at its height and from its edge, cut where the smoke ends.
struct Riding { on: Option<(Lamp, Rect)>, inside: AnyElement }
impl Element for Riding {
    type RequestLayoutState = ();
    type PrepaintState = Option<Bounds<Pixels>>;
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> { None }
    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        (self.inside.request_layout(window, cx), ())
    }
    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, b: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) -> Self::PrepaintState {
        let Some((lamp, card)) = self.on else { self.inside.prepaint(window, cx); return None };
        let (middle, high) = (f32::from(b.center().y), f32::from(b.size.height));
        let y = lamp.top + (middle - card.y) / card.h.max(1.0) * (lamp.bottom - lamp.top);
        let (left, right) = lamp.sides(y);
        let (top, bottom) = ((y - high / 2.0).max(lamp.top), (y + high / 2.0).min(lamp.bottom));
        let cut = Bounds::new(point(px(left), px(top)), size(px((right - left).max(0.0)), px((bottom - top).max(0.0))));
        window.with_content_mask(Some(ContentMask { bounds: cut, ..Default::default() }), |window| {
            window.with_element_offset(point(px(left - card.x), px(y - middle)), |window| self.inside.prepaint(window, cx));
        });
        Some(cut)
    }
    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), cut: &mut Self::PrepaintState, window: &mut Window, cx: &mut App) {
        window.with_content_mask(cut.map(|bounds| ContentMask { bounds, ..Default::default() }), |window| self.inside.paint(window, cx));
    }
}

impl Room {
    pub(crate) fn toggle_lantern(&mut self, cx: &mut Context<Self>) {
        let s = &mut self.parts.sides.lantern;
        s.open = !s.open;
        cx.notify();
    }
    /// Over the thread that has the keyboard and never out of it: what is under it may be a page of the browser, which covers all.
    pub(crate) fn lantern(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let s = &self.parts.sides.lantern;
        let (p, neck, tall) = (s.out.value().clamp(0.0, 1.0), s.neck.get(), s.tall.clone());
        if !s.open && p <= 0.001 || f32::from(neck.size.width) <= 0.0 { return None; }
        let l = Look::of(cx);
        let area = self.parts.card.menus.bounds();
        let (left, right, end) = (f32::from(area.left()), f32::from(area.right()), f32::from(area.bottom()));
        let w = PLACE.min(right - left - 2.0 * AIR).max(0.0);
        let y = f32::from(neck.bottom()) + GAP;
        let card = Rect { x: right - AIR - w, y, w, h: tall.get().min(end - AIR - y).max(0.0) };
        let moving = p < 1.0 && !cx.reduce_motion();
        let lamp = Lamp::new(card, Rect { x: neck.left().into(), y: neck.top().into(), w: neck.size.width.into(), h: neck.size.height.into() }, p);
        // The words are seen once there is somewhere to read them.
        let seen = if !moving { p } else { (((lamp.bottom - lamp.top).max(0.0) / card.h.max(1.0) - 0.35) / 0.55).clamp(0.0, 1.0) };
        let head = div().h(px(30.0)).flex_none().px(px(8.0)).flex().items_center().text_size(px(13.0)).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Entorno")).into_any_element();
        let rows = std::iter::once(head).chain(self.surrounding_rows(window, cx)).map(|inside| Riding { on: moving.then_some((lamp, card)), inside });
        let measured = canvas(move |b, window, _| {
            let now = f32::from(b.size.height);
            if (tall.replace(now) - now).abs() > 0.5 { window.request_animation_frame(); }
        }, |_, _, _, _| {}).absolute().inset_0();
        let body = div().id("lantern-rows").size_full().overflow_y_scroll()
            .child(div().relative().flex().flex_col().px(px(8.0)).pt(px(7.0)).pb(px(9.0)).opacity(seen).child(measured).children(rows));
        let plate = if moving { div() } else { floating(&l, 14.0, 0.11).shadow(crate::finish::seated(crate::look::shadow(0.2, 12.0, 4.0))) };
        let plate = plate.id("lantern").absolute().left(px(card.x)).top(px(card.y)).w(px(card.w)).h(px(card.h)).occlude().text_color(l.ink).child(body)
            .on_mouse_down_out(cx.listener(|room, e: &MouseDownEvent, _, cx| {
                let s = &mut room.parts.sides.lantern;
                // The button closes them by itself.
                if s.open && !s.neck.get().contains(&e.position) { s.open = false; cx.notify(); }
            }));
        Some(div().absolute().inset_0().children(moving.then(|| smoke(lamp, &l))).child(plate).into_any_element())
    }
}
