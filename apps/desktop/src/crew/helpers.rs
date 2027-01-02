//! The helpers a task launches (`HelperViews.swift`): who they are, the chips under an answer, and in the talk the
//! line of each agent that is working for it (`AgentProgress.swift`).
use super::{At, avatar, bits, face};
use crate::{feel::tap, look::*, room::Room, speech::{brand, shimmer, tip::{Edge, tip}}, stage};
use bruh_core::{crew::helpers::{Helper, Record, State as Work, effort_name, length}, model::Engine};
use bruh_figure::Mood;
use gpui::{prelude::*, *};

/// What the window needs of one of them.
#[derive(Clone)]
pub struct Seen { pub id: String, pub name: String, pub task: String, pub engine: Engine, pub state: Work, pub doing: String, pub started: f64, pub seconds: f64, pub asking: bool, pub why: Option<String>,
    /// 1 when it has given no sign for long, 2 when for far too long, and the seconds since the last one.
    pub stuck: u8, pub quiet: f64 }

pub fn seen(h: &Helper, asking: bool) -> Seen {
    let stalled = h.stalled();
    Seen {
        stuck: stalled.map_or(0, |s| 1 + s.1 as u8), quiet: stalled.map_or(0.0, |s| s.0),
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
    Seen { id: r.id.clone(), name: r.name.clone(), task: r.task.clone(), engine: r.engine.clone(), state: r.state, doing: ended(r.state, r.seconds), started: r.started, seconds: r.seconds, asking: false, why: None, stuck: 0, quiet: 0.0 }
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

/// All that one of them does: in the big window in the place of its conversation, and in the small one, in the page of the agents.
pub fn open(room: &mut Room, id: String, window: &mut Window, cx: &mut Context<Room>) {
    let c = room.parts.crew.at.clone();
    let own = room.parts.stage.page == stage::Page::Chat && room.chat.as_deref().is_some_and(|chat| belongs(room, chat, &id));
    if room.parts.stage.roomy() && own {
        room.parts.crew.inside = Some(id);
        room.parts.crew.seat.get_or_insert_with(|| cx.focus_handle()).focus(window, cx);
        return cx.notify();
    }
    // From the chat of an agent it goes back to it.
    room.parts.crew.behind = matches!(&c, At::Chat(_)).then_some(c).filter(|_| room.parts.stage.page == stage::Page::Agents);
    super::go(room, At::Helper(id), window, cx);
    stage::open(room, stage::Page::Agents, window, cx);
}
/// Whether it works for that conversation or did for one of its answers.
fn belongs(room: &Room, chat: &str, id: &str) -> bool {
    room.desk.read(|s| s.crew.helpers.of(chat).iter().any(|h| h.id == id) || s.chat(chat).is_some_and(|c| c.items.iter().flat_map(|i| &i.helpers).any(|h| h.id == id)))
}
/// The one whose chat takes the place of the conversation in sight, if it is still of it.
pub fn inside(room: &Room) -> Option<String> {
    let id = room.parts.crew.inside.clone()?;
    (room.parts.stage.roomy() && room.parts.stage.view() == stage::View::Chat && belongs(room, room.chat.as_deref()?, &id)).then_some(id)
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

/// The agents that took part in an answer, each one a click away from what it did.
pub fn chips(records: &[Record], cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    div().w_full().flex().flex_wrap().gap(px(5.0)).children(records.iter().map(|r| {
        let (id, state, client, name, time) = (r.id.clone(), r.state.clone(), r.engine.client, r.name.clone(), length(r.seconds));
        let help = format!("{}: {}", crate::typing::catalog::short(&r.engine.model, r.engine.client, &Default::default()), r.task.chars().take(180).collect::<String>());
        let key = SharedString::from(format!("chip-{id}"));
        let chip = tap(key.clone(), move |p, _, cx| {
            let dark = avatar::dark(cx);
            div().h(px(25.0)).pl(px(7.0)).pr(px(9.0)).flex().items_center().gap(px(5.0)).rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(0.055 + 0.055 * p.light)).text_size(px(11.5 * p.scale)).line_height(px(14.0))
                .child(brand::logo(Some(client), 13.0)).child(div().font_weight(FontWeight::MEDIUM).child(name.clone()))
                .when(state != Work::Done, |d| d.child(glyph(if state == Work::Failed { "circle-alert" } else { "circle-stop" }, 12.0, if state == Work::Failed { rgb(if dark { 0xff9f0a } else { 0xff9500 }).into() } else { l.faint })))
                .child(div().text_color(l.faint).child(time.clone()))
        }).h(px(25.0)).on_click(cx.listener(move |room, _, window, cx| open(room, id.clone(), window, cx)));
        tip(SharedString::from(format!("tip {key}")), help).child(chip)
    }))
}

/// The agents working for this conversation, each on a capsule that leads to what it does. In a group, the ones its lead has put to
/// work are in the environment, and here only while that one is closed.
pub fn progress(room: &mut Room, chat: &str, window: &mut Window, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let told = super::team::placed(room);
    let all: Vec<Busy> = room.desk.read(|s| s.crew.members.iter().filter_map(|m| {
        let (who, run) = s.crew.runs(&m.profile.id).find(|(_, r)| r.task.talk.as_deref() == Some(chat) && !(told && r.task.from.is_some()))?;
        Some((who.clone(), m.profile.name.clone(), avatar::guise(&m.profile), m.profile.client, run.activity(), run.started, run.task.text.clone()))
    }).collect());
    capsules(room, all, |room, who, window, cx| super::open(room, who, window, cx), window, cx)
}
/// The conversations and the automations where that agent is at work now, over the field of its own chat. Each leads to its place.
pub fn elsewhere(room: &mut Room, agent: &str, window: &mut Window, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let mut all: Vec<Busy> = room.desk.read(|s| s.crew.member(agent).into_iter().flat_map(|m| s.crew.runs(agent).filter_map(move |(who, run)| {
        if bruh_core::crew::routine_of(who).is_some() { return Some((who.clone(), tf!("Corriendo «{name}»", name = run.task.title), avatar::guise(&m.profile), m.profile.client, run.activity(), run.started, String::new())); }
        let chat = s.chat(bruh_core::crew::talk_of(who)?)?;
        let title = if chat.title.trim().is_empty() { t!("Conversación nueva").to_owned() } else { chat.title.clone() };
        Some((who.clone(), title, avatar::guise(&m.profile), m.profile.client, run.activity(), run.started, run.task.text.clone()))
    })).collect());
    all.sort_by(|a, b| a.5.total_cmp(&b.5));
    capsules(room, all, |room, who, window, cx| if bruh_core::crew::routine_of(&who).is_some() { crate::stage::open(room, crate::stage::Page::Automations, window, cx); } else if let Some(talk) = bruh_core::crew::talk_of(&who) {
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
        let status = format!("{}…", bruh_lang::tr(doing));
        let open_id = id.clone();
        // Nothing else in this chat stops an automation.
        let stop = bruh_core::crew::routine_of(&id).map(|_| {
            let id = id.clone();
            crate::sides::action(SharedString::from(format!("agent-progress-stop-{id}")), "circle-stop", t!("Detener"), false, cx).on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); room.desk.cancel_agent(&id); cx.notify(); }))
        });
        let capsule = tap(SharedString::from(format!("agent-progress-{id}")), move |p, _, _| div().w_full().px(px(11.0)).py(px(8.0 * p.scale)).flex().items_center().gap(px(8.0)).rounded(crate::look::corner::TILE).bg(l.ink.opacity(0.06)).text_size(px(12.0)).line_height(px(15.0))
            .child(picture).child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(name.clone()))
            .child(div().flex_none().flex().overflow_hidden().child(shimmer(status))).child(div().flex_none().text_color(l.faint).child(bits::elapsed(started)))
            .child(div().flex_1()).child(Spinner::new(ring).sized(12.5, 1.6).track(l.ink.opacity(0.13))).child(glyph("chevron-right", 12.0, l.faint)))
            .w_full().on_click(cx.listener(move |room, _, window, cx| go(room, open_id.clone(), window, cx)));
        let capsule = div().w_full().flex().items_center().gap(px(4.0)).child(div().flex_1().min_w_0().child(capsule)).children(stop);
        let says = if task.is_empty() { t!("Ver el avance").to_owned() } else { tf!("Ver el avance: {}", task.chars().take(160).collect::<String>()) };
        tip(SharedString::from(format!("tip progress {id}")), says).edge(Edge::Leading).child(capsule).into_any_element()
    }).collect()
}

