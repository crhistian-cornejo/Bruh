//! What is being read: one thing, or several at once, each message as the chat shows one and, under them, the answer written in
//! Bruh's composer. Nothing is sent from here without its button, with the words in sight.
use super::{bubble::Style, chat, compose, motion::Motion, rows, *};
use crate::speech::tip::tip;
use bruh_core::inbox::{Line, age, lines, talk};
use gpui_component::{Sizable, input::Textarea};

/// The widest a column of messages gets.
const WIDE: f32 = 640.0;

/// Opens them to be read, letting go of what was chosen.
pub fn open(room: &mut Room, kind: Option<Kind>, ids: Vec<String>, window: &mut Window, cx: &mut Context<Room>) {
    let s = &mut room.parts.inbox;
    if let Some(ask) = s.ask.take() { ask.hand.stop(); }
    s.checked.clear();
    super::opened(room, &ids, cx);
    show(room, kind, ids, window, cx);
    letter::want(room, true, cx);
    if let Some(focus) = room.parts.inbox.focus.clone() { focus.focus(window, cx); }
}
/// Puts them beside the list. What was half written to any of them stays.
pub fn show(room: &mut Room, kind: Option<Kind>, ids: Vec<String>, window: &mut Window, cx: &mut Context<Room>) {
    let all = super::all(room);
    let (still, at) = (cx.reduce_motion(), room.parts.inbox.clock.now());
    let mut old = room.parts.inbox.detail.take().map(|d| (d.drafts, d.errors, d.writing)).unwrap_or_default();
    let mut drafts = HashMap::new();
    for item in ids.iter().filter_map(|id| all.iter().find(|i| &i.id == id)).filter(|i| i.answers()) {
        let kept = old.0.remove(&item.id).unwrap_or_else(|| {
            // Whom it goes to is at the head of the chat, and may be only a number.
            let words = if Style::of(item.source) == Style::Plain { tf!("Responder a {who}…", who = item.who) } else { t!("Mensaje").to_owned() };
            // In a chat the Return key sends and with Shift it breaks the line, as in any other.
            let chat = item.source.local();
            let field = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 8).submit_on_enter(chat).placeholder(words));
            let id = item.id.clone();
            // What the user types is theirs: it stops what Bruh was writing there.
            let typed = cx.subscribe_in(&field, window, move |room, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => { super::hush(room, &id, cx); cx.notify() }
                InputEvent::PressEnter { shift: false, .. } if chat => super::send(room, &id, window, cx),
                _ => {}
            });
            (field, typed)
        });
        drafts.insert(item.id.clone(), kept);
    }
    // Those written and not shown now are kept for when they are.
    drafts.extend(old.0);
    let s = &mut room.parts.inbox;
    s.view.cards.set_offset(point(px(0.0), px(0.0)));
    s.detail = Some(Detail { kind, ids, turn: Motion::new(at, 0.0, 1.0, if still { 0.0 } else { 220.0 }), drafts, errors: old.1, writing: old.2, sure: false, auto: false });
    cx.notify();
}
pub fn close(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let still = cx.reduce_motion();
    let s = &mut room.parts.inbox;
    s.detail = None;
    if let Some(ask) = s.ask.take() { ask.hand.stop(); }
    letter::want(room, false, cx);
    let s = &mut room.parts.inbox;
    // Back over the list, its lines come in again.
    if !s.view.wide() && !still { s.view.entered = Some(Motion::new(s.clock.now(), 0.0, 1.0, 520.0)); }
    if let Some(focus) = s.focus.clone() { focus.focus(window, cx); }
    cx.notify();
}
/// The words of a draft, put in its field to be read and corrected.
pub fn draft(room: &mut Room, id: &str, text: &str, window: &mut Window, cx: &mut Context<Room>) {
    let Some(field) = room.parts.inbox.detail.as_ref().and_then(|d| d.drafts.get(id)).map(|d| d.0.clone()) else { return };
    // The caret goes after the words, where the user goes on.
    field.update(cx, |f, cx| { f.set_value(text.to_owned(), window, cx); f.set_selected_range(text.len()..text.len(), cx); });
}

