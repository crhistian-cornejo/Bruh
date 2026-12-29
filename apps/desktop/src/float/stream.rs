//! Putting him away and bringing him back: he turns into characters that run to the edge of the screen, and back. Stream.swift,
//! AppDelegate+Hiding.swift; the characters themselves are drawn by `Renderer::rain`.
use super::{hub::*, person::{run_later, run_later_in}, place::*};
use crate::face::straight;
use bruh_figure::{CANVAS, Mood, Pose, Renderer, Shape, Trip, uniforms};
use bruh_system::chime::Chime;
use futures::{StreamExt, channel::mpsc};
use gpui::{prelude::*, *};
use std::{sync::Arc, time::{Duration, Instant}};

/// How long the whole way takes, and how much of it he takes to fall apart.
pub const SECONDS: f32 = 1.25;
pub const PARTING: f32 = 0.40;
/// A frame that comes late does not jump ahead.
pub fn advance(part: f32, seconds: f32) -> f32 { (part + seconds.max(0.0).min(1.0 / 40.0) / SECONDS).min(1.0) }
pub fn veil(time: f32) -> f32 { (time / PARTING).clamp(0.0, 1.0) }

pub struct Flight {
    pub shown: Option<Shown<FlightView>>, pub picture: Option<Arc<RenderImage>>,
    out: bool, born: Instant, job: Option<Job>,
    /// Frozen half way, for a photograph.
    still: bool,
    _frames: Option<Task<()>>,
}
struct Job { trip: Trip, figure: Pose, size: (u32, u32), out: bool, stop: Option<f32> }

/// The colour of each of the 32 by 28 cells of characters, taken from a picture of him.
fn colours(renderer: &mut Renderer, pose: &Pose) -> Option<Vec<[f32; 4]>> {
    let pixels = renderer.render(&uniforms(pose, 1.0), CANVAS.0 as u32, CANVAS.1 as u32).ok()?;
    Some((0..32 * 28).map(|i| {
        let at = (((i / 32) * 6 + 3) * 160 + (i % 32) * 5 + 2) * 4;
        let p = &pixels[at..at + 4];
        let a = p[3] as f32 / 255.0;
        if a > 0.05 { [p[2] as f32 / 255.0 / a, p[1] as f32 / 255.0 / a, p[0] as f32 / 255.0 / a, a] } else { [0.0; 4] }
    }).collect())
}
fn fly(mut job: Job, mut send: mpsc::Sender<(Vec<u8>, f32)>) {
    let Ok(mut renderer) = Renderer::new() else { return };
    job.trip.colours = colours(&mut renderer, &job.figure).unwrap_or_default();
    let (mut part, mut last) = (job.stop.unwrap_or(0.0), Instant::now());
    // Sixty a second by the clock and not by what each one leaves over: a sleep always wakes a little late, and that added up.
    let mut due = last;
    loop {
        if send.is_closed() { return; }
        let start = Instant::now();
        if job.stop.is_none() { part = advance(part, (start - last).as_secs_f32()); }
        last = start;
        job.trip.time = if job.out { part } else { 1.0 - part };
        let Ok(mut pixels) = renderer.rain(&job.trip, job.size.0, job.size.1) else { return };
        straight(&mut pixels);
        // The last one must arrive: it is what ends the trip.
        let last_one = part >= 1.0 || job.stop.is_some();
        let mut frame = (pixels, part);
        while let Err(why) = send.try_send(frame) {
            if why.is_disconnected() { return; }
            if !last_one { break; }
            frame = why.into_inner();
            std::thread::sleep(Duration::from_millis(4));
        }
        if last_one { return; }
        due = (due + Duration::from_micros(16_667)).max(Instant::now());
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
    }
}

