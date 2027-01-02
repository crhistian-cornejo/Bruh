//! The page of the music: its frame, its colours and the pieces every page is made of. What each one shows is in `home`, `find`, `who`,
//! `list` and `history`.
use super::{Shelf, art::{self, Art, Photo, white_a}, find, glyphs, history, home, kit::{self, Act, Scene, order, swap}, letra, list, menu, now::Now, player::{self, Where}, stage, who};
use crate::{face::Face, feel::{self, Moving}, look::{Look, bone, glyph, plain_input}, room::Room, sides::geometry, speech::tip::Named as _, stage::dive};
use bruh_figure::{CANVAS, Mood};
use bruh_system::{music::{Control, Mix, Pick}, rhythm::Rhythm, words::clock};
use gpui::{prelude::*, *};
use gpui_component::{Sizable, input::{InputEvent, InputState}};
use std::sync::Arc;

/// Under this everything goes in one column.
pub(super) const NARROW: f32 = 700.0;
/// What the lyrics take at the side when both fit.
const WORDS: f32 = 400.0;
const BOTH: f32 = 980.0;
/// How far the start goes up before he and his field are out of sight.
pub(super) const HERO: f32 = 210.0;

/// The letter of the names: tall and narrow, one that each system has.
pub fn display() -> &'static str { if cfg!(target_os = "macos") { "Avenir Next Condensed" } else { "Bahnschrift SemiBold Condensed" } }

/// What a card does when it is pressed.
#[derive(Clone)]
pub(super) enum Take { Session(usize), Pick(Pick), /// Those songs from that one on, and the list they are of.
    From(Arc<Vec<Pick>>, usize, Option<Mix>), /// Somebody, from that song of theirs on.
    Artist(String, usize), Mix(Mix), Open(Shelf) }
pub(super) fn take(act: &Act, what: &Take, cx: &mut App) {
    if let Take::Open(shelf) = what { let _ = act.update(cx, |room, cx| super::go(room, shelf.clone(), cx)); return }
    order(act, cx, |m| match what {
        Take::Session(i) => m.play_session(*i), Take::Pick(p) => m.play_pick(p), Take::From(all, i, within) => m.play_from(all.to_vec(), *i, within.clone()), Take::Mix(x) => m.play_mix(x),
        Take::Artist(name, i) => if let Some(a) = m.view.artist.clone().filter(|a| a.name == *name).or_else(|| m.artist(name)) { m.play_artist(&a, *i) },
        Take::Open(_) => {}
    });
}

/// Asks for music, in the words of the user or of one of the pills. What comes has a page of its own.
pub fn beg(room: &mut Room, words: &str, cx: &mut Context<Room>) {
    if words.trim().is_empty() { return }
    if let Some(m) = &mut room.music { m.ask(words) }
    super::go(room, Shelf::Find, cx);
}
/// The picture at that address, once it is here.
pub(super) fn cover_of(address: Option<&str>, cx: &mut App) -> Option<Art> { address.and_then(|a| art::remote(a, cx)).map(|a| a.1) }
pub fn mix_art(room: &Room, mix: &Mix, cx: &mut App) -> Option<Art> {
    let bytes = room.music.as_ref().and_then(|m| m.view.covers.get(&mix.id()).cloned());
    bytes.and_then(|b| art::cover(&b, cx)).map(|a| a.1).or_else(|| cover_of(mix.art.as_deref(), cx))
}
/// A picture in its place, or the quiet place where it goes: nothing is made up for it.
pub fn picture(art: Option<Art>, side: f32, radius: f32, what: &'static str, ink: Hsla) -> AnyElement {
    let Some(art) = art else { return div().size(px(side)).flex_none().rounded(px(radius)).bg(ink.opacity(0.08)).flex().items_center().justify_center().child(glyph(what, (side * 0.34).clamp(14.0, 40.0), ink.opacity(0.45))).into_any_element() };
    let one = img(art.at(side)).size(px(side)).flex_none().rounded(px(radius));
    // One that has just come does not jump out.
    if art.born.elapsed().as_millis() < 260 { div().size(px(side)).flex_none().rounded(px(radius)).bg(ink.opacity(0.08)).child(one.with_animation("picture-in", Animation::new(std::time::Duration::from_millis(260)), |i, t| i.opacity(t))).into_any_element() } else { one.into_any_element() }
}

// MARK: The colours

/// The colours of the page, taken from its picture.
#[derive(Clone)]
pub struct Paint { pub base: Hsla, pub ink: Hsla, pub soft: Hsla, pub lift: Hsla, pub glow: Hsla, pub dark: bool, pub photo: Photo, /// It is the face of whoever the page is about.
    pub portrait: bool, /// The button that is expected, and what is over it.
    pub main: (Hsla, Hsla), /// The ground of the theme from top to foot, when the user has one: it goes before the picture.
    themed: Option<[Hsla; 2]>, plain: bool }