/// Those of it that are still in the tab in front.
fn showing<'a>(s: &State, items: &'a [Item], time: f64) -> Vec<&'a Item> {
    s.detail.as_ref().map_or_else(Vec::new, |d| d.ids.iter().filter_map(|id| items.iter().find(|i| &i.id == id)).filter(|i| s.sent.contains(&i.id) || s.marks.tab(i, time) == s.tab).collect())
}
pub fn prune(room: &mut Room, items: &[Item]) {
    let s = &mut room.parts.inbox;
    // Something newer came where it had answered: it can be answered again, and the messages say what was said.
    for item in items {
        if s.sent_at.get(&item.id).is_some_and(|at| item.date > *at) { s.sent_at.remove(&item.id); s.sent.remove(&item.id); }
    }
    if s.detail.is_some() && showing(s, items, now()).is_empty() {
        s.detail = None;
        if let Some(ask) = s.ask.take() { ask.hand.stop(); }
        s.view.fresh = true;
    }
}

/// The lines of the list, in the order they are seen: what each would open.
fn order(room: &Room) -> Vec<(Option<Kind>, Vec<String>)> {
    let all = super::all(room);
    let (s, time) = (&room.parts.inbox, now());
    let shown: Vec<Item> = all.into_iter().filter(|i| s.marks.tab(i, time) == s.tab && s.only.is_none_or(|o| i.source == o) && super::listed(s, i, time)).collect();
    lines(&shown, &s.open, s.only, super::page::urgent(s.tab, time)).into_iter().flat_map(|line| match line {
        Line::One(i) => vec![(None, vec![shown[i].id.clone()])],
        // An open kind is walked one by one; folded, it is read together.
        // A section folded by hand is stepped over: it is too much to read at once.
        Line::Group(k, members) => if k.opened(&s.open) { members.into_iter().map(|i| (None, vec![shown[i].id.clone()])).collect() } else if k.section() { vec![] } else { vec![(Some(k), members.into_iter().map(|i| shown[i].id.clone()).collect())] },
    }).collect()
}
/// The first of the list, opened by itself where there is room beside it.
pub fn first(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some((kind, ids)) = order(room).into_iter().next() else { return };
    show(room, kind, ids, window, cx);
    if let Some(d) = room.parts.inbox.detail.as_mut() { d.auto = true; }
    letter::want(room, false, cx);
}
/// The one before or after it in the list.
pub fn step(room: &mut Room, by: isize, window: &mut Window, cx: &mut Context<Room>) {
    let order = order(room);
    let Some(d) = room.parts.inbox.detail.as_ref() else { return first(room, window, cx) };
    let Some(at) = order.iter().position(|(k, ids)| if d.kind.is_some() { *k == d.kind } else { ids.first() == d.ids.first() }) else { return };
    let Some((kind, ids)) = at.checked_add_signed(by).and_then(|n| order.get(n)).cloned() else { return };
    open(room, kind, ids, window, cx);
}

