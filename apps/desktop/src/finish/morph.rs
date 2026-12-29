//! A figure or a few words that change where Swift uses `.contentTransition(.numericText())`: the letters both texts share
//! slide to their places, the ones that go drift up and fade and the new ones rise in. Adapted from Monocode's
//! `text_morph`. At rest it is the plain line of GPUI, and it asks for frames only while it changes.
use crate::feel::{curve, ease_out};
use gpui::*;
use std::time::Instant;

/// How far a letter travels as it leaves or arrives, as a share of its size.
const DRIFT: f32 = 0.32;
/// A leaving letter is gone by this share of the change.
const GONE_BY: f32 = 0.6;
/// An arriving letter starts at this share of it, once there is room.
const ARRIVES_FROM: f32 = 0.25;

/// `text`, which changes in `seconds` instead of at once. `id` tells one label from another; its font, size and colour are
/// the ones around it.
pub fn morph(id: impl Into<ElementId>, text: impl Into<SharedString>, seconds: f32) -> Morph { Morph { id: id.into(), text: text.into(), seconds, way: Way { wave: 0.0, drift: DRIFT } } }
pub struct Morph { id: ElementId, text: SharedString, seconds: f32, way: Way }
impl Morph {
    /// Its letters change one after another from the left, as a figure of Swift that counts: up when it `rises`, or down.
    pub fn wave(mut self, rises: bool) -> Morph { self.way = Way { wave: 0.45, drift: if rises { 0.7 } else { -0.7 } }; self }
}
/// How much later than the first the last letter starts, as a share of the change of one, and how far they travel.
#[derive(Clone, Copy)]
struct Way { wave: f32, drift: f32 }

/// One glyph of a line.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mark { letter: char, x: f32, y: f32, font: FontId, glyph: GlyphId, emoji: bool }
/// A glyph in one frame: where it is, how far below its line and how much ink it has.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drawn { mark: Mark, x: f32, drop: f32, alpha: f32 }
struct Change { start: Instant, way: Way, old: Vec<Drawn>, /** Where the old text was painted: what stays keeps its place on screen. */ origin: Point<Pixels>, from: Vec<Option<usize>> }
struct Kept { text: SharedString, marks: Vec<Mark>, origin: Point<Pixels>, change: Option<Change> }
pub struct Frame { line: ShapedLine, drawn: Vec<Drawn>, size: Pixels, color: Hsla }

/// For each letter of `new`, the one of `old` it carries on from: the longest run both share in the same order.
fn carried(old: &[char], new: &[char]) -> Vec<Option<usize>> {
    let (n, m) = (old.len(), new.len());
    let mut long = vec![vec![0u16; m + 1]; n + 1];
    for i in (0..n).rev() { for j in (0..m).rev() { long[i][j] = if old[i] == new[j] { long[i + 1][j + 1] + 1 } else { long[i + 1][j].max(long[i][j + 1]) }; } }
    let (mut from, mut i, mut j) = (vec![None; m], 0, 0);
    while i < n && j < m {
        if old[i] == new[j] { from[j] = Some(i); i += 1; j += 1; } else if long[i + 1][j] >= long[i][j + 1] { i += 1; } else { j += 1; }
    }
    from
}
/// What to paint `t` (0 to 1) into a change. `shift` is how far left of the new text the old one was painted. The old letters
/// may have been on their way somewhere: they go on from there.
fn between(old: &[Drawn], new: &[Mark], from: &[Option<usize>], shift: f32, size: f32, t: f32, way: Way) -> Vec<Drawn> {
    let last = old.len().max(new.len()).saturating_sub(1).max(1) as f32;
    let own = |place: usize| (t * (1.0 + way.wave) - way.wave * place as f32 / last).clamp(0.0, 1.0);
    let mut kept = vec![false; old.len()];
    let mut drawn = Vec::with_capacity(old.len() + new.len());
    for (n, (mark, from)) in new.iter().zip(from).enumerate() {
        match from.and_then(|at| old.get(at).map(|old| (at, old))) {
            Some((at, was)) => {
                kept[at] = true;
                let (slide, start) = (curve(0.22, 1.0, 0.36, 1.0)(t), was.x - shift);
                drawn.push(Drawn { mark: *mark, x: start + (mark.x - start) * slide, drop: was.drop * (1.0 - slide), alpha: was.alpha + (1.0 - was.alpha) * slide });
            }
            None => { let here = ease_out(((own(n) - ARRIVES_FROM) / (1.0 - ARRIVES_FROM)).clamp(0.0, 1.0)); drawn.push(Drawn { mark: *mark, x: mark.x, drop: way.drift * size * (1.0 - here), alpha: here }); }
        }
    }
    for (n, (was, kept)) in old.iter().zip(kept).enumerate() {
        let gone = ease_out((own(n) / GONE_BY).min(1.0));
        if !kept && gone < 1.0 { drawn.push(Drawn { mark: was.mark, x: was.x - shift, drop: was.drop - way.drift * size * gone, alpha: was.alpha * (1.0 - gone) }); }
    }
    drawn
}
fn resting(all: &[Mark]) -> Vec<Drawn> { all.iter().map(|m| Drawn { mark: *m, x: m.x, drop: 0.0, alpha: 1.0 }).collect() }
fn marks(line: &ShapedLine) -> Vec<Mark> {
    line.runs.iter().flat_map(|run| run.glyphs.iter().map(|g| Mark { letter: line.text.get(g.index..).and_then(|rest| rest.chars().next()).unwrap_or(' '), x: f32::from(g.position.x), y: f32::from(g.position.y), font: run.font_id, glyph: g.id, emoji: g.is_emoji })).collect()
}
fn shape(text: SharedString, window: &Window) -> (ShapedLine, Pixels) {
    let style = window.text_style();
    let size = style.font_size.to_pixels(window.rem_size());
    let run = TextRun { len: text.len(), font: style.font(), color: style.color, background_color: None, underline: None, strikethrough: None };
    (window.text_system().shape_line(text, size, &[run], None), size)
}

