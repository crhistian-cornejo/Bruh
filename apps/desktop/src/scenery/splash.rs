//! Window-sized silk that contracts into the onboarding card on first launch.
mod orbit;
use super::{beat, press::{self, Done, Job}, splash_silk::{CardTarget, SilkParams}};
use crate::{feel::{curve, ease_in, ease_in_out, ease_out, mix, tap}, float::{self, Screen}, look::shadow, room::Room};
use futures::{StreamExt, channel::mpsc};
use gpui::{prelude::*, *};
use std::{sync::Arc, time::{Duration, Instant}};

const WORDMARK: &[u8] = include_bytes!("../../assets/brands/bruh-wordmark.svg");
const WORDMARK_RATIO: f32 = 170.0 / 459.0;

/// Maximum pixel width for the smooth silk shader texture; upscaled cleanly by Metal while
/// the SVG wordmark and pill button stay crisp at native Retina resolution.
const SILK_MAX_EDGE: f32 = 1280.0;
const FPS: f32 = 60.0;
const SAVING_FPS: f32 = 30.0;

/// Choreography timings (seconds). Setup: the mark is born small and grey silk grows out of it.
/// Action: the silk covers the display and takes Bruh's colour. Resolution: contracts smoothly into
/// the in-app onboarding modal over the freshly-opened blurred app (or dissolves outwards on replay).
const REVEAL_DELAY: f32 = 0.0;
const REVEAL_SECS: f32 = 1.38;
const MARK_DELAY: f32 = 0.08;
const MARK_DUR: f32 = 1.20;
const MARK_FADE_SECS: f32 = 0.42;
const MARK_FROM: f32 = 0.28;
/// How much the settled mark keeps growing, so that it never looks frozen.
const MARK_BREATH: f32 = 1.035;
/// The silk stays in sculpted greys until here.
const COLOR_DELAY: f32 = 1.64;
const COLOR_DUR: f32 = 1.94;
const BLINK_CLOSE: f32 = COLOR_DELAY + 0.16;
const BLINK_OPEN: f32 = COLOR_DELAY + 0.29;
/// The pill waits until the silk has covered the display.
const SKIP_DELAY: f32 = 1.05;
const SKIP_DUR: f32 = 0.40;
const AUTO_CLOSE_SECS: f32 = 4.15;
/// Morphing into the in-app onboarding card is lush and deliberate; standalone replay is crisp.
const AUTO_EXIT_SECS: f32 = 0.96;
const MORPH_EXIT_SECS: f32 = 1.08;
const MANUAL_EXIT_SECS: f32 = 0.58;
const STILL_EXIT_SECS: f32 = 0.16;
/// Gives up waiting for the GPU. Long, so that a slow first pipeline is not mistaken for none.
const FIRST_FRAME_FALLBACK_MS: u64 = 1500;

/// Computes the silk texture resolution capped at `SILK_MAX_EDGE` while preserving exact aspect ratio.
fn silk_extent(width: f32, height: f32) -> (u32, u32) {
    let w = width.max(64.0);
    let h = height.max(64.0);
    let scale = (SILK_MAX_EDGE / w.max(h)).min(1.0);
    (((w * scale).round() as u32).max(64), ((h * scale).round() as u32).max(64))
}

/// Standard snappy UI deceleration for secondary controls.
fn ui_out(t: f32) -> f32 { curve(0.2, 0.0, 0.0, 1.0)(t) }

/// The whole performance as a function of time: `(reveal, color, mark_scale, mark_alpha)`.
fn choreography(elapsed: f32, exit_p: f32, still: bool, morphing: bool) -> (f32, f32, f32, f32) {
    let exit_p = exit_p.clamp(0.0, 1.0);
    if still {
        return (1.0, 1.0, 1.0, 1.0 - exit_p);
    }
    let phase = |from: f32, dur: f32| ((elapsed - from) / dur).clamp(0.0, 1.0);
    // Smooth S-curve so the silk bloom visibly originates from the small logo before sweeping out to the corners.
    let reveal = curve(0.32, 0.0, 0.22, 1.0)(phase(REVEAL_DELAY, REVEAL_SECS));
    let color = curve(0.37, 0.0, 0.22, 1.0)(phase(COLOR_DELAY, COLOR_DUR));
    let breath = ease_in_out(phase(MARK_DELAY + MARK_DUR, AUTO_CLOSE_SECS - MARK_DELAY - MARK_DUR));
    let exit_scale = if morphing {
        mix(1.0, 0.76, ease_in_out((exit_p / 0.50).min(1.0)))
    } else {
        mix(1.0, 1.20, ease_in(exit_p))
    };
    let exit_fade = if morphing {
        1.0 - ease_in_out(((exit_p - 0.16) / 0.34).clamp(0.0, 1.0))
    } else {
        1.0 - ease_in((exit_p * 1.50).clamp(0.0, 1.0))
    };
    let mark_scale = mix(MARK_FROM, 1.0, curve(0.22, 0.0, 0.20, 1.0)(phase(MARK_DELAY, MARK_DUR)))
        * mix(1.0, MARK_BREATH, breath)
        * exit_scale;
    let mark_alpha = ease_out(phase(MARK_DELAY, MARK_FADE_SECS)) * exit_fade;
    (reveal, color, mark_scale, mark_alpha)
}

