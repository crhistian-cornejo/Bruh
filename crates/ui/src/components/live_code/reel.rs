//! A file that goes by under the light: read line by line, stopped where it changes, and written there. Where everything is at each
//! moment, with a clock of its own; how it is painted is in `paint`.
use super::diff::{Key, Kind, sequence};
use super::{HIGH, LINE, Page, rise};
use crate::motion::{ease_in_out, ease_out, mix};
use bruh_code::Tone;
use gpui::SharedString;
use std::{collections::HashMap, ops::Range, sync::Arc};

/// How far down the light that reads is.
pub const ANCHOR: f32 = 0.42;
/// Lines a second at the beginning of reading and once it has its pace; and when it looks for where to change.
const READ: (f32, f32) = (11.0, 26.0);
const SEEK: f32 = 34.0;
/// What it takes to come to the place it changes.
const TRAVEL: f32 = 0.5;

pub fn smooth(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// A number that moves on the clock of its scene. With another goal half way it leaves from where it is seen.
#[derive(Clone, Copy)]
pub struct Move { from: f32, pub to: f32, at: f32, long: f32, ease: fn(f32) -> f32 }
impl Move {
    pub fn new(v: f32) -> Move { Move { from: v, to: v, at: 0.0, long: 0.0, ease: ease_out } }
    pub fn go(from: f32, to: f32, long: f32, ease: fn(f32) -> f32, t: &mut Time) -> Move { let mut m = Move::new(from); m.to(to, long, ease, t); m }
    pub fn to(&mut self, goal: f32, long: f32, ease: fn(f32) -> f32, t: &mut Time) {
        if self.to == goal { return; }
        let long = if t.still { 0.0 } else { long };
        *self = Move { from: self.v(t), to: goal, at: t.now, long, ease };
        t.until = t.until.max(t.now + long);
    }
    pub fn v(&self, t: &Time) -> f32 { let x = if self.long > 0.0 { (t.now - self.at) / self.long } else { 1.0 }; if x >= 1.0 { self.to } else { mix(self.from, self.to, (self.ease)(x)) } }
    pub fn over(&self, t: &Time) -> bool { t.now >= self.at + self.long }
}
/// The clock, whether who looks asked for less motion, and until when something moves.
#[derive(Clone, Copy, Default)]
pub struct Time { pub now: f32, pub still: bool, pub until: f32 }

/// It has no bounce, and keeps its speed when its goal changes.
#[derive(Clone, Copy, Default)]
pub struct Spring { pub x: f32, pub speed: f32 }
impl Spring {
    fn step(&mut self, goal: f32, long: f32, dt: f32, still: bool) {
        if still { *self = Spring { x: goal, speed: 0.0 }; return; }
        let w = std::f32::consts::TAU / long;
        let (off, e) = (self.x - goal, (-w * dt).exp());
        let k = self.speed + w * off;
        *self = Spring { x: goal + (off + k * dt) * e, speed: (self.speed - w * k * dt) * e };
        if (self.x - goal).abs() < 0.05 && self.speed.abs() < 0.5 { *self = Spring { x: goal, speed: 0.0 }; }
    }
}

pub struct Row {
    pub kind: Kind, key: Option<Key>, pub text: SharedString, /** Once it was painted. */ pub tones: Option<Arc<Vec<(Range<usize>, Tone)>>>, pub span: Option<Range<usize>>,
    pub top: f32, pub number: usize, pub high: Move, pub mark: Move, pub tint: Move, pub side: Move, /** How far from its place it is still seen. */ pub off: Move, /** Its tint is of what goes. */ pub bad: bool,
}
impl Row {
    fn new(kind: Kind, text: SharedString) -> Row { let m = Move::new(0.0); Row { kind, key: None, text, tones: None, span: None, top: 0.0, number: 0, high: Move::new(1.0), mark: m, tint: m, side: m, off: m, bad: false } }
    fn all(page: &Page) -> Vec<Row> { page.lines.iter().map(|(text, tones)| Row { tones: Some(tones.clone()), ..Row::new(Kind::Same, text.clone()) }).collect() }
    pub fn changed(&self) -> bool { matches!(self.kind, Kind::Goes | Kind::Comes) }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How { /** The lines it was asked for. */ Read, /** It will change something, and has not said where. */ Seek, Edit, Write }
/// Where a text is in the file: its rows, and what its first and last line have around it.
struct Spot { rows: Range<usize>, before: String, after: String }

pub struct Reel {
    pub path: String, pub how: How, pub rows: Vec<Row>, /** The lines of the file are known, and so their numbers. */ pub numbered: bool,
    pub y: Spring, pub x: Spring, line: f32, pub pace: f32, down: bool, pub born: f32, /** What of it is read. */ bounds: (f32, f32),
    pub light: Move, pub dim: Move, pub dip: Move, pub come: Move, pub gone: Move, pub tail: Move,
    zone: Option<Spot>, pub found: f32, /** Where it is being written. */ pub pen: Option<(usize, usize)>,
    /// The text of all its lines, for looking in it, and where each begins.
    text: Option<(String, Vec<usize>)>,
    /// How far past its room the pen was last painted.
    pub beside: f32,
    /// Where the last line of a new file begins: the only one that may still grow.
    eaten: usize,
}
impl Reel {
    pub fn new(path: &str, page: Option<&Page>, how: How, t: &mut Time) -> Reel {
        let rows = page.map(Row::all).unwrap_or_default();
        let light = if how == How::Write { Move::new(0.0) } else { Move::go(0.0, 1.0, 0.25, ease_out, t) };
        let mut it = Reel {
            path: path.into(), how, rows, numbered: page.is_some() || how == How::Write, y: Spring::default(), x: Spring::default(), line: 0.0, pace: 0.0, down: true, born: t.now, bounds: (0.0, f32::MAX), light, dim: Move::new(0.0), dip: Move::new(1.0),
            come: Move::go(0.0, 1.0, 0.42, rise, t), gone: Move::new(0.0), tail: Move::new(0.0), zone: None, found: 0.0, pen: None, text: None, beside: 0.0, eaten: 0,
        };
        it.layout(t);
        it
    }
    /// Only these lines are read.
    pub fn between(mut self, from: usize, lines: Option<usize>) -> Reel {
        let last = self.rows.len().saturating_sub(1);
        let from = from.min(last);
        self.bounds = (from as f32, lines.map_or(last, |n| (from + n.max(1) - 1).min(last)) as f32);
        self.line = from as f32;
        self
    }
    pub fn changes(&self) -> bool { self.zone.is_some() }
    pub fn zone(&self) -> &[Row] { self.zone.as_ref().map_or(&[], |z| &self.rows[z.rows.clone()]) }
    pub fn reads(&self) -> bool { matches!(self.how, How::Read | How::Seek) }
    pub fn layout(&mut self, t: &Time) {
        let (mut y, mut old, mut new) = (0.0, 0, 0);
        for r in &mut self.rows {
            r.top = y;
            y += r.high.v(t) * LINE;
            if r.kind == Kind::Gone { continue; }
            if r.kind != Kind::Comes { old += 1; }
            if r.kind != Kind::Goes { new += 1; }
            r.number = if r.kind == Kind::Goes { old } else { new };
        }
    }
    /// What closed is no longer a line.
    fn sweep(&mut self, t: &Time, all: bool) {
        if !self.rows.iter().any(|r| r.kind == Kind::Gone && (all || r.high.over(t))) { return; }
        self.layout(t);
        let above: f32 = self.rows.iter().filter(|r| r.kind == Kind::Gone && r.top < self.y.x).map(|r| r.high.v(t) * LINE).sum();
        self.rows.retain(|r| r.kind != Kind::Gone || !all && !r.high.over(t));
        self.y.x -= above;
    }
    /// Its text, and where in it the first place with `what` is. While `what` is still being told, only if there is no other.
    fn find(&mut self, what: &str, whole: bool) -> Option<usize> {
        let (text, _) = self.text.get_or_insert_with(|| {
            let (mut text, mut from) = (String::new(), vec![]);
            for r in self.rows.iter().filter(|r| r.kind != Kind::Gone) { if !from.is_empty() { text.push('\n'); } from.push(text.len()); text.push_str(&r.text); }
            (text, from)
        });
        let at = text.find(what)?;
        let next = at + what.chars().next().map_or(0, char::len_utf8);
        (whole || !text[next..].contains(what)).then_some(at)
    }
    fn spot(&self, at: usize, long: usize) -> Spot {
        let (text, from) = self.text.as_ref().unwrap();
        let first = from.partition_point(|f| *f <= at) - 1;
        let last = from.partition_point(|f| *f <= at + long) - 1;
        let end = from.get(last + 1).map_or(text.len(), |f| f - 1);
        Spot { rows: first..last + 1, before: text[from[first]..at].into(), after: text[at + long..end].into() }
    }
    /// Goes to what it says it will change, which is enough as soon as what is written of it is of only one place. `new` is the text it
    /// leaves, once it is whole: by then the change may already be in the file. Whether it is there.
    pub fn locate(&mut self, old: &str, whole: bool, new: Option<&str>, t: &mut Time) -> bool {
        if old.trim().is_empty() { return false; }
        if self.zone.is_none() { self.sweep(t, true); }
        if self.pen.is_some() { return true; }
        let at = self.find(old, whole);
        if let Some(new) = new.filter(|n| !n.trim().is_empty()) && let Some(n) = self.find(new, true) && at.is_none_or(|a| n <= a && a + old.len() <= n + new.len()) {
            let spot = self.spot(n, new.len());
            let was = format!("{}{old}{}", spot.before, spot.after);
            self.rows.splice(spot.rows, was.split('\n').map(|l| Row::new(Kind::Same, l.to_owned().into())));
            self.text = None;
            self.layout(t);
            let at = self.find(old, true);
            return at.is_some_and(|at| { self.goes(at, old.len(), t); true });
        }
        let Some(at) = at else { return false };
        self.goes(at, old.len(), t);
        true
    }
    /// The file as it is by now, for someone else changed it. It goes on from where it is seen.
    pub fn again(&mut self, page: &Page, t: &mut Time) {
        (self.rows, self.numbered, self.text, self.zone, self.pen) = (Row::all(page), true, None, None, None);
        self.y.x = self.y.x.min(self.rows.len() as f32 * LINE);
        self.layout(t);
    }
    /// It is nowhere in the file: only what it changes is seen.
    pub fn only(&mut self, old: &str, t: &mut Time) {
        self.rows = if old.is_empty() { vec![] } else { old.split('\n').map(|l| Row::new(Kind::Same, l.to_owned().into())).collect() };
        (self.numbered, self.text) = (false, None);
        self.layout(t);
        if old.is_empty() { (self.how, self.zone, self.found) = (How::Edit, Some(Spot { rows: 0..0, before: String::new(), after: String::new() }), t.now); self.light.to(0.0, 0.5, ease_in_out, t); }
        else if self.find(old, true).is_some() { self.goes(0, old.len(), t); }
    }
    fn goes(&mut self, at: usize, long: usize, t: &mut Time) {
        let spot = self.spot(at, long);
        let rows = spot.rows.clone();
        let first = self.zone.replace(spot).is_none();
        if first {
            (self.how, self.found) = (How::Edit, t.now);
            self.light.to(0.0, 0.5, ease_in_out, t);
            self.dim.to(1.0, 0.3, ease_out, t);
            self.layout(t);
            let (goal, far) = (self.goal(), HIGH * 1.2);
            // From very far it does not go by all of it: it comes from near, out of the dark.
            if (self.y.x - goal).abs() > far { self.y.x = goal + (self.y.x - goal).signum() * far; self.dip = Move::go(0.2, 1.0, 0.4, ease_out, t); }
            self.y.speed = 0.0;
        }
        for (n, r) in self.rows[rows].iter_mut().enumerate() { r.mark.to(1.0, 0.2, ease_out, t); r.key = Some(Key::Old(n)); }
    }
    /// What is written so far, in its place. Each line is still the same one, and goes to its place from where it is seen. How many come
    /// and go.
    pub fn write(&mut self, old: &str, shown: &str, over: bool, t: &mut Time) -> (usize, usize) {
        if self.how == How::Write { return self.append(shown, over, t); }
        let Some(spot) = &self.zone else { return (0, 0) };
        let (at, before, after) = (spot.rows.clone(), spot.before.clone(), spot.after.clone());
        let (old, shown) = (format!("{before}{old}{after}"), format!("{before}{shown}{}", if over { &after } else { "" }));
        let lines: Vec<&str> = if at.is_empty() { vec![] } else { old.split('\n').collect() };
        let (told, pen) = sequence(&lines, &shown, over);
        self.layout(t);
        self.text = None;
        let mut was: HashMap<Key, (f32, Row)> = self.rows.drain(at.clone()).filter_map(|r| Some((r.key?, (r.top + r.off.v(t), r)))).collect();
        let mut before: Vec<Option<f32>> = vec![];
        let next: Vec<Row> = told.into_iter().map(|s| {
            let (y, mut r) = was.remove(&s.key).map_or_else(|| (None, Row { key: Some(s.key), high: Move::go(0.0, 1.0, 0.26, rise, t), ..Row::new(s.kind, SharedString::default()) }), |(y, r)| (Some(y), r));
            before.push(y);
            r.kind = s.kind;
            if r.text != s.text { (r.text, r.tones) = (s.text.into(), None); }
            r.span = s.span;
            let on = r.changed();
            if on { r.bad = s.kind == Kind::Goes; }
            r.tint.to(on as u8 as f32, 0.22, ease_out, t);
            r.side.to(on as u8 as f32, 0.22, ease_out, t);
            r.mark.to((s.kind == Kind::Marked || s.kind == Kind::Same && !over) as u8 as f32, 0.35, ease_out, t);
            r
        }).collect();
        let rows = at.start..at.start + next.len();
        self.rows.splice(at.start..at.start, next);
        self.layout(t);
        for (r, y) in self.rows[rows.clone()].iter_mut().zip(before) { if let Some(y) = y && (y - r.top).abs() > LINE * 0.6 { r.off = Move::go(y - r.top, 0.0, 0.3, rise, t); } }
        self.pen = pen.and_then(|(key, col)| Some((rows.start + self.rows[rows.clone()].iter().position(|r| r.key == Some(key))?, col)));
        let n = |k: Kind| self.rows[rows.clone()].iter().filter(|r| r.kind == k).count();
        let counts = (n(Kind::Comes), n(Kind::Goes));
        if let Some(z) = &mut self.zone { z.rows = rows; }
        counts
    }
    /// A new file only grows, so its lines are not looked at again.
    fn append(&mut self, shown: &str, over: bool, t: &mut Time) -> (usize, usize) {
        let mut at = self.eaten;
        for (n, line) in shown.get(at..).unwrap_or("").split('\n').enumerate() {
            if n > 0 { at += 1; }
            match self.rows.last_mut().filter(|_| n == 0) {
                Some(r) => if r.text != line { (r.text, r.tones) = (line.to_owned().into(), None); },
                None => { let mut r = Row::new(Kind::Comes, line.to_owned().into()); r.tint.to(1.0, 0.22, ease_out, t); r.side.to(1.0, 0.22, ease_out, t); self.rows.push(r); }
            }
            (self.eaten, at) = (at, at + line.len());
        }
        // The end of its last line is not another one.
        let ends = self.rows.len() > 1 && self.rows.last().is_some_and(|r| r.text.is_empty());
        if over && ends { self.rows.pop(); }
        let last = self.rows.len().saturating_sub(1);
        self.pen = (!over).then(|| (last, self.rows.get(last).map_or(0, |r| r.text.len())));
        self.zone = Some(Spot { rows: 0..self.rows.len(), before: String::new(), after: String::new() });
        self.layout(t);
        (self.rows.len() - (ends && !over) as usize, 0)
    }
    /// The change was told: what went closes, and what came is left with a sign at its side.
    pub fn settle(&mut self, t: &mut Time) {
        let rows = self.zone.take().map_or(0..0, |z| z.rows);
        for r in &mut self.rows[rows] {
            r.tint.to(0.0, 0.4, ease_out, t);
            r.mark.to(0.0, 0.2, ease_out, t);
            match r.kind { Kind::Goes => { r.high.to(0.0, 0.3, rise, t); r.kind = Kind::Gone; } Kind::Comes => { r.side.to(0.45, 0.4, ease_out, t); r.kind = Kind::Same; } _ => r.kind = Kind::Same }
            (r.key, r.span) = (None, None);
        }
        (self.pen, self.how, self.text, self.line, self.pace, self.bounds) = (None, How::Seek, None, self.y.x / LINE, 0.0, (0.0, f32::MAX));
        self.dim.to(0.0, 0.3, ease_out, t);
    }
    /// What goes under the light: the place in the middle, and the line being written when it does not fit whole.
    pub fn goal(&self) -> f32 {
        let zone = self.zone();
        let pen = self.pen.map(|(n, _)| &self.rows[n]);
        let (Some(first), Some(last)) = (zone.first(), zone.last()) else { return self.y.x };
        if self.how == How::Write { return (pen.unwrap_or(last).top + LINE * 1.5 - HIGH * (0.86 - ANCHOR)).max(HIGH * ANCHOR - LINE * 0.5); }
        let tall = last.top + LINE - first.top;
        match pen { Some(pen) if tall >= HIGH * 0.8 => pen.top + LINE, _ => first.top + tall.min(HIGH * 0.8) / 2.0 - HIGH * (0.5 - ANCHOR) }
    }
    /// Line by line at first, and all along once it has its pace. At the end it goes back up, as in a PDF.
    fn read(&mut self, dt: f32, t: &Time) -> f32 {
        let end = self.rows.len().saturating_sub(1) as f32;
        let (from, to) = (self.bounds.0.min(end), self.bounds.1.min(end));
        let top = if self.how == How::Seek { SEEK } else { mix(READ.0, READ.1, smooth((t.now - self.born - 0.4) / 3.0)) };
        let edge = 3.0f32.min((to - from) / 2.0);
        if self.line > to - edge { self.down = false; } else if self.line < from + edge { self.down = true; }
        self.pace += (top * if self.down { 1.0 } else { -1.0 } - self.pace) * (1.0 - (-dt / 0.16).exp());
        self.line = (self.line + self.pace * dt).clamp(from, to);
        let (n, f) = (self.line.floor(), self.line.fract());
        let steps = (1.0 - (self.pace.abs() - 12.0) / 12.0).clamp(0.0, 1.0);
        (n + mix(f, smooth(smooth(f)), steps) + 0.5) * LINE
    }
    pub fn step(&mut self, dt: f32, t: &Time, resting: bool) {
        self.sweep(t, false);
        self.layout(t);
        if !self.reads() { self.y.step(self.goal(), if self.how == How::Write { 0.3 } else { TRAVEL }, dt, t.still); }
        else if t.still { if self.y.x == 0.0 { self.y.x = HIGH * ANCHOR + self.bounds.0 * LINE; } }
        else if !resting && !self.rows.is_empty() { self.y = Spring { x: self.read(dt, t), speed: 0.0 }; }
        self.x.step(self.beside.max(0.0), 0.4, dt, t.still);
    }
    /// It is on its way to somewhere.
    pub fn moves(&self) -> bool { self.y.speed != 0.0 || self.x.speed != 0.0 || !self.reads() && self.y.x != self.goal() }
    #[cfg(test)]
    pub fn left(&self) -> String { self.rows.iter().filter(|r| !matches!(r.kind, Kind::Goes | Kind::Gone)).map(|r| r.text.as_ref()).collect::<Vec<_>>().join("\n") }
}
