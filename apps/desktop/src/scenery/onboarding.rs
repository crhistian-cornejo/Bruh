//! In-app onboarding overlay rendered inside the freshly opened `Room` window over a crisp
//! translucent GPU blur (`frost::veil`) so the initial app stays unmistakably visible behind the card.
//! Continues the exact luminous silk shader (`splash_silk.wgsl`) from the full-screen start splash
//! with rounded top corners, showcases Bruh's live side-notch <-> breaking-characters <-> humanoid
//! transition on Step 0, and lets the user configure theme (System/Light/Dark), initial chat backdrop,
//! edge hideout, accounts, permissions and preferences with instant live preview and persistence.
use super::{
    beat,
    looks,
    place::{self, Backdrop, Landscape},
    press::{self, Done, Job, Sight},
    splash_silk::SilkParams,
    welcome::system::Account,
};
use crate::{
    body::Body,
    face::straight,
    feel::{Moving, curve, ease_in, ease_out, mix, spring, tap, tint},
    float::pulse,
    frost,
    landscape as engraving,
    look::{glyph, icon, shadow},
    room::Room,
    speech::tip::Named as _,
};
use bruh_core::model::Client;
use bruh_figure::{CANVAS, Figure, LOOKS, Mood, Pose, Renderer, Shape, Trip, uniforms};
use bruh_hands::Access;
use bruh_system::chime::Chime;
use futures::{StreamExt, channel::mpsc};
use gpui::{prelude::*, *};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
mod hero;
mod pages;
mod pieces;
#[cfg(test)]
mod tests;
use hero::*;
use pieces::*;

pub const CARD_RADIUS: f32 = 24.0;
const PAGES: usize = 4;
const ACCOUNTS: usize = 1;
const STYLE: usize = 2;
const ACTIONS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FirstAction { Document, Music, Screen }

impl FirstAction {
    fn prompt(self) -> &'static str {
        match self {
            Self::Document => t!("Resume el documento adjunto en tres puntos clave."),
            Self::Music => t!("Pon música tranquila para concentrarme."),
            Self::Screen => t!("Mira mi pantalla y explícame qué puedo hacer aquí."),
        }
    }
}

fn account_states(clients: &crate::clients::State) -> [Account; 7] {
    CLIENTS.map(|client| match clients.accounts.get(&client).map(String::as_str) {
        Some("Disponible") => Account::Ready,
        Some("Revisar sesión") => Account::SignedOut,
        Some("Sin instalar") => Account::Missing,
        _ => Account::Checking,
    })
}

fn resume_page(step: usize, accounts: &[Account]) -> usize {
    match step {
        STYLE | ACTIONS if !accounts.contains(&Account::Ready) => ACCOUNTS,
        0..PAGES => step,
        _ => 0,
    }
}
const CLIENTS: [Client; 7] = Client::ALL;
const BANNER_FPS: f32 = 30.0;
const SAVING_FPS: f32 = 20.0;
const HERO_H_WELCOME: f32 = 248.0;
const HERO_H_STEP: f32 = 122.0;
/// From the banner to the title of a step.
const STEP_TOP: f32 = 8.0;
const TAB_PANEL: (f32, f32) = (46.0, 112.0);
const FIGURE_W: f32 = 156.0;
const FIGURE_H: f32 = FIGURE_W * CANVAS.1 / CANVAS.0;
const MINI_W: f32 = 76.0;
const MINI_H: f32 = MINI_W * CANVAS.1 / CANVAS.0;
/// Soft blur sigma so the freshly-opened initial Bruh app (sidebar, welcome greeting and
/// engraved landscape) remains clearly recognizable behind the floating modal card.
const BACKDROP_BLUR: f32 = 6.5;
fn exit_seconds(still: bool) -> f32 { if still { 0.14 } else { 0.84 } }
const TRIP_SECS: f32 = 1.25;
const PARTING: f32 = 0.40;

/// Curated initial chat backdrops offered in the style step for instant live setup.
const QUICK_BACKDROPS: [Backdrop; 6] = [
    Backdrop::Natural,
    Backdrop::Place(Landscape::Aurora),
    Backdrop::Place(Landscape::Dunes),
    Backdrop::Place(Landscape::Fluid),
    Backdrop::Palette(0), // Grafito
    Backdrop::Palette(1), // Medianoche
];
/// How big a landscape is printed for its card, in points.
const LOOK: (f32, f32) = (112.0, 72.0);
/// What the engraving of the empty chat was drawn for: its ink, whether it is night, which land and at what scale.
type Engraving = (([u8; 3], bool, engraving::Landscape, usize), Arc<RenderImage>);

/// Emphasized deceleration curve for modal content reveals (`cubic-bezier(0.22, 1.0, 0.36, 1.0)`).
fn card_ease(t: f32) -> f32 {
    curve(0.22, 1.0, 0.36, 1.0)(t)
}

