//! What he says next to his head, and the small line he shouts with the music: Speech.swift and AppDelegate+Chat.swift.
use super::{aloud, appearing, hub::*, native, person::run_later, place::*};
use crate::{feel::Moving, look::{icon, press}, room::Room};
use bruh_system::{chime::Chime, music::News as Tune, rhythm::Kind};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc, time::{Duration, Instant}};

/// What its button does.
#[derive(Clone, PartialEq, Debug)]
pub enum Act { Chat(String), Dance, Song(String), Music, Company(crate::life::Press) }

#[derive(Clone, PartialEq, Debug)]
pub struct Speech {
    pub text: String,
    /// The single button of a notice.
    pub action: Option<(&'static str, Act)>,
    /// A single line, without a card: its icon and how long it lasts.
    pub note: Option<(&'static str, f32)>,
    /// What a touch on the line does.
    pub run: Option<Act>,
    /// Stays until it is answered or replaced.
    pub stays: bool,
    /// Waits for a person who is away from the computer.
    pub waits: bool,
    /// A notice of the company, drawn with its own buttons.
    pub remark: Option<bruh_system::companion::Remark>,
    /// What the limits say: only its logo and its words, a line for each.
    pub news: Vec<crate::usage::Told>,
}
impl Speech {
    pub fn plain(text: impl Into<String>) -> Speech { Speech { text: text.into(), action: None, note: None, run: None, stays: false, waits: false, remark: None, news: vec![] } }
    pub fn news(news: Vec<crate::usage::Told>) -> Speech {
        let text = news.iter().map(|n| n.text.as_str()).collect::<Vec<_>>().join("\n");
        Speech { note: Some(("gauge", aloud::stay(&news))), waits: true, news, ..Speech::plain(text) }
    }
    pub fn seconds(&self) -> f32 { self.note.map(|n| n.1).unwrap_or_else(|| (if self.waits { 11.0f32 } else { 5.5 }).max(self.text.split(' ').filter(|w| !w.is_empty()).count() as f32 * 0.42 + 3.5)) }
    /// About how tall its card comes out, to choose above or below before it is drawn.
    pub fn height(&self) -> f32 {
        if self.note.is_some() { return 44.0 + 18.0 * self.news.len().saturating_sub(1) as f32; }
        if let Some(r) = &self.remark { return super::remark::height(r); }
        let lines = self.text.split('\n').map(|l| l.chars().count().div_ceil(33).max(1)).sum::<usize>() as f32;
        8.0 * 2.0 + 8.0 + 18.0 + lines * 16.0 + if self.action.is_some() { 27.0 } else { 0.0 }
    }
}

/// The window is wider and taller than what it shows: the card is placed inside it and the rest lets the clicks through.
const ROOM: (f32, f32) = (560.0, 320.0);
pub const WIDTH: f32 = 262.0;

pub struct Bubble {
    pub speech: Speech, pub shown: Option<Shown<Balloon>>,
    /// The window on screen, the head it speaks from, and whether it is over it.
    pub at: Rect, pub head: (f32, f32), pub above: bool, pub screen: Screen,
    /// Said from his mouth, to a side of him.
    side: Option<aloud::Side>,
    since: Instant, born: Instant, pub hover: bool, pub grown: Moving,
    /// The ⋯ of a notice is open.
    pub more: bool,
    /// Where the card is inside the window, in points.
    pub card: Rc<Cell<Rect>>,
}

impl Hub {
    pub fn speak(&mut self, speech: Speech, cx: &mut Context<Self>) {
        if !self.c.on || self.body.calling() { return; }
        if self.c.hidden { self.news(true, cx); }
        // What he shouts with the music stays silent: it would sound on top of the song.
        if speech.note.is_none() || !speech.news.is_empty() { self.body.chimes.play(Chime::Notice); }
        self.bubble_hush(cx);
        let ((hx, mut hy), mut radius) = self.head();
        if std::mem::take(&mut self.chest) { (hy, radius) = (hy + radius * 1.6, 0.0); }
        let screen = self.screen;
        let u = screen.unit;
        let above = hy - radius - speech.height() * u >= screen.usable.y;
        let (w, h) = (ROOM.0 * u, ROOM.1 * u);
        let top = if above { (hy - radius - h).max(screen.usable.y) } else { hy + radius };
        let tall = if above { hy - radius - top } else { h.min(screen.full.bottom() - top) };
        let at = Rect { x: (hx - w / 2.0).round(), y: top.round(), w, h: tall.max(44.0 * u).round() };
        // Put away in the notch or in the bar he has no mouth to say it from.
        let beside = (!speech.news.is_empty() && !(self.c.hidden && self.tabless())).then(|| { let (head, radius) = self.head(); aloud::place(&speech.news, head, radius, screen) });
        let (side, at) = beside.map_or((None, at), |(side, at)| (Some(side), at));
        let card: Rc<Cell<Rect>> = Rc::default();
        self.bubble = Some(Bubble { speech, shown: None, at, head: (hx, hy), above, screen, side, since: Instant::now(), born: Instant::now(), hover: false, more: false, grown: appearing(self.still), card });
        self.open(BUBBLE, at, (at.w / u, at.h / u), 2, |hub, _, cx| cx.new(|cx| { let watch = cx.observe(&hub, |_, _, cx| cx.notify()); Balloon { hub, _watch: watch } }), |h, mut shown, _| {
            let mut ops = vec![];
            shown.pass(true, &mut ops);
            // He does not speak on the way: the first letter waits for him to land.
            let lands = h.glide.map_or_else(Instant::now, |(_, _, start)| (start + Duration::from_secs_f32(h.glide_time)).max(Instant::now()));
            if let Some(b) = &mut h.bubble {
                ops.push(Op::Place(shown.native, b.at));
                // It grows from the moment it can be seen.
                (b.since, b.born, b.grown) = (Instant::now(), Instant::now(), appearing(h.still));
                if b.side.is_some() { (b.since, b.born) = (lands, lands); }
                b.shown = Some(shown);
            }
            run_later(ops);
        }, cx);
        self.tick_soon(cx);
    }
    pub fn bubble_hush(&mut self, cx: &mut Context<Self>) { self.rounds[BUBBLE] += 1; if let Some(w) = self.bubble.take().and_then(|b| b.shown) { shut(w.window, cx) } }
    /// Says it in his balloon when nobody is looking at the window of the chat.
    pub fn tell(&mut self, chat: String, text: String, quiet: bool, away: bool, cx: &mut Context<Self>) {
        if !self.c.on { return; }
        if self.c.hidden { self.news(true, cx); }
        // The notice of the system takes its place; with those off, or nobody to give them, the bubble.
        if !away || (!quiet && crate::life::native_notices()) { return; }
        self.speak(Speech { action: Some((t!("Ver"), Act::Chat(chat))), waits: true, ..Speech::plain(text) }, cx);
    }
    pub fn tune(&mut self, news: &Tune, cx: &mut Context<Self>) {
        if !self.c.on || self.c.hidden { return; }
        match news {
            Tune::IdleSong { offer: Some(text), .. } if !self.still => self.speak(Speech { action: Some((t!("Bailar"), Act::Dance)), waits: true, ..Speech::plain(text.clone()) }, cx),
            Tune::Moment(moment) => {
                let moment = moment.clone();
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(400)).await;
                    let _ = this.update(cx, |h, cx| {
                        let busy = h.c.hidden || h.work.working || h.talk.is_some() || h.work.reading || h.bubble.is_some() || h.kind != Kind::Music;
                        if !busy { let chest = h.chat_open(cx); h.moment(&moment.text, moment.recommendation, chest, cx); }
                    });
                }).detach();
            }
            _ => {}
        }
    }
    /// The small chat hangs over his head (`bubble.isShown`). It asks the window, so never from inside its own turn.
    fn chat_open(&self, cx: &App) -> bool { self.room.upgrade().is_some_and(|r| r.read(cx).parts.stage.card_rect().is_some()) }
    /// A note goes over his head; with the chat open there, on his chest.
    pub fn moment(&mut self, text: &str, recommendation: bool, chest: bool, cx: &mut Context<Self>) {
        self.chest = chest;
        self.speak(Speech { note: Some(if recommendation { ("list-music", 9.0) } else { ("audio-lines", 2.2) }), run: recommendation.then(|| Act::Song(text.to_string())), ..Speech::plain(text) }, cx);
    }
    pub fn act(&mut self, act: Act, cx: &mut Context<Self>) {
        self.bubble_hush(cx);
        match act {
            Act::Chat(chat) => self.open_chat(Some(chat), cx),
            Act::Song(title) => self.ask(cx, move |room, _, _| if let Some(m) = &mut room.music { m.play_suggestion(&title) }),
            Act::Dance => self.ask(cx, |room, _, cx| {
                if room.music.is_none() { room.tune(true, cx); }
                let problem = room.music.as_mut().map(|m| { m.start(); m.view.problem.clone() }).unwrap_or_default();
                if !problem.is_empty() { if let Some(hub) = room.parts.float.hub() { hub.update(cx, |h, cx| h.speak(Speech { action: Some((t!("Ver"), Act::Music)), ..Speech::plain(problem) }, cx)); } }
            }),
            Act::Music => self.ask(cx, |room: &mut Room, window, cx| crate::stage::open(room, crate::stage::Page::Music, window, cx)),
            Act::Company(press) => self.ask(cx, move |room, window, cx| crate::life::press(room, press, window, cx)),
        }
    }
    pub fn tick_bubble(&mut self, pointer: (f32, f32), cx: &mut Context<Self>) -> bool {
        let Some(b) = &mut self.bubble else { return false };
        let u = b.screen.unit;
        let card = b.card.get();
        let over = card.w > 0.0 && Rect { x: b.at.x + card.x * u, y: b.at.y + card.y * u, w: card.w * u, h: card.h * u }.has(pointer);
        if over != b.hover { b.hover = over; cx.notify(); }
        if let Some(shown) = &mut b.shown { shown.pass(!over, &mut self.ops); }
        if over { b.since = Instant::now(); }
        let seconds = b.speech.seconds();
        if !b.speech.stays && b.since.elapsed().as_secs_f32() >= seconds {
            // Nobody there to read it: it waits.
            if b.speech.waits && native::idle() > seconds as f64 { b.since = Instant::now(); } else { self.bubble_hush(cx); cx.notify(); return false; }
        }
        let near = self.bubble.as_ref().is_some_and(|b| b.at.has(pointer));
        near
    }
}

