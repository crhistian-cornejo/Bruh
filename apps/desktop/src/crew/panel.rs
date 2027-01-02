//! All that one of the helpers does, as it does it (`HelperView`): what it was asked, its steps, its words and its answer.
//! In the big window it takes the place of its conversation; in the small one it is a page of the agents.
use super::{At, bits, chat, go, helpers};
use crate::{feel::tap, look::*, room::Room, sides::{back as back_tool, bare}, speech::{List, Whole, brand, split, Passage, tip::{Edge, tip}}, stage, typing::{catalog, menu::{self, Entry}}};
use bruh_core::{crew::helpers::{State as Work, effort_name}, model::{Engine, Step}};
use gpui::{prelude::*, *};

/// In the place of the conversation, or in the page of the agents, always with the way back.
pub fn page(room: &mut Room, id: &str, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    div().when_some(room.parts.crew.seat.clone(), |d, seat| d.track_focus(&seat)).size_full().flex().flex_col().p(px(14.0)).when(room.parts.stage.roomy(), |d| d.pt(px(crate::sides::geometry::TOP))).child(view(room, id, false, window, cx)).into_any_element()
}

/// Inside a right-sidebar tab: omits any redundant sub-header (the tab pill owns the name, `pane_header` hosts actions).
pub fn in_panel(room: &mut Room, id: &str, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    div().size_full().flex().flex_col().px(px(10.0)).pb(px(10.0)).child(view(room, id, true, window, cx)).into_any_element()
}

/// Inline trailing controls for an embedded subagent tab in `pane_header` (stop/swap while running, or copy answer).
pub fn header_tools(room: &mut Room, id: &str, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let Some(now) = read(room, id) else { return Vec::new() };
    let working = now.state == Work::Working;
    let key = format!("helper-{id}");
    let mut tools = Vec::new();
    if working && !now.agent {
        tools.push(swap(room, id, &now.engine, cx));
        let held = id.to_owned();
        tools.push(crate::room::panel::header_icon(
            "helper-stop",
            "circle-stop",
            t!("Detener este agente"),
            false,
            cx.listener(move |room, _, _, cx| {
                room.desk.stop_helper(&held);
                cx.notify();
            }),
            cx,
        ));
    } else if !now.answer.is_empty() {
        let mark = format!("{key}-copy");
        let copied = room.parts.speech.copied.contains_key(&mark);
        let says = if copied { t!("Copiado") } else { t!("Copiar la respuesta") };
        let answer = now.answer.clone();
        tools.push(crate::room::panel::header_icon(
            "helper-copy",
            if copied { "check" } else { "copy" },
            says,
            copied,
            cx.listener(move |room, _, _, cx| room.copy(&mark, &answer, cx)),
            cx,
        ));
    }
    tools
}

struct Now {
    name: String, task: String, engine: Engine, state: Work, notes: Vec<String>, steps: Vec<Step>, draft: String, answer: String,
    doing: String, hears: bool, agent: bool, started: f64, seconds: f64,
}
fn read(room: &Room, id: &str) -> Option<Now> {
    room.desk.read(|s| s.crew.helpers.find(id).map(|(_, h)| Now {
        name: h.name.clone(), task: h.task.clone(), engine: h.engine.clone(), state: h.state, notes: h.notes.clone(), steps: h.steps.clone(), draft: h.draft.clone(), answer: h.answer.clone(),
        doing: h.doing(), hears: h.hears(), agent: s.crew.named(&h.name).is_some(), started: h.started, seconds: h.seconds(),
    }).or_else(|| s.chats.iter().flat_map(|c| &c.items).flat_map(|i| &i.helpers).find(|h| h.id == id).map(|h| Now {
        name: h.name.clone(), task: h.task.clone(), engine: h.engine.clone(), state: h.state, notes: vec![], steps: h.steps.clone(), draft: String::new(), answer: h.answer.clone(),
        doing: helpers::ended(h.state, h.seconds), hears: false, agent: s.crew.named(&h.name).is_some(), started: h.started, seconds: h.seconds,
    })))
}

