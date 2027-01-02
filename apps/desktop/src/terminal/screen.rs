//! The cells of the terminal in front, drawn, and what reaches them: the pointer, the wheel, the keys and the input method
//! (`TerminalView.swift`).
use super::{Copy, Paste, SelectAll, session::{Place, Session}};
use crate::{look::Look, room::Room, typing::menu};
use bruh_core::term::Cell;
use gpui::{prelude::*, *};
use std::ops::Range;

/// The margins round the cells.
const SIDE: f32 = 14.0;
const TOP: f32 = 6.0;
const SIZE: f32 = 12.0;

const LIGHT: [u32; 16] = [0x24292F, 0xC4262E, 0x1A7F37, 0x8A6100, 0x0A5FD0, 0x8A3FC0, 0x0F7B85, 0x6E7781, 0x57606A, 0xA40E26, 0x2DA44E, 0x7A5200, 0x218BFF, 0xA475F9, 0x3192AA, 0x8C959F];
const DARK: [u32; 16] = [0x484F58, 0xFF7B72, 0x56D364, 0xE3B341, 0x79B8FF, 0xD2A8FF, 0x56D4DD, 0xC9D1D9, 0x6E7681, 0xFFA198, 0x7EE787, 0xF2CC60, 0xA5D0FF, 0xE2C5FF, 0x9BE9F0, 0xFFFFFF];
/// The colour of the palette, or of its own. `None` is the one of the theme.
fn colour(n: i32, night: bool) -> Option<u32> {
    Some(match n {
        ..0 => return None,
        0..16 => (if night { &DARK } else { &LIGHT })[n as usize],
        16..232 => { let (i, step) = (n as u32 - 16, |v: u32| if v == 0 { 0 } else { 55 + 40 * v }); step(i / 36) << 16 | step(i / 6 % 6) << 8 | step(i % 6) }
        232..256 => { let g = 8 + 10 * (n as u32 - 232); g << 16 | g << 8 | g }
        _ => n as u32 & 0xFFFFFF,
    })
}

/// The font of the cells and how big each one is. Looked for once.
#[derive(Clone)]
pub struct Metrics { pub font: Font, pub width: f32, pub height: f32 }
impl Metrics {
    pub fn of(window: &Window) -> Metrics {
        let text = window.text_system();
        // The symbols of some prompts only exist in these fonts.
        let own = text.all_font_names().into_iter().find(|f| f.contains("Nerd Font Mono") || f == "MesloLGS NF");
        let family: SharedString = own.map(Into::into).unwrap_or_else(|| if cfg!(target_os = "macos") { ".AppleSystemUIFontMonospaced".into() }
            else if text.all_font_names().iter().any(|f| f == "Cascadia Mono") { "Cascadia Mono".into() } else { "Consolas".into() });
        let mut font = font(family);
        font.features = FontFeatures::disable_ligatures();
        let id = text.resolve_font(&font);
        let width = f32::from(text.shape_line("M".into(), px(SIZE), &[run(1, &font, black(), false)], None).width);
        let height = (f32::from(text.ascent(id, px(SIZE))).abs() + f32::from(text.descent(id, px(SIZE))).abs()).ceil() + 2.0;
        Metrics { font, width, height }
    }
}
fn run(len: usize, font: &Font, color: Hsla, under: bool) -> TextRun {
    TextRun { len, font: font.clone(), color, background_color: None, underline: under.then(|| UnderlineStyle { thickness: px(1.0), color: Some(color), wavy: false }), strikethrough: None }
}

