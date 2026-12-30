//! What the notch is drawn with: its black body and outline, ink on it in any theme, covers, the wave of what sounds and a line
//! of words that fits. Adapted from monoBOT's `notch/mod.rs`, `controls.rs` and `media.rs` (MIT).
use super::rules::Contour;
use crate::{feel, look::icon, tunes::art};
use bruh_system::music::Pair;
use gpui::{prelude::*, *};
use std::{sync::{Arc, OnceLock}, time::Instant};

/// Seconds since the notch first drew, for what goes round by itself.
pub fn clock() -> f32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f32()
}

/// Ink on the notch's black, whatever the look of the window.
pub fn ink(alpha: f32) -> Hsla { white().opacity(alpha) }
pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
/// The colour of the cover for what is on, light enough to read on black.
pub fn lit(tones: Pair) -> Hsla { art::color(tones.gradient()[1], 1.0) }

/// The notch's outline: a short flare out to the top edge and round corners below, or a box round all around for the pill.
fn outline(bounds: Bounds<Pixels>, contour: Contour) -> Vec<Point<Pixels>> {
    let (x0, y0) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let Contour { radius, shoulder, floating } = contour;
    let steps = radius.max(shoulder).ceil().clamp(8.0, 32.0) as usize;
    let mut points = Vec::with_capacity(4 * (steps + 1));
    let mut arc = |cx: f32, cy: f32, r: f32, from: f32, to: f32| {
        for step in 0..=steps {
            let angle = (from + (to - from) * step as f32 / steps as f32).to_radians();
            points.push(point(px(x0 + cx + r * angle.cos()), px(y0 + cy + r * angle.sin())));
        }
    };
    let r = radius.min(h / 2.0).min(w / 2.0);
    if floating {
        arc(r, r, r, 180.0, 270.0);
        arc(w - r, r, r, 270.0, 360.0);
        arc(w - r, h - r, r, 0.0, 90.0);
        arc(r, h - r, r, 90.0, 180.0);
    } else {
        let s = shoulder;
        arc(0.0, s, s, 270.0, 360.0);
        arc(s + r, h - r, r, 180.0, 90.0);
        arc(w - s - r, h - r, r, 90.0, 0.0);
        arc(w, s, s, 180.0, 270.0);
    }
    points
}
/// The attached notch must be as black as the hardware, including under the camera.
/// Only the detached pill needs a hairline against dark desktops.
pub fn body(bounds: Bounds<Pixels>, contour: Contour, eyes: bool, window: &mut Window) {
    let points = outline(bounds, contour);
    let mut fill = PathBuilder::fill();
    fill.add_polygon(&points, true);
    if let Ok(path) = fill.build() { window.paint_path(path, black()); }
    if !contour.floating { return; }
    if eyes { paint_eyes(bounds, window); }
    let hair = px(1.0 / window.scale_factor());
    if bounds.size.height <= hair { return; }
    let inner = outline(bounds.dilate(-hair / 2.0), contour);
    let mut stroke = PathBuilder::stroke(hair);
    stroke.add_polygon(&inner, true);
    if let Ok(path) = stroke.build() { window.paint_path(path, ink(0.12)); }
}
/// Two upright bars in the middle of the island: still, so a resting notch asks for no frames.
fn paint_eyes(bounds: Bounds<Pixels>, window: &mut Window) {
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let tall = (h * 0.44).clamp(5.0, 11.0);
    let wide = (tall * 0.6).max(3.0);
    let middle = f32::from(bounds.origin.x) + w / 2.0;
    let level = f32::from(bounds.origin.y) + h / 2.0;
    for side in [-1.0f32, 1.0] {
        let x = middle + side * tall * 2.2 / 2.0;
        window.paint_quad(fill(Bounds::new(point(px(x - wide / 2.0), px(level - tall / 2.0)), size(px(wide), px(tall))), ink(0.9)).corner_radii(px(1.5)));
    }
}

