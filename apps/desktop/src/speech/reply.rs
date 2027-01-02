//! An answer on the screen, block by block (`ReplyText.swift`, `ReplyRow`). What was read once is kept: while it grows, only the
//! end is read and shaped again.
use super::{cites, pills, blocks::{self, Block, Line, Parsed}, words::{MONO, Words}};
use crate::{cards::code, crew::avatar::Named, look::*, math::{self, find}, room::Room};
use gpui::{prelude::*, *};
use gpui_component::text::TextView;
use bruh_core::{pulls::Repo, webs::Web};
use std::rc::Rc;

#[derive(Default)]
pub struct Doc { parsed: Parsed, lines: Vec<(String, bool, Rc<Line>)>, codes: Vec<Option<Rc<code::Code>>>, /** The pages its turn looked at: what it may cite. */ webs: Rc<[Web]>, /** Where the pull requests it only names are. */ home: Option<Repo> }
impl Doc {
    /// The colours of the code of the block `i`, read again only when it changes.
    fn code(&mut self, i: usize) -> Rc<code::Code> {
        let block = &self.parsed.blocks[i];
        if self.codes.len() <= i { self.codes.resize_with(i + 1, Default::default); }
        match &self.codes[i] {
            Some(kept) if *kept.text == *block.text && kept.language == block.language => kept.clone(),
            _ => { let made = Rc::new(code::Code::new(block.text.clone(), &block.language)); self.codes[i] = Some(made.clone()); made }
        }
    }
    /// The words of the block `i` without their marks, read again only when they change.
    fn line(&mut self, i: usize, partial: bool) -> Rc<Line> {
        let block = &self.parsed.blocks[i];
        if self.lines.len() <= i { self.lines.resize_with(i + 1, Default::default); }
        let kept = &mut self.lines[i];
        if kept.0 != block.text || kept.1 != partial {
            let read = if block.code { Line { text: block.text.clone(), ..Line::default() } } else if partial { blocks::line(&blocks::partial(&block.text)) } else { blocks::line(&block.text) };
            *kept = (block.text.clone(), partial, Rc::new(if block.code { read } else { pills::answer(cites::cite(read, &self.webs), self.home.as_ref()) }));
        }
        kept.2.clone()
    }
}

/// What stands on its own inside an answer: code in its box, tables with their button and pictures.
fn standing(key: &str, i: usize, block: &Block, code: Option<&code::Code>, cx: &mut App) -> AnyElement {
    let id = SharedString::from(format!("{key} {i}"));
    if let Some(code) = code { return code::boxed(&id, code, cx); }
    if !block.table.is_empty() { return crate::cards::grid(&id, &block.table, cx); }
    TextView::markdown(id, block.source()).selectable(true).on_link_click(|url, _, window, cx| if blocks::web(url) { crate::pulls::links::follow(url, window, cx) }).into_any_element()
}

/// A formula on its own line, under what it hangs from. While its end has not come, the place it will take.
fn formula(key: &str, i: usize, block: &Block, space: f32, coming: bool, l: &Look, cx: &mut App) -> AnyElement {
    let drawn = match (block.open, coming) {
        (false, _) => math::display(format!("{key} {i}"), &block.text, 14.0, cx),
        (true, true) => crate::cards::waiting("math", cx).unwrap_or_else(|| div().into_any_element()),
        (true, false) => code::plain(format!("{key} {i}").into(), "LaTeX", &block.text, cx),
    };
    div().w_full().flex().gap(px(8.0)).mt(px(space)).pl(px(18.0 * block.depth as f32))
        .when(block.quote, |d| d.child(div().flex_none().self_stretch().w(px(3.0)).rounded_full().bg(l.hue.opacity(0.55))))
        .child(div().flex_1().min_w_0().child(drawn)).into_any_element()
}

/// Words with formulas outside an answer: a paragraph of a document or a cell of a table. They are read by the same hand as
/// an answer, so bold, code and links work, and what is selected is copied with its LaTeX.
pub(crate) fn formulas(key: &str, at: usize, text: &str, size: f32, cx: &mut App) -> AnyElement {
    let Some(pick) = cx.try_global::<super::Picked>().map(|p| p.0.clone()) else { return div().child(text.to_owned()).into_any_element() };
    let shared: SharedString = key.to_owned().into();
    let parts = find::parted(text, math::tall);
    let all: Vec<AnyElement> = parts.into_iter().enumerate().map(|(n, part)| match part {
        find::Part::Words(words) => div().w_full().child(Words::new(Rc::new(blocks::line(words)), pick.clone(), shared.clone(), at * 100 + n)).into_any_element(),
        find::Part::Formula(tex) => math::display(format!("{key} {at} {n}"), tex, size, cx),
    }).collect();
    div().w_full().min_w_0().flex().flex_col().gap(px(3.0)).children(all).into_any_element()
}

