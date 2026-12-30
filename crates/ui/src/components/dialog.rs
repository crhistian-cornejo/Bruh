//! What opens over a screen: the card itself and the way it is put there.
use crate::{controls::rise, finish::{edge_light, lip}, glass::frosted, theme::{Look, shadow}};
use gpui::{prelude::*, *};

/// The card of glass that opens over a screen or a field, with its hairline, its shadow and the light on its edge. Its width is the
/// caller's.
pub fn sheet(l: &Look) -> Div {
    div().p(px(8.0)).flex().flex_col().gap(px(5.0)).rounded(px(15.0)).border_1().border_color(l.ink.opacity(0.12)).text_color(l.ink)
        .child(frosted(15.0, 1.0, l.paper.l < 0.5, vec![shadow(0.25, 12.0, 4.0)]))
        .child(lip(15.0, -1.0, edge_light(l)))
}

type Leave = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;
enum Height { Top(Pixels), Middle }

/// A card over the whole window: what is behind darkens and stops answering, a click out of the card closes it and it comes in from
/// a little below.
#[derive(IntoElement)]
pub struct Dialog { id: SharedString, card: AnyElement, height: Height, dim: f32, air: f32, floats: bool, leave: Option<Leave> }
impl Dialog {
    /// Under the header. How wide and how tall it may be is said in the card.
    pub fn new<E: IntoElement + Styled + 'static>(id: impl Into<SharedString>, card: E, cx: &App) -> Dialog {
        let id = id.into();
        Dialog { card: rise(id.clone(), card, cx), id, height: Height::Top(px(56.0)), dim: 0.18, air: 20.0, floats: true, leave: None }
    }
    /// For who holds the movement, because its card also has a way out: `part` is how far in it is, from 0 to 1. It is drawn in its
    /// place, under what floats over all.
    pub fn held<E: IntoElement + Styled + 'static>(id: impl Into<SharedString>, card: E, part: f32, dim: f32) -> Dialog {
        let card = card.relative().top(px((1.0 - part) * 10.0)).opacity(part).into_any_element();
        Dialog { id: id.into(), card, height: Height::Middle, dim: dim * part, air: 14.0, floats: false, leave: None }
    }
    /// How far from the top it is.
    pub fn top(mut self, top: Pixels) -> Dialog { self.height = Height::Top(top); self }
    pub fn middle(mut self) -> Dialog { self.height = Height::Middle; self }
    /// How dark what is behind gets.
    pub fn dim(mut self, how: f32) -> Dialog { self.dim = how; self }
    /// A click out of it. Without this, what is behind stays as it is and keeps answering.
    pub fn on_leave(mut self, then: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static) -> Dialog { self.leave = Some(Box::new(then)); self }
}
impl RenderOnce for Dialog {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Dialog { id, card, height, dim, air, floats, leave } = self;
        // One that closes nothing goes under those that do.
        let order = if leave.is_some() { 4 } else { 3 };
        let behind = leave.map(|leave| div().id(SharedString::from(format!("{id}-ground"))).absolute().inset_0().occlude().bg(black().opacity(dim)).on_mouse_down(MouseButton::Left, leave));
        let place = match height {
            Height::Top(top) => div().absolute().left_0().right_0().top(top).px(px(air)).flex().justify_center(),
            Height::Middle => div().absolute().inset_0().p(px(air)).flex().items_center().justify_center(),
        };
        let all = div().absolute().inset_0().children(behind).child(place.child(card));
        if floats { deferred(all).with_priority(order).into_any_element() } else { all.into_any_element() }
    }
}
