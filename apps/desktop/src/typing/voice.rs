//! What takes the place of the field while one dictates (`DictationBar` in `Dictation.swift`) or talks with him (`LiveBar.swift`):
//! streaming words with motion blur, monochrome waveform bars, a bottom-up granular colour pulse under the waveform and a
//! rising granular colour swell when dictation finishes.
mod chips;
mod glow;
mod phrase;
mod project;
mod review;
mod stream;

pub use chips::{kept, place, token};
pub use review::{Review, start};
#[cfg(feature = "puppet")]
pub use review::scripted;
pub use stream::Stream;

use crate::speech::tip::Named as _;
use super::{controls, since};
use crate::look::Look;
use crate::room::{CallLine, Room};
use bruh_voice::{Bar, Phase};
use gpui::{prelude::*, *};
use std::time::Instant;

/// What the sound came in late, so that the bars move evenly.
const DELAY: f64 = 0.22;

/// How what was dictated ends: written in the field, thrown away or sent at once.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum End { #[default] Write, Drop, Send }

pub fn end(room: &mut Room, how: End, cx: &mut Context<Room>) {
    room.parts.typing.dictation_end = how;
    // The recogniser may take another 900 ms. Only the final transcript starts the rising glow.
    if how == End::Drop { cancel_swell(room); }
    room.body.voice().end_dictation();
    cx.notify();
}

/// Starts the bottom-to-top granular colour swell when the words have reached the field.
pub fn trigger_swell(room: &mut Room, cx: &mut Context<Room>) {
    if cx.reduce_motion() { return; }
    room.parts.typing.voice_swell = Some(Instant::now());
    keep_moving(room, cx);
}

pub fn cancel_swell(room: &mut Room) {
    room.parts.typing.voice_swell = None;
}

fn swell_progress(room: &mut Room, cx: &App) -> Option<f32> {
    if cx.reduce_motion() {
        room.parts.typing.voice_swell = None;
        return None;
    }
    let at = room.parts.typing.voice_swell?;
    let elapsed = since(at);
    if elapsed >= glow::SWELL_DURATION {
        room.parts.typing.voice_swell = None;
        None
    } else {
        Some((elapsed / glow::SWELL_DURATION).clamp(0.0, 1.0))
    }
}

/// True while the finish swell animation is active over the composer.
pub fn swelling(room: &mut Room, cx: &App) -> bool {
    swell_progress(room, cx).is_some()
}

/// Blue, purple, pink and orange of the original voice glow (`DictationBar.colors`); with «mono», gray, ink and gray.
fn colours(room: &Room, cx: &App) -> Vec<Hsla> {
    let l = Look::of(cx);
    let dark = l.paper.l < 0.5;
    if room.body.prefs.on("mono", false) {
        let gray: Hsla = rgb(if dark { 0x98989D } else { 0x8E8E93 }).into();
        return vec![gray, l.ink, gray];
    }
    (if dark { [0x0091FF, 0xDB34F2, 0xFF375F, 0xFF9230] } else { [0x0088FF, 0xCB30E0, 0xFF2D55, 0xFF8D28] })
        .map(|c| rgb(c).into())
        .to_vec()
}

/// Monochrome waveform bars: 3 wide, one every 5 points, travelling to the left at the pace of the sound. Silence is a row of dots.
fn wave(bars: Vec<Bar>, dark: bool, still: bool) -> impl IntoElement + use<> {
    let (dim, bright): (Hsla, Hsla) = if dark {
        (rgb(0x8E8E96).into(), rgb(0xF6F6FA).into())
    } else {
        (rgb(0x989AA2).into(), rgb(0x28282C).into())
    };
    canvas(|_, _, _| {}, move |b, _, window, _| {
        let (left, width, height, mid) = (f32::from(b.origin.x), f32::from(b.size.width), f32::from(b.size.height), f32::from(b.center().y));
        let now = bruh_voice::now() - DELAY;
        let (pitch, speed) = (5.0f32, 5.0 / 0.04);
        // The ends fade out, as the mask of Swift does.
        let fade = |x: f32| (x / (width * 0.12)).min((width - x) / (width * 0.06)).clamp(0.0, 1.0);
        let mut mark = |x: f32, h: f32, colour: Hsla| if x > -3.0 && x < width {
            window.paint_quad(fill(Bounds::new(point(px(left + x), px(mid - h / 2.0)), size(px(3.0), px(h))), colour.opacity(fade(x))).corner_radii(px(1.5)));
        };
        let phase = if still { 0.0 } else { (now % 0.04) as f32 * speed };
        let first = bars.first().map_or(f64::MAX, |b| b.at);
        let mut x = width - phase;
        while x > 0.0 {
            if now - ((width - x) / speed) as f64 > -1e9 && now - (((width - x) / speed) as f64) < first {
                mark(x, 3.0, dim.opacity(0.48));
            }
            x -= pitch;
        }
        for bar in &bars {
            let amp = bar.value.clamp(0.0, 1.0);
            let tone = crate::feel::tint(dim, bright, (0.22 + amp * 0.85).clamp(0.0, 1.0));
            mark(width - (now - bar.at) as f32 * speed, (amp * height).max(3.0), tone);
        }
    }).flex_1().h(px(26.0))
}