/// Computes the exact in-app onboarding card dimensions for a given `Room` viewport size (in points),
/// leaving generous margins around all four sides so the blurred initial app frames the card cleanly.
pub fn card_size(room_w: f32, room_h: f32) -> (f32, f32) {
    let w = (room_w - 72.0).clamp(440.0, 620.0).min((room_w - 24.0).max(320.0));
    let h = (room_h - 64.0).clamp(430.0, 560.0).min((room_h - 24.0).max(360.0));
    (w.round(), h.round())
}

/// Normalized Y inside the full card where the Step 0 silk hero meets the card body.
pub fn hero_fade_ratio(card_h: f32) -> f32 {
    ((HERO_H_WELCOME * 0.88) / card_h.max(1.0)).clamp(0.36, 0.56)
}

pub struct Onboarding {
    body: Arc<Body>,
    room: WeakEntity<Room>,
    focus: FocusHandle,
    page: usize,
    from: usize,
    turn: Moving,
    dots: [Moving; PAGES],
    hero_h: Moving,
    /// The landscapes offered, by day and by night, and the engraving that the plain colours keep.
    places: [[Option<Arc<RenderImage>>; 2]; QUICK_BACKDROPS.len()],
    places_asked: bool,
    engraved: Option<Engraving>,
    /// The card is too narrow for the six backgrounds in a row.
    narrow: bool,
    /// Where the step is, when the window is too low to show it whole.
    scroll: ScrollHandle,
    visible: bool,
    awaiting_handoff: bool,
    opened_from_splash: bool,
    content_in: Moving,
    backdrop_in: Moving,
    exiting: Option<Instant>,
    closed: bool,

    /// Continuous live silk banner state (synchronized to the splash clock).
    silk_image: Option<Arc<RenderImage>>,
    silk_busy: bool,
    silk_stale: bool,
    silk_size: (u32, u32),
    silk_ticket: u64,
    silk_last: Instant,
    silk_epoch: Instant,
    silk_offset: f32,
    silk_dark: bool,
    silk_reply: mpsc::UnboundedSender<Done>,
    ptr_smooth: (f32, f32),
    ptr_target: (f32, f32),
    ptr_active: f32,
    ptr_moved: Option<Instant>,
    last_step: Instant,

    /// Step 0 live humanoid <-> side-notch worker & reactive mini head.
    hero_wish: Arc<Mutex<HeroWish>>,
    hero_awake: Arc<AtomicBool>,
    hero_thread: std::thread::Thread,
    hero_figure: Option<Arc<RenderImage>>,
    hero_rain: Option<Arc<RenderImage>>,
    hero_tab: Option<Arc<RenderImage>>,
    hero_mini: Option<Arc<RenderImage>>,
    hero_phase: MorphPhase,

    /// Live onboarding settings & detections.
    accounts: [Account; 7],
    resume: Option<usize>,
    action: Option<FirstAction>,
    knobs: [Moving; 3],
    hideout: String,
    _tasks: Vec<Task<()>>,
}

