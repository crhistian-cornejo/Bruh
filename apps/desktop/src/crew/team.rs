//! The subagents of a task, wherever they are seen: with Bruh and his keyboard in the environment, over the field while that one is
//! closed, in one line inside the chat of one of them, and as a number in the bar. Never in two of the first places at once.
use super::{avatar, bits, face, forms::{self, Eyes, Guise}, helpers::{self, Seen, open}, loom::{self, KINDS, Kind, Tally}, typist::{Going, Typist, tall}};
use crate::{feel::{RowLight, row, tap}, look::*, pane::spark, room::Room, speech::{brand, chevron, matrix::Shape, shimmer, tip::tip}, stage::Page, typing::menu::{self, Entry}};
use bruh_core::{crew::helpers::{State as Work, length}, model::Engine};
use bruh_figure::Mood;
use gpui::{prelude::*, *};
use std::{cell::RefCell, rc::Rc, time::Instant};

const OPEN: &str = "helpersOpen";
/// From here on, the ones that ended fold into one line while others work.
const MANY: usize = 6;
/// How long a row that is pointed at keeps its ring.
const RING: f32 = 1.2;

#[derive(Default)]
pub struct State { lamps: [Option<Entity<RowLight>>; 2], typists: [Rc<RefCell<Typist>>; 2], ended: bool, pointed: Option<(String, Instant)> }

/// Where they are drawn.
#[derive(Clone, Copy, PartialEq)]
enum At { Place, Dock }

pub fn kind(h: &Seen) -> Kind {
    match h.state { Work::Done => Kind::Done, Work::Working if h.stuck > 0 => Kind::Stuck, Work::Working => Kind::Works, Work::Failed => Kind::Failed, Work::Stopped => Kind::Stopped }
}
fn count(all: &[Seen]) -> Tally { loom::tally(all.iter().map(kind)) }
/// Whether the environment is in sight, in its column or under its button.
pub fn placed(room: &Room) -> bool {
    room.parts.stage.roomy() && !crate::sides::loose(room) && (room.parts.sides.place_in.goal() > 0.5 || room.parts.sides.lantern.open)
}

// MARK: Its words