impl Hub {
    /// Puts him in the edge of the screen. He goes on telling what ends.
    pub fn put_away(&mut self, cx: &mut Context<Self>) {
        if !self.c.on || self.c.hidden { return; }
        self.held = self.seat.or(self.errand.take().map(|e| e.0));
        self.unsit(cx);
        self.body.chimes.play(Chime::Hide);
        self.flight_settle(cx);
        self.bubble_hush(cx);
        self.close_menu(cx);
        self.hide_mark(cx);
        self.c.hidden = true;
        cx.emit(super::Touch::Away);
        if self.still { self.settle_away(true, cx); } else {
            self.c.tab = TabSpot::near(self.at.mid(), self.screen);
            if !self.tabless() { self.show_tab(cx); }
            let goal = self.shelter(self.screen);
            self.run_trip(true, self.at, goal, None, cx);
        }
        self.save();
        self.tick_soon(cx);
    }
    /// Straight to the tab, with no trip.
    pub fn settle_away(&mut self, animated: bool, cx: &mut Context<Self>) {
        if animated { self.c.tab = TabSpot::near(self.at.mid(), self.screen); self.save(); }
        if self.at.w <= 0.0 { self.screen = self.screen_of(super::native::pointer()); self.at = self.c.spot.frame(self.screen); }
        self.leave(cx);
        if !self.tabless() { self.show_tab(cx); self.come(); }
    }
    /// Where he hides: the side tab, the notch, or his icon in the bar when «Se esconde en» says so. If the icon does not fit
    /// there, the tab does for it, as on the Mac.
    pub fn in_notch(&self) -> bool { self.body.prefs.text("hideout") == "notch" }
    /// The middle of his icon in the bar, when that is where he hides and it is in sight.
    pub fn bar_spot(&self) -> Option<(f32, f32)> {
        if self.body.prefs.text("hideout") != "bar" { return None; }
        crate::usage::middle().filter(|&at| self.screens.iter().any(|s| s.full.has(at)))
    }
    /// No tab comes out: the notch or the icon keep him.
    pub fn tabless(&self) -> bool { self.in_notch() || self.bar_spot().is_some() }
    /// The middle of the hiding place, where the characters run to.
    pub fn shelter(&self, screen: Screen) -> (f32, f32) {
        if let Some(at) = self.bar_spot() { return at; }
        if !self.in_notch() { return self.c.tab.shelter(screen); }
        let notch = super::native::notched().or_else(|| self.screens.first().copied()).unwrap_or(screen);
        (notch.full.mid().0, notch.full.y + 16.0 * notch.unit)
    }
    /// The choice of «Se esconde en»; put away, he moves to the new place at once.
    pub fn hide_in(&mut self, place: &str, cx: &mut Context<Self>) {
        self.body.prefs.set("hideout", place);
        if !self.c.on || !self.c.hidden { return; }
        if self.tabless() { self.drop_tab(cx) } else { self.show_tab(cx); self.come(); }
        self.tick_soon(cx);
        // What hung from the old place goes to the new one.
        cx.emit(super::Touch::Away);
    }
    /// Brings him to the screen where the pointer is.
    pub fn reveal(&mut self, cx: &mut Context<Self>) {
        if !self.c.on { return; }
        self.flight_settle(cx);
        self.close_menu(cx);
        let before = self.screen;
        // With the big window open his place is its edge, wherever the pointer is.
        if self.c.hidden { self.seat = self.held.take(); }
        let screen = self.screen_of(self.seat.map_or_else(super::native::pointer, |s| s.frame.mid()));
        (self.screen, self.glide) = (screen, None);
        self.at = self.seat.map_or_else(|| self.c.spot.frame(screen), |s| s.frame);
        if self.c.hidden { self.come_back(before, cx); }
        else if let Some(p) = &self.person { if self.seat.is_none() { self.ops.push(Op::Front(p.native)); } self.put_person(); }
        else { self.stand(0.0, cx); }
        self.react(Mood::Delighted);
        self.tick_soon(cx);
    }
    fn come_back(&mut self, tab_screen: Screen, cx: &mut Context<Self>) {
        self.c.hidden = false;
        self.save();
        self.body.chimes.play(Chime::Show);
        self.bubble_hush(cx);
        let goal = self.shelter(tab_screen);
        self.tab_leave();
        if self.still { self.stand(0.0, cx); return; }
        self.run_trip(false, self.at, goal, None, cx);
        self.stand(1.0, cx);
    }
    /// The panel of the trip, from the figure to the hiding place, and the thread that draws it. `stop` freezes it there.
    pub fn run_trip(&mut self, out: bool, figure: Rect, goal: (f32, f32), stop: Option<f32>, cx: &mut Context<Self>) {
        let u = self.screen.unit;
        let area = trip_area(figure, goal, u);
        let panel = (area.w / u, area.h / u);
        let trip = Trip { panel, time: if out { 0.0 } else { 1.0 }, body: [(figure.x - area.x) / u, (figure.y - area.y) / u, figure.w / u, figure.h / u], goal: ((goal.0 - area.x) / u, (goal.1 - area.y) / u), spread: if self.bar_spot() == Some(goal) { 0.25 } else { 1.0 }, mono: self.c.mono, colours: vec![] };
        let pose = self.pose(0.0);
        let job = Job { trip, figure: pose, size: (0, 0), out, stop };
        self.flight = Some(Flight { shown: None, picture: None, out, born: Instant::now(), job: Some(job), still: stop.is_some(), _frames: None });
        self.open(FLIGHT, area, panel, 1, |hub, _, cx| cx.new(|cx| { let watch = cx.observe(&hub, |_, _, cx| cx.notify()); FlightView { hub, held: None, _watch: watch } }), move |h, mut shown, cx| {
            let mut ops = vec![Op::Place(shown.native, area)];
            shown.pass(true, &mut ops);
            run_later(ops);
            let Some(flight) = &mut h.flight else { return };
            let Some(mut job) = flight.job.take() else { return };
            job.size = ((panel.0 * shown.scale).round() as u32, (panel.1 * shown.scale).round() as u32);
            flight.shown = Some(shown);
            flight.born = Instant::now();
            let (w, ht) = job.size;
            let (send, mut frames) = mpsc::channel::<(Vec<u8>, f32)>(1);
            std::thread::Builder::new().name("lluvia".into()).spawn(move || fly(job, send)).expect("a thread for the characters");
            flight._frames = Some(cx.spawn(async move |this, cx| {
                while let Some((pixels, part)) = frames.next().await {
                    if this.update(cx, |h, cx| h.flew(pixels, (w, ht), part, cx)).is_err() { return; }
                }
            }));
        }, cx);
    }
    /// A frame of the trip arrived: it is shown, and he falls apart or comes together to match it.
    fn flew(&mut self, pixels: Vec<u8>, size: (u32, u32), part: f32, cx: &mut Context<Self>) {
        let Some(flight) = &mut self.flight else { return };
        if let Some(picture) = image::RgbaImage::from_raw(size.0, size.1, pixels) { flight.picture = Some(Arc::new(RenderImage::new(vec![image::Frame::new(picture)]))); }
        let out = flight.out;
        let veil = veil(if out { part } else { 1.0 - part });
        if let Some(p) = &self.person { p.view.read(cx).face.read(cx).pose(|pose| pose.veil = veil); }
        // Whole in characters: the tab comes out to meet them and his window goes.
        if out && veil >= 1.0 && self.tab.as_ref().is_some_and(|t| !t.out) { self.come(); self.leave(cx); }
        if part >= 1.0 { if out && self.tab.is_none() { self.leave(cx); } self.end_flight(cx); }
        cx.notify();
    }
    fn end_flight(&mut self, cx: &mut Context<Self>) { self.rounds[FLIGHT] += 1; if let Some(w) = self.flight.take().and_then(|f| f.shown) { shut(w.window, cx) } }
    /// Ends a trip where it was going.
    pub fn flight_settle(&mut self, cx: &mut Context<Self>) {
        let Some(flight) = &self.flight else { return };
        if flight.out { self.come(); self.leave(cx); } else if let Some(p) = &self.person { p.view.read(cx).face.read(cx).pose(|pose| pose.veil = 0.0); }
        self.end_flight(cx);
    }
    pub fn tick_flight(&mut self, cx: &mut Context<Self>) -> bool {
        if self.flight.as_ref().is_some_and(|f| !f.still && f.born.elapsed().as_secs_f32() > SECONDS + 2.0) { self.flight_settle(cx); let ops = std::mem::take(&mut self.ops); run_later_in(ops, cx); }
        self.flight.is_some()
    }

