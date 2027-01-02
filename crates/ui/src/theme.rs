//! The colours of a screen, the sizes of its words, its corners and its shadows. The app fills a `Look` from what the user chose and
//! leaves it as a global; everything else reads it.
use gpui::*;

/// The sizes of the words. There were seventeen, with half points nobody tells apart: a screen takes these when it is touched.
#[allow(dead_code)]
pub mod text {
    use gpui::{Pixels, px};
    pub const TINY: Pixels = px(10.0);
    pub const SMALL: Pixels = px(11.0);
    pub const NOTE: Pixels = px(12.0);
    pub const BODY: Pixels = px(13.0);
    pub const LEAD: Pixels = px(14.0);
    pub const TITLE: Pixels = px(17.0);
    pub const HERO: Pixels = px(26.0);
}
/// The round corners, from a chip to a card. What sits inside another keeps the corner of its frame less the air between them.
#[allow(dead_code)]
pub mod corner {
    use gpui::{Pixels, px};
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    /// What the user chose, in percent of the usual. The boxes change by themselves on their way to the graphics card; what is drawn
    /// as a line has to ask here.
    static PART: AtomicU32 = AtomicU32::new(100);
    pub fn choose(part: u32) { PART.store(part, Relaxed) }
    pub fn part() -> u32 { PART.load(Relaxed) }
    /// The radius a card ends with.
    pub fn grown(usual: f32) -> f32 { usual * part() as f32 / 100.0 }
    /// The radius of what holds round buttons near its corner: it shrinks as everything does, but grows by a third of it, or the curve
    /// would graze them.
    pub fn eased(usual: f32) -> f32 { eased_to(usual, part()) }
    pub fn eased_to(usual: f32, part: u32) -> f32 { let grown = usual * part as f32 / 100.0; if part > 100 { usual + (grown - usual) / 3.0 } else { grown } }
    /// What a box has to be given to end with that radius on the screen, once all of them are changed.
    pub fn undone(seen: f32) -> f32 { match part() { 0 => 0.0, part => seen * 100.0 / part as f32 } }
    pub const CHIP: Pixels = px(4.0);
    pub const SMALL: Pixels = px(6.0);
    pub const ROW: Pixels = px(9.0);
    /// A button that lights under the pointer, with words or only a drawing: as a row, so what lights has one corner. Not a capsule: that is a shape, which does not follow what the
    /// user chose, and would stay round beside a field and cards that are not.
    pub const BUTTON: Pixels = ROW;
    pub const TILE: Pixels = px(12.0);
    pub const PANEL: Pixels = px(16.0);
}

#[derive(Clone, Copy)]
pub struct Look { pub paper: Hsla, /** What floats over the window. */ pub float: Hsla, /** Under code, the terminal and the simulator: almost solid. */ pub sheet: Hsla, pub rail: Hsla, pub card: Hsla, pub lift: Hsla, pub line: Hsla, pub ink: Hsla, pub soft: Hsla, pub faint: Hsla, /** The colour of the theme for what stands out among the words, dark or light enough to be read on the paper. */ pub hue: Hsla, pub good: Hsla, pub bad: Hsla, pub wait: Hsla, /** The fill of the button that is expected, and its words. */ pub main: Hsla, pub on_main: Hsla }
impl Global for Look {}
impl Look {
    pub fn of(cx: &App) -> Look { *cx.global::<Look>() }
    pub fn new(dark: bool) -> Look {
        let c = |hex: u32| -> Hsla { rgba(hex).into() };
        if dark {
            Look { paper: c(0x1c1c1cff), float: c(0x1e1e1eff), sheet: c(0x1e1e1eff), rail: c(0x171717ff), card: c(0x262626ff), lift: c(0xffffff14), line: c(0xffffff1c), ink: c(0xecececff), soft: c(0xadadadff), faint: c(0x8f8f8fff), hue: c(0xa9a7ffff), good: c(0x7ac58cff), bad: c(0xef8a80ff), wait: c(0xe8c27aff), main: c(0xecececff), on_main: c(0x1c1c1cff) }
        } else {
            Look { paper: c(0xfdfdfdff), float: c(0xffffffff), sheet: c(0xffffffff), rail: c(0xf5f5f5ff), card: c(0xf4f4f4ff), lift: c(0x0000000d), line: c(0x00000018), ink: c(0x1b1b1bff), soft: c(0x565656ff), faint: c(0x6b6b6bff), hue: c(0x5a56d6ff), good: c(0x1f7a3cff), bad: c(0xb53a29ff), wait: c(0x9a6b00ff), main: c(0x1b1b1bff), on_main: c(0xfdfdfdff) }
        }
    }
}

/// SwiftUI's `.shadow(color:.black.opacity(alpha),radius:radius,y:y)`. GPUI's blur is the sigma of the gaussian, which is
/// what `radius` measures as in SwiftUI (not twice, as in CSS).
/// How much of what is asked for is drawn. One place for the whole app: a shadow only tells what is over what.
const SHADE: f32 = 0.55;
pub fn shadow(alpha: f32, radius: f32, y: f32) -> BoxShadow { BoxShadow { color: black().opacity(alpha * SHADE), offset: point(px(0.0), px(y)), blur_radius: px(radius), spread_radius: px(0.0), inset: false } }
/// What lights in a row follows the corners of the card it is in, which cuts what it holds but in a square: the first row takes
/// the ones above and the last the ones below. With a border, `radius` is the one of the card less its line.
pub fn ends<T: Styled + gpui::prelude::FluentBuilder>(row: T, first: bool, last: bool, radius: f32) -> T { row.when(first, |d| d.rounded_t(px(radius))).when(last, |d| d.rounded_b(px(radius))) }
/// The opaque ground of what floats over the window: menus, tips and panels. `windowBackgroundColor` and `controlBackgroundColor`
/// over the plain panel, and of the colour of the background when one was chosen (`scenery::tone`).
pub fn ground(l: &Look) -> Hsla { l.float }
/// The round `.glassEffect(.regular)` of a button, as it shows over a flat ground: its ink and the thin darker rim around it.
pub fn glass(l: &Look) -> (Hsla, Hsla) { if l.ink.l > 0.5 { (l.ink.opacity(0.09), black().opacity(0.5)) } else { (black().opacity(0.067), black().opacity(0.26)) } }
/// `systemOrange`, by night and by day.
pub fn orange(l: &Look) -> Hsla { rgb(if l.paper.l < 0.5 { 0xff9230 } else { 0xff8d28 }).into() }

/// The same orange for words and thin signs: by day the bright one is not read on the paper.
pub fn orange_ink(l: &Look) -> Hsla { if l.paper.l < 0.5 { orange(l) } else { rgb(0xb04a00).into() } }

