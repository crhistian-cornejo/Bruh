//! A PDF beside the chat: its pages one under another, drawn only when they are about to be seen, and what is looked for in it
//! marked on them.
use super::{find::{self, Find, Finder, Target, marker}, reading::{self, Live}};
use crate::{look::*, sides::action, speech::{PDF, Picked}};
use gpui_component::Sizable as _;
use bruh_papers::pdf::{Hit, Paper, Spot};
use gpui::{prelude::*, *};
use gpui_component::input::{Input, InputEvent, InputState};
use std::{collections::HashMap, path::PathBuf, rc::Rc, sync::Arc, time::{Duration, Instant}};

const AIR: f32 = 12.0;
/// The most places that are marked.
const MOST: usize = 500;
/// How many pages stay drawn at each side of what is seen.
const NEAR: usize = 2;

pub struct PaperView {
    paper: Arc<Paper>, speaks: Option<bool>, scroll: ScrollHandle, zoom: f32,
    /// Each page with the width it was drawn at.
    drawn: HashMap<usize, (u32, Arc<RenderImage>)>, drawing: bool, failed: Vec<usize>,
    find: Option<Find>, hits: Rc<Vec<Hit>>, list: UniformListScrollHandle,
    /// Where it has to go once its size is known: the page and how far down it, in points.
    goal: Option<(usize, f32)>, wants: Option<Target>, asked: Option<usize>,
    number: Option<(Entity<InputState>, Subscription)>, seen: usize,
    /// What the model is doing with it, and the way to where it goes: since when and from where.
    pub(super) live: Live, way: Option<(Instant, f32)>, to: f32, smooth: bool,
    /// Its name among what can be selected, and where it is on the disk.
    key: SharedString, path: PathBuf,
    /// The pages whose words are known, or are being read: the pointer only asks for those.
    heard: HashMap<usize, bool>,
}
impl PaperView {
    pub fn new(paper: Arc<Paper>, path: PathBuf, target: Target, cx: &mut Context<Self>) -> PaperView {
        cx.on_release(|v, cx| for (_, (_, image)) in v.drawn.drain() { cx.drop_image(image, None); }).detach();
        let listen = paper.clone();
        cx.spawn(async move |this, cx| {
            let speaks = cx.background_executor().spawn(async move { listen.speaks() }).await;
            let _ = this.update(cx, |v, cx| { v.speaks = Some(speaks); cx.notify(); });
        }).detach();
        PaperView { paper, speaks: None, scroll: ScrollHandle::new(), zoom: 1.0, drawn: HashMap::new(), drawing: false, failed: vec![], find: None, hits: Rc::default(), list: Default::default(), goal: None, wants: Some(target), asked: None, number: None, seen: 0, live: Live::default(), way: None, to: 0.0, smooth: false, key: format!("{PDF}{}", path.display()).into(), path, heard: HashMap::new() }
    }
    pub fn aim(&mut self, target: Target, cx: &mut Context<Self>) { if !target.is_empty() { self.wants = Some(target); cx.notify(); } }
    pub(super) fn paper(&self) -> Arc<Paper> { self.paper.clone() }
    pub(super) fn seen(&self) -> usize { self.seen }
    /// Goes there walking, unless it is asked not to move.
    pub(super) fn glide(&mut self, page: usize, down: f32, cx: &mut Context<Self>) { self.goal = Some((page.min(self.paper.len() - 1), down)); self.smooth = true; cx.notify(); }
    fn turn_to(&mut self, page: usize, cx: &mut Context<Self>) { self.goal = Some((page.min(self.paper.len() - 1), 0.0)); cx.notify(); }
    fn grow(&mut self, by: f32, cx: &mut Context<Self>) {
        let zoom = (self.zoom * by).clamp(0.5, 5.0);
        // What is in the middle stays there.
        let (at, room) = (self.scroll.offset(), self.scroll.bounds().size);
        let k = zoom / self.zoom;
        let keep = |at: Pixels, room: Pixels| px((f32::from(at) - f32::from(room) / 2.0) * k + f32::from(room) / 2.0);
        self.zoom = zoom;
        self.scroll.set_offset(point(keep(at.x, room.width).min(px(0.0)), keep(at.y, room.height).min(px(0.0))));
        cx.notify();
    }
    /// The nearest page that is still to be drawn, one at a time. While the panel is being pulled it waits for it to stop.
    fn draw(&mut self, first: usize, last: usize, scale: f32, window: &mut Window, cx: &mut Context<Self>) {
        let (low, high) = (first.saturating_sub(NEAR), (last + NEAR).min(self.paper.len() - 1));
        let gone: Vec<usize> = self.drawn.keys().copied().filter(|p| *p < low || *p > high).collect();
        for page in gone { if let Some((_, image)) = self.drawn.remove(&page) { cx.drop_image(image, Some(window)); } }
        if self.drawing { return; }
        let wide = |v: &Self, page: usize| (v.paper.sizes()[page].0 * scale).round().max(1.0) as u32;
        let next = (first..=last).chain(last + 1..=high).chain((low..first).rev()).find(|p| !self.failed.contains(p) && self.drawn.get(p).is_none_or(|d| d.0 != wide(self, *p)));
        let Some(page) = next else { return };
        let (width, paper, again) = (wide(self, page), self.paper.clone(), self.drawn.contains_key(&page));
        self.drawing = true;
        cx.spawn(async move |this, cx| {
            if again { cx.background_executor().timer(Duration::from_millis(160)).await; }
            let made = cx.background_executor().spawn(async move {
                let mut p = paper.draw(page, width as f32)?;
                for c in p.rgba.chunks_exact_mut(4) { c.swap(0, 2); }
                Some(Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(p.width, p.height, p.rgba)?)])))
            }).await;
            let _ = this.update(cx, |v, cx| {
                v.drawing = false;
                v.listen(page, cx);
                match made { Some(image) => if let Some((_, old)) = v.drawn.insert(page, (width, image)) { cx.drop_image(old, None); }, None => v.failed.push(page) }
                cx.notify();
            });
        }).detach();
    }
    /// Reads the words of a page away from the window, once it is drawn: what is seen comes first.
    fn listen(&mut self, page: usize, cx: &mut Context<Self>) {
        if self.heard.contains_key(&page) { return; }
        self.heard.insert(page, false);
        let paper = self.paper.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().spawn(async move { paper.words(page); }).await;
            let _ = this.update(cx, |v, cx| { v.heard.insert(page, true); cx.notify(); });
        }).detach();
    }
    /// What the pointer does over the pages: a passage of them is selected as one of an answer, and the same card asks about it.
    fn select(&self, laid: Rc<Laid>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pick = cx.try_global::<Picked>()?.0.clone();
        let (paper, key, path, scroll, view) = (self.paper.clone(), self.key.clone(), self.path.clone(), self.scroll.clone(), cx.entity_id());
        // Over the words the pointer is the one of text. Only of the pages already heard: the others would stop the window.
        let lines: Vec<Bounds<Pixels>> = laid.pages.iter().filter(|p| self.heard.get(&p.0) == Some(&true)).flat_map(|(page, left, top)| {
            let (words, k, left, top) = (self.paper.words(*page), laid.scale, *left, *top);
            words.spots(0..words.text.len()).into_iter().map(move |s| Bounds::new(point(px(left + s.x * k), px(top + s.y * k)), size(px(s.w * k), px(s.h * k)))).collect::<Vec<_>>()
        }).collect();
        let scrolled = self.scroll.clone();
        Some(canvas(move |b, window, _| (window.insert_hitbox(b, HitboxBehavior::Normal), lines.iter().map(|s| window.insert_hitbox(Bounds::new(b.origin + scrolled.offset() + s.origin, s.size).intersect(&b), HitboxBehavior::Normal)).collect::<Vec<_>>()), move |b, (hitbox, lines), window, _| {
            // The page under a point, or the nearest of the ones in sight, and the letter there.
            let heard = paper.clone();
            let find = move |p: Point<Pixels>| {
                let at = p - b.origin - scroll.offset();
                let (x, y) = (f32::from(at.x), f32::from(at.y));
                let (page, left, top) = laid.pages.iter().copied().take_while(|q| q.2 <= y).last().or(laid.pages.first().copied())?;
                let words = heard.words(page);
                let (ix, over) = words.near((x - left) / laid.scale, (y - top) / laid.scale)?;
                Some((page, ix, over, words))
            };
            let find = Rc::new(find);
            for line in &lines { window.set_cursor_style(CursorStyle::IBeam, line); }
            let (down, up, moved) = ((pick.clone(), key.clone(), find.clone()), (pick.clone(), key.clone(), path.clone()), (pick.clone(), key.clone(), find, paper));
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || e.button != MouseButton::Left || !hitbox.is_hovered(window) { return; }
                let (pick, key, find) = &down;
                // On the margin it only lets go of what was selected.
                match find(e.position).filter(|f| f.2) { Some((page, ix, _, words)) => pick.update(cx, |p, _| p.begin(key.clone(), page, ix, e.click_count.min(2), &words.text)), None => pick.update(cx, |p, _| if p.key == *key { p.clear() }) }
                cx.notify(view);
            });
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture || e.pressed_button != Some(MouseButton::Left) { return; }
                let (pick, key, find, paper) = &moved;
                if !pick.read(cx).dragging || pick.read(cx).key != *key { return; }
                let Some((page, ix, ..)) = find(e.position) else { return };
                // The pages between them may have gone by without the pointer being on them.
                let from = pick.read(cx).anchor.0;
                let between: Vec<_> = (from.min(page)..=from.max(page)).map(|n| (n, paper.words(n))).collect();
                pick.update(cx, |p, _| { for (n, words) in between { p.keep(n, &words.text); } p.head = (page, ix); });
                cx.notify(view);
            });
            window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture || e.button != MouseButton::Left { return; }
                let (pick, key, path) = &up;
                let p = pick.read(cx);
                if !p.dragging || p.key != *key { return; }
                let card = p.selected().is_some_and(|t| t.chars().count() > 1).then_some(e.position);
                // Its whole path goes to the model, which then has nothing to look for; what is seen is its name and its page.
                let author = format!("{}, p. {}", path.display(), p.anchor.min(p.head).0 + 1);
                pick.update(cx, |p, _| { p.dragging = false; p.popup = card; p.authors.insert(key.clone(), author); });
                cx.notify(view);
            });
        }).absolute().inset_0().into_any_element())
    }
}
/// Where the pages in sight are in what scrolls, from the top: which, its left side and its top. And how large a point is.
struct Laid { scale: f32, pages: Vec<(usize, f32, f32)> }
impl Finder for PaperView {
    fn find(&mut self) -> &mut Find { self.find.as_mut().expect("made when it is first drawn") }
    fn look(&mut self, what: String, turn: u64, cx: &mut Context<Self>) {
        let paper = self.paper.clone();
        cx.spawn(async move |this, cx| {
            let hits = cx.background_executor().spawn(async move { paper.find(&what, MOST) }).await;
            let _ = this.update(cx, |v, cx| {
                if !v.find().done(turn, hits.len()) { return; }
                // A citation names its page; what is looked for by hand begins where one is reading.
                let from = v.asked.take();
                let at = hits.iter().position(|h| h.page >= from.unwrap_or(v.seen)).filter(|at| from.is_none_or(|p| hits[*at].page == p)).unwrap_or(0);
                v.hits = Rc::new(hits);
                v.find().at = at;
                if from.is_none_or(|p| v.hits.get(at).is_some_and(|h| h.page == p)) { v.go(at, cx); }
                cx.notify();
            });
        }).detach();
    }
    fn go(&mut self, at: usize, _: &mut Context<Self>) {
        let Some(hit) = self.hits.get(at) else { return };
        self.goal = Some((hit.page, hit.spots.first().map_or(0.0, |s| s.y).max(0.01)));
        self.list.scroll_to_item(at, ScrollStrategy::Center);
    }
}
impl Render for PaperView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = Look::of(cx);
        if self.find.is_none() {
            self.find = Some(Find::new(mark!("Buscar en el documento"), window, cx));
            let input = cx.new(|cx| InputState::new(window, cx).default_value("1"));
            let sub = cx.subscribe_in(&input, window, |v: &mut Self, input, e: &InputEvent, window, cx| match e {
                InputEvent::PressEnter { .. } | InputEvent::Blur => {
                    if let Ok(page) = input.read(cx).value().trim().parse::<usize>() && page > 0 && page != v.seen + 1 { v.turn_to(page - 1, cx); }
                    let now = (v.seen + 1).to_string();
                    if matches!(e, InputEvent::Blur) { input.update(cx, |i, cx| i.set_value(now, window, cx)); }
                }
                _ => {}
            });
            self.number = Some((input, sub));
        }
        if let Some(target) = self.wants.take() {
            self.asked = target.page.map(|p| (p - 1).min(self.paper.len() - 1));
            if let Some(page) = self.asked { self.goal = Some((page, 0.0)); }
            if target.find.is_empty() { self.asked = None; } else { find::seek(self, &target.find, window, cx); }
        }
        let still = cx.reduce_motion();
        let room = self.scroll.bounds().size;
        let (rw, rh) = (f32::from(room.width), f32::from(room.height));
        let sizes = self.paper.sizes();
        let widest = sizes.iter().map(|s| s.0).fold(1.0, f32::max);
        // Until the first drawing its place is not known: the next one has it.
        if rw < 1.0 { cx.on_next_frame(window, |_, _, cx| cx.notify()); }
        let scale = ((rw - AIR * 2.0).min(980.0) * self.zoom / widest).max(0.05);
        let mut y = AIR;
        let tops: Vec<f32> = sizes.iter().map(|s| { let at = y; y += (s.1 * scale).round() + AIR; at }).collect();
        // The bar of the page floats over the last one.
        let (total, wide) = (y + 40.0, (widest * scale + AIR * 2.0).max(rw));
        if rw >= 1.0 && let Some((page, down)) = self.goal.take() {
            let y = tops[page] + if down > 0.0 { down * scale - rh * 0.32 } else { -AIR };
            let x = if self.zoom > 1.0 { self.scroll.offset().x } else { px(0.0) };
            let y = y.clamp(0.0, (total - rh).max(0.0));
            let now = -f32::from(self.scroll.offset().y);
            if std::mem::take(&mut self.smooth) && !still && (y - now).abs() > 1.0 {
                // From far away it starts near, so that a long document is not run through.
                let from = y + (now - y).clamp(-rh * 1.2, rh * 1.2);
                self.way = Some((Instant::now(), from));
                self.to = y;
                self.scroll.set_offset(point(x, px(-from)));
            } else { self.way = None; self.scroll.set_offset(point(x, px(-y))); }
        }
        if let Some((since, from)) = self.way {
            let t = (since.elapsed().as_secs_f32() / 0.45).min(1.0);
            let k = 1.0 - (1.0 - t).powi(3);
            self.scroll.set_offset(point(self.scroll.offset().x, px(-(from + (self.to - from) * k))));
            if t >= 1.0 { self.way = None; }
            window.request_animation_frame();
        }
        if self.beat(still, cx) { if still { let again = cx.entity().downgrade(); cx.spawn(async move |_, cx| { cx.background_executor().timer(Duration::from_millis(500)).await; let _ = again.update(cx, |_, cx| cx.notify()); }).detach(); } else { window.request_animation_frame(); } }
        let (light, colour) = (self.live.light(), reading::colour(cx));
        let top = -f32::from(self.scroll.offset().y);
        let first = tops.partition_point(|t| *t <= top).saturating_sub(1);
        let last = tops.partition_point(|t| *t < top + rh).saturating_sub(1).max(first);
        let seen = tops.partition_point(|t| *t <= top + rh * 0.4).saturating_sub(1);
        let number = self.number.as_ref().expect("made above").0.clone();
        if seen != self.seen && !number.read(cx).focus_handle(cx).is_focused(window) { number.update(cx, |i, cx| i.set_value((seen + 1).to_string(), window, cx)); }
        self.seen = seen;
        if rw >= 1.0 { self.draw(first, last, scale * window.scale_factor(), window, cx); }
        let now = self.find().at;
        let mut pages = vec![];
        let mut laid = Laid { scale, pages: vec![] };
        let chosen = cx.try_global::<Picked>().map(|p| p.0.read(cx)).filter(|p| p.key == self.key);
        if rw >= 1.0 { for page in first..=last {
            let (w, h) = ((self.paper.sizes()[page].0 * scale).round(), (self.paper.sizes()[page].1 * scale).round());
            let left = ((wide - w) / 2.0).max(AIR);
            laid.pages.push((page, left, tops[page]));
            let taken: Vec<Spot> = chosen.map(|p| { let words = self.paper.words(page); words.spots(p.range(&self.key, page, words.text.len())) }).unwrap_or_default();
            let from = self.hits.partition_point(|h| h.page < page);
            let marks = self.hits[from..].iter().enumerate().take_while(|(_, h)| h.page == page).flat_map(|(n, h)| h.spots.iter().map(move |s| (*s, from + n == now))).map(|(s, now): (Spot, bool)| {
                div().absolute().left(px(s.x * scale - 1.5)).top(px(s.y * scale - 1.0)).w(px(s.w * scale + 3.0)).h(px(s.h * scale + 2.0)).rounded(px(3.0)).bg(marker(now)).when(now, |d| d.border_1().border_color(hsla(0.085, 1.0, 0.45, 0.9)))
            }).collect::<Vec<_>>();
            let spot = |s: &Spot, fill: Hsla| div().absolute().left(px(s.x * scale - 2.0)).top(px(s.y * scale - 1.0)).w(px(s.w * scale + 4.0)).h(px(s.h * scale + 2.0)).rounded(px(3.0)).bg(fill);
            // What it looks for lights up as the light goes over it; what it cites stays.
            let mut live: Vec<Div> = self.live.found.iter().filter(|h| h.page == page).flat_map(|h| h.spots.iter()).map(|s| {
                let near = light.as_ref().filter(|l| l.page == page).map_or(0.0, |l| if still { l.strong } else { l.strong * (1.0 - ((s.y + s.h / 2.0) * scale / h - l.down).abs() * 5.0).max(0.25) });
                spot(s, colour.opacity(0.34 * near))
            }).collect();
            for (n, hit) in self.live.cited.iter().enumerate().filter(|(_, h)| h.page == page) { let glow = if still { 0.0 } else { self.live.glow(n) }; live.extend(hit.spots.iter().map(|s| spot(s, colour.opacity(0.16 + 0.32 * glow)).border_b_1().border_color(colour.opacity(0.7)))); }
            live.extend(taken.iter().map(|s| spot(s, colour.opacity(0.24)).rounded(px(2.0))));
            let over = light.as_ref().filter(|l| l.page == page).map(|l| reading::band(l, colour, still));
            pages.push(div().absolute().left(px(left)).top(px(tops[page])).w(px(w)).h(px(h)).bg(white()).shadow(vec![BoxShadow { color: black().opacity(0.16), offset: point(px(0.0), px(1.0)), blur_radius: px(5.0), spread_radius: px(0.0), inset: false }])
                .children(self.drawn.get(&page).map(|d| img(ImageSource::Render(d.1.clone())).size_full().object_fit(ObjectFit::Fill)))
                .when(self.failed.contains(&page), |d| d.child(div().size_full().flex().items_center().justify_center().text_size(px(12.0)).text_color(black().opacity(0.5)).child(t!("No pude dibujar esta página"))))
                .children(live).children(marks).children(over));
        } }
        let select = self.select(Rc::new(laid), cx);
        let count = self.paper.len();
        if let Some(f) = &mut self.find { f.follow(window, cx); }
        let f = self.find.as_ref().expect("made above");
        let (open, some) = (f.open && f.count > 0, f.count);
        let silent = self.speaks == Some(false);
        let head = div().flex_none().px(px(10.0)).pb(px(8.0)).flex().flex_col().gap(px(6.0))
            .map(|d| if silent { d.child(div().h(px(34.0)).px(px(11.0)).flex().items_center().gap(px(7.0)).rounded(px(10.0)).bg(l.ink.opacity(0.055)).text_size(px(12.0)).text_color(l.soft).child(glyph("search", 14.0, l.faint)).child(div().min_w_0().truncate().child(t!("Es escaneado: sus páginas son imágenes sin texto que buscar")))) } else { d.child(find::bar(f, MOST, cx)) })
            .when(open, |d| {
                let hits = self.hits.clone();
                d.child(uniform_list("hits", some, cx.processor(move |_, range: std::ops::Range<usize>, _, cx| range.map(|n| { let h = &hits[n]; find::result(n, tf!("p. {}", h.page + 1), h.around.clone(), h.at.clone(), n == now, 40.0, cx) }).collect::<Vec<_>>())).track_scroll(&self.list).h(px((some as f32 * 30.0).min(180.0))))
            });
        let says = self.live.page().map(|p| div().h(px(26.0)).px(px(11.0)).flex().items_center().rounded_full().bg(l.card.opacity(0.97)).border(px(0.5)).border_color(l.line).shadow(vec![crate::look::shadow(0.18, 10.0, 3.0)]).text_size(px(11.5)).child(crate::scenery::loops::shimmer("paper-reading", tf!("Leyendo la página {}", p + 1))));
        let pill = div().absolute().bottom(px(12.0)).left_0().right_0().flex().flex_col().items_center().gap(px(6.0)).children(says).child(
            div().occlude().h(px(34.0)).px(px(4.0)).flex().items_center().gap(px(2.0)).rounded_full().bg(l.card.opacity(0.97)).border(px(0.5)).border_color(l.line).shadow(vec![crate::look::shadow(0.18, 10.0, 3.0)]).text_size(px(12.0)).text_color(l.ink)
                .child(action("paper-less", "zoom-out", t!("Alejar"), false, cx).size(px(26.0)).on_click(cx.listener(|v, _, _, cx| v.grow(1.0 / 1.25, cx))))
                .child(div().w(px(8.0 + 8.0 * count.to_string().len() as f32)).child(Input::new(&number).appearance(false).xsmall().px_0().text_size(px(12.0)).text_align(TextAlign::Right)))
                .child(div().flex_none().px(px(3.0)).text_color(l.soft).child(tf!("de {count}", count = count)))
                .child(action("paper-more", "zoom-in", t!("Acercar"), false, cx).size(px(26.0)).on_click(cx.listener(|v, _, _, cx| v.grow(1.25, cx)))));
        div().size_full().flex().flex_col().pt(px(2.0)).text_color(l.ink).child(head)
            .child(div().relative().flex_1().min_h_0().border_t_1().border_color(l.ink.opacity(0.06))
                .child(div().id("paper").size_full().overflow_scroll().track_scroll(&self.scroll)
                    .on_scroll(cx.listener(|v, e: &ScrollEvent, window, cx| {
                        // Pinching comes as a wheel with ⌘ from most mice, and as itself from the trackpad.
                        if e.modifiers.secondary(cx) { let by = f32::from(e.delta.pixel_delta(px(16.0)).y); v.grow((1.0 + by * 0.004).clamp(0.8, 1.25), cx); cx.stop_propagation(); window.prevent_default(); } else { (v.live.hands, v.way) = (true, None); cx.notify(); }
                    }))
                    .child(div().relative().w(px(wide)).h(px(total)).children(pages)))
                .children(select).child(pill))
    }
}
