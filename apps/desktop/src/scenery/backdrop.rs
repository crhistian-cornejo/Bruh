//! What is behind the window, in layers, as Scenery.swift builds it: the far sheet and the near one move with the pointer (what is
//! near, more), over them what is alive, then the veil of the ground that keeps the text easy to read, and the light of a message.
//! A new background opens like light from where the pointer is. At rest nothing asks for frames.
use super::{Kept, place::{Backdrop as Chosen, Choice, PLACES, plain}, press::{self, Done, Job, Sight, Whole}};
use super::{photo::Photo, place};

/// Artwork, revision of the imported file, and appearance.
type PictureKey = (Photo, u64, bool);
use crate::feel::{self, Moving};
use futures::{StreamExt, channel::mpsc::{UnboundedSender, unbounded}};
use gpui::{prelude::*, *};
use std::{sync::Arc, time::{Duration, Instant}};

/// How far each sheet goes with the pointer, and how much bigger than the window it is so as not to show its edge.
const FAR: f32 = 4.0;
const NEAR: f32 = 11.0;
use press::SPARE;
/// Twenty four moments of what is alive in a second.
const FPS: f32 = 24.0;
/// The letters of the corners drift so slowly that half as many are enough.
const WEAVING: f32 = 12.0;
const OPENING: f32 = 0.42;
/// A print over its plain ground comes in softly, but at once.
const COMES: f32 = 0.18;
/// How far up from its foot a picture melts, in points: past the field and over the last lines, which are read there.
const FOOT: f32 = 460.0;

fn drift(t: f32) -> f32 { feel::curve(0.15, 0.75, 0.3, 1.0)(t) }
fn open_ease(t: f32) -> f32 { feel::curve(0.3, 0.1, 0.2, 1.0)(t) }

/// What is painted. A wash is two colours from top to bottom and how much of it there is, out of 255.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paint { Plain, Wash([u32; 2], u8), Place(Sight),
    /// The selected picture at this appearance.
    Picture(PictureKey) }
impl Paint {
    pub fn of(choice: Choice, dark: bool) -> Paint {
        if let Some(p) = choice.backdrop.place() { return Paint::Place(Sight { kind: p.kind(), dark }); }
        if let Chosen::Picture(photo) = choice.backdrop { return Paint::Picture((photo, choice.picture, dark)); }
        match choice.backdrop.wash(dark) {
            // Over the solid colour a palette is whole. Over the glass, strong enough to be that colour with the desktop only hinted through it.
            Some(colours) => {
                let part: f32 = if choice.solid { 1.0 } else if matches!(choice.backdrop, Chosen::Theme(_)) { 0.9 } else if dark { 0.8 } else { 0.74 };
                Paint::Wash(colours, (part * 255.0).round() as u8)
            }
            None if choice.solid => Paint::Wash(place::plain_wash(dark), 255),
            None => Paint::Plain,
        }
    }
    fn whole(self) -> Option<Whole> { match self { Paint::Place(s) => Some(Whole::Place(s)), Paint::Wash([a, b], alpha) => Some(Whole::Wash(a, b, alpha)), Paint::Plain | Paint::Picture(..) => None } }
}

struct Sheets { far: Arc<RenderImage>, near: Arc<RenderImage> }
/// What is out of focus around the words, cut for one shape of the window.
struct Haze { mist: Arc<press::Mist>, cut: Option<([i32; 4], Arc<RenderImage>)>, shown: Moving }
struct Layer { paint: Paint, sheets: Option<Sheets>, haze: Option<Haze>, height: u32, ticket: u64 }
impl Layer {
    fn new(paint: Paint) -> Layer { Layer { paint, sheets: None, haze: None, height: 0, ticket: 0 } }
    /// Another print of the same: it stays as much out of focus as it was.
    fn blurred(&mut self, mist: Arc<press::Mist>, window: &mut Window) {
        let before = self.haze.take();
        let shown = before.as_ref().map_or(Moving::new(0.0), |h| h.shown);
        if let Some((_, image)) = before.and_then(|h| h.cut) { let _ = window.drop_image(image); }
        self.haze = Some(Haze { mist, cut: None, shown });
    }
}

/// How the new one takes the place of the one before.
enum Turn {
    /// Like light, from a point of the window.
    Open { from: Point<f32>, start: Option<Instant>, image: Option<Arc<RenderImage>>, asked: Option<u64>, progress: f32 },
    Fade(Moving),
}

pub struct Backdrop {
    reply: UnboundedSender<Done>,
    now: Option<Layer>,
    old: Option<Layer>,
    turn: Option<Turn>,
    /// The first print comes in softly over its ground.
    soft: Moving,
    veil: Moving,
    /// The greeting leaves the scene in focus; pages of text push it farther away.
    pub reading: Moving,
    /// How much there is of the letters in the corners.
    woven: Moving,
    /// The moment of that weave, which goes on from where it stopped, and when it last went on.
    weave: (f32, Instant),
    /// There is a conversation over it.
    pub told: bool,
    aim: [Moving; 2],
    pointer: Option<Point<Pixels>>,
    aimed: (Instant, Point<f32>),
    life: Option<Arc<RenderImage>>,
    living: bool,
    time: f32,
    last: Instant,

    tickets: u64,
    /// Where it is in the window: the whole of it, or a small card.
    bounds: Bounds<Pixels>,
    scale: f32,
    pub trouble: Option<String>,
    /// Looking at it from a script: it lives although the window is behind others.
    pub forced: bool,
    /// How far an opening is held, to take a picture of it.
    pub held: Option<f32>,
    _reader: Task<()>,
}