impl Onboarding {
    pub fn new(
        body: Arc<Body>,
        room: WeakEntity<Room>,
        clients: &crate::clients::State,
        from_splash: bool,
        silk_time: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Onboarding {
        let still = cx.reduce_motion();
        let (silk_reply, mut silk_told) = mpsc::unbounded();
        let silk_reader = cx.spawn_in(window, async move |this, cx| {
            while let Some(done) = silk_told.next().await {
                if this.update_in(cx, |me, window, cx| me.silk_arrived(done, window, cx)).is_err() {
                    return;
                }
            }
        });

        let vp = window.viewport_size();
        let (cw, _) = card_size(f32::from(vp.width), f32::from(vp.height));
        let adaptive = body.prefs.on("adaptive", true);
        let hideout = {
            let h = body.prefs.text("hideout");
            if h.is_empty() { "tab".to_owned() } else { h }
        };
        let dark = resolve_dark(window, cx);
        let hero_wish = Arc::new(Mutex::new(HeroWish {
            mode: HeroMode::Showcase,
            mood: Mood::Warm,
            panel: (cw, HERO_H_WELCOME),
            scale: window.scale_factor().max(1.0),
            look: [0.0, 0.0],
            still,
            adaptive,
            trigger: None,
            started: !from_splash,
            closed: false,
        }));
        let hero_awake = Arc::new(AtomicBool::new(!from_splash));
        let (hero_send, mut hero_recv) = mpsc::channel::<HeroFrame>(1);
        let hero_thread = std::thread::Builder::new()
            .name("onboarding-morph".into())
            .spawn({
                let (w, a) = (hero_wish.clone(), hero_awake.clone());
                move || hero_worker(w, a, hero_send)
            })
            .expect("onboarding hero worker")
            .thread()
            .clone();

        let hero_reader = cx.spawn_in(window, async move |this, cx| {
            while let Some(frame) = hero_recv.next().await {
                if this.update_in(cx, |me, window, cx| me.hero_arrived(frame, window, cx)).is_err() {
                    return;
                }
            }
        });

        let gone = silk_reply.clone();
        let awake_drop = hero_awake.clone();
        let wake_on_drop = hero_thread.clone();
        let wish_drop = hero_wish.clone();
        cx.on_release(move |_, _| {
            wish_drop.lock().unwrap().closed = true;
            awake_drop.store(false, Ordering::Relaxed);
            wake_on_drop.unpark();
            press::ask(Job::LeaveSplash, &gone);
        })
        .detach();

        // Reuse the account probes started by Room, including results found during the splash.
        if let Some(owner) = room.upgrade() {
            cx.observe(&owner, |me, owner, cx| {
                let accounts = account_states(&owner.read(cx).parts.clients);
                if me.accounts == accounts || me.exiting.is_some() { return; }
                me.accounts = accounts;
                if accounts.contains(&Account::Ready) {
                    if let Some(step) = me.resume.take() { me.go(step, cx); }
                } else if me.page > ACCOUNTS && !accounts.contains(&Account::Checking) {
                    let step = me.page;
                    me.go(ACCOUNTS, cx);
                    me.resume = Some(step);
                    me.save_progress(cx);
                }
                me.sync_hero(cx);
                cx.notify();
            }).detach();
        }
        cx.observe_window_activation(window, |me, window, cx| {
            if window.is_window_active() && me.page == ACCOUNTS && !me.accounts.contains(&Account::Ready) {
                me.refresh_accounts(cx);
            }
        }).detach();
        cx.observe_window_visibility(window, |me, _, window, cx| {
            me.visible = beat::seen(window) || crate::notch::scripted();
            if me.visible {
                me.sync_hero(cx);
                cx.notify();
            } else {
                me.hero_awake.store(false, Ordering::Relaxed);
            }
        }).detach();

        let focus = cx.focus_handle();
        if !from_splash {
            window.focus(&focus, cx);
        }

        let mut backdrop_in = Moving::new(if from_splash || still { 1.0 } else { 0.0 });
        if !from_splash && !still {
            backdrop_in.ease(1.0, 0.34, ease_out);
        }
        let mut content_in = Moving::new(if from_splash { 0.0 } else if still { 1.0 } else { 0.0 });
        if !from_splash && !still {
            content_in.ease(1.0, 0.36, card_ease);
        }

        let mut me = Onboarding {
            body,
            room,
            focus,
            page: 0,
            from: 0,
            turn: Moving::new(1.0),
            dots: std::array::from_fn(|i| Moving::new(if i == 0 { 20.0 } else { 6.0 })),
            hero_h: Moving::new(HERO_H_WELCOME),
            places: Default::default(),
            places_asked: false,
            engraved: None,
            narrow: false,
            scroll: ScrollHandle::new(),
            visible: beat::seen(window) || crate::notch::scripted(),
            awaiting_handoff: from_splash,
            opened_from_splash: from_splash,
            content_in,
            backdrop_in,
            exiting: None,
            closed: false,
            silk_image: None,
            silk_busy: false,
            silk_stale: true,
            silk_size: (0, 0),
            silk_ticket: 0,
            silk_last: Instant::now() - Duration::from_secs(1),
            silk_epoch: Instant::now(),
            silk_offset: silk_time,
            silk_dark: dark,
            silk_reply,
            ptr_smooth: (0.0, 0.0),
            ptr_target: (0.0, 0.0),
            ptr_active: 0.0,
            ptr_moved: None,
            last_step: Instant::now(),
            hero_wish,
            hero_awake,
            hero_thread,
            hero_figure: None,
            hero_rain: None,
            hero_tab: None,
            hero_mini: None,
            hero_phase: if still { MorphPhase::Humanoid } else { MorphPhase::Waiting },
            accounts: account_states(clients),
            resume: None,
            action: None,
            knobs: [Moving::new(0.0); 3],
            hideout,
            _tasks: vec![silk_reader, hero_reader],
        };
        let saved = if super::kept_welcomed(cx) { 0 } else {
            super::kept(cx).prefs.get::<usize>("welcomeStep").unwrap_or_default()
        };
        let page = resume_page(saved, &me.accounts);
        if saved > page && saved < PAGES { me.resume = Some(saved); }
        if page != 0 {
            me.change_page(page, true, cx);
        } else {
            me.save_progress(cx);
        }
        if from_splash { me.prepare_looks(dark, window, cx); }
        me.sync_hero(cx);
        me
    }

    pub fn handoff(&mut self, silk_time: f32, window: &mut Window, cx: &mut Context<Self>) {
        if !self.awaiting_handoff {
            return;
        }
        self.awaiting_handoff = false;
        self.silk_offset = silk_time;
        self.silk_epoch = Instant::now();
        self.silk_stale = true;
        if cx.reduce_motion() {
            self.content_in.jump(1.0);
        } else {
            self.content_in.ease(1.0, 0.36, card_ease);
        }
        {
            let mut w = self.hero_wish.lock().unwrap();
            w.started = true;
        }
        self.sync_hero(cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn silk_arrived(&mut self, done: Done, window: &mut Window, cx: &mut Context<Self>) {
        match done {
            Done::Splash { ticket, image } if ticket == self.silk_ticket => {
                self.silk_busy = false;
                if let Some(old) = self.silk_image.replace(image) {
                    let _ = window.drop_image(old);
                }
            }
            // The tickets of the landscapes say which one and in which light.
            Done::Scene { ticket, image } => {
                let (at, night) = (ticket as usize / 2, ticket as usize % 2);
                if let Some(old) = self.places.get_mut(at).and_then(|p| p[night].replace(image)) {
                    let _ = window.drop_image(old);
                }
            }
            Done::Failed(_) => self.silk_busy = false,
            _ => return,
        }
        cx.notify();
    }

    fn hero_arrived(&mut self, frame: HeroFrame, window: &mut Window, cx: &mut Context<Self>) {
        let make = |opt: Option<(Vec<u8>, u32, u32)>| {
            opt.and_then(|(bytes, w, h)| {
                let img = image::RgbaImage::from_raw(w, h, bytes)?;
                Some(Arc::new(RenderImage::new(vec![image::Frame::new(img)])))
            })
        };
        let replace = |slot: &mut Option<Arc<RenderImage>>, next: Option<Arc<RenderImage>>, window: &mut Window| {
            if let Some(old) = std::mem::replace(slot, next) {
                let _ = window.drop_image(old);
            }
        };
        replace(&mut self.hero_figure, make(frame.figure), window);
        replace(&mut self.hero_rain, make(frame.rain), window);
        replace(&mut self.hero_tab, make(frame.tab), window);
        if frame.mini.is_some() {
            replace(&mut self.hero_mini, make(frame.mini), window);
        }
        self.hero_phase = frame.phase;
        cx.notify();
    }

    pub fn trigger_morph(&mut self, cx: &mut Context<Self>) {
        if self.page != 0 {
            return;
        }
        {
            let mut w = self.hero_wish.lock().unwrap();
            w.started = true;
            w.mode = HeroMode::Showcase;
            w.trigger = Some(HeroCmd::Toggle);
        }
        self.hero_awake.store(true, Ordering::Relaxed);
        self.hero_thread.unpark();
        self.body.chimes.play(if self.hero_phase.in_notch() { Chime::Show } else { Chime::Hide });
        cx.notify();
    }

    pub fn go(&mut self, page: usize, cx: &mut Context<Self>) {
        self.change_page(page, false, cx);
    }

    fn change_page(&mut self, page: usize, restoring: bool, cx: &mut Context<Self>) {
        let page = page.min(PAGES - 1);
        if page == self.page || self.exiting.is_some() {
            return;
        }
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        (self.from, self.page) = (self.page, page);
        if !restoring { self.body.chimes.play(Chime::Page); }
        self.save_progress(cx);
        let still = restoring || cx.reduce_motion();
        self.turn.jump(0.0);
        if still {
            self.turn.jump(1.0);
        } else {
            self.turn.to(1.0, spring(0.24, 0.12));
        }
        for (i, dot) in self.dots.iter_mut().enumerate() {
            let goal = if i == page { 20.0 } else { 6.0 };
            if still {
                dot.jump(goal);
            } else {
                dot.to(goal, spring(0.22, 0.0));
            }
        }
        let goal_h = if page == 0 { HERO_H_WELCOME } else { HERO_H_STEP };
        if still {
            self.hero_h.jump(goal_h);
        } else {
            self.hero_h.to(goal_h, spring(0.32, 0.0));
        }
        self.silk_stale = true;

        self.sync_hero(cx);
        if page == STYLE {
            for (at, on) in [self.body.hands.trust().autonomous(), self.body.chimes.enabled(), self.adaptive()].into_iter().enumerate() {
                self.knobs[at].jump(if on { 1.0 } else { 0.0 });
            }
        }
        cx.notify();
    }

    fn save_progress(&self, cx: &mut App) {
        if !super::kept_welcomed(cx) {
            super::kept(cx).prefs.set("welcomeStep", self.resume.unwrap_or(self.page));
        }
    }

    pub fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.page >= ACCOUNTS && !self.accounts.contains(&Account::Ready) {
            if self.page != ACCOUNTS { self.go(ACCOUNTS, cx); }
            if !self.accounts.contains(&Account::Checking) { self.refresh_accounts(cx); }
        } else if self.page == ACTIONS {
            self.begin(None, window, cx);
        } else {
            self.go(self.page + 1, cx);
        }
    }

    pub fn back(&mut self, cx: &mut Context<Self>) {
        self.resume = None;
        if self.page > 0 {
            self.go(self.page - 1, cx);
        }
    }

    fn begin(&mut self, action: Option<FirstAction>, window: &mut Window, cx: &mut Context<Self>) {
        if self.page != ACTIONS || self.exiting.is_some() { return; }
        if !self.accounts.contains(&Account::Ready) { self.go(ACCOUNTS, cx); return; }
        self.action = action;
        super::welcomed(cx);
        self.finish(window, cx);
    }

    pub fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.exiting.is_some() || self.closed {
            return;
        }
        self.exiting = Some(Instant::now());
        self.hero_awake.store(false, Ordering::Relaxed);
        let dur = exit_seconds(cx.reduce_motion());
        let from_splash = self.opened_from_splash;
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs_f32(dur + 0.03)).await;
            let _ = this.update_in(cx, |me, window, cx| me.complete(from_splash, window, cx));
        })
        .detach();
        cx.notify();
    }

    fn complete(&mut self, from_splash: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.closed {
            return;
        }
        self.closed = true;
        let action = self.action;
        let accounts = self.accounts;
        let room = self.room.clone();
        window.defer(cx, move |window, cx| {
            let _ = room.update(cx, |room, cx| {
                room.new.access = room.desk.read(|s| s.prefs.access);
                room.parts.scenery.onboarding = None;
                if let Some(action) = action {
                    crate::card::new_chat(room, window, cx);
                    // Keep a working explicit choice. Otherwise let Bruh select a connected account.
                    let current = &room.new.engine;
                    if !current.automatic() && !CLIENTS.iter().zip(accounts).any(|(&c, a)| c == current.client && a == Account::Ready) {
                        room.new.engine = Default::default();
                    }
                    room.fields.text.update(cx, |f, cx| {
                        let draft = f.value();
                        let prompt = action.prompt();
                        if draft.is_empty() { f.set_value(prompt, window, cx); }
                        else if !draft.ends_with(prompt) { f.set_value(format!("{draft}\n{prompt}"), window, cx); }
                    });
                    if action == FirstAction::Document && !crate::notch::scripted() { room.choose_files(window, cx); }
                }
                room.fields.text.update(cx, |f, cx| f.focus(window, cx));
                if from_splash {
                    crate::stage::arrive_from_notch(room, cx);
                } else {
                    crate::float::veil(room, false, cx);
                    crate::stage::reseat(room, cx);
                }
                cx.notify();
            });
        });
    }

    /// Prepares the small background previews behind the silk, or on first use.
    fn prepare_looks(&mut self, dark: bool, window: &mut Window, cx: &mut Context<Self>) {
        let scale = window.scale_factor();
        if !std::mem::replace(&mut self.places_asked, true) {
            let size = ((LOOK.0 * scale) as u32, (LOOK.1 * scale) as u32);
            // The light on screen goes first.
            for night in [dark, !dark] {
                for (at, backdrop) in QUICK_BACKDROPS.into_iter().enumerate() {
                    let Some(place) = backdrop.place() else { continue };
                    let sight = Sight { kind: place.kind(), dark: night };
                    let ticket = (at * 2 + usize::from(night)) as u64;
                    press::ask(Job::Scene { ticket, sight, calm: false, time: None, size, crop: press::seen(LOOK.0, LOOK.1) }, &self.silk_reply);
                }
            }
        }
        let tone = if dark { 0xec } else { 0x1b };
        let land = super::kept(cx).choice.land(engraving::feast::today());
        let key = ([tone; 3], dark, land, scale.round().max(1.0) as usize);
        if self.engraved.as_ref().is_none_or(|e| e.0 != key) {
            let fresh = engraving::thumbnail(land, key.0, dark, key.3);
            if let Some((_, old)) = self.engraved.replace((key, fresh)) {
                let _ = window.drop_image(old);
            }
        }
    }

    /// Saves the chosen initial chat backdrop immediately so the blurred app behind the modal updates live.
    fn choose_backdrop(&mut self, backdrop: Backdrop, window: &mut Window, cx: &mut Context<Self>) {
        self.body.chimes.play(Chime::Pick);
        super::choose(true, window, cx, |c| c.backdrop = backdrop);
        cx.notify();
    }

    fn choose_hideout(&mut self, place: &str, cx: &mut Context<Self>) {
        if self.hideout == place {
            return;
        }
        self.hideout = place.to_owned();
        self.body.prefs.set("hideout", place);
        self.body.chimes.play(Chime::Pick);
        let _ = self.room.update(cx, |room, cx| crate::float::hide_in(room, place, cx));
        cx.notify();
    }

    fn sync_hero(&self, cx: &App) {
        let mut wish = self.hero_wish.lock().unwrap();
        wish.mode = if self.page == 0 { HeroMode::Showcase } else { HeroMode::MiniFace };
        wish.mood = match self.page {
            ACCOUNTS if self.accounts.contains(&Account::Ready) => Mood::Delighted,
            ACCOUNTS if self.accounts.contains(&Account::Checking) => Mood::Thinking,
            ACCOUNTS => Mood::Unsure,
            STYLE => Mood::Warm,
            ACTIONS => Mood::Curious,
            _ => Mood::Warm,
        };
        wish.still = cx.reduce_motion();
        let awake = !self.awaiting_handoff && self.exiting.is_none() && self.visible;
        self.hero_awake.store(awake, Ordering::Relaxed);
        if awake { self.hero_thread.unpark(); }
    }

    fn refresh_accounts(&self, cx: &mut Context<Self>) {
        if crate::notch::scripted() { return; }
        let room = self.room.clone();
        cx.defer(move |cx| {
            let _ = room.update(cx, |room, cx| {
                crate::clients::refresh(room, cx);
                cx.notify();
            });
        });
    }

    fn adaptive(&self) -> bool {
        self.body.prefs.on("adaptive", true)
    }

    fn switch(&mut self, at: usize, cx: &mut Context<Self>) {
        let on = match at {
            0 => !self.body.hands.trust().autonomous(),
            1 => !self.body.chimes.enabled(),
            _ => !self.adaptive(),
        };
        if at == 0 {
            self.body.hands.trust().set_access(if on { Access::Auto } else { Access::Ask });
            self.body.desk.prefer(|p| {
                p.access = if on {
                    bruh_core::model::Access::Auto
                } else {
                    bruh_core::model::Access::Ask
                }
            });
        } else if at == 1 {
            self.body.chimes.enable(on);
        } else {
            self.body.prefs.set("adaptive", on);
            self.hero_wish.lock().unwrap().adaptive = on;
            self.hero_thread.unpark();
            let _ = self.room.update(cx, |room, cx| crate::float::adapt(room, on, cx));
        }
        self.body.chimes.play(if on { Chime::On } else { Chime::Off });
        let goal = if on { 1.0 } else { 0.0 };
        if cx.reduce_motion() {
            self.knobs[at].jump(goal);
        } else {
            self.knobs[at].to(goal, spring(0.22, 0.16));
        }
        cx.notify();
    }

    fn pointer(&mut self, pos: Point<Pixels>, vp: Size<Pixels>) {
        let (w, h) = (f32::from(vp.width).max(1.0), f32::from(vp.height).max(1.0));
        let nx = ((f32::from(pos.x) / w) * 2.0 - 1.0).clamp(-1.0, 1.0);
        let ny = ((f32::from(pos.y) / h) * 2.0 - 1.0).clamp(-1.0, 1.0);
        self.ptr_target = (nx, ny);
        self.ptr_moved = Some(Instant::now());
        if let Ok(mut hw) = self.hero_wish.lock() {
            hw.look = [nx * 0.85, ny * 0.85];
        }
    }

    fn step_silk(&mut self, card_w: f32, banner_h: f32, dark: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.silk_dark != dark {
            self.silk_dark = dark;
            self.silk_stale = true;
        }
        let still = cx.reduce_motion();
        let seen = (beat::seen(window) || crate::notch::scripted()) && self.exiting.is_none();
        if seen != self.visible {
            self.visible = seen;
            self.sync_hero(cx);
        }
        let now = Instant::now();
        let dt = (now - self.last_step).as_secs_f32().min(0.08);
        self.last_step = now;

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

        if let Ok(mut hw) = self.hero_wish.lock() {
            let scale = window.scale_factor().max(1.0);
            hw.panel = (card_w, HERO_H_WELCOME);
            if hw.still != still || hw.scale != scale {
                hw.scale = scale;
                hw.still = still;
                self.hero_thread.unpark();
            }
        }

        let tex_w = ((card_w * 1.35).round() as u32).clamp(200, 860);
        let tex_h = ((banner_h * 1.35).round() as u32).clamp(96, 380);
        if (tex_w, tex_h) != self.silk_size {
            self.silk_stale = true;
        }
        let pace = if super::power::saving() { SAVING_FPS } else { BANNER_FPS };
        let passed = self.silk_last.elapsed().as_secs_f32();
        let due = self.silk_image.is_none() || self.silk_stale || (!still && seen && passed >= 0.85 / pace);

        if due && (seen || self.awaiting_handoff) && !self.silk_busy {
            self.silk_size = (tex_w, tex_h);
            let t = self.silk_offset + self.silk_epoch.elapsed().as_secs_f32();
            let params = SilkParams {
                size: (card_w, banner_h),
                scale: window.scale_factor().max(1.0),
                time: t,
                pointer: self.ptr_smooth,
                pointer_active: self.ptr_active,
                dark,
                reveal: 1.0,
                exit: 0.0,
                color: 1.0,
                still,
                morph_card: None,
                banner: true,
                // Clip top-left and top-right corners to the exact card corner radius in WGSL.
                banner_radius_pt: crate::dressing::eased(CARD_RADIUS),
                banner_fade_y: if self.page == 0 { 0.88 } else { 0.90 },
            };
            self.silk_busy = true;
            self.silk_stale = false;
            self.silk_last = now;
            self.silk_ticket += 1;
            press::ask(
                Job::Splash { ticket: self.silk_ticket, size: (tex_w, tex_h), told: params.bytes() },
                &self.silk_reply,
            );
        }

        if seen && !still {
            beat::again(("onboarding-silk", cx.entity_id()).into(), pace, window, cx);
        }
    }

    #[cfg(feature = "puppet")]
    pub fn order(&mut self, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Self>) {
        match what {
            "onboarding_step" => {
                if self.awaiting_handoff {
                    self.handoff(4.5, window, cx);
                }
                self.go(rest.parse().unwrap_or(0), cx);
            }
            "onboarding_down" => self.scroll.set_offset(point(px(0.0), px(-rest.parse::<f32>().unwrap_or(0.0)))),
            "onboarding_morph" => {
                if self.awaiting_handoff {
                    self.handoff(4.5, window, cx);
                }
                let cmd = match rest.trim() {
                    "notch" => HeroCmd::ToNotch,
                    "humanoid" => HeroCmd::ToHumanoid,
                    _ => HeroCmd::Toggle,
                };
                {
                    let mut w = self.hero_wish.lock().unwrap();
                    w.started = true;
                    w.trigger = Some(cmd);
                }
                self.hero_awake.store(true, Ordering::Relaxed);
                self.hero_thread.unpark();
            }
            "onboarding_next" => self.next(window, cx),
            "onboarding_try" => self.begin(match rest {
                "document" => Some(FirstAction::Document),
                "music" => Some(FirstAction::Music),
                "screen" => Some(FirstAction::Screen),
                _ => None,
            }, window, cx),
            "onboarding_close" => self.finish(window, cx),
            _ => {}
        }
        cx.notify();
    }
}

