//! The lines of the list, two deep as the conversations of Bruh, and the heading of each kind that folds.
use super::{motion::Move, *};
use crate::{feel::{RowLight, row}, speech::tip::tip};
use bruh_core::inbox::{age, signs::Sign};

pub const ROW: f32 = 52.0;
pub const HEADING: f32 = 30.0;

/// The picture of each kind, always in the ink of the words.
pub fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Receipts => "credit-card", Kind::Parcels => "shopping-bag", Kind::Newsletters => "newspaper", Kind::Offers => "tag", Kind::Junk => "trash", Kind::Codes => "key",
        Kind::Notices => "bell-dot", Kind::Seen => "eye", Kind::Working => "cpu", Kind::Chats => "message-circle", Kind::Groups => "users",
    }
}
/// What deserves to be told apart at a glance: an alarm that is still alive, and a code, of use or not any more.
pub fn sign(item: &Item, time: f64, l: &Look) -> Option<(&'static str, Hsla)> {
    if item.group == Some(Kind::Codes) { return Some(("key", if item.stale(time) { l.faint } else { orange_ink(l) })); }
    (item.sign == Some(Sign::Alarm) && item.urgency(time) >= 3).then_some(("shield-alert", l.bad))
}

/// The name of the app a logo is looked up by.
pub fn brand(source: Source, thread: &str) -> &str {
    match source { Source::Mail => "Gmail", Source::Slack => "Slack", Source::IMessage => "Messages", Source::WhatsApp => "WhatsApp", Source::Agents => thread }
}
pub fn mark(source: Source, thread: &str, size: f32, l: &Look) -> Div {
    let tile = crate::links::logo(brand(source, thread), size, l);
    // A white tile is lost on white paper.
    tile.border_1().border_color(l.ink.opacity(0.09))
}

/// Who it is: their picture or their face of dots, with the mark of the app at its corner; for what runs here, its logo.
pub fn portrait(item: &Item, size: f32, l: &Look, cx: &mut Context<Room>) -> AnyElement {
    if item.source == Source::Agents { return mark(item.source, &item.thread, size, l).into_any_element(); }
    let small = (size * 0.44).round();
    div().relative().flex_none().size(px(size))
        .child(super::chat::avatar(&item.who, &item.picture, size, l, cx))
        .child(div().absolute().right(px(-3.0)).bottom(px(-3.0)).child(mark(item.source, "", small, l)))
        .into_any_element()
}

/// The logo of a line: its dot while unread, and the box to choose it under the pointer.
fn face(item: &Item, unread: bool, checked: bool, can_choose: bool, l: &Look, cx: &mut Context<Room>) -> Stateful<Div> {
    let id = item.id.clone();
    let chosen = |d: Div| d.absolute().inset_0().flex().items_center().justify_center().rounded(corner::ROW);
    div().id(SharedString::from(format!("bandeja-face-{}", item.id))).group("ficha").relative().size(px(30.0)).flex_none()
        .child(portrait(item, 30.0, l, cx))
        .when(unread && !checked, |d| d.child(div().absolute().top(px(-3.0)).right(px(-3.0)).size(px(10.0)).rounded_full().bg(orange(l)).border_2().border_color(ground(l))))
        .when(checked, |d| d.child(chosen(div()).bg(l.ink).child(glyph("check", 16.0, l.paper))))
        .when(can_choose, |d| d.cursor_pointer()
            .when(!checked, |d| d.child(chosen(div()).invisible().group_hover("ficha", |s| s.visible()).bg(ground(l)).border_1().border_color(l.ink.opacity(0.35)).child(glyph("check", 16.0, l.soft))))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |room, _, window, cx| { cx.stop_propagation(); super::check(room, std::slice::from_ref(&id), window, cx); })))
}

/// A round button that only shows while the pointer is on its line.
pub fn on_hover(id: SharedString, icon: &str, words: &'static str, l: &Look, run: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static) -> AnyElement {
    let button = crate::feel::stir(id.clone(), div().id(id.clone()).size(px(22.0)).flex_none().rounded_full().flex().items_center().justify_center().cursor_pointer().bg(ground(l)).border_1().border_color(l.ink.opacity(0.1))
        .hover(|d| d.border_color(l.ink.opacity(0.35))).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(glyph(icon, 14.0, l.ink)).on_click(move |e, window, cx| { cx.stop_propagation(); run(e, window, cx) }));
    div().invisible().group_hover("fila", |s| s.visible()).child(tip(SharedString::from(format!("tip {id}")), words).child(button)).into_any_element()
}

