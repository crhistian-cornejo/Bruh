//! Where Bruh rests, his tab and the sizes of both, in screen units with the origin at the top left. It is Placement.swift and
//! Hideout.swift with `y` turned over: Cocoa counts from the bottom.

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Rect {
    pub fn right(&self) -> f32 { self.x + self.w }
    pub fn bottom(&self) -> f32 { self.y + self.h }
    pub fn mid(&self) -> (f32, f32) { (self.x + self.w / 2.0, self.y + self.h / 2.0) }
    pub fn has(&self, p: (f32, f32)) -> bool { p.0 >= self.x && p.0 < self.right() && p.1 >= self.y && p.1 < self.bottom() }
    pub fn union(&self, o: Rect) -> Rect { let (x, y) = (self.x.min(o.x), self.y.min(o.y)); Rect { x, y, w: self.right().max(o.right()) - x, h: self.bottom().max(o.bottom()) - y } }
    pub fn grown(&self, dx: f32, dy: f32) -> Rect { Rect { x: self.x - dx, y: self.y - dy, w: self.w + dx * 2.0, h: self.h + dy * 2.0 } }
    pub fn toward(&self, to: Rect, t: f32) -> Rect { let m = |a: f32, b: f32| a + (b - a) * t; Rect { x: m(self.x, to.x), y: m(self.y, to.y), w: m(self.w, to.w), h: m(self.h, to.h) } }
}