impl Render for Onboarding {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = resolve_dark(window, cx);
        let still = cx.reduce_motion();
        let vp = window.viewport_size();
        let (vw, vh) = (f32::from(vp.width).max(360.0), f32::from(vp.height).max(360.0));
        let (card_w, card_h) = card_size(vw, vh);
        let hero_h = self.hero_h.value();

        self.step_silk(card_w, hero_h, dark, window, cx);

        let exit_p = self.exiting.map_or(0.0, |at| (at.elapsed().as_secs_f32() / exit_seconds(still)).min(1.0));
        // The card clears the centre before the rising front reaches it.
        let exit_ease = ease_in(if still { exit_p } else { (exit_p / 0.34).min(1.0) });

        let animating = self.turn.moving()
            || self.hero_h.moving()
            || self.content_in.moving()
            || self.backdrop_in.moving()
            || self.dots.iter().chain(&self.knobs).any(Moving::moving)
            || self.exiting.is_some();
        if animating {
            window.request_animation_frame();
        }

        // Crisp translucent blur (`6.5pt`) so the freshly opened initial Bruh app (sidebar,
        // «Buenos días», landscape and composer) stays clearly recognizable behind the modal.
        let backdrop_p = (self.backdrop_in.value() * if still { 1.0 - exit_ease } else { 1.0 }).clamp(0.0, 1.0);
        let blur_sigma = if still { 4.5 * backdrop_p } else { BACKDROP_BLUR * backdrop_p };
        let dim = if dark { 0.36 } else { 0.08 } * backdrop_p;
        let veil = if self.exiting.is_some() && !still {
            let travel = curve(0.32, 0.0, 0.66, 1.0)(exit_p);
            frost::lift_veil(blur_sigma, dim, travel).into_any_element()
        } else {
            frost::veil(blur_sigma, black().opacity(dim), 0.0).into_any_element()
        };

