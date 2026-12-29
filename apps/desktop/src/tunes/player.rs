//! The player at the foot of the page: what plays, where it is and its controls. A click on the cover leaves only the song, large.
use crate::speech::tip::Named as _;
use super::{
    glyphs::{self, Mark}, kit::{self, Act, Scene, order}, menu, now::Now, stage::{self, Show},
};
use crate::{feel::{self, Moving, mix}, room::Room, sides::geometry};
use bruh_system::music::{Control, scene};
use gpui::{prelude::*, *};

/// Where the cover is in each of the two views, so that it can travel from one to the other.
#[derive(Default)]
pub struct Flight { origin: Point<Pixels>, size: Size<Pixels>, small: Bounds<Pixels>, large: Bounds<Pixels>, at: Option<Moving> }
pub type Where = Entity<Flight>;
fn mark_place(flight: &Where, put: impl Fn(&mut Flight, Bounds<Pixels>) + 'static) -> impl IntoElement {
    let flight = flight.clone();
    canvas(move |b, _, cx| flight.update(cx, |f, _| { let at = Bounds::new(point(b.origin.x - f.origin.x, b.origin.y - f.origin.y), b.size); put(f, at) }), |_, _, _, _| {}).absolute().inset_0()
}

/// What the window keeps of the view: what `room.parts.tunes` holds.
#[derive(Clone, Copy)]
pub struct Shown { pub large: bool, pub look: Show }

/// The bar of what plays, of glass over the foot of the page: one row, shorter where there is little room.
#[allow(clippy::too_many_arguments)]
pub fn bar(now: &Now, look: Show, glass: Hsla, glow: Hsla, room: &Act, flight: &Where, flying: bool, wide: f32, lyrics: bool, window: &mut Window, cx: &mut App) -> Div {
    let narrow = wide < 620.0;
    let side = if narrow { 44.0 } else { 56.0 };
    let cover = cover_slot(now, look, side, room, Some((flight, false)), flying, window, cx);
    // Their name leads to their page.
    let to = room.clone();
    let names = div().id("bar-who").min_w_0().child(kit::names("bar-names", now, 14.0, false, window, cx)).when(now.song.is_some(), |d| d.cursor_pointer().says(t!("Ver al artista"), "").on_click(move |_, _, cx| { let _ = to.update(cx, |room, cx| super::go(room, super::Shelf::Artist, cx)); }));
    let moves = kit::transport("bar", now, if narrow { 19.0 } else { 20.0 }, room, window, cx);
    let line = kit::song_line("bar-line", now, glow, false, room, window, cx);
    let (shuffle, again, heart, words) = (shuffle(now, room, window, cx), again(now, room, window, cx), heart(now, "bar", room, window, cx), super::cabin::words_button(now.ink, lyrics, room, window, cx));
    let source = sources(now, wide > 1000.0, room, window, cx);
    let shade = BoxShadow { color: black().opacity(0.16), offset: point(px(0.0), px(16.0)), blur_radius: px(44.0), spread_radius: px(0.0), inset: false };
    let shell = div().relative().w_full().occlude().text_color(now.ink).rounded(px(24.0)).shadow(vec![shade]).child(crate::frost::veil(26.0, glass, 24.0));
    if narrow {
        // One row and the line of the song at its foot; everything else is in the large view, behind the cover.
        return shell.child(div().relative().w_full().h(px(70.0)).pl(px(12.0)).pr(px(10.0)).flex().items_center().gap(px(10.0)).child(cover).child(names.flex_1()).child(words).child(moves.flex_none())
            .child(div().absolute().left(px(24.0)).right(px(24.0)).bottom(px(-1.0)).children(line)));
    }
    let time = now.song.as_ref().filter(|s| s.duration > 0.0).map(|s| (kit::clock(s.time()), format!("−{}", kit::clock(s.duration - s.time()))));
    let clock = |words: String| div().w(px(38.0)).flex_none().text_center().text_size(px(12.0)).text_color(now.ink.opacity(0.7)).font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))).child(words);
    let (gone, left) = time.unzip();
    let middle = div().flex_1().min_w(px(230.0)).max_w(px(440.0)).flex().flex_col().gap(px(3.0))
        .child(div().flex().items_center().justify_center().gap(px(10.0)).child(shuffle).child(moves).child(again))
        .child(div().w_full().flex().items_center().gap(px(6.0)).children(gone.map(clock)).child(div().flex_1().min_w_0().children(line)).children(left.map(clock)));
    let (dancing, to) = (now.active, room.clone());
    let dance = Scene::new(if dancing { t!("Dejar de bailar") } else { t!("Bailar") }, Mark::Icon("face-slightly-smiling"), 18.0).ink(now.ink).active(dancing)
        .show("bar-dance", window, cx, move |_, cx| { let _ = to.update(cx, |room, cx| super::dancing(room, !dancing, cx)); });
    shell.child(div().relative().w_full().h(px(84.0)).pl(px(14.0)).pr(px(16.0)).flex().items_center().gap(px(16.0))
        .child(div().flex_1().min_w_0().flex().items_center().gap(px(12.0)).child(cover).child(names).child(heart))
        .child(middle)
        .child(div().flex_1().min_w_0().flex().items_center().justify_end().gap(px(4.0)).child(source).child(words).child(dance)
            .when(wide > 760.0, |d| d.child(kit::loudness(now, room, window, cx).w(px(if wide > 940.0 { 112.0 } else { 84.0 })).flex_none()))))
}

