//! The chat with one agent (`AgentChat.swift`): its face sits above what was said, and its own field is under it.
use super::{At, avatar, bits, face, go, model_name};
use crate::{feel::{tap, tint}, look::*, room::{Room, guide}, speech::{Entry, List, Quote, Whole, replies, tip::{Edge, tip}}, stage, typing::{menu, tray}};
use bruh_core::{crew::{Profile, seat, talk_of}, model::*};
use bruh_figure::Mood;
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};
use std::time::Duration;

/// The newest messages. The rest wait, so it opens at once.
pub const PAGE: usize = 24;
const MORE: usize = 40;
/// What the floating head takes of the top of the page.
pub const HEAD: f32 = 104.0;

struct Now { /** The conversation it was called from, by its title, when this is its place there. */ title: Option<String>, profile: Profile, items: Vec<Item>, total: usize, /** The messages of the user, of all there are: their place and their id. */ asked: Vec<(usize, String)>, run: Option<bruh_core::crew::Run>, adding: Vec<String>, waiting: Vec<String>, asks: Vec<Approval> }

fn read(room: &Room, id: &str) -> Option<Now> {
    let shown = room.parts.crew.shown;
    room.desk.read(|s| s.crew.member(id).map(|m| {
        let pass = format!("{}{id}", bruh_core::crew::ASKS);
        Now {
            profile: m.profile.clone(), total: m.log(id).len(), items: m.log(id)[m.log(id).len().saturating_sub(shown)..].to_vec(), title: talk_of(id).and_then(|t| s.chat(t)).map(|c| c.title.clone()), run: s.crew.live.get(id).cloned(),
            asked: guide::asked(m.log(id)).into_iter().map(|at| (at, &m.log(id)[at])).filter(|(_, i)| !bruh_core::handed(&i.text)).map(|(at, i)| (at, i.id.clone())).collect(),
            adding: s.adding.get(&pass).into_iter().flatten().map(|e| e.text.clone()).collect(),
            waiting: s.crew.waiting.get(id).into_iter().flatten().map(|t| t.text.clone()).collect(), asks: s.approvals.iter().filter(|a| a.chat == pass).cloned().collect(),
        }
    }))
}

/// The name of where this chat is, apart in each window.
pub(super) fn place(id: &str, roomy: bool) -> String { format!("chat {roomy} {id}") }

