//! The notch's own window: what it is told, the pointer, and how its shape moves. On the Mac the window always has the room of the
//! open player, so nothing is resized while the island springs; its empty part lets every click through. Adapted from monoBOT's
//! `notch/mod.rs` (MIT).
use super::{feed::*, paint, platform::{self, Display, PointerWatch, Responsive}, rules::{self, *}};
use crate::{face::Face, feel::{self, Moving}, room::Room};
use bruh_figure::Mood;
use bruh_system::rhythm::Rhythm;
use futures::{StreamExt, channel::mpsc};
use gpui::{prelude::*, *};
use std::time::{Duration, Instant};

/// The window has one size for every shape where what is empty of it lets the clicks through.
const ONE_ROOM: bool = cfg!(target_os = "macos");

/// Milliseconds between draws while something plays.
const LIVELY: u64 = 33;

/// The island's four numbers, each with a spring of its own that keeps its speed when the goal changes half way.
pub struct Motion { axes: [Moving; 4], pub from: Frame, pub target: Frame, started: Instant }
impl Motion {
    fn new(from: Frame) -> Motion { Motion { axes: [from.x, from.y, from.width, from.height].map(Moving::new), from, target: from, started: Instant::now() } }
    fn aim(&mut self, target: Frame, now: Instant) {
        self.from = self.frame(now);
        let (duration, bounce) = spring(self.from, target);
        for (axis, goal) in self.axes.iter_mut().zip([target.x, target.y, target.width, target.height]) { axis.to(goal, feel::spring(duration, bounce)); }
        (self.target, self.started) = (target, now);
    }
    fn frame(&self, at: Instant) -> Frame { let [x, y, width, height] = self.axes.map(|a| a.value_at(at)); Frame { x, y, width, height: height.max(0.0) } }
    fn moving(&self) -> bool { self.axes.iter().any(Moving::moving) }
}

pub struct Notch {
    pub room: WeakEntity<Room>, pub main: AnyWindowHandle,
    pub display: Display,
    /// How round it is, as a scale of its corners.
    pub scale: f32,
    /// What plays. The last one stays while the wings fold, so that they do not empty before they close.
    pub tune: Option<Tune>, pub worn: Option<Tune>, paused: Option<Instant>,
    pub open: bool, pub hovered: bool, pub hover: Option<Task<()>>,
    /// «Se esconde en» is the notch, and whether he is up under it for a call.
    pub hides: bool, pub avatar_up: bool,
    pub motion: Option<Motion>, pub shown: Frame, placed: Option<Frame>,
    /// Bruh, dancing. He only exists while something plays: at rest nothing of him runs or takes memory.
    pub face: Option<Entity<Face>>,
    /// What sounded lately, the newest on the right.
    pub heard: [f32; paint::BARS], pub lyrics: bool,
    pub scrub: Option<f32>, pub over_track: bool,
    /// What waits for a yes, when it has to come out of here.
    pub asked: super::ask::Asked,
    /// The files it keeps, and whether it takes any.
    pub tray: super::tray::Tray, pub takes: bool,
    /// Who is at work.
    pub work: super::crew::Work,
    /// The moment of the woven letters: it only runs while something plays, and goes on from where it stopped.
    pub woven: f32,
    /// The colours of those letters, on their way to the ones of the song.
    pub cloth: super::weave::Cloth, wanted: super::weave::Cloth,
    /// How far two fingers have gone to a side, nothing once it has counted, and when they last moved.
    pub swipe: (Option<f32>, Option<Instant>),
    /// The control under the pointer, whose name takes the place of the album.
    pub named: Option<&'static str>,
    /// A script stops time here to take a picture half way, and shows made up data, so what the window says is left out.
    pub freeze: Option<f32>, pub staged: bool,
    pub watch: Option<PointerWatch>, _watching: Option<Task<()>>, awake: Option<Responsive>, ticking: Option<Task<()>>,
}