/// Spotify's own mark, a globe for a browser, a note for anything else, on the corner of a large cover.
#[derive(Clone, Copy, PartialEq)]
pub enum Source { Spotify, Browser, Other }
impl Source {
    pub fn of(app: &str) -> Source {
        let app = app.to_lowercase();
        if app.contains("spotify") { Source::Spotify } else if ["chrome", "safari", "arc", "brave", "edge", "firefox", "youtube", "navegador"].iter().any(|b| app.contains(b)) { Source::Browser } else { Source::Other }
    }
}
/// A cover of `side`: the picture, or a note while there is none, with the app's mark in its corner.
pub fn cover(image: Option<&Arc<Image>>, source: Source, side: f32) -> AnyElement {
    let round = px(side * 0.19);
    let size = (side * 0.18).clamp(12.0, 20.0);
    let inset = (side * 0.036).clamp(2.0, 4.0);
    div().relative().size(px(side)).flex_none().overflow_hidden().rounded(round).bg(ink(0.1))
        .child(match image {
            Some(image) => img(ImageSource::Image(image.clone())).size(px(side)).rounded(round).object_fit(ObjectFit::Cover).into_any_element(),
            None => div().size_full().flex().items_center().justify_center().child(icon("music").size(px(side * 0.36)).text_color(ink(0.45))).into_any_element(),
        })
        .child(div().absolute().right(px(inset)).bottom(px(inset)).child(source_mark(source, size)))
        .into_any_element()
}
/// The cover in a closed wing, too small for the mark of its app.
pub fn thumb(image: Option<&Arc<Image>>, side: f32) -> Div {
    let seat = div().size(px(side)).flex_none().overflow_hidden().rounded(px(side * 0.25)).bg(ink(0.14));
    match image {
        Some(image) => seat.child(img(ImageSource::Image(image.clone())).size(px(side)).rounded(px(side * 0.25)).object_fit(ObjectFit::Cover)),
        None => seat.flex().items_center().justify_center().child(icon("music").size(px(side * 0.6)).text_color(ink(0.8))),
    }
}
fn source_mark(source: Source, side: f32) -> AnyElement {
    if source != Source::Spotify {
        return div().size(px(side)).flex().items_center().justify_center().rounded(px(2.0)).bg(black().opacity(0.7))
            .child(icon(if source == Source::Browser { "globe" } else { "music" }).size(px(side * 0.55)).text_color(ink(0.95))).into_any_element();
    }
    canvas(|_, _, _| (), move |bounds, _, window, _| {
        let center = bounds.center();
        let r = bounds.size.width / 2.0;
        window.paint_quad(fill(bounds, rgb(0x1db954)).corner_radii(r));
        // Three arcs, widest on top, as Spotify draws them.
        for (dy, half, width) in [(-0.26, 0.58, 0.12), (0.02, 0.48, 0.1), (0.27, 0.38, 0.08)] {
            let mut arc = PathBuilder::stroke(r * width * 2.0);
            let points: Vec<_> = (0..=8).map(|step| { let t = -1.0 + 2.0 * step as f32 / 8.0; point(center.x + r * half * t, center.y + r * dy - r * 0.14 * (1.0 - t * t) + r * 0.07) }).collect();
            arc.add_polygon(&points, false);
            if let Ok(path) = arc.build() { window.paint_path(path, black()); }
        }
    }).size(px(side)).into_any_element()
}

pub const BARS: usize = 7;
const BAR: f32 = 2.0;
const GAP: f32 = 1.5;
/// What sounds, as thin bars in the colours of the cover, each growing both ways from the middle: the newest on the right. While he
/// is not listening they sway by themselves; paused, or for who asked for less motion, they rest as a row of dots.
pub fn equalizer(heard: [f32; BARS], playing: bool, tones: Pair) -> impl IntoElement {
    let [low, high, _] = tones.gradient().map(|t| art::color(t, 1.0));
    canvas(|_, _, _| (), move |bounds, _, window, cx| {
        let moving = playing && !cx.reduce_motion();
        let silent = heard.iter().all(|v| *v <= 0.001);
        let t = clock();
        for (index, heard) in heard.into_iter().enumerate() {
            let place = index as f32;
            let level = if !moving { 0.0 } else if silent {
                let (speed, phase) = (6.2 + (place * 1.7) % 3.1, place * 1.3);
                // The middle ones are the tallest, so that the wave has a shape.
                let hill = 1.0 - 0.45 * ((place - 3.0) / 3.0).abs();
                hill * (0.25 + 0.75 * ((t * speed + phase).sin() * 0.5 + 0.5) * ((t * speed * 0.37 + phase * 2.0).sin() * 0.35 + 0.65))
            } else { heard.clamp(0.0, 1.0) };
            let height = (bounds.size.height * level).max(px(BAR));
            let x = bounds.left() + px(place * (BAR + GAP));
            window.paint_quad(fill(Bounds::new(point(x, bounds.center().y - height / 2.0), size(px(BAR), height)), feel::tint(low, high, place / (BARS - 1) as f32).opacity(if playing { 1.0 } else { 0.55 })).corner_radii(px(BAR / 2.0)));
        }
    }).w(px(BARS as f32 * BAR + (BARS - 1) as f32 * GAP)).h(px(16.0)).flex_none()
}

