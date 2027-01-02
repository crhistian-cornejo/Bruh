//! What a conversation of the bar is, beside it while the pointer rests on its row: who answers it, its whole name and where it works.
//! It only tells, as the card of an agent does (`crew::about`), and comes and goes as that one.
use super::*;
use crate::{crew::{about, model_name}, sides::list::{ago, place}};
use bruh_core::model::now;

const WIDE: f32 = 300.0;

/// The pointer came over a row, or left it.
pub(super) fn over(room: &mut Room, id: &str, on: bool, cx: &mut Context<Room>) {
    if !crate::interface::new() { return; }
    about::rest(room, |room| &mut room.parts.sides.about, id, on, cx);
}
/// It was pressed or carried: what it is is no longer the question.
pub(super) fn hush(room: &mut Room, cx: &mut Context<Room>) { room.parts.sides.about.clear(); cx.notify(); }
/// Says where the row is, in the row under the pointer.
pub(super) fn spot(room: &Room) -> AnyElement { room.parts.sides.about.spot() }

/// Out of the window the pointer moves no more for it, and the row never hears that it left.
fn gate(cx: &mut Context<Room>) -> AnyElement {
    let me = cx.weak_entity();
    canvas(|_, _, _| {}, move |_, _, window, _| window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
        if phase != DispatchPhase::Capture { return; }
        let _ = me.update(cx, |room, cx| if room.parts.sides.about.up() { room.parts.sides.hot = None; hush(room, cx); });
    })).absolute().size_0().into_any_element()
}

pub(super) fn card(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if !room.parts.sides.about.up() { return None; }
    if crate::typing::menu::is_open(cx) || cx.has_active_drag() { room.parts.sides.about.clear(); }
    let (id, at, t) = room.parts.sides.about.place(window, cx)?;
    let entries = room.parts.sides.rail_cache.borrow().entries.clone();
    let inside = entries.iter().find(|e| e.id == id).map(|e| face(e, cx));
    Some(div().absolute().size_0().child(gate(cx)).children(inside.map(|face| about::beside(at, t, face))).into_any_element())
}

fn face(e: &Entry, cx: &App) -> Div {
    let l = Look::of(cx);
    let fact = |icon: &'static str, words: String| div().min_w_0().flex().items_center().gap(px(5.0)).child(glyph(icon, 12.5, l.soft)).child(div().min_w_0().truncate().child(words));
    // In its own copy the branch is what tells it from the rest; otherwise it works in the folder itself.
    let (sign, works) = match &e.branch { Some(branch) => ("git-branch", branch.clone()), None => ("laptop", crate::typing::places::here().to_owned()) };
    floating(&l, 12.0, 0.1).w(px(WIDE)).px(px(14.0)).py(px(12.0)).flex().flex_col().gap(px(7.0)).shadow(vec![shadow(0.12, 16.0, 5.0)])
        .text_size(text::NOTE).line_height(px(17.0)).text_color(l.soft)
        .child(div().flex().items_center().gap(px(7.0))
            .children(e.client.map(|c| crate::speech::brand::maker(Some(c), &e.model, 14.0)))
            .child(div().flex_1().min_w_0().truncate().children(e.client.map(|c| model_name(c, &e.model))))
            .child(div().flex_none().h(px(18.0)).px(px(6.0)).flex().items_center().rounded(corner::SMALL).bg(l.ink.opacity(0.06)).text_size(text::SMALL).child(ago(e.updated, now()))))
        .child(div().text_size(text::BODY).line_height(px(19.0)).font_weight(FontWeight::MEDIUM).text_color(l.ink).line_clamp(3).text_ellipsis().child(e.title.clone()))
        .child(div().flex().items_center().gap(px(14.0)).child(fact(if e.project.is_some() { "folder" } else { "folder-dashed" }, place(e.project.as_deref()))).child(fact(sign, works)))
}
