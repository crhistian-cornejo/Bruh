//! What an agent sees while it works —a capture, a picture it reads—, in the step that saw it. It comes from below and is seen large
//! under its row; with the next one it goes up into it, in the place of its icon, and when its row leaves it goes to a pile at the
//! end of the line of its work. Any of them opens the viewer. Here is how they are painted, and that pile; when, in `belt`.
use super::{Passage, belt::Belt, swap::MINI};
use crate::{cards::{Slide, Slides, enlarge, out, placed}, feel::{follow, mix, tint}, look::*, shown};
use bruh_core::{model::Step, pictures::Picture};
use gpui::{prelude::*, *};
use std::{cell::Cell, collections::HashMap, path::Path, rc::Rc, time::Instant};

/// Left, top, width and height, from the corner of the work it belongs to.
pub(super) type Rect = (f32, f32, f32, f32);
/// The room of one seen large, and the most it is wide. The small one of a row, and a card of the pile.
pub(super) const SHOW: f32 = 156.0;
const WIDE: f32 = 300.0;
pub(super) const THUMB: (f32, f32) = (28.0, 18.0);
pub(super) const CARD: (f32, f32) = (30.0, 20.0);
/// How far a card is from the next one: closed, and under the pointer.
const STEP: (f32, f32) = (9.0, 34.0);
/// How many cards are seen.
const SEEN: usize = 3;
/// How long one takes to reach the pile, and how much later each one leaves than the one before.
pub(super) const FLIGHT: f32 = 0.52;
pub(super) const LATE: f32 = 0.06;

/// The pictures of some steps, each with a name that is the same while it works and once it has ended.
pub(super) fn of(steps: &[Step]) -> impl Iterator<Item = (String, &Picture)> { steps.iter().flat_map(|s| s.pictures.iter().enumerate().map(move |(n, p)| (format!("sight {} {n}", s.id), p))) }
/// All of an answer, for the viewer to go from one to the next.
pub fn slides<'a>(steps: impl Iterator<Item = &'a Step>) -> Rc<Vec<Slide>> {
    Rc::new(steps.flat_map(|s| of(std::slice::from_ref(s)).map(|(spot, p)| Slide { path: p.path.clone().into(), ratio: p.ratio(), spot: spot.into() }).collect::<Vec<_>>()).collect())
}
/// What was handed over is seen large with the answer that has ended: it is not told twice.
pub fn told_once(parts: &mut [Passage], handed: &[String]) {
    for part in parts { if let Passage::Work(steps) = part { for s in steps.iter_mut().filter(|s| s.tool == "show_files") { s.pictures.retain(|p| !handed.contains(&p.path)); } } }
}
/// How large it is while it is looked at, in a chat this wide. One as long as a street is seen by its beginning.
pub(super) fn large(p: &Picture, wide: f32) -> (f32, f32) {
    let ratio = p.ratio().max(0.8);
    let w = (SHOW * ratio).min(WIDE).min(if wide > 0.0 { wide } else { WIDE });
    (w.round(), (w / ratio).round())
}
/// Where one is on its way to the pile, `t` from 0 to 1. It draws in where it was, crosses and only then goes up into its place: an
/// arc, not a slide. `to` is asked at every frame, as the words before the pile may still be moving.
pub(super) fn flight(t: f32, from: Rect, to: (f32, f32)) -> Rect {
    let left = 1.0 - if t < 0.5 { 4.0 * t.powi(3) } else { 1.0 - (2.0 - 2.0 * t).powi(3) / 2.0 };
    let (across, rise, size) = (left.powf(1.5), 1.0 - (1.0 - left).powf(1.8), left.powf(2.8));
    let (w, h) = (mix(CARD.0, from.2, size), mix(CARD.1, from.3, size));
    let (x, y) = (mix(to.0 + CARD.0 / 2.0, from.0 + from.2 / 2.0, across), mix(to.1 + CARD.1 / 2.0, from.1 + from.3 / 2.0, rise));
    (x - w / 2.0, y - h / 2.0, w, h)
}
/// How a card of the pile lies: its place, counted from the left, and how much it is turned, in degrees. The newest is on top.
fn lies(at: usize, count: usize) -> (f32, f32) {
    let age = count - 1 - at;
    ((count.min(SEEN) as f32 - 1.0 - age as f32).max(0.0), if count == 1 { 0.0 } else { [5.0, -2.0, -7.0][age.min(2)] })
}
pub(super) fn turned(at: usize, count: usize) -> f32 { lies(at, count).1 }
/// The place of the last card, from the start of the pile.
pub(super) fn landing(at: usize, count: usize) -> f32 { lies(at, count).0 * STEP.0 }

