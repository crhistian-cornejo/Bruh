//! The bar of the window while the music is open, on the same grid as the one of the conversations: what there is to listen to and the lists of the user. `room/rail.rs` slides it in.
use super::{Shelf, cabin, glyphs};
use crate::{feel::{RowLight, row, rows}, look::{Look, SearchField, corner, glyph, text}, room::{Room, rail::{scrolls, section_head}}, sides::{self, action, geometry::{APART, EDGE, ICON, LINE, line_top, OUT, ROW}}, speech::tip::Named as _};
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState};

/// How far behind the bar a row still is: the lower ones arrive last, as cards pushed by the first.
fn behind(i: usize, p: f32) -> f32 { (1.0 - p) * (10.0 + 13.0 * i.min(9) as f32) }

pub fn pane(room: &mut Room, p: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let p = if cx.reduce_motion() { 1.0 } else { p };
    let light = window.use_keyed_state("music-rail-light", cx, |_, _| RowLight::new(9.0));
    let under = window.use_keyed_state("music-lists-light", cx, |_, _| RowLight::new(9.0));
    let stars_light = window.use_keyed_state("music-stars-light", cx, |_, _| RowLight::new(9.0));
    let top = div().h(px(LINE)).mr(px(-OUT)).flex_none().flex().items_center().justify_end().window_control_area(WindowControlArea::Drag).child(sides::shell::buttons(room, true, cx));
    let field = room.parts.tunes.link.clone().unwrap_or_else(|| {
        let f = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Busca o pega un enlace")));
        cx.subscribe_in(&f, window, |room, field, e: &InputEvent, window, cx| if matches!(e, InputEvent::PressEnter { .. }) {
            let words = field.read(cx).value().trim().to_owned();
            if words.is_empty() { return }
            field.update(cx, |f, cx| f.set_value("", window, cx));
            // A link is a list to keep; anything else is for him.
            if words.contains("://") || words.starts_with("spotify:") { if let Some(m) = &mut room.music { m.paste(words) } super::root(room, Shelf::Home, cx); } else { cabin::beg(room, &words, cx) }
        }).detach();
        room.parts.tunes.link = Some(f.clone());
        f
    });
    let search = SearchField::new(&field, cx).words(text::BODY.into()).h(px(ROW)).my(px(6.0)).flex_none().relative().left(px(behind(1, p))).gap(px(EDGE)).px(px(EDGE)).rounded(corner::ROW).clearable("music-unsearch").escapes();
    let (picked, edge) = crate::scenery::picked(cx);
    // The one that is open stands on the same sheet as an open conversation.
    let open = move |d: Stateful<Div>, on: bool| d.h(px(ROW)).mb(px(1.0)).flex_none().flex().items_center().gap(px(EDGE)).px(px(EDGE)).rounded(corner::ROW).border_1().border_color(transparent_black()).cursor_pointer()
        .when(on, |d| d.bg(picked).border_color(edge).when(l.paper.l >= 0.5, |d| d.shadow(vec![crate::look::shadow(0.05, 4.0, 1.0)])));
    let name = |words: SharedString| div().flex_1().min_w_0().truncate().text_size(text::BODY).child(words);
    let side = |face: AnyElement| div().w(px(ICON)).flex_none().flex().justify_center().child(face);
    let entry = |id: (&'static str, usize), i: usize, on: bool, face: AnyElement, words: SharedString| open(row(&light, id), on).left(px(behind(i, p))).child(side(face)).child(name(words));
    let seen = Shelf::seen(room);
    let pins = super::pinned(room);
    let playing = room.music.as_ref().and_then(|m| m.view.song.as_ref()).map(|s| bruh_system::music::lead(&s.artist)).filter(|a| !a.is_empty());
    // Whoever plays and is pinned already has a row: their name is not said twice.
    let kept = playing.as_ref().and_then(|a| super::place(&pins, a));
    let held = match &seen { Shelf::Who(name) => super::place(&pins, name), Shelf::Artist => kept, _ => None };
    // It comes out under the pointer.
    let hold = |id: (&'static str, usize), name: String, on: bool, cx: &mut Context<Room>| div().id(id).size(px(22.0)).flex_none().flex().items_center().justify_center().rounded_full().opacity(0.0).group_hover("music-who-row", |s| s.opacity(1.0)).hover(|s| s.bg(l.lift))
        .child(glyph(if on { "pin-off" } else { "pin" }, 14.0, l.ink)).says(if on { t!("Desanclar") } else { t!("Anclar en la barra") }, "").on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); super::pin(room, &name, cx) }));
    let mut list = rows(&light, l.ink.opacity(0.06)).flex_none().pt(px(8.0))
        // In the frame the only way back is beside the buttons of the window.
        .children((!sides::trail::alone(room)).then(|| entry(("music-rail-back", 0), 0, false, glyph("chevron-left", 18.0, l.ink).into_any_element(), t!("Volver al chat").into()).on_click(cx.listener(|room, _, window, cx| crate::stage::open(room, crate::stage::Page::Chat, window, cx)))))
        .child(search);
    for (i, s) in Shelf::all(room).into_iter().filter(|s| kept.is_none() || *s != Shelf::Artist).enumerate() {
        let face = match (&s, room.music.as_ref().and_then(|m| m.view.artist.as_ref()).and_then(|a| a.photo.clone())) { (&Shelf::Artist, Some(photo)) => super::art::remote(&photo, cx).map(|a| img(a.1.small).size(px(ICON + 2.0)).rounded_full().into_any_element()), _ => None }.unwrap_or_else(|| glyph(s.icon(), 18.0, l.ink).into_any_element());
        let pin = playing.clone().filter(|_| s == Shelf::Artist).map(|a| hold(("music-pin", 0), a, false, cx));
        list = list.child(crate::feel::stir(("music-shelf-stir", i), entry(("music-shelf-row", i), i + 2, seen == s, face, s.name(room)).group("music-who-row").children(pin).on_click(cx.listener(move |room, _, _, cx| { super::root(room, s.clone(), cx) }))));
    }
    let (mine, loading, starting) = room.music.as_ref().map(|m| (m.view.mine.clone(), m.view.loading, m.view.starting.clone())).unwrap_or_default();
    let again = action("music-lists-again", "rotate-cw", t!("Volver a buscar"), false, cx).when(loading, |d| d.opacity(0.4)).on_click(cx.listener(|room, _, _, cx| { if let Some(m) = &mut room.music { m.load_shelf(true) } cx.notify(); }));
    let part = |words: &'static str, more: AnyElement, cx: &App| section_head(words, Empty.into_any_element(), more, cx).mt(px(APART)).relative().left(px(behind(4, p)));
    let head = part(t!("Tus playlists"), again.into_any_element(), cx);
    let mut stars = rows(&stars_light, l.ink.opacity(0.06)).flex_none();
    for (i, name_of) in pins.iter().enumerate() {
        let photo = room.music.as_mut().and_then(|m| m.face(name_of));
        let face = photo.and_then(|photo| super::art::remote(&photo, cx)).map_or_else(|| glyph("user", 18.0, l.ink).into_any_element(), |a| img(a.1.small).size(px(ICON + 2.0)).rounded_full().into_any_element());
        let to = Shelf::Who(name_of.clone());
        stars = stars.child(open(row(&stars_light, ("music-star-row", i)).group("music-who-row"), held == Some(i)).left(px(behind(i + 5, p)))
            .child(side(face)).child(name(SharedString::from(name_of.clone()))).child(hold(("music-unpin", i), name_of.clone(), true, cx))
            .on_click(cx.listener(move |room, _, _, cx| super::root(room, to.clone(), cx))));
    }
    let stars = (!pins.is_empty()).then(|| div().flex_none().child(part(t!("Artistas"), Empty.into_any_element(), cx)).child(stars));
    let mut lists = rows(&under, l.ink.opacity(0.06)).flex_none();
    if mine.is_empty() { lists = lists.child(div().px(px(EDGE)).py(px(4.0)).text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(if loading { t!("Buscando…") } else { t!("Abre Apple Music, Spotify o YouTube Music y vuelve a buscar.") })); }
    for (i, mix) in mine.iter().enumerate() {
        let art = cabin::mix_art(room, mix, cx);
        let starts = starting.as_deref() == Some(&mix.id());
        // One that came by its link goes away from here: no service lists it.
        let pasted = room.music.as_ref().is_some_and(|m| m.pasted(mix)).then(|| match &mix.way { bruh_system::music::Way::Spotify(uri) => uri.clone(), _ => String::new() });
        let list = Shelf::List(mix.clone());
        let on = seen == list;
        lists = lists.child(crate::feel::stir(("music-list-row", i), open(row(&under, ("music-list-row", i)), on).left(px(behind(i + 5, p)))
            .child(side(cabin::picture(art, ICON + 2.0, 5.0, "list-music", l.ink))).child(name(SharedString::from(mix.name.clone())))
            .child(if starts { bruh_ui::components::Spinner::new(l.soft).into_any_element() } else { glyphs::mark(glyphs::service(&mix.app), 15.0, l.ink) })
            .children(pasted.map(|uri| div().id(("music-unpaste", i)).size(px(18.0)).flex().items_center().justify_center().rounded_full().hover(|s| s.bg(l.lift)).child(glyph("x", 12.0, l.soft)).says(t!("Quitar"), "")
                .on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); if let Some(m) = &mut room.music { m.unpaste(&uri) } cx.notify(); }))))
            .on_click(cx.listener(move |room, _, _, cx| super::root(room, list.clone(), cx)))));
    }
    let lists = scrolls("music-lists-scroll", 0.0, div().flex().flex_col().children(stars).child(head).child(lists), window, cx);
    div().size_full().flex().flex_col().px(px(10.0)).pt(px(line_top())).child(top).child(list).child(lists).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::behind;
    #[test]
    fn the_rows_end_in_their_place_and_the_lower_ones_come_last() { assert!(behind(0, 1.0) == 0.0 && behind(9, 1.0) == 0.0 && behind(5, 0.5) > behind(1, 0.5) && behind(40, 0.0) == behind(9, 0.0)); }
}