impl Backdrop {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Backdrop {
        let (reply, mut told) = unbounded::<Done>();
        let me = cx.weak_entity();
        cx.global_mut::<Kept>().views.push(me);
        let reader = cx.spawn_in(window, async move |this, cx| {
            while let Some(done) = told.next().await {
                if this.update_in(cx, |b, window, cx| b.arrived(done, window, cx)).is_err() { return; }
            }
        });
        cx.observe_global_in::<Kept>(window, |_, _, cx| cx.notify()).detach();
        // A window that comes back to sight goes on living.
        cx.observe_window_visibility(window, |_, _, _, cx| cx.notify()).detach();
        Backdrop { reply, now: None, old: None, turn: None, soft: Moving::new(1.0), veil: Moving::new(0.0), reading: Moving::default(), woven: Moving::new(0.0), weave: (0.0, Instant::now()), told: false, aim: [Moving::new(0.0); 2], pointer: None, aimed: (Instant::now(), point(0.0, 0.0)),
            life: None, living: false, time: press::START, last: Instant::now(), 
            tickets: 0, bounds: Bounds::default(), scale: 2.0, trouble: None, forced: false, held: None, _reader: reader }
    }

    // MARK: Asking

    /// A message left, or an answer is ready.
    fn arrived(&mut self, done: Done, window: &mut Window, cx: &mut Context<Self>) {
        match done {
            Done::Stills { ticket, far, near, mist } => {
                if let Some(layer) = [&mut self.now, &mut self.old].into_iter().flatten().find(|l| l.ticket == ticket) {
                    layer.blurred(Arc::new(mist), window);
                    let first = layer.sheets.is_none();
                    if let Some(s) = layer.sheets.replace(Sheets { far, near }) { let _ = window.drop_image(s.far); let _ = window.drop_image(s.near); }
                    // Over its plain ground, the first print comes in softly.
                    if first && self.turn.is_none() && self.soft.goal() == 0.0 { self.soft.ease(1.0, COMES, feel::ease_out); }
                }
            }
            Done::Life { ticket, image } => {
                self.living = false;
                if self.now.as_ref().is_some_and(|l| l.ticket == ticket) { if let Some(old) = self.life.replace(image) { let _ = window.drop_image(old); } } else { let _ = window.drop_image(image); }
            }
            Done::Reveal { ticket, image } => {
                match (&mut self.turn, self.now.as_ref()) {
                    (Some(Turn::Open { start, image: shown, asked, .. }), Some(l)) if l.ticket == ticket => {
                        start.get_or_insert_with(Instant::now);
                        *asked = None;
                        if let Some(old) = shown.replace(image) { let _ = window.drop_image(old); }
                    }
                    _ => { let _ = window.drop_image(image); }
                }
            }
            Done::Card { image, .. } => { let _ = window.drop_image(image); }
            Done::Scene { image, .. } => { let _ = window.drop_image(image); }
            Done::Picture { ticket, image, mist } => {
                match [&mut self.now, &mut self.old].into_iter().flatten().find(|l| l.ticket == ticket) {
                    Some(layer) => {
                        layer.blurred(mist, window);
                        let first = layer.sheets.is_none();
                        if let Some(s) = layer.sheets.replace(Sheets { far: image.clone(), near: image }) { let _ = window.drop_image(s.near); }
                        if first && self.turn.is_none() && self.soft.goal() == 0.0 { self.soft.ease(1.0, COMES, feel::ease_out); }
                    }
                    None => { let _ = window.drop_image(image); }
                }
            }
            Done::Failed(why) => { eprintln!("paisajes: {why}"); self.trouble = Some(why); self.living = false; }
            // The sea and start splash go to their own windows.
            Done::Sea { .. } | Done::Splash { .. } => {}
        }
        cx.notify();
    }

    // MARK: Life

