//! The pointer inside Bruh: his arrow in ink, with his eyes and his whiskers. Over what can be pressed it takes his colours and smiles, blinks
//! under the finger, peeks on right-click, leans into fast sweeps, goes dizzy when shaken, naps after three seconds of stillness,
//! grips while dragging and orbits a small loader while Bruh works. It stays a real system cursor so it moves at native speed
//! without asking the window for frames.
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use futures::future::select;
use gpui::{App, CursorStyle};
#[cfg(target_os = "macos")]
use gpui_platform_macos::dress;
#[cfg(windows)]
use gpui_platform_windows::dress;
use resvg::{tiny_skia, usvg};
use std::{cell::RefCell, collections::HashMap, ffi::c_void, pin::pin, time::{Duration, Instant}};

/// The side of the drawing, in points, and where it points: just inside the tip of the arrow, or the middle of the rest.
const SIDE: f32 = 32.0;
const TIP: (f32, f32) = (5.0, 5.0);
/// How many drawings there are between rest and hover, and rest and press.
const LIGHTS: f32 = 6.0;
const PRESSES: f32 = 4.0;
const RIGHTS: f32 = 4.0;
/// Idle timings for the sleepy nap: drowsy eyelids first, then asleep at 3 seconds.
const DROWSY_SECS: f32 = 2.4;
const SLEEP_SECS: f32 = 3.0;
/// Pointer velocity thresholds (logical points per second) for fast sweep and rapid shake.
const FAST_SPEED: f32 = 1350.0;
const TURBO_SPEED: f32 = 2500.0;
const SHAKE_SPEED: f32 = 850.0;
/// The hues of his own pointer (`glass`), which this one is the sibling of.
const HUES: [&str; 4] = ["#59bfff", "#8c80ff", "#ff80cc", "#ffbf73"];
const INK: &str = "#1f1f1f";
const CORAL: &str = "#ef4444";

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Shape { Face, Text, Wide, Tall, Down, Up, Grab, Held, Cross }
impl Shape {
    /// Every standard interactive pointer wears Bruh's ink and white rim.
    fn of(style: CursorStyle) -> Option<Shape> {
        use CursorStyle::*;
        Some(match style {
            Arrow | PointingHand | ContextualMenu | DragCopy | DragLink | OperationNotAllowed => Shape::Face,
            IBeam => Shape::Text,
            ResizeLeftRight | ResizeLeft | ResizeRight | ResizeColumn => Shape::Wide,
            ResizeUpDown | ResizeUp | ResizeDown | ResizeRow => Shape::Tall,
            ResizeUpLeftDownRight => Shape::Down,
            ResizeUpRightDownLeft => Shape::Up,
            OpenHand => Shape::Grab,
            ClosedHand => Shape::Held,
            Crosshair => Shape::Cross,
            _ => return None,
        })
    }
    fn hot(self) -> (f32, f32) { if self == Shape::Face { TIP } else { (SIDE / 2.0, SIDE / 2.0) } }
}

/// Quantized visual state for caching minted system cursors. The state space is deliberately small and bounded (~125 entries max).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum FaceMood {
    /// Neutral, hover glow, left-press blink and subtle gaze (0 center, 1 left, 2 right, 3 up, 4 down).
    Base { light: u8, press: u8, gaze: u8 },
    /// Right-click / context menu curious peek (step 1..=4).
    Right { step: u8 },
    /// Fast movement sweep (lean -1..=1, level 1..=2, whoosh streak phase 0..=1).
    Fast { lean: i8, level: u8, phase: u8 },
    /// Rapid shake-to-find dizzy wobble (phase 0..=5).
    Dizzy { phase: u8 },
    /// Getting drowsy (stage 0) or sleeping after 3s idle (stages 1..=4 Zzz breath loop).
    Sleep { stage: u8 },
    /// Brief startled blink when waking from sleep (phase 0..=2).
    Wake { phase: u8 },
    /// Carrying an item (kind 0), files/copy + (kind 1), or link (kind 2), leaning with motion (-1..=1).
    Drag { kind: u8, lean: i8 },
    /// Active work / loader ring orbiting beside the arrow (light 0..=2 keeps hover feedback alive, spin 0..=7).
    Load { light: u8, spin: u8 },
    /// Brief joyful sparkle on double-click or finishing work (phase 0..=3).
    Spark { phase: u8 },
    /// Forbidden / operation not allowed (press 0..=1).
    Deny { press: u8 },
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Frame {
    Face(FaceMood),
    Tool { shape: Shape, active: bool },
}

/// Next wake cadence for the cursor animation task.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Next {
    /// 60fps active transition.
    Fast,
    /// Low-frequency ambient tick (spinner, sleep breath or held-button safety poll).
    Ambient(u64),
    /// Single scheduled wake for the 3-second idle sleep timer (zero polling in between).
    WaitIdle(u64),
    /// Completely idle; sleep on the event channel.
    Rest,
}

/// Full live interaction state of Bruh's pointer.
#[derive(Clone, Debug)]
struct Pose {
    style: CursorStyle,
    over: bool,
    down: bool,
    right_down: bool,
    light: f32,
    press: f32,
    right: f32,
    right_hold: f32,
    // Movement, velocity and shake detection
    last_pos: Option<(f32, f32, Instant)>,
    vel_x: f32,
    vel_y: f32,
    speed: f32,
    fast: f32,
    fast_lean: i8,
    fast_clock: f32,
    shake_sign: i8,
    shake_flips: u8,
    shake_window: f32,
    dizzy: f32,
    dizzy_clock: f32,
    // Directional eye gaze & scroll glance
    gaze: u8,
    gaze_ttl: f32,
    // Sleep after 3s idle
    last_active: Instant,
    sleep_stage: Option<u8>,
    sleep_clock: f32,
    wake_pulse: f32,
    // Dragging (internal GPUI drag, external file drag, or sustained left-button drag)
    app_drag: bool,
    file_drag: bool,
    press_origin: Option<(f32, f32)>,
    pointer_drag: bool,
    // Loading / working indicator
    loading: bool,
    load_clock: f32,
    // Double-click & work-done sparkle
    last_click: Option<Instant>,
    spark: f32,
}

impl Default for Pose {
    fn default() -> Self {
        Self::at(Instant::now())
    }
}

impl Pose {
    fn at(now: Instant) -> Self {
        Self {
            style: CursorStyle::Arrow,
            over: false,
            down: false,
            right_down: false,
            light: 0.0,
            press: 0.0,
            right: 0.0,
            right_hold: 0.0,
            last_pos: None,
            vel_x: 0.0,
            vel_y: 0.0,
            speed: 0.0,
            fast: 0.0,
            fast_lean: 0,
            fast_clock: 0.0,
            shake_sign: 0,
            shake_flips: 0,
            shake_window: 0.0,
            dizzy: 0.0,
            dizzy_clock: 0.0,
            gaze: 0,
            gaze_ttl: 0.0,
            last_active: now,
            sleep_stage: None,
            sleep_clock: 0.0,
            wake_pulse: 0.0,
            app_drag: false,
            file_drag: false,
            press_origin: None,
            pointer_drag: false,
            loading: false,
            load_clock: 0.0,
            last_click: None,
            spark: 0.0,
        }
    }

    /// Any user action wakes Bruh from a nap (with a cute startled blink if deeply asleep) and resets the 3s timer.
    fn wake_from_input(&mut self, now: Instant, still: bool) {
        self.last_active = now;
        if let Some(stage) = self.sleep_stage.take() && stage >= 1 && !still {
            self.wake_pulse = 0.20;
        }
        self.sleep_clock = 0.0;
    }

    fn on_style(&mut self, style: CursorStyle, now: Instant) {
        self.style = style;
        self.over = style == CursorStyle::PointingHand;
        if matches!(style, CursorStyle::ContextualMenu | CursorStyle::DragCopy | CursorStyle::DragLink) {
            self.last_active = now;
            self.sleep_stage = None;
        }
    }

    fn on_button(&mut self, button: dress::Button, down: bool, now: Instant) {
        self.wake_from_input(now, false);
        match button {
            dress::Button::Left => {
                if down && !self.down {
                    // Double-click detection triggers a quick joyful sparkle.
                    if self.last_click.is_some_and(|prev| now.saturating_duration_since(prev) <= Duration::from_millis(340)) {
                        self.spark = 0.28;
                        self.last_click = None;
                    } else {
                        self.last_click = Some(now);
                    }
                    self.press_origin = self.last_pos.map(|(x, y, _)| (x, y));
                    self.pointer_drag = false;
                } else if !down {
                    self.press_origin = None;
                    self.pointer_drag = false;
                }
                self.down = down;
            }
            dress::Button::Right => {
                if down {
                    self.right_hold = 0.22;
                }
                self.right_down = down;
            }
        }
    }