pub fn page(room: &mut Room, id: &str, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let Some(mut now) = read(room, id) else { return div().into_any_element() };
    // It follows the end when something new is said, if it was there.
    let stuck = (now.total + now.adding.len() + now.waiting.len() + now.asks.len(), now.run.as_ref().map_or(0, |r| r.draft.len() + r.steps.len() + 1));
    let mine = !now.adding.is_empty() || !now.waiting.is_empty() || now.items.last().is_some_and(|i| i.mine);
    let scroll = room.parts.crew.ends.entry(place(id, roomy)).or_default().follow(stuck, mine);
    let tone = avatar::guise(&now.profile);
    let mut all: Vec<AnyElement> = vec![];
    if now.items.is_empty() && now.run.is_none() {
        all.push(div().w_full().pt(px(50.0)).pb(px(4.0)).text_center().text_color(l.soft).child(tf!("Escríbele aquí o llámalo en el chat con @{}.", now.profile.name)).into_any_element());
    }
    if now.total > now.items.len() {
        all.push(div().w_full().flex().justify_center().child(tap("agent-earlier", move |p, _, _| div().py(px(4.0)).text_size(px(12.0 * p.scale)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(t!("Mostrar mensajes anteriores")))
            .on_click(cx.listener(|room, _, _, cx| { room.parts.crew.shown += MORE; cx.notify(); }))).into_any_element());
    }
    let mut reactions = vec![];
    let touched: Vec<bool> = (0..now.items.len()).map(|at| bruh_core::ui::touched(&now.items, at)).collect();
    let (count, mut after_cut) = (now.items.len(), false);
    for (at, (item, touched)) in std::mem::take(&mut now.items).into_iter().zip(touched).enumerate() {
        // Bruh closed half way: its line also says that the task went on.
        if std::mem::replace(&mut after_cut, item.cut) && item.mine && bruh_core::handed(&item.text) { continue; }
        if item.cut { all.push(room.cut_line(&format!("{}{id}", bruh_core::crew::ASKS), &item, at + 1 == count, cx)); continue; }
        // Its card already says it.
        if touched { reactions.clear(); continue; }
        if item.mine { reactions = item.reactions.clone(); }
        else if only_reaction(&item, &reactions) { continue; }
        let (mine, last) = (item.mine, at + 1 == count && now.run.is_none());
        if item.ran.as_ref().is_some_and(|r| r.quiet > 0) { all.push(ran(item.text.clone(), item.created, &l).into_any_element()); continue; }
        let key = item.id.clone();
        let row = if mine { let row = question(room, id, item, window, cx); spotted(&room.parts.crew.ends[&place(id, roomy)], key, row) } else { answer(room, id, item, tone, last, window, cx) };
        all.push(if last && !mine { room.given_back(&format!("agent {id}"), row, window, cx) } else { row });
    }
    if let Some(run) = &now.run {
        let key = format!("agent-run{}", run.turn);
        let doing = if !now.asks.is_empty() { mark!("Esperando tu respuesta") } else { match run.activity() { "Escribiendo" => mark!("Escribiendo la respuesta"), other => other } };
        let mark = face(room, tone, Mood::Thinking, 30.0, None, window, cx);
        let name = &now.profile.name;
        let model = model_name(now.profile.client, &now.profile.model);
        let mut row = response().child(super::helpers::signed(mark, name, model, None, cx));
        let open = room.body.prefs.on("verbose", false);
        let steps = activity(&run.steps, &run.draft);
        // All in one line, a word before the next step is told there.
        let one = room.in_one() && !steps.is_empty();
        let waits = one && !run.draft.is_empty() && !crate::speech::answers(&run.draft);
        let since = ((one || run.draft.is_empty()) && now.asks.is_empty()).then_some(run.started);
        let slides = crate::speech::slides(run.steps.iter());
        let doing: String = if waits && now.asks.is_empty() { crate::speech::sentence(&run.draft).unwrap_or_else(|| t!("Pensando").into()) } else { bruh_lang::tr(doing).into() };
        // Its steps go up while it works, and fold into their line when it writes.
        let writes = !run.draft.is_empty() && !waits;
        if !steps.is_empty() { row = row.child(room.step_list(List { key: format!("{key}:work"), owner: &run.turn, steps: &steps, working: one || !writes, faced: true, doing: doing.clone(), shape: None, listed: true, quiet: true, open, since, whole: one.then_some(Whole { writes, took: None }), slides: &slides }, window, cx)); }
        if writes {
            room.author(&key, name, cx);
            room.sourced(&key, &crate::speech::webs::behind(&run.steps, &run.draft, cx));
            row = row.child(room.writing(&key, &run.draft, window, cx));
        }
        if writes && !one || steps.is_empty() { row = row.child(room.step_list(List { key: format!("{key}:work"), owner: &run.turn, steps: &[], working: true, faced: true, doing, shape: None, listed: false, quiet: true, open, since, whole: None, slides: &slides }, window, cx)); }
        let row = room.steady(&format!("agent {id}"), &run.turn, row.into_any_element(), cx);
        all.push(row.into_any_element());
    }
    for a in &now.asks { all.push(room.asks(a, window, cx)); }
    for (sign, text) in now.adding.iter().map(|t| ("corner-down-right", t)).chain(now.waiting.iter().map(|t| ("clock", t))) {
        let text = Quote::unwrap(text).map(|(_, rest)| rest).filter(|r| !r.is_empty()).unwrap_or_else(|| text.clone());
        all.push(div().w_full().flex().justify_end().items_center().gap(px(5.0)).text_size(px(10.0)).line_height(px(13.0)).text_color(l.soft)
            .child(glyph(sign, 12.0, l.soft)).child(div().min_w_0().line_clamp(2).child(text)).into_any_element());
    }

    let wide = px(if roomy { crate::dressing::chat_wide() } else { 4000.0 });
    // The head floats over what was said, which goes on to the top edge of the page: no band of its own.
    let top = if roomy { crate::sides::geometry::TOP } else { 14.0 };
    go_on(room, &place(id, roomy), HEAD + top, window);
    let guide = if roomy && f32::from(window.viewport_size().width) > 640.0 { guide_of(room, id, &now, HEAD + top, window, cx) } else { None };
    let list = div().id(SharedString::from(format!("agent-chat-{id}"))).size_full().overflow_y_scroll().track_scroll(&scroll).flex().flex_col().items_center()
        // Short, it rests on the field, as a chat that opens at its end.
        .child(div().w_full().max_w(wide).min_h_full().flex_none().flex().flex_col().justify_end().gap(px(16.0)).pt(px(HEAD + top)).pb(px(6.0)).children(all));
    let head = head_of(room, id, &now, roomy, window, cx);
    let dock = super::team::dock_of(room, id, window, cx);
    let warning = super::access::warning(room, cx);
    let away = if talk_of(id).is_none() { super::helpers::elsewhere(room, id, window, cx) } else { vec![] };
    let field = composer(room, id, &now, window, cx);
    let owner = id.to_owned();
    div().id("agent-page").size_full().flex().flex_col().px(px(14.0)).pb(px(14.0)).gap(px(8.0))
        .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(l.ink.opacity(0.04)))
        .on_drop(cx.listener(move |room, paths: &ExternalPaths, _, cx| { attach(room, &owner, paths.paths().to_vec(), cx) }))
        .child(div().flex_1().min_h_0().relative().child(under(list)).child(div().absolute().top(px(top)).left_0().right_0().child(head))
            // In the margin of the page, at the edge of the window, as in a conversation.
            .children(guide.map(|g| div().absolute().top_0().bottom_0().right(px(-14.0)).child(div().relative().h_full().child(g)))))
        .child(div().flex_none().flex().justify_center().child(div().w_full().max_w(wide).flex().flex_col().gap(px(8.0)).children(away).children(dock).children(warning).child(field)))
        .into_any_element()
}

