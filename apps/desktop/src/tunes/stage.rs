//! What moves in the player: the light of the cover, and the cover as itself, as a record or inside a ring of sound.
use super::{art::{self, Art, color, white_a}, glyphs::Mark, kit::swap, now::Now};
use crate::feel::{self, Moving};
use bruh_system::{music::Pair, rhythm::Kind};
use gpui::{prelude::*, *};
use std::{collections::HashMap, f32::consts::PI, sync::{Arc, LazyLock}, time::{Duration, Instant}};

/// How the cover is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Show { #[default] Cover, Vinyl, Halo }
impl Show {
    pub fn title(self) -> &'static str { match self { Show::Cover => "Portada", Show::Vinyl => "Vinilo", Show::Halo => "Halo" } }
    pub fn mark(self) -> Mark { match self { Show::Cover => Mark::Photo, Show::Vinyl => Mark::Icon("disc"), Show::Halo => Mark::Icon("sun") } }
    pub fn next(self) -> Show { match self { Show::Cover => Show::Vinyl, Show::Vinyl => Show::Halo, Show::Halo => Show::Cover } }
    pub fn read(words: &str) -> Show { [Show::Vinyl, Show::Halo].into_iter().find(|s| s.title() == words).unwrap_or_default() }
    pub fn turn(self) -> &'static str { match self { Show::Cover => t!("Aspecto: Portada. Cambiar a Vinilo"), Show::Vinyl => t!("Aspecto: Vinilo. Cambiar a Halo"), Show::Halo => t!("Aspecto: Halo. Cambiar a Portada") } }
}
/// The disc turns with the position of the song: it stops when it stops, and jumps back when it is taken back.
pub fn turn(seconds: f64) -> f32 { ((seconds / 3.6).rem_euclid(1.0) * 360.0) as f32 }

#[derive(Default)]
struct Waiting(bool);
/// Draws this window again in a while: what repeats for ever goes slowly, and ends when nobody draws it.
pub fn again(id: impl Into<ElementId>, ms: u64, window: &mut Window, cx: &mut App) {
    let state = window.use_keyed_state(id.into(), cx, |_, _| Waiting::default());
    if state.read(cx).0 { return }
    state.update(cx, |w, _| w.0 = true);
    let view = window.current_view();
    window.spawn(cx, async move |cx| {
        cx.background_executor().timer(Duration::from_millis(ms)).await;
        let _ = cx.update(|_, cx| { state.update(cx, |w, _| w.0 = false); cx.notify(view); });
    }).detach();
}

static START: LazyLock<Instant> = LazyLock::new(Instant::now);

struct Light { from: Pair, to: Pair, at: Moving, time: f64, made: Option<(Arc<RenderImage>, u64, i32)>, grain: Option<(Arc<RenderImage>, u32, u32)> }
/// A slow light with the colours of the cover, under whatever goes over it. Put it first in a relative box.
pub fn light(id: &'static str, tones: Pair, moving: bool, radius: f32, window: &mut Window, cx: &mut App) -> Div {
    let state = window.use_keyed_state(id, cx, move |_, _| Light { from: tones, to: tones, at: Moving::new(1.0), time: 40.0, made: None, grain: None });
    let still = cx.reduce_motion();
    // Twenty pictures a second are enough for something this slow.
    if moving { again(SharedString::from(format!("{id}-slow")), 50, window, cx); }
    let paint = canvas(|_, _, _| {}, move |b, _, window, cx| {
        let scale = window.scale_factor().clamp(1.0, 2.0);
        let pw = (f32::from(b.size.width) * scale).ceil().max(1.0) as u32;
        let ph = (f32::from(b.size.height) * scale).ceil().max(1.0) as u32;
        let (image, old, grain, old_grain, changing) = state.update(cx, |s, _| {
            if s.to != tones {
                s.from = s.to;
                s.to = tones;
                s.at = Moving::new(0.0);
                if still { s.at.jump(1.0) } else { s.at.ease(1.0, 0.9, feel::ease_in_out) }
            }
            if moving { s.time = 40.0 + START.elapsed().as_secs_f64(); }
            let (t, changing) = (s.at.value(), s.at.moving());
            let stamp = ((s.time * 20.0) as u64, (t * 200.0) as i32 + if s.to == s.from { 0 } else { (s.to.vivid.r * 997.0 + s.to.vivid.g * 991.0 + s.to.average.b * 983.0) as i32 * 1000 });
            let (image, old) = if let Some((image, a, z)) = &s.made && (*a, *z) == stamp {
                (image.clone(), None)
            } else {
                let image = art::render_image(art::mesh(&art::mesh_colors(s.from, s.to, t), s.time, 34, 22));
                let old = s.made.replace((image.clone(), stamp.0, stamp.1)).map(|m| m.0);
                (image, old)
            };
            let (grain, old_grain) = if let Some((g, gw, gh)) = &s.grain && (*gw, *gh) == (pw, ph) {
                (g.clone(), None)
            } else {
                let g = art::render_image(art::grain_overlay(pw, ph));
                let old_grain = s.grain.replace((g.clone(), pw, ph)).map(|m| m.0);
                (g, old_grain)
            };
            (image, old, grain, old_grain, changing)
        });
        art::paint_stretched(window, b, radius, image);
        let _ = window.paint_image(b, b, Corners::all(px(radius)), grain, 0, false);
        if let Some(old) = old { let _ = window.drop_image(old); }
        if let Some(old_grain) = old_grain { let _ = window.drop_image(old_grain); }
        if changing { window.request_animation_frame(); }
    });
    div().absolute().inset_0().child(paint.size_full())
}

