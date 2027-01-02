//! The work of an answer (`StepViews.swift`): a line that says what is being done or was done and under it each step, that goes up
//! as it comes (`belt`). A click opens all of them as a list, and one on a step shows its command, its change or its text.
use super::{belt::{self, Belt, HEAD, Mode}, matrix::{self, Shape}, rows::{self, Row, What}, said, sights, swap::swap, webs as seen};
use crate::{cards::Slide, feel::{ease_out, tap}, look::*, room::Room};
use bruh_core::model::{Kind, Step};
use gpui::{prelude::*, *};
use std::{path::Path, rc::Rc, time::Instant};

/// The arrow of a line of work, which answers at once.
pub fn chevron(id: impl Into<SharedString>, open: bool, side: f32, color: Hsla, from: f32, to: f32) -> Chevron { Chevron::new(id, open).size(side).ink(color).turn(from, to).quick() }
/// The least a sentence of its thinking stays: they come faster than they are read.
const READ: std::time::Duration = std::time::Duration::from_millis(1100);
/// Muted grey for a collapsible step header and its quieter metadata (time, diff counts, chevron).
/// Over photos and scenes `l.soft` and `l.faint` stay near full ink for worst-case legibility, so cap the header
/// opacity there to keep it clearly grey beside the answer in both light and dark, while respecting softer themes.
pub(super) fn muted(l: &Look) -> (Hsla, Hsla) {
    let dark = l.paper.l < 0.5;
    let head = if l.faint.a < 0.99 {
        let spread = (l.ink.l - l.paper.l).abs();
        let cap = if spread > 0.65 { if dark { 0.58 } else { 0.56 } } else { 0.70 };
        Hsla { a: l.faint.a.min(cap), ..l.faint }
    } else {
        l.faint.opacity(if dark { 0.94 } else { 0.86 })
    };
    (head, head.opacity(0.82))
}

/// The greys of the steps: their names, and what they brought. All of the work is grey, so that what is said is read apart; over a
/// photo the greys of the look are almost its ink, and here they keep their distance.
pub(super) fn greys(l: &Look) -> (Hsla, Hsla) {
    if l.faint.a > 0.99 { return (l.soft, l.faint); }
    let dark = l.paper.l < 0.5;
    (Hsla { a: l.soft.a.min(if dark { 0.74 } else { 0.72 }), ..l.soft }, muted(l).0)
}

/// It ended this moment: another one often comes right after, and to say meanwhile that it thinks would be a flicker.
fn just_done(r: &Row) -> bool { let ended = r.steps.iter().map(|s| s.ended).fold(0.0, f64::max); ended > 0.0 && bruh_core::model::now() - ended < 0.7 }

/// The last steps of a work in course, for the small card: a check on what is done, a ring on what is being done.
fn marks(steps: &[Step], line: &str, l: &Look) -> Option<AnyElement> {
    let rows: Vec<Row> = rows::joined(rows::rows(steps)).into_iter().filter(|r| !matches!(r.what, What::Think | What::Note)).collect();
    if rows.is_empty() { return None; }
    let soft = greys(l).0;
    let last = rows.len().saturating_sub(MARKS);
    Some(div().w_full().pt(px(2.0)).pb(px(4.0)).flex().flex_col().children(rows[last..].iter().map(|r| {
        let (runs, step) = (r.running(), r.steps.iter().rev().find(|s| s.running).unwrap_or(&r.steps[r.steps.len() - 1]));
        let mark = if runs { bruh_ui::components::Spinner::new(l.ink).sized(12.0, 1.6).into_any_element() } else if r.failed() { glyph("circle-x", 14.0, l.bad).into_any_element() } else { glyph("circle-check", 14.0, soft).into_any_element() };
        crate::feel::arrive(SharedString::from(format!("mark {line} {}", r.id())), div().h(px(22.0)).w_full().min_w_0().flex().items_center().gap(px(7.0)).text_size(px(13.0)).line_height(px(18.0))
            .child(div().flex_none().size(px(13.0)).flex().items_center().justify_center().child(mark))
            .child(div().min_w_0().flex_1().truncate().text_color(if runs { l.ink } else { soft }).child(runs.then(|| said::progress(step)).flatten().unwrap_or_else(|| said::label(step)))), 0.24, point(0.0, 4.0), ease_out)
    })).into_any_element())
}
/// How many of them are seen.
const MARKS: usize = 3;