/// One thing: from whom and how long ago, and what it says.
#[allow(clippy::too_many_arguments)]
pub fn item(item: &Item, unread: bool, picked: bool, checked: bool, tab: Tab, time: f64, light: &Entity<RowLight>, l: &Look, cx: &mut Context<Room>) -> Stateful<Div> {
    let key = |what: &str| SharedString::from(format!("bandeja-{what}-{}", item.id));
    let can = !item.running;
    let urgent = item.urgency(time) >= 3 && tab == Tab::Needs;
    let who = div().h(px(17.0)).flex().items_center().gap(px(5.0))
        .child(div().min_w_0().truncate().flex_shrink(1.0).text_size(text::BODY).font_weight(if unread { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).child(item.who.clone()))
        .children(sign(item, time, l).map(|(icon, ink)| div().flex_none().child(glyph(icon, 12.0, ink))))
        .when(!item.place.is_empty(), |d| d.child(div().min_w_0().truncate().flex_shrink(3.0).text_size(text::NOTE).text_color(l.faint).child(item.place.clone())))
        .child(div().flex_1())
        // What cannot wait says so with the colour of its time.
        .child(div().flex_none().text_size(text::SMALL).text_color(if urgent { orange_ink(l) } else { l.soft }).whitespace_nowrap().when(can, |d| d.group_hover("fila", |s| s.invisible())).child(age(item.date, time)));
    // A chat message has no subject of its own: the head of its words is not said twice.
    let echo = !item.detail.is_empty() && item.detail.starts_with(item.subject.trim_end_matches('…'));
    let (first, rest) = if echo { (one_line(&item.detail), String::new()) } else { (item.subject.clone(), one_line(&item.detail)) };
    let words = div().h(px(16.0)).flex().items_center().gap(px(6.0)).overflow_hidden().text_size(text::NOTE)
        // The last word was one's own: what became of it.
        .children(item.talk.last().filter(|_| item.source == Source::WhatsApp).and_then(|m| super::chat::fate(m, l.soft)))
        .child(div().flex_none().max_w_full().truncate().text_color(l.ink.opacity(if unread { 0.95 } else { 0.78 })).child(first))
        .when(!rest.is_empty(), |d| d.child(div().flex_1().min_w_0().truncate().text_color(l.soft).child(rest)));
    let ids = vec![item.id.clone()];
    let actions = can.then(|| {
        let (first, second) = (ids.clone(), ids.clone());
        let done = if tab != Tab::Needs {
            on_hover(key("volver"), "rotate-ccw", t!("Devolver a Entrada"), l, cx.listener(move |room, _, _, cx| super::deed(room, &first, Deed::Reopen, cx)))
        } else { on_hover(key("ya"), "archive", t!("Archivar"), l, cx.listener(move |room, _, _, cx| super::deed(room, &first, Deed::Done, cx))) };
        let later = (tab == Tab::Needs).then(|| on_hover(key("despues"), "clock", t!("Ver después"), l, cx.listener(move |room, _, _, cx| super::deed(room, &second, Deed::Later, cx))));
        div().absolute().top(px(5.0)).right(px(8.0)).flex().gap(px(4.0)).children(later).child(done)
    });
    let id = item.id.clone();
    row(light, key("fila")).group("fila").h(px(ROW)).w_full().flex().items_center().gap(px(10.0)).px(px(8.0)).rounded(corner::ROW).cursor_pointer().line_height(px(16.0))
        // What is chosen has a hair of air above and below: two together stay two.
        .relative().when(picked || checked, |d| d.child(div().absolute().left_0().right_0().top(px(1.0)).bottom(px(1.0)).rounded(corner::ROW).bg(l.ink.opacity(0.075))))
        .child(face(item, unread, checked, can, l, cx))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0)).child(who).child(words))
        .children(actions)
        .on_click(cx.listener(move |room, e: &gpui::ClickEvent, window, cx| {
            if can && e.modifiers().secondary(cx) { super::check(room, std::slice::from_ref(&id), window, cx); } else { super::detail::open(room, None, vec![id.clone()], window, cx); }
        }))
}
fn one_line(text: &str) -> String { text.split_whitespace().take(30).collect::<Vec<_>>().join(" ") }

/// The heading of the loose ones, when there are kinds under them.
pub fn yours(l: &Look) -> Div {
    div().h(px(HEADING)).flex_none().flex().items_center().px(px(8.0)).text_size(text::NOTE)
        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(l.ink).child(t!("Para ti")))
}

