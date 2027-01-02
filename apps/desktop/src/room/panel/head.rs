//! What fills the head of the model, told by its own client: a grid of two hundred cells, each of whoever takes the most of it, and
//! the same things below by name. It lines up with the other rows of the surroundings. Who only gives the total is shown the total.
use super::super::*;
use crate::{feel::{self, Moving, RowLight, curve, mix, tint}, speech::tip::Named as _, typing::menu::{self, Entry}};
use bruh_core::{compact::{self, SumUp}, makeup::{self, Fill, OWN, Part}};
use std::{cell::Cell, path::Path, rc::Rc, time::{Duration, Instant}};

const COLS: usize = 25;
const CELLS: usize = 100;
const GAP: f32 = 2.0;
/// The columns of the figures, the same in every row, so that they read as a table.
const TOKENS: f32 = 40.0;
const SHARE: f32 = 50.0;
const ARROW: f32 = 14.0;

fn dark(l: &Look) -> bool { l.paper.l < 0.5 }
/// The messages take the colour of the theme, and the others stay away from it.
fn ink_of(kind: Fill, l: &Look) -> Hsla {
    let dark = dark(l);
    let main = Hsla { h: if l.hue.s < 0.12 { 0.672 } else { l.hue.h }, s: l.hue.s.clamp(0.5, 0.8), l: if dark { 0.74 } else { 0.57 }, a: 1.0 };
    let (h, s) = match kind {
        Fill::Messages | Fill::Fresh | Fill::Other => return main,
        Fill::System | Fill::Cached => return tint(l.soft, l.card, if dark { 0.0 } else { 0.22 }),
        Fill::Apps => (0.541, 0.54),
        Fill::Skills | Fill::Thinking => (0.111, 0.65),
        Fill::Memory => (0.965, 0.50),
        Fill::Agents | Fill::Answer => (0.389, 0.36),
    };
    let near = (h - main.h).abs().min(1.0 - (h - main.h).abs()) < 0.07;
    Hsla { h: if near { (h + 0.12f32).rem_euclid(1.0) } else { h }, s, l: if dark { 0.65 } else { 0.48 }, a: 1.0 }
}
fn symbol_of(kind: Fill) -> &'static str {
    match kind {
        Fill::System => "settings", Fill::Apps => "puzzle", Fill::Skills => "sparkles", Fill::Memory | Fill::Thinking => "brain", Fill::Agents => "users",
        Fill::Messages | Fill::Answer => "message-circle", Fill::Cached => "archive", Fill::Fresh => "circle-plus", Fill::Other => "gauge",
    }
}
fn name_of_kind(kind: Fill) -> &'static str {
    match kind {
        Fill::System => t!("Sistema"), Fill::Apps => "MCP", Fill::Skills => "Skills", Fill::Memory => t!("Memoria"), Fill::Agents => t!("Agentes"), Fill::Messages => t!("Mensajes"),
        Fill::Cached => t!("En caché"), Fill::Fresh => t!("Nuevo"), Fill::Answer => t!("Respuesta"), Fill::Thinking => t!("Razonamiento"), Fill::Other => t!("En uso"),
    }
}
/// A name of the client as it came, a file by its folder, and Bruh's own in the language of the window.
fn told(name: &str) -> String {
    match name.strip_prefix(OWN) {
        Some("words") => t!("Instrucciones").into(), Some("tools") => t!("Herramientas propias").into(), Some("orders") => t!("Sus instrucciones").into(), Some(_) => t!("Los demás").into(),
        None if Path::new(name).is_absolute() => {
            let last = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            match Path::new(name).parent().map(last).filter(|p| !p.is_empty()) { Some(folder) => format!("{} · {folder}", last(Path::new(name))), None => last(Path::new(name)) }
        }
        None => name.into(),
    }
}
/// 840, 1,7k, 167k, 1M.
pub(crate) fn short(n: u64) -> String {
    let point = |text: String| if bruh_lang::now() == bruh_lang::Lang::Es { text.replace('.', ",") } else { text };
    match n {
        0..1_000 => n.to_string(),
        1_000..9_950 => point(format!("{:.1}k", n as f64 / 1e3).replace(".0k", "k")),
        9_950..999_500 => format!("{}k", (n + 500) / 1_000),
        _ => point(format!("{:.1}M", n as f64 / 1e6).replace(".0M", "M")),
    }
}
fn share(n: u64, window: u64) -> String {
    let part = n as f64 / window.max(1) as f64 * 100.0;
    let text = if n > 0 && part < 0.1 { "<0.1".into() } else { format!("{part:.1}") };
    if bruh_lang::now() == bruh_lang::Lang::Es { format!("{} %", text.replace('.', ",")) } else { format!("{text}%") }
}

