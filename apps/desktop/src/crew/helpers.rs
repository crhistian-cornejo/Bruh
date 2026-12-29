//! The helpers a task launches (`HelperViews.swift`): the dock over the field, the chips under an answer, and in the talk the
//! line of each agent that is working for it (`AgentProgress.swift`).
use super::{At, avatar, bits, face};
use crate::{feel::{drawer, row, rows as lit, tap}, look::*, room::{Room, Side}, speech::{brand, chevron, loops::fading, shimmer, tip::{Edge, tip}}, stage, typing::menu::{self, Entry}};
use bruh_core::{crew::helpers::{Helper, Record, State as Work, effort_name, length}, model::Engine};
use bruh_figure::Mood;
use gpui::{prelude::*, *};

const OPEN: &str = "helpersOpen";
/// The least that what one is doing keeps in its line.
const DOING: f32 = 64.0;

#[derive(Default)]
pub struct State { lamp: Option<Entity<crate::feel::RowLight>> }

/// What the window needs of one of them.
#[derive(Clone)]
pub struct Seen { pub id: String, pub name: String, pub task: String, pub engine: Engine, pub state: Work, pub doing: String, pub started: f64, pub seconds: f64, pub asking: bool, pub why: Option<String> }

pub fn seen(h: &Helper, asking: bool) -> Seen {
    Seen {
        id: h.id.clone(), name: h.name.clone(), task: h.task.clone(), engine: h.engine.clone(), state: h.state.clone(), doing: h.doing(), started: h.started, seconds: h.seconds(), asking,
        why: (h.state == Work::Failed).then(|| h.answer.lines().find(|l| !l.trim().is_empty()).map(str::to_owned)).flatten(),
    }
}
/// The ones of the conversation in sight.
pub fn of_chat(room: &Room) -> Vec<Seen> {
    room.chat.as_deref().map_or_else(Vec::new, |chat| of(room, chat))
}
/// The ones at work for a conversation, or for an agent with `ASKS`.
pub fn of(room: &Room, who: &str) -> Vec<Seen> {
    room.desk.read(|s| s.crew.helpers.of(who).iter().map(|h| seen(h, s.approvals.iter().any(|a| a.id.starts_with(&format!("{}{}/", bruh_core::crew::helpers::PASS, h.id))))).collect())
}
/// Who one of an agent works with, now or in an answer of its own.
fn of_agents(room: &Room, id: &str) -> Vec<Seen> {
    let who = room.desk.read(|s| s.crew.helpers.find(id).map(|(who, _)| who.to_owned()).filter(|w| w.starts_with(bruh_core::crew::ASKS)));
    if let Some(who) = who { return of(room, &who); }
    room.desk.read(|s| s.crew.members.iter().flat_map(|m| m.everything()).find(|i| i.helpers.iter().any(|h| h.id == id)).map(|i| i.helpers.iter().map(past).collect())).unwrap_or_default()
}
/// One that went with its turn, from what the answer kept of it.
pub fn past(r: &Record) -> Seen {
    Seen { id: r.id.clone(), name: r.name.clone(), task: r.task.clone(), engine: r.engine.clone(), state: r.state, doing: ended(r.state, r.seconds), started: r.started, seconds: r.seconds, asking: false, why: None }
}
pub fn ended(state: Work, seconds: f64) -> String {
    match state { Work::Done => tf!("Terminó en {}", length(seconds)), Work::Failed => t!("No pudo terminar").into(), _ => t!("Detenido").into() }
}
/// The ones of the conversation in sight: live helpers if any, otherwise the helpers of its latest answer that launched them.
pub fn latest_of_chat(room: &Room) -> Vec<Seen> {
    let live = of_chat(room);
    if !live.is_empty() { return live; }
    let Some(chat) = room.chat.as_deref() else { return vec![] };
    room.desk.read(|s| {
        s.chat(chat)
            .and_then(|c| c.items.iter().rev().find(|i| !i.helpers.is_empty()))
            .map(|i| i.helpers.iter().map(past).collect())
            .unwrap_or_default()
    })
}
/// Whether any live helper belonging to the active conversation is still working.
pub fn has_working(room: &Room) -> bool {
    let Some(chat) = room.chat.as_deref() else { return false };
    room.desk.read(|s| s.crew.helpers.of(chat).iter().any(|h| h.state == Work::Working))
}
/// The ones of the same task as that one, strictly within the active conversation.
pub fn crew_with(room: &Room, id: &str) -> Vec<Seen> {
    let live = of_chat(room);
    if live.iter().any(|h| h.id == id) { return live; }
    let kept = room.chat.as_deref().and_then(|chat| room.desk.read(|s| s.chat(chat).and_then(|c| c.items.iter().find(|i| i.helpers.iter().any(|h| h.id == id))).map(|i| i.helpers.iter().map(past).collect())));
    kept.unwrap_or_else(|| of_agents(room, id))
}
/// «Opus 5.6 · Alto»
pub fn profile(engine: &Engine) -> String {
    let model = if engine.model.is_empty() { engine.client.name().to_owned() } else { crate::typing::catalog::short(&engine.model, engine.client, &Default::default()) };
    if engine.effort.is_empty() { model } else { format!("{model} · {}", effort_name(&engine.effort)) }
}

