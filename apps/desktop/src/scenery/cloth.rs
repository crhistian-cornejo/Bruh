//! The silk of the opening as a ground for something small: the picture of an empty view and the cover of a group. Each piece is
//! printed once by the thread of the landscapes and kept. In an empty page it comes in and settles; from then on nothing is drawn.
use super::{Illustration, beat, power, press::{self, Done, Job}, splash_silk::SilkParams};
use crate::look::{Look, glyph};
use futures::{StreamExt as _, channel::mpsc::{UnboundedSender, unbounded}};
use gpui::{prelude::*, *};
use std::{collections::HashMap, sync::Arc, time::{Duration, Instant}};

/// Moments at which the folds leave the middle quiet and some light at the foot, looked for by eye in both lights.
const FOLDS: [f32; 8] = [22.0, 6.0, 30.0, 10.0, 46.0, 26.0, 18.0, 42.0];
/// The folds of something that keeps its own: the same ones for the same name, also tomorrow.
pub(crate) fn fold(name: &str) -> usize { name.bytes().fold(0xcbf2_9ce4u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) as usize % FOLDS.len() }

/// Pixels, light and folds: what tells one still piece from another.
type Key = (u32, u32, bool, usize);
struct Shelf { all: HashMap<Key, Option<Arc<RenderImage>>>, asked: Vec<Key>, reply: UnboundedSender<Done>, coming: HashMap<(ElementId, Key), WeakEntity<Coming>> }
impl Global for Shelf {}

fn told((w, h, dark, _): Key, scale: f32, time: f32, reveal: f32) -> Vec<u8> {
    SilkParams { size: (w as f32 / scale, h as f32 / scale), scale, time, pointer: (0.0, 0.0), pointer_active: 0.0, dark, reveal, exit: 0.0, color: 1.0, still: false,
        morph_card: None, banner: false, banner_radius_pt: 0.0, banner_fade_y: 1.0 }.bytes()
}
/// A still piece, or nothing until it is printed: then the windows are drawn again, once for all that came together.
fn still(key: Key, scale: f32, cx: &mut App) -> Option<Arc<RenderImage>> {
    if !cx.has_global::<Shelf>() {
        let (reply, mut come) = unbounded();
        cx.set_global(Shelf { all: HashMap::new(), asked: Vec::new(), reply, coming: HashMap::new() });
        cx.spawn(async move |cx| while let Some(first) = come.next().await {
            let more: Vec<Done> = std::iter::from_fn(|| come.try_recv().ok()).collect();
            cx.update(|cx| {
                let shelf = cx.global_mut::<Shelf>();
                for done in std::iter::once(first).chain(more) {
                    if let Done::Splash { ticket, image } = done { let key = shelf.asked[ticket as usize]; shelf.all.insert(key, Some(image)); }
                }
                cx.refresh_windows();
            });
        }).detach();
    }
    if let Some(kept) = cx.global::<Shelf>().all.get(&key) { return kept.clone(); }
    // Without a card to print with it is never asked for again, and the plain ground stays.
    let shelf = cx.global_mut::<Shelf>();
    shelf.all.insert(key, None);
    shelf.asked.push(key);
    press::ask(Job::Splash { ticket: shelf.asked.len() as u64 - 1, size: (key.0, key.1), told: told(key, scale, FOLDS[key.3], 1.0) }, &shelf.reply);
    None
}

/// How long the cloth takes to settle, and from how many seconds before its folds it comes.
const SETTLE: f32 = 2.2;
const FROM: f32 = 7.0;
/// A piece on its way in: the moment that is seen, until it is the still one.
struct Coming { image: Option<Arc<RenderImage>>, over: bool }
impl Coming {
    fn new(key: Key, scale: f32, window: &mut Window, cx: &mut Context<Coming>) -> Coming {
        let over = cx.reduce_motion() || power::saving() || !beat::seen(window);
        cx.on_release_in(window, |s, window, _| if let Some(last) = s.image.take() { let _ = window.drop_image(last); }).detach();
        // The next moment is asked for when the last one was seen: a slow computer sees fewer, not later.
        if !over { cx.spawn_in(window, async move |this, cx| {
            let (reply, mut come) = unbounded();
            let born = Instant::now();
            loop {
                let part = (born.elapsed().as_secs_f32() / SETTLE).min(1.0);
                let eased = 1.0 - (1.0 - part).powi(2);
                let time = FOLDS[key.3] - FROM * (1.0 - eased);
                press::ask(Job::Splash { ticket: 0, size: (key.0, key.1), told: told(key, scale, time, eased) }, &reply);
                let image = match come.next().await { Some(Done::Splash { image, .. }) if part < 1.0 => Some(image), _ => None };
                let over = image.is_none();
                let gone = this.update_in(cx, |s, window, cx| {
                    s.over = over;
                    if let Some(old) = std::mem::replace(&mut s.image, image) { let _ = window.drop_image(old); }
                    cx.notify();
                }).is_err();
                if over || gone { break; }
                cx.background_executor().timer(Duration::from_millis(12)).await;
            }
        }).detach(); }
        Coming { image: None, over }
    }
}

/// Where a piece that comes in is seen. A page that opens is first inside its movement and then without it, in another place of the
/// tree: the new place takes the cloth as it was, and it does not begin again.
struct Seat(Entity<Coming>);
impl Seat {
    fn new(id: ElementId, key: Key, scale: f32, window: &mut Window, cx: &mut Context<Seat>) -> Seat {
        let seen = cx.global::<Shelf>().coming.get(&(id.clone(), key)).and_then(|c| c.upgrade());
        let coming = seen.unwrap_or_else(|| cx.new(|cx| Coming::new(key, scale, window, cx)));
        cx.global_mut::<Shelf>().coming.insert((id, key), coming.downgrade());
        cx.observe(&coming, |_, _, cx| cx.notify()).detach();
        Seat(coming)
    }
}