/// The colour of the system, for the cursor and for what is selected. It is asked in each drawing, and the system only every few seconds.
pub(crate) fn accents(night: bool) -> (Hsla, Hsla) {
    type Kept = Option<(std::time::Instant, (Hsla, Hsla))>;
    thread_local!(static LAST: std::cell::Cell<[Kept; 2]> = const { std::cell::Cell::new([None; 2]) });
    let mut last = LAST.get();
    if let Some((when, both)) = last[night as usize] && when.elapsed() < std::time::Duration::from_secs(3) { return both; }
    let both = asked(night);
    last[night as usize] = Some((std::time::Instant::now(), both));
    LAST.set(last);
    both
}
fn asked(night: bool) -> (Hsla, Hsla) {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSColor, NSColorSpace};
        let found = std::cell::Cell::new(None);
        let ask = block2::RcBlock::new(|| {
            let read = |c: &NSColor| c.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()).map(|c| {
                let part = |v: f64| (v * 255.0).round() as u32;
                Hsla::from(rgb(part(c.redComponent()) << 16 | part(c.greenComponent()) << 8 | part(c.blueComponent())))
            });
            found.set(read(&NSColor::controlAccentColor()).zip(read(&NSColor::selectedTextBackgroundColor())));
        });
        let name = unsafe { if night { NSAppearanceNameDarkAqua } else { NSAppearanceNameAqua } };
        if let Some(appearance) = NSAppearance::appearanceNamed(name) { appearance.performAsCurrentDrawingAppearance(&ask); }
        if let Some(both) = found.get() { return both; }
    }
    (rgb(0x007aff).into(), rgb(if night { 0x3f638b } else { 0xb3d7ff }).into())
}

struct Stretch { column: usize, row: usize, cells: usize, text: String, font: Font, ink: Hsla, under: bool, force: bool }
/// What is drawn of a terminal at one moment, taken while the window is at hand.
struct Picture {
    back: Vec<(usize, usize, usize, Hsla)>,
    chosen: Vec<(usize, usize, usize)>,
    selection: Hsla,
    words: Vec<Stretch>,
    cursor: Option<(usize, usize, Hsla, bool)>,
    marked: Option<(usize, usize, String, Hsla)>,
}
fn picture(one: &Session, metrics: &Metrics, marked: &str, focused: bool, night: bool, accent: (Hsla, Hsla)) -> Picture {
    let grid = &one.grid;
    let first = grid.past() - one.back.min(grid.past());
    let plain: Hsla = if night { white().opacity(0.85) } else { black().opacity(0.85) };
    let bold = Font { weight: FontWeight::BOLD, ..metrics.font.clone() };
    let mut all = Picture { back: vec![], chosen: vec![], selection: accent.1.opacity(0.6), words: vec![], cursor: None, marked: None };
    let chosen = one.picked();
    for row in 0..grid.rows {
        let number = first + row;
        let cells: &[Cell] = grid.line(number);
        if let Some((from, to)) = chosen.filter(|(from, to)| number >= from.0 && number <= to.0) {
            let (a, b) = (if number == from.0 { from.1 } else { 0 }, if number == to.0 { to.1 } else { grid.columns });
            if b > a { all.chosen.push((a, row, b - a)); }
        }
        let mut i = 0;
        while i < cells.len() {
            let (cell, style) = (&cells[i], cells[i].style);
            let mut j = i + 1;
            // Letters of the same style go together. Anything else is placed on its own cell, so nothing drifts.
            let ascii = cell.ascii().is_some() || cell.tail;
            if ascii { while j < cells.len() && cells[j].style == style && cells[j].ascii().is_some() { j += 1; } }
            else if j < cells.len() && cells[j].tail { j += 1; }
            let shade = |c: u32| -> Hsla { rgb(c).into() };
            let ink_of = if style.bold && (0..8).contains(&style.ink) { style.ink + 8 } else { style.ink };
            let mut ink = colour(ink_of, night).map(shade).unwrap_or(plain);
            let mut under = colour(style.back, night).map(shade);
            if style.inverse { (ink, under) = (under.unwrap_or(if night { black() } else { white() }), Some(ink)); }
            if style.dim { ink = ink.opacity(0.6); }
            if let Some(under) = under { all.back.push((i, row, j - i, under)); }
            let text = grid.words(cells[i..j].iter());
            if text.chars().any(|c| c != ' ') || style.underline {
                let mut font = if style.bold { bold.clone() } else { metrics.font.clone() };
                if style.italic { font.style = FontStyle::Italic; }
                all.words.push(Stretch { column: i, row, cells: j - i, text, font, ink, under: style.underline, force: ascii });
            }
            i = j;
        }
    }
    if one.back == 0 && (grid.shows_cursor || !marked.is_empty()) {
        // An accent waiting for its letter.
        if !marked.is_empty() { all.marked = Some((grid.x, grid.y, marked.to_owned(), plain)); }
        all.cursor = Some((grid.x, grid.y, accent.0.opacity(if focused { 0.55 } else { 0.4 }), focused));
    }
    all
}
fn draw(picture: Picture, metrics: &Metrics, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let (wide, high) = (metrics.width, metrics.height);
    let at = |column: usize, row: usize| bounds.origin + point(px(SIDE + column as f32 * wide), px(TOP + row as f32 * high));
    for (column, row, cells) in picture.chosen { window.paint_quad(fill(Bounds::new(at(column, row), size(px(cells as f32 * wide), px(high))), picture.selection)); }
    for (column, row, cells, color) in picture.back { window.paint_quad(fill(Bounds::new(at(column, row), size(px(cells as f32 * wide), px(high))), color)); }
    for s in picture.words {
        let runs = [run(s.text.len(), &s.font, s.ink, s.under)];
        // A wide letter may come from another font: it is left where its cell is, at its own width.
        let line = window.text_system().shape_line(s.text.into(), px(SIZE), &runs, s.force.then(|| px(wide)));
        let _ = s.cells;
        let _ = line.paint(at(s.column, s.row), px(high), TextAlign::Left, None, window, cx);
    }
    if let Some((column, row, text, ink)) = picture.marked {
        let runs = [run(text.len(), &metrics.font, ink, true)];
        let _ = window.text_system().shape_line(text.into(), px(SIZE), &runs, None).paint(at(column, row), px(high), TextAlign::Left, None, window, cx);
    }
    if let Some((column, row, color, focused)) = picture.cursor {
        let block = Bounds::new(at(column, row), size(px(wide), px(high)));
        window.paint_quad(if focused { fill(block, color) } else { outline(block, color, BorderStyle::default()) });
    }
}