/// What one of them did: in the panel beside the big chat, in the page of the agents in the small one.
pub fn open(room: &mut Room, id: String, window: &mut Window, cx: &mut Context<Room>) {
    room.parts.crew.helper = Some(id.clone());
    if room.parts.stage.roomy() { room.side = Some(Side::Helper); cx.notify(); }
    else { super::go(room, At::Helper(id), window, cx); stage::open(room, stage::Page::Agents, window, cx); }
}

/// It turns while it works, and then says how it ended.
pub fn mark(state: &Work, asking: bool, cx: &App) -> AnyElement {
    mark_shape("", state, asking, crate::speech::matrix::Shape::Thinking, cx)
}
/// Same as `mark`, with the form of the matrix for what the helper `id` is doing.
pub fn mark_shape(id: &str, state: &Work, asking: bool, shape: crate::speech::matrix::Shape, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    let dark = avatar::dark(cx);
    let pick = |a: u32, b: u32| -> Hsla { rgb(if dark { a } else { b }).into() };
    let inside: AnyElement = if asking { glyph("hand", 14.0, l.ink).into_any_element() } else {
        match state {
            Work::Working => crate::speech::matrix::dots(SharedString::from(format!("matrix {id}")), l.ink, shape).into_any_element(),
            Work::Done => glyph("circle-check", 14.0, pick(0x30d158, 0x34c759).opacity(0.88)).into_any_element(),
            Work::Failed => glyph("circle-alert", 14.0, pick(0xff9f0a, 0xff9500)).into_any_element(),
            Work::Stopped => glyph("circle-stop", 14.0, l.faint).into_any_element(),
        }
    };
    div().size(px(15.0)).flex_none().flex().items_center().justify_center().child(inside).into_any_element()
}

fn halt(id: &str, cx: &mut Context<Room>) -> impl Fn(&mut Window, &mut App) + 'static {
    let (me, id) = (cx.weak_entity(), id.to_owned());
    move |_, cx| { let _ = me.update(cx, |room, cx| { room.desk.stop_helper(&id); cx.notify(); }); }
}

