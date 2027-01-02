//! The summary of a pull request: where it stands, one thing in each row, what it says, its checks and what was said of it.
use super::*;
use crate::{sides::list::ago, speech::brand};
use bruh_core::{model::{Mending, now}, pulls::{Checks, Said, State as Life}};
use gpui_component::text::TextView;

pub(super) fn web(url: &str) -> bool { url.starts_with("https://") || url.starts_with("http://") }
/// What others wrote: only links of the web open from it, and nothing is fetched by drawing it.
fn prose(id: impl Into<ElementId>, words: &str) -> Div {
    div().w_full().min_w_0().overflow_hidden().text_size(text::BODY).line_height(px(19.0))
        .child(TextView::markdown(id, core::readable(words)).selectable(true).on_link_click(|url, _, window, cx| if web(url) { links::follow(url, window, cx) }))
}

/// A frame for what someone says.
pub(super) fn card(cx: &App) -> Div {
    let l = Look::of(cx);
    div().w_full().flex().flex_col().gap(px(12.0)).p(px(12.0)).rounded(px(10.0)).bg(ground(&l)).border_1().border_color(l.ink.opacity(0.11)).when(l.paper.l >= 0.5, |d| d.shadow(vec![crate::look::shadow(0.05, 3.0, 1.0)]))
}
/// Who said something, when and what.
pub(super) fn said(id: String, s: &Said, cx: &mut App) -> Div {
    let l = Look::of(cx);
    let verdict = match s.verdict { "approved" => Some(("circle-check", l.good, t!("aprobó"))), "changes" => Some(("circle-alert", l.wait, t!("pide cambios"))), "dismissed" => Some(("circle-x", l.soft, t!("revisión descartada"))), _ => None };
    div().w_full().flex().flex_col().gap(px(6.0))
        .child(div().flex().flex_wrap().items_center().gap_x(px(7.0)).text_size(text::BODY).line_height(px(20.0))
            .child(face(&s.author, &s.picture, 20.0, cx))
            .child(div().flex().flex_wrap().gap_x(px(4.0)).child(div().font_weight(FontWeight::SEMIBOLD).child(s.author.clone())).children(verdict.map(|v| v.2)))
            .child(div().text_size(text::NOTE).text_color(l.soft).child(ago(s.at, now())))
            .children(verdict.map(|(icon, ink, _)| glyph(icon, 15.0, ink))))
        .when(!s.body.trim().is_empty(), |d| d.child(prose(SharedString::from(id), &s.body)))
}

