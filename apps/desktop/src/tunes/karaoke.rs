//! The lyrics, sung: the line of now is always in the middle, its words light up as they are heard, and the others wait out of focus.
use super::{now::Now, stage::again};
use crate::feel::{self, Moving, mix};
use bruh_system::music::Cue;
use gpui::{prelude::*, *};
use std::collections::HashMap;

/// A line sets off a little before its voice, to be in its place when it starts.
const LEAD: f64 = 0.24;
/// The ones that are not sung, against the one that is.
const SMALL: f32 = 0.66;
/// What is still to be sung of the line.
const UNSUNG: f32 = 0.34;
/// A silence shorter than this is only a breath.
const REST: f64 = 5.0;

/// When each word of a line is heard: what the lyrics say, or shared out when they do not add up.
fn starts(verse: &Cue, cues: &[Cue]) -> Vec<f64> {
    let count = verse.text.split_whitespace().count();
    if verse.starts.len() == count { return verse.starts.clone() }
    let from = cues.partition_point(|c| c.time < verse.time - 0.05);
    let all: Vec<f64> = cues[from..].iter().take_while(|c| c.time < verse.end - 0.05).flat_map(|c| c.starts.iter().copied()).collect();
    if all.len() == count { return all }
    let step = ((verse.end - verse.time) / count.max(1) as f64).min(0.5);
    (0..count).map(|i| verse.time + step * i as f64).collect()
}

/// What is in the middle: a line, or the silence before one of them.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Middle { Line(usize), Rest { before: usize, from: f64, to: f64 } }
impl Middle {
    /// How far a line is from it; above it is negative.
    fn far(self, i: usize) -> i32 { match self { Middle::Line(c) => i as i32 - c as i32, Middle::Rest { before, .. } => if i < before { i as i32 - before as i32 } else { i as i32 - before as i32 + 1 } } }
}
fn middle(verses: &[Cue], cues: &[Cue], time: f64) -> Middle {
    let next = verses.partition_point(|v| v.time <= time);
    let quiet = match next.checked_sub(1) { Some(i) => starts(&verses[i], cues).last().map_or(verses[i].time, |s| (s + 2.0).min(verses[i].end)), None => 0.0 };
    match verses.get(next) {
        Some(v) if v.time - quiet >= REST && time >= quiet => Middle::Rest { before: next, from: quiet, to: v.time },
        _ => Middle::Line(next.saturating_sub(1)),
    }
}

/// Shares the words out in as few rows as they need and as even as they can be: centred, a word alone below looks fallen.
fn rows(widths: &[f32], space: f32, wide: f32) -> Vec<std::ops::Range<usize>> {
    let cut = |most: f32| {
        let (mut all, mut from, mut long) = (vec![], 0, 0.0);
        for (i, w) in widths.iter().enumerate() {
            if i > from && long + space + w > most { all.push(from..i); (from, long) = (i, *w) } else { long += w + if i > from { space } else { 0.0 } }
        }
        if from < widths.len() { all.push(from..widths.len()) }
        all
    };
    let fewest = cut(wide).len();
    if fewest < 2 { return cut(wide) }
    let (mut low, mut high) = (0.0, wide);
    for _ in 0..12 { let half = (low + high) / 2.0; if cut(half).len() <= fewest { high = half } else { low = half } }
    cut(high)
}

/// How a word is while it is sung: how much of it is lit, how high it jumps and how much it shines.
fn sing(since: f64, lasts: f64) -> (f32, f32, f32) {
    if since <= 0.0 { return (0.0, 0.0, 0.0) }
    let lit = (since / lasts.clamp(0.16, 1.4)).min(1.0) as f32;
    let hop = (since / (lasts.clamp(0.16, 0.6) + 0.35)).min(1.0) as f32;
    // It goes up quickly and comes down slowly.
    let jump = (feel::ease_out(hop).powf(0.8) * std::f32::consts::PI).sin().max(0.0);
    let fades = ((since - lasts.min(1.4)) / 0.9).clamp(0.0, 1.0) as f32;
    (lit, jump, feel::ease_out((since / 0.18).min(1.0) as f32) * (1.0 - fades))
}

