//! «En marcha», over the list of the agents: who is at work, what each one does and what can be done with it from here.
use super::{At, bits, board::{self, Block, Can, Clock, Group, Row, Stand, Who}, face, form};
use crate::{feel::tap, look::*, room::Room, sides::list::ago, speech::{brand, shimmer, tip::{Edge, tip}}, stage, typing::{catalog, menu::{self, Entry}}};
use bruh_core::{catalog::{Lists, ModelOption}, crew::{ASKS, helpers::length}, desk::pass::To, model::{Client, Engine, now}};
use bruh_figure::Mood;
use bruh_system::{chime::Chime, usage::short};
use gpui::{prelude::*, *};
use std::rc::Rc;

/// Every row is as tall as any other, whatever it says: three lines and their air.
const ROW: f32 = 62.0;
const LINE: f32 = 16.0;
const AIR: f32 = 7.0;
/// The side of a button, and how far in the helpers of one begin.
const TOOL: f32 = 26.0;
const DEEP: f32 = 26.0;
/// The ones that ended which are seen before asking for the rest.
const FEW: usize = 4;

#[derive(Default)]
pub struct State {
    /// Who is being told something, in its own row.
    telling: Option<Who>,
    /// «Parar todos» waits for its yes.
    stopping: bool,
    /// The ones that ended, all of them.
    all: bool,
}
impl State { pub(super) fn quiet(&mut self) { (self.telling, self.stopping) = (None, false); } }

/// Whom the work can be given to: worked out once for all the rows.
struct Offer { models: Vec<(Client, ModelOption)>, lists: Lists, spent: Vec<Client>, agents: Vec<(String, String, usize, bool)> }

pub fn section(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    // Asked before: it reads the desk too, and nobody can while it is being read.
    let spent: Vec<Client> = Client::ALL.into_iter().filter(|c| room.desk.spent(*c)).collect();
    let (blocks, agents) = room.desk.read(|s| (board::gather(s, now(), &spent), s.crew.members.iter().map(|m| (m.profile.id.clone(), m.profile.name.clone(), super::avatar::guise(&m.profile), s.crew.at_work(&m.profile.id).is_some())).collect()));
    let there = |who: &Who| blocks.iter().flat_map(|b| std::iter::once(&b.head).chain(&b.under)).any(|r| r.queued.is_none() && r.who == *who && r.can.tell);
    if room.parts.crew.board.telling.as_ref().is_some_and(|who| !there(who)) { room.parts.crew.board.telling = None; }
    let many = board::running(&blocks);
    if many < 2 { room.parts.crew.board.stopping = false; }
    if blocks.is_empty() { return None; }
    let offer = Rc::new(Offer { models: super::offered(room), lists: room.parts.clients.lists().clone(), spent, agents });
    let sure = room.parts.crew.board.stopping;
    let stop = (many > 1).then(|| if sure {
        div().flex().items_center().gap(px(6.0)).child(div().text_size(text::SMALL).text_color(l.soft).child(tf!("¿Parar los {n}?", n = many)))
            .child(bits::button("board-keep", t!("Cancelar"), l.ink, cx).on_click(cx.listener(|room, _, _, cx| { room.parts.crew.board.stopping = false; cx.notify(); })))
            .child(form::destructive("board-stop-all", t!("Parar todos")).on_click(cx.listener(|room, _, _, cx| stop_all(room, cx))))
    } else {
        div().child(bits::button("board-stop", t!("Parar todos"), l.ink, cx).on_click(cx.listener(|room, _, _, cx| { room.parts.crew.board.stopping = true; cx.notify(); })))
    });
    let head = div().h(px(20.0)).pl(px(4.0)).flex().items_center().child(div().flex_1().text_size(text::BODY).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).child(t!("En marcha"))).children(stop);
    let mut out = div().flex_none().w_full().flex().flex_col().gap(px(8.0)).child(head);
    for group in Group::ALL {
        let mine: Vec<&Block> = blocks.iter().filter(|b| b.group == group).collect();
        if mine.is_empty() { continue; }
        let fold = group == Group::Done && mine.len() > FEW + 1;
        let shown = if fold && !room.parts.crew.board.all { FEW } else { mine.len() };
        let mut rows: Vec<AnyElement> = vec![];
        for b in &mine[..shown] {
            rows.push(row(room, &b.head, false, &offer, window, cx));
            for r in &b.under { rows.push(row(room, r, true, &offer, window, cx)); }
        }
        if fold {
            let (open, rest) = (room.parts.crew.board.all, mine.len() - FEW);
            rows.push(tap("board-rest", move |p, _, _| div().h(px(28.0)).px(px(10.0)).flex().items_center().gap(px(5.0)).rounded(corner::TILE).bg(l.ink.opacity(0.05 * p.light)).text_size(text::NOTE).text_color(l.soft)
                .child(if open { t!("Ver menos").to_owned() } else { tf!("Ver {n} más", n = rest) }).child(Chevron::new("board-rest", open).down()))
                .on_click(cx.listener(|room, _, _, cx| { room.parts.crew.board.all = !room.parts.crew.board.all; cx.notify(); })).into_any_element());
        }
        out = out.child(div().flex().flex_col().gap(px(5.0))
            .child(div().pl(px(4.0)).text_size(text::SMALL).line_height(px(14.0)).font_weight(FontWeight::MEDIUM).text_color(if group == Group::Needs { l.ink } else { l.soft }).child(group.title()))
            .child(div().p(px(4.0)).rounded(corner::PANEL).bg(l.ink.opacity(0.055)).flex().flex_col().children(rows)));
    }
    Some(out.into_any_element())
}

