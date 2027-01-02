//! What goes on behind the conversation, under its surroundings and in a panel of its own: the commands left in the background and
//! the one that is taking long now. Whichever the model is, they are seen and stopped the same. The agents it puts to work are
//! another thing, with their own place over the field and in the list: they are never mixed in here.
use super::super::*;
use crate::{crew::{bits, helpers}, feel::tap, speech::{Edge, tip}};
use bruh_core::crew::helpers::{State as Work, length};

/// A command of the turn itself is told from here on: most end before anybody could read their name.
const LONG: f64 = 3.0;
/// Initial window into the retained output.
const LINES: usize = 80;

/// The ended ones in sight until more are asked for.
const FEW: usize = 8;

/// One console at a time. Search, scroll and the retained output belong to the selected job.
#[derive(Default)]
pub struct Open {
    id: Option<String>, scroll: ScrollHandle, seen: Option<SharedString>, search: Option<Entity<InputState>>,
    history: bool, all: bool, expanded: bool, reveal_start: bool,
}

struct Line {
    /// Commands from the turn can only be stopped with the turn itself.
    turn: bool, stopping: bool, code: Option<i32>, retried: bool, removable: bool,
    id: String, name: String, about: String, state: Work, started: f64, seconds: f64, output: String,
}
impl Line {
    fn working(&self) -> bool { self.state == Work::Working }
    /// A command of the turn ends with it: it has no stop of its own.
    fn stops(&self) -> bool { self.working() && !self.turn && !self.stopping }
    fn attention(&self) -> bool { self.state == Work::Failed && !self.retried }
    fn status(&self) -> String {
        if self.stopping { return t!("Deteniendo…").into(); }
        if self.turn { return t!("Del turno").into(); }
        if self.retried { return t!("Reintentada").into(); }
        if self.attention() { return self.code.map_or_else(|| t!("Sin código de salida").into(), |code| tf!("Código {}", code)); }
        self.state.title().into()
    }
}

fn lines(room: &Room) -> Vec<Line> {
    let Some(chat) = room.chat.as_deref() else { return vec![] };
    let open = room.parts.sides.jobs.id.as_deref();
    let mut all = vec![];
    room.desk.read(|s| {
        let now = bruh_core::model::now();
        let long = s.live.get(chat).into_iter().flat_map(|l| &l.steps).filter(|s| long(s, now));
        all.extend(long.map(|step| {
            let id = format!("step-{}", step.id);
            let output = if open == Some(&id) { step.output.clone() } else { String::new() };
            Line { turn: true, stopping: false, retried: false, code: None, removable: false, id,
                name: bruh_core::clients::said_title(&step.title), about: step.detail.clone(),
                state: Work::Working, started: step.began, seconds: 0.0, output }
        }));
        // The log is only needed for the expanded console.
        all.extend(s.jobs_of(chat).into_iter().map(|j| Line {
            turn: false, stopping: j.stopping, code: j.code, retried: j.retried, removable: j.removable(),
            id: j.id.clone(), name: j.name.clone(), about: j.command.clone(), state: j.state, started: j.started,
            seconds: j.seconds(), output: if open == Some(&j.id) { j.output() } else { String::new() },
        }));
    });
    all
}
/// Live running jobs of the open conversation, for the `+ New tab` "En ejecución" section: `(id, name, detail, stoppable, started)`.
pub(super) fn running(room: &Room) -> Vec<(String, String, String, bool, f64)> {
    lines(room)
        .into_iter()
        .filter(Line::working)
        .map(|j| {
            let stoppable = j.stops();
            (j.id, j.name, j.about, stoppable, j.started)
        })
        .collect()
}

/// Whether there is anything to show, for the tab of the panel.
pub fn any(room: &Room) -> bool {
    let Some(chat) = room.chat.as_deref() else { return false };
    // Asked in each drawing, so nothing is put together to know it.
    room.desk.read(|s| s.jobs.iter().any(|j| j.chat == chat) || s.live.get(chat).is_some_and(|l| { let now = bruh_core::model::now(); l.steps.iter().any(|s| long(s, now)) }))
}
pub(super) fn indicator(room: &Room, l: &Look) -> Option<Hsla> {
    let chat = room.chat.as_deref()?;
    room.desk.read(|s| {
        let now = bruh_core::model::now();
        let mut active = s.live.get(chat).is_some_and(|t| t.steps.iter().any(|step| long(step, now)));
        for j in s.jobs.iter().filter(|j| j.chat == chat) {
            if j.attention() { return Some(l.bad); }
            active |= j.working();
        }
        active.then_some(l.good)
    })
}
fn long(s: &bruh_core::model::Step, now: f64) -> bool { s.running && s.kind == Kind::Command && s.began > 0.0 && now - s.began > LONG }