/// What is read, `width` wide: a card beside the list, or the whole page over it.
pub fn render(room: &mut Room, items: &[Item], width: f32, beside: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let time = now();
    let cards: Vec<Item> = showing(&room.parts.inbox, items, time).into_iter().cloned().collect();
    let frame = |d: Div| if beside { d.rounded(px(18.0)).border_1().border_color(l.ink.opacity(0.09)).bg(if l.paper.l < 0.5 { l.ink.opacity(0.018) } else { l.ink.opacity(0.012) }) } else { d };
    let s = &room.parts.inbox;
    let Some(d) = s.detail.as_ref().filter(|_| !cards.is_empty()) else { return idle(room, width, frame, &l, window, cx) };
    let turn = d.turn.value(&s.clock);
    let kind = d.kind;
    let tab = s.tab;
    let single = cards.len() == 1 && kind.is_none();
    let ids: Vec<String> = cards.iter().filter(|i| !s.sent.contains(&i.id)).map(|i| i.id.clone()).collect();
    let asking = s.ask.as_ref().is_some_and(|a| a.ids == ids);
    let chosen = !room.parts.inbox.checked.is_empty();
    let more = super::sweep::more(room, &cards.iter().filter(|i| ids.contains(&i.id)).collect::<Vec<_>>());
    let head = head(&cards, kind, chosen, &ids, tab, more, width, &l, cx);
    let inner = (width - 32.0).min(WIDE);
    let mail = if single && cards[0].source == Source::Mail { letter::body(room, &cards[0], time, WIDE + 32.0, &l, window, cx) } else { None };
    let blocks: Vec<AnyElement> = if mail.is_some() { vec![] } else { cards.iter().map(|item| block(room, item, single, inner, time, &l, window, cx)).collect() };
    // What was answered and what went wrong go under the mail, which has all the room there is.
    let after = mail.is_some().then(|| after(room, &cards[0], &l, cx));
    let foot = if asking { compose::asking(room, &l, window, cx) } else { foot(room, &cards, single, &l, window, cx) };
    let talking = single && !cards[0].talk.is_empty();
    // A whole mail and a conversation have no block of their own: what they are is said over them.
    let context = (mail.is_some() || talking).then(|| context(&cards[0], tab, time, &l, cx)).flatten();
    if !talking { room.parts.inbox.chat = None; }
    let ground = talking.then(|| super::bubble::ground(super::bubble::Style::of(cards[0].source), &l)).flatten();
    let body: AnyElement = if talking {
        let tail = tail(room, &cards[0], time, cx);
        chat::whole(room, &cards[0], tail, inner, cx)
    } else if let Some(mail) = mail {
        div().flex_1().min_h_0().w_full().flex().flex_col().child(mail).children(after).into_any_element()
    } else {
    let scroll = room.parts.inbox.view.cards.clone();
    let handle = scroll.clone();
    let body = crate::frost::fade_edges(div().id("bandeja-cards").flex_1().min_h_0().w_full().overflow_y_scroll().track_scroll(&scroll).flex().flex_col().items_center()
        .child(div().w_full().max_w(px(WIDE + 32.0)).flex_none().flex().flex_col().gap(px(14.0)).px(px(16.0)).py(px(12.0)).children(blocks)),
        move |_| { let at = f32::from(-handle.offset().y); (px(if at > 2.0 { 16.0 } else { 0.0 }), px(if f32::from(handle.max_offset().y) - at > 2.0 { 22.0 } else { 0.0 })) })
        .flex_1().min_h_0().flex().flex_col();
        body.into_any_element()
    };
    frame(div().flex_1().min_h_0().w_full().flex().flex_col().overflow_hidden())
        .child(div().flex_1().min_h_0().flex().flex_col().relative().top(px((1.0 - turn) * 10.0)).opacity(turn)
            .child(head)
            .children(context.map(|c| div().flex_none().w_full().flex().justify_center().border_b_1().border_color(l.ink.opacity(0.07)).child(div().w_full().max_w(px(WIDE + 32.0)).px(px(16.0)).py(px(6.0)).child(c))))
            // The chat and its field on the ground of its app, down to the corners of the card.
            .child(div().flex_1().min_h_0().w_full().flex().flex_col().when_some(ground, |d, ground| d.bg(ground)).when(beside, |d| d.rounded_b(px(17.0)))
            .child(body)
            .children(foot.map(|f| div().w_full().flex_none().flex().justify_center().px(px(12.0)).pb(px(12.0)).map(|d| if talking { d.pt(px(10.0)).border_t_1().border_color(l.ink.opacity(0.07)) } else { d.pt(px(4.0)) }).child(div().w_full().max_w(px(WIDE)).child(f))))))
        .into_any_element()
}

