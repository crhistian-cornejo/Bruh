//! The code that hangs from the steps that go up: the window where it is read and written (`LiveCode`), and the bars its lines become as
//! they go up into their row, so that what was done is still seen there, small.
use super::{Belt, Item, Mode, ROW, TOP, go, rise};
use crate::{feel::{Moving, ease_out, mix}, look::*, room::Room, speech::{rows::{self, Row, What}, said}};
use bruh_core::{change::{self, Code}, model::Step};
use bruh_ui::components::{Bar, Hands, LiveCode, Page, Piece, Scene, Sheet, Told};
use gpui::{prelude::*, *};
use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc, time::{Duration, Instant}};

pub(super) use bruh_ui::components::HIGH as TALL;
/// How many bars fit in a row, how wide their place is, and how far each is from the next.
const BARS: usize = 5;
pub(super) const WIDE: f32 = 24.0;
const NEXT: f32 = 3.2;
/// What a bar takes to come to its row.
const RISE: f32 = 0.52;
/// What ended less than this ago, in seconds, has not been seen yet.
const FRESH: f64 = 2.0;
/// Longer than this a file is not shown as it is read.
const LONG: u64 = 1_000_000;

/// The code of one step, as far as it is known.
#[derive(Clone, Debug)]
pub(in crate::speech) struct Held { id: String, code: Arc<Code>, over: bool, failed: bool, /** Over for a while. */ old: bool }
impl Held {
    /// One for each file it touches.
    pub fn of(s: &Step) -> Vec<Held> {
        let Some(code) = rows::code(s) else { return vec![] };
        // Some only tell of a step once it is over: that alone does not make it old.
        let old = !s.running && bruh_core::model::now() - s.ended > FRESH;
        let held = |id: String, code: Arc<Code>| Held { id, over: code.over || !s.running, code, failed: s.failed, old };
        std::iter::once(held(s.id.clone(), code.clone())).chain(code.also.iter().enumerate().map(|(n, c)| held(format!("{}#{}", s.id, n + 1), c.clone().into()))).collect()
    }
    fn hands(&self) -> Hands { match self.code.hands { change::Hands::Reads { from, lines } => Hands::Reads { from, lines }, change::Hands::Edits => Hands::Edits, change::Hands::Writes => Hands::Writes } }
}
struct Strip { bar: Bar, row: String, from: f32, at: Instant, /** Where among the others, once it has a place. */ slot: Option<Moving>, light: Moving }
pub(in crate::speech) struct Stage {
    scene: Rc<RefCell<Scene>>, /** The files of the steps that wait for theirs. */ pages: HashMap<String, Sheet>, strips: Vec<Strip>,
    /// What each row last said of its changes: folding, its steps are apart again and it goes on saying it.
    said: HashMap<String, (usize, usize)>,
    top: Moving, high: Moving, there: Moving,
    /// What is being done now has no code, though its row may not go up.
    pub aside: bool,
}
impl Stage {
    /// What was over before it was first seen does not happen again.
    pub fn new(items: &[Item], late: bool) -> Stage {
        let done = items.iter().flat_map(|i| &i.codes).filter(|h| late && h.old).map(|h| h.id.as_str());
        Stage { scene: Rc::new(RefCell::new(Scene::after(done))), pages: HashMap::new(), strips: vec![], said: HashMap::new(), top: Moving::new(0.0), high: Moving::new(0.0), there: Moving::new(0.0), aside: false }
    }
    pub fn open(&self) -> bool { self.there.goal() > 0.0 }
    pub fn barred(&self, row: &str) -> bool { self.strips.iter().any(|s| s.row == row && s.light.goal() > 0.0) }
    /// The ones whose file has to be read, that from now on wait for it.
    pub fn asks(&mut self, items: &[Item]) -> Vec<(String, String)> {
        let scene = self.scene.borrow();
        let new: Vec<(String, String)> = items.iter().flat_map(|i| &i.codes).filter(|h| !self.pages.contains_key(&h.id) && scene.wants(&h.id, &h.code.path, h.hands())).map(|h| (h.id.clone(), h.code.path.clone())).collect();
        drop(scene);
        for (id, _) in &new { self.pages.insert(id.clone(), Sheet::Waits); }
        new
    }
    pub fn comes(&mut self, id: &str, sheet: Sheet) { if let Some(s) = self.pages.get_mut(id) { *s = sheet; } }
    /// The lines that a row of changes says that came and went, with the ones being written now.
    pub fn count(&mut self, row: &Row, live: bool) -> Option<(usize, usize)> {
        if !live { return self.said.get(row.id()).copied(); }
        let scene = self.scene.borrow();
        let all = row.steps.iter().filter(|s| !s.failed && !scene.waits(&s.id)).filter_map(|s| if s.running || scene.busy(&s.id) { scene.count(&s.id).or_else(|| rows::code(s).filter(|_| scene.past(&s.id)).map(|c| c.count())) } else if row.what == What::Run { rows::code(s).map(|c| c.count()) } else { said::lines(&[(*s).clone()]).or_else(|| scene.count(&s.id)) }).fold((0, 0), |a, c| (a.0 + c.0, a.1 + c.1));
        drop(scene);
        if all == (0, 0) { return None; }
        self.said.insert(row.id().to_owned(), all);
        Some(all)
    }
}
/// A file as it is now, with its colours. What is not text, or is very long, is not shown.
pub(in crate::speech) fn read(path: &str) -> Sheet {
    let text = std::fs::metadata(path).ok().filter(|m| m.is_file() && m.len() <= LONG).and_then(|_| std::fs::read_to_string(path).ok()).filter(|t| !t.contains('\0'));
    text.map_or(Sheet::Missing, |t| Sheet::Here(Arc::new(Page::read(path, &t))))
}

