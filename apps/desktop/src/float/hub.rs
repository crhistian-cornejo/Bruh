//! What Bruh out of the window is and does: the choices of the user, the windows over the desktop, his mood, and a look at the
//! pointer many times a second, since a window that lets clicks through hears nothing of it.
use crate::hotkeys::Act;
use super::{Spot, Touch, balloon::Bubble, keys::Keys, menu::Menu, native::{self, Native}, person::{Drag, Mark, Person, Spark, take_later}, place::*, stream::Flight, tab::Tab};
use crate::{body::Body, feel::{Moving, curve, smooth}, room::Room};
use bruh_system::music::Control;
use bruh_system::rhythm::{Kind, Rhythm as Heard};
use bruh_figure::{Activity, LOOKS, Mood, Pose, Rhythm, Shape, Talk};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc, sync::Arc, time::{Duration, Instant}};

/// What the user chose, with the names the Mac app keeps them under.
#[derive(Clone, PartialEq, Debug)]
pub struct Choices { pub on: bool, pub hidden: bool, pub spot: Placement, pub tab: TabSpot, pub palette: usize, pub adaptive: bool, pub mono: bool, pub texture: u8, pub bust: bool, pub shape: Shape }
impl Choices {
    fn load(body: &Body) -> Choices {
        let p = &body.prefs;
        let spot = Placement { perch: Perch::from(&p.text("perch")).unwrap_or_default(), along: p.number("along", 1.0) as f32, height: p.number("height", 0.5) as f32, size: size_of(p.number("size", 1.0)) };
        Choices {
            on: p.on("avatar", !scripted()), hidden: p.on("hidden", false), spot, tab: TabSpot { left: p.on("tabLeft", false), height: p.number("tabHeight", 0.5) as f32 },
            palette: (p.number("palette", 0.0) as usize).min(LOOKS.len() - 1), adaptive: p.on("adaptive", true), mono: p.on("mono", false),
            texture: if p.on("ascii", false) { 2 } else { u8::from(p.on("dots", true)) }, bust: p.on("bodyMode", true),
            shape: Shape::of(&p.text("figure")).unwrap_or_default(),
        }
    }
    fn save(&self, body: &Body) {
        let p = &body.prefs;
        p.set("avatar", self.on);
        p.set("hidden", self.hidden);
        p.set("perch", self.spot.perch.key());
        p.set("along", self.spot.along as f64);
        p.set("height", self.spot.height as f64);
        p.set("size", self.spot.size as f64);
        p.set("tabLeft", self.tab.left);
        p.set("tabHeight", self.tab.height as f64);
        p.set("palette", self.palette);
        p.set("adaptive", self.adaptive);
        p.set("mono", self.mono);
        p.set("ascii", self.texture == 2);
        p.set("dots", self.texture == 1);
        p.set("bodyMode", self.bust);
        p.set("figure", self.shape.key());
    }
}
/// Under a test script he only comes out when asked, so as not to fill the user's desktop, and takes no keys.
fn scripted() -> bool { std::env::var_os("BRUH_SCRIPT").is_some() }

