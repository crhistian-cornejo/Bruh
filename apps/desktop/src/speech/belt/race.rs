//! What is seen while a command takes long: Bruh runs over what is typed in a terminal, in the window where the code goes. It jumps by
//! itself; whoever presses there jumps for it, until they leave it alone. Nothing of it depends on the command, that ends when it ends.
use crate::{crew::avatar::{self, Drawn}, look::*};
use gpui::{prelude::*, *};
use std::{cell::RefCell, rc::Rc, sync::atomic::{AtomicU32, Ordering}, time::Instant};

/// A command that has gone on for this long, in seconds, is one that is waited for.
pub(super) const LONG: f64 = 8.0;
/// Where the ground is, from the foot; where Bruh runs, from the left; and how big it is.
const GROUND: f32 = 46.0;
const PLACE: f32 = 84.0;
const SIDE: f32 = 40.0;
/// The half of it that can be hit: less than what is seen, so that nobody loses by an ear.
const BODY: f32 = 13.0;
const PULL: f32 = 1250.0;
const LEAP: f32 = 430.0;
/// How long a jump lasts.
const AIR: f32 = 2.0 * LEAP / PULL;
/// How fast it goes by itself, and the most it gets to with somebody.
const PACE: (f32, f32) = (165.0, 320.0);
/// After this long with nobody pressing it goes by itself again.
const ALONE: f32 = 5.0;
const DIZZY: f32 = 0.9;
/// How many points of the way are a metre.
const METRE: f32 = 12.0;
const SIGNS: [&str; 8] = [">_", "{}", "&&", ";", "</>", "||", "#!", "*"];
/// The best of today: it is only company, so it is not kept.
static BEST: AtomicU32 = AtomicU32::new(0);