/// Keeps how far down a message is.
fn spotted(end: &super::End, id: String, row: AnyElement) -> AnyElement {
    let (spots, scroll) = (end.spots.clone(), end.scroll.clone());
    div().w_full().relative().child(canvas(move |b, _, _| { spots.borrow_mut().insert(id, f32::from(b.origin.y - scroll.bounds().origin.y - scroll.offset().y)); }, |_, _, _, _| {}).absolute().inset_0()).child(row).into_any_element()
}
/// Goes to the message that was asked for, under the head, once it is known where it is.
fn go_on(room: &mut Room, place: &str, head: f32, window: &mut Window) {
    let Some(end) = room.parts.crew.ends.get_mut(place) else { return };
    let Some((id, left)) = end.going.take() else { return };
    let spot = end.spots.borrow().get(&id).copied();
    match spot {
        Some(y) => end.scroll.set_offset(point(px(0.0), px(-(y - head).max(0.0)))),
        None if left > 0 => { end.going = Some((id, left - 1)); window.request_animation_frame(); }
        None => {}
    }
}
/// The message being read, of those whose place is known: the last one that starts by the top. The ones not drawn yet go before them all.
fn reading(spots: &[Option<f32>], scrolled: f32, head: f32, end: bool) -> usize {
    let last = spots.len().saturating_sub(1);
    if end { return last; }
    spots.iter().rposition(|y| y.is_some_and(|y| y - scrolled <= head + 24.0)).or_else(|| spots.iter().position(Option::is_some)).unwrap_or(last)
}
/// The guide of a conversation (`room::guide`), here too. A message that is not drawn yet brings the ones before it.
fn guide_of(room: &Room, id: &str, now: &Now, head: f32, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let place = place(id, true);
    let end = room.parts.crew.ends.get(&place)?;
    let spots: Vec<Option<f32>> = { let known = end.spots.borrow(); now.asked.iter().map(|(at, id)| known.get(id).copied().filter(|_| *at >= now.total.saturating_sub(room.parts.crew.shown))).collect() };
    let scrolled = -f32::from(end.scroll.offset().y);
    let here = reading(&spots, scrolled, head, f32::from(end.scroll.max_offset().y) - scrolled < 2.0);
    let words = |n: usize| room.desk.read(|s| s.crew.items(id).and_then(|all| all.iter().find(|i| i.id == now.asked[n].1)).map(|i| guide::brief(&Quote::unwrap(&i.text).map_or_else(|| i.text.clone(), |q| q.1)))).unwrap_or_default();
    let (all, total) = (now.asked.clone(), now.total);
    let go = std::rc::Rc::new(move |room: &mut Room, n: usize, cx: &mut Context<Room>| {
        let (at, id) = &all[n];
        let c = &mut room.parts.crew;
        c.shown = c.shown.max(total - at);
        if let Some(end) = c.ends.get_mut(&place) { end.going = Some((id.clone(), 10)); }
        cx.notify();
    });
    room.guide_of(id, (now.asked.len(), here), &words, go, window, cx)
}

/// Drafts and completed replies share the same column, including wide code and files.
fn response() -> Div {
    div().w_full().min_w_0().flex().flex_col().gap(px(8.0)).px(px(4.0)).text_size(px(14.0)).line_height(px(20.0))
}

/// A reaction-only turn keeps its session anchor in history. Show the emoji once, on the message.
pub(super) fn only_reaction(item: &Item, reactions: &[bruh_core::reply::Reaction]) -> bool {
    item.reply.is_none() && !item.failed && item.files.is_empty() && item.changes.is_none()
        && item.reactions.is_empty() && item.steps.iter().all(|s| s.kind == Kind::Thinking || s.kind == Kind::Note && s.detail.trim().is_empty())
        && reactions.iter().any(|r| !r.by.is_empty() && r.by == item.agent && r.emoji == item.text)
}

/// The answer belongs in the body only. Keep distinct progress notes with the tools
/// that produced the result, including when the client returns only the last message.
pub(super) fn activity(steps: &[Step], answer: &str) -> Vec<Step> {
    steps.iter().filter(|s| match s.kind {
        Kind::Note => !s.detail.trim().is_empty() && !answer.contains(s.detail.trim()),
        Kind::Thinking => crate::speech::visible(s),
        _ => true,
    }).cloned().collect()
}

/// The time to go from the message to its bar without losing it on the way.
const LINGER: Duration = Duration::from_millis(320);
/// The pointer is on a message (0) or on its bar (1), which lies over it and partly out of it: either keeps it out. The bar
/// covers the message, so going up to it says that the message was left, and in no sure order.
fn hovered(room: &mut Room, id: &str, part: usize, on: bool, cx: &mut Context<Room>) {
    let s = &mut room.parts.crew;
    if s.over.as_deref() != Some(id) {
        if !on { return; }
        (s.over, s.near) = (Some(id.into()), [false; 2]);
        cx.notify();
    }
    s.near[part] = on;
    s.leaving = (s.near == [false; 2]).then(|| cx.spawn(async move |this, cx| {
        cx.background_executor().timer(LINGER).await;
        let _ = this.update(cx, |room, cx| { room.parts.crew.over = None; cx.notify(); });
    }));
}
/// Whether an answer is so long that its top is far from where one ends reading it.
fn long(text: &str) -> bool { text.lines().map(|l| 1 + l.chars().count() / 74).sum::<usize>() > 14 }
/// What can be done with a message, over its top corner while the pointer is on it. It stays while its menu or the emoji are open.
/// Under a long answer it is a quiet line of its own (`foot`), which the last one always shows.
struct Bar { id: String, mine: bool, foot: Option<bool>, text: String, author: String, model: String, redo: Option<(String, String)> }