/// Whose is each cell: of who takes the most of it, once half of it is taken.
fn owners(parts: &[Part], window: u64) -> Vec<Option<Fill>> {
    let one = window.max(1) as f64 / CELLS as f64;
    (0..CELLS).map(|i| {
        let (from, to) = (i as f64 * one, (i + 1) as f64 * one);
        let (mut at, mut best, mut most, mut all) = (0.0, None, 0.0, 0.0);
        for p in parts {
            let next = at + p.tokens as f64;
            let over = to.min(next) - from.max(at);
            if over > 0.0 { all += over; if over > most { (most, best) = (over, Some(p.kind)); } }
            at = next;
        }
        best.filter(|_| all >= one / 2.0)
    }).collect()
}
/// The cells of one of them. Who does not fill half a cell lights the one it falls in.
fn cells_of(kind: Fill, parts: &[Part], owners: &[Option<Fill>], window: u64) -> Vec<usize> {
    let own: Vec<usize> = (0..CELLS).filter(|&i| owners[i] == Some(kind)).collect();
    if !own.is_empty() || !parts.iter().any(|p| p.kind == kind) { return own; }
    let before: u64 = parts.iter().take_while(|p| p.kind != kind).map(|p| p.tokens).sum();
    vec![((before as f64 / window.max(1) as f64 * CELLS as f64) as usize).min(CELLS - 1)]
}

// MARK: The grid

