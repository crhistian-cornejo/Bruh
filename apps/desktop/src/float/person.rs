//! Him on the desktop: his window, the hand on him (look, caress, click, drag), the hearts that rise and the mark that shows
//! where he would land. Avatar.swift, Creature.swift, Burst.swift and AppDelegate+Placement.swift.
use super::{hub::*, native, place::*};
use crate::{face::Face, feel::{ease_out, ease_in_out}};
use bruh_figure::{CANVAS, Mood};
use gpui::{prelude::*, *};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// A press on him that may still be a click.
pub struct Drag { grip: (f32, f32), from: (f32, f32), pub moved: bool, to: Rect }
/// A heart on its way up.
pub struct Spark { born: Instant, symbol: &'static str, drift: f32, delay: f32, size: f32 }
impl Spark {
    fn seconds(still: bool) -> f32 { if still { 1.6 } else { 1.9 } }
}
pub struct Mark { pub shown: Option<Shown<MarkView>>, at: Rect, from: Rect, to: Rect, since: Instant }

/// Good enough for where a heart goes.
pub fn chance(i: u64) -> f32 {
    let mut x = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0) ^ i.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

impl Hub {
    /// The words of the song go on his chest.
    pub fn sing(&self, line: Option<(std::sync::Arc<bruh_figure::Sheet>, bruh_figure::Sung)>, cx: &App) { if let Some(p) = &self.person { p.view.read(cx).face.read(cx).sing(line); } }
    pub fn morph(&self) -> f32 { if (self.staged || self.gulp.is_some() || !self.c.bust || self.seat.is_some_and(|s| s.inside > 0.0)) && !self.greeting() { 1.0 } else { 0.0 } }
    /// The middle of his head and how far around it is his.
    pub fn head(&self) -> ((f32, f32), f32) {
        if self.c.hidden {
            return (self.shelter(self.screen), if self.tabless() { 20.0 } else { 46.0 } * self.screen.unit);
        }
        if self.seat.is_some() { return self.seated_head(self.morph()); }
        // On his way from the edge of the chat he is still smaller than his size.
        let size = if self.glide.is_some() && self.at.w > 0.0 { self.at.w / self.screen.unit / BASE.0 } else { self.c.spot.size };
        (Placement { size, ..self.c.spot }.head(self.at, self.morph(), self.screen.unit), 66.0 * size * self.screen.unit)
    }
    /// His window at his place, going there with the little jump of Swift or at once.
    pub fn place_person(&mut self, animated: bool) {
        if self.seat.is_some() { return; }
        let frame = self.c.spot.frame(self.screen);
        if animated && !self.still { (self.glide, self.glide_time) = (Some((self.at, frame, Instant::now())), LANDING); return; }
        (self.at, self.glide) = (frame, None);
        self.put_person();
    }
    /// Another window took him along without him knowing: he goes back to where he believes he is.
    pub(super) fn stray(&mut self) {
        let Some(p) = &self.person else { return };
        if self.seat.is_some() || self.drag.is_some() || self.glide.is_some() || self.flight.is_some() || self.ground.moving() { return; }
        let (is, at) = (native::now(p.native), self.at);
        // Windows keeps whole pixels.
        if (is.x - at.x).abs() > 2.0 || (is.y - at.y).abs() > 2.0 { self.put_person(); }
    }
    /// He stands on the desktop, `veil` of him still characters.
    pub fn stand(&mut self, veil: f32, cx: &mut Context<Self>) {
        self.screen = self.screen_of(if self.at.w > 0.0 { self.at.mid() } else { native::pointer() });
        (self.at, self.glide) = (self.seat.map_or_else(|| self.c.spot.frame(self.screen), |s| s.frame), None);
        self.put_person();
        if let Some(p) = &self.person {
            if self.seat.is_none() { self.ops.push(Op::Front(p.native)); }
            p.view.read(cx).face.read(cx).pose(|pose| *pose = self.pose(veil));
            return;
        }
        let (size, head, pose) = (self.c.spot.size, !self.c.bust, self.pose(veil));
        self.open(PERSON, self.at, (BASE.0 * size, BASE.1 * size), 1, move |hub, window, cx| {
            cx.new(|cx| {
                let face = cx.new(|cx| Face::new((BASE.0 * size).round(), head, window, cx));
                face.read(cx).pose(|p| *p = pose);
                face.read(cx).direct(window);
                let watch = [cx.observe(&face, |_, _, cx| cx.notify()), cx.observe(&hub, |_, _, cx| cx.notify())];
                Person { hub, face, _watch: watch }
            })
        }, |h, shown, _| { h.person = Some(shown); h.put_person(); let ops = std::mem::take(&mut h.ops); run_later(ops); }, cx);
    }
    pub fn leave(&mut self, cx: &mut Context<Self>) { self.rounds[PERSON] += 1; if let Some(p) = self.person.take() { shut(p.window, cx) } self.drag = None; }
    /// The size changed: a window of another size.
    pub fn restand(&mut self, cx: &mut Context<Self>) { if self.c.hidden || !self.c.on || self.seat.is_some() { return; } self.leave(cx); self.stand(0.0, cx); self.react(Mood::Warm); }
    pub fn pet(&mut self, cx: &mut Context<Self>) {
        self.petted = Instant::now();
        self.react(Mood::Delighted);
        if let Some(p) = &self.person { p.view.read(cx).face.read(cx).pet(); }
        self.fire("💗", 4, cx);
    }
    fn fire(&mut self, symbol: &'static str, count: u64, cx: &mut Context<Self>) {
        let now = Instant::now();
        self.sparks.extend((0..count).map(|i| Spark { born: now, symbol, drift: chance(i * 3) * 92.0 - 46.0, delay: i as f32 * 0.11, size: 15.0 + chance(i * 3 + 1) * 10.0 }));
        let over = self.sparks.len().saturating_sub(14);
        self.sparks.drain(..over);
        cx.notify();
    }