/// One of them: who it is, what it was asked and what it does, with its clock over its buttons.
fn row(room: &mut Room, r: &Row, under: bool, offer: &Rc<Offer>, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let id = match &r.queued { Some(q) => format!("{}+{q}", r.who.key()), None => r.who.key() };
    let roomy = room.parts.stage.roomy();
    let telling = r.queued.is_none() && room.parts.crew.board.telling.as_ref() == Some(&r.who);
    let side = if under { 26.0 } else { 34.0 };
    let agent = match &r.who { Who::Agent(id) => offer.agents.iter().find(|a| a.0 == *id).map(|a| a.2), _ => None };
    let mood = match r.stand { Stand::Working if r.queued.is_none() => Mood::Thinking, Stand::Broken | Stand::Asks => Mood::Unsure, _ => Mood::Calm };
    let picture = match agent {
        Some(tone) => face(room, tone, mood, side, Some(r.engine.client), window, cx),
        None => div().size(px(side)).flex_none().flex().items_center().justify_center().rounded(if under { corner::ROW } else { corner::TILE }).bg(l.ink.opacity(0.06)).child(brand::maker(Some(r.engine.client), &r.engine.model, side * 0.56)).into_any_element(),
    };
    let tools = if telling { None } else { Some(tools(r, &id, roomy, offer, cx)) };
    // What stands over the row takes its room from the lines under the first one.
    let taken = tools.as_ref().map_or(0.0, |t| t.1);
    let model = if r.engine.automatic() { String::new() } else { super::helpers::profile(&r.engine) };
    let about = [model, if r.place.is_empty() { String::new() } else { format!("#{}", r.place) }].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ");
    let clock = match r.clock { Clock::None => None, Clock::Since(at) => Some(bits::elapsed(at).into_any_element()), Clock::Took(s) => Some(div().child(length(s)).into_any_element()), Clock::Ago(at) => Some(div().child(ago(at, now())).into_any_element()) };
    let tokens = (r.tokens > 0).then(|| if roomy { tf!("{} tokens", short(r.tokens as i64)) } else { short(r.tokens as i64) });
    let doing: AnyElement = if matches!(r.stand, Stand::Working | Stand::Passing) { div().min_w_0().flex_1().flex().overflow_hidden().font_weight(FontWeight::MEDIUM).child(shimmer(r.doing.clone())).into_any_element() } else {
        let (mark, ink) = match r.stand { Stand::Asks => ("hand", l.ink), Stand::Broken => ("circle-alert", l.ink), Stand::Waiting => ("clock", l.soft), Stand::Stopped => ("circle-stop", l.soft), _ => ("check", l.soft) };
        div().min_w_0().flex_1().flex().items_center().gap(px(5.0)).text_color(ink).child(glyph(mark, 12.0, ink)).child(div().min_w_0().truncate().child(r.doing.clone())).into_any_element()
    };
    let (name, task) = (r.name.clone(), r.task.clone());
    let words = div().flex_1().min_w_0().flex().flex_col().text_size(text::NOTE).line_height(px(LINE))
        .child(div().h(px(LINE)).flex().items_baseline().gap(px(7.0))
            .child(div().flex_none().max_w(relative(if roomy { 0.6 } else { 0.5 })).truncate().text_size(text::BODY).font_weight(FontWeight::SEMIBOLD).child(name))
            .child(div().flex_1().min_w_0().truncate().text_color(l.soft).child(about))
            .child(div().flex_none().flex().gap(px(6.0)).text_size(text::SMALL).text_color(l.soft).children(tokens.map(|t| div().child(t))).children(clock)))
        .when(!telling, |d| d
            .when(!task.is_empty(), |d| d.child(div().h(px(LINE)).pr(px(taken)).child(div().truncate().child(task))))
            .child(div().h(px(LINE)).pr(px(taken)).flex().child(doing)));
    let says = tf!("Abrir {name}", name = r.name.clone());
    let left = px(10.0 + if under { DEEP } else { 0.0 });
    let place = r.who.clone();
    let line = move |light: f32| div().size_full().pl(left).pr(px(10.0)).py(px(AIR)).flex().items_center().gap(px(11.0)).rounded(corner::TILE).bg(l.ink.opacity(0.05 * light)).child(picture).child(words.when(telling, |d| d.h_full()));
    // While something is written in it, a click beside the words does not take the user to another page.
    let body = if telling { line(1.0).into_any_element() } else {
        tap(SharedString::from(format!("board-{id}")), move |p, _, _| line(p.light)).size_full().aria_label(says).on_click(cx.listener(move |room, _, window, cx| visit(room, &place, window, cx))).into_any_element()
    };
    let (held, offer) = (r.clone(), offer.clone());
    let me = cx.weak_entity();
    div().relative().w_full().h(px(ROW)).flex_none()
        .on_mouse_down(MouseButton::Right, move |e, window, cx| menu::open(options(&me, &held, &offer, true), Bounds::new(e.position, size(px(1.0), px(1.0))), true, window, cx))
        .child(body)
        // Beside the row and not in it: a button inside another one does not get its clicks.
        .children(tools.map(|t| div().absolute().right(px(10.0)).bottom(px(5.0)).flex().items_center().gap(px(2.0)).child(t.0)))
        .when(telling, |d| d.children(field(room, left + px(side + 11.0), cx)))
        .into_any_element()
}

