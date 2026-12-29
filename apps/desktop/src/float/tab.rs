//! The tab at the edge of the screen while he is put away: eyes, the light of the song in a grain of dots, the characters that
//! fall while there is work and the dot of something new. SideTab.swift and TabStage.swift.
use super::{hub::*, native, person::{run_later, run_later_in}, place::*, pulse::{self, Art, Pulse}};
use crate::feel::{Moving, ease_in_out, spring};
use bruh_figure::LOOKS;
use gpui::{prelude::*, *};
use std::{sync::Arc, time::{Duration, Instant}};

pub struct Tab {
    pub shown: Option<Shown<TabView>>, pub at: Rect, pub out: bool, pub hover: bool, pub news: bool,
    drag: Option<((f32, f32), bool)>,
    wide: Moving, tall: Moving, face: Moving, eye_w: Moving, eye_h: Moving, seen: Moving,
    pulse: Pulse, since: Instant, wink: Instant, leaving: Option<Instant>,
    pub picture: Option<Arc<RenderImage>>, drawn: Option<Art>, pub falling: Option<u64>,
}
impl Tab {
    fn new(at: Rect) -> Tab {
        let m = Moving::new;
        let now = Instant::now();
        Tab { shown: None, at, out: false, hover: false, news: false, drag: None, wide: m(1.0), tall: m(46.0), face: m(0.5), eye_w: m(7.5), eye_h: m(10.0), seen: m(0.0), pulse: Pulse::default(), since: now, wink: now + Duration::from_millis(4300), leaving: None, picture: None, drawn: None, falling: None }
    }
    /// The springs to where its state puts it.
    fn aim(&mut self, still: bool, busy: bool) {
        let (wide, tall) = pulse::size(self.out, self.hover);
        let how = if still { spring(0.12, 0.0) } else { spring(0.40, 0.32) };
        for (value, goal) in [(&mut self.wide, wide), (&mut self.tall, tall), (&mut self.face, wide / 2.0), (&mut self.eye_w, if self.hover { 10.0 } else { 7.5 }), (&mut self.eye_h, if self.hover { 13.0 } else { 10.0 })] {
            if value.goal() != goal { value.to(goal, how); }
        }
        let seen = if self.out && !(busy && !self.hover) { 1.0 } else { 0.0 };
        if self.seen.goal() != seen { self.seen.ease(seen, 0.25, ease_in_out); }
    }
    /// It comes out or folds.
    pub fn travels(&self) -> bool { self.moving() || self.leaving.is_some() }
    fn moving(&self) -> bool { [&self.wide, &self.tall, &self.face, &self.eye_w, &self.eye_h, &self.seen].iter().any(|m| m.moving()) }
}