    /// The button went down on him.
    pub fn press(&mut self) {
        let p = native::pointer();
        self.drag = Some(Drag { grip: (p.0 - self.at.x, p.1 - self.at.y), from: p, moved: false, to: self.at });
        self.glide = None;
    }
    /// And up: a click opens the chat, a drag leaves him where it was.
    pub fn release(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else { return };
        self.hide_mark(cx);
        if drag.moved && self.seat.is_some() {
            // The owner of the seat decides where he rests.
            let spot = super::Spot { frame: drag.to, ..self.spot() };
            cx.emit(super::Touch::Drop(spot));
        } else if drag.moved {
            self.screen = self.screen_of(self.at.mid());
            self.c.spot = self.c.spot.dropped(self.at, self.screen);
            // Moved by the user during a conversation: that is his place now, not the one before.
            self.before = None;
            self.save();
            self.place_person(true);
            self.react(Mood::Warm);
            let frame = self.c.spot.frame(self.screen);
            let spot = super::Spot { frame, head: self.c.spot.head(frame, self.morph(), self.screen.unit), ..self.spot() };
            cx.emit(super::Touch::Drop(spot));
        } else {
            if let Some(p) = &self.person { p.view.read(cx).face.read(cx).poke(); }
            self.call(cx);
        }
        let ops = std::mem::take(&mut self.ops);
        run_later_in(ops, cx);
        cx.notify();
    }
    pub fn tick_person(&mut self, pointer: (f32, f32), held: bool, cx: &mut Context<Self>) -> bool {
        let now = Instant::now();
        let unit = self.screen.unit;
        if let Some(r) = self.gliding(now) { self.at = r; self.put_person(); }
        if self.drag.as_ref().is_some_and(|d| !d.moved) && !held { self.release(cx); }
        if let Some(d) = &mut self.drag {
            if !held { self.release(cx); }
            else {
                d.moved |= (pointer.0 - d.from.0).hypot(pointer.1 - d.from.1) >= 6.0 * unit;
                if d.moved {
                    let at = Rect { x: (pointer.0 - d.grip.0).round(), y: (pointer.1 - d.grip.1).round(), ..self.at };
                    if at != d.to {
                        d.to = at;
                        self.bubble_hush(cx);
                        // Seated, the owner of the seat moves him; else he goes with the hand.
                        if self.seat.is_some() {
                            let spot = super::Spot { frame: at, ..self.spot() };
                            cx.emit(super::Touch::Drag(spot));
                        } else {
                            self.at = at;
                            self.put_person();
                            let spot = self.spot();
                            cx.emit(super::Touch::Drag(spot));
                            let screen = self.screen_of(pointer);
                            let spot = self.c.spot.dropped(at, screen);
                            if spot.perch == Perch::Free { self.hide_mark(cx) } else { self.show_mark(spot.frame(screen), cx) }
                        }
                    }
                }
            }
        }
        self.tick_mark(now, cx);
        if !self.sparks.is_empty() {
            let still = self.still;
            let before = self.sparks.len();
            self.sparks.retain(|s| s.born.elapsed().as_secs_f32() < s.delay + Spark::seconds(still));
            if before != self.sparks.len() { cx.notify(); }
        }
        let morph = self.morph();
        let dragging = self.drag.is_some();
        let over = self.menu.is_none() && !self.under_edge(pointer) && covers(pointer, self.at, if self.seat.is_some() { Perch::Bottom } else { self.c.spot.perch }, morph);
        let (head, _) = self.head();
        // His picture is made again at the new size only once it stays.
        let wide = (self.at.w / unit).round();
        if wide != self.sized.0 { self.sized = (wide, now); }
        let settled = now - self.sized.1 > Duration::from_millis(150);
        let Some(person) = &mut self.person else { return !self.sparks.is_empty() };
        person.pass(!over && !dragging, &mut self.ops);
        let (face, native) = (person.view.read(cx).face.clone(), person.native);
        if settled { let scale = person.scale; face.update(cx, |f, _| f.fit(wide, scale)); }
        if over != self.hover { self.hover = over; }
        let mid = self.at.mid();
        let look = [((pointer.0 - mid.0) / unit / 440.0).tanh(), ((pointer.1 - mid.1) / unit / 400.0).tanh()];
        let turned = (look[0] - self.look[0]).abs() + (look[1] - self.look[1]).abs() > 0.004;
        self.look = look;
        if !dragging {
            let busy = self.petted.elapsed().as_secs_f32() < 1.16;
            if self.caress.stroke((pointer.0 / unit, pointer.1 / unit), (head.0 / unit, head.1 / unit), self.at.w / unit, busy) { self.pet(cx); }
        } else { self.caress.forget(); }
        // The paces of the Mac app (`Creature.pace`): 60 with the hand close, 30 while he thinks or the hand moves, 20 at rest,
        // and nothing at all while nobody can see him.
        if pointer != self.pointed { (self.pointed, self.moved) = (pointer, now); }
        let since = now - self.moved;
        let close = dragging || since < Duration::from_secs(1) && (pointer.0 - head.0).hypot(pointer.1 - head.1) < 190.0 * self.c.spot.size * unit;
        let active = since < Duration::from_millis(600) || self.mood() == Mood::Thinking;
        // Left alone for long he only breathes.
        let alone = !active && !dragging && native::idle() > 120.0;
        face.read(cx).rest(if alone { 100 } else if close { if crate::scenery::power::saving() { 33 } else { 16 } } else if active { 33 } else { 50 });
        face.read(cx).wake(!self.locked && native::on_screen(native));
        // While the trip runs it is the one that says how much of him is left.
        if self.flight.is_none() {
            let pose = self.pose(0.0);
            face.read(cx).pose(|p| *p = pose);
            if self.accent() { face.read(cx).poke(); }
        }
        // Quick while the pointer is close, so a click never goes past him.
        let near = self.at.grown(60.0 * unit, 60.0 * unit).has(pointer);
        dragging || self.glide.is_some() || near || turned || self.intensity > 0.0 && self.sung.elapsed().as_secs_f32() < 1.0 || self.flight.is_some()
    }

