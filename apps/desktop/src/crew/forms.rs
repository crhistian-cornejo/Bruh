//! The faces of the subagents: twelve geometric bodies with the skin of the agents (`avatar`) and only eyes, so that who comes for one
//! task is told apart from who stays, unless the user gives one of them to an agent (`solid`). Which one is whose comes from its
//! identifier, and in a task nobody repeats while some are free. Each is two pictures, the body and the eyes, drawn once: at work
//! they are only placed a little apart, which costs nothing.
use super::avatar;
use crate::{pane::spark, scenery::beat, speech::brand};
use bruh_core::{crew::helpers::State as Work, model::Engine};
use gpui::{prelude::*, *};
use std::{cell::RefCell, collections::HashMap, f32::consts::PI, sync::{Arc, LazyLock}};

/// The box they are drawn in, and the room left around it for one that leans.
const BOX: f32 = 100.0;
const ROOM: f32 = 8.0;
/// Under this size there is no room for the eyes as they are: they grow.
const SMALL: f32 = 34.0;

/// An outline and where its eyes go: the middle of both, their height and half of what is between them.
pub(super) struct Form { pub line: String, pub x: f32, pub y: f32, pub half: f32 }

fn go(a: (f32, f32), b: (f32, f32), far: f32) -> (f32, f32) {
    let long = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    let k = far.min(long / 2.0) / long;
    (b.0 + (a.0 - b.0) * k, b.1 + (a.1 - b.1) * k)
}
/// A closed line whose corners are round. With fewer radii than corners they start again.
fn round(points: &[(f32, f32)], radii: &[f32]) -> String {
    let n = points.len();
    let mut line = String::new();
    for (i, b) in points.iter().enumerate() {
        let r = radii[i % radii.len()];
        let (from, to) = (go(points[(i + n - 1) % n], *b, r), go(points[(i + 1) % n], *b, r));
        line += &format!("{}{:.1} {:.1}Q{} {} {:.1} {:.1}", if i == 0 { 'M' } else { 'L' }, from.0, from.1, b.0, b.1, to.0, to.1);
    }
    line + "Z"
}
fn turned(n: usize, at: impl Fn(usize) -> (f32, f32)) -> Vec<(f32, f32)> {
    (0..n).map(|i| { let (r, a) = at(i); let a = a * PI / 180.0; (50.0 + r * a.cos(), 50.0 + r * a.sin()) }).collect()
}
fn ball(x: f32, y: f32, r: f32) -> String { format!("M{} {y}a{r} {r} 0 1 1 {d} 0a{r} {r} 0 1 1 -{d} 0Z", x - r, d = 2.0 * r) }