impl Hub {
    /// Puts the tab at its place, folded, ready to come out.
    pub fn show_tab(&mut self, cx: &mut Context<Self>) {
        let at = self.c.tab.frame(self.screen);
        if let Some(tab) = &mut self.tab {
            (tab.at, tab.leaving) = (at, None);
            if let Some(s) = &tab.shown { self.ops.push(Op::Place(s.native, at)); }
            return;
        }
        self.tab = Some(Tab::new(at));
        let u = self.screen.unit;
        self.open(TABS, at, (at.w / u, at.h / u), 0, |hub, _, cx| cx.new(|cx| { let watch = cx.observe(&hub, |_, _, cx| cx.notify()); TabView { hub, held: None, _watch: watch } }), |h, shown, _| {
            if let Some(tab) = &mut h.tab { run_later(vec![Op::Place(shown.native, tab.at)]); tab.shown = Some(shown); tab.drawn = None; }
        }, cx);
    }
    pub fn come(&mut self) { if let Some(tab) = &mut self.tab { (tab.out, tab.leaving, tab.wink) = (true, None, Instant::now() + Duration::from_millis(4300)); } }
    /// Folds back into the edge and then goes.
    pub fn tab_leave(&mut self) { if let Some(tab) = &mut self.tab { (tab.out, tab.hover, tab.news, tab.leaving) = (false, false, false, Some(Instant::now())); } }
    pub fn drop_tab(&mut self, cx: &mut Context<Self>) { self.rounds[TABS] += 1; if let Some(w) = self.tab.take().and_then(|t| t.shown) { shut(w.window, cx) } }
    pub fn news(&mut self, on: bool, cx: &mut Context<Self>) { if let Some(tab) = &mut self.tab { if tab.news != on { tab.news = on; cx.notify(); } } }
    pub fn tab_press(&mut self) { if let Some(tab) = &mut self.tab { if tab.out { tab.drag = Some((native::pointer(), false)); } } }
    /// A click brings him back; a drag leaves the tab on the closest edge.
    pub fn tab_release(&mut self, cx: &mut Context<Self>) {
        let Some((_, moved)) = self.tab.as_mut().and_then(|t| t.drag.take()) else { return };
        if moved { self.save(); } else { self.reveal(cx); }
        let ops = std::mem::take(&mut self.ops);
        run_later_in(ops, cx);
        cx.notify();
    }
    /// The colours of the light: his mood's, his palette's or plain grey.
    fn tab_colours(&self) -> Vec<[f32; 3]> {
        if self.c.mono { return vec![[1.0; 3], [0.55; 3], [0.85; 3]]; }
        let palette = if self.c.adaptive { self.pose(0.0).palette } else { LOOKS[self.c.palette] };
        palette.iter().map(|c| [c[0], c[1], c[2]]).collect()
    }
    pub fn tick_tab(&mut self, pointer: (f32, f32), held: bool, cx: &mut Context<Self>) -> bool {
        if self.tab.is_none() { return false; }
        if self.tab.as_ref().is_some_and(|t| t.leaving.is_some_and(|since| since.elapsed() > Duration::from_millis(350))) { self.drop_tab(cx); return false; }
        if self.tab.as_ref().is_some_and(|t| t.drag.is_some()) && !held { self.tab_release(cx); }
        let (still, busy, menu) = (self.still, self.work.working, self.menu.is_some());
        let colours = self.tab_colours();
        let screen_at = self.screen_of(pointer);
        let (rhythm, intensity) = (self.rhythm.clone(), self.intensity as f64);
        let Some(tab) = &mut self.tab else { return false };
        // Dragged along the edges.
        if let Some((from, moved)) = &mut tab.drag {
            *moved |= (pointer.0 - from.0).hypot(pointer.1 - from.1) >= 5.0 * screen_at.unit;
            if *moved {
                self.screen = screen_at;
                self.c.tab = TabSpot::near(pointer, screen_at);
                let at = self.c.tab.frame(screen_at);
                if at != tab.at { tab.at = at; if let Some(s) = &tab.shown { self.ops.push(Op::Place(s.native, at)); } }
            }
        }
        let u = self.screen.unit;
        let hover = tab.out && !menu && self.forced_hover.unwrap_or(tab.at.has(pointer) || tab.drag.is_some());
        let mut changed = hover != tab.hover;
        tab.hover = hover;
        tab.aim(still, busy);
        let (wide, tall) = (tab.wide.value(), tab.tall.value());
        // Only the black takes clicks.
        let p = ((pointer.0 - tab.at.x) / u, (pointer.1 - tab.at.y) / u - (TAB.1 - tall) / 2.0);
        let near = if self.c.tab.left { p.0 } else { TAB.0 - p.0 };
        let inside = near >= 0.0 && near < pulse::reach(p.1, wide, tall);
        if let Some(s) = &mut tab.shown { s.pass(!inside && tab.drag.is_none(), &mut self.ops); }
        let now = Instant::now();
        tab.pulse.tick(&rhythm, intensity, (now - tab.since).as_secs_f64());
        if !still && tab.out && now >= tab.wink + Duration::from_millis(240) { tab.wink = now + Duration::from_millis(4300 - 240); }
        let open = if still || now < tab.wink { 1.0 } else { pulse::blink((now - tab.wink).as_secs_f32()) };
        let p = &tab.pulse;
        let (beat, sway) = if still { (0.0, 0.0) } else { (p.beat as f32, p.sway as f32) };
        let light = if tab.out { (p.presence * (0.42 + 0.28 * p.level + 0.6 * beat as f64)).min(1.0) as f32 } else { 0.0 };
        let time = if still { 0.0 } else { (now - tab.since).as_secs_f64() };
        let art = Art {
            left: self.c.tab.left, wide, tall, face: tab.face.value(), eye: (tab.eye_w.value(), tab.eye_h.value()), eyes: tab.seen.value().clamp(0.0, 1.0),
            push: (beat * 0.8, -sway * 1.7), swell: 1.0 + beat * 0.1, open, light, heart: wide / 2.0,
            blobs: if light > 0.002 { pulse::blobs(p, beat as f64, sway as f64, still, wide, tall, TAB.1 / 2.0) } else { [(0.0, 0.0, 1.0); 3] },
            tones: if light > 0.002 { pulse::tones(&colours, (time * 10.0).floor() / 10.0) } else { [[1.0; 3]; 3] },
            drift: if light > 0.002 && !still { ((time * 16.0).floor() / 16.0) as f32 } else { 0.0 },
        };
        let falling = (busy && !tab.hover && tab.out).then(|| (now - tab.since).as_millis() as u64 / if still { 60_000 } else { 140 });
        if falling != tab.falling { tab.falling = falling; changed = true; }
        if tab.drawn.as_ref() != Some(&art) {
            let scale = tab.shown.as_ref().map(|s| s.scale).unwrap_or(2.0);
            let (pixels, w, h) = pulse::paint(&art, TAB, scale);
            if let Some(picture) = image::RgbaImage::from_raw(w, h, pixels) { tab.picture = Some(Arc::new(RenderImage::new(vec![image::Frame::new(picture)]))); }
            tab.drawn = Some(art);
            changed = true;
        }
        let quick = tab.moving() || hover || tab.drag.is_some() || tab.leaving.is_some() || tab.pulse.presence > 0.005 || now + Duration::from_millis(100) >= tab.wink || tab.at.grown(40.0 * u, 40.0 * u).has(pointer);
        if changed { cx.notify(); }
        quick
    }
}