    fn lively(&self, window: &Window, cx: &App) -> bool {
        let kept = cx.global::<Kept>();
        let place = matches!(self.now.as_ref().map(|l| l.paint), Some(Paint::Place(sight)) if !PLACES[sight.kind as usize].gradient());
        place && kept.choice.motion && !cx.reduce_motion() && self.turn.is_none() && self.trouble.is_none() && (self.forced || window.is_visible()) && !super::power::saving()
    }
    /// What is alive moves on, only while it would be seen: at rest nothing is left running.
    fn breathe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.lively(window, cx) {
            // Who turns movement off gets the still picture back; a covered window keeps its last moment.
            let off = !cx.global::<Kept>().choice.motion || cx.reduce_motion() || super::power::saving();
            if off { if let Some(old) = self.life.take() { let _ = window.drop_image(old); } }
            return;
        }
        // With nobody at the computer the place keeps its last moment too.
        if !self.forced && !self.living && super::power::resting() { return super::beat::when_back(("paisaje", cx.entity_id()).into(), window, cx); }
        super::beat::again(("paisaje", cx.entity_id()).into(), FPS, window, cx);
        if !self.living && self.last.elapsed().as_secs_f32() >= 0.9 / FPS {
            self.time += self.last.elapsed().as_secs_f32().min(0.1);
            self.last = Instant::now();
            self.ask_life(window);
        }
    }
    /// The letters of the corners drift under the same care: not for a covered window, nor for nobody, nor on the last of the battery.
    fn drift_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let passed = self.weave.1.elapsed().as_secs_f32();
        self.weave.1 = Instant::now();
        if cx.reduce_motion() || super::power::saving() || !(self.forced || window.is_visible()) { return; }
        // However long it stood still, it takes up again where it was.
        self.weave.0 += passed.min(0.15);
        let id: ElementId = ("letras", cx.entity_id()).into();
        if !self.forced && super::power::resting() { return super::beat::when_back(id, window, cx); }
        super::beat::again(id, WEAVING, window, cx);
    }
    fn ask_life(&mut self, window: &Window) {
        let Some(layer) = &self.now else { return };
        let Paint::Place(sight) = layer.paint else { return };
        let (w, h) = self.room();
        let grain = window.scale_factor().min(1.0);
        let limit = (2560.0 / (w * grain)).min(1.0);
        let tall = h.max(w / press::RATIO);
        self.living = true;
        press::ask(Job::Life { ticket: layer.ticket, sight, time: self.time, size: ((w * grain * limit).round() as u32, (h * grain * limit).round() as u32), crop: (w / (tall * press::RATIO), h / tall) }, &self.reply);
    }

    // MARK: Changes

    fn inside(&self) -> (f32, f32) { (f32::from(self.bounds.size.width), f32::from(self.bounds.size.height)) }
    fn room(&self) -> (f32, f32) { let (w, h) = self.inside(); (w + SPARE * 2.0, h + SPARE * 2.0) }
    /// Width and height of a sheet, in points: it keeps its shape and covers the window and what it spares.
    fn sheet(&self) -> (f32, f32) { let (w, h) = self.room(); let tall = h.max(w / press::RATIO); (tall * press::RATIO, tall) }
    /// Only the full sheets need moving here. The live frame is already cropped by the shader.
    fn shift(&self, paint: Paint) -> f32 {
        let Paint::Place(sight) = paint else { return 0.0 };
        let wide = self.sheet().0;
        wide * sight.shift(self.room().0 / wide)
    }

    fn print(&mut self, layer: &mut Layer) {
        if let Paint::Picture(key) = layer.paint { return self.print_picture(layer, key); }
        let Paint::Place(sight) = layer.paint else { return };
        let height = press::height(self.sheet().1 * self.scale);
        if layer.height == height { return; }
        layer.height = height;
        self.tickets += 1;
        layer.ticket = self.tickets;
        press::ask(Job::Stills { ticket: layer.ticket, sight, height }, &self.reply);
    }
    /// Reads and softens the picture on a thread of its own, again only when the shape of the window changes.
    fn print_picture(&mut self, layer: &mut Layer, key: PictureKey) {
        let (w, h) = self.inside();
        let shape = ((w / h.max(1.0)) * 10.0).round().max(1.0) as u32;
        if layer.height == shape { return; }
        layer.height = shape;
        self.tickets += 1;
        layer.ticket = self.tickets;
        let (ticket, reply) = (layer.ticket, self.reply.clone());
        let foot = (FOOT).min(h * 0.55) / h.max(1.0);
        std::thread::spawn(move || if let Some((image, mist)) = soften(key.0.read(key.2), key, shape as f32 / 10.0, foot) { let _ = reply.unbounded_send(Done::Picture { ticket, image, mist }); });
    }
    fn forget(layer: Option<Layer>, window: &mut Window) {
        let Some(layer) = layer else { return };
        if let Some((_, image)) = layer.haze.and_then(|h| h.cut) { let _ = window.drop_image(image); }
        if let Some(Sheets { far, near }) = layer.sheets { let _ = window.drop_image(far); let _ = window.drop_image(near); }
    }
    /// Looks at what should be there, and begins the change if it is another.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Until it knows its size there is nothing to print.
        if self.bounds.size.width <= px(0.0) { return; }
        let kept = cx.global::<Kept>();
        let (choice, dark) = (kept.choice, kept.dark);
        let paint = Paint::of(choice, dark);
        let veil = match paint { Paint::Place(_) => choice.veil(), Paint::Picture(..) => choice.dim, _ => 0.0 };
        let still = cx.reduce_motion();
        if self.now.as_ref().is_some_and(|l| l.paint == paint) {
            if self.veil.goal() != veil { if still { self.veil.jump(veil) } else { self.veil.ease(veil, 0.25, feel::ease_in_out) } }
            let mut layer = self.now.take().unwrap();
            self.print(&mut layer);
            self.now = Some(layer);
            return;
        }
        // The ink changes immediately. Never reveal a day scene over a night scene or vice versa.
        let reset = self.now.as_ref().is_none_or(|layer| matches!((layer.paint, paint),
            (Paint::Place(old), Paint::Place(new)) if old.dark != new.dark));
        let mut layer = Layer::new(paint);
        self.print(&mut layer);
        if let Some(image) = self.life.take() { let _ = window.drop_image(image); }
        self.living = false;
        self.end_turn(window);
        let before = self.now.replace(layer);
        if reset {
            Self::forget(before, window);
            self.veil.jump(veil);
            // Its ground is there from the first moment; the print comes in over it.
            self.soft = Moving::new(if still || !matches!(paint, Paint::Place(_) | Paint::Picture(..)) { 1.0 } else { 0.0 });
            return;
        }
        self.old = before;
        self.soft = Moving::new(1.0);
        if still { self.veil.jump(veil) } else { self.veil.ease(veil, 0.25, feel::ease_in_out) }
        self.turn = Some(if paint.whole().is_some() && !still {
            let mid = point(self.inside().0 / 2.0, self.inside().1 / 2.0);
            let inside = self.pointer.map(|p| point(f32::from(p.x - self.bounds.origin.x), f32::from(p.y - self.bounds.origin.y)));
            Turn::Open { from: inside.unwrap_or(mid), start: None, image: None, asked: None, progress: 0.0 }
        } else {
            let mut shown = Moving::new(0.0);
            shown.ease(1.0, if still { 0.001 } else { 0.3 }, feel::ease_out);
            Turn::Fade(shown)
        });
    }
    /// Cuts what is out of focus for the window as it is now, and lets it in once the background is whole.
    fn mist_on(&mut self, window: &mut Window, cx: &App) {
        let (inside, sheet, room) = (self.inside(), self.sheet(), self.room());
        let field = f32::from_bits(FIELD.load(std::sync::atomic::Ordering::Relaxed)) - f32::from(self.bounds.origin.x);
        let middle = if field > 0.0 && field < inside.0 { field } else { inside.0 / 2.0 };
        // While the bar opens it follows in steps too small to be seen.
        let choice = cx.global::<Kept>().choice;
        let key = [inside.0.round() as i32, inside.1.round() as i32, (middle / 6.0).round() as i32, choice.blur_amount as i32];
        let opening = matches!(self.turn, Some(Turn::Open { .. }));
        let shift = self.now.as_ref().map_or(0.0, |l| self.shift(l.paint));
        let Some(layer) = &mut self.now else { return };
        let of = if matches!(layer.paint, Paint::Picture(..)) { room } else { sheet };
        let Some(haze) = &mut layer.haze else { return };
        if !choice.blur {
            if haze.shown.goal() != 0.0 { if cx.reduce_motion() { haze.shown.jump(0.0) } else { haze.shown.ease(0.0, 0.25, feel::ease_in_out) } }
            if !haze.shown.moving() && let Some((_, image)) = haze.cut.take() { let _ = window.drop_image(image); }
            return;
        }
        if haze.cut.as_ref().is_none_or(|(k, _)| *k != key) {
            if let Some((_, old)) = haze.cut.replace((key, haze.mist.spread(inside, middle, of, shift, SPARE, choice.blur_amount))) { let _ = window.drop_image(old); }
        }
        if !opening && haze.shown.goal() == 0.0 { if cx.reduce_motion() { haze.shown.jump(1.0) } else { haze.shown.ease(1.0, 0.35, feel::ease_in_out) } }
    }
    fn hazy(&self, layer: &Layer) -> Option<Img> {
        let haze = layer.haze.as_ref()?;
        Some(self.placed(haze.cut.as_ref()?.1.clone(), self.room(), NEAR, 0.0).opacity(haze.shown.value()))
    }
    fn end_turn(&mut self, window: &mut Window) {
        if let Some(Turn::Open { image: Some(image), .. }) = self.turn.take() { let _ = window.drop_image(image); }
        Self::forget(self.old.take(), window);
    }
    /// Moves the opening on: asks for the next circle and ends when it is whole.
    fn open_on(&mut self, window: &mut Window) {
        let ready = self.now.as_ref().is_some_and(|l| l.sheets.is_some() || !matches!(l.paint, Paint::Place(_)));
        let (sw, sh) = self.sheet();
        let (w, h) = self.inside();
        let shift = self.now.as_ref().map_or(0.0, |l| self.shift(l.paint));
        let Some(Turn::Open { from, start, asked, progress, .. }) = &mut self.turn else { return };
        let passed = self.held.unwrap_or_else(|| start.map_or(0.0, |s| (s.elapsed().as_secs_f32() / OPENING).min(1.0)));
        if passed >= 1.0 && ready { self.end_turn(window); return; }
        let Some(layer) = &self.now else { return };
        // Resizing can replace the ticket before the first frame returns. Its reply will be discarded.
        if *asked == Some(layer.ticket) || (self.held.is_some() && *progress == passed && start.is_some()) { return; }
        let Some(what) = layer.paint.whole() else { return };
        *asked = Some(layer.ticket);
        *progress = passed;
        let e = open_ease(passed);
        let at = (from.x + (sw - w) / 2.0 + shift, from.y + (sh - h) / 2.0);
        let far = |x: f32, y: f32| ((from.x - x).powi(2) + (from.y - y).powi(2)).sqrt();
        let reach = [far(0.0, 0.0), far(w, 0.0), far(0.0, h), far(w, h)].into_iter().fold(0.0, f32::max) * 1.3;
        press::ask(Job::Reveal { ticket: layer.ticket, what, size: (sw.round() as u32, sh.round() as u32), from: at, reach, inner: 0.8 * e, outer: 0.06 + 0.94 * e }, &self.reply);
    }

    // MARK: Pointer

    pub fn point_at(&mut self, at: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        // Out of its own room is as out of the window.
        let at = at.filter(|p| self.bounds.contains(p));
        self.pointer = at;
        let kept = cx.global::<Kept>();
        let deep = kept.choice.depth && !cx.reduce_motion() && matches!(self.now.as_ref().map(|l| l.paint), Some(Paint::Place(_) | Paint::Picture(..)));
        let (w, h) = self.inside();
        let origin = self.bounds.origin;
        let to = match at.filter(|_| deep && w > 0.0) { Some(p) => point((f32::from(p.x - origin.x) / w * 2.0 - 1.0).clamp(-1.0, 1.0), (f32::from(p.y - origin.y) / h * 2.0 - 1.0).clamp(-1.0, 1.0)), None => point(0.0, 0.0) };
        let (when, was) = self.aimed;
        let gone = at.is_none() || !deep;
        if !gone && (when.elapsed() < Duration::from_millis(50) || (to.x - was.x).hypot(to.y - was.y) <= 0.03) { return; }
        if gone && to == was { return; }
        self.aimed = (Instant::now(), to);
        let seconds = if gone { 0.9 } else { 0.6 };
        self.aim[0].ease(to.x, seconds, drift);
        self.aim[1].ease(to.y, seconds, drift);
        cx.notify();
    }

    // MARK: Drawing

    /// A sheet of the size of the landscape, moved by the pointer as far as it reaches.
    fn placed(&self, image: Arc<RenderImage>, size: (f32, f32), reach: f32, shift: f32) -> Img {
        let (w, h) = self.inside();
        let (cx, cy) = (w / 2.0 - shift - self.aim[0].value() * reach, h / 2.0 - self.aim[1].value() * reach * 0.6);
        img(ImageSource::Render(image)).absolute().left(px(cx - size.0 / 2.0)).top(px(cy - size.1 / 2.0)).w(px(size.0)).h(px(size.1)).object_fit(ObjectFit::Fill)
    }
    fn layer(&self, layer: &Layer, alive: bool) -> Div {
        let mut out = div().absolute().inset_0();
        match layer.paint {
            Paint::Plain => {}
            Paint::Picture((_, _, dark)) => {
                out = out.bg(place::hsla(plain(dark)));
                if let Some(s) = &layer.sheets { out = out.child(div().absolute().inset_0().opacity(self.soft.value()).child(self.placed(s.near.clone(), self.room(), NEAR, 0.0).object_fit(ObjectFit::Cover)).children(self.hazy(layer))); }
            }
            Paint::Wash([top, foot], part) => { let part = part as f32 / 255.0; out = out.bg(linear_gradient(150.0, linear_color_stop(place::hsla(top).opacity(part), 0.0), linear_color_stop(place::hsla(foot).opacity(part), 1.0))) }
            Paint::Place(sight) => {
                let place = PLACES[sight.kind as usize];
                out = out.bg(place::hsla(place.haze(sight.dark)));
                if let Some(s) = &layer.sheets {
                    let shown = self.soft.value();
                    let shift = self.shift(layer.paint);
                    let mut sheets = div().absolute().inset_0().opacity(shown).child(self.placed(s.far.clone(), self.sheet(), FAR, shift));
                    sheets = sheets.child(self.placed(s.near.clone(), self.sheet(), NEAR, shift));
                    if let Some(image) = self.life.clone().filter(|_| alive) { sheets = sheets.child(self.placed(image, self.room(), NEAR, 0.0)); }
                    out = out.child(sheets.children(self.hazy(layer)));
                }
            }
        }
        out
    }
}
/// The ink of the letters: the colour of what is chosen, and a grey over the plain panel, which has none.
fn woven_ink(backdrop: Chosen, dark: bool) -> u32 { if backdrop == Chosen::Natural { if dark { 0xC8C8CE } else { 0x55555C } } else { backdrop.light(dark) } }
/// The light of the messages. It is of the conversation and of nothing else: it is drawn in the column of the chat, over its
/// background and under its words, and never on the bar, the panels or another page.
#[derive(Default)]
pub struct Beam { /// It is of the panel: it leaves from its middle, which is not the one of the chat.
    aside: bool, glow: Option<(Instant, Light)>, bounds: Bounds<Pixels> }