/// «@revisor · Claude Opus 5.6» with its face, over an answer in a conversation.
pub fn byline(room: &mut Room, agent: &str, client: bruh_core::model::Client, model: &str, at: f64, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let tone = room.desk.read(|s| s.crew.named(agent).map(|m| avatar::guise(&m.profile)));
    let mark = match tone { Some(tone) => face(room, tone, Mood::Calm, 30.0, None, window, cx), None => div().size(px(30.0)).flex().items_center().justify_center().child(brand::logo(Some(client), 20.0)).into_any_element() };
    signed(mark, agent, if model.is_empty() { String::new() } else { super::model_name(client, model) }, Some(at), cx)
}
/// Who speaks: the face, the name with the hour it answered and, under it, the model.
pub fn signed(face: AnyElement, name: &str, model: String, at: Option<f64>, cx: &App) -> Div {
    let l = Look::of(cx);
    div().h(px(32.0)).flex().items_center().gap(px(9.0)).child(face).child(div().min_w_0().flex().flex_col()
        .child(div().min_w_0().flex().items_center().gap(px(7.0)).child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).text_size(px(13.0)).line_height(px(16.0)).child(name.to_owned())).children(at.map(|at| crate::speech::hour::mark(at, &l))))
        .when(!model.is_empty(), |d| d.child(div().min_w_0().truncate().text_size(px(11.0)).line_height(px(14.0)).text_color(l.soft).child(model))))
}