fn bar(room: &mut Room, agent: &str, b: Bar, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    let mark = format!("agent-c{}", b.id);
    let copied = room.parts.speech.copied.contains_key(&mark);
    let kept = room.parts.crew.barred.as_deref() == Some(b.id.as_str()) && room.parts.speech.menu.is_some();
    let shown = kept || copied || b.foot == Some(true) || room.parts.crew.over.as_deref() == Some(b.id.as_str());
    // Its place is kept, so that nothing moves as the pointer goes by.
    if !shown { return b.foot.map(|_| div().h(px(26.0)).flex_none().into_any_element()); }
    let small = |id: String, name: &'static str| tap(SharedString::from(id), move |p, _, _| div().size(px(26.0)).flex().items_center().justify_center().rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.08 * p.light)).child(glyph(name, 18.0 * p.scale, l.ink.opacity(0.7 + 0.3 * p.light)))).size(px(26.0));
    let over = |e: &ClickEvent| e.position() - point(px(0.0), px(4.0));
    let feel = { let id = b.id.clone(); small(format!("agent-f{}", b.id), "face-slightly-smiling").on_click(cx.listener(move |room, e: &ClickEvent, _, cx| { room.parts.crew.barred = Some(id.clone()); room.react_at(&id, over(e), cx); })) };
    let answer = { let (to, quote) = (agent.to_owned(), Quote { text: b.text.clone(), author: b.author.clone() }); small(format!("agent-r{}", b.id), "reply").on_click(cx.listener(move |room, _, window, cx| cite(room, &to, quote.clone(), window, cx))) };
    let copy = { let (key, text) = (mark.clone(), b.text.clone()); small(mark.clone(), if copied { "check" } else { "copy" }).on_click(cx.listener(move |room, _, _, cx| room.copy(&key, &text, cx))) };
    let aloud = (!b.mine).then(|| { let (id, text) = (b.id.clone(), b.text.clone()); small(format!("agent-l{}", b.id), "volume-2").on_click(cx.listener(move |room, _, _, _| room.body.voice().say(text.clone(), Some(id.clone())))) });
    let dots = (!b.mine).then(|| {
        let (id, text, author, model, redo) = (b.id.clone(), b.text.clone(), b.author.clone(), b.model.clone(), b.redo.clone());
        small(format!("agent-m{}", b.id), "ellipsis").on_click(cx.listener(move |room, e: &ClickEvent, _, cx| {
            let mut all = vec![];
            if let Some((place, id)) = redo.clone() { all.push(Entry::row("redo-2", t!("Rehacer los cambios"), move |room, _, cx| room.undo_changes(&place, &id, cx))); }
            let (text, author) = (text.clone(), author.clone());
            all.push(Entry::row("text-quote", t!("Responder en el chat"), move |room, window, cx| {
                room.parts.speech.quote = Some(Quote { text: text.clone(), author: author.clone() });
                stage::open(room, stage::Page::Chat, window, cx);
                room.fields.text.update(cx, |f, cx| f.focus(window, cx));
            }));
            if !model.is_empty() { let model = model.clone(); all.push(Entry::row("cpu", t!("Copiar modelo"), move |_, _, cx| crate::shortcuts::copy(model.clone(), cx))); }
            room.parts.crew.barred = Some(id.clone());
            room.menu(over(e), all, cx);
        }))
    });
    let named = |key: &str, words: &'static str| tip(SharedString::from(format!("tip {key} {}", b.id)), words);
    let held = b.id.clone();
    let ground = if b.foot.is_some() { div().h(px(26.0)).flex_none().ml(px(-6.0)).flex().gap(px(1.0)).id(SharedString::from(format!("agent-foot{}", b.id))) } else { floating(&l, 10.0, 0.1).id(SharedString::from(format!("agent-bar{}", b.id))).absolute().map(|d| if b.mine { d.w(px(86.0)).right(relative(1.0)).mr(px(6.0)) } else { d.right(px(10.0)) }).top_0().p(px(2.0)).flex().gap(px(1.0)).shadow(vec![shadow(0.12, 10.0, 3.0)]).occlude()
        .on_hover(cx.listener(move |room, on: &bool, _, cx| hovered(room, &held, 1, *on, cx))) };
    let bar = ground.child(named("feel", t!("Reaccionar")).child(feel)).child(named("answer", t!("Responder")).child(answer))
        .child(named("copy", if copied { t!("Copiado") } else { t!("Copiar") }).child(copy))
        .children(aloud.map(|b| named("aloud", t!("Escuchar")).child(b)))
        .children(dots.map(|b| named("more", t!("Más acciones")).edge(Edge::Trailing).child(b)));
    let foot = b.foot.is_some();
    Some(if cx.reduce_motion() || b.foot == Some(true) { bar.into_any_element() } else {
        bar.with_animation(SharedString::from(format!("agent-bar-in{}", b.id)), Animation::new(Duration::from_millis(130)).with_easing(crate::feel::ease_out), move |d, t| if foot { d.opacity(t) } else { d.opacity(t).top(px(4.0 * (1.0 - t))) }).into_any_element()
    })
}
/// Answers one message in this same chat.
fn cite(room: &mut Room, agent: &str, quote: Quote, window: &mut Window, cx: &mut Context<Room>) {
    room.parts.crew.cited.insert(agent.to_owned(), quote);
    if let Some(f) = room.parts.crew.fields().map(|f| f.message.clone()) { f.update(cx, |f, cx| f.focus(window, cx)); }
    room.body.chimes.play(Chime::Pick);
    cx.notify();
}

