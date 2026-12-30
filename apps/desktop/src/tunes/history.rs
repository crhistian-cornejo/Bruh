//! The history: the songs kept and what was listened to.
use crate::speech::tip::Named as _;
use super::{Shelf, cabin::{self, Paint, Song, Take, cover_of, display, enter, heading, line, picture, title}, kit::Act, now::Now};
use crate::{look::glyph, room::Room};
use bruh_system::{music::{Entry, Pick, Play, Summary, duration}, words::now as unix};
use chrono::{Local, TimeZone};
use gpui::{prelude::*, *};
use std::rc::Rc;

/// What was counted, and of what: the songs heard, the days and the hour. It is not counted again at every drawing.
pub type Past = Option<((usize, u32, u64), Rc<Summary>, Rc<Vec<Play>>)>;
fn past(room: &mut Room) -> Option<(Rc<Summary>, Rc<Vec<Play>>)> {
    let days = room.parts.tunes.span;
    let plays = room.music.as_ref()?.listening.plays();
    let key = (plays.len(), days, (unix() / 600.0) as u64);
    if let Some((k, all, lately)) = &room.parts.tunes.past && *k == key { return Some((all.clone(), lately.clone())) }
    let from = since(days, unix());
    // Each one once, the last time it was heard.
    let mut seen = std::collections::BTreeSet::new();
    let lately: Vec<Play> = plays.iter().rev().filter(|x| x.start >= from && seen.insert(x.key())).take(18).cloned().collect();
    let all = (Rc::new(Summary::new(plays, from)), Rc::new(lately));
    room.parts.tunes.past = Some((key, all.0.clone(), all.1.clone()));
    Some(all)
}

/// From when a period counts: today starts at its first hour.
pub fn since(days: u32, at: f64) -> f64 {
    if days == 1 { Local.timestamp_opt(at as i64, 0).single().and_then(|t| t.date_naive().and_hms_opt(0, 0, 0)).and_then(|d| Local.from_local_datetime(&d).earliest()).map_or(at - 86_400.0, |d| d.timestamp() as f64) }
    else { at - days as f64 * 86_400.0 }
}
/// How long ago, in words.
pub fn ago(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    if s < 60 { t!("hace un momento").into() }
    else if s < 3600 { let n = s / 60; if n == 1 { t!("hace 1 minuto").into() } else { tf!("hace {n} minutos", n = n) } }
    else if s < 86_400 { let n = s / 3600; if n == 1 { t!("hace 1 hora").into() } else { tf!("hace {n} horas", n = n) } }
    else { let n = s / 86_400; if n == 1 { t!("hace 1 día").into() } else { tf!("hace {n} días", n = n) } }
}
fn times(n: usize) -> String { if n == 1 { t!("1 vez").into() } else { tf!("{n} veces", n = n) } }

fn figure(value: String, words: &'static str, p: &Paint) -> Div {
    div().flex_1().min_w_0().px(px(18.0)).py(px(14.0)).flex().flex_col().gap(px(2.0)).rounded(px(16.0)).bg(p.lift)
        .child(div().w_full().truncate().font_family(display()).text_size(px(32.0)).line_height(px(36.0)).font_weight(FontWeight::BOLD).child(value)).child(div().text_size(px(13.0)).text_color(p.soft).child(words))
}
/// One of the most heard: how much, against the first, is the light behind it.
fn ranked(id: ElementId, e: &Entry, detail: &str, most: f64, round: bool, art: Option<super::art::Art>, p: &Paint, act: &Act, take: Option<Take>) -> AnyElement {
    let (part, act, more) = ((e.seconds / most.max(1.0)).clamp(0.04, 1.0) as f32, act.clone(), p.lift);
    div().id(id).relative().w_full().h(px(56.0)).px(px(8.0)).flex().items_center().gap(px(12.0)).rounded(px(12.0)).overflow_hidden()
        .child(div().absolute().left_0().top_0().bottom_0().w(relative(part)).rounded(px(12.0)).bg(p.ink.opacity(if p.ink.l > 0.5 { 0.07 } else { 0.055 })))
        .child(div().relative().child(picture(art, 40.0, if round { 20.0 } else { 8.0 }, if round { "user" } else { "music" }, p.ink)))
        .child(div().relative().flex_1().min_w_0().flex().flex_col().child(div().w_full().truncate().text_size(px(14.0)).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(e.name.clone())).when(!detail.is_empty(), |d| d.child(div().w_full().truncate().text_size(px(13.0)).line_height(px(17.0)).text_color(p.soft).child(detail.to_owned()))))
        .child(div().relative().flex_none().text_size(px(13.0)).text_color(p.soft).child(times(e.plays)))
        .when_some(take, |d, what| d.cursor_pointer().hover(move |s| s.bg(more)).active(|s| s.opacity(0.8)).on_click(move |_, _, cx| cabin::take(&act, &what, cx)))
        .into_any_element()
}

