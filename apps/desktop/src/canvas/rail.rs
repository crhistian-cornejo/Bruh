//! The canvases in the bar at the left (`RailBoards` and `BoardRow` in `Rail.swift`, `BoardLine` in `RailLines.swift`).
use crate::{feel::{row as lit_row, rows as lit}, look::{Chevron, Look, TextField, corner, drawer, glyph, text}, room::{Room, Side}, sides::{geometry::{APART, EDGE, PAIR, PART, ROW}, action, list::{ago, fold, place}}, speech::{Edge, tip}, typing::menu::{self, Entry}};
use bruh_core::{board::store::{self, Card}, model::now};
use gpui::{prelude::*, *};

/// How many show at first.
const FEW: usize = 3;

fn open(room: &Room) -> Option<&str> {
    let s = room.parts.canvas.studio.as_ref()?;
    (room.side == Some(Side::Canvas)).then_some(s.board.id.as_str())
}
fn pieces(n: usize) -> String { if n == 1 { t!("1 pieza").into() } else { tf!("{n} piezas", n = n) } }
/// The ones a search or a list of a project has to show.
pub fn found(room: &Room, query: &str) -> Vec<Card> {
    let q = fold(query.trim());
    if q.is_empty() { return loose(room); }
    room.parts.canvas.cards.iter().filter(|c| fold(&c.title).contains(&q) || c.project.is_some() && fold(&place(c.project.as_deref())).contains(&q)).cloned().collect()
}
/// Those of no conversation. The one of a conversation is in its row, not in one of its own.
fn loose(room: &Room) -> Vec<Card> {
    let taken: std::collections::HashSet<String> = room.desk.read(|s| s.chats.iter().filter_map(|c| c.canvas.as_ref().map(|k| k.board.clone())).collect());
    room.parts.canvas.cards.iter().filter(|c| !taken.contains(&c.id)).cloned().collect()
}
/// What is done with one from its own menu.
fn choices(me: WeakEntity<Room>, id: String) -> Vec<Entry> {
    let (a, b, c, one, two) = (me.clone(), me.clone(), me, id.clone(), id.clone());
    vec![Entry::row(t!("Abrir"), move |window, cx| { let _ = a.update(cx, |room, cx| super::open_board(room, &id, window, cx)); }).sf("square.on.circle", "shapes"),
        Entry::row(t!("Cambiar nombre"), move |window, cx| { let _ = c.update(cx, |room, cx| super::name_start(room, &two, window, cx)); }).sf("pencil", "pencil"),
        Entry::row(t!("Mover a la papelera"), move |_, cx| { let _ = b.update(cx, |room, cx| super::throw_away(room, &one, cx)); }).sf("trash", "trash")]
}
fn asked(cx: &mut Context<Room>, id: &str) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    let (me, id) = (cx.entity().downgrade(), id.to_owned());
    move |e, window, cx| { cx.stop_propagation(); menu::open(choices(me.clone(), id.clone()), Bounds::new(e.position, size(px(1.0), px(1.0))), true, window, cx); }
}

/// The field in the place of its row, as tall as it was.
fn writing(room: &Room, id: &str, tall: f32, cx: &mut Context<Room>) -> Option<AnyElement> {
    if !super::naming(room, id) { return None; }
    let field = room.parts.sides.rename.clone()?;
    Some(TextField::new(&field, cx).h(px(tall)).flex_none().mb(px(1.0)).px(px(EDGE)).font_weight(FontWeight::MEDIUM)
        .on_escape(cx.listener(|room, _, _, cx| { room.parts.sides.renaming = None; cx.notify(); })).into_any_element())
}