fn view(room: &mut Room, id: &str, embedded: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let Some(now) = read(room, id) else {
        let lost = div().size_full().flex().flex_col().items_center().justify_center().gap(px(10.0)).p(px(16.0)).child(div().text_size(px(12.5)).text_color(l.soft).child(t!("Este subagente terminó con su tarea.")));
        return if embedded {
            lost.into_any_element()
        } else {
            lost.child(bits::button("helper-gone", t!("Volver al chat"), l.ink, cx).on_click(cx.listener(|room, _, window, cx| leave(room, window, cx)))).into_any_element()
        };
    };
    let working = now.state == Work::Working;
    let (parts, rest) = split(&now.steps, if working { &now.draft } else { &now.answer }, working);
    let key = format!("helper-{id}");
    // Who wants the work of an answer in one line has it here too.
    let one = room.in_one();
    let whole = one.then(|| Whole { writes: !rest.is_empty(), took: (!working && now.seconds > 0.0).then_some(now.seconds) });
    let parts = if one { crate::speech::gathered(parts) } else { parts };
    let verbose = room.body.prefs.on("verbose", false);

    let mut all: Vec<AnyElement> = vec![];
    // The task, folded when it is long.
    let tall = now.task.lines().map(|l| 1 + l.chars().count() / 52).sum::<usize>() as f32 * 18.0;
    let task = div().text_size(px(13.0)).line_height(px(18.0)).child(room.said(&format!("{key}-task"), &now.task, cx)).into_any_element();
    let task = room.folded(&format!("{key}-task"), 96.0, tall, task, cx);
    all.push(div().w_full().pl(px(28.0)).child(div().w_full().px(px(13.0)).py(px(10.0)).rounded(px(18.0)).bg(l.ink.opacity(0.07)).child(task)).into_any_element());
    for (n, note) in now.notes.iter().enumerate() {
        let words = room.said(&format!("{key}-note{n}"), note, cx);
        all.push(div().w_full().pl(px(44.0)).flex().justify_end().child(div().min_w_0().px(px(13.0)).py(px(9.0)).rounded(px(18.0)).bg(l.ink.opacity(0.07)).text_size(px(13.0)).line_height(px(17.0)).child(words)).into_any_element());
    }
    let count = parts.len();
    let slides = crate::speech::slides(now.steps.iter());
    // The steps at work already say what it does.
    let mut lively = false;
    for (i, part) in parts.into_iter().enumerate() {
        let at = format!("{key}:{}", part.id());
        lively |= working && (one || rest.is_empty()) && i + 1 == count && matches!(part, Passage::Work(_));
        all.push(match part {
            Passage::Work(steps) => {
                let working = working && (one || rest.is_empty()) && i + 1 == count;
                let shape = crate::speech::matrix::Shape::from_activity(&now.steps, &now.draft, &now.doing, false, false);
                room.step_list(List { key: format!("{key}-wait"), owner: &key, steps: &steps, working, faced: false, doing: now.doing.clone(), shape: Some(shape), listed: true, quiet: one, open: !one || verbose && working, since: (one && working).then_some(now.started), whole, slides: &slides }, window, cx)
            }
            Passage::Compacted(s) => crate::speech::compacted::line(&s.id, &s.detail, s.ended, window, cx).into_any_element(),
            Passage::Words(_, said) => { room.author(&format!("m{at}"), &now.name, cx); crate::cards::answer(&said, &at, false, &[], window, cx) }
        });
    }
    if !rest.is_empty() {
        room.author(&format!("m{key}"), &now.name, cx);
        all.push(if working { room.writing(&key, &rest, window, cx) } else { crate::cards::answer(&rest, &key, false, &[], window, cx) });
    }
    if working { if !lively {
        let shape = crate::speech::matrix::Shape::from_activity(&now.steps, &now.draft, &now.doing, false, false);
        all.push(room.step_list(List { key: format!("{key}-wait"), owner: &key, steps: &[], working: true, faced: false, doing: now.doing.clone(), shape: Some(shape), listed: false, quiet: false, open: false, since: None, whole: None, slides: &slides }, window, cx));
    } } else {
        all.push(div().flex().items_center().gap(px(6.0)).text_size(px(11.5)).line_height(px(14.0)).text_color(l.soft).child(helpers::mark(&now.state, false, cx)).child(now.doing.clone()).into_any_element());
    }

    // At work it is followed at its end; done, it opens at its beginning.
    let stuck = (now.steps.len() + now.notes.len() + 1, now.draft.len());
    let end = room.parts.crew.ends.entry(key.clone()).or_default();
    let scroll = if working { end.follow(stuck, false) } else { end.scroll.clone() };
    let list = div().id(SharedString::from(key.clone())).size_full().overflow_y_scroll().track_scroll(&scroll).flex().flex_col().items_center()
        .child(div().w_full().max_w(px(720.0)).flex_none().flex().flex_col().gap(px(12.0)).px(px(if embedded { 6.0 } else { 16.0 })).pt(px(if embedded { 10.0 } else { chat::HEAD })).pb(px(12.0)).children(all));

    let inside = !embedded && room.parts.crew.inside.as_deref() == Some(id);
    // In the place of the conversation, what goes back says its name.
    let leading = if embedded || crate::sides::trail::alone(room) {
        None
    } else if inside {
        let title = room.front().map(|c| c.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| t!("Conversación").into());
        let words = title.clone();
        let wide = room.parts.crew.wide.get();
        let body = tap("helper-back", move |p, _, _| div().h(px(28.0)).pl(px(6.0)).pr(px(9.0)).flex().items_center().gap(px(5.0)).rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.07 * p.light)).text_size(px(13.0)).line_height(px(16.0)).font_weight(FontWeight::MEDIUM).text_color(l.ink.opacity(0.62 + 0.38 * p.light))
            .child(glyph("chevron-left", 14.0, l.ink.opacity(0.62 + 0.38 * p.light)))
            // With no room beside the face only the arrow is left.
            .when(wide > 520.0, |d| d.child(div().max_w(px((wide / 2.0 - 190.0).clamp(60.0, 260.0))).truncate().child(words.clone())))).h(px(28.0));
        Some(tip("tip helper-back", tf!("Volver a {title}", title = title)).keys("esc").edge(Edge::Leading).below().child(body.on_click(cx.listener(|room, _, window, cx| leave(room, window, cx)))).into_any_element())
    } else {
        Some(tip("tip helper-back", t!("Volver al chat")).edge(Edge::Leading).below().child(back_tool("helper-back", t!("Volver al chat"), cx).on_click(cx.listener(|room, _, window, cx| leave(room, window, cx)))).into_any_element())
    };
    let width = room.parts.crew.wide.clone();
    let measure = canvas(move |b, window, _| { let now = f32::from(b.size.width); if (width.replace(now) - now).abs() > 0.5 { window.request_animation_frame(); } }, |_, _, _, _| {}).absolute().inset_0();
    let mut trailing: Vec<AnyElement> = vec![];
    if working && !now.agent {
        trailing.push(swap(room, id, &now.engine, cx));
        let held = id.to_owned();
        trailing.push(tip("tip helper-stop", t!("Detener este agente")).edge(Edge::Trailing).below().child(bare("helper-stop", "circle-stop", t!("Detener este agente"), false, cx).on_click(cx.listener(move |room, _, _, cx| { room.desk.stop_helper(&held); cx.notify(); }))).into_any_element());
    } else if !now.answer.is_empty() {
        let mark = format!("{key}-copy");
        let copied = room.parts.speech.copied.contains_key(&mark);
        let says = if copied { t!("Copiado") } else { t!("Copiar la respuesta") };
        let answer = now.answer.clone();
        trailing.push(tip("tip helper-copy", says).edge(Edge::Trailing).below().child(bare("helper-copy", if copied { "check" } else { "copy" }, says, false, cx).on_click(cx.listener(move |room, _, _, cx| room.copy(&mark, &answer, cx)))).into_any_element());
    }
    let picture = super::team::alone(room, id, if embedded { 26.0 } else { 37.0 }, window, cx).unwrap_or_else(|| brand::maker(Some(now.engine.client), &now.engine.model, if embedded { 20.0 } else { 25.0 }).into_any_element());
    let field = (working && now.hears).then(|| field(room, &now.name, window, cx)).flatten();
    if embedded {
        return div().size_full().flex().flex_col().gap(px(4.0))
            .child(div().flex_1().min_h_0().child(list))
            .children(field.map(|f| div().flex_none().child(f)))
            .into_any_element();
    }
    // In the big window its page leaves its corners to the buttons of the window, past its own padding of 14.
    let (left, right) = super::margins(room, room.parts.stage.roomy());
    let right = if inside { room.corner() } else { right };
    let margins = ((left - 14.0).max(0.0), (right - 14.0).max(0.0));
    let head = chat::head(picture, now.name.clone(), helpers::profile(&now.engine), working.then(|| l.ink.opacity(0.7)), leading, trailing, margins, cx);
    let others = inside.then(|| super::team::aside(room, id, cx)).flatten();
    div().size_full().flex().flex_col().gap(px(8.0)).child(measure)
        .child(div().flex_1().min_h_0().relative().child(chat::under(list)).child(div().absolute().top_0().left_0().right_0().child(head)))
        .children(others).children(field.map(|f| div().flex_none().child(f)))
        .into_any_element()
}