/// The text input of the system: dead keys and input methods write through here.
pub struct Keys { pub room: WeakEntity<Room>, pub marked: String }
impl EntityInputHandler for Keys {
    fn text_for_range(&mut self, _: Range<usize>, _: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> { None }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let at = self.marked.encode_utf16().count();
        Some(UTF16Selection { range: at..at, reversed: false })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> { (!self.marked.is_empty()).then(|| 0..self.marked.encode_utf16().count()) }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) { self.marked.clear(); self.redraw(cx); }
    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, text: &str, _: &mut Window, cx: &mut Context<Self>) {
        self.marked.clear();
        let text = text.to_owned();
        let _ = self.room.update(cx, |room, cx| { super::write(room, &text, cx); cx.notify(); });
    }
    fn replace_and_mark_text_in_range(&mut self, _: Option<Range<usize>>, text: &str, _: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = text.to_owned();
        self.redraw(cx);
    }
    fn bounds_for_range(&mut self, _: Range<usize>, _: Bounds<Pixels>, _: &mut Window, cx: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let room = self.room.upgrade()?;
        let state = &room.read(cx).parts.terminal;
        let (metrics, grid) = (state.metrics.as_ref()?, &state.tabs.now().grid);
        let at = state.bounds.origin + point(px(SIDE + grid.x as f32 * metrics.width), px(TOP + grid.y as f32 * metrics.height));
        Some(Bounds::new(at, size(px(metrics.width), px(metrics.height))))
    }
    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> { None }
}
impl Keys {
    fn redraw(&self, cx: &mut Context<Self>) { let _ = self.room.update(cx, |_, cx| cx.notify()); }
}

