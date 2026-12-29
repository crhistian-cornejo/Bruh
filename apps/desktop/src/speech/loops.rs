//! What blinks or shines while something is at work (`Loops.swift`), and the line that fades at its end. They ask for frames only
//! while they are painted, and at a low rate.
use gpui::*;
use std::{cell::RefCell, collections::HashMap, sync::OnceLock, time::{Duration, Instant}};

/// Seconds since a moment shared by all, so the ones of a kind move in step.
pub(crate) fn turn(period: f64) -> f64 { static FROM: OnceLock<Instant> = OnceLock::new(); (FROM.get_or_init(Instant::now).elapsed().as_secs_f64() % period) / period }

/// Another drawing in a moment. One timer for all of a view; what stops being painted stops asking.
pub fn beat(rate: u64, window: &mut Window, cx: &mut App) {
    // Of each view apart: with one for all, the ring of a window would keep still the one of another.
    thread_local!(static ASKED: RefCell<HashMap<EntityId, Instant>> = RefCell::default());
    if cx.reduce_motion() { return; }
    let (wait, view, now) = (crate::scenery::beat::wait(rate as f32, window), window.current_view(), Instant::now());
    let due = now + wait;
    // A little room, as all of them wait for the same instant and ask for it one after another.
    let new = ASKED.with_borrow_mut(|asked| {
        if asked.get(&view).is_some_and(|d| *d > now && *d <= due + Duration::from_millis(4)) { return false; }
        asked.insert(view, due);
        true
    });
    if !new { return; }
    cx.spawn(async move |cx| {
        cx.background_executor().timer(wait).await;
        ASKED.with_borrow_mut(|asked| if asked.get(&view) == Some(&due) { asked.remove(&view); });
        cx.update(|cx| cx.notify(view));
    }).detach();
}

/// The next step of words that come in: at every frame in the window in use, and at the pace of what blinks in one that is only in
/// sight while something else is being done.
pub fn follow(window: &mut Window, cx: &mut App) { if window.is_window_active() { window.request_animation_frame() } else { beat(24, window, cx) } }

/// The light of the shine at `x` (0…1 of the line) when its band is centred on `centre`.
pub fn shine(x: f32, centre: f32) -> f32 { 0.42 + 0.58 * (1.0 - (x - centre).abs() / 0.38).clamp(0.0, 1.0) }

/// There is no blur for a letter here: a few faint copies round its place read as one at this size. Where they go, for each point of
/// `haze`, and how much each one weighs.
pub(super) const FOCUS: [(f32, f32, f32); 9] = [(0.0, 0.0, 0.26), (1.0, 0.0, 0.13), (-1.0, 0.0, 0.13), (0.0, 1.0, 0.13), (0.0, -1.0, 0.13), (0.7, 0.7, 0.09), (-0.7, 0.7, 0.09), (0.7, -0.7, 0.09), (-0.7, -0.7, 0.09)];
/// One line of words painted letter by letter: with a soft light that crosses it, or fading out where it does not fit.
pub struct Single { text: SharedString, shimmer: bool, haze: f32, band: Option<(Hsla, f32)>, shaped: Option<ShapedLine> }
impl Single { /// Out of focus by these points.
    pub fn haze(mut self, points: f32) -> Single { self.haze = points; self } }
/// «Shines while it runs».
pub fn shimmer(text: impl Into<SharedString>) -> Single { Single { text: text.into(), shimmer: true, haze: 0.0, band: None, shaped: None } }
/// Fades at the end when it does not fit, so what comes after stays in place.
pub fn fading(text: impl Into<SharedString>) -> Single { Single { text: text.into(), shimmer: false, haze: 0.0, band: None, shaped: None } }
/// A band of `bright` over them, centred where it is told (0…1 of the line): who draws it moves it.
pub fn sweep(text: impl Into<SharedString>, bright: Hsla, centre: Option<f32>) -> Single { Single { text: text.into(), shimmer: false, haze: 0.0, band: centre.map(|c| (bright, c)), shaped: None } }
impl Element for Single {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> { None }
    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let base = window.text_style();
        let line: SharedString = self.text.replace('\n', " ").into();
        let run = base.to_run(line.len());
        let shaped = window.text_system().shape_line(line, base.font_size.to_pixels(window.rem_size()), &[run], None);
        let mut style = Style::default();
        // As wide as its words, and it gives way when there is no room.
        style.size.width = shaped.width.ceil().into();
        style.size.height = window.line_height().into();
        style.flex_shrink = 1.0;
        style.min_size.width = px(0.0).into();
        self.shaped = Some(shaped);
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut Window, _: &mut App) {}
    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, b: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        let Some(line) = self.shaped.take() else { return };
        let (color, haze, band) = (window.text_style().color, self.haze, self.band);
        // Only what shines goes on by itself; the rest is part of its line.
        if self.shimmer && !cx.reduce_motion() { crate::pane::spark::paint(b, window, cx, move |b, window, cx| { letters(&line, b, color, haze, band, true, window); beat(30, window, cx); }); }
        else { letters(&line, b, color, haze, band, false, window); }
    }
}
/// Paints a line letter by letter, each with its light.
fn letters(line: &ShapedLine, b: Bounds<Pixels>, color: Hsla, haze: f32, band: Option<(Hsla, f32)>, moving: bool, window: &mut Window) {
    let width = f32::from(line.width.min(b.size.width)).max(1.0);
    let cut = line.width > b.size.width + px(1.0);
    // The band goes from before the start to past the end every 1.9 s.
    let centre = -0.45 + 1.9 * turn(1.9) as f32;
    let base = point(b.left(), b.top() + (b.size.height - line.ascent - line.descent) / 2.0 + line.ascent);
    for run in &line.runs {
        for glyph in run.glyphs.iter() {
            let x = f32::from(glyph.position.x) + 3.0;
            if x > width && cut { break; }
            let mut alpha = if moving { shine(x / width, centre) } else { 1.0 };
            // The last seventh of a line that does not fit fades away.
            if cut { alpha *= ((1.0 - x / width) / 0.14).clamp(0.0, 1.0); }
            let color = band.map_or(color, |(bright, centre)| crate::feel::tint(color, bright, (1.0 - (x / width - centre).abs() / 0.3).max(0.0)));
            let origin = base + point(glyph.position.x, px(0.0));
            // An emoji carries its own colour and cannot be dimmed by parts.
            if glyph.is_emoji { if alpha > 0.5 { let _ = window.paint_emoji(origin, run.font_id, glyph.id, line.font_size); } }
            else if haze < 0.25 { let _ = window.paint_glyph(origin, run.font_id, glyph.id, line.font_size, color.opacity(alpha)); }
            else { for (x, y, weight) in FOCUS { let _ = window.paint_glyph(origin + point(px(x * haze), px(y * haze)), run.font_id, glyph.id, line.font_size, color.opacity(alpha * weight)); } }
        }
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::shine;
    #[test]
    fn the_shine_is_whole_at_its_centre() {
        assert_eq!(shine(0.5, 0.5), 1.0);
        assert_eq!(shine(0.0, 0.9), 0.42);
    }
}