/// A piece of silk with something in its middle.
#[derive(IntoElement)]
pub(crate) struct Cloth { width: f32, height: f32, radius: f32, by: f32, fold: usize, faces: bool, comes: Option<ElementId>, over: Option<AnyElement> }
impl Cloth {
    pub fn card(width: f32, height: f32, radius: f32) -> Cloth { Cloth { width, height, radius: crate::dressing::eased(radius), by: 1.0, fold: 0, faces: false, comes: None, over: None } }
    pub fn round(side: f32) -> Cloth { Cloth { width: side, height: side, radius: side / 2.0, by: 1.0, fold: 0, faces: false, comes: None, over: None } }
    pub fn fold(mut self, fold: usize) -> Cloth { self.fold = fold; self }
    /// Seen so many times as big as it is printed: what grows under the pointer is not printed again at each step.
    pub fn seen(mut self, by: f32) -> Cloth { self.by = by; self }
    /// There will be faces at its foot: by day its light there is paler, or the orange and the pink ones would be lost in it.
    pub fn faces(mut self) -> Cloth { self.faces = true; self }
    /// It unfolds the first time it is seen.
    pub fn comes(mut self, id: impl Into<ElementId>) -> Cloth { self.comes = Some(id.into()); self }
    pub fn over(mut self, what: impl IntoElement) -> Cloth { self.over = Some(what.into_any_element()); self }
}
impl RenderOnce for Cloth {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let l = Look::of(cx);
        let scale = window.scale_factor().clamp(1.0, 2.0);
        let key = ((self.width * scale).round() as u32, (self.height * scale).round() as u32, l.paper.l < 0.5, self.fold);
        let mut image = still(key, scale, cx);
        if let Some(id) = self.comes {
            let seat = window.use_keyed_state(id.clone(), cx, |window, cx| Seat::new(id, key, scale, window, cx));
            let coming = seat.read(cx).0.read(cx);
            if !coming.over { image = coming.image.clone(); }
        }
        let radius = px(self.radius * self.by);
        div().relative().flex_none().w(px(self.width * self.by)).h(px(self.height * self.by)).rounded(radius).bg(l.ink.opacity(0.05))
            .children(image.map(|i| img(ImageSource::Render(i)).absolute().inset_0().size_full().rounded(radius)))
            .when(self.faces && !key.2, |d| d.child(div().absolute().inset_0().rounded(radius).bg(linear_gradient(180.0, linear_color_stop(white().opacity(0.0), 0.35), linear_color_stop(white().opacity(0.55), 0.85)))))
            // By day the cloth is almost the white of the page, and without an edge the card would not end anywhere.
            .child(div().absolute().inset_0().rounded(radius).border_1().border_color(l.ink.opacity(0.08)))
            .children(self.over.map(|o| div().absolute().inset_0().flex().items_center().justify_center().child(o)))
    }
}

/// Whether what is in the middle of the window has to be small to leave room for its words.
pub(crate) fn low(window: &Window) -> bool { window.viewport_size().height < px(500.0) }
impl Illustration {
    /// The drawing of an empty page on its silk.
    pub(crate) fn on_silk(self, low: bool, ink: Hsla) -> AnyElement {
        if crate::interface::new() { return super::Scene::from(self).draw(if low { 130.0 } else { 190.0 }, ink); }
        let id = SharedString::from(format!("empty silk {self:?}"));
        let (w, h, radius, side) = if low { (168.0, 92.0, 18.0, 54.0) } else { (248.0, 140.0, 22.0, 82.0) };
        Cloth::card(w, h, radius).fold(fold(&id)).comes(id).over(self.draw(side, ink)).into_any_element()
    }
}

/// What goes over the words of an empty view: its icon on a piece of silk, large in a page and small in a card or a list.
#[derive(IntoElement)]
pub(crate) struct Sign { icon: SharedString, page: bool }
impl Sign {
    pub fn page(icon: impl Into<SharedString>) -> Sign { Sign { icon: icon.into(), page: true } }
    pub fn small(icon: impl Into<SharedString>) -> Sign { Sign { icon: icon.into(), page: false } }
}
impl RenderOnce for Sign {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ink = Look::of(cx).ink;
        if crate::interface::new() { return super::Scene::of(&self.icon).draw(if !self.page { 116.0 } else if low(window) { 130.0 } else { 190.0 }, ink); }
        if self.page {
            // One id for each sign: going from one empty view to another, the cloth of the new one comes in too.
            let id = SharedString::from(format!("empty silk {}", self.icon));
            let low = low(window);
            let (w, h, side) = if low { (140.0, 78.0, 24.0) } else { (208.0, 118.0, 30.0) };
            Cloth::card(w, h, if low { 16.0 } else { 20.0 }).fold(fold(&self.icon)).comes(id).over(glyph(&self.icon, side, ink)).into_any_element()
        } else {
            Cloth::card(96.0, 56.0, 14.0).fold(fold(&self.icon)).over(glyph(&self.icon, 20.0, ink)).into_any_element()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FOLDS, fold};
    #[test]
    fn each_name_keeps_its_folds() {
        assert_eq!(fold("band-1"), fold("band-1"));
        let seen: std::collections::HashSet<usize> = (0..64).map(|n| fold(&format!("band-{n}"))).collect();
        assert_eq!(seen.len(), FOLDS.len(), "every fold has to come out");
    }
}