    fn on_move(&mut self, x: f32, y: f32, now: Instant) {
        self.wake_from_input(now, false);
        if let Some((ox, oy)) = self.press_origin && self.down && !self.pointer_drag {
            let dist = (x - ox).hypot(y - oy);
            if dist > 14.0 {
                self.pointer_drag = true;
            }
        }
        if let Some((px, py, pt)) = self.last_pos {
            let dt = now.saturating_duration_since(pt).as_secs_f32();
            if dt > 0.002 && dt < 0.25 {
                let (dx, dy) = (x - px, y - py);
                let dist = dx.hypot(dy);
                if dist > 0.4 {
                    let vx = dx / dt;
                    let vy = dy / dt;
                    let inst_speed = dist / dt;
                    self.vel_x = mix(self.vel_x, vx, 0.42);
                    self.vel_y = mix(self.vel_y, vy, 0.42);
                    self.speed = mix(self.speed, inst_speed, 0.45);
                    // Subtle eye gaze follows motion direction.
                    self.gaze = if dx.abs() >= dy.abs() {
                        if dx < 0.0 { 1 } else { 2 }
                    } else if dy < 0.0 {
                        3
                    } else {
                        4
                    };
                    self.gaze_ttl = 0.26;
                    // Fast sweep detection.
                    if self.speed > FAST_SPEED {
                        self.fast = 1.0;
                        self.fast_lean = if self.vel_x < -280.0 { -1 } else if self.vel_x > 280.0 { 1 } else { 0 };
                    }
                    // Rapid back-and-forth shake ("find my cursor").
                    if inst_speed > SHAKE_SPEED && dx.abs() > 10.0 {
                        let sign = if dx > 0.0 { 1 } else { -1 };
                        if self.shake_sign != 0 && self.shake_sign != sign {
                            self.shake_flips = self.shake_flips.saturating_add(1);
                            self.shake_window = 0.42;
                            if self.shake_flips >= 3 {
                                self.dizzy = 0.65;
                                self.shake_flips = 0;
                            }
                        } else if self.shake_sign == 0 {
                            self.shake_window = 0.42;
                        }
                        self.shake_sign = sign;
                    }
                }
            } else if dt >= 0.25 {
                (self.vel_x, self.vel_y, self.speed, self.shake_flips, self.shake_sign) = (0.0, 0.0, 0.0, 0, 0);
            }
        }
        self.last_pos = Some((x, y, now));
    }

    fn on_scroll(&mut self, dy: f32, now: Instant) {
        if dy.abs() < 0.05 { return; }
        self.wake_from_input(now, false);
        // Eyes glance briefly toward scroll direction.
        self.gaze = if dy > 0.0 { 3 } else { 4 };
        self.gaze_ttl = 0.24;
    }

    fn on_loading(&mut self, on: bool, now: Instant, inside: bool) -> bool {
        if self.loading == on { return false; }
        self.loading = on;
        if on {
            self.sleep_stage = None;
            self.last_active = now;
        } else if inside {
            // Brief happy glint when Bruh finishes loading/working.
            self.spark = 0.30;
            self.last_active = now;
        }
        true
    }

    fn on_app_drag(&mut self, on: bool, now: Instant) -> bool {
        if self.app_drag == on { return false; }
        self.app_drag = on;
        if on { self.sleep_stage = None; self.last_active = now; }
        true
    }

    fn on_file_drag(&mut self, on: bool, now: Instant) -> bool {
        if self.file_drag == on { return false; }
        self.file_drag = on;
        if on { self.sleep_stage = None; self.last_active = now; }
        true
    }

    fn is_dragging(&self) -> bool {
        self.file_drag || self.app_drag || self.pointer_drag
            || matches!(self.style, CursorStyle::DragCopy | CursorStyle::DragLink)
    }

    /// Advances springs, timers and ambient clocks by `dt` seconds. Returns when the loop should wake next.
    fn step(&mut self, dt: f32, still: bool, now: Instant) -> Next {
        let to = |on: bool| if on { 1.0 } else { 0.0 };
        let go = |val: f32, goal: f32, pace: f32| {
            let next = goal + (val - goal) * (-dt / pace).exp();
            if still || (next - goal).abs() < 0.04 { goal } else { next }
        };

        // Primary hover, left-click and right-click springs.
        self.light = go(self.light, to(self.over), 0.040);
        self.press = go(self.press, to(self.down), if self.down { 0.018 } else { 0.048 });
        self.right_hold = (self.right_hold - dt).max(0.0);
        let right_goal = self.right_down || self.right_hold > 0.0 || self.style == CursorStyle::ContextualMenu;
        self.right = go(self.right, to(right_goal), if right_goal { 0.022 } else { 0.055 });

        // Velocity and shake decay when pointer slows down.
        let since_move = self.last_pos.map_or(1.0, |(_, _, t)| now.saturating_duration_since(t).as_secs_f32());
        if since_move > 0.06 {
            let decay = (-dt / 0.075).exp();
            self.vel_x *= decay;
            self.vel_y *= decay;
            self.speed *= decay;
            if self.speed < 25.0 { (self.vel_x, self.vel_y, self.speed) = (0.0, 0.0, 0.0); }
        }
        if self.shake_window > 0.0 {
            self.shake_window = (self.shake_window - dt).max(0.0);
            if self.shake_window == 0.0 { (self.shake_flips, self.shake_sign) = (0, 0); }
        }

        // Fast sweep, dizzy wobble, wake blink, sparkle and gaze countdowns.
        if still {
            (self.fast, self.dizzy, self.wake_pulse, self.spark, self.gaze, self.gaze_ttl) = (0.0, 0.0, 0.0, 0.0, 0, 0.0);
        } else {
            if self.speed < FAST_SPEED * 0.72 {
                self.fast = (self.fast - dt * 4.5).max(0.0);
            }
            if self.fast > 0.0 {
                self.fast_clock = (self.fast_clock + dt) % 0.13;
            }
            if self.dizzy > 0.0 {
                self.dizzy = (self.dizzy - dt).max(0.0);
                self.dizzy_clock = (self.dizzy_clock + dt) % 0.48;
            }
            if self.wake_pulse > 0.0 {
                self.wake_pulse = (self.wake_pulse - dt).max(0.0);
            }
            if self.spark > 0.0 {
                self.spark = (self.spark - dt).max(0.0);
            }
            if self.gaze_ttl > 0.0 {
                self.gaze_ttl = (self.gaze_ttl - dt).max(0.0);
                if self.gaze_ttl == 0.0 { self.gaze = 0; }
            }
        }

        // Loading orbital clock.
        if self.loading && !still {
            self.load_clock = (self.load_clock + dt) % 0.68;
        }

        // Sleep after 3s of stillness (never sleeps while holding a button, dragging or loading).
        let can_sleep = !self.down && !self.right_down && !self.loading && !self.is_dragging()
            && self.style != CursorStyle::ContextualMenu && self.style != CursorStyle::OperationNotAllowed;
        let idle = now.saturating_duration_since(self.last_active).as_secs_f32();
        if !can_sleep {
            self.sleep_stage = None;
            self.sleep_clock = 0.0;
        } else if idle >= SLEEP_SECS {
            if still {
                self.sleep_stage = Some(2);
            } else {
                self.sleep_clock = (self.sleep_clock + dt) % 1.44;
                self.sleep_stage = Some(1 + ((self.sleep_clock / 0.36) as u8).min(3));
            }
        } else if !still && idle >= DROWSY_SECS {
            self.sleep_stage = Some(0);
        } else {
            self.sleep_stage = None;
        }

        // Determine the lowest-CPU cadence that keeps active motion smooth.
        let active_springs = self.light != to(self.over)
            || self.press != to(self.down)
            || self.right != to(right_goal)
            || self.right_hold > 0.0;
        let active_bursts = !still && (self.fast > 0.0 || self.dizzy > 0.0 || self.wake_pulse > 0.0 || self.spark > 0.0 || self.gaze_ttl > 0.0);
        if active_springs || active_bursts {
            return Next::Fast;
        }
        if self.down || self.right_down {
            return Next::Ambient(90);
        }
        if self.loading && !still && !self.is_dragging() {
            return Next::Ambient(85);
        }
        if let Some(stage) = self.sleep_stage {
            if stage >= 1 {
                return if still { Next::Rest } else { Next::Ambient(360) };
            }
            let to_sleep = ((SLEEP_SECS - idle).max(0.02) * 1000.0).ceil() as u64;
            return Next::WaitIdle(to_sleep);
        }
        if can_sleep {
            let next_mark = if still { SLEEP_SECS } else { DROWSY_SECS };
            let wait = ((next_mark - idle).max(0.02) * 1000.0).ceil() as u64;
            return Next::WaitIdle(wait);
        }
        Next::Rest
    }

