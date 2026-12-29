//! Words that come out one after another, as subtitles: at most two rows, and then a new page.
use std::ops::Range;

/// Letters a second. With many waiting it runs, so it never falls behind the voice.
fn pace(waiting: f64) -> f64 {
    (waiting * 3.2).max(48.0)
}

/// Where each page begins and ends, in letters and always between words. `room` is what fits in it.
pub fn pages(text: &str, room: usize) -> Vec<Range<usize>> {
    let (mut pages, mut start, mut at) = (Vec::new(), 0, 0);
    for word in text.split(' ') {
        let end = at + word.chars().count();
        if end - start > room && at > start {
            pages.push(start..at);
            start = at;
        }
        at = end + 1;
    }
    let count = text.chars().count();
    if start < count || pages.is_empty() {
        pages.push(start..count);
    }
    pages
}

/// The page that is seen once `shown` letters are out.
pub fn page(text: &str, room: usize, shown: usize) -> Range<usize> {
    let all = pages(text, room);
    all.iter().rev().find(|page| page.start < shown.max(1)).unwrap_or(&all[0]).clone()
}

/// How much of a line is out. The app keeps one for each card and moves it with every picture.
#[derive(Debug, Clone, Default)]
pub struct Reveal {
    text: String,
    shown: f64,
    last: Option<f64>,
}

impl Reveal {
    /// The newest letters, which are still appearing.
    pub const FRESH: usize = 9;
    pub const ROOM: usize = 66;

    /// The line as it is now. One that goes on keeps its place, and another one starts from nothing.
    pub fn set(&mut self, text: &str, now: f64) {
        if text == self.text {
            return;
        }
        let head: String = self.text.chars().take(12).collect();
        self.shown = if text.starts_with(&head) { self.shown.min(self.text.chars().count() as f64) } else { 0.0 };
        self.text = text.to_owned();
        self.last = Some(now);
    }
    fn goal(&self) -> f64 {
        (self.text.chars().count() + Self::FRESH) as f64
    }
    /// Nothing is moving, so there is nothing to draw again.
    pub fn done(&self) -> bool {
        self.shown >= self.goal()
    }
    pub fn step(&mut self, now: f64) {
        let step = (now - self.last.unwrap_or(now)).clamp(0.0, 0.05);
        self.last = Some(now);
        self.shown = self.goal().min(self.shown + step * pace(self.goal() - self.shown));
    }
    /// With reduced motion everything is there at once.
    pub fn finish(&mut self) {
        self.shown = self.goal();
    }
    /// The letters of the page and how solid each one is.
    pub fn letters(&self, room: usize) -> Vec<(char, f32)> {
        let count = self.text.chars().count().min(self.shown.ceil() as usize);
        let page = page(&self.text, room, count);
        let end = page.end.min(count.max(page.start));
        let solid = end.saturating_sub(Self::FRESH).max(page.start);
        let rows = self.text.chars().enumerate().skip(page.start).take(end - page.start);
        rows.map(|(i, letter)| (letter, if i < solid { 1.0 } else { ((self.shown - i as f64) / Self::FRESH as f64).clamp(0.08, 1.0) as f32 }))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const LONG: &str = "Para ver cuánto has usado de tu plan abre tu perfil, abajo a la izquierda, y entra en Configuración para ver los detalles.";

    /// Whole words, every letter once and never more than the room of two rows.
    #[test]
    fn pages_hold_whole_words() {
        let (pages, count) = (pages(LONG, 66), LONG.chars().count());
        assert!(pages.len() == 2 && pages.iter().all(|p| p.len() <= 67) && pages[0].start == 0 && pages[1].end == count);
        assert!(pages.windows(2).all(|p| p[0].end == p[1].start));
        assert!(page(LONG, 66, 5) == pages[0] && page(LONG, 66, count) == pages[1] && super::pages("", 66).len() == 1);
    }
    #[test]
    fn letters_come_out_and_catch_up() {
        let (mut reveal, mut now) = (Reveal::default(), 10.0);
        reveal.set("Hola, ¿qué tal?", now);
        assert!(reveal.letters(66).is_empty());
        for _ in 0..120 {
            now += 1.0 / 60.0;
            reveal.step(now);
        }
        assert!(reveal.done() && reveal.letters(66).iter().all(|l| l.1 == 1.0));
        // A line that grows keeps what is out, and a new one starts again.
        reveal.set("Hola, ¿qué tal? Bien.", now);
        assert_eq!(reveal.letters(66).len(), 15);
        reveal.set("Otra cosa", now);
        assert!(reveal.letters(66).is_empty());
        assert!(pace(1.0) == 48.0 && pace(100.0) == 320.0);
    }
}
