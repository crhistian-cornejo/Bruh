//! The images that go with the message, by their number. Each one has it in a corner in the tray, and «@Imagen 1» names it in the
//! words: a pill with the picture itself, for the user and, by its order, for the one who answers.
use crate::{crew::avatar::Named, room::Room};
use gpui::*;
use std::ops::Range;

#[derive(Default)]
pub struct State {
    /// The ones there were the last time it was drawn, and the conversation they were of: when one goes, those after it change number.
    seen: (Option<String>, Vec<String>),
    /// How many of those on their way were pasted: they are named where the caret is once they come.
    pub pasted: usize,
}

/// The images among the files, in their order.
pub fn of(files: &[String]) -> Vec<String> { files.iter().filter(|f| super::tray::is_image(f)).cloned().collect() }
/// The number of the file at `n`, if it is an image.
pub fn number(files: &[String], n: usize) -> Option<usize> { super::tray::is_image(files.get(n)?).then(|| files[..=n].iter().filter(|f| super::tray::is_image(f)).count()) }
pub fn label(number: usize) -> String { format!("{} {number}", t!("Imagen")) }
/// Where each of `many` is named, and which one it is from zero.
pub fn marks(text: &str, many: usize) -> Vec<(Range<usize>, usize)> {
    if many == 0 || !text.contains('@') { return vec![]; }
    crate::crew::mention::marks(text, &(1..=many).map(label).collect::<Vec<_>>())
}
/// The ones named in some words that went with those files, each with its picture.
pub fn named(text: &str, files: &[String], cx: &App) -> Vec<Named> {
    let all = of(files);
    marks(text, all.len()).into_iter().map(|(range, n)| Named::image(range, n + 1, crate::shown::ready(std::path::Path::new(&all[n]), cx))).collect()
}
/// The words once the images are others: who is still there keeps its name with its new number, and who left is not named.
fn renamed(text: &str, before: &[String], now: &[String]) -> Option<String> {
    let mut out = text.to_owned();
    for (range, n) in marks(text, before.len()).into_iter().rev() {
        match now.iter().position(|f| *f == before[n]) {
            Some(to) if to == n => {}
            Some(to) => out.replace_range(range, &format!("@{}", label(to + 1))),
            None => { let end = range.end + usize::from(out[range.end..].starts_with(' ')); out.replace_range(range.start..end, ""); }
        }
    }
    (out != text).then_some(out)
}
/// Looks at the images each time the field is drawn. What it has to write is written after the frame.
pub fn follow(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let now = (room.chat.clone(), of(&room.files));
    let s = &mut room.parts.typing.images;
    if s.seen == now { return; }
    let before = std::mem::replace(&mut s.seen, now.clone());
    let pasted = std::mem::take(&mut s.pasted).min(now.1.len().saturating_sub(before.1.len()));
    if before.0 != now.0 { return; }
    let text = renamed(&room.fields.text.read(cx).value(), &before.1, &now.1);
    if text.is_none() && pasted == 0 { return; }
    cx.defer_in(window, move |room, window, cx| {
        if let Some(text) = text { room.fields.write(text, window, cx); }
        for n in now.1.len() - pasted..now.1.len() { name(room, n + 1, window, cx); }
    });
}
/// Names it where the caret is.
pub fn name(room: &mut Room, number: usize, window: &mut Window, cx: &mut Context<Room>) {
    room.fields.text.update(cx, |f, cx| {
        let (text, at) = (f.value(), f.selected_range().start);
        let before = text.get(..at).and_then(|t| t.chars().next_back()).is_some_and(|c| !c.is_whitespace());
        f.insert(format!("{}@{} ", if before { " " } else { "" }, label(number)), window, cx);
        f.focus(window, cx);
    });
    cx.notify();
}

#[cfg(test)]
mod tests {
    use super::{marks, number, of, renamed};
    fn files(all: &[&str]) -> Vec<String> { all.iter().map(|f| f.to_string()).collect() }
    #[test]
    fn only_the_images_have_a_number() {
        let all = files(&["/a.png", "/notas.pdf", "/b.jpg"]);
        assert_eq!((number(&all, 0), number(&all, 1), number(&all, 2), number(&all, 3)), (Some(1), None, Some(2), None));
        assert_eq!(of(&all), files(&["/a.png", "/b.jpg"]));
    }
    #[test]
    fn they_are_found_by_their_whole_number() {
        let found = marks("@Imagen 1 y @imagen 12, no @Imagen 3", 12).into_iter().map(|m| m.1).collect::<Vec<_>>();
        assert_eq!(found, [0, 11, 2]);
        assert!(marks("@Imagen 3", 2).is_empty() && marks("yo@Imagen 1", 2).is_empty());
    }
    #[test]
    fn when_one_goes_the_rest_keep_their_picture() {
        let (before, now) = (files(&["/a.png", "/b.png", "/c.png"]), files(&["/a.png", "/c.png"]));
        assert_eq!(renamed("mira @Imagen 2 y @Imagen 3, como @Imagen 1", &before, &now).as_deref(), Some("mira y @Imagen 2, como @Imagen 1"));
        assert_eq!(renamed("solo @Imagen 1", &before, &now), None);
        // One that is not there yet stays as it was written.
        assert_eq!(renamed("@Imagen 1", &[], &now), None);
    }
}