/// The dark one keeps its hue and lets little light in; the clear one is almost paper. Grey stays grey.
pub fn base(mean: Hsla, dark: bool) -> Hsla { if dark { hsla(mean.h, (mean.s * 1.5).min(0.42), 0.115, 1.0) } else { hsla(mean.h, (mean.s * 1.4).min(0.3), 0.885, 1.0) } }
pub fn paint(room: &mut Room, now: &Now, cx: &mut App) -> Paint {
    let dark = Look::of(cx).paper.l < 0.5;
    let shelf = Shelf::seen(room);
    // Each page takes the colour of what it is about; the others, of what plays.
    let face = match &shelf {
        Shelf::Who(name) => room.music.as_mut().and_then(|m| m.artist(name).and_then(|a| a.photo.clone()).or_else(|| m.face(name))),
        _ => room.music.as_ref().and_then(|m| m.view.artist.as_ref()).and_then(|a| a.photo.clone()),
    }.and_then(|p| art::portrait(&p, cx));
    let portrait = face.is_some() && matches!(shelf, Shelf::Who(_) | Shelf::Artist);
    let own = if let Shelf::List(mix) = &shelf { mix_art(room, mix, cx).map(|a| art::from_cover(&format!("poster {}", mix.id()), &a, cx)) } else { None };
    // With nothing playing there is no colour to take.
    let plain = now.song.is_none() && own.is_none() && !portrait;
    let photo = own.or(face).unwrap_or_else(|| { let (key, art) = now.art(0.3, cx); art::from_cover(&key, &art, cx) });
    // With a theme the page is the one of the rest of the window: the pictures keep their colours, and what is under them does not.
    if let Some([top, foot]) = crate::scenery::page_wash(cx) {
        let l = Look::of(cx);
        return Paint { base: foot, ink: l.ink, soft: l.soft, lift: l.ink.opacity(if dark { 0.1 } else { 0.075 }), glow: l.hue, dark, photo, portrait, main: crate::scenery::main_colours_of(&l, cx), themed: Some([top, foot]), plain };
    }
    let m = if plain { hsla(0.0, 0.0, 0.3, 1.0) } else { photo.mean };
    let tone = art::color(now.tones.glow(), 1.0);
    let ink = if dark { white() } else { hsla(0.0, 0.0, 0.1, 1.0) };
    Paint { base: base(m, dark), ink, soft: ink.opacity(if dark { 0.66 } else { 0.68 }), lift: ink.opacity(if dark { 0.1 } else { 0.075 }), glow: if dark { tone } else { ink }, dark, photo, portrait, main: if dark { (white(), black().opacity(0.86)) } else { (ink, white()) }, themed: None, plain }
}
/// The colour under the page: the picture far out of focus with much of its own ground over it. A new song goes through.
fn wash(p: &Paint, size: Size<Pixels>, window: &mut Window, cx: &mut App) -> Div {
    if let Some([top, foot]) = p.themed { return div().absolute().inset_0().bg(linear_gradient(180.0, linear_color_stop(top, 0.0), linear_color_stop(foot, 1.0))) }
    let (base, dark, photo) = (p.base, p.dark, p.photo.clone());
    let picture = swap("music-wash", photo.key.clone(), 0.7, window, cx, {
        // The one that goes out is still kept for as long as it is seen.
        let photo = photo.clone();
        move |key: &String| {
            let layer = div().w(size.width).h(size.height).relative().overflow_hidden();
            if *key != photo.key { return layer.into_any_element() }
            layer.child(img(if dark { photo.night.clone() } else { photo.wash.clone() }).absolute().inset_0().size_full().object_fit(ObjectFit::Fill)).into_any_element()
        }
    });
    let (top, foot) = if dark { (0.3, 0.5) } else { (0.8, 0.86) };
    div().absolute().inset_0().overflow_hidden().bg(base).when(!p.plain, |d| d.child(picture)).child(div().absolute().inset_0().bg(linear_gradient(180.0, linear_color_stop(base.opacity(top), 0.0), linear_color_stop(base.opacity(foot), 1.0))))
}
/// The cover out of focus and a night over it, under the song when it is seen alone: its own colours, with nothing grey mixed in.
pub fn night(_: &Room, now: &Now, window: &mut Window, cx: &mut App) -> Div {
    let (key, art) = now.art(0.3, cx);
    let photo = art::from_cover(&key, &art, cx);
    let m = photo.mean;
    let ground = hsla(m.h, (m.s * 1.3).min(0.5), 0.1, 1.0);
    let picture = swap("music-night", photo.key.clone(), 0.7, window, cx, move |key: &String| if *key == photo.key { img(photo.night.clone()).size_full().object_fit(ObjectFit::Fill).into_any_element() } else { div().size_full().into_any_element() });
    div().size_full().relative().bg(ground).child(div().absolute().inset_0().child(picture))
        .child(div().absolute().inset_0().bg(linear_gradient(180.0, linear_color_stop(ground.opacity(0.18), 0.0), linear_color_stop(ground.opacity(0.72), 1.0))))
}

// MARK: Pieces

/// The same colour a little more solid: how a button shows the pointer.
pub(super) fn lit(ground: Hsla, more: f32) -> Hsla { hsla(ground.h, ground.s, ground.l, (ground.a + more).min(1.0)) }

/// A pill over the page, in its ink.
pub fn pill(id: impl Into<ElementId>, words: impl Into<SharedString>, tall: f32, ground: Hsla, ink: Hsla) -> feel::Tap {
    let words: SharedString = words.into();
    feel::tap(id, move |p, _, _| div().h(px(tall)).px(px(tall * 0.42)).flex().items_center().rounded_full().bg(lit(ground, 0.08 * p.light + if p.held { 0.06 } else { 0.0 }))
        .whitespace_nowrap().text_size(px(13.0 * p.scale)).font_weight(FontWeight::SEMIBOLD).text_color(ink).child(words.clone())).h(px(tall))
}
pub(super) fn heading(words: impl Into<SharedString>) -> Div { div().min_w_0().truncate().text_size(px(17.0)).line_height(px(24.0)).font_weight(FontWeight::SEMIBOLD).child(words.into()) }

