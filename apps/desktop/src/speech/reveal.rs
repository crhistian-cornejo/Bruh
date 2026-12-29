//! The words of an answer come out one by one, whatever the size of the pieces the model sends, and each arrives out of focus and
//! settles, as on the phone (`Arriving` in `mobile/Bruh/Views/Effects.swift`). Plain logic.
use std::{collections::HashMap, rc::Rc, time::{Duration, Instant}};

/// Where the link that begins at the first bracket of `text` starts and ends. With no end yet, it is still being written.
fn link(text: &str) -> Option<(usize, Option<usize>)> {
    let mut from = 0;
    while let Some(open) = text[from..].find('[').map(|i| from + i) {
        let line = &text[open..text[open..].find('\n').map_or(text.len(), |i| open + i)];
        let ends = open + line.len() == text.len();
        let start = if text[..open].ends_with('!') { open - 1 } else { open };
        match line.find(']') {
            None if ends && line.len() < 120 => return Some((start, None)),
            Some(shut) => match line[shut + 1..].strip_prefix('(') {
                // The bracket has just closed: what comes next says whether it is one.
                None if ends && shut + 1 == line.len() => return Some((start, None)),
                Some(place) => match place.find([')', ' ']) {
                    Some(end) if place.as_bytes()[end] == b')' => return Some((start, Some(open + shut + 2 + end + 1))),
                    None if ends => return Some((start, None)),
                    _ => {}
                },
                _ => {}
            },
            _ => {}
        }
        from = open + 1;
    }
    None
}
/// What can be shown of a text that is still coming: a link comes whole or not at all, never its address letter by letter.
fn settled(text: &str) -> &str {
    let mut from = 0;
    while let Some((start, end)) = link(&text[from..]) { match end { Some(end) => from += end, None => return &text[..from + start] } }
    text
}

