//! The steps of some work, going up as they come: each new one enters under the last and pushes the others, that fade until they
//! leave over the top. What a step sees or where it looks hangs from it while it is the last one, and goes up into its row with the
//! next. All of it is one movement (`rise`), whose goals are set here; each thing leaves from where it is seen, so a burst of steps
//! or a click half way never jumps. How each thing is drawn is in `belt/draw`.
use super::{rows::{Row, What}, sights::{self, FLIGHT, LATE, Rect, SHOW, THUMB}, swap::rise};
use crate::feel::{Moving, ease_in, ease_out, mix};
use bruh_core::webs::host;
use gpui::{Pixels, Point};
use std::{cell::Cell, collections::{HashMap, HashSet}, rc::Rc, time::{Duration, Instant}};
mod code;
mod draw;
mod race;
pub(super) use draw::{Hung, hangs, inside};

/// How tall a row is, how many are seen and how much of each, from the newest up.
pub(super) const ROW: f32 = 30.0;
const SEEN: usize = 3;
const TONE: [f32; SEEN] = [1.0, 0.62, 0.36];
/// Over the first row, and how tall is the line of the work, over all of them.
const TOP: f32 = 4.0;
pub(super) const HEAD: f32 = 28.0;
/// What the list shows once open; the ones before are asked for.
pub(super) const MOST: usize = 40;
/// Several steps can come at once: each waits for the one before to be on its way.
const APART: Duration = Duration::from_millis(130);
const HURRY: Duration = Duration::from_millis(60);
/// The same for the sites of a search.
const SITES: Duration = Duration::from_millis(120);
/// The least that a picture is seen large when another waits, and when many do.
const LOOK: (f32, f32) = (0.65, 0.3);
/// From how far below a picture comes.
const BELOW: f32 = 72.0;
/// The side of a site that hangs, and of one in a row or in a page; and how far each is from the next.
const SITE: (f32, f32) = (18.0, 14.0);
const NEXT: (f32, f32) = (14.0, 11.0);
/// How many sites fit in a row.
const FIT: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode { /** Going up. */ Live, /** All of them, as a list. */ Open, /** Folded into their line. */ Shut }

/// What is known of a row before placing it.
#[derive(Clone, Debug, Default)]
pub(super) struct Item {
    pub id: String,
    /// Only seen in the list: a thought is already told by the line.
    pub quiet: bool,
    /// Its pictures, how large each is seen, and whether it can be painted already.
    pub pictures: Vec<(String, (f32, f32), bool)>,
    /// It is about to bring one.
    pub waits: bool,
    pub sites: Vec<String>, pub pages: bool,
    /// How tall what hangs from it is, and the place of each of its sites there.
    pub hangs: f32, pub spots: Vec<(f32, f32)>,
    /// The room of what is open under it in the list.
    pub inside: Option<f32>,
    /// The code its steps read or change.
    pub codes: Vec<code::Held>,
    /// A command that is still going after a long while: what it is for, and when it began.
    pub long: Option<(String, f64)>,
}

struct Tile { site: String, born: Instant, from: Option<((f32, f32, f32), Instant)>, last: (f32, f32, f32) }
struct Line { y: Moving, light: Moving, haze: Moving, lit: Moving, /** The room of its thumbnail. */ slot: Moving, /** The one of the bars of its changes. */ mini: Moving, /** What hangs from it: there, or in its row. */ up: Moving, here: Moving, inside: Moving, tall: Rc<Cell<f32>>, /** Where its sites or its bars go, from its left. */ gap: Rc<Cell<f32>>, tiles: Vec<Tile>, next: Instant }
struct Print { came: Option<Instant>, small: Moving, light: Moving, stage: Rect, last: Rect, /** On its way to the pile, or in it. */ gone: Option<(Instant, Rect)> }
struct Front { picture: String, row: String, since: Instant, full: usize }