fn task_dots(l: &Look) -> AnyElement {
    div().size(px(15.0)).flex_none().flex().items_center().justify_center()
        .child(crate::speech::matrix::dots("matrix", l.ink, crate::speech::matrix::Shape::Running)).into_any_element()
}

/// The square that stops one, in the ink of the text.
fn stop(j: &Line, cx: &mut Context<Room>) -> AnyElement {
    let (l, one) = (Look::of(cx), j.id.clone());
    let button = tap(SharedString::from(format!("halt-{}", j.id)), move |p, _, _| div().size(px(24.0)).flex().items_center().justify_center().rounded(px(6.0)).bg(l.ink.opacity(0.08 * p.light))
        .child(div().size(px(10.0 * p.scale)).rounded(px(2.5)).bg(l.ink.opacity(if p.held { 0.6 } else { 0.9 })))).size(px(24.0)).flex_none().aria_label(tf!("Detener {}", j.name))
        .on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); room.desk.stop_job(&one); cx.notify(); }));
    tip(SharedString::from(format!("halt-tip-{}", j.id)), t!("Detener")).edge(Edge::Trailing).child(button).into_any_element()
}
fn face(l: &Look) -> AnyElement { div().w(px(16.0)).flex_none().flex().justify_center().child(glyph("square-terminal", 16.0, l.soft)).into_any_element() }
fn time(j: &Line, l: &Look) -> Div {
    div().flex_none().text_size(px(11.0)).text_color(l.soft).map(|d| match j.state {
        _ if j.stopping || j.retried => d.child(j.status()),
        _ if j.attention() => d.text_color(l.bad).child(j.status()),
        Work::Working => d.child(bits::elapsed(j.started)),
        Work::Stopped => d.child(t!("Detenido")),
        _ => d.child(length(j.seconds)),
    })
}

