//! The bar of the window while the music is open: what there is to listen to and the lists of the user. `room/rail.rs` slides it in.
use super::{Shelf, cabin, glyphs};
use crate::{feel::{RowLight, row, rows}, look::{Look, glyph}, room::Room, sides::{self, action, geometry::{EDGE, ICON, OUT, TOP}}, speech::tip::Named as _};
use gpui::{prelude::*, *};
use gpui_component::{Sizable, input::{Input, InputEvent, InputState}};

/// How far behind the bar a row still is: the lower ones arrive last, as cards pushed by the first.
fn behind(i: usize, p: f32) -> f32 { (1.0 - p) * (10.0 + 13.0 * i.min(9) as f32) }

pub fn pane(room: &mut Room, p: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let p = if cx.reduce_motion() { 1.0 } else { p };
    let light = window.use_keyed_state("music-rail-light", cx, |_, _| RowLight::new(9.0));
    let under = window.use_keyed_state("music-lists-light", cx, |_, _| RowLight::new(9.0));
    let stars_light = window.use_keyed_state("music-stars-light", cx, |_, _| RowLight::new(9.0));
    let top = div().h(px(34.0)).mr(px(-OUT)).flex_none().flex().items_center().justify_end().window_control_area(WindowControlArea::Drag)
        .child(action("music-rail-hide", "panel-left", if cfg!(target_os = "macos") { t!("Ocultar la barra  ⌘B") } else { t!("Ocultar la barra  Ctrl+B") }, false, cx).on_click(cx.listener(|room, _, _, cx| sides::toggle_rail(room, cx))));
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
    let search = div().mt(px(8.0)).h(px(34.0)).flex_none().relative().left(px(behind(1, p))).flex().items_center().gap(px(EDGE)).px(px(11.0)).rounded_full().bg(l.ink.opacity(0.07)).child(glyph("search", 18.0, l.ink)).child(div().flex_1().min_w_0().child(Input::new(&field).appearance(false).small().px_0()));
    let entry = |id: (&'static str, usize), i: usize, on: bool, face: AnyElement, words: SharedString| row(&light, id).h(px(32.0)).flex().items_center().gap(px(EDGE)).px(px(EDGE)).rounded(px(9.0)).cursor_pointer().left(px(behind(i, p)))
        .when(on, |d| d.bg(l.ink.opacity(0.09))).child(div().w(px(ICON)).flex_none().flex().justify_center().child(face)).child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).child(words));
    let seen = Shelf::seen(room);
    let pins = super::pinned(room);
    let playing = room.music.as_ref().and_then(|m| m.view.song.as_ref()).map(|s| bruh_system::music::lead(&s.artist)).filter(|a| !a.is_empty());
    // Whoever plays and is pinned already has a row: their name is not said twice.
    let kept = playing.as_ref().and_then(|a| super::place(&pins, a));
    let held = match &seen { Shelf::Who(name) => super::place(&pins, name), Shelf::Artist => kept, _ => None };
    // It comes out under the pointer.
    let hold = |id: (&'static str, usize), name: String, on: bool, cx: &mut Context<Room>| div().id(id).size(px(22.0)).flex_none().flex().items_center().justify_center().rounded_full().opacity(0.0).group_hover("music-who-row", |s| s.opacity(1.0)).hover(|s| s.bg(l.lift))
        .child(glyph(if on { "pin-off" } else { "pin" }, 14.0, l.ink)).says(if on { t!("Desanclar") } else { t!("Anclar en la barra") }, "").on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); super::pin(room, &name, cx) }));
    let mut list = rows(&light, l.ink.opacity(0.06)).flex_none().pt(px(4.0))
        .child(entry(("music-rail-back", 0), 0, false, glyph("chevron-left", 18.0, l.ink).into_any_element(), t!("Volver al chat").into()).on_click(cx.listener(|room, _, window, cx| crate::stage::open(room, crate::stage::Page::Chat, window, cx))))
        .child(search).child(div().h(px(10.0)));
    for (i, s) in Shelf::all(room).into_iter().filter(|s| kept.is_none() || *s != Shelf::Artist).enumerate() {
        let face = match (&s, room.music.as_ref().and_then(|m| m.view.artist.as_ref()).and_then(|a| a.photo.clone())) { (&Shelf::Artist, Some(photo)) => super::art::remote(&photo, cx).map(|a| img(a.1.small).size(px(ICON + 2.0)).rounded_full().into_any_element()), _ => None }.unwrap_or_else(|| glyph(s.icon(), 18.0, l.ink).into_any_element());
        let pin = playing.clone().filter(|_| s == Shelf::Artist).map(|a| hold(("music-pin", 0), a, false, cx));
        list = list.child(crate::feel::stir(("music-shelf-stir", i), entry(("music-shelf-row", i), i + 2, seen == s, face, s.name(room)).group("music-who-row").children(pin).on_click(cx.listener(move |room, _, _, cx| { super::root(room, s.clone(), cx) }))));
    }
    let (mine, loading, starting) = room.music.as_ref().map(|m| (m.view.mine.clone(), m.view.loading, m.view.starting.clone())).unwrap_or_default();
    let head = div().h(px(26.0)).mt(px(12.0)).flex_none().relative().left(px(behind(4, p))).flex().items_center().pl(px(EDGE))
        .child(div().flex_1().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(l.soft).child(t!("Tus playlists")))
        .child(action("music-lists-again", "rotate-cw", t!("Volver a buscar"), false, cx).when(loading, |d| d.opacity(0.4)).on_click(cx.listener(|room, _, _, cx| { if let Some(m) = &mut room.music { m.load_shelf(true) } cx.notify(); })));
    let mut stars = rows(&stars_light, l.ink.opacity(0.06)).flex_none();
    for (i, name) in pins.iter().enumerate() {
        let photo = room.music.as_mut().and_then(|m| m.face(name));
        let face = photo.and_then(|photo| super::art::remote(&photo, cx)).map_or_else(|| glyph("user", 18.0, l.ink).into_any_element(), |a| img(a.1.small).size(px(24.0)).rounded_full().into_any_element());
        let to = Shelf::Who(name.clone());
        stars = stars.child(row(&stars_light, ("music-star-row", i)).group("music-who-row").h(px(36.0)).flex_none().flex().items_center().gap(px(9.0)).px(px(EDGE)).rounded(px(9.0)).cursor_pointer().left(px(behind(i + 5, p)))
            .when(held == Some(i), |d| d.bg(l.ink.opacity(0.09))).child(div().size(px(24.0)).flex_none().flex().items_center().justify_center().child(face))
            .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).child(name.clone())).child(hold(("music-unpin", i), name.clone(), true, cx))
            .on_click(cx.listener(move |room, _, _, cx| super::root(room, to.clone(), cx))));
    }
    let stars = (!pins.is_empty()).then(|| div().flex_none().child(div().h(px(26.0)).mt(px(12.0)).pl(px(EDGE)).flex().items_center().relative().left(px(behind(4, p))).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(l.soft).child(t!("Artistas"))).child(stars));
    let mut lists = rows(&under, l.ink.opacity(0.06)).flex_none();
    if mine.is_empty() { lists = lists.child(div().px(px(EDGE)).py(px(4.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(if loading { t!("Buscando…") } else { t!("Abre Apple Music, Spotify o YouTube Music y vuelve a buscar.") })); }
    for (i, mix) in mine.iter().enumerate() {
        let art = cabin::mix_art(room, mix, cx);
        let starts = starting.as_deref() == Some(&mix.id());
        // One that came by its link goes away from here: no service lists it.
        let pasted = room.music.as_ref().is_some_and(|m| m.pasted(mix)).then(|| match &mix.way { bruh_system::music::Way::Spotify(uri) => uri.clone(), _ => String::new() });
        let list = Shelf::List(mix.clone());
        let on = seen == list;
        lists = lists.child(crate::feel::stir(("music-list-row", i), row(&under, ("music-list-row", i)).h(px(36.0)).flex_none().flex().items_center().gap(px(9.0)).px(px(EDGE)).cursor_pointer().left(px(behind(i + 5, p)))
            .when(on, |d| d.bg(l.ink.opacity(0.09)).rounded(px(9.0))).child(cabin::picture(art, 24.0, 6.0, "list-music", l.ink))
            .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).child(mix.name.clone()))
            .child(if starts { crate::scenery::loops::spinner(("music-list-starts", i), l.soft).into_any_element() } else { glyphs::mark(glyphs::service(&mix.app), 15.0, l.ink) })
            .children(pasted.map(|uri| div().id(("music-unpaste", i)).size(px(18.0)).flex().items_center().justify_center().rounded_full().hover(|s| s.bg(l.lift)).child(glyph("x", 12.0, l.soft)).says(t!("Quitar"), "")
                .on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); if let Some(m) = &mut room.music { m.unpaste(&uri) } cx.notify(); }))))
            .on_click(cx.listener(move |room, _, _, cx| super::root(room, list.clone(), cx)))));
    }
    let lists = div().id("music-lists-scroll").flex_1().min_h_0().overflow_y_scroll().children(stars).child(head).child(lists);
    div().size_full().flex().flex_col().px(px(10.0)).pt(px(TOP)).child(top).child(list).child(lists).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::behind;
    #[test]
    fn the_rows_end_in_their_place_and_the_lower_ones_come_last() { assert!(behind(0, 1.0) == 0.0 && behind(9, 1.0) == 0.0 && behind(5, 0.5) > behind(1, 0.5) && behind(40, 0.0) == behind(9, 0.0)); }
}