pub struct TabView { hub: Entity<Hub>, held: Option<Arc<RenderImage>>, _watch: Subscription }
impl Render for TabView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hub = self.hub.clone();
        let h = self.hub.read(cx);
        let Some(tab) = &h.tab else { return div().into_any_element() };
        let (picture, falling, news, hover) = (tab.picture.clone(), tab.falling, tab.news && tab.out, tab.hover);
        let (wide, tall) = (tab.wide.value(), tab.tall.value());
        let (left, mono) = (h.c.tab.left, h.c.mono);
        // The picture before this one leaves the memory of the card.
        if let Some(old) = self.held.take() { if picture.as_ref().is_none_or(|p| p.id != old.id) { let _ = window.drop_image(old); } }
        self.held = picture.clone();
        let glow: Hsla = if mono { white() } else { Rgba { r: 0.35, g: 1.0, b: 0.58, a: 1.0 }.into() };
        let (x, y) = (if left { 0.0 } else { TAB.0 - wide }, (TAB.1 - tall) / 2.0);
        let (up, down) = (hub.clone(), hub.clone());
        div().id("tab").size_full().relative().aria_label(t!("Mostrar a Bruh")).when(hover, |d| d.cursor_pointer())
            .when_some(picture, |d, i| d.child(img(ImageSource::Render(i)).absolute().w(px(TAB.0)).h(px(TAB.1))))
            .when_some(falling, |d, n| d.child(div().absolute().left(px(x)).top(px(y)).w(px(wide)).h(px(tall)).flex().flex_col().items_center().justify_center()
                .font_family(if cfg!(windows) { "Consolas" } else { "Menlo" }).font_weight(FontWeight::BOLD).text_size(px(9.5)).line_height(px(11.5))
                .children(pulse::falling(n).map(|(c, a)| div().text_color(glow.opacity(a)).child(SharedString::from(c.to_string()))))))
            .when(news, |d| d.child(div().absolute().left(px(if left { wide - 7.0 + 1.0 } else { TAB.0 - wide - 1.0 })).top(px(y + 12.0)).size(px(7.0)).rounded_full().bg(glow)
                .shadow(vec![BoxShadow { color: glow, offset: point(px(0.0), px(0.0)), blur_radius: px(6.0), spread_radius: px(0.0), inset: false }])))
            .child(canvas(|_, _, _| {}, move |_, _, window, _| window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| if phase.bubble() && e.button == MouseButton::Left { up.update(cx, |h, cx| h.tab_release(cx)) })).absolute().size_full())
            .on_mouse_down(MouseButton::Left, move |_, _, cx| down.update(cx, |h, _| h.tab_press()))
            .on_mouse_down(MouseButton::Right, move |_, _, cx| hub.update(cx, |h, cx| h.open_menu(true, cx)))
            .into_any_element()
    }
}
