//! The code some work has in its hands, as it happens: a file goes by under the light that reads it, stops where it changes, and the
//! change is written there as fast as it comes. Going on to something else, its lines leave as thin bars for who shows them to put in
//! their place, and the same file waits for its next change.
//!
//! Some tell a change letter by letter and others all at once when it is over, often several together. What comes whole is written in
//! the time its author takes to think of the next thing, one after the other (`WHOLE`), and the more that wait the faster it goes.
//!
//! The scene lives with whoever tells it things and is never waited for: when there is too much to catch up with, or it is all over,
//! what was still to be written is there at once. It is told all it knows each time (`Scene::tell`), and only what is new counts. `LiveCode` paints it, and only what it
//! paints is drawn again as it moves. With less motion each thing is seen where it ends.
use crate::{beat, motion::{curve, ease_in_out, ease_out}, spark, theme::Look};
use bruh_code::Tone;
use gpui::{prelude::*, *};
use std::{cell::RefCell, collections::HashSet, ops::Range, path::Path, rc::Rc, sync::Arc, time::Instant};
mod diff;
mod paint;
mod reel;
pub use paint::band;
use reel::{Move, Reel, Time};

/// How tall a line is, and all of it.
pub const LINE: f32 = 18.0;
pub const HIGH: f32 = 11.0 * LINE;
/// What the name of the file takes, over the code.
pub const HEAD: f32 = 30.0;
/// The most that is waited for the place to be in sight before writing in it.
const HOLD: f32 = 0.2;
/// How far behind what comes it writes, and the least letters a second.
const BEHIND: f32 = 0.07;
const LEAST: f32 = 240.0;
/// Between two changes that came together.
const REST: f32 = 0.35;
/// What a change that came whole takes to be written, by how long it is: the least, the most, and letters a second between them.
const WHOLE: (f32, f32, f32) = (0.32, 0.85, 420.0);
/// How long it is seen before the next takes its place: alone, and when others wait.
const STAY: (f32, f32) = (0.4, 0.16);
/// How many may wait for their turn. With more, the first are there at once.
const LINE_UP: usize = 4;
/// With no more news than this the light goes out.
const LONG: f32 = 90.0;
/// How many bars leave from one change.
const BARS: usize = 4;
fn rise(t: f32) -> f32 { curve(0.22, 1.0, 0.36, 1.0)(t) }

/// A tab has no place in a line painted letter by letter.
fn plain(text: &str) -> String { text.replace('\r', "").replace('\t', "    ") }
type Inked = Arc<Vec<(Range<usize>, Tone)>>;
/// A file, read and with its colours: made once and away from the window.
pub struct Page { lines: Vec<(SharedString, Inked)>, language: &'static str }
impl Page {
    pub fn read(path: &str, text: &str) -> Page {
        let (text, language) = (plain(text), bruh_code::language(Path::new(path)).unwrap_or(""));
        let text = text.strip_suffix('\n').unwrap_or(&text);
        let lines: Vec<&str> = text.split('\n').collect();
        let tones = bruh_code::column(lines.iter().map(|l| Some(Some(*l))), language);
        Page { lines: lines.into_iter().map(|l| l.to_owned().into()).zip(tones.into_iter().map(Arc::new)).collect(), language }
    }
}
/// What is known of the file a step has in its hands.
#[derive(Clone)]
pub enum Sheet { /** It is being read. */ Waits, /** It is not there, or is not text. */ Missing, Here(Arc<Page>) }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hands { Reads { from: usize, lines: Option<usize> }, Edits, /** All of it is new. */ Writes }
/// One place that changes. Until it is `known`, `old` is only the beginning of what was there.
#[derive(Clone, Copy)]
pub struct Piece<'a> { pub old: &'a str, pub new: &'a str, pub known: bool }
/// A step, as far as it is known.
pub struct Told<'a> { pub id: &'a str, pub path: &'a str, pub hands: Hands, pub pieces: Vec<Piece<'a>>, /** Nothing more of it is to come. */ pub over: bool, pub failed: bool, pub sheet: Sheet }

/// A line that leaves for the row of its step: from where it is seen, and what it is there, from 0 to 1.
pub struct Bar { pub step: String, pub bad: bool, /** Its row, from the corner of the scene. */ pub top: f32, pub x: f32, pub wide: f32, /** After the one before. */ pub late: f32 }

struct Own { old: String, new: String, known: bool, /** As they came, to know if there is more. */ raw: (usize, usize) }
/// The step in course. Its changes are written one after the other.
struct Now { id: String, hands: Hands, pieces: Vec<Own>, at: usize, shown: f32, whole: bool, failed: bool, /** When the one in course ended. */ closed: Option<f32>, /** Letters a second, of one that came whole. */ pace: Option<f32>, counts: Vec<(usize, usize)>, counted: usize, /** The file in sight was read for it, and not for one before. */ fresh: bool, lost: Lost }
/// What it changes is not in the file in sight: someone else changed it since it was read, so it is read again.
#[derive(Clone, Copy, PartialEq)]
enum Lost { No, Yes, /** Who shows it was told. */ Said }

