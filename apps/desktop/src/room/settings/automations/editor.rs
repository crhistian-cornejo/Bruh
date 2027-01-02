//! One automation on paper: its name, what it has to do as the biggest thing, who does it and where under those words, and when it runs.
use super::super::{kit, *};
use super::{Way, form::{self, EVENTS, IDEAS}, way_title};
use crate::{speech::tip::{Edge, tip}, typing::menu::{self, Entry}};
use bruh_core::routine::{self, Routine};
use bruh_figure::Mood;
use gpui_component::input::{Input, Textarea};

type Set = fn(&mut Room, &'static str, &str, &mut Context<Room>);
/// The air at the sides of a card.
const SIDE: f32 = 12.0;

/// Something to choose inside a sentence: a quiet ground says it can be pressed.
fn choice(id: &'static str, art: Option<AnyElement>, words: impl Into<SharedString>, entries: impl Fn(&mut Window, &mut App) -> Vec<Entry> + 'static, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    let face = div().id(SharedString::from(format!("{id}-face"))).h(px(30.0)).max_w_full().px(px(10.0)).flex().items_center().gap(px(7.0)).rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.055)).hover(|s| s.bg(l.ink.opacity(0.09))).active(|s| s.bg(l.ink.opacity(0.12)))
        .children(art).child(div().min_w_0().truncate().text_size(text::BODY).child(words.into())).child(glyph("chevron-down", 12.0, l.soft));
    menu::trigger(id, true, entries, face).into_any_element()
}
/// The same over a list of values, where the chosen one gives it its words.
fn pick(id: &'static str, options: Vec<(SharedString, SharedString)>, now: &str, set: Set, cx: &mut Context<Room>) -> AnyElement {
    let (me, now) = (cx.entity().downgrade(), SharedString::from(now.to_owned()));
    let words = options.iter().find(|o| o.0 == now).map(|o| o.1.clone()).unwrap_or_default();
    choice(id, None, words, move |_, _| options.iter().map(|(value, title)| {
        let (me, chosen) = (me.clone(), value.clone());
        Entry::row(title.clone(), move |_, cx| { let _ = me.update(cx, |room, cx| { set(room, id, &chosen, cx); cx.notify(); }); }).on(*value == now)
    }).collect(), cx)
}
impl Room {
    /// In the order it is thought: what, who, when, and how it tells.
    pub(super) fn routine_form(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(form) = &self.parts.sides.nav.auto.form else { return vec![] };
        let (item, existing) = (form.preview(cx), form.existing);
        // An event done by a conversation has it there; an agent tells it, as with the ones of an hour.
        let tells = form.event.is_none() || !item.agent.is_empty();
        let mut out = vec![self.what_card(&item, existing, window, cx), self.when_card(&item, window, cx)];
        if tells { out.push(self.tell_card(&item, window, cx)); }
        out
    }