struct Block { x: f32, wide: f32, high: f32, sign: &'static str }
pub(super) struct Race {
    wide: f32, now: f32, seen: Option<Instant>, way: f32, pace: f32, up: f32, rise: f32,
    /// How flat it is, from the last fall.
    flat: f32,
    blocks: Vec<Block>, dust: Vec<(f32, f32)>, luck: u32,
    /// When somebody last pressed, and where they took it.
    hand: Option<(f32, f32)>, dizzy: f32,
}
impl Race {
    pub fn new() -> Race { Race { wide: 600.0, now: 0.0, seen: None, way: 0.0, pace: PACE.0, up: 0.0, rise: 0.0, flat: 0.0, blocks: vec![], dust: vec![], luck: 0x9e37_79b9, hand: None, dizzy: 0.0 } }
    fn chance(&mut self) -> f32 { self.luck ^= self.luck << 13; self.luck ^= self.luck >> 17; self.luck ^= self.luck << 5; (self.luck % 1000) as f32 / 1000.0 }
    fn leap(&mut self) { if self.up <= 0.0 && self.dizzy <= 0.0 { self.rise = LEAP; self.dust.push((PLACE - 8.0, 0.0)); } }
    /// Somebody jumps: from then on it is theirs, and their metres count from there.
    pub fn press(&mut self) {
        self.hand = Some((self.now, self.hand.map_or(self.way, |h| h.1)));
        self.leap();
    }
    /// The metres of whoever plays.
    fn metres(&self) -> Option<u32> { self.hand.map(|(_, from)| ((self.way - from) / METRE) as u32) }
    fn advance(&mut self, seconds: f32) {
        let mut left = seconds;
        while left > 0.0 { let dt = left.min(1.0 / 120.0); left -= dt; self.step(dt); }
    }
    fn step(&mut self, dt: f32) {
        self.now += dt;
        if self.hand.is_some_and(|(at, _)| self.now - at > ALONE) { self.hand = None; }
        self.dizzy = (self.dizzy - dt).max(0.0);
        let goal = if self.dizzy > 0.0 { 0.0 } else if let Some((_, from)) = self.hand { (PACE.0 + (self.way - from) * 0.02).min(PACE.1) } else { PACE.0 };
        self.pace += (goal - self.pace) * (dt * if goal == 0.0 { 9.0 } else { 3.0 }).min(1.0);
        let gone = self.pace * dt;
        self.way += gone;
        for b in &mut self.blocks { b.x -= gone; }
        for d in &mut self.dust { d.0 -= gone; d.1 += dt; }
        self.blocks.retain(|b| b.x + b.wide > -10.0);
        self.dust.retain(|d| d.1 < 0.45);
        // The next one leaves room to come down and to see it.
        let (last, room) = (self.blocks.last().map_or(self.wide * 0.6, |b| b.x + b.wide), self.pace.max(PACE.0) * AIR + 110.0);
        if last < self.wide + 20.0 {
            let (far, which, tall) = (self.chance() * 230.0, self.chance(), self.chance());
            let sign = SIGNS[(which * SIGNS.len() as f32) as usize % SIGNS.len()];
            // The first is there from the start, so that what it runs from is seen at once.
            let x = if self.blocks.is_empty() && self.way < 20.0 { self.wide * 0.72 } else { (last + room + far).max(self.wide + 20.0) };
            self.blocks.push(Block { x, wide: 14.0 + 9.0 * sign.len() as f32, high: 21.0 + 9.0 * tall, sign });
        }
        // By itself it jumps when the middle of the jump falls on the middle of what comes.
        if self.hand.is_none() && let Some(b) = self.blocks.iter().find(|b| b.x + b.wide > PLACE - BODY) && b.x + b.wide / 2.0 - PLACE <= self.pace * AIR / 2.0 && b.x > PLACE { self.leap(); }
        let was = self.up;
        self.rise -= PULL * dt;
        self.up = (self.up + self.rise * dt).max(0.0);
        if self.up == 0.0 { if was > 0.0 { self.flat = 1.0; self.dust.push((PLACE - 6.0, 0.0)); } self.rise = 0.0; }
        self.flat = (self.flat - dt * 6.0).max(0.0);
        if self.dizzy <= 0.0 && self.blocks.iter().any(|b| b.x < PLACE + BODY && b.x + b.wide > PLACE - BODY && self.up < b.high - 3.0) { self.hit(); }
    }
    /// It ran into one: that one goes, and the count begins again.
    fn hit(&mut self) {
        if let Some(m) = self.metres() { BEST.fetch_max(m, Ordering::Relaxed); }
        self.dizzy = DIZZY;
        self.blocks.retain(|b| b.x > PLACE + BODY + 60.0);
        if let Some(h) = &mut self.hand { h.1 = self.way; }
    }
}

/// How the mascot looks, running and after a fall.
pub(super) struct Faces { pub runs: Drawn, pub fell: Drawn }
/// Bruh as in its emblem, looking where it goes.
pub(super) fn bruh() -> usize { avatar::dressed(1, avatar::SHAPES.len(), 12) }

/// `name` is the command when its own row is not the one over it, or nothing; `since`, when it began, in the clock of the steps.
pub(super) fn view(race: &Rc<RefCell<Race>>, faces: Faces, name: String, since: f64, light: Hsla, l: Look) -> impl IntoElement {
    let (race, pressed) = (race.clone(), race.clone());
    div().id("race").size_full().cursor_pointer().on_mouse_down(MouseButton::Left, move |_, _, cx| { cx.stop_propagation(); pressed.borrow_mut().press(); })
        .aria_label(t!("Saltar"))
        .child(canvas(|_, _, _| {}, move |b, _, window, cx| bruh_ui::spark::paint(b, window, cx, move |b, window, cx| {
            let mut r = race.borrow_mut();
            // Whoever waits for a command has their hands off the computer: that does not stop it, it only goes with fewer drawings.
            let front = avatar::in_front(window) && (r.hand.is_some() || !bruh_ui::beat::saving());
            let rate = if r.hand.is_none() && bruh_ui::beat::resting() { 30 } else { 60 };
            let gone = r.seen.replace(Instant::now()).map_or(0.0, |at| at.elapsed().as_secs_f32());
            r.wide = f32::from(b.size.width);
            if front { r.advance(gone.min(0.05)); }
            window.with_content_mask(Some(ContentMask { bounds: b }), |window| r.draw(b, &faces, &name, since, light, &l, window, cx));
            // Behind other windows, or with little battery, it waits where it was.
            if front { bruh_ui::beat::pace(rate, window, cx) } else { bruh_ui::beat::later(2.0, window, cx) }
        })).size_full())
}
/// «1:12», or «1:02:40».
fn clock(seconds: f64) -> String { let s = seconds.max(0.0) as u64; if s < 3600 { format!("{}:{:02}", s / 60, s % 60) } else { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } }

impl Race {
    #[allow(clippy::too_many_arguments)]
    fn draw(&self, b: Bounds<Pixels>, faces: &Faces, name: &str, since: f64, light: Hsla, l: &Look, window: &mut Window, cx: &mut App) {
        let (w, h, ink) = (f32::from(b.size.width), f32::from(b.size.height), l.ink);
        let floor = h - GROUND;
        let at = |x: f32, y: f32| b.origin + point(px(x), px(y));
        let spot = |x: f32, y: f32, w: f32, h: f32| Bounds::new(at(x, y), size(px(w), px(h)));
        // The light of the code, lying on the horizon.
        bruh_ui::components::band(b, floor - 6.0, 0.0, 0.8, self.now * 0.6, (150.0, 7.0), light, window);
        // Two lines of hills, that go slower the farther they are.
        for (far, high, slow, strong) in [(0.012, 30.0, 0.12, 0.03), (0.019, 17.0, 0.3, 0.045)] {
            let mut path = PathBuilder::fill();
            path.move_to(at(0.0, floor));
            let hill = |x: f32| { let u = (x + self.way * slow) * far; floor - high * (1.25 + 0.6 * u.sin() + 0.4 * (u * 2.3 + 1.0).sin()) };
            let mut x = 0.0;
            while x < w { path.line_to(at(x, hill(x))); x += 6.0; }
            path.line_to(at(w, hill(w)));
            path.line_to(at(w, floor));
            path.close();
            if let Ok(path) = path.build() { window.paint_path(path, ink.opacity(strong)); }
        }
        window.paint_quad(fill(spot(0.0, floor, w, 1.0), ink.opacity(0.16)));
        // What tells that the ground moves.
        let mut x = -(self.way % 74.0);
        while x < w { window.paint_quad(fill(spot(x, floor + 9.0, 16.0, 2.0), ink.opacity(0.10)).corner_radii(px(1.0))); window.paint_quad(fill(spot(x + 41.0, floor + 19.0, 7.0, 2.0), ink.opacity(0.07)).corner_radii(px(1.0))); x += 74.0; }
        let write = |words: String, tall: f32, ink: Hsla, mono: bool, window: &mut Window| {
            let font = Font { weight: FontWeight::MEDIUM, ..if mono { font(crate::cards::code::mono()) } else { window.text_style().font() } };
            let run = TextRun { len: words.len(), font, color: ink, background_color: None, underline: None, strikethrough: None };
            window.text_system().shape_line(words.into(), px(tall), &[run], None)
        };
        for k in &self.blocks {
            let key = spot(k.x, floor - k.high, k.wide, k.high + 1.0);
            let round = Corners { top_left: px(7.0), top_right: px(7.0), bottom_left: px(2.0), bottom_right: px(2.0) };
            window.paint_quad(quad(key, round, l.sheet, px(1.0), ink.opacity(0.26), BorderStyle::default()));
            window.paint_quad(quad(key, round, ink.opacity(0.06), px(0.0), transparent_black(), BorderStyle::default()));
            let line = write(k.sign.to_owned(), 12.5, ink.opacity(0.8), true, window);
            let _ = line.paint(at(k.x + (k.wide - f32::from(line.width)) / 2.0, floor - k.high / 2.0 - 8.0), px(16.0), TextAlign::Left, None, window, cx);
        }
        for (x, age) in &self.dust {
            let t = age / 0.45;
            for (n, side) in [-1.0f32, 0.2, 1.0].iter().enumerate() { let r = (2.0 + n as f32 * 0.6) * (1.0 + t); window.paint_quad(fill(spot(x + side * 9.0 * t - r, floor - 3.0 - r - 7.0 * t * (1.0 - side.abs() * 0.4), r * 2.0, r * 2.0), ink.opacity(0.16 * (1.0 - t))).corner_radii(px(r))); }
        }
        // It runs in little hops, comes down flat and goes up long.
        let step = if self.up > 0.0 || self.dizzy > 0.0 { 0.0 } else { (self.way / 21.0).sin().abs() };
        let long = (self.rise / LEAP).clamp(-0.6, 1.0) * if self.up > 0.0 { 0.1 } else { 0.0 };
        let flat = self.flat * 0.16 + (1.0 - step) * if self.up > 0.0 || self.dizzy > 0.0 { 0.0 } else { 0.05 };
        let (wx, hy) = (1.0 + flat - long * 0.6, 1.0 - flat + long);
        let shake = if self.dizzy > 0.0 { (self.now * 42.0).sin() * 4.0 * self.dizzy / DIZZY } else { 0.0 };
        let shade = (1.0 - self.up / 130.0).max(0.4);
        window.paint_quad(fill(spot(PLACE - 14.0 * shade, floor - 1.5, 28.0 * shade, 4.0), ink.opacity(0.16 * shade)).corner_radii(px(2.0)));
        // Its head ends a little before its picture does.
        let place = avatar::around(point(px(0.0), px(0.0)), SIDE).size.width * 1.0;
        let (wide, tall) = (place * wx, place * hy);
        let foot = floor + 5.0 - self.up - step * 4.0;
        let face = Bounds::new(at(PLACE + shake, foot) - point(wide / 2.0, tall), size(wide, tall));
        (if self.dizzy > 0.0 { &faces.fell } else { &faces.runs })(face, window, cx);

        // How long it has been, and how far whoever plays has gone.
        let time = write([name, &clock(bruh_core::model::now() - since)].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" · "), 12.0, l.soft, false, window);
        let _ = time.paint(at(w - 13.0 - f32::from(time.width), 10.0), px(16.0), TextAlign::Left, None, window, cx);
        let best = BEST.load(Ordering::Relaxed);
        let said = match self.metres() {
            Some(m) if best > 0 => tf!("{m} m · récord {best} m", m = m, best = best.max(m)),
            Some(m) => format!("{m} m"),
            None => t!("Clic para saltar").to_owned(),
        };
        let said = write(said, 12.0, if self.hand.is_some() { l.ink } else { l.faint }, false, window);
        let _ = said.paint(at(13.0, 10.0), px(16.0), TextAlign::Left, None, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{ALONE, DIZZY, PLACE, Race, clock};
    fn at(wide: f32) -> Race { Race { wide, ..Race::new() } }
    #[test]
    fn by_itself_it_never_falls() {
        for (wide, rate) in [(300.0, 60.0), (620.0, 60.0), (1100.0, 24.0)] {
            let mut r = at(wide);
            let mut jumps = 0;
            for _ in 0..(600.0 * rate) as usize { let low = r.up; r.advance(1.0 / rate); jumps += (low == 0.0 && r.up > 0.0) as usize; assert!(r.dizzy == 0.0, "it fell at {} with {wide}", r.now); }
            assert!(jumps > 100 && r.blocks.len() < 12, "{jumps}");
            assert!(r.blocks.windows(2).all(|b| b[1].x > b[0].x + b[0].wide + 100.0), "one over another");
        }
    }
    #[test]
    fn whoever_presses_has_it_until_they_leave_it() {
        let mut r = at(620.0);
        r.advance(1.0 / 60.0);
        // The first is in sight from the start, and it is only one.
        assert!(r.blocks[0].x < 620.0 && r.blocks[1..].iter().all(|b| b.x > 620.0));
        r.advance(1.0);
        assert_eq!(r.metres(), None);
        r.press();
        assert!(r.metres() == Some(0) && r.rise > 0.0);
        r.advance(0.3);
        // In the air there is no other jump.
        let rise = r.rise;
        r.press();
        assert_eq!(r.rise, rise);
        r.blocks.clear();
        while r.dizzy == 0.0 && r.hand.is_some() { r.advance(1.0 / 60.0); }
        // Nobody jumped: it falls, and what is before it leaves room to begin again.
        assert!(r.dizzy > DIZZY - 0.03 && r.metres() == Some(0) && r.blocks.iter().all(|b| b.x > PLACE + 60.0));
        r.advance(ALONE);
        assert!(r.hand.is_none() && r.pace > 100.0);
    }
    #[test]
    fn the_time_is_told_as_a_clock() { assert_eq!((clock(72.4), clock(3760.0), clock(-1.0)), ("1:12".into(), "1:02:40".into(), "0:00".into())); }
}
