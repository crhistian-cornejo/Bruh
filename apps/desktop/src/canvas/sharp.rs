//! What is on the screen of a design, sharp however near it is seen. The picture of a whole design has the dots it takes to see it
//! whole; nearer than that, only the part in sight is taken again, with exactly the dots it is going to have, once the view rests.
use super::{camera::View, *};
use std::{sync::Arc, time::{Duration, Instant}};

/// How still the view has to be, and how long the page waits for another part before it goes.
const STILL: Duration = Duration::from_millis(110);
const STAY: Duration = Duration::from_secs(25);
/// The most dots of a part: more than any screen has, with its margins.
const MOST: f64 = 22_000_000.0;

/// A part of a design: x, y, width and height in its own points, and the dots for each of them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Part { pub at: (f64, f64, f64, f64), pub dots: f64 }
/// One already taken. Without its picture it could not be, and is not asked for again.
pub struct Patch { pub key: u64, pub part: Part, pub image: Option<Arc<RenderImage>> }

/// What of a design at `piece` (x, y, width, height) is in a room of that size, in its own points.
fn sight(view: View, room: (f32, f32), piece: (f64, f64, f64, f64)) -> Option<(f64, f64, f64, f64)> {
    let ((x0, y0), (x1, y1)) = (view.world(0.0, 0.0), view.world(room.0, room.1));
    let (left, top) = ((x0 - piece.0).max(0.0), (y0 - piece.1).max(0.0));
    let (right, bottom) = ((x1 - piece.0).min(piece.2), (y1 - piece.1).min(piece.3));
    (right - left > 2.0 && bottom - top > 2.0).then_some((left, top, right - left, bottom - top))
}
/// The part to take, with room around it so that moving a little shows nothing blurred. `None` while the whole picture is enough:
/// it has `has` dots for each point, and the screen `scale` for each of its own.
pub fn wanted(view: View, room: (f32, f32), piece: (f64, f64, f64, f64), scale: f32, has: f64) -> Option<Part> {
    let need = (view.z * scale) as f64;
    if need <= has * 1.06 { return None; }
    let (x, y, w, h) = sight(view, room, piece)?;
    let grown = |by: f64| {
        let (left, top) = ((x - w * by).max(0.0).floor(), (y - h * by).max(0.0).floor());
        (left, top, ((x + w * (1.0 + by)).min(piece.2) - left).ceil(), ((y + h * (1.0 + by)).min(piece.3) - top).ceil())
    };
    let at = [0.35, 0.15, 0.0].into_iter().map(grown).find(|p| p.2 * p.3 * need * need <= MOST).unwrap_or_else(|| grown(0.0));
    Some(Part { at, dots: need.min((MOST / (at.2 * at.3)).sqrt()) })
}
impl Patch {
    /// Whether what is in sight is all in it, as sharp as it is seen.
    fn serves(&self, key: u64, seen: (f64, f64, f64, f64), need: f64) -> bool {
        let p = self.part.at;
        self.key == key && p.0 <= seen.0 + 0.5 && p.1 <= seen.1 + 0.5 && p.0 + p.2 >= seen.0 + seen.2 - 0.5 && p.1 + p.3 >= seen.1 + seen.3 - 0.5
            && (self.part.dots >= need * 0.94 || p.2 * p.3 * need * need > MOST)
    }
}

/// Where the view has been still, since when, and what will look again when it has been long enough.
#[derive(Default)]
pub struct Rest { view: Option<View>, since: Option<Instant>, wake: Option<Task<()>>, leave: Option<Task<()>>, /// The last time a part was taken.
    used: Option<Instant> }
impl Rest {
    /// Whether the view is still. It asks to be drawn again when it will be.
    pub fn still(&mut self, view: View, moving: bool, cx: &mut Context<Room>) -> bool {
        if moving || self.view != Some(view) {
            (self.view, self.since) = (Some(view), Some(Instant::now()));
            self.wake = Some(after(STILL + Duration::from_millis(5), cx));
            return false;
        }
        self.since.is_none_or(|s| s.elapsed() >= STILL)
    }
    /// A part was taken: the page stays for the next one, and goes when none comes.
    pub fn took(&mut self, cx: &mut Context<Room>) { self.used = Some(Instant::now()); self.leave = Some(after(STAY + Duration::from_millis(50), cx)); }
    pub fn stays(&self) -> bool { self.used.is_some_and(|u| u.elapsed() < STAY) }
}

/// Has the canvas drawn again when that long has gone by.
fn after(long: Duration, cx: &mut Context<Room>) -> Task<()> { cx.spawn(async move |this, cx| { cx.background_executor().timer(long).await; let _ = this.update(cx, |_, cx| cx.notify()); }) }

/// The part of a design that has to be taken now, if any.
pub fn next(view: View, room: (f32, f32), piece: (f64, f64, f64, f64), scale: f32, has: f64, key: u64, patch: Option<&Patch>) -> Option<Part> {
    let part = wanted(view, room, piece, scale, has)?;
    let seen = sight(view, room, piece)?;
    (!patch.is_some_and(|p| p.serves(key, seen, (view.z * scale) as f64))).then_some(part)
}

#[cfg(test)]
mod tests {
    use super::{Patch, View, next, wanted};
    const PIECE: (f64, f64, f64, f64) = (100.0, 50.0, 1440.0, 7000.0);
    #[test]
    fn only_what_is_in_sight_is_taken_with_the_dots_it_is_seen_with() {
        // Seen whole, its picture is enough.
        assert_eq!(wanted(View { x: 0.0, y: 0.0, z: 0.4 }, (1000.0, 800.0), PIECE, 2.0, 1.0), None);
        let near = View { x: -1000.0, y: -2000.0, z: 2.0 };
        let part = wanted(near, (1000.0, 800.0), PIECE, 2.0, 1.0).unwrap();
        assert_eq!(part.dots, 4.0);
        // 400…900 and 950…1350 are seen; there is a margin, and never out of the design.
        assert!(part.at.0 < 400.0 && part.at.1 < 950.0 && part.at.0 + part.at.2 > 900.0 && part.at.1 + part.at.3 > 1350.0, "{part:?}");
        let edge = wanted(View { x: 0.0, y: 0.0, z: 2.0 }, (1000.0, 800.0), PIECE, 2.0, 1.0).unwrap();
        assert_eq!((edge.at.0, edge.at.1), (0.0, 0.0));
        // Out of sight, nothing.
        assert_eq!(wanted(View { x: 9000.0, y: 0.0, z: 2.0 }, (1000.0, 800.0), PIECE, 2.0, 1.0), None);
    }
    #[test]
    fn one_already_taken_serves_until_the_view_leaves_it_or_the_design_changes() {
        let (near, room) = (View { x: -1000.0, y: -2000.0, z: 2.0 }, (1000.0, 800.0));
        let part = wanted(near, room, PIECE, 2.0, 1.0).unwrap();
        let patch = Patch { key: 7, part, image: None };
        let ask = |v: View, key: u64| next(v, room, PIECE, 2.0, 1.0, key, Some(&patch)).is_some();
        assert!(!ask(near, 7) && ask(near, 8));
        assert!(!ask(View { x: -1040.0, ..near }, 7) && ask(View { x: -2400.0, ..near }, 7) && ask(near.zoomed((500.0, 400.0), 1.5), 7));
        // However big the screen, it never weighs more than what it may.
        let big = wanted(View { x: -200.0, y: -100.0, z: 4.0 }, (6000.0, 4000.0), PIECE, 2.0, 1.0).unwrap();
        assert!(big.at.2 * big.at.3 * big.dots * big.dots < 22_100_000.0);
    }
}
