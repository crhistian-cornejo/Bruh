//! The card itself, `CallCard`: who speaks and what is said, its buttons and whatever waits for a yes, in a clear window of its own
//! that it sizes and places as `CallPanel.settle` does. It never takes the keyboard from the app in front, unless one writes in it.
use super::{island, pill, place::{self, Anchor}};
use crate::{feel::{self, Moving, ease_in_out, mix, tap}, float::{self, Native, Rect}, look::icon, room::{CallLine, Room}, speech::Spoken, stage};
use bruh_core::model::*;
use bruh_voice::Reveal;
use gpui::{prelude::*, *};
use gpui_component::input::InputState;
use std::{collections::HashMap, time::{Duration, Instant}};

/// Nobody has spoken for this long: the words go away.
const QUIET: f32 = 5.0;
const BUTTON: f32 = 21.0;
/// His words stay longer the more there is to read, up to this.
const LONGEST: f32 = 14.0;
/// The widest the words of the pill get, their size and how far apart their rows go.
const ROOM: f32 = 286.0;
const WORDS: (f32, f32) = (13.5, 18.0);
/// The filled bubble of the Mac; elsewhere the set has only the line one.
const BUBBLE: &str = if cfg!(target_os = "macos") { "bubble.left.fill" } else { "message-circle" };

#[derive(Clone, PartialEq)]
pub struct Talk { pub mine: bool, pub text: String, pub connecting: bool, pub speaking: bool, pub notice: String, pub looking: String, pub muted: bool,
    /// With his pointer out the eyes are there, so the words keep to one small row.
    pub pointing: bool, pub mono: bool, pub palette: bruh_figure::Palette, pub chat: Option<String>,
    /// What the button that ends it says, with what is left of the money.
    pub ends: String }
#[derive(Clone, PartialEq)]
pub struct Scene { pub talk: Option<Talk>, pub asks: Vec<Approval>, pub staged: bool, pub anchor: Anchor }

/// The same colours his face takes: cold with the user's voice and warm with his.
fn tint(mine: bool, mono: bool) -> Hsla {
    if mono { return white().opacity(if mine { 0.6 } else { 1.0 }); }
    if mine { Rgba { r: 0.36, g: 0.88, b: 1.0, a: 1.0 }.into() } else { Rgba { r: 1.0, g: 0.55, b: 0.82, a: 1.0 }.into() }
}
/// The system's orange in the dark, as for a muted microphone.
fn orange() -> Hsla { rgb(0xff9f0a).into() }
pub fn rounded() -> &'static str { if cfg!(windows) { "Segoe UI" } else { ".AppleSystemUIFontRounded" } }

/// The words of the pill, how wide they are laid and how much of their height is open.
struct Pilled { words: crate::speech::Words, wide: f32, tall: f32 }
/// Whether it goes on saying the same: a turn grows, or its end is heard better.
fn same_turn(before: &str, now: &str) -> bool { let head = |t: &str| t.trim_start().chars().take(6).collect::<String>().to_lowercase(); let (a, b) = (head(before), head(now)); a.starts_with(&b) || b.starts_with(&a) }

pub struct Card {
    room: WeakEntity<Room>, main: AnyWindowHandle,
    native: Option<Native>, placed: Option<Rect>,
    pub scene: Scene,
    pub reveal: Reveal, quiet_since: Instant, pub hover: bool,
    /// A script holds the pointer on it.
    pub forced: bool,
    born: Instant, risen: Moving, width: Moving, lit: Moving,
    /// Up there: what is being said, who says it and how tall it is.
    spoken: Spoken, his: bool, rows: Moving,
    /// How tall it came out, at its full size.
    tall: f32,
    /// The options picked of the questions, by permission, question and label.
    pub picked: Vec<(String, String, String)>,
    pub others: HashMap<(String, String), (Entity<InputState>, Subscription)>,
    ticking: Option<Task<()>>, following: Option<Task<()>>,
}