/// A value on its way, that starts a bit later and can be sent somewhere else from where it is.
#[derive(Clone, Copy)]
struct Way { from: f32, to: f32, start: Instant, seconds: f32 }
impl Way {
    fn at(value: f32) -> Way { Way { from: value, to: value, start: Instant::now(), seconds: 0.0 } }
    fn part(&self, now: Instant) -> f32 { if self.seconds <= 0.0 { 1.0 } else { (now.saturating_duration_since(self.start).as_secs_f32() / self.seconds).clamp(0.0, 1.0) } }
    fn value(&self, now: Instant) -> f32 { mix(self.from, self.to, curve(0.2, 0.9, 0.25, 1.0)(self.part(now))) }
    fn go(&mut self, to: f32, wait: f32, seconds: f32, now: Instant) {
        if self.to != to { *self = Way { from: self.value(now), to, start: now + Duration::from_secs_f32(wait), seconds }; }
    }
}
#[derive(Clone, Copy)]
struct Square { full: Way, heat: Way, late: Way, ink: Hsla, was: Hsla, turn: Way }
struct Grid { accent: Hsla, all: Vec<Square>, dim: Moving, new: bool, taken: usize }
impl Grid {
    fn new(ink: Hsla) -> Grid { Grid { accent: ink, all: vec![Square { full: Way::at(0.0), heat: Way::at(0.0), late: Way::at(0.0), ink, was: ink, turn: Way::at(1.0) }; CELLS], dim: Moving::new(0.0), new: true, taken: 0 } }
    /// It comes in as a wave, grows cell by cell from where it was, and is gathered from the end.
    fn go(&mut self, inks: &[Option<Hsla>], hot: Option<&[usize]>, late: usize, still: bool) {
        let now = Instant::now();
        let taken = inks.iter().filter(|c| c.is_some()).count();
        let (before, first) = (self.taken, std::mem::take(&mut self.new));
        let step = |most: f32, each: f32| (most / before.abs_diff(taken).max(1) as f32).min(each);
        for (i, (c, ink)) in self.all.iter_mut().zip(inks).enumerate() {
            let wave = (i % COLS) as f32 * 0.009 + (i / COLS) as f32 * 0.038;
            let wait = if first { wave } else if ink.is_some() { i.saturating_sub(before) as f32 * step(0.9, 0.055) } else { before.saturating_sub(i + 1) as f32 * step(1.1, 0.016) };
            if let Some(ink) = *ink && ink != c.ink {
                // One that was empty has no colour to leave behind.
                c.was = if c.full.value(now) < 0.02 { ink } else { tint(c.was, c.ink, c.turn.value(now)) };
                c.ink = ink;
                c.turn = Way { from: 0.0, to: 1.0, start: now, seconds: 0.3 };
            }
            c.full.go(if ink.is_some() { 1.0 } else { 0.0 }, wait, 0.46, now);
            c.late.go(if i >= late { 1.0 } else { 0.0 }, if first { wave } else { i.abs_diff(late) as f32 * 0.004 }, 0.3, now);
            let place = hot.and_then(|h| h.iter().position(|&h| h == i));
            c.heat.go(if place.is_some() { 1.0 } else { 0.0 }, (place.unwrap_or(0) as f32 * 0.007).min(0.22), 0.32, now);
            if still { for w in [&mut c.full, &mut c.late, &mut c.heat, &mut c.turn] { *w = Way::at(w.to); } }
        }
        self.taken = taken;
        let dim = if hot.is_some() { 1.0 } else { 0.0 };
        if still { self.dim.jump(dim) } else { self.dim.to(dim, feel::smooth(0.22)) }
    }
    fn moving(&self, now: Instant) -> bool { self.dim.moving() || self.all.iter().any(|c| [c.full, c.heat, c.late, c.turn].iter().any(|w| w.part(now) < 1.0)) }
    /// `beat` is the time of who is at work: the next cell waits lit, and summing up passes a light back over the taken ones.
    fn paint(&self, b: Bounds<Pixels>, l: &Look, beat: Option<(f32, bool)>, window: &mut Window) {
        let now = Instant::now();
        let (each, dim) = (side(f32::from(b.size.width)), self.dim.value());
        let square = |x: f32, y: f32, size: f32, round: f32, ink: Hsla, window: &mut Window| {
            let at = b.origin + point(px(x - size / 2.0), px(y - size / 2.0));
            window.paint_quad(fill(Bounds::new(at, gpui::size(px(size), px(size))), ink).corner_radii(px(round)));
        };
        for (i, c) in self.all.iter().enumerate() {
            let (x, y) = ((i % COLS) as f32 * (each + GAP) + each / 2.0, (i / COLS) as f32 * (each + GAP) + each / 2.0);
            let (full, heat, late) = (c.full.value(now), c.heat.value(now), c.late.value(now));
            let ground = l.ink.opacity(if dark(l) { 0.085 } else { 0.06 });
            if full < 0.999 {
                if late < 0.999 { square(x, y, each, 2.0, ground.opacity(1.0 - late), window); }
                // Past the point where it sums up there are only dots: that room is not to be used.
                if late > 0.001 { square(x, y, 2.2 * late, 1.1, l.ink.opacity(if dark(l) { 0.26 } else { 0.2 }), window); }
                if heat > 0.001 { square(x, y, each * heat, 2.0, c.ink.opacity(0.75 * heat), window); }
            }
            if let Some((t, gathers)) = beat && !gathers && i == self.taken { square(x, y, each, 2.0, self.accent.opacity(0.18 + 0.34 * (0.5 - 0.5 * (t * std::f32::consts::TAU / 1.4).cos())), window); }
            if full <= 0.001 { continue; }
            // It jumps a little as it lands, and leaves towards the start.
            let part = c.full.part(now);
            let jump = if c.full.to > 0.5 && part < 1.0 { (part * std::f32::consts::PI).sin() * 0.2 * part } else { 0.0 };
            let slide = if c.full.to < 0.5 { (full - 1.0) * 7.0 } else { 0.0 };
            let mut ink = tint(c.was, c.ink, c.turn.value(now)).opacity(mix(1.0, 0.2, dim * (1.0 - heat)));
            if let Some((t, true)) = beat {
                let away = ((self.taken as f32 - i as f32) / self.taken.max(1) as f32 - (t / 1.5).fract() * 1.3 + 0.15).abs();
                ink = ink.opacity(1.0 - 0.65 * (1.0 - away / 0.15).max(0.0));
            }
            square(x + slide, y + (1.0 - full) * if c.full.to > 0.5 { 7.0 } else { 0.0 }, each * (full + jump + heat * 0.14), 2.0, ink, window);
        }
    }
}
/// How big a cell is in this width.
fn side(width: f32) -> f32 { ((width - GAP * (COLS - 1) as f32) / COLS as f32).max(1.0) }

/// A figure that rolls to the next one, each digit in its column. They are told from the right, so that a new one comes in on the left.
fn roll(id: &str, text: &str, tall: f32, window: &mut Window, cx: &mut App) -> Div {
    let still = cx.reduce_motion();
    let long = text.chars().count();
    let all: Vec<AnyElement> = text.chars().enumerate().map(|(n, ch)| {
        let Some(digit) = ch.to_digit(10) else { return div().h(px(tall)).child(ch.to_string()).into_any_element() };
        let kept = window.use_keyed_state(ElementId::Name(format!("{id} {}", long - n).into()), cx, |_, _| Moving::new(0.0));
        let (at, moving) = kept.update(cx, |m, _| { if still { m.jump(digit as f32) } else { m.to(digit as f32, feel::spring(0.55 + (long - n) as f32 * 0.07, 0.12)) } (m.value(), m.moving()) });
        if !moving { return div().h(px(tall)).child(digit.to_string()).into_any_element(); }
        window.request_animation_frame();
        // One digit stays in the flow and gives the width.
        div().h(px(tall)).relative().overflow_hidden().child(div().opacity(0.0).child("0"))
            .children((0..10).filter(|d| (*d as f32 - at).abs() < 1.0).map(|d| div().absolute().left_0().top(px((d as f32 - at) * tall)).child(d.to_string()))).into_any_element()
    }).collect();
    div().flex().h(px(tall)).line_height(px(tall)).overflow_hidden().font_features(crate::cards::tabular()).children(all)
}