/// The heading of a kind, as «Hechas» in the list of conversations: it opens and folds, and acts on all of it. `cleanable`, how
/// many of them «Limpiar» would take away; `newest`, when the last one came, so that a folded kind shows that mail keeps coming.
#[allow(clippy::too_many_arguments)]
pub fn kind(kind: Kind, members: &[&Item], count: usize, cleanable: usize, newest: f64, open: bool, picked: bool, tab: Tab, time: f64, light: &Entity<RowLight>, l: &Look, cx: &mut Context<Room>) -> crate::feel::Stir {
    let ids: Vec<String> = members.iter().map(|i| i.id.clone()).collect();
    let key = |what: &str| SharedString::from(format!("bandeja-{what}-{}", kind.key()));
    let (read, all) = (ids.clone(), ids);
    // A section of chats only opens and folds: a hundred conversations are not read or closed at once.
    let together = (!kind.section() && kind != Kind::Working).then(|| on_hover(key("juntos"), "layers", t!("Leer juntos"), l, cx.listener(move |room, _, window, cx| super::detail::open(room, Some(kind), read.clone(), window, cx))));
    let done = (tab == Tab::Needs && !kind.section() && kind != Kind::Working).then(|| on_hover(key("todos"), "archive", t!("Archivar todos"), l, cx.listener(move |room, _, _, cx| super::deed(room, &all, Deed::Done, cx))));
    // Always in sight: what it does is not guessed, and it only opens what it would do.
    let clean = (tab == Tab::Needs && cleanable > 0).then(|| div().id(key("limpiar")).flex_none().h(px(22.0)).flex().items_center().text_color(l.soft).hover(|d| d.text_color(l.ink)).cursor_pointer().child(t!("Limpiar"))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); super::sweep::open_kind(room, kind, cx) })));
    // In the column of the times of the lines, and said as they say it. Chats and what runs now have theirs in each line.
    let when = (newest > 0.0 && !kind.section() && kind != Kind::Working).then(|| div().whitespace_nowrap().text_size(text::SMALL).text_color(l.soft).group_hover("fila", |s| s.invisible()).child(age(newest, time)));
    // The buttons take the place of the time under the pointer, as in the lines: side by side they would leave no room for who wrote.
    let room = match (done.is_some(), together.is_some()) { (true, true) => 48.0, (false, false) => 0.0, _ => 22.0 };
    let end = (when.is_some() || room > 0.0).then(|| div().relative().flex_none().h(px(22.0)).min_w(px(room)).flex().items_center().justify_end().children(when)
        .child(div().absolute().top_0().right_0().flex().gap(px(4.0)).children(done).children(together)));
    crate::feel::stir(key("grupo"), row(light, key("grupo")).group("fila").h(px(HEADING)).w_full().flex().items_center().gap(px(6.0)).px(px(8.0)).rounded(corner::ROW).cursor_pointer().text_size(text::NOTE).line_height(px(15.0))
        .when(picked, |d| d.bg(l.ink.opacity(0.075)))
        .child(div().flex_none().child(glyph(kind_icon(kind), 13.0, l.soft)))
        .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).text_color(l.soft).child(kind.name()))
        // Its last one gone, the heading leaves without saying «0».
        .when(count > 0, |d| d.child(div().flex_none().text_color(l.faint).child(count.to_string())))
        .child(glyph(if open { "chevron-down" } else { "chevron-right" }, 12.0, l.faint))
        .child(div().flex_1().min_w_0().truncate().text_color(l.faint).when(open, |d| d.invisible()).child(bruh_core::inbox::from(members)))
        .children(clean)
        .children(end)
        .on_click(cx.listener(move |room, _, _, cx| super::fold(room, kind, cx))))
}

/// What moves a line: to the side, how much is seen and how much of its height it keeps.
pub fn moved(line: impl IntoElement, frame: Option<(f32, f32, f32)>, tall: f32) -> AnyElement {
    let Some((x, alpha, height)) = frame else { return line.into_any_element() };
    div().h(px(tall * height)).flex_none().w_full().overflow_hidden().child(div().relative().left(px(x)).opacity(alpha).child(line)).into_any_element()
}
pub fn frame(moves: &std::collections::HashMap<String, Move>, clock: &super::motion::Clock, id: &str) -> Option<(f32, f32, f32)> { moves.get(id).map(|m| m.frame(clock)) }