/// Follow the folds toward the header without moving across the greeting.
fn mark_lift(exit: f32, height: f32, morphing: bool, still: bool) -> f32 {
    if still { return 0.; }
    if !morphing { return -12. * ease_in(exit); }
    -height.min(680.) * 0.22 * ease_in_out((exit / 0.52).min(1.))
}

/// Reuse the exact silhouette and type. Only the two transparent eye cutouts change.
/// Five cached shapes keep the SVG atlas bounded, including on repeated introductions.
fn blink_mark(elapsed: f32, still: bool) -> &'static [u8] {
    if still || !(BLINK_CLOSE..BLINK_OPEN + 0.13).contains(&elapsed) { return WORDMARK; }
    let closed = ((elapsed - BLINK_CLOSE) / 0.09).min(1.0).min((BLINK_OPEN + 0.13 - elapsed) / 0.13);
    let step = (closed * 5.0).round() as usize;
    if step == 0 { return WORDMARK; }
    static FRAMES: std::sync::LazyLock<[Vec<u8>; 5]> = std::sync::LazyLock::new(|| {
        let mark = std::str::from_utf8(WORDMARK).unwrap_or_default();
        let eyes = mark.find("M62.41 ").zip(mark.find("M99.75 ").and_then(|p| mark[p..].find('Z').map(|n| p + n + 1)));
        std::array::from_fn(|index| {
            let Some((first, last)) = eyes else { return WORDMARK.to_vec() };
            let mut svg = mark.to_owned();
            let height = 13.15 - 2.24 * (index + 1) as f32;
            let mut holes = String::new();
            for (x, y) in [(70.59, 90.33), (107.93, 84.67)] {
                let (dx, dy) = (7.55, -1.18);
                holes += &format!("M{} {}a7.65 {height} -9 1 0 {} {}a7.65 {height} -9 1 0 {} {}Z", x-dx, y-dy, 2.*dx, 2.*dy, -2.*dx, -2.*dy);
            }
            svg.replace_range(first..last, &holes);
            svg.into_bytes()
        })
    });
    &FRAMES[step - 1]
}

/// Returns the screen under the pointer, falling back to the primary screen.
pub(super) fn active_screen() -> Screen {
    let all = float::screens();
    let ptr = float::pointer();
    float::under(&all, ptr).unwrap_or(Screen::new(
        float::Rect { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 },
        float::Rect { x: 0.0, y: 28.0, w: 1440.0, h: 800.0 },
        1.0,
    ))
}

/// Opens the window-sized start splash on the active display.
/// When `then_welcome` is true (first launch), silently opens the blurred fresh main app behind
/// the opaque silk and morph-contracts straight into the in-app onboarding modal.
pub fn open(
    screen: Screen,
    frame: float::Rect,
    room: WeakEntity<Room>,
    main_window: Option<AnyWindowHandle>,
    then_welcome: bool,
    size_override: Option<(f32, f32)>,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<Splash>>> {
    let quiet = cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some();
    let (w, h) = size_override.unwrap_or((frame.w / screen.unit.max(1.0), frame.h / screen.unit.max(1.0)));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.0), px(0.0)), size(px(w), px(h))))),
        focus: !quiet,
        show: true,
        kind: WindowKind::Normal,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        titlebar: None,
        window_background: WindowBackgroundAppearance::Transparent,
        ..WindowOptions::default()
    };
    let room_sized = size_override.is_none();
    cx.open_window(options, move |window, cx| {
        let was_regular = if room_sized {
            platform::dress(window, frame, quiet, cx)
        } else {
            platform::dress_sized(window, (w, h), quiet, cx)
        };
        cx.new(|cx| Splash::new(room, main_window, screen, then_welcome, was_regular, quiet, window, cx))
    })
}

pub struct Splash {
    room: WeakEntity<Room>,
    main_window: Option<AnyWindowHandle>,
    screen: Screen,
    focus: FocusHandle,
    then_welcome: bool,
    was_regular: bool,
    quiet: bool,
    dark: bool,
    /// Destination card rect inside the freshly-opened `Room` window for morph contraction.
    morph_card: Option<CardTarget>,
    prepared: bool,
    handed_off: bool,

    soundtrack: Option<std::sync::mpsc::Sender<()>>,
    first_painted: Option<Instant>,
    exiting: Option<Instant>,
    exit_dur: f32,
    /// Closes the splash on its own once the performance is over.
    auto: Option<Task<()>>,
    closed: bool,
    last_alpha: f32,

    /// Silk GPU rendering state.
    image: Option<Arc<RenderImage>>,
    busy: bool,
    stale: bool,
    ticket: u64,
    /// No silk to show: the window fades by itself over a plain tint.
    gpu_failed: bool,
    last_ask: Instant,
    reply: mpsc::UnboundedSender<Done>,

    /// Smoothly damped pointer position (-1..1, -1..1) and activity (0..1).
    ptr_target: (f32, f32),
    ptr_smooth: (f32, f32),
    ptr_active: f32,
    ptr_moved: Option<Instant>,
    last_step: Instant,

    _tasks: Vec<Task<()>>,

    #[cfg(feature = "puppet")]
    held_time: Option<f32>,
    #[cfg(feature = "puppet")]
    held_exit: Option<f32>,
    #[cfg(feature = "puppet")]
    held_color: Option<f32>,
}