struct Word { text: SharedString, x: f32, wide: f32 }
/// A line already shared out, in the size of the middle.
struct Shape { text: String, wide: f32, size: f32, rows: Vec<(f32, Vec<Word>)> }
struct Item { y: Moving, scale: Moving, alpha: Moving }
#[derive(Default)]
struct Stand { shapes: HashMap<usize, Shape>, items: HashMap<usize, Item>, dots: Option<Moving>, last: (f64, f64), placed: bool }

struct Verse { i: usize, text: String, starts: Vec<f64>, end: f64, other: Option<SharedString> }

fn font(window: &Window) -> Font { let mut f = window.text_style().font(); f.weight = FontWeight::BOLD; f }
fn run(len: usize, font: &Font, color: Hsla) -> TextRun { TextRun { len, font: font.clone(), color, background_color: None, underline: None, strikethrough: None } }
fn lay(verse: &Verse, size: f32, wide: f32, window: &mut Window) -> Shape {
    let font = font(window);
    let words: Vec<SharedString> = verse.text.split_whitespace().map(|w| w.to_owned().into()).collect();
    let mut measure = |w: &SharedString| f32::from(window.text_system().shape_line(w.clone(), px(size), &[run(w.len(), &font, white())], None).width);
    let widths: Vec<f32> = words.iter().map(&mut measure).collect();
    let space = size * 0.24;
    let rows = rows(&widths, space, wide).into_iter().map(|r| {
        let mut x = 0.0;
        let row: Vec<Word> = r.map(|i| { let w = Word { text: words[i].clone(), x, wide: widths[i] }; x += widths[i] + space; w }).collect();
        ((x - space).max(0.0), row)
    }).collect();
    Shape { text: verse.text.clone(), wide, size, rows }
}