impl Notch {
    pub fn new(room: WeakEntity<Room>, main: AnyWindowHandle, display: Display, scale: f32, script: bool, window: &mut Window, cx: &mut Context<Self>) -> Notch {
        platform::style(window);
        let (send, mut pointer) = mpsc::unbounded::<bool>();
        let watch = if script { None } else { platform::watch_pointer(window, send) };
        let watching = watch.is_some().then(|| cx.spawn_in(window, async move |this, cx| while let Some(on) = pointer.next().await {
            if this.update(cx, |notch, cx| notch.hover_changed(on, cx)).is_err() { return; }
        }));
        // It comes out of the camera, or of the edge.
        let shown = frame(&display.screen, Shape::Gone);
        Notch {
            room, main, display, scale, tune: None, worn: None, paused: None, open: false, hovered: false, hover: None, hides: false, avatar_up: false,
            motion: None, shown, placed: None, face: None, heard: [0.0; paint::BARS], lyrics: true, scrub: None, over_track: false, asked: Default::default(), tray: Default::default(), takes: false, work: Default::default(), woven: 0.0, cloth: Default::default(), wanted: Default::default(), swipe: (None, None), named: None,
            freeze: None, staged: false, watch, _watching: watching, awake: None, ticking: None,
        }
    }

    // MARK: What it is told

    pub fn take(&mut self, tune: Option<Tune>, lyrics: bool, hides: bool, cx: &mut Context<Self>) {
        if self.staged { return; }
        if (self.lyrics, self.hides) != (lyrics, hides) { (self.lyrics, self.hides) = (lyrics, hides); self.settle(cx); }
        self.hear(tune, cx);
    }
    pub fn hear(&mut self, tune: Option<Tune>, cx: &mut Context<Self>) {
        match (&self.tune, &tune) { (Some(a), Some(b)) if a.like(b) => return, (None, None) => return, _ => {} }
        let playing = tune.as_ref().is_some_and(Tune::playing);
        if playing { self.paused = None; } else if self.paused.is_none() { self.paused = Some(Instant::now()); }
        if let (Some(old), Some(new)) = (&self.tune, &tune)
            && (old.song.media_id != new.song.media_id || old.song.title != new.song.title || new.song.duration <= 0.0) {
            if self.scrub.take().is_some() { self.close_when_outside(cx); }
        }
        if tune.is_some() { self.worn = tune.clone(); } else {
            (self.open, self.scrub, self.over_track, self.named, self.hover, self.awake) = (false, None, false, None, None, None);
        }
        if let Some(t) = &tune {
            self.wanted = super::weave::Cloth::of(t.tones);
            // What stands still, or was not there, has nothing to walk from.
            if self.tune.is_none() || !playing || cx.reduce_motion() { self.cloth = self.wanted; }
        }
        self.tune = tune;
        self.settle(cx);
    }
    /// Something it shows changed: his mood, the clock and the draw follow.
    pub fn settle(&mut self, cx: &mut Context<Self>) {
        self.pose(cx);
        self.tick(cx);
        cx.notify();
    }
    /// Whether there is any reason for its window to be there. Over a camera a paused song can be played again from it.
    pub fn needed(&self) -> bool { !self.work.round.is_empty() || self.tray.open || self.takes && !self.tray.files.is_empty() || !self.asked.all.is_empty() || self.hides || self.tune.is_some() && (!self.floating() || self.shape() != Shape::Gone) || self.motion.is_some() }

    // MARK: Its clock

