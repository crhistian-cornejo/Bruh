//! A list or a record, opened here: its cover, its songs, and the button that plays it whole.
use super::{cabin::{At, Paint, Song, Take, display, enter, line, mix_art, notice, picture, waiting}, glyphs::{self, Mark}, kit::order, now::Now};
use crate::{feel, room::Room, speech::tip::Named as _};
use bruh_system::music::{Control, Mix, Way};
use gpui::{prelude::*, *};
use std::sync::Arc;

pub(super) fn page(room: &mut Room, mix: &Mix, now: &Now, p: &Paint, at: &At, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let act = cx.weak_entity();
    let cover = mix_art(room, mix, cx);
    let Some(m) = &room.music else { return div() };
    let sheet = m.sheet(mix).cloned().unwrap_or_else(|| bruh_system::music::Sheet { loading: true, ..Default::default() });
    let (starting, playing_in) = (m.view.starting.clone(), m.view.queue.songs.clone());
    let songs = Arc::new(sheet.listing.songs.clone());
    let cover = cover.or_else(|| super::cabin::cover_of(sheet.listing.art.as_deref(), cx));
    let side = if at.small { 132.0 } else { 208.0 };
    // It is this list that plays when its songs are the ones that follow.
    let theirs = !songs.is_empty() && playing_in == *songs && now.song.is_some();
    let playing = theirs && now.playing();
    let busy = starting.as_deref() == Some(&mix.id());
    let (solid, on_solid) = if p.dark { (white(), black().opacity(0.86)) } else { (p.ink, white()) };
    let says = if playing { t!("Pausar") } else { t!("Reproducir") };
    let whole = mix.clone();
    let play = feel::tap("list-play", move |t, _, _| div().size(px(48.0 * t.scale)).flex().items_center().justify_center().rounded_full().bg(solid.opacity(1.0 - 0.12 * t.light)).child(if busy { crate::scenery::loops::spinner("list-starts", on_solid).into_any_element() } else { glyphs::mark(if playing { Mark::Pause } else { Mark::Play }, 22.0, on_solid) }))
        .size(px(48.0)).flex_none().aria_label(says).says(says, "").on_click({ let act = act.clone(); move |_, _, cx| order(&act, cx, |m| if theirs { m.control(Control::Toggle) } else { m.play_mix(&whole) }) });
    let count = songs.len();
    let mine = if count == 1 { t!("1 canción").to_owned() } else if count > 1 { tf!("{n} canciones", n = count) } else { mix.detail.clone() };
    // How many it says it has is said by the songs themselves.
    let by = if mix.detail.is_empty() || count > 0 && mix.detail.starts_with(|c: char| c.is_ascii_digit()) || mix.detail == mine { sheet.listing.detail.clone() } else { mix.detail.clone() };
    let line_of = [by, if count > 0 { mine } else { String::new() }].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", ");
    let letters = mix.name.chars().count().max(1) as f32;
    let room_for = if at.small { at.inner() } else { at.inner() - side - 28.0 };
    let size = (room_for / (letters * 0.43)).clamp(if at.small { 32.0 } else { 40.0 }, if at.small { 44.0 } else { 68.0 });
    let shade = BoxShadow { color: black().opacity(0.13), offset: point(px(0.0), px(10.0)), blur_radius: px(26.0), spread_radius: px(0.0), inset: false };
    let words = div().flex_1().min_w_0().when(at.small, |d| d.w_full()).flex().flex_col().gap(px(6.0))
        .child(div().w_full().line_clamp(2).font_family(display()).text_size(px(size)).line_height(px(size * 1.08)).font_weight(FontWeight::BOLD).child(mix.name.clone()))
        .child(div().flex().items_center().gap(px(8.0)).text_size(px(14.0)).line_height(px(18.0)).text_color(p.soft).child(glyphs::mark(glyphs::service(&mix.app), 17.0, p.ink)).child(div().min_w_0().truncate().child(line_of)))
        .child(div().pt(px(10.0)).flex().child(play));
    let head = div().w_full().flex().gap(px(if at.small { 16.0 } else { 28.0 })).when(at.small, |d| d.flex_col()).when(!at.small, |d| d.items_end())
        .child(div().size(px(side)).flex_none().rounded(px(16.0)).shadow(vec![shade]).child(picture(cover, side, 16.0, "list-music", p.ink))).child(words);
    let mut all = div().w_full().px(px(at.pad)).pt(px(if at.small { 70.0 } else { 84.0 })).flex().flex_col().gap(px(28.0)).children(notice(now)).child(head);
    if sheet.loading { return all.child(div().mx(px(-8.0)).children(waiting(8, 44.0, p))) }
    if !sheet.problem.is_empty() { all = all.child(div().max_w(px(520.0)).text_size(px(14.0)).line_height(px(20.0)).text_color(p.soft).child(sheet.problem.clone())) }
    // Inside its list, its own service goes on with the next one. A record of the catalogue has nobody that plays it whole.
    let within = (!matches!(mix.way, Way::Shop(_))).then(|| mix.clone());
    let alike = songs.iter().all(|s| s.art.is_none());
    let rows: Vec<_> = songs.iter().enumerate().map(|(i, s)| {
        let song = Song::pick(("list-song", i), s, Take::From(songs.clone(), i, within.clone()), now, starting.as_deref(), cx);
        line(Song { place: (alike || matches!(mix.way, Way::Shop(_))).then_some(i + 1), middle: if at.inner() >= 820.0 { &s.reason } else { "" }, help: "", ..song }, now, p, &act, window, cx)
    }).collect();
    all.child(enter("list", 1, div().mx(px(-8.0)).flex().flex_col().children(rows), cx))
}
