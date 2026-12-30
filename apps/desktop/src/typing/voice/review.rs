//! Keep the recogniser's words separate from the suggested draft. A partial can revise any suffix.
use super::project::{Project, Vocabulary};
use crate::room::Room;
use bruh_voice::technical::{self, Term};
use gpui::*;
use std::{ops::Range, time::Duration};

#[derive(Default)]
pub struct Review {
    pub(super) vocabulary: Vocabulary,
    pub(super) raw: String,
    pub(super) terms: Vec<Term>,
    pub(super) original: bool,
    rejected: Vec<Term>,
    loading: Option<Task<()>>,
    files: Vec<Task<()>>,
}

impl Review {
    /// An explicitly spoken file that was not open may have the parameters in the next words.
    pub fn listen(&mut self, raw: &str, cx: &mut Context<Room>) {
        self.hear(raw);
        for term in &self.terms {
            if self.files.len() >= 4 { break; }
            if term.kind != technical::Kind::File { continue; }
            let Some((root, path)) = self.vocabulary.named(&term.text) else { continue };
            self.files.push(cx.spawn(async move |this, cx| {
                let read = cx.background_executor().spawn(async move {
                    let text = super::project::contents(&root, &path)?;
                    let mut names = Vocabulary::default();
                    names.declarations(&path, &text);
                    Some(names)
                }).await;
                let Some(found) = read else { return };
                let _ = this.update(cx, |room, cx| {
                    let review = &mut room.parts.typing.review;
                    review.vocabulary.names.extend(found.names);
                    review.vocabulary.sources.extend(found.sources);
                    review.terms = technical::terms(&review.raw, &review.vocabulary.names);
                    cx.notify();
                });
            }));
        }
    }

    fn hear(&mut self, raw: &str) {
        if raw == self.raw { return; }
        self.raw = raw.to_owned();
        self.terms = technical::terms(raw, &self.vocabulary.names);
    }

    pub(super) fn choose(&mut self, term: &Term, keep: bool) {
        if !self.terms.contains(term) { return; }
        if keep { self.original = false; }
        self.rejected.retain(|old| old != term);
        if !keep { self.rejected.push(term.clone()); }
    }

    pub(super) fn suggested(&self, term: &Term) -> bool {
        !self.original && !self.rejected.contains(term)
    }

    /// The ranges in the display string correspond to the terms in their original order.
    pub(super) fn preview(&self) -> (String, Vec<Range<usize>>) {
        let (mut text, mut ranges, mut from) = (String::new(), Vec::new(), 0);
        for term in &self.terms {
            text.push_str(&self.raw[from..term.range.start]);
            let at = text.len();
            text.push_str(if self.suggested(term) { &term.text } else { &self.raw[term.range.clone()] });
            ranges.push(at..text.len());
            from = term.range.end;
        }
        text.push_str(&self.raw[from..]);
        (text, ranges)
    }

    /// The words to write and, in them, where each suggested term is.
    pub fn finish(mut self, final_text: &str) -> (String, Vec<(Range<usize>, technical::Kind)>) {
        self.hear(final_text);
        let (text, ranges) = self.preview();
        let chips = ranges.into_iter().zip(&self.terms).filter(|(_, t)| self.suggested(t)).map(|(r, t)| (r, t.kind)).collect();
        (text, chips)
    }
}

pub fn start(room: &mut Room, cx: &mut Context<Room>) {
    if room.parts.typing.review.loading.take().is_some() { return; }
    room.parts.typing.review = Review::default();
    let Some(project) = Project::here(room, cx) else {
        let vocabulary = Vocabulary::chat(room);
        room.body.voice().dictate_with(vocabulary.hints());
        room.parts.typing.review.vocabulary = vocabulary;
        return;
    };
    let chat = room.chat.clone();
    let folder = super::super::folder_of(room);
    room.parts.typing.review.loading = Some(cx.spawn(async move |this, cx| {
        let read = cx.background_executor().spawn(async move { project.read() });
        // A network drive must not hold up the first word. Late names can still help with the transcript.
        let limit = cx.background_executor().timer(Duration::from_millis(90));
        let (vocabulary, late) = match futures::future::select(read, limit).await {
            futures::future::Either::Left((v, _)) => (v, None),
            futures::future::Either::Right((_, pending)) => (Vocabulary::default(), Some(pending)),
        };
        let opened = this.update(cx, |room, _| {
            if room.chat != chat || super::super::folder_of(room) != folder || room.body.calling() {
                room.parts.typing.review = Review::default();
                return false;
            }
            room.body.voice().dictate_with(vocabulary.hints());
            room.parts.typing.review.vocabulary = vocabulary;
            if late.is_none() { room.parts.typing.review.loading = None; }
            true
        });
        if let Some(pending) = late && matches!(opened, Ok(true)) {
            let vocabulary = pending.await;
            let _ = this.update(cx, |room, cx| {
                let review = &mut room.parts.typing.review;
                review.loading = None;
                review.vocabulary = vocabulary;
                let raw = std::mem::take(&mut review.raw);
                review.listen(&raw, cx);
                cx.notify();
            });
        }
    }));
}

#[cfg(feature = "puppet")]
pub fn scripted(room: &mut Room, cx: &App) {
    let vocabulary = Project::here(room, cx).map(Project::read).unwrap_or_else(|| Vocabulary::chat(room));
    room.parts.typing.review = Review { vocabulary, ..Default::default() };
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings its own `test` attribute with it.
    use super::Review;
    use bruh_voice::technical::Kind;

    #[test]
    fn revisions_keep_only_the_requested_originals() {
        let mut review = Review::default();
        review.vocabulary.names.push(("voice.rs".to_owned(), Kind::File));
        review.hear("En vois punto erre ese espera dos milisegundos");
        assert_eq!(review.preview().0, "En voice.rs espera 2 ms");
        review.choose(&review.terms[0].clone(), false);
        let (words, chips) = review.finish("En vois punto erre ese espera tres milisegundos.");
        assert_eq!(words, "En vois punto erre ese espera 3 ms.");
        assert_eq!(chips.iter().map(|(r, k)| (&words[r.clone()], *k)).collect::<Vec<_>>(), [("3 ms", Kind::Value)]);
    }

    #[test]
    fn original_includes_the_last_partial() {
        let mut review = Review::default();
        review.hear("En dos milisegundos");
        review.original = true;
        assert_eq!(review.finish("En dos milisegundos más").0, "En dos milisegundos más");
    }
}
