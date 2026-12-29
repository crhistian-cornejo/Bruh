//! All that one of the helpers does, as it does it (`HelperView`): what it was asked, its steps, its words and its answer.
//! Beside the big chat it is a panel; in the small one, a page of the agents.
use super::{At, bits, chat, go, helpers};
use crate::{feel::tap, look::*, room::Room, sides::{back as back_tool, bare, geometry::CORNER}, speech::{List, brand, split, Passage, tip::{Edge, tip}}, stage, typing::{catalog, menu::{self, Entry}}};
use bruh_core::{crew::helpers::{State as Work, effort_name}, model::{Engine, Step}};
use gpui::{prelude::*, *};
use gpui_component::{Sizable, input::Textarea};

/// The panel of the right: the others of the same task over it, to go from one to another.
pub fn panel(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let chosen = room.parts.crew.helper.clone().map(|id| (helpers::crew_with(room, &id), id)).filter(|(all, id)| all.iter().any(|h| &h.id == id));
    // Only show helpers belonging to the active conversation: live first, then its latest answer's helpers.
    let (all, on) = match chosen {
        Some((all, id)) => (all, Some(id)),
        None => {
            let all = helpers::latest_of_chat(room);
            let first = all.first().map(|h| h.id.clone());
            (all, first)
        }
    };
    let l = Look::of(cx);
    let Some(on) = on else {
        return div().size_full().flex().flex_col().items_center().px(px(22.0)).text_center()
            .child(div().flex_grow(1.0))
            .child(crate::scenery::Illustration::Agents.draw(78.0, l.ink))
            .child(div().mt(px(14.0)).max_w(px(240.0)).text_size(text::BODY).line_height(px(18.0)).text_color(l.soft)
                .child(t!("Aquí verás lo que hace cada subagente mientras trabaja.")))
            .child(div().flex_grow(2.5)).into_any_element();
    };
    let tabs = (all.len() > 1).then(|| div().id("helper-tabs").h(px(30.0)).flex_none().flex().gap(px(5.0)).px(px(14.0)).overflow_x_scroll().children(all.iter().map(|h| {
        let current = h.id == on;
        let id = h.id.clone();
        let state = helpers::mark_shape(&h.id, &h.state, h.asking, crate::speech::matrix::Shape::from_doing(&h.doing), cx);
        let (name, client) = (h.name.clone(), h.engine.client);
        let pill = tap(SharedString::from(format!("helper-tab-{}", h.id)), move |p, _, _| div().h(px(27.0)).flex_none().pl(px(8.0)).pr(px(7.0)).flex().items_center().gap(px(6.0)).rounded_full()
            .bg(l.ink.opacity(if current { 0.1 } else { 0.06 * p.light })).text_size(px(12.0 * p.scale)).line_height(px(15.0)).font_weight(if current { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
            .child(brand::logo(Some(client), 13.0)).child(name).child(state)).h(px(27.0)).flex_none()
            .on_click(cx.listener(move |room, _, _, cx| { room.parts.crew.helper = Some(id.clone()); cx.notify(); }));
        tip(SharedString::from(format!("tip tab {}", h.id)), helpers::profile(&h.engine)).child(pill)
    })));
    let body = view(room, &on, false, window, cx);
    div().size_full().flex().flex_col().gap(px(8.0)).children(tabs).child(div().flex_1().min_h_0().child(body)).into_any_element()
}

/// The same in the small chat, with the way back.
pub fn page(room: &mut Room, id: &str, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    div().size_full().flex().flex_col().p(px(14.0)).when(room.parts.stage.roomy(), |d| d.pt(px(crate::sides::geometry::TOP))).child(view(room, id, true, window, cx)).into_any_element()
}

struct Now {
    name: String, task: String, engine: Engine, state: Work, notes: Vec<String>, steps: Vec<Step>, draft: String, answer: String,
    doing: String, hears: bool, agent: bool,
}
fn read(room: &Room, id: &str) -> Option<Now> {
    room.desk.read(|s| s.crew.helpers.find(id).map(|(_, h)| Now {
        name: h.name.clone(), task: h.task.clone(), engine: h.engine.clone(), state: h.state, notes: h.notes.clone(), steps: h.steps.clone(), draft: h.draft.clone(), answer: h.answer.clone(),
        doing: h.doing(), hears: h.hears(), agent: s.crew.named(&h.name).is_some(),
    }).or_else(|| s.chats.iter().flat_map(|c| &c.items).flat_map(|i| &i.helpers).find(|h| h.id == id).map(|h| Now {
        name: h.name.clone(), task: h.task.clone(), engine: h.engine.clone(), state: h.state, notes: vec![], steps: h.steps.clone(), draft: String::new(), answer: h.answer.clone(),
        doing: helpers::ended(h.state, h.seconds), hears: false, agent: s.crew.named(&h.name).is_some(),
    })))
}

fn view(room: &mut Room, id: &str, back: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let Some(now) = read(room, id) else {
        let lost = div().size_full().flex().flex_col().gap(px(10.0)).child(div().text_size(px(12.0)).text_color(l.soft).child(t!("Este subagente terminó con su tarea.")));
        return if back { lost.child(bits::button("helper-gone", t!("Volver al chat"), l.ink, cx).on_click(cx.listener(|room, _, window, cx| leave(room, window, cx)))).into_any_element() } else { lost.p(px(16.0)).into_any_element() };
    };
    let working = now.state == Work::Working;
    let (parts, rest) = split(&now.steps, if working { &now.draft } else { &now.answer }, working);
    let key = format!("helper-{id}");

    let mut all: Vec<AnyElement> = vec![];
    // The task, folded when it is long.
    let tall = now.task.lines().map(|l| 1 + l.chars().count() / 52).sum::<usize>() as f32 * 18.0;
    let task = div().text_size(px(13.0)).line_height(px(18.0)).child(room.said(&format!("{key}-task"), &now.task, window, cx)).into_any_element();
    let task = room.folded(&format!("{key}-task"), 96.0, tall, task, cx);
    all.push(div().w_full().pl(px(28.0)).child(div().w_full().px(px(13.0)).py(px(10.0)).rounded(px(18.0)).bg(l.ink.opacity(0.07)).child(task)).into_any_element());
    for (n, note) in now.notes.iter().enumerate() {
        let words = room.said(&format!("{key}-note{n}"), note, window, cx);
        all.push(div().w_full().pl(px(44.0)).flex().justify_end().child(div().min_w_0().px(px(13.0)).py(px(9.0)).rounded(px(18.0)).bg(l.ink.opacity(0.07)).text_size(px(13.0)).line_height(px(17.0)).child(words)).into_any_element());
    }
    let count = parts.len();
    let slides = crate::speech::slides(now.steps.iter());
    // The steps at work already say what it does.
    let mut lively = false;
    for (i, part) in parts.into_iter().enumerate() {
        let at = format!("{key}:{}", part.id());
        lively |= working && rest.is_empty() && i + 1 == count && matches!(part, Passage::Work(_));
        all.push(match part {
            Passage::Work(steps) => {
                let working = working && rest.is_empty() && i + 1 == count;
                let shape = crate::speech::matrix::Shape::from_activity(&now.steps, &now.draft, &now.doing, false, false);
                room.step_list(List { key: format!("{key}-wait"), owner: &key, steps: &steps, working, faced: false, doing: now.doing.clone(), shape: Some(shape), listed: true, quiet: false, open: true, since: None, slides: &slides }, window, cx)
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
        all.push(room.step_list(List { key: format!("{key}-wait"), owner: &key, steps: &[], working: true, faced: false, doing: now.doing.clone(), shape: Some(shape), listed: false, quiet: false, open: false, since: None, slides: &slides }, window, cx));
    } } else {
        all.push(div().flex().items_center().gap(px(6.0)).text_size(px(11.5)).line_height(px(14.0)).text_color(l.soft).child(helpers::mark(&now.state, false, cx)).child(now.doing.clone()).into_any_element());
    }

    // At work it is followed at its end; done, it opens at its beginning.
    let stuck = (now.steps.len() + now.notes.len() + 1, now.draft.len());
    let end = room.parts.crew.ends.entry(key.clone()).or_default();
    let scroll = if working { end.follow(stuck, false) } else { end.scroll.clone() };
    let list = div().id(SharedString::from(key.clone())).size_full().overflow_y_scroll().track_scroll(&scroll).flex().flex_col().items_center()
        .child(div().w_full().max_w(px(720.0)).flex_none().flex().flex_col().gap(px(12.0)).px(px(16.0)).pt(px(chat::HEAD)).pb(px(12.0)).children(all));

    let leading = back.then(|| tip("tip helper-back", t!("Volver al chat")).edge(Edge::Leading).below().child(back_tool("helper-back", t!("Volver al chat"), cx).on_click(cx.listener(|room, _, window, cx| leave(room, window, cx)))).into_any_element());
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
    let picture = brand::maker(Some(now.engine.client), &now.engine.model, 25.0).into_any_element();
    // In the big window its page leaves its corners to the buttons of the window, past its own padding of 14.
    let margins = if back { let (left, right) = super::margins(room, room.parts.stage.roomy()); ((left - 14.0).max(0.0), (right - 14.0).max(0.0)) } else { (14.0, CORNER) };
    let head = chat::head(picture, now.name.clone(), helpers::profile(&now.engine), working.then(|| l.ink.opacity(0.7)), leading, trailing, margins, cx);
    let field = (working && now.hears).then(|| field(room, &now.name, window, cx)).flatten();
    div().size_full().flex().flex_col().gap(px(8.0))
        .child(div().flex_1().min_h_0().relative().child(chat::under(list)).child(div().absolute().top_0().left_0().right_0().child(head)))
        .children(field.map(|f| div().flex_none().when(!back, |d| d.px(px(14.0)).pb(px(12.0))).child(f)))
        .into_any_element()
}

fn leave(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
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
                Entry { art: super::mark(client), ..Entry::row(catalog::short(&model.id, client, &lists), to(next)) }.on(on).enabled(!on)
            }).collect();
            if !models.is_empty() { all.push(Entry { art: super::mark(client), ..Entry::more(catalog::title(client), models) }); }
        }
        if levels.len() > 1 {
            all.push(Entry::header(t!("Esfuerzo")));
            let rows = levels.iter().map(|level| Entry::row(effort_name(level), to(Engine { effort: level.to_string(), ..engine.clone() })).on(*level == engine.effort)).collect();
            all.push(Entry::more(effort_name(&engine.effort), rows).sf("gauge.with.dots.needle.50percent", "gauge"));
        }
        all
    };
    let face = div().size(px(30.0)).flex().items_center().justify_center().rounded_full().hover(|s| s.bg(l.ink.opacity(0.08))).child(glyph("refresh-cw", 16.0, l.ink));
    tip("tip helper-swap", t!("Cambiar de modelo")).edge(Edge::Trailing).below().child(menu::trigger("helper-swap", true, entries, face)).into_any_element()
}