impl Beam {
    pub fn of(aside: bool) -> Beam { Beam { aside, ..Beam::default() } }
    pub fn glow(&mut self, light: Light, cx: &mut Context<Self>) {
        if cx.reduce_motion() { return; }
        self.glow = Some((Instant::now(), light));
        cx.notify();
    }

    /// Where the middle of the field is, across the window.
    fn middle(&self) -> f32 {
        let at = f32::from_bits(FIELD.load(std::sync::atomic::Ordering::Relaxed));
        if at > 0.0 && !self.aside { at } else { self.bounds.center().x.into() }
    }
    /// The wave of that light, which bends the words it goes over: whether it comes down, from where, how far and how much.
    pub fn wave(&self) -> Option<(bool, f32, f32, f32)> {
        #[cfg(feature = "puppet")]
        if let Some(t) = HELD.lock().unwrap().filter(|t| *t > 0.0) { let (at, much) = waving(t * 0.62); return Some((false, self.middle(), at, much)); }
        let (start, kind) = self.glow?;
        let passed = start.elapsed().as_secs_f32();
        let (at, much) = waving(passed / if kind == Light::Sent { RISING } else { FALLING });
        // An answer is being read when it ends: it moves its words half as much.
        Some((kind == Light::Ready, self.middle(), at, if kind == Light::Sent { much } else { much * 0.5 }))
    }
    /// The light of a message: it leaves the field, crosses the whole chat and goes out over the header, with a trail behind it.
    fn light(&mut self, cx: &App) -> Option<AnyElement> {
        let (start, kind) = self.glow?;
        let passed = start.elapsed().as_secs_f32() / if kind == Light::Sent { RISING } else { FALLING };
        let kept = cx.global::<Kept>();
        if passed >= 1.0 { self.glow = None; return None; }
        let colour = kept.choice.backdrop.light(kept.dark);
        let colour = if kind == Light::Sent { colour } else { answered(colour) };
        let (wide, down) = (f32::from(self.bounds.size.width).max(1.0), kind == Light::Ready);
        let (at, shown) = if down { falling(passed) } else { let (at, shown) = rising(passed); (at, (shown * 1.2).min(1.0)) };
        let middle = (self.middle() - f32::from(self.bounds.origin.x)) / wide;
        Some(crate::frost::beam(down, at, middle, place::hsla(colour).opacity(shown)).into_any_element())
    }
}
impl Render for Beam {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let light = self.light(cx);
        if self.glow.is_some() { window.request_animation_frame(); }
        let (me, known) = (cx.entity().downgrade(), self.bounds);
        div().size_full().relative().overflow_hidden().children(light)
            .child(canvas(move |b, window, cx| if b != known { window.defer(cx, move |_, cx| { let _ = me.update(cx, |me, cx| { me.bounds = b; cx.notify(); }); }); }, |_, _, _, _| {}).absolute().size_full())
    }
}