pub(super) struct Belt {
    /// The turn or the message it belongs to. Two that saw the same one would each pull it to a side.
    pub by: String,
    mode: Mode, since: Instant,
    born: HashMap<String, Instant>, next: Instant,
    lines: HashMap<String, Line>, prints: HashMap<String, Print>, passed: HashSet<String>, front: Option<Front>,
    high: Moving, card: Moving,
    /// The code of the step in course, under the rows.
    pub code: code::Stage,
    /// How wide it is, and where it and its pile are in the window, as last drawn.
    pub wide: Rc<Cell<f32>>, pub base: Rc<Cell<Point<Pixels>>>, pub heap: Rc<Cell<Point<Pixels>>>,
    /// What its line said while it worked, for what it says next to take its place.
    pub said: Option<String>, pub counted: Option<String>, pub shape: super::matrix::Shape,
    /// Since when the work is over, for its line to change even if its steps had folded before.
    pub rested: Option<Instant>,
    /// The list says how long each step took, at its end.
    pub timed: bool,
    /// Something is still to happen, so another frame is wanted.
    stirs: bool,
}

fn go(m: &mut Moving, goal: f32, seconds: f32, ease: fn(f32) -> f32, still: bool) { if still { m.jump(goal) } else { m.ease(goal, seconds, ease) } }
/// Goes a little past its place and comes back, for what pops in.
pub(super) fn pop(t: f32) -> f32 { let u = t.clamp(0.0, 1.0) - 1.0; 1.0 + 2.2 * u * u * u + 1.2 * u * u }

impl Belt {
    /// `mode` is the one it is first seen in. What is already there of a work in course is in its place, without coming in.
    pub fn new(by: &str, mode: Mode, items: &[Item]) -> Belt {
        let now = Instant::now();
        let long_ago = now.checked_sub(Duration::from_secs(60)).unwrap_or(now);
        let there = items.iter().filter(|i| !i.quiet).count();
        // Of a list that opens all are there; of a work, all but a first one that has just begun.
        let old = |_: &Item| mode != Mode::Live || there > 1;
        let born: HashMap<String, Instant> = items.iter().filter(|i| old(i)).map(|i| (i.id.clone(), long_ago)).collect();
        let passed = if born.is_empty() { HashSet::new() } else { let all: Vec<&String> = items.iter().flat_map(|i| i.pictures.iter().map(|p| &p.0)).collect(); all.iter().take(all.len().saturating_sub(1)).map(|k| (*k).clone()).collect() };
        Belt {
            by: by.into(), mode: if mode == Mode::Open { Mode::Shut } else { mode }, since: now, born, next: now, lines: HashMap::new(), prints: HashMap::new(), passed, front: None,
            high: Moving::new(0.0), card: Moving::new(0.0), code: code::Stage::new(items, mode != Mode::Live || there > 1), wide: Rc::default(), base: Rc::default(), heap: Rc::default(), said: None, counted: None, shape: Default::default(), rested: None, timed: false, stirs: false,
        }
    }
    /// How long ago it changed the way it is seen.
    pub fn since(&self) -> f32 { self.since.elapsed().as_secs_f32() }
    pub fn stirs(&self) -> bool { self.stirs }
    /// How much shorter it is still to get.
    pub fn folds(&self) -> f32 { (self.high.value() - self.high.goal()).max(0.0) }
    /// Folded and still: nothing of it is left to draw.
    pub fn over(&self) -> bool { self.mode == Mode::Shut && !self.stirs && self.since() > 0.6 && !self.resting() }
    /// The work ended a moment ago, and its line is still changing.
    pub fn resting(&self) -> bool { self.rested.is_some_and(|at| at.elapsed().as_secs_f32() < 0.75) }
    /// Whether a picture is on its way to the pile.
    pub fn flies(&self, picture: &str, now: Instant) -> bool { self.prints.get(picture).and_then(|p| p.gone).is_some_and(|(at, _)| now < at + Duration::from_secs_f32(FLIGHT)) }
    /// The ones that are in the pile or on their way.
    pub fn piled(&self, picture: &str) -> bool { self.prints.get(picture).is_none_or(|p| p.gone.is_some()) && self.passed.contains(picture) }
    /// How many of the sites of a search have come into sight.
    pub fn found(&self, row: &str, now: Instant) -> usize { self.lines.get(row).map_or(0, |l| l.tiles.iter().filter(|t| t.born <= now).count()) }

