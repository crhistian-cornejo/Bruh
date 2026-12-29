//! The card over the field that says a chat with no folder is about a project: that it works there already, when the user named it, or
//! whether to, when it is the agent who ended up in it. What it finds is in `bruh_core::spaces`.
use crate::{look::*, room::Room};
use bruh_core::model::{Found, Space};
use gpui::{prelude::*, *};
use std::{collections::HashMap, path::Path};

#[derive(Default)]
pub struct State {
    /// The branch each folder is in, by the message that brought it here, and whether a worktree can be made of it. It is asked to
    /// git away from the window.
    seen: HashMap<String, Option<(String, bool)>>,
}

/// What there is to say, while it is still about the last thing said.
fn told(room: &Room) -> Option<(String, Space, Option<String>)> {
    let id = room.chat.clone()?;
    room.of(|c| {
        let s = c.space.clone().filter(|s| s.how != Found::Told)?;
        let last = if s.how == Found::Offer { c.items.last() } else { c.items.iter().rev().find(|i| i.mine) }?;
        (last.id == s.item).then(|| (id, s, c.copy.as_ref().map(|k| k.branch.clone())))
    }).flatten()
}
fn place(room: &mut Room, s: &Space, cx: &mut Context<Room>) -> Option<(String, bool)> {
    if let Some(known) = room.parts.spaces.seen.get(&s.item) { return known.clone(); }
    room.parts.spaces.seen.insert(s.item.clone(), None);
    let (key, path) = (s.item.clone(), s.path.clone());
    cx.spawn(async move |this, cx| {
        let found = cx.background_executor().spawn(async move {
            let can = bruh_core::worktree::answer("can", &serde_json::json!({"folder": path})).is_ok_and(|v| v == true);
            (bruh_core::git::branch(Path::new(&path)), can)
        }).await;
        let _ = this.update(cx, |room, cx| { room.parts.spaces.seen.insert(key, Some(found)); cx.notify(); });
    }).detach();
    None
}

/// The card. `wide` is what the field measures, or 0 before it is known.
pub fn card(room: &mut Room, wide: f32, cx: &mut Context<Room>) -> Option<AnyElement> {
    let (chat, s, copy) = told(room)?;
    let (branch, can) = place(room, &s, cx).unwrap_or_default();
    let l = Look::of(cx);
    let narrow = wide > 0.0 && wide < 560.0;
    let (name, live, offer) = (crate::remote::name_of(&s.path), room.live(), s.how == Found::Offer);
    let title = match s.how { Found::Offer => tf!("¿Usar «{name}» como proyecto?", name = name), Found::Made => tf!("Proyecto nuevo: «{name}»", name = name), _ => tf!("Ahora trabajo en «{name}»", name = name) };
    let note = match (&s.how, copy) {
        (Found::Offer, _) if branch.is_empty() => t!("Encontré ahí lo que buscabas.").to_owned(),
        (Found::Offer, _) => tf!("Lo encontré ahí, rama {branch}", branch = branch),
        (_, Some(branch)) => tf!("En un worktree nuevo, rama {branch}", branch = branch),
        (Found::Made, _) => t!("Lo que haga se guarda en esa carpeta.").to_owned(),
        _ if branch.is_empty() => t!("En tu carpeta").to_owned(),
        _ => tf!("En tu carpeta, rama {branch}", branch = branch),
    };
    let tile = div().size(px(36.0)).flex_none().flex().items_center().justify_center().rounded(corner::ROW).bg(l.ink.opacity(0.07)).child(glyph(if s.how == Found::Made { "folder-plus" } else { "folder-open" }, 20.0, l.ink));
    let words = div().flex_1().min_w_0().flex().flex_col()
        .child(div().text_size(text::BODY).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).map(|d| if narrow { d } else { d.truncate() }).child(title))
        .child(div().text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).map(|d| if narrow { d } else { d.truncate() }).child(note));
    let hush = { let chat = chat.clone(); move |room: &mut Room, _: &ClickEvent, _: &mut Window, cx: &mut Context<Room>| { room.desk.hush_space(&chat); cx.notify(); } };
    let take = |apart: bool| { let chat = chat.clone(); move |room: &mut Room, _: &ClickEvent, _: &mut Window, cx: &mut Context<Room>| { let done = room.desk.take_space(&chat, apart); room.say(done, cx); } };
    let buttons = div().flex_none().flex().flex_wrap().items_center().justify_end().gap(px(6.0)).map(|d| if offer {
        d.child(button("space-no", t!("Ahora no"), false, cx).on_click(cx.listener(hush)))
            .when(can, |d| d.child(button("space-apart", t!("En un worktree"), false, cx).on_click(cx.listener(take(true)))))
            .child(button("space-here", t!("En tu carpeta"), true, cx).on_click(cx.listener(take(false))))
    } else {
        let undo = chat.clone();
        // While it works there the folder is not taken from under it.
        d.when(!live, |d| d.child(button("space-undo", t!("Deshacer"), false, cx).on_click(cx.listener(move |room, _, _, cx| { let done = room.desk.undo_space(&undo); if done.is_ok() { room.body.chimes.play(bruh_system::chime::Chime::Undo); } room.say(done, cx); }))))
            .child(button("space-ok", t!("Entendido"), true, cx).on_click(cx.listener(hush)))
    });
    let head = div().flex().items_center().gap(px(10.0)).min_w_0().child(tile).child(words);
    let card = div().p(px(10.0)).rounded(corner::PANEL).bg(crate::scenery::field(0.06, cx)).border_1().border_color(l.ink.opacity(0.10))
        .map(|d| if narrow { d.flex().flex_col().gap(px(8.0)).child(head).child(buttons) } else { d.child(head.child(buttons)) });
    Some(rise(SharedString::from(format!("space-{}", s.item)), card, cx))
}

/// Of the script: `space offer|set|made /path` puts the card on the open conversation.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, cx: &mut Context<Room>) -> bool {
    if what != "space" { return false; }
    let (how, path) = rest.split_once(' ').unwrap_or((rest, ""));
    let how = match how { "offer" => Found::Offer, "made" => Found::Made, _ => Found::Set };
    let Some(id) = room.chat.clone() else { return true };
    room.desk.edit(&id, |c| {
        let item = if how == Found::Offer { c.items.last() } else { c.items.iter().rev().find(|i| i.mine) }.map(|i| i.id.clone()).unwrap_or_default();
        if how != Found::Offer { c.project = Some(path.into()); }
        c.space = Some(Space { path: path.into(), item, how, ..Space::default() });
    });
    cx.notify();
    true
}
