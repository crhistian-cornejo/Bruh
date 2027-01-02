//! The results of the conversation, by what they are: films and pictures by what is seen in them, the rest in lines. Each one
//! once, with the number of its last version.
use super::{piece::{self, PAD, pill}, *};
use crate::feel::tap;
use bruh_core::{folders::laid, versions::{Piece, Sort}};

/// Of a group with more than these, the rest waits behind a line.
const MOST: usize = 24;
const GAP: f32 = 12.0;

fn name(sort: Sort) -> &'static str { match sort { Sort::Video => t!("Vídeos"), Sort::Image => t!("Imágenes"), Sort::Pdf => "PDF", Sort::Document => t!("Documentos"), Sort::Audio => t!("Audio") } }
/// How many go in a row.
fn columns(wide: f32) -> usize { (((wide + GAP) / (200.0 + GAP)) as usize).clamp(2, 5) }

/// How many are seen of so many.
fn seen(count: usize, whole: bool) -> usize { if whole || count <= MOST + 2 { count } else { MOST } }
/// The formats there are, in their order.
pub(super) fn groups(s: &State) -> Vec<Sort> { Sort::ALL.into_iter().filter(|sort| s.pieces.iter().any(|p| p.sort == *sort) || s.keep.folders.iter().any(|f| f.sort == *sort)).collect() }
/// The results of a format that are in sight, as they are read.
pub(super) fn order(s: &State, sort: Sort) -> Vec<String> {
    let (folders, loose) = laid(&s.pieces, &s.keep.folders, sort);
    let whole = s.whole.contains(&sort);
    folders.iter().filter(|(f, _)| !f.shut).map(|(_, of)| of).chain([&loose]).flat_map(|of| of.iter().take(seen(of.len(), whole)).map(|p| p.key().to_owned())).collect()
}

