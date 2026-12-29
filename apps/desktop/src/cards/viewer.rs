//! The pictures and videos of the conversation seen large, in the chat itself. The one that is pressed flies out of its
//! thumbnail while the chat behind goes soft; the rest of its group wait at its sides, a swipe or an arrow away, and on
//! leaving it flies back into the thumbnail of the one being shown. There it is brought closer with a pinch, the wheel, the
//! keys or two clicks, and moved with the hand (the way it goes to the pointer is the one of Monocode's `image_lightbox`).
mod film;
mod math;
mod spots;
use super::files::{self, Media, folder_tip, glass, open};
use crate::feel::{Moving, curve, smooth};
use gpui::{prelude::*, *};
use math::{Rect, Sight, Stage, neighbour, tight};
use spots::Seen;
pub use spots::{out, placed, placed_whole};
use std::{path::PathBuf, rc::Rc, time::{Duration, Instant}};

const CLOSER: f32 = 2.5;
const STEP: f32 = 1.25;
/// The corners of what is seen large.
const ROUND: f32 = 8.0;
/// How soft the chat behind goes, and how dark: its colours are still told apart.
const SOFT: f32 = 28.0;
const DARK: f32 = 0.46;
/// From one picture to the next.
const TURN: f32 = 0.26;
/// How fast it leaves the thumbnail and how long it takes to settle; going back is quicker.
fn landing(t: f32) -> f32 { curve(0.2, 0.9, 0.2, 1.0)(t) }
fn homing(t: f32) -> f32 { curve(0.3, 0.6, 0.2, 1.0)(t) }

/// One of the pictures or videos of a group.
#[derive(Clone)]
pub struct Slide {
    pub path: PathBuf,
    /// Width over height, until the file is read.
    pub ratio: f32,
    /// The name its thumbnail says its place under.
    pub spot: SharedString,
}
/// Told which one is shown, for what gave them to turn to it too.
pub type Follow = Rc<dyn Fn(usize, &mut App)>;
/// A group to look at.
pub struct Slides {
    pub all: Vec<Slide>,
    pub at: usize,
    /// Whose they are.
    pub by: String,
    pub follow: Option<Follow>,
}

/// The mouse held down over it.
struct Drag { from: (f32, f32), sight: Sight, moved: bool, hand: Hand }
/// Two fingers on the trackpad.
struct Swipe {
    hand: Hand,
    far: (f32, f32),
    /// The system says when the fingers lift.
    phased: bool,
    last: Instant,
}
/// What a hand that carries the pictures remembers: which way it went first and where it has been.
struct Hand { across: Option<bool>, base: f32, began: Instant, x: Vec<(f32, f32)>, y: Vec<(f32, f32)> }