/// Which light goes over the chat: a message that leaves goes up from the field; an answer that is ready comes down from the header.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Light { Sent, Ready }
/// The colour of an answer: the one of the theme gone round to the other side of the wheel, green or gold for a blue, so that one is
/// never taken for the other. A theme without colour has its own.
pub(super) fn answered(colour: u32) -> u32 {
    let c = place::hsla(colour);
    let (h, s) = if c.s < 0.12 { (0.42, 0.45) } else { ((c.h + 0.80).fract(), c.s.clamp(0.45, 0.9)) };
    let c: Rgba = hsla(h, s, c.l.clamp(0.42, 0.62), 1.0).into();
    let part = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    part(c.r) << 16 | part(c.g) << 8 | part(c.b)
}
/// How long the light of an answer takes to come down.
const FALLING: f32 = 1.9;
/// How far down it is and how much of it there is: it opens calmly and goes out on its way.
fn falling(passed: f32) -> (f32, f32) {
    let t = passed.clamp(0.0, 1.0);
    (feel::curve(0.25, 0.5, 0.3, 1.0)(t), feel::ease_out((t / 0.18).min(1.0)) * (1.0 - feel::ease_in_out(((t - 0.35) / 0.65).max(0.0))))
}
/// Where the middle of the field is across the window: the light leaves from it, and the bar of the big window pushes it aside.
static FIELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn field_at(middle: f32) { FIELD.store(middle.to_bits(), std::sync::atomic::Ordering::Relaxed); }
/// How long the light of a message takes to reach the header.
const RISING: f32 = 1.7;
/// How far up it is and how much of it there is, `passed` of its time: it comes on in a blink, leaves fast, and goes out only as
/// it arrives.
fn rising(passed: f32) -> (f32, f32) {
    let t = passed.clamp(0.0, 1.0);
    (feel::curve(0.3, 0.35, 0.3, 1.0)(t), feel::ease_out((t / 0.12).min(1.0)) * (1.0 - feel::ease_in_out(((t - 0.55) / 0.45).max(0.0))))
}

