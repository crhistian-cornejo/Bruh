//! A field Bruh is writing in comes alive: a current of the theme's light runs round the inside of its border, the words arrive
//! in a soft wave, and one calm sweep settles it. The light is a shader of the renderers vendored with Bruh, reached by a mark
//! as the frosting is (vendor/gpui_platform_apple/src/glass.rs has the same numbers); the words are drawn over the field while
//! they come. When it is over nothing is left and no frame is asked for.
use crate::look::Look;
use gpui::*;
use gpui_component::input::TextareaState;
use std::{f32::consts::TAU, ops::Range, time::{Duration, Instant}};

const GLOW: f32 = 0.161_803;
const GLOW_DARK: f32 = 0.261_803;
const SWEEP: f32 = 0.141_421;
const SWEEP_DARK: f32 = 0.241_421;

/// Seconds: the light coming in and going when stopped, the current gathering when the words land, the closing sweep, and what
/// each word takes to appear.
const IN: f32 = 0.34;
const OUT: f32 = 0.24;
const RISE: f32 = 0.22;
const CALM: f32 = 1.05;
const WORD: f32 = 0.46;

/// What became of it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase { Writing, /// The words are in: when, and how long they take to show.
    Arrived(f32, f32), Stopped(f32) }

pub struct Alive { began: Instant, phase: Phase, /// For who asked for less motion: a still tint while it writes, then nothing.
    still: bool, /// The moment a script holds it at.
    held: Option<f32> }

/// What to draw at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The current round the edge: its strength, and the seconds that move it (less than zero when it must not move).
    pub flow: f32, pub clock: f32,
    /// How far the closing sweep is.
    pub sweep: Option<f32>,
    /// While the words come: the seconds since they did, and how long they take.
    pub words: Option<(f32, f32)>,
}

fn ease(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); 1.0 - (1.0 - x).powi(3) }
/// The strength while it waits: it comes in softly and then breathes.
fn waiting(t: f32) -> f32 { ease(t / IN) * (0.84 + 0.08 * (t * TAU / 2.8).sin()) }

impl Alive {
    pub fn writing(still: bool) -> Alive { Alive { began: Instant::now(), phase: Phase::Writing, still, held: None } }
    pub fn age(&self) -> f32 { self.held.unwrap_or_else(|| self.began.elapsed().as_secs_f32()) }
    #[cfg(feature = "puppet")]
    pub fn hold(&mut self, at: f32) { self.held = Some(at); }
    /// The words are in the field: they show in a wave and it settles. With none, it only settles.
    pub fn arrived(&mut self, words: usize, at: f32) {
        if self.phase == Phase::Writing { self.phase = Phase::Arrived(at, if words == 0 { 0.0 } else { (words as f32 * 0.05).clamp(0.7, 1.6) }); }
    }
    /// Cancelled, or the user began to write: the light goes kindly and the words, if any, are simply there.
    pub fn stop(&mut self, at: f32) {
        if !matches!(self.phase, Phase::Stopped(_)) { self.phase = Phase::Stopped(at); }
    }
    /// Still waiting for the words.
    pub fn busy(&self) -> bool { self.phase == Phase::Writing }
    /// Whether something in it moves fast enough to want every frame.
    pub fn quick(&self, t: f32) -> bool { !matches!(self.phase, Phase::Writing) && self.frame(t).is_some() }

    /// What it looks like `t` seconds after it began; nothing once it is over.
    pub fn frame(&self, t: f32) -> Option<Frame> {
        if self.still {
            return (self.phase == Phase::Writing).then_some(Frame { flow: 0.7, clock: -1.0, sweep: None, words: None });
        }
        let at = |flow: f32, sweep, words| Some(Frame { flow, clock: t, sweep, words });
        match self.phase {
            Phase::Writing => at(waiting(t), None, None),
            Phase::Arrived(when, reveal) => {
                let since = t - when;
                let from = waiting(when);
                if since < reveal { at(from + (1.0 - from) * ease(since / RISE), None, Some((since, reveal))) }
                else if since < reveal + CALM {
                    let p = (since - reveal) / CALM;
                    let top = if reveal > RISE { 1.0 } else { from };
                    // The current leaves in the first half; the sweep crosses over all of it.
                    at(top * (1.0 - ease(p * 1.7)), Some(p), (since < reveal + 0.05).then_some((since, reveal)))
                } else { None }
            }
            Phase::Stopped(when) => {
                let left = 1.0 - (t - when) / OUT;
                (left > 0.0).then(|| Frame { flow: waiting(when) * ease(left), clock: t, sweep: None, words: None })
            }
        }
    }
}