/// The rows come in one after another, behind the wave of the grid.
fn comes(n: usize, key: SharedString, row: impl IntoElement) -> AnyElement {
    let from = 0.12 + n as f32 * 0.035;
    div().child(row).with_animation(key, Animation::new(Duration::from_secs_f32(from + 0.42)), move |d, t| {
        let t = curve(0.2, 0.9, 0.25, 1.0)(((t * (from + 0.42) - from) / 0.42).clamp(0.0, 1.0));
        d.relative().opacity(t).top(px((1.0 - t) * 8.0))
    }).into_any_element()
}

// MARK: The card

#[derive(IntoElement)]
struct Head { room: WeakEntity<Room>, chat: String, used: u64, window: u64, limit: u64, parts: Vec<Part>, idle: usize,
    /// Why there is only the total.
    mute: Option<String>,
    look: Option<Fill>, open: Option<Fill>, folded: bool,
    /// What it is doing now.
    doing: Option<compact::LiveActivity>, gathers: bool, ready: bool, when: SumUp,
    /// What was kept when it summed up, and how much that freed.
    kept: Option<String>, freed: u64 }

/// The ways to choose when it sums up, by what is kept of each. In the card and in the settings.
pub(crate) fn choices() -> Vec<(SharedString, SharedString)> {
    let mut all: Vec<(SharedString, SharedString)> = vec![("auto".into(), t!("Automático").into())];
    all.extend([50u8, 60, 70, 75, 80, 85, 90, 95].map(|p| (p.to_string().into(), tf!("Al {pct} %", pct = p).into())));
    all.push(("never".into(), t!("Nunca").into()));
    all
}
pub(crate) fn choice(when: SumUp) -> String { match when { SumUp::Auto => "auto".into(), SumUp::Never => "never".into(), SumUp::At(p) => p.to_string() } }
pub(crate) fn choose(room: &mut Room, choice: &str, cx: &mut Context<Room>) {
    let when = match choice { "auto" => SumUp::Auto, "never" => SumUp::Never, part => match part.parse() { Ok(p) => SumUp::At(p), Err(_) => return } };
    room.desk.prefer(|p| p.sum_at(when));
    cx.notify();
}

impl Room {
    pub(super) fn head_card(&mut self, chat: &Chat, folder: Option<&str>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let head = chat.context.filter(|c| c.window > 0 && c.used > 0)?;
        let ui = &mut self.parts.sides.context_ui;
        if ui.chat.as_deref() != Some(chat.id.as_str()) { (ui.chat, ui.hovered, ui.opened) = (Some(chat.id.clone()), None, None); }
        let (look, open, folded) = (ui.hovered, ui.opened, ui.collapsed);
        let (doing, gathers, when) = self.desk.read(|s| { let live = s.live.get(&chat.id); (live.map(|l| compact::live_activity(l, folder)), live.is_some_and(|l| l.compacting), s.prefs.sums()) });
        let used = head.clamped_used();
        let mut parts = makeup::of(chat);
        if parts.is_empty() { self.desk.peek_head(chat); }
        let mute = parts.is_empty().then(|| chat.items.iter().rev().find_map(|i| i.client)).flatten().map(|c| if self.desk.peeking(&chat.id) { t!("Contando qué lo ocupa…").to_owned() }
            else if matches!(c, Client::Claude | Client::Codex | Client::Grok | Client::Opencode) { t!("El detalle llega con su próxima respuesta.").to_owned() } else { tf!("{client} solo da el total.", client = c.name()) });
        if parts.is_empty() { parts.push(Part { tokens: used, ..Part::default() }); }
        let kept = chat.compaction.as_ref();
        let freed = kept.filter(|c| compact::latest_item_id(chat).as_ref() == Some(&c.up_to)).map_or(0, |c| c.before.saturating_sub(c.after));
        Some(Head { room: cx.entity().downgrade(), chat: chat.id.clone(), used, window: head.window, limit: compact::limit(chat, when), parts, idle: chat.makeup.as_ref().map_or(0, |m| m.idle), mute, look, open, folded,
            doing, gathers, ready: !self.live() && compact::can_compact(chat), when, kept: kept.map(|c| c.summary.clone()).filter(|s| !s.trim().is_empty()), freed }.into_any_element())
    }
}

