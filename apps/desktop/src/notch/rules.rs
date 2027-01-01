//! The notch's rules as plain data: where it sits on a screen, how big each shape is, how it moves between them and when it goes.
//! Adapted from `monocode-core/src/notch.rs` and `notch/mod.rs` of monoBOT (MIT).

/// How far below the edge the pill of a screen without a camera hangs.
pub const ISLAND_GAP: f32 = 6.0;
pub const ISLAND_REST: (f32, f32) = (132.0, 30.0);
pub const BAR_HEIGHT: f32 = 30.0;
/// Both wings are this wide, whatever they say: he on the left, the song on the right.
pub const WING: f32 = 150.0;
/// What the pill leaves between its two halves, where a camera would be.
pub const SEAM: f32 = 14.0;
/// From the end of a wing to what it holds there, and the side of that: his head on the left, the wave on the right.
pub const INSET: f32 = 13.0;
pub const GLYPH: f32 = 23.0;
/// The open player. Its two ends are of one size too: he and the cover.
pub const PANEL_WIDTH: f32 = 392.0;
pub const PANEL_PAD: f32 = 18.0;
pub const PANEL_TOP: f32 = 8.0;
pub const END: f32 = 58.0;
pub const TRACK_GAP: f32 = 12.0;
pub const TRACK_HEIGHT: f32 = 14.0;
pub const KEYS_GAP: f32 = 8.0;
pub const KEY_SIZE: f32 = 34.0;
pub const PANEL_BODY: f32 = PANEL_TOP + END + TRACK_GAP + TRACK_HEIGHT + KEYS_GAP + KEY_SIZE + 14.0;
/// The most a permission may take under the camera, and what one is taken to need until it is drawn.
pub const ASK_TALLEST: f32 = 300.0;
pub const ASK_USUAL: f32 = 120.0;
/// The files it keeps: a line that says how many, and the row of them.
pub const TRAY_HEAD: f32 = 24.0;
pub const TRAY_GAP: f32 = 9.0;
pub const TRAY_ROW: f32 = 84.0;
pub const TRAY_BODY: f32 = PANEL_TOP + TRAY_HEAD + TRAY_GAP + TRAY_ROW + 16.0;
/// Who works: the two short wings with the marks and what they are at, and the open list, a head and a row for each.
pub const BUSY_WING: f32 = 100.0;
pub const WORK_HEAD: f32 = 24.0;
pub const WORK_GAP: f32 = 6.0;
pub const WORK_ROW: f32 = 27.0;
pub const WORK_MORE: f32 = 22.0;
pub const WORK_FOOT: f32 = 12.0;
/// More rows would be a page. The rest are counted under them.
pub const WORK_MOST: usize = 5;
/// The card of what ended: its words, a button and the foot.
pub const WORK_CARD: f32 = 49.0 + 34.0 + 16.0;
/// How far the island comes down before what is in it counts as open: less than the shortest list, or it would never be.
pub const WORK_DROP: f32 = 56.0;
/// A line of what the answer says, over the button of the card, and the room around them.
pub const WORK_GIST: f32 = 16.0;
pub fn work_gist(lines: usize) -> f32 { if lines == 0 { 0.0 } else { lines as f32 * WORK_GIST + 5.0 } }
pub fn work_list(jobs: usize) -> f32 { WORK_HEAD + WORK_GAP + jobs.min(WORK_MOST) as f32 * WORK_ROW + if jobs > WORK_MOST { WORK_MORE } else { 0.0 } + WORK_FOOT }
/// What sticks out on each side of the camera while files wait and nothing plays.
pub const EAR: f32 = 42.0;
/// How close to it files dragged over the screen open it: to its sides and under its closed edge.
pub const LURE: (f32, f32) = (30.0, 44.0);
/// The most its flare takes on each side, where it meets the top edge.
pub const SHOULDER: f32 = 19.0;
/// Room around the island while it moves, for the spring's overshoot.
pub const MARGIN: f32 = 14.0;
/// Long enough that a pointer on its way to the menu bar does not open it.
pub const OPEN_DELAY_MS: u64 = 140;
pub const CLOSE_DELAY_MS: u64 = 280;
/// Paused it waits this long, and goes.
pub const LINGER: f32 = 20.0;

/// A screen as the notch needs it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Screen {
    pub width: f32,
    /// The safe area's top inset: the camera housing's height, or 0.
    pub safe_top: f32,
    /// The menu bar's room left and right of the camera; 0 where there is none.
    pub left_area: f32,
    pub right_area: f32,
    pub menu_bar: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera { pub center: f32, pub width: f32, pub height: f32 }