fn round_picture(art: &Art, side: f32) -> Img { img(art.at(side)).size(px(side)).rounded(px(side / 2.0)) }

/// The picture of the cover, going from one song to the next in half a second.
fn crossfade(id: &'static str, now: &Now, mark: f32, window: &mut Window, cx: &mut App, draw: impl Fn(&Art) -> AnyElement) -> AnyElement {
    let (name, _) = now.art(mark, cx);
    let art = now.art(mark, cx).1;
    swap(SharedString::from(format!("{id}-art")), Picture(name, art, now.has_cover()), 0.5, window, cx, move |p| draw(&p.1))
}
#[derive(Clone)]
struct Picture(String, Art, bool);
// As in the Mac app, only a real cover fades: from one made of a name to another it changes at once.
impl PartialEq for Picture { fn eq(&self, other: &Self) -> bool { !self.2 && !other.2 || self.2 == other.2 && self.0 == other.0 } }

#[derive(Default)]
struct Record { label: Option<(Arc<RenderImage>, String, i32)> }
#[derive(Default)]
struct Sheens(HashMap<u32, Arc<RenderImage>>);
impl Global for Sheens {}

fn disc(at: Point<Pixels>, r: f32) -> Bounds<Pixels> { Bounds::centered_at(at, size(px(r * 2.0), px(r * 2.0))) }
fn vinyl(id: &'static str, now: &Now, side: f32, window: &mut Window, cx: &mut App) -> AnyElement {
    let (name, art) = now.art(0.34, cx);
    let state = window.use_keyed_state(SharedString::from(format!("{id}-record")), cx, |_, _| Record::default());
    let degrees = turn(now.time());
    canvas(|_, _, _| {}, move |b, _, window, cx| {
        let (c, r) = (b.center(), side / 2.0);
        window.paint_quad(fill(disc(c, r), Hsla { h: 0.0, s: 0.0, l: 0.055, a: 1.0 }).corner_radii(px(r)));
        for i in 0..9 {
            let ring = r * (0.56 + 0.048 * i as f32);
            window.paint_quad(outline(disc(c, ring), white_a(if i % 3 == 0 { 0.10 } else { 0.045 }), BorderStyle::Solid).corner_radii(px(ring)).border_widths(px(0.8)));
        }
        // The cover in the middle, made again as it turns.
        let n = (side * 0.5 * window.scale_factor()).round().clamp(32.0, 240.0) as u32;
        let stamp = (degrees * 2.0) as i32;
        let (label, old) = state.update(cx, |s, _| {
            if let Some((image, key, at)) = &s.label && *key == name && *at == stamp { return (image.clone(), None) }
            let image = art::render_image(art::label(art.pixels(), n, degrees));
            let old = s.label.replace((image.clone(), name.clone(), stamp)).map(|l| l.0);
            (image, old)
        });
        let inner = disc(c, r * 0.5);
        let _ = window.paint_image(inner, inner, Corners::all(px(r * 0.5)), label, 0, false);
        if let Some(old) = old { let _ = window.drop_image(old); }
        window.paint_quad(outline(inner, black().opacity(0.5), BorderStyle::Solid).corner_radii(px(r * 0.5)).border_widths(px(1.5)));
        window.paint_quad(fill(disc(c, side * 0.0275), Hsla { h: 0.0, s: 0.0, l: 0.08, a: 1.0 }).corner_radii(px(side * 0.0275)));
        // The light of the room does not turn with the disc.
        let n = (side * window.scale_factor()).round().min(360.0) as u32;
        let sheen = cx.default_global::<Sheens>().0.entry(n).or_insert_with(|| art::render_image(art::sheen(n))).clone();
        let _ = window.paint_image(b, b, Corners::default(), sheen, 0, false);
    }).size(px(side)).into_any_element()
}