/// What a key sends, for those that are not letters. The ones with ⌘ are of the app.
pub fn sequence(key: &str, m: Modifiers, app: bool) -> Option<String> {
    if m.platform { return None; }
    let many = 1 + m.shift as u8 + 2 * m.alt as u8 + 4 * m.control as u8;
    let arrow = |c: char| if many > 1 { format!("\x1b[1;{many}{c}") } else if app { format!("\x1bO{c}") } else { format!("\x1b[{c}") };
    let only_alt = m.alt && !m.shift && !m.control;
    Some(match key {
        "up" => arrow('A'),
        "down" => arrow('B'),
        // Option and an arrow jump over a word, as in any other field.
        "right" => if only_alt { "\x1bf".into() } else { arrow('C') },
        "left" => if only_alt { "\x1bb".into() } else { arrow('D') },
        "home" => arrow('H'),
        "end" => arrow('F'),
        "pageup" => "\x1b[5~".into(),
        "pagedown" => "\x1b[6~".into(),
        "delete" => "\x1b[3~".into(),
        "backspace" => if only_alt { "\x1b\x7f".into() } else { "\x7f".into() },
        "enter" => if !m.alt && !m.control { "\r".into() } else { "\x1b\r".into() },
        "tab" => if m.shift && !m.alt && !m.control { "\x1b[Z".into() } else { "\t".into() },
        "escape" => "\x1b".into(),
        // AltGr writes letters on Windows: it is not Control.
        _ if m.control && !(m.alt && cfg!(windows)) => {
            let c = if key == "space" { ' ' } else { let mut all = key.chars(); let c = all.next()?; if all.next().is_some() { return None; } c };
            char::from(match c { 'a'..='z' => c as u8 - b'a' + 1, ' ' | '@' | '2' => 0, '[' => 27, '\\' => 28, ']' => 29, '^' | '6' => 30, '_' | '-' | '/' => 31, _ => return None }).to_string()
        }
        _ => return None,
    })
}

/// The cell under a point, counting the lines above.
fn place(state: &super::State, at: Point<Pixels>) -> Option<Place> {
    let (metrics, one) = (state.metrics.as_ref()?, state.tabs.now());
    let row = (f32::from(at.y - state.bounds.origin.y) - TOP) / metrics.height;
    let column = ((f32::from(at.x - state.bounds.origin.x) - SIDE) / metrics.width).round();
    Some((one.grid.past() - one.back.min(one.grid.past()) + (row.max(0.0) as usize).min(one.grid.rows - 1), (column.max(0.0) as usize).min(one.grid.columns)))
}
fn menu_at(room: &mut Room, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Room>) {
    let picked = room.parts.terminal.tabs.now().picked().is_some();
    let me = cx.weak_entity();
    let row = |title: &'static str, run: fn(&mut Room, &mut Context<Room>)| { let me = me.clone(); menu::Entry::row(title, move |_, cx| { let _ = me.update(cx, |room, cx| { run(room, cx); cx.notify(); }); }) };
    let all = vec![row(t!("Copiar"), super::copy).enabled(picked), row(t!("Pegar"), super::paste), row(t!("Seleccionar todo"), |room, _| room.parts.terminal.tabs.now_mut().pick_all())];
    menu::open(all, Bounds::new(at, size(px(0.0), px(0.0))), true, window, cx);
}