/// Him, the only one there is: his window comes in to this place, and until it does the place is kept empty.
/// Dancing to what plays, thinking while he chooses and with his eyes on the pointer. A press makes him dance or stop.
pub(super) fn him(room: &mut Room, now: &Now, width: f32, thinking: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let (tall, scale) = (width * CANVAS.1 / CANVAS.0, window.scale_factor());
    let face = match room.parts.tunes.face.clone() {
        Some(face) => { face.update(cx, |f, _| f.fit(width, scale)); face }
        None => {
            let look = crate::float::looks(room, cx);
            let face = cx.new(|cx| { let face = Face::new(width, true, window, cx); if let Some(look) = look { face.pose(look) } face });
            room.parts.tunes.face = Some(face.clone());
            face
        }
    };
    let (playing, moves) = (now.playing(), now.moves(cx));
    // What he really hears while he dances; else a beat of his own, as in the notch.
    let sound = if now.sound.level > 0.003 { now.sound.clone() } else { Rhythm::example(20.0 + clock() as f32, 0) };
    face.read(cx).pose(|p| {
        p.perch = Some(bruh_figure::Perch::Bottom);
        p.mood = if thinking { Mood::Thinking } else if playing { Mood::Warm } else { Mood::Curious };
        if moves { p.rhythm = (&sound).into(); p.intensity = if now.active || now.previewing { 1.0 } else { 0.62 } } else { p.intensity = 0.0 }
    });
    let (active, poked) = (now.active, face.clone());
    let says = if active { t!("Dejar de bailar") } else { t!("Bailar") };
    dive::seen(room);
    let (here, me) = (dive::arrived(room, cx), cx.weak_entity());
    let place = canvas(move |b, window, cx| if me.update(cx, |room, _| dive::place(room, b)).unwrap_or(false) { window.request_animation_frame() }, |_, _, _, _| {}).absolute().inset_0();
    div().id("music-bruh").relative().w(px(width)).h(px(tall)).flex_none().cursor_pointer().child(div().opacity(if here { 1.0 } else { 0.0 }).child(face)).child(place).aria_label(says).says(says, "")
        .on_click(cx.listener(move |room, _, _, cx| { poked.read(cx).poke(); super::dancing(room, !active, cx) }))
        .into_any_element()
}

/// How wide he is in the field of the header, and how far under the middle of his drawing his face is, of that width: his head and his
/// hands have to be inside the capsule, in its middle. His ears go up from there, so his face is lower than it was without them.
const HIM: f32 = 42.0;
const LOW: f32 = 0.18;
/// The field where he is asked, of paper so that it is read over any picture.
pub(super) fn asking(room: &mut Room, thinking: bool, tall: f32, named: bool, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let field = match room.parts.tunes.ask.clone() {
        Some(f) => f,
        None => {
            let f = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Busca o pídele música a Bruh")));
            cx.subscribe_in(&f, window, |room, field, e: &InputEvent, window, cx| match e { InputEvent::PressEnter { .. } => send(room, field, window, cx), InputEvent::Change => cx.notify(), _ => {} }).detach();
            room.parts.tunes.ask = Some(f.clone());
            f
        }
    };
    let ready = !field.read(cx).value().trim().is_empty();
    let (to, side) = (field.clone(), tall - 10.0);
    let go = feel::tap("music-send", move |p, _, _| div().size(px(side * p.scale)).flex().items_center().justify_center().rounded_full().bg(l.ink.opacity(if ready || thinking { 0.92 } else { 0.1 + 0.06 * p.light }))
        .child(if thinking { div().size(px(9.0)).rounded(px(2.5)).bg(l.paper).into_any_element() } else { glyph("arrow-up", 18.0, if ready { l.paper } else { l.soft }).into_any_element() })).size(px(side))
        .aria_label(if thinking { t!("Dejarlo") } else { t!("Pedir") }).says(if thinking { t!("Dejarlo") } else { t!("Pedir") }, "")
        .on_click(cx.listener(move |room, _, window, cx| if thinking { if let Some(m) = &mut room.music { m.never_mind() } cx.notify() } else { send(room, &to, window, cx) }));
    let who = room.body.prefs.on("musicAgent", true).then(|| super::brain::chip(room, named, window, cx));
    div().h(px(tall)).min_w_0().flex().items_center().gap(px(6.0)).pr(px(4.0)).rounded_full().bg(l.paper.opacity(0.92)).border_1().border_color(l.ink.opacity(0.13)).text_color(l.ink)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(div().flex_1().min_w_0().text_size(px(13.5)).child(plain_input(&field).small().px_0())).children(who).child(go)
}
fn send(room: &mut Room, field: &Entity<InputState>, window: &mut Window, cx: &mut Context<Room>) {
    let words = field.read(cx).value().to_string();
    if words.trim().is_empty() { return }
    field.update(cx, |f, cx| f.set_value("", window, cx));
    beg(room, &words, cx);
}

struct Roll { handle: ScrollHandle, at: Moving, on: bool }
/// A row that goes on past the edge, and its two arrows when there is more to see.
pub(super) fn strip(id: &'static str, gap: f32, p: &Paint, kids: Vec<AnyElement>, window: &mut Window, cx: &mut App) -> (AnyElement, Option<Div>) {
    let state = window.use_keyed_state(id, cx, |_, _| Roll { handle: ScrollHandle::new(), at: Moving::new(0.0), on: false });
    let (handle, moving) = state.update(cx, |r, _| {
        if r.on { r.handle.set_offset(point(px(r.at.value()), px(0.0))); r.on = r.at.moving(); }
        (r.handle.clone(), r.on)
    });
    if moving { window.request_animation_frame(); }
    let (gone, most) = (-f32::from(handle.offset().x), f32::from(handle.max_offset().x).abs());
    let arrow = |name: &'static str, icon: &'static str, help: &'static str, way: f32, off: bool| {
        let (state, ink, ground) = (state.clone(), p.ink, p.lift);
        feel::tap((id, if way < 0.0 { 0usize } else { 1 }), move |t, _, _| div().size(px(28.0 * t.scale)).flex().items_center().justify_center().rounded_full().bg(lit(ground, 0.08 * t.light)).child(glyph(icon, 18.0, ink)))
            .size(px(28.0)).when(off, |d| d.opacity(0.4)).aria_label(help).says(help, "").on_click(move |_, _, cx| {
                let still = cx.reduce_motion();
                state.update(cx, |r, cx| {
                    let (now, page) = (f32::from(r.handle.offset().x), f32::from(r.handle.bounds().size.width) * 0.85);
                    let to = (now - way * page).clamp(-f32::from(r.handle.max_offset().x).abs(), 0.0);
                    r.at.jump(now);
                    if still { r.at.jump(to) } else { r.at.to(to, feel::smooth(0.5)) }
                    r.on = true;
                    let _ = name;
                    cx.notify();
                });
            })
    };
    let arrows = (most > 4.0).then(|| div().flex().flex_none().gap(px(6.0)).child(arrow("back", "chevron-left", t!("Anteriores"), -1.0, gone < 2.0)).child(arrow("on", "chevron-right", t!("Siguientes"), 1.0, gone > most - 2.0)));
    let row = div().id(SharedString::from(format!("{id}-row"))).w_full().overflow_x_scroll().restrict_scroll_to_axis().track_scroll(&handle).flex().gap(px(gap)).children(kids).into_any_element();
    (row, arrows)
}
/// Three bars that go up and down over the cover of the song that plays.
fn bars(now: &Now, side: f32, window: &mut Window, cx: &mut App) -> Div {
    let moves = now.moves(cx);
    // Ten a second are enough for three bars, and each one draws the page again.
    if moves { stage::again("music-bars", 100, window, cx); }
    let t = if moves { clock() as f32 } else { 0.0 };
    let mut all = div().absolute().inset_0().rounded(px(side * 0.18)).bg(black().opacity(0.5)).flex().items_center().justify_center().gap(px(3.0));
    for i in 0..3 { let k = 0.35 + 0.65 * (0.5 + 0.5 * (t * (6.2 + i as f32 * 1.3) + i as f32 * 1.9).sin()); all = all.child(div().h(px(16.0)).flex().items_end().child(div().w(px(3.0)).h(px(16.0 * k)).rounded(px(1.5)).bg(white()))); }
    all
}
/// A song of a list.
pub(super) struct Song<'a> { pub id: ElementId, pub side: f32, pub art: Option<Art>, pub title: &'a str, pub detail: &'a str, /// Whoever sings it, when their page may be opened from here.
    pub who: &'a str, pub tail: String, pub help: &'a str, pub on: bool, pub busy: bool, pub what: Take, /// In a record every song has the same cover: its place says more.
    pub place: Option<usize>, /// Its record, in a column of its own when there is room.
    pub middle: &'a str }