    fn face_mood(&self, style: CursorStyle) -> FaceMood {
        if style == CursorStyle::OperationNotAllowed {
            return FaceMood::Deny { press: u8::from(self.down) };
        }
        let drag_lean = if self.vel_x < -140.0 { -1 } else if self.vel_x > 140.0 { 1 } else { 0 };
        if style == CursorStyle::DragCopy || self.file_drag {
            return FaceMood::Drag { kind: 1, lean: drag_lean };
        }
        if style == CursorStyle::DragLink {
            return FaceMood::Drag { kind: 2, lean: drag_lean };
        }
        if self.app_drag || self.pointer_drag {
            return FaceMood::Drag { kind: 0, lean: drag_lean };
        }
        let right_step = (self.right * RIGHTS).round() as u8;
        if right_step > 0 || style == CursorStyle::ContextualMenu {
            return FaceMood::Right { step: right_step.max(1) };
        }
        if self.dizzy > 0.0 {
            let phase = ((self.dizzy_clock / 0.08) as u8) % 6;
            return FaceMood::Dizzy { phase };
        }
        if self.fast > 0.15 {
            let level = if self.speed > TURBO_SPEED { 2 } else { 1 };
            let phase = u8::from(self.fast_clock >= 0.065);
            return FaceMood::Fast { lean: self.fast_lean, level, phase };
        }
        if self.wake_pulse > 0.0 {
            let phase = if self.wake_pulse > 0.13 { 0 } else if self.wake_pulse > 0.06 { 1 } else { 2 };
            return FaceMood::Wake { phase };
        }
        if self.spark > 0.0 && !self.down {
            let phase = (3.0 - (self.spark / 0.075).floor()).clamp(0.0, 3.0) as u8;
            return FaceMood::Spark { phase };
        }
        if self.loading && !self.down {
            let light = (self.light * 2.0).round() as u8;
            let spin = ((self.load_clock / 0.085) as u8) % 8;
            return FaceMood::Load { light, spin };
        }
        if let Some(stage) = self.sleep_stage {
            return FaceMood::Sleep { stage };
        }
        let light = (self.light * LIGHTS).round() as u8;
        let press = (self.press * PRESSES).round() as u8;
        let gaze = if light == 0 && press == 0 { self.gaze } else { 0 };
        FaceMood::Base { light, press, gaze }
    }

    fn frame(&self, shape: Shape, style: CursorStyle) -> Frame {
        match shape {
            Shape::Face => Frame::Face(self.face_mood(style)),
            other => Frame::Tool { shape: other, active: self.down || other == Shape::Held },
        }
    }

    fn current_frame(&self) -> Option<Frame> {
        Shape::of(self.style).map(|shape| self.frame(shape, self.style))
    }
}

type Cut = (Frame, u32);
struct State { pose: Pose, wake: UnboundedSender<()>, cuts: HashMap<Cut, *mut c_void>, pixels: u32 }
thread_local! { static STATE: RefCell<Option<State>> = const { RefCell::new(None) }; }
/// Never held while the system is called: setting a cursor can ask for it again.
fn with<R>(what: impl FnOnce(&mut State) -> R) -> Option<R> { STATE.with_borrow_mut(|s| s.as_mut().map(what)) }

/// Gets it ready and puts it on, if that is what was chosen.
pub fn start(on: bool, cx: &mut App) {
    let (wake, mut woken) = unbounded();
    STATE.set(Some(State { pose: Pose::default(), wake, cuts: HashMap::new(), pixels: mint::pixels() }));
    cx.spawn(async move |cx| while woken.next().await.is_some() {
        let mut last = Instant::now();
        loop {
            while woken.try_recv().is_ok() {}
            let still = cx.update(|cx| cx.reduce_motion());
            let now = Instant::now();
            // The first step after a rest is at most one frame for springs, while idle time uses the real clock.
            let dt = (now - last).as_secs_f32().clamp(0.008, 0.05);
            last = now;
            let Some((next, changed, down, right_down)) = with(|s| {
                let was = s.pose.current_frame();
                let next = s.pose.step(dt, still, now);
                (next, was != s.pose.current_frame(), s.pose.down, s.pose.right_down)
            }) else { break };
            if changed { dress::again(); }
            match next {
                Next::Fast => {
                    cx.background_executor().timer(Duration::from_millis(16)).await;
                }
                Next::Ambient(ms) => {
                    if !down && !right_down && !dress::inside() {
                        with(|s| { s.pose.sleep_stage = None; s.pose.sleep_clock = 0.0; });
                        break;
                    }
                    let _ = select(pin!(woken.next()), pin!(cx.background_executor().timer(Duration::from_millis(ms)))).await;
                    if down && !dress::held() {
                        with(|s| { s.pose.down = false; s.pose.press_origin = None; s.pose.pointer_drag = false; });
                    }
                    if right_down && !dress::held_right() {
                        with(|s| s.pose.right_down = false);
                    }
                    last = Instant::now();
                }
                Next::WaitIdle(ms) => {
                    if !dress::inside() { break; }
                    let _ = select(pin!(woken.next()), pin!(cx.background_executor().timer(Duration::from_millis(ms)))).await;
                    last = Instant::now();
                }
                Next::Rest => break,
            }
        }
    }).detach();
    wear(on);
}

/// Bruh's, or the one of the system.
pub fn wear(on: bool) {
    dress::wear(on.then_some(dress::Dress { told, pressed, moved, scrolled, file_drag, cut }));
}

/// Tells the pointer whether Bruh is currently busy loading or working in the active view.
pub fn set_loading(on: bool) {
    // Called on every drawing, and asking the system what is under the mouse waits for the window server: only when it stops loading.
    let Some(true) = with(|s| s.pose.loading != on) else { return };
    let inside = !on && dress::inside();
    let changed = with(|s| {
        if s.pose.on_loading(on, Instant::now(), inside) {
            let _ = s.wake.unbounded_send(());
            true
        } else {
            false
        }
    }).unwrap_or(false);
    if changed { dress::again(); }
}

/// Tells the pointer whether an internal GPUI drag (like carrying a chat or project) is active.
pub fn set_dragging(on: bool) {
    let changed = with(|s| {
        if s.pose.on_app_drag(on, Instant::now()) {
            let _ = s.wake.unbounded_send(());
            true
        } else {
            false
        }
    }).unwrap_or(false);
    if changed { dress::again(); }
}

fn told(style: CursorStyle) {
    with(|s| {
        s.pixels = mint::pixels();
        s.pose.on_style(style, Instant::now());
        let _ = s.wake.unbounded_send(());
    });
}
fn pressed(button: dress::Button, down: bool) {
    with(|s| {
        s.pose.on_button(button, down, Instant::now());
        let _ = s.wake.unbounded_send(());
    });
}
fn moved(x: f32, y: f32) {
    with(|s| {
        s.pose.on_move(x, y, Instant::now());
        let _ = s.wake.unbounded_send(());
    });
}
fn scrolled(dy: f32) {
    with(|s| {
        s.pose.on_scroll(dy, Instant::now());
        let _ = s.wake.unbounded_send(());
    });
}
fn file_drag(on: bool) {
    let changed = with(|s| {
        if s.pose.on_file_drag(on, Instant::now()) {
            let _ = s.wake.unbounded_send(());
            true
        } else {
            false
        }
    }).unwrap_or(false);
    if changed { dress::again(); }
}

fn cut(style: CursorStyle) -> *mut c_void {
    let Some(shape) = Shape::of(style) else { return std::ptr::null_mut() };
    with(|s| {
        let frame = s.pose.frame(shape, style);
        let pixels = s.pixels;
        *s.cuts.entry((frame, pixels)).or_insert_with(|| mint::cursor(shape, frame, pixels))
    }).unwrap_or(std::ptr::null_mut())
}

// MARK: The drawing

fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