impl Room {
    /// Opens one in the panel of all of them, or folds it there.
    fn look_into(&mut self, id: &str, history: bool, cx: &mut Context<Self>) {
        let s = &mut self.parts.sides.jobs;
        let shut = self.side == Some(Side::Tasks) && s.id.as_deref() == Some(id);
        *s = Open { id: (!shut).then(|| id.to_owned()), history: s.history || history, all: s.all, ..Open::default() };
        self.side = Some(Side::Tasks);
        cx.notify();
    }
    /// Under the surroundings, the ones at work and how many ended. Nothing when nothing goes on: they stay as they were.
    pub(super) fn behind(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let l = Look::of(cx);
        let (busy, over): (Vec<Line>, Vec<Line>) = lines(self).into_iter().partition(Line::working);
        if busy.is_empty() && over.is_empty() { return vec![]; }
        let row = |id: String| div().id(SharedString::from(id)).h(px(32.0)).flex_none().px(px(8.0)).flex().items_center().gap(px(10.0)).rounded(crate::look::corner::ROW).text_size(px(13.0)).line_height(px(17.0)).cursor_pointer().hover(move |s| s.bg(l.ink.opacity(0.06)));
        let mut all = vec![div().h(px(32.0)).flex_none().px(px(8.0)).flex().items_center().text_size(px(13.0)).line_height(px(17.0)).child(t!("Tareas en segundo plano")).into_any_element()];
        for j in busy {
            let one = j.id.clone();
            all.push(row(format!("behind-{}", j.id)).pr(px(4.0)).aria_label(j.name.clone()).child(if j.turn { face(&l) } else { task_dots(&l) })
                .child(div().flex_1().min_w_0().truncate().child(j.name.clone())).child(time(&j, &l))
                .when(j.stops(), |d| d.child(stop(&j, cx)))
                .on_click(cx.listener(move |room, _, _, cx| room.look_into(&one, false, cx))).into_any_element());
        }
        if !over.is_empty() {
            // One that went wrong is not hidden behind a number.
            let failed = over.iter().filter(|j| j.attention()).count();
            all.push(row("behind-over".into()).child(div().w(px(16.0)).flex_none().flex().justify_center().child(glyph(if failed > 0 { "circle-alert" } else { "circle-check" }, 16.0, if failed > 0 { l.bad } else { l.soft })))
                .child(div().flex_1().min_w_0().truncate().child(if failed > 0 { tf!("Requieren atención · {}", failed) } else { tf!("Finalizadas: {}", over.len()) }))
                .child(div().w(px(24.0)).flex_none().flex().justify_center().child(glyph("chevron-right", 12.0, l.soft)))
                .on_click(cx.listener(|room, _, _, cx| { room.parts.sides.jobs.history = true; room.side = Some(Side::Tasks); cx.notify(); })).into_any_element());
        }
        all
    }
    /// The panel of all of them: the ones at work and the ones that ended, each a card that opens on what it says.
    pub(super) fn tasks(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let rows = lines(self);
        if rows.is_empty() {
            return div().flex_1().min_h_0().flex().flex_col().items_center().px(px(22.0)).text_center()
                .child(div().flex_grow(1.0))
                .child(crate::scenery::Illustration::Tasks.on_silk(crate::scenery::cloth::low(window), l.ink))
                .child(div().mt(px(14.0)).text_size(px(15.0)).line_height(px(20.0)).font_weight(FontWeight::MEDIUM)
                    .child(t!("No hay tareas")))
                .child(div().mt(px(4.0)).max_w(px(228.0)).text_size(px(13.0)).line_height(px(18.0)).text_color(l.soft)
                    .child(t!("Aquí verás los comandos en curso y sus resultados.")))
                .child(div().flex_grow(2.5)).into_any_element();
        }
        let (busy, ended): (Vec<_>, Vec<_>) = rows.into_iter().partition(Line::working);
        let (failed, history): (Vec<_>, Vec<_>) = ended.into_iter().partition(Line::attention);
        let head = |words: &'static str, count: usize| div().h(px(30.0)).flex_none().px(px(3.0)).flex().items_center().gap(px(7.0))
            .text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(words)
            .child(div().text_color(l.soft).font_weight(FontWeight::NORMAL).child(count.to_string()));
        let mut all = vec![];
        if !busy.is_empty() {
            let ids: Vec<_> = busy.iter().filter(|j| j.stops()).map(|j| j.id.clone()).collect();
            all.push(head(t!("En ejecución"), busy.len()).child(div().flex_1()).when(ids.len() > 1, |d| d.child(
                bits::button("halt-all", tf!("Detener {}", ids.len()), l.ink, cx).on_click(cx.listener(move |room, _, _, cx| {
                    for id in &ids { room.desk.stop_job(id); }
                    cx.notify();
                })))).into_any_element());
            for j in busy { all.push(self.task(j, window, cx)); }
        }
        if !failed.is_empty() {
            all.push(head(t!("Requieren atención"), failed.len()).mt(px(6.0)).into_any_element());
            for j in failed { all.push(self.task(j, window, cx)); }
        }
        if !history.is_empty() {
            let s = &mut self.parts.sides.jobs;
            // Keep a running console visible when the process finishes.
            let selected = history.iter().any(|j| s.id.as_ref() == Some(&j.id));
            if selected { s.history = true; }
            let (visible, whole, open) = (s.history, s.all, s.id.clone());
            let clear = history.iter().any(|j| j.removable);
            let toggle = head(t!("Finalizadas"), history.len()).id("over").cursor_pointer()
                .child(Chevron::new("jobs-over", visible).size(13.0))
                .on_click(cx.listener(move |room, _, _, cx| {
                    let s = &mut room.parts.sides.jobs;
                    s.history = !s.history;
                    if !s.history && selected { s.id = None; }
                    cx.notify();
                }));
            all.push(div().flex_none().mt(px(6.0)).flex().items_center().child(toggle).child(div().flex_1())
                .when(clear && visible, |d| d.child(crate::look::round("clear-tasks", "trash", t!("Quitar las finalizadas"), cx)
                    .on_click(cx.listener(|room, _, _, cx| room.clear_tasks(None, cx))))).into_any_element());
            if visible {
                let mut hidden = 0;
                for (i, j) in history.into_iter().enumerate() {
                    if !whole && i >= FEW && open.as_ref() != Some(&j.id) { hidden += 1; }
                    else { all.push(self.task(j, window, cx)); }
                }
                if hidden > 0 {
                    all.push(bits::button("more-over", tf!("Mostrar {} más", hidden), l.ink, cx)
                        .on_click(cx.listener(|room, _, _, cx| { room.parts.sides.jobs.all = true; cx.notify(); })).into_any_element());
                }
            }
        }
        div().id("tasks").flex_1().min_h_0().overflow_y_scroll().px(px(14.0)).pb(px(14.0)).flex().flex_col().gap(px(4.0)).children(all).into_any_element()
    }