/// How shown the word `n` of `all` is, `since` seconds after they arrived, each taking its turn within `reveal`.
pub fn shown(n: usize, all: usize, since: f32, reveal: f32) -> f32 {
    let step = (reveal - WORD).max(0.0) / all.saturating_sub(1).max(1) as f32;
    ease((since - n as f32 * step) / WORD)
}

/// The words of a text, without the spaces between them.
pub fn words(text: &str) -> Vec<Range<usize>> {
    let mut found = vec![];
    let mut start = None;
    for (at, c) in text.char_indices() {
        if c.is_whitespace() { if let Some(from) = start.take() { found.push(from..at); } } else if start.is_none() { start = Some(at); }
    }
    if let Some(from) = start { found.push(from..text.len()); }
    found
}

/// The light inside a field: the first thing over its ground, covering it whole. `radius` is that of its corners, inside its
/// border; nothing is drawn outside them.
pub fn light(frame: Frame, radius: f32, cx: &App) -> impl IntoElement {
    let look = Look::of(cx);
    let dark = look.paper.l < 0.5;
    let colour: Hsla = {
        let tone = cx.try_global::<crate::scenery::Kept>().map_or(0x7B78FB, |k| k.choice.backdrop.light(dark));
        rgb(tone).into()
    };
    canvas(|_, _, _| (), move |bounds, _, window, _| {
        let scale = window.scale_factor().clamp(0.5, 7.0);
        let corner = (radius * scale).round() + scale / 8.0;
        let mut mark = |id: f32, strength: f32, value: f32| {
            if strength <= 0.004 { return; }
            let carried = Hsla { h: id, s: corner, l: value, a: 0.0 };
            window.paint_quad(quad(bounds, px(0.0), colour.opacity(strength), px(0.0), carried, BorderStyle::Solid));
        };
        // Softer by day: the same light over white reads much stronger than it is meant to.
        let much = if dark { 1.0 } else { 0.9 };
        mark(if dark { GLOW_DARK } else { GLOW }, frame.flow * much, frame.clock);
        if let Some(p) = frame.sweep { mark(if dark { SWEEP_DARK } else { SWEEP }, much, p); }
    }).absolute().inset_0()
}