/// What goes under the last message of an open conversation.
fn tail(room: &Room, item: &Item, time: f64, cx: &App) -> Vec<chat::Tail> {
    let s = &room.parts.inbox;
    let detail = s.detail.as_ref();
    let mut out = vec![];
    if s.sent.contains(&item.id) {
        let words = detail.and_then(|d| d.drafts.get(&item.id)).map(|d| d.0.read(cx).value().trim().to_owned()).unwrap_or_default();
        out.push(chat::Tail::Sent(words, !s.unsure.contains(&item.id)));
    }
    if s.tab != Tab::Needs { if let Some(why) = s.marks.closed(item, time) { out.push(chat::Tail::Status(closed_words(why, age(item.date, time)))); } }
    if let Some(why) = detail.and_then(|d| d.errors.get(&item.id)) { out.push(chat::Tail::Error(why.clone())); }
    out
}
fn closed_words(why: bruh_core::inbox::Why, age: String) -> String {
    match why {
        bruh_core::inbox::Why::Done => tf!("Archivado · {age}", age = age),
        bruh_core::inbox::Why::Later => tf!("Para después · {age}", age = age),
        bruh_core::inbox::Why::Muted => tf!("Silenciado · {age}", age = age),
    }
}

/// Nothing picked: the weave and a word on what to do.
fn idle(room: &mut Room, width: f32, frame: impl Fn(Div) -> Div, l: &Look, window: &mut Window, cx: &mut App) -> AnyElement {
    let strength = if l.paper.l < 0.5 { 0.2 } else { 0.16 };
    let weave = paint::wash(&mut room.parts.inbox.view.pictures, width - 40.0, 180.0, l.ink, strength, window, cx);
    frame(div().flex_1().min_h_0().w_full().relative().overflow_hidden().flex().flex_col().items_center().justify_center().gap(px(10.0)))
        .child(div().absolute().bottom_0().left_0().right_0().flex().justify_center().child(weave))
        .child(crate::scenery::Illustration::Inbox.draw(68.0, l.ink))
        .child(div().text_size(text::BODY).line_height(px(16.0)).text_color(l.soft).child(t!("Elige algo para leerlo.")))
        .into_any_element()
}

/// Who and from where, and what can be done with all of it.
#[allow(clippy::too_many_arguments)]
fn head(cards: &[Item], kind: Option<Kind>, chosen: bool, ids: &[String], tab: Tab, more: super::sweep::More, width: f32, l: &Look, cx: &mut Context<Room>) -> AnyElement {
    let one = (cards.len() == 1 && kind.is_none()).then(|| &cards[0]);
    let (title, under) = match one {
        Some(item) => {
            let from = if item.source == Source::Agents { t!("Agente") } else { bruh_lang::tr(item.source.name()) };
            (item.who.clone(), if item.place.is_empty() { from.to_owned() } else { format!("{from} · {}", item.place) })
        }
        None => (kind.map_or_else(|| if chosen { t!("Elegidos") } else { t!("Juntos") }.to_owned(), |k| bruh_lang::tr(k.name()).to_owned()), if cards.len() == 1 { t!("1 mensaje").to_owned() } else { tf!("{n} mensajes", n = cards.len()) }),
    };
    // Narrow, the back arrow of the page is the way out; beside the list, this row is all the header it has.
    let lead = one.map(|item| rows::portrait(item, 32.0, l, cx));
    let link = one.and_then(|item| super::link(item).map(|url| (url, item.source)));
    let deeds = (!ids.is_empty() && !cards.iter().any(|i| i.running)).then(|| compose::deeds("leido", ids, tab, more, l, cx));
    let open = link.map(|(url, app)| {
        let words = if app == Source::Mail { t!("Abrir en Gmail").to_owned() } else { tf!("Abrir en {app}", app = bruh_lang::tr(app.name())) };
        let button = crate::feel::stir("bandeja-abrir", div().id("bandeja-abrir").size(px(30.0)).flex_none().rounded_full().flex().items_center().justify_center().cursor_pointer().hover(|d| d.bg(l.ink.opacity(0.08)))
            .child(glyph("arrow-up-right", 16.0, l.soft)).on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))));
        tip("tip bandeja-abrir", words).below().child(button).into_any_element()
    });
    let narrow = width < 380.0;
    let who = div().flex_1().min_w_0().flex().flex_col()
        .child(div().truncate().text_size(text::LEAD).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(title))
        .child(div().truncate().text_size(text::NOTE).line_height(px(15.0)).text_color(l.soft).child(under));
    let first = div().flex().items_center().gap(px(10.0)).children(lead).children(kind.map(|k| div().flex_none().child(glyph(rows::kind_icon(k), 16.0, l.soft)))).child(who).children(open);
    let row = div().w_full().max_w(px(WIDE + 32.0)).px(px(16.0)).py(px(10.0)).flex().gap(px(8.0))
        .map(|d| if narrow { d.flex_col().child(first).children(deeds.map(|c| div().flex().child(c))) } else { d.items_center().child(first.flex_1().min_w_0()).children(deeds) });
    // Over the same column as what is read, however wide the card gets.
    div().flex_none().w_full().flex().justify_center().border_b_1().border_color(l.ink.opacity(0.07)).child(row).into_any_element()
}