    fn task(&mut self, j: Line, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let on = self.parts.sides.jobs.id.as_ref() == Some(&j.id);
        let (one, history) = (j.id.clone(), !j.working() && !j.attention());
        let color = if j.attention() { l.bad } else { l.ink };
        let mark = if j.attention() { glyph("circle-alert", 16.0, l.bad).into_any_element() }
            else if j.turn { face(&l) }
            else if j.working() { task_dots(&l) }
            else { helpers::mark(&j.state, false, cx) };
        let row = div().id(SharedString::from(format!("task-{}", j.id))).min_h(px(38.0)).py(px(6.0)).flex_none().px(px(10.0))
            .flex().items_center().gap(px(9.0)).text_size(px(13.0)).line_height(px(17.0)).cursor_pointer()
            .aria_label(format!("{}, {}", j.name, j.status()))
            .rounded(crate::look::corner::ROW).when(!on, |d| d.hover(move |s| s.bg(l.ink.opacity(0.045))))
            .child(mark)
            .child(div().flex_1().min_w_0().when(!on, |d| d.truncate()).when(on, |d| d.font_weight(FontWeight::SEMIBOLD)).child(j.name.clone()))
            .when(j.turn, |d| d.child(div().text_size(px(11.0)).text_color(l.soft).child(t!("Del turno"))))
            .child(time(&j, &l))
            .when(j.stops(), |d| d.child(stop(&j, cx)))
            .child(Chevron::new(format!("job {}", j.id), on))
            .on_click(cx.listener(move |room, _, _, cx| room.look_into(&one, history, cx)));
        div().flex_none().rounded(crate::look::corner::ROW).bg(color.opacity(if j.attention() { 0.075 } else if on { 0.055 } else { 0.024 }))
            .flex().flex_col().overflow_hidden().child(row)
            .when(on, |d| d.child(self.inside(j, window, cx))).into_any_element()
    }
    fn inside(&mut self, j: Line, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let said = j.output.trim_end();
        let controls = j.removable || !said.is_empty();
        let s = &mut self.parts.sides.jobs;
        let mono = |d: Div| d.font_family(crate::speech::MONO).text_size(px(11.5)).line_height(px(17.0));
        let mut inside = div().flex_none().flex().flex_col().gap(px(8.0)).px(px(10.0)).pb(px(10.0))
            .child(mono(div()).id("job-command").max_h(px(88.0)).overflow_y_scroll().text_color(l.soft).child(j.about.clone()));
        let mut actions = div().flex().flex_wrap().items_center().gap(px(6.0));
        if !said.is_empty() {
            let field = s.search.get_or_insert_with(|| {
                let field = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Buscar en la salida")));
                cx.subscribe(&field, |room, _, e: &InputEvent, cx| if matches!(e, InputEvent::Change) {
                    let s = &mut room.parts.sides.jobs;
                    s.scroll = ScrollHandle::default();
                    s.seen = None;
                    s.expanded = false;
                    cx.notify();
                }).detach();
                field
            }).clone();
            let query = field.read(cx).value().trim().to_lowercase();
            let (output, matches, more) = filtered(said, &query, s.expanded);
            inside = inside.child(SearchField::new(&field, cx).words(12.25).h(px(28.0)).px(px(8.0)).gap(px(6.0)).rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.045)).clearable("clear-job-query")
                .when(!query.is_empty(), |f| f.child(div().text_size(px(11.0)).text_color(l.soft).child(matches.to_string()))));
            let below = s.scroll.max_offset().y + s.scroll.offset().y;
            let output: SharedString = output.into();
            if s.seen.as_deref() != Some(output.as_ref()) {
                if query.is_empty() && !s.reveal_start && (s.seen.is_none() || below < px(24.0)) { s.scroll.scroll_to_bottom(); }
                s.reveal_start = false;
                s.seen = Some(output.clone());
            }
            if more {
                inside = inside.child(bits::button("job-earlier", t!("Ver líneas anteriores"), l.soft, cx)
                    .on_click(cx.listener(|room, _, _, cx| {
                        let s = &mut room.parts.sides.jobs;
                        s.expanded = true;
                        s.scroll = ScrollHandle::default();
                        s.reveal_start = true;
                        cx.notify();
                    })));
            }
            let scroll = s.scroll.clone();
            let out: SharedString = if matches == 0 { t!("Sin coincidencias").into() } else { output };
            inside = inside.child(div().rounded(px(7.0)).bg(l.sheet.opacity(0.72)).overflow_hidden().child(
                mono(div()).id(SharedString::from(format!("said-{}", j.id))).max_h(px(226.0)).overflow_y_scroll().track_scroll(&scroll)
                .px(px(9.0)).py(px(8.0)).text_color(l.ink).child(out)));
            if j.working() || matches > 12 {
                actions = actions.child(bits::button("job-end", t!("Ir al final"), l.ink, cx)
                    .on_click(cx.listener(move |_, _, _, cx| { scroll.scroll_to_bottom(); cx.notify(); })));
            }
            let mark = format!("job {}", j.id);
            let copied = self.parts.speech.copied.contains_key(&mark);
            let all = said.to_owned();
            actions = actions.child(bits::button(SharedString::from(format!("copy-{}", j.id)), if copied { t!("Copiado") } else { t!("Copiar salida") }, l.ink, cx)
                .on_click(cx.listener(move |room, _, _, cx| room.copy(&mark, &all, cx))));
        } else {
            inside = inside.child(div().text_size(px(12.0)).text_color(l.soft).child(if j.working() { t!("Todavía no ha escrito nada.") } else { t!("No escribió nada.") }));
        }
        if j.removable {
            let id = j.id.clone();
            actions = actions.child(div().flex_1()).child(bits::button("drop-job", t!("Quitar"), l.soft, cx)
                .on_click(cx.listener(move |room, _, _, cx| room.clear_tasks(Some(&id), cx))));
            if j.attention() {
                actions = actions.child(bits::button("retry-job", t!("Reintentar"), l.hue, cx)
                    .on_click(cx.listener(move |room, _, window, cx| room.retry_task(&j.id, &j.about, window, cx))));
            }
        }
        inside.when(controls, |d| d.child(actions)).into_any_element()
    }

    fn retry_task(&mut self, key: &str, command: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.chat.clone() else { return };
        let key = key.to_owned();
        let asked = crate::question::Asked::new("terminal", t!("¿Volver a ejecutar este comando?"), t!("Reintentar"), move |room, _, cx| room.retried(chat, key, cx)).code(command.to_owned());
        crate::question::ask(self, asked, window, cx);
    }
    fn retried(&mut self, chat: String, key: String, cx: &mut Context<Self>) {
        let desk = self.desk.clone();
        cx.spawn(async move |this, cx| {
            let owner = chat.clone();
            let result = cx.background_executor().spawn(async move { desk.retry_job(&owner, &key) }).await;
            let _ = this.update(cx, |room, cx| {
                if room.chat.as_ref() != Some(&chat) { return; }
                match result {
                    Ok(id) => room.parts.sides.jobs = Open { id: Some(id), ..Open::default() },
                    Err(why) => room.notice = Some(why),
                }
                cx.notify();
            });
        }).detach();
    }

    fn clear_tasks(&mut self, only: Option<&str>, cx: &mut Context<Self>) {
        let Some(chat) = self.chat.as_deref() else { return };
        self.desk.clear_jobs(chat, only);
        let s = &mut self.parts.sides.jobs;
        if s.id.as_ref().is_some_and(|id| !self.desk.read(|state| state.jobs.iter().any(|j| &j.id == id)) && !id.starts_with("step-")) {
            *s = Open { history: s.history, ..Open::default() };
        }
        cx.notify();
    }


}