#[derive(Default)]
pub struct Scene {
    time: Time, last: Option<Instant>, news: f32,
    reel: Option<Reel>, leaving: Vec<Reel>, now: Option<Now>,
    done: HashSet<String>, bars: Vec<Bar>,
    /// How many steps wait for the one in course to be seen, and whether it is all to be told again once it was.
    line: usize, due: bool, hurry: bool,
    /// The language of the file, for what is written in it.
    language: &'static str,
}
impl Scene {
    /// What these steps did was already seen by nobody: it does not happen again.
    pub fn after<'a>(done: impl IntoIterator<Item = &'a str>) -> Scene { Scene { done: done.into_iter().map(str::to_owned).collect(), ..Scene::default() } }
    /// Whether it needs the file of a step to go on: not if it was over, or if it is the one in sight and its place is there.
    pub fn wants(&self, id: &str, path: &str, hands: Hands) -> bool { self.lost() && self.now.as_ref().is_some_and(|n| n.id == id) || hands != Hands::Writes && !self.done.contains(id) && self.now.as_ref().is_none_or(|n| n.id != id) && self.reel.as_ref().is_none_or(|r| r.path != path) }
    /// It waits for the file to be read again.
    fn lost(&self) -> bool { self.now.as_ref().is_some_and(|n| n.lost != Lost::No && !n.failed) }
    /// There is something in sight.
    pub fn open(&self) -> bool { self.reel.is_some() }
    /// The file in sight, and what is being done to it. Nothing more is being done once its step ended.
    pub fn file(&self) -> Option<(&str, Option<Hands>)> { self.reel.as_ref().map(|r| (r.path.as_str(), self.now.as_ref().filter(|n| !n.failed).map(|n| n.hands))) }
    /// How many lines came and went so far in the step in course.
    pub fn count(&self, id: &str) -> Option<(usize, usize)> { self.now.as_ref().filter(|n| n.id == id).map(Now::count).filter(|c| *c != (0, 0)) }
    /// It is still writing what it knows of a step.
    pub fn busy(&self, id: &str) -> bool { self.now.as_ref().is_some_and(|n| n.id == id) && self.writes() }
    /// It was written, and another one came.
    pub fn past(&self, id: &str) -> bool { self.done.contains(id) }
    /// The step being written, when others wait for it to be seen.
    pub fn first(&self) -> Option<&str> { self.now.as_ref().filter(|_| self.line > 0).map(|n| n.id.as_str()) }
    /// One that waits for its turn.
    pub fn waits(&self, id: &str) -> bool { self.line > 0 && !self.done.contains(id) && self.now.as_ref().is_none_or(|n| n.id != id) }
    /// It is all over, or nobody sees it: nothing waits the next time it is told.
    pub fn hurry(&mut self) { self.hurry = true; }
    /// The lines that left since it was asked.
    pub fn left(&mut self) -> Vec<Bar> { std::mem::take(&mut self.bars) }
    /// Whether it still has to be painted again.
    pub fn stirs(&self) -> bool {
        self.due || self.time.now < self.time.until || !self.leaving.is_empty() || self.writes()
            || self.reel.as_ref().is_some_and(|r| if r.reads() { !self.time.still && self.time.now < self.news + LONG } else { r.moves() })
    }
    /// It has letters to write, or another place to go to.
    fn writes(&self) -> bool { self.now.as_ref().is_some_and(|n| !n.failed && n.pieces.get(n.at).is_some_and(|p| match n.closed { None => n.shown < p.new.len() as f32 || n.done(), Some(_) => n.at + 1 < n.pieces.len() })) }
    /// The change in course came whole and has not been seen yet: what comes after it can wait a moment.
    fn plays(&self) -> bool {
        let Some(n) = self.now.as_ref().filter(|n| !n.failed && !self.time.still && !self.hurry && self.line <= LINE_UP && n.lost == Lost::No) else { return false };
        let Some(p) = n.pieces.get(n.at).filter(|p| p.known && n.done()) else { return false };
        // One that was coming letter by letter was already seen.
        if n.pace.is_none() && n.shown > 0.0 { return false; }
        n.closed.is_none_or(|at| n.at + 1 < n.pieces.len() || self.time.now < at + if self.line > 0 { STAY.1 } else { STAY.0 }) && (!p.old.is_empty() || !p.new.is_empty())
    }

    /// All that is known of the steps with code, in order. `shut` when what is being done now has none.
    pub fn tell(&mut self, all: &[Told], shut: bool, still: bool) {
        self.time.still = still;
        self.tick(Instant::now());
        let mut waits = false;
        (self.line, self.due) = (0, false);
        let left: Vec<&Told> = all.iter().filter(|t| !self.done.contains(t.id)).collect();
        for (n, told) in left.iter().enumerate() {
            if self.now.as_ref().is_none_or(|n| n.id != told.id) {
                self.line = left.len() - n;
                if self.plays() { (waits, self.due) = (true, true); break; }
                self.line -= 1;
                // Until its file is there, what was before it stays in sight.
                if matches!(told.sheet, Sheet::Waits) && self.wants(told.id, told.path, told.hands) { waits = true; break; }
                self.finish();
                self.begin(told);
            }
            self.hear(told);
            if self.lost() && !self.found(&told.sheet) { (self.line, waits) = (left.len() - n - 1, true); break; }
        }
        if shut && !waits { if self.plays() { self.due = true; } else { self.finish(); self.show(None); } }
        self.hurry = false;
    }
    /// The file came again, or it will not: what it changes goes where it can. With no time to wait, neither does it.
    fn found(&mut self, sheet: &Sheet) -> bool {
        if matches!(sheet, Sheet::Waits) && !self.hurry { return false; }
        if let (Sheet::Here(page), Some(reel)) = (sheet, &mut self.reel) { reel.again(page, &mut self.time); }
        if let Some(now) = &mut self.now { (now.fresh, now.lost) = (true, Lost::No); }
        self.place();
        true
    }
    fn begin(&mut self, told: &Told) {
        let t = &mut self.time;
        self.news = t.now;
        let same = self.reel.as_ref().is_some_and(|r| r.path == told.path);
        let page = match &told.sheet { Sheet::Here(p) => Some(p.clone()), _ => None };
        self.language = page.as_ref().map_or_else(|| bruh_code::language(Path::new(told.path)).unwrap_or(""), |p| p.language);
        match told.hands {
            // The same file goes on from where it was.
            Hands::Edits if same => { let r = self.reel.as_mut().unwrap(); r.settle(t); r.light.to(1.0, 0.25, ease_out, t); }
            Hands::Edits => { let r = Reel::new(told.path, page.as_deref(), reel::How::Seek, t); self.show(Some(r)); }
            Hands::Writes => { let r = Reel::new(told.path, None, reel::How::Write, t); self.show(Some(r)); }
            Hands::Reads { from, lines } if page.is_some() => { let r = Reel::new(told.path, page.as_deref(), reel::How::Read, t).between(from, lines); self.show(Some(r)); }
            Hands::Reads { .. } if same => {}
            Hands::Reads { .. } => self.show(None),
        }
        self.now = Some(Now { id: told.id.into(), hands: told.hands, pieces: vec![], at: 0, shown: 0.0, whole: false, failed: false, closed: None, pace: None, counts: vec![], counted: 0, fresh: !same || told.hands != Hands::Edits, lost: Lost::No });
    }
    fn show(&mut self, reel: Option<Reel>) {
        if let Some(mut old) = self.reel.take() { old.gone.to(1.0, 0.12, ease_out, &mut self.time); self.leaving.push(old); }
        self.reel = reel;
        if !self.leaving.is_empty() && let Some(new) = &mut self.reel { new.come = Move::go(0.0, 1.0, 0.46, |t| rise((t - 0.15) / 0.85), &mut self.time); }
    }
    fn hear(&mut self, told: &Told) {
        let (Some(now), Some(reel)) = (&mut self.now, &mut self.reel) else { return };
        let t = &mut self.time;
        for (n, p) in told.pieces.iter().enumerate() {
            let raw = (p.old.len(), p.new.len());
            if now.pieces.get(n).is_some_and(|o| o.raw == raw && o.known == p.known) { continue; }
            let own = Own { old: plain(p.old), new: plain(p.new), known: p.known, raw };
            if n < now.pieces.len() { now.pieces[n] = own; } else { now.pieces.push(own); }
            self.news = t.now;
        }
        if now.whole != told.over { (now.whole, self.news) = (told.over, t.now); }
        if told.failed && !now.failed {
            // It was not done: what was there is there.
            now.failed = true;
            if let Some(p) = now.pieces.get(now.at).filter(|_| reel.changes() && now.hands == Hands::Edits) { reel.write(&p.old, &p.old, true, t); reel.pen = None; }
            now.counts.clear();
            if now.hands != Hands::Edits { self.show(None); return; }
        }
        self.place();
    }
    /// Finds where the change in course goes, with what is known of it.
    fn place(&mut self) -> bool {
        let (Some(now), Some(reel)) = (&mut self.now, &mut self.reel) else { return false };
        if now.hands == Hands::Writes || now.shown > 0.0 { return true; }
        let done = now.done();
        let Some(p) = now.pieces.get(now.at).filter(|_| now.hands == Hands::Edits && !now.failed) else { return false };
        if reel.changes() && p.known { let there = reel.locate(&p.old, true, None, &mut self.time); return there || reel.changes(); }
        if !reel.locate(&p.old, p.known, done.then_some(p.new.as_str()), &mut self.time) {
            if p.known && !now.fresh && !p.old.trim().is_empty() { if now.lost == Lost::No { now.lost = Lost::Yes; } return false; }
            if done { reel.only(&p.old, &mut self.time); }
        }
        p.known && reel.changes()
    }
    /// Another step comes, or it is all over: what was left to write is there now, and its lines go.
    fn finish(&mut self) {
        let Some(mut now) = self.now.take() else { return };
        // There is no time left to read its file again.
        (now.whole, now.fresh, now.lost) = (true, true, Lost::No);
        self.done.insert(now.id.clone());
        if now.failed || self.reel.is_none() { return; }
        for at in now.at..now.pieces.len() {
            if at > now.at { self.reel.as_mut().unwrap().settle(&mut self.time); now.shown = 0.0; }
            now.at = at;
            now.pieces[at].known = true;
            self.now = Some(now);
            self.place();
            now = self.now.take().unwrap();
            let (p, reel) = (&now.pieces[at], self.reel.as_mut().unwrap());
            reel.write(&p.old, &p.new, true, &mut self.time);
            reel.pen = None;
            self.leave(&now.id);
        }
    }
    /// The lines that changed leave for the row of their step.
    fn leave(&mut self, step: &str) {
        let Some(reel) = &self.reel else { return };
        let goal = reel.goal();
        // One that never came into sight leaves from where it would have been.
        let base = HIGH * reel::ANCHOR - if (reel.y.x - goal).abs() > HIGH / 2.0 { goal } else { reel.y.x };
        let all: Vec<&reel::Row> = reel.zone().iter().filter(|r| r.changed() && !r.text.trim().is_empty()).collect();
        let some: Vec<&&reel::Row> = if all.len() > BARS { (0..BARS).map(|i| &all[(i as f32 * (all.len() - 1) as f32 / (BARS - 1) as f32).round() as usize]).collect() } else { all.iter().collect() };
        for (n, r) in some.into_iter().enumerate() {
            let (long, pad) = (r.text.chars().count(), r.text.chars().take_while(|c| *c == ' ').count());
            self.bars.push(Bar { step: step.into(), bad: r.bad, top: (r.top + base).clamp(0.0, HIGH - LINE), x: (pad as f32 / 40.0).min(0.5), wide: ((long - pad) as f32 / 64.0).clamp(0.2, 1.0), late: n as f32 * 0.02 });
        }
    }

    /// Goes on until now. After a while without being painted it does not run to make up for it.
    fn tick(&mut self, now: Instant) {
        let mut left = self.last.replace(now).map_or(0.0, |l| (now - l).as_secs_f32()).min(0.25);
        while left > 0.0 { let dt = left.min(1.0 / 30.0); left -= dt; self.advance(dt); }
    }
    fn advance(&mut self, dt: f32) {
        self.time.now += dt;
        let t = self.time;
        self.leaving.retain(|r| !r.gone.over(&t));
        let resting = t.now >= self.news + LONG;
        let Some(reel) = &mut self.reel else { return };
        if resting { reel.light.to(0.0, 0.5, ease_in_out, &mut self.time); }
        reel.step(dt, &t, resting);
        if self.writes() && self.place() { self.write(dt); }
        let writing = self.now.as_ref().is_some_and(|n| n.closed.is_none() && n.pieces.get(n.at).is_some_and(|p| n.shown > 0.0 && n.shown < p.new.len() as f32));
        if let Some(reel) = &mut self.reel { reel.tail.to(if writing { 0.5 } else { 0.0 }, 0.3, ease_out, &mut self.time); }
    }
    fn write(&mut self, dt: f32) {
        let t = &mut self.time;
        let (Some(now), Some(reel)) = (&mut self.now, &mut self.reel) else { return };
        if let Some(closed) = now.closed {
            let rest = if self.line > 0 { STAY.1 } else { REST };
            if t.now < closed + rest && !t.still { t.until = t.until.max(closed + rest); return; }
            let id = now.id.clone();
            (now.at, now.shown, now.closed, now.pace) = (now.at + 1, 0.0, None, None);
            self.leave(&id);
            if let Some(reel) = &mut self.reel { reel.settle(&mut self.time); }
            self.place();
            return;
        }
        // An instant for the place to be in sight, and then it makes up for it: the further behind it is, the faster it goes.
        let near = now.hands == Hands::Writes || t.still || (reel.y.x - reel.goal()).abs() < LINE * 2.0 || t.now - reel.found > HOLD;
        if !near { return; }
        let done = now.done();
        let p = &now.pieces[now.at];
        let (long, was) = (p.new.len(), now.shown as usize);
        if now.shown == 0.0 && done && !t.still {
            // What it begins with that was already there is not written again.
            let same: usize = p.old.chars().zip(p.new.chars()).take_while(|(a, b)| a == b).map(|(c, _)| c.len_utf8()).sum();
            let rest = (long - same) as f32;
            now.pace = Some((rest / ((rest / WHOLE.2).clamp(WHOLE.0, WHOLE.1) / (1.0 + self.line as f32 / 2.0))).max(1.0));
            now.shown = same as f32;
        }
        let fast = now.pace.unwrap_or_else(|| ((long as f32 - now.shown) / BEHIND).max(LEAST));
        now.shown = if t.still { long as f32 } else { (now.shown + fast * dt).min(long as f32) };
        let mut to = now.shown as usize;
        while !p.new.is_char_boundary(to) { to -= 1; }
        let over = done && to == long;
        if to != was || over {
            let count = reel.write(&p.old, &p.new[..to], over, t);
            now.counts.resize(now.at + 1, (0, 0));
            now.counts[now.at] = count;
        }
        if over { now.closed = Some(t.now); }
    }
}
impl Now {
    /// Nothing more of the change in course is to come.
    fn done(&self) -> bool { self.whole || self.pieces.len() > self.at + 1 }
    fn count(&self) -> (usize, usize) { self.counts.iter().fold((0, 0), |a, c| (a.0 + c.0, a.1 + c.1)) }
}