fn svg(frame: Frame) -> String {
    let stops: String = HUES.iter().zip(["0", ".36", ".7", "1"]).map(|(c, at)| format!(r#"<stop offset="{at}" stop-color="{c}"/>"#)).collect();
    let spin_stops: String = HUES.iter().zip(["0", ".33", ".66", "1"]).map(|(c, at)| format!(r#"<stop offset="{at}" stop-color="{c}"/>"#)).collect();
    let body = match frame {
        // With something in that corner the hairs of that side would only be dirt around it.
        Frame::Face(mood @ (FaceMood::Base { .. } | FaceMood::Sleep { .. } | FaceMood::Wake { .. })) => face(mood),
        Frame::Face(mood) => face(mood).replace(FAR_WHISKERS, ""),
        Frame::Tool { shape, active } => tool(shape, active),
    };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32"><defs><linearGradient id="g" gradientUnits="userSpaceOnUse" x1="7" y1="6" x2="20" y2="22">{stops}</linearGradient><linearGradient id="b" gradientUnits="userSpaceOnUse" x1="17.5" y1="17.5" x2="26.5" y2="26.5">{spin_stops}</linearGradient><filter id="s" filterUnits="userSpaceOnUse" x="0" y="0" width="32" height="32"><feGaussianBlur stdDeviation="1.1"/></filter></defs>{body}</svg>"##
    )
}

fn tool(shape: Shape, active: bool) -> String {
    // Two strokes and a shade: ink with a white rim is read over any ground, by day and by night.
    let line = |d: &str, turn: f32, scale: f32, accent: Option<&str>| {
        let path = |ink: &str, wide: f32, more: &str| format!(r#"<path d="{d}" fill="none" stroke="{ink}" stroke-width="{wide}" stroke-linecap="round" stroke-linejoin="round" {more}/>"#);
        let at = |down: f32| format!(r#"<g transform="translate(16 {}) rotate({turn}) scale({scale:.3}) translate(-16 -16)">"#, 16.0 + down);
        let extra = accent.map(|a| format!(r#"<path d="{a}" fill="none" stroke="url(#g)" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"/>"#)).unwrap_or_default();
        format!(r##"<g filter="url(#s)" opacity=".3">{}{}</g></g>{}{}{}{}</g>"##, at(1.0), path("#000", 4.4, ""), at(0.0), path("#fff", 4.1, ""), path(INK, 1.8, ""), extra)
    };
    let ends = "M10.2 12.4 L6.6 16 L10.2 19.6 M21.8 12.4 L25.4 16 L21.8 19.6";
    let ends_tight = "M11.2 12.8 L8.0 16 L11.2 19.2 M20.8 12.8 L24.0 16 L20.8 19.2";
    let four = |far: f32, wide: f32| {
        let (a, b) = (16.0 - far, 16.0 + far);
        let (l, r) = (16.0 - wide, 16.0 + wide);
        format!("M{l} {0} L16 {a} L{r} {0} M{l} {1} L16 {b} L{r} {1} M{0} {l} L{a} 16 L{0} {r} M{1} {l} L{b} 16 L{1} {r} M15.9 16 L16.1 16", a + wide, b - wide)
    };
    let mid = "M16 10.5 L16 21.5";
    let diag = "M7.5 16 L24.5 16";
    match shape {
        Shape::Text => line(
            "M12.6 7.2 Q16 7.2 16 10 L16 22 Q16 24.8 12.6 24.8 M19.4 7.2 Q16 7.2 16 10 M19.4 24.8 Q16 24.8 16 22",
            0.0,
            if active { 0.96 } else { 1.0 },
            active.then_some("M16 9.5 L16 22.5"),
        ),
        Shape::Wide => line(&format!("{} {mid}", if active { ends_tight } else { ends }), 0.0, 1.0, active.then_some(mid)),
        Shape::Tall => line(&format!("{} {mid}", if active { ends_tight } else { ends }), 90.0, 1.0, active.then_some(mid)),
        Shape::Down => line(&format!("{} {diag}", if active { ends_tight } else { ends }), 45.0, 1.0, active.then_some("M10 16 L22 16")),
        Shape::Up => line(&format!("{} {diag}", if active { ends_tight } else { ends }), -45.0, 1.0, active.then_some("M10 16 L22 16")),
        Shape::Grab => line(&four(10.0, 2.7), 0.0, 1.0, None),
        Shape::Held => {
            // Gripping tightly: compressed chevrons + glowing gradient core.
            let base = line(&four(7.8, 2.3), 0.0, 0.96, None);
            format!(r##"{base}<circle cx="16" cy="16" r="2.2" fill="url(#g)" stroke="#fff" stroke-width="0.9"/>"##)
        }
        Shape::Cross => line("M16 7.5 L16 24.5 M7.5 16 L24.5 16", 0.0, if active { 0.94 } else { 1.0 }, active.then_some("M16 11.5 L16 20.5 M11.5 16 L20.5 16")),
        Shape::Face => String::new(),
    }
}

/// Those of the side where the badges go.
const FAR_WHISKERS: &str = " M16 15.4 L22.6 18.6 M15 17 L20 22";
fn arrow_body(tint: f32, scale: f32, rot: f32, eyes: &str) -> String {
    const BONES: &str = "M7 6.4 L24.2 12.3 L16.7 15.6 L13 23.2 Z";
    // Two hairs at each side of his face. They lie under the coat, so the arrow and its rim stay whole and only what comes out is seen.
    let hairs = |ink: &str, wide: f32, more: &str| format!(r#"<path d="M9 13.7 L3.4 12.5 M9.6 16.4 L4.2 16.9{FAR_WHISKERS}" fill="none" stroke="{ink}" stroke-width="{wide}" stroke-linecap="round" {more}/>"#);
    let whiskers = format!("{}{}{}", hairs("#fff", 2.5, ""), hairs(INK, 1.0, ""), if tint > 0.01 { hairs("url(#g)", 1.0, &format!(r#"opacity="{tint:.3}""#)) } else { String::new() });
    let coat = |ink: &str, wide: f32, more: &str| format!(r#"<path d="{BONES}" fill="{ink}" stroke="{ink}" stroke-width="{wide}" stroke-linejoin="round" {more}/>"#);
    let (x, y) = TIP;
    let glow = if tint > 0.01 { coat("url(#g)", 4.0, &format!(r#"opacity="{tint:.3}""#)) } else { String::new() };
    format!(
        r##"<g transform="translate({x} {y}) rotate({rot:.2}) scale({scale:.3}) translate(-{x} -{y})">{}{whiskers}{}{}{}<g transform="rotate(-8 12 12)">{eyes}</g></g>"##,
        coat("#000", 7.2, r##"opacity=".32" filter="url(#s)" transform="translate(0 1.3)""##),
        coat("#fff", 6.4, ""),
        coat(INK, 4.0, ""),
        glow,
    )
}

fn bar_eyes(gx: f32, gy: f32, h: f32, w: f32) -> String {
    let one = |x: f32| format!(r##"<path d="M{:.2} {:.2} L{:.2} {:.2}" fill="none" stroke="#fff" stroke-width="{w:.2}" stroke-linecap="round"/>"##, x + gx, 12.0 + gy - h, x + gx, 12.0 + gy + h);
    format!("{}{}", one(10.7), one(14.9))
}

fn smile_eyes(lift: f32, half: f32, wide: f32) -> String {
    let one = |x: f32| format!(r##"<path d="M{:.2} {:.2} Q{x:.2} {:.2} {:.2} {:.2}" fill="none" stroke="#fff" stroke-width="{wide:.2}" stroke-linecap="round" stroke-linejoin="round"/>"##, x - half, 12.0 + 0.6 * lift, 12.0 - 1.7 * lift, x + half, 12.0 + 0.6 * lift);
    format!("{}{}", one(10.7), one(14.9))
}

fn sleep_eyes() -> String {
    // Relaxed downward crescents (u u), visually distinct from the upward hover smiles (^ ^).
    let one = |x: f32| format!(r##"<path d="M{:.2} 11.7 Q{x:.2} 13.1 {:.2} 11.7" fill="none" stroke="#fff" stroke-width="1.25" stroke-linecap="round"/>"##, x - 1.15, x + 1.15);
    format!("{}{}", one(10.7), one(14.9))
}

fn face(mood: FaceMood) -> String {
    match mood {
        FaceMood::Base { light, press, gaze } => {
            let (l, p) = (light as f32 / LIGHTS, press as f32 / PRESSES);
            let (shut, smile) = ((1.0 - l * 2.0).max(0.0), (l * 2.0 - 1.0).max(0.0));
            let (high, lift) = (0.85 * shut * (1.0 - p), smile * (1.0 - p));
            let (half, wide) = (mix(1.25 * smile, 0.8, p).max(0.03), mix(mix(1.9, 1.25, smile), 1.05, p));
            let (gx, gy) = match gaze { 1 => (-0.65, 0.0), 2 => (0.65, 0.0), 3 => (0.0, -0.55), 4 => (0.0, 0.55), _ => (0.0, 0.0) };
            let eye = |x: f32| {
                let x = x + gx;
                let y = 12.0 + gy;
                let d = if high > 0.05 {
                    format!("M{x:.2} {:.2} L{x:.2} {:.2}", y - high, y + high)
                } else {
                    format!("M{:.2} {:.2} Q{x:.2} {:.2} {:.2} {:.2}", x - half, y + 0.6 * lift, y - 1.7 * lift, x + half, y + 0.6 * lift)
                };
                format!(r##"<path d="{d}" fill="none" stroke="#fff" stroke-width="{wide:.2}" stroke-linecap="round" stroke-linejoin="round"/>"##)
            };
            arrow_body(l, 1.0 - 0.13 * p, 0.0, &format!("{}{}", eye(10.7), eye(14.9)))
        }

        FaceMood::Right { step } => {
            let t = step as f32 / RIGHTS;
            // Curious asymmetric eyes: left squints playfully, right opens tall toward the menu pill.
            let left = r##"<path d="M9.6 12.2 Q10.7 11.2 11.8 12.2" fill="none" stroke="#fff" stroke-width="1.25" stroke-linecap="round"/>"##;
            let right = r##"<path d="M15.1 10.75 L15.1 13.05" fill="none" stroke="#fff" stroke-width="2.05" stroke-linecap="round"/>"##;
            let body = arrow_body(0.0, 1.0 - 0.05 * t, 6.5 * t, &format!("{left}{right}"));
            let s = 0.65 + 0.35 * t;
            let badge = format!(
                r##"<g transform="translate(22 22.2) scale({s:.3}) translate(-22 -22.2)" opacity="{t:.2}"><rect x="17.2" y="19.5" width="9.6" height="5.4" rx="2.7" fill="#000" opacity=".28" filter="url(#s)" transform="translate(0 0.8)"/><rect x="17.2" y="19.5" width="9.6" height="5.4" rx="2.7" fill="{INK}" stroke="#fff" stroke-width="1.5"/><circle cx="19.6" cy="22.2" r="0.85" fill="#59bfff"/><circle cx="22.0" cy="22.2" r="0.85" fill="#ff80cc"/><circle cx="24.4" cy="22.2" r="0.85" fill="#ffbf73"/></g>"##
            );
            format!("{body}{badge}")
        }

        FaceMood::Fast { lean, level, phase } => {
            let rot = match lean { -1 => -7.5, 1 => 6.5, _ => -2.5 };
            let gx = lean as f32 * 0.65;
            let eyes = if level >= 2 {
                // Aerodynamic wind squint > <
                format!(
                    r##"<path d="M{:.2} 11.1 L{:.2} 12.0 L{:.2} 12.9 M{:.2} 11.1 L{:.2} 12.0 L{:.2} 12.9" fill="none" stroke="#fff" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"/>"##,
                    9.6 + gx, 11.4 + gx, 9.6 + gx, 16.0 + gx, 14.2 + gx, 16.0 + gx
                )
            } else {
                bar_eyes(gx, -0.25, 1.05, 1.95)
            };
            // Pure ink at level 1 and full vibrant gradient at turbo level 2 (avoids muddy mid-blends).
            let body = arrow_body(if level >= 2 { 0.94 } else { 0.0 }, 0.97, rot, &eyes);
            // Crisp whoosh streaks trailing behind the tail.
            let shift = if phase == 0 { 0.0 } else { 1.2 };
            let (d1, d2) = (
                format!("M{:.1} {:.1} L{:.1} {:.1}", 18.8 + shift, 19.2 + shift * 0.5, 25.4 + shift * 0.6, 22.0 + shift * 0.4),
                format!("M{:.1} {:.1} L{:.1} {:.1}", 17.6 + shift * 0.6, 23.0 + shift * 0.4, 22.8 + shift * 0.4, 25.2 + shift * 0.2),
            );
            let streaks = format!(
                r##"<g opacity="0.95"><path d="{d1}" fill="none" stroke="#fff" stroke-width="3.2" stroke-linecap="round"/><path d="{d2}" fill="none" stroke="#fff" stroke-width="2.9" stroke-linecap="round"/><path d="{d1}" fill="none" stroke="#59bfff" stroke-width="1.5" stroke-linecap="round"/><path d="{d2}" fill="none" stroke="#8c80ff" stroke-width="1.4" stroke-linecap="round"/></g>"##
            );
            format!("{body}{streaks}")
        }

        FaceMood::Dizzy { phase } => {
            let angles = [-6.0, 6.0, -4.5, 4.5, -2.5, 2.0];
            let rot = angles[phase as usize % angles.len()];
            let (r1, r2) = if phase % 2 == 0 { (1.25, 0.78) } else { (0.78, 1.25) };
            let eyes = format!(
                r##"<circle cx="10.7" cy="12.0" r="{r1:.2}" fill="none" stroke="#fff" stroke-width="1.15"/><circle cx="14.9" cy="12.0" r="{r2:.2}" fill="none" stroke="#fff" stroke-width="1.15"/>"##
            );
            let body = arrow_body(0.85, 1.05, rot, &eyes);
            let a = (phase as f32) * std::f32::consts::TAU / 6.0;
            let (sx, sy) = (22.5 + a.cos() * 2.1, 21.5 + a.sin() * 1.6);
            let (tx, ty) = (23.6 - a.cos() * 1.8, 7.6 + a.sin() * 1.2);
            let stars = format!("{}{}", star(sx, sy, 2.5, "#ffbf73"), star(tx, ty, 1.8, "#59bfff"));
            format!("{body}{stars}")
        }

        FaceMood::Sleep { stage } => {
            if stage == 0 {
                // Heavy half-closed eyelids before drifting off at 3 seconds.
                let eyes = r##"<path d="M9.7 12.3 L11.7 12.3 M13.9 12.3 L15.9 12.3" fill="none" stroke="#fff" stroke-width="1.35" stroke-linecap="round"/>"##;
                return arrow_body(0.0, 0.99, 2.6, eyes);
            }
            let breath = if stage == 3 { 0.97 } else { 0.99 };
            let body = arrow_body(0.0, breath, 5.0, &sleep_eyes());
            // Tiny z / Z rising gently above the arrow's back.
            let z = |x: f32, y: f32, sz: f32, op: f32| {
                let d = format!("M{x:.1} {y:.1} h{sz:.1} l-{sz:.1} {sz:.1} h{sz:.1}");
                format!(
                    r##"<g opacity="{op:.2}"><path d="{d}" fill="none" stroke="#fff" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/><path d="{d}" fill="none" stroke="{INK}" stroke-width="1.15" stroke-linecap="round" stroke-linejoin="round"/></g>"##
                )
            };
            let zzz = match stage {
                1 => z(20.6, 8.8, 2.2, 0.72),
                2 => z(21.0, 7.8, 2.6, 0.95),
                3 => format!("{}{}", z(20.4, 8.5, 2.3, 0.85), z(24.2, 5.1, 3.1, 0.96)),
                _ => z(24.7, 4.4, 3.2, 0.68),
            };
            format!("{body}{zzz}")
        }

        FaceMood::Wake { phase } => {
            let (scale, h, w) = match phase {
                0 => (1.05, 1.35, 2.15),
                1 => (1.02, 1.05, 2.0),
                _ => (1.0, 0.9, 1.92),
            };
            arrow_body(0.0, scale, -1.8 * (2 - phase) as f32, &bar_eyes(0.0, -0.15, h, w))
        }

        FaceMood::Drag { kind, lean } => {
            let rot = -4.5 + lean as f32 * 2.5;
            let (tint, eyes) = match kind {
                1 => (0.95, smile_eyes(0.85, 1.2, 1.3)),
                2 => (0.0, bar_eyes(lean as f32 * 0.4, -0.15, 0.95, 1.95)),
                _ => (0.0, bar_eyes(lean as f32 * 0.45, 0.05, 0.78, 1.95)),
            };
            let body = arrow_body(tint, 0.93, rot, &eyes);
            let badge = match kind {
                1 => {
                    // Files / copy: crisp circular + badge in Bruh's colors.
                    format!(
                        r##"<g><circle cx="22.0" cy="22.0" r="4.3" fill="#000" opacity=".28" filter="url(#s)" transform="translate(0 0.8)"/><circle cx="22.0" cy="22.0" r="4.3" fill="url(#b)" stroke="#fff" stroke-width="1.6"/><path d="M22.0 19.9 L22.0 24.1 M19.9 22.0 L24.1 22.0" fill="none" stroke="{INK}" stroke-width="1.65" stroke-linecap="round"/></g>"##
                    )
                }
                2 => {
                    // Drag link: dark badge with a crisp white diagonal link arrow.
                    format!(
                        r##"<g><circle cx="22.0" cy="22.0" r="4.2" fill="#000" opacity=".28" filter="url(#s)" transform="translate(0 0.8)"/><circle cx="22.0" cy="22.0" r="4.2" fill="{INK}" stroke="#fff" stroke-width="1.6"/><path d="M20.3 23.7 L23.5 20.5 M21.1 20.5 L23.5 20.5 L23.5 22.9" fill="none" stroke="#fff" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"/></g>"##
                    )
                }
                _ => {
                    // Carrying an item: tactile 4-dot grip tile.
                    format!(
                        r##"<g><rect x="18.2" y="18.4" width="7.6" height="7.2" rx="2.3" fill="#000" opacity=".28" filter="url(#s)" transform="translate(0 0.8)"/><rect x="18.2" y="18.4" width="7.6" height="7.2" rx="2.3" fill="{INK}" stroke="#fff" stroke-width="1.5"/><circle cx="20.7" cy="20.8" r="0.85" fill="#fff"/><circle cx="23.3" cy="20.8" r="0.85" fill="#59bfff"/><circle cx="20.7" cy="23.2" r="0.85" fill="#ff80cc"/><circle cx="23.3" cy="23.2" r="0.85" fill="#fff"/></g>"##
                    )
                }
            };
            format!("{body}{badge}")
        }

        FaceMood::Load { light, spin } => {
            let l = light as f32 / 2.0;
            let eyes = if l >= 0.5 {
                smile_eyes(0.85, 1.2, 1.3)
            } else {
                // Thoughtful scanning eyes moving gently with the spinner rhythm.
                let gx = match (spin / 2) % 4 { 0 => 0.35, 1 => 0.55, 2 => 0.25, _ => -0.15 };
                let left = format!(r##"<path d="M{:.2} 11.35 L{:.2} 12.65" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round"/>"##, 10.7 + gx, 10.7 + gx);
                let right = format!(r##"<path d="M{:.2} 11.05 L{:.2} 12.75" fill="none" stroke="#fff" stroke-width="1.9" stroke-linecap="round"/>"##, 14.9 + gx, 14.9 + gx);
                format!("{left}{right}")
            };
            let body = arrow_body(l, 1.0, 0.0, &eyes);
            let angle = (spin as f32) * 45.0;
            // Orbital loader ring at (22, 22), r = 3.8: dark track + white halo + orbiting 135° Bruh-gradient arc.
            let loader = format!(
                r##"<g><circle cx="22" cy="22" r="3.8" fill="none" stroke="#000" stroke-width="3.4" opacity=".24" filter="url(#s)" transform="translate(0 0.7)"/><circle cx="22" cy="22" r="3.8" fill="none" stroke="#fff" stroke-width="3.6"/><circle cx="22" cy="22" r="3.8" fill="none" stroke="{INK}" stroke-width="2.0"/><g transform="rotate({angle:.1} 22 22)"><path d="M22 18.2 A3.8 3.8 0 0 1 24.69 24.69" fill="none" stroke="url(#b)" stroke-width="2.1" stroke-linecap="round"/></g></g>"##
            );
            format!("{body}{loader}")
        }

        FaceMood::Spark { phase } => {
            let (scale, s1, s2, op) = match phase {
                0 => (1.03, 2.2, 1.4, 0.95),
                1 => (1.04, 3.0, 2.0, 1.0),
                2 => (1.02, 2.4, 1.6, 0.75),
                _ => (1.0, 1.5, 1.0, 0.42),
            };
            let body = arrow_body(1.0 - phase as f32 * 0.2, scale, 0.0, &smile_eyes(1.0, 1.28, 1.25));
            let glint = format!(r#"<g opacity="{op:.2}">{}{}</g>"#, star(23.5, 6.6, s1, "#ffbf73"), star(22.5, 22.0, s2, "#59bfff"));
            format!("{body}{glint}")
        }

        FaceMood::Deny { press } => {
            let eyes = r##"<path d="M9.8 11.1 L11.6 12.9 M11.6 11.1 L9.8 12.9 M14.0 11.1 L15.8 12.9 M15.8 11.1 L14.0 12.9" fill="none" stroke="#fff" stroke-width="1.15" stroke-linecap="round"/>"##;
            let body = arrow_body(0.0, if press > 0 { 0.92 } else { 1.0 }, 0.0, eyes);
            let badge = format!(
                r##"<g><circle cx="22.0" cy="22.0" r="4.1" fill="#000" opacity=".28" filter="url(#s)" transform="translate(0 0.8)"/><circle cx="22.0" cy="22.0" r="4.1" fill="{INK}" stroke="#fff" stroke-width="1.6"/><circle cx="22.0" cy="22.0" r="2.7" fill="none" stroke="{CORAL}" stroke-width="1.35"/><path d="M20.2 20.2 L23.8 23.8" fill="none" stroke="{CORAL}" stroke-width="1.35" stroke-linecap="round"/></g>"##
            );
            format!("{body}{badge}")
        }
    }
}

/// A crisp 4-point sparkle star with a white halo so it reads over dark and light surfaces.
fn star(cx: f32, cy: f32, r: f32, fill: &str) -> String {
    let i = r * 0.34;
    let d = format!(
        "M{cx:.1} {:.1} L{:.1} {:.1} L{:.1} {cy:.1} L{:.1} {:.1} L{cx:.1} {:.1} L{:.1} {:.1} L{:.1} {cy:.1} L{:.1} {:.1} Z",
        cy - r, cx + i, cy - i, cx + r, cx + i, cy + i, cy + r, cx - i, cy + i, cx - r, cx - i, cy - i
    );
    format!(r##"<path d="{d}" fill="{fill}" stroke="#fff" stroke-width="1.2" stroke-linejoin="round"/><path d="{d}" fill="{fill}"/>"##)
}

/// Drawn at so many pixels to a side.
fn draw(tree: &usvg::Tree, pixels: u32) -> Option<tiny_skia::Pixmap> {
    let mut map = tiny_skia::Pixmap::new(pixels, pixels)?;
    let k = pixels as f32 / SIDE;
    resvg::render(tree, tiny_skia::Transform::from_scale(k, k), &mut map.as_mut());
    Some(map)
}
fn tree(frame: Frame) -> Option<usvg::Tree> { usvg::Tree::from_str(&svg(frame), &usvg::Options::default()).ok() }

/// Makes a cursor of the system out of a drawing. It is never let go: the quantized table stays under ~125 drawings.
#[cfg(target_os = "macos")]
mod mint {
    use super::*;
    use objc2::{AnyThread, rc::Retained};
    use objc2_app_kit::{NSBitmapImageRep, NSCursor, NSImage};
    use objc2_foundation::{NSData, NSPoint, NSSize};
    /// The image takes every size with it, and the system chooses.
    pub fn pixels() -> u32 { 0 }
    pub fn cursor(shape: Shape, frame: Frame, _: u32) -> *mut c_void {
        let Some(tree) = tree(frame) else { return std::ptr::null_mut() };
        let side = NSSize::new(SIDE as f64, SIDE as f64);
        let image = NSImage::initWithSize(NSImage::alloc(), side);
        // Large too for who has the pointer enlarged in the system; transient mid-tween frames do with 1x/2x.
        let rests = matches!(
            frame,
            Frame::Tool { .. }
                | Frame::Face(FaceMood::Base { light: 0 | 6, press: 0 | 4, gaze: 0 } | FaceMood::Sleep { .. } | FaceMood::Load { .. } | FaceMood::Drag { .. } | FaceMood::Deny { .. })
        );
        for k in [1, 2, 4].into_iter().take(if rests { 3 } else { 2 }) {
            let Some(png) = draw(&tree, SIDE as u32 * k).and_then(|map| map.encode_png().ok()) else { continue };
            if let Some(rep) = NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(&png)) { rep.setSize(side); image.addRepresentation(&rep); }
        }
        let (x, y) = shape.hot();
        Retained::into_raw(NSCursor::initWithImage_hotSpot(NSCursor::alloc(), &image, NSPoint::new(x as f64, y as f64))).cast()
    }
}
#[cfg(windows)]
mod mint {
    use super::*;
    use windows_sys::Win32::{Foundation::POINT, Graphics::Gdi::*, System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW}, UI::{HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI}, WindowsAndMessaging::{CreateIconIndirect, GetCursorPos, ICONINFO}}};
    /// The size the user has the pointer at, on the screen it is on. Here a cursor has one size only.
    pub fn pixels() -> u32 {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (mut base, mut bytes, mut at, mut x, mut y) = (32u32, 4u32, POINT { x: 0, y: 0 }, 96u32, 96u32);
        // SAFETY: each one writes in the variable it is given, of the size it is told.
        unsafe {
            if RegGetValueW(HKEY_CURRENT_USER, wide("Control Panel\\Cursors").as_ptr(), wide("CursorBaseSize").as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut base).cast(), &mut bytes) != 0 { base = 32; }
            GetCursorPos(&mut at);
            GetDpiForMonitor(MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut x, &mut y);
        }
        (base.clamp(32, 256) * x.max(96) / 96).min(512)
    }
    pub fn cursor(shape: Shape, frame: Frame, pixels: u32) -> *mut c_void {
        let Some(map) = tree(frame).and_then(|t| draw(&t, pixels)) else { return std::ptr::null_mut() };
        let side = pixels as i32;
        // SAFETY: the bitmap has room for the pixels that are copied, and the cursor keeps copies of both.
        unsafe {
            let mut head: BITMAPINFO = std::mem::zeroed();
            // A negative height puts the first row on top.
            head.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: side, biHeight: -side, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let colour = CreateDIBSection(std::ptr::null_mut(), &head, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if colour.is_null() || bits.is_null() { return std::ptr::null_mut(); }
            // A cursor takes its colours without the alpha in them, and blue first.
            let out = std::slice::from_raw_parts_mut(bits.cast::<[u8; 4]>(), map.pixels().len());
            for (to, from) in out.iter_mut().zip(map.pixels()) { let c = from.demultiply(); *to = [c.blue(), c.green(), c.red(), c.alpha()]; }
            let none = vec![0u8; (pixels.div_ceil(16) * 2 * pixels) as usize];
            let mask = CreateBitmap(side, side, 1, 1, none.as_ptr().cast());
            let (x, y) = shape.hot();
            let k = pixels as f32 / SIDE;
            let made = CreateIconIndirect(&ICONINFO { fIcon: 0, xHotspot: (x * k).round() as u32, yHotspot: (y * k).round() as u32, hbmMask: mask, hbmColor: colour });
            DeleteObject(colour);
            DeleteObject(mask);
            made
        }
    }
}

/// For the puppet: saves the cursor the system has for this app right now, which is not always the one that was asked for.
#[cfg(feature = "puppet")]
pub fn picture(to: &str) {
    let (frame, cuts) = with(|s| (s.pose.current_frame(), s.cuts.len())).unwrap_or((None, 0));
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSCursor};
        let now = NSCursor::currentCursor();
        let own = with(|s| s.cuts.values().any(|c| std::ptr::eq(c.cast(), objc2::rc::Retained::as_ptr(&now)))).unwrap_or(false);
        let (image, hot) = (now.image(), now.hotSpot());
        let rep = image.TIFFRepresentation().map(|d| NSBitmapImageRep::imageRepsWithData(&d)).and_then(|r| r.iter().max_by_key(|r| r.pixelsWide()));
        // SAFETY: with no properties there is none of a wrong type.
        if let Some(png) = rep.and_then(|r| r.downcast::<NSBitmapImageRep>().ok()).and_then(|r| unsafe { r.representationUsingType_properties(NSBitmapImageFileType::PNG, &objc2_foundation::NSDictionary::new()) }) { let _ = std::fs::write(to, png.to_vec()); }
        eprintln!("puntero {}: {}x{} señala en {},{}", if own { "de Bruh" } else { "del sistema" }, image.size().width, image.size().height, hot.x, hot.y);
    }
    eprintln!("puntero: {:?}, {} dibujos hechos {to}", frame, cuts);
}

/// For the puppet: the button itself, by the way of the system, where the pointer of the window is.
#[cfg(all(feature = "puppet", target_os = "macos"))]
pub fn finger(down: bool, window: &gpui::Window) -> Option<impl FnOnce() + use<>> {
    use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSView};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(RawWindowHandle::AppKit(handle)) = HasWindowHandle::window_handle(window).map(|h| h.as_raw()) else { return None };
    // SAFETY: GPUI gives the view of a window that is alive, on the thread of the interface.
    let Some(host) = unsafe { handle.ns_view.cast::<NSView>().as_ref() }.window() else { return None };
    let at = window.mouse_position();
    let at = objc2_foundation::NSPoint::new((f32::from(at.x) * crate::zoom::now()) as f64, (f32::from(window.viewport_size().height - at.y) * crate::zoom::now()) as f64);
    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(if down { NSEventType::LeftMouseDown } else { NSEventType::LeftMouseUp }, at, NSEventModifierFlags::empty(), 0.0, host.windowNumber(), None, 0, 1, 1.0);
    event.map(|event| move || host.sendEvent(&event))
}

#[cfg(test)]
mod tests {
    use super::{FaceMood, Frame, LIGHTS, Next, PRESSES, Pose, SIDE, Shape, TIP, dress, draw, tiny_skia, tree};
    use gpui::CursorStyle;
    use std::time::{Duration, Instant};

    const TOOLS: [Shape; 8] = [Shape::Text, Shape::Wide, Shape::Tall, Shape::Down, Shape::Up, Shape::Grab, Shape::Held, Shape::Cross];

    fn all_face_moods() -> Vec<FaceMood> {
        let mut all = vec![
            FaceMood::Base { light: 0, press: 0, gaze: 0 },
            FaceMood::Base { light: 0, press: 0, gaze: 1 },
            FaceMood::Base { light: 0, press: 0, gaze: 2 },
            FaceMood::Base { light: 0, press: 0, gaze: 3 },
            FaceMood::Base { light: 0, press: 0, gaze: 4 },
            FaceMood::Base { light: 3, press: 0, gaze: 0 },
            FaceMood::Base { light: 6, press: 0, gaze: 0 },
            FaceMood::Base { light: 6, press: 2, gaze: 0 },
            FaceMood::Base { light: 6, press: 4, gaze: 0 },
            FaceMood::Base { light: 0, press: 4, gaze: 0 },
            FaceMood::Deny { press: 0 },
            FaceMood::Deny { press: 1 },
        ];
        for step in 1..=4 { all.push(FaceMood::Right { step }); }
        for lean in [-1, 0, 1] { for level in 1..=2 { for phase in 0..=1 { all.push(FaceMood::Fast { lean, level, phase }); } } }
        for phase in 0..=5 { all.push(FaceMood::Dizzy { phase }); }
        for stage in 0..=4 { all.push(FaceMood::Sleep { stage }); }
        for phase in 0..=2 { all.push(FaceMood::Wake { phase }); }
        for kind in 0..=2 { for lean in [-1, 0, 1] { all.push(FaceMood::Drag { kind, lean }); } }
        for light in 0..=2 { for spin in 0..8 { all.push(FaceMood::Load { light, spin }); } }
        for phase in 0..=3 { all.push(FaceMood::Spark { phase }); }
        all
    }

    /// Whole inside its square, and with something under the point that presses.
    #[test]
    fn no_drawing_is_cut_and_each_points_with_ink() {
        for mood in all_face_moods() {
            let map = draw(&tree(Frame::Face(mood)).expect("se lee"), 64).unwrap();
            let alpha = |x: u32, y: u32| map.pixel(x, y).unwrap().alpha();
            for i in 0..64 {
                for (x, y) in [(i, 0), (i, 63), (0, i), (63, i)] {
                    assert!(alpha(x, y) < 8, "{mood:?} se corta en {x},{y} (alpha={})", alpha(x, y));
                }
            }
            let (x, y) = Shape::Face.hot();
            assert!(alpha((x * 2.0) as u32, (y * 2.0) as u32) > 200, "{mood:?} no señala con nada");
        }
        for shape in TOOLS {
            for active in [false, true] {
                let map = draw(&tree(Frame::Tool { shape, active }).expect("se lee"), 64).unwrap();
                let alpha = |x: u32, y: u32| map.pixel(x, y).unwrap().alpha();
                for i in 0..64 {
                    for (x, y) in [(i, 0), (i, 63), (0, i), (63, i)] {
                        assert!(alpha(x, y) < 8, "{shape:?} (active={active}) se corta en {x},{y}");
                    }
                }
                let (x, y) = shape.hot();
                assert!(alpha((x * 2.0) as u32, (y * 2.0) as u32) > 200, "{shape:?} no señala con nada");
            }
        }
    }

    /// It is read by its rim over the ink of the night and by its ink or vivid colour over the paper of the day.
    #[test]
    fn every_drawing_has_ink_and_a_white_rim() {
        for mood in [
            FaceMood::Base { light: 0, press: 0, gaze: 0 },
            FaceMood::Right { step: 4 },
            FaceMood::Fast { lean: 1, level: 1, phase: 0 },
            FaceMood::Sleep { stage: 3 },
            FaceMood::Wake { phase: 0 },
            FaceMood::Drag { kind: 0, lean: 0 },
            FaceMood::Load { light: 0, spin: 2 },
            FaceMood::Deny { press: 0 },
        ] {
            let map = draw(&tree(Frame::Face(mood)).unwrap(), 64).unwrap();
            let solid: Vec<_> = map.pixels().iter().filter(|p| p.alpha() > 250).collect();
            assert!(solid.iter().filter(|p| p.red() < 55).count() > 40 && solid.iter().filter(|p| p.red() > 240).count() > 40, "{mood:?}");
        }
        // Coloured gradient states still keep strong contrast against white paper and a bright white rim against night.
        for mood in [
            FaceMood::Base { light: 6, press: 0, gaze: 0 },
            FaceMood::Fast { lean: 1, level: 2, phase: 0 },
            FaceMood::Dizzy { phase: 1 },
            FaceMood::Drag { kind: 1, lean: 0 },
            FaceMood::Spark { phase: 1 },
        ] {
            let map = draw(&tree(Frame::Face(mood)).unwrap(), 64).unwrap();
            let solid: Vec<_> = map.pixels().iter().filter(|p| p.alpha() > 250).collect();
            let non_white = solid.iter().filter(|p| p.red() < 225 || p.green() < 225 || p.blue() < 225).count();
            let white_rim = solid.iter().filter(|p| p.red() > 240 && p.green() > 240 && p.blue() > 240).count();
            assert!(non_white > 120 && white_rim > 40, "{mood:?} (non_white={non_white}, white_rim={white_rim})");
        }
        for shape in TOOLS {
            let map = draw(&tree(Frame::Tool { shape, active: false }).unwrap(), 64).unwrap();
            let solid: Vec<_> = map.pixels().iter().filter(|p| p.alpha() > 250).collect();
            assert!(solid.iter().filter(|p| p.red() < 55).count() > 40 && solid.iter().filter(|p| p.red() > 240).count() > 40, "{shape:?}");
        }
    }

    #[test]
    fn it_lights_up_gives_and_comes_to_rest() {
        let t0 = Instant::now();
        let mut pose = Pose::at(t0);
        pose.on_style(CursorStyle::PointingHand, t0);
        let steps = (1..40).find(|i| !matches!(pose.step(0.016, false, t0 + Duration::from_millis(16 * i)), Next::Fast)).expect("llega");
        assert!((4..=12).contains(&steps), "tarda {steps} pasos");
        assert_eq!(pose.face_mood(CursorStyle::PointingHand), FaceMood::Base { light: LIGHTS as u8, press: 0, gaze: 0 });
        pose.on_button(dress::Button::Left, true, t0 + Duration::from_millis(250));
        assert!((1..8).any(|i| !matches!(pose.step(0.016, false, t0 + Duration::from_millis(250 + 16 * i)), Next::Fast)));
        assert_eq!(pose.face_mood(CursorStyle::PointingHand), FaceMood::Base { light: LIGHTS as u8, press: PRESSES as u8, gaze: 0 });
    }

    #[test]
    fn right_click_shows_curious_menu_peek() {
        let t0 = Instant::now();
        let mut pose = Pose::at(t0);
        pose.on_button(dress::Button::Right, true, t0);
        for i in 1..=8 { pose.step(0.016, false, t0 + Duration::from_millis(16 * i)); }
        assert!(matches!(pose.face_mood(CursorStyle::Arrow), FaceMood::Right { step: 4 }));
        pose.on_button(dress::Button::Right, false, t0 + Duration::from_millis(130));
        // Still visible briefly after quick tap, then settles cleanly back to Base.
        pose.step(0.016, false, t0 + Duration::from_millis(146));
        assert!(matches!(pose.face_mood(CursorStyle::Arrow), FaceMood::Right { .. }));
        for i in 1..=40 { pose.step(0.016, false, t0 + Duration::from_millis(150 + 16 * i)); }
        assert!(matches!(pose.face_mood(CursorStyle::Arrow), FaceMood::Base { .. }));
    }

    #[test]
    fn fast_move_and_shake_trigger_reactions() {
        let t0 = Instant::now();
        let mut pose = Pose::at(t0);
        // Whip cursor rapidly to the right -> Fast sweep.
        for i in 0..5 {
            pose.on_move(i as f32 * 45.0, 100.0, t0 + Duration::from_millis(i * 12));
        }
        pose.step(0.016, false, t0 + Duration::from_millis(60));
        assert!(matches!(pose.face_mood(CursorStyle::Arrow), FaceMood::Fast { lean: 1, .. }));

        // Rapid back-and-forth shake -> Dizzy!
        let mut x = 200.0;
        for i in 1..=8 {
            x += if i % 2 == 0 { 60.0 } else { -60.0 };
            pose.on_move(x, 100.0, t0 + Duration::from_millis(80 + i * 25));
        }
        pose.step(0.016, false, t0 + Duration::from_millis(300));
        assert!(matches!(pose.face_mood(CursorStyle::Arrow), FaceMood::Dizzy { .. }));
    }

    #[test]
    fn sleeps_after_three_seconds_and_wakes_on_move() {
        let t0 = Instant::now();
        let mut pose = Pose::at(t0);
        // At 2.5s -> drowsy (stage 0).
        let next = pose.step(0.016, false, t0 + Duration::from_millis(2500));
        assert!(matches!(next, Next::WaitIdle(_)));
        assert_eq!(pose.face_mood(CursorStyle::Arrow), FaceMood::Sleep { stage: 0 });
        // At 3.05s -> asleep (stage >= 1).
        let next = pose.step(0.016, false, t0 + Duration::from_millis(3050));
        assert_eq!(next, Next::Ambient(360));
        assert!(matches!(pose.face_mood(CursorStyle::Arrow), FaceMood::Sleep { stage: 1..=4 }));
        // Moving wakes Bruh up immediately with a wake blink.
        pose.on_move(12.0, 12.0, t0 + Duration::from_millis(3200));
        pose.step(0.016, false, t0 + Duration::from_millis(3216));
        assert!(matches!(pose.face_mood(CursorStyle::Arrow), FaceMood::Wake { .. }));
    }

    #[test]
    fn dragging_and_loading_states_work_and_respect_reduce_motion() {
        let t0 = Instant::now();
        let mut pose = Pose::at(t0);
        pose.on_loading(true, t0, true);
        let next = pose.step(0.016, false, t0 + Duration::from_millis(16));
        assert_eq!(next, Next::Ambient(85));
        assert!(matches!(pose.face_mood(CursorStyle::Arrow), FaceMood::Load { .. }));
        // Even after 4 seconds while loading, Bruh does not fall asleep.
        pose.step(0.016, false, t0 + Duration::from_secs(4));
        assert!(matches!(pose.face_mood(CursorStyle::Arrow), FaceMood::Load { .. }));
        // Finishing loading sparks briefly.
        pose.on_loading(false, t0 + Duration::from_secs(5), true);
        pose.step(0.016, false, t0 + Duration::from_millis(5016));
        assert!(matches!(pose.face_mood(CursorStyle::Arrow), FaceMood::Spark { .. }));
        // Internal drag & file drag take priority.
        pose.on_app_drag(true, t0 + Duration::from_secs(6));
        assert!(matches!(pose.face_mood(CursorStyle::Arrow), FaceMood::Drag { kind: 0, .. }));
        pose.on_file_drag(true, t0 + Duration::from_secs(6));
        assert!(matches!(pose.face_mood(CursorStyle::Arrow), FaceMood::Drag { kind: 1, .. }));
        // Reduce motion snaps hover/press at once and rests cleanly in sleep.
        let mut still_pose = Pose::at(t0);
        still_pose.on_style(CursorStyle::PointingHand, t0);
        still_pose.on_button(dress::Button::Left, true, t0);
        still_pose.step(0.016, true, t0 + Duration::from_millis(16));
        assert_eq!((still_pose.light, still_pose.press), (1.0, 1.0));
        still_pose.on_button(dress::Button::Left, false, t0 + Duration::from_millis(32));
        assert_eq!(still_pose.step(0.016, true, t0 + Duration::from_secs(4)), Next::Rest);
        assert_eq!(still_pose.face_mood(CursorStyle::PointingHand), FaceMood::Sleep { stage: 2 });
    }

    #[test]
    fn all_interactive_styles_map_with_tip_inside_top_left() {
        for style in [CursorStyle::Arrow, CursorStyle::PointingHand, CursorStyle::ContextualMenu, CursorStyle::DragCopy, CursorStyle::DragLink, CursorStyle::OperationNotAllowed] {
            assert_eq!(Shape::of(style), Some(Shape::Face));
        }
        assert!(TIP.0 < SIDE / 4.0 && TIP.1 < SIDE / 4.0);
    }

    /// Optional helper invoked via `BRUH_CURSOR_SHEET=/path.png cargo test ... render_preview_sheet -- --ignored`
    /// to export a visual contact sheet of all pointer states over light and dark surfaces.
    #[test]
    #[ignore]
    fn render_preview_sheet() {
        let Ok(out) = std::env::var("BRUH_CURSOR_SHEET") else { return };
        let frames: Vec<(&str, Frame)> = vec![
            ("normal", Frame::Face(FaceMood::Base { light: 0, press: 0, gaze: 0 })),
            ("hover", Frame::Face(FaceMood::Base { light: 6, press: 0, gaze: 0 })),
            ("click", Frame::Face(FaceMood::Base { light: 6, press: 4, gaze: 0 })),
            ("right", Frame::Face(FaceMood::Right { step: 4 })),
            ("fast", Frame::Face(FaceMood::Fast { lean: 1, level: 2, phase: 0 })),
            ("dizzy", Frame::Face(FaceMood::Dizzy { phase: 0 })),
            ("drowsy", Frame::Face(FaceMood::Sleep { stage: 0 })),
            ("sleep", Frame::Face(FaceMood::Sleep { stage: 3 })),
            ("wake", Frame::Face(FaceMood::Wake { phase: 0 })),
            ("drag", Frame::Face(FaceMood::Drag { kind: 0, lean: -1 })),
            ("files", Frame::Face(FaceMood::Drag { kind: 1, lean: 0 })),
            ("load", Frame::Face(FaceMood::Load { light: 0, spin: 2 })),
            ("load-hover", Frame::Face(FaceMood::Load { light: 2, spin: 5 })),
            ("spark", Frame::Face(FaceMood::Spark { phase: 1 })),
            ("deny", Frame::Face(FaceMood::Deny { press: 0 })),
            ("text-sel", Frame::Tool { shape: Shape::Text, active: true }),
            ("resize", Frame::Tool { shape: Shape::Wide, active: true }),
            ("held", Frame::Tool { shape: Shape::Held, active: true }),
        ];
        let cols = 6u32;
        let rows = (frames.len() as u32).div_ceil(cols);
        let tile = 112u32;
        let pad = 12u32;
        let w = cols * tile + pad * 2;
        let half_h = rows * tile + pad * 2;
        let mut sheet = tiny_skia::Pixmap::new(w, half_h * 2).unwrap();
        // Top half: light surface (#f5f5f3), bottom half: dark surface (#161618).
        for y in 0..sheet.height() {
            let dark = y >= half_h;
            let bg = if dark { tiny_skia::ColorU8::from_rgba(22, 22, 24, 255) } else { tiny_skia::ColorU8::from_rgba(245, 245, 243, 255) };
            for x in 0..w {
                sheet.pixels_mut()[(y * w + x) as usize] = bg.premultiply();
            }
        }
        let sprite = 96u32;
        for (i, (_, frame)) in frames.iter().enumerate() {
            let icon = draw(&tree(*frame).unwrap(), sprite).unwrap();
            let (col, row) = (i as u32 % cols, i as u32 / cols);
            let ox = pad + col * tile + (tile - sprite) / 2;
            for band in 0..2u32 {
                let oy = band * half_h + pad + row * tile + (tile - sprite) / 2;
                sheet.draw_pixmap(ox as i32, oy as i32, icon.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            }
        }
        sheet.save_png(&out).expect("guarda hoja");
        eprintln!("hoja de punteros guardada en {out} ({w}x{})", half_h * 2);
    }
}