pub struct Viewer {
    all: Vec<Slide>, at: usize, by: String, follow: Option<Follow>,
    focus: FocusHandle, back: Option<FocusHandle>,
    /// From its thumbnail to the middle of the window, and whether it is on its way back.
    out: Moving, leaving: bool,
    /// Where the row of pictures is, counted in pictures: at rest, `at`.
    pos: Moving,
    /// How far down it has been pulled.
    pull: Moving,
    sight: Sight, shown: [Moving; 3],
    stage: Stage, image: (f32, f32), now: Rect,
    /// Where each thumbnail was last seen, and for how many drawings it has not been.
    seen: Vec<(Option<Seen>, u8)>,
    drag: Option<Drag>, swipe: Option<Swipe>,
    /// Once a swipe is decided, what is left of its glide says nothing.
    spent: Option<Instant>,
    film: Option<film::Film>,
    /// The lit capsule of the names (where it starts and how wide) and where their row starts.
    lit: Option<[Moving; 3]>,
    /// Stopped half way, for the pictures of a script.
    held: bool,
}
impl Viewer {
    pub fn new(slides: Slides, window: &mut Window, cx: &mut Context<Self>) -> Viewer {
        let Slides { all, at, by, follow } = slides;
        let at = at.min(all.len().saturating_sub(1));
        let (focus, back) = (cx.focus_handle(), window.focused(cx));
        focus.focus(window, cx);
        let mut out = Moving::new(0.0);
        out.ease(1.0, if cx.reduce_motion() { 0.14 } else { 0.28 }, landing);
        let kept = spots::kept(cx);
        let seen = all.iter().map(|s| (kept.borrow().spots.get(&s.spot).copied(), 0)).collect();
        let id = cx.entity_id();
        cx.on_release(move |v, cx| {
            let kept = spots::kept(cx);
            if kept.borrow().out.as_ref().is_some_and(|o| o.0 == id) { kept.borrow_mut().out = None; }
            v.stop_film(cx);
            // Whole they weigh a lot: once it closes the small ones are enough.
            for slide in &v.all { ImageSource::from(slide.path.clone()).remove_asset(cx); }
        }).detach();
        let mut viewer = Viewer { all, at, by, follow, focus, back, out, leaving: false, pos: Moving::new(at as f32), pull: Moving::new(0.0), sight: Sight::WHOLE, shown: whole(), stage: Stage::default(), image: (0.0, 0.0), now: Rect::default(), seen, drag: None, swipe: None, spent: None, film: None, lit: None, held: false };
        viewer.tell(cx);
        viewer.roll(cx);
        viewer
    }
    /// It is on its way back to this same thumbnail, which has been pressed again.
    pub fn leaving_from(&self, spot: &str) -> bool { self.leaving && self.all[self.at].spot.as_ref() == spot }
    pub fn come_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leaving = false;
        self.back = window.focused(cx);
        self.focus.focus(window, cx);
        self.out.ease(1.0, if cx.reduce_motion() { 0.14 } else { 0.28 }, landing);
        self.roll(cx);
        cx.notify();
    }
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.leaving { return; }
        self.leaving = true;
        (self.drag, self.swipe) = (None, None);
        if let Some(back) = self.back.take() { window.focus(&back, cx); }
        self.hush(cx);
        self.out.ease(0.0, if cx.reduce_motion() { 0.14 } else { 0.22 }, homing);
        self.look(Sight::WHOLE, true, cx);
        self.settle(self.at, cx);
        cx.notify();
    }
    /// Its thumbnail empties and what gave the group turns to it.
    fn tell(&mut self, cx: &mut Context<Self>) {
        let (at, id) = (self.at, cx.entity_id());
        spots::kept(cx).borrow_mut().out = Some((id, self.all[at].spot.clone()));
        if let Some(follow) = self.follow.clone() { cx.defer(move |cx| follow(at, cx)); }
    }
    /// The row goes to that place.
    fn settle(&mut self, to: usize, cx: &mut Context<Self>) {
        if cx.reduce_motion() { self.pos.jump(to as f32) } else { self.pos.to(to as f32, smooth(TURN)) }
    }
    fn go(&mut self, to: usize, cx: &mut Context<Self>) {
        if self.leaving { return; }
        if to != self.at {
            self.stop_film(cx);
            self.at = to;
            // Only the ones at its sides are kept whole.
            for (n, slide) in self.all.iter().enumerate() { if n.abs_diff(to) > 2 { ImageSource::from(slide.path.clone()).remove_asset(cx); } }
            (self.sight, self.shown) = (Sight::WHOLE, whole());
            self.tell(cx);
            self.roll(cx);
        }
        self.settle(to, cx);
        cx.notify();
    }
    fn step(&mut self, by: i64, cx: &mut Context<Self>) {
        match neighbour(self.at, by, self.all.len()) {
            Some(to) => self.go(to, cx),
            // At an end it gives a little and comes back.
            None if self.all.len() > 1 && !cx.reduce_motion() => { self.pos.push(by.signum() as f32 * 2.2); cx.notify(); }
            None => {}
        }
    }
    /// `gently` for what is asked in one go; what follows the hand goes with it.
    fn look(&mut self, to: Sight, gently: bool, cx: &mut Context<Self>) {
        let to = to.kept(self.stage, self.image);
        self.sight = to;
        for (m, goal) in self.shown.iter_mut().zip([to.scale, to.x, to.y]) { if gently && !cx.reduce_motion() { m.to(goal, smooth(0.2)) } else { m.jump(goal) } }
        cx.notify();
    }
    fn closer(&mut self, by: f32, at: Option<Point<Pixels>>, gently: bool, cx: &mut Context<Self>) {
        let at = at.map_or(self.stage.mid, |p| (p.x.into(), p.y.into()));
        self.look(self.sight.to(self.sight.scale * by, at, self.stage, self.image), gently, cx);
    }
    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let video = self.film.is_some();
        match e.keystroke.key.as_str() {
            "escape" => self.close(window, cx),
            "space" => if video { self.toggle(cx) } else { self.close(window, cx) },
            "m" if video => self.mute(cx),
            "left" | "up" => self.step(-1, cx),
            "right" | "down" => self.step(1, cx),
            "+" | "=" => self.closer(STEP, None, true, cx),
            "-" => self.closer(1.0 / STEP, None, true, cx),
            "0" => self.look(Sight::WHOLE, true, cx),
            _ => return,
        }
        // Escape would put the chat away as well.
        cx.stop_propagation();
    }

    // MARK: The hand

    fn hand(&self) -> Hand { Hand { across: None, base: self.pos.value(), began: Instant::now(), x: vec![(0.0, 0.0)], y: vec![(0.0, 0.0)] } }
    /// The pictures go with the hand: sideways to the neighbours, down to be let go of.
    fn carried(&mut self, hand: &mut Hand, dx: f32, dy: f32, cx: &mut Context<Self>) {
        let at = hand.began.elapsed().as_secs_f32();
        for (kept, v) in [(&mut hand.x, dx), (&mut hand.y, dy)] { kept.push((at, v)); if kept.len() > 24 { kept.remove(0); } }
        if hand.across.is_none() && dx.hypot(dy) > 6.0 { hand.across = Some(dx.abs() >= dy.abs()); }
        match hand.across {
            Some(true) if self.all.len() > 1 => self.pos.jump(math::rubber(hand.base - dx / self.stage.room.0.max(1.0), self.all.len())),
            Some(false) => self.pull.jump(if dy > 0.0 { dy } else { dy * 0.2 }),
            _ => {}
        }
        cx.notify();
    }
    /// The hand lets go: by how far and how fast, on to another, away, or back.
    fn dropped(&mut self, hand: Hand, window: &mut Window, cx: &mut Context<Self>) {
        let now = hand.began.elapsed().as_secs_f32();
        // A hand that stopped before letting go has no speed left.
        let speed = |kept: &[(f32, f32)]| if kept.last().is_some_and(|l| now - l.0 > 0.1) { 0.0 } else { math::speed(kept) };
        let last = |kept: &[(f32, f32)]| kept.last().map_or(0.0, |s| s.1);
        match hand.across {
            Some(true) => {
                let (dx, fast, wide) = (last(&hand.x), speed(&hand.x), self.stage.room.0.max(1.0));
                let to = neighbour(self.at, math::swiped(dx, fast, wide), self.all.len()).unwrap_or(self.at);
                let from = self.pos.value();
                self.go(to, cx);
                // It keeps the hand's speed, never so much that it goes past.
                let (far, fast) = (to as f32 - from, -fast / wide);
                if !cx.reduce_motion() && far * fast > 0.0 { self.pos.push(fast.signum() * fast.abs().min(far.abs() * 0.8 * std::f32::consts::TAU / TURN)); }
            }
            Some(false) => {
                if math::pulled_away(last(&hand.y), speed(&hand.y)) { return self.close(window, cx); }
                if cx.reduce_motion() { self.pull.jump(0.0) } else { self.pull.to(0.0, smooth(0.24)) }
            }
            None => {}
        }
        cx.notify();
    }
    fn down(&mut self, e: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let at = (f32::from(e.position.x), f32::from(e.position.y));
        if e.click_count == 2 && self.film.is_none() {
            self.drag = None;
            let to = if self.sight.scale > 1.0 { Sight::WHOLE } else { self.sight.to(CLOSER, at, self.stage, self.image) };
            return self.look(to, true, cx);
        }
        self.drag = Some(Drag { from: at, sight: self.sight, moved: false, hand: self.hand() });
    }
    fn moved(&mut self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if self.scrubbing() { return if e.pressed_button == Some(MouseButton::Left) { self.scrub(e.position, cx) } else { self.scrubbed(cx) }; }
        let Some(mut drag) = self.drag.take() else { return };
        // Let go out of the window.
        if e.pressed_button != Some(MouseButton::Left) { return self.dropped(drag.hand, window, cx); }
        let (dx, dy) = (f32::from(e.position.x) - drag.from.0, f32::from(e.position.y) - drag.from.1);
        drag.moved |= dx.hypot(dy) > 5.0;
        if drag.moved {
            if drag.sight.scale > 1.0 { self.look(Sight { x: drag.sight.x + dx, y: drag.sight.y + dy, ..drag.sight }, false, cx); }
            else { self.carried(&mut drag.hand, dx, dy, cx); }
        }
        self.drag = Some(drag);
    }
    fn up(&mut self, e: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if self.scrubbing() { return self.scrubbed(cx); }
        let Some(drag) = self.drag.take() else { return };
        if drag.moved { if drag.sight.scale <= 1.0 { self.dropped(drag.hand, window, cx); } return cx.notify(); }
        // A click outside of it is to leave; on a video, to stop it or go on.
        if !self.now.holds((e.position.x.into(), e.position.y.into())) { self.close(window, cx) } else if self.film.is_some() { self.toggle(cx) }
        cx.notify();
    }
    fn wheel(&mut self, e: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        // A wheel brings it closer; two fingers move it, unless ⌘ or Ctrl is down.
        let d = match e.delta {
            ScrollDelta::Lines(l) => return self.closer((l.y * 0.18).exp(), Some(e.position), true, cx),
            ScrollDelta::Pixels(d) if e.modifiers.control || e.modifiers.platform => return self.closer((f32::from(d.y) * 0.01).exp(), Some(e.position), false, cx),
            ScrollDelta::Pixels(d) => (f32::from(d.x), f32::from(d.y)),
        };
        if self.swipe.is_none() && self.sight.scale > 1.0 { let s = self.sight; return self.look(Sight { x: s.x + d.0, y: s.y + d.1, ..s }, false, cx); }
        let now = Instant::now();
        if e.touch_phase == TouchPhase::Started { (self.spent, self.swipe) = (None, None); }
        if let Some(last) = self.spent { if now - last < Duration::from_millis(180) { self.spent = Some(now); return; } self.spent = None; }
        // A lift with nothing before it says nothing.
        if self.swipe.is_none() && e.touch_phase == TouchPhase::Ended { return; }
        let mut swipe = self.swipe.take().unwrap_or_else(|| Swipe { hand: self.hand(), far: (0.0, 0.0), phased: e.touch_phase == TouchPhase::Started, last: now });
        swipe.far = (swipe.far.0 + d.0, swipe.far.1 + d.1);
        swipe.last = now;
        self.carried(&mut swipe.hand, swipe.far.0, swipe.far.1, cx);
        if e.touch_phase == TouchPhase::Ended {
            self.spent = Some(now);
            return self.dropped(swipe.hand, window, cx);
        }
        // Where the system does not say that the fingers lifted, a short silence does.
        let wait = Duration::from_millis(if swipe.phased { 1500 } else { 130 });
        self.swipe = Some(swipe);
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update_in(cx, |v, window, cx| {
                let Some(swipe) = v.swipe.take_if(|s| s.last == now) else { return };
                v.spent = Some(Instant::now());
                v.dropped(swipe.hand, window, cx);
            });
        }).detach();
    }

    // MARK: Where things are

    /// A thumbnail that was not drawn this time nor the last is out of sight.
    fn look_around(&mut self, cx: &mut App) {
        let kept = spots::kept(cx);
        let mut kept = kept.borrow_mut();
        for (slide, seen) in self.all.iter().zip(&mut self.seen) {
            match kept.spots.remove(&slide.spot) {
                Some(now) => *seen = (Some(now), 0),
                None => { seen.1 = seen.1.saturating_add(1); if seen.1 > 1 { seen.0 = None; } }
            }
        }
    }
    /// What is drawn of a slide, and its own size.
    fn picture(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) -> (Option<ImageSource>, (f32, f32)) {
        let Slide { path, ratio, .. } = self.all[i].clone();
        if files::kind(&path) == Media::Video {
            let still = super::thumbs::still(&path, cx);
            let film = self.film.as_ref().filter(|f| f.path == path);
            let ratio = film.and_then(|f| f.ratio).or(still.as_ref().map(|s| s.1)).unwrap_or(ratio).clamp(0.2, 5.0);
            let playing = film.and_then(|f| f.shown.clone()).map(ImageSource::Render);
            return (playing.or_else(|| still.map(|s| s.0.into())), if ratio >= 1.0 { (1600.0, 1600.0 / ratio) } else { (1600.0 * ratio, 1600.0) });
        }
        match window.use_asset::<ImgResourceLoader>(&path.clone().into(), cx) {
            Some(Ok(image)) => { let s = image.size(0); (Some(path.into()), (s.width.0 as f32, s.height.0 as f32)) }
            // What the window cannot decode shows the first look the system makes of it.
            Some(Err(_)) => (super::thumbs::still(&path, cx).map(|s| s.0.into()), (2000.0 * ratio, 2000.0)),
            // While the whole of it is read there is the small one it grew from.
            None => (Some(crate::shown::ready(&path, cx).map_or_else(|| path.into(), ImageSource::Render)), (2000.0 * ratio, 2000.0)),
        }
    }
}
fn whole() -> [Moving; 3] { [Moving::new(1.0), Moving::new(0.0), Moving::new(0.0)] }
fn rect(b: Bounds<Pixels>) -> Rect { Rect { x: b.origin.x.into(), y: b.origin.y.into(), w: b.size.width.into(), h: b.size.height.into() } }
/// A box of the window, placed.
fn boxed(r: Rect) -> Div { div().absolute().left(px(r.x)).top(px(r.y)).w(px(r.w)).h(px(r.h)) }
/// What is over the pictures takes the mouse for itself.
fn own(d: Div) -> Div { d.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation()) }

impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let still = cx.reduce_motion();
        let out = self.out.value().clamp(0.0, 1.0);
        if self.leaving && !self.out.moving() && !self.held { let id = cx.entity_id(); cx.defer(move |cx| super::close_viewer(id, cx)); }
        let view = window.viewport_size();
        let room = (f32::from(view.width), f32::from(view.height));
        self.stage = Stage::of(room);
        let narrow = tight(room.0);
        let (pos, pull) = (self.pos.value(), self.pull.value());
        let [scale, x, y] = self.shown.map(|m| m.value());
        if self.out.moving() || self.pos.moving() || self.pull.moving() || self.shown.iter().any(|m| m.moving()) { window.request_animation_frame(); }
        let (rim, corner) = super::silhouette(cx);
        // Brought closer it is cut a little inside the card, so that its square corners stay within the round ones.
        let cut = if corner > 0.0 { rim + 6.0 } else { 0.0 };
        let all = Rect { x: cut, y: cut, w: room.0 - cut * 2.0, h: room.1 - cut * 2.0 };
        // Pulled down, the chat comes back a little.
        let dim = out * (1.0 - (pull.max(0.0) / room.1.max(1.0)).min(0.6));
        // The buttons and names come in behind the picture and leave ahead of it, and get out of the way of one pulled down.
        let chrome = ((out - 0.35) / 0.65).max(0.0) * (1.0 - pull.max(0.0) / 90.0).max(0.0);

        let mut pictures = vec![];
        for i in 0..self.all.len() {
            let offset = i as f32 - pos;
            let current = i == self.at;
            if offset.abs() >= 1.05 || !current && self.leaving {
                // The neighbours are read ahead, so that they are there when asked for.
                if i.abs_diff(self.at) == 1 && !self.leaving { let _ = self.picture(i, window, cx); }
                continue;
            }
            let (source, natural) = self.picture(i, window, cx);
            let image = self.stage.fitted(natural);
            let mid = (self.stage.mid.0 + offset * room.0, self.stage.mid.1);
            let mut open = Rect::around(mid, image);
            let (mut round, mut clip, mut alpha) = (ROUND, all, out);
            if current {
                self.image = image;
                open = Rect::around((mid.0 + x, mid.1 + y + pull), (image.0 * scale, image.1 * scale)).scaled(1.0 - (pull.max(0.0) / room.1.max(1.0)).min(0.5) * 0.4);
                self.now = open;
                let home = self.seen[i].0.and_then(|s| {
                    let bounds = if s.contain { rect(s.bounds).contained(natural.0 / natural.1.max(1.0)) } else { rect(s.bounds) };
                    math::home(bounds, rect(s.mask)).map(|r| (r, s.round, rect(s.mask)))
                });
                match home {
                    _ if out >= 1.0 => alpha = 1.0,
                    Some((from, was, mask)) if !still => { (open, round, clip, alpha) = (from.mix(open, out), was + (ROUND - was) * out, mask.mix(all, out), 1.0); }
                    // Without a place to come from it only comes forward a little.
                    _ if !still => open = open.scaled(0.94 + 0.06 * out),
                    _ => {}
                }
            }
            let face = boxed(Rect { x: open.x - clip.x, y: open.y - clip.y, ..open }).opacity(alpha).rounded(px(round))
                .shadow(vec![BoxShadow { color: black().opacity(0.28 * out), offset: point(px(0.0), px(18.0)), blur_radius: px(44.0), spread_radius: px(-10.0), inset: false }])
                .map(|d| match source {
                    Some(source) => d.child(img(source).size_full().aspect_ratio(open.w / open.h.max(1.0)).object_fit(ObjectFit::Cover).rounded(px(round)).id(("zoomed", i))),
                    None => d.bg(black()).flex().items_center().justify_center().child(crate::look::glyph("film", 26.0, white().opacity(0.5))),
                });
            pictures.push(boxed(clip).overflow_hidden().child(face));
        }

        let me = cx.entity();
        let near = self.sight.scale > 1.0;
        let hand = if self.drag.as_ref().is_some_and(|d| d.moved) { CursorStyle::ClosedHand } else if near { CursorStyle::OpenHand } else { CursorStyle::Arrow };
        let name = self.all[self.at].path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let label = if self.film.is_some() { tf!("Vídeo: {}", name) } else { tf!("Imagen: {name}", name = name) };
        // In the small chat only its silhouette is darkened: nothing may show a rectangle around it.
        let soft = (SOFT * dim * 2.0).round() / 2.0;
        let veil = div().absolute().inset(px(rim)).child(crate::frost::veil(soft, black().opacity(DARK * dim), corner));
        let watch = { let me = me.clone(); canvas(|_, _, _| (), move |_, _, _, cx| me.update(cx, |v, cx| v.look_around(cx))).absolute().size_0() };
        let controls = self.controls(chrome, pos, cx);
        let chrome = (chrome > 0.0).then(|| (self.above(chrome, rim, narrow, cx), self.sides(chrome, rim, narrow, cx), self.below(chrome, rim, narrow, window, cx)));
        div().id("viewer").absolute().inset_0().overflow_hidden().aria_label(label)
            // On its way back it lets the chat be used already.
            .when(!self.leaving, |d| d.track_focus(&self.focus).occlude().cursor(hand)
                .on_key_down(cx.listener(Viewer::key))
                .on_mouse_down(MouseButton::Left, cx.listener(Viewer::down))
                .on_mouse_move(cx.listener(Viewer::moved))
                .on_mouse_up(MouseButton::Left, cx.listener(Viewer::up))
                .on_scroll(cx.listener(Viewer::wheel))
                .on_pinch(cx.listener(|v, e: &PinchEvent, _, cx| { v.closer(1.0 + e.delta, Some(e.position), false, cx); cx.stop_propagation(); })))
            .child(watch)
            .child(veil)
            .children(pictures)
            .children(controls)
            .map(|d| match chrome { Some((above, sides, below)) => d.child(above).children(sides).child(below), None => d })
    }
}

