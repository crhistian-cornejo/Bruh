//! What the viewer decides without drawing anything: how large a picture is shown, where it is while it flies out of its
//! thumbnail, which one comes next, what a hand that lets go meant and how the row of names sits.
use std::path::Path;

pub const MOST: f32 = 8.0;
/// How far a swipe has to go, as a share of the window, when the hand is not quick.
const FAR: f32 = 0.28;
/// From this speed on, in points a second, the flick is what counts.
const FLICK: f32 = 350.0;

/// Left, top, width and height, in points of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Rect {
    pub fn around(mid: (f32, f32), size: (f32, f32)) -> Rect { Rect { x: mid.0 - size.0 / 2.0, y: mid.1 - size.1 / 2.0, w: size.0, h: size.1 } }
    pub fn mid(self) -> (f32, f32) { (self.x + self.w / 2.0, self.y + self.h / 2.0) }
    pub fn holds(self, at: (f32, f32)) -> bool { at.0 >= self.x && at.0 <= self.x + self.w && at.1 >= self.y && at.1 <= self.y + self.h }
    pub fn mix(self, to: Rect, t: f32) -> Rect { let m = |a: f32, b: f32| a + (b - a) * t; Rect { x: m(self.x, to.x), y: m(self.y, to.y), w: m(self.w, to.w), h: m(self.h, to.h) } }
    /// The same box made larger or smaller around its middle.
    pub fn scaled(self, k: f32) -> Rect { Rect::around(self.mid(), (self.w * k, self.h * k)) }
    /// How much of it is within `seen`, from 0 to 1.
    pub fn shown(self, seen: Rect) -> f32 {
        let w = ((self.x + self.w).min(seen.x + seen.w) - self.x.max(seen.x)).max(0.0);
        let h = ((self.y + self.h).min(seen.y + seen.h) - self.y.max(seen.y)).max(0.0);
        if self.w > 0.0 && self.h > 0.0 { w * h / (self.w * self.h) } else { 0.0 }
    }
    /// What is drawn of a picture that is fitted whole in this box.
    pub fn contained(self, ratio: f32) -> Rect {
        let w = self.w.min(self.h * ratio.max(0.01));
        Rect::around(self.mid(), (w, (w / ratio.max(0.01)).min(self.h)))
    }
}

/// Where a picture flies to on its way back, if its thumbnail is still to be seen.
pub fn home(bounds: Rect, mask: Rect) -> Option<Rect> { (bounds.shown(mask) >= 0.35).then_some(bounds) }

/// The window, and the middle of the part of it left for the picture.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stage { pub room: (f32, f32), pub mid: (f32, f32), pub size: (f32, f32) }
impl Stage {
    /// Air at the sides, above for whose it is and below for the names.
    pub fn of(room: (f32, f32)) -> Stage {
        let (side, top, bottom) = if tight(room.0) { (22.0, 74.0, 84.0) } else { (64.0, 64.0, 90.0) };
        let size = ((room.0 - side * 2.0).max(40.0), (room.1 - top - bottom).max(40.0));
        Stage { room, mid: (room.0 / 2.0, top + size.1 / 2.0), size }
    }
    /// As large as it fits, and never larger than it is.
    pub fn fitted(&self, natural: (f32, f32)) -> (f32, f32) {
        let ratio = (self.size.0 / natural.0.max(1.0)).min(self.size.1 / natural.1.max(1.0)).min(1.0);
        (natural.0 * ratio, natural.1 * ratio)
    }
}
/// The small chat and a narrow window.
pub fn tight(wide: f32) -> bool { wide < 560.0 }

