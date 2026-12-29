//! The page of somebody: their picture whole beside their name, what is most heard of theirs and what they have just released.
use super::{Shelf, cabin::{At, Paint, Song, Take, cover_of, display, enter, faces, line, notice, part, pill, plays, strip, tile, waiting}, glyphs::{self, Mark}, kit::{order, swap}, now::Now};
use crate::{feel, room::Room, speech::tip::Named as _};
use bruh_system::{music::{Control, RADIO, Record, lead}, words::fold};
use chrono::{Datelike, NaiveDate};
use gpui::{prelude::*, *};

/// When it came out: the day while it is new, then the year.
pub(super) fn day(released: &str, today: NaiveDate) -> String {
    let Ok(at) = NaiveDate::parse_from_str(released, "%Y-%m-%d") else { return released.to_owned() };
    match (today - at).num_days() { 0 => t!("Hoy").into(), 1 => t!("Ayer").into(), n @ 2..=6 => tf!("Hace {n} días", n = n), 7..=13 => t!("Hace 1 semana").into(), n @ 14..=59 => tf!("Hace {n} semanas", n = n / 7), n @ 60..=330 => tf!("Hace {n} meses", n = n / 30), _ => at.year().to_string() }
}
/// 3295578 is «3.295.578», which is read at a glance.
fn grouped(n: u64) -> String {
    let (digits, dot) = (n.to_string(), if bruh_lang::now() == bruh_lang::Lang::Es { '.' } else { ',' });
    digits.chars().enumerate().flat_map(|(i, c)| (i > 0 && (digits.len() - i) % 3 == 0).then_some(dot).into_iter().chain([c])).collect()
}
/// A single is its song; a record has a page.
fn opens(r: &Record) -> Take { match r.mix() { Some(mix) if !r.single => Take::Open(Shelf::List(mix)), _ => Take::Pick(r.song("")) } }

