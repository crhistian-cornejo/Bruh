//! The map of an answer over the whole window: moved with the hand, brought closer with the wheel, a pinch, the keys or two
//! clicks, with its pins and its way. Each time it comes to rest a photo of what is seen takes the place of the stretched one;
//! without the maps of the Mac it is the drawing of `map::schematic`. From here it goes to the maps of the system.
use super::{frame, map};
use crate::{feel::{Moving, smooth, tap, tint}, look::*, speech::tip::Named as _};
use bruh_core::ui::{Category, Places, Region, chart_of, directions, mercator, unmercator};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc, sync::Arc, time::Duration};

/// How far it goes, in degrees across: a corner of a street and almost the whole world.
const NEAR: f64 = 0.0015;
const FAR: f64 = 320.0;
/// The photo is this much larger than what is seen, so that a small push does not show its edge.
const SPARE: f64 = 1.25;
/// How long it rests before another photo is asked for.
const REST: Duration = Duration::from_millis(160);

/// What the camera looks at: its middle in the plane of the map (Mercator, in degrees) and how wide it is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Eye { x: f64, y: f64, wide: f64 }
impl Eye {
    fn around(points: &[(f64, f64)], (wide, high): (f32, f32), free: [f32; 4]) -> Eye {
        let (x, y, across) = map::fit(points, wide, high, free).unwrap_or((0.0, 0.0, 60.0 * (wide / high.max(1.0)) as f64));
        Eye { x, y, wide: across.clamp(NEAR, FAR) }
    }
    /// Where a point falls, from 0 to 1 across and down.
    fn place(&self, p: (f64, f64), aspect: f64) -> (f32, f32) { (((p.1 - self.x) / self.wide + 0.5) as f32, ((self.y - mercator(p.0)) / (self.wide / aspect) + 0.5) as f32) }
    /// So many times closer, with what is under `at` staying there.
    fn closer(&self, times: f64, at: (f64, f64), aspect: f64) -> Eye {
        let wide = (self.wide / times).clamp(NEAR, FAR);
        let left = self.wide - wide;
        Eye { x: self.x + (at.0 - 0.5) * left, y: self.y - (at.1 - 0.5) * left / aspect, wide }.kept()
    }
    fn kept(self) -> Eye { Eye { x: self.x.clamp(-180.0, 180.0), y: self.y.clamp(-150.0, 150.0), ..self } }
    fn region(&self, spare: f64, aspect: f64) -> Region {
        let (wide, high) = (self.wide * spare, self.wide * spare / aspect);
        let (north, south) = (unmercator(self.y + high / 2.0), unmercator(self.y - high / 2.0));
        Region { lat: (north + south) / 2.0, lon: self.x, lat_span: north - south, lon_span: wide }
    }
}
/// A photo and what it shows: two of its points, with where they fell in it.
struct Photo { image: Arc<RenderImage>, world: [(f64, f64); 2], at: [(f32, f32); 2] }