/// One thing about it: what it is at the left, always in the same place, and how it is at the right.
fn fact(icon: &'static str, name: &'static str, value: impl IntoElement, cx: &App) -> Stateful<Div> {
    let l = Look::of(cx);
    div().id(SharedString::from(format!("fact {name}"))).w_full().flex().items_start().gap(px(10.0)).py(px(6.0)).text_size(text::BODY).line_height(px(20.0))
        .child(div().w(px(128.0)).flex_none().h(px(20.0)).flex().items_center().gap(px(8.0)).text_color(l.soft).child(glyph(icon, 15.0, l.soft)).child(div().min_w_0().truncate().child(name)))
        .child(div().flex_1().min_w_0().child(value))
}
fn with(icon: &'static str, ink: Hsla, words: impl Into<SharedString>) -> Div {
    div().w_full().min_w_0().flex().items_center().gap(px(7.0)).child(glyph(icon, 15.0, ink)).child(div().min_w_0().truncate().child(words.into()))
}
/// How the checks went, all in one line: what fails goes first.
fn tally(d: &Detail, l: &Look) -> (&'static str, Hsla, String) {
    let count = |state: Checks| d.checks.iter().filter(|c| c.state == state).count();
    let (failed, running, passed) = (count(Checks::Failed), count(Checks::Running), count(Checks::Ok));
    let mut all = Vec::new();
    match failed { 0 => {} 1 => all.push(t!("1 falla").to_owned()), n => all.push(tf!("{n} fallan", n = n)) }
    if running > 0 { all.push(tf!("{n} en marcha", n = running)); }
    match passed { 0 => {} 1 => all.push(t!("1 pasa").to_owned()), n => all.push(tf!("{n} pasan", n = n)) }
    let (icon, ink) = if failed > 0 { ("x", l.bad) } else if running > 0 { ("clock", l.wait) } else { ("check", l.good) };
    (icon, ink, all.join(" · "))
}
/// The conversation it came out of, when it is not the one in front.
fn thread(room: &Room, d: &Detail) -> Option<(String, String)> {
    room.desk.read(|s| s.chats.iter().find(|c| c.ship.pull["url"].as_str() == Some(&d.pull.url)).map(|c| (c.id.clone(), c.title.clone())))
        .filter(|c| room.parts.sides.agent.is_some() || room.parts.stage.page == Page::Pulls || room.chat.as_ref() != Some(&c.0))
}
fn facts(room: &Room, d: &Detail, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let p = &d.pull;
    let mut all = div().w_full().flex().flex_col();
    let (icon, ink) = sign(p, &l);
    let state = match p.state { Life::Merged => t!("Fusionada"), Life::Closed => t!("Cerrada"), Life::Open if p.draft => t!("Borrador"), Life::Open if p.review == core::Decision::Approved => t!("Aprobada"), Life::Open => t!("Lista para revisar") };
    all = all.child(fact("git-pull-request", t!("Estado"), with(icon, ink, state), cx));
    if p.conflict && p.state == Life::Open { all = all.child(fact("triangle-alert", t!("Conflictos"), with("triangle-alert", l.wait, tf!("Choca con {base}", base = p.base)), cx)); }
    if !d.checks.is_empty() { let (icon, ink, words) = tally(d, &l); all = all.child(fact("circle-check", t!("Comprobaciones"), with(icon, ink, words), cx)); }
    all = all.child(fact("git-branch", t!("Rama"), div().w_full().flex().flex_wrap().items_center().gap_x(px(8.0))
        .child(div().min_w_0().max_w(relative(1.0)).flex().items_center().gap(px(6.0)).child(div().min_w_0().truncate().child(p.branch.clone())).child(glyph("chevron.right", 9.0, l.soft)).child(div().flex_none().max_w(px(120.0)).truncate().child(p.base.clone())))
        .child(div().flex_none().flex().gap(px(7.0)).child(div().text_color(crate::coding::inks(&l).0).child(format!("+{}", p.added))).child(div().text_color(crate::coding::inks(&l).1).child(format!("−{}", p.removed)))), cx));
    // Who said something and has the last word, each once.
    let mut who: Vec<&Said> = Vec::new();
    for r in &d.reviews { if r.verdict.is_empty() && who.iter().any(|w| w.author == r.author) { continue; } who.retain(|w| w.author != r.author); who.push(r); }
    let people = if who.is_empty() { div().text_color(l.soft).child(t!("Nadie todavía")) } else {
        div().flex().flex_wrap().gap_x(px(12.0)).children(who.into_iter().map(|r| div().flex().items_center().gap(px(6.0)).child(face(&r.author, &r.picture, 18.0, cx)).child(r.author.clone())
            .children(match r.verdict { "approved" => Some(glyph("check", 13.0, l.good)), "changes" => Some(glyph("circle-alert", 14.0, l.wait)), _ => None })))
    };
    all = all.child(fact("users", t!("Revisores"), people, cx));
    if !p.labels.is_empty() {
        all = all.child(fact("tag", t!("Etiquetas"), div().flex().flex_wrap().gap_x(px(12.0)).children(p.labels.iter().map(|one| div().flex().items_center().gap(px(6.0))
            .child(div().size(px(7.0)).flex_none().rounded_full().bg(one.color.map_or(l.soft, |c| gpui::rgb(c).into()))).child(one.name.clone()))), cx));
    }
    if let Some((id, title)) = thread(room, d) {
        let ring = l.ink.opacity(0.14);
        all = all.child(press(fact("message-square", t!("Hilo"), div().w_full().flex().items_center().gap(px(5.0)).child(div().min_w_0().truncate().child(title.clone())).child(glyph("chevron.right", 9.0, l.soft)), cx))
            .rounded(corner::SMALL).focusable().tab_stop(true).aria_label(tf!("Abrir {name}", name = title)).focus_visible(move |s| s.bg(ring))
            .on_click(cx.listener(move |room, _, window, cx| { room.show(Some(id.clone()), window, cx); })));
    }
    all
}

