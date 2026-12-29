//! The first time Bruh opens (Welcome.swift): a window onto the sea at dusk that says hello, shows the accounts he can think
//! with, asks for the permissions with a button each, lets the user choose how free he is, and lets go. Settings opens it again.
#![allow(dead_code)]
mod pages;
pub(super) mod system;

use super::{beat, sea::Water, press::{self, Done, Job}};
use crate::{body::Body, face::Face, feel::{Moving, spring}, room::Room};
use bruh_core::model::Client;
use bruh_system::chime::Chime;
use futures::{StreamExt, channel::mpsc};
use gpui::{prelude::*, *};
use std::{sync::Arc, time::{Duration, Instant}};
use system::Account;

const SIZE: (f32, f32) = (640.0, 440.0);
const PAGES: usize = 5;
/// In the order the Swift app lists them.
const CLIENTS: [Client; 7] = Client::ALL;
/// The sea moves at this pace on its own, and at the other while the hand is in it or the page turns.
const FPS: f32 = 30.0;
const QUICK: f32 = 60.0;

struct Field { water: Water, /// Where it is seen from: at the horizon with him, from above under the words.
    view: Moving, dye: bruh_figure::Palette, image: Option<Arc<RenderImage>>, busy: bool, stale: bool, ticket: u64, last: Instant, reply: mpsc::UnboundedSender<Done> }

pub struct Welcome {
    body: Arc<Body>, room: WeakEntity<Room>, focus: FocusHandle,
    page: usize, from: usize, turn: Moving, risen: Moving, dots: [Moving; PAGES],
    sea: Field, face: Entity<Face>,
    accounts: [Account; 7], places: [Moving; 7],
    /// What is already allowed: Accessibility, screen, microphone and contacts; each with the growth of its tick.
    granted: [bool; 4], ticks: [Moving; 4], microphone: bool,
    knobs: [Moving; 3], browser: String,
    watch: Option<Task<()>>, _tasks: Vec<Task<()>>,
    #[cfg(feature = "puppet")]
    pub held: Option<f32>,
    #[cfg(feature = "puppet")]
    forced: bool,
}

/// Opens the window, in the middle of the screen. The window arrives in a moment.
pub fn open(body: Arc<Body>, room: WeakEntity<Room>, dye: bruh_figure::Palette, cx: &mut App) -> Task<gpui::Result<WindowHandle<Welcome>>> {
    // With a script it stays behind and leaves the keyboard to who is working.
    let quiet = cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size(px(SIZE.0), px(SIZE.1)), cx)), focus: !quiet, show: true, is_resizable: false, is_minimizable: false,
        titlebar: Some(TitlebarOptions { title: Some(t!("Bienvenida").into()), appears_transparent: true, traffic_light_position: None }), ..WindowOptions::default()
    };
    let opened = cx.open_window(options, move |window, cx| { only_close(window); cx.new(|cx| Welcome::new(body, room, dye, window, cx)) });
    if !quiet { cx.activate(true); }
    opened
}

/// Only the close button, as the window of the Swift app; dragging the sea moves it.
#[cfg(target_os = "macos")]
fn only_close(window: &Window) {
    use objc2::{msg_send, runtime::AnyObject};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return };
    let view = handle.ns_view.as_ptr() as *mut AnyObject;
    // SAFETY: GPUI gives the view of a window that is alive, on the thread of the interface.
    unsafe {
        let host: *mut AnyObject = msg_send![view, window];
        if host.is_null() { return; }
        for button in [1usize, 2] {
            let button: *mut AnyObject = msg_send![host, standardWindowButton: button];
            if !button.is_null() { let _: () = msg_send![button, setHidden: true]; }
        }
        let _: () = msg_send![host, setMovableByWindowBackground: true];
    }
}
#[cfg(not(target_os = "macos"))]
fn only_close(_: &Window) {}