pub struct Atlas {
    data: Rc<Places>, pins: Vec<(usize, (f64, f64))>,
    focus: FocusHandle,
    chosen: Option<usize>, hot: Option<usize>, walk: bool,
    eye: Option<Eye>, shown: [Moving; 3],
    photo: Option<Photo>, asked: Option<(Eye, (f32, f32), bool)>,
    /// How many times in a row the maps did not answer.
    missed: u8, ask: Option<Task<()>>,
    drag: Option<(Point<Pixels>, Eye, bool)>,
    place: Rc<Cell<Bounds<Pixels>>>,
    /// The way that is in sight, for the camera to go and hold it once it is known.
    held: usize,
}
impl Atlas {
    pub fn new(data: Rc<Places>, chosen: Option<usize>, walk: bool, window: &mut Window, cx: &mut Context<Self>) -> Atlas {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let pins = data.places.iter().enumerate().filter_map(|(i, p)| Some((i, p.at?))).collect::<Vec<_>>();
        cx.on_release(|a, cx| if let Some(p) = a.photo.take() { cx.drop_image(p.image, None); }).detach();
        Atlas { data, chosen: chosen.or((pins.len() == 1).then(|| pins[0].0)), pins, focus, hot: None, walk, eye: None, shown: [Moving::new(0.0), Moving::new(0.0), Moving::new(1.0)], photo: None, missed: 0, asked: None, ask: None, drag: None, place: Default::default(), held: 0 }
    }
    fn aspect(&self) -> f64 { let s = self.place.get().size; (f32::from(s.width) as f64 / f32::from(s.height).max(1.0) as f64).max(0.1) }
    /// `gently` for what is asked in one go; what follows the hand goes with it.
    fn look(&mut self, to: Eye, gently: bool, cx: &mut Context<Self>) {
        self.eye = Some(to);
        // Closeness is moved by its logarithm, so that it goes at the same pace from far and from near.
        for (m, goal) in self.shown.iter_mut().zip([to.x as f32, to.y as f32, to.wide.ln() as f32]) { if gently && !cx.reduce_motion() { m.to(goal, smooth(0.35)) } else { m.jump(goal) } }
        cx.notify();
    }
    /// All of these in sight, clear of what floats over the map: the tools at the right and, below, the time of the way and what is known of the chosen one.
    fn holding(&self, points: &[(f64, f64)]) -> Eye {
        let size = self.place.get().size;
        Eye::around(points, (size.width.into(), size.height.into()), [48.0, 72.0, 40.0 + if self.data.from.is_some() { 42.0 } else { 0.0 } + if self.chosen.is_some() { 108.0 } else { 0.0 }, 48.0])
    }
    fn whole(&self) -> Vec<(f64, f64)> { self.pins.iter().map(|p| p.1).chain(self.data.from.as_ref().map(|f| f.1)).collect() }
    fn closer(&mut self, times: f64, at: Option<Point<Pixels>>, gently: bool, cx: &mut Context<Self>) {
        let (Some(eye), b) = (self.eye, self.place.get()) else { return };
        let at = at.map_or((0.5, 0.5), |p| (((p.x - b.origin.x) / b.size.width) as f64, ((p.y - b.origin.y) / b.size.height) as f64));
        self.look(eye.closer(times, at, self.aspect()), gently, cx);
    }
    fn push(&mut self, eye: Eye, dx: f32, dy: f32, gently: bool, cx: &mut Context<Self>) {
        let wide = f32::from(self.place.get().size.width).max(1.0) as f64;
        self.look(Eye { x: eye.x - dx as f64 / wide * eye.wide, y: eye.y + dy as f64 / wide * eye.wide, ..eye }.kept(), gently, cx);
    }
    fn choose(&mut self, place: Option<usize>, cx: &mut Context<Self>) {
        self.chosen = if self.chosen == place { None } else { place };
        let at = self.chosen.and_then(|i| self.data.places[i].at);
        // With a way it is the way what is looked at, and it moves by itself once it is known.
        if let (Some(at), Some(eye), None) = (at, self.eye, &self.data.from) { self.look(Eye { x: at.1, y: mercator(at.0), wide: eye.wide.min(0.03) }, true, cx); }
        self.held = 0;
        cx.notify();
    }
    fn key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let Some(eye) = self.eye else { return };
        let step = f32::from(self.place.get().size.width) * 0.2;
        match e.keystroke.key.as_str() {
            "escape" => super::close(cx),
            "+" | "=" => self.closer(1.8, None, true, cx),
            "-" => self.closer(1.0 / 1.8, None, true, cx),
            "0" => { let all = self.whole(); self.look(self.holding(&all), true, cx) }
            "left" => self.push(eye, step, 0.0, true, cx),
            "right" => self.push(eye, -step, 0.0, true, cx),
            "up" => self.push(eye, 0.0, step, true, cx),
            "down" => self.push(eye, 0.0, -step, true, cx),
            _ => return,
        }
        // Escape would put the chat away as well.
        cx.stop_propagation();
    }
    fn wheel(&mut self, e: &ScrollEvent, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let Some(eye) = self.eye else { return };
        match e.delta {
            ScrollDelta::Lines(l) => self.closer((l.y as f64 * 0.2).exp(), Some(e.position), true, cx),
            ScrollDelta::Pixels(d) if e.modifiers.control || e.modifiers.platform => self.closer((f32::from(d.y) as f64 * 0.01).exp(), Some(e.position), false, cx),
            ScrollDelta::Pixels(d) => self.push(eye, d.x.into(), d.y.into(), false, cx),
        }
    }
    /// A photo of what is seen, once it rests. The one before stays until the new one is there.
    fn shoot(&mut self, dark: bool, cx: &mut Context<Self>) {
        let (Some(eye), size) = (self.eye, self.place.get().size) else { return };
        let size = (f32::from(size.width).round(), f32::from(size.height).round());
        if cfg!(windows) || size.0 < 40.0 || self.asked == Some((eye, size, dark)) { return; }
        self.asked = Some((eye, size, dark));
        let region = eye.region(SPARE, self.aspect());
        let world = [(region.lat + region.lat_span * 0.4, region.lon - region.lon_span * 0.4), (region.lat - region.lat_span * 0.4, region.lon + region.lon_span * 0.4)];
        self.ask = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REST).await;
            let made = cx.background_executor().spawn(async move { map::fresh(region, size.0 * SPARE as f32, size.1 * SPARE as f32, dark, &world) }).await;
            let _ = this.update(cx, |a, cx| {
                let Some((image, at)) = made else {
                    // With a bad line it is asked again, a few times and each one later, or the streets would never come.
                    a.missed += 1;
                    if a.missed > 3 { return; }
                    let wait = Duration::from_secs(2u64.pow(a.missed as u32));
                    a.ask = Some(cx.spawn(async move |this, cx| { cx.background_executor().timer(wait).await; let _ = this.update(cx, |a, cx| { a.asked = None; cx.notify(); }); }));
                    return;
                };
                a.missed = 0;
                if let Some(old) = a.photo.replace(Photo { image, world, at }) { cx.drop_image(old.image, None); }
                cx.notify();
            });
        }));
    }
}