impl Belt {
    /// Tells the scene what is known. The last of the rows that may go up: the ones after it wait for its change to be seen.
    pub(super) fn tells(&mut self, items: &[Item], mode: Mode, still: bool) -> usize {
        let c = &mut self.code;
        let told: Vec<Told> = items.iter().flat_map(|i| &i.codes).map(|h| Told {
            id: &h.id, path: &h.code.path, hands: h.hands(), over: h.over, failed: h.failed, sheet: c.pages.get(&h.id).cloned().unwrap_or(Sheet::Waits),
            pieces: h.code.pieces.iter().map(|p| Piece { old: &p.old, new: &p.new, known: p.known }).collect(),
        }).collect();
        let mut scene = c.scene.borrow_mut();
        if mode != Mode::Live { scene.hurry(); }
        scene.tell(&told, mode == Mode::Shut || c.aside, still);
        scene.first().and_then(|id| items.iter().position(|i| i.codes.iter().any(|h| h.id == id))).unwrap_or(usize::MAX)
    }
    /// Puts the lines that left in their rows. `belt` are the rows that go up.
    pub(super) fn codes(&mut self, items: &[Item], belt: &[usize], full: usize, mode: Mode, still: bool, now: Instant) -> bool {
        let c = &mut self.code;
        let mut scene = c.scene.borrow_mut();
        let (left, open) = (scene.left(), scene.open() && mode == Mode::Live && self.front.is_none());
        drop(scene);
        let scene = c.scene.borrow();
        c.pages.retain(|id, _| items.iter().flat_map(|i| &i.codes).any(|h| h.id == *id && scene.wants(id, &h.code.path, h.hands())));
        drop(scene);

        let top = TOP + full as f32 * ROW + 4.0;
        // Closed, it is already where it will open.
        if open && c.there.value() <= 0.0 { c.top.jump(top); }
        go(&mut c.top, top, 0.52, rise, still);
        go(&mut c.high, if open { TALL } else { 0.0 }, 0.52, rise, still);
        go(&mut c.there, if open { 1.0 } else { 0.0 }, if open { 0.3 } else { 0.2 }, ease_out, still);

        for bar in left {
            let Some(row) = belt.iter().map(|i| &items[*i]).find(|i| i.codes.iter().any(|h| h.id == bar.step)) else { continue };
            // In the list, or with less motion, they are already there.
            let at = if still || mode == Mode::Open { now.checked_sub(Duration::from_secs(9)).unwrap_or(now) } else { now + Duration::from_secs_f32(bar.late) };
            let row = row.id.clone();
            c.strips.push(Strip { from: c.top.value() + bar.top, row: row.clone(), at, slot: None, light: Moving::new(1.0), bar });
            let mut here: Vec<usize> = (0..c.strips.len()).filter(|n| c.strips[*n].row == row && c.strips[*n].light.goal() > 0.0).collect();
            // Not all of them fit: the oldest of the colour there is most of goes, so that what went away is still told from what came.
            while here.len() > BARS {
                let bad = here.iter().filter(|n| c.strips[**n].bar.bad).count() * 2 > here.len();
                let n = here.remove(here.iter().position(|n| c.strips[*n].bar.bad == bad).unwrap_or(0));
                go(&mut c.strips[n].light, 0.0, 0.2, ease_out, still);
            }
            for (k, n) in here.iter().enumerate() {
                let (y, slot) = ((k as f32 - (here.len() - 1) as f32 / 2.0) * NEXT, &mut c.strips[*n].slot);
                match slot { Some(s) => go(s, y, 0.3, rise, still), None => *slot = Some(Moving::new(y)) }
            }
        }
        // What was undone, or is no longer one of the rows, leaves nothing.
        for s in &mut c.strips { if items.iter().flat_map(|i| &i.codes).any(|h| h.id == s.bar.step && h.failed) { go(&mut s.light, 0.0, 0.2, ease_out, still); } }
        c.strips.retain(|s| (s.light.goal() > 0.0 || s.light.moving()) && (mode == Mode::Open || belt.iter().any(|i| items[*i].id == s.row)));
        [&c.top, &c.high, &c.there].iter().any(|m| m.moving()) || c.strips.iter().any(|s| now < s.at + Duration::from_secs_f32(RISE) || s.slot.as_ref().is_some_and(Moving::moving) || s.light.moving())
    }
}
impl Room {
    /// The window of the code, and over all of it the lines on their way to their row.
    pub(super) fn code_drawn(&self, belt: &Belt, now: Instant, cx: &App) -> (Option<AnyElement>, Vec<AnyElement>) {
        let (l, c) = (Look::of(cx), &belt.code);
        let (high, seen) = (c.high.value(), c.there.value());
        let window = (high >= 1.0 && seen > 0.01).then(|| div().absolute().top(px(c.top.value())).left_0().right_0()
            .child(LiveCode::new(&c.scene).open(high, seen).light(crate::scenery::reading(cx)).font(crate::cards::code::mono()).tones(|tone, cx| { let l = Look::of(cx); crate::scenery::over_scene(crate::cards::code::colour(tone, l.paper.l < 0.5, l), cx) })).into_any_element());
        let wide = belt.wide.get().max(1.0);
        let strips = if belt.mode == Mode::Open { vec![] } else { c.strips.iter().filter_map(|s| {
            let line = belt.lines.get(&s.row)?;
            let light = s.light.value() * line.light.value();
            if light <= 0.01 || line.gap.get() < 0.0 { return None; }
            let t = now.saturating_duration_since(s.at).as_secs_f32() / RISE;
            // It gets to its side before it gets up: it goes in a curve, and not straight.
            let (up, side) = (rise(t.min(1.0)), rise((t * 1.25).min(1.0)));
            let (x, y) = (line.gap.get() + 1.0 + s.bar.x * (WIDE - 2.0), TOP + line.y.value() + 14.0 + s.slot.as_ref().map_or(0.0, Moving::value));
            let w = (s.bar.wide * (WIDE - 2.0) * (1.0 - s.bar.x)).max(3.0);
            let colour = if s.bar.bad { l.bad } else { l.good };
            Some(div().absolute().left(px(mix(0.0, x, side))).top(px(mix(s.from, y, up))).w(px(mix(wide, w, side))).h(px(mix(bruh_ui::components::LINE, 2.0, side))).rounded(px(2.0)).bg(colour.opacity(mix(0.16, 0.92, (up * 1.1).min(1.0)) * light)).into_any_element())
        }).collect() };
        (window, strips)
    }
    /// Reads the files the steps in sight are about, away from the window.
    pub(in crate::speech) fn code_asked(&self, belt: &mut Belt, name: &str, items: &[Item], cx: &mut Context<Self>) {
        for (id, path) in belt.code.asks(items) {
            let name = name.to_owned();
            let read = cx.background_executor().spawn(async move { read(&path) });
            cx.spawn(async move |room, cx| {
                let sheet = read.await;
                let _ = room.update(cx, |room, cx| { if let Some(b) = room.parts.speech.belts.get_mut(&name) { b.code.comes(&id, sheet); } cx.notify(); });
            }).detach();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Held, TALL, read};
    use crate::speech::belt::{Belt, Item, Mode, ROW};
    use bruh_core::change::{Code, given};
    use bruh_ui::components::Sheet;
    use std::time::Duration;
    fn row(id: &str, codes: Vec<Held>) -> Item { Item { id: id.into(), codes, ..Item::default() } }
    fn held(id: &str, path: &str, old: &str, new: &str, over: bool) -> Held { Held { id: id.into(), code: Code { over, ..given("Edit", &serde_json::json!({"file_path": path, "old_string": old, "new_string": new})).unwrap() }.into(), over, failed: false, old: false } }
    /// Places it as if each time a moment went by, with its files read at once.
    fn goes(b: &mut Belt, all: &[Item], mode: Mode) {
        for _ in 0..3 {
            for at in b.born.values_mut() { *at = at.checked_sub(Duration::from_secs(5)).unwrap(); }
            for (id, path) in b.code.asks(all) { b.code.comes(&id, read(&path)); }
            b.place(all, mode, false, false);
        }
        // What came whole is written before the next one is.
        let since = std::time::Instant::now();
        while b.code.scene.borrow().stirs() && since.elapsed() < Duration::from_secs(5) { std::thread::sleep(Duration::from_millis(10)); b.place(all, mode, false, false); }
        for at in b.born.values_mut() { *at = at.checked_sub(Duration::from_secs(5)).unwrap(); }
        b.place(all, mode, false, false);
    }
    #[test]
    fn it_opens_under_the_rows_and_its_lines_go_up_into_them() {
        let path = std::env::temp_dir().join(format!("bruh-cinta-{}.rs", std::process::id()));
        std::fs::write(&path, "uno\ndos\ntres\n").unwrap();
        let path = path.to_str().unwrap();
        let mut all = vec![row("a", vec![held("1", path, "dos", "", false)])];
        let mut b = Belt::new("t", Mode::Live, &all);
        goes(&mut b, &all, Mode::Live);
        assert_eq!((b.code.open(), b.high.goal(), b.code.barred("a")), (true, ROW + 6.0 + TALL + 12.0, false));
        // The same file again: it is one row, that counts both, and nothing closes.
        all[0].codes = vec![held("1", path, "dos", "DOS", true), held("2", path, "tres", "cuatro\ncinco", true)];
        goes(&mut b, &all, Mode::Live);
        assert!(b.code.open() && b.code.barred("a") && b.lines["a"].mini.goal() == 1.0);
        // Something with no code: it closes, and the lines stay in their row. No more than fit.
        all.push(row("b", vec![]));
        b.code.aside = true;
        goes(&mut b, &all, Mode::Live);
        assert_eq!((b.code.open(), b.high.goal()), (false, 2.0 * ROW + 6.0));
        let here = b.code.strips.iter().filter(|s| s.light.goal() > 0.0).count();
        assert!((3..=super::BARS).contains(&here) && b.code.strips.iter().any(|s| s.bar.bad) && b.code.strips.iter().any(|s| !s.bar.bad));
        // Over: all of it goes with its rows.
        goes(&mut b, &all, Mode::Shut);
        assert!(!b.code.open() && b.high.goal() == 0.0);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn a_file_that_changed_meanwhile_is_asked_for_again() {
        let path = std::env::temp_dir().join(format!("bruh-relee-{}.rs", std::process::id()));
        std::fs::write(&path, "uno\ndos\ntres\n").unwrap();
        let file = path.to_str().unwrap();
        let mut all = vec![row("a", vec![held("1", file, "dos", "DOS", true)])];
        let mut b = Belt::new("t", Mode::Live, &all);
        goes(&mut b, &all, Mode::Live);
        // A change of what is in sight needs nothing more; one of what a formatter left, the file as it is now.
        all[0].codes.push(held("2", file, "tres", "TRES", true));
        goes(&mut b, &all, Mode::Live);
        assert!(b.code.asks(&all).is_empty());
        std::fs::write(&path, "uno\nDOS\ncuatro;\n").unwrap();
        all[0].codes.push(held("3", file, "cuatro;", "cinco;", true));
        b.place(&all, Mode::Live, false, false);
        assert_eq!(b.code.asks(&all), [("3".to_owned(), file.to_owned())]);
        // Once, and it is written when it comes.
        assert!(b.code.asks(&all).is_empty());
        b.code.comes("3", read(file));
        goes(&mut b, &all, Mode::Live);
        assert!(b.code.asks(&all).is_empty() && b.code.scene.borrow().count("3") == Some((1, 1)));
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn what_was_done_before_it_was_seen_is_not_done_again() {
        let past = |id, path| Held { old: true, ..held(id, path, "a", "b", true) };
        let all = [row("a", vec![past("1", "/x/a.rs")]), row("b", vec![past("2", "/x/b.rs")])];
        let mut b = Belt::new("t", Mode::Live, &all);
        assert!(b.code.asks(&all).is_empty());
        goes(&mut b, &all, Mode::Live);
        assert!(!b.code.open() && !b.code.barred("a"));
        // Two that came at once and already over have not been seen by anyone.
        let all = [row("a", vec![held("1", "/x/a.rs", "a", "b", true)]), row("b", vec![held("2", "/x/b.rs", "a", "b", true)])];
        let mut b = Belt::new("t", Mode::Live, &all);
        goes(&mut b, &all, Mode::Live);
        assert!(b.code.open());
        // In the list there is no window: each step has its own under it.
        let all = [row("a", vec![held("1", "/x/a.rs", "a", "b", false)])];
        let mut b = Belt::new("t", Mode::Live, &all);
        goes(&mut b, &all, Mode::Live);
        assert!(b.code.open());
        goes(&mut b, &all, Mode::Open);
        assert!(!b.code.open());
    }
    #[test]
    fn only_text_is_shown() {
        let folder = std::env::temp_dir().join(format!("bruh-hoja-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let at = |name: &str, what: &[u8]| { let f = folder.join(name); std::fs::write(&f, what).unwrap(); read(f.to_str().unwrap()) };
        assert!(matches!(at("a.rs", b"fn a() {}"), Sheet::Here(_)) && matches!(at("a.png", b"\x89PNG\0"), Sheet::Missing) && matches!(at("a.bin", b"a\0b"), Sheet::Missing));
        assert!(matches!(read(folder.to_str().unwrap()), Sheet::Missing) && matches!(read("/x/nada"), Sheet::Missing));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