    /// Its name, how the last time went and the task, with who does it at its foot.
    fn what_card(&mut self, item: &Routine, existing: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let mut head = div().w_full().flex().items_center().gap(px(8.0)).pl(px(SIDE))
            .child(div().flex_1().min_w_0().font_weight(FontWeight::SEMIBOLD).child(Input::new(&self.fields.name).appearance(false).bordered(false).px_0().h(px(32.0)).text_size(text::TITLE).line_height(px(24.0))));
        if existing {
            let id = item.id.clone();
            let agent = self.desk.read(|s| s.crew.member(&item.agent).is_some());
            let entries = super::actions(item, false, agent, true, cx.entity().downgrade());
            let dots = div().size(px(28.0)).flex().items_center().justify_center().rounded(crate::look::corner::ROW).hover(|s| s.bg(l.ink.opacity(0.08))).child(glyph("ellipsis", 18.0, l.soft));
            head = head.child(menu::trigger(SharedString::from(format!("routine-more-{id}")), true, move |_, _| entries.clone(), dots))
                .child(tip("tip routine-on", if item.on { t!("Pausar") } else { t!("Activar") }).edge(Edge::Trailing)
                    .child(kit::switch("routine-on", item.on, window, cx, |room, on, _, _| if let Some(f) = &mut room.parts.sides.nav.auto.form { f.item.on = on; })));
        }
        let paper = div().w_full().flex().flex_col().rounded(corner::PANEL).bg(l.ink.opacity(0.04))
            .child(div().w_full().px(px(4.0)).pt(px(4.0)).text_size(text::LEAD).child(Textarea::new(&self.fields.prompt).appearance(false)))
            .child(self.who_line(item, window, cx))
            .when(item.cloud, |d| d.child(div().px(px(14.0)).pb(px(12.0)).text_size(text::SMALL).line_height(px(15.0)).text_color(l.soft)
                .child(t!("Busca en internet y nada más: no lleva tus apps ni tus archivos, y gasta tu plan de Claude. Al guardarla, Claude te pide permiso."))));
        div().w_full().flex().flex_col().gap(px(10.0)).child(head).children(existing.then(|| self.last_line(item, cx)).flatten()).child(paper).children(self.ideas(existing, cx)).into_any_element()
    }
    /// How it ended the last time, and the way to what it said.
    fn last_line(&mut self, item: &Routine, cx: &mut Context<Self>) -> Option<AnyElement> {
        let l = Look::of(cx);
        let one = self.desk.found_routine(&item.id)?;
        let working = self.desk.running(&one.id);
        let failed = one.failed || !one.problem.is_empty();
        let words = if working { t!("Trabajando ahora…").into() } else { super::ended(&one) };
        if words.is_empty() { return None; }
        let (art, ink) = match (working, failed) {
            (true, _) => (bruh_ui::components::Spinner::new(l.soft).sized(12.5, 1.6).into_any_element(), l.soft),
            (_, true) => (glyph("triangle-alert", 15.0, l.bad).into_any_element(), l.bad),
            _ => (glyph("circle-check", 15.0, l.soft).into_any_element(), l.soft),
        };
        let id = one.id.clone();
        let button = if working {
            Some(kit::button("routine-halt", t!("Detener"), false, cx).on_click(cx.listener(move |room, _, _, cx| { super::halt(room, &id); cx.notify(); })))
        } else if one.cloud {
            // What the cloud finds stays there.
            Some(kit::button("routine-there", t!("Ver en claude.ai"), false, cx).on_click(cx.listener(move |room, _, _, cx| super::there(room, &id, cx))))
        } else {
            self.desk.read(|s| s.crew.member(&one.agent).is_some()).then(|| kit::button("routine-chat", t!("Ver el chat"), false, cx).on_click(cx.listener(move |room, _, window, cx| super::chat(room, &id, window, cx))))
        };
        Some(div().w_full().flex().items_center().gap(px(8.0)).pl(px(SIDE))
            .child(div().size(px(16.0)).flex_none().flex().items_center().justify_center().child(art))
            .child(div().flex_1().min_w_0().text_size(text::NOTE).line_height(px(16.0)).text_color(ink).line_clamp(3).child(words)).children(button).into_any_element())
    }
    /// Who does it, where, and that nothing will stop it to ask.
    fn who_line(&mut self, item: &Routine, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let all: Vec<(String, String, usize, bruh_core::model::Client)> = self.desk.read(|s| s.crew.members.iter().map(|m| (m.profile.id.clone(), m.profile.name.clone(), crate::crew::avatar::guise(&m.profile), m.profile.client)).collect());
        let mine = all.iter().find(|a| a.0 == item.agent).cloned();
        let alone = !item.timed();
        let bubble = move |l: &Look| glyph("message-circle", 17.0, l.ink).into_any_element();
        let (art, words) = match &mine {
            Some((_, name, tone, _)) => (crate::crew::face(self, *tone, Mood::Calm, 20.0, None, window, cx), name.clone()),
            None if alone => (bubble(&l), t!("Una conversación aparte").into()),
            None => (glyph("users", 17.0, l.ink).into_any_element(), t!("Elige un agente").into()),
        };
        let (me, now) = (cx.entity().downgrade(), item.agent.clone());
        let who = choice("routine-agent", Some(art), words, move |_, _| {
            let mut rows: Vec<Entry> = all.iter().map(|(id, name, tone, client)| {
                let (a, b, key, tone) = (me.clone(), me.clone(), id.clone(), *tone);
                Entry::row(name.clone(), move |_, cx| { let _ = a.update(cx, |room, cx| { form::set(room, "routine-agent", &key, cx); cx.notify(); }); }).note(client.name()).on(*id == now)
                    .picture(move |window, cx| b.update(cx, |room, cx| crate::crew::face(room, tone, Mood::Calm, 18.0, None, window, cx)).unwrap_or_else(|_| div().into_any_element()))
            }).collect();
            if alone {
                let a = me.clone();
                rows.push(Entry::row(t!("Una conversación aparte"), move |_, cx| { let _ = a.update(cx, |room, cx| { form::set(room, "routine-agent", "", cx); cx.notify(); }); }).icon("message-circle").on(now.is_empty()));
            }
            if rows.is_empty() {
                let a = me.clone();
                rows.push(Entry::row(t!("Crear un agente"), move |window, cx| { let _ = a.update(cx, |room, cx| room.create_agent(window, cx)); }).icon("plus"));
            }
            rows
        }, cx);
        let place = item.timed().then(|| {
            let (me, cloud) = (cx.entity().downgrade(), item.cloud);
            let here = if cfg!(windows) { t!("En este PC") } else { t!("En esta Mac") };
            let claude = mine.as_ref().is_none_or(|m| m.3 == bruh_core::model::Client::Claude);
            choice("routine-place", Some(glyph(if cloud { "cloud" } else { "monitor" }, 16.0, l.ink).into_any_element()), if cloud { t!("En la nube") } else { here }, move |_, _| {
                let go = |value: &'static str| { let me = me.clone(); move |_: &mut Window, cx: &mut App| { let _ = me.update(cx, |room, cx| { form::set(room, "routine-place", value, cx); cx.notify(); }); } };
                vec![
                    Entry::row(here, go("here")).icon("monitor").note(t!("Usa tus archivos y apps, con Bruh abierto")).on(!cloud),
                    Entry::row(t!("En la nube"), go("cloud")).icon("cloud").note(if claude { t!("Aunque esté apagado. Solo busca en internet") } else { t!("Solo con agentes de Claude") }).on(cloud).enabled(claude || cloud),
                ]
            }, cx)
        });
        // The cloud carries nothing of this computer to have access to.
        let access = (!item.cloud).then(|| tip("tip routine-access", t!("Hace la tarea sin pararse a pedirte permiso")).edge(Edge::Trailing)
            .child(div().h(px(30.0)).flex().flex_none().items_center().gap(px(6.0)).px(px(4.0)).child(glyph("shield-check", 15.0, l.soft)).child(div().text_size(text::NOTE).text_color(l.soft).child(bruh_lang::tr(routine::ACCESS.name())))));
        div().w_full().flex().flex_wrap().items_center().gap(px(6.0)).p(px(10.0)).child(who).children(place).child(div().flex_1()).children(access).into_any_element()
    }
    /// For whoever has a blank paper before them: three ready ones, gone with the first letter.
    fn ideas(&mut self, existing: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        if existing || !self.fields.prompt.read(cx).value().is_empty() { return None; }
        let l = Look::of(cx);
        Some(div().w_full().flex().flex_wrap().gap(px(6.0)).children(IDEAS.iter().enumerate().map(|(n, idea)| {
            let (symbol, name) = (idea.symbol, bruh_lang::tr(idea.name));
            crate::feel::tap(("idea-chip", n), move |p, _, _| div().h_full().px(px(10.0)).flex().items_center().gap(px(7.0)).rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.055 + 0.035 * p.light))
                .child(glyph(symbol, 16.0, l.ink)).child(div().text_size(px(13.0 * p.scale)).whitespace_nowrap().child(name))).h(px(30.0)).flex_none()
                .on_click(cx.listener(move |room, _, window, cx| {
                    let agent = room.parts.sides.nav.auto.form.as_ref().map(|f| f.item.agent.clone());
                    room.open_form(Some(form::idea(n)), window, cx);
                    if let (Some(agent), Some(form)) = (agent, &mut room.parts.sides.nav.auto.form) { form.item.agent = agent; }
                }))
        })).into_any_element())
    }

    fn when_card(&mut self, item: &Routine, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(form) = &self.parts.sides.nav.auto.form else { return div().into_any_element() };
        let event = &form.event;
        let me = cx.entity().downgrade();
        let start = bruh_ui::components::Tabs::new("routine-start", [t!("A una hora"), t!("En GitHub")], usize::from(event.is_some())).on_change(move |&n, _, cx| {
            let _ = me.update(cx, |room, cx| {
                let Some(form) = &mut room.parts.sides.nav.auto.form else { return };
                form.panel = None;
                form.event = (n == 1).then(|| form.event.take().unwrap_or_else(|| EVENTS[0].0.into()));
                form.problem.clear();
                room.body.chimes.play(Chime::Pick);
                cx.notify();
            });
        });
        let rows = match event {
            None => super::schedule::rows(form, window, cx),
            Some(kind) => {
                let events = EVENTS.iter().map(|o| (o.0.into(), bruh_lang::tr(o.1).into())).collect();
                let event = pick("routine-event", events, kind, form::set, cx);
                let mut projects: Vec<String> = self.desk.read(|s| s.chats.iter().filter_map(|c| c.project.clone()).collect());
                projects.extend(self.new.project.clone().into_iter().chain((!item.project.is_empty()).then(|| item.project.clone())));
                projects.sort();
                projects.dedup();
                let mut options: Vec<(SharedString, SharedString)> = projects.iter().map(|p| (p.clone().into(), name_of(p).into())).collect();
                if item.project.is_empty() { options.insert(0, ("".into(), t!("Elige un proyecto").into())); }
                vec![div().w_full().flex().flex_wrap().items_center().gap(px(6.0)).px(px(SIDE)).py(px(10.0)).child(event).child(pick("routine-project", options, &item.project, form::set, cx)).into_any_element()]
            }
        };
        let note = if event.is_some() { t!("Trabaja en una copia aparte del proyecto.") } else { "" };
        kit::group(t!("Cuándo"), Some(div().w(px(214.0)).child(start).into_any_element()), rows, note, cx).into_any_element()
    }
    fn tell_card(&mut self, item: &Routine, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        // Where there is only one way, there is nothing to choose.
        let way = if form::MESSAGES && !item.cloud {
            kit::menu("routine-way", "routine-way", [Way::Notice, Way::Messages].map(|w| (form::name(w).into(), way_title(w, false).into())).to_vec(), form::name(item.way).into(), cx, form::set)
        } else { div().text_size(text::BODY).text_color(l.soft).child(way_title(Way::Notice, item.cloud)).into_any_element() };
        let mut tell = vec![kit::row(t!("Avisar por"), "", None, Some(way), false, cx)];
        if form::MESSAGES && !item.cloud && item.way == Way::Messages && self.body.courier.address().is_empty() { tell.push(self.address_row(t!("Tu número"), window, cx)); }
        let quiet = kit::switch("routine-quiet", item.quiet, window, cx, |room, on, _, _| if let Some(f) = &mut room.parts.sides.nav.auto.form { f.item.quiet = on; });
        tell.push(kit::row(t!("Callar si no hay nada nuevo"), "", None, Some(quiet), false, cx));
        kit::group(t!("Cómo te avisa"), None, tell, "", cx).into_any_element()
    }

    /// Under the page while the form is open: when it works next, or what is missing, and the ways out.
    pub(in crate::room::settings) fn routine_foot(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let l = Look::of(cx);
        let auto = &self.parts.sides.nav.auto;
        let form = auto.form.as_ref()?;
        let line = |words: String, ink: Hsla| div().flex_1().min_w(px(150.0)).mr(px(10.0)).text_size(text::NOTE).line_height(px(15.0)).text_color(ink).child(words);
        let row = div().w_full().max_w(px(660.0)).py(px(11.0)).pl(px(SIDE)).flex().flex_wrap().items_center().justify_end().gap(px(6.0));
        let row = if form.existing && auto.removing.as_deref() == Some(&form.item.id) {
            let id = form.item.id.clone();
            row.child(line([tf!("¿Eliminar «{}»?", form.item.title()), if form.item.cloud_id.is_empty() { String::new() } else { t!("En claude.ai queda apagada. Bórrala allí si no la quieres ver.").into() }].join(" "), l.ink))
                .child(kit::button("keep", t!("No"), false, cx).on_click(cx.listener(|room, _, _, cx| { room.parts.sides.nav.auto.removing = None; cx.notify(); })))
                .child(kit::button("remove", t!("Eliminar"), true, cx).on_click(cx.listener(move |room, _, _, cx| { room.parts.sides.nav.auto.removing = None; room.desk.drop_routine(&id); room.close_form(cx); })))
        } else {
            let (words, ink) = if !form.problem.is_empty() { (form.problem.clone(), l.bad) } else {
                match form.made(cx) {
                    Ok(item) if !item.on => (t!("En pausa").into(), l.soft),
                    Ok(item) => (super::upcoming(&item, bruh_core::model::now()).unwrap_or_else(|| item.summary()), l.soft),
                    Err(why) => (why, l.bad),
                }
            };
            let done = if form.existing { t!("Guardar") } else { t!("Crear") };
            // The cloud has its own clock, and one at work ends first.
            let tries = !form.item.cloud && !self.desk.running(&form.item.id);
            row.child(line(words, ink))
                .child(kit::button("routine-cancel", t!("Cancelar"), false, cx).on_click(cx.listener(|room, _, _, cx| room.close_form(cx))))
                .when(tries, |d| d.child(tip("tip routine-try", t!("La guarda y la ejecuta ahora")).child(kit::button("routine-try", t!("Probar"), false, cx).on_click(cx.listener(|room, _, _, cx| room.save_routine(true, cx))))))
                .child(kit::strong("routine-save", done, cx).on_click(cx.listener(|room, _, _, cx| room.save_routine(false, cx))))
        };
        Some(div().flex_none().w_full().px(px(18.0)).flex().justify_center().border_t_1().border_color(l.ink.opacity(0.07)).child(row).into_any_element())
    }
}