impl Card {
    pub fn new(room: WeakEntity<Room>, main: AnyWindowHandle, scene: Scene, window: &mut Window, cx: &mut Context<Self>) -> Card {
        let mut card = Card {
            room, main, native: float::native(window), placed: None,
            scene: Scene { talk: None, asks: vec![], ..scene.clone() },
            reveal: Reveal::default(), quiet_since: Instant::now(), hover: false, forced: false, born: Instant::now(), risen: Moving::new(0.0), width: Moving::new(0.0), lit: Moving::new(0.0),
            spoken: Spoken::new(cx), his: false, rows: Moving::new(0.0),
            tall: 0.0, picked: vec![], others: HashMap::new(), ticking: None, following: None,
        };
        card.appear(scene.staged, cx);
        card.set(scene, cx);
        card
    }
    /// It grows out of him as it appears, up there; beside him it is just there.
    fn appear(&mut self, staged: bool, cx: &App) {
        (self.born, self.risen, self.width, self.tall) = (Instant::now(), Moving::new(0.0), Moving::new(0.0), 0.0);
        if staged && !cx.reduce_motion() { self.risen.to(1.0, feel::spring(0.2, 0.32)); } else { self.risen.jump(1.0); }
    }
    pub fn set(&mut self, scene: Scene, cx: &mut Context<Self>) {
        self.follow(cx);
        if scene == self.scene { return; }
        if scene.staged != self.scene.staged { self.appear(scene.staged, cx); }
        if let Some(talk) = &scene.talk {
            let old = self.scene.talk.as_ref();
            if old.is_none_or(|o| o.mine != talk.mine) { self.reveal = Reveal::default(); }
            if old.is_none_or(|o| o.text != talk.text || o.mine != talk.mine) { self.reveal.set(&talk.text, bruh_voice::now()); }
            // The last words of the user may come when he is already answering: his are the ones in sight.
            let late = talk.mine && talk.speaking && self.his;
            if !talk.text.is_empty() && !late && old.is_none_or(|o| o.text != talk.text || o.mine != talk.mine) {
                if self.spoken.turn == 0 || self.his == talk.mine || !same_turn(&self.spoken.text, &talk.text) { self.his = !talk.mine; self.spoken.begin(if talk.mine { t!("Tú") } else { "Bruh" }); }
                self.spoken.say(&talk.text);
            }
            // Five seconds of quiet count from the last word, or from when the voice stopped.
            if talk.speaking || old.is_none_or(|o| o.text != talk.text || o.speaking != talk.speaking) { self.quiet_since = Instant::now(); }
        }
        self.picked.retain(|(a, ..)| scene.asks.iter().any(|x| x.id == *a));
        self.others.retain(|(a, _), _| scene.asks.iter().any(|x| x.id == *a));
        self.scene = scene;
        self.tick(cx);
        cx.notify();
    }
    pub fn talking(&self) -> bool {
        self.scene.talk.as_ref().is_some_and(|t| !t.text.is_empty() && t.looking.is_empty() && (t.speaking || self.quiet_since.elapsed().as_secs_f32() < QUIET))
    }

    /// The pill has words: somebody is talking, or there has not been time to read what was said.
    fn said(&self, talk: &Talk) -> bool {
        let long = if self.his { (QUIET + self.spoken.text.chars().count() as f32 * 0.05).min(LONGEST) } else { QUIET };
        !self.spoken.text.is_empty() && talk.looking.is_empty() && (self.his || !talk.muted) && (talk.speaking && self.his || self.quiet_since.elapsed().as_secs_f32() < long)
    }

    // MARK: Its clock