/// What the user asked.
fn question(room: &mut Room, agent: &str, mut item: Item, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let (quote, words) = match Quote::unwrap(&item.text) { Some((q, rest)) => (Some(q), rest), None => (None, item.text.clone()) };
    let key = format!("agent-u{}", item.id);
    // A GIF goes loose, as in any chat, and only what is said with it has a balloon.
    let gif = item.files.iter().position(|f| bruh_core::crew::gifs::attached(&room.desk.home, f).is_some()).and_then(|n| bruh_core::crew::gifs::attached(&room.desk.home, &item.files.remove(n)));
    let hide_caption = gif.is_some_and(|g| g.caption() == words);
    let bare = item.files.is_empty() && quote.is_none() && (hide_caption || words.is_empty());
    let sticker = gif.map(|g| super::gifs::sticker(room, &item.id, g, window, cx));
    let copy = words.clone();
    let inner = div().flex().flex_col().gap(px(4.0)).text_size(px(14.0)).line_height(px(19.0))
        .when(!item.files.is_empty(), |d| d.child(div().flex().flex_wrap().gap(px(6.0)).children(item.files.iter().enumerate().map(|(n, f)| {
            // Pictures are seen, and open large, as in a conversation.
            if tray::is_image(f) { return crate::room::attached(&key, &item.files, n, cx); }
            if crate::sound::is_audio(f) { return crate::room::attached(&key, &item.files, n, cx); }
            crate::cards::files::offered(std::path::Path::new(f), white(), cx).bg(white().opacity(0.18)).into_any_element()
        }))))
        .children(quote.map(|q| div().max_w_full().min_w_0().flex().child(replies::piece(SharedString::from(format!("piece {key}")), q.name().to_owned(), &q.text, white(), false).bg(white().opacity(0.16)))))
        .when(!hide_caption && !words.is_empty(), |d| d.child(room.said(&key, &words, cx)));
    let felt = replies::pills(&item, Some(crate::look::ground(&Look::of(cx))), cx);
    let held = item.id.clone();
    // Asked by another agent, or begun by itself, and not by the user: it says so, and does not wear the blue of the user's own words.
    let l = Look::of(cx);
    let from = Some(item.agent.clone()).filter(|a| !a.is_empty());
    let bar = bar(room, agent, Bar { id: item.id.clone(), mine: true, foot: None, text: words, author: from.clone().unwrap_or_else(|| "Tú".into()), model: String::new(), redo: None }, cx);
    let alone = item.auto && from.is_none();
    let balloon = if from.is_some() || alone { bits::balloon(l.ink.opacity(0.07), div().text_color(l.ink).child(inner)) } else { bits::balloon(rgb(0x0071ea).into(), div().text_color(white()).child(inner)) };
    let sender = from.map(|name| tf!("{name} pide ayuda", name = name)).or(alone.then(|| t!("Automático").to_owned())).map(|words| div().pr(px(10.0)).text_size(text::SMALL).text_color(l.soft).child(words));
    let row = div().w_full().flex().justify_end().pl(px(96.0)).pb(px(5.0))
        .child(div().min_w_0().flex_shrink(1.0).relative().flex().flex_col().items_end().gap(px(4.0)).children(sender).children(sticker).when(!bare, |d| d.child(balloon)).children(bar));
    let at = crate::speech::hour::mark(item.created, &l).mr(px(10.0));
    div().w_full().flex().flex_col().items_end().child(row).children(felt.map(|f| f.mt(px(-8.0)).mr(px(14.0)).mb(px(3.0)))).child(at).id(SharedString::from(key.clone()))
        .on_hover(cx.listener(move |room, on: &bool, _, cx| hovered(room, &held, 0, *on, cx)))
        .on_mouse_down(MouseButton::Right, move |e, window, cx| {
            let copy = copy.clone();
            menu::open(vec![menu::Entry::row(t!("Copiar"), move |_, cx| crate::shortcuts::copy(copy.clone(), cx)).sf("doc.on.doc", "copy")], Bounds::new(e.position, size(px(1.0), px(1.0))), true, window, cx);
        }).into_any_element()
}

/// An automation of its own ran, and when: over what it found, or alone when there was nothing.
fn ran(words: String, at: f64, l: &Look) -> Div {
    let when = if at >= bruh_core::routine::midnight() { bruh_core::routine::at_hour(at) } else { bruh_core::routine::at_day(at) };
    div().w_full().min_w_0().px(px(4.0)).flex().items_center().gap(px(6.0)).text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft)
        .child(div().flex_none().child(glyph("calendar-clock", 14.0, l.soft))).child(div().min_w_0().child(words)).child(div().flex_none().text_color(l.faint).child(when))
}

/// One signed reply. Hover actions live beside the author, clear of the text, and under it when it is long.
fn answer(room: &mut Room, agent: &str, mut item: Item, tone: usize, last: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    // A turn interrupted by a follow-up may only have text in its last note.
    if item.files.is_empty() && item.text.trim().is_empty() && let Some(note) = item.steps.iter().rev().find(|s| s.kind == Kind::Note && !s.is_compacted() && !s.detail.trim().is_empty()) {
        item.text = note.detail.clone();
    }
    let client = item.client.unwrap_or(Client::Claude);
    let name = item.agent.clone();
    let mark = face(room, tone, Mood::Calm, 30.0, None, window, cx);
    let shown = room.body.prefs.on("verbose", false);
    let mut steps = activity(&item.steps, &item.text);
    // Only words said on the way: with the process hidden there is nothing to sum up.
    let words = steps.iter().all(|s| s.kind == Kind::Note);
    if words && !shown { steps.clear(); }
    let slides = crate::speech::slides(item.steps.iter());
    let work = (!steps.is_empty()).then(|| room.step_list(List { key: String::new(), owner: &item.id, steps: &steps, working: false, faced: false, doing: String::new(), shape: None, listed: true, quiet: !words, open: false, since: None, whole: (!words && room.in_one()).then_some(Whole { writes: false, took: Some(item.seconds).filter(|s| *s > 0.0) }), slides: &slides }, window, cx));
    room.author(&format!("m{}", item.id), &name, cx);
    // What it made or links to is seen here, as in a conversation.
    let mut handed = crate::cards::given(&item);
    let gif = handed.iter().position(|file| bruh_core::crew::gifs::attached(&room.desk.home, file).is_some())
        .map(|n| handed.remove(n));
    let gif = gif.and_then(|file| bruh_core::crew::gifs::attached(&room.desk.home, &file));
    let label = gif.map(|g| g.caption());
    let sticker = gif.map(|g| super::gifs::sticker(room, &item.id, g, window, cx));
    let action_text = if item.text.is_empty() { label.unwrap_or_default() } else { item.text.clone() };
    let words = (!item.text.is_empty() || !handed.is_empty()).then(|| crate::cards::sourced(&item.text, &item.id, item.failed, &handed, (&crate::speech::webs::behind(&item.steps, &item.text, cx), true), window, cx));
    let held = item.id.clone();
    let place = format!("{}{agent}", bruh_core::crew::ASKS);
    let redo = item.changes.as_ref().is_some_and(|c| c.undone && !c.mixed && crate::room::code_changes(c).is_some()).then(|| (place.clone(), item.id.clone()));
    let foot = long(&item.text).then_some(last);
    let bar = bar(room, agent, Bar { id: item.id.clone(), mine: false, foot, text: action_text, author: name.clone(), model: item.model.clone(), redo }, cx);
    let model = if item.model.is_empty() { String::new() } else { model_name(client, &item.model) };
    let (bar, under) = if foot.is_some() { (None, bar) } else { (bar, None) };
    let header = div().relative().w_full().when(bar.is_some(), |d| d.pr(px(154.0)))
        .child(super::helpers::signed(mark, &name, model, Some(item.created).filter(|_| item.ran.is_none()), cx)).children(bar);
    // The same card as in a conversation: review, and undo that answer's code files.
    let changed = item.changes.as_ref().and_then(crate::room::code_changes).map(|c| room.changes_card(&place, &item.id, c, cx));
    response().id(SharedString::from(format!("agent-a{}", item.id))).on_hover(cx.listener(move |room, on: &bool, _, cx| hovered(room, &held, 0, *on, cx)))
        .child(header)
        .children(item.ran.as_ref().map(|r| ran(tf!("Corrí «{name}»", name = r.name), item.created, &l).px(px(0.0))))
        .when(!item.helpers.is_empty(), |d| d.child(super::helpers::chips(&item.helpers, cx)))
        .children(item.reply.as_ref().map(|r| div().w_full().flex().child(replies::piece(SharedString::from(format!("piece {}", item.id)), r.author.clone(), &r.text, l.ink, false))))
        .children(work)
        .children(sticker)
        .children(words)
        .children(replies::pills(&item, None, cx))
        .children(changed)
        .children(under)
        .into_any_element()
}

