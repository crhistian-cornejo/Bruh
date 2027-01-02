//! What the agents do on their own, as `AutomationSettings.swift`. The list with its form has a page of its own in the bar (`page`); the
//! settings keep where they send what they find and what happens with nobody at the computer. The phone is a page of the settings too.
mod calendar;
mod editor;
mod form;
pub mod page;
pub(super) mod phone;
mod places;
mod schedule;
mod wheel;

use super::{kit, *};
use crate::{speech::tip::{Edge, tip}, typing::menu::{self, Entry}};
use bruh_core::routine::{Routine, Way, cloud};
use bruh_figure::Mood;
use chrono::{Datelike, Local, TimeZone, Timelike};

pub use form::Form;
pub use places::Places;

/// What the page remembers while it is in front.
#[derive(Default)]
pub struct Auto {
    /// The one being asked about before it goes.
    pub removing: Option<String>,
    /// The one open in its form.
    pub form: Option<Form>,
    /// Which of them are seen, and the search while it is open.
    pub tab: Tab,
    pub search: Option<Entity<InputState>>,
    pub places: Places,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Tab { #[default] All, Timed, Events }
impl Tab {
    pub const ALL: [Tab; 3] = [Tab::All, Tab::Timed, Tab::Events];
    pub fn title(self) -> &'static str { match self { Tab::All => t!("Todas"), Tab::Timed => t!("Con horario"), Tab::Events => t!("Por evento") } }
    fn takes(self, one: &Routine) -> bool { match self { Tab::All => true, Tab::Timed => one.timed(), Tab::Events => !one.timed() } }
}

/// Aggregated snapshot of automation state fetched in a single `Desk::read` pass.
struct AutoSnapshot {
    approvals: Vec<bruh_core::model::Approval>,
    has_agents: bool,
    rows: Vec<RoutineRow>,
}

struct RoutineRow {
    routine: Routine,
    member: Option<(String, usize, bruh_core::model::Client)>,
    working: bool,
    syncing: bool,
}

impl Room {
    pub(super) fn automations(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        self.look_around(cx);
        let mut out = vec![self.scheduled_row(cx)];
        out.extend(self.places(window, cx));
        out
    }
    /// They are made and looked after in a page of their own: from here, one press away and not twice.
    fn scheduled_row(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (all, on) = self.desk.read(|s| (s.routines.len(), s.routines.iter().filter(|r| r.on).count()));
        let note = match (all, on) { (0, _) => t!("Todavía no hay ninguna").to_owned(), (_, 1) => t!("1 activa").into(), _ => tf!("{n} activas", n = on) };
        let go = kit::button("see-routines", t!("Ver"), false, cx).on_click(cx.listener(|room, _, window, cx| page::visit(room, window, cx))).into_any_element();
        kit::group("", None, vec![kit::row(t!("Programadas"), note, None, Some(go), self.lit("Programadas"), cx)], "", cx).into_any_element()
    }
    /// The list, or the form in its place.
    fn scheduled(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let form_open = self.parts.sides.nav.auto.form.is_some();
        let snap = self.desk.read(|s| {
            let approvals: Vec<_> = s.approvals.iter().filter(|a| a.chat == cloud::CARD).cloned().collect();
            if form_open {
                return AutoSnapshot { approvals, has_agents: false, rows: Vec::new() };
            }
            let has_agents = !s.crew.members.is_empty();
            let running = s.running_routines();
            let syncing = s.syncing_routines();
            let members: std::collections::HashMap<&str, (&str, usize, bruh_core::model::Client)> = s
                .crew
                .members
                .iter()
                .map(|m| (m.profile.id.as_str(), (m.profile.name.as_str(), crate::crew::avatar::guise(&m.profile), m.profile.client)))
                .collect();
            let rows = s
                .routines
                .iter()
                .map(|r| RoutineRow {
                    member: members.get(r.agent.as_str()).map(|(n, g, c)| ((*n).to_owned(), *g, *c)),
                    working: running.contains(&r.id),
                    syncing: syncing.contains(&r.id),
                    routine: r.clone(),
                })
                .collect();
            AutoSnapshot { approvals, has_agents, rows }
        });
        let mut out = vec![];
        // The chat, where these are answered, is not in sight from here.
        for a in &snap.approvals {
            out.push(self.asks(a, window, cx));
        }
        // Making one is one thing to do: the rest of the page waits until it ends.
        if form_open { out.extend(self.routine_form(window, cx)); return out; }
        if crate::interface::new() {
            if snap.rows.is_empty() { out.push(self.blank(snap.has_agents, window, cx)); return out; }
            let (tab, asked) = { let auto = &self.parts.sides.nav.auto; (auto.tab, auto.search.as_ref().map(|f| bruh_core::crew::key(&f.read(cx).value())).unwrap_or_default()) };
            let seen: Vec<&RoutineRow> = snap.rows.iter().filter(|r| tab.takes(&r.routine) && (asked.is_empty() || bruh_core::crew::key(&format!("{} {} {}", r.routine.title(), r.routine.prompt, r.member.as_ref().map_or("", |m| &m.0))).contains(&asked))).collect();
            if seen.is_empty() { out.push(kit::empty(if asked.is_empty() { "calendar-clock" } else { "search" }, if asked.is_empty() { t!("Ninguna de este tipo") } else { t!("Sin coincidencias") }, "", cx)); return out; }
            let last = seen.len();
            let rows = seen.into_iter().enumerate().map(|(n, row)| self.routine_row(n, n + 1 == last, row, window, cx)).collect();
            out.push(kit::group("", None, rows, t!("Con acceso total: no se paran a pedirte permiso."), cx).into_any_element());
            return out;
        }
        let total = snap.rows.len();
        let mut rows: Vec<AnyElement> = snap.rows.iter().enumerate().map(|(n, row)| self.routine_row(n, n + 1 == total, row, window, cx)).collect();
        let agents = snap.has_agents;
        if !agents && rows.is_empty() {
            let make = kit::button("new-agent", t!("Crear un agente"), false, cx).on_click(cx.listener(|room, _, window, cx| room.create_agent(window, cx))).into_any_element();
            rows.push(kit::row(t!("Primero, un agente"), t!("Hace el trabajo a la hora que elijas."), None, Some(make), self.lit("Programadas"), cx));
        } else if rows.is_empty() {
            rows.extend((0..form::FIRST).map(|n| self.idea_row(n, cx)));
        }
        let new = agents.then(|| kit::strong("new-routine", t!("Nueva"), cx).on_click(cx.listener(|room, _, window, cx| room.open_form(None, window, cx))).into_any_element());
        let title = if agents && total == 0 { t!("Ideas para empezar") } else { t!("Programadas") };
        out.push(kit::group(title, new, rows, if total > 0 { t!("Con acceso total: no se paran a pedirte permiso.") } else { "" }, cx).into_any_element());
        out
    }

    /// With none yet, the whole page: the cat asleep, the button that makes the first one and some already written.
    fn blank(&mut self, agents: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let low = crate::scenery::cloth::low(window);
        let make = if agents { kit::button("new-routine", t!("Nueva automatización"), false, cx).on_click(cx.listener(|room, _, window, cx| room.open_form(None, window, cx))) }
            else { kit::button("new-agent", t!("Crear un agente"), false, cx).on_click(cx.listener(|room, _, window, cx| room.create_agent(window, cx))) };
        let top = div().pt(px(if low { 8.0 } else { 44.0 })).flex().flex_col().items_center().gap(px(14.0))
            .child(crate::scenery::Scene::Sleep.draw(if low { 130.0 } else { 190.0 }, l.ink))
            .child(div().flex().flex_col().items_center().gap(px(4.0)).child(div().text_size(text::LEAD).line_height(px(18.0)).text_color(l.soft).child(t!("Aún no hay automatizaciones")))
                .when(!agents, |d| d.child(div().text_size(text::NOTE).line_height(px(16.0)).text_color(l.faint).child(t!("Las hace un agente a la hora que elijas.")))))
            .child(make);
        let rows = (0..form::IDEAS.len()).map(|n| {
            let idea = &form::IDEAS[n];
            let sign = if idea.logo.is_empty() { glyph(idea.symbol, 18.0, l.ink).into_any_element() } else { crate::links::loose(idea.logo, 18.0, &l).into_any_element() };
            let when = form::idea(n).summary();
            crate::feel::stir(("template", n), div().id(("template", n)).w_full().px(px(10.0)).flex().items_center().gap(px(12.0)).rounded(corner::ROW).cursor_pointer().hover(|s| s.bg(l.ink.opacity(0.04))).active(|s| s.bg(l.ink.opacity(0.07)))
                .child(div().w(px(20.0)).flex_none().flex().justify_center().child(sign))
                // The line is of the words, as in a list: what lights covers the whole row.
                .child(div().flex_1().min_w_0().py(px(10.0)).flex().items_center().gap(px(12.0)).when(n > 0, |d| d.border_t_1().border_color(l.ink.opacity(0.07)))
                    .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0))
                        .child(div().truncate().text_size(text::BODY).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).child(bruh_lang::tr(idea.name)))
                        .child(div().w_full().min_w_0().flex().text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(bruh_ui::components::fading(bruh_lang::tr(idea.prompt)))))
                    .child(div().flex_none().text_size(text::SMALL).text_color(l.faint).child(when)))
                .on_click(cx.listener(move |room, _, window, cx| {
                    let one = form::idea(n);
                    // One with an hour is the work of an agent: with none, that is what is made first.
                    if one.timed() && room.desk.read(|s| s.crew.members.is_empty()) { room.create_agent(window, cx) } else { room.open_form(Some(one), window, cx) }
                })))
        }).collect::<Vec<_>>();
        div().w_full().flex().flex_col().gap(px(if low { 16.0 } else { 30.0 })).child(top)
            .child(div().w_full().max_w(px(520.0)).mx_auto().flex().flex_col()
                .child(div().px(px(10.0)).pb(px(4.0)).text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(t!("Plantillas"))).children(rows))
            .into_any_element()
    }
    /// With none yet: one already written, to change or to keep as it is.
    fn idea_row(&mut self, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let idea = &form::IDEAS[n];
        let words = line_words(bruh_lang::tr(idea.name).into(), form::idea(n).summary(), None, l.ink, &l);
        shell(("idea", n), n == 0, n + 1 == form::FIRST, self.lit("Programadas") && n == 0, cx).cursor_pointer().active(|s| s.bg(l.ink.opacity(0.07)))
            .child(seat().child(glyph(idea.symbol, 20.0, l.ink))).child(words).child(glyph("plus", 16.0, l.soft))
            .on_click(cx.listener(move |room, _, window, cx| room.open_form(Some(form::idea(n)), window, cx))).into_any_element()
    }

    /// Who, what and when at a glance, and how long until the next one. The rest is inside: the whole row opens it.
    fn routine_row(&mut self, n: usize, last: bool, row: &RoutineRow, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let one = &row.routine;
        let id = one.id.clone();
        if self.parts.sides.nav.auto.removing.as_ref() == Some(&one.id) {
            let note = if one.cloud_id.is_empty() { "" } else { t!("En claude.ai queda apagada. Bórrala allí si no la quieres ver.") };
            let ask = div().flex().items_center().gap(px(6.0))
                .child(kit::button("keep", t!("No"), false, cx).on_click(cx.listener(|room, _, _, cx| { room.parts.sides.nav.auto.removing = None; cx.notify(); })))
                .child(kit::button("remove", t!("Eliminar"), true, cx).on_click(cx.listener(move |room, _, _, cx| { room.parts.sides.nav.auto.removing = None; room.desk.drop_routine(&id); cx.notify(); })))
                .into_any_element();
            return kit::row(tf!("¿Eliminar «{}»?", one.title()), note, None, Some(ask), false, cx);
        }
        let member = row.member.as_ref();
        let (working, syncing) = (row.working, row.syncing);
        let now = bruh_core::model::now();
        let wrong = wrong(one);
        let (says, art) = match member {
            Some((name, tone, client)) => {
                let mood = if working { Mood::Thinking } else if !wrong.is_empty() { Mood::Unsure } else { Mood::Warm };
                (name.clone(), crate::crew::face(self, *tone, mood, FACE, Some(*client), window, cx))
            }
            // Only here: one that starts by something that happens may be done by a conversation.
            None if !one.timed() => (t!("Una conversación").into(), glyph("message-circle", 19.0, l.ink).into_any_element()),
            None => (t!("Sin agente").into(), glyph("users", 19.0, l.faint).into_any_element()),
        };
        let who = tip(SharedString::from(format!("tip routine-who-{id}")), says).edge(Edge::Leading).child(seat().when(!one.on && !working, |d| d.opacity(0.5)).child(art));

        let group = SharedString::from(format!("routine-{id}"));
        let when = div().flex().items_center().justify_end().gap(px(6.0)).text_size(text::NOTE).text_color(if working { l.ink } else { l.soft }).whitespace_nowrap()
            .when(working || syncing, |d| d.child(bruh_ui::components::Spinner::new(l.soft).sized(12.5, 1.6))).child(soon(one, working, now).unwrap_or_default());
        // Under the pointer the time gives its place to the button that does not wait for it, which has a name of its own to say.
        let runs = !one.cloud && !syncing && (member.is_some() || !one.timed());
        let quick = runs.then(|| {
            let key = id.clone();
            let (symbol, says) = if working { ("circle-stop", t!("Detener")) } else { ("play", t!("Ejecutar ahora")) };
            crate::sides::action(SharedString::from(format!("routine-go-{id}")), symbol, says, false, cx).on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); if working { halt(room, &key) } else { start(room, &key) } cx.notify(); }))
        });
        let slot = div().relative().flex_none().min_w(px(30.0)).h(px(30.0)).flex().items_center().justify_end()
            .child(when.when(quick.is_some(), |d| d.group_hover(group.clone(), |s| s.opacity(0.0))))
            .children(quick.map(|b| div().absolute().right_0().opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0)).child(b)));
        let slot = tip(SharedString::from(format!("tip routine-when-{id}")), upcoming(one, now).unwrap_or_default()).quiet(runs || !one.on || working || one.next(now).is_none()).child(slot);

        let entries = actions(one, working, member.is_some(), false, cx.entity().downgrade());
        let dots = div().size(px(28.0)).flex().items_center().justify_center().rounded(crate::look::corner::ROW).hover(|s| s.bg(l.ink.opacity(0.08))).child(glyph("ellipsis", 18.0, l.soft));
        let key = id.clone();
        let switch = kit::switch(SharedString::from(format!("routine-turn-{id}")), one.on, window, cx, move |room, on, _, cx| { cx.stop_propagation(); room.desk.turn_routine(&key, on) });
        let controls = div().flex().flex_none().items_center().gap(px(8.0)).when(syncing, |d| d.opacity(0.4))
            .child(if syncing { dots.into_any_element() } else { menu::trigger(SharedString::from(format!("routine-menu-{id}")), true, move |_, _| entries.clone(), dots).into_any_element() })
            .child(switch);
        let cloud = one.cloud.then(|| glyph("cloud", 15.0, l.soft).into_any_element());
        let words = line_words(one.title().into(), one.summary(), cloud, if one.on || working { l.ink } else { l.soft }, &l)
            .when(!wrong.is_empty(), |d| d.child(div().text_size(text::SMALL).line_height(px(14.0)).text_color(l.bad).line_clamp(2).child(wrong)));
        shell(SharedString::from(format!("routine-open-{id}")), n == 0, last, self.lit("Programadas") && n == 0, cx).group(group)
            .when(!syncing, |d| d.cursor_pointer().on_click(cx.listener(move |room, _, window, cx| { let one = room.desk.found_routine(&id); room.open_form(one, window, cx); })))
            .child(who).child(words).child(slot).child(controls).into_any_element()
    }
}