/// The cover, that opens the large view or comes back from it.
fn cover_slot(now: &Now, look: Show, side: f32, room: &Act, flight: Option<(&Where, bool)>, flying: bool, window: &mut Window, cx: &mut App) -> Div {
    let slot = div().size(px(side)).flex_none().relative().children(flight.map(|(f, large)| mark_place(f, move |f, b| if large { f.large = b } else { f.small = b })));
    if flying { return slot }
    slot.child(cover_button(now, look, side, flight.is_some_and(|f| f.1), room, window, cx))
}
fn cover_button(now: &Now, look: Show, side: f32, large: bool, room: &Act, _: &mut Window, _: &mut App) -> AnyElement {
    let (shot, room) = (now.clone(), room.clone());
    let help: &'static str = if large { t!("Volver") } else { t!("Ver en grande") };
    feel::tap("cover-button", move |p, window, cx| stage::cover_stage("cover", &shot, look, side * p.scale, window, cx))
        .size(px(side)).aria_label(if large { t!("Volver al reproductor") } else { help }).says(help, "")
        .on_click(move |_, _, cx| { let _ = room.update(cx, |room, cx| { room.parts.tunes.view.large = !large; cx.notify(); }); }).into_any_element()
}

pub fn sources(now: &Now, named: bool, room: &Act, window: &mut Window, cx: &mut App) -> AnyElement {
    let auto = now.choices.player == "Auto";
    let app = now.song.as_ref().map(|s| s.app.clone());
    let words = match (&app, auto) { (Some(app), true) => glyphs::service_title(app), (None, true) => t!("Automático").into(), _ => glyphs::service_title(&now.choices.player) };
    let app_none = app.is_none();
    let chip = div().flex().items_center().gap(px(5.0)).pl(px(8.0)).pr(px(9.0)).py(px(3.5)).rounded_full().bg(now.ink.opacity(0.1)).whitespace_nowrap().text_size(px(12.0)).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).text_color(now.ink.opacity(0.92))
        .children(app.map(|a| glyphs::mark(glyphs::service(&a), 16.0, now.ink)))
        .when(named || app_none, |d| d.child(words)).child(glyphs::mark(Mark::Down, 12.0, now.ink.opacity(0.92)));
    let mut rows: Vec<menu::Entry> = [(t!("Automático"), "Auto"), ("Apple Music", "Music"), ("Spotify", "Spotify"), ("YouTube Music", "YouTube Music")].into_iter().map(|(name, id)| {
        let room = room.clone();
        menu::Entry::row(name, now.choices.player == id, move |cx| order(&room, cx, |m| m.choose(bruh_system::music::Choice::Player(id.into()))))
    }).collect();
    rows.push(menu::Entry::Line);
    let (tabs, to) = (now.choices.read_tabs, room.clone());
    rows.push(menu::Entry::row(t!("Leer la pestaña del navegador"), tabs, move |cx| order(&to, cx, |m| m.choose(bruh_system::music::Choice::ReadTabs(!tabs)))));
    if let Some(link) = now.cover_link.clone() {
        rows.push(menu::Entry::Line);
        rows.push(menu::Entry::row(t!("Abrir en Apple Music"), false, move |cx| cx.open_url(&link)));
    }
    menu::button("sources", t!("Elegir reproductor"), chip, rows, window, cx)
}
fn looks(look: Show, room: &Act, window: &mut Window, cx: &mut App) -> AnyElement {
    let room = room.clone();
    Scene::new(look.turn(), look.mark(), 18.0).show("looks", window, cx, move |_, cx| {
        let _ = room.update(cx, |room, cx| { room.parts.tunes.view.look = look.next(); room.body.prefs.set("coverLook", look.next().title()); cx.notify(); });
    })
}
pub fn heart(now: &Now, id: &str, room: &Act, window: &mut Window, cx: &mut App) -> AnyElement {
    let (room, id) = (room.clone(), SharedString::from(format!("{id}-heart")));
    match now.song.as_ref().and_then(|s| s.favorite) {
        Some(on) => Scene::new(if on { t!("Quitar de favoritas") } else { t!("Añadir a favoritas") }, if on { Mark::HeartFull } else { Mark::Heart }, 18.0).ink(now.ink).active(on)
            .show(id.clone(), window, cx, move |_, cx| order(&room, cx, |m| m.flip(Control::Favorite))),
        None => Scene::new(t!("Guardar en Bruh"), Mark::Icon("bookmark"), 18.0).ink(now.ink).disabled(now.song.is_none())
            .show(id.clone(), window, cx, move |_, cx| order(&room, cx, |m| { m.keep_playing(); })),
    }
}
fn shuffle(now: &Now, room: &Act, window: &mut Window, cx: &mut App) -> AnyElement {
    let (on, room) = (now.song.as_ref().is_some_and(|s| s.shuffle), room.clone());
    Scene::new(if on { t!("Quitar aleatorio") } else { t!("Aleatorio") }, Mark::Shuffle, 18.0).ink(now.ink).active(on).disabled(now.song.as_ref().is_none_or(|s| s.limited)).show("shuffle", window, cx, move |_, cx| order(&room, cx, |m| m.flip(Control::Shuffle)))
}
fn again(now: &Now, room: &Act, window: &mut Window, cx: &mut App) -> AnyElement {
    let (on, room) = (now.song.as_ref().is_some_and(|s| s.repeating), room.clone());
    Scene::new(if on { t!("Quitar repetir") } else { t!("Repetir") }, Mark::Repeat, 18.0).ink(now.ink).active(on).disabled(now.song.as_ref().is_none_or(|s| s.limited)).show("repeat", window, cx, move |_, cx| order(&room, cx, |m| m.flip(Control::Repeating)))
}
fn ideas(now: &Now, room: &Act, window: &mut Window, cx: &mut App) -> Div {
    let (song, bpm, to) = (now.song.clone(), now.sound.bpm(), room.clone());
    let (track, ask) = (now.track.clone(), room.clone());
    div().flex().gap(px(2.0))
        .child(Scene::new(t!("Pintar esta canción"), Mark::Brush, 18.0).disabled(now.song.is_none()).show("paint", window, cx, move |window, cx| {
            // The scene goes to the composer: nothing is made until it is sent.
            let Some(song) = &song else { return };
            compose(&to, tf!("Genera una imagen: {}", scene(song, bpm)), false, window, cx);
        }))
        .child(Scene::new(t!("Pedir al chat algo parecido"), Mark::Bubble, 18.0).disabled(now.track.is_empty()).show("alike", window, cx, move |window, cx| {
            compose(&ask, tf!("Estoy escuchando «{track}». Recomiéndame tres canciones con un ritmo parecido y dime por qué.", track = track), true, window, cx);
        }))
}
fn compose(room: &Act, words: String, after: bool, window: &mut Window, cx: &mut App) {
    let _ = room.update(cx, |room, cx| {
        room.fields.text.update(cx, |f, cx| {
            let old = f.value().to_string();
            f.set_value(if after && !old.is_empty() { format!("{old}\n{words}") } else { words }, window, cx);
            f.focus(window, cx);
        });
        cx.notify();
    });
}