impl<'a> Song<'a> {
    pub fn new(id: impl Into<ElementId>, title: &'a str, what: Take) -> Song<'a> { Song { id: id.into(), side: 44.0, art: None, title, detail: "", who: "", tail: String::new(), help: "", on: false, busy: false, what, place: None, middle: "" } }
    /// One of the catalogue, with whoever sings it.
    pub fn pick(id: impl Into<ElementId>, pick: &'a Pick, what: Take, now: &Now, starting: Option<&str>, cx: &mut App) -> Song<'a> {
        Song { art: cover_of(pick.art.as_deref(), cx), detail: &pick.artist, who: &pick.artist, help: &pick.reason, tail: if pick.seconds > 0.0 { kit::clock(pick.seconds) } else { pick.year.clone() }, on: plays(now, &pick.artist, &pick.title), busy: starting == Some(&pick.id()), ..Song::new(id, &pick.title, what) }
    }
}
/// That song is the one that is on.
pub(super) fn plays(now: &Now, artist: &str, title: &str) -> bool {
    use bruh_system::{music::lead, words::fold};
    now.song.as_ref().is_some_and(|s| fold(&s.title) == fold(title) && (artist.is_empty() || fold(&lead(&s.artist)) == fold(&lead(artist))))
}
/// Its cover, its name and who sings it. A press puts it on; on the one that plays, it stops and goes on.
pub(super) fn line(s: Song, now: &Now, p: &Paint, act: &Act, window: &mut Window, cx: &mut App) -> AnyElement {
    let (lift, to, what, on, side) = (p.lift, act.clone(), s.what, s.on, s.side);
    let words = |t: &str| div().min_w_0().truncate().child(SharedString::from(t.to_owned()));
    let group = SharedString::from(format!("song {:?}", s.id));
    let radius = side * 0.18;
    let veil = |kid: AnyElement| div().absolute().inset_0().rounded(px(radius)).bg(black().opacity(0.46)).flex().items_center().justify_center().child(kid);
    let over = if s.busy { veil(bruh_ui::components::Spinner::new(white()).into_any_element()).into_any_element() } else if on && now.playing() { bars(now, side, window, cx).into_any_element() }
        else { veil(glyphs::mark(glyphs::Mark::Play, 18.0, white())).opacity(0.0).group_hover(group.clone(), |d| d.opacity(1.0)).into_any_element() };
    let who = (!s.who.is_empty()).then(|| bruh_system::music::lead(s.who));
    let detail = words(s.detail).text_size(px(13.0)).line_height(px(17.0)).text_color(p.soft);
    let detail: AnyElement = match who {
        Some(name) => { let (ink, act) = (p.ink, act.clone()); div().w_full().min_w_0().flex().child(detail.id(kit::key(&s.id, "who")).cursor_pointer().hover(move |d| d.text_color(ink).underline()).on_click(move |_, _, cx| { cx.stop_propagation(); take(&act, &Take::Open(Shelf::Who(name.clone())), cx) })).into_any_element() }
        None => detail.w_full().into_any_element(),
    };
    div().id(s.id).group(group.clone()).w_full().min_w_0().h(px(side + 14.0)).px(px(8.0)).flex().items_center().gap(px(12.0)).rounded(px(12.0)).cursor_pointer().when(on, |d| d.bg(lift)).hover(move |s| s.bg(lift)).active(|s| s.opacity(0.8))
        .aria_label(SharedString::from(format!("{} · {}", s.title, s.detail))).when(!s.help.is_empty(), |d| d.says(SharedString::from(s.help.to_owned()), ""))
        .child(div().relative().size(px(side)).flex_none().child(match s.place { Some(n) if !on && !s.busy => div().size(px(side)).flex().items_center().justify_center().text_size(px(14.0)).text_color(p.soft).group_hover(group.clone(), |d| d.opacity(0.0)).child(n.to_string()).into_any_element(), _ => picture(s.art, side, radius, "music", p.ink) }).child(over))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0)).child(words(s.title).w_full().text_size(px(14.0)).line_height(px(18.0)).font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })).when(!s.detail.is_empty(), |d| d.child(detail)))
        .when(!s.middle.is_empty(), |d| d.child(words(s.middle).flex_1().text_size(px(13.0)).text_color(p.soft)))
        .when(!s.tail.is_empty(), |d| d.child(div().flex_none().text_size(px(12.0)).text_color(p.soft).font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)]))).child(s.tail)))
        .on_click(move |_, _, cx| if on { order(&to, cx, |m| m.control(Control::Toggle)) } else { take(&to, &what, cx) }).into_any_element()
}
/// The places of the songs that are on their way.
pub(super) fn waiting(n: usize, side: f32, p: &Paint) -> Vec<AnyElement> {
    (0..n).map(|i| {
        div().w_full().h(px(side + 14.0)).px(px(8.0)).flex().items_center().gap(px(12.0)).child(div().size(px(side)).flex_none().rounded(px(side * 0.18)).bg(p.ink.opacity(0.08)))
            .child(div().flex_1().flex().flex_col().gap(px(8.0)).child(bone([0.52, 0.38, 0.6, 0.44][i % 4], 9.0, p.ink.opacity(0.1))).child(bone([0.3, 0.24, 0.2, 0.34][i % 4], 8.0, p.ink.opacity(0.06)))).into_any_element()
    }).collect()
}
/// How many of them go in a row of that width, and how wide each is.
pub(super) fn across(inner: f32, least: f32, gap: f32) -> (usize, f32) { let n = ((inner + gap) / (least + gap)).floor().max(1.0); (n as usize, (inner - gap * (n - 1.0)) / n) }
/// Songs side by side in as many columns as fit.
pub(super) fn grid(rows: Vec<AnyElement>, inner: f32) -> Div {
    let (_, w) = across(inner + 16.0, 300.0, 12.0);
    div().mx(px(-8.0)).flex().flex_wrap().gap_x(px(12.0)).gap_y(px(2.0)).children(rows.into_iter().map(|r| div().w(px(w)).child(r)))
}
/// A part of the page with its heading, and at its end what moves it.
pub(super) fn part(words: impl Into<SharedString>, end: Option<AnyElement>, kid: impl IntoElement) -> Div {
    div().w_full().min_w_0().flex().flex_col().gap(px(10.0)).child(div().h(px(28.0)).flex().items_center().justify_between().gap(px(12.0)).child(heading(words)).children(end)).child(kid)
}
/// A cover with its name under it. A press opens it; its button, that comes with the pointer, plays it.
#[allow(clippy::too_many_arguments)]
pub(super) fn tile(id: ElementId, side: f32, art: Option<Art>, app: Option<&str>, title: &str, detail: &str, busy: bool, p: &Paint, open: Take, play: Option<Take>, act: &Act) -> AnyElement {
    let (soft, ink, title, detail) = (p.soft, p.ink, SharedString::from(title.to_owned()), SharedString::from(detail.to_owned()));
    let service = app.map(glyphs::service);
    let (label, group) = (title.clone(), SharedString::from(format!("tile {id:?}")));
    let (to, for_play, start) = (act.clone(), act.clone(), kit::key(&id, "play"));
    let button = play.map(|what| div().absolute().left(px(side - 46.0)).top(px(side - 46.0)).size(px(38.0)).when(!busy, |d| d.opacity(0.0)).group_hover(group.clone(), |d| d.opacity(1.0))
        .child(feel::tap(start.clone(), move |t, _, _| div().size(px(38.0 * t.scale)).flex().items_center().justify_center().rounded_full().bg(white()).child(if busy { bruh_ui::components::Spinner::new(black().opacity(0.8)).into_any_element() } else { glyphs::mark(glyphs::Mark::Play, 18.0, black().opacity(0.86)) }))
            .size(px(38.0)).aria_label(t!("Reproducir")).on_click(move |_, _, cx| { cx.stop_propagation(); take(&for_play, &what, cx) })));
    feel::tap(id, move |t, _, _| {
        let shade = BoxShadow { color: black().opacity(0.05 + 0.07 * t.light), offset: point(px(0.0), px(3.0 + 5.0 * t.light)), blur_radius: px(8.0 + 10.0 * t.light), spread_radius: px(0.0), inset: false };
        div().w(px(side)).flex().flex_col().gap(px(1.0))
            .child(div().relative().size(px(side)).mb(px(8.0)).rounded(px(12.0)).shadow(vec![shade]).child(picture(art, side, 12.0, "list-music", ink)).children(service.map(|s| div().absolute().top(px(8.0)).left(px(8.0)).child(glyphs::mark(s, 18.0, white())))))
            .child(div().w_full().truncate().text_size(px(14.0)).line_height(px(18.0)).font_weight(FontWeight::MEDIUM).child(title.clone()))
            .child(div().w_full().truncate().text_size(px(13.0)).line_height(px(17.0)).text_color(soft).child(detail.clone()))
    }).group(group).relative().w(px(side)).h(px(side + 46.0)).flex_none().aria_label(label).on_click(move |_, _, cx| take(&to, &open, cx)).children(button).into_any_element()
}
/// Faces in a row. A press opens their page.
pub(super) fn faces(id: &'static str, words: String, all: Vec<(String, Option<Art>)>, small: bool, p: &Paint, act: &Act, window: &mut Window, cx: &mut App) -> Div {
    let side = if small { 84.0 } else { 104.0 };
    let ink = p.ink;
    let kids = all.into_iter().enumerate().map(|(i, (name, art))| {
        let (act, shown) = (act.clone(), SharedString::from(name.clone()));
        feel::tap((id, i), move |t, _, _| div().w(px(side)).flex().flex_col().items_center().gap(px(8.0))
            .child(div().size(px(side)).flex().items_center().justify_center().rounded_full().bg(ink.opacity(0.07 + 0.06 * t.light)).child(picture(art, side * (1.0 - 0.06 * t.light), side / 2.0, "user", ink)))
            .child(div().w_full().truncate().text_center().text_size(px(13.0)).line_height(px(17.0)).text_color(ink).child(shown.clone())))
            .w(px(side)).h(px(side + 27.0)).flex_none().aria_label(SharedString::from(name.clone())).on_click(move |_, _, cx| take(&act, &Take::Open(Shelf::Who(name.clone())), cx)).into_any_element()
    }).collect();
    let (row, arrows) = strip(id, 16.0, p, kids, window, cx);
    part(words, arrows.map(IntoElement::into_any_element), row)
}
/// Comes up from below, the later ones a little after.
pub(super) fn enter(id: &'static str, n: usize, what: impl IntoElement + 'static, cx: &App) -> AnyElement {
    if cx.reduce_motion() { return what.into_any_element() }
    feel::arrive((id, n), div().w_full().child(what), 0.26 + 0.05 * n.min(4) as f32, point(0.0, 10.0 + 4.0 * n.min(4) as f32), feel::ease_out).into_any_element()
}