    /// Sets where everything goes. `all` shows the whole of a long list. Returns the ones of the list, and how many are not in it.
    pub fn place(&mut self, items: &[Item], mode: Mode, all: bool, still: bool) -> (Vec<usize>, usize) {
        let now = Instant::now();
        if self.mode != mode { (self.mode, self.since) = (mode, now); }
        let mut stirs = false;
        let last = self.tells(items, mode, still);
        let may = &items[..items.len().min(last.saturating_add(1))];
        // One after the other, and faster when many wait.
        let waiting = may.iter().filter(|i| self.born.get(&i.id).is_none_or(|b| *b > now)).count();
        for item in may {
            if self.born.contains_key(&item.id) { continue; }
            let at = if item.quiet || still { now } else { let at = now.max(self.next); self.next = at + if waiting > 4 { HURRY } else { APART }; at };
            self.born.insert(item.id.clone(), at);
        }
        let seen: Vec<usize> = (0..may.len()).filter(|i| self.born[&items[*i].id] <= now).collect();
        stirs |= seen.len() < may.len();
        let belt: Vec<usize> = seen.iter().copied().filter(|i| !items[*i].quiet).collect();
        let (n, full) = (belt.len(), belt.len().min(SEEN));

        stirs |= self.look(items, &belt, full, mode, now);
        stirs |= self.codes(items, &belt, full, mode, still, now);

        // The rows.
        let hidden = if mode == Mode::Open && !all { seen.len().saturating_sub(MOST) } else { 0 };
        let listed: Vec<usize> = if mode == Mode::Open { seen[hidden..].to_vec() } else { belt.clone() };
        let mut at = TOP + if hidden > 0 { 26.0 } else { 0.0 };
        for &i in &listed {
            let item = &items[i];
            // Counted among the ones that go up; a thought has the place of the one after it.
            let age = n.saturating_sub(1).saturating_sub(belt.partition_point(|b| *b < i).min(n.saturating_sub(1)));
            let slot = full as f32 - 1.0 - age as f32;
            let folded = slot.max(0.0) * 9.0 - 8.0;
            let (y, light, haze) = match mode {
                Mode::Open => { let y = at; at += ROW + item.inside.map_or(0.0, |h| h + 14.0); (y, 1.0, 0.0) }
                Mode::Live => (slot.max(-1.0) * ROW, TONE.get(age).copied().unwrap_or(0.0), if age < SEEN { 0.0 } else { 1.5 }),
                Mode::Shut => (folded, 0.0, 3.0),
            };
            // One that left long ago is not kept.
            if mode != Mode::Open && !self.lines.contains_key(&item.id) && (mode == Mode::Shut || age > SEEN) { continue; }
            let fresh = now.saturating_duration_since(self.born[&item.id]) < Duration::from_secs(1);
            let line = self.lines.entry(item.id.clone()).or_insert_with(|| {
                let (from, seen, soft) = match mode {
                    _ if still => (y, light, 0.0),
                    Mode::Live if fresh => (y + ROW, 0.0, 3.5),
                    Mode::Open => (if item.quiet { y } else { folded }, 0.0, 3.0),
                    _ => (y, light, 0.0),
                };
                Line { y: Moving::new(from), light: Moving::new(seen), haze: Moving::new(soft), lit: Moving::new(if fresh { 0.0 } else { (age == 0) as u8 as f32 }), slot: Moving::new(0.0), mini: Moving::new(0.0), up: Moving::new(if age == 0 { 0.0 } else { 1.0 }), here: Moving::new(0.0), inside: Moving::new(0.0), tall: Rc::default(), gap: Rc::new(Cell::new(-1.0)), tiles: vec![], next: now }
            });
            let shut = mode == Mode::Shut;
            go(&mut line.y, y, if shut { 0.26 } else { 0.52 }, if shut { ease_in } else { rise }, still);
            go(&mut line.light, light, if shut { 0.17 } else { 0.36 }, if shut { ease_in } else { ease_out }, still);
            go(&mut line.haze, haze, if shut { 0.22 } else { 0.42 }, if shut { ease_in } else { ease_out }, still);
            let front = mode == Mode::Live && age == 0;
            go(&mut line.lit, if front { 1.0 } else { 0.0 }, 0.32, ease_out, still);
            go(&mut line.up, if front { 0.0 } else { 1.0 }, 0.52, rise, still);
            go(&mut line.here, if front { 1.0 } else { 0.0 }, if front { 0.36 } else { 0.15 }, if front { ease_out } else { ease_in }, still);
            go(&mut line.inside, if mode == Mode::Open && item.inside.is_some() { 1.0 } else { 0.0 }, 0.52, rise, still);
            let small = item.pictures.last().is_some_and(|p| self.passed.contains(&p.0) || mode == Mode::Open) && item.inside.is_none();
            go(&mut line.slot, if small { 1.0 } else { 0.0 }, 0.52, rise, still);
            go(&mut line.mini, if mode != Mode::Open && self.code.barred(&item.id) { 1.0 } else { 0.0 }, 0.3, rise, still);
            stirs |= [&line.y, &line.light, &line.haze, &line.lit, &line.up, &line.here, &line.inside, &line.slot, &line.mini].iter().any(|m| m.moving());
        }
        if mode != Mode::Open { let there: HashSet<&str> = belt.iter().map(|i| items[*i].id.as_str()).collect(); self.lines.retain(|id, l| there.contains(id.as_str()) && (l.light.goal() > 0.0 || l.light.moving() || l.y.moving())); }

        stirs |= self.sites(items, &listed, mode, still, now);
        stirs |= self.pictures(items, &belt, mode, full, still, now);

        let last = belt.last().map(|i| &items[*i]);
        let high = match mode {
            Mode::Open => at + 12.0,
            Mode::Live if n > 0 => full as f32 * ROW + 6.0 + if self.front.is_some() { SHOW + 12.0 } else if self.code.open() { code::TALL + 12.0 } else { last.map_or(0.0, |l| if l.hangs > 0.0 { l.hangs + 4.0 } else { 0.0 }) },
            _ => 0.0,
        };
        go(&mut self.high, high, 0.52, rise, still);
        go(&mut self.card, if mode == Mode::Open { 1.0 } else { 0.0 }, 0.2, ease_out, still);
        self.stirs = stirs || self.high.moving() || self.card.moving() || self.since() < 0.6;
        (listed, hidden)
    }

