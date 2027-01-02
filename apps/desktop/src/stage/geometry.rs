//! Where the small chat opens, where the big one does and where he holds on to it. The sizes are the ones of `Room.swift`,
//! `AppDelegate+Placement.swift` and `AppDelegate+Chat.swift`. Everything in screen units from the top left; `unit` of them per point.
use crate::float::{Perch, Rect, Screen, Spot};

/// What a popover leaves around its card for the arrow. Windows has no arrow, and its card is the whole window.
pub const RIM: f32 = if cfg!(target_os = "macos") { 13.0 } else { 0.0 };
/// The corner of the card and how far its arrow reaches, half as wide as it is at its foot.
pub const CORNER: f32 = 18.0;
pub const REACH: f32 = 10.6;
pub const FOOT: f32 = 13.5;
/// The two in the pixels of the window, for what is drawn in it: the popover of the system is as big whatever the zoom.
pub fn rim() -> f32 { RIM / crate::zoom::now() }
pub fn corner() -> f32 { CORNER / crate::zoom::now() }

/// His size here, whatever the one he has outside: the chat comes first.
pub const FIGURE: f32 = 0.48;
/// The height of the edge in his drawing, whose canvas goes from -84 to 84.
pub const EDGE: f32 = 22.0;
/// What shows of him over the edge.
pub const RISE: f32 = 49.0;
/// What he leaves free under the bar of the system before he ducks. His window is shortened in steps of it (`float::seat`).
pub const SLACK: f32 = 12.0;
/// From the side of the window to his middle, with both hands past the round corner.
const INSET: f32 = 55.0;
const BASE: (f32, f32) = (208.0, 218.0);
// Matches Capy's 1280x800 initial window once the 244pt rail is added.
const CHAT: (f32, f32) = (1036.0, 800.0);
pub const LEAST: (f32, f32) = (380.0, 340.0);
const MARGIN: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side { Left, Right, Top, Bottom }
/// The side of the card the arrow comes out of, and how far along it, in points of the window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Arrow { pub side: Side, pub at: f32 }