// MARK: The page

/// Everything of the page. `flight` tells the large view where its cover comes from.
pub fn page(room: &mut Room, now: &Now, flight: &Where, flying: bool, size: Size<Pixels>, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let (wide, tall) = (f32::from(size.width), f32::from(size.height));
    if let Some(m) = &mut room.music { m.load_shelf(false); m.load_artist(); }
    let p = paint(room, now, cx);
    let mut now = now.clone();
    now.ink = p.ink;
    let now = &now;
    let act = cx.weak_entity();
    let still = cx.reduce_motion();
    // The lyrics come in from the right, and the page makes room for them.
    let open = window.use_keyed_state("music-words", cx, |_, _| Moving::new(0.0));
    let wanted = room.parts.tunes.lyrics;
    let (k, moving) = open.update(cx, |m, _| { let goal = if wanted { 1.0 } else { 0.0 }; if still { m.jump(goal) } else { m.to(goal, feel::smooth(0.42)) } (m.value().clamp(0.0, 1.0), m.moving()) });
    if moving { window.request_animation_frame(); }
    let both = wide >= BOTH;
    let taken = if both { WORDS * k } else { 0.0 };
    let foot = if now.song.is_none() { 24.0 } else if wide < NARROW { 96.0 } else { 132.0 };
    let shelf = Shelf::seen(room);
    let room_for = wide - taken;
    let scroll = window.use_keyed_state(SharedString::from(format!("music-scroll-{}", shelf.key())), cx, |_, _| ScrollHandle::new()).read(cx).clone();
    #[cfg(feature = "puppet")]
    if let Some(y) = room.parts.tunes.pulled.take() { scroll.set_offset(point(px(0.0), px(-y))); }
    let gone = (-f32::from(scroll.offset().y)).max(0.0);
    let at = At { wide: room_for, tall, gone, pad: edge(room_for), small: room_for < NARROW, seam: wanted && both };
    let body = match &shelf {
        Shelf::Artist => who::page(room, None, now, &p, &at, window, cx),
        Shelf::Who(name) => who::page(room, Some(name), now, &p, &at, window, cx),
        Shelf::List(mix) => list::page(room, mix, now, &p, &at, window, cx),
        Shelf::Find => find::page(room, now, &p, &at, window, cx),
        Shelf::History => history::page(room, now, &p, (at.wide, at.pad), window, cx),
        Shelf::Home => home::page(room, now, &p, &at, window, cx),
    }.w(px(room_for)).pb(px(foot));
    // A page comes from the side it is in: deeper from the right, back from the left, and one beside another from below.
    let (turn, way) = room.parts.tunes.turn;
    let from = if way == 0.0 { point(0.0, 14.0) } else { point(34.0 * way, 0.0) };
    let body = if still || turn == 0 { body.into_any_element() } else { feel::arrive(("music-turn", turn), body, 0.34, from, feel::curve(0.05, 0.7, 0.1, 1.0)).into_any_element() };
    let mut all = div().relative().size_full().overflow_hidden().text_color(p.ink)
        .on_mouse_move(cx.listener(|room, e: &MouseMoveEvent, _, cx| if let Some(face) = &room.parts.tunes.face { face.read(cx).look(e.position) }))
        .child(wash(&p, size, window, cx))
        .child(div().id(SharedString::from(format!("music-page-{}", shelf.key()))).absolute().top_0().bottom_0().left_0().w(px(room_for)).overflow_x_hidden().overflow_y_scroll().track_scroll(&scroll).opacity(if both { 1.0 } else { 1.0 - k })
            .when(both || k < 0.999, |d| d.child(body)));
    // The words go on the very ground of the page: nothing parts one from the other.
    if k > 0.001 {
        let w = if both { WORDS } else { wide };
        all = all.child(div().absolute().top_0().bottom_0().w(px(w)).right(px(-(1.0 - k) * if both { w } else { 60.0 })).opacity(k).when(both, |d| d.occlude())
            .child(div().absolute().inset_0().px(px(30.0)).pt(px(64.0)).pb(px(foot)).child(letra::panel("music-lyrics", now, 34.0, &act, window, cx))));
    }
    all = all.child(top(room, now, &p, &shelf, wide, gone, window, cx));
    if now.song.is_some() {
        let inner = (wide - if wide < NARROW { 20.0 } else { 48.0 }).min(1120.0);
        // What goes under the bar fades before it gets there.
        all = all.child(div().absolute().left_0().right_0().bottom_0().h(px(foot)).bg(linear_gradient(180.0, linear_color_stop(p.base.opacity(0.0), 0.0), linear_color_stop(p.base.opacity(0.92), 0.8))));
        let bar = player::bar(now, room.parts.tunes.view.look, if p.dark { hsla(p.base.h, p.base.s * 0.8, p.base.l + 0.055, 0.86) } else if p.themed.is_some() { Look::of(cx).float.opacity(0.86) } else { p.base.opacity(0.8) }, p.glow, &act, flight, flying, inner, wanted, window, cx);
        let bar = if still { bar.into_any_element() } else { feel::arrive("music-bar", bar, 0.38, point(0.0, 30.0), feel::ease_out).into_any_element() };
        all = all.child(div().absolute().left_0().right_0().bottom(px(if wide < NARROW { 10.0 } else { 18.0 })).flex().justify_center().child(div().w(px(inner)).child(bar)));
    }
    if let Some(no) = room.music.as_ref().and_then(|m| m.view.refusal.clone()) { all = all.child(div().absolute().left_0().right_0().bottom(px(if now.song.is_none() { 24.0 } else if wide < NARROW { 92.0 } else { 116.0 })).flex().justify_center().px(px(16.0)).child(refused(&no, cx))); }
    all
}
/// Where a page is drawn: how wide and tall, how far up it has gone, its margins, whether it is narrow and whether the words are at its right.
pub(super) struct At { pub wide: f32, pub tall: f32, pub gone: f32, pub pad: f32, pub small: bool, pub seam: bool }
impl At { pub fn inner(&self) -> f32 { self.wide - self.pad * 2.0 } }