/// `name` is who was asked for; without it, whoever plays.
pub(super) fn page(room: &mut Room, name: Option<&str>, now: &Now, p: &Paint, at: &At, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let act = cx.weak_entity();
    let still = cx.reduce_motion();
    let Some(m) = &room.music else { return div() };
    let known = match name { Some(name) => m.artist(name), None => m.view.artist.clone() };
    let loading = known.is_none();
    let known = known.unwrap_or_else(|| std::sync::Arc::new(bruh_system::music::Artist::default()));
    let starting = m.view.starting.clone();
    let shown = if !known.name.is_empty() { known.name.clone() } else { name.map(str::to_owned).or_else(|| now.song.as_ref().map(|s| lead(&s.artist))).unwrap_or_default() };
    let (small, pad, inner) = (at.small, at.pad, at.inner());
    let hero = if small { let cap = (at.tall * 0.62).max(120.0); (at.wide * 0.86).clamp(300.0_f32.min(cap), cap) } else { (at.tall * 0.46).clamp(300.0, 430.0) };
    // The picture stays behind the page as it goes up, and the name leaves before it.
    let slow = if still { 0.0 } else { at.gone * 0.3 };
    let left = (1.0 - at.gone / (hero * 0.72)).clamp(0.0, 1.0);
    // It is almost square, as it came, at the right of the name and not under it: no face is cut nor written over.
    let wide = if small { at.wide } else { (hero * 1.28).min(at.wide * 0.62) };
    let picture = p.portrait.then(|| div().absolute().right_0().top(px(slow)).w(px(wide)).h(px(hero)).child(img(p.photo.melt(wide, hero, small, at.seam, cx)).size_full().object_fit(ObjectFit::Fill)));
    let free = if small { inner } else if p.portrait { (at.wide - wide * 0.78 - pad).max(inner * 0.5) } else { inner };
    // The name is as large as it fits in one line, and then in two.
    let letters = shown.chars().count().max(1) as f32;
    let size = (free / (letters * 0.43)).clamp(if small { 38.0 } else { 46.0 }, if small { 56.0 } else { 80.0 });
    // Narrow, the name goes under the face: the head is as tall as what is seen of the picture and the words under it.
    let lines = (letters * 0.45 * size / free).ceil().clamp(1.0, 2.0);
    let head_tall = if !p.portrait { if small { 230.0 } else { hero } } else if small { hero * 0.82 + lines * size * 1.08 + if known.listeners.is_some() { 96.0 } else { 72.0 } } else { hero };
    let written = swap("who-name", shown.clone(), 0.3, window, cx, move |name: &String| div().w_full().line_clamp(2).font_family(display()).text_size(px(size)).line_height(px(size * 1.08)).font_weight(FontWeight::BOLD).child(SharedString::from(name.clone())).into_any_element());
    // While one of theirs plays, the button stops it.
    let theirs = now.song.as_ref().is_some_and(|s| fold(&lead(&s.artist)) == fold(&shown));
    let playing = theirs && now.playing();
    let (solid, on_solid) = if p.dark { (white(), black().opacity(0.86)) } else { (p.ink, white()) };
    let ready = theirs || !known.songs.is_empty();
    let busy = known.songs.first().is_some_and(|s| starting.as_deref() == Some(&s.id()));
    let says = if playing { t!("Pausar") } else { t!("Reproducir") };
    let play = feel::tap("who-play", move |t, _, _| div().size(px(48.0 * t.scale)).flex().items_center().justify_center().rounded_full().bg(solid.opacity(1.0 - 0.12 * t.light)).child(if busy { crate::scenery::loops::spinner("who-starts", on_solid).into_any_element() } else { glyphs::mark(if playing { Mark::Pause } else { Mark::Play }, 22.0, on_solid) }))
        .size(px(48.0)).flex_none().when(!ready, |d| d.opacity(0.4)).aria_label(says).says(says, "").on_click({ let (act, who) = (act.clone(), known.name.clone()); move |_, _, cx| if theirs { order(&act, cx, |m| m.control(Control::Toggle)) } else if ready { super::cabin::take(&act, &Take::Artist(who.clone(), 0), cx) } });
    // The radio of whoever plays is the known one; of another, it goes by their name.
    let asked = if theirs { bruh_lang::tr(RADIO).to_owned() } else { tf!("Radio de {name}", name = shown) };
    let radio = pill("who-radio", t!("Radio"), 40.0, p.lift, p.ink).says(t!("Canciones de quien se le parece"), "").on_click(cx.listener(move |room, _, _, cx| super::cabin::beg(room, &asked, cx)));
    let kept = super::place(&super::pinned(room), &shown).is_some();
    let says = if kept { t!("Desanclar") } else { t!("Anclar en la barra") };
    let (ground, ink) = if kept { (p.ink, if p.dark { black().opacity(0.86) } else { white() }) } else { (p.lift, p.ink) };
    let hold = feel::tap("who-pin", move |t, _, _| div().size(px(40.0 * t.scale)).flex().items_center().justify_center().rounded_full().bg(ground).child(crate::look::glyph("pin", 18.0, ink))).size(px(40.0)).flex_none().aria_label(says).says(says, "")
        .on_click({ let who = shown.clone(); cx.listener(move |room, _, _, cx| super::pin(room, &who, cx)) });
    let heard = known.listeners.map(|n| div().text_size(px(14.0)).line_height(px(18.0)).text_color(p.soft).child(tf!("{n} oyentes al mes", n = grouped(n))));
    let head = div().relative().w_full().h(px(head_tall)).flex_none().children(picture)
        .child(div().absolute().left(px(pad)).bottom(px(if small { 14.0 } else { 26.0 })).w(px(if small { inner } else { free })).opacity(left).flex().flex_col().gap(px(6.0))
            .child(written).children(heard).child(div().pt(px(10.0)).flex().items_center().gap(px(10.0)).child(play).child(radio).child(hold)));
    let mut all = div().w_full().flex().flex_col().child(head).children(notice(now).map(|n| div().px(px(pad)).pb(px(16.0)).child(n)));
    let block = |kid: Div| div().w_full().px(px(pad)).pt(px(if small { 24.0 } else { 30.0 })).child(kid);
    if loading { return all.child(block(part(t!("Populares"), None, div().mx(px(-8.0)).children(waiting(5, 44.0, p))))) }
    if known.songs.is_empty() && known.records.is_empty() {
        let who = shown.clone();
        return all.child(block(div().flex().flex_wrap().items_center().gap(px(12.0)).child(div().text_color(p.soft).child(t!("No encontré su música ahora."))).child(pill("who-again", t!("Volver a buscar"), 32.0, p.lift, p.ink).on_click(cx.listener(move |room, _, _, cx| { if let Some(m) = &mut room.music { m.look(&who) } cx.notify(); })))));
    }
    // What is most heard and what is newest, side by side: the two things somebody comes here for.
    let aside = inner >= 620.0;
    let today = chrono::Local::now().date_naive();
    let whole = window.use_keyed_state(SharedString::from(format!("who-all-{shown}")), cx, |_, _| false);
    let many = if *whole.read(cx) { known.songs.len() } else { 5 };
    let popular = (!known.songs.is_empty()).then(|| {
        let rows: Vec<_> = known.songs.iter().take(many).enumerate().map(|(i, s)| {
            // Whose page it is goes without saying: only who else sings it is said.
            let with = s.artist.split([',', '&']).skip(1).map(str::trim).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", ");
            let album = if s.reason.is_empty() { s.year.clone() } else { s.reason.clone() };
            let detail = if with.is_empty() { album } else { tf!("con {names}", names = with) };
            let song = Song { detail: &detail, who: "", help: "", ..Song::pick(("who-song", i), s, Take::Artist(known.name.clone(), i), now, starting.as_deref(), cx) };
            line(song, now, p, &act, window, cx)
        }).collect();
        let more = (known.songs.len() > 5).then(|| { let (open, whole) = (many > 5, whole.clone()); let (ink, soft) = (p.ink, p.soft); div().id("who-more").text_size(px(13.0)).text_color(soft).cursor_pointer().hover(move |d| d.text_color(ink)).child(if open { t!("Ver menos") } else { t!("Ver más") }).on_click(move |_, _, cx| whole.update(cx, |w, cx| { *w = !*w; cx.notify(); })).into_any_element() });
        part(t!("Populares"), more, div().mx(px(-8.0)).flex().flex_col().children(rows))
    });
    let newest: Vec<&Record> = known.records.iter().filter(|r| !remade(&r.name)).chain(known.records.iter().filter(|r| remade(&r.name))).take(4).collect();
    let fresh = (!newest.is_empty()).then(|| {
        let rows: Vec<_> = newest.iter().enumerate().map(|(i, r)| {
            let kind = if r.single { t!("Sencillo") } else { t!("Álbum") };
            let when = day(&r.released, today);
            let detail = if when.is_empty() { kind.to_owned() } else { format!("{kind}, {}", when.to_lowercase()) };
            let what = opens(r);
            let busy = matches!(&what, Take::Pick(s) if starting.as_deref() == Some(&s.id()));
            let on = r.single && plays(now, &r.artist, &r.name);
            line(Song { side: 58.0, art: cover_of(r.art.as_deref(), cx), detail: &detail, on, busy, ..Song::new(("who-new", i), &r.name, what) }, now, p, &act, window, cx)
        }).collect();
        part(t!("Lo más nuevo"), None, div().mx(px(-8.0)).flex().flex_col().children(rows))
    });
    let two = div().w_full().flex().items_start().gap(px(if aside { 40.0 } else { 26.0 })).when(!aside, |d| d.flex_col()).children(popular.map(|d| d.flex_1())).children(fresh.map(|d| d.flex_1()));
    all = all.child(enter("who", 1, block(two), cx));
    let side = if small { 132.0 } else { 160.0 };
    let shown_new: Vec<&str> = newest.iter().map(|r| r.name.as_str()).collect();
    let records: Vec<&Record> = known.records.iter().filter(|r| !r.single || !shown_new.contains(&r.name.as_str())).collect();
    let (again, mut records): (Vec<&Record>, Vec<&Record>) = records.into_iter().partition(|r| remade(&r.name));
    records.extend(again);
    if !records.is_empty() {
        let covers = records.iter().enumerate().map(|(i, r)| { let art = cover_of(r.art.as_deref(), cx); let open = opens(r); let play = r.mix().map_or(Take::Pick(r.song("")), Take::Mix); let busy = r.mix().is_some_and(|m| starting.as_deref() == Some(&m.id())); tile(("who-record", i).into(), side, art, None, &r.name, &r.year, busy, p, open, Some(play), &act) }).collect();
        let (row, arrows) = strip("who-records", 18.0, p, covers, window, cx);
        all = all.child(enter("who", 2, block(part(t!("Discos"), arrows.map(IntoElement::into_any_element), row)), cx));
    }
    if !known.alike.is_empty() {
        let who = known.alike.iter().map(|a| (a.name.clone(), cover_of(a.photo.as_deref(), cx))).collect();
        all = all.child(enter("who", 3, block(faces("who-alike", tf!("Quien oye a {name} también oye", name = shown), who, small, p, &act, window, cx)), cx));
    }
    if !known.lists.is_empty() {
        let covers = known.lists.iter().take(12).enumerate().map(|(i, m)| { let art = cover_of(m.art.as_deref(), cx); tile(("who-list", i).into(), side, art, Some(&m.app), &m.name, "", starting.as_deref() == Some(&m.id()), p, Take::Open(Shelf::List(m.clone())), Some(Take::Mix(m.clone())), &act) }).collect();
        let (row, arrows) = strip("who-lists", 18.0, p, covers, window, cx);
        all = all.child(enter("who", 4, block(part(t!("Listas donde suena"), arrows.map(IntoElement::into_any_element), row)), cx));
    }
    all
}
/// Another version of something that was already out is not what somebody has new.
fn remade(name: &str) -> bool { let name = fold(name); ["version", "remix", "acoustic", "live", "sped up", "slowed", "extended", "instrumental", "remaster"].iter().any(|w| name.split(['(', '[', '-']).skip(1).any(|part| part.contains(w))) }

#[cfg(test)]
mod tests {
    use super::{day, grouped, remade};
    use chrono::NaiveDate;
    #[test]
    fn many_listeners_are_read_at_a_glance() { assert_eq!((grouped(950).as_str(), grouped(3_295_578).len()), ("950", 9)); }
    #[test]
    fn what_is_new_says_how_new() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        assert_eq!([day("2026-12-24", today), day("2026-12-04", today), day("2026-09-01", today), day("2019-05-01", today), day("2019", today)], ["Hoy", "Hace 2 semanas", "Hace 3 meses", "2019", "2019"].map(String::from));
        assert!(remade("Repeat It (2015 Version)") && remade("Weightless (Acoustic Version)") && !remade("Not Giving Up On Us") && !remade("Alive"));
    }
}