    /// How often something on it changes by itself; nothing when only a permission waits.
    fn pace(&self, cx: &App) -> Option<u64> {
        let still = cx.reduce_motion();
        if !still && (self.rows.moving() || self.risen.moving() || self.width.moving() || self.lit.moving()) { return Some(16); }
        let talk = self.scene.talk.as_ref()?;
        if !still && (!self.reveal.done() || self.scene.staged && self.spoken.busy(Instant::now())) { return Some(16); }
        let talking = self.talking();
        // The dot breathes while it waits for words and the colours of the pill drift while it is there.
        let breathing = !talking && !talk.muted;
        if !still && (breathing || self.scene.staged && (talking || talk.speaking)) { return Some(33); }
        // Its colours drift while it is there.
        if !still && self.scene.staged { return Some(83); }
        (talking || self.hover || self.said(talk)).then_some(250)
    }
    pub fn tick(&mut self, cx: &mut Context<Self>) {
        if self.ticking.is_some() || self.pace(cx).is_none() { return; }
        self.ticking = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(Some(wait)) = this.update(cx, |card, cx| card.pace(cx)) else { break };
                cx.background_executor().timer(Duration::from_millis(wait)).await;
                if this.update(cx, |card, cx| card.beat(cx)).is_err() { return; }
            }
            let _ = this.update(cx, |card, _| card.ticking = None);
        }));
    }
    fn beat(&mut self, cx: &mut Context<Self>) {
        if self.scene.talk.is_some() { self.reveal.step(bruh_voice::now()); }
        // A hover that was never told to leave.
        if self.hover && !self.forced && let Some(at) = self.placed && !at.has(float::pointer()) { self.hover = false; }
        cx.notify();
    }
    /// While he goes somewhere, it goes with him.
    fn follow(&mut self, cx: &mut Context<Self>) {
        if self.following.is_some() { return; }
        let room = self.room.clone();
        self.following = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(16)).await;
                let Ok((anchor, moving)) = room.update(cx, |room, cx| (super::anchor(room, cx), float::moving(room, cx))) else { break };
                if this.update(cx, |card, cx| if card.scene.anchor != anchor { card.scene.anchor = anchor; card.place(cx); cx.notify(); }).is_err() { return; }
                if !moving { break; }
            }
            let _ = this.update(cx, |card, _| card.following = None);
        }));
    }

    // MARK: Its window

    #[cfg(feature = "puppet")]
    pub fn placed(&self) -> Option<Rect> { self.placed }

    fn measured(&mut self, tall: f32, cx: &mut Context<Self>) {
        if (tall - self.tall).abs() < 0.5 { return; }
        self.tall = tall;
        self.place(cx);
        cx.notify();
    }
    /// As wide as the card will be, or still is.
    fn room_width(&self) -> f32 { self.width.goal().max(self.width.value()).ceil() }
    fn place(&mut self, cx: &mut Context<Self>) {
        let (Some(native), true) = (self.native, self.tall > 0.0) else { return };
        let rect = place::airy(place::frame(self.scene.anchor, self.room_width(), self.tall.ceil(), self.scene.staged), self.scene.anchor.unit);
        if self.placed == Some(rect) { return; }
        let first = self.placed.replace(rect).is_none();
        cx.spawn(async move |_, _| {
            if first { float::dress(native, 0); float::keys_if_needed(native); }
            float::place(native, rect);
            // A script draws it without showing it: a made up permission must never land on the user's own screen.
            if first && !crate::notch::scripted() { float::front(native); }
        }).detach();
    }

    // MARK: What is asked of it

    fn mute(&mut self, cx: &mut Context<Self>) {
        let _ = self.room.update(cx, |room, cx| {
            match room.body.call.lock().unwrap().as_ref() { Some((_, call)) => call.mute(!call.muted()), None => room.parts.call.muted = !room.parts.call.muted }
            cx.notify();
        });
    }
    fn hang(&mut self, cx: &mut Context<Self>) {
        let _ = self.room.update(cx, |room, cx| { room.body.hang(); room.line = CallLine::default(); cx.notify(); });
    }
    fn open_chat(&mut self, cx: &mut Context<Self>) {
        let (room, main, chat) = (self.room.clone(), self.main, self.scene.talk.as_ref().and_then(|t| t.chat.clone()));
        cx.defer(move |cx| {
            let _ = main.update(cx, |_, window, cx| { let _ = room.update(cx, |room, cx| { if chat.is_some() { room.show(chat, window, cx); } stage::open(room, stage::Page::Chat, window, cx) }); });
        });
    }
    pub fn answer(&mut self, ask: &str, answer: Answer, cx: &mut Context<Self>) {
        let _ = self.room.update(cx, |room, cx| room.decide(ask, answer, cx));
    }

    // MARK: Its drawing

    fn button(&self, id: &'static str, label: String, symbol: &'static str, ink: Hsla, k: f32) -> crate::feel::Tap {
        tap(id, move |press, _, _| div().size(px(BUTTON * k * press.scale)).rounded_full().bg(white().opacity(0.12)).flex().items_center().justify_center()
            .child(icon(symbol).bold(true).size(px(14.0 * k * press.scale)).text_color(ink)))
            .size(px(BUTTON * k)).aria_label(label)
    }
    /// The letters of the line, the newest still appearing.
    fn caption(&self, still: bool, text: &str, room: usize, lines: usize, size: f32) -> Div {
        let letters: Vec<(char, f32)> = if still { text.chars().map(|c| (c, 1.0)).collect() } else { self.reveal.letters(room) };
        let mut said = String::new();
        let inks: Vec<(std::ops::Range<usize>, HighlightStyle)> = letters.iter().map(|&(c, alpha)| {
            let from = said.len();
            said.push(c);
            (from..said.len(), HighlightStyle { color: Some(white().opacity(alpha)), ..Default::default() })
        }).collect();
        let text = div().w_full().font_family(rounded()).text_size(px(size)).line_height(px((size * 1.26).round())).font_weight(FontWeight::MEDIUM).text_color(white());
        let said = StyledText::new(said).with_highlights(inks);
        if lines == 1 { text.truncate().child(said) } else { text.line_clamp(lines).child(said) }
    }
    /// The voice: who speaks and what, or what it waits for, and the buttons that act on the call.
    fn voice(&mut self, talk: &Talk, small: bool, k: f32, words: Option<Pilled>, cx: &mut Context<Self>) -> Div {
        let still = cx.reduce_motion();
        let talking = self.talking();
        let color = tint(talk.mine, talk.mono);
        let status = if !talk.looking.is_empty() { talk.looking.clone() } else if talk.muted { t!("Micrófono apagado").into() } else if talk.connecting { t!("Conectando…").into() } else { t!("Te escucho").into() };
        // The dot of who speaks; it breathes while it waits for words.
        let dot = |color: Hsla, breathes: bool| {
            let t = (self.born.elapsed().as_secs_f32() % 1.4) / 0.7;
            let along = if t > 1.0 { 2.0 - t } else { t };
            div().size(px(6.0 * k)).flex_none().rounded_full().bg(color).opacity(if breathes && !still { mix(0.35, 1.0, ease_in_out(along)) } else { 1.0 })
        };
        let words_row = div().flex_1().min_w_0().flex().items_center().gap(px(8.0 * k));
        let pill = self.scene.staged && !small;
        let said = words.is_some();
        let words = if let Some(p) = words {
            // The words are laid at the size they are going to have, and the pill opens over them: no row is broken twice.
            words_row.child(div().flex_1().min_w_0().h(px(p.tall)).overflow_hidden().child(div().w(px(p.wide)).font_family(rounded()).text_size(px(WORDS.0)).line_height(px(WORDS.1)).font_weight(FontWeight::MEDIUM).text_color(white()).child(p.words)))
        } else if talking && !pill && (self.scene.staged || small) {
            // One row under the notch: who speaks is the colour of the dot.
            words_row.child(dot(color, false)).child(div().flex_1().min_w_0().child(self.caption(still, &talk.text, if small { 27 } else { 32 }, 1, if small { 11.0 } else { 12.0 } * k)))
        } else if talking && !pill {
            words_row.child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0 * k))
                .child(div().font_family(rounded()).text_size(px(10.0 * k)).line_height(px(13.0 * k)).font_weight(FontWeight::BOLD).text_color(color).child(if talk.mine { t!("Tú") } else { "Bruh" }))
                .child(self.caption(still, &talk.text, Reveal::ROOM, 2, 13.5 * k)))
        } else {
            let color = if talk.muted { orange() } else { tint(talk.looking.is_empty(), talk.mono) };
            words_row.child(dot(color, !talk.muted)).child(div().flex_1().min_w_0().truncate().font_family(rounded()).text_size(px(if small { 11.0 } else { 12.0 } * k)).font_weight(FontWeight::MEDIUM).text_color(white().opacity(0.75)).child(status))
        };
        let swap = if pill { if said { 4 + self.spoken.turn } else { 0 } } else { usize::from(talking) * 2 + usize::from(talking && talk.mine) };
        // Words and states swap by fading.
        let words = feel::arrive(("callcard-words", swap), words, if still { 0.0 } else { 0.2 }, point(0.0, 0.0), ease_in_out);
        let mut row = div().flex().items_center().gap(px(8.0 * k)).min_h(px(BUTTON * k)).child(words);
        if self.hover || talk.muted {
            let (label, symbol, ink) = if talk.muted { (t!("Encender el micrófono"), "mic.slash.fill", orange()) } else { (t!("Apagar el micrófono"), "mic.fill", white().opacity(0.8)) };
            row = row.child(self.button("callcard-mic", label.into(), symbol, ink, k).on_click(cx.listener(|card, _, _, cx| card.mute(cx))));
        }
        if self.hover { row = row.child(self.button("callcard-chat", t!("Abrir el chat").into(), BUBBLE, white().opacity(0.8), k).on_click(cx.listener(|card, _, _, cx| card.open_chat(cx)))); }
        if !small || self.hover { row = row.child(self.button("callcard-end", talk.ends.clone(), "xmark", white().opacity(0.8), k).on_click(cx.listener(|card, _, _, cx| card.hang(cx)))); }
        row
    }
    fn run(text: &str, weight: FontWeight) -> TextRun {
        let mut font = font(rounded());
        font.weight = weight;
        TextRun { len: text.len(), font, color: white(), background_color: None, underline: None, strikethrough: None }
    }
    /// What the pill says now, and the room it takes.
    fn pilled(&mut self, still: bool, window: &mut Window) -> Pilled {
        let now = Instant::now();
        self.spoken.step(still, now);
        let (line, wake) = self.spoken.line(still, now);
        let name = line.marks[0].0.end;
        let runs = [Self::run(&line.text[..name], FontWeight::SEMIBOLD), Self::run(&line.text[name..], FontWeight::MEDIUM)];
        let lines = window.text_system().shape_text(line.text.clone().into(), px(WORDS.0), &runs, Some(px(ROOM)), None).unwrap_or_default();
        let rows: usize = lines.iter().map(|l| 1 + l.wrap_boundaries().len()).sum();
        let wide = if rows > 1 { ROOM } else { lines.first().map_or(0.0, |l| f32::from(l.width()).ceil() + 1.0).min(ROOM) };
        let tall = rows.max(1) as f32 * WORDS.1;
        if still || self.rows.goal() == 0.0 { self.rows.jump(tall) } else if self.rows.goal() != tall { self.rows.to(tall, feel::smooth(0.2)) }
        Pilled { words: self.spoken.words(line, wake), wide, tall: self.rows.value() }
    }
    /// As wide as what it says and its buttons, when there is not much to say.
    fn fit(&self, talk: &Talk, small: bool, sides: (f32, f32), window: &mut Window) -> f32 {
        let status = if !talk.looking.is_empty() { talk.looking.clone() } else if talk.muted { t!("Micrófono apagado").into() } else if talk.connecting { t!("Conectando…").into() } else { t!("Te escucho").into() };
        let size = if small { 11.0 } else { 12.0 };
        let runs = [Self::run(&status, FontWeight::MEDIUM)];
        let text = f32::from(window.text_system().shape_line(status.into(), px(size), &runs, None).width);
        sides.0 + 6.0 + 8.0 + text.ceil() + 1.0 + self.buttons(talk, small) + sides.1
    }
    /// The room of the ones there are now.
    fn buttons(&self, talk: &Talk, small: bool) -> f32 { (usize::from(self.hover || talk.muted) + usize::from(self.hover) + usize::from(!small || self.hover)) as f32 * (8.0 + BUTTON) }
}

