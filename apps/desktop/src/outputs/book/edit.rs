//! What is about to change in a book: what a model proposed and what the user writes. The file only changes when the user applies
//! it; meanwhile the sheet is seen as it would end up. What is kept of it is of `bruh_papers::propose`.
use super::*;
use bruh_papers::{fill, propose::{self, Cell, Missing, Proposal}};
use gpui_component::input::{InputEvent, InputState};
use std::{collections::HashSet, path::PathBuf};

pub type Spot = (usize, usize, usize);
/// Free rows and columns after the last ones, to go on writing.
const MORE: (usize, usize) = (12, 2);

pub struct Edits {
    pub home: PathBuf, pub path: PathBuf,
    /// Only what Excel writes now can be filled here.
    pub writable: bool,
    pub plan: Proposal,
    /// How the cells end up, those that are filled and those that depend on them, by their tab.
    pub seen: HashMap<Spot, String>, pub unknown: HashSet<Spot>,
    /// What is written over the cells, and the cell and the words it began with.
    pub field: Option<(Entity<InputState>, Subscription)>, pub of: Option<(Spot, String)>,
    pub focus: FocusHandle, pub why: Option<String>, pub busy: bool,
    /// How many were written just now, while that can be undone from here.
    pub done: Option<usize>,
    turn: u64,
}
impl Edits {
    pub fn new(home: PathBuf, path: PathBuf, writable: bool, cx: &mut Context<BookView>) -> Edits {
        Edits { home, path, writable, plan: Proposal::default(), seen: HashMap::new(), unknown: HashSet::new(), field: None, of: None, focus: cx.focus_handle(), why: None, busy: false, done: None, turn: 0 }
    }
    /// The rows and the columns there are to see: with what is filled out of them, and with room when more can be written.
    pub fn reach(&self, at: usize, d: &Drawn) -> (usize, usize) {
        let more = if self.writable && !d.tab.cut { MORE } else { (0, 0) };
        self.seen.keys().filter(|s| s.0 == at).fold((d.tab.rows.len() + more.0, d.columns() + more.1), |far, s| (far.0.max(s.1 + 1), far.1.max(s.2 + 1)))
    }
}
/// A number as the language of the app writes its decimals: with a point, «1200.125» would be read in Spanish as thousands.
fn spelled(n: &str) -> String { if bruh_lang::now() == bruh_lang::Lang::Es && n.parse::<f64>().is_ok() { n.replace('.', ",") } else { n.to_owned() } }

/// The field is of one line, and drops these.
fn one_line(text: &str) -> String { text.replace(['\n', '\r', '\t'], "") }

impl BookView {
    /// What there is in a cell to change it: what is proposed, its formula, or its value without the clothes of its format.
    pub(super) fn raw(&self, (tab, r, c): Spot) -> String {
        if let Some(p) = self.proposed((tab, r, c)) { return p.fill.value.clone(); }
        let Some(Ok(d)) = self.tabs.get(&tab) else { return String::new() };
        if let Some(f) = d.tab.formulas.get(&(r, c)) { return f.clone(); }
        let shown = d.tab.rows.get(r).and_then(|row| row.get(c)).cloned().unwrap_or_default();
        // A date is only a number inside, and a percentage is written as it is read.
        let dressed = shown.contains(['%', '/', ':']) || shown.chars().filter(|c| c.is_alphabetic()).count() > 3;
        match d.tab.plain.get(&(r, c)) { Some(n) if !dressed => spelled(n), Some(_) => shown, None => spelled(&shown) }
    }
    pub(super) fn proposed(&self, (tab, r, c): Spot) -> Option<&Cell> { let e = &self.edits; if e.plan.cells.is_empty() { return None; } e.plan.of(self.names.get(tab)?, &cell(r, c)) }
    pub(super) fn missing(&self, (tab, r, c): Spot) -> Option<&Missing> { let e = &self.edits; if e.plan.missing.is_empty() { return None; } let (name, at) = (self.names.get(tab)?, cell(r, c)); e.plan.missing.iter().find(|m| m.tab == *name && m.cell == at) }
    /// The only cell that is chosen.
    pub(super) fn one(&self) -> Option<Spot> { self.picked.as_ref().filter(|(a, b)| a.len() == 1 && b.len() == 1).map(|(a, b)| (self.at, a.start, b.start)) }

