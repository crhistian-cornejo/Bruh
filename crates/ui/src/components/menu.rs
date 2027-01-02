//! The menus that Bruh draws: what goes in them, where each row and each card goes and how they move. Anyone may open one:
//! `menu::open(entries, button, down, window, cx)`, or `menu::trigger` around a button.
use crate::motion::{ease_out, mix, spring};
use gpui::{AnyElement, AnyView, App, Context, Entity, FocusHandle, Focusable, Keystroke, Render, SharedString, SpringState, Window};
use std::rc::Rc;

mod view;
pub use view::{Scope, close, inside, is_open, layer, open, smoke, trigger, trigger_genie};

pub const PAD: f32 = 5.0;
/// Space above and below the light in a roomy row. The whole row still takes the click.
pub const ROW_INSET: f32 = 1.0;
pub const ROOMY_ROW: f32 = 32.0;
pub const GAP: f32 = 6.0;
pub const EDGE: f32 = 6.0;
/// What a button opens comes out in 0.3 s and leaves in 0.2: leaving is not worth watching.
pub const IN: f32 = 0.3;
pub const OUT: f32 = 0.2;
/// The one that comes out as a genie out of a lamp needs to be seen doing it, out and back.
pub const GENIE_IN: f32 = 0.34;
pub const GENIE_OUT: f32 = 0.24;
/// The corner of a card.
pub const CORNER: f32 = 14.0;
const SHARE: f32 = 0.72;
const SLIMMEST: f32 = 204.0;
/// How long the pointer rests on a row before its menu comes out: it may only be crossing it.
pub const UNFOLD: f32 = 0.14;

pub type Run = Rc<dyn Fn(&mut Window, &mut App)>;
/// A picture that is drawn each time the menu is: a face may still be on its way when it opens.
pub type Picture = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
/// The same for a logo in its own colours, told how tall to be: it grows with the card.
pub type Logo = Rc<dyn Fn(f32, &mut Window, &mut App) -> AnyElement>;
/// What opens the card at the side of a row. It is made as it opens.
pub type Opens = Rc<dyn Fn(&mut Window, &mut App) -> Panel>;

/// What a card does with a key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Heard { /// It was for it, and it goes no further.
    Kept, /// It is for the field that is being written in.
    Pass, /// It goes back to the menu it came from.
    Back }