/// What it does now has no code. One asked for together with some code, and that takes a moment, does not close it.
fn aside(steps: &[Step], now: f64) -> bool {
    let Some(at) = steps.iter().rposition(|s| rows::code(s).is_some()) else { return true };
    let since = steps[at].began;
    steps[at + 1..].iter().filter(|s| !matches!(s.kind, Kind::Thinking | Kind::Note)).any(|s| s.began > since + 0.5 || if s.running { now } else { s.ended } - s.began > 2.0)
}

/// What a turn is doing, for the stretch of its work that is not over.
#[derive(Clone)]
pub struct Doing { pub key: String, pub doing: String, pub shape: Shape, pub open: bool, pub since: Option<f64>, /** It writes the answer. */ pub writes: bool }
/// All of the work of an answer in one line, from its beginning to its end.
#[derive(Clone, Copy, Default)]
pub struct Whole { /** The answer is being written: the steps are folded, and the line goes on. */ pub writes: bool, /** How long all of it took, in seconds. */ pub took: Option<f64> }
/// Whether each answer has one line for all of its work.
pub const IN_ONE: &str = "stepsInOne";

pub struct List<'a> {
    /// Its name while it works. Once it is over it is known by its first step.
    pub key: String, /** The turn or the message it belongs to. */ pub owner: &'a str,
    pub steps: &'a [Step],
    /// The one at work: with the dots, the words that shine and its steps going up.
    pub working: bool, pub doing: String,
    /// Optional explicit matrix shape (e.g. compacting or waiting for approval); otherwise inferred from steps and `doing`.
    pub shape: Option<Shape>,
    /// Who works has its face over the line, and it already moves: no dots.
    pub faced: bool,
    /// Whether the steps can be opened here.
    pub listed: bool,
    /// One line that says it all, folded until it is asked for.
    pub quiet: bool,
    /// With the process shown, every step goes up; without it, only what it sees, where it looks and the code it reads or changes.
    pub open: bool,
    /// Since when it does what it does, to count it in its line.
    pub since: Option<f64>,
    /// It is all the work of the answer, and not a stretch of it.
    pub whole: Option<Whole>,
    /// The pictures of the whole answer, for the viewer to go from one to the next.
    pub slides: &'a Rc<Vec<Slide>>,
}

impl Room {
    pub(crate) fn in_one(&self) -> bool { self.body.prefs.on(IN_ONE, true) }
    /// What it is thinking, one sentence at a time. Nothing when it does something else or does not tell.
    fn thought(&mut self, key: &str, steps: &[Step]) -> Option<String> {
        let all = &mut self.parts.speech.thoughts;
        let Some(now) = steps.iter().rev().find(|s| s.running).filter(|s| s.kind == Kind::Thinking) else { all.remove(key); return None };
        let new = said::sentence(&now.detail);
        match (all.get_mut(key), new) {
            (Some(seen), Some(new)) => { if seen.0 != new && seen.1.elapsed() >= READ { *seen = (new, Instant::now()); } }
            (None, Some(new)) => { all.insert(key.to_owned(), (new, Instant::now())); }
            // Another thought began: the last one said goes on until there is something to say.
            _ => {}
        }
        all.get(key).map(|t| t.0.clone())
    }
    /// What is opened of something that is over stays under the pointer, and pushes what comes after: following its end, the
    /// conversation would take it away.
    pub(super) fn hold_still(&mut self, owner: &str) { if self.chat.as_deref().is_some_and(|id| self.desk.read(|s| s.chat(id).is_some_and(|c| c.items.iter().any(|i| i.id == owner)))) { self.hold_talk(); } }
    /// A turn or an agent that is at work.
    fn at_work(&self, owner: &str) -> bool { self.parts.speech.demo.as_ref().is_some_and(|d| d.1.turn == owner) || self.desk.read(|s| s.live.values().any(|l| l.turn == owner) || s.crew.live.values().any(|r| r.turn == owner)) }

