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
/// The room the three buttons of the window take, and the one of the button of the panel.
pub const LIGHTS: f32 = 78.0;
pub const CORNER: f32 = 40.0;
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
/// The width of the panel: what the user wants, while the chat keeps its least.
pub fn side_width(wanted: f32, window: f32, rail: bool) -> f32 {
    let room = window - if rail { bar_takes(window, true) } else { 0.0 };
    wanted.min((room - LEAST).max(NARROW)).round()
}
/// The line between the chat and the panel, dragged until the panel takes `side`.
pub fn pull(side: f32, window: f32, rail: bool) -> f32 {
    let room = window - if rail { bar_takes(window, true) } else { 0.0 };
    side.min((room - LEAST).max(NARROW)).max(NARROW).round()
}
/// The rows of the done ones: three of them, or less in a low window.
#[cfg_attr(not(test), allow(dead_code))]
pub fn done_room(height: f32) -> f32 { (height * 0.5 - 58.0).min(148.0).max(72.0) }
