//! The helpers of a conversation hanging from its line in the bar (`CrewFold` and `RailHelpers` in `HelperViews.swift`).
use super::{bits, helpers::{self, Seen}};
use crate::{feel::{RowLight, drawer, row}, look::*, room::{Room, Side}, speech::{brand, chevron, shimmer, tip::tip}};
use bruh_core::crew::helpers::State as Work;
use gpui::{prelude::*, *};

const FOLDED: &str = "crews.folded";

/// The ones at work and, in the open conversation, those of its last answer that had some.
fn of(room: &Room, chat: &str) -> Vec<Seen> {
    let open = room.chat.as_deref() == Some(chat);
    room.desk.read(|s| {
        let live: Vec<Seen> = s.crew.helpers.of(chat).iter().map(|h| helpers::seen(h, s.approvals.iter().any(|a| a.id.starts_with(&format!("{}{}/", bruh_core::crew::helpers::PASS, h.id))))).collect();
        if !live.is_empty() || !open { return live; }
        let last = s.chat(chat).and_then(|c| c.items.iter().rev().find(|i| !i.helpers.is_empty()));
        last.map_or_else(Vec::new, |i| i.helpers.iter().map(helpers::past).collect())
    })
}
fn folded(room: &Room, chat: &str) -> bool { room.body.prefs.get::<Vec<String>>(FOLDED).is_some_and(|all| all.iter().any(|c| c == chat)) }
fn flip(room: &mut Room, chat: &str, cx: &mut Context<Room>) {
    let mut all: Vec<String> = room.body.prefs.get(FOLDED).unwrap_or_default();
    match all.iter().position(|c| c == chat) { Some(at) => { all.remove(at); } None => all.push(chat.into()) }
    let from = all.len().saturating_sub(60);
    room.body.prefs.set(FOLDED, all.split_off(from));
    cx.notify();
}

/// The button on the line that folds them: folded, it says which models they are.
pub fn fold(room: &Room, chat: &str, cx: &mut Context<Room>) -> Option<AnyElement> {
    let all = of(room, chat);
    if all.is_empty() { return None; }
    let l = Look::of(cx);
    let shut = folded(room, chat);
    let id = chat.to_owned();
    let says = if shut { tf!("Mostrar los agentes: {}", all.iter().map(|h| h.name.as_str()).collect::<Vec<_>>().join(", ")) } else { t!("Plegar los agentes").into() };
    let key = SharedString::from(format!("crew-fold-{chat}"));
    let button = div().id(key.clone()).h(px(15.0)).flex_none().flex().items_center().gap(px(4.0)).cursor_pointer().text_color(l.ink.opacity(0.5)).hover(move |d| d.text_color(l.ink.opacity(0.9)))
        .when(shut, |d| d.child(helpers::logos(&all, 15.0, 9.5, cx)).when(all.len() > 3, |d| d.child(div().text_size(px(10.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(format!("+{}", all.len() - 3)))))
        .child(div().w(px(12.0)).flex().justify_center().child(chevron(SharedString::from(format!("crew-chevron-{chat}")), !shut, 8.0, l.soft, -90.0, 0.0)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); flip(room, &id, cx) }));
    Some(tip(SharedString::from(format!("tip {key}")), says).child(button).into_any_element())
}

/// Their lines, further in and joined to the conversation by a thin line.
pub fn under(room: &mut Room, chat: &str, above: AnyElement, light: &Entity<RowLight>, cx: &mut Context<Room>) -> AnyElement {
    let all = of(room, chat);
    if all.is_empty() { return above; }
    let l = Look::of(cx);
    let looking = room.side == Some(Side::Helper) || matches!(room.parts.crew.at, super::At::Helper(_));
    let (ink, last) = (l.ink.opacity(0.16), all.len() - 1);
    let lines: Vec<AnyElement> = all.iter().enumerate().map(|(n, h)| {
        let id = SharedString::from(format!("hang-{}", h.id));
        let on = looking && room.parts.crew.helper.as_deref() == Some(h.id.as_str());
        let working = h.state == Work::Working;
        let (open, talk) = (h.id.clone(), chat.to_owned());
        let tall = if working { 36.0 } else { 25.0 };
        // The same short clock at work and done: the line is narrow and the name needs the room.
        let time = if working { bits::elapsed(h.started).into_any_element() } else { div().child(bits::clock(h.seconds)).into_any_element() };
        let head = div().flex().items_center().gap(px(6.0))
            .child(div().flex_1().min_w_0().truncate().text_size(px(11.5)).line_height(px(14.0)).font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).child(h.name.clone()))
            .child(div().flex_none().text_size(px(10.5)).text_color(l.faint).child(time))
            .child(helpers::mark_shape(&h.id, &h.state, h.asking, crate::speech::matrix::Shape::from_doing(&h.doing), cx));
        // What it is doing takes the whole width under them. It has to be a row for the words to give way and fade.
        let words = div().flex_1().min_w_0().flex().flex_col().gap(px(1.0)).child(head)
            .when(working, |d| d.child(div().flex().min_w_0().overflow_hidden().text_size(px(10.5)).line_height(px(13.0)).text_color(l.soft).child(shimmer(h.doing.clone()))));
        let line = row(light, id.clone()).h(px(tall)).flex_none().flex().items_center().gap(px(7.0)).pl(px(5.0)).pr(px(7.0)).rounded(px(9.0)).cursor_pointer()
            .when(on, |d| d.bg(l.ink.opacity(0.09))).active(move |s| s.bg(l.ink.opacity(0.12))).when(!on && !working, |d| d.text_color(l.ink.opacity(0.75)))
            .child(div().w(px(15.0)).flex_none().flex().justify_center().child(brand::maker(Some(h.engine.client), &h.engine.model, 13.0)))
            .child(words)
            .on_click(cx.listener(move |room, _, window, cx| {
                if room.chat.as_deref() != Some(talk.as_str()) { room.show(Some(talk.clone()), window, cx); }
                helpers::open(room, open.clone(), window, cx);
            }));
        let says = format!("{}\n{}", helpers::profile(&h.engine), h.task.chars().take(180).collect::<String>());
        // Each hangs from the line by a branch of its own, and the line ends with the last one.
        let bend = tall / 2.0;
        div().relative()
            .child(div().absolute().left(px(-10.0)).top_0().h(px(bend)).w(px(9.0)).border_l_1().border_b_1().rounded_bl(px(6.0)).border_color(ink))
            .when(n < last, |d| d.child(div().absolute().left(px(-10.0)).top(px(bend - 5.0)).bottom_0().w(px(1.0)).bg(ink)))
            .child(tip(SharedString::from(format!("tip {id}")), says).child(line)).into_any_element()
    }).collect();
    let shown = !folded(room, chat);
    let tree = drawer(SharedString::from(format!("hang-{chat}")), shown, move |_, _| {
        div().relative().pl(px(26.0)).pb(px(3.0)).flex().flex_col().children(lines).into_any_element()
    });
    // A drawer may be as small as nothing, so the column must not be squeezed by a long list.
    div().flex_none().flex().flex_col().child(above).child(tree).into_any_element()
}