/// The head of a part, which folds it. `end` is what is said at its right.
fn part(room: &Room, key: &'static str, name: &'static str, end: Option<AnyElement>, body: impl FnOnce() -> Div, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let shut = room.parts.pulls.shut.contains(key);
    let ring = l.ink.opacity(0.14);
    let head = div().w_full().min_h(px(24.0)).flex().items_center().gap(px(8.0)).text_size(text::BODY).text_color(l.soft)
        .child(press(div().id(SharedString::from(format!("part {key}")))).focusable().tab_stop(true).aria_label(name).aria_expanded(!shut).flex().items_center().gap(px(6.0)).rounded(corner::SMALL).font_weight(FontWeight::MEDIUM).focus_visible(move |s| s.bg(ring))
            .child(name).child(Chevron::new(format!("p{key}"), !shut).size(8.0).ink(l.soft))
            .on_click(cx.listener(move |room, _, _, cx| { let s = &mut room.parts.pulls.shut; if !s.remove(key) { s.insert(key.to_owned()); } cx.notify(); })))
        .child(div().flex_1()).children(end);
    div().w_full().flex().flex_col().gap(px(6.0)).child(head).when(!shut, |d| d.child(body()))
}
fn checks(d: &Detail, cx: &App) -> Div {
    let l = Look::of(cx);
    // What fails goes first.
    let mut order: Vec<usize> = (0..d.checks.len()).collect();
    order.sort_by_key(|i| match d.checks[*i].state { Checks::Failed => 0, Checks::Running => 1, _ => 2 });
    div().w_full().flex().flex_col().children(order.into_iter().map(|i| {
        let c = &d.checks[i];
        let (icon, ink, words) = match c.state { Checks::Failed => ("x", l.bad, t!("Falla")), Checks::Running => ("clock", l.wait, t!("En marcha")), _ => ("check", l.good, t!("Pasa")) };
        let url = c.url.clone();
        let (ring, over) = (l.ink.opacity(0.14), l.ink.opacity(0.045));
        div().id(("check", i)).mx(px(-6.0)).min_h(px(30.0)).flex().items_center().gap(px(9.0)).px(px(6.0)).py(px(4.0)).rounded(corner::SMALL).text_size(text::BODY).line_height(px(18.0))
            .aria_label(format!("{}: {words}", c.name))
            .child(glyph(icon, 15.0, ink)).child(div().flex_1().min_w_0().line_clamp(2).child(c.name.clone()))
            .when(web(&url), |d| d.cursor_pointer().focusable().tab_stop(true).hover(move |s| s.bg(over)).focus_visible(move |s| s.bg(ring))
                .child(glyph("arrow-up-right", 14.0, l.soft)).on_click(move |_, _, cx| cx.open_url(&url)))
    }))
}
/// What is still to be settled, as it is found: what was asked and where. The whole of it is in the lines.
fn pending(d: &Detail, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    div().w_full().flex().flex_col().gap(px(2.0)).children(d.threads.iter().enumerate().map(|(i, t)| {
        let first = t.said.first();
        let words = first.map(|s| core::readable(&s.body).lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().to_owned()).unwrap_or_default();
        let place = match t.line { Some(line) => tf!("{path} · Línea {line}", path = t.path, line = line), None => t.path.clone() };
        let (ring, over) = (l.ink.opacity(0.14), l.ink.opacity(0.045));
        press(div().id(("pending", i))).mx(px(-6.0)).px(px(6.0)).py(px(5.0)).rounded(corner::SMALL).flex().flex_col().gap(px(1.0)).focusable().tab_stop(true).aria_label(words.clone()).hover(move |s| s.bg(over)).focus_visible(move |s| s.bg(ring))
            .child(div().text_size(text::BODY).line_height(px(18.0)).line_clamp(2).child(words))
            .child(div().flex().items_center().gap(px(5.0)).text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(brand::badge(&t.path, 13.0, cx)).child(div().min_w_0().truncate().child(place))
                .children(first.map(|s| div().flex_none().child(format!("· {}", s.author)))).when(t.outdated, |d| d.child(div().flex_none().child(format!("· {}", t!("código anterior"))))))
            .on_click(cx.listener(|room, _, _, cx| turn(room, Tab::Changes, cx)))
    }))
}
fn activity(room: &Room, key: &str, d: &Detail, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let talk = room.parts.pulls.talk;
    let mut all: Vec<&Said> = Vec::new();
    if talk != Talk::Comments { all.extend(&d.reviews); }
    if talk != Talk::Reviews { all.extend(&d.comments); }
    all.sort_by(|a, b| a.at.total_cmp(&b.at));
    let ring = l.ink.opacity(0.2);
    div().w_full().flex().flex_col().gap(px(10.0))
        .child(div().flex().items_center().gap(px(8.0)).text_size(text::BODY).line_height(px(18.0)).text_color(l.soft).child(glyph("git-pull-request", 14.0, l.soft))
            .child(div().min_w_0().truncate().child(tf!("La abrió {name}", name = d.pull.author))).child(div().flex_none().text_size(text::NOTE).child(ago(d.created, now()))))
        .children(all.into_iter().enumerate().map(|(i, s)| card(cx).child(said(format!("{key} said {talk:?} {i}"), s, cx))))
        // It is written at the foot, where it is said that it goes out with the name of the user.
        .child(press(div().id("pull-comment")).focusable().tab_stop(true).aria_label(t!("Comentar")).w_full().h(px(40.0)).px(px(12.0)).flex().items_center().rounded(crate::look::corner::ROW).bg(ground(&l)).border_1().border_color(l.ink.opacity(0.11))
            .hover(move |s| s.border_color(ring)).focus_visible(move |s| s.border_color(ring)).text_size(text::BODY).text_color(l.soft).child(t!("Escribe un comentario…"))
            .on_click(cx.listener(|room, _, window, cx| ask(room, Kind::Comment, window, cx))))
}
/// Whoever is asked first is an agent: one button for the usual, and beside it the other thing it does.
fn helper(d: &Detail, cx: &mut Context<Room>) -> Div {
    let open = d.pull.state == Life::Open;
    div().w_full().flex().gap(px(6.0))
        .child(button("pull-agent-review", "eye", t!("Revisar con un agente"), false, cx).on_click(cx.listener(|room, _, window, cx| hand_over(room, false, window, cx))))
        .when(open, |row| row.child(button("pull-agent-fix", "wrench", t!("Corregir"), false, cx).aria_label(t!("Corregir con un agente")).on_click(cx.listener(|room, _, window, cx| hand_over(room, true, window, cx)))))
}