/// Nobody could play it from here. Its player only opens if the user says so.
fn refused(no: &bruh_system::music::Refusal, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let shade = BoxShadow { color: black().opacity(0.11), offset: point(px(0.0), px(6.0)), blur_radius: px(20.0), spread_radius: px(0.0), inset: false };
    let card = div().max_w(px(560.0)).occlude().flex().items_center().gap(px(10.0)).pl(px(16.0)).pr(px(6.0)).h(px(44.0)).rounded_full().bg(l.card).shadow(vec![shade]).text_color(l.ink).text_size(px(13.0))
        .child(div().min_w_0().truncate().child(tf!("No pude poner «{name}» desde aquí.", name = no.name)))
        .child(pill("music-refused-open", tf!("Abrir en {app}", app = glyphs::service_title(&no.app)), 32.0, l.ink.opacity(0.08), l.ink).on_click(cx.listener(|room, _, _, cx| { if let Some(m) = &mut room.music { m.open_refusal() } cx.notify(); })))
        .child(crate::look::round("music-refused-close", "x", t!("Cerrar"), cx).on_click(cx.listener(|room, _, _, cx| { if let Some(m) = &mut room.music { m.drop_refusal() } cx.notify(); })));
    if cx.reduce_motion() { card.into_any_element() } else { feel::arrive("music-refused", card, 0.28, point(0.0, 16.0), feel::ease_out).into_any_element() }
}
fn edge(wide: f32) -> f32 { if wide < NARROW { 16.0 } else { 32.0 } }
pub(super) fn title(words: impl Into<SharedString>) -> Div { div().font_family(display()).text_size(px(42.0)).line_height(px(46.0)).font_weight(FontWeight::BOLD).child(words.into()) }