/// Only the song. With room, its cover and its controls are one block and the words, large, go beside it; without, one over the other.
#[allow(clippy::too_many_arguments)]
fn large(now: &Now, (left, right): (f32, f32), look: Show, room: &Act, flight: &Where, flying: bool, size: Size<Pixels>, window: &mut Window, cx: &mut App) -> Div {
    let (wide, tall) = (f32::from(size.width), f32::from(size.height));
    let timed = !now.lyrics.cues.is_empty() && now.choices.show_lyrics;
    let words = timed || !now.lyrics.plain.is_empty() && now.choices.show_lyrics;
    let beside = words && wide >= 860.0 && tall >= 480.0;
    let side = large_side(wide, tall, words && !beside, beside);
    let back = { let room = room.clone(); Scene::new(t!("Volver"), Mark::Down, 18.0).show("back", window, cx, move |_, cx| { let _ = room.update(cx, |room, cx| { room.parts.tunes.view.large = false; cx.notify(); }); }) };
    let head = div().absolute().top(px(geometry::TOP)).left(px(16.0 + left)).right(px(16.0 + right)).h(px(geometry::LINE)).flex().items_center().gap(px(4.0)).child(back).child(div().flex_1()).child(looks(look, room, window, cx)).child(ideas(now, room, window, cx)).child(div().pl(px(6.0)).child(sources(now, wide > 560.0, room, window, cx)));
    let cover = cover_slot(now, look, side, room, Some((flight, true)), flying, window, cx);
    let to = room.clone();
    let names = div().flex().flex_none().items_center().gap(px(8.0)).child(div().id("large-who").flex_1().min_w_0().cursor_pointer().child(kit::names("large-names", now, 21.0, false, window, cx)).says(t!("Ver al artista"), "").on_click(move |_, _, cx| { let _ = to.update(cx, |room, cx| super::go(room, super::Shelf::Artist, cx)); })).child(heart(now, "large", room, window, cx));
    // The five of them in a row, under the line of the song.
    let moves = div().w_full().flex().flex_none().items_center().justify_between().child(shuffle(now, room, window, cx)).child(kit::transport("large", now, 27.0, room, window, cx)).child(again(now, room, window, cx));
    let block = side.max(280.0).min(wide - 48.0);
    let controls = div().w(px(block)).flex_none().flex().flex_col().gap(px(14.0)).child(names).children(kit::song_line("large-line", now, white(), true, room, window, cx)).child(moves).when(tall > 560.0, |d| d.child(kit::loudness(now, room, window, cx).w_full()));
    let own = div().flex_none().flex().flex_col().items_center().gap(px(if tall < 620.0 { 16.0 } else { 26.0 })).child(cover);
    let content = if beside {
        let gap = (wide * 0.06).clamp(44.0, 96.0);
        let room_for = (wide - side - gap - 96.0).min(760.0);
        let letter = (room_for / 12.5).clamp(32.0, 58.0);
        div().relative().size_full().pt(px(46.0)).pb(px(20.0)).flex().items_center().justify_center().gap(px(gap)).child(own.child(controls))
            .child(div().w(px(room_for)).h(px(tall - 130.0)).flex_none().child(super::letra::panel("music-lyrics-large", now, letter, room, window, cx)))
    } else {
        div().relative().size_full().pt(px(50.0)).pb(px(18.0)).flex().flex_col().items_center().justify_center().gap(px(if tall < 620.0 { 12.0 } else { 22.0 })).child(own)
            .when(timed, |d| d.child(div().h(px(150.0)).w_full().max_w(px(620.0)).px(px(24.0)).flex_none().font_family(super::cabin::display()).child(super::karaoke::view("sung-large", now, 32.0, window, cx)))).child(controls)
    };
    let escape = { let room = room.clone(); canvas(|_, _, _| {}, move |_, _, window, _| { let room = room.clone(); window.on_key_event(move |e: &KeyDownEvent, phase, _, cx| if phase == DispatchPhase::Bubble && e.keystroke.key == "escape" { let _ = room.update(cx, |room, cx| { room.parts.tunes.view.large = false; cx.notify(); }); }); }).absolute().size_0() };
    div().relative().size_full().text_size(px(13.0)).text_color(white()).child(content).child(head).child(escape)
}
/// How big the cover is in the large view: what is left once everything under it has its place.
pub fn large_side(wide: f32, tall: f32, words: bool, beside: bool) -> f32 {
    let across = if beside { wide * 0.4 } else { wide - 64.0 };
    let under = 46.0 + 20.0 + if tall > 560.0 { 212.0 } else { 172.0 } + if words { 172.0 } else { 0.0 };
    across.min(tall - under).clamp(96.0, 460.0)
}