/// The buttons of a row, and the room they take.
fn tools(r: &Row, id: &str, roomy: bool, offer: &Rc<Offer>, cx: &mut Context<Room>) -> (AnyElement, f32) {
    let l = Look::of(cx);
    let (can, me) = (r.can, cx.weak_entity());
    let mut all: Vec<AnyElement> = vec![];
    let mut wide = 0.0;
    let key = |what: &str| SharedString::from(format!("board-{what}-{id}"));
    let tool = |what: &'static str, art: &'static str, says: &str, act: Act, cx: &mut Context<Room>| {
        let (who, queued) = (r.who.clone(), r.queued.clone());
        tip(SharedString::from(format!("tip board-{what}-{id}")), says.to_owned()).edge(Edge::Trailing)
            .child(tap(key(what), move |p, _, _| disc(p.light, p.scale, art, &l)).size(px(TOOL)).aria_label(says.to_owned()).on_click(cx.listener(move |room, _, window, cx| { cx.stop_propagation(); act_on(room, act, &who, queued.as_deref(), window, cx) }))).into_any_element()
    };
    // In a small chat there is room for one, and the rest go in a menu.
    if roomy && can.tell { all.push(tool("tell", "message-circle", t!("Decirle algo"), Act::Tell, cx)); wide += TOOL; }
    if roomy && (can.models || can.agents) {
        let (row, offer, me) = (r.clone(), offer.clone(), me.clone());
        let given = menu::trigger(key("pass"), true, move |_, _| pass(&me, &row, &offer), div().size(px(TOOL)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).hover(|s| s.bg(l.ink.opacity(0.1))).child(glyph("arrow-left-right", 16.0, l.ink.opacity(0.82)))).aria_label(t!("Pasar a otro"));
        all.push(tip(SharedString::from(format!("tip board-pass-{id}")), t!("Pasar a otro")).edge(Edge::Trailing).child(given).into_any_element());
        wide += TOOL;
    }
    if can.stop { all.push(tool("stop", "circle-stop", t!("Detener"), Act::Stop, cx)); wide += TOOL; }
    if can.drop { all.push(tool("drop", "x", t!("Quitar de la cola"), Act::Drop, cx)); wide += TOOL; }
    // What waits for the user is the one thing here that looks like a button.
    let pill = if can.go_on { Some((t!("Seguir"), Act::GoOn)) } else { match r.stand { Stand::Asks => Some((t!("Responder"), Act::Open)), Stand::Broken if r.can.models => None, Stand::Broken if !matches!(r.who, Who::Helper(..)) => Some((t!("Revisar"), Act::Open)), _ => None } };
    if let Some((words, act)) = pill {
        let strong = matches!(r.stand, Stand::Asks | Stand::Broken);
        let (who, queued) = (r.who.clone(), r.queued.clone());
        all.push(tap(key("main"), move |p, _, _| div().h(px(24.0)).px(px(11.0)).ml(px(4.0)).flex().items_center().rounded(crate::look::corner::BUTTON).text_size(text::NOTE).line_height(px(15.0)).font_weight(FontWeight::MEDIUM)
            .map(|d| if strong { d.bg(l.ink.opacity(1.0 - 0.14 * p.light)).text_color(l.paper) } else { d.bg(l.ink.opacity(0.09 + 0.06 * p.light)).text_color(l.ink) }).child(words)).h(px(24.0)).aria_label(words)
            .on_click(cx.listener(move |room, _, window, cx| { cx.stop_propagation(); act_on(room, act, &who, queued.as_deref(), window, cx) })).into_any_element());
        wide += 34.0 + 7.0 * words.chars().count() as f32;
    }
    if !roomy && (can.tell || can.models || can.agents) {
        let (row, offer) = (r.clone(), offer.clone());
        all.push(menu::trigger(key("more"), true, move |_, _| options(&me, &row, &offer, false), div().size(px(TOOL)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).hover(|s| s.bg(l.ink.opacity(0.1))).child(glyph("ellipsis", 16.0, l.ink.opacity(0.82)))).aria_label(t!("Más opciones")).into_any_element());
        wide += TOOL;
    }
    // The drawing of a button ends where the clock over it does, and not its round.
    let ends = if !roomy || pill.is_none() { px(-5.0) } else { px(0.0) };
    (div().mr(ends).flex().items_center().gap(px(2.0)).children(all).into_any_element(), if wide > 0.0 { wide + 10.0 } else { 0.0 })
}
fn disc(light: f32, scale: f32, art: &str, l: &Look) -> Div { div().size(px(TOOL * scale)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(0.1 * light)).child(glyph(art, 16.0 * scale, l.ink.opacity(0.82 + 0.18 * light))) }