/// The lyrics in the middle of their place, with the sung line as large as `size`.
pub fn view(id: &'static str, now: &Now, size: f32, window: &mut Window, cx: &mut App) -> AnyElement {
    let time = now.lyric_time().unwrap_or(-1.0);
    let (all, cues, ink, playing) = (now.verses(), &now.lyrics.cues, now.ink, now.playing());
    let verses: Vec<Cue> = all.iter().filter(|v| !v.text.trim().is_empty()).cloned().collect();
    if verses.is_empty() { return div().into_any_element() }
    let at = middle(&verses, cues, time + LEAD);
    let near: Vec<Verse> = verses.iter().enumerate().filter(|(i, _)| (-4..=6).contains(&at.far(*i)))
        .map(|(i, v)| Verse { i, text: v.text.clone(), starts: starts(v, cues), end: v.end, other: (at == Middle::Line(i)).then(|| now.translation.get(&v.text).cloned().map(SharedString::from)).flatten() }).collect();
    // Until something else happens there is nothing to draw again.
    if playing {
        let soon = near.iter().flat_map(|v| v.starts.iter().copied()).chain(verses.iter().map(|v| v.time - LEAD)).filter(|t| *t > time).fold(f64::MAX, f64::min);
        // A word that lights up does not need every beat of the screen; the lines that travel do, and ask for them below.
        let singing = match at {
            Middle::Rest { .. } => Some(33.0),
            Middle::Line(c) => near.iter().find(|v| v.i == c).and_then(|v| { let n = v.starts.partition_point(|s| *s <= time); let from = v.starts.get(n.checked_sub(1)?)?; (time < from + (v.starts.get(n).copied().unwrap_or(from + 0.9) - from).min(1.4) + 0.95).then_some(20.0) }),
        }.filter(|_| !cx.reduce_motion());
        again(SharedString::from(format!("{id}-time")), singing.unwrap_or(400.0f64).min((soon - time) * 1000.0).max(16.0) as u64, window, cx);
    }
    let state = window.use_keyed_state(id, cx, |_, _| Stand::default());
    canvas(|_, _, _| {}, move |b, _, window, cx| {
        let still = cx.reduce_motion();
        let (wide, tall) = (f32::from(b.size.width), f32::from(b.size.height));
        if wide < 40.0 || tall < 20.0 { return }
        let (line, gap) = (size * 1.14, size * 0.5);
        let small = size * 0.46;
        let mut busy = false;
        let mut paints: Vec<(usize, f32, f32, f32)> = vec![];
        let dots = state.update(cx, |s, _| {
            // Another song, or a jump to another part of it: nothing travels all that way.
            let far = (time - s.last.0).abs() > 3.0;
            s.last = (time, 0.0);
            let first = !s.placed || still || far && !near.iter().any(|v| s.items.contains_key(&v.i));
            s.placed = true;
            for v in &near { if s.shapes.get(&v.i).is_none_or(|k| k.text != v.text || k.wide != wide || k.size != size) { let shape = lay(v, size, wide, window); s.shapes.insert(v.i, shape); } }
            let high = |v: &Verse| { let sung = at == Middle::Line(v.i); s.shapes[&v.i].rows.len() as f32 * line * if sung { 1.0 } else { SMALL } + if v.other.is_some() { small * 1.5 } else { 0.0 } };
            // From the middle, up and down.
            let mut wants: Vec<(usize, f32)> = vec![];
            let half = match at { Middle::Line(c) => { wants.push((c, 0.0)); near.iter().find(|v| v.i == c).map_or(0.0, |v| high(v)) / 2.0 } Middle::Rest { .. } => size * 0.5 };
            let mut y = -half;
            for v in near.iter().rev().filter(|v| at.far(v.i) < 0) { let h = high(v); y -= gap + h / 2.0; wants.push((v.i, y)); y -= h / 2.0; }
            y = half;
            for v in near.iter().filter(|v| at.far(v.i) > 0) { let h = high(v); y += gap + h / 2.0; wants.push((v.i, y)); y += h / 2.0; }
            for (i, y) in &wants {
                let far = at.far(*i);
                let scale = if far == 0 { 1.0 } else { SMALL };
                let alpha = match far { 0 => 1.0, f if f < 0 => 0.34 * 0.6f32.powi(-f - 1), f => 0.5 * 0.7f32.powi(f - 1) };
                let new = !s.items.contains_key(i);
                let item = s.items.entry(*i).or_insert_with(|| Item { y: Moving::new(y + size), scale: Moving::new(scale), alpha: Moving::new(0.0) });
                if first { item.y.jump(*y); item.scale.jump(scale); item.alpha.jump(alpha); continue }
                if new { item.y.jump(*y + if far > 0 { size * 1.5 } else { -size * 1.5 }) }
                // Those below follow one after another, as beads of a thread.
                item.y.to(*y, feel::spring(0.52 + 0.07 * far.clamp(0, 5) as f32, 0.12));
                item.scale.to(scale, feel::spring(0.5, 0.16));
                item.alpha.to(alpha, feel::smooth(0.4));
            }
            s.items.retain(|i, item| { let keep = wants.iter().any(|w| w.0 == *i); if !keep { item.alpha.to(0.0, feel::smooth(0.25)); } keep || item.alpha.value() > 0.01 });
            s.shapes.retain(|i, _| s.items.contains_key(i));
            busy |= s.items.values().any(|i| i.y.moving() || i.scale.moving() || i.alpha.moving());
            paints.extend(s.items.iter().map(|(i, item)| (*i, item.y.value(), item.scale.value(), item.alpha.value())));
            let on = if matches!(at, Middle::Rest { .. }) { 1.0 } else { 0.0 };
            let dots = s.dots.get_or_insert_with(|| Moving::new(on));
            if first { dots.jump(on) } else { dots.to(on, feel::spring(0.4, 0.2)) }
            busy |= dots.moving();
            dots.value()
        });
        let centre = b.center();
        let font = font(window);
        // It melts at both ends instead of being cut.
        let edge = |y: f32| { let t = ((tall / 2.0 - y.abs()) / (tall * 0.2)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        window.with_content_mask(Some(ContentMask { bounds: b, ..Default::default() }), |window| {
            for (i, y, scale, alpha) in paints {
                let Some(verse) = near.iter().find(|v| v.i == i) else { continue };
                let shown = state.read(cx).shapes.get(&i).map(|s| s.rows.iter().map(|(w, row)| (*w, row.iter().map(|w| (w.text.clone(), w.x, w.wide)).collect::<Vec<_>>())).collect::<Vec<_>>()).unwrap_or_default();
                let focus = ((scale - SMALL) / (1.0 - SMALL)).clamp(0.0, 1.0);
                let away = at.far(i).unsigned_abs().min(4) as f32;
                let soft = if still { 0.0 } else { (1.0 - focus) * away * 0.55 };
                let top = y - shown.len() as f32 * line * scale / 2.0 - if verse.other.is_some() { small * 0.75 } else { 0.0 };
                let mut n = 0;
                for (r, (long, row)) in shown.iter().enumerate() {
                    let row_y = top + (r as f32 + 0.5) * line * scale;
                    let alpha = alpha * edge(row_y);
                    for (text, x, w) in row {
                        let from = verse.starts.get(n).copied().unwrap_or(0.0);
                        let lasts = (verse.starts.get(n + 1).copied().unwrap_or(verse.end.min(from + 0.9)) - from).max(0.05);
                        n += 1;
                        if alpha <= 0.01 { continue }
                        let (lit, jump, shine) = if still { (if at == Middle::Line(i) { 1.0 } else { 0.0 }, 0.0, 0.0) } else { sing(time - from, lasts) };
                        let (jump, shine) = (jump * focus, shine * focus);
                        // Quarters of a point: the letters of each size are kept, and there would be no end of them.
                        let points = (size * scale * (1.0 + 0.07 * jump) * 4.0).round() / 4.0;
                        let count = text.chars().count() as f32;
                        // The light crosses it from letter to letter.
                        let colors = |strength: f32| -> Vec<TextRun> { text.chars().enumerate().map(|(c, ch)| {
                            let here = (lit * (count + 2.0) - c as f32).clamp(0.0, 2.0) / 2.0;
                            run(ch.len_utf8(), &font, ink.opacity((alpha * strength * mix(1.0, mix(UNSUNG, 1.0, here), focus)).clamp(0.0, 1.0)))
                        }).collect() };
                        let height = px(points * 1.14);
                        let middle_x = f32::from(centre.x) + (x + w / 2.0 - long / 2.0) * scale;
                        let middle_y = f32::from(centre.y) + row_y - size * 0.07 * jump;
                        let put = |runs: &[TextRun], dx: f32, dy: f32, window: &mut Window, cx: &mut App| {
                            let shaped = window.text_system().shape_line(text.clone(), px(points), runs, None);
                            let spot = point(px(middle_x + dx) - shaped.width / 2.0, px(middle_y + dy) - height / 2.0);
                            let _ = shaped.paint(spot, height, TextAlign::Left, None, window, cx);
                        };
                        // The halo is the word itself, faint and around it. Dark letters have none.
                        if shine > 0.02 && ink.l > 0.5 {
                            for (rings, far, strength) in [(8, 0.045, 0.07), (10, 0.1, 0.035)] {
                                let runs = colors(shine * strength);
                                for k in 0..rings { let (sin, cos) = (k as f32 / rings as f32 * std::f32::consts::TAU).sin_cos(); put(&runs, cos * size * far, sin * size * far, window, cx) }
                            }
                        }
                        if soft > 0.3 {
                            // Out of focus: four faint ones, a little apart, make one with soft edges.
                            let runs = colors(0.34);
                            for (dx, dy) in [(-1.0, -0.6), (1.0, -0.6), (-0.6, 1.0), (0.6, 1.0)] { put(&runs, dx * soft, dy * soft, window, cx) }
                        } else { put(&colors(1.0), 0.0, 0.0, window, cx) }
                    }
                }
                if let Some(other) = &verse.other {
                    let mut thin = font.clone();
                    thin.weight = FontWeight::MEDIUM;
                    let one = [run(other.len(), &thin, ink.opacity(0.7 * alpha * focus))];
                    let mut row = window.text_system().shape_line(other.clone(), px(small), &one, None);
                    let mut points = small;
                    if f32::from(row.width) > wide { points = small * wide / f32::from(row.width); row = window.text_system().shape_line(other.clone(), px(points), &one, None); }
                    let below = f32::from(centre.y) + top + shown.len() as f32 * line * scale + small * 0.3;
                    let _ = row.paint(point(centre.x - row.width / 2.0, px(below)), px(points * 1.2), TextAlign::Left, None, window, cx);
                }
            }
            // The silence: three points that breathe and fill until the voice comes back.
            if dots > 0.02 {
                let gone = match at { Middle::Rest { from, to, .. } => ((time - from) / (to - LEAD - from)).clamp(0.0, 1.0) as f32, _ => 1.0 };
                let breath = if still { 1.0 } else { 1.0 + 0.09 * (time * 2.2).sin() as f32 };
                for k in 0..3 {
                    let full = (gone * 3.0 - k as f32).clamp(0.0, 1.0);
                    let side = size * 0.27 * dots * breath * (0.86 + 0.14 * full);
                    let x = f32::from(centre.x) + (k as f32 - 1.0) * size * 0.52 * breath;
                    let spot = Bounds::new(point(px(x - side / 2.0), centre.y - px(side / 2.0)), gpui::size(px(side), px(side)));
                    window.paint_quad(fill(spot, ink.opacity(dots.min(1.0) * mix(0.28, 1.0, full))).corner_radii(px(side / 2.0)));
                }
            }
        });
        if busy { window.request_animation_frame(); }
    }).size_full().into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Cue, Middle, middle, rows, sing, starts};
    fn song() -> (Vec<Cue>, Vec<Cue>) {
        let lrc = "[00:12.00]uno dos tres\n[00:16.00]cuatro cinco\n[00:40.00]seis";
        (Cue::verses(&Cue::lines(lrc)), Cue::parse(lrc))
    }
    #[test]
    fn a_line_is_in_the_middle_and_the_silences_have_their_place() {
        let (verses, cues) = song();
        assert_eq!(middle(&verses, &cues, 3.0), Middle::Rest { before: 0, from: 0.0, to: 12.0 });
        assert_eq!(middle(&verses, &cues, 13.0), Middle::Line(0));
        assert_eq!(middle(&verses, &cues, 16.5), Middle::Line(1));
        assert!(matches!(middle(&verses, &cues, 30.0), Middle::Rest { before: 2, .. }));
        assert_eq!(middle(&verses, &cues, 90.0), Middle::Line(2));
        let rest = Middle::Rest { before: 2, from: 0.0, to: 1.0 };
        assert_eq!((rest.far(1), rest.far(2), Middle::Line(2).far(2)), (-1, 1, 0));
    }
    #[test]
    fn every_word_has_its_moment() {
        let (verses, cues) = song();
        for v in &verses { let s = starts(v, &cues); assert!(s.len() == v.text.split_whitespace().count() && s[0] >= v.time - 0.01 && s.windows(2).all(|p| p[0] < p[1])) }
        assert_eq!(starts(&Cue { text: "dos palabras".into(), ..verses[0].clone() }, &[]).len(), 2);
        assert_eq!(sing(-1.0, 0.4), (0.0, 0.0, 0.0));
        let (lit, jump, shine) = sing(9.0, 0.4);
        assert!(lit == 1.0 && jump < 0.001 && shine == 0.0);
    }
    #[test]
    fn the_rows_are_even() {
        assert_eq!(rows(&[10.0, 10.0], 2.0, 50.0), [0..2]);
        assert_eq!(rows(&[10.0; 5], 2.0, 48.0), [0..3, 3..5]);
        assert_eq!(rows(&[90.0], 2.0, 48.0), [0..1]);
        assert!(rows(&[], 2.0, 48.0).is_empty());
    }
}