impl RenderOnce for Head {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let l = Look::of(cx);
        let still = cx.reduce_motion();
        // What is at work is told in the colour of the background they chose.
        let accent = crate::scenery::thread(cx);
        let key = |what: &str| SharedString::from(format!("head {what} {}", self.chat));
        let see = { let room = self.room.clone(); move |kind: Option<Fill>, cx: &mut App| { let _ = room.update(cx, |room, cx| { let ui = &mut room.parts.sides.context_ui; if ui.hovered != kind { ui.hovered = kind; cx.notify(); } }); } };
        // The row one comes to may say it before the one that is left.
        let unsee = { let room = self.room.clone(); move |kind: Fill, cx: &mut App| { let _ = room.update(cx, |room, cx| { let ui = &mut room.parts.sides.context_ui; if ui.hovered == Some(kind) { ui.hovered = None; cx.notify(); } }); } };
        let flip = { let room = self.room.clone(); move |kind: Fill, cx: &mut App| { let _ = room.update(cx, |room, cx| { let ui = &mut room.parts.sides.context_ui; ui.collapsed = false; ui.opened = if ui.opened == Some(kind) { None } else { Some(kind) }; cx.notify(); }); } };

        // The title, that folds the rest.
        let part = self.used as f32 / self.window as f32;
        let ink = if part >= 0.95 { l.bad } else if self.limit > 0 && self.used >= self.limit { l.wait } else { l.ink };
        let turn = feel::follow(key("turn"), if self.folded { 0.0 } else { 1.0 }, feel::snappy(0.3), window, cx);
        let whole = tf!("de {}", short(self.window));
        // What the pointer is on takes the place of the total, letter by letter, and gives it back.
        let seen = self.look.and_then(|k| self.parts.iter().find(|p| p.kind == k));
        let (title, figure, beside) = seen.map_or_else(|| (t!("Contexto"), short(self.used), whole.clone()), |p| (name_of_kind(p.kind), short(p.tokens), share(p.tokens, self.window)));
        let words = |what: &str, text: String| crate::finish::morph(key(what), text, 0.42).wave(seen.is_some());
        let room = self.room.clone();
        let head = div().id("place-context-header").h(px(26.0)).flex().items_center().cursor_pointer()
            .aria_label(SharedString::from(format!("{}: {} {whole}", t!("Contexto"), short(self.used))))
            .says(if self.folded { t!("Mostrar detalle del contexto") } else { t!("Plegar detalle del contexto") }, "")
            .on_click(move |_, _, cx| { let _ = room.update(cx, |room, cx| { room.parts.sides.context_ui.collapsed ^= true; cx.notify(); }); })
            .child(div().flex_1().min_w_0().font_weight(FontWeight::SEMIBOLD).child(words("title", title.into())))
            .child(div().flex().items_end().gap(px(4.0)).child(div().h(px(20.0)).line_height(px(20.0)).text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).text_color(if seen.is_some() { l.ink } else { ink }).font_features(crate::cards::tabular()).child(words("total", figure))).child(div().h(px(20.0)).line_height(px(21.0)).text_size(px(12.0)).text_color(l.soft).font_features(crate::cards::tabular()).child(words("whole", beside))))
            .child(div().w(px(ARROW)).flex_none().flex().justify_end().child(glyph("chevron-right", 11.0, l.soft).rotate(radians(turn * std::f32::consts::FRAC_PI_2))));

        // The grid.
        let whose = owners(&self.parts, self.window);
        let inks: Vec<Option<Hsla>> = whose.iter().map(|o| o.map(|k| ink_of(k, &l))).collect();
        let lit = self.look.or(self.open.filter(|_| !self.folded)).filter(|k| self.parts.iter().any(|p| p.kind == *k));
        let hot = lit.map(|k| cells_of(k, &self.parts, &whose, self.window));
        let late = if self.limit == 0 { CELLS } else { (self.limit as f64 / self.window as f64 * CELLS as f64).round() as usize };
        let grid = window.use_keyed_state(key("grid"), cx, |_, _| Grid::new(l.ink));
        grid.update(cx, |g, _| { g.accent = accent; g.go(&inks, hot.as_deref(), late, still) });
        let since = window.use_keyed_state(key("since"), cx, |_, _| Instant::now());
        let beat = (self.doing.is_some() && !still).then(|| (since.read(cx).elapsed().as_secs_f32(), self.gathers));
        let place = window.use_keyed_state(key("place"), cx, |_, _| Rc::new(Cell::new(Bounds::<Pixels>::default()))).read(cx).clone();
        let over = { let place = place.clone(); move |at: Point<Pixels>| {
            let (b, each) = (place.get(), side(f32::from(place.get().size.width)) + GAP);
            let (x, y) = (f32::from(at.x - b.origin.x) / each, f32::from(at.y - b.origin.y) / each);
            (x >= 0.0 && y >= 0.0 && x < COLS as f32).then(|| whose.get(y as usize * COLS + x as usize).copied().flatten()).flatten()
        } };
        let (seen, over_click, look, look_out, click) = (place, over.clone(), see.clone(), see.clone(), flip.clone());
        let mut board = div().id("place-context-grid").w_full()
            .on_mouse_move(move |e: &MouseMoveEvent, _, cx| look(over(e.position), cx))
            .on_hover(move |on, _, cx| if !*on { look_out(None, cx) })
            .on_click(move |e, _, cx| if let Some(kind) = over_click(e.position()) { click(kind, cx) })
            .child(canvas(move |b, _, _| seen.set(b), move |b, _, window, cx| {
                let g = grid.read(cx);
                g.paint(b, &l, beat, window);
                if beat.is_some() || g.moving(Instant::now()) { window.request_animation_frame(); }
            }).size_full());
        board.style().aspect_ratio = Some(252.0 / 38.6);

        // The same by name, the biggest first.
        let light = window.use_keyed_state(key("light"), cx, |_, _| RowLight::new(f32::from(crate::look::corner::ROW)));
        let mut order = self.parts.clone();
        order.sort_by_key(|p| std::cmp::Reverse(p.tokens));
        let (all, limit, used) = (self.window, self.limit, self.used);
        let figures = move |tokens: u64, rolled: Div, tick: AnyElement, end: AnyElement| div().flex_none().flex().items_center().font_features(crate::cards::tabular()).text_size(px(12.0))
            .child(tick).child(div().w(px(TOKENS)).flex().justify_end().child(rolled)).child(div().w(px(SHARE)).flex().justify_end().text_color(l.soft).child(share(tokens, all))).child(end);
        let left = move |icon: &'static str, words: String, soft: bool| div().flex_1().min_w_0().flex().items_center().gap(px(7.0))
            .child(div().w(px(16.0)).flex_none().flex().justify_center().child(glyph(icon, 14.0, l.soft)))
            .child(div().min_w_0().truncate().when(soft, |d| d.text_color(l.soft)).child(words));
        let tick = move |ink: Hsla, size: f32| div().size(px(8.0)).flex_none().flex().items_center().justify_center().child(div().size(px(size)).rounded(px(2.0f32.min(size / 2.0))).bg(ink)).into_any_element();
        let mut rows: Vec<AnyElement> = vec![];
        for (n, p) in order.iter().enumerate() {
            let mut of: Vec<(String, u64, Option<String>)> = p.of.iter().map(|(name, tokens)| (told(name), *tokens, Path::new(name).is_absolute().then(|| name.clone()))).collect();
            let kept = self.kept.clone().filter(|_| matches!(p.kind, Fill::Messages | Fill::Other));
            if let Some(kept) = &kept { of.push((t!("Resumen de lo anterior").into(), compact::estimate_tokens(kept), None)); }
            let note = (p.kind == Fill::Apps && self.idle > 0).then(|| if self.idle == 1 { t!("Otra herramienta espera sin cargar y no ocupa.").to_owned() } else { tf!("Otras {n} herramientas esperan sin cargar y no ocupan.", n = self.idle) });
            let (kind, opens, open) = (p.kind, !of.is_empty(), self.open == Some(p.kind));
            let turn = feel::follow(key(&format!("turn {}", kind.key())), if open { 1.0 } else { 0.0 }, feel::snappy(0.3), window, cx);
            let arrow = div().w(px(ARROW)).flex_none().flex().justify_end().when(opens, |d| d.child(glyph("chevron-right", 11.0, l.soft).rotate(radians(turn * std::f32::consts::FRAC_PI_2)))).into_any_element();
            let (see, over, unsee, flip) = (see.clone(), see.clone(), unsee.clone(), flip.clone());
            let rolled = roll(&key(kind.key()), &short(p.tokens), 17.0, window, cx);
            let row = feel::row(&light, SharedString::from(format!("head-{}", kind.key()))).child(
                div().id(SharedString::from(format!("head-in-{}", kind.key()))).h(px(23.0)).px(px(4.0)).flex().items_center()
                    .on_hover(move |on, _, cx| if *on { see(Some(kind), cx) } else { unsee(kind, cx) }).on_mouse_move(move |_, _, cx| over(Some(kind), cx))
                    .when(opens, |d| d.cursor_pointer().on_click(move |_, _, cx| flip(kind, cx)))
                    .child(left(symbol_of(kind), name_of_kind(kind).into(), false)).child(figures(p.tokens, rolled, tick(ink_of(kind, &l), 8.0), arrow)));
            rows.push(comes(n, key(&format!("in {}", kind.key())), row));
            let room = self.room.clone();
            if opens { rows.push(drawer(key(&format!("in it {}", kind.key())), open, move |_, _| div().pl(px(27.0)).pr(px(4.0)).pb(px(5.0)).flex().flex_col().text_size(px(12.0)).text_color(l.soft)
                .children(of.into_iter().enumerate().map(|(n, (name, tokens, path))| {
                    let (room, copy) = (room.clone(), kept.clone());
                    div().id(("head-of", n)).h(px(20.0)).flex().items_center().child(div().flex_1().min_w_0().truncate().child(name))
                        .child(div().flex_none().pr(px(SHARE + ARROW)).font_features(crate::cards::tabular()).child(short(tokens)))
                        .when(path.is_some() || copy.is_some(), |d| d.cursor_pointer().hover(|s| s.text_color(l.ink)).says(if path.is_some() { t!("Abrir") } else { t!("Copiar") }, "").on_click(move |_, _, cx| {
                            let _ = room.update(cx, |room, cx| match (&path, &copy) {
                                (Some(path), _) => crate::outputs::open_at(room, path.into(), Default::default(), cx),
                                (_, Some(words)) => { crate::shortcuts::copy(words.clone(), cx); room.notice = Some(t!("Resumen copiado").into()); cx.notify(); }
                                _ => {}
                            });
                        }))
                }))
                .children(note.map(|n| div().pt(px(2.0)).pr(px(18.0)).line_height(px(16.0)).child(n))).into_any_element()).into_any_element()); }
        }
        if let Some(why) = self.mute.clone() { rows.push(div().pl(px(27.0)).pr(px(4.0)).pb(px(4.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(why).into_any_element()); }
        if limit > 0 {
            let left_of = limit.saturating_sub(used);
            let rolled = roll(&key("left"), &short(left_of), 17.0, window, cx);
            rows.push(comes(order.len(), key("in left"), div().h(px(23.0)).px(px(4.0)).flex().items_center().text_color(l.soft).child(left("hourglass", t!("Hasta compactar").into(), true))
            .child(figures(left_of, rolled, tick(l.ink.opacity(if dark(&l) { 0.17 } else { 0.12 }), 8.0), div().w(px(ARROW)).into_any_element()))));
        }

        // SumUp it sums up, and to do it now.
        let words: SharedString = if self.gathers { t!("Compactando…").into() } else if let Some(d) = &self.doing { d.phrase.clone().into() } else if self.freed > 0 { tf!("Liberó {n}", n = short(self.freed)).into() }
            else if limit > 0 { tf!("Compacta sola en {n}", n = short(limit)).into() } else { t!("No compacta sola").into() };
        let busy = self.doing.is_some();
        // At work, a dot in the colour of the background says so and the button, that would do nothing, leaves its room to the words.
        let works = busy.then(|| {
            let dot = div().ml(px(6.0)).flex_none().size(px(6.0)).rounded_full().bg(accent);
            if still { dot.into_any_element() } else { dot.with_animation(key("works"), Animation::new(Duration::from_millis(1400)).repeat(), |d, t| d.opacity(0.35 + 0.65 * (0.5 + 0.5 * (t * std::f32::consts::TAU).cos()))).into_any_element() }
        });
        let aim = { let (room, now) = (self.room.clone(), choice(self.when)); menu::trigger("place-autocompact", false, move |_, _| {
            let mut all = vec![Entry::header(t!("Compactar el contexto"))];
            all.extend(choices().into_iter().map(|(value, title)| { let (room, on) = (room.clone(), *value == *now); Entry::row(title, move |_, cx| { let _ = room.update(cx, |room, cx| choose(room, &value, cx)); }).on(on) }));
            all
        }, feel::tap("place-autocompact-face", move |p, _, _| div().h_full().max_w_full().px(px(6.0)).flex().items_center().gap(px(4.0)).rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.07 * p.light))
            .text_size(px(12.0)).text_color(tint(l.soft, l.ink, p.light)).child(div().min_w_0().truncate().child(words.clone())).when(!busy, |d| d.child(glyph("chevron-down", 10.0, l.soft)))).h(px(22.0)).min_w_0()) };
        let (room, chat, ready) = (self.room.clone(), self.chat.clone(), self.ready);
        let now = div().id("place-compact-now").flex_none().h(px(22.0)).px(px(7.0)).rounded(crate::look::corner::SMALL).flex().items_center().gap(px(5.0)).text_size(px(12.0)).font_weight(FontWeight::MEDIUM)
            .bg(l.ink.opacity(if ready { if dark(&l) { 0.09 } else { 0.06 } } else { 0.025 })).text_color(l.ink.opacity(if ready { 1.0 } else { 0.38 }))
            .when(ready, |d| d.cursor_pointer().hover(move |s| s.bg(l.ink.opacity(if dark(&l) { 0.15 } else { 0.1 }))).active(|s| s.opacity(0.75))
                .on_click(move |_, _, cx| { let _ = room.update(cx, |room, cx| { let done = room.desk.compact(&chat); room.say(done, cx); }); }))
            .child(glyph("fold-vertical", 13.0, l.ink.opacity(if ready { 0.85 } else { 0.35 }))).child(t!("Compactar"));
        let foot = div().mt(px(3.0)).mx(px(8.0)).pt(px(4.0)).border_t_1().border_color(l.ink.opacity(0.08)).flex().items_center().justify_between().gap(px(6.0)).child(div().ml(px(-6.0)).min_w_0().flex().items_center().children(works).child(aim)).children((!busy).then_some(now));

        let list = feel::rows(&light, l.ink.opacity(0.06)).mx(px(4.0)).children(rows);
        div().id("place-context-card").rounded(px(12.0)).bg(l.card.opacity(if dark(&l) { 0.84 } else { 0.78 })).border_1().border_color(l.line).text_size(px(12.0)).line_height(px(16.0)).text_color(l.ink).flex().flex_col().overflow_hidden()
            // The border is inside of the eight points the other rows leave, so that everything starts and ends on the same lines.
            .child(div().px(px(7.0)).pt(px(3.0)).flex().flex_col().gap(px(5.0)).child(head).child(board)).pb(px(6.0))
            .child(drawer(key("rest"), !self.folded, move |_, _| div().mx(px(-1.0)).pt(px(4.0)).child(list).child(foot).into_any_element()))
    }
}