/// Over the page: the way back, and him with his field.
#[allow(clippy::too_many_arguments)]
fn top(room: &mut Room, now: &Now, p: &Paint, shelf: &Shelf, wide: f32, gone: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let roomy = room.parts.stage.roomy();
    let (left, right) = crate::crew::margins(room, roomy);
    let away = 1.0 - room.parts.sides.rail.value().clamp(0.0, 1.0);
    // Over a picture the buttons bring their own ground.
    let ground = if p.portrait && gone < 260.0 { p.base.opacity(0.62) } else { p.lift };
    let ink = p.ink;
    let round = move |id: &'static str, icon: &'static str, help: &'static str| feel::tap(id, move |t, _, _| div().size(px(geometry::ROW * t.scale)).flex().items_center().justify_center().rounded_full().bg(lit(ground, 0.08 * t.light)).child(glyph(icon, geometry::ICON, ink))).size(px(geometry::ROW)).flex_none().aria_label(help).says(help, "");
    let deep = *shelf != Shelf::Home;
    let back = round("music-back", "chevron-left", if deep { t!("Atrás") } else { t!("Volver al chat") }).on_click(cx.listener(|room, _, window, cx| if !super::back(room, cx) { crate::stage::open(room, crate::stage::Page::Chat, window, cx) }));
    let thinking = room.music.as_ref().is_some_and(|m| m.view.session.thinking);
    let act = cx.weak_entity();
    let small = wide < NARROW;
    // On the start they are in the page, and come up here with it once they are out of sight.
    let asks = deep || gone > HERO;
    let field = asks.then(|| {
        let bruh = (!dive::beside(room, cx)).then(|| him(room, now, HIM, thinking, window, cx));
        let with = bruh.is_some();
        let field = asking(room, thinking, 34.0, false, window, cx);
        // Narrow, the long words would be cut.
        let short = window.use_keyed_state("music-short", cx, |_, _| false);
        if *short.read(cx) != small && let Some(f) = room.parts.tunes.ask.clone() { short.update(cx, |s, _| *s = small); f.update(cx, |f, cx| f.set_placeholder(if small { t!("Buscar música") } else { t!("Busca o pídele música a Bruh") }, window, cx)); }
        div().relative().flex_1().min_w_0().max_w(px(380.0)).child(field.w_full().pl(px(if with { 40.0 } else { 14.0 }))).children(bruh.map(|b| div().absolute().left(px(-1.0)).top(px((34.0 - HIM * CANVAS.1 / CANVAS.0) / 2.0 - HIM * LOW)).child(b)))
    });
    // What goes up passes behind it, out of focus. Over a portrait there is nothing to cover until the name is gone.
    let from = if p.portrait { 230.0 } else { 2.0 };
    let k = ((gone - from) / 30.0).clamp(0.0, 1.0);
    let veil = (k > 0.0).then(|| div().absolute().top_0().left_0().right_0().h(px(54.0)).occlude().child(crate::frost::veil(24.0 * k, p.base.opacity(if p.dark { 0.78 } else { 0.84 } * k), 0.0)));
    // Where the music comes from is in the player; with nothing playing there is no player to say it.
    // As far from the button of the panel, when it is there, as the ones here from each other.
    let edge = { let own = if small { 12.0 } else { 16.0 }; own + (10.0 - own) * (right / geometry::CORNER).clamp(0.0, 1.0) };
    let source = now.song.is_none().then(|| player::sources(now, !small, &act, window, cx));
    div().absolute().top_0().left_0().right_0().children(veil).child(div().id("music-head").absolute().top_0().left_0().right_0().h(px(geometry::HEAD)).pl(px(left + if small { 12.0 } else { 20.0 })).pr(px(right + edge)).flex().items_center().gap(px(8.0)).text_color(ink)
        .when(roomy, |d| d.window_control_area(WindowControlArea::Drag).on_mouse_down(MouseButton::Left, |e, window, _| if e.click_count == 2 { window.titlebar_double_click() } else { window.start_window_move() }))
        .when(!crate::sides::trail::alone(room), |d| d.child(back))
        .when(!roomy || away > 0.5, |d| d.child(shelves(room, ink, ground, window, cx)))
        .child(div().flex_1().min_w_0().flex().justify_center().children(field))
        .children(source)
        .child(round("music-settings", "settings", t!("Ajustes de música")).on_click(cx.listener(|room, _, window, cx| room.configure(Some(crate::room::settings::Page::Music), window, cx)))))
        .into_any_element()
}