/// One of them among the conversations of its project, or among what a search finds.
pub fn line(room: &mut Room, card: &Card, light: &Entity<crate::feel::RowLight>, cx: &mut Context<Room>) -> AnyElement {
    if let Some(field) = writing(room, &card.id, ROW, cx) { return field; }
    let l = Look::of(cx);
    let on = open(room) == Some(card.id.as_str());
    let spot = SharedString::from(format!("board-line-{}", card.id));
    // The light of the list goes from row to row: this one takes it too.
    let hot = light.read(cx).on(&spot);
    let when = ago(card.updated, now());
    let help = tf!("Lienzo con {pieces}, {when}", pieces = if card.count == 1 { t!("una pieza").into() } else { pieces(card.count) }, when = if now() - card.updated < 60.0 { t!("ahora mismo").into() } else { tf!("hace {when}", when = when) });
    let id = card.id.clone();
    let row = crate::feel::stir(spot.clone(), lit_row(light, spot.clone()).h(px(ROW)).flex_none().mb(px(1.0)).flex().items_center().gap(px(6.0)).px(px(EDGE)).rounded(corner::ROW).cursor_pointer()
        .when(on, |d| d.bg(l.ink.opacity(0.09))).active(|d| d.bg(l.ink.opacity(0.12)))
        .child(div().flex_1().min_w_0().truncate().text_size(text::BODY).when(on, |d| d.font_weight(FontWeight::MEDIUM)).text_color(l.ink.opacity(if on || hot { 1.0 } else { 0.82 })).child(card.title.clone()))
        .when(hot, |d| d.child(div().text_size(text::SMALL).text_color(l.faint).child(card.count.to_string())))
        .child(glyph("square.on.circle", 14.0, l.faint).bold(false))
        .on_mouse_down(MouseButton::Right, asked(cx, &card.id))
        .on_click(cx.listener(move |room, _, window, cx| super::open_board(room, &id, window, cx))));
    tip(spot, help).edge(Edge::Center).child(row).into_any_element()
}

/// Its name, how long ago, and its project with how many pieces it has. `among` conversations it carries the sign of the canvases.
pub fn board_row(room: &mut Room, card: &Card, among: bool, light: &Entity<crate::feel::RowLight>, cx: &mut Context<Room>) -> AnyElement {
    if let Some(field) = writing(room, &card.id, PAIR, cx) { return field; }
    let l = Look::of(cx);
    let on = open(room) == Some(card.id.as_str());
    // With no project its place is for the sign of the canvases, so that the words start where the others do.
    let chip = if card.project.is_some() { room.chip_of(card.project.as_deref(), cx) } else { div().size(px(15.0)).flex_none().flex().items_center().justify_center().child(glyph("square.on.circle", 14.0, l.soft).bold(false)).into_any_element() };
    let under = card.project.as_deref().map_or_else(|| pieces(card.count), |p| format!("{} · {}", place(Some(p)), pieces(card.count)));
    let id = card.id.clone();
    let key = SharedString::from(format!("board-{}", card.id));
    // The row takes the hover for its light: what else wants to know asks the light.
    let hot = light.read(cx).on(&key);
    crate::feel::stir(key.clone(), lit_row(light, key).w_full().flex_none().flex().flex_col().h(px(PAIR)).justify_center().gap(px(3.0)).px(px(EDGE)).rounded(corner::ROW).cursor_pointer()
        .when(on, |d| d.bg(l.ink.opacity(0.09))).active(|d| d.bg(l.ink.opacity(0.12)))
        .child(div().h(px(16.0)).flex().items_center().gap(px(6.0))
            .child(div().flex_1().min_w_0().truncate().text_size(text::BODY).when(on, |d| d.font_weight(FontWeight::MEDIUM)).text_color(l.ink.opacity(if on || hot { 1.0 } else { 0.82 })).child(card.title.clone()))
            .child(div().text_size(text::SMALL).text_color(l.faint).child(ago(card.updated, now()))))
        .child(div().h(px(15.0)).flex().items_center().gap(px(5.0)).child(chip).child(div().flex_1().min_w_0().truncate().text_size(text::SMALL).text_color(l.soft).child(under))
            .when(among && card.project.is_some(), |d| d.child(glyph("square.on.circle", 14.0, l.faint).bold(false))))
        .on_mouse_down(MouseButton::Right, asked(cx, &card.id))
        .on_click(cx.listener(move |room, _, window, cx| super::open_board(room, &id, window, cx)))).into_any_element()
}