/// The whole width: how much, the most heard side by side, what was heard last and what was kept.
pub fn page(room: &mut Room, now: &Now, p: &Paint, (wide, pad): (f32, f32), window: &mut Window, cx: &mut Context<Room>) -> Div {
    let days = room.parts.tunes.span;
    let Some((summary, lately)) = past(room) else { return div() };
    let Some(m) = &mut room.music else { return div() };
    let kept: Vec<Play> = m.listening.kept.clone();
    let keeping = m.listening.keeping();
    let starting = m.view.starting.clone();
    // The history keeps names; their pictures are looked for once.
    let mut sleeve = |artist: &str, title: &str, cx: &mut App| { let url = m.sleeve(artist, title); cover_of(url.as_deref(), cx) };
    let songs_art: Vec<_> = summary.tracks.iter().map(|e| sleeve(&e.detail, &e.name, cx)).collect();
    let lately_art: Vec<_> = lately.iter().map(|x| sleeve(&x.artist, &x.title, cx)).collect();
    let kept_art: Vec<_> = kept.iter().take(24).map(|x| sleeve(&x.artist, &x.title, cx)).collect();
    let artists_art: Vec<_> = summary.artists.iter().map(|e| { let url = m.face(&e.name); cover_of(url.as_deref(), cx) }).collect();
    let (act, inner) = (cx.weak_entity(), wide - pad * 2.0);
    let two = inner >= 700.0;
    let names = [t!("Hoy"), t!("7 días"), t!("30 días")];
    const SPANS: [u32; 3] = [1, 7, 30];
    let chosen = SPANS.iter().position(|d| *d == days).unwrap_or(1);
    let set = act.clone();
    let picker = bruh_ui::components::Tabs::new("history-span", names, chosen).on_change(move |&i, _, cx| { let _ = set.update(cx, |room, cx| { room.parts.tunes.span = SPANS[i]; cx.notify(); }); });
    let head = div().w_full().flex().flex_wrap().items_center().justify_between().gap(px(12.0)).child(title(t!("Historial"))).child(div().w(px(230.0)).child(picker));
    let mut all = div().w_full().px(px(pad)).pt(px(66.0)).flex().flex_col().gap(px(26.0)).child(head);
    let columns = ((inner + 12.0) / 302.0).floor().max(1.0);
    let w = (inner - 12.0 * (columns - 1.0)) / columns;
    if summary.plays == 0 {
        all = all.child(div().w_full().max_w(px(460.0)).text_color(p.soft).child(if keeping { t!("Aún no hay escuchas en este periodo. Pon algo en Spotify, Apple Music o YouTube Music.") } else { t!("El historial está en pausa.") }));
    } else {
        let numbers = div().w_full().flex().gap(px(12.0)).child(figure(duration(summary.minutes), t!("escuchado"), p))
            .child(figure(summary.songs.to_string(), if summary.songs == 1 { t!("canción") } else { t!("canciones") }, p))
            .child(figure(summary.bpm.map_or("—".into(), |b| b.to_string()), t!("BPM medio"), p));
        all = all.child(enter("history", 0, numbers, cx));
        let songs: Vec<AnyElement> = { let most = summary.tracks.first().map_or(1.0, |e| e.seconds); summary.tracks.iter().enumerate().map(|(i, e)| ranked(("history-song", i).into(), e, &e.detail, most, false, songs_art[i].clone(), p, &act, Some(Take::Pick(Pick::new(&e.detail, &e.name, ""))))).collect() };
        let artists: Vec<AnyElement> = { let most = summary.artists.first().map_or(1.0, |e| e.seconds); summary.artists.iter().enumerate().map(|(i, e)| ranked(("history-artist", i).into(), &Entry { detail: String::new(), ..e.clone() }, "", most, true, artists_art[i].clone(), p, &act, Some(Take::Open(Shelf::Who(bruh_system::music::lead(&e.name)))))).collect() };
        let column = |words: &'static str, rows: Vec<AnyElement>| div().flex_1().min_w_0().when(!two, |d| d.w_full()).flex().flex_col().gap(px(4.0)).child(div().h(px(32.0)).child(heading(words))).children(rows);
        all = all.child(enter("history", 1, div().w_full().flex().gap(px(28.0)).when(!two, |d| d.flex_col()).child(column(t!("Canciones"), songs)).child(column(t!("Artistas"), artists)), cx));
        let mut grid = div().w_full().flex().flex_wrap().gap_x(px(12.0)).gap_y(px(2.0));
        for (i, x) in lately.iter().enumerate() {
            let on = cabin::plays(now, &x.artist, &x.title);
            grid = grid.child(div().w(px(w)).child({ let pick = Pick::new(&x.artist, &x.title, ""); let busy = starting.as_deref() == Some(&pick.id()); line(Song { art: lately_art[i].clone(), detail: &x.artist, who: &x.artist, tail: ago(unix() - x.start), on, busy, ..Song::new(("history-last", i), &x.title, Take::Pick(pick)) }, now, p, &act, window, cx) }));
        }
        all = all.child(enter("history", 2, div().w_full().flex().flex_col().gap(px(6.0)).child(heading(t!("Lo último que sonó"))).child(div().mx(px(-8.0)).child(grid)), cx));
    }
    if !kept.is_empty() {
        let mut grid = div().w_full().flex().flex_wrap().gap_x(px(12.0)).gap_y(px(2.0));
        for (i, x) in kept.iter().take(24).enumerate() {
            let (pick, key) = (Pick::new(&x.artist, &x.title, ""), x.key());
            let (on, busy) = (cabin::plays(now, &x.artist, &x.title), starting.as_deref() == Some(&pick.id()));
            let row = line(Song { art: kept_art[i].clone(), detail: &x.artist, who: &x.artist, on, busy, ..Song::new(("kept", i), &x.title, Take::Pick(pick)) }, now, p, &act, window, cx);
            grid = grid.child(div().w(px(w)).flex().items_center().child(div().flex_1().min_w_0().child(row)).child(crate::feel::stir(("unkeep", i), div().id(("unkeep", i)).size(px(26.0)).flex_none().flex().items_center().justify_center().rounded_full().cursor_pointer().hover({ let c = p.lift; move |s| s.bg(c) }).child(glyph("x", 14.0, p.soft))
                .aria_label(t!("Quitar de guardadas")).says(t!("Quitar de guardadas"), "").on_click(cx.listener(move |room, _, _, cx| { if let Some(m) = &mut room.music { m.listening.unkeep(&key) } cx.notify(); })))));
        }
        let rest = (kept.len() > 24).then(|| div().text_size(px(13.0)).text_color(p.soft).child(tf!("Y {} más.", kept.len() - 24)));
        all = all.child(enter("history", 3, div().w_full().flex().flex_col().gap(px(6.0)).child(heading(t!("Guardadas"))).child(div().mx(px(-8.0)).child(grid)).children(rest), cx));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::{ago, since, times};
    #[test]
    fn periods_and_how_long_ago() {
        let at = 1_800_000_000.0;
        assert_eq!(since(7, at), at - 604_800.0);
        assert!(since(1, at) <= at && at - since(1, at) <= 90_000.0);
        assert_eq!((ago(5.0), ago(61.0), ago(7_200.0), ago(200_000.0)), ("hace un momento".into(), "hace 1 minuto".into(), "hace 2 horas".into(), "hace 2 días".into()));
        assert_eq!((times(1), times(3)), ("1 vez".into(), "3 veces".into()));
    }
}