/// A screen: all of it, what is left without the menu bar, the notch and the Dock, how many units a point takes and where he
/// stands at the bottom: the very end on the Mac, under the Dock, and the top of the taskbar on Windows while it is there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Screen { pub full: Rect, pub usable: Rect, pub unit: f32, pub floor: f32 }
impl Screen {
    pub fn new(full: Rect, usable: Rect, unit: f32) -> Screen { Screen { full, usable, unit, floor: full.bottom() } }
    /// The same screen, wherever the floor is now.
    pub fn same(&self, o: &Screen) -> bool { (self.full, self.usable, self.unit) == (o.full, o.usable, o.unit) }
}
/// Where he stands with these taskbars. Only one along the bottom holds him; one that is put away leaves a couple of pixels, and
/// behind an app that fills the screen there is none to see.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn floor(full: Rect, bars: &[Rect], covered: bool, unit: f32) -> f32 {
    let top = bars.iter().filter(|b| b.w > b.h && b.x < full.right() && b.right() > full.x && b.y > full.mid().1).map(|b| b.y).fold(full.bottom(), f32::min);
    if covered || full.bottom() - top <= 4.0 * unit { full.bottom() } else { top }
}
/// The screen under a point, or the first one.
pub fn under(screens: &[Screen], p: (f32, f32)) -> Option<Screen> { screens.iter().find(|s| s.full.has(p)).or(screens.first()).copied() }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Perch { Left, Top, #[default] Bottom, Right, Free }
pub const EDGES: [Perch; 4] = [Perch::Left, Perch::Top, Perch::Bottom, Perch::Right];
impl Perch {
    pub fn key(self) -> &'static str { match self { Perch::Left => "left", Perch::Top => "top", Perch::Bottom => "bottom", Perch::Right => "right", Perch::Free => "free" } }
    pub fn from(key: &str) -> Option<Perch> { [Perch::Left, Perch::Top, Perch::Bottom, Perch::Right, Perch::Free].into_iter().find(|p| p.key() == key) }
    pub fn title(self) -> &'static str { match self { Perch::Left => t!("Izquierda"), Perch::Top => t!("Arriba"), Perch::Bottom => t!("Abajo"), Perch::Right => t!("Derecha"), Perch::Free => t!("Libre") } }
    pub fn figure(self) -> bruh_figure::Perch { match self { Perch::Left => bruh_figure::Perch::Left, Perch::Top => bruh_figure::Perch::Top, Perch::Bottom => bruh_figure::Perch::Bottom, Perch::Right => bruh_figure::Perch::Right, Perch::Free => bruh_figure::Perch::Free } }
    /// Height of the head's centre above the window's base, in points at normal size.
    pub fn head_height(self, morph: f32) -> f32 { BASE.1 * (0.53 - morph * (5.0 + self.figure().sphere_rest()) / 168.0 - self.figure().lift() / 168.0) }
}

pub const SIZES: [(f32, &str, &str); 5] = [(0.5, mark!("Mini"), "M"), (0.7, mark!("Pequeño"), "P"), (1.0, mark!("Normal"), "N"), (1.4, mark!("Grande"), "G"), (1.8, mark!("Enorme"), "E")];
pub fn size_of(v: f64) -> f32 { SIZES.iter().map(|s| s.0).find(|s| (*s as f64 - v).abs() < 0.01).unwrap_or(1.0) }

/// Width and height of his window at normal size.
pub const BASE: (f32, f32) = (208.0, 218.0);
const MARGIN: f32 = 12.0;
/// Distance to an edge at which the avatar sticks to it.
pub const PULL: f32 = 32.0;

/// `along` and `height` go from 0 to 1: left to right and bottom to top.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placement { pub perch: Perch, pub along: f32, pub height: f32, pub size: f32 }
impl Default for Placement { fn default() -> Self { Placement { perch: Perch::Bottom, along: 1.0, height: 0.5, size: 1.0 } } }
impl Placement {
    pub fn extent(&self, unit: f32) -> (f32, f32) { ((BASE.0 * self.size).round() * unit, (BASE.1 * self.size).round() * unit) }
    /// Where the left of the window may go, and from which top (at height 0) and how far up it may go.
    fn ranges(&self, usable: Rect, unit: f32) -> ((f32, f32), (f32, f32)) {
        let (w, h) = self.extent(unit);
        let inset = if self.perch == Perch::Free { 0.0 } else { MARGIN * unit };
        let (left, right) = (usable.x + inset, usable.right() - inset - w);
        ((left, (right - left).max(0.0)), (usable.bottom() - h, (usable.h - h).max(0.0)))
    }
    pub fn frame(&self, screen: Screen) -> Rect {
        let (w, h) = self.extent(screen.unit);
        let ((left, wide), (low, tall)) = self.ranges(screen.usable, screen.unit);
        let (mut x, mut y) = (left + wide * self.along.clamp(0.0, 1.0), low - tall * self.height.clamp(0.0, 1.0));
        match self.perch {
            Perch::Left => x = screen.usable.x,
            Perch::Right => x = screen.usable.right() - w,
            Perch::Top => y = screen.usable.y,
            Perch::Bottom => y = screen.floor - h,
            Perch::Free => {}
        }
        Rect { x: x.round(), y: y.round(), w, h }
    }
    /// Stays where it was dropped, or sticks to an edge when close to it.
    pub fn dropped(&self, rect: Rect, screen: Screen) -> Placement {
        let u = screen.usable;
        let gaps = [(Perch::Bottom, u.bottom() - rect.bottom()), (Perch::Top, rect.y - u.y), (Perch::Left, rect.x - u.x), (Perch::Right, u.right() - rect.right())];
        let closest = gaps.into_iter().reduce(|a, b| if b.1 < a.1 { b } else { a }).unwrap_or((Perch::Free, f32::MAX));
        let mut out = *self;
        out.perch = if closest.1 <= PULL * screen.unit { closest.0 } else { Perch::Free };
        let ((left, wide), (low, tall)) = out.ranges(u, screen.unit);
        out.along = if wide > 0.0 { ((rect.x - left) / wide).clamp(0.0, 1.0) } else { 0.0 };
        out.height = if tall > 0.0 { ((low - rect.y) / tall).clamp(0.0, 1.0) } else { 0.0 };
        out
    }
    /// The middle of his head, for a window at `frame`.
    pub fn head(&self, frame: Rect, morph: f32, unit: f32) -> (f32, f32) { (frame.x + frame.w / 2.0, frame.bottom() - self.size * unit * self.perch.head_height(morph)) }
}

/// Only the figure takes clicks: the rest of the window belongs to the app behind it. `p` and `frame` in the same units.
pub fn covers(p: (f32, f32), frame: Rect, perch: Perch, morph: f32) -> bool {
    // In points of the window at normal size, from its bottom.
    let scale = frame.w / BASE.0;
    let (x, y) = ((p.0 - frame.x - frame.w / 2.0) / scale, (frame.bottom() - p.1) / scale);
    let head = perch.head_height(morph);
    x.hypot(y - head) < 70.0 || morph < 0.5 && x.abs() < 88.0 && y > 14.0 && y < head - 26.0
}

/// A caress: the hand that goes to and fro over his head.
#[derive(Default)]
pub struct Caress { last: Option<(f32, f32)>, strokes: f32 }
impl Caress {
    /// `p` and `head` in points. `true` when it was enough to be one.
    pub fn stroke(&mut self, p: (f32, f32), head: (f32, f32), width: f32, busy: bool) -> bool {
        if (p.0 - head.0).hypot(p.1 - head.1) >= width * 0.27 { *self = Caress::default(); return false; }
        let before = self.last.replace(p);
        let Some(before) = before.filter(|_| !busy) else { return false };
        self.strokes += (p.0 - before.0).hypot(p.1 - before.1).min(8.0);
        if self.strokes < 118.0 { return false; }
        self.strokes = 0.0;
        true
    }
    pub fn forget(&mut self) { *self = Caress::default() }
}

/// The resting place of the side tab: an edge and a height from 0 to 1, bottom to top.
pub const TAB: (f32, f32) = (46.0, 112.0);
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TabSpot { pub left: bool, pub height: f32 }
impl Default for TabSpot { fn default() -> Self { TabSpot { left: false, height: 0.5 } } }
impl TabSpot {
    /// The closest edge to a point, at its height.
    pub fn near(p: (f32, f32), screen: Screen) -> TabSpot {
        let (u, tall) = (screen.usable, TAB.1 * screen.unit);
        let room = u.h - tall;
        TabSpot { left: p.0 < u.x + u.w / 2.0, height: if room > 0.0 { ((u.bottom() - p.1 - tall / 2.0) / room).clamp(0.0, 1.0) } else { 0.0 } }
    }
    pub fn frame(&self, screen: Screen) -> Rect {
        let (u, w, h) = (screen.usable, TAB.0 * screen.unit, TAB.1 * screen.unit);
        let x = if self.left { u.x } else { u.right() - w };
        Rect { x, y: (u.bottom() - (u.h - h).max(0.0) * self.height - h).round(), w, h }
    }
    /// The middle of the hiding place, where the characters run to.
    pub fn shelter(&self, screen: Screen) -> (f32, f32) {
        let r = self.frame(screen);
        (if self.left { r.x + 9.0 * screen.unit } else { r.right() - 9.0 * screen.unit }, r.y + r.h / 2.0)
    }
}

/// The panel of the trip: the figure and the destination, with room around.
pub fn trip_area(figure: Rect, goal: (f32, f32), unit: f32) -> Rect { figure.union(Rect { x: goal.0 - 20.0 * unit, y: goal.1 - 40.0 * unit, w: 40.0 * unit, h: 80.0 * unit }).grown(70.0 * unit, 90.0 * unit) }

#[cfg(test)]
mod tests {
    use super::*;
    fn screen() -> Screen { Screen::new(Rect { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 }, Rect { x: 0.0, y: 32.0, w: 1440.0, h: 800.0 }, 1.0) }
    #[test]
    fn he_rests_on_the_edges() {
        let mut p = Placement::default();
        assert_eq!(p.frame(screen()), Rect { x: 1440.0 - 12.0 - 208.0, y: 900.0 - 218.0, w: 208.0, h: 218.0 });
        p.perch = Perch::Top;
        p.along = 0.0;
        assert_eq!(p.frame(screen()), Rect { x: 12.0, y: 32.0, w: 208.0, h: 218.0 });
        p.perch = Perch::Right;
        p.height = 1.0;
        assert_eq!(p.frame(screen()), Rect { x: 1232.0, y: 32.0, w: 208.0, h: 218.0 });
        p.size = 0.5;
        assert_eq!(p.extent(2.0), (208.0, 218.0));
    }
    #[test]
    fn he_stands_on_the_taskbar_only_along_the_bottom() {
        let full = Rect { x: 0.0, y: 0.0, w: 1920.0, h: 1080.0 };
        let bar = |x, y, w, h| Rect { x, y, w, h };
        let on = |b: Rect| floor(full, &[b], false, 1.0);
        assert_eq!(on(bar(0.0, 1032.0, 1920.0, 48.0)), 1032.0);
        // On its way down, and put away.
        assert_eq!((on(bar(0.0, 1060.0, 1920.0, 48.0)), on(bar(0.0, 1078.0, 1920.0, 48.0))), (1060.0, 1080.0));
        // Above, at a side, or on another screen.
        assert_eq!((on(bar(0.0, 0.0, 1920.0, 48.0)), on(bar(0.0, 0.0, 62.0, 1080.0)), on(bar(1920.0, 1032.0, 1920.0, 48.0))), (1080.0, 1080.0, 1080.0));
        assert_eq!(floor(full, &[bar(0.0, 1032.0, 1920.0, 48.0)], true, 1.0), 1080.0);
        let mut screen = Screen::new(full, full, 1.0);
        screen.floor = 1032.0;
        assert_eq!(Placement::default().frame(screen).bottom(), 1032.0);
    }
    #[test]
    fn a_drop_sticks_only_near_an_edge() {
        let p = Placement::default();
        let near = p.dropped(Rect { x: 20.0, y: 300.0, w: 208.0, h: 218.0 }, screen());
        assert_eq!(near.perch, Perch::Left);
        let free = p.dropped(Rect { x: 500.0, y: 300.0, w: 208.0, h: 218.0 }, screen());
        assert_eq!(free.perch, Perch::Free);
        let back = free.frame(screen());
        assert!((back.x - 500.0).abs() <= 1.0 && (back.y - 300.0).abs() <= 1.0, "{back:?}");
    }
    #[test]
    fn heads_are_at_the_height_of_swift() {
        assert!((Perch::Bottom.head_height(0.0) - 218.0 * 0.53).abs() < 1e-3);
        assert!((Perch::Bottom.head_height(1.0) - 218.0 * (0.53 - 34.0 / 168.0)).abs() < 1e-3);
        assert!((Perch::Top.head_height(0.0) - 218.0 * (0.53 + 16.0 / 168.0)).abs() < 1e-3);
    }
    #[test]
    fn only_the_figure_takes_clicks() {
        let f = Rect { x: 0.0, y: 0.0, w: 208.0, h: 218.0 };
        let head = 218.0 - Perch::Bottom.head_height(0.0);
        assert!(covers((104.0, head), f, Perch::Bottom, 0.0));
        assert!(covers((40.0, 180.0), f, Perch::Bottom, 0.0));
        assert!(!covers((5.0, 5.0), f, Perch::Bottom, 0.0));
        assert!(!covers((40.0, 200.0), f, Perch::Bottom, 1.0));
    }
    #[test]
    fn a_caress_takes_some_way() {
        let mut c = Caress::default();
        let mut got = 0;
        for i in 0..40 { if c.stroke((100.0 + if i % 2 == 0 { 0.0 } else { 20.0 }, 100.0), (110.0, 100.0), 208.0, false) { got += 1 } }
        assert_eq!(got, 2);
        assert!(!c.stroke((400.0, 100.0), (110.0, 100.0), 208.0, false));
    }
    #[test]
    fn the_tab_keeps_to_the_closest_edge() {
        let spot = TabSpot::near((100.0, 432.0), screen());
        assert!(spot.left && (spot.height - 0.5).abs() < 1e-3, "{spot:?}");
        assert_eq!(spot.frame(screen()), Rect { x: 0.0, y: 376.0, w: 46.0, h: 112.0 });
        assert_eq!(TabSpot { left: false, height: 0.0 }.frame(screen()).bottom(), 832.0);
    }
}