/// What he is at, in a few words.
fn state(all: &[Seen]) -> String {
    let stuck = all.iter().find(|h| kind(h) == Kind::Stuck);
    if !all.iter().any(|h| h.state == Work::Working) { t!("Ya está").into() }
    else if let Some(h) = stuck { tf!("{name} no avanza", name = h.name) }
    else if all.len() == 1 { t!("Dirige a 1 subagente").into() }
    else { tf!("Dirige a {n} subagentes", n = all.len()) }
}
fn tallied(kind: Kind, n: usize) -> String {
    match kind {
        Kind::Done => if n == 1 { t!("1 hecho").into() } else { tf!("{n} hechos", n = n) },
        Kind::Works => tf!("{n} trabajando", n = n),
        Kind::Stuck => tf!("{n} sin avanzar", n = n),
        Kind::Failed => tf!("{n} con fallo", n = n),
        Kind::Stopped => if n == 1 { t!("1 detenido").into() } else { tf!("{n} detenidos", n = n) },
    }
}
/// The one thing to know of them: an icon, its words, the one it is about and a number. `but` is the one whose chat is open, which does not tell on itself.
pub struct Notice { pub icon: &'static str, pub words: String, pub about: Option<String>, pub number: usize }
pub fn notice(all: &[Seen], but: Option<&str>) -> Notice {
    let n = all.len();
    let count = count(all);
    let of = |k: Kind| all.iter().filter(|h| kind(h) == k && Some(h.id.as_str()) != but).collect::<Vec<_>>();
    let (failed, stuck, alive) = (of(Kind::Failed), of(Kind::Stuck), count[Kind::Works as usize] + count[Kind::Stuck as usize]);
    let number = if alive > 0 { alive } else if !failed.is_empty() { failed.len() } else { n };
    let (icon, words, about) = match (failed.as_slice(), stuck.as_slice()) {
        ([h], _) => ("circle-alert", tf!("{name} no pudo terminar", name = h.name), Some(h.id.clone())),
        ([h, ..], _) => ("circle-alert", tf!("{n} subagentes no pudieron terminar", n = failed.len()), Some(h.id.clone())),
        (_, [h]) => ("hourglass", tf!("{name} no avanza", name = h.name), Some(h.id.clone())),
        (_, [h, ..]) => ("hourglass", tf!("{n} subagentes no avanzan", n = stuck.len()), Some(h.id.clone())),
        _ if alive == 1 => ("users", t!("1 subagente trabajando").into(), None),
        _ if alive > 1 => ("users", tf!("{n} subagentes trabajando", n = alive), None),
        _ if count[0] < n => ("circle-check", tf!("{done} de {n} han terminado", done = count[0], n = n), None),
        _ if n == 1 => ("circle-check", t!("El subagente ha terminado").into(), None),
        _ => ("circle-check", tf!("{n} subagentes han terminado", n = n), None),
    };
    Notice { icon, words, about, number }
}

// MARK: The faces

/// The shape of each one, in the order they were called.
fn guises(all: &[Seen]) -> Vec<Guise> { forms::share(all.iter().map(|h| h.id.as_str())) }
/// One of the user's own agents keeps its face, and the ones made for a task have the shapes.
fn portrait(room: &mut Room, h: &Seen, guise: Guise, side: f32, ground: Hsla, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    match room.desk.read(|s| s.crew.named(&h.name).map(|m| avatar::guise(&m.profile))) {
        Some(tone) => {
            let mood = match h.state { Work::Working if h.stuck == 0 => Mood::Thinking, _ => Mood::Calm };
            div().size(px(side)).flex_none().flex().items_center().justify_center().child(face(room, tone, mood, side, Some(h.engine.client), window, cx)).into_any_element()
        }
        None => forms::face(guise, Eyes::of(h.state, h.stuck > 0), side, Some(&h.engine), ground, cx),
    }
}
/// The one of a chat, without the mark of its model: the name of it is right under.
pub fn alone(room: &mut Room, id: &str, side: f32, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let all = helpers::crew_with(room, id);
    let at = all.iter().position(|h| h.id == id)?;
    let (guise, ground) = (guises(&all)[at], Look::of(cx).paper);
    Some(portrait(room, &all[at], guise, side, ground, window, cx))
}

// MARK: Bruh

/// Bruh at his keyboard, `wide` points across. It is told how everyone goes, and the rest is his.
fn typist(room: &mut Room, at: At, whose: &str, all: &[Seen], wide: f32, cx: &mut Context<Room>) -> AnyElement {
    let one = room.parts.crew.team.typists[at as usize].clone();
    let going: Vec<Going> = all.iter().map(|h| (h.id.clone(), h.state, h.stuck)).collect();
    one.borrow_mut().heed(whose, &going);
    let (dark, l) = (avatar::dark(cx), Look::of(cx));
    let bubble: Hsla = rgb(if dark { 0x3b3b3d } else { 0xffffff }).into();
    div().w(px(wide)).h(px(tall(wide))).flex_none().child(canvas(|_, _, _| {}, move |b, _, window, cx| {
        let one = one.clone();
        spark::paint(b, window, cx, move |b, window, cx| one.borrow_mut().paint(b, at == At::Dock, dark, bubble, l.ink, window, cx));
    }).size_full()).into_any_element()
}
/// His card: white, with the grain of the cards in its corner, in the colours of his fur.
fn boss(room: &mut Room, whose: &str, all: &[Seen], engine: &Engine, cx: &mut Context<Room>) -> AnyElement {
    let (l, dark) = (Look::of(cx), avatar::dark(cx));
    let him = typist(room, At::Place, whose, all, 122.0, cx);
    let stops = if dark { [0xff6aa8, 0xff5a86, 0x6fbdf2] } else { [0xff5a86, 0xff9238, 0x6fbdf2] }.map(|hex: u32| [16, 8, 0].map(|s| (hex >> s & 255) as f32 / 255.0));
    let busy = all.iter().any(|h| h.state == Work::Working);
    let words = state(all);
    div().relative().w_full().mt(px(3.0)).rounded(px(14.0)).bg(rgb(if dark { 0x262627 } else { 0xffffff })).border_1().border_color(l.ink.opacity(0.09)).overflow_hidden()
        .child(div().absolute().inset_0().child(crate::scenery::grain::paint_bold_corner("team-grain".into(), stops, dark, px(14.0))))
        .child(div().relative().flex().items_center().gap(px(8.0)).pt(px(6.0)).pb(px(6.0)).pl(px(8.0)).pr(px(12.0)).child(him)
            .child(div().flex_1().min_w_0().flex().flex_col()
                .child(div().text_size(px(14.0)).line_height(px(19.0)).font_weight(FontWeight::SEMIBOLD).child("Bruh"))
                .child(div().flex().items_center().gap(px(5.0)).text_size(px(12.0)).line_height(px(16.0)).child(brand::maker(Some(engine.client), &engine.model, 13.0)).child(div().min_w_0().truncate().child(helpers::profile(engine))))
                .child(div().mt(px(3.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(if busy { l.ink.opacity(0.78) } else { l.soft }).line_clamp(2).child(words))))
        .into_any_element()
}

// MARK: The rows

fn under(h: &Seen) -> String {
    match h.state {
        Work::Working if h.stuck > 0 => tf!("Sin avanzar {time}", time = length((h.quiet / 60.0).floor() * 60.0)),
        Work::Working => h.doing.clone(),
        Work::Failed => h.why.clone().unwrap_or_else(|| t!("No pudo terminar").into()),
        Work::Stopped => t!("Detenido").into(),
        Work::Done => helpers::profile(&h.engine),
    }
}
fn mark(h: &Seen, cx: &App) -> AnyElement {
    if kind(h) == Kind::Stuck && !h.asking { return div().size(px(15.0)).flex_none().flex().items_center().justify_center().child(glyph("hourglass", 14.0, Look::of(cx).soft)).into_any_element(); }
    helpers::mark_shape(&h.id, &h.state, h.asking, Shape::from_doing(&h.doing), cx)
}
#[allow(clippy::too_many_arguments)]
fn line(room: &mut Room, at: At, h: &Seen, guise: Guise, light: &Entity<RowLight>, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let big = at == At::Place;
    let ground = if big { l.paper } else { crate::feel::tint(l.paper, l.ink, 0.05) };
    let picture = portrait(room, h, guise, if big { 28.0 } else { 22.0 }, ground, window, cx);
    let working = h.state == Work::Working;
    let id = SharedString::from(format!("team-{}-{}", at as usize, h.id));
    let current = big && room.parts.crew.inside.as_deref() == Some(h.id.as_str());
    let words = under(h);
    let lively = working && h.stuck == 0;
    let doing = div().min_w_0().flex().overflow_hidden().text_color(l.soft).map(|d| if lively { d.child(shimmer(words)) } else { d.child(div().min_w_0().truncate().child(words)) });
    let time = div().flex_none().text_size(px(11.0)).text_color(l.faint).font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])))
        .map(|d| if working { d.child(bits::elapsed(h.started)) } else { d.child(bits::clock(h.seconds)) });
    let (open_id, menu_id, me) = (h.id.clone(), h.id.clone(), cx.weak_entity());
    let ring = room.parts.crew.team.pointed.as_ref().filter(|(id, _)| big && *id == h.id).map(|(_, t)| t.elapsed().as_secs_f32()).filter(|t| *t < RING);
    let ring = ring.map(|t| {
        window.request_animation_frame();
        let seen = if cx.reduce_motion() { 1.0 } else { (t / 0.2).min(1.0) * (1.0 - ((t - 0.65) / 0.55).clamp(0.0, 1.0)) };
        div().absolute().inset_0().rounded(crate::look::corner::ROW).border(px(1.5)).border_color(l.ink.opacity(0.42 * seen))
    });
    let body = row(light, id.clone()).relative().w_full().flex_none().flex().items_center().px(px(8.0)).rounded(crate::look::corner::ROW).cursor_pointer().active(move |s| s.bg(l.ink.opacity(0.1))).when(current, |d| d.bg(l.ink.opacity(0.09)));
    let body = if big {
        body.h(px(46.0)).gap(px(10.0)).child(picture).child(div().flex_1().min_w_0().flex().flex_col()
            .child(div().truncate().text_size(px(13.0)).line_height(px(17.0)).font_weight(FontWeight::SEMIBOLD).child(h.name.clone()))
            .child(doing.text_size(px(12.0)).line_height(px(16.0))))
    } else {
        // In a narrow chat the model goes first, whole: with no room beside the name it wraps to a line that is not seen.
        body.h(px(29.0)).gap(px(8.0)).text_size(px(12.0)).line_height(px(15.0)).child(div().flex_none().px(px(1.0)).child(picture))
            .child(div().min_w_0().h(px(15.0)).flex().flex_wrap().gap_x(px(8.0)).overflow_hidden()
                .child(div().min_w_0().max_w(px(180.0)).truncate().font_weight(FontWeight::SEMIBOLD).child(h.name.clone()))
                .child(div().flex_none().text_color(l.faint).child(helpers::profile(&h.engine))))
            .map(|d| if h.state == Work::Done { d.child(div().flex_1()) } else { d.child(doing.min_w(px(64.0)).flex_1()) })
    };
    let body = body.child(time).child(mark(h, cx)).children(ring)
        .on_click(cx.listener(move |room, _, window, cx| open(room, open_id.clone(), window, cx)))
        .on_mouse_down(MouseButton::Right, move |e, window, cx| {
            let (see, stop, id, held) = (me.clone(), me.clone(), menu_id.clone(), menu_id.clone());
            let mut entries = vec![Entry::row(t!("Abrir su chat"), move |window, cx| { let _ = see.update(cx, |room, cx| open(room, id.clone(), window, cx)); }).sf("bubble.left", "message-circle")];
            if working { entries.push(Entry::row(t!("Detener"), move |_, cx| { let _ = stop.update(cx, |room, cx| { room.desk.stop_helper(&held); cx.notify(); }); }).sf("stop.circle", "circle-stop")); }
            menu::open(entries, Bounds::new(e.position, size(px(1.0), px(1.0))), true, window, cx);
        });
    tip(SharedString::from(format!("tip {id}")), h.task.chars().take(180).collect::<String>()).child(body).into_any_element()
}
fn rows(room: &mut Room, at: At, all: &[Seen], window: &mut Window, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let l = Look::of(cx);
    let light = room.parts.crew.team.lamps[at as usize].get_or_insert_with(|| cx.new(|_| RowLight::new(f32::from(crate::look::corner::ROW)))).clone();
    let whole: Vec<(&Seen, Guise)> = all.iter().zip(guises(all)).collect();
    let (ended, rest): (Vec<_>, Vec<_>) = whole.iter().copied().partition(|(h, _)| h.state == Work::Done);
    let mut lines = vec![];
    let draw = |room: &mut Room, some: &[(&Seen, Guise)], window: &mut Window, cx: &mut Context<Room>| some.iter().map(|(h, g)| line(room, at, h, *g, &light, window, cx)).collect::<Vec<_>>();
    match at {
        At::Place if all.len() > MANY && ended.len() > 1 && !rest.is_empty() => {
            lines.extend(draw(room, &rest, window, cx));
            let shown = room.parts.crew.team.ended;
            let many = ended.len();
            lines.push(tap("team-ended", move |p, _, _| div().w_full().h(px(30.0)).px(px(8.0)).flex().items_center().gap(px(6.0)).rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.06 * p.light)).text_size(px(12.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft)
                .child(chevron("team-ended-arrow", shown, 8.5, l.soft, -90.0, 0.0)).child(tf!("{n} terminados", n = many))).w_full()
                .on_click(cx.listener(|room, _, _, cx| { let t = &mut room.parts.crew.team; t.ended = !t.ended; cx.notify(); })).into_any_element());
            let folded = whole.iter().copied().filter(|(h, _)| h.state == Work::Done).collect::<Vec<_>>();
            let inside = draw(room, &folded, window, cx);
            lines.push(drawer("team-ended-rows", shown, move |_, _| div().w_full().flex().flex_col().children(inside).into_any_element()).into_any_element());
        }
        // In the narrow one there is no telling them apart: they stay in the order they were called.
        At::Place => lines.extend(draw(room, &whole, window, cx)),
        At::Dock => { lines.extend(draw(room, &rest, window, cx)); lines.extend(draw(room, &ended, window, cx)); }
    }
    vec![crate::feel::rows(&light, l.ink.opacity(0.06)).w_full().flex().flex_col().children(lines).into_any_element()]
}