        // Pure neutral surfaces and inks matching `splash_silk.wgsl` exactly for a zero-seam handoff.
        let card_bg: Hsla = if dark { rgb(0x121212).into() } else { rgb(0xffffff).into() };
        let ink: Hsla = if dark { rgb(0xf2f2f2).into() } else { rgb(0x141414).into() };
        let soft: Hsla = if dark { rgb(0xa0a0a0).into() } else { rgb(0x666666).into() };
        let row_bg: Hsla = if dark { white().opacity(0.055) } else { black().opacity(0.036) };
        let row_hover: Hsla = if dark { white().opacity(0.095) } else { black().opacity(0.064) };
        let card_border: Hsla = if dark { white().opacity(0.09) } else { black().opacity(0.08) };

        let content_alpha = (self.content_in.value() * (1.0 - exit_ease)).clamp(0.0, 1.0);
        let content_y = if still { 0.0 } else { mix(10.0, 0.0, self.content_in.value()) + 10.0 * exit_ease };
        let card_alpha = if self.opened_from_splash {
            (1.0 - exit_ease).clamp(0.0, 1.0)
        } else {
            (self.backdrop_in.value() * (1.0 - exit_ease)).clamp(0.0, 1.0)
        };
        let card_y = if still {
            0.0
        } else if self.opened_from_splash {
            14.0 * exit_ease
        } else {
            mix(16.0, 0.0, self.backdrop_in.value()) + 14.0 * exit_ease
        };

