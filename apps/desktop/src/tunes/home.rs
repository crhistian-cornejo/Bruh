//! The start: him, who plays, whoever the user hears the most, and the lists of each service.
use super::{Shelf, art, cabin::{At, HERO, Paint, Take, across, asking, beg, cover_of, display, enter, faces, him, mix_art, notice, part, pill, poster, take, tile}, kit::swap, now::Now};
use crate::{room::Room, speech::tip::Named as _, stage::dive};
use bruh_figure::CANVAS;
use bruh_system::{music::{ALIKE, ERA, Mix, RADIO, lead}, words::{fold, now as unix}};
use gpui::{prelude::*, *};

/// What he says, and whether it may be pressed. What he is asked for is said in the page of the search.
fn says(room: &Room, now: &Now) -> (String, bool) {
    if room.music.is_none() { return (String::new(), false) }
    if now.choices.tips && let Some(title) = &now.suggestion { return (tf!("¿Probamos con {title}?", title = title), true) }
    (if now.playing() { t!("Buena elección. ¿Seguimos por ahí?") } else { t!("¿Qué te pongo?") }.into(), false)
}
/// Whoever weighs most in the history. It is counted again only when something else has been heard.
fn often(room: &mut Room) -> Vec<String> {
    let Some(m) = &room.music else { return vec![] };
    let heard = m.listening.plays().len();
    if room.parts.tunes.often.0 != heard + 1 {
        let mut all: Vec<String> = vec![];
        for name in m.listening.log.taste(unix(), 24) { let name = lead(&name); if !name.is_empty() && !all.iter().any(|a| fold(a) == fold(&name)) { all.push(name) } }
        all.truncate(14);
        room.parts.tunes.often = (heard + 1, all);
    }
    room.parts.tunes.often.1.clone()
}