/// From its chat, the conversations it was called from, the last first; from its place in one, that conversation.
fn places(room: &Room, who: &str, cx: &mut Context<Room>) -> Option<AnyElement> {
    let visit = |room: &mut Room, talk: &str, window: &mut Window, cx: &mut Context<Room>| { room.show(Some(talk.to_owned()), window, cx); stage::open(room, stage::Page::Chat, window, cx); };
    if let Some(talk) = talk_of(who).map(str::to_owned) {
        let button = crate::sides::bare("agent-there", "message-circle", t!("Ir a la conversación"), false, cx).on_click(cx.listener(move |room, _, window, cx| visit(room, &talk, window, cx)));
        return Some(tip("tip agent-there", t!("Ir a la conversación")).edge(Edge::Trailing).below().child(button).into_any_element());
    }
    let mut all: Vec<(f64, String, String, String)> = room.desk.read(|s| s.crew.member(who).into_iter().flat_map(|m| &m.seats).filter_map(|t| {
        let (chat, last) = (s.chat(&t.talk)?, t.items.last()?);
        let run = s.crew.live.get(&seat(who, &t.talk));
        let title = if chat.title.trim().is_empty() { t!("Conversación nueva").to_owned() } else { chat.title.clone() };
        let state = run.map_or_else(|| super::rail::first_line(&last.text), |r| bruh_lang::tr(super::doing_word(r.activity())).to_owned());
        Some((run.map_or(last.created, |_| f64::MAX), t.talk.clone(), title, state))
    }).collect());
    if all.is_empty() { return None; }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.truncate(12);
    let me = cx.weak_entity();
    let face = crate::sides::bare("agent-places", "messages-square", t!("Sus conversaciones"), false, cx);
    let menu = menu::trigger("agent-places-menu", true, move |_, _| std::iter::once(menu::Entry::header(t!("Sus conversaciones"))).chain(all.iter().map(|(_, talk, title, state)| {
        let (me, talk) = (me.clone(), talk.clone());
        menu::Entry::row(title.clone(), move |window, cx| { let _ = me.update(cx, |room, cx| visit(room, &talk, window, cx)); }).note(state.clone()).icon("message-circle")
    })).collect(), face);
    Some(tip("tip agent-places", t!("Sus conversaciones")).edge(Edge::Trailing).below().child(menu).into_any_element())
}

fn head_of(room: &mut Room, who: &str, now: &Now, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let p = &now.profile;
    let tone = avatar::guise(p);
    let working = now.run.is_some();
    let detail = match (&now.run, &now.title) {
        // Its ring says that it is at work; where, nothing else does.
        (_, Some(title)) => tf!("En «{title}»", title = title),
        (Some(run), _) => bruh_lang::tr(super::doing_word(run.activity())).to_owned(),
        (None, None) => [if p.model.is_empty() { tf!("{client} · Automático", client = p.client.name()) } else { crate::typing::catalog::short(&p.model, p.client, &Default::default()) }, crate::typing::catalog::label(&p.effort).to_owned()].join(" · "),
    };
    let picture = avatar::lively(room, tone, if working { Mood::Thinking } else { Mood::Warm }, 40.0, Some(p.client), window, cx);
    let back = tip("tip agent-back", t!("Volver a Agentes")).edge(Edge::Leading).below().child(crate::sides::back("agent-back", t!("Volver a Agentes"), cx).on_click(cx.listener(|room, _, window, cx| go(room, At::List, window, cx))));
    let mut trailing: Vec<AnyElement> = vec![];
    if room.parts.crew.clearing {
        trailing.push(bits::button("agent-keep", t!("Cancelar"), l.ink, cx).on_click(cx.listener(|room, _, _, cx| { room.parts.crew.clearing = false; cx.notify(); })).into_any_element());
        let id = who.to_owned();
        trailing.push(super::form::destructive("agent-clear", t!("Borrar")).on_click(cx.listener(move |room, _, _, cx| { room.desk.clear_agent(&id); room.parts.crew.clearing = false; cx.notify(); })).into_any_element());
    } else {
        trailing.extend(places(room, who, cx));
        if !working && now.total > 0 {
            trailing.push(tip("tip agent-trash", t!("Borrar conversación")).edge(Edge::Trailing).below().child(crate::sides::bare("agent-trash", "trash", t!("Borrar conversación"), false, cx).on_click(cx.listener(|room, _, _, cx| { room.parts.crew.clearing = true; cx.notify(); }))).into_any_element());
        }
        let profile = p.clone();
        trailing.push(tip("tip agent-edit", t!("Editar agente")).edge(Edge::Trailing).below().child(crate::sides::bare("agent-edit", "sliders-horizontal", t!("Editar agente"), false, cx).on_click(cx.listener(move |room, _, window, cx| super::edit(room, profile.clone(), window, cx)))).into_any_element());
    }
    let (left, right) = super::margins(room, roomy);
    // Beside the list it was opened from there is nowhere else to go back to.
    let back = (!crate::sides::list_beside(room) && !crate::sides::trail::alone(room)).then(|| back.into_any_element());
    head(picture, p.name.clone(), detail, working.then(|| avatar::ink(tone, cx)), back, trailing, (left, right), cx)
}