/// How big the small chat is, in the pixels of its window, `zoom` points each. The smaller he is, the smaller his chat.
pub fn card(chat: bool, scale: f32, perch: Perch, screen: Rect, unit: f32, zoom: f32) -> (f32, f32) {
    let (wide, tall) = (screen.w / unit, screen.h / unit);
    let beside = !matches!(perch, Perch::Top | Perch::Bottom);
    let small = scale < 1.0;
    let high: f32 = if chat { if small { 430.0 } else { 500.0 } } else if small { 460.0 } else { 520.0 };
    ((if small { 340.0f32 } else { 390.0 }).min((wide - 32.0) / zoom), high.min((tall - if beside { 32.0 } else { 32.0 + 190.0 * scale }).max(260.0) / zoom))
}
/// The least and the most the small chat may be pulled to, in the pixels of its window. Bigger than that is the big one.
const SMALLEST: (f32, f32) = (320.0, 340.0);
const BIGGEST: (f32, f32) = (680.0, 900.0);
/// The size the user pulled it to, on this screen. The pages that are not the chat keep the height they need.
#[allow(clippy::too_many_arguments)]
fn own(size: (f32, f32), usual: (f32, f32), chat: bool, scale: f32, perch: Perch, screen: Rect, unit: f32, zoom: f32) -> (f32, f32) {
    let beside = !matches!(perch, Perch::Top | Perch::Bottom);
    let most = (BIGGEST.0.min((screen.w / unit - 32.0) / zoom), BIGGEST.1.min((screen.h / unit - if beside { 32.0 } else { 32.0 + 190.0 * scale }).max(260.0) / zoom));
    let high = size.1.max(SMALLEST.1).min(most.1);
    (size.0.max(SMALLEST.0).min(most.0), if chat { high } else { high.max(usual.1) })
}
/// The size it takes when `edge` (-1 left or up, 1 right or down, 0 none) is taken to `p`. He does not move: the side with the
/// arrow stays by him, and on the other axis the card opens to both sides until it meets the end of the screen.
pub fn pulled(spot: &Spot, chat: bool, size: Option<(f32, f32)>, edge: (i8, i8), p: (f32, f32), zoom: f32) -> (f32, f32) {
    let (r, arrow) = anchor(spot, chat, size, zoom);
    let (unit, s, rim) = (spot.unit, spot.screen, RIM * spot.unit);
    let both = |edge: i8, at: f32, middle: f32, from: f32, to: f32| if edge < 0 { let long = 2.0 * (middle - at); if middle + long / 2.0 > to { to - at } else { long } } else { let long = 2.0 * (at - middle); if middle - long / 2.0 < from { at - from } else { long } };
    let beside = matches!(arrow.side, Side::Left | Side::Right);
    let (x, y) = (p.0 + edge.0 as f32 * rim, p.1 + edge.1 as f32 * rim);
    let w = if edge.0 == 0 { r.w } else if beside { if arrow.side == Side::Left { x - r.x } else { r.right() - x } } else { both(edge.0, x, spot.frame.x + spot.frame.w / 2.0, s.x, s.right()) };
    let h = if edge.1 == 0 { r.h } else if !beside { if arrow.side == Side::Top { y - r.y } else { r.bottom() - y } } else { both(edge.1, y, spot.head.1, s.y, s.bottom()) };
    let (w, h) = ((w - 2.0 * rim) / (unit * zoom), (h - 2.0 * rim) / (unit * zoom));
    let scale = spot.frame.w / BASE.0 / unit;
    let usual = card(chat, scale, spot.perch, s, unit, zoom);
    // Close to its own size it takes it.
    let near = |v: f32, u: f32| if (v - u).abs() < 7.0 { u } else { v.round() };
    own((near(w, usual.0), near(h, usual.1)), usual, chat, scale, spot.perch, s, unit, zoom)
}
/// Where the window of the card goes, opening towards the inside of the screen, with its arrow at his head.
pub fn anchor(spot: &Spot, chat: bool, size: Option<(f32, f32)>, zoom: f32) -> (Rect, Arrow) {
    let unit = spot.unit;
    let scale = spot.frame.w / BASE.0 / unit;
    let usual = card(chat, scale, spot.perch, spot.screen, unit, zoom);
    let (w, h) = size.map_or(usual, |size| own(size, usual, chat, scale, spot.perch, spot.screen, unit, zoom));
    let (w, h) = ((w * zoom + RIM * 2.0) * unit, (h * zoom + RIM * 2.0) * unit);
    let (middle, foot) = (spot.frame.x + spot.frame.w / 2.0, spot.frame.bottom());
    // From where to where the arrow goes along a side, past the round corners.
    let end = |long: f32| (RIM + CORNER + FOOT, (long / unit - RIM - CORNER - FOOT).max(RIM + CORNER + FOOT));
    let along = |at: f32, long: f32| { let (a, b) = end(long); (at / unit).clamp(a, b) };
    let s = spot.screen;
    let keep = |at: f32, long: f32, from: f32, room: f32| at.min(from + room - long).max(from);
    let inner = if spot.perch != Perch::Free { spot.perch } else if middle < s.mid().0 { Perch::Left } else { Perch::Right };
    let reach = if spot.bust { 52.0 } else { 64.0 } * scale * unit;
    match inner {
        Perch::Left | Perch::Right => {
            let x = if inner == Perch::Left { middle + reach + unit } else { middle - reach - unit - w };
            let y = keep(spot.head.1 - h / 2.0, h, s.y, s.h).round();
            (Rect { x: x.round(), y, w, h }, Arrow { side: if inner == Perch::Left { Side::Left } else { Side::Right }, at: along(spot.head.1 - y, h) })
        }
        _ => {
            let x = keep(middle - w / 2.0, w, s.x, s.w).round();
            let top = inner == Perch::Top;
            let tip = if top { if spot.bust { foot - 14.0 * scale * unit } else { spot.head.1 + reach } } else { foot - if spot.bust { 184.0 } else { 146.0 } * scale * unit };
            let y = if top { tip + unit } else { tip - unit - h };
            (Rect { x, y: y.round(), w, h }, Arrow { side: if top { Side::Top } else { Side::Bottom }, at: along(middle - x, w) })
        }
    }
}