/// One line for each, one click from all it does.
pub fn rows(room: &mut Room, all: &[Seen], key: &'static str, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let light = room.parts.crew.helpers.lamp.get_or_insert_with(|| cx.new(|_| crate::feel::RowLight::new(10.0))).clone();
    let lines: Vec<AnyElement> = all.iter().map(|h| {
        let id = format!("{key}-{}", h.id);
        let under: Option<AnyElement> = if h.state == Work::Working {
            Some(div().min_w(px(DOING)).flex_1().flex().overflow_hidden().child(shimmer(h.doing.clone())).into_any_element())
        } else { h.why.clone().map(|why| div().min_w(px(DOING)).flex_1().truncate().text_color(l.soft).child(why).into_any_element()) };
        let free = under.is_none();
        let time: AnyElement = if h.state == Work::Working { bits::elapsed(h.started).into_any_element() } else { div().child(length(h.seconds)).into_any_element() };
        let (open_id, menu_id, me) = (h.id.clone(), h.id.clone(), cx.weak_entity());
        let working = h.state == Work::Working;
        let stop = std::rc::Rc::new(halt(&h.id, cx));
        let body = row(&light, SharedString::from(id.clone())).w_full().h(px(29.0)).flex_none().flex().items_center().gap(px(8.0)).px(px(8.0)).rounded(px(10.0)).cursor_pointer().text_size(px(12.0)).line_height(px(15.0))
            .child(div().w(px(18.0)).flex_none().flex().justify_center().child(brand::maker(Some(h.engine.client), &h.engine.model, 15.0)))
            // In a narrow chat the model goes first, whole: with no room beside the name it wraps to a line that is not seen.
            // Then the name dies away. What it is doing and how it goes stay.
            .child(div().min_w_0().h(px(15.0)).flex().flex_wrap().gap_x(px(8.0)).overflow_hidden()
                .child(div().min_w_0().max_w(px(180.0)).flex().overflow_hidden().font_weight(FontWeight::SEMIBOLD).child(fading(h.name.clone())))
                .child(div().flex_none().text_color(l.faint).child(profile(&h.engine))))
            .children(under).when(free, |d| d.child(div().flex_1()))
            .child(div().flex_none().text_size(px(11.0)).text_color(l.faint).child(time))
            .child(mark_shape(&h.id, &h.state, h.asking, crate::speech::matrix::Shape::from_doing(&h.doing), cx))
            .on_click(cx.listener(move |room, _, window, cx| open(room, open_id.clone(), window, cx)))
            .on_mouse_down(MouseButton::Right, move |e, window, cx| {
                let (me, id, stop) = (me.clone(), menu_id.clone(), stop.clone());
                let mut entries = vec![Entry::row(t!("Ver lo que hace"), move |window, cx| { let _ = me.update(cx, |room, cx| open(room, id.clone(), window, cx)); }).sf("sidebar.right", "panel-right")];
                if working { entries.push(Entry::row(t!("Detener"), move |window, cx| stop(window, cx)).sf("stop.circle", "circle-stop")); }
                menu::open(entries, Bounds::new(e.position, size(px(1.0), px(1.0))), true, window, cx);
            });
        let says = tf!("Ver lo que hace: {}", h.task.chars().take(180).collect::<String>());
        tip(SharedString::from(format!("tip {id}")), says).child(body).into_any_element()
    }).collect();
    lit(&light, l.ink.opacity(0.06)).w_full().flex().flex_col().children(lines).into_any_element()
}

/// The marks of the models at work, one over the other.
pub(super) fn logos(all: &[Seen], badge: f32, icon: f32, cx: &App) -> Div {
    let l = Look::of(cx);
    div().flex().children(all.iter().take(3).enumerate().map(|(n, h)| div().when(n > 0, |d| d.ml(px(-6.0))).size(px(badge)).flex_none().rounded_full().bg(crate::feel::tint(l.paper, l.ink, 0.07))
        .border_1().border_color(l.paper).flex().items_center().justify_center().child(brand::maker(Some(h.engine.client), &h.engine.model, icon))))
}

