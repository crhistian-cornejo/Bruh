//! What was searched, and only that: the words, what is being done about them and what came. What plays stays in its bar.
use super::{Shelf, cabin::{At, Paint, Song, Take, cover_of, enter, grid, line, notice, part, picture, pill, title, waiting}, kit::swap, now::Now};
use crate::{look::glyph, room::Room, scenery::loops};
use bruh_system::music::Step;
use gpui::{prelude::*, *};

/// What he is doing, in the words of whoever waits.
fn doing(step: Step) -> &'static str { match step { Step::Looking => t!("Buscando"), Step::Choosing => t!("Eligiendo canciones"), Step::Checking => t!("Comprobando que se puedan oír") } }

pub(super) fn page(room: &mut Room, now: &Now, p: &Paint, at: &At, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let act = cx.weak_entity();
    let Some(v) = room.music.as_ref().map(|m| &m.view) else { return div() };
    let (s, problem, starting) = (v.session.clone(), v.session_problem.clone(), v.starting.clone());
    let inner = at.inner();
    // A line under the words that always says where it is.
    let said = if s.thinking { doing(s.step).to_owned() } else if !problem.is_empty() { problem.clone() } else { s.said.clone() };
    let (soft, thinking, ink) = (p.soft, s.thinking, p.ink);
    let state = swap("find-said", (said, thinking), 0.24, window, cx, move |(words, thinking): &(String, bool)| {
        div().w_full().when(!words.is_empty(), |d| d.min_h(px(20.0))).flex().items_center().gap(px(9.0)).text_size(px(14.0)).line_height(px(20.0)).text_color(soft)
            .when(*thinking, |d| d.child(loops::spinner("find-turns", ink)).child(loops::shimmer("find-doing", words.clone()))).when(!*thinking, |d| d.child(div().min_w_0().child(words.clone()))).into_any_element()
    });
    let (asked, private) = (s.ask.clone(), s.private);
    let again = (!s.thinking && !s.ask.is_empty() && (!s.songs.is_empty() || !problem.is_empty())).then(|| pill("find-again", if s.songs.is_empty() { t!("Volver a buscar") } else { t!("Otras") }, 34.0, p.lift, p.ink)
        .on_click(cx.listener(move |room, _, _, cx| { if let Some(m) = &mut room.music { if private { m.forgotten() } else { m.ask(&asked) } } cx.notify(); })));
    let words = if s.ask.is_empty() { t!("Buscar música").to_owned() } else { s.ask.clone() };
    let head = div().w_full().flex().items_end().justify_between().gap(px(16.0)).child(div().flex_1().min_w_0().flex().flex_col().gap(px(6.0)).child(title(words).w_full().line_clamp(2)).child(state)).children(again);
    let mut all = div().w_full().px(px(at.pad)).pt(px(74.0)).flex().flex_col().gap(px(26.0)).children(notice(now)).child(head);
    if let Some(who) = &s.who {
        let art = cover_of(who.photo.as_deref(), cx);
        let (name, lift) = (who.name.clone(), p.lift);
        let card = crate::feel::stir("find-who", div().id("find-who").w_full().max_w(px(420.0)).h(px(88.0)).px(px(12.0)).flex().items_center().gap(px(14.0)).rounded(px(18.0)).bg(lift).cursor_pointer().hover(move |d| d.bg(super::cabin::lit(lift, 0.05))).active(|d| d.opacity(0.85))
            .child(picture(art, 64.0, 32.0, "user", p.ink)).child(div().flex_1().min_w_0().flex().flex_col().child(div().w_full().truncate().text_size(px(17.0)).line_height(px(22.0)).font_weight(FontWeight::SEMIBOLD).child(name.clone())).child(div().text_size(px(13.0)).line_height(px(17.0)).text_color(p.soft).child(t!("Artista"))))
            .child(glyph("chevron-right", 16.0, p.soft)).on_click(cx.listener(move |room, _, _, cx| super::go(room, Shelf::Who(name.clone()), cx))));
        all = all.child(enter("find-who", 0, card, cx));
    }
    // The key changes with what is asked, so what comes for it comes in again.
    let rows = |all: &[bruh_system::music::Pick], id: &'static str, session: bool, window: &mut Window, cx: &mut Context<Room>| -> Vec<AnyElement> {
        let songs = std::sync::Arc::new(all.to_vec());
        songs.iter().enumerate().map(|(i, one)| {
            let what = if session { Take::Session(i) } else { Take::From(songs.clone(), i, None) };
            let row = line(Song::pick((id, i), one, what, now, starting.as_deref(), cx), now, p, &act, window, cx);
            if cx.reduce_motion() { row } else { crate::feel::arrive(SharedString::from(format!("{id} {} {i}", songs[0].id())), div().w_full().child(row), 0.26 + 0.03 * i.min(8) as f32, point(0.0, 10.0 + 3.0 * i.min(8) as f32), crate::feel::ease_out).into_any_element() }
        }).collect()
    };
    if !s.songs.is_empty() {
        let rows = rows(&s.songs, "find-song", true, window, cx);
        all = all.child(part(if s.private { t!("De tu historial") } else { t!("Canciones") }, None, grid(rows, inner)));
    } else if s.thinking {
        all = all.child(part(t!("Canciones"), None, grid(waiting(if inner < 640.0 { 5 } else { super::cabin::across(inner + 16.0, 300.0, 12.0).0 * 2 }, 44.0, p), inner)));
    }
    // What the catalogue has by those very words comes at once, while he thinks of the rest.
    // Only the ones that really say them: a mood has no songs by its name.
    let asked = bruh_system::words::fold(&s.ask);
    let says = |h: &bruh_system::music::Pick| { let all = bruh_system::words::fold(&h.label()); asked.split_whitespace().all(|w| all.contains(w)) };
    let hits: Vec<_> = s.hits.iter().filter(|h| says(h) && !s.songs.iter().any(|k| k.id() == h.id())).take(6).cloned().collect();
    if !hits.is_empty() && s.who.is_none() { let rows = rows(&hits, "find-hit", false, window, cx); all = all.child(part(t!("Con esas palabras"), None, grid(rows, inner))); }
    all
}