/// A card at the side of a row that is not a list of rows: one with a field, or whose rows change while it is open. The menu gives
/// it its ground, its place and its movement, and it draws what is inside.
pub trait Inside: Render + Focusable {
    const WIDE: f32;
    fn tall(&self, cx: &App) -> f32;
    fn key(&mut self, stroke: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> Heard;
    /// Something would be lost if it went away because the pointer rests on another row.
    fn held(&self, cx: &App) -> bool;
}
#[derive(Clone)]
pub struct Panel { view: AnyView, focus: FocusHandle, wide: f32, tall: Rc<dyn Fn(&App) -> f32>, key: Rc<dyn Fn(&Keystroke, &mut Window, &mut App) -> Heard>, held: Rc<dyn Fn(&App) -> bool> }
impl Panel {
    pub fn new<T: Inside>(inside: Entity<T>, cx: &App) -> Panel {
        let (tall, key, held) = (inside.clone(), inside.clone(), inside.clone());
        Panel { focus: inside.focus_handle(cx), wide: T::WIDE, view: inside.into(), tall: Rc::new(move |cx| tall.read(cx).tall(cx)), key: Rc::new(move |stroke, window, cx| key.update(cx, |k, cx| k.key(stroke, window, cx))), held: Rc::new(move |cx| held.read(cx).held(cx)) }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind { #[default] Row, Header, Line }

/// One row of a menu.
#[derive(Clone, Default)]
pub struct Entry {
    pub kind: Kind,
    pub title: SharedString,
    /// A second line, smaller, under the title.
    pub note: SharedString,
    /// The name of its icon, drawn in the ink of the text.
    pub art: Option<SharedString>,
    /// The logo that is its picture, in its own colours.
    pub logo: Option<Logo>,
    /// What stands in the place of its picture, such as the face of an agent.
    pub picture: Option<Picture>,
    /// What stands at the right of the row and may change while the menu is open, such as a clock.
    pub tail: Option<Picture>,
    /// The longest words its tail may say, when they are more than a clock: the menu is made wide enough for them.
    pub widest: SharedString,
    pub on: bool,
    pub off: bool,
    pub danger: bool,
    pub roomy: bool,
    pub children: Vec<Entry>,
    /// A card of its own, in the place of a list of children.
    pub opens: Option<Opens>,
    pub run: Option<Run>,
    /// The letter that does the same with ⌘ (Ctrl on Windows), shown at the right.
    pub key: &'static str,
    /// The letter that does it alone, with its menu open.
    pub letter: &'static str,
}
impl Entry {
    pub fn row(title: impl Into<SharedString>, run: impl Fn(&mut Window, &mut App) + 'static) -> Entry { Entry { title: title.into(), run: Some(Rc::new(run)), ..Entry::default() } }
    pub fn header(title: impl Into<SharedString>) -> Entry { Entry { kind: Kind::Header, title: title.into(), ..Entry::default() } }
    pub fn line() -> Entry { Entry { kind: Kind::Line, ..Entry::default() } }
    pub fn more(title: impl Into<SharedString>, children: Vec<Entry>) -> Entry { Entry { title: title.into(), children, ..Entry::default() } }
    pub fn panel(title: impl Into<SharedString>, opens: impl Fn(&mut Window, &mut App) -> Panel + 'static) -> Entry { Entry { title: title.into(), opens: Some(Rc::new(opens)), ..Entry::default() } }
    /// It has something that comes out at its side.
    pub fn unfolds(&self) -> bool { !self.children.is_empty() || self.opens.is_some() }
    /// All menu icons resolve through the unified Phosphor icon set so every row shares the same size and style.
    pub fn art(mut self, name: &str) -> Entry { self.art = Some(name.to_owned().into()); self }
    pub fn icon(mut self, name: &str) -> Entry { self.art = Some(name.to_owned().into()); self }
    pub fn logo(mut self, draw: impl Fn(f32, &mut Window, &mut App) -> AnyElement + 'static) -> Entry { self.logo = Some(Rc::new(draw)); self }
    pub fn picture(mut self, draw: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Entry { self.picture = Some(Rc::new(draw)); self }
    pub fn tail(mut self, draw: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Entry { self.tail = Some(Rc::new(draw)); self }
    /// The same for a value in words with an arrow after it.
    pub fn tail_as(mut self, widest: impl Into<SharedString>, draw: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Entry { self.widest = widest.into(); self.tail(draw) }
    /// A symbol resolved through the unified icon set.
    pub fn symbol(mut self, name: &str) -> Entry { self.art = Some(name.to_owned().into()); self }
    /// Unified icon entry (keeps the historical two-argument call site, resolving the canonical name).
    pub fn sf(mut self, _system: &str, line: &str) -> Entry { self.art = Some(line.to_owned().into()); self }
    pub fn note(mut self, note: impl Into<SharedString>) -> Entry { self.note = note.into(); self }
    pub fn on(mut self, on: bool) -> Entry { self.on = on; self }
    pub fn enabled(mut self, on: bool) -> Entry { self.off = !on; self }
    pub fn danger(mut self, on: bool) -> Entry { self.danger = on; self }
    pub fn roomy(mut self) -> Entry { self.roomy = true; self }
    pub fn letter(mut self, letter: &'static str) -> Entry { self.letter = letter; self }
    pub fn key(mut self, key: &'static str) -> Entry { self.key = key; self }
}

pub fn tall(entry: &Entry) -> f32 {
    match entry.kind {
        Kind::Line => 9.0,
        Kind::Header if entry.picture.is_some() => 30.0,
        Kind::Header => 24.0,
        Kind::Row => (if entry.roomy { ROOMY_ROW } else { 28.0 }) + if entry.note.is_empty() { 0.0 } else { 14.0 },
    }
}
/// Without accents or capitals, to type a name and find it.
pub fn plain(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).map(|c| match c { 'á' | 'à' | 'ä' => 'a', 'é' | 'è' | 'ë' => 'e', 'í' | 'ì' | 'ï' => 'i', 'ó' | 'ò' | 'ö' => 'o', 'ú' | 'ù' | 'ü' => 'u', 'ñ' => 'n', c => c }).collect()
}

/// Where each row goes. Every one has a known height, so the pointer needs no view to know what is under it.
#[derive(Clone, Debug)]
pub struct Plan { pub tops: Vec<f32>, pub wide: f32, whole: f32, pub tall: f32, /// Some row has a picture, so all of them leave its place.
    pub pictures: bool,
    /// The column of the names of the groups, as wide as the longest: so their hairlines start and end at the same places.
    pub names: f32 }
/// The check with the two gaps and the air before it, and a point to spare: a point less and the longest name ends in three dots
/// just when it is the chosen one.
const CHECK: f32 = 8.0 + 6.0 + 8.0 + 16.0 + 1.0;
impl Plan {
    /// `measure` says how wide a text is at a size.
    pub fn new(entries: &[Entry], mut measure: impl FnMut(&str, f32) -> f32) -> Plan {
        let mut y = PAD;
        let tops = entries.iter().map(|e| { let top = y; y += tall(e); top }).collect();
        let pictures = entries.iter().any(|e| e.art.is_some() || e.logo.is_some() || e.picture.is_some());
        let mut text = 0f32;
        for e in entries { text = text.max(measure(&e.title, if e.kind == Kind::Header { 11.0 } else { 13.0 })).max(if e.note.is_empty() { 0.0 } else { measure(&e.note, 11.0) }); }
        // They are drawn heavier than they are measured here.
        let names = entries.iter().filter(|e| e.kind == Kind::Header && e.picture.is_some()).map(|e| (measure(&e.title, 11.5) * 1.1).ceil()).fold(0.0, f32::max);
        if names > 0.0 { text = text.max(names + 16.0); }
        // The margins, the picture and what goes at the right: the check, the keys or the arrow.
        // A letter in its key and the air before it take more than an arrow does.
        // Words at the right go with the arrow and the three gaps of the row.
        let worded = entries.iter().filter(|e| !e.widest.is_empty()).map(|e| measure(&e.widest, 12.0).ceil() + 16.0 + 22.0).fold(0.0, f32::max);
        let right = if entries.iter().any(|e| e.tail.is_some()) { worded.max(80.0) } else if entries.iter().any(|e| !e.letter.is_empty()) { 48.0 } else if entries.iter().any(|e| e.on) { CHECK } else { 36.0 };
        let wide = (text.ceil() + 24.0 + if pictures { 26.0 } else { 0.0 } + right).clamp(150.0, 340.0);
        Plan { names, tops, wide, whole: wide, tall: y + PAD, pictures }
    }
    /// The one of a card that has no rows of a menu.
    pub fn bare(wide: f32, tall: f32) -> Plan { Plan { tops: vec![], wide, whole: wide, tall, pictures: false, names: 0.0 } }
    /// Never wider than the window it opens in: what does not fit ends in three dots.
    pub fn within(mut self, screen: Rect) -> Plan { self.wide = self.wide.min(screen.w - 2.0 * EDGE).max(0.0); self }
    /// A list that comes out beside what is being read leaves part of it in sight: never more than this share of the window.
    pub fn beside_chat(mut self, screen: Rect) -> Plan { self.wide = self.wide.min((screen.w * SHARE).max(SLIMMEST)).min(screen.w - 2.0 * EDGE).max(0.0); self }
    /// Made too narrow for a clock on every row: the words need the room more. One that is small because its words are short has it.
    pub fn tight(&self) -> bool { self.wide < 232.0 && self.wide < self.whole }
    /// The column of the group names: the longest, while the hairlines after them keep most of what is left.
    pub fn column(&self) -> f32 { self.names.min((self.wide - 50.0).max(0.0) * 0.55) }
    pub fn usable(entries: &[Entry], i: usize) -> bool { entries.get(i).is_some_and(|e| e.kind == Kind::Row && !e.off) }
    pub fn row(&self, entries: &[Entry], y: f32) -> Option<usize> { (0..entries.len()).find(|&i| Plan::usable(entries, i) && y >= self.tops[i] && y < self.tops[i] + tall(&entries[i])) }
    /// The next row that can be chosen, round the ends.
    pub fn next(entries: &[Entry], from: Option<usize>, step: i32) -> Option<usize> {
        let count = entries.len() as i32;
        if count == 0 { return None; }
        let mut i = from.map_or(if step > 0 { -1 } else { count }, |f| f as i32);
        for _ in 0..count { i = (i + step + count).rem_euclid(count); if Plan::usable(entries, i as usize) { return Some(i as usize); } }
        None
    }
    pub fn find(entries: &[Entry], text: &str) -> Option<usize> {
        let wanted = plain(text);
        if wanted.is_empty() { return None; }
        (0..entries.len()).find(|&i| Plan::usable(entries, i) && plain(&entries[i].title).starts_with(&wanted))
    }
    /// How far the list can be rolled in a card this tall, and the roll that brings a row into sight.
    pub fn most(&self, room: f32) -> f32 { (self.tall - room).max(0.0) }
    pub fn show(&self, entries: &[Entry], i: usize, scroll: f32, room: f32) -> f32 {
        let (top, end) = (self.tops[i], self.tops[i] + tall(&entries[i]));
        if top - PAD < scroll { (top - PAD).max(0.0) } else if end + PAD > scroll + room { self.most(room).min(end + PAD - room) } else { scroll }
    }
}

/// A rectangle in the window, from its top left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Rect {
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h }
    pub fn mid_x(&self) -> f32 { self.x + self.w / 2.0 }
}

/// Above the button when there is room, which keeps the text being written in sight. Whole inside the window in any case.
/// Answers the card and whether it went up.
pub fn place(w: f32, h: f32, button: Rect, screen: Rect, down: bool) -> (Rect, bool) {
    let above = button.y - screen.y - GAP - EDGE;
    let below = screen.y + screen.h - (button.y + button.h) - GAP - EDGE;
    let up = if down { below < h && above > below } else { above >= h || above > below };
    let height = h.min((if up { above } else { below }).max(0.0));
    let x = button.x.min(screen.x + screen.w - EDGE - w).max(screen.x + EDGE);
    (Rect { x, y: if up { button.y - GAP - height } else { button.y + button.h + GAP }, w, h: height }, up)
}
/// Another menu, at the side of the row it comes from. Answers the card and whether it went to the right.
pub fn beside(w: f32, h: f32, row_top: f32, parent: Rect, screen: Rect) -> (Rect, bool) {
    let right = parent.x + parent.w + w + EDGE <= screen.x + screen.w;
    at_side(w, h, row_top, parent, screen, right, 2.0)
}
fn at_side(w: f32, h: f32, row_top: f32, parent: Rect, screen: Rect, right: bool, gap: f32) -> (Rect, bool) {
    let height = h.min(screen.h - EDGE * 2.0);
    let top = (row_top - PAD).min(screen.y + screen.h - EDGE - height).max(screen.y + EDGE);
    (Rect { x: if right { parent.x + parent.w + gap } else { (parent.x - w - gap).max(screen.x + EDGE) }, y: top, w, h: height }, right)
}

/// A panel leaves the same gap as a menu above its button. Allow for it when choosing the side, too.
fn panel_on_right(w: f32, parent: Rect, screen: Rect) -> bool { parent.x + parent.w + GAP + w + EDGE <= screen.x + screen.w }
pub fn room_beside(w: f32, parent: Rect, screen: Rect) -> bool { panel_on_right(w, parent, screen) || parent.x - w - GAP >= screen.x + EDGE }
fn panel_beside(w: f32, h: f32, row_top: f32, parent: Rect, screen: Rect) -> (Rect, bool) {
    at_side(w, h, row_top, parent, screen, panel_on_right(w, parent, screen), GAP)
}

// MARK: How it moves, as a function of the time since it opened or began to leave

fn step(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

/// The outline of a card on its way out of the button above it, `p` of the way: a neck as wide as the button that stretches
/// down, widens at its far end and then lets go of the button until it is the card.
#[derive(Clone, Copy)]
pub struct Lamp { pub top: f32, pub bottom: f32, card: Rect, neck: Rect, open: f32 }
impl Lamp {
    pub fn new(card: Rect, neck: Rect, p: f32) -> Lamp {
        let start = neck.y + neck.h;
        Lamp { top: mix(start, card.y, step((p - 0.4) / 0.6)), bottom: mix(start, card.y + card.h, step(p / 0.65)), card, neck, open: step((p - 0.3) / 0.7) }
    }
    /// Its left and right edges at the height `y`.
    pub fn sides(&self, y: f32) -> (f32, f32) {
        let start = self.neck.y + self.neck.h;
        let wide = mix(step((y - start) / (self.card.y + self.card.h - start)), 1.0, self.open);
        let radius = crate::theme::corner::grown(CORNER).min((self.bottom - self.top) / 2.0).max(0.0);
        let near = (y - self.top).min(self.bottom - y).clamp(0.0, radius);
        let round = radius - (radius * radius - (radius - near) * (radius - near)).max(0.0).sqrt();
        (mix(self.neck.x, self.card.x, wide) + round, mix(self.neck.x + self.neck.w, self.card.x + self.card.w, wide) - round)
    }
}

/// The size of the card (1 at rest) and how much it is seen.
pub fn entrance(t: f32, reduced: bool) -> (f32, f32) {
    if reduced { return (1.0, ease_out(t / 0.12)); }
    let s = spring(IN, 0.2).step(SpringState { position: 0.86, velocity: 0.0 }, 1.0, t.max(0.0));
    (if t > 1.0 { 1.0 } else { s.position }, ease_out(t / 0.14))
}
/// From the size and light it had when it was told to go.
pub fn exit(t: f32, size: f32, seen: f32, reduced: bool) -> (f32, f32) {
    let e = ease_out(t / if reduced { 0.12 } else { OUT });
    (if reduced { size } else { mix(size, 0.95, e) }, mix(seen, 0.0, e))
}
/// The rows arrive one behind the other from the side of the button: how far each one is still and how much it is seen.
/// All of them are there before the card settles.
pub fn arrival(i: usize, count: usize, from_below: bool, t: f32, reduced: bool) -> (f32, f32) {
    if reduced { return (0.0, 1.0); }
    let order = if from_below { count - 1 - i } else { i };
    let k = ease_out((t - (order as f32 * 0.014).min(0.11)) / 0.18);
    ((1.0 - k) * if from_below { 9.0 } else { -9.0 }, k)
}

#[cfg(test)]
mod tests {
    use super::{arrival, beside, entrance, exit, place, room_beside, tall, Entry, Lamp, Plan, Rect};
    fn entries() -> Vec<Entry> {
        vec![Entry::header("Adjuntar"), Entry::row("Archivos…", |_, _| {}).note("PDF, Word").icon("paperclip"), Entry::line(), Entry::row("Ábaco", |_, _| {}).enabled(false), Entry::row("Skill", |_, _| {})]
    }
    #[test]
    fn the_words_at_the_right_take_nothing_from_the_title() {
        let wide = |said: &'static str| Plan::new(&[Entry::row("Modo", |_, _| {}).tail_as(said, |_, _| unreachable!())], |t, _| t.chars().count() as f32 * 8.0).wide;
        assert_eq!(wide("Claro"), 150.0);
        assert!(wide("Como el sistema") >= 24.0 + 4.0 * 8.0 + 22.0 + 15.0 * 8.0 + 16.0);
    }
    #[test]
    fn the_chosen_one_is_read_whole_beside_its_check() {
        let wide = |on: bool| Plan::new(&[Entry::row("Últimas 3 horas", |_, _| {}).on(on), Entry::row("Hoy", |_, _| {})], |t, _| t.chars().count() as f32 * 8.0).wide;
        // The margins of the row, the words and what the check takes.
        assert!(wide(true) >= 24.0 + 15.0 * 8.0 + 38.0);
        assert_eq!(wide(false), 180.0);
    }
    #[test]
    fn the_genie_leaves_its_button_and_ends_as_the_card() {
        let (card, neck) = (Rect { x: 100.0, y: 50.0, w: 300.0, h: 200.0 }, Rect { x: 340.0, y: 16.0, w: 50.0, h: 28.0 });
        let shut = Lamp::new(card, neck, 0.0);
        assert_eq!((shut.top, shut.bottom), (44.0, 44.0));
        let half = Lamp::new(card, neck, 0.5);
        let width = |y: f32| { let (a, b) = half.sides(y); b - a };
        assert!(width(half.top + 20.0) < width(half.bottom - 20.0));
        let done = Lamp::new(card, neck, 1.0);
        assert_eq!((done.top, done.bottom, done.sides(150.0)), (50.0, 250.0, (100.0, 400.0)));
    }
    #[test]
    fn a_list_beside_the_chat_never_takes_all_of_it_and_gives_up_what_matters_least() {
        let e = vec![Entry::header("un-proyecto-con-un-nombre-muy-largo").picture(|_, _| unreachable!()), Entry::row("Una conversación con un título que no cabe entero", |_, _| {}).tail(|_, _| unreachable!())];
        let plan = Plan::new(&e, |t, s| t.chars().count() as f32 * s / 2.0);
        let at = |w: f32| plan.clone().beside_chat(Rect { x: 13.0, y: 13.0, w, h: 500.0 });
        assert!(!at(1154.0).tight() && at(1154.0).wide <= 340.0);
        let small = at(294.0);
        assert!(small.wide < 294.0 * 0.73 && small.tight());
        assert!(small.column() < (small.wide - 50.0) * 0.56 && at(1154.0).column() >= small.column());
        assert_eq!(at(120.0).wide, 108.0);
    }
    #[test]
    fn rows_have_the_heights_of_the_swift_menu() {
        let e = entries();
        let plan = Plan::new(&e, |t, s| t.chars().count() as f32 * s / 2.0);
        assert_eq!(e.iter().map(tall).collect::<Vec<_>>(), [24.0, 42.0, 9.0, 28.0, 28.0]);
        assert_eq!(plan.tops, [5.0, 29.0, 71.0, 80.0, 108.0]);
        assert_eq!(plan.tall, 141.0);
        assert!(plan.pictures && plan.wide == 150.0);
    }
    #[test]
    fn roomy_rows_keep_the_whole_space_between_lights_clickable() {
        let entries = [Entry::row("Atlas", |_, _| {}).roomy(), Entry::row("Norte", |_, _| {}).roomy(), Entry::line()];
        let plan = Plan::new(&entries, |_, _| 0.0);
        assert_eq!(plan.tops, [5.0, 37.0, 69.0]);
        assert_eq!(plan.row(&entries, 36.5), Some(0));
        assert_eq!(plan.row(&entries, 37.0), Some(1));
        assert_eq!(plan.row(&entries, 69.0), None);
        assert_eq!(plan.show(&entries, 1, 0.0, 42.0), 32.0);
    }
    #[test]
    fn only_rows_that_can_be_chosen_take_the_light() {
        let e = entries();
        let plan = Plan::new(&e, |_, _| 0.0);
        assert_eq!((plan.row(&e, 10.0), plan.row(&e, 30.0), plan.row(&e, 90.0), plan.row(&e, 110.0)), (None, Some(1), None, Some(4)));
        assert_eq!((Plan::next(&e, None, 1), Plan::next(&e, Some(1), 1), Plan::next(&e, Some(4), 1), Plan::next(&e, None, -1)), (Some(1), Some(4), Some(1), Some(4)));
        assert_eq!((Plan::find(&e, "SKI"), Plan::find(&e, "arch"), Plan::find(&e, "aba"), Plan::find(&e, "")), (Some(4), Some(1), None, None));
    }
    #[test]
    fn a_list_taller_than_its_card_rolls_to_the_row() {
        let e: Vec<Entry> = (0..20).map(|i| Entry::row(format!("{i}"), |_, _| {})).collect();
        let plan = Plan::new(&e, |_, _| 0.0);
        assert_eq!(plan.most(200.0), 370.0);
        assert_eq!(plan.show(&e, 0, 100.0, 200.0), 0.0);
        assert_eq!(plan.show(&e, 19, 0.0, 200.0), 370.0);
        assert_eq!(plan.show(&e, 3, 0.0, 200.0), 0.0);
    }
    #[test]
    fn it_goes_above_when_it_fits_and_stays_inside() {
        let screen = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 700.0 };
        let (card, up) = place(200.0, 300.0, Rect { x: 900.0, y: 640.0, w: 28.0, h: 28.0 }, screen, false);
        assert!(up && card == Rect { x: 794.0, y: 334.0, w: 200.0, h: 300.0 });
        let (card, up) = place(200.0, 300.0, Rect { x: 10.0, y: 20.0, w: 28.0, h: 28.0 }, screen, false);
        assert!(!up && card.y == 54.0 && card.x == 10.0);
        // Under its button when asked to, unless only above there is room.
        assert!(!place(200.0, 300.0, Rect { x: 10.0, y: 100.0, w: 28.0, h: 28.0 }, screen, true).1);
        assert!(place(200.0, 300.0, Rect { x: 10.0, y: 600.0, w: 28.0, h: 28.0 }, screen, true).1);
        // With no room it is cut, never under 60.
        assert_eq!(place(200.0, 900.0, Rect { x: 0.0, y: 340.0, w: 28.0, h: 28.0 }, screen, false).0.h, 328.0);
    }
    #[test]
    fn a_long_note_does_not_leave_a_narrow_window() {
        let e = vec![Entry::row("Automático", |_, _| {}).note("Solo pregunta antes de borrar, enviar, pagar o subir código")];
        let screen = Rect { x: 4.0, y: 4.0, w: 300.0, h: 420.0 };
        let plan = Plan::new(&e, |t, s| t.chars().count() as f32 * s * 0.55).within(screen);
        let (card, _) = place(plan.wide, plan.tall, Rect { x: 50.0, y: 380.0, w: 28.0, h: 28.0 }, screen, false);
        assert!(plan.wide == 288.0 && card.x >= screen.x + 6.0 && card.x + card.w <= screen.x + screen.w - 6.0);
    }

    #[test]
    fn an_activity_menu_fits_between_the_rail_and_the_environment() {
        let chat = Rect { x: 244.0, y: 0.0, w: 392.0, h: 340.0 };
        let button = Rect { x: 604.0, y: 5.0, w: 28.0, h: 28.0 };
        let plan = Plan::new(&entries(), |text, size| text.len() as f32 * size).beside_chat(chat);
        let (card, up) = place(plan.wide, 600.0, button, chat, true);
        assert!(!up);
        assert!(chat.has(card.x, card.y) && chat.has(card.x + card.w, card.y + card.h));
        let lamp = Lamp::new(card, button, 0.45);
        let (left, right) = lamp.sides((lamp.top + lamp.bottom) / 2.0);
        assert!(chat.has(left, lamp.top) && chat.has(right, lamp.bottom));
    }
    #[test]
    fn a_submenu_takes_the_side_with_room() {
        let screen = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 700.0 };
        let parent = Rect { x: 100.0, y: 300.0, w: 200.0, h: 300.0 };
        let (card, right) = beside(180.0, 200.0, 400.0, parent, screen);
        assert!(right && card.x == 302.0 && card.y == 395.0);
        let (card, right) = beside(180.0, 200.0, 650.0, Rect { x: 790.0, ..parent }, screen);
        assert!(!right && card.x == 608.0 && card.y == 494.0);
        // In a narrow window there is none at either side, and it takes the place of the menu.
        assert!(room_beside(340.0, parent, screen) && !room_beside(340.0, parent, Rect { w: 600.0, ..screen }));
    }
    #[test]
    fn a_panel_needs_room_for_the_gap_and_the_window_edge() {
        let parent = Rect { x: 10.0, y: 30.0, w: 200.0, h: 180.0 };
        let screen = Rect { x: 0.0, y: 0.0, w: 542.0, h: 400.0 };
        assert!(room_beside(320.0, parent, screen));
        assert!(!room_beside(320.0, parent, Rect { w: 541.0, ..screen }));
        let (card, right) = super::panel_beside(320.0, 240.0, 60.0, parent, screen);
        assert!(right && card.x == parent.x + parent.w + super::GAP && card.x + card.w == screen.w - super::EDGE);
    }
    #[test]
    fn it_grows_out_and_shrinks_back() {
        let (size, seen) = entrance(0.0, false);
        assert!((size - 0.86).abs() < 1e-3 && seen == 0.0);
        let (size, seen) = entrance(0.14, false);
        assert!(size > 0.95 && seen == 1.0);
        assert_eq!(entrance(2.0, false), (1.0, 1.0));
        assert_eq!(exit(0.2, 1.0, 1.0, false), (0.95, 0.0));
        assert_eq!(entrance(0.12, true), (1.0, 1.0));
    }
    #[test]
    fn rows_come_from_the_side_of_the_button() {
        // Opening upwards, the last row is the first to arrive.
        assert!(arrival(4, 5, true, 0.05, false).1 > arrival(0, 5, true, 0.05, false).1);
        assert!(arrival(0, 5, true, 0.0, false) == (9.0, 0.0) && arrival(0, 5, false, 0.0, false) == (-9.0, 0.0));
        assert_eq!(arrival(3, 5, true, 0.3, false), (0.0, 1.0));
    }
}