    pub(crate) fn step_list(&mut self, it: List, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (l, still) = (Look::of(cx), cx.reduce_motion());
        let listed = it.listed && !it.steps.is_empty();
        if !it.working && !listed { return div().into_any_element(); }
        // The same while it works and once it is over, in the turn and in the message it becomes.
        let name = it.steps.first().map_or_else(|| it.key.clone(), |s| format!("w{}", s.id));
        let line_id = if it.working { it.key.clone() } else { name.clone() };
        let rows = rows::rows(it.steps);
        // Without the process, only what it sees, where it looks and the code in its hands goes up; the list always has them all.
        let open = listed && { let s = &self.parts.speech; s.opened.contains(&name) || !s.folded.contains_key(&name) && !it.quiet && !it.working && self.open.contains(it.owner) };
        let writes = it.whole.is_some_and(|w| w.writes);
        let mode = if open { Mode::Open } else if it.working && !writes { Mode::Live } else { Mode::Shut };
        // In the small card there is no room for code and pictures going up: its last steps are told, each with its mark.
        let marked = mode == Mode::Live && listed && !self.parts.stage.roomy();
        let rows: Vec<Row> = rows.into_iter().filter(|_| !marked).filter(|r| open || !it.working || it.open || matches!(r.what, What::Look | What::Web | What::Pages) || rows::code(r.steps[0]).is_some() || belt::long(r).is_some()).collect();
        let rows = if mode == Mode::Live { rows::joined(rows) } else { rows };

        // What it was a moment ago goes on from there. Someone else's that is still at work is not touched.
        let mut belt = match self.parts.speech.belts.remove(&name) {
            Some(b) if b.by != it.owner && !it.working && self.at_work(&b.by) => { self.parts.speech.belts.insert(name.clone(), b); None }
            Some(mut b) => { b.by = it.owner.to_owned(); Some(b) }
            None => None,
        };
        let wide = belt.as_ref().map_or(0.0, |b| b.wide.get());
        let mut items: Vec<belt::Item> = rows.iter().map(|r| {
            // Asked for now, so that it is read by the time it is its turn.
            for p in r.steps.iter().flat_map(|s| &s.pictures).filter(|_| it.working) { let _ = crate::shown::get(Path::new(&p.path), sights::large(p, wide).0, sights::large(p, wide).1, window, cx); }
            let item = belt::item(r, wide, |path| crate::shown::known(Path::new(path), cx));
            // What it says on the way is told by the line, as what it thinks.
            belt::Item { quiet: item.quiet || it.whole.is_some() && r.what == What::Note, ..item }
        }).collect();
        if belt.is_none() && (it.working && !writes && !rows.is_empty() || open) { belt = Some(Belt::new(it.owner, mode, &items)); }
        let hung: Vec<belt::Hung> = rows.iter().zip(&items).map(|(r, i)| belt::hangs(r, &i.sites, wide, window)).collect();
        for ((item, row), hung) in items.iter_mut().zip(&rows).zip(&hung) {
            (item.hangs, item.spots) = (hung.tall, hung.spots.clone());
            if open && self.parts.speech.opened.contains(&format!("{name}/{}", item.id)) { item.inside = Some(belt::inside(belt.as_ref(), item, row)); }
        }
        if let Some(b) = &mut belt {
            // What it says or thinks meanwhile does not close the code: the next change may be of the same file.
            b.code.aside = aside(it.steps, bruh_core::model::now());
            self.code_asked(b, &name, &items, cx);
        }
        let placed = belt.as_mut().map(|b| b.place(&items, mode, self.parts.speech.full.contains(&name), still));
        if belt.as_ref().is_some_and(|b| b.stirs()) { window.request_animation_frame(); }

        // Its line.
        let many = rows::rows(it.steps).iter().filter(|r| r.what != What::Think && (it.whole.is_none() || r.what != What::Note)).count();
        let thought = if it.working { self.thought(&it.key, it.steps) } else { None };
        let title = if let Some(thought) = thought { thought }
            // What it does is told under it, with its mark: the line does not say it twice.
            else if marked && rows::rows(it.steps).iter().any(|r| !matches!(r.what, What::Think | What::Note)) { t!("Trabajando").to_owned() }
            else if it.working { rows.iter().rev().find(|r| r.running() || just_done(r)).and_then(|r| r.doing()).or_else(|| it.steps.iter().rev().find(|s| s.running).and_then(said::progress)).unwrap_or_else(|| said::shown(&it.doing)) }
            else if let Some(took) = it.whole.and_then(|w| w.took.or_else(|| said::lasted(it.steps))) { let time = bruh_core::crew::helpers::length(took.max(1.0)); if many == 0 { tf!("Pensó {time}", time = time) } else { tf!("Trabajó {time}", time = time) } }
            else if it.quiet { said::told(it.steps) } else { said::summary(it.steps) };
        let webs = bruh_core::webs::consulted(it.steps);
        let group: SharedString = format!("sum{line_id}").into();
        // A thought that was only told to be one opens nothing.
        let opens = listed && !(it.quiet && it.steps.iter().all(|s| s.kind == Kind::Thinking && s.detail.trim().is_empty()));
        let (head_tone, meta_tone) = muted(&l);
        let steps = if many == 0 || it.whole.is_none() && !(it.working && it.open) { String::new() } else if many == 1 { t!("1 paso").to_owned() } else { tf!("{} pasos", many) };
        let (count, took) = if it.quiet && !it.working && it.whole.is_none() { (said::lines(it.steps), said::lasted(it.steps)) } else { (None, None) };
        let shape = it.shape.unwrap_or_else(|| Shape::from_activity(it.steps, "", &it.doing, false, false));
        if let Some(b) = &mut belt {
            b.timed = it.whole.is_some();
            if it.working { b.rested = None; } else if b.said.is_some() { b.rested.get_or_insert_with(Instant::now); }
            if b.resting() { window.request_animation_frame(); }
        }
        // Over a moment ago: what it says now takes the place of what it said, and its dots fold.
        let just = belt.as_ref().filter(|b| !it.working && b.said.is_some()).and_then(|b| Some((b.rested?.elapsed().as_secs_f32(), b))).filter(|(t, _)| *t < 0.7).map(|(t, b)| (t, b.shape, b.said.clone(), b.counted.clone()));
        let (said_before, counted_before) = just.as_ref().map_or((None, None), |j| (j.2.clone(), j.3.clone()));
        let dots = if it.faced { None } else if it.working { Some(matrix::dots(SharedString::from(format!("matrix {line_id}")), l.ink, shape).into_any_element()) } else {
            just.as_ref().filter(|j| j.0 < 0.42).map(|j| { let t = j.0 / 0.42; let left = 1.0 - super::swap::rise(t); div().flex_none().w(px(12.5 * left)).mr(px(-7.0 * (1.0 - left))).overflow_hidden().opacity(1.0 - ease_out((t * 2.1).min(1.0))).child(matrix::dots(SharedString::from(format!("matrix over {name}")), l.ink, j.1)).into_any_element() })
        };
        if let (Some(b), true) = (&mut belt, it.working) { (b.said, b.counted, b.shape) = (Some(title.clone()), Some(steps.clone()), shape); }
        let small = |words: String| div().flex_none().font_weight(FontWeight::NORMAL).text_color(meta_tone).font_features(crate::cards::tabular()).child(words);
        let meta = |what: &str, words: String| swap(format!("{what} {line_id}"), words.clone(), vec![(words, Some(meta_tone))]).air(7.0);
        let line = div().group(group.clone()).min_w_0().flex().items_center().gap(px(7.0)).h(px(HEAD)).text_size(px(13.0)).line_height(px(18.0)).font_weight(FontWeight::MEDIUM).text_color(if it.working && !still { greys(&l).0 } else { head_tone })
            .when(opens, |d| d.group_hover(group.clone(), |s| s.text_color(l.ink)))
            .children(dots)
            .child(swap(format!("title {line_id}"), title.clone(), vec![(title, None)]).sized(13.0, FontWeight::MEDIUM).shining(it.working).gives().comes(it.working).stays(if it.working { 0.4 } else { 0.0 }).after(said_before.map(|s| (s.into(), None))))
            // The sites it goes through, as they come.
            .when(!webs.is_empty(), |d| d.child(seen::stack(format!("icons {line_id}"), &webs, 16.0).live(it.working)))
            .when_some(said::errors(it.steps).filter(|_| listed && it.whole.is_none()), |d, e| d.child(swap(format!("errors {line_id}"), e.clone(), vec![(e, Some(l.bad))]).sized(13.0, FontWeight::MEDIUM).comes(it.working || just.is_some())))
            .when_some(count, |d, (more, less)| d.child(small(if less == 0 { format!("+{more}") } else if more == 0 { format!("−{less}") } else { format!("+{more} −{less}") })))
            .child(if it.working { meta("steps", steps).comes(true) } else if it.whole.is_some() { let before = counted_before.filter(|b| *b != steps); meta("steps", steps).after(before.map(|s| (s.into(), Some(meta_tone)))) } else { meta("took", took.map(bruh_core::crew::helpers::length).unwrap_or_default()).after(counted_before.map(|s| (s.into(), Some(meta_tone)))) })
            .when_some(it.since.filter(|t| it.working && *t > 0.0), |d, since| d.child(div().flex_none().font_weight(FontWeight::NORMAL).text_color(meta_tone).font_features(crate::cards::tabular()).child(crate::crew::bits::elapsed(since))))
            .when(opens, |d| d.child(chevron(format!("c{line_id}"), open, 11.0, meta_tone, -90.0, 0.0)));
        let line = if opens {
            let (toggle, owner, working) = (name.clone(), it.owner.to_owned(), it.working);
            tap(SharedString::from(format!("head {line_id}")), move |_, _, _| line).min_w_0().flex_shrink_1()
                .on_click(cx.listener(move |room, _, _, cx| {
                    let s = &mut room.parts.speech;
                    if open { s.opened.remove(&toggle); s.folded.insert(toggle.clone(), Instant::now()); } else { s.folded.remove(&toggle); s.opened.insert(toggle.clone()); }
                    s.by_hand();
                    if !working { room.hold_still(&owner); }
                    room.grown();
                    cx.notify();
                })).into_any_element()
        } else { line.into_any_element() };

        // What it saw, at the end of its line.
        let pictures: Vec<_> = sights::of(it.steps).collect();
        let spot = belt.as_ref().map(|b| b.heap.clone()).unwrap_or_default();
        let heap = (!pictures.is_empty()).then(|| {
            let cards: Vec<_> = pictures.into_iter().filter(|(key, _)| belt.as_ref().map_or(!it.working || writes, |b| b.piled(key))).collect();
            sights::heap(sights::Heap { key: &name, cards, slides: it.slides, away: open, from: None }, belt.as_ref(), spot, window, cx)
        });
        let head = div().w_full().h(px(HEAD)).flex().items_center().gap(px(8.0)).child(line).children(heap);
        if marked { return div().w_full().flex().flex_col().child(head).children(marks(it.steps, &line_id, &l)).into_any_element(); }
        let Some(mut belt) = belt else { return head.into_any_element() };
        let drawn = self.belt_drawn(&mut belt, &name, &rows, &items, &hung, placed.unwrap_or_default(), it.slides, window, cx);
        let base = belt.base.clone();
        // Folded and still, it is only its line again: while the answer is written, to be taken up when it ends.
        if !belt.over() || writes { self.parts.speech.belts.insert(name, belt); }
        div().relative().w_full().flex().flex_col().child(canvas(move |b, _, _| base.set(b.origin), |_, _, _, _| {}).absolute().inset_0()).child(head).child(drawn.stack).children(drawn.over).into_any_element()
    }