impl Splash {
    #[allow(clippy::too_many_arguments)]
    fn new(
        room: WeakEntity<Room>,
        main_window: Option<AnyWindowHandle>,
        screen: Screen,
        then_welcome: bool,
        was_regular: bool,
        quiet: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Splash {
        let (reply, mut told) = mpsc::unbounded();
        let reader = cx.spawn_in(window, async move |this, cx| {
            while let Some(done) = told.next().await {
                if this.update_in(cx, |me, window, cx| me.arrived(done, window, cx)).is_err() {
                    return;
                }
            }
        });

        let dark = resolve_dark(window, cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);

        cx.observe_window_appearance(window, |me, window, cx| {
            let now = resolve_dark(window, cx);
            if me.dark != now {
                me.dark = now;
                me.stale = true;
                cx.notify();
            }
        }).detach();
        cx.observe_window_visibility(window, |_, _, _, cx| cx.notify()).detach();

        // Release GPU pipeline and staging buffer when the splash closes (keep it alive if onboarding took over).
        let gone = reply.clone();
        let room_drop = room.clone();
        cx.on_release(move |_, cx| {
            let keep_silk = room_drop
                .update(cx, |room, cx| {
                    room.parts.scenery.splash = None;
                    let has_onboarding = room.parts.scenery.onboarding.is_some();
                    if !has_onboarding {
                        crate::float::veil(room, false, cx);
                    }
                    has_onboarding
                })
                .unwrap_or(false);
            if !keep_silk {
                press::ask(Job::LeaveSplash, &gone);
            }
        }).detach();

        // Ensure window never stays invisible if no GPU adapter can produce a frame.
        let fallback = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(FIRST_FRAME_FALLBACK_MS)).await;
            let _ = this.update_in(cx, |me, window, cx| {
                if me.first_painted.is_none() {
                    me.gpu_failed = true;
                    me.begin(window, cx);
                    cx.notify();
                }
            });
        });

        Splash {
            room,
            main_window,
            screen,
            focus,
            then_welcome,
            was_regular,
            quiet,
            dark,
            morph_card: None,
            prepared: false,
            handed_off: false,
            soundtrack: None,
            first_painted: quiet.then(Instant::now),
            exiting: None,
            exit_dur: MANUAL_EXIT_SECS,
            auto: None,
            closed: false,
            last_alpha: if quiet { 1.0 } else { 0.0 },
            image: None,
            busy: false,
            stale: true,
            ticket: 0,
            gpu_failed: false,
            last_ask: Instant::now() - Duration::from_secs(1),
            reply,
            ptr_target: (0.0, 0.0),
            ptr_smooth: (0.0, 0.0),
            ptr_active: 0.0,
            ptr_moved: None,
            last_step: Instant::now(),
            _tasks: vec![reader, fallback],
            #[cfg(feature = "puppet")]
            held_time: None,
            #[cfg(feature = "puppet")]
            held_exit: None,
            #[cfg(feature = "puppet")]
            held_color: None,
        }
    }

    /// Starts the clock, and with it the wait to leave (puppet scripts drive their own).
    fn begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.quiet || self.exiting.is_some() {
            self.first_painted.get_or_insert_with(Instant::now);
            return;
        }
        let start = Instant::now();
        self.first_painted = Some(start);
        let volume = self.room.read_with(cx, |room, _| {
            let chimes = &room.body.chimes;
            if chimes.enabled() && chimes.touches() { chimes.volume().clamp(0., 1.) as f32 } else { 0. }
        }).unwrap_or(0.);
        self.soundtrack = orbit::play(volume, start, !cx.reduce_motion(), self.then_welcome);
        let exit_secs = if self.then_welcome { MORPH_EXIT_SECS } else { AUTO_EXIT_SECS };
        self.auto = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs_f32(AUTO_CLOSE_SECS)).await;
            let _ = this.update_in(cx, |me, window, cx| me.leave(exit_secs, window, cx));
        }));
    }

    /// Silently opens the fresh main app window + blurred onboarding modal behind the opaque splash
    /// and captures the modal card's exact screen coordinates for the morph-to-card exit.
    fn prepare_onboarding(&mut self, cx: &mut Context<Self>) {
        if self.prepared || !self.then_welcome {
            return;
        }
        self.prepared = true;
        let Some(main_window) = self.main_window else { return };
        let (room, screen, silk_time, me) = (self.room.clone(), self.screen, self.elapsed(), cx.weak_entity());
        cx.defer(move |cx| {
            let target = main_window
                .update(cx, |_, window, cx| {
                    room.update(cx, |room, cx| super::prepare_onboarding(room, screen, silk_time, window, cx)).ok().flatten()
                })
                .ok()
                .flatten();
            if let Some(target) = target {
                let _ = me.update(cx, |splash, cx| {
                    splash.morph_card = Some(target);
                    splash.stale = true;
                    cx.notify();
                });
            }
        });
    }

    /// Wakes the in-app onboarding modal content and transfers focus to `Room` as the contracted card lands.
    fn trigger_handoff(&mut self, cx: &mut Context<Self>) {
        if self.handed_off || !self.then_welcome {
            return;
        }
        self.handed_off = true;
        let Some(main_window) = self.main_window else { return };
        let (room, silk_time) = (self.room.clone(), self.elapsed());
        cx.defer(move |cx| {
            let _ = main_window.update(cx, |_, window, cx| {
                let _ = room.update(cx, |room, cx| super::handoff_onboarding(room, silk_time, window, cx));
            });
        });
    }

    fn arrived(&mut self, done: Done, window: &mut Window, cx: &mut Context<Self>) {
        match done {
            Done::Splash { ticket, image } if ticket == self.ticket => {
                self.busy = false;
                self.gpu_failed = false;
                match self.image.replace(image) {
                    Some(old) => { let _ = window.drop_image(old); }
                    // The performance starts with the first silk, even if it came after the fallback.
                    None => self.begin(window, cx),
                }
            }
            Done::Failed(why) => {
                eprintln!("splash: {why}");
                self.busy = false;
                self.gpu_failed = true;
                if self.first_painted.is_none() {
                    self.begin(window, cx);
                }
            }
            _ => return,
        }
        cx.notify();
    }

    /// Skips the rest of the introduction: a brisk, clean exit.
    pub fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.soundtrack = None;
        self.leave(MANUAL_EXIT_SECS, window, cx);
    }

    /// Starts the exit choreography and hands off cleanly to the app.
    fn leave(&mut self, secs: f32, window: &mut Window, cx: &mut Context<Self>) {
        if self.exiting.is_some() || self.closed {
            return;
        }
        if self.then_welcome && !self.prepared {
            self.prepare_onboarding(cx);
        }
        self.exiting = Some(Instant::now());
        self.exit_dur = if cx.reduce_motion() { STILL_EXIT_SECS } else { secs };
        self.stale = true;
        super::splashed(cx);
        let duration = self.exit_dur;
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs_f32(duration + 0.04)).await;
            let _ = this.update_in(cx, |me, window, cx| me.finish(window, cx));
        }).detach();
        cx.notify();
    }

    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.closed {
            return;
        }
        self.soundtrack = None;
        self.closed = true;
        let then_welcome = self.then_welcome;
        let was_regular = self.was_regular;
        let main_window = self.main_window;
        let silk_time = self.elapsed();
        let room = self.room.clone();
        platform::fade(window, 0.0);
        window.remove_window();
        cx.defer(move |cx| {
            let mut keep_dock = false;
            if then_welcome {
                if let Some(mw) = main_window {
                    let _ = mw.update(cx, |_, window, cx| {
                        let _ = room.update(cx, |room, cx| {
                            room.parts.scenery.splash = None;
                            keep_dock = room.parts.stage.roomy() || room.parts.scenery.onboarding.is_some();
                            if room.parts.scenery.onboarding.is_some() {
                                super::handoff_onboarding(room, silk_time, window, cx);
                            } else {
                                super::welcome(room, window, cx);
                                keep_dock = true;
                            }
                        });
                    });
                }
            } else {
                let _ = room.update(cx, |room, cx| {
                    room.parts.scenery.splash = None;
                    crate::float::veil(room, false, cx);
                    keep_dock = room.parts.stage.roomy();
                });
            }
            platform::restore_policy(was_regular, keep_dock);
        });
    }

    fn elapsed(&self) -> f32 {
        #[cfg(feature = "puppet")]
        if let Some(t) = self.held_time {
            return t;
        }
        self.first_painted.map_or(0.0, |at| at.elapsed().as_secs_f32())
    }

    fn exit_progress(&self) -> f32 {
        #[cfg(feature = "puppet")]
        if let Some(e) = self.held_exit {
            return e.clamp(0.0, 1.0);
        }
        let Some(at) = self.exiting else { return 0.0 };
        (at.elapsed().as_secs_f32() / self.exit_dur).clamp(0.0, 1.0)
    }

    fn pointer(&mut self, pos: Point<Pixels>, vp: Size<Pixels>) {
        let w = f32::from(vp.width).max(1.0);
        let h = f32::from(vp.height).max(1.0);
        self.ptr_target = ((f32::from(pos.x) / w) * 2.0 - 1.0, (f32::from(pos.y) / h) * 2.0 - 1.0);
        self.ptr_moved = Some(Instant::now());
    }

    /// Advances damped pointer inertia and requests the next Metal silk frame when due.
    fn grow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let still = cx.reduce_motion();
        let seen = self.quiet || window.is_visible();
        let now = Instant::now();
        let dt = (now - self.last_step).as_secs_f32().min(0.08);
        self.last_step = now;

        // Smooth viscous pointer damping so the silk responds like heavy satin.
        let want_active = if still {
            0.0
        } else if let Some(moved) = self.ptr_moved {
            if moved.elapsed().as_secs_f32() < 3.0 { 1.0 } else { 0.0 }
        } else {
            0.0
        };
        let damp = (dt * 4.5).min(1.0);
        self.ptr_smooth.0 += (self.ptr_target.0 - self.ptr_smooth.0) * damp;
        self.ptr_smooth.1 += (self.ptr_target.1 - self.ptr_smooth.1) * damp;
        self.ptr_active += (want_active - self.ptr_active) * (dt * 2.8).min(1.0);

        let vp = window.viewport_size();
        let (vw, vh) = (f32::from(vp.width).max(64.0), f32::from(vp.height).max(64.0));
        let elapsed = self.elapsed();
        let exit_p = self.exit_progress();
        let morphing = self.morph_card.is_some();
        let (reveal, color, ..) = choreography(elapsed, exit_p, still, morphing);
        #[cfg(feature = "puppet")]
        let color = self.held_color.unwrap_or(color);

        // Once the full-screen silk is 100% opaque, silently open the blurred fresh app behind it.
        if self.then_welcome && !self.prepared && !self.quiet && (reveal >= 0.99 || still) {
            self.prepare_onboarding(cx);
        }
        // As the silk locks onto the onboarding card bounds, wake the card's content & notch->humanoid reveal.
        if self.then_welcome && !self.handed_off && exit_p >= 0.36 {
            self.trigger_handoff(cx);
        }

        // The shader draws the soft entrance and exit with real alpha; the native window only
        // waits for the first frame. Without silk, or with reduced motion, the window fades itself.
        if !self.quiet && !self.closed && self.first_painted.is_some() {
            let alpha = if still || self.gpu_failed {
                let fade_in = if still { 1.0 } else { ease_out((elapsed / MARK_FADE_SECS).clamp(0.0, 1.0)) };
                (fade_in * (1.0 - ease_in_out(exit_p))).clamp(0.0, 1.0)
            } else {
                1.0
            };
            if (alpha - self.last_alpha).abs() > 0.002 {
                platform::fade(window, alpha);
                self.last_alpha = alpha;
            }
        }

        let pace = if super::power::saving() { SAVING_FPS } else { FPS };
        let passed = self.last_ask.elapsed().as_secs_f32();
        let due = self.image.is_none()
            || self.stale
            || if still { self.exiting.is_some() } else { seen && passed >= 0.85 / pace };
        // A card that already failed is not asked again at every frame.
        let hopeless = self.gpu_failed && self.image.is_none();

        if due && !hopeless && !self.busy {
            let tex = silk_extent(vw, vh);
            let params = SilkParams {
                size: (vw, vh),
                scale: window.scale_factor(),
                time: elapsed,
                pointer: self.ptr_smooth,
                pointer_active: self.ptr_active,
                dark: self.dark,
                reveal,
                exit: exit_p,
                color,
                still,
                morph_card: self.morph_card,
                banner: false,
                banner_radius_pt: self.morph_card.map_or(24.0, |c| c.radius_pt),
                banner_fade_y: self.morph_card.map_or(0.46, |c| c.fade_y),
            };
            self.busy = true;
            self.stale = false;
            self.last_ask = now;
            self.ticket += 1;
            press::ask(Job::Splash { ticket: self.ticket, size: tex, told: params.bytes() }, &self.reply);
        }

        // Only request frames while animating; in reduced motion at rest, ask for zero frames.
        let ui_animating = (!still && (elapsed < COLOR_DELAY + COLOR_DUR + 0.1 || self.exiting.is_some()))
            || (still && self.exiting.is_some());
        if seen && !still {
            beat::again(("splash-silk", cx.entity_id()).into(), pace, window, cx);
        }
        if ui_animating {
            window.request_animation_frame();
        }
    }

    #[cfg(feature = "puppet")]
    pub fn order(&mut self, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Self>) {
        match what {
            "splash_t" => {
                self.held_time = rest.parse::<f32>().ok();
                self.held_exit = None;
                self.first_painted.get_or_insert_with(Instant::now);
                self.stale = true;
            }
            // Anything that is not a number gives the colour back to the clock.
            "splash_color" => {
                self.held_color = rest.parse::<f32>().ok().map(|c| c.clamp(0.0, 1.0));
                self.stale = true;
            }
            "splash_roce" => {
                let mut n = rest.split_whitespace().filter_map(|v| v.parse::<f32>().ok());
                if let (Some(x), Some(y)) = (n.next(), n.next()) {
                    self.ptr_target = (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0));
                    self.ptr_smooth = self.ptr_target;
                    self.ptr_active = 1.0;
                    self.ptr_moved = Some(Instant::now());
                    self.stale = true;
                }
            }
            "splash_salir" => {
                if let Ok(p) = rest.parse::<f32>() {
                    self.held_exit = Some(p.clamp(0.0, 1.0));
                    self.stale = true;
                } else {
                    self.dismiss(window, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }
}

impl Render for Splash {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.grow(window, cx);
        let still = cx.reduce_motion();
        let elapsed = self.elapsed();
        let exit_p = self.exit_progress();
        let dark = self.dark;

        let vp = window.viewport_size();
        let vw = f32::from(vp.width).max(320.0);

        // The mark grows out of the centre and either fades cleanly during card morph or leaves outwards.
        let (_, _, mark_scale, mark_alpha) = choreography(elapsed, exit_p, still, self.morph_card.is_some());
        let mark_shift = mark_lift(exit_p, f32::from(vp.height), self.morph_card.is_some(), still);

        // Staggered entrance for the «Omitir introducción» pill; it is the first to leave.
        let skip_in = if still { 1.0 } else { ui_out(((elapsed - SKIP_DELAY) / SKIP_DUR).clamp(0.0, 1.0)) };
        let skip_out = 1.0 - ease_in((exit_p * 2.4).clamp(0.0, 1.0));
        let skip_alpha = (skip_in * skip_out).clamp(0.0, 1.0);
        let skip_shift = if still { 0.0 } else { mix(10.0, 0.0, skip_in) + 6.0 * ease_in(exit_p) };

        let mark_w = (vw * 0.188).clamp(180.0, 282.0);
        let mark_h = mark_w * WORDMARK_RATIO;

        let ink: Hsla = if dark { rgb(0xf5f5f5).into() } else { rgb(0x141414).into() };

        // Scaled as a sprite, not laid out again: one raster for the whole performance, and the
        // slow breathing moves in subpixels instead of jumping from one whole pixel to the next.
        let wordmark = div()
            .relative()
            .w(px(mark_w))
            .h(px(mark_h))
            .opacity(mark_alpha)
            .child(
                svg()
                    .data(blink_mark(elapsed, still || exit_p > 0.0))
                    .size_full()
                    .text_color(ink)
                    .with_transformation(
                        Transformation::scale(size(mark_scale, mark_scale)).with_translation(point(px(0.0), px(mark_shift))),
                    ),
            );

        // Restrained frosted keycap pill in the bottom-right corner; no size jitter on press.
        let skip_label = t!("Omitir introducción");
        let pill = tap("splash-skip", move |p, _, _| {
            let (bg, border, text, shadows) = if dark {
                (
                    linear_gradient(
                        180.0,
                        linear_color_stop(white().opacity(0.15 + 0.06 * p.light), 0.0),
                        linear_color_stop(white().opacity(0.09 + 0.05 * p.light), 1.0),
                    ),
                    white().opacity(0.16 + 0.08 * p.light),
                    Hsla::from(rgb(0xf2f2f2)),
                    vec![
                        BoxShadow {
                            color: white().opacity(0.14),
                            offset: point(px(0.0), px(1.0)),
                            blur_radius: px(0.0),
                            spread_radius: px(0.0),
                            inset: true,
                        },
                        shadow(0.18, 2.0, 1.0),
                        shadow(0.28, 10.0, 3.0),
                    ],
                )
            } else {
                (
                    linear_gradient(
                        180.0,
                        linear_color_stop(white().opacity(0.88 + 0.08 * p.light), 0.0),
                        linear_color_stop(white().opacity(0.76 + 0.10 * p.light), 1.0),
                    ),
                    black().opacity(0.08 + 0.04 * p.light),
                    Hsla::from(rgb(0x1a1a1a)),
                    vec![
                        BoxShadow {
                            color: white().opacity(0.92),
                            offset: point(px(0.0), px(1.0)),
                            blur_radius: px(0.0),
                            spread_radius: px(0.0),
                            inset: true,
                        },
                        shadow(0.04, 2.0, 1.0),
                        shadow(0.08, 10.0, 3.0),
                    ],
                )
            };
            div()
                .h(px(32.0))
                .px(px(16.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(bg)
                .border(px(0.5))
                .border_color(border)
                .shadow(shadows)
                .text_color(text)
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .child(skip_label)
        })
        .h(px(32.0))
        .aria_label(skip_label)
        .on_click(cx.listener(|me, _, window, cx| me.dismiss(window, cx)));

        // Transparent, so the desktop stays as it was while the silk grows over it.
        let bare = self.gpu_failed && self.image.is_none() && self.first_painted.is_some();
        let ground: Hsla = if !bare {
            transparent_black()
        } else {
            Hsla::from(if dark { rgb(0x121212) } else { rgb(0xe8e8e8) }).opacity(0.94)
        };
        let me = cx.entity().downgrade();
        let canvas_vp = vp;

        div()
            .id("start-splash")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(ground)
            .font_family(crate::dressing::letter())
            .on_key_down(cx.listener(|me, e: &KeyDownEvent, window, cx| {
                if !e.is_held && matches!(e.keystroke.key.as_str(), "escape" | "enter" | "space") {
                    me.dismiss(window, cx);
                }
            }))
            // Track pointer motion across the entire splash surface for viscous silk response.
            .child(
                canvas(|_, _, _| {}, move |_, _, window, _| {
                    window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                        if phase == DispatchPhase::Bubble {
                            let _ = me.update(cx, |me, _| me.pointer(e.position, canvas_vp));
                        }
                    });
                })
                .absolute()
                .inset_0(),
            )
            // Full-bleed Metal WGSL silk layer.
            .when_some(self.image.clone(), |d, image| {
                d.child(img(ImageSource::Render(image)).absolute().inset_0().size_full())
            })
            // Centered Bruh wordmark.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(wordmark),
            )
            // Bottom-right «Omitir introducción» pill.
            .child(
                div()
                    .absolute()
                    .right(px(28.0))
                    .bottom(px(26.0 - skip_shift))
                    .opacity(skip_alpha)
                    .child(pill),
            )
    }
}