/// The agents named in a line of an answer, but not inside of code nor of a link.
fn called(line: &Line, cx: &App) -> Vec<Named> {
    let mut named = crate::crew::mention::agents(&line.text, cx);
    named.retain(|n| !line.marks.iter().filter(|m| m.1.code).map(|m| &m.0).chain(line.links.iter().map(|l| &l.0)).any(|r| r.start < n.range.end && n.range.start < r.end));
    named
}
/// One piece of an answer, the same while it is written and once it is done.
fn row(block: &Block, line: &Line, space: f32, quote_join: (bool, bool), words: Words, l: &Look, window: &mut Window) -> AnyElement {
    if block.rule { return div().w_full().h(px(1.0)).mt(px(space)).bg(l.ink.opacity(0.1)).into_any_element(); }
    let (size, high) = if block.code { (12.0, 17.0) } else if block.heading { (16.0, 22.5) } else { (14.0, 20.5) };
    // Swift only spaces the lines inside a text: what the line height adds over and under it is taken back.
    let spare = (high - size * 1.21) / 2.0;
    // Consecutive quote lines bridge the 6 px stack gap less each row's `spare` offset so the bar reads as one piece.
    let seam = 3.0 - spare;
    let bullet_high = if block.bullet.is_some() { super::words::line_height(line, size, high, window).unwrap_or(words.row(high)) } else { high };
    div().w_full().flex().items_start().gap(px(8.0)).mt(px(space - spare)).mb(px(-spare)).pl(px(18.0 * block.depth as f32)).text_size(px(size)).line_height(px(high))
        .when(block.heading, |d| d.font_weight(FontWeight::SEMIBOLD))
        .when(block.quote, |d| {
            let (prev, next) = quote_join;
            d.child(div().flex_none().self_stretch().w(px(3.0)).bg(l.hue.opacity(0.55))
                .mt(px(if prev { -seam } else { 2.0 })).mb(px(if next { -seam } else { 2.0 }))
                .when(!prev, |b| b.rounded_t_full()).when(!next, |b| b.rounded_b_full()))
        })
        .when_some(block.bullet.clone(), |d, mark| d.child(div().flex_none().min_w(px(12.0)).flex().justify_end().text_size(px(13.0)).line_height(px(bullet_high)).font_weight(FontWeight::SEMIBOLD).text_color(l.hue).child(mark)))
        .child(div().flex_1().min_w_0().when(block.code, |d| d.font_family(MONO)).child(words))
        .into_any_element()
}

/// The words of an answer that is done, read once.
pub struct Prose(Vec<(Block, Rc<Line>, Option<code::Code>)>);
impl Prose {
    pub fn new(text: &str, webs: &[Web], home: Option<&Repo>) -> Prose {
        Prose(blocks::parse(text).into_iter().map(|b| {
            let line = if b.code || b.math { Line::default() } else { pills::answer(cites::cite(blocks::line(&b.text), webs), home) };
            let code = b.code.then(|| code::Code::new(b.text.clone(), &b.language));
            (b, Rc::new(line), code)
        }).collect())
    }
    /// `from` is where its lines begin among those of the whole answer, for a selection that goes from one piece to the next.
    pub fn draw(&self, key: &str, from: usize, window: &mut Window, cx: &mut App) -> AnyElement {
        let l = Look::of(cx);
        let Some(pick) = cx.try_global::<super::Picked>().map(|p| p.0.clone()) else { return div().into_any_element() };
        let shared: SharedString = key.to_owned().into();
        let count = self.0.len();
        let rows: Vec<AnyElement> = self.0.iter().enumerate().map(|(i, (block, line, code))| {
            let space = if i == 0 { 0.0 } else { block.space };
            if block.math { return formula(key, from + i, block, space, false, &l, cx); }
            if block.stands() { return div().w_full().mt(px(space)).child(standing(key, from + i, block, code.as_ref(), cx)).into_any_element(); }
            let prev = i > 0 && self.0[i - 1].0.quote && !self.0[i - 1].0.math && !self.0[i - 1].0.stands() && space == 0.0;
            let next = i + 1 < count && self.0[i + 1].0.quote && !self.0[i + 1].0.math && !self.0[i + 1].0.stands() && self.0[i + 1].0.space == 0.0;
            row(block, line, space, (prev, next), Words::new(line.clone(), pick.clone(), shared.clone(), from + i).named(called(line, cx)), &l, window)
        }).collect();
        div().w_full().flex().flex_col().gap(px(6.0)).children(rows).into_any_element()
    }
}

