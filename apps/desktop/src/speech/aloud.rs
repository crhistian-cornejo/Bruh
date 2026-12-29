//! What is being said in a live conversation, in one paragraph with the name of who says it. Its words come as those of an answer
//! of the chat: the same pace and the same focus.
use super::{blocks::{Line, Mark}, pick::Pick, reveal::{Reveal, Wake}, words::Words};
use gpui::*;
use std::{rc::Rc, time::Instant};

/// How many letters are seen at once. A longer turn goes on in another page, between words.
const PAGE: usize = 190;

pub struct Spoken {
    pub name: &'static str, pub text: String, reveal: Reveal, pick: Entity<Pick>,
    /// Which turn it is, to tell one from the next.
    pub turn: usize,
}
impl Spoken {
    pub fn new(cx: &mut App) -> Spoken { Spoken { name: "", text: String::new(), reveal: Reveal::new(""), pick: cx.new(|_| Pick::default()), turn: 0 } }
    /// Another one takes the word, or the same one begins again.
    pub fn begin(&mut self, name: &'static str) { (self.name, self.reveal) = (name, Reveal::new("")); self.text.clear(); self.turn += 1; }
    pub fn say(&mut self, text: &str) {
        self.text = text.trim_start().to_owned();
        self.reveal.receive(&self.text);
    }
    pub fn step(&mut self, still: bool, now: Instant) { if still { self.reveal = Reveal::new(&self.text) } else { self.reveal.step(now) } }
    pub fn busy(&self, now: Instant) -> bool { !self.reveal.buffer.drained() || self.reveal.front.moving(now) }
    /// The line as it is now, with what of it is still coming.
    pub fn line(&mut self, still: bool, now: Instant) -> (Rc<Line>, Option<Wake>) {
        let shown = self.reveal.buffer.visible.trim_end();
        let count = shown.chars().count();
        let from = bruh_voice::page(&self.text, PAGE, count).start.min(count);
        let mut text = format!("{}: ", self.name);
        let (named, head) = (text.len() - 1, text.chars().count());
        text.extend(shown.chars().skip(from).skip_while(|c| *c == ' '));
        let line = Line { text, marks: vec![(0..named, Mark { bold: true, ..Mark::default() })], ..Line::default() };
        let wake = if still { None } else { self.reveal.front.wake(0, count, true, now) };
        // The space that parts two pages is not drawn.
        let gone = from + usize::from(from > 0);
        (Rc::new(line), wake.map(|w| w.moved(gone, head)))
    }
    pub fn words(&self, line: Rc<Line>, wake: Option<Wake>) -> Words {
        let words = Words::new(line, self.pick.clone(), format!("en vivo {}", self.turn).into(), 0);
        match wake { Some(w) => words.wake(w), None => words }
    }
}
impl Wake {
    /// The same letters in a line that lost `gone` at its front and got `more` there, which are whole.
    fn moved(&self, gone: usize, more: usize) -> Wake {
        let to = |i: usize| i.saturating_sub(gone) + more;
        Wake(self.0.iter().filter(|m| m.to > gone).map(|m| super::reveal::Mark { from: to(m.from), to: to(m.to), age: m.age }).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::super::reveal::{Mark, Wake};
    #[test]
    fn the_name_is_whole_and_the_words_come_after_it() {
        let wake = Wake(vec![Mark { from: 0, to: 4, age: 0.0 }, Mark { from: 4, to: 9, age: 0.0 }].into());
        // «Tú: », and nothing gone.
        assert_eq!(wake.moved(0, 4), Wake(vec![Mark { from: 4, to: 8, age: 0.0 }, Mark { from: 8, to: 13, age: 0.0 }].into()));
        assert_eq!(wake.moved(0, 4).light(2), 1.0);
        // In the second page what is before it is not there.
        assert_eq!(wake.moved(5, 6), Wake(vec![Mark { from: 6, to: 10, age: 0.0 }].into()));
    }
}