impl Element for Morph {
    type RequestLayoutState = ();
    type PrepaintState = Frame;
    fn id(&self) -> Option<ElementId> { Some(self.id.clone()) }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> { None }
    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let (line, size) = shape(self.text.clone(), window);
        let tall = window.text_style().line_height.to_pixels(size.into(), window.rem_size());
        let mut style = Style::default();
        // The room plain text takes: the width of the new one at once.
        style.size.width = line.width.ceil().into();
        style.size.height = window.pixel_snap(tall).into();
        style.flex_shrink = 0.0;
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(&mut self, id: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) -> Frame {
        let (line, size) = shape(self.text.clone(), window);
        let new = marks(&line);
        let (still, now, seconds, text, way) = (cx.reduce_motion(), Instant::now(), self.seconds, self.text.clone(), self.way);
        let (drawn, moving) = window.with_element_state(id.expect("it has an id"), |kept: Option<Kept>, _| {
            let mut kept = kept.unwrap_or_else(|| Kept { text: text.clone(), marks: new.clone(), origin: bounds.origin, change: None });
            if kept.text != text {
                // Changed half way, what was on its way goes on from where it is.
                let mut old = kept.change.take().map_or_else(|| resting(&kept.marks), |c| between(&c.old, &kept.marks, &c.from, f32::from(kept.origin.x - c.origin.x), f32::from(size), (now.duration_since(c.start).as_secs_f32() / seconds).min(1.0), c.way));
                old.retain(|d| d.alpha > 0.02);
                old.sort_by(|a, b| a.x.total_cmp(&b.x));
                let mut from = carried(&old.iter().map(|d| d.mark.letter).collect::<Vec<_>>(), &new.iter().map(|m| m.letter).collect::<Vec<_>>());
                // In a wave they only move over a little: one that crossed the word would run over the others.
                let shift = f32::from(bounds.origin.x - kept.origin.x);
                if way.wave > 0.0 { for (mark, at) in new.iter().zip(&mut from) { *at = at.filter(|&n: &usize| (old[n].x - shift - mark.x).abs() < 0.8 * f32::from(size)); } }
                kept.change = (!still).then_some(Change { start: now, way, from, old, origin: kept.origin });
                kept.text = text.clone();
            }
            let t = kept.change.as_ref().map(|c| now.duration_since(c.start).as_secs_f32() / seconds);
            if still || t.is_some_and(|t| t >= 1.0) { kept.change = None; }
            let drawn = kept.change.as_ref().zip(t).map(|(c, t)| between(&c.old, &new, &c.from, f32::from(bounds.origin.x - c.origin.x), f32::from(size), t, c.way));
            let moving = drawn.is_some();
            (kept.marks, kept.origin) = (new, bounds.origin);
            ((drawn.unwrap_or_default(), moving), kept)
        });
        if moving { window.request_animation_frame(); }
        Frame { line, drawn, size, color: window.text_style().color }
    }
    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), frame: &mut Frame, window: &mut Window, cx: &mut App) {
        if frame.drawn.is_empty() {
            let _ = frame.line.paint(bounds.origin, bounds.size.height, TextAlign::Left, None, window, cx);
            return;
        }
        let baseline = (bounds.size.height - frame.line.ascent - frame.line.descent) / 2.0 + frame.line.ascent;
        for d in &frame.drawn {
            let at = bounds.origin + point(px(d.x), baseline + px(d.mark.y + d.drop));
            if d.mark.emoji { let _ = window.paint_emoji(at, d.mark.font, d.mark.glyph, frame.size); }
            else { let _ = window.paint_glyph(at, d.mark.font, d.mark.glyph, frame.size, frame.color.opacity(d.alpha)); }
        }
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::{DRIFT, Mark, Way, between, carried, resting};
    const PLAIN: Way = Way { wave: 0.0, drift: DRIFT };
    use gpui::{FontId, GlyphId};
    fn line(text: &str) -> Vec<Mark> { text.chars().enumerate().map(|(i, letter)| Mark { letter, x: i as f32 * 10.0, y: 0.0, font: FontId(0), glyph: GlyphId(letter as u32), emoji: false }).collect() }
    fn chars(text: &str) -> Vec<char> { text.chars().collect() }

    #[test]
    fn letters_both_texts_share_carry_on_in_order() {
        assert_eq!(carried(&chars("1 de 3"), &chars("2 de 3")), vec![None, Some(1), Some(2), Some(3), Some(4), Some(5)]);
        assert_eq!(carried(&chars("Alto"), &[]), Vec::<Option<usize>>::new());
        assert_eq!(carried(&[], &chars("ab")), vec![None, None]);
    }
    #[test]
    fn the_old_letter_leaves_upwards_and_the_new_one_rises() {
        let (old, new) = (line("ab"), line("xb"));
        let from = carried(&chars("ab"), &chars("xb"));
        let find = |all: &[super::Drawn], letter| all.iter().find(|d| d.mark.letter == letter).copied();
        let start = between(&resting(&old), &new, &from, 0.0, 10.0, 0.0, PLAIN);
        assert!(find(&start, 'a').is_some_and(|a| a.alpha == 1.0) && find(&start, 'x').is_some_and(|x| x.alpha == 0.0 && x.drop > 0.0));
        let middle = between(&resting(&old), &new, &from, 0.0, 10.0, 0.5, PLAIN);
        assert!(find(&middle, 'a').is_some_and(|a| a.alpha < 0.2 && a.drop < 0.0));
        let end = between(&resting(&old), &new, &from, 0.0, 10.0, 1.0, PLAIN);
        assert!(end.len() == 2 && end.iter().zip(&new).all(|(d, m)| d.x == m.x && d.alpha == 1.0 && d.drop.abs() < 1e-4));
    }
    #[test]
    fn a_wave_goes_from_the_left_and_can_be_cut() {
        let (old, new, way) = (line("aaa"), line("xyz"), Way { wave: 0.45, drift: 0.7 });
        let half = between(&resting(&old), &new, &[None; 3], 0.0, 10.0, 0.5, way);
        assert!(half[0].alpha > half[1].alpha && half[1].alpha > half[2].alpha);
        // Back to the first text from there: what was half seen starts as it was.
        let next = between(&half[..3], &line("xaa"), &[Some(0), None, None], 0.0, 10.0, 0.0, way);
        assert!((next[0].alpha - half[0].alpha).abs() < 1e-4 && (next[0].drop - half[0].drop).abs() < 1e-4);
        let end = between(&half, &new, &[None; 3], 0.0, 10.0, 1.0, way);
        assert!(end.len() == 3 && end.iter().all(|d| d.alpha == 1.0 && d.drop.abs() < 1e-4));
    }
}