/// The ones an agent of a group launched, in the narrow lines of the ones over a field: they go under it in the environment.
pub fn under_agent(room: &mut Room, agent: &str, all: &[Seen], window: &mut Window, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let light = room.parts.crew.squads.entry(agent.to_owned()).or_insert_with(|| cx.new(|_| RowLight::new(f32::from(crate::look::corner::ROW)))).clone();
    let l = Look::of(cx);
    let lines = all.iter().zip(guises(all)).map(|(h, g)| line(room, At::Dock, h, g, &light, window, cx)).collect::<Vec<_>>();
    vec![crate::feel::rows(&light, l.ink.opacity(0.06)).w_full().flex().flex_col().children(lines).into_any_element()]
}

// MARK: The places

/// In the environment: him, how far they are and each one.
pub fn place(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let all = helpers::latest_of_chat(room);
    if all.is_empty() { return None; }
    let l = Look::of(cx);
    let chat = room.front()?;
    let card = boss(room, &chat.id, &all, &chat.engine, cx);
    let (n, count) = (all.len(), count(&all));
    let figures = FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]));
    let head = div().flex().items_center().pt(px(14.0)).px(px(8.0)).pb(px(8.0)).text_size(px(13.0)).line_height(px(17.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Subagentes")).child(div().flex_1())
        .child(div().text_size(px(12.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).font_features(figures.clone()).child(if n == 1 { tf!("{done} de 1 hecho", done = count[0]) } else { tf!("{done} de {n} hechos", done = count[0], n = n) }));
    let bar = div().mx(px(8.0)).child(loom::bar("team-bar", 8.0, count, window, cx));
    let words = div().flex().flex_wrap().gap_x(px(12.0)).gap_y(px(1.0)).pt(px(7.0)).px(px(8.0)).pb(px(8.0)).text_size(px(12.0)).line_height(px(17.0)).text_color(l.soft).font_features(figures);
    let words = if count[0] == n {
        let longest = length(all.iter().map(|h| h.seconds).fold(0.0, f64::max));
        words.child(if n == 1 { tf!("Tardó {time}", time = longest) } else { tf!("El más largo tardó {time}", time = longest) })
    } else {
        words.children(KINDS.into_iter().skip(1).filter(|k| count[*k as usize] > 0).map(|k| div().flex().items_center().gap(px(6.0)).child(loom::sample(k, cx)).child(tallied(k, count[k as usize]))))
    };
    let lines = rows(room, At::Place, &all, window, cx);
    Some(div().w_full().flex_none().flex().flex_col().child(card).child(head).child(bar).child(words).children(lines).into_any_element())
}

/// Over the field while the task goes and the environment is closed.
pub fn dock(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if !room.live() { return None; }
    let all = helpers::of_chat(room);
    if all.is_empty() { return None; }
    let shown = !placed(room);
    let whose = room.chat.clone().unwrap_or_default();
    // Out of sight he is not told anything: he has only one place at a time.
    let what = if shown || room.parts.sides.place_in.moving() { docked(room, &whose, None, all, shown, window, cx) } else { div().into_any_element() };
    // The air under it goes with it.
    Some(drawer("team-dock", shown, move |_, _| div().w_full().pb(px(6.0)).child(what).into_any_element()).into_any_element())
}
/// The same for the ones of an agent, over the field of its chat: there it is the agent who directs them.
pub fn dock_of(room: &mut Room, agent: &str, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let all = helpers::of(room, &format!("{}{agent}", bruh_core::crew::ASKS));
    if all.is_empty() { return None; }
    let who = room.desk.read(|s| s.crew.member(bruh_core::crew::owner(agent)).map(|m| (m.profile.name.clone(), avatar::guise(&m.profile))));
    Some(docked(room, agent, who, all, true, window, cx))
}
fn docked(room: &mut Room, whose: &str, agent: Option<(String, usize)>, all: Vec<Seen>, told: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let (n, count) = (all.len(), count(&all));
    let shown = room.body.prefs.on(OPEN, true);
    let busy = all.iter().any(|h| h.state == Work::Working);
    let (name, picture) = match agent {
        Some((name, tone)) => (name, div().w(px(66.0)).py(px(5.0)).flex_none().flex().justify_center().child(face(room, tone, if busy { Mood::Thinking } else { Mood::Calm }, 38.0, None, window, cx)).into_any_element()),
        None if told => ("Bruh".to_owned(), typist(room, At::Dock, whose, &all, 66.0, cx)),
        None => ("Bruh".to_owned(), div().w(px(66.0)).h(px(tall(66.0))).flex_none().into_any_element()),
    };
    let failed = count[Kind::Failed as usize];
    let mut ready = if n == 1 { if count[0] == 1 { t!("Listo").to_owned() } else { String::new() } } else if count[0] == n { t!("Todos listos").to_owned() } else { tf!("{} de {} listos", count[0], n) };
    if failed > 0 { let words = if failed == 1 { t!("1 falló").to_owned() } else { tf!("{n} fallaron", n = failed) }; ready = if ready.is_empty() { words } else { format!("{ready} · {words}") }; }
    let words = if all.iter().any(|h| h.asking) { t!("Uno te necesita").to_owned() } else { state(&all) };
    let summary = tap("team-fold", move |_, _, _| div().w_full().flex().items_center().gap(px(8.0)).py(px(3.0)).pl(px(6.0)).pr(px(12.0)).text_size(px(12.0)).line_height(px(15.0)).child(div().w(px(66.0)).h(px(tall(66.0))).flex_none())
        .child(div().flex_1().min_w_0().flex().flex_col().child(div().truncate().text_size(px(12.5)).line_height(px(17.0)).font_weight(FontWeight::SEMIBOLD).child(name.clone()))
            .child(div().flex().min_w_0().overflow_hidden().text_color(l.soft).map(|d| if busy { d.child(shimmer(words.clone())) } else { d.child(div().min_w_0().truncate().child(words.clone())) })))
        .child(div().flex_none().text_color(l.soft).font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))).child(ready.clone()))
        .child(chevron("team-chevron", shown, 8.5, l.soft, -90.0, 0.0))).w_full()
        .on_click(cx.listener(|room, _, _, cx| { let now = room.body.prefs.on(OPEN, true); room.body.prefs.set(OPEN, !now); cx.notify(); }));
    // He is over the button and not in it: what a button holds is drawn anew at each step of its light.
    let summary = div().relative().w_full().child(summary).child(div().absolute().left(px(6.0)).top_0().bottom_0().flex().items_center().child(picture));
    let bar = div().mx(px(12.0)).mt(px(1.0)).mb(px(6.0)).child(loom::bar("team-dock-bar", 6.0, count, window, cx));
    let lines = rows(room, At::Dock, &all, window, cx);
    div().w_full().flex().flex_col().rounded(px(15.0)).bg(crate::feel::tint(l.paper, l.ink, 0.05)).border_1().border_color(l.ink.opacity(0.09)).child(summary).child(bar)
        .child(drawer("team-rows", shown, move |_, _| div().id("team-rows-all").w_full().max_h(px(240.0)).overflow_y_scroll().px(px(4.0)).pb(px(4.0)).children(lines).into_any_element()))
        .into_any_element()
}