/// In the middle of the screen, counting him too.
pub fn fresh(rail: bool, s: &Screen) -> Rect {
    let (u, at) = (s.unit, s.usable);
    let (wide, tall) = (at.w / u, at.h / u);
    let w = (CHAT.0 + if rail { crate::sides::geometry::BAR } else { 0.0 }).min(wide - 2.0 * MARGIN).max(LEAST.0).round();
    let h = CHAT.1.min(tall - RISE - 2.0 * MARGIN).max(LEAST.1).round();
    let below = ((tall - (h + RISE)) / 2.0).max(0.0);
    Rect { x: (at.mid().0 - w * u / 2.0).round(), y: (at.bottom() - (below + h) * u).round(), w: w * u, h: h * u }
}
/// Where it was left, while it fits on a screen.
pub fn kept(kept: Rect, screens: &[Screen], here: &Screen) -> Option<Rect> {
    if kept.w < LEAST.0 || kept.h < LEAST.1 { return None; }
    let shared = |s: &&Screen| (s.usable.right().min(kept.right()) - s.usable.x.max(kept.x)).min(s.usable.bottom().min(kept.bottom()) - s.usable.y.max(kept.y)).max(0.0) > 0.0
        && s.usable.right().min(kept.right()) - s.usable.x.max(kept.x) >= 160.0 * s.unit;
    let home = screens.iter().find(shared).unwrap_or(here).usable;
    let (w, h) = (kept.w.min(home.w), kept.h.min(home.h));
    Some(Rect { x: kept.x.min(home.right() - w).max(home.x), y: kept.y.min(home.bottom() - h).max(home.y), w, h })
}

/// The least the big one may be, in points: larger letters need a larger window for the same to fit.
pub fn least(zoom: f32) -> (f32, f32) { (LEAST.0 * zoom.max(1.0), LEAST.1 * zoom.max(1.0)) }
/// The same window, made as big as the least where it was smaller, and still on its screen.
pub fn enough(r: Rect, zoom: f32, s: &Screen) -> Rect {
    let (least, at) = (least(zoom), s.usable);
    let (w, h) = (r.w.max((least.0 * s.unit).min(at.w)), r.h.max((least.1 * s.unit).min(at.h)));
    if (w, h) == (r.w, r.h) { return r; }
    Rect { x: r.x.min(at.right() - w).max(at.x), y: r.y.min(at.bottom() - h).max(at.y), w, h }
}

/// Where he goes along the edge, never past the corners. In points, like `width`.
pub fn along(middle: f32, width: f32) -> f32 { let i = INSET.min(width / 2.0); middle.min(width - i).max(i) }
/// His window over the chat, the height of the edge in his drawing and how far he ducks behind it, in its units. The window keeps its
/// place on the edge whatever he does: the system carries it with the chat, and nothing is moved again while the hand drags it.
pub fn seat(window: Rect, middle: f32, screen: &Screen) -> (Rect, f32, f32) {
    let u = screen.unit;
    let (w, h) = ((BASE.0 * FIGURE).round(), (BASE.1 * FIGURE).round());
    let one = BASE.1 * FIGURE / 168.0;
    let duck = (RISE + SLACK - (window.y - screen.usable.y) / u).max(0.0) / one;
    (Rect { x: (window.x + (middle - w / 2.0) * u).round(), y: (window.y + ((84.0 - EDGE) * one - h) * u).round(), w: w * u, h: h * u }, EDGE, duck.min(EDGE + 60.0))
}

#[cfg(test)]
mod tests {
    use super::{LEAST, RIM, Side, along, anchor, card, enough, fresh, kept, pulled, seat};
    use crate::float::{Perch, Rect, Screen, Spot};
    const SCREEN: Screen = Screen { full: Rect { x: 0.0, y: 0.0, w: 1470.0, h: 956.0 }, usable: Rect { x: 0.0, y: 33.0, w: 1470.0, h: 923.0 }, unit: 1.0, floor: 956.0 };
    fn spot(perch: Perch, x: f32, y: f32) -> Spot { let frame = Rect { x, y, w: 208.0, h: 218.0 }; Spot { frame, head: (x + 104.0, y + 218.0 - 115.54), screen: SCREEN.usable, unit: 1.0, perch, bust: true } }

