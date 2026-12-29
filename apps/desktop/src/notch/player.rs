//! The open player: he on one side and the cover on the other, what plays between them, where it is and its controls, all on the
//! middle line. Adapted from monoBOT's `player_view` and `scrubber` (MIT).
use super::{draw::Stage, feed::Tune, island::Notch, paint::*, rules::*};
use crate::{feel, look::icon, symbols::Weight};
use bruh_system::music::Control;
use gpui::{prelude::*, *};

impl Notch {
    fn control(&mut self, command: Control, cx: &mut Context<Self>) {
        let _ = self.room.update(cx, |room, cx| { if let Some(music) = &mut room.music { music.control(command); } cx.notify(); });
    }
    fn seek(&mut self, seconds: f64, cx: &mut Context<Self>) {
        if let Some(tune) = &mut self.tune { (tune.song.position, tune.song.at) = (seconds, bruh_system::words::clock()); }
        let _ = self.room.update(cx, |room, cx| { if let Some(music) = &mut room.music { music.seek(seconds); } cx.notify(); });
        cx.notify();
    }
    pub fn player(&mut self, s: Stage, tune: &Tune, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let shown = player_ink(s.open);
        let rise = (1.0 - shown) * 7.0;
        let space = s.island.height - rise - s.top - END;
        let song = &tune.song;
        let lit = lit(tune.tones);
        let duration = song.duration.max(0.0);
        let at = self.scrub.map_or_else(|| song.time().clamp(0.0, duration), |share| duration * share as f64);
        let share = if duration > 0.0 { (at / duration) as f32 } else { 0.0 };
        let time = |seconds: f64| div().flex_none().w(px(34.0)).whitespace_nowrap().text_size(px(10.0)).text_color(ink(0.5)).child(format!("{}:{:02}", seconds.max(0.0) as u64 / 60, seconds.max(0.0) as u64 % 60));
        let line = |text: String, tall: f32| div().w_full().h(px(tall)).line_height(px(tall)).truncate().text_center().child(text);
        let who = if song.artist.trim().is_empty() { song.album.clone() } else { song.artist.clone() };
        let under = self.named.map_or_else(|| if tune.thinking { t!("Eligiendo lo siguiente…").into() } else if let Some(next) = &tune.next { tf!("Sigue: {next}", next = next) } else if song.artist.trim().is_empty() { String::new() } else { song.album.clone() }, Into::into);
        let width = frame(&self.display.screen, Shape::Open).width;
        let words = div().absolute().left(px(PANEL_PAD + END + 12.0)).top(px(s.top)).w(px(width - 2.0 * (PANEL_PAD + END + 12.0))).h(px(END)).flex().flex_col().justify_center().opacity(row_ink(space))
            .child(glide(song.title.clone(), 14.0, FontWeight::SEMIBOLD, ink(0.96), TextAlign::Center))
            .child(line(who, 17.0).text_size(px(12.0)).text_color(ink(0.72)))
            .child(line(under, 15.0).text_size(px(11.0)).text_color(ink(if self.named.is_some() { 0.85 } else { 0.58 })));

        let me = cx.entity().downgrade();
        let button = |id: &'static str, label: &'static str, side: f32, big: bool, art: AnyElement| {
            let me = me.clone();
            // The outer hit target and its accessibility label stay put while the face sinks.
            let face = feel::tap(SharedString::from(format!("{id}-face")), move |p, _, _| {
                let base = if big { 0.13 } else { 0.0 };
                let light = if p.held { 0.28 } else { lerp(base, 0.2, p.light) };
                div().size(px(side * p.scale)).flex().items_center().justify_center().rounded_full().bg(ink(light)).child(art)
            }).size_full();
            div().id(id).aria_label(label).size(px(side)).flex_none().cursor_pointer()
                .on_hover(move |on, _, cx| { let on = *on; let _ = me.update(cx, |notch, cx| { if on { notch.named = Some(label) } else if notch.named == Some(label) { notch.named = None } cx.notify(); }); })
                .child(face)
        };
        // On, it wears the colour of the cover, and a dot under it for who does not tell colours apart.
        let switch = |id: &'static str, label: &'static str, art: AnyElement, on: bool| button(id, label, 28.0, false, art).relative()
            .when(on, |b| b.child(div().absolute().bottom(px(1.0)).left(px(12.5)).size(px(3.0)).rounded(px(1.5)).bg(lit)));
        let drawing = |name: &'static str, on: bool| icon(name).size(px(16.0)).text_color(if on { lit } else { ink(0.72) }).into_any_element();
        // What this player cannot do stays in its place, dim, so that both sides weigh the same.
        let slot = |control: Option<Stateful<Div>>, name: &'static str| div().size(px(28.0)).flex_none().flex().items_center().justify_center().map(|d| match control { Some(c) => d.child(c), None => d.child(icon(name).size(px(16.0)).text_color(ink(0.2))) });
        let shuffles = Source::of(&song.app) == Source::Spotify || song.app.to_lowercase().contains("music");
        let act = |command: Control| cx.listener(move |notch: &mut Notch, _: &ClickEvent, _, cx| { cx.stop_propagation(); notch.control(command, cx); });
        let lyrics = (!tune.lines.is_empty()).then(|| switch("notch-lyrics", if self.lyrics { t!("Ocultar la letra al cerrar") } else { t!("Ver la letra al cerrar") }, drawing("lyrics", self.lyrics), self.lyrics)
            .on_click(cx.listener(|notch, _, _, cx| { cx.stop_propagation(); notch.flip_lyrics(cx); })));
        let shuffle = shuffles.then(|| switch("notch-shuffle", if song.shuffle { t!("Quitar aleatorio") } else { t!("Aleatorio") }, drawing("shuffle", song.shuffle), song.shuffle).on_click(act(Control::Shuffle)));
        let like = song.favorite.map(|on| switch("notch-like", if on { t!("Quitar de favoritas") } else { t!("Marcar como favorita") }, if on { icon("heart").weight(Weight::Fill).size(px(16.0)).text_color(lit).into_any_element() } else { icon("heart").weight(Weight::Regular).size(px(16.0)).text_color(ink(0.72)).into_any_element() }, on).on_click(act(Control::Favorite)));
        let page = button("notch-page", t!("Abrir Música"), 28.0, false, drawing("app-window", false)).on_click(cx.listener(|notch, _, _, cx| { cx.stop_propagation(); notch.visit(cx); }));
        let solid = |name: &'static str, side: f32| icon(name).size(px(side)).text_color(ink(0.94)).into_any_element();
        let controls = div().w_full().h(px(KEY_SIZE)).flex().items_center().justify_center().gap(px((width / 28.0).clamp(13.0, 18.0) - if self.takes && !self.tray.files.is_empty() && !self.work.round.is_empty() && self.floating() { 2.0 } else { 0.0 }))
            .when(!self.work.round.is_empty() && self.floating(), |d| { let (ground, face) = super::crew::way_face(&self.work.round); d.child(button("notch-work", t!("Quién trabaja"), 28.0, false, div().children(face).into_any_element()).rounded_full().bg(ground.opacity(0.24)).on_click(cx.listener(|n, _, _, cx| { cx.stop_propagation(); n.set_work(true, cx) }))) })
            .child(slot(lyrics, "quote")).child(slot(shuffle, "shuffle"))
            .child(button("notch-previous", t!("Anterior"), 28.0, false, solid("skip-back", 18.0)).on_click(act(Control::Previous)))
            .child(button("notch-play", if song.playing { t!("Pausa") } else { t!("Reproducir") }, KEY_SIZE, true, solid(if song.playing { "pause" } else { "play" }, 22.0)).on_click(act(Control::Toggle)))
            .child(button("notch-next", t!("Siguiente"), 28.0, false, solid("skip-forward", 18.0)).on_click(act(Control::Next)))
            .child(slot(like, "heart")).child(page)
            .when(self.takes && !self.tray.files.is_empty(), |d| d.child(button("notch-tray", t!("Archivos"), 28.0, false, drawing("files", false)).on_click(cx.listener(|n, _, _, cx| { cx.stop_propagation(); n.set_tray(true, cx) }))));
        let track = row_ink(space - TRACK_GAP - TRACK_HEIGHT);
        let keys = row_ink(space - TRACK_GAP - TRACK_HEIGHT - KEYS_GAP - KEY_SIZE);
        let below = div().absolute().left(px(PANEL_PAD)).top(px(s.top + END + TRACK_GAP)).w(px(width - 2.0 * PANEL_PAD)).flex().flex_col().gap(px(KEYS_GAP))
            .when(track > 0.0, |d| d.child(div().w_full().opacity(track).h(px(TRACK_HEIGHT)).flex().items_center().gap(px(8.0)).child(time(at)).child(self.scrubber(share, duration, lit, window, cx)).child(time(duration).text_right())))
            .when(keys > 0.0, |d| d.child(controls.opacity(keys)));
        // Laid out at the size it rests at and held by the middle, so nothing slides sideways as the island grows.
        div().absolute().left(px((s.island.width - width) / 2.0)).top(px(rise)).w(px(width)).h_full().opacity(shown).child(words).child(below).children(self.way_back(cx)).into_any_element()
    }
    /// Press anywhere on it and drag: the playhead follows the pointer and moves when the button comes up.
    fn scrubber(&self, progress: f32, duration: f64, accent: Hsla, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let notch = cx.entity().downgrade();
        let enabled = self.open && duration > 0.0;
        let focus = if self.scrub.is_some() { 1.0 } else if enabled && self.over_track { 0.65 } else { 0.0 };
        let amount = feel::follow("notch-track-size", focus, feel::smooth(0.14), window, cx);
        let track = canvas(|_, _, _| (), move |bounds, _, window, _| {
            let tall = px(lerp(3.0, 5.0, amount));
            let line = Bounds::new(point(bounds.left(), bounds.center().y - tall / 2.0), size(bounds.size.width, tall));
            window.paint_quad(fill(line, ink(lerp(0.18, 0.28, amount))).corner_radii(tall / 2.0));
            if duration <= 0.0 { return; }
            let filled = bounds.size.width * progress;
            if filled > px(0.0) { window.paint_quad(fill(Bounds::new(line.origin, size(filled, tall)), accent).corner_radii(filled.min(tall) / 2.0)); }
            let knob = px(lerp(7.0, 11.0, amount));
            window.paint_quad(fill(Bounds::centered_at(point(bounds.left() + bounds.size.width * progress, bounds.center().y), size(knob, knob)), white()).corner_radii(knob / 2.0));
            if !enabled { return; }
            let share = move |x: Pixels| ((x - bounds.left()) / bounds.size.width).clamp(0.0, 1.0);
            let me = notch.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
                if phase.bubble() && event.button == MouseButton::Left && bounds.contains(&event.position) {
                    let _ = me.update(cx, |notch, cx| { notch.scrub = Some(share(event.position.x)); cx.notify(); });
                    cx.stop_propagation();
                }
            });
            let me = notch.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase.bubble() && event.dragging() { let _ = me.update(cx, |notch, cx| if notch.scrub.is_some() { notch.scrub = Some(share(event.position.x)); cx.notify(); }); }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if !phase.bubble() || event.button != MouseButton::Left { return; }
                let _ = notch.update(cx, |notch, cx| if let Some(share) = notch.scrub.take() {
                    notch.seek(duration * share as f64, cx);
                    notch.close_when_outside(cx);
                });
            });
        }).size_full();
        div().id("notch-track").flex_1().h(px(24.0))
            .when(enabled, |d| d.cursor_pointer().on_hover(cx.listener(|notch, on: &bool, _, cx| {
                notch.over_track = *on;
                cx.notify();
            }))).child(track).into_any_element()
    }
}