/// The housing between the two auxiliary areas. A screen without a safe inset, or with areas that leave no plausible housing, has none.
pub fn camera(screen: &Screen) -> Option<Camera> {
    if screen.safe_top <= 0.0 || screen.left_area <= 0.0 || screen.right_area <= 0.0 { return None; }
    let width = screen.width - screen.left_area - screen.right_area;
    if width <= 0.0 || width > screen.width / 2.0 { return None; }
    let height = if screen.menu_bar > 0.0 { screen.safe_top.min(screen.menu_bar) } else { screen.safe_top };
    Some(Camera { center: screen.left_area + width / 2.0, width, height })
}

/// A rectangle on the screen, from its top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame { pub x: f32, pub y: f32, pub width: f32, pub height: f32 }
impl Frame {
    pub fn union(a: Frame, b: Frame, margin: f32) -> Frame {
        let (x, y) = (a.x.min(b.x) - margin, a.y.min(b.y));
        Frame { x, y, width: (a.x + a.width).max(b.x + b.width) + margin - x, height: (a.y + a.height).max(b.y + b.height) + margin - y }
    }
    /// With the shoulders that reach past the island's width.
    pub fn outer(self, island: bool) -> Frame { if island { self } else { Frame { x: self.x - SHOULDER, width: self.width + 2.0 * SHOULDER, ..self } } }
}

/// What the notch shows, and so how big it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Nothing at all: behind the camera, or a pill folded into the edge.
    Gone,
    /// He is hiding in it: the camera, or the pill with his eyes.
    Quiet,
    /// The two wings, always as wide as each other.
    Playing,
    /// The player.
    Open,
    /// Files wait in it and nothing plays.
    Kept,
    /// The files it keeps, or the place to drop them.
    Tray,
    /// Someone is at work: the marks of who, and what plays or what they are at.
    Busy,
    /// The list of who is at work, or the card of what ended, as tall as it is.
    Working(f32),
    /// Something waits for a yes, as tall as what it says.
    Asking(f32),
}
pub fn frame(screen: &Screen, shape: Shape) -> Frame {
    let camera = camera(screen);
    let top = camera.map_or(0.0, |c| c.height);
    let wings = 2.0 * WING + camera.map_or(SEAM, |c| c.width);
    let (width, height) = match (shape, camera) {
        (Shape::Asking(tall) | Shape::Working(tall), camera) => (PANEL_WIDTH.max(camera.map_or(0.0, |c| c.width + 2.0 * PANEL_PAD)), camera.map_or(PANEL_PAD, |_| top + PANEL_TOP) + tall),
        (Shape::Busy, camera) => (2.0 * BUSY_WING + camera.map_or(SEAM, |c| c.width), camera.map_or(BAR_HEIGHT, |c| screen.menu_bar.clamp(c.height, c.height + 1.0))),
        (Shape::Gone, None) => (ISLAND_REST.0 * 0.6, 0.0),
        (Shape::Gone | Shape::Quiet, Some(c)) => (c.width, c.height),
        (Shape::Kept, Some(c)) => (c.width + 2.0 * EAR, screen.menu_bar.clamp(c.height, c.height + 1.0)),
        (Shape::Quiet | Shape::Kept, None) => ISLAND_REST,
        (Shape::Tray, camera) => (PANEL_WIDTH.max(wings), top + TRAY_BODY + if camera.is_some() { 0.0 } else { PANEL_PAD - PANEL_TOP }),
        // The menu bar can end a point below the housing. Cover its separator only
        // while the wings are out, never enlarge an idle camera or follow a tall menu.
        (Shape::Playing, camera) => (wings,
            camera.map_or(BAR_HEIGHT, |c| screen.menu_bar.clamp(c.height, c.height + 1.0))),
        // Never fold a wing away from the pointer that just opened it. Otherwise
        // hovering over the wave or the face can repeatedly open and close it.
        (Shape::Open, camera) => (PANEL_WIDTH.max(wings), top + PANEL_BODY + if camera.is_some() { 0.0 } else { PANEL_PAD - PANEL_TOP }),
    };
    let center = camera.map_or(screen.width / 2.0, |c| c.center);
    // A screen without a camera: a pill under the menu bar, or under the edge.
    let y = if camera.is_some() { 0.0 } else { screen.menu_bar.max(screen.safe_top) + ISLAND_GAP };
    Frame { x: center - width / 2.0, y, width, height }
}

/// Which shape, from what sounds and who looks. `paused` is how long ago it stopped, if it did.
#[derive(Clone, Copy, Debug, Default)]
pub struct State { pub song: bool, pub paused: Option<f32>, pub open: bool, pub hides: bool, pub up: bool, pub camera: bool, pub asks: Option<f32>, pub tray: bool, pub files: bool, /** Someone is at work, and how tall its list is while it is open. */ pub busy: bool, pub working: Option<f32> }
pub fn shape(s: State) -> Shape {
    // On a call he hangs right where the pill is, and it makes way.
    if s.up && !s.camera { return Shape::Gone; }
    // What waits for an answer goes before what plays.
    if let Some(tall) = s.asks.filter(|_| !s.up) { return Shape::Asking(tall); }
    if s.tray && !s.up { return Shape::Tray; }
    if s.song && s.open && !s.up { return Shape::Open; }
    if let Some(tall) = s.working.filter(|_| s.busy && !s.up) { return Shape::Working(tall); }
    // Who works goes before what plays: the music has the player, one click away.
    if s.busy { return Shape::Busy; }
    if s.song && s.paused.is_none_or(|t| t < LINGER) { return Shape::Playing; }
    if s.files && !s.up { return Shape::Kept; }
    if s.hides { Shape::Quiet } else { Shape::Gone }
}

