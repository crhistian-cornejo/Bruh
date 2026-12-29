//! Where the card goes, `CallPanel.settle` with `SpeechPanel.place`, in the units of the system from the top left.
use crate::float::Rect;

/// `CallPanel.width`, `island` and `slim`.
pub const WIDTH: f32 = 290.0;
pub const ISLAND: f32 = 250.0;
pub const SLIM: f32 = 204.0;
/// The window is this much larger than the card, half on each side.
pub const EDGE: f32 = 12.0;

/// And this much more on each side, for its light to fade to nothing inside it: cut any sooner, a box shows round the card.
pub const AIR: f32 = 14.0;
/// The window itself, with that air.
pub fn airy(r: Rect, unit: f32) -> Rect { let air = (AIR * unit).round(); Rect { x: r.x - air, y: r.y - air, w: r.w + 2.0 * air, h: r.h + 2.0 * air } }

/// The head he speaks from, the room it takes and the screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Anchor { pub head: (f32, f32), pub radius: f32, pub screen: Rect, pub unit: f32,
    /// He is in the side tab, and on the left edge: what he says comes out of its side.
    pub tab: Option<bool> }

/// Which side of the card its tip is on, and how far along it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tip { Up(f32), Down(f32), Left(f32), Right(f32) }
/// How far the tip reaches out, and half its base.
pub const TIP: (f32, f32) = (7.0, 8.0);
/// The tip of a card of `width` by `height` in the window `at`: toward him, off the round corners.
pub fn tip(a: Anchor, at: Rect, width: f32, height: f32, round: f32) -> Tip {
    let on = |x: f32, long: f32| { let end = (round + TIP.1).min(long / 2.0); x.max(end).min(long - end) };
    let (x, y) = ((a.head.0 - at.mid().0) / a.unit + width / 2.0, (a.head.1 - at.y) / a.unit - EDGE / 2.0 - AIR);
    match a.tab { Some(true) => Tip::Left(on(y, height)), Some(false) => Tip::Right(on(y, height)), None if y < height / 2.0 => Tip::Up(on(x, width)), None => Tip::Down(on(x, width)) }
}

/// How far under the middle of his head the staged card begins, in radii: close to his chin, with a finger of air between them.
const UNDER: f32 = 1.0;

/// The window of a card of `width` by `height` points: staged right under his chin, centred and never over his face; else over
/// his head, or below it where there is no room above.
pub fn frame(a: Anchor, width: f32, height: f32, staged: bool) -> Rect {
    let u = a.unit;
    let (w, h) = (((width + EDGE) * u).round(), ((height + EDGE) * u).round());
    let (x, y) = if staged {
        ((a.head.0 - w / 2.0).max(a.screen.x + 4.0 * u).min(a.screen.right() - w - 4.0 * u), a.head.1 + a.radius * UNDER)
    } else if let Some(left) = a.tab {
        let y = (a.head.1 - h / 2.0).max(a.screen.y).min(a.screen.bottom() - h);
        (if left { a.screen.x + a.radius } else { a.screen.right() - a.radius - w }, y)
    } else {
        let above = a.head.1 - a.radius - h >= a.screen.y;
        let y = if above { a.head.1 - a.radius - h } else { (a.head.1 + a.radius).min(a.screen.bottom() - h) };
        ((a.head.0 - w / 2.0).max(a.screen.x).min(a.screen.right() - w), y)
    };
    Rect { x: x.round(), y: y.round(), w, h }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCREEN: Rect = Rect { x: 0.0, y: 32.0, w: 1440.0, h: 868.0 };
    fn at(head: (f32, f32), radius: f32) -> Anchor { Anchor { head, radius, screen: SCREEN, unit: 1.0, tab: None } }
    #[test]
    fn staged_it_hangs_under_his_chin() {
        let r = frame(at((720.0, 100.0), 66.0), ISLAND, 31.0, true);
        assert_eq!((r.x, r.y, r.w, r.h), (589.0, 166.0, 262.0, 43.0));
    }
    #[test]
    fn beside_him_it_goes_over_his_head_or_below_it() {
        let over = frame(at((1400.0, 800.0), 66.0), WIDTH, 40.0, false);
        assert_eq!((over.x, over.y), (1440.0 - 302.0, 800.0 - 66.0 - 52.0));
        let below = frame(at((20.0, 90.0), 66.0), WIDTH, 40.0, false);
        assert_eq!((below.x, below.y), (0.0, 156.0));
        // Never past the foot of the screen.
        let foot = frame(at((700.0, 60.0), 66.0), WIDTH, 900.0, false);
        assert_eq!(foot.y, 900.0 - 912.0);
    }
    #[test]
    fn from_the_tab_it_comes_out_of_its_side_with_the_tip_at_him() {
        for (left, x) in [(true, 9.0), (false, 1431.0)] {
            let a = Anchor { tab: Some(left), ..at((x, 450.0), 46.0) };
            let r = frame(a, WIDTH, 120.0, false);
            assert_eq!((r.x, r.y), (if left { 46.0 } else { 1440.0 - 46.0 - 302.0 }, 384.0));
            let tip = tip(a, airy(r, 1.0), WIDTH, 120.0, 18.0);
            assert_eq!(tip, if left { Tip::Left(60.0) } else { Tip::Right(60.0) });
        }
    }
    #[test]
    fn the_tip_looks_at_him_and_stays_off_the_corners() {
        let of = |head, radius| { let a = at(head, radius); tip(a, airy(frame(a, WIDTH, 120.0, false), 1.0), WIDTH, 120.0, 18.0) };
        assert_eq!(of((700.0, 800.0), 66.0), Tip::Down(145.0));
        // His icon in the menu bar, above, and near the end of the screen.
        assert_eq!(of((700.0, 16.0), 20.0), Tip::Up(145.0));
        assert_eq!(of((1436.0, 16.0), 20.0), Tip::Up(264.0));
    }
    #[test]
    fn pixels_take_the_unit_of_the_screen() {
        let r = frame(Anchor { unit: 2.0, ..at((720.0, 800.0), 100.0) }, WIDTH, 40.0, false);
        assert_eq!((r.w, r.h), (604.0, 104.0));
    }
}
