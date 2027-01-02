//! A question beside the conversation: it is asked and answered in the panel, or over the small chat, while the task of the
//! conversation goes on. What it is and what it knows is of `bruh_core::desk::aside`; here is how it looks.
use crate::{feel::tap, look::*, room::{Room, Side}, speech::{Passage, tip::{Edge, tip}}};
use bruh_core::model::{Chat, Item};
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, TextareaState};

/// The widest its column gets.
const WIDE: f32 = 720.0;

#[derive(Default)]
pub struct State {
    field: Option<Entity<TextareaState>>, _written: Option<Subscription>,
    /// The one in sight, when it is not the newest of its conversation.
    chosen: Option<String>,
    /// The next words start another one.
    fresh: bool,
    /// Over the small chat, which has no panel.
    pub over: bool,
    scroll: ScrollHandle, stuck: (usize, usize),
}

/// What follows `/side` in what was written, if it asks for one. Alone it only opens it.
pub fn told(words: &str) -> Option<&str> {
    let rest = ["/side", "/margen"].into_iter().find_map(|mark| words.strip_prefix(mark))?;
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| rest.trim())
}

pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let field = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 8).submit_on_enter(true));
    let written = cx.subscribe_in(&field, window, |room, _, event: &InputEvent, window, cx| match event {
        InputEvent::PressEnter { shift: false, .. } => send(room, window, cx),
        InputEvent::Change => cx.notify(),
        _ => {}
    });
    let s = &mut room.parts.aside;
    (s.field, s._written) = (Some(field), Some(written));
}
/// The conversation in front, once something was said in it: before there is nothing to be beside of.
pub fn can(room: &Room) -> bool { room.of(|c| !c.items.is_empty()).unwrap_or(false) }
/// The one in sight.
fn now(room: &Room) -> Option<String> {
    let chat = room.chat.as_deref()?;
    let s = &room.parts.aside;
    if s.fresh { return None; }
    room.desk.read(|d| d.asides(chat).find(|c| s.chosen.as_deref() == Some(&c.id)).or_else(|| d.asides(chat).next()).map(|c| c.id.clone()))
}
pub fn seen(room: &Room) -> bool { if room.parts.stage.roomy() { room.side == Some(Side::Aside) } else { room.parts.aside.over } }
/// The one in sight, if the panel is.
pub fn shown(room: &Room) -> Option<String> { seen(room).then(|| now(room)).flatten() }
/// It has the keyboard, so what stops an answer stops the one of here.
pub fn focused(room: &Room, window: &Window, cx: &App) -> bool { seen(room) && room.parts.aside.field.as_ref().is_some_and(|f| f.focus_handle(cx).is_focused(window)) }