impl Welcome {
    fn new(body: Arc<Body>, room: WeakEntity<Room>, dye: bruh_figure::Palette, window: &mut Window, cx: &mut Context<Self>) -> Welcome {
        let (reply, mut told) = mpsc::unbounded();
        let reader = cx.spawn_in(window, async move |this, cx| {
            while let Some(done) = told.next().await {
                if this.update_in(cx, |me, window, cx| me.arrived(done, window, cx)).is_err() { return; }
            }
        });
        let face = cx.new(|cx| Face::new(150.0, true, window, cx));
        face.read(cx).pose(|p| p.adaptive = false);
        cx.observe_window_visibility(window, |_, _, _, cx| cx.notify()).detach();
        // Coming back from Terminal or from a download page.
        cx.observe_window_activation(window, |me, window, cx| if window.is_window_active() && me.page == 1 { me.look_for_accounts(cx) }).detach();
        // What the sea was drawn on is let go with the window.
        let gone = reply.clone();
        cx.on_release(move |_, _| press::ask(Job::Leave, &gone)).detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut risen = Moving::new(0.0);
        if cx.reduce_motion() { risen.jump(1.0) } else { risen.ease(1.0, 0.2, crate::feel::ease_out) }
        Welcome {
            body, room, focus, page: 0, from: 0, turn: Moving::new(1.0), risen, dots: std::array::from_fn(|i| Moving::new(if i == 0 { 18.0 } else { 6.0 })),
            sea: Field { water: Water::default(), view: Moving::new(0.0), dye, image: None, busy: false, stale: false, ticket: 0, last: Instant::now(), reply },
            face, accounts: [Account::Checking; 7], places: std::array::from_fn(|i| Moving::new(i as f32)), granted: [false; 4], ticks: [Moving::new(0.0); 4], microphone: false,
            knobs: [Moving::new(0.0); 3], browser: system::browser(), watch: None, _tasks: vec![reader],
            #[cfg(feature = "puppet")]
            held: None,
            #[cfg(feature = "puppet")]
            forced: false,
        }
    }

    fn arrived(&mut self, done: Done, window: &mut Window, cx: &mut Context<Self>) {
        match done {
            Done::Sea { ticket, image } if ticket == self.sea.ticket => {
                self.sea.busy = false;
                if let Some(old) = self.sea.image.replace(image) { let _ = window.drop_image(old); }
            }
            // With no card there is no sea: the colour of the night stays.
            Done::Failed(why) => { eprintln!("{why}"); self.sea.busy = false; }
            _ => return,
        }
        cx.notify();
    }

