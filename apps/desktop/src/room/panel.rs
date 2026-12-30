//! What the conversation touches: its changes on the way to the pull request, the page it is making, what starts by itself and
//! the phones that can come in.
mod home;
pub(crate) mod jobs;
pub(crate) mod head;
mod place;
mod threads;
pub(crate) mod lantern;

use crate::speech::tip::Named as _;
use super::*;
use crate::{feel::tap, sides::{self, geometry}, speech::{Edge, tip}};
use bruh_core::desk::Shipment;
use gpui_component::input::{Input, Textarea};

/// Reserve the controls on the right before deciding how many 31-point tabs fit.
fn tab_limit(wide: f32, side: Side, browser: bool) -> usize {
    let tools = match side {
        Side::Web if browser => 106.0,
        Side::Home | Side::Web => 0.0,
        Side::Threads | Side::Library => 0.0,
        Side::Tasks | Side::Helper | Side::Terminal => 76.0,
        Side::Pulls | Side::Pull => 40.0,
        Side::Canvas => 140.0,
        _ => 132.0,
    };
    (((wide - geometry::CORNER - 25.0 - tools) / 31.0) as usize).max(2)
}

impl Room {
    pub(crate) fn side_width(&self, side: Side, window: &Window) -> f32 {
        let marks = &self.parts.sides.marks;
        // The canvas takes what the chat leaves, or all of it.
        if side == Side::Canvas { return crate::canvas::width(marks.widths.get(sides::kind(side)).copied().unwrap_or_else(|| sides::usual(side)), f32::from(window.viewport_size().width), marks.rail, self.parts.canvas.lone); }
        // A page that is going needs what the browser does, until the user says another width.
        let usual = if side == Side::File && crate::outputs::going(self) { Side::Web } else { side };
        let wanted = marks.widths.get(sides::kind(side)).copied().unwrap_or_else(|| sides::usual(usual));
        geometry::side_width(wanted, f32::from(window.viewport_size().width), marks.rail)
    }
    /// The place of the panel: as wide as what has come in of it. The panel is laid out once at its whole width and slides in
    /// with the edge of the chat, so nothing inside it moves around. Closing, it goes on being drawn until it is gone.
    pub(super) fn panel_slot(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let s = &self.parts.sides;
        let (shown, wide, dragging) = (s.panel.value().clamp(0.0, 1.0), s.width.value(), s.dragging.is_some());
        let Some(side) = s.drawn.filter(|_| shown > 0.001) else { return div().w_0().flex_none().into_any_element() };
        // In a divided chat it goes under its own thread: `workspace` draws it.
        if self.panel_under(window) { return div().w_0().flex_none().into_any_element(); }
        let what = crate::pane::of(self, crate::pane::Kind::Panel, cx);
        let strained = if dragging { crate::finish::strain(self.parts.sides.past) } else { 0.0 };
        let strained = crate::feel::follow("edge-limit", strained, crate::feel::smooth(0.16), window, cx);
        div().w(px(wide * shown)).h_full().flex_none().relative()
            .child(div().absolute().inset_0().overflow_hidden().child(div().absolute().top_0().bottom_0().left_0().w(px(wide)).opacity(shown).child(what)))
            .child(self.edge(side, wide, dragging, strained, cx)).into_any_element()
    }
    /// The line between the chat and the panel: it widens the panel, and two clicks give it back its usual width.
    fn edge(&mut self, side: Side, wide: f32, dragging: bool, strained: f32, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let hot = dragging || self.parts.sides.hot.as_deref() == Some("edge");
        let hint = div().absolute().left(px(3.5)).w(px(4.0)).h(px(42.0)).rounded_full().bg(if dragging { gpui_component::Theme::global(cx).primary } else { l.ink.opacity(0.4) });
        let hint = if cx.reduce_motion() { hint.opacity(if hot { 1.0 } else { 0.0 }).into_any_element() }
            else { hint.with_animation(("edge-hint", hot as usize), Animation::new(std::time::Duration::from_millis(140)).with_easing(crate::feel::ease_out), move |d, t| d.opacity(if hot { t } else { 0.0 })).into_any_element() };
        div().id("edge").absolute().top_0().bottom_0().left(px(-5.5)).w(px(11.0)).flex().items_center().cursor_col_resize().occlude()
            .says(t!("Cambiar el ancho"), "")
            .child(div().absolute().top_0().bottom_0().left(px(5.0)).w(px(1.0)).bg(l.ink.opacity(0.09)))
            .child(hint)
            .child(crate::finish::limit_glow(self.parts.sides.past_at, strained, gpui_component::Theme::global(cx).primary))
            .on_hover(cx.listener(|room, on: &bool, _, cx| {
                let s = &mut room.parts.sides;
                if *on { s.hot = Some("edge".into()); } else if s.hot.as_deref() == Some("edge") { s.hot = None; }
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(move |room, e: &MouseDownEvent, window, cx| {
                if e.click_count == 2 {
                    room.parts.sides.marks.widths.remove(sides::kind(side));
                    let usual = room.side_width(side, window);
                    if cx.reduce_motion() { room.parts.sides.width.jump(usual) } else { room.parts.sides.width.ease(usual, 0.2, crate::feel::ease_out) }
                    room.parts.sides.keep();
                } else {
                    room.parts.sides.dragging = Some(wide - (f32::from(window.viewport_size().width) - f32::from(e.position.x)));
                    (room.parts.sides.past, room.parts.sides.past_at) = (0.0, f32::from(e.position.y));
                }
                cx.notify();
            })).into_any_element()
    }
    pub(super) fn panel(&mut self, side: Side, chat: Option<&Chat>, wide: f32, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        // It has a header of its own, with the tabs in it.
        if side == Side::Canvas { return crate::canvas::panel(self, wide, window, cx); }
        let body = match side {
            Side::Home => self.home(wide, cx), Side::Tasks => self.tasks(window, cx), Side::Threads => self.threads(cx), Side::Pulls | Side::Pull => crate::pulls::beside(self, side == Side::Pull, wide, window, cx), Side::Changes if self.parts.review.shipping => self.changes(chat, window, cx), Side::Changes => crate::review::page(self, window, cx), Side::Web => crate::web::bar::page(self, wide, window, cx),
            Side::Terminal => crate::terminal::stage(self, window, cx), Side::Simulator => crate::simulator::page(self, window, cx), Side::Computer => crate::computer::page(self, window, cx), Side::File => crate::outputs::page(self, window, cx), Side::Library => crate::library::page(self, window, cx), Side::Aside => crate::aside::panel(self, window, cx), Side::Helper => crate::crew::panel(self, window, cx),
            // Automations and settings take the whole window: they are never drawn here.
            Side::Routines | Side::Settings | Side::Canvas => div().into_any_element(),
        };
        // The sheet of the code, the terminal and the simulator is the one of a text field, almost solid.
        let sheet = matches!(side, Side::Changes | Side::Terminal | Side::Simulator | Side::Computer).then(|| Look::of(cx).sheet);
        div().w(px(wide)).h_full().flex().flex_col().gap(px(8.0)).pt(px(geometry::TOP)).when_some(sheet, |d, c| d.bg(c.opacity(0.9)))
            // Its light goes behind its tabs too, as the one of the chat behind its header.
            .when(side == Side::Aside, |d| d.relative().child(crate::scenery::beam(crate::scenery::Spot::Aside, cx)))
            .child(self.tabs(side, wide, cx))
            .children(crate::outputs::strip(self, cx))
            .child(div().flex_1().min_h_0().flex().flex_col().child(body)).into_any_element()
    }
    /// What the panel can show, in a capsule at its top. The settings have their own name instead.
    /// The tabs of the panel (`PanelTabs`, `PanelTabStyle`): the chosen one is a capsule of the ground of a control.
    fn tabs(&mut self, side: Side, wide: f32, cx: &mut Context<Self>) -> AnyElement {
        let line = div().h(px(34.0)).flex_none().flex().items_center().gap(px(10.0)).pl(px(12.0)).pr(px(geometry::CORNER + 10.0)).window_control_area(WindowControlArea::Drag);
        let (capsule, _) = self.tab_capsule(side, wide, cx);
        line.child(capsule).into_any_element()
    }
    /// The capsule by itself, which the canvas puts in its own header.
    pub(crate) fn tab_capsule(&mut self, side: Side, wide: f32, cx: &mut Context<Self>) -> (AnyElement, f32) {
        let l = Look::of(cx);
        let browser = side == Side::Web && self.web.opened();
        // With an agent in front, what belongs to the conversation behind it is not offered.
        let agent = self.parts.sides.agent.is_some();
        let made = !agent && !self.parts.outputs.all.is_empty();
        let results = matches!(side, Side::Changes | Side::File);
        let mut all: Vec<(Side, &'static str, &'static str)> = vec![
            (Side::Web, "globe", t!("Navegador")),
            (Side::Terminal, "square-terminal", t!("Terminal")),
            (Side::Canvas, "shapes", t!("Lienzo")),
        ];
        if made || results { all.insert(1, (Side::Changes, "doc.richtext", t!("Resultados"))); }
        let term_busy = crate::terminal::working(self);
        let thread_helpers = crate::crew::helpers::latest_of_chat(self);
        let helpers_busy = crate::crew::helpers::has_working(self);
        if side == Side::Helper || !agent && !thread_helpers.is_empty() { all.push((Side::Helper, "users", t!("Agentes"))); }
        // Of the conversation that turned it on: the others of the same copy of the project do not have it.
        if side == Side::Simulator || !agent && crate::simulator::allowed(self) { all.push((Side::Simulator, "smartphone", t!("Simulador"))); }
        // With nothing of it seen before it is in the home of the panel, and not one more tab for everybody.
        if side == Side::Computer || self.parts.computer.shared.as_ref().is_some_and(|s| s.keeper.any()) { all.push((Side::Computer, "monitor", t!("Computadora"))); }
        if side == Side::Aside || !agent && crate::aside::many(self) > 0 { all.push((Side::Aside, "messages-square", t!("Al margen"))); }
        if side == Side::Library { all.push((Side::Library, "files", t!("Documentos"))); }
        let task_dot = jobs::indicator(self, &l);
        if side == Side::Tasks || !agent && jobs::any(self) { all.push((Side::Tasks, "activity", t!("Tareas en segundo plano"))); }
        // What goes first is what is in front: its threads, the pull requests of its project and the one it is about.
        let pull = crate::pulls::number(self);
        let about = [
            (side == Side::Threads || threads::any(self)).then(|| (Side::Threads, "git-fork", t!("Hilos"))),
            (matches!(side, Side::Pulls | Side::Pull) || pull.is_some() || agent && crate::pulls::folder(self).is_some()).then(|| (Side::Pulls, "git-pull-request", t!("Pull requests"))),
            (side == Side::Pull || pull.is_some()).then(|| (Side::Pull, "git-pull-request", t!("Pull request"))),
        ];
        let about: Vec<_> = about.into_iter().flatten().collect();
        let others = all.len();
        all.splice(0..0, about.iter().copied());
        // And at the end, whatever else can be opened.
        all.push((Side::Home, "plus", t!("Inicio del panel")));
        let selected = if results { Side::Changes } else { side };
        // With no folder, only what it made, and what is open.
        if sides::loose(self) { all.retain(|t| t.0 == selected || t.0 == Side::Changes); }
        let words_of = |to: Side| -> Option<SharedString> { match to { Side::Threads => Some(t!("Hilos").into()), Side::Pulls => Some(t!("Pull requests").into()), Side::Pull => pull.map(|n| format!("#{n}").into()), _ => None } };
        // What is in front goes by its name. When there is no room for all of them, only the one being looked at.
        let wider = |words: &SharedString| words.chars().count() as f32 * 6.6 + 38.0 - 30.0;
        let extra = |spoken: &dyn Fn(Side) -> bool| all.iter().filter(|t| spoken(t.0)).filter_map(|t| words_of(t.0)).map(|w| wider(&w)).sum::<f32>();
        let (every, one) = (extra(&|_| true), extra(&|to| to == selected));
        let every_fits = matches!(side, Side::Threads | Side::Pulls | Side::Pull) && tab_limit(wide - every, side, browser) > about.len() + usize::from(others > 0);
        let extra = if every_fits { every } else { one };
        let spoken = move |to: Side| every_fits || to == selected;
        // The + menu still lists every tool. Keep the current tab when the header needs the space.
        let limit = tab_limit(wide - extra, side, browser);
        while all.len() > limit {
            let Some(i) = all.iter().rposition(|(to, _, _)| *to != selected && *to != Side::Home) else { break };
            all.remove(i);
        }
        let pull_ink = crate::pulls::tint_of(self, cx);
        let chosen = l.ink.opacity(if l.paper.l < 0.5 { 0.13 } else { 0.075 });
        let width = all.len() as f32 * 31.0 + 3.0 + extra;
        let space = wide - geometry::CORNER - 32.0 - width;
        let named = space >= 142.0;
        let tab = 30.0;
        let title = match side {
            Side::Tasks => Some(t!("Tareas")),
            Side::Helper => Some(t!("Agentes")),
            Side::Library => Some(t!("Documentos")),
            Side::Terminal if space >= 90.0 => Some(t!("Terminal")),
            Side::Web if space >= 90.0 && (!browser || space >= 196.0) => Some(t!("Navegador")),
            _ => None,
        };
        let plus_open = self.parts.sides.plus.open && side != Side::Home;
        let plus_anchor = self.parts.sides.plus.anchor.clone();
        let capsule = div().flex().map(|d| if matches!(side, Side::File | Side::Changes | Side::Terminal | Side::Simulator | Side::Computer | Side::Tasks | Side::Helper | Side::Web | Side::Threads | Side::Library | Side::Pulls | Side::Pull) { d.flex_1().min_w_0() } else { d.flex_none() }).items_center().gap(px(10.0)).child(div().flex().flex_none().gap(px(1.0))
            .children(all.into_iter().map(|(to, name, title)| {
                let is_plus = to == Side::Home;
                let on = to == selected;
                let live_dot = match to {
                    _ if on => None,
                    Side::Terminal if term_busy => Some(l.good),
                    Side::Helper if helpers_busy => Some(l.good),
                    Side::Tasks => task_dot,
                    _ => None,
                };
                let words = words_of(to).filter(|_| spoken(to));
                let tab = tab + words.as_ref().map_or(0.0, wider);
                let said: SharedString = match (to, pull) { (Side::Pull, Some(n)) => format!("{title} #{n}").into(), _ => title.into() };
                let named = words.is_some();
                let lit_plus = is_plus && plus_open;
                let face = move |scale: f32, light: f32| div().relative().w(px(tab * scale)).h(px(28.0 * scale)).flex().items_center().justify_center().gap(px(6.0)).rounded(px(8.0))
                    .when(!on && light > 0.0, |d| d.bg(l.ink.opacity(0.05 * light)))
                    .when(on, |d| d.bg(chosen))
                    .when(lit_plus && !on, |d| d.bg(l.ink.opacity(0.09)))
                    .child(glyph(name, if words.is_some() { 14.0 } else { 16.0 } * scale, match pull_ink { Some(ink) if to == Side::Pull => ink, _ => l.ink.opacity(if on || lit_plus { 1.0 } else { 0.65 }) }))
                    .when_some(words.clone(), |d, n| d.child(div().text_size(px(12.5 * scale)).font_weight(FontWeight::MEDIUM).whitespace_nowrap().text_color(l.ink.opacity(if on { 1.0 } else { 0.7 })).child(n)))
                    .when_some(live_dot, |d, color| d.child(div().absolute().top(px(3.0)).right(px(4.0)).size(px(5.0)).rounded_full().bg(color)));
                let button = {
                    let anchor_cell = plus_anchor.clone();
                    let btn = tap(title, move |p, _, _| face(p.scale, p.light).when(p.held, |d| d.opacity(0.6))).w(px(tab)).h(px(28.0)).rounded(px(8.0)).aria_label(said.clone())
                        .on_click(cx.listener(move |room, _, window, cx| match to {
                            Side::Home => if side != Side::Home { crate::sides::plus_click(room, cx) },
                            Side::Web => room.open_web(window, cx),
                            Side::Canvas => room.open_canvas(cx),
                            Side::Terminal => room.open_terminal(cx),
                            Side::Simulator => room.open_simulator(cx),
                            Side::Changes => if !on && !crate::outputs::first(room, cx) { crate::review::open(room, None, None, cx) },
                            to => if !on { room.turn_to(to, cx) },
                        }));
                    if is_plus {
                        div().id("panel-plus-trigger").relative().flex_none()
                            .on_hover(cx.listener(|room, on: &bool, _, cx| crate::sides::plus_hover(room, *on, cx)))
                            .child(btn)
                            .child(canvas(move |b, _, _| anchor_cell.set(b), |_, _, _, _| {}).absolute().inset_0())
                            .into_any_element()
                    } else {
                        btn.into_any_element()
                    }
                };
                tip(format!("panel-tab {title}"), said).edge(Edge::Leading).below().quiet(is_plus && side != Side::Home || named && to != Side::Pull).child(button)
            }))).children((side == Side::Changes).then(|| crate::review::header(self, cx))).children((side == Side::File).then(|| crate::outputs::header(self, cx))).children((side == Side::Simulator).then(|| crate::simulator::header(self, cx))).children((side == Side::Computer).then(|| crate::computer::header(self, cx)))
            .when(side == Side::Aside, |d| d.flex_1().min_w_0().when(named, |d| d.child(crate::aside::title())).child(div().flex_1()).children(crate::aside::tools(self, cx)))
            .when_some(title, |d, title| d.child(div().min_w_0().truncate().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(title)))
            .when(matches!(side, Side::Pulls | Side::Pull), |d| d.child(div().flex_1()).child(crate::pulls::again(self, cx)))
            .when(browser, |d| d.child(div().flex_1()).child(crate::web::bar::widths(self, wide, space >= 264.0, cx)));
        (capsule.into_any_element(), width)
    }

    fn changes(&mut self, chat: Option<&Chat>, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let Some(c) = chat.filter(|c| c.project.is_some()) else { return div().p(px(14.0)).child(note(t!("Abre una conversación con un proyecto y aquí verás lo que cambia, su rama y su pull request."), cx)).into_any_element() };
        let git = &c.ship.git;
        if !git.is_object() { return div().p(px(14.0)).child(note(t!("Sin git no hay ramas ni pull request, pero puedes deshacer los cambios de cada respuesta."), cx)).into_any_element(); }
        let of = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_owned();
        let (dirty, busy) = (git["dirty"].as_u64().unwrap_or(0), !c.ship.busy.is_empty());
        let (branch, trunk, pull) = (of(git, "branch"), of(git, "trunk"), c.ship.pull.clone());
        let has = pull["state"] == "OPEN";
        let github = of(git, "remote").contains("github");
        let mut out = div().id("changes").flex_1().min_h_0().overflow_y_scroll().px(px(14.0)).pb(px(14.0)).flex().flex_col().gap(px(10.0));
        out = out.child(div().flex().items_center().gap(px(6.0)).child(glyph("git-branch", 18.0, l.ink)).child(div().min_w_0().truncate().child(branch.clone())).child(div().flex_1()).child(note(if dirty == 0 { t!("Sin cambios por confirmar").into() } else { tf!("{} por confirmar", bruh_core::desk::counted(dirty as usize)) }, cx)));
        if c.copy.is_some() {
            out = out.child(card(cx).child(note(t!("Trabaja en una copia aparte. Tu proyecto sigue como lo tenías."), cx)).child(div().flex().flex_wrap().gap(px(8.0))
                .child(button("bring", t!("Unir al proyecto"), true, cx).on_click(cx.listener(|room, _, _, cx| { let Some(id) = room.chat.clone() else { return }; room.later(cx, move |d| d.bring(&id).map(|n| if n == 0 { t!("No había nada nuevo. Quité la copia.").into() } else { tf!("Uní {} y quité la copia.", bruh_core::desk::counted(n)) })); })))
                .child(button("drop", if self.risky.as_deref() == Some("copia") { t!("Descartar de verdad") } else { t!("Descartar la copia") }, false, cx).on_click(cx.listener(|room, _, _, cx| {
                    let Some(id) = room.chat.clone() else { return };
                    // The first click only asks.
                    if room.risky.as_deref() != Some("copia") { room.risky = Some("copia".into()); return cx.notify(); }
                    room.risky = None; room.later(cx, move |d| d.drop_copy(&id, true).map(|_| t!("Quité la copia. El proyecto no cambió.").into()));
                })))));
        }
        if has { out = out.child(self.pull(c, &pull, cx)); }
        let unpushed = git["unpushed"].as_u64().unwrap_or(0);
        if dirty > 0 || unpushed > 0 || (!has && github && branch != trunk) {
            let mut form = card(cx).child(title(if has { t!("Subir a la pull request") } else if github { t!("Confirmar y abrir una pull request") } else { t!("Confirmar") }, cx)).child(Input::new(&self.fields.message));
            if !has && github { form = form.child(Input::new(&self.fields.title)).child(Textarea::new(&self.fields.body)); }
            let up = |pull: bool, draft: bool| cx.listener(move |room: &mut Room, _: &ClickEvent, _, cx| {
                let Some(id) = room.chat.clone() else { return };
                let (message, name, body) = (room.fields.message.read(cx).value().trim().to_string(), room.fields.title.read(cx).value().trim().to_string(), room.fields.body.read(cx).value().to_string());
                let name = if name.is_empty() { message.clone() } else { name };
                if message.is_empty() && name.is_empty() { room.notice = Some(t!("Escribe qué cambia.").into()); return cx.notify(); }
                room.desk.ship(&id, Shipment { message: if message.is_empty() { name.clone() } else { message }, pull: pull.then_some((name, body)), draft });
                cx.notify();
            });
            let mut row = div().flex().flex_wrap().gap(px(8.0));
            if !has && github { row = row.child(button("open", t!("Abrir pull request"), true, cx).on_click(up(true, false))).child(button("draft", t!("Como borrador"), false, cx).on_click(up(true, true))); }
            row = row.child(button("push", t!("Confirmar y subir"), has, cx).on_click(up(false, false)));
            out = out.child(form.child(row.when(busy, |d| d.opacity(0.45))).child(note(t!("No sale nada de este equipo hasta que pulses."), cx)));
        }
        if busy { out = out.child(div().flex().items_center().gap(px(8.0)).child(dot("ship", l.ink, true, cx)).child(note(c.ship.busy.clone(), cx))); }
        if !c.ship.problem.is_empty() { out = out.child(note(c.ship.problem.clone(), cx).text_color(l.bad)); }
        out.into_any_element()
    }
    fn pull(&mut self, c: &Chat, pull: &Value, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let url = pull["url"].as_str().unwrap_or("").to_owned();
        let failed = pull["verdict"] == "failed";
        let (line, ink) = match pull["verdict"].as_str().unwrap_or("") { "ok" => (t!("Las comprobaciones pasaron"), l.good), "failed" => (t!("Fallan comprobaciones"), l.bad), "running" => (t!("Comprobando…"), l.wait), _ => (t!("Sin comprobaciones"), l.soft) };
        let id = c.id.clone();
        card(cx).child(crate::feel::stir("pull", div().id("pull").flex().items_center().gap(px(8.0)).cursor_pointer().child(glyph("git-pull-request", 18.0, l.ink)).child(div().flex_1().min_w_0().truncate().child(format!("#{} {}", pull["number"], pull["title"].as_str().unwrap_or("")))).child(glyph("arrow-up-right", 16.0, l.soft)).on_click(move |_, _, cx| if url.starts_with("https://") { cx.open_url(&url) })))
            .child(div().flex().items_center().gap(px(7.0)).text_size(px(12.5)).child(dot("verdict", ink, pull["verdict"] == "running", cx)).child(line))
            .children(pull["checks"].as_array().into_iter().flatten().take(12).map(|k| { let (name, ink) = match k["state"].as_str().unwrap_or("") { "ok" => ("check", l.good), "failed" => ("x", l.bad), _ => ("ellipsis", l.wait) }; div().flex().items_center().gap(px(7.0)).pl(px(2.0)).text_size(px(12.5)).text_color(l.soft).child(glyph(name, 14.0, ink)).child(div().min_w_0().truncate().child(k["name"].as_str().unwrap_or("").to_owned())) }).collect::<Vec<_>>())
            .when(pull["conflict"] == true, |d| d.child(note(t!("Choca con la rama principal."), cx).text_color(l.bad)))
            .when(failed, |d| { let id = id.clone(); d.child(div().flex().child(button("repair", t!("Arreglar lo que falla"), true, cx).on_click(cx.listener(move |room, _, _, _| room.desk.repair(&id, false))))) })
            .child(Switch::new("auto", c.ship.fix).small(cx).label(t!("Corregir automáticamente")).on_change(cx.listener(move |room, on: &bool, _, cx| { room.desk.autofix(&id, *on); cx.notify(); }))).into_any_element()
    }

    /// A new conversation starts with nothing beside it, whatever was open in the one before.
    pub(crate) fn shut_panel(&mut self, cx: &mut Context<Self>) {
        self.parts.sides.shut_place();
        if matches!(self.side, Some(Side::Settings | Side::Routines)) { self.parts.sides.forget_beside(); } else { self.side = None; }
        cx.notify();
    }

    /// Saves the outgoing conversation's right-panel state before `self.chat` changes.
    pub(crate) fn save_panel(&mut self) -> Option<Side> {
        let prev = self.side;
        if matches!(prev, Some(Side::Settings | Side::Routines)) { return prev; }
        // From an agent another conversation is opened: what was beside it is the agent's.
        if let Some(agent) = self.parts.sides.agent.take() { self.keep_agent_panel(&agent); return prev; }
        let key = self.chat.clone().unwrap_or_default();
        match prev {
            Some(side) => { self.parts.sides.panels.insert(key.clone(), side); }
            None => { self.parts.sides.panels.remove(&key); }
        }
        if let Some(helper) = self.parts.crew.helper.take() {
            if crate::crew::helpers::crew_with(self, &helper).iter().any(|h| h.id == helper) {
                self.parts.crew.helpers_by_chat.insert(key, helper);
            }
        }
        prev
    }

    fn keep_agent_panel(&mut self, agent: &str) {
        let key = format!("agent {agent}");
        match self.side { Some(side) => { self.parts.sides.panels.insert(key, side); } None => { self.parts.sides.panels.remove(&key); } }
    }
    /// What an open panel shows with that agent in front. Closed stays closed.
    pub(crate) fn panel_of_agent(&self, prev: Option<Side>) -> Option<Side> {
        let agent = self.parts.sides.agent.as_ref()?;
        choose_for_agent(prev, self.parts.sides.panels.get(&format!("agent {agent}")).copied())
    }
    /// The panel goes with what is in front. The chat of an agent has its own, and coming back to the conversation brings back what it had.
    pub(crate) fn follow_front(&mut self, cx: &mut Context<Self>) {
        use crate::{crew::At, stage::Page};
        if matches!(self.side, Some(Side::Settings | Side::Routines)) { return; }
        let now = match (self.parts.stage.page, &self.parts.crew.at) {
            (Page::Agents, At::Chat(id)) => Some(bruh_core::crew::owner(id).to_owned()),
            // On the way from one agent to another nothing moves.
            (Page::Agents, _) => return,
            _ => None,
        };
        if now == self.parts.sides.agent { return; }
        let prev = self.save_panel();
        self.parts.sides.agent = now;
        if self.parts.sides.agent.is_some() { self.side = self.panel_of_agent(prev); cx.notify(); } else { self.switch_panel(prev, cx); }
    }

    /// Adapts the right-side panel to the newly active conversation (`self.chat`) so agents, files, tasks or asides from
    /// another thread never bleed across. Runs after `self.changed(...)` so outputs/asides for the new thread are up to date.
    pub(crate) fn switch_panel(&mut self, prev: Option<Side>, cx: &mut Context<Self>) {
        self.parts.sides.jobs = Default::default();
        if self.chat.is_none() { self.parts.crew.helper = None; return self.shut_panel(cx); }
        if matches!(prev, Some(Side::Settings | Side::Routines)) { return; }
        let key = self.chat.clone().unwrap_or_default();

        // Restore this thread's remembered helper only if it actually belongs to this thread.
        let remembered_helper = self.parts.crew.helpers_by_chat.get(&key).cloned()
            .filter(|id| crate::crew::helpers::crew_with(self, id).iter().any(|h| h.id == *id));
        let live_helpers = crate::crew::helpers::of_chat(self);
        let any_helpers = if !live_helpers.is_empty() { live_helpers.clone() } else { crate::crew::helpers::latest_of_chat(self) };
        self.parts.crew.helper = remembered_helper.or_else(|| any_helpers.first().map(|h| h.id.clone()));

        let has_changes = self.of(|c| c.project.as_deref().is_some_and(|p| bruh_core::snapshot::Album::suits(std::path::Path::new(p)))).unwrap_or(false);
        let ctx = ThreadPanelContext {
            loose: sides::loose(self),
            has_any_helpers: !any_helpers.is_empty(),
            has_jobs: jobs::any(self),
            has_outputs: !self.parts.outputs.all.is_empty(),
            has_file: crate::outputs::has_file(self),
            has_changes,
            has_asides: crate::aside::many(self) > 0,
            can_aside: crate::aside::can(self),
            simulator_allowed: crate::simulator::allowed(self),
            has_threads: threads::any(self),
            has_project: crate::pulls::folder(self).is_some(),
            has_pull: crate::pulls::number(self).is_some(),
        };
        let saved = self.parts.sides.panels.get(&key).copied();
        let next = choose_panel(prev, saved, ctx);

        match next {
            Some(Side::File) => {
                if !crate::outputs::restore_file(self, cx) && !crate::outputs::first(self, cx) {
                    self.side = Some(Side::Home);
                }
            }
            Some(Side::Helper) => {
                if self.parts.crew.helper.is_none() {
                    self.parts.crew.helper = any_helpers.first().map(|h| h.id.clone());
                }
                self.side = if self.parts.crew.helper.is_some() { Some(Side::Helper) } else { Some(Side::Home) };
            }
            other => { self.side = other; }
        }
        cx.notify();
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ThreadPanelContext {
    /// It has no folder: beside it goes what it made, and nothing else comes along from the one before.
    pub loose: bool,
    pub has_any_helpers: bool,
    pub has_jobs: bool,
    pub has_outputs: bool,
    pub has_file: bool,
    pub has_changes: bool,
    pub has_asides: bool,
    pub can_aside: bool,
    pub simulator_allowed: bool,
    pub has_threads: bool,
    pub has_project: bool,
    pub has_pull: bool,
}

fn panel_valid_for_thread(side: Side, ctx: ThreadPanelContext) -> bool {
    match side {
        Side::Helper => ctx.has_any_helpers,
        Side::Tasks => ctx.has_jobs,
        Side::File => ctx.has_file || ctx.has_outputs,
        Side::Changes => ctx.has_changes || ctx.has_outputs,
        Side::Aside => ctx.has_asides || ctx.can_aside,
        Side::Simulator => ctx.simulator_allowed,
        Side::Home | Side::Terminal | Side::Web | Side::Canvas => true,
        Side::Computer => crate::computer::possible(),
        Side::Threads => ctx.has_threads,
        Side::Pulls | Side::Library => ctx.has_project,
        Side::Pull => ctx.has_pull,
        Side::Settings | Side::Routines => false,
    }
}

/// Decides which right-side panel should be shown when switching to a thread. Only the user opens it: closed stays closed,
/// and one that is open changes what it shows only for this thread's own panel or the same kind as before.
pub(crate) fn choose_panel(prev: Option<Side>, saved: Option<Side>, ctx: ThreadPanelContext) -> Option<Side> {
    if matches!(prev, Some(Side::Settings | Side::Routines)) { return prev; }
    let prev = prev?;
    let remembered = saved.filter(|&s| s != Side::Home && panel_valid_for_thread(s, ctx));
    if ctx.loose { return remembered.or(ctx.has_outputs.then_some(Side::File)); }
    Some(remembered.unwrap_or(match prev {
        _ if panel_valid_for_thread(prev, ctx) => prev,
        // From an agent or from another pull request, the nearest thing this one has.
        Side::Threads | Side::Pulls | Side::Pull if ctx.has_pull => Side::Pull,
        Side::Pull if ctx.has_project => Side::Pulls,
        _ => Side::Home,
    }))
}

/// The same with an agent in front: what it had, a tool that is of nobody, or its conversations.
fn choose_for_agent(prev: Option<Side>, saved: Option<Side>) -> Option<Side> {
    let prev = prev?;
    let own = |s: &Side| matches!(s, Side::Threads | Side::Pulls | Side::Web | Side::Terminal | Side::Canvas | Side::Computer);
    Some(saved.filter(own).unwrap_or(match prev { Side::Pull => Side::Pulls, prev if own(&prev) => prev, _ => Side::Threads }))
}

#[cfg(test)]
mod panel_switch_tests {
    use super::{Side, ThreadPanelContext, choose_panel};

    #[test]
    fn browser_keeps_its_tab_and_device_controls_at_minimum_width() {
        assert_eq!(super::tab_limit(240.0, Side::Web, true), 2);
        assert!(super::tab_limit(240.0, Side::Web, false) >= 4);
        assert!(super::tab_limit(560.0, Side::Web, true) >= 9);
    }

    #[test]
    fn with_no_folder_only_what_it_made_is_beside_it() {
        let loose = ThreadPanelContext { loose: true, ..Default::default() };
        for prev in [Side::Home, Side::Terminal, Side::Web, Side::Changes] { assert_eq!(choose_panel(Some(prev), None, loose), None); }
        let made = ThreadPanelContext { has_outputs: true, ..loose };
        assert_eq!(choose_panel(Some(Side::Terminal), None, made), Some(Side::File));
        // What the user opened there comes back, and closed stays closed.
        assert_eq!(choose_panel(Some(Side::Home), Some(Side::Web), made), Some(Side::Web));
        assert_eq!(choose_panel(None, None, made), None);
    }
    #[test]
    fn switching_from_helper_to_empty_thread_opens_home_not_other_agent() {
        let empty = ThreadPanelContext::default();
        assert_eq!(choose_panel(Some(Side::Helper), None, empty), Some(Side::Home));
    }

    #[test]
    fn an_open_panel_keeps_its_kind_or_goes_home_and_never_jumps_to_other_content() {
        let with_agent = ThreadPanelContext { has_any_helpers: true, ..Default::default() };
        assert_eq!(choose_panel(Some(Side::Helper), None, with_agent), Some(Side::Helper));

        let with_outputs = ThreadPanelContext { has_outputs: true, has_changes: true, has_any_helpers: true, ..Default::default() };
        assert_eq!(choose_panel(Some(Side::Home), None, with_outputs), Some(Side::Home));
        assert_eq!(choose_panel(Some(Side::Tasks), None, with_outputs), Some(Side::Home));
        assert_eq!(choose_panel(Some(Side::Changes), None, with_outputs), Some(Side::Changes));
    }

    #[test]
    fn switching_with_panel_closed_keeps_it_closed() {
        let all = ThreadPanelContext { has_any_helpers: true, has_outputs: true, has_changes: true, ..Default::default() };
        assert_eq!(choose_panel(None, None, all), None);
        assert_eq!(choose_panel(None, Some(Side::Changes), all), None);
        assert_eq!(choose_panel(None, Some(Side::Helper), all), None);
    }

    #[test]
    fn with_an_agent_in_front_the_panel_shows_its_conversations_and_nothing_of_the_one_behind() {
        use super::choose_for_agent;
        assert_eq!(choose_for_agent(None, Some(Side::Threads)), None);
        for of_chat in [Side::Home, Side::Changes, Side::File, Side::Tasks, Side::Helper, Side::Aside] { assert_eq!(choose_for_agent(Some(of_chat), None), Some(Side::Threads)); }
        assert_eq!(choose_for_agent(Some(Side::Web), None), Some(Side::Web));
        assert_eq!(choose_for_agent(Some(Side::Pull), None), Some(Side::Pulls));
        assert_eq!(choose_for_agent(Some(Side::Changes), Some(Side::Pulls)), Some(Side::Pulls));
    }

    #[test]
    fn from_an_agent_to_a_conversation_its_pull_request_takes_the_place_of_the_threads() {
        let ship = ThreadPanelContext { has_project: true, has_pull: true, ..Default::default() };
        let project = ThreadPanelContext { has_project: true, ..Default::default() };
        assert_eq!(choose_panel(Some(Side::Threads), None, ship), Some(Side::Pull));
        assert_eq!(choose_panel(Some(Side::Threads), None, project), Some(Side::Home));
        assert_eq!(choose_panel(Some(Side::Pull), None, project), Some(Side::Pulls));
        assert_eq!(choose_panel(Some(Side::Pulls), None, project), Some(Side::Pulls));
        assert_eq!(choose_panel(Some(Side::Pull), None, ThreadPanelContext::default()), Some(Side::Home));
        // What it had open before goes first.
        assert_eq!(choose_panel(Some(Side::Threads), Some(Side::Terminal), ship), Some(Side::Terminal));
    }

    #[test]
    fn workspace_tools_stay_open_when_target_thread_has_no_saved_panel() {
        let empty = ThreadPanelContext::default();
        assert_eq!(choose_panel(Some(Side::Terminal), None, empty), Some(Side::Terminal));
        assert_eq!(choose_panel(Some(Side::Web), None, empty), Some(Side::Web));
        // But if the target thread explicitly had its own content panel, restore it.
        let with_file = ThreadPanelContext { has_file: true, ..Default::default() };
        assert_eq!(choose_panel(Some(Side::Terminal), Some(Side::File), with_file), Some(Side::File));
    }
}