/// The corner of SwiftUI, `.continuous`: it starts to turn earlier than a circle. Points from the top left of a `w` by `h` box.
fn corners(w: f32, h: f32, r: f32) -> [[(f32, f32); 10]; 4] {
    let r = r.min(w.min(h) / (2.0 * 1.528665));
    // From the edge that comes in to the edge that goes out, as distances from the corner along each.
    const AT: [(f32, f32); 10] = [(1.528665, 0.0), (1.088493, 0.0), (0.868407, 0.0), (0.631494, 0.074911), (0.372824, 0.16906), (0.16906, 0.372824), (0.074911, 0.631494), (0.0, 0.868407), (0.0, 1.088493), (0.0, 1.528665)];
    [AT.map(|(a, b)| (w - a * r, b * r)), AT.map(|(a, b)| (w - b * r, h - a * r)), AT.map(|(a, b)| (a * r, h - b * r)), AT.map(|(a, b)| (b * r, a * r))]
}
fn squircle(path: &mut PathBuilder, at: Bounds<Pixels>, r: f32, inset: f32) {
    let c = corners(f32::from(at.size.width) - inset * 2.0, f32::from(at.size.height) - inset * 2.0, r - inset);
    let p = |q: (f32, f32)| at.origin + point(px(q.0 + inset), px(q.1 + inset));
    path.move_to(p(c[3][9]));
    for k in c {
        path.line_to(p(k[0]));
        for i in [0, 3, 6] { path.cubic_bezier_to(p(k[i + 3]), p(k[i + 1]), p(k[i + 2])); }
    }
    path.close();
}
/// Behind its words: the dark card with its fine light edge.
pub fn ground(radius: f32, ink: Hsla, edge: Hsla) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, _| {
        for (mut path, inset, colour) in [(PathBuilder::fill(), 0.0, ink), (PathBuilder::stroke(px(1.0)), 0.5, edge)] {
            squircle(&mut path, b, radius, inset);
            if let Ok(path) = path.build() { window.paint_path(path, colour); }
        }
    }).absolute().inset_0()
}