/// What something is, when that changes what to do with it: an alarm, a code, or junk, with the way to say it is not.
fn context(item: &Item, tab: Tab, time: f64, l: &Look, cx: &mut Context<Room>) -> Option<Div> {
    let line = |ink: Hsla| div().w_full().min_h(px(22.0)).flex().items_center().gap(px(6.0)).text_size(text::NOTE).line_height(px(16.0)).text_color(ink);
    if let Some((icon, ink)) = rows::sign(item, time, l) {
        let words = if icon != "key" { t!("Aviso de seguridad") } else if item.stale(time) { t!("Código vencido") } else { t!("Código temporal") };
        return Some(line(if item.stale(time) { l.soft } else { l.ink }).child(div().flex_none().child(glyph(icon, 13.0, ink))).child(words));
    }
    if !matches!(item.group, Some(Kind::Junk | Kind::Offers)) { return None; }
    let id = item.id.clone();
    let spare = (tab == Tab::Needs).then(|| div().id(SharedString::from(format!("bandeja-no-basura-{id}"))).flex_none().text_color(l.soft).font_weight(FontWeight::MEDIUM).hover(|d| d.text_color(l.ink)).cursor_pointer().child(t!("No es basura"))
        .on_click(cx.listener(move |room, _, _, cx| super::deed(room, std::slice::from_ref(&id), Deed::Spare, cx))));
    Some(line(l.soft).child(div().min_w_0().truncate().child(item.sign.map_or("", |s| s.words()))).child(div().flex_1()).children(spare))
}

