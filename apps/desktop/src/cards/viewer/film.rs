//! A video in the viewer: the film player of the canvas, playing where its picture is, with the few controls a clip
//! needs. Only the one being shown has a player; where each was left is remembered.
use super::{Viewer, math::Rect, spots};
use crate::{cards::files::{self, Media, clock, glass}, look::glyph};
use bruh_system::film::{self, Cut, Frame, Job, Player, Take};
use gpui::{prelude::*, *};
use std::{cell::Cell, path::PathBuf, rc::Rc, sync::Arc, time::Duration};

/// The longest side of the pictures asked of the player: enough for a large window.
const SHARP: f64 = 1600.0;
/// A film shorter than this always starts at its beginning: gone on from the middle, a clip of a chat looks cut.
const LONG: f64 = 180.0;
/// Where a film of that length starts, having been left there.
fn resumed(left: f64, length: f64) -> f64 { if length >= LONG && left < length - 0.3 { left } else { 0.0 } }

pub struct Film {
    pub path: PathBuf,
    player: Option<Player>,
    pub shown: Option<Arc<RenderImage>>,
    playing: bool, time: f64, length: f64, muted: bool, failed: bool,
    /// Its shape, once its first picture is read.
    pub ratio: Option<f32>,
    /// Looks left for a picture after being moved while still.
    waiting: u8,
    making: Option<Task<()>>,
    ticking: Option<Task<()>>,
    /// The line of its time, and whether it was playing when the hand took it.
    line: Rc<Cell<Bounds<Pixels>>>,
    taken: Option<bool>,
}
fn picture(f: Frame) -> Option<Arc<RenderImage>> { Some(Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(f.width, f.height, f.bgra)?)]))) }