pub(super) static FORMS: LazyLock<[Form; 12]> = LazyLock::new(|| {
    let form = |line: String, x: f32, y: f32, half: f32| Form { line, x, y, half };
    [
        // Cell, diamond, wedge, cross.
        form(round(&turned(6, |i| (47.0, 60.0 * i as f32 - 90.0)), &[15.0]), 50.0, 50.0, 15.0),
        form(round(&[(50.0, 1.0), (99.0, 50.0), (50.0, 99.0), (1.0, 50.0)], &[20.0]), 50.0, 50.0, 15.0),
        form(round(&[(50.0, 2.0), (99.0, 92.0), (1.0, 92.0)], &[24.0]), 45.0, 60.0, 12.0),
        form(round(&[(29.0, 5.0), (71.0, 5.0), (71.0, 29.0), (95.0, 29.0), (95.0, 71.0), (71.0, 71.0), (71.0, 95.0), (29.0, 95.0), (29.0, 71.0), (5.0, 71.0), (5.0, 29.0), (29.0, 29.0)], &[12.0]), 50.0, 49.0, 14.0),
        // Step, bridge, clover, capsule.
        form(round(&[(5.0, 93.0), (5.0, 8.0), (37.0, 8.0), (37.0, 36.0), (66.0, 36.0), (66.0, 64.0), (95.0, 64.0), (95.0, 93.0)], &[14.0, 14.0, 11.0, 8.0, 11.0, 8.0, 11.0, 13.0]), 33.0, 57.0, 13.0),
        form(round(&[(7.0, 93.0), (7.0, 9.0), (93.0, 9.0), (93.0, 93.0), (66.0, 93.0), (66.0, 69.0), (34.0, 69.0), (34.0, 93.0)], &[11.0, 38.0, 38.0, 11.0, 11.0, 13.0, 13.0, 11.0]), 50.0, 42.0, 15.0),
        form([ball(31.0, 31.0, 26.0), ball(69.0, 31.0, 26.0), ball(31.0, 69.0, 26.0), ball(69.0, 69.0, 26.0), "M31 31H69V69H31Z".into()].concat(), 50.0, 50.0, 15.0),
        form(round(&[(2.0, 23.0), (98.0, 23.0), (98.0, 77.0), (2.0, 77.0)], &[27.0]), 50.0, 50.0, 17.0),
        // Wheel, leaf, crown, spool.
        form(round(&turned(32, |i| (if i % 4 < 2 { 49.0 } else { 38.0 }, 45.0 * (i / 4) as f32 + [-10.0, 10.0, 17.0, 28.0][i % 4])), &[6.0]), 50.0, 50.0, 14.0),
        form(round(&[(8.0, 8.0), (92.0, 8.0), (92.0, 92.0), (8.0, 92.0)], &[46.0, 8.0]), 50.0, 50.0, 15.0),
        form(round(&[(6.0, 92.0), (6.0, 15.0), (29.0, 41.0), (50.0, 9.0), (71.0, 41.0), (94.0, 15.0), (94.0, 92.0)], &[18.0, 11.0, 9.0, 11.0, 9.0, 11.0, 18.0]), 46.0, 62.0, 14.0),
        form(round(&[(8.0, 6.0), (92.0, 6.0), (92.0, 33.0), (76.0, 50.0), (92.0, 67.0), (92.0, 94.0), (8.0, 94.0), (8.0, 67.0), (24.0, 50.0), (8.0, 33.0)], &[14.0, 14.0, 12.0, 12.0, 12.0]), 50.0, 50.0, 13.0),
    ]
});
const HUES: usize = 10;

/// Its body and its colour, the one of an agent of that tone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Guise { form: u8, hue: u8 }

fn print(id: &str) -> u32 { id.bytes().fold(0x811c_9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) }
/// The ones of a task, in the order they were called, so that who comes later never changes who was there.
pub fn share<'a>(ids: impl Iterator<Item = &'a str>) -> Vec<Guise> {
    let (mut forms, mut hues) = (0u32, 0u32);
    let take = |taken: &mut u32, n: usize, from: u32| {
        if taken.count_ones() as usize >= n { *taken = 0; }
        let mut k = from as usize % n;
        while *taken >> k & 1 == 1 { k = (k + 1) % n; }
        *taken |= 1 << k;
        k as u8
    };
    ids.map(|id| { let h = print(id); Guise { form: take(&mut forms, FORMS.len(), h >> 4), hue: take(&mut hues, HUES, h >> 17) } }).collect()
}