/// The face of who does it.
const FACE: f32 = 32.0;
fn seat() -> Div { div().size(px(FACE)).flex_none().flex().items_center().justify_center() }
/// A row of this list: taller than those of the settings, and lit all along.
fn shell(id: impl Into<ElementId>, first: bool, last: bool, lit: bool, cx: &App) -> Stateful<Div> {
    let l = Look::of(cx);
    corners(div(), first, last).id(id).w_full().min_h(px(62.0)).flex().items_center().gap(px(12.0)).px(px(12.0)).py(px(11.0))
        .map(|d| if lit { d.bg(kit::accent(cx).opacity(0.18)) } else { d.hover(|s| s.bg(l.ink.opacity(0.03))) })
}
/// Its name, and when in smaller words.
fn line_words(name: SharedString, when: String, mark: Option<AnyElement>, ink: Hsla, l: &Look) -> Div {
    div().flex_1().min_w_0().flex().flex_col().gap(px(3.0))
        .child(div().flex().items_center().gap(px(6.0)).child(div().min_w_0().truncate().text_size(text::BODY).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).text_color(ink).child(name)).children(mark))
        .child(div().text_size(text::NOTE).line_height(px(15.0)).text_color(l.soft).child(when))
}
/// What lights under the pointer follows the corners of its card, which does not cut what it has inside.
fn corners(row: Div, first: bool, last: bool) -> Div { ends(row, first, last, 12.0) }