pub(super) fn page(room: &mut Room, wide: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let (all, folders) = (room.parts.outputs.pieces.clone(), room.parts.outputs.keep.folders.clone());
    if all.is_empty() { return crate::look::EmptyState::new("doc.richtext", t!("Aún no hay resultados")).art(crate::scenery::cloth::Sign::page("doc.richtext")).page().into_any_element(); }
    let inner = wide - PAD * 2.0;
    let groups: Vec<AnyElement> = groups(&room.parts.outputs).into_iter().map(|sort| {
        let (folders, loose) = laid(&all, &folders, sort);
        let (open, whole, count) = (!room.parts.outputs.shut.contains(&sort), room.parts.outputs.whole.contains(&sort), folders.iter().map(|f| f.1.len()).sum::<usize>() + loose.len());
        let hidden: usize = folders.iter().filter(|(f, _)| !f.shut).map(|(_, of)| of).chain([&loose]).map(|of| of.len() - seen(of.len(), whole)).sum();
        let id = SharedString::from(format!("results {sort:?}"));
        let head = div().id(id.clone()).h(px(28.0)).flex().items_center().gap(px(6.0)).rounded(crate::look::corner::ROW).cursor_pointer().text_size(px(12.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft)
            .child(name(sort)).when(!open, |d| d.child(div().text_size(px(11.0)).text_color(l.faint).child(count.to_string())))
            .child(Chevron::new(format!("c {id}"), open).size(9.0).ink(l.soft))
            .aria_label(name(sort))
            .on_click(cx.listener(move |room, _, _, cx| { let shut = &mut room.parts.outputs.shut; if !shut.remove(&sort) { shut.insert(sort); } cx.notify(); }));
        // Out of its folder: over the name of the format, or among the ones that are in none.
        let head = crate::feel::stir(id.clone(), if folders.is_empty() { head } else { keeper::takes(head, sort, None, l, cx) });
        let kept: Vec<AnyElement> = folders.iter().map(|(f, of)| {
            let body = if of.is_empty() { div().h(px(30.0)).pl(px(36.0)).text_size(px(12.0)).text_color(l.soft).child(t!("Vacía")).into_any_element() }
                else { div().px(px(9.0)).pb(px(10.0)).child(several(room, of, seen(of.len(), whole), inner - 18.0, l, cx)).into_any_element() };
            let place = div().id(SharedString::from(format!("in {}", f.id))).w_full().flex_none().rounded(px(12.0)).bg(l.ink.opacity(0.045));
            keeper::takes(place, sort, Some(f.id.clone()), l, cx).child(keeper::head(room, f, of.len(), l, cx)).child(drawer(SharedString::from(format!("d {}", f.id)), !f.shut, move |_, _| body)).into_any_element()
        }).collect();
        let free = (!loose.is_empty()).then(|| {
            let of = div().id(SharedString::from(format!("loose {sort:?}"))).w_full().rounded(px(10.0)).child(several(room, &loose, seen(loose.len(), whole), inner, l, cx));
            if folders.is_empty() { of } else { keeper::takes(of, sort, None, l, cx) }
        });
        let more = (hidden > 0).then(|| tap(SharedString::from(format!("more {id}")), move |p, _, _| div().h(px(28.0)).px(px(10.0)).flex().items_center().rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.05 + 0.05 * p.light)).text_size(px(12.0)).text_color(l.soft).child(tf!("Ver {n} más", n = hidden)))
            .on_click(cx.listener(move |room, _, _, cx| { room.parts.outputs.whole.insert(sort); cx.notify(); })));
        // Its cards stick out a little over their edges, for the pile and the light of a row, and the drawer would cut them.
        let body = div().px(px(PAD)).pb(px(14.0)).pt(px(if sort.seen() || !kept.is_empty() { 8.0 } else { 0.0 })).flex().flex_col().items_start().gap(px(12.0)).children(kept).children(free).children(more);
        div().flex_none().w_full().flex().flex_col().child(div().px(px(PAD)).child(head)).child(drawer(SharedString::from(format!("d {id}")), open, move |_, _| body.into_any_element())).into_any_element()
    }).collect();
    let bar = keeper::bar(room, wide, window, cx);
    // The last ones can be brought out from under the bar.
    let foot = if room.parts.outputs.keep.picking() { 74.0 } else { 18.0 };
    div().size_full().relative().child(div().id("results").size_full().overflow_y_scroll().track_scroll(&room.parts.outputs.shelf).pt(px(4.0)).pb(px(foot)).flex().flex_col().children(groups)).children(bar).into_any_element()
}
/// Some of them, by what is seen in them or in lines.
fn several(room: &mut Room, of: &[&Piece], seen: usize, wide: f32, l: Look, cx: &mut Context<Room>) -> AnyElement {
    if !of.first().is_some_and(|p| p.sort.seen()) { return div().flex().flex_col().gap(px(2.0)).children(of.iter().take(seen).map(|p| row(room, p, l, cx)).collect::<Vec<_>>()).into_any_element(); }
    let n = columns(wide);
    let each = ((wide - GAP * (n - 1) as f32) / n as f32).floor();
    div().flex().flex_wrap().gap_x(px(GAP)).gap_y(px(16.0)).children(of.iter().take(seen).map(|p| card(room, p, each, l, cx)).collect::<Vec<_>>()).into_any_element()
}
fn card(room: &Room, p: &Piece, wide: f32, l: Look, cx: &mut Context<Room>) -> AnyElement {
    let last = p.last();
    let (key, name, high) = (last.key.clone(), p.name(), (wide * 0.625).round());
    let film = p.sort == Sort::Video;
    let still = crate::cards::look(last.seen(), cx);
    let long = film.then(|| room.parts.outputs.lengths.get(last.seen()).copied()).flatten().filter(|n| *n > 0.0);
    let group = SharedString::from(format!("result {key}"));
    let (whole, on, picking) = (p.key().to_owned(), room.parts.outputs.keep.has(p), room.parts.outputs.keep.picking());
    // The ones before, behind it: one or two edges say there are more, not how many.
    let behind = |up: f32, side: f32, shade: f32| div().absolute().top(px(-up)).left(px(side)).right(px(side)).h(px(24.0)).rounded(px(10.0)).bg(l.ink.opacity(shade));
    let pile = [(p.versions.len() > 2).then(|| behind(7.0, 16.0, 0.09)), (p.versions.len() > 1).then(|| behind(3.5, 8.0, 0.16))];
    let sheet = last.file.clone();
    let face = tap(SharedString::from(format!("open {key}")), move |press, _, cx| {
        div().w(px(wide * press.scale)).h(px(high * press.scale)).relative().rounded(px(10.0)).overflow_hidden().bg(crate::feel::tint(l.paper, l.ink, 0.08)).flex().items_center().justify_center()
            .map(|d| match still { Some((file, _)) => d.child(img(crate::shown::at(file, wide, high)).size_full().object_fit(ObjectFit::Cover).rounded(px(10.0))), None => d.child(files::sheet(&sheet, 34.0, cx)) })
            .child(div().absolute().inset_0().rounded(px(10.0)).bg(black().opacity(0.12 * press.light)).border(px(0.5)).border_color(l.ink.opacity(0.1)))
            .children(long.map(|n| div().absolute().right(px(7.0)).bottom(px(7.0)).child(piece::over_pill(files::clock(n)))))
    }).w(px(wide)).h(px(high)).aria_label(name.clone()).on_click({ let (key, whole) = (key.clone(), whole.clone()); cx.listener(move |room, e: &ClickEvent, _, cx| keeper::pressed(room, &key, &whole, e.modifiers(), cx)) })
        .on_drag(keeper::held(&room.parts.outputs, p), |held, _, _, cx| cx.new(|_| held.clone()));
    let place = last.clone();
    let (me, more) = (cx.weak_entity(), key.clone());
    let tools = div().absolute().top(px(7.0)).right(px(7.0)).flex().gap(px(5.0)).opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0))
        .child(files::glass(SharedString::from(format!("folder {key}")), "folder-open", files::folder_tip(), 24.0, move |_, cx| cx.reveal_path(place.place())))
        .child(files::glass(SharedString::from(format!("more {key}")), "ellipsis", t!("Más opciones"), 24.0, move |window, cx| { let at = window.mouse_position(); let _ = me.update(cx, |room, cx| piece::menu(room, &more, at, window, cx)); }));
    let mark = div().absolute().top(px(6.0)).left(px(6.0)).child(keeper::mark(room, p, true, group.clone(), l, cx));
    // Around it and not over it, so that the picture is seen as it is.
    let ring = on.then(|| div().absolute().inset(px(-3.0)).rounded(px(13.0)).border_2().border_color(l.ink));
    div().id(group.clone()).group(group).w(px(wide)).flex_none().flex().flex_col().gap(px(7.0))
        .child(div().relative().w(px(wide)).h(px(high)).children(pile.into_iter().flatten()).child(face).when(!picking, |d| d.child(tools)).child(mark).children(ring))
        .child(div().w_full().h(px(18.0)).flex().items_center().gap(px(6.0)).child(div().min_w_0().truncate().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).child(name)).children(p.many().then(|| pill(last.number, l))))
        .on_mouse_down(MouseButton::Right, { let key = key.clone(); cx.listener(move |room, e: &MouseDownEvent, window, cx| piece::menu(room, &key, e.position, window, cx)) })
        .into_any_element()
}
fn row(room: &Room, p: &Piece, l: Look, cx: &mut Context<Room>) -> AnyElement {
    let last = p.last();
    let (key, name) = (last.key.clone(), p.name());
    let group = SharedString::from(format!("result {key}"));
    let sound = piece::here(p).then(|| {
        // It sounds from the list, without opening it.
        let at = last.seen().to_string_lossy().into_owned();
        let on = crate::inbox::note::heard(&at, cx).is_some_and(|n| n.1);
        tap(SharedString::from(format!("hear {key}")), move |press, _, _| div().size(px(30.0 * press.scale)).rounded_full().bg(l.ink.opacity(0.08 + 0.06 * press.light)).flex().items_center().justify_center().child(glyph(if on { "pause" } else { "play" }, 13.0, l.ink)))
            .size(px(30.0)).aria_label(if on { t!("Pausar") } else { t!("Escuchar") }).on_click(move |_, _, cx| { cx.stop_propagation(); crate::sound::toggle(&at, cx) }).into_any_element()
    });
    let (whole, on, picking) = (p.key().to_owned(), room.parts.outputs.keep.has(p), room.parts.outputs.keep.picking());
    let (mark, held) = (keeper::mark(room, p, false, group.clone(), l, cx), keeper::held(&room.parts.outputs, p));
    let place = last.clone();
    let (a, b, c) = (key.clone(), key.clone(), key.clone());
    let tools = div().flex().flex_none().gap(px(2.0)).opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0))
        .child(round(SharedString::from(format!("folder {key}")), "folder-open", files::folder_tip(), cx).size(px(26.0)).on_click(move |_, _, cx| { cx.stop_propagation(); cx.reveal_path(place.place()) }))
        .child(round(SharedString::from(format!("more {key}")), "ellipsis", t!("Más opciones"), cx).size(px(26.0)).on_click(cx.listener(move |room, e: &ClickEvent, window, cx| { cx.stop_propagation(); piece::menu(room, &a, e.position(), window, cx) })));
    let (opens, turns) = (cx.listener(move |room, e: &ClickEvent, _, cx| keeper::pressed(room, &b, &whole, e.modifiers(), cx)), cx.listener(move |room, e: &MouseDownEvent, window, cx| piece::menu(room, &c, e.position, window, cx)));
    let number = p.many().then(|| pill(last.number, l));
    let tall = if sound.is_some() { 46.0 } else { 52.0 };
    let line = move |front: AnyElement| div().id(group.clone()).group(group).h(px(tall)).mx(px(-8.0)).px(px(8.0)).flex().items_center().gap(px(11.0)).rounded(crate::look::corner::ROW).cursor_pointer().when(on, |d| d.bg(l.ink.opacity(0.08))).hover(move |s| s.bg(l.ink.opacity(if on { 0.1 } else { 0.05 })))
        .aria_label(name.clone())
        .child(div().w(px(32.0)).flex_none().flex().justify_center().child(front))
        .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).child(name)).when(!picking, |d| d.child(tools)).children(number).child(mark)
        .on_click(opens).on_drag(held, |held, _, _, cx| cx.new(|_| held.clone())).on_mouse_down(MouseButton::Right, turns);
    match sound { Some(front) => line(front).into_any_element(), None => sheets::leaf(SharedString::from(format!("leaf {key}")), &last.file, sheets::LEAF, line).into_any_element() }
}

#[cfg(test)]
mod tests {
    use super::columns;
    #[test]
    fn two_go_in_a_narrow_panel_and_more_in_a_wide_one() { assert_eq!([300.0, 412.0, 700.0, 4000.0].map(columns), [2, 2, 3, 5]); }
}