    fn learn(&mut self, plan: Proposal, out: fill::Outcome) {
        let at = |tab: &str| self.names.iter().position(|n| n == tab);
        let seen = out.cells.into_iter().filter_map(|(tab, r, c, said)| Some(((at(&tab)?, r, c), said))).collect();
        let unknown = out.unknown.into_iter().filter_map(|(tab, r, c)| Some((at(&tab)?, r, c))).collect();
        (self.edits.seen, self.edits.unknown, self.edits.plan) = (seen, unknown, plan);
        // Another cell, or this one with something else in it: the field is written again.
        if self.edits.of.as_ref().is_some_and(|(spot, was)| *was != one_line(&self.raw(*spot))) { self.edits.of = None; }
    }
    /// Reads again what is proposed; `file`, also the book, that was written.
    pub fn reload(&mut self, file: bool, cx: &mut Context<Self>) {
        let e = &mut self.edits;
        e.turn += 1;
        let (turn, home, path, at) = (e.turn, e.home.clone(), e.path.clone(), self.at);
        cx.spawn(async move |this, cx| {
            let (new, plan, out) = cx.background_executor().spawn(async move {
                let new = file.then(|| Book::open(&path).and_then(|mut b| { let tab = b.tab(at.min(b.names.len().saturating_sub(1)))?; Ok((b, Drawn::new(tab))) }));
                let plan = propose::of(&home, &path).unwrap_or_default();
                let out = if plan.cells.is_empty() { Ok(fill::Outcome::default()) } else { fill::preview(&path, &plan.fills()) };
                (new, plan, out)
            }).await;
            let _ = this.update(cx, |v, cx| {
                // The book that was written is read whatever came after.
                match new {
                    Some(Ok((book, drawn))) => {
                        (v.names, v.at) = (book.names.clone(), at.min(book.names.len().saturating_sub(1)));
                        v.book = Arc::new(Mutex::new(book));
                        v.tabs = HashMap::from([(v.at, Ok(Rc::new(drawn)))]);
                    }
                    Some(Err(why)) => v.edits.why = Some(why),
                    None => {}
                }
                if v.edits.turn != turn { return cx.notify(); }
                let out = out.unwrap_or_else(|why| { v.edits.why = Some(why); fill::Outcome::default() });
                v.learn(plan, out);
                cx.notify();
            });
        }).detach();
    }
    /// Something done with the proposals away from the window; then they are read again, and the file too if it was written.
    fn work(&mut self, file: bool, with: impl FnOnce(&std::path::Path, &std::path::Path) -> Result<usize, String> + Send + 'static, then: impl FnOnce(&mut Self, usize) + 'static, cx: &mut Context<Self>) {
        if self.edits.busy { return; }
        (self.edits.busy, self.edits.why) = (true, None);
        let (home, path) = (self.edits.home.clone(), self.edits.path.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { with(&home, &path) }).await;
            let _ = this.update(cx, |v, cx| {
                v.edits.busy = false;
                match done { Ok(n) => { then(v, n); v.reload(file, cx); } Err(why) => { v.edits.why = Some(why); v.reload(file, cx); } }
                super::super::proposed::changed(&v.edits.home, cx);
                cx.notify();
            });
        }).detach();
    }
    pub(super) fn apply(&mut self, only: Option<Spot>, cx: &mut Context<Self>) {
        let Some(only) = self.named(only) else { return };
        // What is half written in the field goes too, and before.
        let late = self.half(cx).and_then(|((tab, r, c), value)| Some((self.names.get(tab)?.clone(), cell(r, c), value)));
        self.work(true, move |home, path| late.map_or(Ok(()), |(tab, name, value)| propose::write(home, path, &tab, &name, &value).map(|_| ())).and_then(|()| propose::apply(home, path, only.as_ref().map(|o| (o.0.as_str(), o.1.as_str())))), |v, n| v.edits.done = Some(n), cx);
    }
    pub(super) fn discard(&mut self, only: Option<Spot>, cx: &mut Context<Self>) {
        let Some(only) = self.named(only) else { return };
        self.work(false, move |home, path| propose::discard(home, path, only.as_ref().map(|o| (o.0.as_str(), o.1.as_str()))).map(|()| 0), |_, _| {}, cx);
    }
    pub(super) fn undo(&mut self, cx: &mut Context<Self>) { self.work(true, propose::undo, |v, _| v.edits.done = None, cx); }
    /// One by its names, or all. `None` when that tab is no longer there.
    fn named(&self, only: Option<Spot>) -> Option<Option<(String, String)>> { match only { None => Some(None), Some((tab, r, c)) => Some(Some((self.names.get(tab)?.clone(), cell(r, c)))) } }

    #[cfg(feature = "puppet")]
    pub fn order(&mut self, what: &str, cx: &mut Context<Self>) { match what { "apply" => self.apply(None, cx), "undo" => self.undo(cx), _ => self.discard(None, cx) } }

    /// What the field says goes to its cell, if it was changed.
    pub(super) fn commit(&mut self, cx: &mut Context<Self>) { if let Some((spot, value)) = self.half(cx) { self.put(spot, value, cx); } }
    fn half(&self, cx: &App) -> Option<(Spot, String)> {
        let (Some((field, _)), Some((spot, was))) = (&self.edits.field, &self.edits.of) else { return None };
        let now = field.read(cx).value().to_string();
        (now != *was && self.edits.writable).then_some((*spot, now))
    }
    fn put(&mut self, spot: Spot, value: String, cx: &mut Context<Self>) {
        let Some(tab) = self.names.get(spot.0).cloned() else { return };
        let e = &mut self.edits;
        e.turn += 1;
        let (turn, home, path, name) = (e.turn, e.home.clone(), e.path.clone(), cell(spot.1, spot.2));
        // What was written is seen at once; what depends on it, when it is worked out.
        e.seen.insert(spot, value.clone());
        (e.of, e.why, e.done) = (Some((spot, value.clone())), None, None);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (done, plan) = {
                let (path, tab, name) = (path.clone(), tab, name.clone());
                cx.background_executor().spawn(async move { let done = propose::write(&home, &path, &tab, &name, &value); (done, propose::of(&home, &path).unwrap_or_default()) }).await
            };
            let _ = this.update(cx, |v, cx| {
                super::super::proposed::changed(&v.edits.home, cx);
                match done {
                    Ok(out) => if v.edits.turn == turn { v.learn(plan, out) },
                    Err(why) => { v.edits.why = Some(if why.contains(&name) { why } else { tf!("{cell}: {why}", cell = name, why = why) }); v.edits.of = None; v.reload(false, cx); }
                }
                cx.notify();
            });
        }).detach();
    }
    /// The field with what the chosen cell has. It is only written again when another one is chosen.
    pub(super) fn field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if self.edits.field.is_none() {
            let field = cx.new(|cx| InputState::new(window, cx));
            let sub = cx.subscribe_in(&field, window, |v: &mut BookView, _, e: &InputEvent, window, cx| if let InputEvent::PressEnter { shift, .. } = e { v.commit(cx); v.walk(if *shift { -1 } else { 1 }, 0, cx); v.edits.focus.focus(window, cx); });
            self.edits.field = Some((field, sub));
        }
        let field = self.edits.field.as_ref().expect("made above").0.clone();
        let one = self.one();
        if self.edits.of.as_ref().map(|o| o.0) != one {
            let raw = one.map(|s| self.raw(s)).unwrap_or_default();
            field.update(cx, |f, cx| f.set_value(raw, window, cx));
            // As the field holds it: comparing with anything else would take a cell of several lines as edited.
            self.edits.of = one.map(|s| (s, field.read(cx).value().to_string()));
        }
        field
    }
    pub(super) fn write_here(&mut self, first: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.edits.writable || self.one().is_none() { return; }
        let field = self.field(window, cx);
        field.update(cx, |f, cx| { if let Some(first) = first { f.set_value(first.to_owned(), window, cx); } f.focus(window, cx); });
        cx.notify();
    }
    /// Leaves the cell as it was before writing in it.
    pub(super) fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) { self.edits.of = None; self.edits.focus.focus(window, cx); cx.notify(); }
    fn walk(&mut self, down: i32, across: i32, cx: &mut Context<Self>) {
        let Some((rows, columns)) = &self.picked else { return };
        let go = |at: usize, by: i32| at.saturating_add_signed(by as isize);
        let (r, c) = (go(rows.start, down), go(columns.start, across));
        self.pick(r..r + 1, c..c + 1, true, cx);
    }
    /// The keys of a sheet, while the cells have the keyboard.
    pub(super) fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if self.picked.is_none() || !self.edits.focus.is_focused(window) { return; }
        let command = k.modifiers.platform || k.modifiers.control;
        match k.key.as_str() {
            _ if command || k.modifiers.alt && k.key_char.is_none() => return,
            "up" => self.walk(-1, 0, cx), "down" => self.walk(1, 0, cx), "left" => self.walk(0, -1, cx), "right" => self.walk(0, 1, cx),
            "tab" => self.walk(0, if k.modifiers.shift { -1 } else { 1 }, cx),
            "enter" | "f2" => self.write_here(None, window, cx),
            "backspace" | "delete" => if let Some(spot) = self.one().filter(|s| self.edits.writable && !self.raw(*s).is_empty()) { self.put(spot, String::new(), cx); self.edits.of = None; },
            _ => match k.key_char.as_deref().filter(|c| c.chars().all(|c| !c.is_control()) && !c.is_empty()) { Some(first) => self.write_here(Some(first), window, cx), None => return },
        }
        cx.stop_propagation();
    }
    /// The next one that is proposed after the chosen one, whatever tab it is in.
    pub(super) fn next(&mut self, cx: &mut Context<Self>) {
        let spots: Vec<Spot> = self.edits.plan.cells.iter().map(|c| (&c.fill.tab, &c.fill.cell)).chain(self.edits.plan.missing.iter().map(|m| (&m.tab, &m.cell)))
            .filter_map(|(tab, name)| { let (row, column) = place(name)?; Some((self.names.iter().position(|n| n == tab)?, row?, column?)) }).collect();
        let here = self.one().and_then(|o| spots.iter().position(|s| *s == o)).map_or(0, |n| n + 1);
        let Some(&(tab, r, c)) = spots.get(here).or(spots.first()) else { return };
        self.turn_to(tab, cx);
        self.pick(r..r + 1, c..c + 1, true, cx);
    }
}
