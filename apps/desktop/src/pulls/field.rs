//! Pull requests and links in the composer: «PR #2» is a pill with its state while it is written, and its address when it is sent.
use super::known;
use crate::{look::*, room::Room};
use bruh_core::pulls::{Repo, refs};
use gpui::*;
use gpui_component::input::TextDecoration;
use std::{collections::HashMap, ops::Range};

/// A pill of the field. The letters of `under` give their place to the icon.
#[derive(Clone)]
pub(crate) struct Spot { range: Range<usize>, under: Option<Range<usize>>, icon: &'static str, tone: Hsla }
#[derive(Default)]
pub(super) struct State {
    spots: Vec<Spot>,
    /// The address of the ones that came with it, by the conversation where they are being written.
    linked: HashMap<(Option<String>, u64), String>,
    /// What goes with the request when it is sent, if it still asks for the same: its words and how to do it.
    brief: Option<(String, String)>,
}

/// The repository of what the chat has in front.
pub(crate) fn repo(room: &Room, cx: &mut App) -> Option<Repo> {
    // In the page of an agent, the one it works on.
    if let (crate::stage::Page::Agents, crate::crew::At::Chat(id)) = (room.parts.stage.page, &room.parts.crew.at) { return repo_in(room, &room.desk.read(|s| s.crew.member(id).and_then(|m| m.profile.folder.clone()))?, cx); }
    let folder = match &room.chat { Some(_) => room.of(|c| c.copy.as_ref().map(|k| k.path.clone()).or_else(|| c.project.clone())).flatten(), None => room.new.project.clone() }?;
    repo_in(room, &folder, cx)
}
pub(crate) fn repo_in(room: &Room, folder: &str, cx: &mut App) -> Option<Repo> {
    let lists = &room.parts.pulls.lists;
    let read = [false, true].iter().find_map(|closed| lists.get(&(folder.to_owned(), *closed)).and_then(|k| k.value.as_ref()).map(|l| l.repo.clone()));
    read.filter(|r| r.host == "github.com").or_else(|| known::home(folder, cx))
}
pub(super) fn address(repo: &Repo, number: u64) -> String { format!("https://github.com/{}/pull/{number}", repo.slug()) }
fn url_of(room: &Room, number: u64, home: Option<&Repo>) -> Option<String> {
    room.parts.pulls.field.linked.get(&(room.chat.clone(), number)).cloned().or_else(|| home.map(|r| address(r, number)))
}

/// Finds them in what is being written, and how the field has to paint their letters.
pub(crate) fn marks(room: &mut Room, text: &str, cx: &mut App) -> Vec<TextDecoration> {
    let front = repo(room, cx);
    known::front(front, cx);
    if text.is_empty() { let chat = room.chat.clone(); room.parts.pulls.field.linked.retain(|k, _| k.0 != chat); }
    let l = Look::of(cx);
    let (mut spots, mut style) = (vec![], vec![]);
    let gone = |light: f32| HighlightStyle { fade_out: Some(light), ..HighlightStyle::default() };
    let ink = |color: Hsla| HighlightStyle { color: Some(color), ..HighlightStyle::default() };
    let spoken = if text.contains('#') { refs::spoken(text) } else { vec![] };
    let home = if spoken.is_empty() { None } else { repo(room, cx) };
    for one in spoken {
        let Some(at) = url_of(room, one.number, home.as_ref()).and_then(|u| refs::of_url(&u)) else { continue };
        let found = known::look(&at, cx);
        let (icon, tone) = known::sign(found.as_ref(), &l);
        // Longer words than «PR» would leave a hole around the icon: they stay, and only the number is a pill.
        let short = text[one.range.start..one.mark.start].chars().count() <= 3;
        if short { style.push(TextDecoration::new(one.range.start..one.mark.start, gone(1.0))); }
        style.push(TextDecoration::new(one.mark.clone(), ink(tone)));
        spots.push(Spot { range: if short { one.range.clone() } else { one.mark.clone() }, under: short.then(|| one.range.start..one.mark.start), icon, tone });
    }
    if text.contains("://") { for range in refs::urls(text) {
        let from = range.start + text[range.clone()].find("://").map_or(0, |i| i + 3);
        // How it begins says nothing: what counts is where it goes.
        style.push(TextDecoration::new(range.start..from, gone(0.55)));
        style.push(TextDecoration::new(from..range.end, ink(l.ink)));
        spots.push(Spot { range, under: None, icon: "", tone: l.ink });
    } }
    room.parts.pulls.field.spots = spots;
    style
}
pub(crate) fn spots(room: &Room) -> Vec<Spot> { room.parts.pulls.field.spots.clone() }
impl Spot {
    pub(crate) fn new(range: Range<usize>, under: Option<Range<usize>>, icon: &'static str, tone: Hsla) -> Spot { Spot { range, under, icon, tone } }
    /// What has to be found in the field to paint it.
    pub(crate) fn places(&self) -> impl Iterator<Item = Range<usize>> + use<> { [Some(self.range.clone()), self.under.clone(), self.under.as_ref().map(|u| u.end..self.range.end)].into_iter().flatten() }
    /// Over the words, where they are in this frame.
    pub(crate) fn paint(&self, place: impl Fn(&Range<usize>) -> Option<Bounds<Pixels>>, row: Pixels, window: &mut Window, cx: &mut App) {
        let Some(all) = place(&self.range) else { return };
        // One that goes on in another row has no pill: its rectangle would take both whole. What follows its sign does, if it is all in one.
        let one = |b: &Bounds<Pixels>| b.size.height <= row * 1.5;
        let under = self.under.as_ref().and_then(&place).filter(one);
        let (whole, rest) = (one(&all), || self.under.as_ref().and_then(|u| place(&(u.end..self.range.end))).filter(one));
        if let Some(all) = if whole { Some(all) } else { rest() } {
            // The icon is narrower than the letters it stands for: the ground begins with it.
            let left = if whole && under.is_some() { px(-1.5) } else { px(3.0) };
            let high = f32::from(all.size.height).min(20.0);
            let pill = Bounds::new(point(all.origin.x - left, all.center().y - px(high / 2.0)), size(all.size.width + left + px(4.0), px(high)));
            window.paint_quad(fill(pill, self.tone.opacity(if self.icon.is_empty() { 0.07 } else { 0.14 })).corner_radii(px(6.0)));
        }
        // Its letters are not seen: with no icon there would be a hole.
        let Some(under) = under else { return };
        let icon = Bounds::centered_at(under.center() - point(px(0.5), px(0.0)), size(px(14.0), px(14.0)));
        let _ = window.paint_svg(icon, crate::symbols::path(self.icon), None, TransformationMatrix::unit(), self.tone, cx);
    }
}

/// Only the address of a pull request was pasted: its number is enough, and the address goes when it is sent.
pub(crate) fn paste(item: &ClipboardItem, room: &WeakEntity<Room>, window: &mut Window, cx: &mut App) -> bool {
    let Some(text) = item.text() else { return false };
    let url = text.trim();
    let Some((_, number)) = refs::of_url(url).filter(|_| !url.contains(char::is_whitespace)) else { return false };
    room.update(cx, |room, cx| {
        if !link(room, number, url) { return false; }
        room.fields.text.update(cx, |f, cx| {
            let before = f.value()[..f.selected_range().start].chars().next_back().is_none_or(|c| c.is_whitespace() || c == '(');
            f.replace(format!("{}PR\u{00A0}#{number}", if before { "" } else { " " }), window, cx);
        });
        cx.notify();
        true
    }).unwrap_or(false)
}
/// Two of different repositories with the same number cannot both be called by it.
fn link(room: &mut Room, number: u64, url: &str) -> bool {
    let kept = room.parts.pulls.field.linked.entry((room.chat.clone(), number)).or_insert_with(|| url.to_owned());
    kept == url
}
/// Words that go back to the field, with their pull requests called by their number again.
pub(crate) fn back(room: &mut Room, words: &str) -> String {
    let mut out = String::new();
    let mut from = 0;
    for range in refs::urls(words) {
        let url = &words[range.clone()];
        let Some((_, number)) = refs::of_url(url) else { continue };
        if !link(room, number, url) { continue; }
        out.push_str(&words[from..range.start]);
        out.push_str(&format!("PR\u{00A0}#{number}"));
        from = range.end;
    }
    out.push_str(&words[from..]);
    out
}
/// What is sent: each one by its address, so that whoever answers knows which it is.
pub(crate) fn told(room: &Room, words: String, cx: &mut App) -> String {
    if !words.contains('#') || refs::spoken(&words).is_empty() { return words; }
    let home = repo(room, cx);
    refs::addressed(&words, |n| url_of(room, n, home.as_ref()))
}
/// `line` is about to be written in a new conversation, and `brief` is how to do it.
pub(super) fn ready(room: &mut Room, line: &str, number: u64, url: &str, brief: String) {
    room.parts.pulls.field.linked.insert((None, number), url.to_owned());
    let line = refs::addressed(line, |n| (n == number).then(|| url.to_owned()));
    room.parts.pulls.field.brief = Some((line, brief));
}
/// The message goes to that conversation: if it still asks for what was prepared, how to do it goes along.
pub(crate) fn sent(room: &mut Room, chat: &str, words: &str) {
    if !room.parts.pulls.field.brief.as_ref().is_some_and(|b| words.contains(&b.0)) { return; }
    if let Some((_, brief)) = room.parts.pulls.field.brief.take() { room.desk.brief(chat, words, brief); }
}
