//! Bruh's own pointer. Here is where it goes, when it leaves and whether the user pressed what it shows; the window draws it.
use crate::platform::{Platform, Point, Rect};
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// What the window has to draw.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase", tag = "cue")]
pub enum Cue {
    /// The pointer goes to `rect` along `way`, in `trip` seconds. With `ring` it goes around it, and `note` says what to do there.
    Go { rect: Bounds, note: String, ring: bool, trip: f64 },
    /// What it shows moved.
    Move { rect: Bounds },
    /// Bruh presses, or the user did.
    Press,
    /// Goes back into him.
    Leave,
    /// Words over the screen, as on a pane of glass.
    Write { text: String, seconds: f64 },
    /// What he is looking at while he thinks. Empty when he finished.
    Looking { text: String },
}
/// A place, as it travels to the window.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
impl From<Rect> for Bounds {
    fn from(r: Rect) -> Self {
        Self { x: r.x, y: r.y, w: r.w, h: r.h }
    }
}
pub type Show = Arc<dyn Fn(Cue) + Send + Sync>;
/// Where the thing is now, or nothing when it is gone.
pub type Follow = Arc<dyn Fn() -> Option<Rect> + Send + Sync>;
pub type Pressed = Box<dyn FnOnce() + Send>;

/// How long the trip takes to be seen.
pub const TRIP: f64 = 0.62;
/// A soft curve, as a hand would move.
pub fn way(a: Point, b: Point, t: f64) -> Point {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let far = dx.hypot(dy);
    let bend = (far * 0.18).min(90.0) / far.max(1.0);
    let (mx, my, s) = ((a.x + b.x) / 2.0 - dy * bend, (a.y + b.y) / 2.0 + dx * bend, 1.0 - t);
    Point { x: s * s * a.x + 2.0 * s * t * mx + t * t * b.x, y: s * s * a.y + 2.0 * s * t * my + t * t * b.y }
}
/// With a note the tip stays at the edge, so that it does not cover what it shows. To press, it goes to the middle.
pub fn tip(rect: Rect, beside: bool) -> Point {
    if beside { Point { x: rect.middle().x + (rect.w * 0.34).min(60.0), y: rect.bottom() - (rect.h * 0.15).min(5.0) } } else { rect.middle() }
}
/// The ring: never smaller than a finger, never out of the screen.
pub fn ring(rect: Rect, screen: Rect) -> Rect {
    let grown = rect.grown(7f64.max((34.0 - rect.w) / 2.0), 6f64.max((30.0 - rect.h) / 2.0));
    grown.shared(&screen.grown(-3.0, -3.0)).unwrap_or(rect)
}
/// The note goes under the thing, or over it when there is no room.
pub fn note(ring: Rect, screen: Rect, width: f64, height: f64) -> Point {
    let below = ring.bottom() + 30.0 + height < screen.bottom();
    let x = (ring.middle().x - width / 2.0 + 14.0).max(screen.x + 12.0).min((screen.right() - width - 12.0).max(screen.x + 12.0));
    Point { x, y: if below { ring.bottom() + 26.0 } else { (ring.y - 14.0 - height).max(screen.y + 12.0) } }
}

struct State {
    os: Arc<dyn Platform>,
    show: Show,
    round: AtomicU64,
    shown: Mutex<bool>,
    /// 1 in the app. 0 in the tests, and close to it when the user asked for less motion.
    pace: f64,
}
#[derive(Clone)]
pub struct Pointer(Arc<State>);
impl Pointer {
    pub fn new(os: Arc<dyn Platform>, show: Show, pace: f64) -> Self {
        Self(Arc::new(State { os, show, round: AtomicU64::new(0), shown: Mutex::new(false), pace }))
    }
    fn sleep(&self, seconds: f64) {
        std::thread::sleep(Duration::from_secs_f64(seconds * self.0.pace));
    }
    pub fn cue(&self, cue: Cue) {
        (self.0.show)(cue);
    }
    /// Goes there and waits until it is. `pressed` is called when the user clicks on it.
    pub fn go(&self, rect: Rect, text: &str, ring: bool, seconds: f64, follow: Option<Follow>, pressed: Option<Pressed>) {
        let mine = {
            let mut shown = self.0.shown.lock().unwrap();
            *shown = true;
            self.cue(Cue::Go { rect: rect.into(), note: text.to_owned(), ring, trip: TRIP * self.0.pace });
            self.0.round.fetch_add(1, SeqCst) + 1
        };
        self.sleep(TRIP);
        if self.0.round.load(SeqCst) != mine {
            return;
        }
        let me = self.clone();
        std::thread::spawn(move || me.watch(mine, rect, Instant::now() + Duration::from_secs_f64(seconds), follow, pressed));
    }
    /// The counts of the system are asked, so no listener of the keyboard is needed, nor its permission.
    fn watch(&self, mine: u64, mut target: Rect, end: Instant, follow: Option<Follow>, mut pressed: Option<Pressed>) {
        let (mut before, mut misses, mut turn) = (self.0.os.input(), 0, 0u32);
        while self.0.round.load(SeqCst) == mine {
            if Instant::now() > end {
                return self.leave_if(mine);
            }
            std::thread::sleep(Duration::from_millis(30));
            let now = self.0.os.input();
            if now.escapes != before.escapes {
                return self.leave_if(mine);
            }
            if now.clicks != before.clicks && target.grown(8.0, 8.0).has(now.mouse) && self.0.round.load(SeqCst) == mine {
                self.cue(Cue::Press);
                self.sleep(0.25);
                self.leave_if(mine);
                if let Some(pressed) = pressed.take() {
                    pressed();
                }
                return;
            }
            before = now;
            turn += 1;
            let Some(follow) = follow.as_ref().filter(|_| turn.is_multiple_of(7)) else { continue };
            match follow() {
                None if misses >= 3 => return self.leave_if(mine),
                None => misses += 1,
                Some(now) => {
                    misses = 0;
                    if (now.x - target.x).abs() + (now.y - target.y).abs() + (now.w - target.w).abs() + (now.h - target.h).abs() > 1.0
                        && self.0.round.load(SeqCst) == mine
                    {
                        target = now;
                        self.cue(Cue::Move { rect: now.into() });
                    }
                }
            }
        }
    }
    pub fn press(&self) {
        // Long enough to be seen before the window changes.
        self.sleep(0.11);
        self.cue(Cue::Press);
        self.sleep(0.12);
    }
    /// Stays a moment, in case there is more to do, and then goes back.
    pub fn rest(&self, seconds: f64) {
        let (me, mine) = (self.clone(), self.0.round.load(SeqCst));
        std::thread::spawn(move || {
            me.sleep(seconds);
            me.leave_if(mine);
        });
    }
    fn leave_if(&self, mine: u64) {
        if self.0.round.load(SeqCst) == mine {
            self.leave();
        }
    }
    pub fn leave(&self) {
        let mut shown = self.0.shown.lock().unwrap();
        self.0.round.fetch_add(1, SeqCst);
        if std::mem::take(&mut *shown) {
            self.cue(Cue::Leave);
        }
    }
}