/// The line over the field in the chat of one of them, while the environment is closed.
pub fn aside(room: &mut Room, id: &str, cx: &mut Context<Room>) -> Option<AnyElement> {
    if placed(room) { return None; }
    let all = helpers::crew_with(room, id);
    if all.len() < 2 { return None; }
    let l = Look::of(cx);
    let Notice { icon, words, about, .. } = notice(&all, Some(id));
    let ink = if about.is_some() { l.ink } else { l.soft };
    let body = tap("team-notice", move |p, _, _| div().h(px(28.0)).max_w_full().px(px(9.0)).flex().items_center().gap(px(7.0)).rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.07 * p.light)).text_size(px(12.5)).font_weight(if about.is_some() { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).text_color(ink)
        .child(glyph(icon, 14.0, ink)).child(div().min_w_0().truncate().child(words.clone())).child(glyph("chevron-right", 12.0, ink.opacity(0.7)))).h(px(28.0)).max_w_full();
    let about = notice(&all, Some(id)).about;
    Some(div().w_full().max_w(px(720.0)).mx_auto().flex().child(body.on_click(cx.listener(move |room, _, window, cx| point_at(room, about.clone(), window, cx)))).into_any_element())
}
/// The environment open, with a ring for a moment on the one it is about. Where there is none, the conversation has them over its field.
fn point_at(room: &mut Room, about: Option<String>, window: &mut Window, cx: &mut Context<Room>) {
    if crate::sides::loose(room) || room.parts.stage.page != Page::Chat || !room.parts.stage.roomy() { return super::leave(room, window, cx); }
    room.parts.crew.team.pointed = about.map(|id| (id, Instant::now()));
    if room.divided() { if !room.parts.sides.lantern.open { room.toggle_lantern(cx); } } else if room.parts.sides.place_in.goal() < 0.5 {
        // With something in the panel the environment waits behind it.
        room.side = None;
        if !room.parts.sides.marks.place { crate::sides::toggle_place(room, cx); }
    }
    cx.notify();
}