    fn show_mark(&mut self, spot: Rect, cx: &mut Context<Self>) {
        let pad = 12.0 * self.screen.unit;
        let goal = spot.grown(-pad, -pad);
        if let Some(mark) = &mut self.mark {
            if mark.to != goal { (mark.from, mark.to, mark.since) = (mark.at, goal, Instant::now()); }
            return;
        }
        self.mark = Some(Mark { shown: None, at: goal, from: goal, to: goal, since: Instant::now() });
        let unit = self.screen.unit;
        self.open(MARK, goal, (goal.w / unit, goal.h / unit), 0, |_, _, cx| cx.new(|_| MarkView), |h, mut shown, _| {
            let mut ops = vec![];
            shown.pass(true, &mut ops);
            if let Some(p) = &h.person { ops.push(Op::Front(p.native)); }
            if let Some(mark) = &mut h.mark { ops.push(Op::Place(shown.native, mark.at)); mark.shown = Some(shown); }
            run_later(ops);
        }, cx);
    }
    pub fn hide_mark(&mut self, cx: &mut Context<Self>) { self.rounds[MARK] += 1; if let Some(w) = self.mark.take().and_then(|m| m.shown) { shut(w.window, cx) } }
    fn tick_mark(&mut self, now: Instant, _: &mut Context<Self>) {
        let Some(mark) = &mut self.mark else { return };
        let t = if self.still { 1.0 } else { ((now - mark.since).as_secs_f32() / 0.16).min(1.0) };
        let at = mark.from.toward(mark.to, ease_in_out(t));
        if at == mark.at { return; }
        mark.at = at;
        if let Some(shown) = &mark.shown { self.ops.push(Op::Place(shown.native, at)); }
    }
}

/// System calls made once the current update is over.
pub fn run_later(ops: Vec<Op>) { LATER.with(|l| l.borrow_mut().extend(ops)); }
thread_local!(static LATER: std::cell::RefCell<Vec<Op>> = Default::default());
pub fn take_later() -> Vec<Op> { LATER.with(|l| std::mem::take(&mut *l.borrow_mut())) }
pub fn run_later_in(ops: Vec<Op>, cx: &mut App) { if !ops.is_empty() { cx.spawn(async move |_| run(ops)).detach(); } }

pub struct Person { hub: Entity<Hub>, pub face: Entity<Face>, _watch: [Subscription; 2] }
impl Render for Person {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (hub, h) = (self.hub.clone(), self.hub.read(cx));
        let still = h.still;
        // Whatever size his window has: on the edge of the chat it is smaller.
        let wide = f32::from(window.viewport_size().width);
        let (scale, tall) = (wide / BASE.0, BASE.1 * wide / BASE.0);
        let cut = super::seat::cut(wide * CANVAS.1 / CANVAS.0, window.viewport_size().height.into());
        let sparks: Vec<AnyElement> = h.sparks.iter().map(|s| {
            let t = ((s.born.elapsed().as_secs_f32() - s.delay) / Spark::seconds(still)).clamp(0.0, 1.0);
            let e = ease_out(t);
            let (grown, x, y) = if still { (1.0, s.drift, 0.0) } else { (0.3 + 0.7 * e, s.drift * (0.2 + 0.8 * e), -74.0 * e) };
            let (x, y) = (wide / 2.0 + scale * x, tall / 2.0 + scale * (-34.0 * scale + y) - cut);
            div().absolute().left(px(x - 40.0)).top(px(y - 30.0)).w(px(80.0)).h(px(60.0)).flex().items_center().justify_center().opacity(1.0 - e)
                .text_size(px(s.size * scale * grown)).line_height(relative(1.2)).child(s.symbol).into_any_element()
        }).collect();
        if !sparks.is_empty() { window.request_animation_frame(); }
        let picture = self.face.read(cx).picture();
        let up = hub.clone();
        let label = self.hub.read(cx).who(cx).0;
        div().id("person").size_full().relative().cursor_pointer().aria_label(label)
            .when_some(picture, |d, i| d.child(img(ImageSource::Render(i)).absolute().left_0().top(px(-cut)).w(px(wide)).h(px(wide * CANVAS.1 / CANVAS.0))))
            .children(sparks)
            // The release counts wherever the pointer ended.
            .child(canvas(|_, _, _| {}, move |_, _, window, _| window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| if phase.bubble() && e.button == MouseButton::Left { up.update(cx, |h, cx| h.release(cx)) })).absolute().size_full())
            .on_mouse_down(MouseButton::Left, { let hub = hub.clone(); move |_, _, cx| hub.update(cx, |h, _| h.press()) })
            .on_mouse_down(MouseButton::Right, move |_, _, cx| hub.update(cx, |h, cx| h.open_menu(false, cx)))
    }
}