fn resolve_dark(window: &Window, cx: &mut App) -> bool {
    let system = match std::env::var("BRUH_LOOK").as_deref() {
        Ok("claro") => false,
        Ok("oscuro") => true,
        _ => matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark),
    };
    super::dark(system, cx)
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use objc2::{Encode, Encoding, class, msg_send, runtime::AnyObject};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    #[repr(C)] #[derive(Clone, Copy)] struct Point { x: f64, y: f64 }
    #[repr(C)] #[derive(Clone, Copy)] struct Size { w: f64, h: f64 }
    #[repr(C)] #[derive(Clone, Copy)] struct Frame { at: Point, size: Size }
    // SAFETY: exact C ABI layouts of CGPoint, CGSize and CGRect.
    unsafe impl Encode for Point { const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]); }
    unsafe impl Encode for Size { const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]); }
    unsafe impl Encode for Frame { const ENCODING: Encoding = Encoding::Struct("CGRect", &[Point::ENCODING, Size::ENCODING]); }

    const NIL: *mut AnyObject = std::ptr::null_mut();
    // Above the workspace during handoff, below menu, Dock and system panels.
    const OVERLAY_LEVEL: isize = 3;

    fn ns_window(window: &Window) -> Option<*mut AnyObject> {
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw() else { return None };
        let view = handle.ns_view.as_ptr() as *mut AnyObject;
        // SAFETY: GPUI gives the live content NSView on the main thread.
        let host: *mut AnyObject = unsafe { msg_send![view, window] };
        (!host.is_null()).then_some(host)
    }

    fn primary_height() -> f64 {
        // SAFETY: AppKit on the main thread.
        unsafe {
            let all: *mut AnyObject = msg_send![class!(NSScreen), screens];
            let count: usize = msg_send![all, count];
            if count == 0 { return 0.0; }
            let first: *mut AnyObject = msg_send![all, objectAtIndex: 0usize];
            let f: Frame = msg_send![first, frame];
            f.size.h
        }
    }

    unsafe fn configure_borderless(w: *mut AnyObject, level: isize) {
        unsafe {
            // Changing styleMask drops firstResponder; preserve it so Escape/Enter work at once.
            let first: *mut AnyObject = msg_send![w, firstResponder];
            let _: () = msg_send![w, setStyleMask: 0usize];
            if !first.is_null() {
                let _: bool = msg_send![w, makeFirstResponder: first];
            }
            let _: () = msg_send![w, setHasShadow: false];
            let _: () = msg_send![w, setMovable: false];
            let _: () = msg_send![w, setRestorable: false];
            let _: () = msg_send![w, setHidesOnDeactivate: true];
            let _: () = msg_send![w, setAnimationBehavior: 2isize];
            let _: () = msg_send![w, setAcceptsMouseMovedEvents: true];
            let _: () = msg_send![w, setOpaque: false];
            let clear: *mut AnyObject = msg_send![class!(NSColor), clearColor];
            let _: () = msg_send![w, setBackgroundColor: clear];
            let _: () = msg_send![w, setLevel: level];
            let view: *mut AnyObject = msg_send![w, contentView];
            let _: () = msg_send![view, setWantsLayer: true];
            let layer: *mut AnyObject = msg_send![view, layer];
            if !layer.is_null() {
                let _: () = msg_send![layer, setCornerRadius: 18.0f64];
                let _: () = msg_send![layer, setMasksToBounds: true];
            }
            let behavior: usize = 1 << 1;
            let _: () = msg_send![w, setCollectionBehavior: behavior];
        }
    }

    fn present(w: *mut AnyObject, quiet: bool) -> bool {
        // SAFETY: live NSWindow on the main thread.
        unsafe {
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let policy: isize = msg_send![app, activationPolicy];
            let was_regular = policy == 0;
            if quiet {
                let _: () = msg_send![w, setAlphaValue: 1.0f64];
                let _: () = msg_send![w, orderBack: NIL];
            } else {
                let _: () = msg_send![w, setAlphaValue: 0.0f64];
                let _: bool = msg_send![app, setActivationPolicy: 0isize];
                let _: () = msg_send![w, makeKeyAndOrderFront: NIL];
                let _: () = msg_send![app, activateIgnoringOtherApps: true];
            }
            was_regular
        }
    }

    pub fn dress(window: &mut Window, frame: float::Rect, quiet: bool, cx: &mut App) -> bool {
        let Some(w) = ns_window(window) else { return true };
        let floor = primary_height();
        let rect = Frame {
            at: Point { x: frame.x as f64, y: floor - frame.bottom() as f64 },
            size: Size { w: frame.w as f64, h: frame.h as f64 },
        };
        // SAFETY: live NSWindow on the main thread.
        unsafe {
            // A script must not cover the user while it takes its pictures in the background.
            configure_borderless(w, if quiet { 0 } else { OVERLAY_LEVEL });
            let _: () = msg_send![w, setFrame: rect, display: true];
        }
        window.bounds_changed(cx);
        present(w, quiet)
    }

    pub fn dress_sized(window: &mut Window, (width, height): (f32, f32), quiet: bool, cx: &mut App) -> bool {
        let Some(w) = ns_window(window) else { return true };
        let floor = primary_height();
        let rect = Frame {
            at: Point { x: 40.0, y: (floor - height as f64 - 40.0).max(0.0) },
            size: Size { w: width as f64, h: height as f64 },
        };
        // SAFETY: live NSWindow on the main thread.
        unsafe {
            configure_borderless(w, 0);
            let _: () = msg_send![w, setFrame: rect, display: true];
        }
        window.bounds_changed(cx);
        present(w, quiet)
    }

    pub fn fade(window: &Window, alpha: f32) {
        let Some(w) = ns_window(window) else { return };
        // SAFETY: live NSWindow on the main thread.
        unsafe { let _: () = msg_send![w, setAlphaValue: alpha.clamp(0.0, 1.0) as f64]; }
    }

    pub fn restore_policy(was_regular: bool, keep_dock: bool) {
        if was_regular || keep_dock { return; }
        // SAFETY: AppKit on the main thread; return to desktop-companion policy if no main window is open.
        unsafe {
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let _: bool = msg_send![app, setActivationPolicy: 1isize];
        }
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{Foundation::HWND, Graphics::Dwm::DwmSetWindowAttribute, UI::WindowsAndMessaging::*};

    fn hwnd(window: &Window) -> Option<HWND> {
        let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw() else { return None };
        Some(handle.hwnd.get() as HWND)
    }

    unsafe fn configure(w: HWND, quiet: bool) {
        unsafe {
            let style = GetWindowLongPtrW(w, GWL_STYLE);
            let clean = (style & !((WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX) as isize)) | WS_POPUP as isize;
            SetWindowLongPtrW(w, GWL_STYLE, clean);
            let ex = GetWindowLongPtrW(w, GWL_EXSTYLE);
            SetWindowLongPtrW(w, GWL_EXSTYLE, ex | WS_EX_LAYERED as isize);
            SetLayeredWindowAttributes(w, 0, if quiet { 255 } else { 0 }, LWA_ALPHA);
            // Rounded window corners without the system frame border.
            for (what, value) in [(33u32, 2u32), (34, 0xFFFF_FFFE), (2, 1)] {
                DwmSetWindowAttribute(w, what, (&value as *const u32).cast(), 4);
            }
        }
    }

    pub fn dress(window: &mut Window, frame: float::Rect, quiet: bool, cx: &mut App) -> bool {
        let Some(w) = hwnd(window) else { return true };
        // SAFETY: live HWND on the UI thread.
        unsafe {
            configure(w, quiet);
            let flags = SWP_FRAMECHANGED | if quiet { SWP_NOACTIVATE } else { 0 };
            SetWindowPos(
                w,
                // Keep the silk above the room during handoff.
                if quiet { HWND_BOTTOM } else { HWND_TOPMOST },
                frame.x.round() as i32,
                frame.y.round() as i32,
                frame.w.round() as i32,
                frame.h.round() as i32,
                flags,
            );
            if !quiet { SetForegroundWindow(w); }
        }
        window.bounds_changed(cx);
        true
    }

    pub fn dress_sized(window: &mut Window, (width, height): (f32, f32), quiet: bool, cx: &mut App) -> bool {
        let Some(w) = hwnd(window) else { return true };
        // SAFETY: live HWND on the UI thread.
        unsafe {
            configure(w, quiet);
            SetWindowPos(w, if quiet { HWND_BOTTOM } else { HWND_TOP }, 40, 40, width.round() as i32, height.round() as i32, SWP_FRAMECHANGED | if quiet { SWP_NOACTIVATE } else { 0 });
        }
        window.bounds_changed(cx);
        true
    }

    pub fn fade(window: &Window, alpha: f32) {
        let Some(w) = hwnd(window) else { return };
        // SAFETY: live layered HWND on the UI thread.
        unsafe { SetLayeredWindowAttributes(w, 0, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8, LWA_ALPHA); }
    }

    pub fn restore_policy(_was_regular: bool, _keep_dock: bool) {}
}