    fn go(&mut self, page: usize, cx: &mut Context<Self>) {
        let page = page.min(PAGES - 1);
        if page == self.page { return; }
        (self.from, self.page) = (self.page, page);
        self.turn.jump(0.0);
        let still = cx.reduce_motion();
        if still { self.turn.jump(1.0) } else { self.turn.to(1.0, spring(0.2, 0.2)) }
        for (i, dot) in self.dots.iter_mut().enumerate() {
            let goal = if i == page { 18.0 } else { 6.0 };
            if still { dot.jump(goal) } else { dot.to(goal, spring(0.2, 0.0)) }
        }
        self.sea.water.goal = if page % 2 == 1 { 0.6 } else { 0.35 };
        let view = if page == 0 { 0.0 } else { 1.0 };
        if still { self.sea.view.jump(view); self.sea.stale = true; } else if self.sea.view.goal() != view { self.sea.view.to(view, spring(0.5, 0.0)); }
        match page {
            1 => self.look_for_accounts(cx),
            2 => self.look_at_grants(true, cx),
            3 => for (at, on) in [self.body.hands.trust().autonomous(), self.body.chimes.enabled(), self.adaptive()].into_iter().enumerate() { self.knobs[at].jump(if on { 1.0 } else { 0.0 }) },
            _ => {}
        }
        cx.notify();
    }
    fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.page + 1 < PAGES { self.go(self.page + 1, cx) } else { self.done(window, cx) }
    }
    /// «Vamos»: it does not show by itself again.
    fn done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        super::welcomed(cx);
        let _ = self.room.update(cx, |room, cx| {
            // What was chosen here is what a new conversation starts with.
            room.new.access = room.desk.read(|s| s.prefs.access);
            room.parts.scenery.welcome = None;
            cx.notify();
        });
        window.remove_window();
    }

    fn look_for_accounts(&mut self, cx: &mut Context<Self>) {
        for (at, client) in CLIENTS.into_iter().enumerate() {
            let told = system::check(client);
            cx.spawn(async move |this, cx| {
                let Ok(state) = told.await else { return };
                let _ = this.update(cx, |me, cx| { me.accounts[at] = state; me.arrange(cx); cx.notify(); });
            }).detach();
        }
    }
    /// Each cell goes to its place, the ready ones first.
    fn arrange(&mut self, cx: &App) {
        let mut order = [0, 1, 2, 3, 4, 5, 6];
        order.sort_by_key(|i| (self.accounts[*i].rank(), *i));
        for (place, at) in order.into_iter().enumerate() {
            if cx.reduce_motion() { self.places[at].jump(place as f32) } else { self.places[at].to(place as f32, spring(0.2, 0.0)) }
        }
    }

    /// Looked at every so often while their page is up. `first` puts the ticks in place without a movement.
    fn look_at_grants(&mut self, first: bool, cx: &mut Context<Self>) {
        let needs = self.body.hands.grants();
        let microphone = system::microphone();
        self.microphone = microphone.is_some();
        let now = [needs.first().is_some_and(|n| n.has), needs.get(1).is_some_and(|n| n.has), microphone == Some(true), system::contacts()];
        let still = cx.reduce_motion();
        for (at, has) in now.into_iter().enumerate() {
            let goal = if has { 1.0 } else { 0.0 };
            if first || still { self.ticks[at].jump(goal) } else { self.ticks[at].to(goal, spring(0.2, 0.0)) }
        }
        if now != self.granted { self.granted = now; cx.notify(); }
        if first {
            self.watch = Some(cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(Duration::from_millis(1500)).await;
                let going = this.update(cx, |me, cx| { if me.page == 2 { me.look_at_grants(false, cx); } me.page == 2 });
                if !matches!(going, Ok(true)) { return; }
            }));
        }
    }
    fn allow(&mut self, at: usize, cx: &mut Context<Self>) {
        match self.body.hands.grants().get(at) {
            Some(need) if at < 2 => self.body.hands.request(need.grant),
            _ if at == 3 => system::ask_contacts(),
            _ => system::ask_microphone(),
        }
        cx.notify();
    }
    /// His colours follow his mood.
    fn adaptive(&self) -> bool { self.body.prefs.on("adaptive", true) }
    fn switch(&mut self, at: usize, cx: &mut Context<Self>) {
        let on = match at { 0 => !self.body.hands.trust().autonomous(), 1 => !self.body.chimes.enabled(), _ => !self.adaptive() };
        if at == 0 {
            self.body.hands.trust().set_access(if on { bruh_hands::Access::Auto } else { bruh_hands::Access::Ask });
            self.body.desk.prefer(|p| p.access = if on { bruh_core::model::Access::Auto } else { bruh_core::model::Access::Ask });
        } else if at == 1 {
            self.body.chimes.enable(on);
        } else {
            self.body.prefs.set("adaptive", on);
            let _ = self.room.update(cx, |room, cx| crate::float::adapt(room, on, cx));
        }
        self.body.chimes.play(if on { Chime::On } else { Chime::Off });
        let goal = if on { 1.0 } else { 0.0 };
        if cx.reduce_motion() { self.knobs[at].jump(goal) } else { self.knobs[at].to(goal, spring(0.2, 0.2)) }
        cx.notify();
    }

    /// Asks for the next moment of the sea when it is due.
    fn grow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (seen, still) = (window.is_visible(), cx.reduce_motion());
        // The script measures it with the screen locked.
        #[cfg(feature = "puppet")]
        let seen = seen || self.forced;
        let passed = self.sea.last.elapsed().as_secs_f32();
        // What moves for its own sake keeps half the pace; what answers the hand does not wait.
        let pace = if super::power::saving() || !(self.sea.water.stirred() || self.sea.view.moving()) { FPS } else { QUICK };
        let due = self.sea.image.is_none() || self.sea.stale || (seen && !still && passed >= 0.85 / pace);
        if due && !self.sea.busy {
            let scale = window.scale_factor();
            let size = ((SIZE.0 * scale) as u32, (SIZE.1 * scale) as u32);
            let told = self.sea.water.step(passed, SIZE, scale, self.sea.view.value().clamp(0.0, 1.0), &self.sea.dye, still);
            (self.sea.busy, self.sea.stale, self.sea.last) = (true, false, Instant::now());
            self.sea.ticket += 1;
            press::ask(Job::Sea { ticket: self.sea.ticket, size, told }, &self.sea.reply);
        }
        if seen && !still { beat::again((if pace > FPS { "mar vivo" } else { "mar" }, cx.entity_id()).into(), pace, window, cx); }
        self.face.read(cx).wake(seen && self.page == 0);
    }

    fn pointer(&mut self, at: Point<Pixels>, dragging: bool, cx: &mut Context<Self>) {
        self.sea.water.touch((f32::from(at.x), f32::from(at.y)), SIZE.0, self.sea.view.value().clamp(0.0, 1.0), dragging);
        self.face.read(cx).look(at);
    }

    /// An order of the script that looks at it.
    #[cfg(feature = "puppet")]
    pub fn order(&mut self, what: &str, rest: &str, _: &mut Window, cx: &mut Context<Self>) {
        match what {
            "paso" => { self.held = None; self.go(rest.parse().unwrap_or(0), cx); }
            // Holds the way to the next page at this point.
            "transicion" => { let at = rest.parse().unwrap_or(0.5); self.go(self.page + 1, cx); self.held = Some(at); }
            "quieto" => self.held = None,
            "vivo_bienvenida" => { self.forced = rest != "no"; cx.notify(); }
            "roce" => { let mut n = rest.split(' ').filter_map(|v| v.parse::<f32>().ok()); if let (Some(x), Some(y)) = (n.next(), n.next()) { self.pointer(point(px(x), px(y)), false, cx); } }
            _ => {}
        }
        cx.notify();
    }
}