#[cfg(test)]
mod tests {
    use super::{CELLS, Duration, Fill, Instant, Part, Way, cells_of, owners, share, short, told};
    fn parts() -> Vec<Part> { [(Fill::System, 13_675), (Fill::Agents, 227), (Fill::Messages, 167_321)].map(|(kind, tokens)| Part { kind, tokens, of: vec![] }).into() }
    #[test]
    fn each_cell_is_of_who_takes_the_most() {
        let all = owners(&parts(), 1_000_000);
        assert_eq!((all.iter().filter(|o| o.is_some()).count(), all[0], all[17], all[18]), (18, Some(Fill::System), Some(Fill::Messages), None));
        // The one with no cell of its own still shows where it is.
        assert_eq!(cells_of(Fill::Agents, &parts(), &all, 1_000_000), [1]);
        assert!(cells_of(Fill::Skills, &parts(), &all, 1_000_000).is_empty());
        assert_eq!(owners(&parts(), 100_000).iter().filter(|o| o.is_some()).count(), CELLS);
    }
    #[test]
    fn figures_are_short() {
        assert_eq!([840, 1_686, 9_948, 9_960, 167_321, 999_700, 1_000_000].map(short), ["840", "1,7k", "9,9k", "10k", "167k", "1M", "1M"]);
        assert_eq!([share(227, 1_000_000), share(167_321, 1_000_000), share(0, 0)], ["<0,1 %", "16,7 %", "0,0 %"]);
        assert_eq!(told("/x/Bruh/CLAUDE.md"), "CLAUDE.md · Bruh");
    }
    /// Sent somewhere else half way, it goes on from where it is.
    #[test]
    fn a_way_can_be_changed() {
        let start = Instant::now();
        let mut w = Way::at(0.0);
        w.go(1.0, 0.0, 0.4, start);
        let half = start + Duration::from_millis(80);
        let was = w.value(half);
        w.go(0.0, 0.0, 0.4, half);
        assert!(was > 0.1 && was < 1.0 && (w.value(half) - was).abs() < 1e-4 && w.value(half + Duration::from_secs(1)) == 0.0);
    }
}