    /// Which picture is seen large: the last one, and the one before while it is being opened, so there is never an empty frame.
    /// Several that come at once are seen one after the other.
    fn look(&mut self, items: &[Item], belt: &[usize], full: usize, mode: Mode, now: Instant) -> bool {
        let ready: Vec<(usize, &String)> = belt.iter().enumerate().flat_map(|(n, i)| items[*i].pictures.iter().filter(|p| p.2).map(move |p| (n, &p.0))).collect();
        if mode != Mode::Live { self.passed.extend(ready.iter().map(|r| r.1.clone())); if mode == Mode::Shut { self.passed.extend(items.iter().flat_map(|i| i.pictures.iter().map(|p| p.0.clone()))); } self.front = None; return false; }
        // Nothing but looking comes after it.
        let looks = |n: usize| belt[n + 1..].iter().all(|i| items[*i].waits || !items[*i].pictures.is_empty());
        for (n, key) in &ready { if !looks(*n) && self.front.as_ref().is_none_or(|f| f.picture != **key) { self.passed.insert((*key).clone()); } }
        let queue: Vec<&(usize, &String)> = ready.iter().filter(|r| !self.passed.contains(r.1) && self.front.as_ref().is_none_or(|f| f.picture != *r.1)).collect();
        let next = queue.first().map(|r| Front { picture: r.1.clone(), row: items[belt[r.0]].id.clone(), since: now, full });
        let Some(front) = &self.front else { self.front = next; return self.front.is_some(); };
        let at = belt.iter().position(|i| items[*i].id == front.row);
        // Until the three rows are there it gives its place to the new one: otherwise it would have to go down.
        let stays = at.is_some_and(|n| n + 1 == belt.len() || full == front.full && looks(n));
        let long = (now - front.since).as_secs_f32();
        let goes = if next.is_some() { !stays || long >= if queue.len() > 3 { LOOK.1 } else { LOOK.0 } } else { !stays && (full != front.full || long >= LOOK.1) };
        if goes { self.passed.insert(front.picture.clone()); self.front = next; return true; }
        next.is_some() || !stays
    }