fn start(room: &mut Room, id: &str) { let (desk, id) = (room.desk.clone(), id.to_owned()); std::thread::spawn(move || desk.run_routine(&id)); }
fn halt(room: &mut Room, id: &str) {
    let Some(one) = room.desk.found_routine(id) else { return };
    if !one.agent.is_empty() { return room.desk.halt_routine(id); }
    for chat in room.desk.read(|s| s.chats.iter().filter(|c| c.automation.as_deref() == Some(id) && s.live.contains_key(&c.id)).map(|c| c.id.clone()).collect::<Vec<_>>()) { room.desk.stop(&chat); }
}
/// What an agent found is in its chat.
fn chat(room: &mut Room, id: &str, window: &mut Window, cx: &mut Context<Room>) {
    let Some(one) = room.desk.found_routine(id) else { return };
    if room.side == Some(Side::Settings) { room.side = None; }
    crate::crew::open(room, one.agent, window, cx);
}

/// Its page in the account of Claude.
fn there(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    if let Some(r) = room.desk.found_routine(id) { cx.open_url(&if r.cloud_id.is_empty() { cloud::PAGE.to_owned() } else { format!("{}/{}", cloud::PAGE, r.cloud_id) }); }
}

/// What can be done with one. `inside` its form there is no way in, and it is run from its foot, with what has just been written.
fn actions(one: &Routine, working: bool, has_agent: bool, inside: bool, me: WeakEntity<Room>) -> Vec<Entry> {
    let act = |title: &'static str, symbol: &str, run: fn(&mut Room, &str, &mut Window, &mut Context<Room>)| {
        let (me, id) = (me.clone(), one.id.clone());
        Entry::row(title, move |window, cx| { let _ = me.update(cx, |room, cx| { run(room, &id, window, cx); cx.notify(); }); }).icon(symbol)
    };
    let mut all = vec![];
    if one.cloud {
        all.push(act(t!("Ver en claude.ai"), "external-link", |room, id, _, cx| there(room, id, cx)));
    } else if !inside {
        all.push(if working { act(t!("Detener"), "circle-stop", |room, id, _, _| halt(room, id)) } else { act(t!("Ejecutar ahora"), "play", |room, id, _, _| start(room, id)).enabled(has_agent || !one.timed()) });
    }
    if has_agent { all.push(act(t!("Ver el chat del agente"), "message-circle", chat)); }
    if !inside { all.push(act(t!("Editar…"), "pencil", |room, id, window, cx| { let one = room.desk.found_routine(id); room.open_form(one, window, cx); })); }
    all.push(Entry::line());
    all.push(act(t!("Eliminar…"), "trash", |room, id, _, _| room.parts.sides.nav.auto.removing = Some(id.into())));
    all
}