        let close_label = if super::kept_welcomed(cx) { t!("Cerrar") } else { t!("Más tarde") };
        let close_pill = hero_pill("onboarding-close", None, close_label, dark)
            .aria_label(close_label)
            .on_click(cx.listener(|me, _, window, cx| me.finish(window, cx)));

        let hero_overlay = if self.page == 0 {
            self.render_hero_stage(card_w, dark, cx)
        } else {
            self.render_step_badge()
        };

        let hero = div()
            .relative()
            .flex_none()
            .w_full()
            .h(px(hero_h))
            .overflow_hidden()
            .when_some(self.silk_image.clone(), |d, img_tex| {
                d.child(img(ImageSource::Render(img_tex)).object_fit(ObjectFit::Fill).absolute().inset_0().size_full())
            })
            .child(div().absolute().inset_0().opacity(content_alpha).child(hero_overlay))
            .child(
                div()
                    .absolute()
                    .top(px(14.0))
                    .right(px(16.0))
                    .opacity(content_alpha)
                    .child(close_pill),
            );

        let turn = self.turn.value();
        let turning = self.turn.moving();
        let dir = if self.page >= self.from { 1.0 } else { -1.0 };
        let body_h = (card_h - hero_h - 64.0).max(160.0);

        self.narrow = card_w < 540.0;
        if self.page == STYLE {
            self.prepare_looks(dark, window, cx);
        }

