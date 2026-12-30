//! The chat over the canvas when it has the whole window: the small chat of always, in its card. Closed, only its emblem stays.
use super::{view::{floating, hover}, *};
use crate::{room::Room, sides::geometry, speech::Edge, stage};

/// The card and the air around it.
pub const WIDE: f32 = 380.0;
pub const AIR: f32 = 12.0;
const TALL: f32 = 640.0;
/// With nothing said yet it only holds the greeting and the field.
const SHORT: f32 = 340.0;
/// From here the tools fit beside it.
const BESIDE: f32 = 960.0;
const EMBLEM: f32 = 44.0;

/// With less than this beside it, what is on the canvas goes under it.
const STRIP: f32 = 260.0;
/// The row of tools, when it goes over it.
const ROW: f32 = 56.0;

/// What it takes of the left of a surface of this width: what is on the canvas is framed in the rest.
pub fn takes(room: &Room, wide: f32) -> f32 { if hosts(room) && !room.parts.canvas.hushed && wide >= WIDE + AIR + STRIP { WIDE + AIR } else { 0.0 } }
/// The same for the tools, which go over it when they do not fit beside it.
pub fn pushes(room: &Room, wide: f32) -> f32 { if wide >= BESIDE { takes(room, wide) } else { 0.0 } }

/// Closes the card into its emblem, or opens it again.
pub fn hush(room: &mut Room, _: &mut Window, cx: &mut Context<Room>) { room.parts.canvas.hushed = !room.parts.canvas.hushed; cx.notify(); }

pub fn draw(room: &mut Room, wide: f32, left: f32, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if !hosts(room) { return None; }
    let place = div().absolute().left(px(left + AIR)).bottom(px(AIR));
    if room.parts.canvas.hushed {
        let emblem = crate::card::emblem(room);
        let face = hover("canvas-chat-open", t!("Mostrar la conversación"), "", Edge::Leading, cx, move |s| div().size(px(EMBLEM)).flex().items_center().justify_center().child(img(emblem.clone()).size(px(28.0 * s))))
            .click(cx.listener(|room, _, window, cx| hush(room, window, cx))).done();
        return Some(place.child(floating(EMBLEM / 2.0, cx).occlude().child(face)).into_any_element());
    }
    let chat = room.front();
    let bare = crate::card::bare(room, chat.as_deref());
    let high = (f32::from(window.viewport_size().height) - geometry::HEAD - 8.0 - AIR - if wide < BESIDE { ROW } else { 0.0 }).min(if bare { SHORT } else { TALL });
    let card = crate::card::small(room, chat.as_deref(), window, cx);
    Some(place.child(floating(stage::geometry::corner(), cx).w(px(WIDE.min(wide - 2.0 * AIR))).h(px(high)).overflow_hidden().occlude().child(card)).into_any_element())
}