/// The colour of each tone, as whoever shows it paints code.
pub type Tones = fn(Tone, &App) -> Hsla;
/// Where a scene is seen: as wide as its place and as tall as it is told, to open and close it.
#[derive(IntoElement)]
pub struct LiveCode { scene: Rc<RefCell<Scene>>, high: f32, seen: f32, light: Option<Hsla>, tones: Tones, font: SharedString, head: Option<AnyElement> }
impl LiveCode {
    pub fn new(scene: &Rc<RefCell<Scene>>) -> LiveCode { LiveCode { scene: scene.clone(), high: HIGH, seen: 1.0, light: None, tones: |tone, cx| { let l = Look::of(cx); bruh_code::hex(tone, l.paper.l < 0.5).map_or(l.soft, |c| rgb(c).into()) }, font: "Menlo".into(), head: None } }
    /// What goes over the code, `HEAD` tall: which file it is. It counts in how tall the whole is.
    pub fn head(mut self, head: impl IntoElement) -> LiveCode { self.head = Some(head.into_any_element()); self }
    /// How much of it is open, and how much of it is seen.
    pub fn open(mut self, high: f32, seen: f32) -> LiveCode { (self.high, self.seen) = (high, seen); self }
    /// The colour of what reads and writes.
    pub fn light(mut self, light: Hsla) -> LiveCode { self.light = Some(light); self }
    pub fn tones(mut self, tones: Tones) -> LiveCode { self.tones = tones; self }
    pub fn font(mut self, font: impl Into<SharedString>) -> LiveCode { self.font = font.into(); self }
}
impl RenderOnce for LiveCode {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (l, column) = (Look::of(cx), window.current_view());
        let light = self.light.unwrap_or_else(|| rgb(if l.paper.l < 0.5 { 0x9a98ff } else { 0x6a66ea }).into());
        let (scene, inks) = (self.scene, paint::Inks { look: l, light, tones: self.tones, font: self.font, roof: if self.head.is_some() { HEAD } else { 0.0 } });
        div().w_full().h(px(self.high)).opacity(self.seen).rounded(px(paint::ROUND)).bg(l.sheet).overflow_hidden().children(self.head.map(|h| div().w_full().h(px(HEAD)).flex_none().border_b_1().border_color(l.ink.opacity(0.07)).child(h))).child(canvas(|_, _, _| {}, move |at, _, window, cx| {
            spark::paint(at, window, cx, move |at, window, cx| {
                let mut s = scene.borrow_mut();
                s.time.still = cx.reduce_motion();
                s.tick(Instant::now());
                s.draw(at, &inks, window, cx);
                // Its count and its bars are in the row of its step, that is not drawn again with it.
                let count = s.now.as_ref().map_or(0, |n| { let c = n.count(); c.0 * 100_000 + c.1 });
                let counts = s.now.as_mut().is_some_and(|n| std::mem::replace(&mut n.counted, count) != count);
                let turn = s.due && !s.plays();
                if turn { s.due = false; }
                let lost = s.now.as_mut().is_some_and(|n| n.lost == Lost::Yes && { n.lost = Lost::Said; true });
                if turn || lost || counts || !s.bars.is_empty() { window.on_next_frame(move |_, cx| cx.notify(column)); }
                if s.stirs() { beat::step(window, cx); }
            });
        }).w_full().h(px(HIGH)))
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::{BARS, HIGH, Hands, LONG, Page, Piece, Scene, Sheet, Told};
    use std::sync::Arc;
    const EDITS: Hands = Hands::Edits;
    const READS: Hands = Hands::Reads { from: 0, lines: None };
    fn file() -> String { (0..300).map(|n| format!("fn number_{n}() {{\n\tlet a = {n};\n}}\n")).collect() }
    fn here(text: &str) -> Sheet { Sheet::Here(Arc::new(Page::read("/x/a.rs", text))) }
    fn step<'a>(id: &'a str, hands: Hands, pieces: &[(&'a str, &'a str, bool)], over: bool, text: &str) -> Told<'a> {
        Told { id, path: "/x/a.rs", hands, pieces: pieces.iter().map(|p| Piece { old: p.0, new: p.1, known: p.2 }).collect(), over, failed: false, sheet: here(text) }
    }
    /// As many seconds go by, and it is told whether it still moves.
    fn goes(s: &mut Scene, seconds: f32) -> bool { for _ in 0..(seconds * 60.0) as usize { s.advance(1.0 / 60.0); } s.stirs() }
    fn left(s: &Scene) -> String { s.reel.as_ref().unwrap().left() }
    fn plain(text: &str) -> String { super::plain(text.trim_end_matches('\n')) }

    /// Told again each time it asks for it, as whoever shows it does. How long until nothing waits.
    fn turns(s: &mut Scene, all: &[Told], shut: bool) -> f32 {
        for n in 0..600 { s.advance(1.0 / 60.0); if s.due && !s.plays() { s.tell(all, shut, false); } if !s.due && !s.stirs() { return n as f32 / 60.0; } }
        panic!("it never ends");
    }
    #[test]
    fn what_came_whole_is_seen_one_after_the_other() {
        let text = file();
        let all = [step("1", EDITS, &[("let a = 7;", "let b = 7;", true)], true, &text), step("2", EDITS, &[("let a = 9;", "let b = 9;", true), ("let a = 200;", "let b = 200;\nlet c;", true)], true, &text), step("3", EDITS, &[("let a = 12;", "x", true)], true, &text)];
        let mut s = Scene::default();
        s.tell(&all, false, false);
        // The first is written, and the others wait for their turn.
        assert!(!s.past("1") && s.first() == Some("1") && s.waits("2") && s.waits("3") && !s.waits("1") && s.count("1").is_none());
        goes(&mut s, 0.7);
        assert!(s.count("1") == Some((1, 1)) && s.left().is_empty());
        assert!((0.5..2.6).contains(&turns(&mut s, &all, false)));
        assert_eq!((s.first(), left(&s)), (None, plain(&text.replace("let a = 7;", "let b = 7;").replace("let a = 9;", "let b = 9;").replace("let a = 200;", "let b = 200;\nlet c;").replace("let a = 12;", "x"))));
        // Its author went on to something without code: what is half seen ends, and then it closes. When it is all over it does not wait.
        let mut s = Scene::default();
        s.tell(&all[..1], true, false);
        assert!(s.open());
        assert!(turns(&mut s, &all[..1], true) < 1.8 && !s.open() && s.left().len() == 2);
        for shut in [true, false] {
            let mut s = Scene::default();
            s.tell(&all, false, false);
            s.hurry();
            s.tell(&all, shut, false);
            let bars = s.left();
            assert_eq!((s.open(), s.first(), bars.iter().any(|b| b.step == "2")), (!shut, None, true));
        }
        // With less motion there is nothing to wait for.
        let mut s = Scene::default();
        s.tell(&all, false, true);
        assert!(s.first().is_none() && !s.due);
    }
    #[test]
    fn it_is_read_line_by_line_and_the_light_goes_out() {
        let mut s = Scene::default();
        s.tell(&[step("1", READS, &[], false, &file())], false, false);
        assert!(s.open() && goes(&mut s, 1.0));
        let y = s.reel.as_ref().unwrap().y.x;
        goes(&mut s, 1.0);
        assert!(s.reel.as_ref().unwrap().y.x > y);
        // Nothing more is heard: it rests, and asks for nothing.
        assert!(!goes(&mut s, LONG));
        // Some lines, and none of the others.
        let mut s = Scene::default();
        s.tell(&[step("1", Hands::Reads { from: 100, lines: Some(10) }, &[], false, &file())], false, false);
        for _ in 0..20 { goes(&mut s, 0.5); let line = s.reel.as_ref().unwrap().y.x / super::LINE; assert!((99.9..111.0).contains(&line), "{line}"); }
    }
    #[test]
    fn what_comes_letter_by_letter_ends_as_it_was_written() {
        let text = file();
        let (old, new) = ("fn number_150() {\n\tlet a = 150;\n}", "/// ñandú\nfn number_150() {\n\tlet a = 151;\n\ta\n}");
        let mut s = Scene::default();
        s.tell(&[step("1", READS, &[], true, &text)], false, false);
        goes(&mut s, 0.4);
        for n in 0..=old.len() { s.tell(&[step("2", EDITS, &[(&old[..n], "", false)], false, "")], false, false); goes(&mut s, 0.02); }
        assert!(s.reel.as_ref().unwrap().changes() && s.count("2").is_none());
        for n in (0..=new.len()).filter(|n| new.is_char_boundary(*n)) { s.tell(&[step("2", EDITS, &[(old, &new[..n], true)], false, "")], false, false); goes(&mut s, 0.02); }
        // It goes with what comes, and nothing waits for it.
        assert!(goes(&mut s, 0.2) || s.count("2") == Some((3, 1)));
        s.tell(&[step("2", EDITS, &[(old, new, true)], true, "")], false, false);
        assert!(!goes(&mut s, 1.0));
        assert_eq!((s.count("2"), left(&s)), (Some((3, 1)), plain(&text.replace(old, new))));
        // Written, its lines leave for its row, once.
        s.tell(&[step("2", EDITS, &[(old, new, true)], true, "")], true, false);
        let bars = s.left();
        assert!((1..=BARS).contains(&bars.len()) && bars.iter().any(|b| b.bad) && bars.iter().all(|b| b.step == "2" && (0.0..HIGH).contains(&b.top)));
        assert!(!s.open() && !goes(&mut s, 1.0));
        s.tell(&[step("2", EDITS, &[(old, new, true)], true, "")], true, false);
        assert!(s.left().is_empty() && !s.open());
    }
    #[test]
    fn a_burst_waits_for_nothing() {
        let text = file();
        let pairs: Vec<(String, String)> = (0..12).map(|n| (format!("let a = {};", n * 20), format!("let b = {};\n\tb", n * 20))).collect();
        let mut after = text.clone();
        let mut s = Scene::default();
        for (n, (old, new)) in pairs.iter().enumerate() {
            after = after.replacen(old.as_str(), new, 1);
            let ids: Vec<String> = (0..=n).map(|i| i.to_string()).collect();
            let all: Vec<Told> = ids.iter().zip(&pairs).map(|(id, p)| step(id, EDITS, &[(&p.0, &p.1, true)], true, &text)).collect();
            s.tell(&all, false, false);
            s.advance(1.0 / 60.0);
            // Only a few wait for their turn: the rest are there already.
            assert!(s.line <= super::LINE_UP);
        }
        let ids: Vec<String> = (0..12).map(|i| i.to_string()).collect();
        let told = || ids.iter().zip(&pairs).map(|(id, p)| step(id, EDITS, &[(&p.0, &p.1, true)], true, &text)).collect::<Vec<_>>();
        assert!(turns(&mut s, &told(), false) < 3.5);
        assert_eq!(left(&s), plain(&after));
        // Each one but the last, that is still in sight.
        assert_eq!(s.left().iter().map(|b| b.step.clone()).collect::<std::collections::HashSet<_>>().len(), 11);
    }
    #[test]
    fn several_places_of_one_change_go_one_after_the_other() {
        let text = file();
        let pieces = [("let a = 10;", "let a = 0;", true), ("let a = 200;", "", true), ("let a = 250;\n", "let c = 1;\n", true)];
        let after = pieces.iter().fold(text.clone(), |t, p| t.replacen(p.0, p.1, 1));
        for long in [0.05, 0.6, 9.0] {
            let mut s = Scene::default();
            s.tell(&[step("1", EDITS, &pieces, true, &text)], false, false);
            goes(&mut s, long);
            s.finish();
            assert!(!goes(&mut s, 1.0));
            assert_eq!(left(&s), plain(&after), "{long}");
        }
    }
    #[test]
    fn a_change_that_is_already_in_the_file_is_still_seen() {
        let (old, new) = ("let a = 40;", "let a = 40;\n\tlet b = 41;");
        let after = file().replace(old, new);
        let mut s = Scene::default();
        s.tell(&[step("1", EDITS, &[(old, new, true)], true, &after)], false, false);
        assert!(!goes(&mut s, 2.0));
        assert_eq!((left(&s), s.count("1")), (plain(&after), Some((1, 0))));
        // Nowhere in the file, or with no file: the change alone, with no numbers.
        for sheet in [here("nada"), Sheet::Missing] {
            let mut s = Scene::default();
            s.tell(&[Told { sheet, ..step("1", EDITS, &[("uno\ndos", "uno\ntres", true)], true, "") }], false, false);
            goes(&mut s, 2.0);
            assert_eq!((left(&s).as_str(), s.reel.as_ref().unwrap().numbered), ("uno\ntres", false));
        }
    }
    #[test]
    fn a_file_that_someone_else_changed_is_read_again() {
        let text = file();
        let one = || step("1", EDITS, &[("let a = 7;", "let b = 7;", true)], true, &text);
        // By then the second one is in the file too.
        let formatted = format!("// new\n{}", text.replace("let a = 7;", "let b = 7;").replace("let a = 9;", "let total = 10;"));
        let two = |sheet| Told { sheet, ..step("2", EDITS, &[("let total = 9;", "let total = 10;", true)], true, "") };
        let first = || { let mut s = Scene::default(); s.tell(&[one()], false, false); goes(&mut s, 2.0); assert!(!s.wants("2", "/x/a.rs", EDITS)); s };
        let mut s = first();
        s.tell(&[one(), two(Sheet::Waits)], false, false);
        // What was in sight stays there meanwhile, even when nothing else comes.
        s.tell(&[one(), two(Sheet::Waits)], true, false);
        assert!(s.open() && s.wants("2", "/x/a.rs", EDITS) && !s.wants("1", "/x/a.rs", EDITS) && s.count("2").is_none());
        s.tell(&[one(), two(here(&formatted))], false, false);
        assert!(!s.wants("2", "/x/a.rs", EDITS));
        assert!(!goes(&mut s, 2.0));
        assert_eq!((left(&s), s.count("2"), s.reel.as_ref().unwrap().numbered), (plain(&formatted), Some((1, 1)), true));
        // It is not there any more, or there is no time to wait for it: the change alone.
        for (sheet, hurry) in [(Sheet::Missing, false), (Sheet::Waits, true)] {
            let mut s = first();
            if hurry { s.hurry(); }
            s.tell(&[one(), two(sheet)], false, false);
            goes(&mut s, 2.0);
            assert_eq!((left(&s).as_str(), s.wants("2", "/x/a.rs", EDITS)), ("let total = 10;", false));
        }
        // All of them were replaced, and only the first was seen: the next change is of another.
        let text = "foo(1);\nbar();\nfoo(2);\n";
        let one = || step("1", EDITS, &[("foo", "qux", true)], true, text);
        let mut s = Scene::default();
        s.tell(&[one()], false, false);
        goes(&mut s, 2.0);
        let two = |sheet| Told { sheet, ..step("2", EDITS, &[("qux(2);", "qux(3);", true)], true, "") };
        s.tell(&[one(), two(Sheet::Waits)], false, false);
        s.tell(&[one(), two(here("qux(1);\nbar();\nqux(3);\n"))], false, false);
        goes(&mut s, 2.0);
        assert_eq!((left(&s).as_str(), s.reel.as_ref().unwrap().numbered), ("qux(1);\nbar();\nqux(3);", true));
    }
    #[test]
    fn a_new_file_is_written_from_its_first_line() {
        let new = "uno\n\ndos ñ\n  tres\n";
        let mut s = Scene::default();
        for n in (0..=new.len()).filter(|n| new.is_char_boundary(*n)) { s.tell(&[Told { sheet: Sheet::Missing, ..step("1", Hands::Writes, &[("", &new[..n], true)], false, "") }], false, false); goes(&mut s, 0.05); }
        s.tell(&[Told { sheet: Sheet::Missing, ..step("1", Hands::Writes, &[("", new, true)], true, "") }], false, false);
        assert!(!goes(&mut s, 1.0));
        assert_eq!((left(&s), s.count("1")), (plain(new), Some((4, 0))));
    }
    #[test]
    fn what_was_not_done_is_not_left_there() {
        let text = file();
        let told = |failed| Told { failed, ..step("1", EDITS, &[("let a = 7;", "let b = 7;", true)], true, &text) };
        let mut s = Scene::default();
        s.tell(&[told(false)], false, false);
        goes(&mut s, 1.0);
        s.tell(&[told(true)], false, false);
        assert!(!goes(&mut s, 1.0));
        assert_eq!((left(&s), s.count("1")), (plain(&text), None));
        s.tell(&[told(true)], true, false);
        assert!(s.left().is_empty());
    }
    #[test]
    fn it_waits_for_its_file_and_not_for_its_movement() {
        let text = file();
        let told = |sheet| Told { sheet, ..step("1", EDITS, &[("let a = 7;", "let b = 7;", true)], true, "") };
        let mut s = Scene::default();
        s.tell(&[told(Sheet::Waits)], false, false);
        assert!(!s.open() && s.wants("1", "/x/a.rs", EDITS));
        // With less motion it is at its end at once.
        s.tell(&[told(here(&text))], false, true);
        s.advance(0.02); s.advance(0.02);
        assert!(!s.wants("1", "/x/a.rs", EDITS) && s.count("1") == Some((1, 1)));
        s.advance(0.02);
        assert!(!s.stirs());
        // What was over before anyone looked does not happen again.
        let mut s = Scene::after(["1"]);
        s.tell(&[told(here(&text))], false, false);
        assert!(!s.open());
    }
}
