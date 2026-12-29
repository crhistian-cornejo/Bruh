//! The lyrics, large in the player and line by line in the panel.
use super::{now::Now, stage::again};
use crate::{feel::{self, Moving}};
use bruh_system::music::Cue;
use gpui::{prelude::*, *};

struct Line { time: f64, text: SharedString, sung: bool, other: bool, y: Moving, size: Moving, alpha: Moving, height: f32, gone: bool }
#[derive(Default)]
struct Column { lines: Vec<Line>, placed: bool }

/// What goes on screen: the line before, the sung one and those that come.
fn shown(verses: &[Cue], time: f64, most: usize) -> (Vec<Cue>, Option<usize>) {
    let (mut lines, now) = Cue::window(verses, time, if most == 1 { 0 } else { 1 }, 3);
    lines.truncate(most.max(now.unwrap_or(0) + 1));
    (lines, now)
}

/// Shapes a line into at most two rows, making it a little smaller when it does not fit.
fn shape(text: &SharedString, size: f32, bold: bool, ink: Hsla, wide: f32, window: &mut Window) -> Option<(WrappedLine, f32)> {
    let mut font = window.text_style().font();
    font.weight = if bold { FontWeight::BOLD } else { FontWeight::SEMIBOLD };
    let run = TextRun { len: text.len(), font, color: ink, background_color: None, underline: None, strikethrough: None };
    for scale in [1.0, 0.92, 0.84, 0.75] {
        let at = size * scale;
        let mut rows = window.text_system().shape_text(text.clone(), px(at), std::slice::from_ref(&run), Some(px(wide)), None).ok()?;
        let line = rows.drain(..).next()?;
        if line.wrap_boundaries().len() <= 1 || scale == 0.75 { return Some((line, at)) }
    }
    None
}
fn row_height(size: f32) -> f32 { (size * 1.22).round() }