/// One message: what it says, the answer that left, what went wrong and, among several, where to answer it.
#[allow(clippy::too_many_arguments)]
fn block(room: &mut Room, item: &Item, single: bool, width: f32, time: f64, l: &Look, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let s = &room.parts.inbox;
    let sent = s.sent.contains(&item.id);
    let tab = s.tab;
    let closed = tab != Tab::Needs;
    let why = closed.then(|| s.marks.closed(item, time)).flatten();
    let detail = s.detail.as_ref();
    let field = detail.and_then(|d| d.drafts.get(&item.id)).map(|d| d.0.clone());
    let error = detail.and_then(|d| d.errors.get(&item.id)).cloned();
    let body = if item.body.trim().is_empty() { item.detail.clone() } else { item.body.clone() };
    let talking = !item.talk.is_empty();
    // The messages of a chat say their own time.
    let when = why.map(|why| closed_words(why, age(item.date, time))).or((!talking).then(|| age(item.date, time)));
    // Among several, each says from whom.
    let from = (!single).then(|| div().flex().items_center().gap(px(7.0)).text_size(text::NOTE).line_height(px(16.0))
        .child(rows::mark(item.source, &item.thread, 18.0, l))
        .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(item.who.clone()))
        .when(!item.place.is_empty() && width > 380.0, |d| d.child(div().min_w_0().truncate().text_color(l.faint).child(item.place.clone()))));
    // Only mail and the agents name what they say: a chat message would only be said twice.
    let body = if item.source == Source::Mail { talk::mail(&body, &item.subject) } else { body };
    let named = matches!(item.source, Source::Mail | Source::Agents);
    let subject = (named && !item.subject.is_empty() && !body.starts_with(item.subject.trim_end_matches('…'))).then(|| div().text_size(px(if single { 14.0 } else { 12.5 })).line_height(px(19.0)).font_weight(FontWeight::SEMIBOLD).child(item.subject.clone()));
    let words = field.as_ref().map(|f| f.read(cx).value().trim().to_owned()).unwrap_or_default();
    let message = if talking { Some(chat::last(item, width, l, cx)) } else { (!body.trim().is_empty()).then(|| compose::said(item.source, false, div().line_clamp(60).child(body), l, cx).into_any_element()) };
    let sure = !room.parts.inbox.unsure.contains(&item.id);
    let answered = sent.then(|| answered(item.source, words.clone(), sure, l, cx));
    let note = if single { letter::note(room, item, l, cx) } else { None };
    let answer = (!single && !closed && !sent && field.is_some()).then(|| reply(room, item, false, l, window, cx)).flatten();
    let context = context(item, tab, time, l, cx);
    div().w_full().flex_none().flex().flex_col().gap(px(5.0))
        .children(from)
        .children(context)
        .children(subject)
        .children(message)
        .children(when.map(|when| div().text_size(text::SMALL).line_height(px(14.0)).text_color(l.faint).pl(px(6.0)).child(when)))
        .children(note)
        .children(answered)
        .children(answer)
        .children(error.map(|why| div().text_size(text::NOTE).line_height(px(17.0)).text_color(l.bad).child(why)))
        .into_any_element()
}

/// The answer that left, and whether it is known that it did.
fn answered(source: Source, words: String, sure: bool, l: &Look, cx: &App) -> Div {
    div().flex().flex_col().items_end()
        .when(!words.is_empty(), |d| d.child(compose::said(source, true, div().child(words), l, cx)))
        .child(div().flex().items_center().gap(px(5.0)).text_size(text::SMALL).text_color(l.soft).children(sure.then(|| glyph("check", 12.0, l.soft))).child(if sure { t!("Enviado") } else { t!("Sin confirmar") }))
}
fn after(room: &Room, item: &Item, l: &Look, cx: &App) -> Div {
    let s = &room.parts.inbox;
    let detail = s.detail.as_ref();
    let words = || detail.and_then(|d| d.drafts.get(&item.id)).map(|d| d.0.read(cx).value().trim().to_owned()).unwrap_or_default();
    let error = detail.and_then(|d| d.errors.get(&item.id)).cloned();
    let sent = s.sent.contains(&item.id);
    div().flex_none().w_full().max_w(px(WIDE + 32.0)).mx_auto().px(px(16.0)).when(sent || error.is_some(), |d| d.py(px(8.0)))
        .children(sent.then(|| div().id("correo-respuesta").max_h(px(150.0)).overflow_y_scroll().child(answered(item.source, words(), !s.unsure.contains(&item.id), l, cx))))
        .children(error.map(|why| div().text_size(text::NOTE).line_height(px(17.0)).text_color(l.bad).child(why)))
}