/// The words of a page under its floating head fade as they go up behind it (`under`): two linear masks, one on the other,
/// so that they are barely there halfway up and whole at its foot, as the stops of Swift's.
pub fn under(list: impl IntoElement) -> Div {
    let band = |_: Bounds<Pixels>| (px(HEAD), px(0.0));
    crate::frost::fade_edges(crate::frost::fade_edges(list, band).size_full(), band).absolute().inset_0()
}

/// The face in a circle of glass, with its name and what it does in a plate under it. At work a ring goes round it.
pub fn badge(picture: AnyElement, name: impl IntoElement, detail: String, working: Option<Hsla>, cx: &App) -> Div {
    let l = Look::of(cx);
    let dark = l.paper.l < 0.5;
    let ring = working.map(|c| div().absolute().left(px(-3.0)).top(px(-3.0)).child(Spinner::new(c).sized(56.0, 1.8).track(l.ink.opacity(0.08))));
    let circle = div().relative().size(px(50.0)).rounded_full().flex().items_center().justify_center().child(crate::frost::liquid(25.0, dark)).child(div().relative().child(picture)).children(ring);
    // The plate is a drop over the foot of the circle: it blurs the words that go under it, so none is read through it.
    let plate = div().relative().mt(px(-7.0)).max_w_full().px(px(14.0)).py(px(5.0)).rounded_full().flex().flex_col().items_center().child(crate::frost::liquid(19.0, dark))
        .child(div().relative().max_w_full().truncate().text_size(px(12.5)).line_height(px(15.0)).font_weight(FontWeight::SEMIBOLD).child(name))
        .child(div().relative().max_w_full().truncate().text_size(px(10.5)).line_height(px(13.0)).text_color(l.soft).child(detail));
    div().max_w_full().flex().flex_col().items_center().child(circle).child(plate)
}
/// The floating head (`FloatingHead.swift`): the face in a circle, its name under it, and a button at each side.
#[allow(clippy::too_many_arguments)]
pub fn head(picture: AnyElement, name: String, detail: String, working: Option<Hsla>, leading: Option<AnyElement>, trailing: Vec<AnyElement>, margins: (f32, f32), cx: &App) -> AnyElement {
    div().relative().w_full().h(px(HEAD))
        .child(div().absolute().left_0().right_0().top_0().flex().flex_col().items_center().px(px(76.0)).child(badge(picture, name, detail, working, cx)))
        .children(leading.map(|b| div().absolute().top_0().left(px(margins.0)).h(px(34.0)).flex().items_center().child(b)))
        .child(div().absolute().top_0().right(px(margins.1)).h(px(34.0)).flex().items_center().gap(px(4.0)).children(trailing))
        .into_any_element()
}

pub(super) fn attach(room: &mut Room, id: &str, paths: Vec<std::path::PathBuf>, cx: &mut Context<Room>) {
    let files = room.parts.crew.files.entry(id.into()).or_default();
    for p in paths { let p = p.to_string_lossy().into_owned(); if !files.contains(&p) { files.push(p); } }
    cx.notify();
}
fn choose(room: &mut Room, id: String, cx: &mut Context<Room>) {
    let _ = room;
    let asked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(t!("Adjuntar").into()) });
    cx.spawn(async move |this, cx| if let Ok(Ok(Some(paths))) = asked.await { let _ = this.update(cx, |room, cx| attach(room, &id, paths, cx)); }).detach();
}