    pub fn sounds(&self) -> bool { self.tune.as_ref().is_some_and(Tune::playing) }
    /// How often something on it changes by itself; nothing while it rests.
    fn pace(&self, cx: &App) -> Option<u64> {
        let shape = self.shape();
        if self.tune.as_ref().is_some_and(Tune::playing) && matches!(shape, Shape::Playing | Shape::Open) { return Some(if cx.reduce_motion() { 500 } else { LIVELY }); }
        // Beside who works the wave goes at its own pace.
        if shape == Shape::Busy && self.sounds() { return Some(if cx.reduce_motion() { 500 } else { LIVELY }); }
        if matches!(shape, Shape::Busy | Shape::Working(_)) { return Some(if !self.work.lively() { 250 } else if cx.reduce_motion() { 1000 } else if self.work.open { LIVELY } else { 2 * LIVELY }); }
        // Paused, only the moment it goes is waited for.
        (shape == Shape::Playing).then_some(500)
    }
    pub fn tick(&mut self, cx: &mut Context<Self>) {
        if self.ticking.is_some() || self.pace(cx).is_none() { return; }
        self.ticking = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(Some(wait)) = this.update(cx, |notch, cx| notch.pace(cx)) else { break };
                cx.background_executor().timer(Duration::from_millis(wait)).await;
                if this.update(cx, |notch, cx| notch.beat(cx)).is_err() { return; }
            }
            // One more, for the shape it stopped in.
            let _ = this.update(cx, |notch, cx| { notch.ticking = None; cx.notify(); });
        }));
    }
    fn beat(&mut self, cx: &mut Context<Self>) {
        self.work_beat(cx);
        // The letters of who works go at the pace of its own clock, slower while it is closed.
        if !cx.reduce_motion() && self.work.lively() && matches!(self.shape(), Shape::Busy | Shape::Working(_)) { self.woven += if self.work.open || self.sounds() { 1.0 } else { 2.0 } * LIVELY as f32 / 1000.0; }
        if self.tune.as_ref().is_some_and(Tune::playing) {
            self.cloth = self.cloth.toward(self.wanted, if cx.reduce_motion() { 1.0 } else { 0.14 });
            if !cx.reduce_motion() && matches!(self.shape(), Shape::Playing | Shape::Open) { self.woven += LIVELY as f32 / 1000.0; }
            // What the system lets him hear while he dances; else a beat of his own, as nothing is captured only to draw this.
            let real = if self.staged { None } else { self.room.update(cx, |room, _| room.music.as_mut().filter(|m| m.view.active).map(|m| m.signal())).ok().flatten() }.filter(|r| r.level > 0.003);
            let rhythm = real.clone().unwrap_or_else(|| Rhythm::example(20.0 + paint::clock(), 0));
            self.heard.rotate_left(1);
            self.heard[paint::BARS - 1] = real.map_or(0.0, |r| r.level.max(r.pulse * 0.85));
            if let Some(face) = &self.face { let calm = !self.open; face.read(cx).pose(|p| { p.rhythm = (&rhythm).into(); p.intensity = if calm { 0.55 } else { 1.0 }; }); }
        }
        cx.notify();
    }
    /// Between the wings he has no room to jump: he dances for real once it is open.
    fn pose(&mut self, cx: &mut Context<Self>) {
        let playing = self.tune.as_ref().is_some_and(Tune::playing);
        let thinking = self.tune.as_ref().is_some_and(|t| t.thinking);
        if let Some(face) = &self.face { face.read(cx).pose(|p| (p.mood, p.intensity) = if thinking { (Mood::Thinking, 0.4) } else if playing { (Mood::Warm, 0.55) } else { (Mood::Calm, 0.0) }); }
    }
    /// Makes him when something plays and lets him go when nothing is left on screen.
    pub fn dancer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shape = self.shape();
        if matches!(shape, Shape::Playing | Shape::Open) {
            let width = self.head(if shape == Shape::Open { END } else { GLYPH });
            let scale = window.scale_factor();
            match &self.face {
                Some(face) => face.update(cx, |f, _| f.fit(width, scale)),
                None => { let look = self.room.update(cx, |room, cx| crate::float::looks(room, cx)).ok().flatten(); self.face = Some(cx.new(|cx| { let face = Face::new(width, true, window, cx); if let Some(look) = look { face.pose(look) } face })); self.pose(cx); }
            }
        } else if self.motion.is_none() { self.face = None; }
    }
    /// The width of his canvas for a head of `side`, which is about two thirds of it.
    pub fn head(&self, side: f32) -> f32 { side * 1.5 }

    // MARK: The pointer

    fn pointer_over(&self) -> bool { self.watch.as_ref().map_or(self.hovered, |w| w.inside()) }
    pub fn hover_changed(&mut self, hovered: bool, cx: &mut Context<Self>) {
        if self.hovered == hovered { return; }
        self.hovered = hovered;
        self.awake = if hovered || self.open { self.awake.take().or_else(platform::responsive) } else { None };
        let wait = |ms| Duration::from_millis(ms);
        if hovered {
            let nothing = self.tune.is_none() && self.tray.files.is_empty() && self.work.round.is_empty();
            // Keep the entry recorded so dismissing Mission Control under a resting pointer
            // cannot open the notch. A gesture can also start during the delay.
            self.hover = if self.open || self.tray.open || self.work.open || nothing || !self.asked.all.is_empty() || platform::browsing_spaces() { None } else {
                Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(wait(OPEN_DELAY_MS)).await;
                    let _ = this.update(cx, |notch, cx| {
                        if notch.pointer_over() && !platform::browsing_spaces() { notch.unfold(cx); }
                    });
                }))
            };
        } else { self.close_when_outside(cx); }
    }
    /// Leaving during a drag pauses the countdown. The release starts a fresh one,
    /// even if the pointer never crosses the edge again.
    pub fn close_when_outside(&mut self, cx: &mut Context<Self>) {
        self.hover = None;
        if !(self.open || self.tray.open || self.work.open) || self.held(cx) || self.pointer_over() { return; }
        self.hover = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(CLOSE_DELAY_MS)).await;
            let _ = this.update(cx, |notch, cx| if !notch.pointer_over() && !notch.held(cx) { notch.fold(cx) });
        }));
    }
    /// Something is in the hand: neither the playhead nor a file may lose the island under it.
    fn held(&self, cx: &App) -> bool { self.scrub.is_some() || self.tray.lured || cx.has_active_drag() }
    /// What there is to see: who works, what plays, or else the files.
    pub fn unfold(&mut self, cx: &mut Context<Self>) { if !self.work.round.is_empty() { self.set_work(true, cx) } else if self.tune.is_some() { self.set_open(true, cx) } else if !self.tray.files.is_empty() { self.set_tray(true, cx) } }
    pub fn fold(&mut self, cx: &mut Context<Self>) { self.set_open(false, cx); self.set_tray(false, cx); self.set_work(false, cx); }
    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        let open = open && self.tune.is_some() && !self.avatar_up && self.asked.all.is_empty();
        if self.open == open { return; }
        if open { self.set_tray(false, cx); self.set_work(false, cx); }
        (self.open, self.hover, self.named) = (open, None, None);
        if !open {
            (self.scrub, self.over_track, self.awake) = (None, false, None);
            // Looked at while paused, it counts again.
            if self.paused.is_some() { self.paused = Some(Instant::now()); }
        }
        self.settle(cx);
    }
    pub fn flip_lyrics(&mut self, cx: &mut Context<Self>) {
        self.lyrics = !self.lyrics;
        let on = self.lyrics;
        let _ = self.room.update(cx, |room, cx| { room.body.prefs.set("notchLyrics", on); cx.notify(); });
        self.settle(cx);
    }
    /// A click on it while he hides there brings him back, as one on the side tab; else it opens.
    pub fn press(&mut self, cx: &mut Context<Self>) {
        if !self.asked.all.is_empty() { return; }
        let quiet = self.shape() == Shape::Quiet;
        let back = quiet && self.room.update(cx, |room, cx| { let hid = crate::float::in_notch(room) && crate::float::hidden(room, cx); if hid { crate::float::reveal(room, cx) } hid }).unwrap_or(false);
        if !back { self.unfold(cx); }
    }
    /// To the page of the music, in the window.
    pub fn visit(&mut self, cx: &mut Context<Self>) {
        self.set_open(false, cx);
        let (room, main) = (self.room.clone(), self.main);
        cx.defer(move |cx| { let _ = main.update(cx, |_, window, cx| { let _ = room.update(cx, |room, cx| crate::stage::open(room, crate::stage::Page::Music, window, cx)); }); });
    }

    // MARK: Its shape

    pub fn shape(&self) -> Shape {
        rules::shape(State { song: self.tune.is_some(), paused: self.paused.map(|p| p.elapsed().as_secs_f32()), open: self.open, hides: self.hides, up: self.avatar_up, camera: !self.floating(), asks: (!self.asked.all.is_empty()).then_some(self.asked.height()), tray: self.tray.open, files: self.takes && !self.tray.files.is_empty(), busy: !self.work.round.is_empty(), working: self.work.open.then(|| self.work.height()) })
    }
    pub fn target(&self) -> Frame { frame(&self.display.screen, self.shape()) }
    pub fn floating(&self) -> bool { camera(&self.display.screen).is_none() }
    fn now(&self) -> Instant { match (self.freeze, &self.motion) { (Some(at), Some(m)) => m.started + Duration::from_secs_f32(at), _ => Instant::now() } }
    /// Springs the island toward `target`; at once for who asked for less motion.
    pub fn animate(&mut self, target: Frame, window: &mut Window, cx: &mut Context<Self>) -> Frame {
        if cx.reduce_motion() { (self.shown, self.motion) = (target, None); if self.asked.all.is_empty() { (self.asked.worn, self.asked.tall) = (None, 0.0); } return target; }
        if self.motion.is_none() && self.shown == target { return target; }
        let (now, shown) = (self.now(), self.shown);
        let motion = self.motion.get_or_insert_with(|| Motion::new(shown));
        if motion.target != target { motion.aim(target, now); }
        let at = self.now();
        let motion = self.motion.as_ref().expect("just made");
        if !motion.moving() && self.freeze.is_none() {
            (self.motion, self.shown) = (None, target);
            if self.asked.all.is_empty() { (self.asked.worn, self.asked.tall) = (None, 0.0); }
            // Folded for good: the window may close it.
            if !self.needed() { let room = self.room.clone(); cx.defer(move |cx| { let _ = room.update(cx, |_, cx| cx.notify()); }); }
            return target;
        }
        self.shown = motion.frame(at);
        if self.freeze.is_none() { window.request_animation_frame(); }
        self.shown
    }
    /// The screen is another one, or is not as it was. It goes to its place at once: from the old measures there is no way to walk.
    pub fn refit(&mut self, display: Display, window: &mut Window, cx: &mut Context<Self>) {
        if self.display == display { return; }
        self.display = display;
        self.motion = None;
        self.shown = self.target();
        // Here and not in the next draw: a panel left outside of every screen may never get one. `place` is only for a draw.
        let room = self.wanted_room();
        platform::place(window, cx, &self.display, room);
        self.placed = Some(room);
        window.refresh();
        self.settle(cx);
    }
    /// Where the window is on the screen.
    #[cfg(feature = "puppet")]
    pub fn room_now(&self) -> Option<Frame> { self.placed }
    /// Every shape's room, on whole points.
    fn full_room(&self) -> Frame {
        let outer = |shape| frame(&self.display.screen, shape).outer(self.floating());
        let Frame { x, y, width, .. } = outer(Shape::Open);
        let tall = outer(Shape::Open).height.max(outer(Shape::Tray).height).max(outer(Shape::Asking(ASK_TALLEST)).height);
        whole(Frame::union(Frame { x, y, width, height: tall }, outer(Shape::Playing), MARGIN))
    }
    /// Where the window must be. It never shrinks while something moves.
    fn wanted_room(&self) -> Frame { if ONE_ROOM || self.open || self.tray.open || self.work.open || self.motion.is_some() { self.full_room() } else { whole(self.target().outer(self.floating())) } }
    /// Takes the window there, in a draw.
    pub fn place(&mut self, window: &mut Window, cx: &mut App) -> Frame {
        let wanted = self.wanted_room();
        if self.placed != Some(wanted) {
            platform::place(window, cx, &self.display, wanted);
            self.placed = Some(wanted);
            // Draws the new size at once rather than when the next frame is asked for.
            window.on_next_frame(|window, _| window.refresh());
            window.request_animation_frame();
        }
        wanted
    }
}
fn whole(f: Frame) -> Frame { let (x, y) = (f.x.floor(), f.y.floor()); Frame { x, y, width: (f.x + f.width).ceil() - x, height: ((f.y + f.height).ceil() - y).max(1.0) } }