/// The words of the field, drawn where the field has them while they arrive, each coming into focus. The field's own are not
/// to be seen meanwhile (its text is made clear); what is typed stops all this.
pub fn arriving(field: Entity<TextareaState>, since: f32, reveal: f32, size: Pixels, ink: Hsla) -> impl IntoElement {
    canvas(|_, _, _| (), move |bounds, _, window, cx| {
        let state = field.read(cx);
        let text = state.value();
        let all = words(&text);
        let font = window.text_style().font();
        let mut drawn: Vec<(SharedString, Bounds<Pixels>, f32)> = vec![];
        for (n, word) in all.iter().enumerate() {
            let p = shown(n, all.len(), since, reveal);
            if p <= 0.0 { continue; }
            let Some(at) = state.range_to_bounds(word) else { continue };
            // A word longer than the line is broken by the field: drawn letter by letter where each one is.
            if state.range_to_bounds(&(word.start..word.start)).is_some_and(|first| at.size.height > first.size.height * 1.5) {
                for (i, c) in text[word.clone()].char_indices() {
                    let letter = word.start + i..word.start + i + c.len_utf8();
                    if let Some(here) = state.range_to_bounds(&letter).filter(|b| b.size.width > px(0.0)) { drawn.push((c.to_string().into(), here, p)); }
                }
                continue;
            }
            drawn.push((text[word.clone()].to_owned().into(), at, p));
        }
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for (words, at, p) in drawn {
                let (rise, spread) = (px((1.0 - p) * 3.0), (1.0 - p) * 1.7);
                let paint = |aside: Point<Pixels>, strength: f32, window: &mut Window, cx: &mut App| {
                    if strength <= 0.01 { return; }
                    let run = TextRun { len: words.len(), font: font.clone(), color: ink.opacity(strength), background_color: None, underline: None, strikethrough: None };
                    let line = window.text_system().shape_line(words.clone(), size, &[run], None);
                    let _ = line.paint(at.origin + aside + point(px(0.0), rise), at.size.height, TextAlign::Left, None, window, cx);
                };
                // Out of focus at first: the word over itself to each side, drawing together as it sharpens.
                if p < 0.98 {
                    let soft = 0.2 * (1.0 - p) * (p * 4.0).min(1.0);
                    // Two rings close together read as a blur and not as the word seen twice.
                    for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -0.7), (0.0, 0.7), (-0.5, -0.45), (0.5, -0.45), (-0.5, 0.45), (0.5, 0.45)] { paint(point(px(x * spread), px(y * spread)), soft, window, cx); }
                }
                paint(point(px(0.0), px(0.0)), p * p, window, cx);
            }
        });
    }).absolute().inset_0()
}

/// How long to wait for the next frame: every one while the words come, fewer while it only waits.
pub fn pace(quick: bool) -> Duration { Duration::from_millis(if quick { 16 } else { 33 }) }

#[cfg(test)]
mod tests {
    // By name: gpui's glob brings its own `test`.
    use super::{Alive, Phase, CALM, OUT, shown, waiting, words};
    use std::time::Instant;

    fn at(phase: Phase, still: bool) -> Alive { Alive { began: Instant::now(), phase, still, held: None } }

    #[test]
    fn comes_in_waits_shows_the_words_and_leaves() {
        let mut alive = at(Phase::Writing, false);
        assert_eq!(alive.frame(0.0).unwrap().flow, 0.0);
        assert!(alive.frame(2.0).unwrap().flow > 0.6);
        alive.arrived(20, 3.0);
        let showing = alive.frame(3.5).unwrap();
        assert!(showing.words.is_some() && showing.flow > 0.95 && showing.sweep.is_none());
        let settling = alive.frame(4.6).unwrap();
        assert!(settling.words.is_none() && settling.sweep.is_some_and(|p| p > 0.0 && p < 1.0) && settling.flow < 0.4);
        assert_eq!(alive.frame(3.0 + 1.0 + CALM + 0.01), None);
    }
    #[test]
    fn stops_kindly_and_at_once_for_the_words() {
        let mut alive = at(Phase::Writing, false);
        alive.stop(2.0);
        let going = alive.frame(2.1).unwrap();
        assert!(going.words.is_none() && going.flow > 0.0 && going.flow < waiting(2.0));
        assert_eq!(alive.frame(2.0 + OUT + 0.01), None);
        // Words that come afterwards do not wake it.
        alive.arrived(5, 2.2);
        assert_eq!(alive.frame(2.3), None);
    }
    #[test]
    fn with_less_motion_it_is_a_still_tint() {
        let mut alive = at(Phase::Writing, true);
        assert_eq!(alive.frame(0.1), alive.frame(9.0));
        assert!(alive.frame(1.0).unwrap().clock < 0.0);
        alive.arrived(9, 2.0);
        assert_eq!(alive.frame(2.0), None);
    }
    #[test]
    fn words_take_their_turn() {
        assert_eq!(words("  Claro,  lo miro\nhoy. ").len(), 4);
        assert!(shown(0, 10, 0.2, 1.0) > shown(5, 10, 0.2, 1.0));
        assert_eq!(shown(9, 10, 1.0, 1.0), 1.0);
        assert_eq!(shown(0, 1, 0.5, 0.7), 1.0);
    }
}
