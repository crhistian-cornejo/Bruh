//! What is seen of the conversations that wait for others: the card while it waits, what each one left when it ended and who wrote a
//! message that is not of the user. How they wait is of `bruh_core::desk::wait`.
use crate::{feel::tap, look::*, room::Room, speech::tip::tip, threads::gist};
use bruh_core::{desk::Status, model::{Ended, Item, Linked, Role}};
use gpui::{prelude::*, *};

/// A button of a row of these cards: the ones of a line stand level.
fn act(key: String, words: &'static str, cx: &mut Context<Room>, then: impl Fn(&mut Room, &mut Window, &mut Context<Room>) + 'static) -> Button {
    button(SharedString::from(key), words, false, cx).frame(Frame { tall: 26.0, pad: 10.0, words: 12.0, ..Frame::REGULAR }).on_click(cx.listener(move |room, _, window, cx| { then(room, window, cx); room.remeasure(); cx.notify(); }))
}
fn card(ground: Hsla, edge: Hsla) -> Div { div().w_full().rounded(px(12.0)).bg(ground).border_1().border_color(edge).overflow_hidden().flex().flex_col() }
/// The words of a row: what it is and, under it, what there is to say of it.
fn words(title: String, under: Option<AnyElement>) -> Div {
    div().flex_1().min_w(px(150.0)).flex().flex_col().gap(px(1.0))
        .child(div().truncate().text_size(px(13.0)).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).child(title)).children(under)
}

/// Under the last answer, while it waits: at what each one is and what can be done about it.
pub fn waiting(room: &Room, chat: &str, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let all: Vec<Linked> = room.desk.read(|s| s.chat(chat).map(|c| c.awaits.iter().filter(|a| !a.skip).cloned().collect())).unwrap_or_default();
    if all.is_empty() { return None; }
    let l = Look::of(cx);
    let rows: Vec<AnyElement> = all.iter().enumerate().map(|(n, a)| {
        let key = format!("{chat} {}", a.id);
        let (steps, status) = room.desk.read(|s| (s.live.get(&a.id).map(|l| l.steps.clone()), s.status(&a.id)));
        let soft = |words: String| div().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(words).into_any_element();
        let halted = a.end == Some(Ended::Stopped);
        let (icon, title, under) = match a.end {
            Some(Ended::Stopped) => ("hand", tf!("«{name}» se detuvo sin terminar", name = a.title), Some(soft(t!("Decide si sigue o si continúas sin él.").into()))),
            Some(Ended::Well) => ("check", tf!("«{name}» terminó", name = a.title), None),
            Some(Ended::Badly) => ("circle-alert", tf!("«{name}» no pudo terminar", name = a.title), None),
            Some(Ended::Gone) => ("circle-alert", tf!("«{name}» ya no está", name = a.title), None),
            None => {
                let over = match status { Status::Waiting => Some(t!("Te necesita").to_owned()), Status::Working => None, _ => Some(t!("Tiene algo pendiente").to_owned()) };
                let line = match steps { Some(steps) if over.is_none() => crate::speech::ticker(&format!("wait {key}"), &steps, None, window, cx).0, _ => soft(over.unwrap_or_else(|| t!("Trabajando").into())) };
                ("clock", tf!("Espera a «{name}»", name = a.title), Some(line))
            }
        };
        let (here, id) = (chat.to_owned(), a.id.clone());
        let open = { let id = id.clone(); act(format!("wait-open {key}"), t!("Abrir"), cx, move |room, window, cx| room.show(Some(id.clone()), window, cx)) };
        let go = { let (here, id) = (here.clone(), id.clone()); act(format!("wait-go {key}"), if halted { t!("Seguir sin él") } else { t!("Seguir ya") }, cx, move |room, _, _| room.desk.go_without(&here, &id)) };
        let ask = halted.then(|| { let id = id.clone(); act(format!("wait-ask {key}"), t!("Pedirle que siga"), cx, move |room, _, _| room.desk.nudge(&id)) });
        let off = (!halted && a.end.is_none()).then(|| act(format!("wait-off {key}"), t!("No esperar"), cx, move |room, _, _| room.desk.drop_wait(&here, &id)));
        let gone = a.end == Some(Ended::Gone);
        div().w_full().px(px(12.0)).py(px(9.0)).flex().flex_wrap().items_center().gap_x(px(10.0)).gap_y(px(8.0)).when(n > 0, |d| d.border_t_1().border_color(l.ink.opacity(0.08)))
            .child(div().flex_1().min_w(px(180.0)).flex().items_center().gap(px(10.0)).child(glyph(icon, 16.0, l.ink)).child(words(title, under)))
            .child(div().flex().flex_none().flex_wrap().items_center().gap(px(6.0)).children(ask).when(!gone, |d| d.child(open)).when(a.end.is_none() || halted, |d| d.child(go)).children(off))
            .into_any_element()
    }).collect();
    Some(card(l.ink.opacity(0.03), l.ink.opacity(0.11)).children(rows).into_any_element())
}