/// The page of the terminal in front.
/// Lightweight preview of a specific terminal session for an unfocused sibling split pane (avoids duplicate FocusHandle/id).
pub(super) fn preview(room: &mut Room, id: Option<u64>, pane_idx: usize, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let night = l.paper.l < 0.5;
    let state = &mut room.parts.terminal;
    let metrics = state.metrics.get_or_insert_with(|| Metrics::of(window)).clone();
    if state.accent.is_none_or(|a| a.0 != night) { state.accent = Some((night, accents(night))); }
    let session = id
        .and_then(|sid| state.tabs.all.iter().find(|t| t.id == sid))
        .unwrap_or_else(|| state.tabs.now());
    let pic = picture(session, &metrics, "", false, night, state.accent.map(|a| a.1).unwrap_or_default());
    let cells = canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| draw(pic, &metrics, bounds, window, cx),
    )
    .absolute()
    .inset_0();
    div()
        .id(SharedString::from(format!("terminal-preview-{pane_idx}")))
        .relative()
        .flex_1()
        .min_h_0()
        .child(cells)
        .into_any_element()
}

pub fn view(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let night = l.paper.l < 0.5;
    let state = &mut room.parts.terminal;
    let Some(focus) = state.focus.clone() else { return div().into_any_element() };
    let Some(keys) = state.keys.clone() else { return div().into_any_element() };
    // Opening it gives it the keyboard.
    if std::mem::take(&mut state.wanted) { focus.focus(window, cx); }
    let metrics = state.metrics.get_or_insert_with(|| Metrics::of(window)).clone();
    if state.accent.is_none_or(|a| a.0 != night) { state.accent = Some((night, accents(night))); }
    let focused = focus.is_focused(window) && window.is_window_active();
    let picture = picture(state.tabs.now(), &metrics, &keys.read(cx).marked, focused, night, state.accent.map(|a| a.1).unwrap_or_default());
    let me = cx.entity().downgrade();
    let (seen, size_of, dragging) = (metrics.clone(), me.clone(), state.dragging);
    let input = focus.clone();
    let cells = canvas(
        move |bounds, window, cx| {
            // The grid takes the size of its place, after this frame is drawn.
            let (columns, rows) = (((f32::from(bounds.size.width) - SIDE * 2.0) / seen.width) as usize, ((f32::from(bounds.size.height) - TOP * 2.0) / seen.height) as usize);
            if let Some(room) = size_of.upgrade() {
                let state = &room.read(cx).parts.terminal;
                let grid = &state.tabs.now().grid;
                let fits = f32::from(bounds.size.width) > 80.0 && f32::from(bounds.size.height) > 40.0 && (columns.max(2), rows.max(1)) != (grid.columns, grid.rows);
                if fits || state.bounds != bounds {
                    let weak = size_of.clone();
                    cx.defer(move |cx| { let _ = weak.update(cx, |room, cx| { room.parts.terminal.bounds = bounds; if fits { room.parts.terminal.tabs.now_mut().resize(columns, rows); cx.notify(); } }); });
                }
            }
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        },
        move |bounds, hitbox, window, cx| {
            window.set_cursor_style(CursorStyle::IBeam, &hitbox);
            window.handle_input(&input, ElementInputHandler::new(bounds, keys.clone()), cx);
            draw(picture, &metrics, bounds, window, cx);
            if dragging {
                // Held, the pointer goes on selecting out of the cells too.
                let held = me.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| if phase == DispatchPhase::Bubble {
                    let _ = held.update(cx, |room, cx| {
                        if e.pressed_button != Some(MouseButton::Left) { room.parts.terminal.dragging = false; return cx.notify(); }
                        if let Some(to) = place(&room.parts.terminal, e.position) { room.parts.terminal.tabs.now_mut().drag(to); cx.notify(); }
                    });
                });
                let done = me.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| if phase == DispatchPhase::Bubble { let _ = done.update(cx, |room, cx| { room.parts.terminal.dragging = false; cx.notify(); }); });
            }
        }).absolute().inset_0();
    div().id("terminal-page").key_context("Terminal").track_focus(&focus).relative().flex_1().min_h_0()
        .on_key_down(cx.listener(|room, e: &KeyDownEvent, _, cx| {
            let (key, m) = (e.keystroke.key.as_str(), e.keystroke.modifiers);
            let state = &room.parts.terminal;
            // With an accent waiting, the next key belongs to it.
            if state.keys.as_ref().is_some_and(|k| !k.read(cx).marked.is_empty()) { return; }
            // Outside the Mac, Control and C copies what is selected, and interrupts when nothing is.
            if cfg!(not(target_os = "macos")) && m.control && !m.alt && key == "c" && state.tabs.now().picked().is_some() {
                super::copy(room, cx);
                room.parts.terminal.tabs.now_mut().pick = None;
            } else if let Some(text) = sequence(key, m, state.tabs.now().grid.app_keys) {
                super::write(room, &text, cx);
            } else { return }
            cx.stop_propagation();
            cx.notify();
        }))
        .on_action(cx.listener(|room, _: &Copy, _, cx| super::copy(room, cx)))
        .on_action(cx.listener(|room, _: &Paste, _, cx| { super::paste(room, cx); cx.notify(); }))
        .on_action(cx.listener(|room, _: &SelectAll, _, cx| { room.parts.terminal.tabs.now_mut().pick_all(); cx.notify(); }))
        .on_mouse_down(MouseButton::Left, cx.listener(|room, e: &MouseDownEvent, window, cx| {
            if let Some(focus) = &room.parts.terminal.focus { focus.focus(window, cx); }
            if let Some(at) = place(&room.parts.terminal, e.position) {
                room.parts.terminal.tabs.now_mut().click(at, e.click_count);
                room.parts.terminal.dragging = e.click_count == 1;
            }
            cx.stop_propagation();
            cx.notify();
        }))
        .on_mouse_down(MouseButton::Right, cx.listener(|room, e: &MouseDownEvent, window, cx| { menu_at(room, e.position, window, cx); cx.stop_propagation(); }))
        .on_scroll(cx.listener(|room, e: &ScrollEvent, _, cx| {
            let state = &mut room.parts.terminal;
            let Some(height) = state.metrics.as_ref().map(|m| m.height) else { return };
            let lines = match e.delta { ScrollDelta::Pixels(p) => f32::from(p.y) / height, ScrollDelta::Lines(p) => p.y * 3.0 };
            state.tabs.now_mut().roll(lines);
            cx.stop_propagation();
            cx.notify();
        }))
        .child(cells)
        .child(div().absolute().top_0().left_0().right_0().h(px(1.0)).bg(l.line.opacity(0.6)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{colour, sequence};
    use gpui::Modifiers;

    #[test]
    fn keys_send_what_a_terminal_expects() {
        let none = Modifiers::default();
        let (shift, alt, control) = (Modifiers { shift: true, ..none }, Modifiers { alt: true, ..none }, Modifiers { control: true, ..none });
        let sent = |key, m, app| sequence(key, m, app).unwrap_or_default();
        assert_eq!([sent("up", none, false), sent("up", none, true), sent("up", control, true)], ["\x1b[A", "\x1bOA", "\x1b[1;5A"]);
        assert_eq!([sent("left", alt, false), sent("right", alt, false), sent("left", shift, false)], ["\x1bb", "\x1bf", "\x1b[1;2D"]);
        assert_eq!([sent("enter", none, false), sent("enter", shift, false), sent("enter", alt, false), sent("tab", shift, false)], ["\r", "\r", "\x1b\r", "\x1b[Z"]);
        assert_eq!([sent("backspace", none, false), sent("backspace", alt, false), sent("c", control, false), sent("space", control, false)], ["\x7f", "\x1b\x7f", "\x03", "\0"]);
        assert!(sequence("a", none, false).is_none() && sequence("c", Modifiers { platform: true, ..none }, false).is_none());
    }
    #[test]
    fn the_palette_and_the_cube() {
        assert_eq!([colour(-1, true), colour(1, true), colour(16, true), colour(231, false), colour(244, true), colour(0x1010203, false)], [None, Some(0xFF7B72), Some(0), Some(0xffffff), Some(0x808080), Some(0x010203)]);
    }
}