/// One line that fits, on its side, or glides left to show the rest: it waits a moment at its start, slides through and comes
/// round again, with both ends thinning away. The notch's clock redraws it.
pub fn glide(text: impl Into<SharedString>, size: f32, weight: FontWeight, color: Hsla, side: TextAlign) -> impl IntoElement {
    const SPEED: f32 = 28.0;
    const PAUSE: f32 = 1.6;
    const GAP: f32 = 36.0;
    let text: SharedString = text.into();
    let line = (size * 1.35).round();
    div().w_full().h(px(line)).child(canvas(|_, _, _| (), move |bounds, _, window, cx| {
        let mut font = window.text_style().font();
        font.weight = weight;
        let run = TextRun { len: text.len(), font, color, background_color: None, underline: None, strikethrough: None };
        let shaped = window.text_system().shape_line(text.clone(), px(size), &[run.clone()], None);
        let spare = bounds.size.width - shaped.width;
        if spare >= px(0.0) {
            let x = match side { TextAlign::Left => px(0.0), TextAlign::Center => spare / 2.0, TextAlign::Right => spare };
            let _ = shaped.paint(bounds.origin + point(x, px(0.0)), px(line), TextAlign::Left, None, window, cx);
            return;
        }
        let lap = f32::from(shaped.width) + GAP;
        let offset = if cx.reduce_motion() { 0.0 } else { (((clock() % (PAUSE + lap / SPEED)) - PAUSE) * SPEED).max(0.0) };
        thin(bounds, offset.min(12.0), 12.0, window, cx, |much, window, cx| {
            let run = TextRun { color: color.opacity(much), ..run.clone() };
            let shaped = window.text_system().shape_line(text.clone(), px(size), &[run], None);
            for start in [0.0, lap] { let _ = shaped.paint(point(bounds.left() + px(start - offset), bounds.top()), px(line), TextAlign::Left, None, window, cx); }
        });
    }).size_full())
}
/// A line that does not fit, thinning at its ends: `left` points at its start and `right` at its end. It is the letters that go,
/// slice by slice, with nothing painted over them: behind there may be the colours of the song, and a shade would be a box on them.
/// `draw` paints the whole line as faint as it is told.
pub fn thin(bounds: Bounds<Pixels>, left: f32, right: f32, window: &mut Window, cx: &mut App, mut draw: impl FnMut(f32, &mut Window, &mut App)) {
    const STEPS: usize = 6;
    let wide = f32::from(bounds.size.width);
    let step = |i: usize| (i as f32 + 0.5) / STEPS as f32;
    let mut parts = vec![(left, wide - right, 1.0)];
    if left > 0.0 { parts.extend((0..STEPS).map(|i| (left * i as f32 / STEPS as f32, left * (i + 1) as f32 / STEPS as f32, step(i)))); }
    if right > 0.0 { parts.extend((0..STEPS).map(|i| (wide - right * (i + 1) as f32 / STEPS as f32, wide - right * i as f32 / STEPS as f32, step(i)))); }
    for (from, to, much) in parts {
        if to <= from { continue; }
        let mask = ContentMask { bounds: Bounds::new(point(bounds.left() + px(from), bounds.top()), size(px(to - from), bounds.size.height)) };
        window.with_content_mask(Some(mask), |window| draw(much, window, cx));
    }
}
