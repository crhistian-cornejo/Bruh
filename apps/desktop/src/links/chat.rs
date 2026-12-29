//! What the conversation shows of them: the chosen one in the welcome and the name over an answer. The rest is in `dock`.
use super::logo;
use crate::{look::*, room::Room};
use bruh_core::model::Item;
use gpui::{prelude::*, *};

/// With one chosen, the welcome says which and for how long.
pub fn welcome_chosen(room: &Room, cx: &App) -> Option<AnyElement> {
    let l = Look::of(cx);
    let chosen = room.parts.links.chosen.as_ref()?;
    Some(div().flex().flex_col().gap(px(10.0))
        .child(div().flex().items_center().gap(px(9.0)).child(logo(&chosen.name, 30.0, &l)).child(div().text_size(px(17.0)).line_height(px(22.0)).font_weight(FontWeight::BOLD).child(chosen.name.clone())))
        .when(room.notice.is_none(), |d| d.child(div().text_color(l.soft).child(t!("Bruh consultará esta app solo para tu próximo mensaje."))))
        .into_any_element())
}
/// The app an answer asked, over its words, when there is nothing else that says it.
pub fn answered(item: &Item, cx: &App) -> Option<Div> {
    let source = item.source.as_ref().filter(|s| s.id != "local.flow")?;
    Some(div().flex().items_center().gap(px(5.0)).child(logo(&source.name, 15.0, &Look::of(cx))).child(div().text_size(px(10.0)).line_height(px(13.0)).font_weight(FontWeight::BOLD).child(source.name.clone())))
}