    /// The sites of each search and the pages it reads: how they come, and where they come from.
    fn sites(&mut self, items: &[Item], listed: &[usize], mode: Mode, still: bool, now: Instant) -> bool {
        let mut stirs = false;
        for &i in listed {
            let item = &items[i];
            if item.sites.is_empty() { continue; }
            for site in &item.sites {
                if self.lines.get(&item.id).is_none_or(|l| l.tiles.iter().any(|t| t.site == *site)) { continue; }
                // The ones it reads come out of the ones it found.
                let from = if item.pages && mode == Mode::Live { items[..i].iter().rev().find_map(|o| self.lines.get(&o.id)?.tiles.iter().find(|t| host(&t.site) == host(site)).map(|t| t.last)) } else { None };
                let fresh = mode == Mode::Live && !still;
                let line = self.lines.get_mut(&item.id).unwrap();
                let born = if fresh && !item.pages { let at = now.max(line.next); line.next = at + SITES; at } else if fresh && from.is_none() { now } else { now.checked_sub(Duration::from_secs(9)).unwrap_or(now) };
                line.tiles.push(Tile { site: site.clone(), born, from: from.map(|f| (f, now)), last: (0.0, 0.0, 0.0) });
            }
            if let Some(line) = self.lines.get(&item.id) { stirs |= line.tiles.iter().any(|t| now < t.born + Duration::from_millis(400) || t.from.is_some_and(|f| now < f.1 + Duration::from_millis(520))); }
        }
        stirs
    }

    fn pictures(&mut self, items: &[Item], belt: &[usize], mode: Mode, full: usize, still: bool, now: Instant) -> bool {
        let (mut stirs, mut leaving) = (false, 0);
        for (n, i) in belt.iter().enumerate() {
            let (item, age) = (&items[*i], belt.len() - 1 - n);
            for (k, (key, (w, h), ready)) in item.pictures.iter().enumerate() {
                let front = self.front.as_ref().is_some_and(|f| f.picture == *key);
                let passed = self.passed.contains(key);
                // It waits for its turn, or to be read.
                if !front && !passed { stirs |= !ready && mode == Mode::Live; continue; }
                let last = k + 1 == item.pictures.len();
                let y = self.lines.get(&item.id).map_or(-ROW, |l| l.y.value());
                let row = (6.0, TOP + y + 6.0, THUMB.0, THUMB.1);
                let first = !self.prints.contains_key(key);
                let p = self.prints.entry(key.clone()).or_insert_with(|| Print { came: (front && !still).then_some(now), small: Moving::new(if front { 0.0 } else { 1.0 }), light: Moving::new(if front { 1.0 } else { 0.0 }), stage: row, last: row, gone: None });
                if front { p.stage = (0.0, TOP + full as f32 * ROW + 6.0, *w, *h); }
                go(&mut p.small, if front { 0.0 } else { 1.0 }, 0.52, rise, still);
                let seen = match mode { Mode::Open => last as u8 as f32, Mode::Live if front => 1.0, Mode::Live if last && age < SEEN => (TONE[age] + 0.2).min(1.0), _ => 0.0 };
                go(&mut p.light, seen, 0.32, ease_out, still);
                // What leaves over the top, or stops being the one of its row, goes to the pile from where it is seen.
                if p.gone.is_none() && !front && mode != Mode::Open && (mode == Mode::Shut || age >= SEEN || !last) {
                    // One that was never drawn is already there.
                    let at = if still || first && age >= SEEN && mode == Mode::Live { now.checked_sub(Duration::from_secs(9)).unwrap_or(now) } else { now + Duration::from_secs_f32(LATE * leaving as f32) };
                    leaving += 1;
                    p.gone = Some((at, p.last));
                }
                stirs |= p.small.moving() || p.light.moving() || p.came.is_some_and(|c| now < c + Duration::from_millis(520)) || p.gone.is_some_and(|g| now < g.0 + Duration::from_secs_f32(FLIGHT));
            }
        }
        stirs
    }