/// Ownership cards for adopted threads: when this thread is claimed by a captain (local or remote), offers an immediate
/// local "Soltar" detach button; when this thread is a captain holding local threads, lists them with quick release.
pub fn claimed(room: &Room, chat: &str, cx: &mut Context<Room>) -> Option<AnyElement> {
    let (owner, owned): (Option<bruh_core::model::Claim>, Vec<(String, String)>) = room.desk.read(|s| {
        let owner = s.chat(chat).and_then(|c| c.claim.clone());
        let owned = s.claims_of(chat).map(|c| (c.id.clone(), c.title.clone())).collect();
        (owner, owned)
    });
    if owner.is_none() && owned.is_empty() {
        return None;
    }
    let l = Look::of(cx);
    let mut rows: Vec<AnyElement> = Vec::new();
    if let Some(cl) = owner {
        let title = if cl.peer.is_some() {
            let who = if !cl.peer_name.is_empty() { cl.peer_name.as_str() } else { t!("otro equipo") };
            let cap = if !cl.captain_title.is_empty() { cl.captain_title.as_str() } else { cl.captain.as_str() };
            tf!("Dirigido desde «{peer}» · «{cap}»", peer = who, cap = cap)
        } else {
            let cap = if !cl.captain_title.is_empty() { cl.captain_title.clone() } else { room.desk.read(|s| s.chat(&cl.captain).map(|c| c.title.clone())).unwrap_or_else(|| cl.captain.clone()) };
            tf!("Dirigido por «{name}»", name = cap)
        };
        let open = (cl.peer.is_none() && room.desk.read(|s| s.chat(&cl.captain).is_some())).then(|| {
            let cap = cl.captain.clone();
            act(format!("claim-open {chat} {cap}"), t!("Abrir"), cx, move |room, window, cx| room.show(Some(cap.clone()), window, cx))
        });
        let target = chat.to_owned();
        let detach = act(format!("claim-detach {chat}"), t!("Soltar"), cx, move |room, _, _| {
            let _ = room.desk.release_thread(&target, None);
        });
        rows.push(
            div().w_full().px(px(12.0)).py(px(9.0)).flex().flex_wrap().items_center().gap_x(px(10.0)).gap_y(px(8.0))
                .child(div().flex_1().min_w(px(180.0)).flex().items_center().gap(px(10.0)).child(glyph("link", 16.0, l.ink)).child(words(title, None)))
                .child(div().flex().flex_none().flex_wrap().items_center().gap(px(6.0)).children(open).child(detach))
                .into_any_element(),
        );
    }
    for (n, (id, name)) in owned.into_iter().enumerate() {
        let idx = if rows.is_empty() { n } else { n + 1 };
        let open_id = id.clone();
        let drop_id = id.clone();
        let open = act(format!("owned-open {chat} {id}"), t!("Abrir"), cx, move |room, window, cx| room.show(Some(open_id.clone()), window, cx));
        let drop = act(format!("owned-drop {chat} {id}"), t!("Soltar"), cx, move |room, _, _| {
            let _ = room.desk.release_thread(&drop_id, None);
        });
        rows.push(
            div().w_full().px(px(12.0)).py(px(9.0)).flex().flex_wrap().items_center().gap_x(px(10.0)).gap_y(px(8.0)).when(idx > 0, |d| d.border_t_1().border_color(l.ink.opacity(0.08)))
                .child(div().flex_1().min_w(px(180.0)).flex().items_center().gap(px(10.0)).child(glyph("git-branch", 16.0, l.ink)).child(words(tf!("Dirige «{name}»", name = name), None)))
                .child(div().flex().flex_none().flex_wrap().items_center().gap(px(6.0)).child(open).child(drop))
                .into_any_element(),
        );
    }
    Some(card(l.ink.opacity(0.03), l.ink.opacity(0.11)).children(rows).into_any_element())
}