/// A wide card with its picture and its name over it.
pub(super) fn poster(id: ElementId, wide: f32, picture: Arc<RenderImage>, name: &str, detail: &str, app: Option<&str>, ink: Hsla) -> feel::Tap {
    let (name, detail, service) = (SharedString::from(name.to_owned()), SharedString::from(detail.to_owned()), app.map(glyphs::service));
    let label = name.clone();
    feel::tap(id, move |t, _, _| {
        // The picture comes a little closer under the pointer, inside its card.
        let more = 1.0 + 0.045 * t.light;
        let picture = picture.clone();
        div().w(px(wide)).h(px(208.0)).relative().overflow_hidden().rounded(px(20.0)).bg(black())
            .child(canvas(|_, _, _| {}, move |b, _, window, _| {
                let whole = Bounds::centered_at(b.center(), size(b.size.width * more, b.size.height * more));
                let _ = window.paint_image(b, whole, Corners::all(px(20.0)), picture.clone(), 0, false);
            }).absolute().inset_0())
            .child(div().absolute().inset_0().rounded(px(20.0)).bg(linear_gradient(180.0, linear_color_stop(black().opacity(0.0), 0.35), linear_color_stop(black().opacity(0.66), 1.0))))
            .children(service.map(|s| div().absolute().top(px(14.0)).left(px(14.0)).child(glyphs::mark(s, 22.0, white()))))
            .child(div().absolute().left(px(18.0)).right(px(18.0)).bottom(px(15.0)).flex().flex_col().gap(px(1.0)).text_color(ink)
                .child(div().w_full().truncate().font_family(display()).text_size(px(32.0)).line_height(px(36.0)).font_weight(FontWeight::BOLD).child(name.clone()))
                .child(div().w_full().truncate().text_size(px(13.0)).line_height(px(17.0)).text_color(white_a(0.8)).child(detail.clone())))
    }).w(px(wide)).h(px(208.0)).flex_none().aria_label(label)
}

/// What the user has to allow, or what went wrong.
pub(super) fn notice(now: &Now) -> Option<AnyElement> {
    let words: SharedString = if !now.problem.is_empty() { now.problem.clone().into() } else if !now.permission.is_empty() { now.permission.clone().into() } else if now.song.as_ref().is_some_and(|s| s.limited) {
        let safari = now.song.as_ref().is_some_and(|s| s.browser == "com.apple.Safari");
        if safari { t!("Para ver el tiempo, la letra y tus playlists: Safari › Ajustes › Desarrollador › Permitir JavaScript de eventos de Apple.") } else { t!("Para ver el tiempo, la letra y tus playlists: menú Ver › Opciones para desarrolladores › Permitir JavaScript de eventos de Apple.") }.into()
    } else { return None };
    Some(div().w_full().flex().child(div().max_w(px(680.0)).flex().items_center().gap(px(8.0)).px(px(12.0)).py(px(8.0)).rounded(px(13.0)).bg(now.ink.opacity(0.09)).text_size(px(13.0)).line_height(px(17.0)).child(glyph("triangle-alert", 18.0, now.ink)).child(div().min_w_0().child(words))).into_any_element())
}

/// The name of what is seen, that opens the rest: for when the bar of the window is away.
fn shelves(room: &mut Room, ink: Hsla, ground: Hsla, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let now = Shelf::seen(room);
    let icon = now.icon();
    let entries = Shelf::all(room).into_iter().map(|s| {
        let act = cx.weak_entity();
        menu::Entry::row(s.name(room), s == now, move |cx| { let s = s.clone(); let _ = act.update(cx, |room, cx| super::root(room, s, cx)); })
    }).collect();
    let face = div().size(px(geometry::ROW)).flex().items_center().justify_center().rounded_full().bg(ground).child(glyph(icon, 18.0, ink));
    menu::button("music-shelf", t!("Qué ver"), face, entries, window, cx)
}
pub fn words_button(ink: Hsla, on: bool, room: &Act, window: &mut Window, cx: &mut App) -> AnyElement {
    let room = room.clone();
    Scene::new(if on { t!("Ocultar la letra") } else { t!("Ver la letra") }, kit::QUOTE, 18.0).ink(ink).active(on).show("words", window, cx, move |_, cx| { let _ = room.update(cx, |room, cx| { room.parts.tunes.lyrics = !on; cx.notify(); }); })
}

#[cfg(test)]
mod tests {
    use super::{art::{cut, night}, base};
    use gpui::hsla;
    #[test]
    fn the_ground_keeps_the_hue_and_never_competes_with_the_words() {
        let (dark, clear) = (base(hsla(0.5, 0.9, 0.5, 1.0), true), base(hsla(0.5, 0.9, 0.5, 1.0), false));
        assert!(dark.h == 0.5 && dark.l < 0.12 && clear.l > 0.85 && dark.s < 0.45 && clear.s < 0.35);
        assert_eq!(base(hsla(0.0, 0.0, 0.5, 1.0), true).s, 0.0);
    }
    #[test]
    fn a_portrait_is_cut_near_the_face() {
        assert_eq!(cut(1000, 1000, 2.0), (0, 170, 1000, 500));
        assert_eq!(cut(2000, 500, 2.0), (500, 0, 1000, 500));
    }
    #[test]
    fn a_white_cover_comes_down_at_night() {
        assert!(night([255, 255, 255, 255]) < 0.33 && night([20, 40, 40, 255]) == 1.0);
    }
}
