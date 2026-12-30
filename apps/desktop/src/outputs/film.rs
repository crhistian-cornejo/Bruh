//! A video of the results, played in its place beside the chat. Its player is made the first time it is asked to play, and goes
//! away with the page: a list of films costs nothing while none of them sounds.
use crate::{cards::files::{clock, glass_face}, feel::{follow, smooth}, look::*};
use bruh_system::film::{Cut, Job, Player, Take, frames};
use gpui::{prelude::*, *};
use std::{cell::Cell, path::PathBuf, rc::Rc, sync::Arc, time::Duration};

/// The longest side of its pictures: the panel is seldom wider.
const SHARP: f64 = 1280.0;

pub(super) struct Film {
    path: PathBuf,
    player: Option<Player>, shown: Option<Arc<RenderImage>>,
    playing: bool, time: f64, length: f64, muted: bool, failed: bool, hot: bool,
    /// Looks left for a picture after being moved while still.
    waiting: u8,
    making: Option<Task<()>>, ticking: Option<Task<()>>,
    /// The line of its time, and whether it was playing when the hand took it.
    line: Rc<Cell<Bounds<Pixels>>>, taken: Option<bool>,
}
impl Film {
    pub(super) fn new(path: PathBuf, cx: &mut Context<Self>) -> Film {
        cx.on_release(|film, cx| if let Some(old) = film.shown.take() { cx.drop_image(old, None); }).detach();
        Film { path, player: None, shown: None, playing: false, time: 0.0, length: 0.0, muted: false, failed: false, hot: false, waiting: 0, making: None, ticking: None, line: Default::default(), taken: None }
    }
    pub(super) fn playing(&self) -> bool { self.playing }
    fn make(&mut self, cx: &mut Context<Self>) {
        if self.making.is_some() { return; }
        let path = self.path.clone();
        let made = cx.background_spawn(async move {
            // Its shape is the one of its first picture, or the cut would crop it.
            let first = frames(&path, false, &[0.0]).pop()?;
            let job = Job { takes: vec![Take { id: "resultado".into(), path, still: false, from: 0.0, to: None, fade: 0.0, mute: false }], ratio: format!("{}:{}", first.width, first.height), music: None, loud: 0.0 };
            Cut::new(&job).ok()
        });
        self.making = Some(cx.spawn(async move |this, cx| {
            let cut = made.await;
            let _ = this.update(cx, |f, cx| {
                match cut.and_then(|cut| Some((Player::sized(&cut, 0.0, SHARP)?, cut.length))) {
                    Some((player, length)) => {
                        player.mute(f.muted);
                        player.play();
                        (f.player, f.length, f.playing, f.waiting) = (Some(player), length, true, 45);
                        f.tick(cx);
                    }
                    None => f.failed = true,
                }
                cx.notify();
            });
        }));
    }
    /// The picture and the time of now, thirty times a second while something moves and not at all when nothing does.
    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.ticking.is_some() { return; }
        self.ticking = Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(33)).await;
            let more = this.update(cx, |f, cx| {
                let Some(player) = &f.player else { return false };
                let (playing, time) = (player.playing(), player.time());
                let mut changed = playing != f.playing || playing && (time - f.time).abs() > 0.005;
                f.playing = playing;
                if playing { f.time = time; }
                let next = player.frame().and_then(|p| Some(Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(p.width, p.height, p.bgra)?)]))));
                if let Some(next) = next {
                    if let Some(old) = f.shown.replace(next) { cx.drop_image(old, None); }
                    (f.waiting, changed) = (0, true);
                } else { f.waiting = f.waiting.saturating_sub(1); }
                if changed { cx.notify(); }
                let more = f.playing || f.waiting > 0;
                if !more { f.ticking = None; }
                more
            });
            if !matches!(more, Ok(true)) { return; }
        }));
    }
    pub(super) fn toggle(&mut self, cx: &mut Context<Self>) {
        let Some(player) = &self.player else { return self.make(cx) };
        if self.playing { player.pause(); } else {
            // At its end it starts over.
            if self.time >= self.length - 0.08 { player.seek(0.0); self.time = 0.0; }
            player.play();
        }
        (self.playing, self.waiting) = (!self.playing, 30);
        self.tick(cx);
        cx.notify();
    }
    pub(super) fn pause(&mut self, cx: &mut Context<Self>) { if self.playing { self.toggle(cx); } }
    fn scrub(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(player) = &self.player else { return };
        let line = self.line.get();
        let share = f64::from((f32::from(at.x - line.origin.x) / f32::from(line.size.width).max(1.0)).clamp(0.0, 1.0));
        if self.taken.is_none() { self.taken = Some(self.playing); }
        let to = (share * self.length).min((self.length - 0.02).max(0.0));
        player.pause();
        player.seek(to);
        (self.time, self.playing, self.waiting) = (to, false, 30);
        self.tick(cx);
        cx.notify();
    }
}
impl Render for Film {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let begun = self.player.is_some();
        let cover = crate::cards::look(&self.path, cx);
        // While it plays with nobody over it, only the film is seen.
        let lit = follow("film-light", if begun && (self.hot || !self.playing || self.taken.is_some()) { 1.0 } else { 0.0 }, smooth(0.16), window, cx).clamp(0.0, 1.0);
        let share = if self.length > 0.0 { (self.time / self.length).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let figures = |seconds: f64| div().flex_none().text_size(px(10.5)).font_weight(FontWeight::MEDIUM).font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)]))).text_color(white().opacity(0.9)).child(clock(seconds));
        let button = |id: &'static str, icon: &'static str, tip: &'static str| div().id(id).flex_none().size(px(24.0)).flex().items_center().justify_center().rounded_full().cursor_pointer().hover(|s| s.bg(white().opacity(0.16))).aria_label(tip).child(glyph(icon, 13.0, white()));
        let kept = self.line.clone();
        let line = div().id("film-line").flex_1().min_w_0().h(px(24.0)).relative().flex().items_center().cursor_pointer()
            .child(canvas(move |bounds, _, _| kept.set(bounds), |_, _, _, _| {}).absolute().inset_0())
            .child(Progress::new(share).ink(white()).track(white().opacity(0.24)).h(px(3.0)))
            .child(div().absolute().top(px(7.0)).left(relative(share)).ml(px(-5.0)).size(px(10.0)).rounded_full().bg(white()))
            .on_mouse_down(MouseButton::Left, cx.listener(|f, e: &MouseDownEvent, _, cx| { cx.stop_propagation(); f.scrub(e.position, cx) }));
        let bar = (lit > 0.01).then(|| div().absolute().left(px(8.0)).right(px(8.0)).bottom(px(8.0)).h(px(32.0)).opacity(lit).occlude().cursor_default().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex().items_center().gap(px(7.0)).px(px(4.0)).rounded_full().bg(black().opacity(0.56)).border(px(0.5)).border_color(white().opacity(0.18))
            .child(button("film-play", if self.playing { "pause" } else { "play" }, if self.playing { t!("Pausar") } else { t!("Reproducir") }).on_click(cx.listener(|f, _, _, cx| { cx.stop_propagation(); f.toggle(cx) })))
            .child(figures(self.time)).child(line).child(figures(self.length))
            .child(button("film-mute", if self.muted { "volume-x" } else { "volume-2" }, if self.muted { t!("Activar el sonido") } else { t!("Silenciar") }).on_click(cx.listener(|f, _, _, cx| {
                cx.stop_propagation();
                f.muted = !f.muted;
                if let Some(player) = &f.player { player.mute(f.muted); }
                cx.notify();
            }))));
        // The hand may leave the line while it holds it.
        let me = cx.entity();
        let held = self.taken.is_some().then(|| canvas(|_, _, _| (), move |_, _, window, _| {
            let (moves, ends) = (me.clone(), me);
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| if phase == DispatchPhase::Capture { moves.update(cx, |f, cx| if f.taken.is_some() { f.scrub(e.position, cx) }) });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| if phase == DispatchPhase::Capture { ends.update(cx, |f, cx| if f.taken.take() == Some(true) { f.toggle(cx) }) });
        }).absolute().inset_0());
        let long = if begun { None } else { Some(crate::cards::lasts(&self.path)).filter(|l| *l > 0.0) };
        div().id("film").size_full().relative().flex().items_center().justify_center().cursor_pointer()
            .aria_label(if self.playing { t!("Pausar") } else { t!("Reproducir") })
            .on_hover(cx.listener(|f, on: &bool, _, cx| { f.hot = *on; cx.notify(); }))
            .on_click(cx.listener(|f, _, _, cx| f.toggle(cx)))
            .map(|d| match (&self.shown, cover) {
                (Some(now), _) => d.child(img(ImageSource::Render(now.clone())).absolute().inset_0().size_full().object_fit(ObjectFit::Contain).rounded(px(14.0))),
                (None, Some((file, _))) => d.child(img(crate::shown::at(file, 720.0, 720.0)).absolute().inset_0().size_full().object_fit(ObjectFit::Contain).rounded(px(14.0))),
                _ => d,
            })
            .when(!self.failed && !self.playing && self.taken.is_none(), |d| d.child(glass_face(46.0, 0.3).when(self.making.is_some() && !begun, |d| d.opacity(0.6)).child(div().relative().left(px(2.0)).child(glyph("play", 17.0, white())))))
            .when(self.failed, |d| d.child(div().px(px(12.0)).py(px(6.0)).rounded_full().bg(black().opacity(0.7)).text_color(white()).text_size(px(12.0)).child(t!("No se pudo reproducir el vídeo"))))
            .children(long.map(|long| div().absolute().right(px(10.0)).bottom(px(10.0)).child(super::piece::over_pill(clock(long)))))
            .children(bar).children(held)
    }
}