    /// The six figures for the settings, drawn once by the same renderer.
    pub fn want_thumbs(&mut self, cx: &mut Context<Self>) {
        let mono = self.c.mono;
        if self.asking_thumbs || self.thumbs.as_ref().is_some_and(|t| t.0 == mono) { return; }
        self.asking_thumbs = true;
        let drawn = cx.background_executor().spawn(async move {
            let Ok(mut renderer) = Renderer::new() else { return vec![] };
            Shape::ALL.iter().filter_map(|&shape| {
                let pose = Pose { mood: Mood::Warm, palette: Mood::Warm.colors(), shape, mono, ..Pose::default() };
                let mut u = uniforms(&pose, 1.0);
                u[8][3] = 1.0;
                let (w, h) = (CANVAS.0 as u32 * 2, CANVAS.1 as u32 * 2);
                let mut pixels = renderer.render(&u, w, h).ok()?;
                straight(&mut pixels);
                Some(Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(w, h, pixels)?)])))
            }).collect()
        });
        cx.spawn(async move |this, cx| {
            let all: Vec<Arc<RenderImage>> = drawn.await;
            let _ = this.update(cx, |h, cx| { h.asking_thumbs = false; h.thumbs = Some((mono, all)); h.ask(cx, |_, _, _| {}); cx.notify(); });
        }).detach();
    }
}

pub struct FlightView { hub: Entity<Hub>, held: Option<Arc<RenderImage>>, _watch: Subscription }
impl Render for FlightView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let picture = self.hub.read(cx).flight.as_ref().and_then(|f| f.picture.clone());
        if let Some(old) = self.held.take() { if picture.as_ref().is_none_or(|p| p.id != old.id) { let _ = window.drop_image(old); } }
        self.held = picture.clone();
        div().size_full().when_some(picture, |d, i| d.child(img(ImageSource::Render(i)).size_full()))
    }
}

#[cfg(test)]
mod tests {
    use super::{advance, veil};
    #[test]
    fn the_way_takes_a_second_and_a_quarter() {
        let (mut part, mut frames) = (0.0, 0);
        while part < 1.0 { part = advance(part, 1.0 / 60.0); frames += 1; }
        assert!((75..=76).contains(&frames), "{frames}");
        assert_eq!(advance(0.0, 3.0), 0.02);
        assert_eq!(veil(0.2), 0.5);
        assert_eq!(veil(0.9), 1.0);
    }
}