impl Render for Welcome {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.grow(window, cx);
        #[cfg(feature = "puppet")]
        let held = self.held;
        #[cfg(not(feature = "puppet"))]
        let held: Option<f32> = None;
        let turn = held.unwrap_or_else(|| self.turn.value());
        let turning = held.is_some() || self.turn.moving();
        let moving = self.turn.moving() || self.risen.moving() || self.dots.iter().chain(&self.places).chain(&self.ticks).chain(&self.knobs).any(Moving::moving);
        if moving { window.request_animation_frame(); }
        let layer = |page: usize, x: f32, seen: f32, me: &mut Self, cx: &mut Context<Self>| {
            div().absolute().left(px(x)).top(px(-24.0)).w(px(SIZE.0)).h(px(SIZE.1)).flex().flex_col().items_center().justify_center().opacity(seen.clamp(0.0, 1.0)).child(me.page_of(page, cx))
        };
        // The new page comes from the right while the old one leaves to the left.
        let old = turning.then(|| layer(self.from, -40.0 * turn, 1.0 - turn, self, cx));
        let new = layer(self.page, if turning { 40.0 * (1.0 - turn) } else { 0.0 }, if turning { turn } else { 1.0 }, self, cx);
        let dots = div().absolute().bottom(px(18.0)).left_0().right_0().flex().justify_center().gap(px(7.0))
            .children(self.dots.map(|d| { let w = d.value(); div().w(px(w)).h(px(6.0)).rounded_full().bg(white().opacity(0.35 + 0.6 * ((w - 6.0) / 12.0).clamp(0.0, 1.0))) }));
        let me = cx.entity().downgrade();
        div().id("welcome").track_focus(&self.focus).size_full().relative().overflow_hidden().bg(rgb(0x140f2a)).text_color(white())
            .font_family(if cfg!(windows) { "Segoe UI" } else { ".AppleSystemUIFontRounded" })
            .on_key_down(cx.listener(|me, e: &KeyDownEvent, window, cx| if e.keystroke.key == "enter" && !e.is_held { me.next(window, cx) }))
            // The pointer is followed across the whole window, also over what is on top of the water.
            .child(canvas(|_, _, _| {}, move |_, _, window, _| window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| if phase == DispatchPhase::Bubble {
                let _ = me.update(cx, |me, cx| me.pointer(e.position, e.pressed_button == Some(MouseButton::Left), cx));
            })).absolute().size_full())
            .child(div().absolute().size_full().opacity(self.risen.value())
                .when_some(self.sea.image.clone(), |d, image| d.child(img(ImageSource::Render(image)).absolute().size_full()))
                .children(old).child(new).child(dots))
            .when(cfg!(windows), |d| d.child(div().id("close").absolute().top_0().right_0().w(px(46.0)).h(px(32.0)).flex().items_center().justify_center()
                .window_control_area(WindowControlArea::Close).hover(|s| s.bg(rgb(0xc42b1c))).child(crate::look::glyph("x", 18.0, white()))))
    }
}