impl Viewer {
    /// Gets the video being shown ready and plays it from where it was left. Nothing for a picture.
    pub(super) fn roll(&mut self, cx: &mut Context<Self>) {
        let path = self.all[self.at].path.clone();
        if files::kind(&path) != Media::Video { return; }
        if self.film.as_ref().is_some_and(|f| f.path == path) { if self.film.as_ref().is_some_and(|f| !f.playing) { self.toggle(cx); } return; }
        let muted = self.film.as_ref().is_some_and(|f| f.muted);
        self.film = Some(Film { path: path.clone(), player: None, shown: None, playing: false, time: 0.0, length: 0.0, muted, failed: false, ratio: None, waiting: 0, making: None, ticking: None, line: Default::default(), taken: None });
        let made = cx.background_spawn({ let path = path.clone(); async move {
            // Its shape is the one of its first picture, or the cut would crop it.
            let first = film::frames(&path, false, &[0.0]).pop()?;
            let ratio = format!("{}:{}", first.width, first.height);
            let job = Job { takes: vec![Take { id: "zoom".into(), path, still: false, from: 0.0, to: None, fade: 0.0, mute: false }], ratio, music: None, loud: 0.0 };
            Cut::new(&job).ok().map(|cut| (cut, first.width as f32 / first.height.max(1) as f32))
        } });
        let task = cx.spawn(async move |this, cx| {
            let made = made.await;
            let _ = this.update(cx, |v, cx| {
                let left = spots::kept(cx).borrow().times.get(&path).copied().unwrap_or(0.0);
                let leaving = v.leaving;
                let Some(f) = v.film.as_mut().filter(|f| f.path == path) else { return };
                let player = made.and_then(|(cut, ratio)| {
                    let at = resumed(left, cut.length);
                    Some((Player::sized(&cut, at, SHARP)?, at, cut.length, ratio))
                });
                match player {
                    Some((player, at, length, ratio)) => {
                        player.mute(f.muted);
                        if !leaving { player.play(); }
                        (f.player, f.time, f.length, f.ratio, f.playing, f.waiting) = (Some(player), at, length, Some(ratio), !leaving, 45);
                        v.tick(cx);
                    }
                    None => f.failed = true,
                }
                cx.notify();
            });
        });
        if let Some(f) = &mut self.film { f.making = Some(task); }
    }
    /// Takes the picture and the time of now, thirty times a second while something moves and not at all when nothing does.
    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.film.as_ref().is_none_or(|f| f.ticking.is_some()) { return; }
        let task = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(33)).await;
            let more = this.update(cx, |v, cx| {
                let Some(f) = &mut v.film else { return false };
                let Some(player) = &f.player else { return false };
                let (playing, time) = (player.playing(), player.time());
                let mut changed = playing != f.playing || playing && (time - f.time).abs() > 0.005;
                #[cfg(feature = "puppet")]
                if time.floor() != f.time.floor() || playing != f.playing { eprintln!("vídeo: {time:.2} de {:.2}, {}", f.length, if playing { "suena" } else { "parado" }); }
                f.playing = playing;
                if playing { f.time = time; }
                if let Some(next) = player.frame().and_then(picture) {
                    if let Some(old) = f.shown.replace(next) { cx.drop_image(old, None); }
                    (f.waiting, changed) = (0, true);
                } else { f.waiting = f.waiting.saturating_sub(1); }
                if changed { cx.notify(); }
                let more = f.playing || f.waiting > 0;
                if !more { f.ticking = None; }
                more
            });
            if !matches!(more, Ok(true)) { return; }
        });
        if let Some(f) = &mut self.film { f.ticking = Some(task); }
    }
    pub(super) fn toggle(&mut self, cx: &mut Context<Self>) {
        let Some(f) = &mut self.film else { return };
        let Some(player) = &f.player else { return };
        if f.playing { player.pause(); } else {
            // At its end it starts over.
            if f.time >= f.length - 0.08 { player.seek(0.0); f.time = 0.0; }
            player.play();
        }
        (f.playing, f.waiting) = (!f.playing, 30);
        self.tick(cx);
        cx.notify();
    }
    pub(super) fn mute(&mut self, cx: &mut Context<Self>) {
        let Some(f) = &mut self.film else { return };
        f.muted = !f.muted;
        if let Some(player) = &f.player { player.mute(f.muted); }
        cx.notify();
    }
    /// Stops where it is, and remembers it.
    pub(super) fn hush(&mut self, cx: &mut App) {
        let Some(f) = &mut self.film else { return };
        let Some(player) = &f.player else { return };
        player.pause();
        f.playing = false;
        spots::kept(cx).borrow_mut().times.insert(f.path.clone(), f.time);
    }
    pub(super) fn stop_film(&mut self, cx: &mut App) {
        self.hush(cx);
        if let Some(old) = self.film.take().and_then(|f| f.shown) { cx.drop_image(old, None); }
    }

    // MARK: Its line of time

    pub(super) fn scrubbing(&self) -> bool { self.film.as_ref().is_some_and(|f| f.taken.is_some()) }
    pub(super) fn scrub(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(f) = &mut self.film else { return };
        let Some(player) = &f.player else { return };
        let line = f.line.get();
        let share = f64::from((f32::from(at.x - line.origin.x) / f32::from(line.size.width).max(1.0)).clamp(0.0, 1.0));
        if f.taken.is_none() { f.taken = Some(f.playing); }
        let to = (share * f.length).min((f.length - 0.02).max(0.0));
        player.pause();
        player.seek(to);
        (f.time, f.playing, f.waiting) = (to, false, 30);
        self.tick(cx);
        cx.notify();
    }
    pub(super) fn scrubbed(&mut self, cx: &mut Context<Self>) {
        if self.film.as_mut().and_then(|f| f.taken.take()) == Some(true) { self.toggle(cx); }
    }
    /// Over the foot of the video: play, how far it is, and its sound. Or why it does not play.
    pub(super) fn controls(&mut self, seen: f32, pos: f32, cx: &mut Context<Self>) -> Option<Div> {
        let f = self.film.as_ref()?;
        // While the row moves they wait for the video to arrive.
        if seen <= 0.0 || (pos - self.at as f32).abs() > 0.02 { return None; }
        let me = cx.entity();
        if f.failed {
            let path = f.path.clone();
            let why = div().flex().items_center().gap(px(8.0)).pl(px(12.0)).pr(px(5.0)).py(px(5.0)).rounded_full().bg(black().opacity(0.7)).text_color(white()).text_size(px(12.0))
                .child(t!("No se pudo reproducir el vídeo"))
                .child(glass("zoom-video-open", "external-link", t!("Abrir"), 24.0, move |_, cx| files::open(&path, cx)));
            return Some(super::boxed(self.now).flex().items_center().justify_center().opacity(seen).child(super::own(div()).child(why)));
        }
        let room = self.stage.room;
        let wide = (self.now.w - 16.0).min(480.0).max(236.0).min(room.0 - 24.0);
        // Inside the picture, or inside its place when it is brought closer.
        let foot = (self.now.y + self.now.h).min(self.stage.mid.1 + self.stage.size.1 / 2.0);
        let at = Rect { x: self.now.mid().0.clamp(wide / 2.0 + 12.0, (room.0 - wide / 2.0 - 12.0).max(wide / 2.0 + 12.0)) - wide / 2.0, y: foot - 44.0, w: wide, h: 36.0 };
        let share = if f.length > 0.0 { (f.time / f.length).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let figures = |seconds: f64| div().flex_none().text_size(px(10.5)).font_weight(FontWeight::MEDIUM).font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)]))).text_color(white().opacity(0.9)).child(clock(seconds));
        let button = |id: &'static str, icon: &'static str, tip: &'static str| div().id(id).flex_none().size(px(26.0)).flex().items_center().justify_center().rounded_full().cursor_pointer().hover(|s| s.bg(white().opacity(0.16))).aria_label(tip).child(glyph(icon, 14.0, white()));
        let (a, b, c) = (me.clone(), me.clone(), me);
        let kept = f.line.clone();
        let line = div().id("zoom-line").flex_1().h(px(26.0)).relative().flex().items_center().cursor_pointer()
            .child(canvas(move |bounds, _, _| kept.set(bounds), |_, _, _, _| {}).absolute().inset_0())
            .child(div().w_full().h(px(3.0)).rounded_full().bg(white().opacity(0.24)).child(div().h_full().w(relative(share)).rounded_full().bg(white())))
            .child(div().absolute().top(px(8.0)).left(relative(share)).ml(px(-5.0)).size(px(10.0)).rounded_full().bg(white()))
            .on_mouse_down(MouseButton::Left, move |e, _, cx| { cx.stop_propagation(); a.update(cx, |v, cx| v.scrub(e.position, cx)) });
        let capsule = div().size_full().flex().items_center().gap(px(7.0)).pl(px(5.0)).pr(px(5.0)).rounded_full().bg(black().opacity(0.56)).border(px(0.5)).border_color(white().opacity(0.18))
            .child(crate::feel::stir("zoom-play", button("zoom-play", if f.playing { "pause" } else { "play" }, if f.playing { t!("Pausar") } else { t!("Reproducir") }).on_click(move |_, _, cx| b.update(cx, |v, cx| v.toggle(cx)))))
            .child(figures(f.time))
            .child(line)
            .child(figures(f.length))
            .child(crate::feel::stir("zoom-mute", button("zoom-mute", if f.muted { "volume-x" } else { "volume-2" }, if f.muted { t!("Activar el sonido") } else { t!("Silenciar") }).on_click(move |_, _, cx| c.update(cx, |v, cx| v.mute(cx)))));
        // The line's release is heard by the viewer itself, which ends the scrub.
        Some(super::boxed(at).opacity(seen).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).cursor_default().child(capsule))
    }
}

#[cfg(test)]
mod tests {
    use super::resumed;
    #[test]
    fn a_clip_starts_over_and_a_film_goes_on() {
        assert_eq!((resumed(8.0, 14.0), resumed(600.0, 1200.0), resumed(1199.9, 1200.0)), (0.0, 600.0, 0.0));
    }
}