#[cfg(not(any(target_os = "macos", windows)))]
mod platform {
    use super::*;
    pub fn dress(_: &mut Window, _: float::Rect, _: bool, _: &mut App) -> bool { true }
    pub fn dress_sized(_: &mut Window, _: (f32, f32), _: bool, _: &mut App) -> bool { true }
    pub fn fade(_: &Window, _: f32) {}
    pub fn restore_policy(_: bool, _: bool) {}
}

#[cfg(test)]
mod tests {
    use super::{blink_mark, choreography, silk_extent, WORDMARK, COLOR_DELAY};

    #[test]
    fn mark_follows_the_fold_only_when_moving_into_welcome() {
        assert_eq!(super::mark_lift(0.4, 680., true, true), 0.);
        assert_eq!(super::mark_lift(0., 680., true, false), 0.);
        assert!(super::mark_lift(0.35, 680., true, false) < -80.);
        assert!(super::mark_lift(0.35, 680., false, false) > -12.);
    }

    #[test]
    fn orejas_blinks_once_as_colour_arrives() {
        let peak = COLOR_DELAY + 0.26;
        assert_ne!(blink_mark(peak, false), WORDMARK);
        assert_eq!(blink_mark(peak, true), WORDMARK);
        assert_eq!(blink_mark(peak - 0.3, false), WORDMARK);
        assert_eq!(blink_mark(peak + 0.3, false), WORDMARK);
    }