/// How a picture is painted: whole across its box, from its top, with an edge so that a white page on a white chat has one.
pub(super) struct Face { pub round: f32, /** In degrees. */ pub turned: f32, /** The rim of a card, that parts it from the one under it. */ pub rim: f32, pub lift: f32, /** The size it is read at, not the one of each frame of its way. */ pub at: (f32, f32) }
pub(super) fn print(path: &str, face: Face, cx: &App) -> impl IntoElement + use<> {
    let (l, path) = (Look::of(cx), path.to_owned());
    canvas(|_, _, _| {}, move |b, _, window, cx| {
        let corners = Corners::all(px(face.round));
        if face.lift > 0.0 { window.paint_drop_shadows(b, corners, &[BoxShadow { color: black().opacity(0.2 * face.lift), offset: point(px(0.0), px(2.0 * face.lift)), blur_radius: px(2.0 + 3.0 * face.lift), spread_radius: px(0.0), inset: false }]); }
        let found = shown::get(Path::new(&path), face.at.0, face.at.1, window, cx);
        if let Some(Ok(image)) = &found && face.turned.abs() >= 0.5 && let Some(card) = tilt::card(&path, image, face.turned.round() as i32, l.paper, l.ink, window, cx) {
            // It was drawn turned, with room around for its corners.
            let (w, h) = (f32::from(b.size.width) * tilt::ROOM.0 / CARD.0, f32::from(b.size.height) * tilt::ROOM.1 / CARD.1);
            let all = Bounds::centered_at(b.center(), size(px(w), px(h)));
            let _ = window.paint_image(all, all, Corners::default(), card, 0, false);
            return;
        }
        if face.rim > 0.0 { window.paint_quad(fill(b.dilate(px(face.rim)), l.paper.opacity(0.75)).corner_radii(px(face.round + face.rim))); }
        window.paint_quad(fill(b, tint(l.paper, l.ink, 0.08)).corner_radii(corners));
        match found {
            Some(Ok(image)) => { let _ = window.paint_image(b, cover(b, &image), corners, image, 0, false); }
            // It was taken away: its place says that there was one.
            Some(Err(_)) => { let side = px((f32::from(b.size.height) * 0.6).min(24.0)); let _ = window.paint_svg(Bounds::centered_at(b.center(), size(side, side)), crate::symbols::path("image"), None, TransformationMatrix::unit(), l.faint, cx); }
            None => {}
        }
        window.paint_quad(quad(b, corners, transparent_black(), px(1.0), l.ink.opacity(0.14), BorderStyle::Solid));
    }).size_full()
}
/// Where the whole of it goes for it to fill the box, from its top.
fn cover(b: Bounds<Pixels>, image: &RenderImage) -> Bounds<Pixels> {
    let (own, w, h) = (image.size(0), f32::from(b.size.width), f32::from(b.size.height));
    let (iw, ih) = ((own.width.0 as f32).max(1.0), (own.height.0 as f32).max(1.0));
    let by = (w / iw).max(h / ih);
    Bounds::new(point(b.origin.x + px((w - iw * by) / 2.0), b.origin.y), size(px(iw * by), px(ih * by)))
}
/// One that can be pressed: it opens the viewer at its place among all of the answer, and is not there while it is seen in it.
pub(super) fn pressed(spot: &str, round: f32, slides: &Rc<Vec<Slide>>, what: impl IntoElement, cx: &App) -> Stateful<Div> {
    let (spot, slides) = (SharedString::from(spot.to_owned()), slides.clone());
    let (at, group) = (slides.iter().position(|s| s.spot == spot).unwrap_or(0), SharedString::from(format!("over {spot}")));
    div().id(spot.clone()).group(group.clone()).absolute().cursor_pointer().aria_label(t!("Ampliar la imagen"))
        .when(!out(&spot, cx), |d| d.child(what))
        .child(div().absolute().inset_0().rounded(px(round)).group_hover(group, move |s| s.bg(white().opacity(0.12))))
        .child(placed(spot, round))
        .on_click(move |_, window, cx| { cx.stop_propagation(); enlarge(Slides { all: slides.to_vec(), at, by: t!("Capturas").into(), follow: None }, window, cx) })
}