fn halo(id: &'static str, now: &Now, side: f32, window: &mut Window, cx: &mut App) -> AnyElement {
    let (sound, time, colour) = (now.sound.clone(), now.time(), color(now.tones.glow(), 1.0));
    let ring = canvas(|_, _, _| {}, move |b, _, window, _| {
        let (c, inner, room) = (b.center(), side * 0.375, side * 0.115);
        for i in 0..72 {
            let part = i as f64 / 72.0;
            let angle = part as f32 * 2.0 * PI - PI / 2.0;
            let tall = bar(part, &sound, time) as f32;
            let at = |d: f32| point(c.x + px(angle.cos() * d), c.y + px(angle.sin() * d));
            let (from, to, wide) = (at(inner), at(inner + room * tall), (side * 0.012).max(1.4));
            let ink = colour.opacity(0.35 + 0.65 * tall);
            let mut line = PathBuilder::stroke(px(wide));
            line.move_to(from);
            line.line_to(to);
            if let Ok(line) = line.build() { window.paint_path(line, ink); }
            for end in [from, to] { window.paint_quad(fill(disc(end, wide / 2.0), ink).corner_radii(px(wide / 2.0))); }
        }
    }).size(px(side));
    let inner = side * 0.7;
    let picture = crossfade(id, now, 0.34, window, cx, move |art| round_picture(art, inner).into_any_element());
    div().size(px(side)).relative().child(ring)
        .child(div().absolute().top(px((side - inner) / 2.0)).left(px((side - inner) / 2.0)).size(px(inner)).child(picture)
            .child(div().absolute().inset_0().rounded_full().border_1().border_color(white_a(0.16))))
        .into_any_element()
}
/// How tall one bar of the ring is, from 0 to 1. Each half mirrors the other, so the ring closes without a step.
fn bar(part: f64, sound: &bruh_system::rhythm::Rhythm, time: f64) -> f64 {
    if sound.level <= 0.005 { return 0.24 + 0.16 * (part * 6.0 * std::f64::consts::PI + time * 1.1).sin() }
    let place = ((part * 2.0 - 1.0).abs() * 63.0) as usize;
    (0.12 + sound.trace(place.min(63)).abs() as f64 * 1.5 + sound.bass as f64 * 0.18).min(1.0)
}

struct Stage { size: Moving }
/// The cover of what plays, in any of its three looks. It breathes with the kick when Bruh hears the music.
pub fn cover_stage(id: &'static str, now: &Now, look: Show, side: f32, window: &mut Window, cx: &mut App) -> AnyElement {
    let still = cx.reduce_motion();
    let moving = now.moves(cx);
    if moving && (look != Show::Cover || now.active || now.previewing) { again(SharedString::from(format!("{id}-beat")), 33, window, cx); }
    let kick = if moving && now.sound.kind == Kind::Music { now.sound.peak } else { 0.0 };
    let paused = !now.playing();
    let state = window.use_keyed_state(id, cx, move |_, _| Stage { size: Moving::new(if paused && !still { 0.93 } else { 1.0 }) });
    let (scale, settling) = state.update(cx, |s, _| {
        let goal = if paused && !still { 0.93 } else { 1.0 };
        if still { s.size.jump(goal) } else { s.size.to(goal, feel::spring(0.45, 0.3)) }
        (s.size.value(), s.size.moving())
    });
    if settling { window.request_animation_frame(); }
    let shown = side * scale * (1.0 + 0.03 * kick);
    let inside = match look {
        Show::Cover => {
            let radius = (shown * 0.1).max(9.0);
            let picture = crossfade(id, now, 0.34, window, cx, move |art| img(art.at(shown)).size(px(shown)).rounded(px(radius)).into_any_element());
            div().size(px(shown)).relative().child(picture).child(div().absolute().inset_0().rounded(px(radius)).border_1().border_color(white_a(0.14))).into_any_element()
        }
        Show::Vinyl => vinyl(id, now, shown, window, cx),
        Show::Halo => halo(id, now, shown, window, cx),
    };
    // Its light on what is around.
    let lit = if now.playing() { 0.28 + 0.4 * kick } else { 0.0 };
    let radius = if look == Show::Cover { (shown * 0.1).max(9.0) } else { shown / 2.0 };
    let shadow = BoxShadow { color: color(now.tones.glow(), lit), offset: point(px(0.0), px(0.0)), blur_radius: px(side * (0.09 + 0.07 * kick) * 1.7), spread_radius: px(0.0), inset: false };
    let glow = canvas(|_, _, _| {}, move |b, _, window, _| if lit > 0.0 { window.paint_drop_shadows(b, Corners::all(px(radius)), &[shadow]) }).absolute().inset_0();
    div().size(px(side)).flex_none().flex().items_center().justify_center()
        .child(div().size(px(shown)).flex_none().relative().child(glow).child(inside))
        .into_any_element()
}