fn round(id: &'static str, art: &'static str, size: f32, ground: Hsla, ink: Hsla, words: &'static str, keys: &'static str, cx: &App) -> crate::feel::Tap {
    controls::hover(id, 28.0, ground, move |p| {
        controls::sym(art, size * p.scale, ink)
    }, cx).says(words, keys).aria_label(words)
}

/// How many lines of what is being said are in sight.
const SHOWN: usize = 3;
/// The streaming words, at least as tall as the field they stand for, arriving word-by-word with directional motion blur.
fn said(room: &mut Room, words: String, empty: bool, l: &Look, window: &mut Window, cx: &App) -> Div {
    let base = div().w_full().min_h(px(29.0)).max_h(px(64.0)).overflow_hidden().px(px(5.0)).flex().items_center().text_size(px(14.0)).line_height(px(20.0));
    if empty {
        room.parts.typing.voice_stream.reset();
        return base.text_color(l.soft).child(div().line_clamp(3).child(words));
    }
    let now = Instant::now();
    let (visible, wake) = room.parts.typing.voice_stream.update(&words, cx.reduce_motion(), now);
    if room.parts.typing.voice_stream.busy(now) { window.request_animation_frame(); }
    // The words go up by themselves to leave the last lines in sight, counted from the top of this box. Without a height of its own the row
    // would center all of them, and after some ten lines none was left in it.
    base.text_color(l.ink).child(div().w_full().max_h(px(SHOWN as f32 * 20.0)).overflow_hidden().child(stream::StreamWords::new(visible, wake, SHOWN)))
}

pub fn dictation(room: &mut Room, words: String, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let dark = l.paper.l < 0.5;
    keep_moving(room, cx);
    let bars = room.body.voice().meter().recent();
    let soft = l.ink.opacity(0.09);
    let empty = words.is_empty();
    let (mac, keys_esc) = (if cfg!(windows) { t!("Intro") } else { "↩" }, "esc");
    let heading = phrase::heading(room, &l, cx);
    let text = if room.parts.typing.review.terms.is_empty() {
        said(room, if empty { t!("Te escucho…").into() } else { words }, empty, &l, window, cx)
    } else {
        phrase::words(room, &l, window, cx)
    };
    div().flex().flex_col().gap(px(9.0))
        .child(heading)
        .child(text)
        .child(div().flex().items_center().gap(px(7.0))
            .child(round("dictation-drop", "x", 18.0, soft, l.ink, t!("Descartar"), keys_esc, cx).on_click(cx.listener(|room, _, _, cx| end(room, End::Drop, cx))))
            .child(wave(bars, dark, cx.reduce_motion()))
            .child(round("dictation-write", "check", 18.0, soft, l.ink, t!("Escribirlo en el mensaje"), mac, cx).on_click(cx.listener(|room, _, _, cx| end(room, End::Write, cx))))
            .child(round("dictation-send", "arrow-up", 18.0, l.ink, l.paper, t!("Enviar"), "", cx).when(empty, |d| d.opacity(0.45)).on_click(cx.listener(move |room, _, _, cx| if !empty { end(room, End::Send, cx) }))))
}