impl Room {
    /// What the user wrote, line by line and as it is, ready to be selected.
    /// With a face before each agent it names, and a pill for each pull request and each address.
    pub(crate) fn said(&mut self, key: &str, text: &str, cx: &mut App) -> AnyElement { self.said_with(key, text, &[], cx) }
    /// The same with the files that went with it: its images are named with their picture.
    pub(crate) fn said_with(&mut self, key: &str, text: &str, files: &[String], cx: &mut App) -> AnyElement {
        let pick = self.parts.speech.pick();
        let key: SharedString = key.to_owned().into();
        let home = if text.contains('#') { crate::pulls::field::repo(self, cx) } else { None };
        let lines: Vec<Line> = text.split('\n').map(|line| pills::asked(if line.is_empty() { " " } else { line }, home.as_ref(), |at| crate::pulls::known::look(at, cx))).collect();
        let named: Vec<_> = lines.iter().map(|line| { let mut all = crate::typing::images::named(&line.text, files, cx); all.extend(crate::crew::mention::agents(&line.text, cx)); all.sort_by_key(|n| n.range.start); all }).collect();
        div().flex().flex_col().children(lines.into_iter().zip(named).enumerate().map(|(i, (line, named))| Words::new(Rc::new(line), pick.clone(), key.clone(), i).named(named))).into_any_element()
    }
    /// The text of `key`. With `reveal`, it is being written by the turn of that name and its last line comes in.
    pub(crate) fn reply(&mut self, key: &str, text: &str, reveal: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> AnyElement { self.said_by(key, text, reveal, reveal.is_some(), window, cx) }
    /// The text of an agent that is still writing, without the entrance of its letters.
    pub(crate) fn writing(&mut self, key: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) -> AnyElement { self.said_by(key, text, None, true, window, cx) }
    /// The pages the turn that writes `key` has looked at so far. One more may make a chip of a link already written.
    pub(crate) fn sourced(&mut self, key: &str, webs: &[Web]) {
        let doc = self.parts.speech.docs.entry(key.to_owned()).or_default();
        if *doc.webs != *webs { doc.webs = webs.into(); doc.lines.clear(); }
    }
    fn said_by(&mut self, key: &str, text: &str, reveal: Option<&str>, coming: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let still = cx.reduce_motion();
        let pick = self.parts.speech.pick();
        let shared: SharedString = key.to_owned().into();
        let mut doc = self.parts.speech.docs.remove(key).unwrap_or_default();
        let text = cites::unlisted(text, &doc.webs);
        let home = if text.contains('#') { crate::pulls::field::repo(self, cx) } else { None };
        if doc.home != home { doc.home = home; doc.lines.clear(); }
        doc.parsed.update(text);
        let count = doc.parsed.blocks.len();
        let mut rows = Vec::with_capacity(count);
        let now = std::time::Instant::now();
        for i in 0..count {
            let last = coming && i == count - 1;
            let block = &doc.parsed.blocks[i];
            let (space, code, stands, math, open) = (block.space, block.code, block.stands(), block.math, block.open);
            let space = if i == 0 { 0.0 } else { space };
            // What Bruh draws is a hole while it is written, not its code.
            if let Some(hole) = if coming && code && (open || find::fenced(&block.language, &block.text).is_none()) { crate::cards::waiting(&block.language, cx) } else { None } { rows.push(div().w_full().mt(px(space)).child(hole).into_any_element()); continue; }
            if math { rows.push(formula(key, i, block, space, coming, &l, cx)); continue; }
            if stands {
                let code = code.then(|| doc.code(i));
                let piece = standing(key, i, &doc.parsed.blocks[i], code.as_deref(), cx);
                rows.push(div().w_full().mt(px(space)).child(piece).into_any_element());
                continue;
            }
            let prev = i > 0 && doc.parsed.blocks[i - 1].quote && !doc.parsed.blocks[i - 1].math && !doc.parsed.blocks[i - 1].stands() && space == 0.0;
            let next = i + 1 < count && doc.parsed.blocks[i + 1].quote && !doc.parsed.blocks[i + 1].math && !doc.parsed.blocks[i + 1].stands() && doc.parsed.blocks[i + 1].space == 0.0;
            let line = doc.line(i, last);
            let mut words = Words::new(line.clone(), pick.clone(), shared.clone(), i).named(called(&line, cx));
            if let (false, Some(turn)) = (still, reveal) {
                if let Some(wake) = self.parts.speech.reveals.get_mut(turn).and_then(|r| r.front.wake(i, line.text.chars().count(), last, now)) { words = words.wake(wake); }
            }
            rows.push(row(&doc.parsed.blocks[i], &line, space, (prev, next), words, &l, window));
        }
        self.parts.speech.docs.insert(key.to_owned(), doc);
        div().w_full().py(px(2.0)).flex().flex_col().gap(px(6.0)).children(rows).into_any_element()
    }
}