#[derive(Default)]
pub struct Buffer { pub visible: String, rest: String, step: usize, sent: usize }
impl Buffer {
    pub fn new(visible: &str) -> Buffer { Buffer { visible: visible.to_owned(), rest: String::new(), step: 1, sent: 0 } }
    pub fn receive(&mut self, snapshot: &str) {
        let snapshot = settled(snapshot);
        // A model can revise the end of a sentence. Keep the part already read.
        if !snapshot.starts_with(&self.visible) {
            let shared: usize = self.visible.chars().zip(snapshot.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
            self.visible.truncate(shared);
        }
        self.rest = snapshot[self.visible.len()..].to_owned();
        self.step = (self.rest.chars().count() + 51) / 52;
        self.step = self.step.max(2);
    }
    pub fn drained(&self) -> bool { self.rest.is_empty() }
    /// The time a word takes to be said is that of its letters, and a little more where the sentence rests.
    pub fn delay(&self) -> Duration {
        let ms = match self.visible.trim_end_matches(' ').chars().next_back() {
            Some(last) if self.step < 4 => (self.sent as u64 * 9).clamp(18, 90) + if last == '\n' || ".!?".contains(last) { 34 } else if ",;:".contains(last) { 12 } else { 0 },
            _ => 18,
        };
        Duration::from_millis(ms)
    }
    pub fn advance(&mut self) {
        if self.drained() { return; }
        let mut end = self.rest.char_indices().nth(self.step).map(|(i, _)| i).unwrap_or(self.rest.len());
        // A word goes out whole. One with no end in sight, as an address or a language without spaces, does not wait for it.
        let mut said = false;
        for (i, c) in self.rest.char_indices() {
            said |= !c.is_whitespace();
            if i >= end {
                let near = self.rest[end..].char_indices().take(24).skip_while(|(_, c)| !said && c.is_whitespace()).find(|(_, c)| c.is_whitespace()); 
                let tail = &self.rest[end..];
                // The last word has no space after it. Where words have none at all, it goes on in steps.
                end += near.map_or(if tail.chars().count() < 24 && tail.chars().all(|c| c < '\u{2E80}') { tail.len() } else { 0 }, |(i, _)| i);
                break;
            }
        }
        let mut from = 0;
        while let Some((start, Some(close))) = link(&self.rest[from..]) {
            if from + start >= end { break; }
            if from + close > end { end = from + close; }
            from += close;
        }
        self.sent = self.rest[..end].chars().count();
        self.visible.push_str(&self.rest[..end]);
        self.rest.drain(..end);
    }
}

/// What a word takes to settle, and how much later each letter starts than the one before it in the same arrival.
pub const LONG: f32 = 0.42;
const LATE: f32 = 0.004;

/// Some letters that came together: from which to which, and how long ago.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark { pub from: usize, pub to: usize, pub age: f32 }
impl Mark {
    fn long(&self) -> f32 { LONG + (self.to - self.from) as f32 * LATE }
}
/// The letters of a line that have not settled yet. What is before the first mark is whole.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wake(pub Rc<[Mark]>);
impl Wake {
    pub fn start(&self) -> usize { self.0.first().map_or(usize::MAX, |m| m.from) }
    /// From nothing to settled, the letter `i`.
    pub fn light(&self, i: usize) -> f32 {
        if i < self.start() { return 1.0; }
        self.0.iter().find(|m| i < m.to).map_or(0.0, |m| ((m.age - i.saturating_sub(m.from) as f32 * LATE) / LONG).clamp(0.0, 1.0))
    }
}
/// How many letters a line had at each moment some came.
#[derive(Default)]
struct Line { count: usize, came: Vec<(usize, usize, Instant)> }
impl Line {
    fn wake(&mut self, count: usize, now: Instant) -> Option<Wake> {
        // A model can revise the end of a line: what is left of it was already read.
        if count < self.count { self.came.retain_mut(|(from, to, _)| { *to = (*to).min(count); from < to }); }
        if count > self.count { self.came.push((self.count, count, now)); }
        self.count = count;
        let mark = |&(from, to, at): &(usize, usize, Instant)| Mark { from, to, age: now.saturating_duration_since(at).as_secs_f32() };
        // Only from the front, so that what is before the first one is always whole.
        while self.came.first().is_some_and(|c| { let m = mark(c); m.age >= m.long() }) { self.came.remove(0); }
        (!self.came.is_empty()).then(|| Wake(self.came.iter().map(mark).collect()))
    }
}
/// The lines that are coming in. The one before goes on settling after the next has begun.
#[derive(Default)]
pub struct Front { lines: HashMap<usize, Line>, until: Option<Instant> }
impl Front {
    /// The letters still coming of the line at `block`; none when it is whole. Only the last one takes new ones.
    pub fn wake(&mut self, block: usize, count: usize, last: bool, now: Instant) -> Option<Wake> {
        if !last && !self.lines.contains_key(&block) { return None; }
        let wake = self.lines.entry(block).or_default().wake(count, now);
        if let Some(w) = &wake { let left = w.0.iter().map(|m| m.long() - m.age).fold(0.0, f32::max); self.until = self.until.max(Some(now + Duration::from_secs_f32(left.max(0.0)))); }
        else if !last { self.lines.remove(&block); }
        wake
    }
    pub fn moving(&self, now: Instant) -> bool { self.until.is_some_and(|t| now < t) }
}

/// One turn being written.
pub struct Reveal {
    pub buffer: Buffer, pub front: Front, next: Instant, target: String,
    /// The model finished: what is left drains, and once its last word settles the answer is whole.
    pub ended: bool, done: Option<Instant>,
}
impl Reveal {
    pub fn new(visible: &str) -> Reveal { Reveal { buffer: Buffer::new(visible), front: Front::default(), next: Instant::now(), target: visible.to_owned(), ended: false, done: None } }
    pub fn receive(&mut self, text: &str) {
        if text == self.target { return; }
        self.target = text.to_owned();
        self.buffer.receive(text);
        self.done = None;
    }
    pub fn step(&mut self, now: Instant) {
        // A window that was hidden catches up without doing thousands of steps.
        if now.saturating_duration_since(self.next) > Duration::from_millis(400) { self.next = now; }
        for _ in 0..24 {
            if self.buffer.drained() || now < self.next { break; }
            self.buffer.advance();
            self.next += self.buffer.delay();
        }
        if self.ended && self.buffer.drained() && self.done.is_none() { self.done = Some(now); }
    }
    pub fn ready(&self, now: Instant) -> bool { self.done.is_some_and(|d| now.saturating_duration_since(d) >= Duration::from_millis(125)) && !self.front.moving(now) }
    /// Something is still to be shown, so another frame is wanted.
    pub fn busy(&self, now: Instant) -> bool { !self.buffer.drained() || self.front.moving(now) || (self.ended && !self.ready(now)) }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::{Buffer, Front, LONG, Reveal};
    use std::time::{Duration, Instant};