/// What the line of some work needs of its pile.
pub(super) struct Heap<'a> { pub key: &'a str, /** The ones that are in it or on their way. */ pub cards: Vec<(String, &'a Picture)>, pub slides: &'a Rc<Vec<Slide>>, /** Put away while the list is open, where each one is in its row. */ pub away: bool, /** Where a new one comes from, when nobody else brings it. */ pub from: Option<Rc<Cell<Point<Pixels>>>> }
/// The pile at the end of the words: all of a size, the last three seen and the rest counted. Under the pointer it spreads.
pub(super) fn heap(it: Heap, belt: Option<&Belt>, spot: Rc<Cell<Point<Pixels>>>, window: &mut Window, cx: &mut App) -> AnyElement {
    let l = Look::of(cx);
    let id = |what: &str| ElementId::Name(format!("heap {what} {}", it.key).into());
    let over = window.use_keyed_state(id("over"), cx, |_, _| false);
    let (count, spread) = (it.cards.len(), follow(id("spread"), if *over.read(cx) { 1.0 } else { 0.0 }, crate::feel::smooth(0.34), window, cx));
    let (seen, step, more) = (count.min(SEEN), mix(STEP.0, STEP.1, spread), count > SEEN);
    let wide = follow(id("wide"), if count == 0 || it.away { 0.0 } else { CARD.0 + (seen as f32 - 1.0) * STEP.0 + if more { 17.0 } else { 0.0 } }, crate::feel::smooth(0.34), window, cx);
    let light = follow(id("light"), if it.away { 0.0 } else { 1.0 }, crate::feel::smooth(0.2), window, cx);
    let host = div().id(id("host")).relative().flex_none().h(px(28.0)).w(px(wide + (seen.max(1) as f32 - 1.0) * (STEP.1 - STEP.0) * spread))
        // The gap of its line goes with it.
        .ml(px(-8.0 * (1.0 - (wide / 16.0).min(1.0))))
        .child(canvas({ let spot = spot.clone(); move |b, _, _| spot.set(b.origin) }, |_, _, _, _| {}).absolute().inset_0());
    if light < 0.01 || count == 0 { return host.into_any_element(); }
    let now = Instant::now();
    let from = count.saturating_sub(SEEN + 1);
    // The ones that were there when it was first seen did not come from anywhere.
    let known: Vec<String> = it.cards.iter().map(|c| c.0.clone()).collect();
    let came = it.from.is_some().then(|| window.use_keyed_state(id("came"), cx, |_, _| known.iter().map(|k| (k.clone(), None)).collect::<HashMap<String, Option<Instant>>>()));
    let still = cx.reduce_motion();
    let came: HashMap<String, Instant> = came.map(|c| c.update(cx, |c, _| { for k in &known { c.entry(k.clone()).or_insert((!still).then_some(now)); } c.iter().filter_map(|(k, at)| Some((k.clone(), (*at)?))).filter(|(_, at)| (now - *at).as_secs_f32() < FLIGHT).collect() })).unwrap_or_default();
    if !came.is_empty() { window.request_animation_frame(); }
    let start = it.from.as_ref().map(|f| f.get() - spot.get());
    let cards: Vec<AnyElement> = it.cards.iter().enumerate().skip(from).filter_map(|(i, (key, p))| {
        let (place, turned) = lies(i, count);
        let place = follow(id(&format!("place {key}")), place, crate::feel::smooth(0.38), window, cx);
        let there = follow(id(&format!("there {key}")), if count - 1 - i < SEEN { 1.0 } else { 0.0 }, crate::feel::smooth(0.2), window, cx);
        // On its way it is drawn over everything, by the work itself.
        if there < 0.01 || belt.is_some_and(|b| b.flies(key, now)) { return None; }
        let face = Face { round: 5.0, turned: turned * (1.0 - spread), rim: 1.5, lift: 1.0, at: CARD };
        if let (Some(at), Some(start)) = (came.get(key), start) {
            let t = (now - *at).as_secs_f32() / FLIGHT;
            let (x, y, w, h) = flight(t, (f32::from(start.x), f32::from(start.y), MINI.0, MINI.1), (place * step, 4.0));
            return Some(pressed(key, 5.0, it.slides, print(&p.path, Face { turned: turned * t, ..face }, cx), cx).left(px(x)).top(px(y)).w(px(w)).h(px(h)).into_any_element());
        }
        Some(pressed(key, 5.0, it.slides, print(&p.path, face, cx), cx).left(px(place * step)).top(px(4.0)).w(px(CARD.0)).h(px(CARD.1)).opacity(there * light).into_any_element())
    }).collect();
    host.on_hover(move |on, _, cx| { let on = *on; over.update(cx, |o, cx| if *o != on { *o = on; cx.notify(); }) }).children(cards)
        .when(more, |d| {
            // The first of the ones that are not seen.
            let (slides, first) = (it.slides.clone(), it.slides.iter().position(|s| s.spot.as_ref() == it.cards[0].0).unwrap_or(0));
            d.child(div().id(id("more")).absolute().right_0().top(px(3.0)).h(px(22.0)).flex().items_center().cursor_pointer().opacity(light).text_size(px(12.0)).font_weight(FontWeight::MEDIUM).text_color(super::steps::greys(&l).0).font_features(crate::cards::tabular())
                .aria_label(tf!("Ver {n} imágenes más", n = count - SEEN)).child(format!("{count}"))
                .on_click(move |_, window, cx| { cx.stop_propagation(); enlarge(Slides { all: slides.to_vec(), at: first, by: t!("Capturas").into(), follow: None }, window, cx) }))
        }).into_any_element()
}