/// Where one is answered: the composer.
fn reply(room: &mut Room, item: &Item, single: bool, l: &Look, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let s = &room.parts.inbox;
    let d = s.detail.as_ref()?;
    let field = d.drafts.get(&item.id)?.0.clone();
    let (writing, sending) = (d.writing.contains_key(&item.id), s.sending.contains(&item.id));
    let alive = s.alive.get(&item.id).filter(|a| writing || !a.busy()).and_then(|a| a.frame(a.age()));
    let arriving = alive.and_then(|f| f.words);
    let files = if item.direct { s.wa.files.get(&item.id).cloned().unwrap_or_default() } else { vec![] };
    let empty = field.read(cx).value().trim().is_empty() && files.is_empty();
    let to = if item.address.is_empty() { item.who.clone() } else if item.source == Source::Slack { if item.place.is_empty() { item.who.clone() } else { item.place.clone() } } else { item.address.clone() };
    let key = |what: &str| SharedString::from(format!("bandeja-{what}-{}", item.id));
    let (send_id, prepare_id) = (item.id.clone(), item.id.clone());
    let run = cx.listener(move |room, _: &gpui::ClickEvent, window, cx| super::send(room, &send_id, window, cx));
    // The one read alone has the button of the chat; among several, each a small one.
    let style = Style::of(item.source);
    let send = if single {
        room.parts.inbox.send.tone = super::bubble::send(style, item.talk.last().is_some_and(|m| m.sms), l, cx);
        room.parts.inbox.send.button(!empty && !sending, false, t!("Enviar").into(), "", window, cx).on_click(run).into_any_element()
    } else {
        compose::button(key("enviar"), Some("send"), if sending { t!("Enviando…") } else { t!("Enviar") }, true, empty || sending, l, cx).on_click(run).into_any_element()
    };
    // His name is the same in every language; the tip says what he does. While he writes, the same button stops him.
    let chat = single && style != Style::Plain;
    let ask = cx.listener(move |room, _: &gpui::ClickEvent, window, cx| if writing { super::hush(room, &prepare_id, cx) } else { super::prepare(room, &prepare_id, window, cx) });
    let prepare = if chat && !empty && !writing {
        // With something written only his face stays: the words need the room.
        div().flex_none().py(px(1.0)).child(compose::act(key("borrador"), compose::BRUH, t!("Que Bruh lo prepare"), l, ask)).into_any_element()
    } else {
        tip(key("borrador-tip"), if writing { t!("Detener") } else { t!("Que Bruh lo prepare") })
            .child(compose::button(key("borrador"), Some(if writing { "x" } else { compose::BRUH }), "Bruh", false, false, l, cx).on_click(ask)).into_any_element()
    };
    let size = px(if single { 14.0 } else { 13.0 });
    let words = Textarea::new(&field).xsmall().appearance(false).bordered(false).text_size(size)
        // Drawn over it while they arrive.
        .when(arriving.is_some(), |f| f.text_color(gpui::transparent_black()))
        .when(item.direct, |f| { let (room, id) = (cx.weak_entity(), item.id.clone()); f.on_paste(move |clip, _, cx| { let id = id.clone(); crate::typing::tray::pasted(clip, &room, move |room, paths, cx| super::wa::attach(room, &id, paths, cx), cx) }) });
    let clip = item.direct.then(|| { let id = item.id.clone(); compose::act(key("adjuntar"), "paperclip", t!("Adjuntar archivos"), l, cx.listener(move |_, _, _, cx| super::wa::choose(id.clone(), cx))) });
    let tray = (!files.is_empty()).then(|| {
        let id = item.id.clone();
        div().relative().px(px(4.0)).child(crate::typing::tray::shelf(&files, move |room, n| { if let Some(all) = room.parts.inbox.wa.files.get_mut(&id) && n < all.len() { all.remove(n); } }, cx))
    });
    let answering = room.parts.inbox.wa.replies.get(&item.id).filter(|_| item.direct).map(|r| {
        let id = item.id.clone();
        let who = if r.mine { t!("Respondes a tu mensaje").to_owned() } else { tf!("Respondes a {who}", who = if r.who.is_empty() { item.who.clone() } else { r.who.clone() }) };
        div().relative().w_full().flex().items_center().gap(px(8.0)).pl(px(4.0)).pr(px(2.0)).pt(px(2.0))
            .child(div().flex_none().w(px(3.0)).h(px(30.0)).rounded_full().bg(l.ink.opacity(0.35)))
            .child(div().flex_1().min_w_0().flex().flex_col()
                .child(div().truncate().text_size(text::NOTE).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).child(who))
                .child(div().truncate().text_size(text::NOTE).line_height(px(15.0)).text_color(l.soft).child(r.text.split_whitespace().collect::<Vec<_>>().join(" "))))
            .child(compose::act(key("no-responder"), "x", t!("Quitar la cita"), l, cx.listener(move |room, _, _, cx| { room.parts.inbox.wa.replies.remove(&id); cx.notify(); })))
    });
    let drops = item.id.clone();
    let words = div().relative().w_full().child(words).children(arriving.map(|(since, reveal)| crate::alive::arriving(field.clone(), since, reveal, size, l.ink)));
    Some(if chat { compose::line(l) } else { compose::card(l, cx) }
        .when(item.direct, |d| d.on_drop(cx.listener(move |room, paths: &ExternalPaths, _, cx| { cx.stop_propagation(); super::wa::attach(room, &drops, paths.paths(), cx) })))
        .children(alive.map(|frame| crate::alive::light(frame, if chat { 19.0 } else { 21.0 }, cx)))
        .when(style == Style::Plain, |d| d.child(div().relative().px(px(6.0)).text_size(text::SMALL).line_height(px(14.0)).text_color(l.faint).truncate().child(tf!("Para {to}", to = to))))
        .children(answering)
        .children(tray)
        .map(|d| if chat {
            // The buttons stay at the foot while the words grow up.
            d.child(div().relative().flex().items_end().gap(px(6.0)).children(clip.map(|c| div().flex_none().py(px(1.0)).child(c)))
                .child(div().flex_1().min_w_0().min_h(px(28.0)).py(px(3.0)).flex().items_center().map(|d| if item.direct { d.ml(px(-5.0)) } else { d.pl(px(7.0)) }).child(words)).child(prepare).child(send))
        } else {
            d.child(div().relative().px(px(6.0)).child(words))
                .child(div().relative().flex().items_center().gap(px(6.0)).children(clip).child(prepare).child(div().flex_1()).child(send))
        })
        .into_any_element())
}