fn head(room: &mut Room, count: usize, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let folded = room.parts.canvas.folded;
    let words = div().text_size(text::NOTE).text_color(l.soft).font_weight(FontWeight::MEDIUM).child(t!("Lienzos"));
    let mut name = div().flex_1().h_full().flex().items_center();
    if count > 0 {
        name = name.child(crate::feel::stir("boards-fold", div().id("boards-fold").h_full().flex_1().flex().items_center().gap(px(5.0)).cursor_pointer().child(words)
            .when(folded, |d| d.child(div().text_size(text::SMALL).text_color(l.faint).child(count.to_string())))
            .child(glyph("chevron.right", 10.0, l.faint.opacity(if folded || crate::scenery::on_place(cx) { 1.0 } else { 0.55 })).bold(true).rotate(radians(if folded { 0.0 } else { std::f32::consts::FRAC_PI_2 })))
            .on_hover(cx.listener(|room, on: &bool, _, cx| { room.parts.canvas.hot = on.then(|| "board-head".into()); cx.notify(); }))
            .on_click(cx.listener(|room, _, _, cx| super::fold(room, cx)))));
    } else { name = name.child(words); }
    let add = action("boards-add", "plus", t!("Lienzo nuevo"), false, cx).on_click(cx.listener(|room, _, window, cx| room.new_canvas(window, cx)));
    div().h(px(28.0)).mr(px(-crate::sides::geometry::OUT)).flex_none().flex().items_center().pl(px(EDGE)).child(name).child(add).child(div().w(px(30.0)).flex().justify_center().child(room.boards_menu(cx)))
}

/// Whether there is any canvas of no project to show apart.
pub fn any_loose(room: &Room) -> bool { !loose(room).is_empty() }
/// What its rows take of the bar, so what is under it knows the room it has left.
pub fn extra(room: &Room) -> f32 {
    let s = &room.parts.canvas;
    if s.folded || !room.parts.sides.marks.flat { return 0.0; }
    let all = loose(room).len();
    let more = all.saturating_sub(FEW);
    all.min(FEW) as f32 * (PAIR + 1.0) + if more == 0 { 0.0 } else { PART + if s.wide { (more as f32 * (PAIR + 1.0)).min(214.0) } else { 0.0 } }
}

/// The canvases, apart from the conversations: the newest first.
pub fn section(room: &mut Room, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let mut cards = loose(room);
    cards.sort_by(|a, b| b.updated.total_cmp(&a.updated));
    let light = room.parts.sides.light("boards", cx);
    let mut out = div().flex_none().pt(px(APART)).flex().flex_col().gap(px(1.0)).child(head(room, cards.len(), cx).mb(px(3.0)));
    // An empty part is its name and its plus.
    if cards.is_empty() { return out.into_any_element(); }
    let folded = room.parts.canvas.folded;
    let first: Vec<AnyElement> = cards.iter().take(FEW).map(|c| board_row(room, c, false, &light, cx)).collect();
    let rest: Vec<AnyElement> = cards.iter().skip(FEW).map(|c| board_row(room, c, false, &light, cx)).collect();
    let wide = room.parts.canvas.wide;
    let many = rest.len();
    let more = (many > 0).then(|| div().id("boards-wide").h(px(PART)).flex().items_center().gap(px(5.0)).px(px(EDGE)).rounded(corner::ROW).cursor_pointer().text_size(text::NOTE).font_weight(FontWeight::MEDIUM).text_color(crate::scenery::quiet_ink(&l, cx))
        .hover(|d| d.text_color(l.ink.opacity(0.9))).child(if wide { t!("Ver menos").to_owned() } else { tf!("Ver más ({n})", n = many) }).child(Chevron::new("boards-wide", wide).down().size(10.0).ink(crate::scenery::quiet_ink(&l, cx))).on_click(cx.listener(|room, _, _, cx| { room.parts.canvas.wide = !room.parts.canvas.wide; cx.notify(); })));
    let tint = l.ink.opacity(0.055);
    out = out.child(drawer("boards-drawer", !folded, move |_, _| {
        lit(&light, tint).flex().flex_col().gap(px(1.0)).children(first)
            .when(!rest.is_empty(), |d| d.child(drawer("boards-rest", wide, move |_, _| div().id("boards-rest-rows").flex().flex_col().gap(px(1.0)).max_h(px(214.0)).overflow_y_scroll().children(rest).into_any_element())))
            .children(more).into_any_element()
    }));
    out.into_any_element()
}

/// Whether the list of the bar is folded, kept between runs.
pub fn keep_fold(home: std::path::PathBuf, folded: bool) {
    let file = store::base(&home).join(".plegado");
    if folded { let _ = bruh_core::store::write(&file, b"1"); } else { let _ = std::fs::remove_file(file); }
}