    #[test]
    fn the_card_opens_where_the_popover_of_the_swift_app_does() {
        // The scene photographed from it: he at 1027, 263 from below and the popover at 662, 115, 416 by 526 with its rim.
        let floor = 956.0;
        let (r, arrow) = anchor(&spot(Perch::Free, 1027.0, floor - 263.0 - 218.0), true, None, 1.0);
        if RIM > 0.0 {
            assert_eq!((r.x, r.w, r.h), (662.0, 416.0, 526.0));
            assert!((r.y - (floor - 115.0 - 526.0)).abs() <= 1.0, "{r:?}");
        }
        assert_eq!(arrow.side, Side::Right);
        assert!((r.y + arrow.at - (floor - 263.0 - 115.54)).abs() < 1.0);
    }
    #[test]
    fn it_never_leaves_the_screen() {
        for perch in [Perch::Bottom, Perch::Top, Perch::Left, Perch::Right, Perch::Free] { for x in [0.0, 600.0, 1262.0] { for y in [33.0, 400.0, 738.0] {
            let (r, arrow) = anchor(&spot(perch, x, y), true, None, 1.0);
            if matches!(arrow.side, Side::Left | Side::Right) { assert!(r.y >= 33.0 && r.bottom() <= 956.0); } else { assert!(r.x >= 0.0 && r.right() <= 1470.0); }
            assert!(arrow.at > 0.0 && arrow.at < r.w.max(r.h));
        } } }
    }
    #[test]
    fn a_smaller_one_has_a_smaller_chat() {
        assert_eq!(card(true, 1.0, Perch::Right, SCREEN.usable, 1.0, 1.0), (390.0, 500.0));
        assert_eq!(card(false, 0.7, Perch::Right, SCREEN.usable, 1.0, 1.0), (340.0, 460.0));
        assert_eq!(card(true, 1.8, Perch::Bottom, Rect { h: 700.0, ..SCREEN.usable }, 1.0, 1.0).1, 700.0 - 32.0 - 342.0);
    }
    #[test]
    fn the_small_chat_follows_the_hand_that_pulls_its_edge() {
        for perch in [Perch::Bottom, Perch::Top, Perch::Left, Perch::Right] { for x in [40.0, 600.0, 1240.0] { for edge in [(-1i8, 0i8), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1)] {
            let spot = spot(perch, x, 500.0);
            let (before, arrow) = anchor(&spot, true, None, 1.0);
            // The side with the arrow has him behind it.
            if matches!((arrow.side, edge), (Side::Left, (-1, _)) | (Side::Right, (1, _)) | (Side::Top, (_, -1)) | (Side::Bottom, (_, 1))) { continue; }
            let at = |r: Rect| (if edge.0 < 0 { r.x + RIM } else { r.right() - RIM }, if edge.1 < 0 { r.y + RIM } else { r.bottom() - RIM });
            let goal = (at(before).0 + edge.0 as f32 * 20.0, at(before).1 + edge.1 as f32 * 12.0);
            let size = pulled(&spot, true, None, edge, goal, 1.0);
            let (after, _) = anchor(&spot, true, Some(size), 1.0);
            let inside = |v: f32, a: f32, b: f32| v > a + 30.0 && v < b - 30.0;
            if edge.0 != 0 && inside(goal.0, 0.0, 1470.0) { assert!((at(after).0 - goal.0).abs() <= 1.5, "{perch:?} {x} {edge:?}: {after:?} {goal:?}"); }
            if edge.1 != 0 && inside(goal.1, 33.0, 956.0) && size.1 < 700.0 { assert!((at(after).1 - goal.1).abs() <= 1.5, "{perch:?} {x} {edge:?}: {after:?} {goal:?}"); }
        } } }
        // Never too small, and at its own size when it is close.
        let spot = spot(Perch::Right, 1240.0, 400.0);
        assert_eq!(pulled(&spot, true, None, (-1, 0), (1200.0, 0.0), 1.0).0, 320.0);
        let r = anchor(&spot, true, None, 1.0).0;
        assert_eq!(pulled(&spot, true, None, (-1, 0), (r.x + RIM - 5.0, 0.0), 1.0).0, 390.0);
    }
    #[test]
    fn he_sits_where_he_does_in_the_swift_app() {
        // The scene: window 253, 143 from below, 964 by 640, and he at 1096, 737 from below, 119 by 124, with the edge at 22.
        let floor = 956.0;
        let window = Rect { x: 253.0, y: floor - 143.0 - 640.0, w: 964.0, h: 640.0 };
        let (r, edge, duck) = seat(window, along(964.0, 964.0), &SCREEN);
        // A little smaller than there, with the same edge, and his foot as far under it for his size.
        assert_eq!((r.x, r.w, r.h, edge, duck), (1112.0, 100.0, 105.0, 22.0, 0.0));
        assert!((r.bottom() - window.y - 62.0 * 218.0 * 0.48 / 168.0).abs() <= 1.0, "{r:?}");
        // With the window against the top of the screen he ducks out of sight, and his own window stays on the edge.
        let (up, edge, duck) = seat(Rect { y: 33.0, ..window }, 902.0, &SCREEN);
        assert_eq!((window.y - r.y, edge), (33.0 - up.y, 22.0));
        assert!(duck > 75.0);
        // It starts before he touches the bar, and goes down with the window.
        let at = |gap: f32| seat(Rect { y: 33.0 + gap, ..window }, 902.0, &SCREEN).2;
        assert!(at(62.0) == 0.0 && at(50.0) > 0.0 && at(30.0) > at(50.0));
    }
    #[test]
    fn the_big_one_opens_in_the_middle_or_where_it_was() {
        let r = fresh(true, &SCREEN);
        assert_eq!((r.w, r.h), (1280.0, 800.0));
        assert!((r.mid().0 - 735.0).abs() <= 1.0);
        let off = kept(Rect { x: 1400.0, y: 900.0, w: 900.0, h: 700.0 }, &[SCREEN], &SCREEN).unwrap();
        assert!(off.right() <= 1470.0 && off.bottom() <= 956.0 && off.w == 900.0);
        assert_eq!(kept(Rect { x: 0.0, y: 40.0, w: 200.0, h: 700.0 }, &[SCREEN], &SCREEN), None);
    }
    #[test]
    fn with_zoom_the_small_chat_grows_with_its_letters_and_stays_on_the_screen() {
        let spot_at = |perch, x, y| spot(perch, x, y);
        let one = anchor(&spot_at(Perch::Right, 1240.0, 400.0), true, None, 1.0).0;
        let small = anchor(&spot_at(Perch::Right, 1240.0, 400.0), true, None, 0.75).0;
        // The rim of the popover is of the system: only what is inside changes.
        assert_eq!(small.w - 2.0 * RIM, (one.w - 2.0 * RIM) * 0.75);
        for zoom in [0.75, 0.9, 1.25, 1.5] { for perch in [Perch::Bottom, Perch::Top, Perch::Left, Perch::Right, Perch::Free] { for x in [0.0, 600.0, 1262.0] { for size in [None, Some((680.0, 900.0))] {
            let (r, arrow) = anchor(&spot_at(perch, x, 400.0), true, size, zoom);
            if matches!(arrow.side, Side::Left | Side::Right) { assert!(r.y >= 33.0 && r.bottom() <= 957.0, "{zoom} {perch:?} {r:?}"); } else { assert!(r.x >= 0.0 && r.right() <= 1471.0, "{zoom} {perch:?} {r:?}"); }
            assert!(arrow.at > 0.0 && arrow.at < r.w.max(r.h));
        } } } }
        // Pulled at any zoom, the edge is where the hand is.
        let spot = spot_at(Perch::Right, 1240.0, 400.0);
        let before = anchor(&spot, true, None, 1.5).0;
        let goal = before.x + RIM + 40.0;
        let size = pulled(&spot, true, None, (-1, 0), (goal, 0.0), 1.5);
        assert!((anchor(&spot, true, Some(size), 1.5).0.x + RIM - goal).abs() <= 1.5);
    }
    #[test]
    fn the_big_one_has_room_for_larger_letters() {
        let small = Rect { x: 1100.0, y: 600.0, w: LEAST.0, h: LEAST.1 };
        assert_eq!(enough(small, 1.0, &SCREEN), small);
        assert_eq!(enough(small, 0.75, &SCREEN), small);
        let big = enough(small, 1.5, &SCREEN);
        assert_eq!((big.w, big.h), (LEAST.0 * 1.5, LEAST.1 * 1.5));
        assert!(big.right() <= 1470.0 && big.bottom() <= 956.0);
    }
}