/// The conversation that takes care of it by itself, and what it has been doing. Only with one of Bruh's behind: it needs its copy of the project.
fn autofix(room: &Room, d: &Detail, cx: &mut Context<Room>) -> Option<Div> {
    if d.pull.state != Life::Open { return None; }
    let (id, ship, busy) = room.desk.read(|s| s.chats.iter().find(|c| c.ship.pull["url"].as_str() == Some(&d.pull.url)).map(|c| (c.id.clone(), c.ship.clone(), s.live.contains_key(&c.id) && c.ship.fix)))?;
    let l = Look::of(cx);
    let on = ship.fix;
    let switch = Switch::new("pull-autofix", on).small(cx).on_change(cx.listener(move |room, on: &bool, _, cx| { room.desk.autofix(&id, *on); cx.notify(); }));
    let head = div().w_full().flex().items_center().gap(px(10.0)).child(glyph("wrench", 15.0, l.ink))
        .child(div().flex_1().min_w_0().flex().flex_col()
            .child(div().text_size(text::BODY).line_height(px(18.0)).font_weight(FontWeight::MEDIUM).child(t!("Corregir automáticamente")))
            .child(div().text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(t!("Lo que falla, lo que piden y los conflictos. Sube los cambios a esta rama."))))
        .children(busy.then(|| bruh_ui::components::Spinner::new(l.soft))).child(switch);
    // It was ready for a commit: with another, or with something that broke since, it no longer is.
    let ready = on && !ship.ready.is_empty() && ship.ready == d.head && !d.pull.conflict && !matches!(d.pull.checks, Checks::Failed | Checks::Running);
    let last_ready = ship.log.last().is_some_and(|m| m.what == Mending::Ready);
    let steps: Vec<Div> = ship.log.iter().rev().skip(usize::from(last_ready)).take(6).collect::<Vec<_>>().into_iter().rev().map(|m| {
        let (icon, ink, words) = match m.what {
            Mending::Failed => ("x", l.bad, tf!("Falla {names}", names = m.about)), Mending::Asked => ("message-square", l.soft, tf!("{names} pide cambios", names = m.about)),
            Mending::Conflict => ("triangle-alert", l.wait, tf!("Choca con {base}", base = m.about)), Mending::Fixed if m.about.is_empty() => ("check", l.good, t!("Subido").to_owned()),
            Mending::Fixed => ("check", l.good, tf!("Corregido: {names}", names = m.about)), Mending::Ready => ("circle-check", l.good, t!("Lista para fusionar").to_owned()), Mending::Stopped => ("circle-alert", l.wait, m.about.clone()),
        };
        div().w_full().flex().items_start().gap(px(9.0)).text_size(text::BODY).line_height(px(18.0)).child(div().h(px(18.0)).flex_none().flex().items_center().child(glyph(icon, 14.0, ink)))
            .child(div().flex_1().min_w_0().child(words))
            // What it cost, beside what it did.
            .when(m.tokens > 0, |d| d.child(div().flex_none().text_size(text::NOTE).text_color(l.soft).child(tf!("{n} tokens", n = bruh_system::usage::short(m.tokens as i64)))))
            .child(kit::figures(div()).w(px(kit::WHEN)).flex_none().text_right().text_size(text::NOTE).text_color(l.soft).child(ago(m.at, now())))
    }).collect();
    let waits = (on && !busy && !ready && !ship.waits.is_empty()).then(|| div().w_full().flex().items_start().gap(px(9.0)).text_size(text::BODY).line_height(px(18.0)).text_color(l.soft)
        .child(div().h(px(18.0)).flex_none().flex().items_center().child(glyph("hourglass", 14.0, l.soft))).child(div().flex_1().min_w_0().child(ship.waits.clone())));
    let done = ready.then(|| div().w_full().h(px(36.0)).px(px(11.0)).flex().items_center().gap(px(8.0)).rounded(EDGE).bg(l.good.opacity(0.13)).text_size(text::BODY).font_weight(FontWeight::MEDIUM)
        .child(glyph("circle-check", 16.0, l.good)).child(t!("Lista para fusionar")));
    Some(card(cx).gap(px(10.0)).child(head).when(!steps.is_empty(), |d| d.child(div().w_full().pt(px(10.0)).border_t_1().border_color(l.ink.opacity(0.08)).flex().flex_col().gap(px(7.0)).children(steps))).children(waits).children(done))
}