/// Over the field and always in sight while the task goes: who each one is and what it is doing.
pub fn dock(room: &mut Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    if !room.live() { return None; }
    let all = of_chat(room);
    docked(room, all, cx)
}
/// The same for the ones of an agent, over the field of its chat.
pub fn dock_of(room: &mut Room, agent: &str, cx: &mut Context<Room>) -> Option<AnyElement> {
    let all = of(room, &format!("{}{agent}", bruh_core::crew::ASKS));
    docked(room, all, cx)
}
fn docked(room: &mut Room, all: Vec<Seen>, cx: &mut Context<Room>) -> Option<AnyElement> {
    if all.is_empty() { return None; }
    let l = Look::of(cx);
    let many = all.len() > 1;
    let shown = room.body.prefs.on(OPEN, true) || !many;
    let left = all.iter().filter(|h| h.state == Work::Working).count();
    let summary = many.then(|| {
        let words = if left == 0 { tf!("{} agentes listos", all.len()) } else if left == all.len() { tf!("{left} agentes trabajando", left = left) } else { tf!("{} de {} listos", all.len() - left, all.len()) };
        let asks = all.iter().any(|h| h.asking);
        let stack = logos(&all, 17.0, 10.5, cx);
        tap("helpers-fold", move |p, _, _| div().h(px(30.0)).w_full().px(px(12.0 * p.scale)).flex().items_center().gap(px(8.0)).text_size(px(12.0)).line_height(px(15.0)).font_weight(FontWeight::MEDIUM)
            .child(stack).child(crate::finish::morph("helpers-words", words, 0.2)).when(asks, |d| d.child(div().text_color(l.soft).child(t!("Uno te necesita")))).child(div().flex_1())
            .child(chevron("helpers-chevron", shown, 8.5, l.soft, -90.0, 0.0))).h(px(30.0)).w_full()
            .on_click(cx.listener(|room, _, _, cx| { let now = room.body.prefs.on(OPEN, true); room.body.prefs.set(OPEN, !now); cx.notify(); }))
    });
    let lines = rows(room, &all, "dock", cx);
    Some(div().w_full().flex().flex_col().rounded(px(15.0)).bg(crate::feel::tint(l.paper, l.ink, 0.05)).border_1().border_color(l.ink.opacity(0.09))
        .children(summary)
        .child(drawer("helpers-rows", shown, move |_, _| div().p(px(4.0)).when(many, |d| d.pt(px(0.0))).child(lines).into_any_element()))
        .into_any_element())
}

/// The agents that took part in an answer, each one a click away from what it did.
pub fn chips(records: &[Record], cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    div().w_full().flex().flex_wrap().gap(px(5.0)).children(records.iter().map(|r| {
        let (id, state, client, name, time) = (r.id.clone(), r.state.clone(), r.engine.client, r.name.clone(), length(r.seconds));
        let help = format!("{}: {}", crate::typing::catalog::short(&r.engine.model, r.engine.client, &Default::default()), r.task.chars().take(180).collect::<String>());
        let key = SharedString::from(format!("chip-{id}"));
        let chip = tap(key.clone(), move |p, _, cx| {
            let dark = avatar::dark(cx);
            div().h(px(25.0)).pl(px(7.0)).pr(px(9.0)).flex().items_center().gap(px(5.0)).rounded_full().bg(l.ink.opacity(0.055 + 0.055 * p.light)).text_size(px(11.5 * p.scale)).line_height(px(14.0))
                .child(brand::logo(Some(client), 13.0)).child(div().font_weight(FontWeight::MEDIUM).child(name.clone()))
                .when(state != Work::Done, |d| d.child(glyph(if state == Work::Failed { "circle-alert" } else { "circle-stop" }, 12.0, if state == Work::Failed { rgb(if dark { 0xff9f0a } else { 0xff9500 }).into() } else { l.faint })))
                .child(div().text_color(l.faint).child(time.clone()))
        }).h(px(25.0)).on_click(cx.listener(move |room, _, window, cx| open(room, id.clone(), window, cx)));
        tip(SharedString::from(format!("tip {key}")), help).child(chip)
    }))
}