/// Match the whole retained output, not just the tail currently drawn.
fn filtered(said: &str, query: &str, expanded: bool) -> (String, usize, bool) {
    let lines: Vec<_> = said.lines().filter(|line| query.is_empty() || line.to_lowercase().contains(query)).collect();
    let first = if expanded { 0 } else { lines.len().saturating_sub(LINES) };
    (lines[first..].join("\n"), lines.len(), first > 0)
}

#[cfg(test)]
mod tests {
    use super::filtered;

    #[test]
    fn searches_before_trimming_and_keeps_the_newest_matches() {
        let log = format!("Línea única\n{}", (1..=100).map(|n| format!("test {n}\n")).collect::<String>());
        assert_eq!(filtered(&log, "única", false), ("Línea única".into(), 1, false));
        let (tail, count, more) = filtered(&log, "test", false);
        assert!(more && count == 100 && tail.starts_with("test 21\n") && tail.ends_with("test 100"));
        assert_eq!(filtered(&log, "", true).0, log.trim_end());
        assert_eq!(filtered(&log, "zzz", false), (String::new(), 0, false));
    }
}

/// `jobs demo`: some of each, with nothing running. `jobs panel`, `jobs open 0`, `jobs many`, `jobs none`.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    use bruh_core::desk::jobs::Job;
    if what != "jobs" { return false; }
    let Some(chat) = room.chat.clone() else { return true };
    match rest.split_once(' ').unwrap_or((rest, "")) {
        ("open", n) => {
            let mut rows = lines(room).into_iter();
            let job = if let Ok(index) = n.parse() { rows.nth(index) } else { rows.find(|j| j.name == n) };
            room.parts.sides.jobs = Open { id: job.map(|j| j.id), ..Open::default() };
            room.side = Some(Side::Tasks);
        }
        ("turn", _) => room.desk.stand(|s| {
            let step = Step { id: "demo".into(), kind: Kind::Command, running: true, title: "Verificar dependencias".into(),
                began: bruh_core::model::now() - 20.0, detail: "cargo tree".into(), ..Step::default() };
            s.live.insert(chat.clone(), bruh_core::desk::Live::pretend("", vec![step]));
        }),
        ("find", query) => if let Some(field) = room.parts.sides.jobs.search.clone() {
            field.update(cx, |f, cx| f.set_value(query.to_owned(), window, cx));
        }
        ("panel", _) => room.side = Some(Side::Tasks),
        ("many", _) => { let all: Vec<Job> = (1..15).map(|n| Job::pretend(&chat, &format!("Tarea {n}"), "true", Client::Claude, Work::Done, "")).collect(); room.desk.stand(move |s| s.jobs.extend(all)); }
        ("none", _) => room.desk.stand(|s| s.jobs.clear()),
        _ => {
            let long = (1..120).map(|n| format!("test audio::pausa_{n} ... ok")).collect::<Vec<_>>().join("\n");
            let all = [
                Job::pretend(&chat, "Servidor web", "npm run dev -- --port 5173", Client::Codex, Work::Working, "\u{1b}[32mVITE v7.1.0\u{1b}[0m  ready in 312 ms\n\n  Local:   http://localhost:5173/\n  Network: use --host to expose\n\n10:42:07 [vite] hmr update /src/App.tsx\n10:42:31 [vite] hmr update /src/panel/un-nombre-de-archivo-muy-largo-que-no-cabe.tsx"),
                Job::pretend(&chat, "Compilación de la versión completa para Windows", "cargo build --release", Client::Antigravity, Work::Working, ""),
                Job::pretend(&chat, "Pruebas", "cargo test --workspace", Client::Grok, Work::Done, &long),
                Job::pretend(&chat, "Publicar vista previa", "npm run preview", Client::Opencode, Work::Failed, "Error: listen EADDRINUSE: address already in use :::4173"),
                Job::pretend(&chat, "Vigilar estilos", "npx tailwindcss --watch", Client::Claude, Work::Stopped, "Done in 84ms"),
            ];
            room.desk.stand(move |s| s.jobs = all.into());
        }
    }
    cx.notify();
    true
}
