//! The lyric line of the closed notch, beside the wave: it rises in from below with a short blur while the line before leaves, and fills with ink as
//! it is sung, like a karaoke. Adapted from monoBOT's `lyric_flow` (MIT).
use super::{feed::Tune, island::Notch, paint::*};
use gpui::*;

/// How long a new line takes to come in, and how early it starts so that it rests on the beat it is sung.
const COMING: f32 = 0.32;
const LEAD: f64 = 0.3;
/// The soft edge of the fill, in points, and the slices it fades over.
const EDGE: f32 = 10.0;
const SLICES: usize = 5;
const SIZE: f32 = 11.5;

/// The line before, the one at the playhead, how long ago the song reached it and how much of it has been sung.
fn moment(tune: &Tune, at: f64) -> Option<(Option<String>, String, f32, f32)> {
    let lines = &tune.lines;
    if lines.is_empty() { return None; }
    let place = lines.partition_point(|cue| cue.time <= at + LEAD);
    let Some(index) = place.checked_sub(1) else { return Some((None, "♪".into(), 1.0, 0.0)) };
    let text = |i: usize| { let t = lines[i].text.trim(); if t.is_empty() { "♪".to_owned() } else { t.to_owned() } };
    let line = &lines[index];
    let letters = line.text.chars().filter(|c| !c.is_whitespace()).count() as f64;
    // Lines are timed, not words: it fills evenly until the next one starts, or for as long as its words would take.
    let spoken = (0.6 + letters * 0.11).clamp(1.2, 9.0);
    let length = lines.get(index + 1).map_or(spoken, |next| (next.time - line.time).min(spoken));
    let sung = if letters == 0.0 || length <= 0.0 { 0.0 } else { ((at - line.time) / length).clamp(0.0, 1.0) };
    Some((index.checked_sub(1).map(text), text(index), (at + LEAD - line.time).max(0.0) as f32, sung as f32))
}

/// None where the lyrics are off, not timed or not in yet.
pub fn lyric_flow(notch: &Notch, tune: &Tune) -> Option<AnyElement> {
    if !notch.lyrics { return None; }
    let (previous, current, since, sung) = moment(tune, tune.song.time() + tune.offset)?;
    let line_height = (SIZE * 1.35).round();
    Some(div().flex_1().min_w_0().h(px(22.0)).child(canvas(|_, _, _| (), move |bounds, _, window, cx| {
        let still = cx.reduce_motion();
        let t = if still { 1.0 } else { (since / COMING).clamp(0.0, 1.0) };
        let eased = 1.0 - (1.0 - t).powi(3);
        let rise = f32::from(bounds.size.height) * 0.75;
        let top = bounds.top() + (bounds.size.height - px(line_height)) / 2.0;
        let fills = !still && current != "♪";
        // A new line rises at the screen's pace; the fill then runs on with the notch's clock.
        if t < 1.0 { window.request_animation_frame(); }
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let shape = |text: &str, color: Hsla, window: &mut Window| {
                let mut font = window.text_style().font();
                font.weight = FontWeight::SEMIBOLD;
                let run = TextRun { len: text.len(), font, color, background_color: None, underline: None, strikethrough: None };
                window.text_system().shape_line(text.to_owned().into(), px(SIZE), &[run], None)
            };
            let paint = |line: &ShapedLine, origin: Point<Pixels>, window: &mut Window, cx: &mut App| { let _ = line.paint(origin, px(line_height), TextAlign::Left, None, window, cx); };
            // One that fits keeps to the wave; a longer one starts at its start.
            let side = |line: &ShapedLine| bounds.left() + (bounds.size.width - line.width).max(px(0.0));
            if let Some(previous) = previous.as_deref().filter(|_| t < 1.0) {
                let line = shape(previous, ink((if fills { 1.0 } else { 0.92 }) * (1.0 - eased)), window);
                paint(&line, point(side(&line), top - px(rise * eased)), window, cx);
            }
            // The blur: copies trailing the line as it moves, gone once it rests.
            let speed = 1.0 - eased;
            if speed > 0.02 {
                for trail in 1..=3 {
                    let line = shape(&current, ink(0.92 * eased * 0.28 / trail as f32), window);
                    paint(&line, point(side(&line), top + px(rise * speed + trail as f32 * 3.0 * speed)), window, cx);
                }
            }
            // What is still to sing waits dimmer than what was sung.
            let dim = 0.92 * eased * if fills { 0.66 } else { 1.0 };
            let line = shape(&current, ink(dim), window);
            let width = f32::from(line.width);
            let over = width - f32::from(bounds.size.width);
            let front = (width + EDGE) * sung;
            // Too long: it moves to keep the edge of the fill in view.
            let offset = if over <= 0.0 || still { 0.0 } else if fills { (front - f32::from(bounds.size.width) * 0.55).clamp(0.0, over) } else { ((since - COMING - 0.6).max(0.0) * 28.0).min(over) };
            let origin = point(side(&line) - px(offset), top + px(rise * (1.0 - eased)));
            let (starts, ends) = if over > 0.0 { (offset.min(12.0), (over - offset).clamp(0.0, 12.0)) } else { (0.0, 0.0) };
            let slice = EDGE / SLICES as f32;
            let parts = std::iter::once((0.0, (front - EDGE).max(0.0), 1.0)).chain((0..SLICES).map(|i| { let from = front - EDGE + i as f32 * slice; (from.max(0.0), (from + slice).max(0.0), 1.0 - (i as f32 + 0.5) / SLICES as f32) }));
            let parts: Vec<(f32, f32, f32)> = parts.filter(|(from, to, _)| fills && front > 0.0 && to > from).collect();
            thin(bounds, starts, ends, window, cx, |much, window, cx| {
                paint(&shape(&current, ink(dim * much), window), origin, window, cx);
                for &(from, to, fade) in &parts {
                    let mask = ContentMask { bounds: Bounds::new(point(origin.x + px(from), bounds.top()), size(px(to - from), bounds.size.height)) };
                    let line = shape(&current, ink(eased * fade * much), window);
                    window.with_content_mask(Some(mask), |window| paint(&line, origin, window, cx));
                }
            });
        });
    }).size_full()).into_any_element())
}