/// How much closer it is and how far its middle is from the middle of its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight { pub scale: f32, pub x: f32, pub y: f32 }
impl Sight {
    pub const WHOLE: Sight = Sight { scale: 1.0, x: 0.0, y: 0.0 };
    /// Its edges never come inside the window while there is more of it outside.
    pub fn kept(self, stage: Stage, image: (f32, f32)) -> Sight {
        if self.scale <= 1.0 { return Sight::WHOLE; }
        let axis = |off: f32, long: f32, room: f32, mid: f32| if long <= room { 0.0 } else { off.clamp((room - long / 2.0 - mid).min(0.0), (long / 2.0 - mid).max(0.0)) };
        Sight { scale: self.scale, x: axis(self.x, image.0 * self.scale, stage.room.0, stage.mid.0), y: axis(self.y, image.1 * self.scale, stage.room.1, stage.mid.1) }
    }
    /// Closer or further with what is under the pointer staying there.
    pub fn to(self, scale: f32, at: (f32, f32), stage: Stage, image: (f32, f32)) -> Sight {
        let scale = scale.clamp(1.0, MOST);
        let (dx, dy, ratio) = (at.0 - stage.mid.0, at.1 - stage.mid.1, scale / self.scale);
        Sight { scale, x: dx - ratio * (dx - self.x), y: dy - ratio * (dy - self.y) }.kept(stage, image)
    }
}

/// The one `by` places away. There is no going round: past an end there is none.
pub fn neighbour(at: usize, by: i64, count: usize) -> Option<usize> {
    let to = at as i64 + by;
    (by != 0 && to >= 0 && to < count as i64).then_some(to as usize)
}
/// What is beyond an end gives only a third of what is pulled.
pub fn rubber(pos: f32, count: usize) -> f32 {
    let last = count.saturating_sub(1) as f32;
    if pos < 0.0 { pos * 0.3 } else if pos > last { last + (pos - last) * 0.3 } else { pos }
}
/// Which way a let go swipe goes: 1 to the next, -1 to the one before, 0 back where it was. `dx` is how far the hand went
/// (to the left is negative, and brings the next) and `speed` how fast it was going, in points a second.
pub fn swiped(dx: f32, speed: f32, wide: f32) -> i64 {
    let way = |v: f32| if v < 0.0 { 1 } else { -1 };
    if speed.abs() > FLICK {
        // A flick against what was pulled is a change of mind.
        return if speed * dx >= 0.0 || dx.abs() < 24.0 { way(speed) } else { 0 };
    }
    if dx.abs() > wide * FAR { way(dx) } else { 0 }
}
/// Whether a pull down lets go of the whole viewer.
pub fn pulled_away(dy: f32, speed: f32) -> bool { dy > 24.0 && speed > 650.0 || dy > 110.0 && speed > -200.0 }
/// The speed of the hand from its last places: seconds and points, the oldest first.
pub fn speed(samples: &[(f32, f32)]) -> f32 {
    let Some(&(now, here)) = samples.last() else { return 0.0 };
    let Some(&(then, there)) = samples.iter().find(|s| now - s.0 <= 0.09) else { return 0.0 };
    if now - then < 0.008 { 0.0 } else { (here - there) / (now - then) }
}