/// A word to it, while its client takes them.
fn field(room: &mut Room, name: &str, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    let field = room.parts.crew.fields()?.word.clone();
    let hint = tf!("Decirle algo a {name}", name = name);
    field.update(cx, |f, cx| f.set_placeholder(hint, window, cx));
    let ready = !field.read(cx).value().trim().is_empty();
    let send = tap("helper-send", move |p, _, _| div().size(px(28.0 * p.scale)).flex().items_center().justify_center().rounded_full().bg(if ready { l.ink } else { l.ink.opacity(0.12) }).child(glyph("arrow-up", 16.0, if ready { l.paper } else { l.soft }))).size(px(28.0))
        .when(ready, |d| d.on_click(cx.listener(|room, _, window, cx| tell(room, window, cx))));
    Some(div().w_full().max_w(px(720.0)).mx_auto().flex().items_end().gap(px(6.0)).p(px(6.0)).rounded(px(20.0)).bg(crate::feel::tint(l.paper, l.ink, 0.06)).border_1().border_color(l.ink.opacity(0.1))
        .child(div().flex_1().min_w_0().pl(px(7.0)).text_size(px(13.5)).child(Textarea::new(&field).appearance(false).bordered(false).xsmall()))
        .child(send).into_any_element())
}

pub fn tell(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let id = if let At::Helper(id) = &room.parts.crew.at { Some(id.clone()) } else { None };
    let id = id.filter(|_| !room.parts.stage.roomy()).or_else(|| room.parts.crew.helper.clone());
    let (Some(id), Some(field)) = (id, room.parts.crew.fields().map(|f| f.word.clone())) else { return };
    let text = field.read(cx).value().to_string();
    if room.desk.tell_helper(&id, &text) { field.update(cx, |f, cx| f.set_value("", window, cx)); }
    cx.notify();
}