/// What went wrong in one that is on: it is the first thing to know of it.
fn wrong(one: &Routine) -> String {
    if !one.problem.is_empty() { one.problem.clone() } else if one.on && one.failed { ended(one) } else { String::new() }
}
/// «25 dic, 20:29: Enviado por Mensajes.»: how the last one ended.
fn ended(one: &Routine) -> String {
    if !one.problem.is_empty() { return one.problem.clone(); }
    let when = (one.last > 0.0 && !one.outcome.is_empty()).then(|| Local.timestamp_opt(one.last as i64, 0).single()).flatten()
        .map(|t| tf!("{date}, {time}: ", date = bruh_lang::day_month(t.day(), t.month()), time = format!("{}:{:02}", t.hour(), t.minute()))).unwrap_or_default();
    format!("{when}{}", one.outcome)
}
/// «En 22 h»: how long until it works again. Nothing for one that waits for something to happen.
pub(crate) fn soon(one: &Routine, working: bool, now: f64) -> Option<String> {
    if working { return Some(t!("Trabajando").into()); }
    if !one.on { return Some(t!("En pausa").into()); }
    let left = ((one.next(now)? - now) / 60.0).ceil() as i64;
    Some(match left {
        ..60 => tf!("En {n} min", n = left.max(1)),
        60..1440 => tf!("En {n} h", n = (left as f64 / 60.0).round()),
        _ => match (left as f64 / 1440.0).round() as i64 { 1 => t!("En 1 día").into(), n => tf!("En {n} días", n = n) },
    })
}
/// «Próxima: hoy a las 19:00». Nothing for one that waits for something to happen.
fn upcoming(one: &Routine, now: f64) -> Option<String> {
    let at = |t: f64| Local.timestamp_opt(t as i64, 0).single();
    let (next, today) = (at(one.next(now)?)?, at(now)?);
    let time = format!("{}:{:02}", next.hour(), next.minute());
    Some(match (next.date_naive() - today.date_naive()).num_days() {
        0 => tf!("Próxima: hoy a las {time}", time = time),
        1 => tf!("Próxima: mañana a las {time}", time = time),
        _ => tf!("Próxima: {day} a las {time}", day = bruh_lang::weekday(next.weekday().num_days_from_monday() as usize), time = time),
    })
}
fn way_title(way: Way, cloud: bool) -> &'static str { if way == Way::Notice && cloud { t!("Solo en claude.ai") } else { bruh_lang::tr(way.title()) } }