/// In the place of the message that woke it: what each one left.
pub fn back(room: &Room, item: &Item, cx: &mut Context<Room>) -> Option<AnyElement> {
    let all: Vec<&Linked> = item.threads.iter().filter(|t| t.role == Role::Back).collect();
    if all.is_empty() { return None; }
    let l = Look::of(cx);
    Some(div().w_full().flex().flex_col().gap(px(8.0)).children(all.into_iter().map(|t| {
        let (icon, tone, title) = match t.end {
            Some(Ended::Well) => ("check", l.good, tf!("«{name}» terminó", name = t.title)),
            Some(Ended::Badly) => ("circle-alert", l.wait, tf!("«{name}» no pudo terminar", name = t.title)),
            Some(Ended::Gone) => ("circle-alert", l.wait, tf!("«{name}» ya no está", name = t.title)),
            _ => ("arrow-right", l.ink, tf!("Sigue sin esperar a «{name}»", name = t.title)),
        };
        let small = |words: String, ink: Hsla| div().text_size(px(12.0)).line_height(px(16.0)).text_color(ink).child(words);
        let files = (t.files > 0).then(|| div().flex().gap(px(6.0)).pt(px(2.0))
            .child(small(if t.files == 1 { t!("1 archivo").into() } else { tf!("{} archivos", t.files) }, l.soft))
            .when(t.added > 0, |d| d.child(small(format!("+{}", t.added), l.good))).when(t.removed > 0, |d| d.child(small(format!("−{}", t.removed), l.bad))));
        let said = gist(&t.report);
        let there = room.desk.read(|s| s.chat(&t.id).is_some());
        let id = t.id.clone();
        card(if t.end.is_some() { tone.opacity(0.10) } else { l.ink.opacity(0.03) }, tone.opacity(if t.end.is_some() { 0.26 } else { 0.11 })).child(div().px(px(12.0)).py(px(10.0)).flex().items_start().gap(px(10.0))
            .child(div().pt(px(1.0)).child(glyph(icon, 16.0, tone)))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(3.0))
                .child(div().text_size(px(13.0)).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).child(title))
                .when(!said.is_empty(), |d| d.child(div().text_size(px(13.0)).line_height(px(18.0)).line_clamp(3).text_ellipsis().child(said))).children(files))
            .when(there, |d| d.child(act(format!("back-open {} {}", item.id, t.id), t!("Abrir"), cx, move |room, window, cx| room.show(Some(id.clone()), window, cx)))))
    })).into_any_element())
}
/// The conversation that wrote this message, when it was not the user.
pub fn from(item: &Item) -> Option<&Linked> { item.threads.iter().find(|t| t.role == Role::From) }
/// Under the words of a message, the conversations that went with it.
pub fn chips(item: &Item, cx: &mut Context<Room>) -> Option<Div> {
    let all: Vec<&Linked> = item.threads.iter().filter(|t| matches!(t.role, Role::Read | Role::Wait | Role::From)).collect();
    if all.is_empty() { return None; }
    let l = Look::of(cx);
    Some(div().max_w_full().flex().flex_wrap().gap(px(5.0)).pt(px(2.0)).children(all.into_iter().map(|t| {
        let (id, name) = (t.id.clone(), crate::cards::files::middle(&t.title, 48));
        let key = format!("chip {} {}", item.id, t.id);
        let pill = tap(SharedString::from(key.clone()), move |p, _, _| div().h(px(24.0)).px(px(9.0)).flex().items_center().gap(px(5.0)).rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.07 + 0.05 * p.light)).text_size(px(12.5)).line_height(px(16.0)).font_weight(FontWeight::MEDIUM)
            .child(glyph("message-circle", 13.0, l.ink)).child(name.clone())).h(px(24.0)).on_click(cx.listener(move |room, _, window, cx| if room.desk.read(|s| s.chat(&id).is_some()) { room.show(Some(id.clone()), window, cx) }));
        tip(SharedString::from(format!("tip {key}")), t!("Abrir el hilo")).child(pill)
    })))
}

/// `waits others título|título`: conversations to name, the first one at work. `waits on título`, `waits stopped título`: this one waits
/// for it. `waits back título|lo que dejó`, `waits failed título|lo que dejó`: it ended and woke this one.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, cx: &mut Context<Room>) -> bool {
    use bruh_core::{desk::Live, model::{Chat, id, now}};
    if what != "waits" { return false; }
    let (what, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    let (title, said) = rest.split_once('|').unwrap_or((rest, ""));
    if what == "others" {
        room.desk.stand(|s| for (n, title) in rest.split('|').enumerate() {
            let one = Chat { id: id(), title: title.into(), updated: now() - 600.0 * n as f64, items: vec![Item::mine(title), Item::note("Listo.", false)], ..Chat::default() };
            if n == 0 { s.live.insert(one.id.clone(), Live::pretend("", vec![])); }
            s.chats.push(one);
        });
    } else if let (Some(chat), Some(other)) = (room.chat.clone(), room.desk.read(|s| s.chats.iter().find(|c| c.title == title).map(|c| c.id.clone()))) {
        let link = |role| Linked::new(&other, title, role);
        match what {
            "on" => room.desk.edit(&chat, |c| c.awaits.push(link(Role::Wait))),
            "stopped" => room.desk.edit(&chat, |c| c.awaits = vec![Linked { end: Some(Ended::Stopped), ..link(Role::Wait) }]),
            _ => room.desk.edit(&chat, |c| {
                c.awaits.clear();
                let (end, files) = if what == "failed" { (Ended::Badly, 0) } else { (Ended::Well, 3) };
                c.items.push(Item { auto: true, threads: vec![Linked { end: Some(end), report: said.into(), files, added: files * 24, removed: files * 6, ..link(Role::Back) }], ..Item::mine("Sigue.") });
                c.items.push(Item::note("Las 42 pruebas pasan con el cambio nuevo.", false));
            }),
        }
    }
    room.remeasure();
    cx.notify();
    true
}