pub(super) fn parts(room: &Room, at: &At, d: &Detail, cx: &mut Context<Room>) -> Vec<Div> {
    let l = Look::of(cx);
    let key = format!("pull {} {}", at.0.slug(), at.1);
    let mut all = vec![facts(room, d, cx)];
    all.push(if core::readable(&d.body).is_empty() { div().text_size(text::BODY).text_color(l.soft).child(t!("Sin descripción.")) } else { prose(SharedString::from(format!("{key} body")), &d.body) });
    all.extend(autofix(room, d, cx));
    if !d.checks.is_empty() {
        let (words, body) = (tally(d, &l).2, checks(d, cx));
        all.push(part(room, "checks", t!("Comprobaciones"), Some(div().flex_none().child(words).into_any_element()), || body, cx));
    }
    let asks = helper(d, cx);
    if d.threads.is_empty() { all.push(asks); } else {
        let body = pending(d, cx);
        all.push(part(room, "pending", t!("Sin resolver"), Some(div().flex_none().child(d.threads.len().to_string()).into_any_element()), || div().w_full().flex().flex_col().gap(px(10.0)).child(body).child(asks), cx));
    }
    let talk = room.parts.pulls.talk;
    let which = choices(vec![("talk-all".into(), t!("Todo").into(), talk == Talk::All), ("talk-comments".into(), t!("Comentarios").into(), talk == Talk::Comments), ("talk-reviews".into(), t!("Revisiones").into(), talk == Talk::Reviews)], false, cx, |room, i, cx| {
        room.parts.pulls.talk = [Talk::All, Talk::Comments, Talk::Reviews][i];
        cx.notify();
    });
    let body = activity(room, &key, d, cx);
    all.push(part(room, "activity", t!("Actividad"), Some(which.into_any_element()), || body, cx));
    all
}