/// To photograph the wave half way.
#[cfg(feature = "puppet")]
pub static HELD: std::sync::Mutex<Option<f32>> = std::sync::Mutex::new(None);
/// The wave of either: the light runs ahead, and the wave comes after it at a pace the eye can follow, strong only half way.
fn waving(passed: f32) -> (f32, f32) {
    let t = (passed / 0.62).clamp(0.0, 1.0);
    (feel::curve(0.35, 0.2, 0.35, 1.0)(t), (t * std::f32::consts::PI).sin().max(0.0).powf(0.7))
}

/// A picture told by what is in it: the copy Bruh keeps has no ending in its name, and going by the name it never opened. It comes
/// upright, as the camera says it was held.
pub(super) fn picture(file: &std::path::Path) -> image::ImageResult<image::DynamicImage> {
    use image::ImageDecoder;
    let mut read = image::ImageReader::open(file)?.with_guessed_format()?.into_decoder()?;
    let held = read.orientation()?;
    let mut all = image::DynamicImage::from_decoder(read)?;
    all.apply_orientation(held);
    Ok(all)
}
/// The colour the user's picture has as a whole, by day and by night, once it has been looked at: which one it is of, and the two.
static AIR: std::sync::Mutex<Option<(PictureKey, [u32; 2])>> = std::sync::Mutex::new(None);
/// The middle colour of a picture, as light as words need by day and as dark by night.
fn air(sum: [f64; 3], many: f64, dark: bool) -> u32 {
    let mean = sum.map(|v| v / many.max(1.0) / 255.0);
    let tone = mean[0] * 0.2126 + mean[1] * 0.7152 + mean[2] * 0.0722;
    let (level, most) = if dark { (0.15, 0.06) } else { (0.90, 0.07) };
    let strong = mean.iter().map(|v| (v - tone).abs()).fold(0.0, f64::max).max(0.0001);
    mean.into_iter().fold(0, |all, v| all << 8 | ((level + (v - tone) * (most / strong).min(0.8)).clamp(0.0, 1.0) * 255.0).round() as u32)
}
/// The user's picture out of focus, for the sample of the settings: which one it is, and it.
static OWN: std::sync::Mutex<Option<(PictureKey, Arc<press::Mist>)>> = std::sync::Mutex::new(None);
pub fn picture_mist(which: PictureKey) -> Option<Arc<press::Mist>> { OWN.lock().unwrap().as_ref().filter(|(of, _)| *of == which).map(|(_, m)| m.clone()) }
/// What goes over the user's picture: its own colour and not a grey that puts it out. That colour is a little nearer the middle than
/// the grey was, so there is a little more of it, and the words are read as well as before.
pub fn picture_veil(which @ (_, _, dark): PictureKey, dim: f32) -> Hsla {
    match *AIR.lock().unwrap() {
        Some((of, colours)) if of == which => place::hsla(colours[dark as usize]).opacity((dim * if dark { 1.05 } else { 1.08 }).min(1.0)),
        _ => place::hsla(plain(dark)).opacity(dim),
    }
}
/// The picture cut to the shape of the window, a little out of focus, and much more at the foot under the field.
fn soften(photo: image::ImageResult<image::DynamicImage>, which @ (_, _, dark): PictureKey, shape: f32, foot: f32) -> Option<(Arc<RenderImage>, Arc<press::Mist>)> {
    let small = photo.inspect_err(|why| eprintln!("paisajes: la imagen no se abre: {why}")).ok()?.thumbnail(960, 960).to_rgba8();
    let (w, h) = small.dimensions();
    let (cw, ch) = if w as f32 / h as f32 > shape { ((h as f32 * shape) as u32, h) } else { (w, (w as f32 / shape) as u32) };
    let cut = image::imageops::crop_imm(&small, (w - cw.max(1)) / 2, (h - ch.max(1)) / 2, cw.max(1), ch.max(1)).to_image();
    let mut all = image::imageops::fast_blur(&cut, 2.2);
    let hazy = image::imageops::fast_blur(&cut, 20.0);
    let sum = cut.pixels().fold([0.0; 3], |all, p| [0, 1, 2].map(|k| all[k] + p[k] as f64));
    let colours = [false, true].map(|dark| air(sum, cut.width() as f64 * cut.height() as f64, dark));
    *AIR.lock().unwrap() = Some((which, colours));
    let ground = colours[dark as usize];
    let under = [(ground >> 16) as u8, (ground >> 8) as u8, ground as u8];
    let from = ((1.0 - foot) * all.height() as f32) as u32;
    let tall = (all.height() - from).max(1) as f32;
    for (x, y, pixel) in all.enumerate_pixels_mut() {
        if y >= from {
            let t = (y - from) as f32 / tall;
            // It comes in with no edge and is whole before it gets to the field.
            let in_it = (t / 0.5).min(1.0);
            let there = in_it * in_it * (3.0 - 2.0 * in_it);
            let far = hazy.get_pixel(x, y);
            for k in 0..3 { pixel[k] = feel::mix(pixel[k] as f32, feel::mix(far[k] as f32, under[k] as f32, 0.6 * there), there) as u8; }
        }
        // GPUI wants blue first.
        pixel.0.swap(0, 2);
        pixel[3] = 255;
    }
    let mist = Arc::new(press::Mist::of(image::imageops::thumbnail(&all, (160.0 * shape).max(1.0) as u32, 160)));
    *OWN.lock().unwrap() = Some((which, mist.clone()));
    Some((Arc::new(RenderImage::new(vec![image::Frame::new(all)])), mist))
}