    #[test]
    fn steps_grow_with_the_burst_and_end_at_words() {
        let mut b = Buffer::new("");
        b.receive("Hola mundo, ¿qué tal estás?");
        b.advance();
        assert_eq!(b.visible, "Hola");
        assert_eq!(b.delay(), Duration::from_millis(36));
        // Never half a word.
        let mut all = vec![b.visible.clone()];
        while !b.drained() { b.advance(); all.push(b.visible.clone()); }
        assert_eq!(all, ["Hola", "Hola mundo,", "Hola mundo, ¿qué", "Hola mundo, ¿qué tal", "Hola mundo, ¿qué tal estás?"]);
        let mut b = Buffer::new("");
        b.receive(&"字".repeat(40));
        b.advance();
        assert!(b.visible.chars().count() < 6);
        b = Buffer::new("");
        b.receive("Hola mundo, ¿qué tal estás?");
        while !b.drained() { b.advance(); }
        assert_eq!(b.visible, "Hola mundo, ¿qué tal estás?");
        assert_eq!(b.delay(), Duration::from_millis(97));
        let long = "palabra ".repeat(1000);
        let mut b = Buffer::new("");
        b.receive(&long);
        let mut steps = 0;
        while !b.drained() { b.advance(); steps += 1; }
        assert!(steps <= 52 && b.visible == long, "{steps}");
    }
    #[test]
    fn a_link_comes_whole() {
        let whole = "Lo dice [p. 3](file:///una/ruta/larga/licencia.pdf#page=3) y ![foto](https://a.es/b.png), con a[0] = 1.";
        let mut b = Buffer::new("");
        // As a model sends it: in pieces that cut the link anywhere.
        for (i, _) in whole.char_indices().skip(1) {
            b.receive(&whole[..i]);
            b.advance();
            assert!(!b.visible.contains("[p. 3") || b.visible.contains("#page=3)"), "{}", b.visible);
            assert!(!b.visible.contains("[foto") || b.visible.contains("b.png)"), "{}", b.visible);
        }
        b.receive(whole);
        while !b.drained() { b.advance(); }
        assert_eq!(b.visible, whole);
    }
    #[test]
    fn a_revised_end_keeps_what_was_read() {
        let mut b = Buffer::new("Es azúl");
        b.receive("Es azul claro");
        assert_eq!(b.visible, "Es az");
    }
    #[test]
    fn each_word_settles_by_itself() {
        let (mut f, start) = (Front::default(), Instant::now());
        let at = |ms: u64| start + Duration::from_millis(ms);
        let w = f.wake(0, 4, true, at(0)).unwrap();
        assert_eq!((w.light(0), w.start()), (0.0, 0));
        let w = f.wake(0, 10, true, at(210)).unwrap();
        // The first word is half way, letter after letter, when the second comes.
        assert!((w.light(0) - 0.5).abs() < 0.01 && w.light(3) < w.light(0) && w.light(4) == 0.0);
        let w = f.wake(0, 10, true, at(500)).unwrap();
        assert!(w.start() == 4 && w.light(2) == 1.0 && w.light(5) > 0.5);
        // The next line has begun and this one goes on until it is whole.
        assert!(f.wake(1, 3, true, at(510)).is_some() && f.wake(0, 10, false, at(510)).is_some());
        assert!(f.wake(0, 10, false, at(700)).is_none() && f.wake(7, 10, false, at(700)).is_none());
        assert!(f.moving(at(700)) && !f.moving(at(510 + (LONG * 1000.0) as u64 + 20)));
        // Revised, it never goes past its end.
        let mut f = Front::default();
        f.wake(0, 20, true, at(0));
        assert_eq!(f.wake(0, 8, true, at(100)).unwrap().0.last().unwrap().to, 8);
    }
    #[test]
    fn it_is_whole_a_moment_after_it_ends() {
        let mut r = Reveal::new("");
        r.receive("uno dos tres cuatro cinco");
        let start = Instant::now() + Duration::from_millis(1);
        r.ended = true;
        for i in 0..60 { r.step(start + Duration::from_millis(i * 16)); }
        assert_eq!(r.buffer.visible, "uno dos tres cuatro cinco");
        assert!(r.ready(start + Duration::from_secs(2)) && !r.ready(start));
    }
}