/// In the bar, how many there are and, when one asks to be looked at, why. A click goes to its conversation.
pub fn counter(room: &Room, chat: &str, cx: &mut Context<Room>) -> Option<AnyElement> {
    let mut all = helpers::of(room, chat);
    if all.is_empty() && room.chat.as_deref() == Some(chat) { all = helpers::latest_of_chat(room); }
    if all.is_empty() { return None; }
    let l = Look::of(cx);
    let Notice { icon, words, number, .. } = notice(&all, None);
    let id = SharedString::from(format!("team-count-{chat}"));
    let body = div().id(id.clone()).h(px(16.0)).px(px(6.0)).flex_none().flex().items_center().gap(px(4.0)).rounded_full().bg(l.ink.opacity(0.09)).text_size(px(10.5)).line_height(px(13.0)).font_weight(FontWeight::SEMIBOLD)
        .font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))).when(icon != "users", |d| d.child(glyph(icon, 11.0, l.ink))).child(number.to_string());
    Some(tip(SharedString::from(format!("tip {id}")), words).child(body).into_any_element())
}

#[cfg(test)]
mod tests {
    use super::{Seen, Work, notice};
    use bruh_core::crew::helpers::Helper;
    fn one(name: &str, state: Work, stuck: u8) -> Seen { Seen { state, stuck, id: name.into(), ..super::helpers::seen(&Helper::pretend(name, "x", Default::default()), false) } }
    #[test]
    fn who_needs_looking_at_goes_first() {
        let mut all = vec![one("a", Work::Working, 0), one("b", Work::Working, 1), one("c", Work::Done, 0)];
        let n = notice(&all, None);
        assert_eq!((n.icon, n.about.as_deref(), n.number), ("hourglass", Some("b"), 2));
        // In its own chat it does not tell on itself.
        let n = notice(&all, Some("b"));
        assert_eq!((n.icon, n.about, n.number), ("users", None, 2));
        all.push(one("d", Work::Failed, 0));
        assert_eq!(notice(&all, None).about.as_deref(), Some("d"));
        let ended = [one("a", Work::Done, 0), one("b", Work::Done, 0)];
        assert_eq!((notice(&ended, None).icon, notice(&ended, None).number), ("circle-check", 2));
        assert_eq!(notice(&[one("a", Work::Done, 0), one("d", Work::Failed, 0)], None).number, 1);
    }
}