impl Render for Backdrop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.scale = window.scale_factor();
        self.follow(window, cx);
        if matches!(self.turn, Some(Turn::Fade(m)) if !m.moving()) { self.end_turn(window); }
        self.open_on(window);
        self.mist_on(window, cx);
        self.breathe(window, cx);
        let mut out = div().size_full().relative().overflow_hidden();
        if let Some(old) = &self.old { out = out.child(match &self.turn { Some(Turn::Fade(m)) if self.now.as_ref().is_some_and(|l| l.paint == Paint::Plain) => self.layer(old, false).opacity(1.0 - m.value()), _ => self.layer(old, false) }); }
        match (&self.turn, &self.now) {
            (Some(Turn::Open { image, .. }), Some(now)) => out = out.children(image.clone().map(|i| self.placed(i, self.sheet(), FAR, self.shift(now.paint)))),
            (Some(Turn::Fade(m)), Some(now)) => out = out.child(self.layer(now, true).opacity(m.value())),
            (None, Some(now)) => out = out.child(self.layer(now, true)),
            _ => {}
        }
        // Dim the stills and what moves together, before any text is painted.
        let veil = self.veil.value();
        match self.now.as_ref().map(|l| l.paint) {
            Some(Paint::Place(sight)) => {
                let tint = PLACES[sight.kind as usize].focus(sight.dark, veil, self.reading.value());
                out = out.child(div().absolute().inset_0().bg(tint));
            }
            Some(Paint::Picture(which)) if veil > 0.001 => out = out.child(div().absolute().inset_0().bg(picture_veil(which, veil))),
            _ => {}
        }
        let (kept, still) = (cx.global::<Kept>(), cx.reduce_motion());
        out = out.children(super::grain::paper(kept.choice.backdrop, kept.dark, kept.choice.grain, 0.0));
        let fits = kept.choice.letters && !kept.choice.landscape_in_chat && self.turn.is_none() && self.now.as_ref().is_some_and(|l| matches!(l.paint, Paint::Wash(..)));
        // They go at once under a background that opens over them, and come back once it is whole. From one chat to another they stay.
        if !fits { self.woven.jump(0.0) } else {
            let goal = self.told as u8 as f32;
            if still { self.woven.jump(goal) } else if self.woven.goal() != goal { self.woven.ease(goal, if self.told { 0.7 } else { 0.25 }, feel::ease_out) }
        }
        let woven = self.woven.value();
        if woven > 0.0 {
            // By day the same ink weighs less over a pale ground.
            let (ink, strength) = (place::hsla(woven_ink(kept.choice.backdrop, kept.dark)), if kept.dark { 0.26 } else { 0.23 });
            self.drift_on(window, cx);
            let t = self.weave.0;
            out = out.child(canvas(|_, _, _| (), move |b, _, window, _| super::letters::paint(b, ink, strength * woven, t, window)).absolute().size_full());
        }
        let opening = matches!(self.turn, Some(Turn::Open { .. })) && self.held.is_none();
        let fading = matches!(self.turn, Some(Turn::Fade(_)));
        let hazing = [&self.now, &self.old].into_iter().flatten().any(|l| l.haze.as_ref().is_some_and(|h| h.shown.moving()));
        if opening || fading || hazing || self.soft.moving() || self.veil.moving() || self.reading.moving() || self.woven.moving() || self.aim.iter().any(Moving::moving) { window.request_animation_frame(); }
        let me = cx.entity().downgrade();
        let measured = me.clone();
        let known = self.bounds;
        out.child(canvas(move |b, window, cx| if b != known { let measured = measured.clone(); window.defer(cx, move |_, cx| { let _ = measured.update(cx, |me, cx| { me.bounds = b; cx.notify(); }); }); }, move |_, _, window, _| {
            let moved = me.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| if phase == DispatchPhase::Capture { let _ = moved.update(cx, |b, cx| b.point_at(Some(e.position), cx)); });
            let left = me.clone();
            window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| if phase == DispatchPhase::Capture { let _ = left.update(cx, |b, cx| b.point_at(None, cx)); });
        }).absolute().size_full())
    }
}