/// Back to where it was opened from.
pub fn leave(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.crew.inside.take().is_some() {
        room.fields.text.update(cx, |f, cx| f.focus(window, cx));
        return cx.notify();
    }
    if let Some(at) = room.parts.crew.behind.take() { return go(room, at, window, cx); }
    go(room, At::List, window, cx);
    stage::open(room, stage::Page::Chat, window, cx);
}

/// Another model for the same part, or the same one thinking more or less.
fn swap(room: &mut Room, id: &str, engine: &Engine, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let (offered, lists) = (super::offered(room), room.parts.clients.lists().clone());
    let levels = catalog::levels(engine, &lists);
    let (me, held, engine) = (cx.weak_entity(), id.to_owned(), engine.clone());
    let entries = move |_: &mut Window, _: &mut App| {
        let to = |next: Engine| { let (me, held) = (me.clone(), held.clone()); move |_: &mut Window, cx: &mut App| { let _ = me.update(cx, |room, cx| { room.desk.swap_helper(&held, next.clone()); cx.notify(); }); } };
        let mut all = vec![Entry::header(t!("Repetir su parte con"))];
        for client in bruh_core::model::Client::PICKER {
            let models: Vec<Entry> = offered.iter().filter(|o| o.0 == client).map(|(_, model)| {
                let next = catalog::choose(client, model, &engine);
                let on = catalog::chosen(&engine, client, model, &lists);
                Entry { logo: super::mark(client), ..Entry::row(catalog::short(&model.id, client, &lists), to(next)) }.on(on).enabled(!on)
            }).collect();
            if !models.is_empty() { all.push(Entry { logo: super::mark(client), ..Entry::more(catalog::title(client), models) }); }
        }
        if levels.len() > 1 {
            all.push(Entry::header(t!("Esfuerzo")));
            let rows = levels.iter().map(|level| Entry::row(effort_name(level), to(Engine { effort: level.to_string(), ..engine.clone() })).on(*level == engine.effort)).collect();
            all.push(Entry::more(effort_name(&engine.effort), rows).sf("gauge.with.dots.needle.50percent", "gauge"));
        }
        all
    };
    let face = div().size(px(30.0)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).hover(|s| s.bg(l.ink.opacity(0.08))).child(glyph("refresh-cw", 16.0, l.ink));
    tip("tip helper-swap", t!("Cambiar de modelo")).edge(Edge::Trailing).below().child(menu::trigger("helper-swap", true, entries, face)).into_any_element()
}