    /// Where a site is seen now: hanging from its step, or in its row.
    fn site(&self, item: &Item, line: &Line, at: usize, below: f32, now: Instant) -> (f32, f32, f32) {
        let up = line.up.value();
        let hung = item.spots.get(at).map_or((0.0, below), |s| (s.0, below + s.1));
        let row = (line.gap.get().max(0.0) + at as f32 * NEXT.1, TOP + line.y.value() + 8.0);
        let to = (mix(hung.0, row.0, up), mix(hung.1, row.1, up), mix(if item.pages { SITE.1 } else { SITE.0 }, SITE.1, up));
        match line.tiles[at].from { Some((from, when)) => { let t = rise(((now - when).as_secs_f32() / 0.52).min(1.0)); (mix(from.0, to.0, t), mix(from.1, to.1, t), mix(from.2, to.2, t)) } None => to }
    }
    /// Where a picture is seen now, how round it is, and how much of its arrival is left, from 1 to 0.
    fn picture(&self, p: &Print, line: Option<&Line>, open: Option<(f32, f32)>, now: Instant) -> (Rect, f32, f32) {
        let y = line.map_or(-ROW, |l| l.y.value());
        let (small, wide) = (p.small.value(), line.map_or(0.0, |l| l.inside.value()));
        let blend = |a: Rect, b: Rect, t: f32| (mix(a.0, b.0, t), mix(a.1, b.1, t), mix(a.2, b.2, t), mix(a.3, b.3, t));
        let row = (6.0, TOP + y + 6.0, THUMB.0, THUMB.1);
        let row = match open { Some((w, h)) => blend(row, (6.0, TOP + y + 35.0, w, h), wide), None => row };
        let mut at = blend(p.stage, row, small);
        let t = p.came.map_or(1.0, |c| ((now - c).as_secs_f32() / 0.52).min(1.0));
        at.1 += BELOW * (1.0 - rise(t));
        (at, mix(12.0, mix(5.0, 12.0, if open.is_some() { wide } else { 0.0 }), small), 1.0 - t)
    }
}

/// The command of a row that has been going for a long while: what it is for, and since when.
pub(super) fn long(row: &Row) -> Option<(String, f64)> { row.steps.iter().find(|s| row.what == What::Run && s.running && s.began > 0.0 && bruh_core::model::now() - s.began > race::LONG).map(|s| (row.name(), s.began)) }
/// What a row needs to be placed, but for what has to be measured.
pub(super) fn item(row: &Row, wide: f32, shown: impl Fn(&str) -> bool) -> Item {
    Item {
        codes: row.steps.iter().flat_map(|s| code::Held::of(s)).collect(),
        long: long(row),
        id: row.id().to_owned(), quiet: row.what == What::Think, waits: row.steps.iter().any(|s| super::rows::awaits(s)), pages: row.what == What::Pages,
        pictures: row.steps.iter().flat_map(|s| sights::of(std::slice::from_ref(*s)).map(|(key, p)| (key, sights::large(p, wide), shown(&p.path))).collect::<Vec<_>>()).collect(),
        sites: if matches!(row.what, What::Web | What::Pages) { row.sites() } else { vec![] }, ..Item::default()
    }
}

#[cfg(test)]
mod tests {
    use super::{Belt, HEAD, Item, Mode, ROW, SEEN, TOP, pop};
    use crate::speech::sights::SHOW;
    use std::time::Duration;
    fn plain(id: &str) -> Item { Item { id: id.into(), ..Item::default() } }
    fn look(id: &str, ready: bool) -> Item { Item { pictures: vec![(format!("p{id}"), (261.0, 156.0), ready)], ..plain(id) } }
    /// As if a moment went by: what waited for its turn has had it.
    fn later(b: &mut Belt) { for at in b.born.values_mut() { *at = at.checked_sub(Duration::from_secs(5)).unwrap(); } b.next = b.next.checked_sub(Duration::from_secs(5)).unwrap(); if let Some(f) = &mut b.front { f.since = f.since.checked_sub(Duration::from_secs(5)).unwrap(); } }
    fn goals(b: &Belt, items: &[Item]) -> Vec<(f32, f32)> { items.iter().filter_map(|i| b.lines.get(&i.id)).map(|l| (l.y.goal(), l.light.goal())).collect() }