/// The agents working for this conversation, each on a capsule that leads to what it does.
pub fn progress(room: &mut Room, chat: &str, window: &mut Window, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let all: Vec<Busy> = room.desk.read(|s| s.crew.members.iter().filter_map(|m| {
        let (who, run) = s.crew.runs(&m.profile.id).find(|(_, r)| r.task.talk.as_deref() == Some(chat))?;
        Some((who.clone(), m.profile.name.clone(), avatar::guise(&m.profile), m.profile.client, run.activity(), run.started, run.task.text.clone()))
    }).collect());
    capsules(room, all, |room, who, window, cx| super::open(room, who, window, cx), window, cx)
}
/// The conversations where that agent is at work now, over the field of its own chat. Each leads to its conversation.
pub fn elsewhere(room: &mut Room, agent: &str, window: &mut Window, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let mut all: Vec<Busy> = room.desk.read(|s| s.crew.member(agent).into_iter().flat_map(|m| s.crew.runs(agent).filter_map(move |(who, run)| {
        let chat = s.chat(bruh_core::crew::talk_of(who)?)?;
        let title = if chat.title.trim().is_empty() { t!("Conversación nueva").to_owned() } else { chat.title.clone() };
        Some((who.clone(), title, avatar::guise(&m.profile), m.profile.client, run.activity(), run.started, run.task.text.clone()))
    })).collect());
    all.sort_by(|a, b| a.5.total_cmp(&b.5));
    capsules(room, all, |room, who, window, cx| if let Some(talk) = bruh_core::crew::talk_of(&who) {
        room.show(Some(talk.to_owned()), window, cx);
        crate::stage::open(room, crate::stage::Page::Chat, window, cx);
    }, window, cx)
}
/// Its place, what it is called here, its face, its client, what it does, since when and what it was asked.
type Busy = (String, String, usize, bruh_core::model::Client, &'static str, f64, String);
fn capsules(room: &mut Room, all: Vec<Busy>, go: fn(&mut Room, String, &mut Window, &mut Context<Room>), window: &mut Window, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let l = Look::of(cx);
    all.into_iter().map(|(id, name, tone, client, doing, started, task)| {
        let picture = face(room, tone, Mood::Thinking, 24.0, Some(client), window, cx);
        let ring = avatar::ink(tone, cx);
        let status = format!("{doing}…");
        let open_id = id.clone();
        let capsule = tap(SharedString::from(format!("agent-progress-{id}")), move |p, _, _| div().w_full().px(px(11.0)).py(px(8.0 * p.scale)).flex().items_center().gap(px(8.0)).rounded_full().bg(l.ink.opacity(0.06)).text_size(px(12.0)).line_height(px(15.0))
            .child(picture).child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(name.clone()))
            .child(div().flex_none().flex().overflow_hidden().child(shimmer(status))).child(div().flex_none().text_color(l.faint).child(bits::elapsed(started)))
            .child(div().flex_1()).child(bits::spinner(12.5, 1.6, ring, l.ink.opacity(0.13))).child(glyph("chevron-right", 12.0, l.faint)))
            .w_full().on_click(cx.listener(move |room, _, window, cx| go(room, open_id.clone(), window, cx)));
        let says = if task.is_empty() { t!("Ver el avance").to_owned() } else { tf!("Ver el avance: {}", task.chars().take(160).collect::<String>()) };
        tip(SharedString::from(format!("tip progress {id}")), says).edge(Edge::Leading).child(capsule).into_any_element()
    }).collect()
}

/// «@revisor · Claude Opus 5.6» with its face, over an answer in a conversation.
pub fn byline(room: &mut Room, agent: &str, client: bruh_core::model::Client, model: &str, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let tone = room.desk.read(|s| s.crew.named(agent).map(|m| avatar::guise(&m.profile)));
    let mark = match tone { Some(tone) => face(room, tone, Mood::Calm, 30.0, None, window, cx), None => div().size(px(30.0)).flex().items_center().justify_center().child(brand::logo(Some(client), 20.0)).into_any_element() };
    signed(mark, agent, if model.is_empty() { String::new() } else { super::model_name(client, model) }, cx)
}
/// Who speaks: the face, the name alone and, under it, the model.
pub fn signed(face: AnyElement, name: &str, model: String, cx: &App) -> Div {
    div().h(px(32.0)).flex().items_center().gap(px(9.0)).child(face).child(div().min_w_0().flex().flex_col()
        .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).text_size(px(13.0)).line_height(px(16.0)).child(name.to_owned()))
        .when(!model.is_empty(), |d| d.child(div().min_w_0().truncate().text_size(px(11.0)).line_height(px(14.0)).text_color(Look::of(cx).soft).child(model))))
}