#[cfg(test)]
mod tests {
    use super::{Chosen, Paint};
    use crate::scenery::{place::*, press::Sight};
    #[test]
    fn what_each_choice_paints() {
        let pick = |backdrop| Paint::of(Choice { backdrop, ..Choice::default() }, true);
        assert_eq!(pick(Chosen::Natural), Paint::Plain);
        assert_eq!(pick(Chosen::Palette(1)), Paint::Wash([0x22335C, 0x141E3D], 204));
        assert_eq!(pick(Chosen::Theme(2)), Paint::Wash(THEMES[2].wash(true), 230));
        let solid = |backdrop| Paint::of(Choice { backdrop, solid: true, ..Choice::default() }, false);
        assert_eq!(solid(Chosen::Natural), Paint::Wash(plain_wash(false), 255));
        assert_eq!(solid(Chosen::Palette(1)), Paint::Wash([0xDAE5F8, 0xBBCDEC], 255));
        assert_eq!(pick(Chosen::Place(Landscape::Tide)), Paint::Place(Sight { kind: 3, dark: true }));
    }
    /// The copy is called «fondo», with nothing after it: it was taken as a picture of no kind and the window stayed plain.
    #[test]
    fn a_picture_is_known_by_what_is_in_it() {
        let folder = std::env::temp_dir().join(format!("bruh-fondo-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (kept, not) = (folder.join("fondo"), folder.join("nada"));
        image::RgbaImage::from_pixel(64, 40, image::Rgba([200, 40, 10, 255])).save_with_format(&kept, image::ImageFormat::Png).unwrap();
        std::fs::write(&not, "no es una imagen").unwrap();
        let made = super::soften(super::picture(&kept), (super::Photo::Own, 1, true), 1.6, 0.4).map(|(i, _)| i.as_bytes(0).unwrap()[..4].to_vec());
        let nothing = super::soften(super::picture(&not), (super::Photo::Own, 2, true), 1.6, 0.4).is_none();
        std::fs::remove_dir_all(&folder).unwrap();
        // Blue first, as GPUI wants it.
        assert!(made.is_some_and(|p| p[2] > 190 && p[0] < 20) && nothing);
    }
    #[test]
    fn the_light_goes_all_the_way_up() {
        let (first, last) = (super::rising(0.0), super::rising(1.0));
        assert!(first.0 == 0.0 && first.1 == 0.0 && (last.0 - 1.0).abs() < 0.001 && last.1 < 0.001);
        // Still whole well past the middle of the chat.
        let (at, shown) = super::rising(0.5);
        assert!(at > 0.6 && shown > 0.99, "{at} {shown}");
    }
    #[test]
    fn the_light_of_an_answer_comes_down_in_another_colour() {
        // The wave is still where it starts and where it ends.
        assert!(super::waving(0.0).1 < 0.001 && super::waving(1.0).1 < 0.001 && super::waving(0.3).1 > 0.9);
        let (first, last) = (super::falling(0.0), super::falling(1.0));
        assert!(first.0 == 0.0 && first.1 == 0.0 && (last.0 - 1.0).abs() < 0.001 && last.1 < 0.001 && super::falling(0.3).1 > 0.99);
        for colour in [0x3B82F6u32, 0x34C759, 0xFF9F0A, 0xBF5AF2, 0x8E8E93] {
            let (a, b) = (super::place::hsla(colour), super::place::hsla(super::answered(colour)));
            let far = (a.h - b.h).abs();
            assert!(a.s < 0.12 || far.min(1.0 - far) > 0.15, "{colour:x}");
        }
    }
}