    #[test]
    fn the_first_is_under_its_line_and_from_the_third_they_push() {
        let mut all = vec![plain("a")];
        let mut b = Belt::new("t", Mode::Live, &all);
        b.place(&all, Mode::Live, false, false);
        // No gap: the first one is at the top, and it comes from below.
        assert_eq!((goals(&b, &all), b.high.goal()), (vec![(0.0, 1.0)], ROW + 6.0));
        assert!(b.lines["a"].y.value() > ROW * 0.6);
        for id in ["b", "c"] { all.push(plain(id)); later(&mut b); b.place(&all, Mode::Live, false, false); later(&mut b); }
        assert_eq!((goals(&b, &all), b.high.goal()), (vec![(0.0, 0.36), (ROW, 0.62), (2.0 * ROW, 1.0)], 3.0 * ROW + 6.0));
        all.push(plain("d"));
        b.place(&all, Mode::Live, false, false);
        // All go up one place together, and the room is the same.
        assert_eq!((goals(&b, &all), b.high.goal()), (vec![(-ROW, 0.0), (0.0, 0.36), (ROW, 0.62), (2.0 * ROW, 1.0)], 3.0 * ROW + 6.0));
    }
    #[test]
    fn a_row_never_goes_down_while_it_works() {
        let mut all: Vec<Item> = vec![];
        let mut b = Belt::new("t", Mode::Live, &all);
        let mut before = std::collections::HashMap::new();
        for n in 0..9 {
            all.push(plain(&n.to_string()));
            b.place(&all, Mode::Live, false, false);
            later(&mut b);
            b.place(&all, Mode::Live, false, false);
            for (id, l) in &b.lines { let was = before.insert(id.clone(), l.y.goal()); assert!(was.is_none_or(|w| l.y.goal() <= w), "{id}"); }
            assert!(b.lines.values().filter(|l| l.light.goal() > 0.0).count() == (n + 1).min(SEEN));
        }
    }
    #[test]
    fn a_burst_comes_one_by_one() {
        let all: Vec<Item> = ["a", "b", "c"].map(plain).into();
        let mut b = Belt::new("t", Mode::Live, &all[..1]);
        b.place(&all[..1], Mode::Live, false, false);
        b.place(&all, Mode::Live, false, false);
        assert!(b.lines.len() == 1 && b.stirs());
        later(&mut b);
        b.place(&all, Mode::Live, false, false);
        assert_eq!(b.lines.len(), 3);
        // Work that was already going when it is first seen is in its place.
        let mut b = Belt::new("t", Mode::Live, &all);
        b.place(&all, Mode::Live, false, false);
        assert!(b.lines.values().all(|l| !l.y.moving() && !l.light.moving()));
    }
    #[test]
    fn a_picture_is_seen_large_and_goes_up_with_the_next_step() {
        let mut all = vec![plain("a"), plain("b"), look("c", false)];
        let mut b = Belt::new("t", Mode::Live, &all[..1]);
        for n in 1..=3 { b.place(&all[..n], Mode::Live, false, false); later(&mut b); }
        b.place(&all, Mode::Live, false, false);
        assert!(b.front.is_none() && b.prints.is_empty());
        all[2] = look("c", true);
        b.place(&all, Mode::Live, false, false);
        assert_eq!((b.front.as_ref().map(|f| f.picture.as_str()), b.high.goal(), b.prints["pc"].stage.1), (Some("pc"), 3.0 * ROW + 6.0 + SHOW + 12.0, TOP + 3.0 * ROW + 6.0));
        // The next one is being opened: there is no empty frame meanwhile.
        all.push(Item { waits: true, ..plain("d") });
        b.place(&all, Mode::Live, false, false); later(&mut b); b.place(&all, Mode::Live, false, false);
        assert!(b.front.as_ref().is_some_and(|f| f.picture == "pc"));
        all[3] = look("d", true);
        b.place(&all, Mode::Live, false, false);
        assert!(b.front.as_ref().is_some_and(|f| f.picture == "pd") && b.prints["pc"].small.goal() == 1.0 && b.prints["pc"].gone.is_none());
        // Something else comes: it goes up into its row at once, and to the pile when its row leaves.
        for id in ["e", "f", "g"] { all.push(plain(id)); b.place(&all, Mode::Live, false, false); later(&mut b); b.place(&all, Mode::Live, false, false); later(&mut b); }
        assert!(b.front.is_none() && b.prints["pc"].gone.is_some() && b.prints["pd"].gone.is_some() && b.piled("pc"));
        assert_eq!(b.high.goal(), 3.0 * ROW + 6.0);
    }
    #[test]
    fn it_gives_its_place_until_the_three_are_there() {
        let mut all = vec![look("a", true)];
        let mut b = Belt::new("t", Mode::Live, &all);
        b.place(&all, Mode::Live, false, false);
        assert_eq!(b.prints["pa"].stage.1, TOP + ROW + 6.0);
        all.push(Item { waits: true, ..plain("b") });
        later(&mut b);
        b.place(&all, Mode::Live, false, false);
        // Staying large, the new row would push it down.
        assert!(b.front.is_none() && b.prints["pa"].small.goal() == 1.0);
    }
    #[test]
    fn folded_and_open_leave_from_what_is_seen() {
        let mut all = vec![plain("a"), look("b", true), Item { quiet: true, ..plain("t") }, plain("c")];
        let mut b = Belt::new("t", Mode::Live, &all);
        b.place(&all, Mode::Live, false, false);
        let (listed, hidden) = b.place(&all, Mode::Open, false, false);
        // The thought is only in the list.
        assert_eq!((listed.len(), hidden, b.high.goal()), (4, 0, TOP + 4.0 * ROW + 12.0));
        all[0].inside = Some(50.0);
        b.place(&all, Mode::Open, false, false);
        assert_eq!(b.lines["b"].y.goal(), TOP + ROW + 64.0);
        b.place(&all, Mode::Shut, false, false);
        assert!(b.high.goal() == 0.0 && b.lines.values().all(|l| l.light.goal() == 0.0) && b.piled("pb") && b.prints["pb"].gone.is_some());
        // Who asked for less motion sees where it ends.
        b.place(&all, Mode::Open, false, true);
        assert!(!b.high.moving() && b.lines.values().all(|l| l.light.value() == 1.0));
    }
    #[test]
    fn a_long_list_shows_its_end() {
        let all: Vec<Item> = (0..60).map(|n| plain(&n.to_string())).collect();
        let mut b = Belt::new("t", Mode::Open, &all);
        assert_eq!({ let (l, h) = b.place(&all, Mode::Open, false, false); (l.len(), h) }, (40, 20));
        assert_eq!(b.place(&all, Mode::Open, true, false).0.len(), 60);
    }
    #[test]
    fn what_it_reads_comes_out_of_what_it_found() {
        let site = |s: &str| format!("https://{s}/");
        let found = Item { sites: ["a.com", "b.com", "c.com"].map(site).into(), spots: vec![(70.0, 3.0), (84.0, 3.0), (98.0, 3.0)], hangs: 24.0, ..plain("s") };
        let mut b = Belt::new("t", Mode::Live, std::slice::from_ref(&found));
        b.place(std::slice::from_ref(&found), Mode::Live, false, false);
        // One by one, and it counts the ones in sight.
        assert_eq!((b.found("s", std::time::Instant::now()), b.high.goal()), (1, ROW + 6.0 + 28.0));
        b.lines.get_mut("s").unwrap().tiles[1].last = (84.0, 40.0, 18.0);
        let read = Item { sites: vec![site("b.com")], pages: true, spots: vec![(36.0, 5.0)], hangs: 30.0, ..plain("r") };
        later(&mut b);
        b.place(&[found, read], Mode::Live, false, false);
        assert_eq!(b.lines["r"].tiles[0].from.map(|f| f.0), Some((84.0, 40.0, 18.0)));
        assert_eq!((b.lines["s"].up.goal(), b.lines["r"].up.goal()), (1.0, 0.0));
    }
    #[test]
    fn what_pops_ends_in_its_place() { assert!((pop(1.0) - 1.0).abs() < 1e-6 && pop(0.8) > 1.0 && HEAD > 0.0); }
}