/// The line that is sung, large, for the player and the widgets.
pub fn sung(id: &'static str, now: &Now, size: f32, most: usize, window: &mut Window, cx: &mut App) -> AnyElement {
    let ink = now.ink;
    let time = now.lyric_time().unwrap_or(-1.0);
    let (lines, current) = shown(now.verses(), time, most);
    let other: Option<SharedString> = now.translated(time).map(|s| SharedString::from(s.to_owned()));
    if now.playing() { again(SharedString::from(format!("{id}-time")), 200, window, cx); }
    let state = window.use_keyed_state(id, cx, |_, _| Column::default());
    canvas(|_, _, _| {}, move |b, _, window, cx| {
        let still = cx.reduce_motion();
        let wide = f32::from(b.size.width);
        let spring = feel::spring(0.4, 0.12);
        let gap = size * 0.42;
        // Where each line wants to be, the block centred.
        let mut wants = vec![];
        for (i, cue) in lines.iter().enumerate() {
            let sung = Some(i) == current;
            let text = SharedString::from(cue.text.clone());
            let size = if sung { size } else { size * 0.78 };
            let height = shape(&text, size, sung, ink, wide, window).map_or(row_height(size), |(l, at)| row_height(at) * (l.wrap_boundaries().len() + 1) as f32);
            let extra = if sung && other.is_some() { row_height(now_small(size)) + gap } else { 0.0 };
            wants.push((cue.time, text, sung, size, height, extra));
        }
        let all: f32 = wants.iter().map(|w| w.4 + w.5).sum::<f32>() + gap * wants.len().saturating_sub(1) as f32;
        let mut y = ((f32::from(b.size.height) - all) / 2.0).max(0.0);
        let (drawn, moving) = state.update(cx, |s, _| {
            let first = !s.placed || still;
            for line in &mut s.lines { line.gone = true; }
            for (time, text, sung, size, height, extra) in &wants {
                let alpha = if *sung { 1.0 } else { 0.42 };
                let at = match s.lines.iter().position(|l| l.time.to_bits() == time.to_bits()) {
                    Some(i) => i,
                    None => {
                        // A new one comes from below.
                        s.lines.push(Line { time: *time, text: text.clone(), sung: *sung, other: false, y: Moving::new(y + if first { 0.0 } else { *height }), size: Moving::new(*size), alpha: Moving::new(if first { alpha } else { 0.0 }), height: *height, gone: false });
                        s.lines.len() - 1
                    }
                };
                let line = &mut s.lines[at];
                (line.gone, line.sung, line.other, line.height, line.text) = (false, *sung, *extra > 0.0, *height, text.clone());
                if first { line.y.jump(y); line.size.jump(*size); line.alpha.jump(alpha) } else { line.y.to(y, spring); line.size.to(*size, spring); line.alpha.to(alpha, spring) }
                y += height + extra + gap;
            }
            // Those that leave go out by the top.
            for line in s.lines.iter_mut().filter(|l| l.gone) {
                if still { line.alpha.jump(0.0) } else { if line.alpha.goal() != 0.0 { let up = line.y.goal() - line.height; line.y.to(up, spring); } line.alpha.to(0.0, spring) }
            }
            s.lines.retain(|l| !l.gone || l.alpha.value() > 0.01);
            s.placed = true;
            let drawn: Vec<_> = s.lines.iter().map(|l| (l.text.clone(), l.sung, l.other && !l.gone, l.y.value(), l.size.value(), l.alpha.value(), l.height)).collect();
            let moving = s.lines.iter().any(|l| l.y.moving() || l.alpha.moving() || l.size.moving());
            (drawn, moving)
        });
        window.with_content_mask(Some(ContentMask { bounds: Bounds::new(point(b.origin.x, b.origin.y - px(4.0)), gpui::size(b.size.width, b.size.height + px(8.0))), ..Default::default() }), |window| {
            for (text, sung, has_other, y, size, alpha, height) in drawn {
                if alpha <= 0.01 { continue }
                let Some((line, at)) = shape(&text, size, sung, ink.opacity(alpha.clamp(0.0, 1.0)), wide, window) else { continue };
                let top = point(b.origin.x, b.origin.y + px(y));
                let _ = line.paint(top, px(row_height(at)), TextAlign::Center, Some(Bounds::new(top, gpui::size(b.size.width, px(height)))), window, cx);
                if has_other && let Some(other) = &other {
                    let small = now_small(size);
                    let mut font = window.text_style().font();
                    font.weight = FontWeight::NORMAL;
                    let run = TextRun { len: other.len(), font, color: ink.opacity(0.7 * alpha), background_color: None, underline: None, strikethrough: None };
                    let mut row = window.text_system().shape_line(other.clone(), px(small), &[run], None);
                    if f32::from(row.width) > wide { row = window.text_system().shape_line(other.clone(), px(small * wide / f32::from(row.width)), &[TextRun { len: other.len(), font: window.text_style().font(), color: ink.opacity(0.7 * alpha), background_color: None, underline: None, strikethrough: None }], None); }
                    let x = b.origin.x + px((wide - f32::from(row.width)).max(0.0) / 2.0);
                    let _ = row.paint(point(x, b.origin.y + px(y + height + gap)), px(row_height(small)), TextAlign::Left, None, window, cx);
                }
            }
        });
        if moving { window.request_animation_frame(); }
    }).size_full().into_any_element()
}
/// The translation, under the sung line.
fn now_small(size: f32) -> f32 { size * 0.66 }

#[cfg(test)]
mod tests {
    use super::shown;
    use bruh_system::music::Cue;
    #[test]
    fn the_large_lyrics_show_one_before_and_keep_the_sung_one() {
        let verses = Cue::verses(&[(1.0, "uno".into()), (3.0, "dos".into()), (5.0, "tres".into()), (7.0, "cuatro".into()), (9.0, "cinco".into())]);
        let (lines, now) = shown(&verses, 5.5, 3);
        assert_eq!((lines.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), now), (vec!["dos", "tres", "cuatro"], Some(1)));
        let (lines, now) = shown(&verses, 5.5, 1);
        assert_eq!((lines.len(), now, lines[0].text.as_str()), (1, Some(0), "tres"));
        assert_eq!(shown(&verses, 0.0, 3).1, None);
    }
}