        let page_layer = |page: usize, x_off: f32, alpha: f32, me: &mut Self, cx: &mut Context<Self>| {
            let layer = div().absolute().inset_0().left(px(x_off)).opacity(alpha.clamp(0.0, 1.0));
            let current = page == me.page;
            let scroll = me.scroll.clone();
            let content = me.render_page(page, dark, ink, soft, row_bg, row_hover, cx);
            // The greeting stands alone in the middle; the steps start at one height, so their titles do not jump.
            if page == 0 {
                return layer.px(px(28.0)).flex().flex_col().items_center().justify_center().child(content);
            }
            let sheet = div()
                .id(("onboarding-page", page))
                .size_full()
                .px(px(28.0))
                .pt(px(STEP_TOP))
                .overflow_y_scroll()
                .when(current, |d| d.track_scroll(&scroll))
                .child(content);
            // In a low window what does not fit fades, so that it is seen to go on.
            layer.child(crate::frost::fade_edges(sheet, move |_| {
                if !current { return (px(0.0), px(0.0)); }
                let at = f32::from(-scroll.offset().y);
                (px(if at > 2.0 { 14.0 } else { 0.0 }), px(if f32::from(scroll.max_offset().y) - at > 2.0 { 24.0 } else { 0.0 }))
            }).size_full())
        };
        let old_layer = turning.then(|| page_layer(self.from, -28.0 * dir * turn, 1.0 - turn, self, cx));
        let new_layer = page_layer(
            self.page,
            if turning { 28.0 * dir * (1.0 - turn) } else { 0.0 },
            if turning { turn } else { 1.0 },
            self,
            cx,
        );