fn composer(room: &mut Room, who: &str, now: &Now, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let _ = window;
    let l = Look::of(cx);
    let Some(field) = room.parts.crew.fields().map(|f| f.message.clone()) else { return div().into_any_element() };
    let id = who.to_owned();
    let files = room.parts.crew.files.get(&id).cloned().unwrap_or_default();
    let running = now.run.is_some();
    let quote = room.parts.crew.cited.get(&id).cloned().map(|q| {
        let owner = id.clone();
        div().relative().child(replies::piece("agent-cited", q.name().to_owned(), &q.text, l.ink, false).max_w_full().pr(px(34.0)))
            .child(div().absolute().right(px(6.0)).top_0().bottom_0().flex().items_center().child(tip("tip agent-uncite", t!("Quitar la cita")).edge(Edge::Trailing)
                .child(tap("agent-uncite", move |p, _, _| div().size(px(20.0 * p.scale)).flex().items_center().justify_center().rounded(crate::look::corner::SMALL).bg(l.ink.opacity(0.08 * p.light)).child(glyph("x", 14.0 * p.scale, l.soft))).size(px(20.0))
                    .on_click(cx.listener(move |room, _, _, cx| { room.parts.crew.cited.remove(&owner); cx.notify(); })))))
    });
    let chips = (!files.is_empty()).then(|| {
        let owner = id.clone();
        tray::shelf(&files, move |room, n| {
            if let Some(all) = room.parts.crew.files.get_mut(&owner) && n < all.len() { all.remove(n); }
        }, cx)
    });
    let round = |key: &'static str, name: &'static str, ground: Hsla, ink: Hsla, side: f32| tap(key, move |p, _, _| {
        div().size(px(29.0 * p.scale)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(ground).child(glyph(name, side * p.scale, ink))
    }).size(px(29.0));
    let owner = id.clone();
    let clip = round("agent-clip", "paperclip", l.ink.opacity(0.08), l.ink, 18.0).on_click(cx.listener(move |room, _, _, cx| choose(room, owner.clone(), cx)));
    let halt = running.then(|| {
        let id = id.clone();
        tip("tip agent-stop", t!("Detener")).child(tap("agent-stop", move |p, _, _| div().size(px(29.0 * p.scale)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(rgb(0xff9f0a)).child(crate::typing::controls::sym("square-stop", 14.0 * p.scale, white()))).size(px(29.0)).on_click(cx.listener(move |room, _, _, cx| { room.desk.cancel_agent(&id); room.body.chimes.play(Chime::Stop); cx.notify(); })))
    });
    let send_words = if running && now.profile.client.steers() { t!("Añadir a la tarea") } else if running { t!("Poner en espera") } else { t!("Enviar") };
    let send_button = tip("tip agent-send", send_words).edge(Edge::Trailing).child(round("agent-send", "arrow-up", l.ink, l.paper, 18.0).on_click(cx.listener(|room, _, window, cx| send(room, window, cx))));
    let me = cx.entity().downgrade();
    let paste_owner = id.clone();
    let input = div().flex_1().min_w_0().min_h(px(29.0)).flex().flex_col().justify_center().text_size(px(14.0)).child(plain_area(&field).text_size(px(14.0)).on_paste(move |item, _, cx| {
        let owner = paste_owner.clone();
        tray::pasted(item, &me, move |room, paths, cx| attach(room, &owner, paths.to_vec(), cx), cx)
    }));
    div().w_full().p(px(7.0)).rounded(px(20.0)).bg(tint(l.paper, l.ink, 0.06)).border_1().border_color(l.ink.opacity(0.1)).flex().flex_col().gap(px(5.0))
        .children(super::gifs::picker(room, window, cx))
        .children(quote)
        .children(chips)
        .child(div().flex().items_end().gap(px(6.0)).child(tip("tip agent-clip", t!("Adjuntar archivos")).edge(Edge::Leading).child(clip)).child(super::gifs::button(room, cx)).child(super::access::button(room, who, &now.profile, cx)).child(input).children(halt).child(send_button))
        .into_any_element()
}

/// What had not been read when it was stopped goes back to its field.
pub fn recover(room: &mut Room, id: &str, all: Vec<bruh_core::hand::Extra>, window: &mut Window, cx: &mut Context<Room>) {
    let Some(field) = room.parts.crew.fields().map(|f| f.message.clone()) else { return };
    let (quote, words, files) = crate::room::unsaid(all);
    if let Some(q) = quote { room.parts.crew.cited.insert(id.into(), q); }
    room.parts.crew.files.entry(id.into()).or_default().extend(files);
    let old = field.read(cx).value().trim().to_owned();
    field.update(cx, |f, cx| { f.set_value([words, old].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n"), window, cx); f.focus(window, cx); });
    cx.notify();
}
pub fn send(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let At::Chat(id) = room.parts.crew.at.clone() else { return };
    let Some(field) = room.parts.crew.fields().map(|f| f.message.clone()) else { return };
    let text = field.read(cx).value().trim().to_string();
    let files = room.parts.crew.files.remove(&id).unwrap_or_default();
    let quote = room.parts.crew.cited.remove(&id);
    if text.is_empty() && files.is_empty() && quote.is_none() { return; }
    // A GIF in reply to a quote is the request itself. An empty quote would ask for an explanation.
    let text = match files.as_slice() {
        [file] if text.is_empty() && quote.is_some() => bruh_core::crew::gifs::attached(&room.desk.home, file).map_or(text, |g| g.caption()),
        _ => text,
    };
    let text = match quote { Some(q) => q.wrap(&text), None => text };
    room.parts.crew.picking = false;
    let working = room.desk.read(|s| s.crew.live.contains_key(&id));
    let workspace = room.of(|c| c.project.clone()).unwrap_or_else(|| room.new.project.clone());
    room.body.chimes.play(if working { Chime::Queue } else { Chime::Send });
    room.desk.agent_say(&id, &text, files, workspace);
    field.update(cx, |f, cx| f.set_value("", window, cx));
    cx.notify();
}

#[cfg(test)]
mod tests {
    use super::{long, reading};
    #[test]
    fn only_a_long_answer_has_its_actions_under_it() {
        assert!(!long("Hecho.") && !long(&"Una línea.\n".repeat(14)));
        assert!(long(&"Una línea.\n".repeat(15)) && long(&"palabra ".repeat(200)));
    }
    #[test]
    fn the_guide_knows_what_is_read_though_the_oldest_are_not_drawn() {
        let spots = [None, Some(110.0), Some(500.0), Some(900.0)];
        assert_eq!([0.0, 300.0, 400.0, 850.0].map(|y| reading(&spots, y, 110.0, false)), [1, 1, 2, 3]);
        assert_eq!((reading(&spots, 0.0, 110.0, true), reading(&spots, 0.0, 10.0, false), reading(&[None, None], 0.0, 110.0, false)), (3, 1, 1));
    }
}