/// Cards that lie turned. A picture cannot be painted turned, so each one is drawn once for each degree it is seen at.
mod tilt {
    use super::{CARD, cover_of};
    use gpui::*;
    use image::{Frame, Rgba, RgbaImage};
    use std::{sync::Arc, time::{Duration, Instant}};
    /// The room it takes, with its corners and its rim.
    pub const ROOM: (f32, f32) = (38.0, 30.0);
    const MOST: usize = 60;
    type Key = (String, ImageId, i32, u32, bool);
    #[derive(Default)]
    struct Drawn(Vec<(Key, Arc<RenderImage>, Instant)>);
    impl Global for Drawn {}

    pub fn card(path: &str, image: &Arc<RenderImage>, degrees: i32, paper: Hsla, ink: Hsla, window: &Window, cx: &mut App) -> Option<Arc<RenderImage>> {
        let scale = window.scale_factor();
        let key = (path.to_owned(), image.id, degrees, (scale * 100.0) as u32, paper.l < 0.5);
        let now = Instant::now();
        if let Some(one) = cx.default_global::<Drawn>().0.iter_mut().find(|d| d.0 == key) { one.2 = now; return Some(one.1.clone()); }
        let own = image.size(0);
        let whole = RgbaImage::from_raw(own.width.0 as u32, own.height.0 as u32, image.as_bytes(0)?.to_vec())?;
        let card = Arc::new(RenderImage::new(vec![Frame::new(draw(&whole, degrees as f32, scale, paper.into(), ink.into()))]));
        let all = &mut cx.default_global::<Drawn>().0;
        all.push((key, card.clone(), now));
        // The ones nobody has seen for longest go, and none that may still be on the screen.
        let gone = if all.len() > MOST { all.iter().enumerate().min_by_key(|d| d.1.2).map(|d| d.0).filter(|i| now - all[*i].2 > Duration::from_secs(8)).map(|i| all.remove(i).1) } else { None };
        if let Some(old) = gone { cx.drop_image(old, None); }
        Some(card)
    }
    /// In the order of the screen, blue first, as the picture comes.
    pub(super) fn draw(whole: &RgbaImage, degrees: f32, scale: f32, paper: Rgba_, ink: Rgba_) -> RgbaImage {
        let (w, h) = ((ROOM.0 * scale).round() as u32, (ROOM.1 * scale).round() as u32);
        let (sin, cos) = (-degrees.to_radians()).sin_cos();
        let (left, top, by) = cover_of((CARD.0, CARD.1), (whole.width() as f32, whole.height() as f32));
        let bytes = |c: Rgba_| [c.b, c.g, c.r].map(|v| v * 255.0);
        let (paper, ink) = (bytes(paper), bytes(ink));
        // How far a point is out of a box with round corners.
        let out = |x: f32, y: f32, grown: f32, round: f32| { let (dx, dy) = (x.abs() - (CARD.0 / 2.0 + grown - round), y.abs() - (CARD.1 / 2.0 + grown - round)); dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - round };
        let share = |far: f32| (0.5 - far * scale).clamp(0.0, 1.0);
        RgbaImage::from_fn(w, h, |px, py| {
            let (x, y) = ((px as f32 + 0.5) / scale - ROOM.0 / 2.0, (py as f32 + 0.5) / scale - ROOM.1 / 2.0);
            let (x, y) = (x * cos - y * sin, x * sin + y * cos);
            let (rim, inside, edge) = (share(out(x, y, 1.5, 6.5)) * 0.75, share(out(x, y, 0.0, 5.0)), share(out(x, y, 0.0, 5.0)) - share(out(x, y, -1.0, 4.0)));
            if rim <= 0.0 { return Rgba([0; 4]); }
            let at = |v: f32, most: u32| v.clamp(0.0, most as f32 - 1.0);
            let (u, v) = (at((x + CARD.0 / 2.0 - left) / by - 0.5, whole.width()), at((y + CARD.1 / 2.0 - top) / by - 0.5, whole.height()));
            let near = |ix: f32, iy: f32| whole.get_pixel((ix as u32).min(whole.width() - 1), (iy as u32).min(whole.height() - 1)).0.map(|c| c as f32);
            let (a, b, c, d, fx, fy) = (near(u, v), near(u + 1.0, v), near(u, v + 1.0), near(u + 1.0, v + 1.0), u.fract(), v.fract());
            let light = rim.max(inside);
            let colour = |n: usize| {
                let seen = (a[n] * (1.0 - fx) + b[n] * fx) * (1.0 - fy) + (c[n] * (1.0 - fx) + d[n] * fx) * fy;
                let seen = seen + (ink[n] - seen) * 0.14 * edge;
                (paper[n] + (seen - paper[n]) * inside).round() as u8
            };
            Rgba([colour(0), colour(1), colour(2), (light * 255.0).round() as u8])
        })
    }
    type Rgba_ = gpui::Rgba;
}
/// The same as `cover`, as numbers: left, top and how much it is made smaller.
fn cover_of(room: (f32, f32), own: (f32, f32)) -> (f32, f32, f32) { let by = (room.0 / own.0.max(1.0)).max(room.1 / own.1.max(1.0)); ((room.0 - own.0 * by) / 2.0, 0.0, by) }