/// Him with his field, who plays, those the user hears the most and the lists of each service.
pub(super) fn page(room: &mut Room, now: &Now, p: &Paint, at: &At, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let act = cx.weak_entity();
    let (small, pad, gone, inner) = (at.small, at.pad, at.gone, at.inner());
    let Some(v) = room.music.as_ref().map(|m| m.view.clone()) else { return div() };
    // Him, what he says and the field.
    let (words, pressed) = says(room, now);
    let suggestion = now.suggestion.clone();
    // Who plays goes beside him when there is room, and the lists take the rest.
    let playing = v.artist.clone().filter(|_| Shelf::Artist.some(room));
    let aside = inner >= 860.0 && playing.is_some();
    let letter = if small { 26.0 } else if inner < 980.0 { 32.0 } else { 38.0 };
    let said = swap("music-said", words, 0.26, window, cx, move |words: &String| div().w_full().line_clamp(3).font_family(display()).text_size(px(letter)).line_height(px(letter * 1.24)).font_weight(FontWeight::BOLD).child(words.clone()).into_any_element());
    let said = div().id("music-said-line").w_full().child(said)
        .when(pressed, |d| d.cursor_pointer().says(t!("Reproducir"), "").on_click(cx.listener(move |room, _, _, cx| { if let (Some(m), Some(title)) = (&mut room.music, &suggestion) { m.play_suggestion(title) } cx.notify(); })));
    let figure = if small { 104.0 } else { 168.0 };
    let up = gone > HERO;
    // Already up in the bar: his place and the one of the field are kept.
    let bruh = (!dive::beside(room, cx)).then(|| if up { div().w(px(figure)).h(px(figure * CANVAS.1 / CANVAS.0)).into_any_element() } else { him(room, now, figure, v.session.thinking, window, cx) });
    let field = if up { div().h(px(42.0)) } else { asking(room, v.session.thinking, 42.0, !small, window, cx) }.w_full().max_w(px(560.0)).pl(px(18.0));
    let asks: &[&'static str] = if now.song.is_some() { &[ALIKE, RADIO, ERA, mark!("Más tranquilo"), mark!("Con más energía")] } else { &[mark!("Para concentrarme"), mark!("Para cocinar"), mark!("Con más energía")] };
    let mut pills = div().w_full().flex().flex_wrap().gap(px(6.0));
    for (i, words) in asks.iter().enumerate() {
        let said = bruh_lang::tr(words);
        pills = pills.child(pill(("music-pill", i), said, 30.0, p.lift, p.ink).on_click(cx.listener(move |room, _, _, cx| beg(room, said, cx))));
    }
    pills = pills.child(pill("music-forgotten", t!("Lo que hace tiempo no oyes"), 30.0, p.lift, p.ink).says(t!("Sale de tu historial, sin salir de tu equipo"), "").on_click(cx.listener(|room, _, _, cx| { if let Some(m) = &mut room.music { m.forgotten() } super::go(room, Shelf::Find, cx); })));
    let bruh = bruh.map(|b| div().flex_none().ml(px(-figure * 0.14)).mt(px(-figure * 0.24)).mb(px(-figure * 0.04)).child(b));
    let hero = if small { div().w_full().flex().flex_col().gap(px(12.0)).child(div().w_full().flex().items_center().gap(px(4.0)).children(bruh).child(div().flex_1().min_w_0().child(said))).child(field).child(pills) }
        else { div().flex_1().min_w_0().flex().items_center().gap(px(14.0)).children(bruh).child(div().flex_1().min_w_0().flex().flex_col().gap(px(12.0)).child(said).child(field).child(pills)) };
    let face = playing.as_ref().and_then(|a| a.photo.as_deref()).and_then(|a| art::portrait(a, cx)).unwrap_or_else(|| p.photo.clone());
    let card = |w: f32, cx: &mut Context<Room>| playing.as_ref().map(|a| poster(("music-poster", 0usize).into(), w, face.top(w, 208.0, 0.98, cx), &a.name, t!("Suena ahora"), None, white()).on_click(cx.listener(|room, _, _, cx| super::go(room, Shelf::Artist, cx))).into_any_element());
    let beside = if aside { card(300.0, cx) } else { None };
    let mut all = div().w_full().px(px(pad)).pt(px(if small { 68.0 } else { 62.0 })).flex().flex_col().gap(px(28.0)).children(notice(now)).child(div().w_full().flex().items_center().gap(px(28.0)).child(hero).children(beside));
    // Who plays and what each service made for the user, large.
    let mut big = vec![];
    let (n, _) = across(inner, 270.0, 16.0);
    // As many as there are fill the row.
    let many = n.min(v.for_you.len() + usize::from(playing.is_some() && !aside)).max(1) as f32;
    // Alone it does not stretch: a face would be cut to a strip.
    let w = ((inner - 16.0 * (many - 1.0)) / many).min(420.0);
    if !aside { big.extend(card(w, cx)); }
    let fits = n.max(2).saturating_sub(big.len());
    for (i, mix) in v.for_you.iter().take(fits).enumerate() {
        let art = mix_art(room, mix, cx);
        let Some(art) = art else { big.push(div().w(px(w)).h(px(208.0)).rounded(px(20.0)).bg(p.lift).into_any_element()); continue };
        let photo = art::from_cover(&format!("poster {}", mix.id()), &art, cx).top(w, 208.0, 0.98, cx);
        let (what, act) = (Take::Open(Shelf::List(mix.clone())), act.clone());
        big.push(poster(("music-poster", i + 1).into(), w, photo, &mix.name, &mix.detail, Some(&mix.app), white()).on_click(move |_, _, cx| take(&act, &what, cx)).into_any_element());
    }
    if !big.is_empty() { all = all.child(enter("home", 1, div().w_full().flex().flex_wrap().gap(px(16.0)).children(big), cx)); }
    // Those the user hears the most, by what was heard in any of the three services.
    let often = often(room);
    if !often.is_empty() {
        let who = often.into_iter().map(|name| { let photo = room.music.as_mut().and_then(|m| m.face(&name)); (name, cover_of(photo.as_deref(), cx)) }).collect();
        all = all.child(enter("home", 2, faces("home-often", t!("Los que más escuchas").into(), who, small, p, &act, window, cx), cx));
    }
    if let Some(a) = playing.as_ref().filter(|a| !a.alike.is_empty()) {
        let who = a.alike.iter().map(|n| (n.name.clone(), cover_of(n.photo.as_deref(), cx))).collect();
        all = all.child(enter("home", 3, faces("home-alike", tf!("Quien oye a {name} también oye", name = a.name), who, small, p, &act, window, cx), cx));
    }
    let (_, w) = across(inner, if small { 128.0 } else { 150.0 }, 18.0);
    let shelf = |name: &'static str, id: &'static str, mixes: &[Mix], n: usize, cx: &mut Context<Room>| {
        let covers = mixes.iter().enumerate().map(|(i, mix)| { let art = mix_art(room, mix, cx); tile((id, i).into(), w, art, Some(&mix.app), &mix.name, &mix.detail, v.starting.as_deref() == Some(&mix.id()), p, Take::Open(Shelf::List(mix.clone())), Some(Take::Mix(mix.clone())), &act) }).collect::<Vec<_>>();
        enter("home", n, part(name, None, div().w_full().flex().flex_wrap().gap_x(px(18.0)).gap_y(px(16.0)).children(covers)), cx)
    };
    if v.for_you.len() > fits { all = all.child(shelf(t!("Hecho para ti"), "music-made", &v.for_you[fits..], 2, cx)); }
    if !v.mine.is_empty() { all = all.child(shelf(t!("Tus playlists"), "music-mine", &v.mine, 3, cx)); }
    if !v.shelf_problem.is_empty() || (v.mine.is_empty() && v.for_you.is_empty()) {
        let words = if v.loading { t!("Buscando…").to_string() } else if v.shelf_problem.is_empty() { t!("Abre Apple Music, Spotify o YouTube Music y vuelve a buscar.").into() } else { v.shelf_problem.clone() };
        all = all.child(div().flex().flex_wrap().items_center().gap(px(12.0)).child(div().text_color(p.soft).child(words)).when(!v.loading, |d| d.child(pill("music-look", t!("Volver a buscar"), 32.0, p.lift, p.ink).on_click(cx.listener(|room, _, _, cx| { if let Some(m) = &mut room.music { m.load_shelf(true) } cx.notify(); })))));
    }
    all
}