/// Keeps where the card came out, for the pointer.
fn measure(card: Rc<Cell<Rect>>) -> AnyElement {
    canvas(move |bounds, _, _| card.set(Rect { x: f32::from(bounds.origin.x), y: f32::from(bounds.origin.y), w: f32::from(bounds.size.width), h: f32::from(bounds.size.height) }), |_, _, _, _| {}).absolute().inset_0().into_any_element()
}

pub struct Balloon { hub: Entity<Hub>, _watch: Subscription }
/// The tip of the card: 16 by 8, at `x` from its left.
fn tip(x: f32, k: f32, below: bool, ink: Hsla) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, _| {
        let at = |dx: f32, dy: f32| b.origin + point(px(x + dx * k), px(dy * k));
        let mut path = PathBuilder::fill();
        let (base, peak) = if below { (0.0, 8.0) } else { (8.0, 0.0) };
        path.move_to(at(-8.0, base));
        path.line_to(at(0.0, peak));
        path.line_to(at(8.0, base));
        path.close();
        if let Ok(path) = path.build() { window.paint_path(path, ink); }
    }).w(px(WIDTH * k)).h(px(8.0 * k))
}
impl Render for Balloon {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let h = self.hub.read(cx);
        let Some(b) = &h.bubble else { return div().into_any_element() };
        let (speech, hover, above, still) = (b.speech.clone(), b.hover, b.above, h.still);
        let (grown, card, more) = (b.grown.value(), b.card.clone(), b.more);
        let side = b.side;
        // The words write themselves; for who asked for less motion they are already there.
        let age = if still { f32::MAX } else { b.born.elapsed().as_secs_f32() };
        if let Some(side) = side {
            if age < aloud::done(&speech.news) { window.request_animation_frame(); }
            return aloud::pill(&speech.news, side, age, measure(card), window);
        }
        if speech.news.iter().any(|n| age < crate::usage::written(&n.text)) { window.request_animation_frame(); }
        if b.grown.moving() { window.request_animation_frame(); }
        let u = b.screen.unit;
        // The head and the screen, in points from the left of the window.
        let (head, left, right) = ((b.head.0 - b.at.x) / u, (b.screen.usable.x - b.at.x) / u, (b.screen.usable.right() - b.at.x) / u);
        let k = if still { 1.0 } else { 0.8 + 0.2 * grown };
        let opacity = grown.clamp(0.0, 1.0);
        let font = if cfg!(windows) { "Segoe UI" } else { ".AppleSystemUIFontRounded" };
        let (white, ink) = (hsla(0.0, 0.0, 1.0, 1.0), hsla(0.0, 0.0, 0.0, 0.88));
        let line = hsla(0.0, 0.0, 1.0, 0.17);
        // How wide it is and where its left goes, at full size.
        let wide = match speech.note {
            Some(_) => {
                let mut f = window.text_style().font();
                (f.family, f.weight) = (font.into(), FontWeight::SEMIBOLD);
                let measure = |s: &str| f32::from(window.text_system().shape_line(s.to_string().into(), px(12.0), &[TextRun { len: s.len(), font: f.clone(), color: white, background_color: None, underline: None, strikethrough: None }], None).width);
                let run = speech.run.is_some();
                22.0 + 13.0 + 6.0 + speech.text.split('\n').map(measure).fold(0.0, f32::max) + if run { 6.0 + measure(t!("Prueba")) + 6.0 + 11.0 } else { 0.0 } + 2.0
            }
            None => WIDTH,
        };
        let outer = wide + 16.0;
        let x = (head - outer / 2.0).max(left).min(right - outer);
        let tail = ((head - x) / outer).clamp(0.0, 1.0);
        // It grows out of its tail.
        let anchor = x + outer * tail;
        let from = anchor - outer * tail * k;
        let hub = self.hub.clone();
        let measure = measure(card);
        let body: AnyElement = match speech.note {
            None if speech.remark.is_some() => {
                let tip_at = ((tail * outer - 8.0) / WIDTH).clamp(0.0, 1.0);
                let tip_x = (WIDTH * tip_at).clamp(24.0, WIDTH - 24.0) * k;
                let c = super::remark::card(&hub, speech.remark.clone().unwrap_or_default(), more, k).child(measure);
                div().flex().flex_col().when(!above, |d| d.child(tip(tip_x, k, false, ink))).child(c).when(above, |d| d.child(tip(tip_x, k, true, ink))).into_any_element()
            }
            Some(_) if !speech.news.is_empty() => div().relative().flex().flex_col().gap(px(3.0 * k)).px(px(11.0 * k)).py(px(6.0 * k)).rounded(px(14.0 * k)).bg(ink)
                .border_1().border_color(line).font_family(font).text_size(px(12.0 * k)).line_height(px(15.0 * k)).font_weight(FontWeight::SEMIBOLD).text_color(white).whitespace_nowrap()
                .children(speech.news.iter().map(|n| div().flex().items_center().gap(px(6.0 * k)).child(crate::notch::crew::logo(n.client, 14.0 * k, 1.0)).child(crate::usage::writing(&n.text, age, white))))
                .child(measure).into_any_element(),
            Some((symbol, _)) => {
                let run = speech.run.clone();
                let has = run.is_some();
                let pill = div().id("note").relative().flex().items_center().gap(px(6.0 * k)).h(px(28.0 * k)).px(px(11.0 * k)).rounded_full().bg(ink)
                    .border_1().border_color(if hover && has { rgba(0x00c7becc).into() } else { line })
                    .font_family(font).text_size(px(12.0 * k)).text_color(white).whitespace_nowrap()
                    .child(icon(symbol).size(px(14.0 * k)).text_color(white))
                    .when(has, |d| d.child(div().text_color(white.opacity(0.6)).child(t!("Prueba"))))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(speech.text.clone()))
                    .when(has, |d| d.child(icon("arrow-up-right").size(px(14.0 * k)).text_color(white.opacity(0.6))))
                    .child(measure);
                match run {
                    Some(act) => press(pill).aria_label(SharedString::from(tf!("Buscar {}", speech.text))).on_click(move |_, _, cx| hub.update(cx, |h, cx| h.act(act.clone(), cx))).into_any_element(),
                    None => pill.into_any_element(),
                }
            }
            None => {
                let tip_at = ((tail * outer - 8.0) / WIDTH).clamp(0.0, 1.0);
                let tip_x = (WIDTH * tip_at).clamp(24.0, WIDTH - 24.0) * k;
                let mut c = div().relative().flex().flex_col().gap(px(5.0 * k)).w(px(WIDTH * k)).px(px(12.0 * k)).py(px(9.0 * k))
                    .font_family(font).text_color(white).child(ground(17.0 * k, ink, line))
                    .child(div().text_size(px(13.0 * k)).line_height(px(16.0 * k)).font_weight(FontWeight::MEDIUM).child(speech.text.clone()));
                if let Some((title, act)) = speech.action.clone() {
                    let (no, yes, dance) = (hub.clone(), hub.clone(), matches!(act, Act::Dance));
                    c = c.child(div().flex().items_center().justify_between()
                        .child(press(div().id("no").ml(px(-6.0 * k)).w(px(25.0 * k)).h(px(22.0 * k)).flex().items_center().justify_center())
                            .aria_label(t!("Cerrar")).child(icon("x").size(px(14.0 * k)).text_color(white.opacity(0.75))).on_click(move |_, _, cx| no.update(cx, |h, cx| {
                                // Whoever closes the offer to dance is left alone for a week.
                                if dance { h.ask(cx, |room: &mut Room, _, _| bruh_system::rhythm::DanceOffer { store: room.body.prefs.clone() }.rest(true, bruh_system::words::now())); }
                                h.bubble_hush(cx); cx.notify();
                            })))
                        .child(press(div().id("yes").px(px(11.0 * k)).py(px(4.0 * k)).rounded_full().bg(white).text_color(hsla(0.0, 0.0, 0.0, 1.0)).text_size(px(12.0 * k)).line_height(px(15.0 * k)).font_weight(FontWeight::SEMIBOLD))
                            .child(title).on_click(move |_, _, cx| yes.update(cx, |h, cx| h.act(act.clone(), cx)))));
                }
                c = c.child(measure);
                div().flex().flex_col().when(!above, |d| d.child(tip(tip_x, k, false, ink))).child(c).when(above, |d| d.child(tip(tip_x, k, true, ink))).into_any_element()
            }
        };
        div().size_full().relative()
            .child(div().absolute().left(px(from)).p(px(8.0 * k)).opacity(opacity).when(above, |d| d.bottom(px(0.0))).when(!above, |d| d.top(px(0.0))).child(body))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::Speech;
    #[test]
    fn words_last_as_long_as_they_take_to_read() {
        assert_eq!(Speech::plain("Listo").seconds(), 5.5);
        assert_eq!(Speech { waits: true, ..Speech::plain("Listo") }.seconds(), 11.0);
        assert!((Speech::plain("una dos tres cuatro cinco seis siete ocho nueve diez").seconds() - 7.7).abs() < 1e-4);
        assert_eq!(Speech { note: Some(("audio-lines", 2.2)), ..Speech::plain("Ahí") }.seconds(), 2.2);
    }
}