/// How it looks at things: reading, half closed, content and downcast. The state is always said in words too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Eyes { Reads, Waits, Glad, Low, Rests }
impl Eyes {
    pub fn of(state: Work, stuck: bool) -> Eyes {
        match state { Work::Working if stuck => Eyes::Waits, Work::Working => Eyes::Reads, Work::Done => Eyes::Glad, Work::Failed => Eyes::Low, Work::Stopped => Eyes::Rests }
    }
    fn draw(self, x: f32, y: f32, side: f32) -> String {
        match self {
            Eyes::Reads => format!(r#"<rect x="{}" y="{}" width="13" height="21" rx="6.5"/>"#, x - 6.5, y - 10.5),
            Eyes::Waits | Eyes::Rests => format!(r#"<path d="M{} {t}H{}A8 9 0 0 1 {} {t}Z"/>"#, x - 8.0, x + 8.0, x - 8.0, t = y - 1.0),
            Eyes::Glad => format!(r#"<path class="l" d="M{} {b}Q{x} {} {} {b}"/>"#, x - 7.5, y - 10.0, x + 7.5, b = y + 4.0),
            Eyes::Low => { let (a, b) = if side < 0.0 { (4.0, -3.0) } else { (-3.0, 4.0) }; format!(r#"<path class="l" d="M{} {}L{} {}"/>"#, x - 6.5, y + a, x + 6.5, y + b) }
        }
    }
}

/// With less colour, for who could not or was stopped.
fn faded(hex: u32, keep: f32) -> u32 {
    let c = [16, 8, 0].map(|s| (hex >> s & 255) as f32);
    let grey = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    c.iter().fold(0, |all, v| all << 8 | (grey + (v - grey) * keep).round().clamp(0.0, 255.0) as u32)
}
/// The skin of an agent over an outline. The gradients count from the box of the body, not of the picture.
pub(super) fn skin(line: &str, colors: [u32; 7]) -> String {
    let c = colors.map(|c| format!("#{c:06x}"));
    format!(r##"<defs><linearGradient id="a" x1=".35" y1="0" x2=".6" y2="1"><stop stop-color="{}"/><stop offset=".2" stop-color="{}"/><stop offset=".55" stop-color="{}"/><stop offset=".82" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient><radialGradient id="b" cx=".95" cy=".12" r=".62"><stop stop-color="{cool}" stop-opacity=".75"/><stop offset="1" stop-color="{cool}" stop-opacity="0"/></radialGradient><radialGradient id="c" cx=".62" cy=".9" r=".5"><stop stop-color="{warm}" stop-opacity=".8"/><stop offset="1" stop-color="{warm}" stop-opacity="0"/></radialGradient></defs><path d="{line}" fill="url(#a)"/><path d="{line}" fill="url(#b)"/><path d="{line}" fill="url(#c)"/>"##,
        c[0], c[1], c[2], c[3], c[4], cool = c[5], warm = c[6])
}
/// The body and the eyes, each a drawing of its own over the same box.
fn drawings(g: Guise, eyes: Eyes, small: bool) -> [String; 2] {
    let f = &FORMS[g.form as usize % FORMS.len()];
    let dull = matches!(eyes, Eyes::Low | Eyes::Rests);
    let c = avatar::colors(g.hue as usize).map(|c| if dull { faded(c, 0.45) } else { c });
    let lean = if eyes == Eyes::Low { r#" transform="translate(0 3) rotate(-7 50 90)""# } else { "" };
    let sheet = |inside: String| format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{o} {o} {s} {s}">{inside}</svg>"#, o = -ROOM, s = BOX + 2.0 * ROOM);
    let body = sheet(format!("<g{lean}>{}</g>", skin(&f.line, c)));
    let (grown, apart) = if small { (1.22, 1.06) } else { (1.0, 1.0) };
    let ink = if avatar::pale(g.hue as usize) { "#14251c" } else { "#ffffff" };
    let both: String = [-1.0, 1.0].map(|side| eyes.draw(f.x + side * f.half * apart / grown, f.y, side)).concat();
    let both = sheet(format!(r#"<style>.l{{fill:none;stroke:{ink};stroke-width:6;stroke-linecap:round}}</style><g{lean}><g fill="{ink}" transform="translate({x} {y}) scale({grown}) translate(-{x} -{y})">{both}</g></g>"#, x = f.x, y = f.y));
    [body, both]
}
pub(super) fn picture(svg: &str, side: u32) -> Option<Arc<RenderImage>> {
    let mut bytes = pixels(svg, side)?;
    crate::face::straight(&mut bytes);
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(side, side, bytes)?)])))
}
/// BGRA, multiplied by its alpha.
pub(super) fn pixels(svg: &str, side: u32) -> Option<Vec<u8>> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let mut pixels = tiny_skia::Pixmap::new(side, side)?;
    let k = side as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pixels.as_mut());
    let mut bytes = pixels.take();
    for p in bytes.chunks_exact_mut(4) { p.swap(0, 2); }
    Some(bytes)
}

type Key = (Guise, Eyes, u32, bool);
type Pair = [Arc<RenderImage>; 2];
thread_local!(static MADE: RefCell<HashMap<Key, Pair>> = RefCell::default());
/// More than any window shows at once. Past them, the ones there were are drawn again if they are needed.
const KEPT: usize = 160;
fn pair(key: Key, cx: &mut App) -> Option<Pair> {
    if let Some(p) = MADE.with_borrow(|m| m.get(&key).cloned()) { return Some(p); }
    let [body, eyes] = drawings(key.0, key.1, key.3);
    let made = [picture(&body, key.2)?, picture(&eyes, key.2)?];
    let old = MADE.with_borrow_mut(|m| { let old = if m.len() >= KEPT { std::mem::take(m) } else { HashMap::new() }; m.insert(key, made.clone()); old });
    for image in old.into_values().flatten() { cx.drop_image(image, None); }
    Some(made)
}

fn ease(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Where the eyes are in a turn of reading: along a line, back to the next one and along it. In parts of the box.
fn reading(t: f32, right: f32) -> (f32, f32) {
    const STOPS: [(f32, f32, f32); 8] = [(0.0, 0.0, 0.0), (0.08, 0.0, 0.0), (0.42, 1.0, 0.0), (0.5, 1.0, 0.0), (0.58, 0.0, 3.0), (0.66, 0.0, 3.0), (0.92, 1.0, 2.0), (1.0, 1.0, 2.0)];
    let n = STOPS.iter().rposition(|s| s.0 <= t).unwrap_or(0).min(STOPS.len() - 2);
    let (a, b) = (STOPS[n], STOPS[n + 1]);
    // The end of a turn is the beginning of the next.
    let (b, till) = if n == STOPS.len() - 2 { ((1.0, 0.0, 0.0), 0.96) } else { (b, a.0) };
    let k = ease((t - till) / (b.0 - till).max(0.001));
    let x = |v: f32| -5.0 + (right + 5.0) * v;
    (x(a.1) + (x(b.1) - x(a.1)) * k, a.2 + (b.2 - a.2) * k)
}
fn paint(pair: &Pair, b: Bounds<Pixels>, moves: bool, small: bool, window: &mut Window) {
    let side = f32::from(b.size.width);
    let unit = side / BOX;
    let out = ROOM * unit;
    let (up, wide, tall) = if moves { let k = 0.5 - 0.5 * (beat::turn(2.6) * 2.0 * PI).cos(); (1.5 * k, 1.0 + 0.025 * k, 1.0 - 0.035 * k) } else { (0.0, 1.0, 1.0) };
    // It breathes on its feet: nine tenths of its height stay above them.
    let place = |dx: f32, dy: f32| {
        let (x, y) = (f32::from(b.origin.x), f32::from(b.origin.y));
        let at = |v: f32, about: f32, k: f32| about + (v - about) * k;
        let (l, t) = (at(-out, side * 0.5, wide), at(-out, side * 0.9, tall));
        Bounds::new(point(px(x + l + dx * unit), px(y + t + (up + dy) * unit)), size(px((side + 2.0 * out) * wide), px((side + 2.0 * out) * tall)))
    };
    let _ = window.paint_image(place(0.0, 0.0), place(0.0, 0.0), Corners::default(), pair[0].clone(), 0, false);
    let (dx, dy) = if moves { reading(beat::turn(3.4), if small { -1.0 } else { 5.0 }) } else { (0.0, 0.0) };
    let _ = window.paint_image(place(dx, dy), place(dx, dy), Corners::default(), pair[1].clone(), 0, false);
}

/// The face of a subagent at `side` points. With its engine it carries the mark of its model at the corner, over `ground`.
pub fn face(g: Guise, eyes: Eyes, side: f32, engine: Option<&Engine>, ground: Hsla, cx: &App) -> AnyElement {
    let (small, moves) = (side < SMALL, eyes == Eyes::Reads && !cx.reduce_motion());
    let badge = engine.map(|e| {
        let c = if small { side * 0.36 + 1.0 } else { side * 0.27 };
        div().absolute().right(px(-c * 0.42)).bottom(px(-c * 0.3)).size(px(c * 1.42)).rounded_full().bg(ground).flex().items_center().justify_center().child(brand::maker(Some(e.client), &e.model, c))
    });
    div().relative().size(px(side)).flex_none().child(canvas(|_, _, _| {}, move |b, _, window, cx| {
        let wide = ((side * (1.0 + 2.0 * ROOM / BOX)) * window.scale_factor()).round().max(1.0) as u32;
        let Some(pair) = pair((g, eyes, wide, small), cx) else { return };
        if !moves { return paint(&pair, b, false, small, window); }
        spark::paint(b, window, cx, move |b, window, cx| { paint(&pair, b, true, small, window); beat::pace(24, window, cx); });
    }).size_full()).children(badge).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{BOX, Eyes, FORMS, Guise, HUES, drawings, picture, reading, share};
    use std::collections::HashSet;
    #[test]
    fn nobody_repeats_while_some_are_free_and_who_was_there_does_not_change() {
        let ids: Vec<String> = (0..14).map(|n| format!("tarea-{n}")).collect();
        let all = share(ids.iter().map(String::as_str));
        assert_eq!(all[..12].iter().map(|g| g.form).collect::<HashSet<_>>().len(), 12);
        assert_eq!(all[..HUES].iter().map(|g| g.hue).collect::<HashSet<_>>().len(), HUES);
        assert_eq!(share(ids[..5].iter().map(String::as_str)), all[..5]);
    }
    #[test]
    fn every_body_is_drawn_whole_with_its_eyes_inside() {
        const SIDE: usize = 116;
        for form in 0..FORMS.len() as u8 { for eyes in [Eyes::Reads, Eyes::Waits, Eyes::Glad, Eyes::Low, Eyes::Rests] { for small in [false, true] {
            let [body, look] = drawings(Guise { form, hue: 0 }, eyes, small).map(|d| picture(&d, SIDE as u32).expect("a drawing"));
            let ink = |p: &gpui::RenderImage| p.as_bytes(0).unwrap().chunks_exact(4).map(|p| p[3]).collect::<Vec<_>>();
            let (body, look) = (ink(&body), ink(&look));
            // Nothing is cut by the edge of the picture, and the eyes are always over the body.
            for n in 0..SIDE { for at in [n, n * SIDE, n * SIDE + SIDE - 1, SIDE * (SIDE - 1) + n] { assert!(body[at] < 8, "{form} {eyes:?}"); } }
            assert!(look.iter().filter(|a| **a > 128).count() > 60, "{form} {eyes:?}");
            assert!(look.iter().zip(&body).all(|(l, b)| *l < 128 || *b > 200), "{form} {eyes:?} {small}");
        } } }
    }
    #[test]
    fn it_reads_without_jumps() {
        for right in [-1.0, 5.0] {
            let mut last = reading(0.0, right);
            for n in 1..=400 { let now = reading(n as f32 / 400.0, right); assert!((now.0 - last.0).abs() < 1.0 && (now.1 - last.1).abs() < 0.4, "{n}: {last:?} {now:?}"); last = now; }
            assert!((last.0 + 5.0).abs() < 0.01 && last.1.abs() < 0.01);
            assert!(last.0.abs() < BOX);
        }
    }
}