/// The whole page over its colour, and the song alone when its cover is pressed.
pub fn panel(room: &mut Room, now: &Now, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let act = cx.weak_entity();
    let Shown { large: big, look, .. } = room.parts.tunes.view;
    let flight = window.use_keyed_state("music-flight", cx, |_, _| Flight::default());
    let still = cx.reduce_motion();
    let (p, moving, size, from, to) = flight.update(cx, |f, _| {
        let goal = if big { 1.0 } else { 0.0 };
        let at = f.at.get_or_insert_with(|| Moving::new(goal));
        if still { at.jump(goal) } else { at.to(goal, feel::spring(0.42, 0.14)) }
        (at.value(), at.moving(), f.size, f.small, f.large)
    });
    // The first drawing of a view does not know yet where its cover is: it takes off on the next one.
    let flying = moving && from.size.width > px(0.0) && to.size.width > px(0.0);
    if moving { window.request_animation_frame(); }
    let origin = { let flight = flight.clone(); canvas(move |b, window, cx| flight.update(cx, |f, _| { if f.size != b.size { window.request_animation_frame(); } f.origin = b.origin; f.size = b.size; }), |_, _, _, _| {}).absolute().inset_0() };
    let mut all = div().relative().size_full().overflow_hidden().text_color(white()).text_size(px(13.0)).child(origin);
    // Until its size is known there is nothing to share out.
    if size.width <= px(0.0) { return all.into_any_element() }
    let between = |a: Pixels, b: Pixels| px(mix(f32::from(a), f32::from(b), p));
    if !big || flying { all = all.child(div().absolute().inset_0().opacity((1.0 - p).clamp(0.0, 1.0)).child(super::cabin::page(room, now, &flight, flying, size, window, cx))); }
    if big || flying { all = all.child(div().absolute().inset_0().opacity(p.clamp(0.0, 1.0)).child(super::cabin::night(room, now, window, cx))).child(div().absolute().inset_0().opacity(p.clamp(0.0, 1.0)).child(large(now, crate::crew::margins(room, room.parts.stage.roomy()), look, &act, &flight, flying, size, window, cx))); }
    if flying {
        let side = mix(f32::from(from.size.width), f32::from(to.size.width), p);
        all = all.child(div().absolute().left(between(from.origin.x, to.origin.x)).top(between(from.origin.y, to.origin.y)).size(px(side)).child(stage::cover_stage("cover", now, look, side, window, cx)));
    }
    all.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::large_side;
    #[test]
    fn the_large_cover_leaves_room_for_what_goes_with_it() {
        // Beside the words it takes two fifths of the width, and never more than fits over its controls.
        assert_eq!(large_side(1000.0, 900.0, false, true), 400.0);
        assert_eq!(large_side(1600.0, 900.0, false, true), 460.0);
        assert_eq!(large_side(1600.0, 600.0, false, true), 322.0);
        assert_eq!(large_side(390.0, 900.0, true, false), 326.0);
        assert_eq!(large_side(200.0, 300.0, true, false), 96.0);
}
}