/// A word to it, while its client takes them.
fn field(room: &mut Room, name: &str, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    let field = room.parts.crew.fields()?.word.clone();
    let hint = tf!("Decirle algo a {name}", name = name);
    field.update(cx, |f, cx| f.set_placeholder(hint, window, cx));
    let ready = !field.read(cx).value().trim().is_empty();
    let send = tap("helper-send", move |p, _, _| div().size(px(28.0 * p.scale)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(if ready { l.ink } else { l.ink.opacity(0.12) }).child(glyph("arrow-up", 16.0, if ready { l.paper } else { l.soft }))).size(px(28.0))
        .when(ready, |d| d.on_click(cx.listener(|room, _, window, cx| tell(room, window, cx))));
    Some(div().w_full().max_w(px(720.0)).mx_auto().flex().items_end().gap(px(6.0)).p(px(6.0)).rounded(px(20.0)).bg(crate::feel::tint(l.paper, l.ink, 0.06)).border_1().border_color(l.ink.opacity(0.1))
        .child(div().flex_1().min_w_0().pl(px(7.0)).text_size(px(13.5)).child(plain_area(&field)))
        .child(send).into_any_element())
}

pub fn tell(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let id = helpers::inside(room).or_else(|| if let At::Helper(id) = &room.parts.crew.at { Some(id.clone()) } else { None });
    let (Some(id), Some(field)) = (id, room.parts.crew.fields().map(|f| f.word.clone())) else { return };
    let text = field.read(cx).value().to_string();
    if room.desk.tell_helper(&id, &text) { field.update(cx, |f, cx| f.set_value("", window, cx)); }
    cx.notify();
}