/// The colours of the edge of the mark, from its top left to its bottom right.
pub fn mark_tone(t: f32) -> Hsla {
    let stops: [[f32; 3]; 3] = [[0.196, 0.678, 0.902], [1.0, 0.176, 0.333], [1.0, 0.584, 0.0]];
    let t = t.clamp(0.0, 1.0) * 2.0;
    let (a, t) = ((t as usize).min(1), t - (t as usize).min(1) as f32);
    let c: [f32; 3] = std::array::from_fn(|i| stops[a][i] + (stops[a + 1][i] - stops[a][i]) * t);
    Rgba { r: c[0], g: c[1], b: c[2], a: 1.0 }.into()
}
pub struct MarkView;
impl Render for MarkView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        canvas(|_, _, _| {}, |b, _, window, _| {
            let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
            let r = 34f32.min(w / 2.0).min(h / 2.0);
            window.paint_quad(fill(b, hsla(0.0, 0.0, 1.0, 0.13)).corner_radii(px(r)));
            // The edge, in short strokes so each has its place in the gradient.
            let (x0, y0, x1, y1) = (1.0, 1.0, w - 1.0, h - 1.0);
            let r = (r - 1.0).max(0.0);
            let mut pts: Vec<(f32, f32)> = vec![];
            for (cx, cy, from) in [(x1 - r, y0 + r, -90.0f32), (x1 - r, y1 - r, 0.0), (x0 + r, y1 - r, 90.0), (x0 + r, y0 + r, 180.0)] {
                for i in 0..=8 { let a = (from + i as f32 * 90.0 / 8.0).to_radians(); pts.push((cx + r * a.cos(), cy + r * a.sin())); }
            }
            pts.push(pts[0]);
            let mut fine: Vec<(f32, f32)> = vec![pts[0]];
            for pair in pts.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let n = ((b.0 - a.0).hypot(b.1 - a.1) / 12.0).ceil().max(1.0) as usize;
                fine.extend((1..=n).map(|i| { let t = i as f32 / n as f32; (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t) }));
            }
            for pair in fine.windows(2) {
                let (a, z) = (pair[0], pair[1]);
                let mut path = PathBuilder::stroke(px(2.0));
                path.move_to(b.origin + point(px(a.0), px(a.1)));
                path.line_to(b.origin + point(px(z.0), px(z.1)));
                if let Ok(path) = path.build() { window.paint_path(path, mark_tone((a.0 / w + a.1 / h) / 2.0)); }
            }
        }).size_full()
    }
}