pub fn live(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let dark = l.paper.l < 0.5;
    keep_moving(room, cx);
    let muted = room.body.call.lock().unwrap().as_ref().is_some_and(|(_, c)| c.muted());
    let status = match room.line.phase { Some(Phase::Connecting) | None => t!("Conectando…"), Some(Phase::Speaking) => t!("Bruh está hablando"), _ if muted => t!("Micrófono apagado"), _ => t!("Te escucho. Habla cuando quieras.") };
    let (line, mine, looking, notice, provider) = (room.line.text.clone(), room.line.mine, room.looking.clone(), room.line.notice.clone(), room.line.provider.clone());
    let empty = line.is_empty();
    let shown = if !empty { line } else if looking.is_empty() { status.into() } else { looking };
    let soft = l.ink.opacity(0.09);
    let bars = room.parts.typing.heard.clone();
    let (mic, tip) = if muted { ("mic-off", t!("Encender el micrófono")) } else { ("mic", t!("Apagar el micrófono")) };
    let text = said(room, shown, empty, &l, window, cx);
    div().flex().flex_col().gap(px(6.0))
        .when(!empty, |d| d.child(div().px(px(5.0)).text_size(px(10.5)).font_weight(FontWeight::BOLD).text_color(l.soft).child(if mine { t!("Tú") } else { "Bruh" })))
        .child(text)
        .when(!notice.is_empty(), |d| d.child(div().px(px(5.0)).text_size(px(10.0)).text_color(l.soft).child(notice)))
        .child(div().flex().items_center().gap(px(7.0))
            .child(round("live-mute", mic, 18.0, soft, l.ink, tip, "", cx).on_click(cx.listener(move |room, _, _, cx| { if let Some((_, c)) = &*room.body.call.lock().unwrap() { c.mute(!muted); } cx.notify(); })))
            .child(wave(bars, dark, cx.reduce_motion()))
            .when(!provider.is_empty(), |d| d.child(div().px(px(7.0)).py(px(3.0)).rounded(crate::look::corner::SMALL).bg(l.ink.opacity(0.07)).text_size(px(10.5)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(provider)))
            .child(round("live-hang", "x", 18.0, rgb(0xFF453A).into(), white(), t!("Terminar la charla"), "", cx).on_click(cx.listener(|room, _, _, cx| { room.body.hang(); room.line = CallLine::default(); cx.notify(); }))))
}

fn loud(room: &Room, still: bool) -> f32 {
    if still { return 0.4; }
    let level = if room.line.phase.is_some() { room.line.sound.level } else if room.dictated.is_some() { room.body.voice().meter().loudness(bruh_voice::now() - DELAY) } else { 0.0 };
    level.clamp(0.0, 1.0)
}

/// Inner bottom-up granular colour wash inside the composer card (pulse under the waveform + upward swell on finish).
pub fn inner_glow(room: &mut Room, active: bool, window: &mut Window, cx: &App) -> impl IntoElement + use<> {
    let still = cx.reduce_motion();
    let dark = Look::of(cx).paper.l < 0.5;
    let swell_p = swell_progress(room, cx);
    if swell_p.is_some() { window.request_animation_frame(); }
    let t = if still { 0.0 } else { since(room.parts.typing.born) };
    let force = if active { loud(room, still) } else { 0.0 };
    let radius = crate::dressing::field(super::pill::COMPOSER);
    glow::inner_layer(colours(room, cx), dark, active, force, swell_p, t, radius)
}

/// Outer bottom-up colour underglow and luminous bottom-to-top rim over the composer card.
pub fn glow(room: &mut Room, active: bool, window: &mut Window, cx: &App) -> impl IntoElement + use<> {
    let still = cx.reduce_motion();
    let dark = Look::of(cx).paper.l < 0.5;
    let swell_p = swell_progress(room, cx);
    if swell_p.is_some() { window.request_animation_frame(); }
    let t = if still { 0.0 } else { since(room.parts.typing.born) };
    let force = if active { loud(room, still) } else { 0.0 };
    glow::outer_layer(colours(room, cx), dark, active, force, swell_p, t)
}

/// Thirty frames a second only while there is a voice or a finish swell to draw; it ends by itself.
fn keep_moving(room: &mut Room, cx: &mut Context<Room>) {
    if room.parts.typing.waving { return; }
    room.parts.typing.waving = true;
    room.parts.typing.born = Instant::now();
    cx.spawn(async move |this, cx| loop {
        cx.background_executor().timer(std::time::Duration::from_millis(33)).await;
        let Ok(more) = this.update(cx, |room, cx| {
            let calling = room.line.phase.is_some() || room.body.calling();
            let swelling = room.parts.typing.voice_swell.is_some_and(|at| since(at) < glow::SWELL_DURATION);
            let going = calling || room.dictated.is_some() || swelling;
            let t = &mut room.parts.typing;
            // The call says how loud it is: a bar is kept for each step, as the microphone does.
            let now = bruh_voice::now();
            if calling && t.heard.last().is_none_or(|b| now - b.at >= 0.04) { t.heard.push(Bar { at: now, value: room.line.sound.level }); let extra = t.heard.len().saturating_sub(240); t.heard.drain(..extra); }
            if !swelling { t.voice_swell = None; }
            if !going { t.waving = false; t.heard.clear(); }
            cx.notify();
            going
        }) else { return };
        if !more { return; }
    }).detach();
}
