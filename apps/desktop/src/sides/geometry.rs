//! The sizes of the two sides of the window and how they move. All from `Sources/Room/Room.swift` and `Glide.swift`.

pub const BAR: f32 = 244.0;
/// How far past the padding of the bar its buttons at the right go: a glyph has more air in its round button than the traffic
/// lights and the emblem have at the left.
pub const OUT: f32 = 3.0;
/// The one grid of the bar: where what is in a row starts and ends, the column of the icons and the air after it, and how tall
/// is a row of one line, one of two and the name of a part.
pub const EDGE: f32 = 8.0;
pub const ICON: f32 = 18.0;
pub const ROW: f32 = 30.0;
pub const PAIR: f32 = 46.0;
pub const PART: f32 = 26.0;
/// The air over each section.
pub const APART: f32 = 12.0;
/// The chat never gets narrower than this, and neither does the panel.
pub const LEAST: f32 = 380.0;
pub const NARROW: f32 = 240.0;
/// The room the button of the panel takes.
pub const CORNER: f32 = 40.0;
/// Outer frame inset around the embedded rounded workspace card (Capy-style "envoltura").
pub const SHELL_INSET: f32 = 8.0;
/// Corner radius of the embedded rounded workspace container.
pub const SHELL_RADIUS: f32 = 12.0;
/// The tab of the frame that holds the buttons of the window while the bar is away: where its own buttons start and where it ends,
/// from the left of the window.
pub const NAV: f32 = 74.0;
/// The classic one has a single button there, and no frame: the page takes the whole window.
pub fn tab() -> f32 { NAV + if crate::interface::new() { 3.0 } else { 1.0 } * 30.0 + 6.0 }
pub fn inset() -> f32 { if crate::interface::new() { SHELL_INSET } else { 0.0 } }
/// Where the line of the buttons of the window starts: its middle is the one of the headers of the page.
pub fn line_top() -> f32 { TOP + inset() }
/// The list of threads beside one of them, at least and at most, and with how much room it leaves the panel open too.
pub const LIST: f32 = 320.0;
pub const LIST_MOST: f32 = 520.0;
pub const TRIO: f32 = LIST + LEAST + 420.0;
/// The header of every page of the big window: this tall, with what is in it in the middle of it. `TOP` is where a line of 34 starts.
pub const HEAD: f32 = 44.0;
pub const LINE: f32 = 34.0;
pub const TOP: f32 = (HEAD - LINE) / 2.0;
/// Where a line of round buttons starts, 30 tall.
pub const ROUND: f32 = (HEAD - 30.0) / 2.0;
/// The column of the surroundings, and what its button takes beside the one of the panel.
pub const PLACE: f32 = 288.0;
pub const SECOND: f32 = 32.0;
/// Where the line of buttons starts, so its middle is that of the header of the chat.
pub const TRIP: f32 = 0.2;

/// Leaves slowly, hurries and settles without going past the end.
pub fn glide(t: f32) -> f32 {
    if t >= 1.0 { return 1.0; }
    if t <= 0.0 { return 0.0; }
    (1.0 - (-9.0 * t).exp() * (1.0 + 9.0 * t)) / (1.0 - (-9.0f32).exp() * 10.0)
}
/// Whether the bar fits at the left of the chat and the panel in a window this wide.
pub fn roomy(window: f32, panel: bool) -> bool { window - BAR >= if panel { LEAST + NARROW } else { LEAST } }
/// Whether the surroundings fit beside the chat: with less than this they wait, still on.
pub fn place_fits(window: f32) -> bool { window >= LEAST + PLACE }
/// What the bar takes of the window when it is all the way in.
pub fn bar_takes(window: f32, panel: bool) -> f32 { if roomy(window, panel) { BAR } else { 0.0 } }
/// The width of the panel: what the user wants, while the chat keeps its least inside the embedded workspace card.
pub fn side_width(wanted: f32, window: f32, rail: bool) -> f32 {
    let bar = if rail { bar_takes(window, true) } else { 0.0 };
    let taken = if bar > 0.0 { bar + inset() } else { inset() * 2.0 };
    let room = window - taken;
    wanted.min((room - LEAST).max(NARROW)).round()
}
/// The list of threads beside one of them in a page this wide: nothing where both do not fit.
pub fn list_width(page: f32, panel: bool) -> f32 {
    if page < if panel { TRIO } else { LIST + LEAST } { return 0.0; }
    if panel { LIST } else { (page * 0.46).clamp(LIST, LIST_MOST).min(page - LEAST).round() }
}
/// The line between the chat and the panel, dragged until the panel takes `side`.
pub fn pull(side: f32, window: f32, rail: bool) -> f32 {
    let bar = if rail { bar_takes(window, true) } else { 0.0 };
    let taken = if bar > 0.0 { bar + inset() } else { inset() * 2.0 };
    let room = window - taken;
    side.min((room - LEAST).max(NARROW)).max(NARROW).round()
}
/// The rows of the done ones: three of them, or less in a low window.
#[cfg_attr(not(test), allow(dead_code))]
pub fn done_room(height: f32) -> f32 { (height * 0.5 - 58.0).min(148.0).max(72.0) }