    /// What is seen under a row of the list: the pages it found or read, or what the step did.
    pub(super) fn row_inside(&mut self, key: &str, row: &Row, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        // The pages it found say more than the text they came in.
        if matches!(row.what, What::Web | What::Pages) && row.steps.iter().any(|s| !s.webs.is_empty()) {
            return div().w_full().flex().flex_col().children(row.steps.iter().flat_map(|s| &s.webs).enumerate().map(|(n, w)| seen::row(format!("{key} web {n}").into(), w, None, l))).into_any_element();
        }
        self.step_inside(key, row.steps[0], window, cx)
    }

    fn step_inside(&mut self, key: &str, step: &Step, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let mono = super::words::MONO;
        let mut all: Vec<AnyElement> = vec![];
        if matches!(step.kind, Kind::Thinking | Kind::Note) {
            let text = self.reply(&format!("s{key}"), &step.detail, None, window, cx);
            let tall = step.detail.lines().map(|l| 1 + l.chars().count() / 90).sum::<usize>() as f32 * 20.0;
            all.push(self.folded(&format!("d{key}"), 180.0, tall, div().w_full().min_w_0().px(px(4.0)).text_color(l.soft).child(text).into_any_element(), cx));
        } else if !step.detail.is_empty() {
            let text = if step.kind == Kind::Command { said::command(&step.detail) } else { step.detail.clone() };
            let text: String = text.chars().take(4_000).collect();
            let tall = text.lines().map(|l| 1 + l.chars().count() / 80).sum::<usize>() as f32 * 15.0 + 18.0;
            let body = div().w_full().min_w_0().px(px(8.0)).py(px(7.0)).font_family(mono).text_size(px(11.0)).line_height(px(15.0)).map(|d| if step.kind == Kind::Command {
                d.flex().gap(px(7.0)).child(div().flex_none().text_color(l.soft).child("$")).child(div().flex_1().min_w_0().child(text))
            } else { d.child(text) });
            // Concentric with the 12 px outer card across the 6 px drawer inset, using the same border stroke.
            all.push(div().w_full().min_w_0().rounded(px(6.0)).overflow_hidden().bg(l.ink.opacity(0.03)).border_1().border_color(l.ink.opacity(0.10)).child(self.folded(&format!("d{key}"), 132.0, tall, body.into_any_element(), cx)).into_any_element());
        }
        if !step.output.is_empty() {
            let text: String = step.output.trim_matches('\n').chars().take(4_000).collect();
            let tall = text.lines().map(|l| 1 + l.chars().count() / 90).sum::<usize>() as f32 * 14.0;
            let body = div().w_full().min_w_0().px(px(4.0)).font_family(mono).text_size(px(10.5)).line_height(px(14.0)).text_color(l.soft).child(text);
            all.push(self.folded(&format!("o{key}"), 132.0, tall, body.into_any_element(), cx));
        }
        div().w_full().flex().flex_col().gap(px(6.0)).children(all).into_any_element()
    }