/// What the desk is up to, as far as his face cares.
#[derive(Clone, Copy, Default)]
pub struct Work { pub busy: bool, pub draft: bool, pub working: bool, pub step: Option<&'static str>, pub asking: bool, pub reading: bool, pub listening: bool }

/// A window over the desktop and its handles. Closing it goes through `shut`, never by updating the view.
pub struct Shown<V> { pub window: AnyWindowHandle, pub native: Native, pub view: Entity<V>, pub through: bool, pub scale: f32 }
impl<V> Shown<V> {
    /// Lets the clicks through, or takes them again.
    pub fn pass(&mut self, on: bool, ops: &mut Vec<Op>) { if self.through != on { self.through = on; ops.push(Op::Through(self.native, on)); } }
}
pub fn shut(window: AnyWindowHandle, cx: &mut App) { cx.defer(move |cx| { let _ = window.update(cx, |_, w, _| w.remove_window()); }); }
/// Calls into the system are made outside any update: AppKit answers with events at once.
pub enum Op { Place(Native, Rect), Through(Native, bool), Front(Native), Bring(Native), Sit(Native, Rect, usize), Rise(Native), Out(Native) }
pub fn run(ops: Vec<Op>) { for op in ops { match op { Op::Place(n, r) => native::place(n, r), Op::Through(n, on) => native::through(n, on), Op::Front(n) => native::front(n), Op::Bring(n) => native::bring(n), Op::Sit(n, r, over) => native::sit(n, r, over), Op::Rise(n) => native::rise(n, 1), Op::Out(n) => native::out(n) } } }

impl EventEmitter<Touch> for Hub {}

pub struct Hub {
    /// The menu of «Estilo» in the settings.
    /// Which menu of his settings is open.
    /// For a photograph: as if the pointer were on the tab.
    pub forced_hover: Option<bool>,
    /// For a photograph too: as if the chat, which a script never brings to the screen, were there uncovered.
    pub forced_sight: bool,
    /// Someone else opens what a click asks for.
    pub claimed: bool, keys: Option<Keys>,
    pub body: Arc<Body>, pub room: WeakEntity<Room>, main: AnyWindowHandle, pub main_native: Option<Native>,
    pub c: Choices, pub work: Work, pub talk: Option<Talk>, react: Option<(Mood, Instant)>, greet: Instant, pub hover: bool, eyes: Mood,
    pub still: bool,
    pub person: Option<Shown<Person>>,
    /// Where his window is, and the screen he lives on.
    pub at: Rect, pub seat: Option<super::Seat>, /// Where the big window has him while he is put away: he comes back to its edge, not to his own place.
    pub held: Option<super::Seat>, /// The edge he left to say something, because he was not seen there, and whether he is already on his way back to it.
    pub errand: Option<(super::Seat, bool)>, pub screen: Screen, pub tab: Option<Tab>, pub bubble: Option<Bubble>, pub menu: Option<Menu>, pub mark: Option<Mark>, pub flight: Option<Flight>,
    pub drag: Option<Drag>, pub caress: Caress, pub petted: Instant, pub sparks: Vec<Spark>, pub glide: Option<(Rect, Rect, Instant)>, pub look: [f32; 2], pub sized: (f32, Instant),
    pub rhythm: Rhythm, pub kind: Kind, pub intensity: f32, pub sung: Instant, pub demo: Option<Instant>,
    /// The next balloon goes on his chest; the words last left under the pointer.
    pub chest: bool, tip: &'static str,
    pub screens: Vec<Screen>, looked: Instant, pub ops: Vec<Op>,
    /// Where the pointer was and when it last moved, which sets how often he is drawn; and whether the screen is locked.
    pub pointed: (f32, f32), pub moved: Instant, pub locked: bool,
    /// Which windows are being opened, so an answer that comes late is thrown away.
    pub rounds: [u64; 7],
    /// The window of the chat on its way into his mouth.
    pub gulp: Option<super::gulp::Gulp>,
    /// Temporarily hidden while the full-screen start splash is showing (without changing user prefs).
    pub veiled: bool,
    /// The taskbar he stands on, as he follows it up and down.
    pub ground: Moving,
    /// Up under the notch for a live conversation: only his head, and where he goes back to when it ends.
    pub staged: bool, pub before: Option<Placement>,
    /// How long the glide under way takes.
    pub glide_time: f32,
    pub thumbs: Option<(bool, Vec<Arc<RenderImage>>)>, pub asking_thumbs: bool,
    ticking: Option<Task<()>>,
}
/// The windows, as `rounds` numbers them.
pub const PERSON: usize = 0;
pub const TABS: usize = 1;
pub const BUBBLE: usize = 2;
pub const MENU: usize = 3;
pub const MARK: usize = 4;
pub const FLIGHT: usize = 5;
pub const GULP: usize = 6;
/// The animation of Swift when he lands.
pub const LANDING: f32 = 0.34;

impl Hub {
    pub fn make(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Entity<Hub> {
        let (body, me, main, main_native) = (room.body.clone(), cx.weak_entity(), window.window_handle(), native::native(window));
        let c = Choices::load(&body);
        let still = cx.reduce_motion();
        let hub = cx.new(|_| Hub {
            forced_hover: None, forced_sight: false, claimed: false, keys: None, body, room: me, main, main_native, c, work: Work::default(), talk: None, react: None, greet: Instant::now() + Duration::from_millis(1400), hover: false, eyes: Mood::Warm, still,
            person: None, at: Rect::default(), seat: None, held: None, errand: None, screen: Screen::new(Rect::default(), Rect::default(), 1.0), ground: Moving::new(0.0), tab: None, bubble: None, menu: None, mark: None, flight: None, drag: None, caress: Caress::default(), petted: Instant::now() - Duration::from_secs(10), sparks: vec![], glide: None, look: [0.0; 2], sized: (0.0, Instant::now()),
            rhythm: Rhythm::default(), kind: Kind::Quiet, intensity: 0.0, sung: Instant::now() - Duration::from_secs(10), demo: None, screens: native::screens(), looked: Instant::now(), ops: vec![], pointed: (0.0, 0.0), moved: Instant::now() - Duration::from_secs(10), locked: false, chest: false, tip: "", gulp: None, rounds: [0; 7], veiled: false, staged: false, before: None, glide_time: LANDING, thumbs: None, asking_thumbs: false, ticking: None,
        });
        if hub.read(cx).c.on { hub.update(cx, |h, cx| h.arrive(cx)); }
        hub
    }
    pub fn on(&self) -> bool { self.c.on }
    /// Temporarily hides or restores floating desktop windows during the start splash without altering preferences.
    pub fn veil(&mut self, on: bool) {
        if self.veiled == on { return; }
        self.veiled = on;
        if on {
            if let Some(w) = &self.person { self.ops.push(Op::Out(w.native)); }
            if let Some(w) = self.tab.as_ref().and_then(|t| t.shown.as_ref()) { self.ops.push(Op::Out(w.native)); }
            if let Some(w) = self.bubble.as_ref().and_then(|b| b.shown.as_ref()) { self.ops.push(Op::Out(w.native)); }
            if let Some(w) = self.menu.as_ref().and_then(|m| m.shown.as_ref()) { self.ops.push(Op::Out(w.native)); }
        } else {
            if let Some(w) = &self.person {
                if let Some(s) = self.seat { self.ops.push(Op::Sit(w.native, s.frame, s.over)); }
                else { self.ops.push(Op::Front(w.native)); }
            }
            if let Some(w) = self.tab.as_ref().and_then(|t| t.shown.as_ref()) { self.ops.push(Op::Front(w.native)); }
            if let Some(w) = self.bubble.as_ref().and_then(|b| b.shown.as_ref()) { self.ops.push(Op::Front(w.native)); }
        }
    }
    /// Un-veils after first-launch onboarding with Bruh's signature arrival: the real side notch
    /// peeks out at the screen edge, blinks, and bursts into streaming characters that assemble
    /// into the live humanoid seated on the newly opened app window.
    pub fn arrive_from_notch(&mut self, seat: Option<super::Seat>, cx: &mut Context<Self>) {
        self.veiled = false;
        if !self.c.on { return; }
        if self.still {
            self.c.hidden = false;
            self.seat = seat;
            if let Some(p) = &self.person {
                if let Some(s) = self.seat { self.ops.push(Op::Sit(p.native, s.frame, s.over)); }
                else { self.ops.push(Op::Front(p.native)); }
            } else {
                self.stand(0.0, cx);
            }
            self.tick_soon(cx);
            return;
        }
        // Start hidden in the edge with the window's seat queued in `held` so `reveal` flies straight onto it.
        self.leave(cx);
        self.seat = None;
        self.held = seat;
        self.c.hidden = true;
        if let Some(s) = seat {
            self.screen = self.screen_of(s.frame.mid());
            self.at = s.frame;
        } else {
            self.screen = self.screen_of(native::pointer());
            self.at = self.c.spot.frame(self.screen);
        }
        self.c.tab = TabSpot { left: false, height: 0.5 };
        if !self.tabless() {
            self.show_tab(cx);
            self.come();
        }
        self.tick_soon(cx);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(620)).await;
            let _ = this.update(cx, |h, cx| {
                if h.c.on && h.c.hidden && !h.veiled {
                    h.reveal(cx);
                    h.flush(cx);
                }
            });
        }).detach();
    }
    pub fn spot(&self) -> Spot { Spot { frame: self.at, head: self.head().0, screen: self.screen.usable, unit: self.screen.unit, perch: self.c.spot.perch, bust: self.morph() < 0.5 } }
    pub fn save(&self) {
        // The place under the notch is only for the call: his own stays kept.
        match self.before {
            Some(own) => { let mut c = self.c.clone(); c.spot = Placement { size: c.spot.size, ..own }; c.save(&self.body) }
            None => self.c.save(&self.body),
        }
    }
    /// He stays where he was left, put away or not.
    pub fn arrive(&mut self, cx: &mut Context<Self>) {
        self.greet = Instant::now() + Duration::from_millis(1400);
        if !scripted() { self.keys = Some(Keys::new()); }
        self.screens = native::screens();
        if !self.c.hidden { self.stand(0.0, cx) } else if self.body.prefs.text("hideout") != "bar" { self.settle_away(false, cx) } else {
            // The icon of the bar is put there after him: a moment later it is known whether it fits.
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(800)).await;
                let _ = this.update(cx, |h, cx| { if h.c.on && h.c.hidden { h.settle_away(false, cx); h.flush(cx); h.tick_soon(cx); } });
            }).detach();
        }
        self.tick_on(cx);
    }
    #[cfg(feature = "puppet")]
    pub fn turn(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.c.on == on { return; }
        (self.c.on, self.c.hidden) = (on, false);
        self.save();
        if on { self.arrive(cx) } else { self.clear(cx); }
        cx.notify();
    }
    #[cfg(feature = "puppet")]
    fn clear(&mut self, cx: &mut Context<Self>) {
        (self.ticking, self.keys) = (None, None);
        for r in &mut self.rounds { *r += 1; }
        if let Some(w) = self.person.take() { shut(w.window, cx) }
        if let Some(w) = self.tab.take().and_then(|t| t.shown) { shut(w.window, cx) }
        if let Some(w) = self.bubble.take().and_then(|t| t.shown) { shut(w.window, cx) }
        if let Some(w) = self.menu.take().and_then(|t| t.shown) { shut(w.window, cx) }
        if let Some(w) = self.mark.take().and_then(|t| t.shown) { shut(w.window, cx) }
        if let Some(w) = self.flight.take().and_then(|t| t.shown) { shut(w.window, cx) }
        (self.drag, self.glide, self.seat, self.held, self.errand) = (None, None, None, None, None);
    }
    /// Opens a clear window of `size` points and, once it is there, puts it at `at`. `level` goes over the status bar.
    pub fn open<V: Render + 'static>(&mut self, which: usize, at: Rect, size: (f32, f32), level: isize, build: impl FnOnce(Entity<Hub>, &mut Window, &mut App) -> Entity<V> + 'static, then: impl FnOnce(&mut Hub, Shown<V>, &mut Context<Hub>) + 'static, cx: &mut Context<Self>) {
        self.rounds[which] += 1;
        let (round, hub) = (self.rounds[which], cx.entity());
        let bounds = Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(size.0), px(size.1)));
        let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), titlebar: None, focus: false, show: false, kind: WindowKind::PopUp, is_movable: false, is_resizable: false, is_minimizable: false, inactive_frame_interval: None, window_background: WindowBackgroundAppearance::Transparent, ..WindowOptions::default() };
        let got: Rc<Cell<Option<(Native, f32)>>> = Rc::default();
        let view: Rc<std::cell::RefCell<Option<Entity<V>>>> = Rc::default();
        let (out, made) = (got.clone(), view.clone());
        let opening = cx.open_window(options, move |window, cx| {
            out.set(native::native(window).map(|n| (n, window.scale_factor())));
            let view = build(hub, window, cx);
            *made.borrow_mut() = Some(view.clone());
            view
        });
        cx.spawn(async move |this, cx| {
            let Ok(handle) = opening.await else { return };
            let (Some((native, scale)), Some(view)) = (got.get(), view.borrow_mut().take()) else { return };
            native::dress(native, level); native::mute(native);
            native::place(native, at);
            let kept = this.update(cx, |h, cx| {
                if h.rounds[which] != round { return None; }
                then(h, Shown { window: handle.into(), native, view, through: false, scale }, cx);
                cx.notify();
                // Seated, his order is the one of the chat; veiled, wait until the splash finishes.
                Some((which == PERSON && h.seat.is_some()) || h.veiled || which == GULP && scripted())
            }).ok().flatten();
            run(take_later());
            match kept { Some(hidden) => if !hidden { native::front(native) }, None => cx.update(|cx| shut(handle.into(), cx)) }
        }).detach();
    }

    // MARK: What he looks like

    pub fn react(&mut self, mood: Mood) { self.react = Some((mood, Instant::now() + Duration::from_secs(5))); }
    pub fn greeting(&self) -> bool { Instant::now() < self.greet }
    pub fn desk(&mut self, work: Work, cx: &mut Context<Self>) { self.work = work; cx.notify(); }
    pub fn heard(&mut self, rhythm: &Heard, active: bool) { if self.demo.is_none() { (self.rhythm, self.kind) = (rhythm.into(), rhythm.kind); self.intensity = if active { 1.0 } else { 0.0 }; if self.rhythm.level > 0.003 && active { self.sung = Instant::now(); } } }
    /// The mood of the Mac app, in its order.
    pub(super) fn mood(&self) -> Mood {
        let w = self.work;
        let react = self.react.filter(|r| Instant::now() < r.1).map(|r| r.0);
        if w.reading || self.talk.is_some_and(|t| t.his) { react.unwrap_or(Mood::Warm) }
        else if w.busy { if w.draft { Mood::Curious } else { Mood::Thinking } }
        else if w.working { Mood::Thinking }
        else if let Some(mood) = react { mood }
        else if w.listening || self.talk.is_some() { Mood::Listening }
        else if self.hover { Mood::Curious } else if self.greeting() { Mood::Warm } else { Mood::Calm }
    }
    fn activity(&self) -> Option<Activity> {
        let w = self.work;
        if w.asking { return Some(Activity::Approval); }
        w.working.then(|| w.step.map_or(if w.draft { Activity::Writing } else { Activity::Thinking }, super::acting))
    }
    /// What a screen reader says of him, and what shows under the pointer (`Avatar.swift`).
    pub(super) fn who(&self, cx: &App) -> (String, &'static str) {
        let roomy = self.room.upgrade().is_some_and(|r| r.read(cx).parts.stage.roomy());
        let words = if roomy { t!("Volver al chat pequeño con Bruh") } else { t!("Abrir conversación con Bruh") };
        let doing = self.work.step.or_else(|| self.activity().map(|a| if a == Activity::Approval { mark!("Esperando permiso") } else if a == Activity::Writing { mark!("Escribiendo") } else { mark!("Pensando") }));
        (doing.map_or_else(|| words.to_owned(), |d| tf!("{words}, {d}", words = words, d = bruh_lang::tr(d))), if roomy { words } else { "" })
    }
    /// Everything the figure needs for the next frames.
    pub fn pose(&self, veil: f32) -> Pose {
        let (mood, answering) = (self.mood(), self.work.reading || self.talk.is_some_and(|t| t.his));
        Pose {
            mood, tilt: 0.0, shape: self.c.shape, palette: if self.c.adaptive { mood.colors() } else { LOOKS[self.c.palette] }, activity: if answering || self.staged { None } else { self.activity() }, adaptive: self.c.adaptive,
            head: self.morph() > 0.5, mono: self.c.mono, dots: self.c.texture == 1, ascii: self.c.texture == 2, look: self.look, answering, veil, still: self.still,
            perch: Some(if self.seat.is_some() { Perch::Bottom } else { self.c.spot.perch }.figure()), hold: self.seat.map(|s| s.hold), talk: self.talk, rhythm: self.rhythm.clone(), intensity: self.intensity,
        }
    }

    // MARK: The look at the pointer

    fn tick_on(&mut self, cx: &mut Context<Self>) {
        self.ticking = Some(cx.spawn(async move |this, cx| { let mut due = Instant::now(); loop {
            let Ok((ops, wait)) = this.update(cx, |h, cx| { let wait = h.tick(cx); (std::mem::take(&mut h.ops), wait) }) else { return };
            run(take_later());
            run(ops);
            // Counted from the turn before: what the work took is not added to the wait, or a trip would run at fifty a second.
            due = (due + wait).max(Instant::now());
            cx.background_executor().timer(due.saturating_duration_since(Instant::now())).await;
        } }));
    }
    fn tick(&mut self, cx: &mut Context<Self>) -> Duration {
        let now = Instant::now();
        if now - self.looked > Duration::from_secs(1) {
            self.looked = now;
            // Once a second is enough for words that only show under a resting pointer.
            if let Some(native) = self.person.as_ref().map(|p| p.native) {
                let tip = self.who(cx).1;
                if self.tip != tip { self.tip = tip; super::native::tip(native, tip); }
            }
            let screens = native::screens();
            if !screens.is_empty() && (screens.len() != self.screens.len() || screens.iter().zip(&self.screens).any(|(a, b)| !a.same(b))) { self.screens = screens; self.rearrange(cx); }
            self.locked = native::locked();
            self.stray();
        }
        // The song stopped being followed.
        if self.demo.is_none() && self.intensity > 0.0 && self.sung.elapsed() > Duration::from_millis(1500) { self.intensity = 0.0; }
        if let Some(start) = self.demo {
            self.rhythm = Rhythm::example((now - start).as_secs_f32() % 6.0, 0);
            (self.intensity, self.sung) = (1.0, now);
        }
        match self.keys.as_mut().and_then(|k| k.pressed()) {
            // The same keys bring him to this screen and, when he is already there, put him away.
            Some(Act::Toggle) => if !self.c.hidden && self.screen_of(native::pointer()) == self.screen { self.put_away(cx) } else { self.reveal(cx) },
            // From any app: it begins the live conversation, and ends it.
            Some(Act::Call) => self.ask(cx, |room, window, cx| room.talk_aloud(window, cx)),
            Some(Act::Capture) => self.ask(cx, crate::life::attach_window),
            Some(Act::Chat) => self.ask(cx, |room, window, cx| crate::shortcuts::page(room, crate::stage::Page::Chat, window, cx)),
            Some(Act::Music) => self.ask(cx, |room, window, cx| crate::shortcuts::page(room, crate::stage::Page::Music, window, cx)),
            // The player, from anywhere, without opening Bruh.
            Some(Act::Previous) => self.ask(cx, |room, _, _| if let Some(m) = &mut room.music { m.control(Control::Previous) }),
            Some(Act::Play) => self.ask(cx, |room, _, _| if let Some(m) = &mut room.music { m.control(Control::Toggle) }),
            Some(Act::Next) => self.ask(cx, |room, _, _| if let Some(m) = &mut room.music { m.control(Control::Next) }),
            _ => {}
        }
        let (pointer, buttons) = (native::pointer(), native::buttons());
        let mut quick = self.tick_ground();
        quick |= self.tick_person(pointer, buttons.0, cx);
        quick |= self.tick_tab(pointer, buttons.0, cx);
        quick |= self.tick_bubble(pointer, cx);
        self.tick_errand(cx);
        quick |= self.tick_flight(cx);
        let gulps = self.tick_gulp(cx);
        quick |= self.tick_menu(pointer, buttons, cx);
        // Something of his travels: twice for each frame of the screen, so none of them shows the place before.
        let trip = gulps || self.glide.is_some() || self.flight.is_some() || self.tab.as_ref().is_some_and(|t| t.travels()) || self.drag.as_ref().is_some_and(|d| d.moved) || self.ground.moving();
        if trip { return Duration::from_micros(8300); }
        if quick { return Duration::from_millis(16); }
        // With nobody at the computer there is no pointer to follow, and with the screen locked nobody to be seen by.
        Duration::from_millis(if self.locked { 500 } else if crate::scenery::power::resting() { 250 } else { 80 })
    }
    /// The taskbar came up or went down: he goes with it. On the Mac the floor never moves.
    fn tick_ground(&mut self) -> bool {
        let floor = native::floor_of(&self.screen);
        if floor != self.screen.floor {
            if !self.ground.moving() { self.ground.jump(self.screen.floor); }
            self.screen.floor = floor;
            let now = self.screen;
            for s in &mut self.screens { if s.same(&now) { s.floor = floor; } }
            if self.still { self.ground.jump(floor) } else { self.ground.to(floor, smooth(0.16)) }
            // On his way to his place: he lands on the new one.
            if let (Some((_, to, _)), Perch::Bottom) = (&mut self.glide, self.c.spot.perch) { to.y = floor - to.h; }
        } else if self.ground.goal() != floor { return false; }
        let stands = self.c.spot.perch == Perch::Bottom && self.person.is_some() && self.seat.is_none() && self.drag.is_none() && self.glide.is_none();
        let y = (self.ground.value() - self.at.h).round();
        if stands && self.ground.goal() == floor && y != self.at.y { self.at.y = y; self.put_person(); }
        self.ground.moving()
    }
    /// The screens changed: whoever is out goes to his place again.
    fn rearrange(&mut self, cx: &mut Context<Self>) {
        self.flight_settle(cx);
        if self.c.hidden { self.settle_away(false, cx) } else { self.place_person(false) }
    }
    pub fn screen_of(&self, p: (f32, f32)) -> Screen { under(&self.screens, p).unwrap_or(Screen::new(Rect { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 }, Rect { x: 0.0, y: 25.0, w: 1440.0, h: 875.0 }, 1.0)) }
    /// A curve that goes past and comes back, over `glide_time`.
    pub fn gliding(&mut self, now: Instant) -> Option<Rect> {
        let (from, to, start) = self.glide?;
        let t = (now - start).as_secs_f32() / self.glide_time;
        if t >= 1.0 { self.glide = None; return Some(to); }
        Some(from.toward(to, curve(0.2, 1.25, 0.4, 1.0)(t)))
    }

    // MARK: What is asked of the window

    /// Something for the room to do, with its window. Later, since it may be the one asking.
    pub fn ask(&mut self, cx: &mut Context<Self>, what: impl FnOnce(&mut Room, &mut Window, &mut Context<Room>) + 'static) {
        let (room, main) = (self.room.clone(), self.main);
        cx.defer(move |cx| { let _ = main.update(cx, |_, window, cx| { let _ = room.update(cx, |room, cx| { what(room, window, cx); cx.notify(); }); }); });
    }
    /// A conversation is asked for: by whoever listens, or the window of the chat comes forward.
    pub fn open_chat(&mut self, chat: Option<String>, cx: &mut Context<Self>) {
        if self.claimed { self.bubble_hush(cx); cx.emit(Touch::Open(chat)); return; }
        if let Some(main) = self.main_native { self.ops.push(Op::Bring(main)); }
        self.bubble_hush(cx);
        self.ask(cx, move |room, window, cx| {
            window.activate_window();
            if let Some(chat) = chat { room.show(Some(chat), window, cx); }
            room.fields.text.update(cx, |f, cx| f.focus(window, cx));
        });
        let ops = std::mem::take(&mut self.ops);
        cx.spawn(async move |_, _| run(ops)).detach();
    }
    /// Something happened: a look now instead of at the next slow one.
    pub fn tick_soon(&mut self, cx: &mut Context<Self>) { if self.c.on { self.tick_on(cx) } }
    /// Runs what was asked of the system once this update is over.
    pub fn flush(&mut self, cx: &mut Context<Self>) { let ops = std::mem::take(&mut self.ops); super::person::run_later_in(ops, cx); }
    /// What a click on him does.
    pub fn call(&mut self, cx: &mut Context<Self>) { if self.claimed { self.bubble_hush(cx); let spot = self.spot(); cx.emit(Touch::Click(spot)); } else { self.open_chat(None, cx); } }
    /// The moods of the face change with a little bounce, as on the Mac.
    pub fn accent(&mut self) -> bool { let mood = self.mood(); let changed = mood != self.eyes && self.activity().is_none(); self.eyes = mood; changed }
}