    #[test]
    fn mark_grows_then_silk_turns_from_grey_to_colour_and_leaves_outwards() {
        let (_, color, scale, _) = choreography(0.0, 0.0, false, false);
        assert!((scale - 0.28).abs() < 0.001 && color == 0.0);
        let (reveal, color, ..) = choreography(1.6, 0.0, false, false);
        assert!(reveal >= 0.99 && color == 0.0);
        let (_, color, ..) = choreography(3.9, 0.0, false, false);
        assert!(color >= 0.99);
        let (.., settled, shown) = choreography(4.15, 0.0, false, false);
        let (.., leaving, fading) = choreography(4.15, 0.5, false, false);
        assert!(leaving > 1.0 && leaving > settled);
        assert!(fading > 0.0 && fading < shown);
        let (.., morph_s, morph_a) = choreography(4.15, 0.5, false, true);
        assert!(morph_s < settled && morph_a == 0.0);
        assert_eq!(choreography(0.0, 0.0, true, false), (1.0, 1.0, 1.0, 1.0));
    }

    #[test]
    fn silk_texture_caps_long_edge_and_keeps_aspect() {
        let (w, h) = silk_extent(2560.0, 1440.0);
        assert_eq!((w, h), (1280, 720));
        let (w2, h2) = silk_extent(1512.0, 982.0);
        assert_eq!(w2, 1280);
        assert!((w2 as f32 / h2 as f32 - 1512.0 / 982.0).abs() < 0.01);
    }
}