#[cfg(test)]
mod tests {
    use super::{CARD, Rect, STEP, flight, landing, large, lies, slides, tilt};
    use bruh_core::{model::{Kind, Step}, pictures::Picture};
    fn pic(wide: u32, high: u32) -> Picture { Picture { path: format!("/x/{wide}.png"), wide, high } }

    #[test]
    fn a_large_one_fits_and_keeps_its_shape() {
        assert_eq!(large(&pic(1920, 1146), 900.0), (261.0, 156.0));
        // A very wide one is as wide as fits, a long page is seen by its beginning, and a narrow chat has it narrower.
        assert_eq!((large(&pic(1800, 800), 900.0), large(&pic(324, 760), 900.0)), ((300.0, 133.0), (125.0, 156.0)));
        assert_eq!(large(&pic(1920, 1146), 200.0).0, 200.0);
        for p in [Picture::default(), pic(1200, 60_000), pic(9000, 20)] { let (w, h) = large(&p, 500.0); assert!(w >= 20.0 && w <= 300.0 && h <= 156.0, "{p:?} {w} {h}"); }
    }
    #[test]
    fn it_flies_in_an_arc_and_lands_in_its_place() {
        let (from, to): (Rect, _) = ((0.0, 128.0, 261.0, 156.0), (320.0, 4.0));
        let near = |a: Rect, b: Rect| (a.0 - b.0).abs() + (a.1 - b.1).abs() + (a.2 - b.2).abs() + (a.3 - b.3).abs() < 0.01;
        assert!(near(flight(0.0, from, to), from) && near(flight(1.0, from, to), (320.0, 4.0, CARD.0, CARD.1)));
        for n in 1..=100 {
            let (a, b) = (flight((n - 1) as f32 / 100.0, from, to), flight(n as f32 / 100.0, from, to));
            // It never grows, nor goes back down.
            assert!(b.2 <= a.2 + 0.01 && b.1 + b.3 / 2.0 <= a.1 + a.3 / 2.0 + 0.01, "{n}: {a:?} {b:?}");
        }
        // Half way it is already small: it does not cover what is read.
        assert!(flight(0.5, from, to).2 < 70.0);
    }
    #[test]
    fn the_pile_keeps_the_last_three() {
        assert_eq!(lies(0, 1), (0.0, 0.0));
        assert_eq!([lies(0, 2), lies(1, 2)], [(0.0, -2.0), (1.0, 5.0)]);
        assert_eq!([lies(0, 5), lies(2, 5), lies(3, 5), lies(4, 5)], [(0.0, -7.0), (0.0, -7.0), (1.0, -2.0), (2.0, 5.0)]);
        assert_eq!(landing(4, 5), 2.0 * STEP.0);
    }
    #[test]
    fn a_turned_card_is_whole_and_clear_around() {
        let red = image::RgbaImage::from_pixel(60, 40, image::Rgba([0, 0, 255, 255]));
        let card = tilt::draw(&red, -7.0, 2.0, gpui::white().into(), gpui::black().into());
        assert_eq!((card.width(), card.height()), (76, 60));
        assert_eq!((card.get_pixel(38, 30).0, card.get_pixel(0, 0).0[3], card.get_pixel(75, 59).0[3]), ([0, 0, 255, 255], 0, 0));
        // To the left it goes down at the right, as in the screen, where down is more.
        let edge = |x: u32| (0..60).find(|y| card.get_pixel(x, *y).0[3] > 128).unwrap();
        assert!(edge(20) > edge(56), "{} {}", edge(20), edge(56));
    }
    #[test]
    fn each_one_has_a_name_of_its_own() {
        let step = |id: &str, n: usize| Step { id: id.into(), kind: Kind::Tool, title: "Leyó uno.png".into(), pictures: vec![pic(10, 10); n], ..Step::default() };
        let all = [step("a", 2), step("b", 1)];
        assert_eq!(slides(all.iter()).iter().map(|s| s.spot.to_string()).collect::<Vec<_>>(), ["sight a 0", "sight a 1", "sight b 0"]);
    }
}