impl Viewer {
    /// Whose they are and how many, and the buttons.
    fn above(&self, seen: f32, rim: f32, narrow: bool, cx: &mut Context<Self>) -> Div {
        let count = self.all.len();
        let videos = self.all.iter().filter(|s| files::kind(&s.path) == Media::Video).count();
        let mut said = match (count - videos, videos) {
            (1, 0) => t!("1 imagen").to_owned(), (n, 0) => tf!("{} imágenes", n),
            (0, 1) => t!("1 vídeo").to_owned(), (0, n) => tf!("{} vídeos", n),
            _ => tf!("{} archivos", count),
        };
        if count > 1 { said = format!("{said} · {}", tf!("{} de {}", self.at + 1, count)); }
        if self.sight.scale > 1.0 { said = format!("{said} · {:.0} %", self.sight.scale * 100.0); }
        let (a, b) = (self.all[self.at].path.clone(), self.all[self.at].path.clone());
        let me = cx.entity();
        // The corner is free: the window's buttons are covered, or are across at the left on Windows.
        let top = rim + 18.0;
        let edge = rim + if narrow { 16.0 } else { 18.0 };
        div().absolute().top(px(top)).right(px(edge)).max_w(px((self.stage.room.0 - edge * 2.0).max(120.0))).opacity(seen)
            .child(own(div()).flex().items_center().gap(px(6.0))
                // Brought closer the picture goes under these lines, which then need a ground of their own.
                .child(div().min_w_0().pr(px(6.0)).flex().flex_col().items_end().when(self.sight.scale > 1.0, |d| d.pl(px(10.0)).py(px(2.0)).rounded(px(10.0)).bg(black().opacity(0.55)))
                    .child(div().max_w_full().truncate().text_size(px(12.0)).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).text_color(white().opacity(0.94)).child(self.by.clone()))
                    .child(div().max_w_full().truncate().text_size(px(11.0)).line_height(px(15.0)).text_color(white().opacity(0.66)).child(said)))
                .child(glass("zoom-open", "external-link", t!("Abrir"), 26.0, move |_, cx| open(&a, cx)))
                .child(glass("zoom-folder", "folder-open", folder_tip(), 26.0, move |_, cx| cx.reveal_path(&b)))
                .child(glass("zoom-close", "x", t!("Cerrar"), 26.0, move |window, cx| me.update(cx, |v, cx| v.close(window, cx)))))
    }
    /// The arrows. The one that leads nowhere is not drawn.
    fn sides(&self, seen: f32, rim: f32, narrow: bool, cx: &mut Context<Self>) -> Vec<Div> {
        let me = cx.entity();
        let inset = rim + if narrow { 8.0 } else { 16.0 };
        [(-1, "zoom-back", "chevron-left", t!("Anterior")), (1, "zoom-on", "chevron-right", t!("Siguiente"))].into_iter()
            .filter(|w| neighbour(self.at, w.0, self.all.len()).is_some())
            .map(|(by, id, icon, tip)| {
                let me = me.clone();
                div().absolute().top(px(self.stage.mid.1 - 16.0)).opacity(seen).map(|d| if by < 0 { d.left(px(inset)) } else { d.right(px(inset)) })
                    .child(own(div()).child(glass(id, icon, tip, 32.0, move |_, cx| me.update(cx, |v, cx| v.step(by, cx)))))
            }).collect()
    }
    /// The names, with the current one lit, and how to move.
    fn below(&mut self, seen: f32, rim: f32, narrow: bool, window: &mut Window, cx: &mut Context<Self>) -> Div {
        // Brought closer the picture reaches down there: they get out of its way.
        let seen = seen * crate::feel::follow("viewer-names", if self.sight.scale > 1.0 { 0.0 } else { 1.0 }, smooth(0.2), window, cx);
        let mut font = window.text_style().font();
        font.weight = FontWeight::MEDIUM;
        let names: Vec<String> = self.all.iter().map(|s| math::tab_name(&s.path, narrow)).collect();
        let widths: Vec<f32> = names.iter().map(|name| {
            let run = TextRun { len: name.len(), font: font.clone(), color: white(), background_color: None, underline: None, strikethrough: None };
            f32::from(window.text_system().shape_line(name.clone().into(), px(11.0), &[run], None).width).ceil() + 24.0
        }).collect();
        let side = rim + if narrow { 14.0 } else { 56.0 };
        let wide = (self.stage.room.0 - side * 2.0).max(40.0);
        let (starts, shift) = math::row(&widths, self.at, wide, 6.0);
        let goals = [starts[self.at], widths[self.at], shift];
        let still = cx.reduce_motion();
        let lit = self.lit.get_or_insert_with(|| goals.map(Moving::new));
        for (m, goal) in lit.iter_mut().zip(goals) { if still { m.jump(goal) } else { m.to(goal, smooth(TURN)) } }
        if lit.iter().any(Moving::moving) { window.request_animation_frame(); }
        let [x, w, shift] = lit.map(|m| m.value());
        let me = cx.entity();
        let tabs = self.all.iter().zip(names).enumerate().filter(|(i, _)| { let at = starts[*i] + shift; at + widths[*i] > 0.0 && at < wide }).map(|(i, (_, name))| {
            let me = me.clone();
            let on = i == self.at;
            // One that does not fit whole goes pale instead of being sliced through its letters.
            let whole = (((starts[i] + shift + widths[i]).min(wide) - (starts[i] + shift).max(0.0)) / widths[i]).clamp(0.0, 1.0);
            div().id(("zoom-tab", i)).opacity(whole * whole).absolute().left(px(starts[i] + shift)).top_0().w(px(widths[i])).h(px(22.0)).flex().items_center().justify_center().rounded_full().bg(white().opacity(0.07)).cursor_pointer()
                .text_size(px(11.0)).font_weight(FontWeight::MEDIUM).whitespace_nowrap().text_color(white().opacity(if on { 0.96 } else { 0.62 })).aria_label(SharedString::from(name.clone())).child(name)
                .on_click(move |_, _, cx| me.update(cx, |v, cx| v.go(i, cx)))
        }).collect::<Vec<_>>();
        let hint = match (self.film.is_some(), self.all.len() > 1) {
            (true, true) => t!("Espacio para pausar · ← → para moverte · Esc para cerrar"), (true, false) => t!("Espacio para pausar · Esc para cerrar"),
            (false, true) => t!("← → para moverte · Esc para cerrar"), (false, false) => t!("Esc para cerrar"),
        };
        let row = div().relative().w(px(wide)).h(px(22.0)).overflow_hidden()
            .child(div().absolute().left(px(x + shift)).top_0().w(px(w)).h(px(22.0)).rounded_full().bg(white().opacity(0.17)).border_1().border_color(white().opacity(0.1)))
            .children(tabs);
        div().absolute().left(px(side)).right(px(side)).bottom(px(rim + 12.0)).flex().flex_col().items_center().gap(px(9.0)).opacity(seen)
            .child(own(div()).child(row))
            .child(div().max_w_full().truncate().text_size(px(10.5)).line_height(px(14.0)).text_color(white().opacity(0.48)).child(hint))
    }
}

/// What a script asks of it: a moment stopped half way, to be looked at.
#[cfg(feature = "puppet")]
impl Viewer {
    pub fn hold(&mut self, what: &str, value: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.held = true;
        match what {
            "open" => self.out.jump(value),
            "close" => { if !self.leaving { self.close(window, cx); } self.out.jump(value) }
            "pos" => { let at = (value.round().max(0.0) as usize).min(self.all.len() - 1); self.go(at, cx); self.pos.jump(value) }
            "pull" => self.pull.jump(value),
            _ => { self.held = false; let at = self.at; self.pos.jump(at as f32); self.out.jump(if self.leaving { 0.0 } else { 1.0 }); }
        }
        cx.notify();
    }
}