/// Where the row of names starts so that the current one is in sight: centred while they all fit, and else with the current
/// one in the middle without leaving a hole at either end. Gives the start of each, from the row's own start, and that shift.
pub fn row(widths: &[f32], at: usize, room: f32, gap: f32) -> (Vec<f32>, f32) {
    let mut starts = Vec::with_capacity(widths.len());
    let mut x = 0.0;
    for w in widths { starts.push(x); x += w + gap; }
    let all = (x - gap).max(0.0);
    let shift = if all <= room { (room - all) / 2.0 } else { (room / 2.0 - (starts.get(at).copied().unwrap_or(0.0) + widths.get(at).copied().unwrap_or(0.0) / 2.0)).clamp(room - all, 0.0) };
    (starts, shift)
}
/// The name of a tab, cut in the middle so that its end still tells them apart.
pub fn tab_name(path: &Path, tight: bool) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    crate::cards::files::middle(&name, if tight { 16 } else { 22 })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stage() -> Stage { Stage { room: (1000.0, 800.0), mid: (500.0, 400.0), size: (900.0, 700.0) } }
    #[test]
    fn it_fits_and_is_never_made_larger() {
        let s = Stage { size: (1000.0, 852.0), ..Stage::default() };
        assert_eq!(s.fitted((2000.0, 1000.0)), (1000.0, 500.0));
        assert_eq!(s.fitted((300.0, 200.0)), (300.0, 200.0));
        let wide = Stage::of((1180.0, 780.0));
        assert_eq!((wide.mid.0, wide.size), (590.0, (1052.0, 626.0)));
        assert!(Stage::of((420.0, 700.0)).size.0 > 370.0);
    }
    #[test]
    fn what_is_under_the_pointer_stays_there() {
        let (stage, image) = (stage(), (900.0, 700.0));
        let at = (650.0, 300.0);
        let s = Sight::WHOLE.to(3.0, at, stage, image);
        // The point of the picture under the pointer, before and after.
        let point = |s: Sight| ((at.0 - 500.0 - s.x) / s.scale, (at.1 - 400.0 - s.y) / s.scale);
        let (a, b) = (point(Sight::WHOLE), point(s));
        assert!((a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3);
        assert_eq!(s.to(0.2, at, stage, image), Sight::WHOLE);
        assert_eq!(s.to(99.0, at, stage, image).scale, MOST);
        assert_eq!(Sight { scale: 2.0, x: 9999.0, y: 0.0 }.kept(stage, image).x, 400.0);
        // Off the middle of the window, its far edge still reaches the window's.
        let high = Stage { mid: (500.0, 380.0), ..stage };
        assert_eq!(Sight { scale: 2.0, x: 0.0, y: 9999.0 }.kept(high, image).y, 320.0);
        assert_eq!(Sight { scale: 2.0, x: 0.0, y: -9999.0 }.kept(high, image).y, -280.0);
    }
    #[test]
    fn the_next_one_and_no_going_round() {
        assert_eq!((neighbour(0, 1, 3), neighbour(2, -1, 3), neighbour(0, -1, 3), neighbour(2, 1, 3), neighbour(0, 1, 1), neighbour(1, 0, 3)), (Some(1), Some(1), None, None, None, None));
        assert_eq!((rubber(1.4, 3), rubber(-1.0, 3), rubber(3.0, 3)), (1.4, -0.3, 2.3));
    }
    #[test]
    fn a_swipe_goes_by_how_far_or_how_fast() {
        assert_eq!((swiped(-40.0, -900.0, 1000.0), swiped(40.0, 900.0, 1000.0)), (1, -1));
        assert_eq!((swiped(-400.0, 0.0, 1000.0), swiped(400.0, -10.0, 1000.0)), (1, -1));
        assert_eq!((swiped(-100.0, -100.0, 1000.0), swiped(-400.0, 900.0, 1000.0), swiped(0.0, 0.0, 1000.0)), (0, 0, 0));
        assert_eq!((speed(&[(0.0, 0.0), (0.5, 10.0), (0.55, 60.0)]).round(), speed(&[(1.0, 5.0)])), (1000.0, 0.0));
        assert!(pulled_away(140.0, 0.0) && pulled_away(40.0, 900.0) && !pulled_away(60.0, 100.0) && !pulled_away(150.0, -600.0));
    }
    #[test]
    fn it_returns_to_a_thumbnail_that_is_seen() {
        let chat = Rect { x: 0.0, y: 100.0, w: 500.0, h: 500.0 };
        let here = Rect { x: 40.0, y: 200.0, w: 200.0, h: 150.0 };
        assert_eq!(home(here, chat), Some(here));
        // Mostly scrolled under the header, or out altogether.
        assert_eq!(home(Rect { y: 0.0, ..here }, chat), None);
        assert_eq!(home(Rect { y: 900.0, ..here }, chat), None);
        assert_eq!(Rect { x: 0.0, y: 0.0, w: 160.0, h: 74.0 }.contained(1.0), Rect { x: 43.0, y: 0.0, w: 74.0, h: 74.0 });
        assert_eq!(here.mix(chat, 0.0), here);
        assert_eq!(here.mix(chat, 1.0), chat);
    }
    #[test]
    fn the_names_keep_the_current_one_in_sight() {
        assert_eq!(row(&[100.0, 100.0], 0, 400.0, 10.0), (vec![0.0, 110.0], 95.0));
        let wide = [100.0; 6];
        assert_eq!(row(&wide, 0, 300.0, 10.0).1, 0.0);
        assert_eq!(row(&wide, 5, 300.0, 10.0).1, 300.0 - 650.0);
        assert_eq!(row(&wide, 2, 300.0, 10.0).1, 150.0 - 270.0);
        assert_eq!(tab_name(Path::new("/a/sidebar-fade-at-top-dark.png"), true), "sidebar…dark.png");
        assert_eq!(tab_name(Path::new("/a/foto.png"), false), "foto.png");
    }
}