/// Orders for the script that takes the photos, on data that is only for show. Nothing here may reach a model: these never fall due,
/// and leaving the list never goes through the cloud.
#[cfg(feature = "puppet")]
impl Room {
    pub fn auto_order(&mut self, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        use bruh_core::{crew::Profile, routine::When};
        if what != "auto" { return false; }
        let (order, more) = rest.split_once(' ').unwrap_or((rest, ""));
        let at = |n: &str| self.desk.read(|s| s.routines.get(n.parse().unwrap_or(0)).cloned());
        match order {
            "demo" => {
                for (id, name, tone, client) in [("demo-ana", "Ana", 0, bruh_core::model::Client::Claude), ("demo-leo", "Leo", 1, bruh_core::model::Client::Codex)] {
                    let _ = self.desk.put_agent(Profile { id: id.into(), name: name.into(), tone: Some(tone), client, ..Profile::default() });
                }
                let now = bruh_core::model::now();
                let one = |id: &str, name: &str, agent: &str, hour, days: Vec<u32>| Routine { id: id.into(), name: name.into(), agent: agent.into(), prompt: "Busca las noticias de hoy.".into(), when: When::Daily { hour, minute: 0, days }, on: true, quiet: true, until: 22, since: now + 3e8, way: Way::Messages, ..Routine::default() };
                self.desk.routine(Routine { outcome: "Enviado por Mensajes.".into(), last: now - 3600.0, ..one("demo-a", "Noticias de IA", "demo-ana", 8, vec![]) });
                self.desk.routine(Routine { every: 4, way: Way::Notice, cloud: true, cloud_id: "trig_demo".into(), outcome: "Programada en la nube.".into(), ..one("demo-b", "Precios de la competencia", "demo-ana", 9, (0..5).collect()) });
                self.desk.routine(Routine { way: Way::Notice, on: false, outcome: "No terminó: agotaste el límite de 5 horas.".into(), failed: true, last: now - 90_000.0, ..one("demo-c", "Resumen del repositorio", "demo-leo", 19, vec![5, 6]) });
            }
            "vacio" => for one in self.desk.read(|s| s.routines.clone()) { let id = one.id.clone(); self.desk.routine(Routine { cloud: false, ..one }); self.desk.drop_routine(&id); },
            "nueva" => self.open_form(None, window, cx),
            "idea" => self.open_form(Some(form::idea(more.parse().unwrap_or(0))), window, cx),
            "nube" => if let Some(f) = &mut self.parts.sides.nav.auto.form { f.puppet(true); },
            "mensajes" => if let Some(f) = &mut self.parts.sides.nav.auto.form { f.puppet(false); },
            "largo" => if let Some(one) = at("0") { self.desk.routine(Routine { name: "Resumen de todas las novedades de inteligencia artificial, robótica y chips de la semana para el equipo".into(), failed: true, outcome: "No se envió: Mensajes no pudo entregar el aviso porque esta Mac no tiene la sesión de iMessage iniciada.".into(), ..one }); },
            "guardar" => self.save_routine(false, cx),
            "editar" => { let one = at(more); self.open_form(one, window, cx); }
            "eliminar" => self.parts.sides.nav.auto.removing = at(more).map(|r| r.id),
            "cerrar" => { self.parts.sides.nav.auto.form = None; self.parts.sides.nav.auto.removing = None; }
            "preguntar" => {
                let item = self.desk.found_routine("demo-a").map(|r| {
                    let who = cloud::Who { name: "Ana".into(), model: "sonnet".into(), ..cloud::Who::default() };
                    let wanted = serde_json::json!({"action": "create", "body": cloud::body(&r, &who, "env_demo", "America/Lima")});
                    cloud::question(&serde_json::json!({"request": {"tool_name": "RemoteTrigger", "input": wanted}}), &wanted)
                });
                if let Some(Some(item)) = item { let desk = self.desk.clone(); std::thread::spawn(move || { desk.ask(item); }); }
            }
            "bajar" => self.parts.sides.nav.scroll.set_offset(point(px(0.0), px(-more.parse::<f32>().unwrap_or(400.0)))),
            _ => {}
        }
        cx.notify();
        true
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::{Local, Routine, TimeZone, ended, form, soon, upcoming, wrong};
    use bruh_core::routine::When;
    #[test]
    fn it_says_when_it_works_again() {
        // The 21st of December of 2026 is a Monday.
        let at = |day: u32, hour: u32| Local.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap().timestamp() as f64;
        let mut one = Routine { on: true, when: When::Daily { hour: 8, minute: 30, days: vec![] }, ..Routine::default() };
        assert_eq!(upcoming(&one, at(21, 7)).unwrap(), "Próxima: hoy a las 8:30");
        assert_eq!(upcoming(&one, at(21, 9)).unwrap(), "Próxima: mañana a las 8:30");
        one.when = When::Daily { hour: 8, minute: 30, days: vec![4] };
        assert_eq!(upcoming(&one, at(21, 9)).unwrap(), "Próxima: viernes a las 8:30");
        assert_eq!(soon(&one, false, at(21, 9)).unwrap(), "En 4 días");
        one.when = When::Daily { hour: 8, minute: 30, days: vec![] };
        assert_eq!(soon(&one, false, at(21, 8)).unwrap(), "En 30 min");
        assert_eq!(soon(&one, false, at(21, 7)).unwrap(), "En 2 h");
        assert_eq!(soon(&one, false, at(21, 9)).unwrap(), "En 24 h");
        one.outcome = "Listo.".into();
        assert_eq!((wrong(&one), ended(&one)), (String::new(), "Listo.".into()));
        one.failed = true;
        assert_eq!(wrong(&one), "Listo.");
        assert_eq!(soon(&one, true, at(21, 9)).unwrap(), "Trabajando");
        // In pause, what went wrong the last time is not in a hurry.
        one.on = false;
        assert_eq!((wrong(&one), soon(&one, false, at(21, 9)).unwrap()), (String::new(), "En pausa".into()));
        one.on = true;
        one.when = When::Event { kind: "check".into() };
        assert!(upcoming(&one, at(21, 9)).is_none() && soon(&one, false, at(21, 9)).is_none());
    }
    #[test]
    fn every_idea_is_ready() {
        for n in 0..form::IDEAS.len() { let one = form::idea(n); assert!(!one.title().is_empty() && !one.prompt.is_empty() && one.id.is_empty() && !one.cloud); }
    }
}