    /// Shows the beginning of something long, with a button to see all of it.
    pub(crate) fn folded(&mut self, key: &str, limit: f32, tall: f32, content: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        if tall <= limit + 24.0 || self.parts.speech.full.contains(key) { return content; }
        let all = key.to_owned();
        let button = tap(SharedString::from(format!("all {key}")), move |p, _, _| floating(&l, 12.0 * p.scale, 0.12).size(px(24.0 * p.scale)).flex().items_center().justify_center().shadow(vec![shadow(0.14, 3.0, 1.0)]).child(glyph("arrow-down", 14.0, l.ink))).size(px(24.0))
            .on_click(cx.listener(move |room, _, _, cx| { room.parts.speech.full.insert(all.clone()); room.remeasure(); cx.notify(); }));
        // Whole down to 62 % of what is shown, and from there it fades to nothing under the button.
        let cut = div().w_full().max_h(px(limit)).overflow_hidden().child(content);
        div().relative().w_full().child(crate::frost::fade_edges(cut, |b| (px(0.0), b.size.height * 0.38)).w_full())
            .child(div().absolute().bottom(px(5.0)).left_0().right_0().flex().justify_center().child(super::tip::tip(format!("tip all {key}"), t!("Ver todo")).child(button)))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{aside, greys, muted};
    use crate::look::Look;
    use bruh_core::{change::given, model::{Kind, Step}};
    use gpui::rgb;

    #[test]
    fn collapsible_header_is_softer_than_body_in_light_and_dark() {
        for dark in [false, true] {
            let natural = Look::new(dark);
            let (head, meta) = muted(&natural);
            // The steps are the greys of the look, and over a photo they stay apart from the ink of what is said.
            assert_eq!(greys(&natural), (natural.soft, natural.faint));
            assert!(head.a < 1.0 && meta.a < head.a, "natural dark={dark}: head={:?} meta={:?}", head, meta);

            // Photo / scene looks keep `faint` near full ink; `muted` caps it to a calm grey.
            let mut scene = natural;
            scene.soft = scene.ink.opacity(0.90);
            scene.faint = scene.ink.opacity(0.80);
            let (scene_head, scene_meta) = muted(&scene);
            assert!((scene_head.a - if dark { 0.58 } else { 0.56 }).abs() < 0.01, "scene dark={dark}: head={:?}", scene_head);
            assert!((scene_meta.a - scene_head.a * 0.82).abs() < 0.01, "scene dark={dark}: meta={:?}", scene_meta);
            assert!(greys(&scene).0.a < 0.75 && greys(&scene).1.a < greys(&scene).0.a);

            // Lower-contrast themes keep a slightly higher floor so the summary stays legible.
            let mut soft_theme = natural;
            soft_theme.paper = rgb(0xeff1f5).into();
            soft_theme.ink = rgb(0x4c4f69).into();
            soft_theme.faint = soft_theme.ink.opacity(0.78);
            let (theme_head, theme_meta) = muted(&soft_theme);
            assert!((theme_head.a - 0.70).abs() < 0.01, "theme: {:?}", theme_head);
            assert!((theme_meta.a - 0.70 * 0.82).abs() < 0.01, "theme meta: {:?}", theme_meta);
        }
    }
    #[test]
    fn only_what_comes_after_the_code_or_lasts_closes_it() {
        let read = Step { kind: Kind::Tool, tool: "read".into(), title: "Leyó a.rs".into(), began: 10.0, ended: 10.1, code: given("read", &serde_json::json!({"path": "/x/a.rs"})).map(Into::into), ..Step::default() };
        let other = |began, ended| Step { kind: Kind::Command, tool: "bash".into(), detail: "cargo test".into(), running: ended == 0.0, began, ended, ..Step::default() };
        let thinks = Step { kind: Kind::Thinking, running: true, began: 20.0, ..Step::default() };
        assert!(aside(&[], 11.0) && aside(&[other(10.0, 10.1)], 11.0) && !aside(&[read.clone(), thinks], 30.0));
        // Asked for in the same breath, and after it.
        assert!(!aside(&[read.clone(), other(10.0, 10.2)], 30.0) && aside(&[read.clone(), other(12.0, 12.1)], 30.0));
        // One that takes its time, while it does and once it is over.
        assert!(!aside(&[read.clone(), other(10.0, 0.0)], 11.0) && aside(&[read.clone(), other(10.0, 0.0)], 13.0) && aside(&[read, other(10.0, 14.0)], 30.0));
    }
}