/// Where the word to one is written: in the place of what it does, which goes on behind.
fn field(room: &mut Room, left: Pixels, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    let field = room.parts.crew.fields.as_ref()?.tell.clone();
    let ready = !field.read(cx).value().trim().is_empty();
    let send = tap("board-send", move |p, _, _| div().size(px(22.0 * p.scale)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(if ready { l.ink } else { l.ink.opacity(0.12) }).child(glyph("arrow-up", 14.0, if ready { l.paper } else { l.soft }))).size(px(22.0)).aria_label(t!("Enviar"))
        .when(ready, |d| d.on_click(cx.listener(|room, _, window, cx| tell(room, window, cx))));
    let close = tap("board-untell", move |p, _, _| disc(p.light, p.scale, "x", &l)).size(px(TOOL)).aria_label(t!("Cancelar")).on_click(cx.listener(|room, _, window, cx| leave(room, window, cx)));
    Some(div().id("board-tell").absolute().left(left).right(px(8.0)).bottom(px(4.0)).h(px(30.0)).flex().items_center().gap(px(4.0))
        .on_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" { cx.stop_propagation(); leave(room, window, cx); }))
        .child(div().flex_1().min_w_0().h(px(30.0)).pl(px(9.0)).pr(px(4.0)).flex().items_center().gap(px(4.0)).rounded(crate::look::corner::TILE).bg(l.ink.opacity(0.07))
            .child(div().flex_1().min_w_0().child(plain_input(&field).text_size(px(12.5)).aria_label(t!("Decirle algo")))).child(send))
        .child(close).into_any_element())
}
fn leave(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    room.parts.crew.board.telling = None;
    if let Some(f) = room.parts.crew.fields.as_ref().map(|f| f.tell.clone()) { f.update(cx, |f, cx| f.set_value("", window, cx)); }
    cx.notify();
}
/// The word goes the way it would from the page of each one.
pub fn tell(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let (Some(who), Some(field)) = (room.parts.crew.board.telling.clone(), room.parts.crew.fields.as_ref().map(|f| f.tell.clone())) else { return };
    let words = field.read(cx).value().trim().to_string();
    if words.is_empty() { return; }
    let busy = room.desk.read(|s| match &who { Who::Chat(id) => s.live.contains_key(id), Who::Agent(id) => s.crew.live.contains_key(id), Who::Helper(..) => true });
    match &who {
        Who::Chat(id) => room.desk.send(id, &words),
        Who::Agent(id) => { let workspace = room.of(|c| c.project.clone()).unwrap_or_else(|| room.new.project.clone()); room.desk.agent_say(id, &words, vec![], workspace); }
        // It ended just now: what was written stays, to be sent elsewhere.
        Who::Helper(_, id) => if !room.desk.tell_helper(id, &words) { return late(room, cx); },
    }
    room.body.chimes.play(if busy { Chime::Queue } else { Chime::Send });
    leave(room, window, cx);
}
fn late(room: &mut Room, cx: &mut Context<Room>) { room.say(Err(t!("Ya no se puede: cambió hace un momento.").into()), cx); }

#[derive(Clone, Copy, PartialEq)]
enum Act { Open, Tell, Stop, GoOn, Drop }
fn act_on(room: &mut Room, act: Act, who: &Who, queued: Option<&str>, window: &mut Window, cx: &mut Context<Room>) {
    match act {
        Act::Open => return visit(room, who, window, cx),
        Act::Stop => { stop(room, who); room.body.chimes.play(Chime::Stop); }
        Act::Drop => if let Some(one) = queued { room.desk.drop_waiting(&who.key(), one); },
        Act::GoOn => { let done = match who { Who::Helper(_, id) => room.desk.resume_helper(id), _ => room.desk.keep_on(&who.key()) }; if !done { late(room, cx); } }
        Act::Tell => {
            let name = room.desk.read(|s| match who { Who::Chat(id) => s.chat(id).map(|c| c.title.clone()), Who::Agent(id) => s.crew.member(id).map(|m| m.profile.name.clone()), Who::Helper(_, id) => s.crew.helpers.find(id).map(|h| h.1.name.clone()) }).unwrap_or_default();
            let Some(f) = room.parts.crew.fields.as_ref().map(|f| f.tell.clone()) else { return };
            f.update(cx, |f, cx| { f.set_value("", window, cx); f.set_placeholder(tf!("Decirle algo a {name}", name = name), window, cx); f.focus(window, cx); });
            room.parts.crew.board.telling = Some(who.clone());
        }
    }
    cx.notify();
}
fn stop(room: &Room, who: &Who) { match who { Who::Chat(id) => room.desk.stop(id), Who::Agent(id) => room.desk.cancel_agent(id), Who::Helper(_, id) => room.desk.stop_helper(id) } }
fn stop_all(room: &mut Room, cx: &mut Context<Room>) {
    room.parts.crew.board.stopping = false;
    // Those at work now, and not when it was asked: one may have begun since. Whoever has helpers takes them with it.
    let all: Vec<Who> = room.desk.read(|s| board::gather(s, now(), &[])).into_iter().map(|b| b.head).filter(|r| r.can.stop).map(|r| r.who).collect();
    for who in &all { stop(room, who); }
    room.body.chimes.play(Chime::Stop);
    cx.notify();
}
/// To its conversation, to its own chat or to what the helper does.
fn visit(room: &mut Room, who: &Who, window: &mut Window, cx: &mut Context<Room>) {
    room.parts.crew.board.quiet();
    match who {
        Who::Chat(id) => { room.show(Some(id.clone()), window, cx); stage::open(room, stage::Page::Chat, window, cx); }
        Who::Agent(id) => super::open(room, id.clone(), window, cx),
        Who::Helper(of, id) => {
            match of.strip_prefix(ASKS) { Some(agent) => super::go(room, At::Chat(super::front(agent)), window, cx), None => { room.show(Some(of.clone()), window, cx); stage::open(room, stage::Page::Chat, window, cx); } }
            super::helpers::open(room, id.clone(), window, cx);
        }
    }
}

/// All that can be done with a row, for the right button and for where there is no room for the buttons. `whole` has also what
/// the row already does.
fn options(me: &WeakEntity<Room>, r: &Row, offer: &Rc<Offer>, whole: bool) -> Vec<Entry> {
    let Can { stop, tell, go_on, models, agents, drop } = r.can;
    let does = |act: Act| { let (me, who, queued) = (me.clone(), r.who.clone(), r.queued.clone()); move |window: &mut Window, cx: &mut App| { let _ = me.update(cx, |room, cx| act_on(room, act, &who, queued.as_deref(), window, cx)); } };
    let mut all = vec![];
    if whole { all.push(Entry::row(t!("Abrir"), does(Act::Open)).icon("arrow-up-right")); }
    if go_on && whole { all.push(Entry::row(t!("Seguir"), does(Act::GoOn)).icon("play")); }
    if tell { all.push(Entry::row(t!("Decirle algo"), does(Act::Tell)).icon("message-circle")); }
    if models || agents { all.push(Entry::more(t!("Pasar a otro"), pass(me, r, offer)).icon("arrow-left-right")); }
    if stop && whole { all.push(Entry::row(t!("Detener"), does(Act::Stop)).icon("circle-stop")); }
    if drop && whole { all.push(Entry::row(t!("Quitar de la cola"), does(Act::Drop)).icon("x")); }
    all
}
/// Who can take it: the models, by their house, and the agents of the user.
fn pass(me: &WeakEntity<Room>, r: &Row, offer: &Rc<Offer>) -> Vec<Entry> {
    let mut all = vec![];
    if r.can.models {
        // An agent keeps the model it is given.
        all.push(Entry::header(if matches!(r.who, Who::Agent(_)) { t!("Cambiar su modelo") } else { t!("Otro modelo") }));
        for client in Client::PICKER {
            let models: Vec<Entry> = offer.models.iter().filter(|o| o.0 == client).map(|(_, model)| {
                let next = catalog::choose(client, model, &r.engine);
                let on = catalog::chosen(&r.engine, client, model, &offer.lists);
                let (me, who) = (me.clone(), r.who.clone());
                Entry { logo: super::mark(client), ..Entry::row(catalog::short(&model.id, client, &offer.lists), move |_, cx| { let _ = me.update(cx, |room, cx| to_model(room, &who, next.clone(), cx)); }) }.on(on).enabled(!on)
            }).collect();
            if models.is_empty() { continue; }
            let out = offer.spent.contains(&client);
            let entry = Entry { logo: super::mark(client), ..Entry::more(catalog::title(client), models) };
            all.push(if out { entry.note(t!("Sin cuota")).enabled(false) } else { entry });
        }
    }
    let others: Vec<&(String, String, usize, bool)> = offer.agents.iter().filter(|a| r.can.agents && r.who != Who::Agent(a.0.clone())).collect();
    if !others.is_empty() {
        all.push(Entry::header(t!("Un agente")));
        for (id, name, tone, busy) in others {
            let (me, seen, who, queued, id, tone) = (me.clone(), me.clone(), r.who.clone(), r.queued.clone(), id.clone(), *tone);
            let entry = Entry::row(name.clone(), move |_, cx| { let _ = me.update(cx, |room, cx| to_agent(room, &who, queued.as_deref(), &id, cx)); })
                .picture(move |window, cx| seen.update(cx, |room, cx| face(room, tone, Mood::Calm, 18.0, None, window, cx)).unwrap_or_else(|_| div().into_any_element()));
            // It will wait its turn there.
            all.push(if *busy { entry.note(t!("Lo hará después de lo suyo")) } else { entry });
        }
    }
    all
}
fn to_model(room: &mut Room, who: &Who, engine: Engine, cx: &mut Context<Room>) {
    let done = match who { Who::Helper(_, id) => room.desk.swap_helper(id, engine), _ => room.desk.pass_on(&who.key(), To::Model(engine)) };
    if !done { late(room, cx); }
    cx.notify();
}
fn to_agent(room: &mut Room, who: &Who, queued: Option<&str>, to: &str, cx: &mut Context<Room>) {
    let done = match (who, queued) { (Who::Agent(from), Some(one)) => room.desk.pass_waiting(from, one, to), _ => room.desk.pass_on(&who.key(), To::Agent(to.into())) };
    if !done { late(room, cx); }
    cx.notify();
}