impl Render for Atlas {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = Look::of(cx);
        let dark = l.paper.l < 0.5;
        let b = self.place.get();
        let (wide, high) = (f32::from(b.size.width), f32::from(b.size.height));
        let aspect = self.aspect();
        let measure = { let (place, me) = (self.place.clone(), cx.entity()); canvas(move |b, window, cx| if place.get() != b { place.set(b); window.defer(cx, move |_, cx| me.update(cx, |_, cx| cx.notify())); }, |_, _, _, _| {}).absolute().inset_0().size_full() };
        let from = self.data.from.clone();
        let to = self.chosen.and_then(|i| self.data.places[i].at).or(self.pins.first().map(|p| p.1));
        let road = from.as_ref().zip(to).map(|(f, to)| map::road(f.1, to, self.walk, cx.entity_id(), cx));
        let line = match &road { Some(map::Road::Found { points, .. }) => points.clone(), _ => Default::default() };
        if wide > 40.0 {
            if self.eye.is_none() { let all = self.whole(); self.look(self.holding(&all), false, cx); }
            if !line.is_empty() && self.held != Rc::as_ptr(&line) as usize {
                self.held = Rc::as_ptr(&line) as usize;
                let all: Vec<_> = to.into_iter().chain(from.as_ref().map(|f| f.1)).chain(line.iter().copied()).collect();
                self.look(self.holding(&all), self.photo.is_some(), cx);
            }
        }
        let moving = self.shown.iter().any(Moving::moving);
        if moving { window.request_animation_frame(); } else if self.drag.is_none() { self.shoot(dark, cx); }
        // At rest it is the exact one: a street needs more figures than the ones that move have.
        let eye = self.eye.filter(|_| !moving).unwrap_or(Eye { x: self.shown[0].value() as f64, y: self.shown[1].value() as f64, wide: (self.shown[2].value() as f64).exp() });
        let spot = move |p: (f64, f64)| { let (x, y) = eye.place(p, aspect); (x * wide, y * high) };
        // The photo goes where its two known points fall now.
        let photo = self.photo.as_ref().map(|p| {
            let (a, z) = (spot(p.world[0]), spot(p.world[1]));
            let (w, h) = ((z.0 - a.0) / (p.at[1].0 - p.at[0].0), (z.1 - a.1) / (p.at[1].1 - p.at[0].1));
            (p.image.clone(), (a.0 - p.at[0].0 * w, a.1 - p.at[0].1 * h, w, h))
        });
        let region = eye.region(1.0, aspect);
        let trail = map::trail(self.chosen.or(self.pins.first().map(|p| p.0)).unwrap_or(0), dark);
        let way: Vec<(f32, f32)> = line.iter().map(|&p| spot(p)).collect();
        let ground = canvas(|_, _, _| (), move |b: Bounds<Pixels>, _, window, cx| window.with_content_mask(Some(ContentMask { bounds: b, ..Default::default() }), |window| {
            match &photo {
                Some((image, r)) => { window.paint_quad(fill(b, l.ink.opacity(0.05)).corner_radii(px(12.0))); let _ = window.paint_image(b, Bounds::new(b.origin + point(px(r.0), px(r.1)), size(px(r.2), px(r.3))), Corners::all(px(12.0)), image.clone(), 0, false); }
                None => map::schematic(b, region, 1.0, |p| eye.place(p, aspect), l, window, cx),
            }
            if way.len() < 2 { return; }
            for (thick, colour) in [(9.0, l.paper), (5.0, trail)] {
                let mut path = PathBuilder::stroke(px(thick));
                for (n, p) in way.iter().enumerate() { let p = b.origin + point(px(p.0), px(p.1)); if n == 0 { path.move_to(p) } else { path.line_to(p) } }
                if let Ok(path) = path.build() { window.paint_path(path, colour); }
            }
        })).absolute().inset_0().size_full();
        let inside = move |p: (f32, f32)| p.0 > -20.0 && p.1 > -20.0 && p.0 < wide + 20.0 && p.1 < high + 20.0;
        let start = from.as_ref().map(|f| (f.0.clone(), spot(f.1))).filter(|s| inside(s.1)).map(|(name, (x, y))| {
            // Its name goes to the side the way does not leave by, if it fits there.
            let left = if to.is_some_and(|to| spot(to).0 >= x) { x > 190.0 } else { x > wide - 190.0 };
            div().absolute().left(px(x - 8.0)).top(px(y - 8.0)).size(px(16.0)).rounded_full().bg(white()).border(px(4.5)).border_color(trail).shadow(vec![shadow(0.3, 3.0, 1.0)])
                .child(label(name, left, 7.0, 8.0, l))
        });
        // The chosen one is drawn over the others, and the one under the pointer over all.
        let mut order = self.pins.clone();
        order.sort_by_key(|p| (self.hot == Some(p.0), self.chosen == Some(p.0)));
        // With few, each says its name; with many, only the one that is pointed at.
        let named = self.pins.len() <= 6;
        let pins: Vec<AnyElement> = order.into_iter().map(|(i, p)| (i, spot(p))).filter(|p| inside(p.1)).map(|(i, (x, y))| {
            let (hot, chosen) = (self.hot == Some(i), self.chosen == Some(i));
            let side = crate::feel::follow(("atlas-size", i), if chosen { 32.0 } else if hot { 30.0 } else { 25.0 }, crate::feel::snappy(0.25), window, cx);
            let ring = crate::feel::follow(("atlas-ring", i), if chosen { 1.0 } else { 0.0 }, smooth(0.22), window, cx);
            let name = self.data.places[i].name.clone();
            map::pin(i, side, ring).id(("atlas-pin", i)).absolute().left(px(x - side / 2.0)).top(px(y - side / 2.0))
                .when(named || hot || chosen, |d| d.child(label(name.clone(), x > wide - 190.0, side, 3.0 + map::RING * ring, l))).role(Role::Button).aria_label(name).aria_selected(chosen)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_hover(cx.listener(move |a, on: &bool, _, cx| { let hot = if *on { Some(i) } else { a.hot.filter(|&h| h != i) }; if a.hot != hot { a.hot = hot; cx.notify(); } }))
                .on_click(cx.listener(move |a, _, _, cx| a.choose(Some(i), cx))).into_any_element()
        }).collect();
        let told = road.map(|road| {
            let words = match road { map::Road::Found { meters, seconds, .. } => map::told(meters, seconds), map::Road::Coming => t!("Buscando la ruta…").into(), map::Road::None => t!("Sin ruta").into() };
            let way = |on: bool, id: &'static str, icon: &'static str, says: &'static str| tap(id, move |p, _, _| div().size_full().flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(if on { 0.14 } else { 0.08 * p.light })).child(glyph(icon, 16.0 * p.scale, if on { l.ink } else { l.soft }))).size(px(28.0)).says(says, "").aria_label(says);
            map::plate(l).flex_none().rounded(crate::look::corner::TILE).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).h(px(34.0)).pl(px(2.0)).pr(px(13.0)).gap(px(2.0))
                .child(way(!self.walk, "atlas-car", "car", t!("En coche")).on_click(cx.listener(|a, _, _, cx| { a.walk = false; cx.notify() })))
                .child(way(self.walk, "atlas-foot", "footprints", t!("A pie")).on_click(cx.listener(|a, _, _, cx| { a.walk = true; cx.notify() })))
                .child(div().pl(px(6.0)).text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).font_features(frame::tabular()).child(words))
        });
        let about = self.chosen.map(|i| {
            let place = &self.data.places[i];
            let go = directions(place.at, &place.name, place.address.as_deref(), cfg!(windows));
            let kind = place.category.filter(|c| *c != Category::Other).map(|c| c.label().to_owned());
            map::plate(l).max_w(px(340.0)).pl(px(10.0)).pr(px(14.0)).py(px(10.0)).items_start().gap(px(9.0)).rounded(px(12.0)).child(map::mark(i, 20.0)).child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0))
                .child(div().truncate().text_size(px(13.5)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).child(place.name.clone()))
                .children([kind, place.address.clone()].into_iter().flatten().map(|t| div().text_size(px(11.5)).line_height(px(15.0)).text_color(l.soft).child(t)))
                .children(go.map(|u| div().flex().pt(px(5.0)).child(frame::action("atlas-go", "arrow.triangle.turn.up.right.diamond", t!("Cómo llegar"), cx, move |_, cx| cx.open_url(&u))))))
        });
        let zoom = |id: &'static str, icon: &'static str, says: &'static str| tap(id, move |p, _, _| map::plate(l).size(px(30.0 * p.scale)).justify_center().rounded(crate::look::corner::BUTTON).child(glyph(icon, 16.0 * p.scale, tint(l.soft, l.ink, p.light)))).size(px(30.0)).says(says, "").aria_label(says);
        let tools = div().absolute().right(px(10.0)).bottom(px(10.0)).flex().flex_col().gap(px(6.0)).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(zoom("atlas-in", "zoom-in", t!("Acercar")).on_click(cx.listener(|a, _, _, cx| a.closer(1.8, None, true, cx))))
            .child(zoom("atlas-out", "zoom-out", t!("Alejar")).on_click(cx.listener(|a, _, _, cx| a.closer(1.0 / 1.8, None, true, cx))))
            .child(zoom("atlas-all", "maximize-2", t!("Ver todo")).on_click(cx.listener(|a, _, _, cx| { let all = a.whole(); a.look(a.holding(&all), true, cx) })));
        let app = chart_of(from.as_ref().map(|f| f.1), self.chosen.or((from.is_some()).then(|| self.pins.first().map(|p| p.0)).flatten()).and_then(|i| Some((self.data.places[i].at?, self.data.places[i].name.as_str()))), self.walk, self.eye.map(|e| e.region(1.0, aspect)).unwrap_or(region), cfg!(windows));
        let title = self.data.title.clone().unwrap_or_else(|| t!("Mapa").into());
        let head = div().h(px(34.0)).flex_none().flex().items_center().gap(px(8.0))
            .child(round("atlas-back", "chevron-left", t!("Volver"), cx).on_click(|_, _, cx| super::close(cx)))
            .child(div().flex_1().min_w_0().truncate().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child(title))
            .child(frame::action("atlas-app", "external-link", maps(), cx, move |_, cx| cx.open_url(&app)));
        let stage = div().id("atlas-map").relative().flex_1().min_h_0().rounded(px(12.0)).overflow_hidden().cursor(if self.drag.is_some() { CursorStyle::ClosedHand } else { CursorStyle::OpenHand })
            .child(measure).child(ground).child(div().absolute().inset_0().rounded(px(12.0)).border_1().border_color(l.ink.opacity(0.08)))
            .children(start).children(pins).child(tools)
            .child(div().absolute().left(px(10.0)).bottom(px(10.0)).right(px(56.0)).flex().flex_col().items_start().gap(px(8.0)).children(told).children(about))
            .on_mouse_down(MouseButton::Left, cx.listener(|a, e: &MouseDownEvent, _, cx| {
                if e.click_count == 2 { return a.closer(2.2, Some(e.position), true, cx); }
                if let Some(eye) = a.eye { a.drag = Some((e.position, eye, false)); cx.notify(); }
            }))
            .on_mouse_move(cx.listener(|a, e: &MouseMoveEvent, _, cx| {
                let Some((from, eye, moved)) = a.drag else { return };
                // Let go out of the window.
                if e.pressed_button != Some(MouseButton::Left) { a.drag = None; return cx.notify(); }
                let (dx, dy) = (f32::from(e.position.x - from.x), f32::from(e.position.y - from.y));
                if !moved && dx.hypot(dy) < 4.0 { return; }
                a.drag = Some((from, eye, true));
                a.push(eye, dx, dy, false, cx);
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|a, _: &MouseUpEvent, _, cx| { a.drag = None; cx.notify(); }))
            .on_scroll(cx.listener(|a, e: &ScrollEvent, _, cx| a.wheel(e, cx)))
            .on_pinch(cx.listener(|a, e: &PinchEvent, _, cx| { a.closer(1.0 + e.delta as f64, Some(e.position), false, cx); cx.stop_propagation(); }));
        let (rim, corner) = super::silhouette(cx);
        let page = div().id("atlas").track_focus(&self.focus).absolute().inset(px(rim)).rounded(px(corner)).occlude().bg(l.paper).text_color(l.ink).pt(px(if corner > 0.0 { 14.0 } else { 40.0 })).px(px(14.0)).pb(px(14.0)).flex().flex_col().gap(px(8.0))
            .when(corner > 0.0, |d| d.border_1().border_color(white().opacity(if l.ink.l > 0.5 { 0.15 } else { 0.6 })))
            .on_key_down(cx.listener(|a, e, _, cx| a.key(e, cx)))
            .child(head).child(stage);
        if cx.reduce_motion() { return page.into_any_element(); }
        page.with_animation("atlas-in-page", Animation::new(Duration::from_millis(160)).with_easing(crate::feel::ease_out), |e, t| e.opacity(t)).into_any_element()
    }
}
/// What the button that leaves for the maps of the system says.
pub fn maps() -> &'static str { if cfg!(windows) { t!("Abrir en Google Maps") } else { t!("Abrir en Mapas") } }
/// The name of a point, at the side where it fits: how large the inside of its mark is, and how far from there.
fn label(name: String, left: bool, inside: f32, gap: f32, l: Look) -> Div {
    div().absolute().top(px(inside / 2.0 - 10.0)).map(|d| if left { d.right(px(inside + gap)) } else { d.left(px(inside + gap)) }).h(px(20.0)).max_w(px(170.0)).px(px(7.0)).flex().items_center().rounded(crate::look::corner::SMALL).bg(l.paper.opacity(0.92)).text_color(l.ink)
        .text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).child(div().truncate().child(name))
}

#[cfg(test)]
mod tests {
    use super::Eye;
    #[test]
    fn what_is_under_the_pointer_stays_there() {
        let eye = Eye { x: -77.0, y: -12.0, wide: 0.4 };
        let (p, aspect) = ((-12.05, -77.1), 1.6);
        let at = eye.place(p, aspect);
        let near = eye.closer(3.0, (at.0 as f64, at.1 as f64), aspect);
        let then = near.place(p, aspect);
        assert!((at.0 - then.0).abs() < 1e-3 && (at.1 - then.1).abs() < 1e-3 && (near.wide - 0.4 / 3.0).abs() < 1e-9);
        assert_eq!(eye.closer(1e9, (0.5, 0.5), aspect).wide, super::NEAR);
    }
    #[test]
    fn its_region_is_what_it_sees() {
        let eye = Eye::around(&[(-12.0, -77.0), (-12.2, -76.9)], (600.0, 400.0), [48.0, 72.0, 56.0, 56.0]);
        let r = eye.region(1.0, 1.5);
        let corner = eye.place((r.lat + r.lat_span / 2.0, r.lon - r.lon_span / 2.0), 1.5);
        assert!(corner.0.abs() < 1e-4 && corner.1.abs() < 1e-4);
    }
}