/// Opens the side-question panel primed for a brand-new question.
pub fn open_fresh(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    room.parts.aside.fresh = true;
    open(room, window, cx);
}
/// Brings it to sight, with the keyboard in it.
pub fn open(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if !can(room) { room.notice = Some(t!("Primero empieza la conversación.").into()); return cx.notify(); }
    if room.parts.stage.roomy() { room.side = Some(Side::Aside); } else { room.parts.aside.over = true; }
    if let Some(field) = room.parts.aside.field.clone() { field.update(cx, |f, cx| f.focus(window, cx)); }
    if let Some(id) = now(room) { room.desk.seen(&id); }
    room.parts.aside.stuck = Default::default();
    cx.notify();
}
/// The one a notice or a permission talks about: its conversation comes with it.
pub fn reveal(room: &mut Room, id: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let Some(of) = room.desk.read(|s| s.chat(id).and_then(|c| c.aside.as_ref()).map(|a| a.of.clone())) else { return false };
    room.show(Some(of), window, cx);
    (room.parts.aside.chosen, room.parts.aside.fresh) = (Some(id.into()), false);
    open(room, window, cx);
    true
}
/// Back to the small chat. `true` when there was something to leave.
pub fn leave(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if !std::mem::take(&mut room.parts.aside.over) { return false; }
    room.fields.text.update(cx, |f, cx| f.focus(window, cx));
    cx.notify();
    true
}
/// What was written after `/side` in the field of the chat, with its files. It starts another one: the question before was another matter.
pub fn ask(room: &mut Room, words: &str, window: &mut Window, cx: &mut Context<Room>) {
    if !can(room) { return open(room, window, cx); }
    if words.is_empty() && room.files.is_empty() { return open(room, window, cx); }
    let files = std::mem::take(&mut room.files);
    room.parts.aside.fresh = true;
    say(room, words, files, cx);
    open(room, window, cx);
}
fn send(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some(field) = room.parts.aside.field.clone() else { return };
    let words = field.read(cx).value().trim().to_owned();
    if words.is_empty() { return; }
    field.update(cx, |f, cx| f.set_value("", window, cx));
    say(room, &words, vec![], cx);
}
/// What had not been read when it was stopped goes back to its field.
pub fn recover(room: &mut Room, all: Vec<bruh_core::hand::Extra>, window: &mut Window, cx: &mut Context<Room>) {
    let Some(field) = room.parts.aside.field.clone() else { return };
    let words = crate::room::unsaid(all).1;
    let old = field.read(cx).value().trim().to_owned();
    field.update(cx, |f, cx| f.set_value([words, old].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n"), window, cx));
    cx.notify();
}
fn say(room: &mut Room, words: &str, files: Vec<String>, cx: &mut Context<Room>) {
    let Some(chat) = room.chat.clone() else { return };
    let id = match now(room) { Some(id) => Ok(id), None => room.desk.aside(&chat) };
    match id {
        Ok(id) => {
            let busy = room.desk.read(|s| s.live.contains_key(&id));
            room.body.chimes.play(if busy { Chime::Queue } else { Chime::Send });
            room.desk.send_with(&id, words, files);
            let s = &mut room.parts.aside;
            (s.chosen, s.fresh, s.stuck) = (Some(id), false, Default::default());
        }
        Err(why) => room.notice = Some(why),
    }
    cx.notify();
}
/// What changed in the desk: the one in sight is seen, and another conversation has its own.
pub fn changed(room: &mut Room, window: &mut Window, _: &mut Context<Room>) {
    let s = &room.parts.aside;
    let stray = s.chosen.as_ref().is_some_and(|id| room.desk.read(|d| d.chat(id).and_then(|c| c.aside.as_ref()).map(|a| &a.of) != room.chat.as_ref()));
    if stray { (room.parts.aside.chosen, room.parts.aside.fresh) = (None, false); }
    if !can(room) { room.parts.aside.over = false; if room.side == Some(Side::Aside) { room.side = None; } }
    if window.is_window_active() && let Some(id) = shown(room) { room.desk.seen(&id); }
}

/// The buttons that go with its name: another question, and taking this one out as a conversation.
pub fn tools(room: &mut Room, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let on = now(room);
    let still = on.as_ref().is_some_and(|id| room.desk.read(|s| !s.live.contains_key(id)));
    let mut all = vec![];
    if let Some(id) = on {
        if still {
            all.push(crate::room::panel::header_icon(
                "aside-out",
                "arrow-up-right",
                t!("Abrir como conversación"),
                false,
                cx.listener(move |room, _, window, cx| {
                    match room.desk.promote(&id) {
                        Ok(()) => { room.parts.aside.over = false; if room.side == Some(Side::Aside) { room.side = None; } room.body.chimes.play(Chime::Page); room.show(Some(id.clone()), window, cx); }
                        Err(why) => { room.notice = Some(why); cx.notify(); }
                    }
                }),
                cx,
            ));
        }
        all.push(crate::room::panel::header_icon(
            "aside-new",
            "circle-plus",
            t!("Otra pregunta"),
            false,
            cx.listener(|room, _, window, cx| {
                room.parts.aside.fresh = true;
                open(room, window, cx);
            }),
            cx,
        ));
    }
    all
}
pub fn title() -> Div { div().flex_none().whitespace_nowrap().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(t!("Al margen")) }

/// The panel of the right.
pub fn panel(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement { view(room, window, cx) }
/// The same over the small chat, with the way back.
pub fn page(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let back = tip("tip aside-back", t!("Volver al chat")).edge(Edge::Leading).below().child(crate::sides::back("aside-back", t!("Volver al chat"), cx).on_click(cx.listener(|room, _, window, cx| { leave(room, window, cx); })));
    let head = div().h(px(34.0)).flex_none().w_full().flex().items_center().gap(px(8.0)).px(px(14.0)).when(!crate::sides::trail::alone(room), |d| d.child(back)).child(title().text_size(px(13.0))).child(div().flex_1()).child(div().flex().children(tools(room, cx)));
    let body = view(room, window, cx);
    div().size_full().relative().flex().flex_col().gap(px(8.0)).pt(px(14.0)).child(crate::scenery::beam(crate::scenery::Spot::Aside, cx)).child(head).child(div().flex_1().min_h_0().child(body)).into_any_element()
}

fn view(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let on = now(room);
    let chat = on.as_ref().and_then(|id| room.desk.read(|s| s.chat(id).cloned()));
    let tabs = tabs(room, on.as_deref(), cx);
    let body = match chat.filter(|c| !c.own().is_empty()) {
        Some(c) => said(room, &c, window, cx),
        None => div().size_full().flex().flex_col().items_center().justify_center().gap(px(10.0)).px(px(28.0))
            .child(glyph("messages-square", 22.0, l.soft))
            .child(div().max_w(px(260.0)).text_center().text_size(px(12.5)).line_height(px(18.0)).text_color(l.soft).child(t!("Pregunta algo sin parar la tarea ni dejar nada en ella."))).into_any_element(),
    };
    let field = field(room, on.as_deref(), window, cx);
    div().size_full().flex().flex_col().gap(px(8.0)).children(tabs)
        .child(div().flex_1().min_h_0().relative().child(body).child(div().absolute().inset_0().child(crate::scenery::wave(crate::scenery::Spot::Aside))))
        .child(div().flex_none().px(px(14.0)).pb(px(14.0)).children(field)).into_any_element()
}
/// The other questions of the same conversation.
fn tabs(room: &Room, on: Option<&str>, cx: &mut Context<Room>) -> Option<Stateful<Div>> {
    let l = Look::of(cx);
    let chat = room.chat.as_deref()?;
    let all: Vec<(String, String, Option<crate::speech::matrix::Shape>)> = room.desk.read(|s| s.asides(chat).filter(|c| !c.own().is_empty()).map(|c| {
        let shape = s.live.contains_key(&c.id).then(|| crate::speech::matrix::Shape::from_chat(s, &c.id));
        (c.id.clone(), c.title.clone(), shape)
    }).collect());
    (all.len() > usize::from(on.is_some())).then(|| div().id("aside-tabs").h(px(28.0)).flex_none().flex().gap(px(5.0)).px(px(14.0)).overflow_x_scroll().children(all.into_iter().map(|(id, name, shape)| {
        let current = on == Some(&id);
        let state = shape.map(|shape| crate::sides::state_mark_shape(&format!("aside {id}"), &bruh_core::desk::Status::Working, shape, cx));
        tap(SharedString::from(format!("aside-tab-{id}")), move |p, _, _| div().h(px(26.0)).max_w(px(170.0)).px(px(10.0)).flex().items_center().gap(px(6.0)).rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(if current { 0.1 } else { 0.06 * p.light }))
            .text_size(px(12.0)).line_height(px(15.0)).text_color(if current { l.ink } else { l.soft }).font_weight(FontWeight::MEDIUM).child(div().min_w_0().truncate().child(name.clone()))).h(px(26.0)).flex_none()
            .children(state)
            .on_click(cx.listener(move |room, _, _, cx| { let s = &mut room.parts.aside; (s.chosen, s.fresh, s.stuck) = (Some(id.clone()), false, Default::default()); cx.notify(); }))
    })))
}
fn said(room: &mut Room, c: &Chat, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let own = c.own();
    let last = own.len() - 1;
    let mut all: Vec<AnyElement> = vec![];
    for (n, i) in own.iter().enumerate() { all.push(if i.mine { mine(room, i, cx) } else { answer(room, &c.id, i, n == last, window, cx) }); }
    all.extend(room.working(&c.id, window, cx));
    // It is followed at its end while it grows.
    let grown = room.desk.read(|s| s.live.get(&c.id).map_or(0, |l| l.draft.len() + l.steps.len() + 1) + s.approvals.iter().filter(|a| a.chat == c.id).count());
    let s = &mut room.parts.aside;
    if s.stuck != (own.len(), grown) { s.stuck = (own.len(), grown); s.scroll.scroll_to_bottom(); }
    let scroll = s.scroll.clone();
    div().id(SharedString::from(format!("aside-{}", c.id))).size_full().overflow_y_scroll().track_scroll(&scroll).flex().flex_col().items_center()
        .child(div().w_full().max_w(px(WIDE)).flex_none().flex().flex_col().gap(px(12.0)).px(px(14.0)).pt(px(6.0)).pb(px(12.0)).children(all)).into_any_element()
}
fn mine(room: &mut Room, i: &Item, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let words = room.said(&format!("u{}", i.id), &i.text, cx);
    let group = SharedString::from(format!("aside sent {}", i.id));
    div().group(group.clone()).relative().w_full().pl(px(28.0)).flex().flex_col().items_end().gap(px(4.0))
        .when(!i.files.is_empty(), |d| d.child(div().max_w_full().flex().flex_wrap().justify_end().gap(px(6.0)).children((0..i.files.len()).map(|n| crate::room::attached(&format!("aside·{}", i.id), &i.files, n, cx)))))
        .child(div().min_w_0().max_w_full().px(px(13.0)).py(px(9.0)).rounded(px(18.0)).bg(l.ink.opacity(0.07)).text_size(px(13.5)).line_height(px(19.0)).child(words))
        .child(crate::speech::hour::mark(i.created, &l).absolute().top_full().right(px(4.0)).text_size(px(10.0)).line_height(px(10.0)).opacity(0.0).group_hover(group, |s| s.opacity(1.0))).into_any_element()
}
fn answer(room: &mut Room, chat: &str, i: &Item, last: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    if i.cut { return room.cut_line(chat, i, last, cx); }
    if i.compacted { return crate::speech::compacted::line(&i.id, &i.text, i.created, window, cx).into_any_element(); }
    let l = Look::of(cx);
    let (client, name) = crate::room::who(i.client, &i.model);
    let (mut parts, rest): (Vec<Passage>, String) = crate::speech::split_item(i);
    let handed = crate::cards::given(i);
    crate::speech::told_once(&mut parts, &handed);
    let webs = crate::speech::webs::behind(&i.steps, &i.text, cx);
    let passages = room.passages(&i.id, parts, &name, None, Some(i.seconds).filter(|s| *s > 0.0), &webs, window, cx);
    room.author(&format!("m{}", i.id), &name, cx);
    let words = (!rest.is_empty() || !handed.is_empty()).then(|| crate::cards::sourced(&rest, &i.id, i.failed, &handed, (&webs, true), window, cx));
    let changes = i.changes.as_ref().and_then(crate::room::code_changes).map(|c| room.changes_card(chat, &i.id, c, cx));
    let mark = format!("c{}", i.id);
    let copied = room.parts.speech.copied.contains_key(&mark);
    let (group, copy, cite, author, held) = (SharedString::from(format!("aside row {}", i.id)), i.text.clone(), i.text.clone(), name.clone(), mark.clone());
    let actions = div().flex().gap(px(2.0)).ml(px(-6.0)).when(!last && !copied, |d| d.opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0)))
        .child(tip(format!("tip {mark}"), if copied { t!("Copiado") } else { t!("Copiar") }).edge(Edge::Leading).child(crate::sides::action(SharedString::from(mark), if copied { "check" } else { "copy" }, SharedString::from(t!("Copiar")), copied, cx)
            .on_click(cx.listener(move |room, _, _, cx| room.copy(&held, &copy, cx)))))
        .child(tip(format!("tip cite {}", i.id), t!("Llevar al chat")).child(crate::sides::action(SharedString::from(format!("aside-cite {}", i.id)), "reply", SharedString::from(t!("Llevar al chat")), false, cx)
            .on_click(cx.listener(move |room, _, window, cx| { room.parts.aside.over = false; room.cite(cite.clone(), author.clone(), window, cx) }))))
        .child(crate::speech::hour::mark(i.created, &l).self_center().pl(px(6.0)));
    div().id(group.clone()).group(group).w_full().flex().flex_col().gap(px(7.0)).px(px(4.0)).child(crate::room::byline(client, name))
        .children(passages)
        .children(words.map(|w| div().w_full().when(i.failed, |d| d.text_color(l.bad)).child(w))).children(changes).child(actions).into_any_element()
}
/// What sending does while something is at work: a quick read-only question answers without interrupting,
/// an instruction goes into the task, or behind it when it cannot.
pub fn sending(room: &Room, chat: Option<&str>, words: &str, source: Option<bruh_core::connectors::Connector>) -> &'static str {
    let trimmed = words.trim();
    let is_main = chat.is_some() && chat == room.chat.as_deref();
    let has_attachments = is_main && (!room.files.is_empty() || !room.parts.typing.coming.is_empty() || room.parts.social.has_pending() || room.parts.speech.quote.is_some());
    let one = bruh_core::hand::Extra { text: trimmed.into(), source, ..Default::default() };
    if !has_attachments && chat.is_some_and(|id| room.desk.may_inspect(id, &one)) {
        return t!("Preguntar sin interrumpir");
    }
    if chat.is_some_and(|id| room.desk.may_go(id, &one)) { t!("Añadir a la tarea") } else { t!("Poner en cola") }
}
/// Where the question is written. With one being answered and nothing written, its button stops it.
fn field(room: &mut Room, on: Option<&str>, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    let field = room.parts.aside.field.clone()?;
    let hint = if on.is_some() { t!("Sigue preguntando…") } else { t!("Pregunta al margen…") };
    field.update(cx, |f, cx| f.set_placeholder(hint, window, cx));
    let ready = !field.read(cx).value().trim().is_empty();
    let live = on.filter(|id| room.desk.read(|s| s.live.contains_key(*id))).map(str::to_owned);
    let stop = live.is_some() && !ready;
    let (says, keys) = if stop { (t!("Detener"), crate::hotkeys::label(crate::hotkeys::Act::Stop)) } else if live.is_some() { (sending(room, live.as_deref(), &field.read(cx).value(), None), String::new()) } else { (t!("Enviar"), String::new()) };
    let button = tap("aside-send", move |p, _, _| div().size(px(28.0 * p.scale)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(if ready || stop { l.ink } else { l.ink.opacity(0.12) })
        .child(glyph(if stop { "stop" } else { "arrow-up" }, 16.0 * p.scale, if ready || stop { l.paper } else { l.soft }))).size(px(28.0)).flex_none().aria_label(says)
        .on_click(cx.listener(move |room, _, window, cx| if stop { if let Some(id) = &live { room.desk.stop(id); } cx.notify() } else { send(room, window, cx) }));
    Some(div().w_full().max_w(px(WIDE)).mx_auto().flex().items_end().gap(px(6.0)).p(px(6.0)).rounded(px(20.0)).bg(crate::scenery::field(0.06, cx)).border_1().border_color(l.ink.opacity(0.1))
        .child(div().flex_1().min_w_0().pl(px(7.0)).pb(px(4.5)).text_size(px(13.5)).child(plain_area(&field).aria_label(t!("Pregunta al margen…"))))
        .child(tip("tip aside-send", says).keys(keys).edge(Edge::Trailing).child(button)).into_any_element())
}
/// The row of the home of the panel says how many there are.
pub fn many(room: &Room) -> usize { room.chat.as_deref().map_or(0, |c| room.desk.read(|s| s.asides(c).filter(|a| !a.own().is_empty()).count())) }
#[cfg(feature = "puppet")]
pub fn close(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) { if !leave(room, window, cx) && room.side == Some(Side::Aside) { room.side = None; crate::stage::open(room, crate::stage::Page::Chat, window, cx); } }

#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "aside" { return false; }
    let (what, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    match what {
        "ask" => ask(room, rest, window, cx),
        // One that was answered, with no model: `aside said question|answer`.
        "said" => if let (Some(chat), Some((asked, said))) = (room.chat.clone(), rest.split_once('|')) {
            if let Ok(id) = room.desk.aside(&chat) {
                room.desk.edit(&id, |c| { c.title = asked.into(); c.items.push(Item::mine(asked)); c.items.push(Item { client: Some(c.engine.client), model: c.engine.model.clone(), ..Item::note(&said.replace("\\n", "\n"), false) }); });
                room.parts.aside.chosen = Some(id);
                open(room, window, cx);
            }
        },
        "new" => { room.parts.aside.fresh = true; open(room, window, cx); }
        "close" => close(room, window, cx),
        _ => open(room, window, cx),
    }
    true
}

#[cfg(test)]
mod tests {
    use super::told;
    #[test]
    fn only_the_whole_word_asks_for_one() {
        assert_eq!((told("/side ¿cuánto falta?"), told("/side"), told("/margen\nhola")), (Some("¿cuánto falta?"), Some(""), Some("hola")));
        assert_eq!((told("/sidecar x"), told("mira /side x"), told("")), (None, None, None));
    }
}