impl Render for Card {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_fields(window, cx);
        let still = cx.reduce_motion();
        if still { self.reveal.finish(); }
        let (talk, asks, staged) = (self.scene.talk.clone(), self.scene.asks.clone(), self.scene.staged);
        let talking = self.talking();
        let small = asks.is_empty() && talk.as_ref().is_some_and(|t| t.pointing);
        let notice = talk.as_ref().map(|t| t.notice.clone()).unwrap_or_default();
        let (left, right, top) = if small { (10.0, if self.hover { 5.0 } else { 10.0 }, 4.0) } else if staged { (11.0, 6.0, 5.0) } else { (13.0, 8.0, 8.0) };
        // Under the notch it is a pill as wide as what is said, or as what it asks.
        let pill = staged && !small;
        let words = talk.clone().filter(|t| pill && self.said(t)).map(|_| self.pilled(still, window));
        let full = if small { place::SLIM } else if pill && asks.is_empty() { ROOM + 140.0 } else if pill { place::ISLAND + 40.0 } else { place::WIDTH };
        let wide = talking && !pill || !asks.is_empty() || !notice.is_empty() && !pill;
        let fit = match (&talk, &words) {
            (Some(t), Some(p)) if !wide => left + p.wide + self.buttons(t, small) + right,
            (Some(t), None) if !wide => self.fit(t, small, (left, right), window).max(if notice.is_empty() || !pill { 0.0 } else { place::ISLAND }).min(full),
            _ => full,
        };
        if words.is_none() { self.rows.jump(0.0); }
        let lively = talking || talk.as_ref().is_some_and(|t| t.speaking);
        let goal_lit = lively as u8 as f32;
        if still || self.width.goal() == 0.0 { self.width.jump(fit); self.lit.jump(goal_lit); }
        else {
            self.width.to(fit, feel::smooth(if wide == (self.width.goal() >= full) { 0.18 } else { 0.2 }));
            self.lit.to(goal_lit, feel::smooth(0.2));
        }
        let risen = self.risen.value();
        // It grows out of him: from a third of its size, from the top.
        let k = 0.35 + 0.65 * risen;
        let (width, lit) = (self.width.value(), self.lit.value().clamp(0.0, 1.0));
        let mono = talk.as_ref().is_some_and(|t| t.mono);
        let surface = if staged {
            let colours = talk.as_ref().map_or_else(|| pill::colours(bruh_figure::LOOKS[0], mono), |t| pill::colours(t.palette, t.mono));
            let t = if still { 0.0 } else { self.born.elapsed().as_secs_f32() };
            canvas(|_, _, _| {}, move |bounds, _, window, cx| pill::paint(bounds, colours, lit, t, window, cx)).absolute().inset_0().into_any_element()
        } else {
            let round = if small { 10.0 } else { 18.0 };
            // Out of him, of his tab or of his icon, never on its own in the air.
            let tip = self.placed.map(|at| place::tip(self.scene.anchor, at, width, self.tall, round));
            canvas(|_, _, _| {}, move |bounds, _, window, _| island::card(bounds, round, tip, window)).absolute().inset_0().into_any_element()
        };
        let mut card = div().id("callcard").relative().w(px(width * k)).flex_none().pl(px(left * k)).pr(px(right * k)).py(px(top * k)).flex().flex_col().gap(px(8.0 * k))
            .opacity(risen.clamp(0.0, 1.0))
            .on_hover(cx.listener(|card, on: &bool, _, cx| { card.hover = *on; card.tick(cx); cx.notify(); }))
            .child(surface);
        if let Some(talk) = &talk {
            card = card.child(self.voice(talk, small, k, words, cx));
            if !notice.is_empty() && !small { card = card.child(div().text_size(px(10.5 * k)).line_height(px(13.0 * k)).text_color(white().opacity(0.6)).child(notice)); }
        }
        for a in &asks {
            if talk.is_some() { card = card.child(div().h(px(1.0)).flex_none().bg(white().opacity(0.12))); }
            card = card.child(self.asked(a, staged, cx));
        }
        if !still && self.risen.moving() { window.request_animation_frame(); }
        self.place(cx);
        self.tick(cx);
        let me = cx.entity();
        div().id("callcard-room").aria_label(t!("Charla con Bruh")).size_full().relative().font_family(".SystemUIFont").text_color(white())
            .child(div().absolute().left_0().top(px(place::EDGE / 2.0 + place::AIR)).w_full().flex().justify_center()
                .on_children_prepainted(move |bounds, _, cx| {
                    let Some(tall) = bounds.first().map(|b| f32::from(b.size.height)) else { return };
                    let (me, k) = (me.clone(), k.max(0.1));
                    cx.defer(move |cx| me.update(cx, |card, cx| card.measured(tall / k, cx)));
                })
                // As tall as it is going to be: its window opens once, and not at every step.
                .child(div().flex().flex_col().items_center().min_h(px(if pill && asks.is_empty() && self.rows.goal() > 0.0 { self.rows.goal().max(BUTTON) + 2.0 * top } else { 0.0 })).child(card)))
    }
}