/// Under the messages: the answer to the one, the chat of an agent, or all the answers at once.
fn foot(room: &mut Room, cards: &[Item], single: bool, l: &Look, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let s = &room.parts.inbox;
    if single {
        let item = cards[0].clone();
        if item.source == Source::Agents {
            let button = compose::button("bandeja-chat".into(), Some("message-circle"), t!("Abrir la conversación"), true, false, l, cx)
                .on_click(cx.listener(move |room, _, window, cx| super::visit(room, &item, window, cx)));
            return Some(div().flex().justify_center().child(button).into_any_element());
        }
        if s.tab == Tab::Closed || s.sent.contains(&item.id) { return None; }
        return reply(room, &item, true, l, window, cx);
    }
    let answers: Vec<String> = cards.iter().filter(|i| i.source.remote() && !s.sent.contains(&i.id) && s.detail.as_ref().and_then(|d| d.drafts.get(&i.id)).is_some_and(|d| !d.0.read(cx).value().trim().is_empty())).map(|i| i.id.clone()).collect();
    if answers.len() < 2 { return None; }
    let sure = s.detail.as_ref().is_some_and(|d| d.sure);
    let n = answers.len();
    let button = compose::button("bandeja-send-all".into(), Some("send"), &if sure { tf!("¿Enviar las {n}?", n = n) } else { tf!("Enviar {n} respuestas", n = n) }, true, false, l, cx)
        .on_click(cx.listener(move |room, _, window, cx| {
            // Several at once ask once more.
            if !sure { if let Some(d) = room.parts.inbox.detail.as_mut() { d.sure = true; } return cx.notify(); }
            for id in &answers { super::send(room, id, window, cx); }
        }));
    Some(div().flex().justify_center().child(button).into_any_element())
}