        let footer = self.render_footer(dark, ink, soft, row_bg, row_hover, cx);

        let card_shadows = if dark {
            vec![shadow(0.50, 40.0, 14.0), shadow(0.24, 8.0, 2.0)]
        } else {
            vec![shadow(0.14, 34.0, 12.0), shadow(0.06, 6.0, 2.0)]
        };

        let card = div()
            .id("onboarding-card")
            .relative()
            .top(px(card_y))
            .w(px(card_w))
            .h(px(card_h))
            .rounded(px(CARD_RADIUS))
            .overflow_hidden()
            .bg(card_bg)
            .shadow(card_shadows)
            .opacity(card_alpha)
            .flex()
            .flex_col()
            .child(hero)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(body_h))
                    .w_full()
                    .overflow_hidden()
                    .opacity(content_alpha)
                    .top(px(content_y))
                    .children(old_layer)
                    .child(new_layer),
            )
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .h(px(64.0))
                    .px(px(28.0))
                    .opacity(content_alpha)
                    .flex()
                    .items_center()
                    .child(footer),
            )
            // Crisp hairline rounded border painted over the top-clipped silk banner so corners sit 100% flush.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(CARD_RADIUS))
                    .border_1()
                    .border_color(card_border),
            );

        let me = cx.entity().downgrade();
        div()
            .id("onboarding-overlay")
            .track_focus(&self.focus)
            .occlude()
            .absolute()
            .inset_0()
            .font_family(crate::dressing::letter())
            .on_key_down(cx.listener(|me, e: &KeyDownEvent, window, cx| {
                if e.is_held || me.exiting.is_some() {
                    return;
                }
                match e.keystroke.key.as_str() {
                    "enter" => me.next(window, cx),
                    "escape" => me.finish(window, cx),
                    "left" => me.back(cx),
                    "right" => me.next(window, cx),
                    _ => {}
                }
            }))
            .child(
                canvas(|_, _, _| {}, move |_, _, window, _| {
                    window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                        if phase == DispatchPhase::Bubble {
                            let _ = me.update(cx, |me, _| me.pointer(e.position, vp));
                        }
                    });
                })
                .absolute()
                .inset_0(),
            )
            .child(veil)
            .when(card_alpha > 0.0, |d| d.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(card),
            ))
            .when(self.exiting.is_some(), |d| d.child(div().absolute().inset_0().occlude()))
    }
}