/// Whether files dragged at a point of the screen are close enough to open it. Once open, all of it and a little around counts, so
/// that a hand that wavers does not fold it.
pub fn lured(screen: &Screen, open: bool, x: f32, y: f32) -> bool {
    let near = frame(screen, if open { Shape::Tray } else { Shape::Playing });
    y >= -1.0 && y <= near.y + near.height + if open { LURE.0 } else { LURE.1 } && x >= near.x - LURE.0 && x <= near.x + near.width + LURE.0
}

/// How round the notch's corners are: the choices of its settings, as a scale.
pub const CORNERS: [(&str, f32); 4] = [("square", 0.0), ("subtle", 0.6), ("rounded", 1.0), ("soft", 1.6)];
pub fn corner_scale(word: &str) -> f32 { CORNERS.iter().find(|c| c.0 == word).map_or(1.0, |c| c.1) }
/// The radius of the notch's corners, which grow with it: 11 closed and 24 open at the usual scale.
pub fn radius(scale: f32, open: f32) -> f32 { 3.0 + (8.0 + 13.0 * open.clamp(0.0, 1.0)) * scale }

/// The curve out to the top edge, as of a notch poured from it: 9 closed and 16 open at the usual scale. It comes with the wings,
/// so that nothing sticks out beside the camera at rest.
pub fn flare(scale: f32, spread: f32, open: f32) -> f32 { (4.0 + (5.0 + 7.0 * open.clamp(0.0, 1.0)) * scale.min(1.25)) * (spread / 0.35).clamp(0.0, 1.0) }

/// The two quarter circles on either side. The shoulder curves out from the
/// vertical wall, the bottom corner curves in. A floating pill has no shoulder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contour { pub radius: f32, pub shoulder: f32, pub floating: bool }
impl Contour {
    pub fn new(frame: Frame, floating: bool, scale: f32, spread: f32, grown: f32) -> Self {
        let limit = frame.height.min(frame.width) * 0.5;
        let shoulder = if floating { 0.0 } else { flare(scale, spread, grown).min(limit) };
        Self { radius: radius(scale, grown).min(limit), shoulder, floating }
    }
    /// Signed distance in from the straight wall at a given height.
    #[cfg(any(target_os = "macos", test))]
    pub fn inset(self, y: f32, height: f32) -> f32 {
        let arc = |r: f32, d: f32| r - (r * r - d * d).max(0.0).sqrt();
        if y < self.shoulder { -arc(self.shoulder, self.shoulder - y) }
        else if self.floating && y < self.radius { arc(self.radius, self.radius - y) }
        else if y > height - self.radius { arc(self.radius, y - (height - self.radius)) }
        else { 0.0 }
    }
    /// The transparent parts of the corners belong to the desktop underneath.
    #[cfg(any(target_os = "macos", test))]
    pub fn contains(self, frame: Frame, x: f32, y: f32) -> bool {
        let y = y - frame.y;
        if frame.height <= 0.0 || y < 0.0 || y > frame.height { return false; }
        let edge = self.inset(y, frame.height);
        x >= frame.x + edge && x <= frame.x + frame.width - edge
    }
}

/// Duration and bounce of the spring that takes it from one shape to another: out with a little life, back without any.
pub fn spring(from: Frame, to: Frame) -> (f32, f32) { if to.width * to.height >= from.width * from.height { (0.34, 0.12) } else { (0.25, 0.0) } }

/// How far along `now` is from `a` to `b`, a little past them where the spring goes past.
pub fn along(a: f32, now: f32, b: f32) -> f32 { if (b - a).abs() < 0.5 { 1.0 } else { ((now - a) / (b - a)).clamp(-0.1, 1.1) } }
/// What the wings say leaves in the first third of the opening, and the player comes in after it: they never overlap.
fn fade(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
pub fn wings_ink(spread: f32, open: f32) -> f32 { fade((spread - 0.45) / 0.5) * (1.0 - fade(open / 0.32)) }
pub fn player_ink(open: f32) -> f32 { fade((open - 0.34) / 0.6) }
/// Bring each row in only after its lower edge clears the moving clip.
pub fn row_ink(space: f32) -> f32 { fade(space / 12.0) }
