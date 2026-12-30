//! The panel with nothing chosen: what can be opened in it, each with its keys (`PanelHome.swift`).
use super::super::*;
use crate::{hotkeys::Act, feel::tap, speech::{Edge, tip}};
use bruh_core::snapshot::Album;

/// As many digits as the system writes them: from ten thousand, in groups.
pub(super) fn grouped(n: u32) -> String {
    let digits = n.to_string();
    if digits.len() < 5 { return digits; }
    digits.char_indices().flat_map(|(i, c)| [(i > 0 && (digits.len() - i) % 3 == 0).then_some(if bruh_lang::now() == bruh_lang::Lang::Es { '.' } else { ',' }), Some(c)]).flatten().collect()
}

impl Room {
    pub(super) fn home(&mut self, wide: f32, cx: &mut Context<Self>) -> AnyElement {
        let rows = self.home_rows(false, wide, cx);
        let l = Look::of(cx);
        div().id("panel-tools").flex_1().min_h_0().overflow_y_scroll()
            .child(div().w_full().flex().flex_col().items_center().px(px(if wide < 300.0 { 8.0 } else { 16.0 })).py(px(20.0))
                .child(div().w_full().max_w(px(360.0)).flex().flex_col().gap(px(3.0))
                    .child(div().px(px(10.0)).pb(px(9.0)).text_size(px(17.0)).font_weight(FontWeight::SEMIBOLD).text_color(l.ink).child(t!("Herramientas")))
                    .children(rows))).into_any_element()
    }

    /// Floating glass popover anchored under the `+` button in the right panel capsule.
    pub(crate) fn plus_popover(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = self.parts.sides.plus.shown.value().clamp(0.0, 1.0);
        if t <= 0.005 { return None; }
        let anchor = self.parts.sides.plus.anchor.get();
        if f32::from(anchor.size.width) <= 0.0 { return None; }
        let l = Look::of(cx);
        let rows = self.home_rows(true, 296.0, cx);
        let card_cell = self.parts.sides.plus.card.clone();
        let card_read = self.parts.sides.plus.card.clone();
        let anchor_cell = self.parts.sides.plus.anchor.clone();
        let me = cx.weak_entity();
        let watch = canvas(
            move |b, _, _| card_cell.set(b),
            move |_, _, window, _| {
                let (card_rect, anchor_rect, me) = (card_read.clone(), anchor_cell.clone(), me.clone());
                // Whether the pointer is in it is told by where it is. `on_hover` says no as soon as it is over a row, which covers
                // what it is on, and the menu closed under the hand that came to it.
                let (within, over) = (card_rect.clone(), me.clone());
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| if phase == DispatchPhase::Capture {
                    let mut reach = within.get();
                    (reach.origin.y, reach.size.height) = (reach.origin.y - px(6.0), reach.size.height + px(6.0));
                    let on = reach.contains(&e.position);
                    let _ = over.update(cx, |room, cx| if room.parts.sides.plus.over_menu != on { crate::sides::plus_menu_hover(room, on, cx) });
                });
                let left = me.clone();
                window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| if phase == DispatchPhase::Capture {
                    let _ = left.update(cx, |room, cx| if room.parts.sides.plus.over_menu { crate::sides::plus_menu_hover(room, false, cx) });
                });
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture
                        && !card_rect.get().contains(&e.position)
                        && !anchor_rect.get().contains(&e.position)
                    {
                        let pinned = me.update(cx, |room, cx| {
                            let was_pinned = room.parts.sides.plus.pinned;
                            if room.parts.sides.close_plus() { cx.notify(); }
                            was_pinned
                        }).unwrap_or(false);
                        // Keep the dismissal click from leaking into a composited native view underneath (e.g. the iOS Simulator).
                        if pinned { window.prevent_default(); }
                    }
                });
            },
        ).absolute().inset_0();
        let card = floating(&l, 14.0, 0.10).relative().w(px(296.0)).p(px(6.0))
            .flex().flex_col().gap(px(2.0))
            .shadow(vec![shadow(0.18, 16.0, 5.0)]).when(t < 0.999, |d| d.opacity(t))
            .child(watch)
            .child(div().id("panel-tools-list").max_h(window.viewport_size().height - px(80.0)).overflow_y_scroll().flex().flex_col().gap(px(2.0)).children(rows));
        // Transparent top bridge (6 px) connects `+` directly to the card so moving straight down never drops hover.
        let bridge = div().id("plus-popover").occlude().pt(px(6.0))
            .child(card);
        let x = px(f32::from(anchor.left()).round());
        let y = px((f32::from(anchor.bottom()) - 5.0 * (1.0 - t)).round());
        Some(deferred(anchored().position(point(x, y)).snap_to_window_with_margin(px(8.0)).child(bridge)).with_priority(3).into_any_element())
    }

    fn home_rows(&mut self, compact: bool, wide: f32, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let l = Look::of(cx);
        let active_side = self.side;
        let here = self.of(|c| c.project.clone()).flatten().or_else(|| self.chat.is_none().then(|| self.new.project.clone()).flatten());
        // The canvas opens as the one of the project, unless it is freed here. Another project is tied again.
        if self.parts.sides.freed.is_some() && self.parts.sides.freed != here { self.parts.sides.freed = None; }
        let free = self.parts.sides.freed.is_some();
        let (files, added, removed) = self.parts.sides.counts.as_ref().map(|c| (c.1, c.2, c.3)).unwrap_or_default();
        let results = self.parts.outputs.all.len();
        let beside = crate::aside::many(self);
        let figures = || div().flex().flex_none().gap(px(5.0)).text_size(px(12.0)).whitespace_nowrap().font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])));
        let counts = (files > 0).then(|| figures()
            .when(added > 0, |d| d.child(div().text_color(l.good).child(format!("+{}", grouped(added))))).when(removed > 0, |d| d.child(div().text_color(l.bad).child(format!("−{}", grouped(removed))))).into_any_element());
        let many = (results > 0).then(|| figures().text_color(l.soft).child(results.to_string()).into_any_element());
        let tied = (!free).then(|| here.clone()).flatten().map(|p| {
            let label = div().min_w_0().truncate().text_size(px(12.0)).text_color(l.soft).child(name_of(&p));
            let folder = p;
            let said = tf!("Desvincular de {name}", name = name_of(&folder));
            let untie = tap("plus-untie", move |p, _, _| div().size(px(20.0 * p.scale)).flex().items_center().justify_center().rounded_full().bg(l.ink.opacity(if p.held { 0.20 } else { 0.12 * p.light }))
                .child(glyph("x", 12.0 * p.scale, l.soft))).size(px(20.0))
                .on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); room.parts.sides.freed = Some(folder.clone()); cx.notify(); }));
            div().min_w_0().flex().items_center().gap(px(4.0)).child(label).child(tip("plus-untie-tip", said).edge(Edge::Center).child(untie)).into_any_element()
        }).or_else(|| free.then(|| here.as_ref()).flatten().map(|folder| {
            let folder = folder.clone();
            let said = tf!("Asociar a {name}", name = name_of(&folder));
            let retie = tap("plus-retie", move |p, _, _| div().size(px(20.0 * p.scale)).flex().items_center().justify_center().rounded_full().bg(l.ink.opacity(if p.held { 0.20 } else { 0.12 * p.light }))
                .child(glyph("link", 12.0 * p.scale, l.soft))).size(px(20.0))
                .on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); room.parts.sides.freed = None; cx.notify(); }));
            tip("plus-retie-tip", said).edge(Edge::Center).child(retie).into_any_element()
        }));
        let keys = |act| crate::hotkeys::of(act).filter(|_| wide >= 286.0).map(|k| k.caps().split(' ').map(|k| SharedString::from(k.to_owned())).collect::<Vec<_>>()).unwrap_or_default();
        let changes = here.as_ref().is_some_and(|p| Album::suits(std::path::Path::new(p)));
        let helpers = !crate::crew::helpers::latest_of_chat(self).is_empty();
        // Show only the host, never the query or path of a page.
        let site = url::Url::parse(&self.web.address).ok().and_then(|url| url.host_str().map(|host| {
            div().min_w_0().truncate().text_size(px(12.0)).text_color(l.soft).child(host.to_owned()).into_any_element()
        }));
        // With an agent in front, nothing of the conversation behind it.
        let agent = self.parts.sides.agent.is_some();
        let (changes, results, helpers) = (changes && !agent, if agent { 0 } else { results }, helpers && !agent);
        let threads = super::threads::count(self);
        crate::library::follow(self, cx);
        let documents = crate::library::count(self);
        let threads = (agent || threads > 0).then(|| (Side::Threads, "git-fork", t!("Hilos"), vec![], (threads > 0).then(|| figures().text_color(l.soft).child(threads.to_string()).into_any_element())));
        let all = [
            threads,
            crate::pulls::folder(self).is_some().then_some((Side::Pulls, "git-pull-request", t!("Pull requests"), vec![], None)),
            changes.then_some((Side::Changes, "diff", t!("Cambios"), keys(Act::Changes), counts)),
            (results > 0).then_some((Side::File, "doc.richtext", t!("Resultados"), vec![], many)),
            (!agent && here.is_some()).then(|| (Side::Library, "files", t!("Documentos"), vec![], (documents > 0).then(|| figures().text_color(l.soft).child(documents.to_string()).into_any_element()))),
            Some((Side::Web, "globe", t!("Navegador"), vec![], site)),
            Some((Side::Terminal, "square-terminal", t!("Terminal"), keys(Act::Terminal), None)),
            Some((Side::Canvas, "shapes", t!("Lienzo"), keys(Act::Canvas), tied)),
            (helpers || active_side == Some(Side::Helper)).then_some((Side::Helper, "users", t!("Agentes"), vec![], None)),
            (!agent && super::jobs::any(self) || active_side == Some(Side::Tasks)).then_some((Side::Tasks, "activity", t!("Tareas"), vec![], None)),
            (!agent && crate::aside::can(self)).then(|| (Side::Aside, "messages-square", t!("Al margen"), vec![], (beside > 0).then(|| figures().text_color(l.soft).child(beside.to_string()).into_any_element()))),
            (!agent && crate::simulator::allowed(self)).then_some((Side::Simulator, "smartphone", t!("Simulador"), vec![], None)),
            crate::computer::possible().then_some((Side::Computer, "monitor", t!("Computadora"), vec![], None)),
        ];
        let row_h = if compact { 34.0 } else { 44.0 };
        let radius = if compact { 9.0 } else { 10.0 };
        let pad_x = if compact { 9.0 } else { 10.0 };
        let text_sz = if compact { 13.0 } else { 13.5 };
        all.into_iter().flatten().map(|(which, name, words, keys, note)| {
            let current = compact && active_side == Some(which);
            let id = SharedString::from(format!("panel-tool-{compact}-{which:?}"));
            let line = tap(id, move |p, _, _| {
                let key = |words: SharedString| div().min_w(px(18.0)).h(px(18.0)).px(px(4.0)).flex().flex_none().items_center().justify_center().rounded(px(5.0)).border_1().border_color(l.ink.opacity(0.14)).text_size(px(10.5)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(words);
                let fill = if current { 0.055 + 0.045 * p.light } else { 0.07 * p.light };
                div().w(relative(p.scale)).h(px(row_h * p.scale)).flex().items_center().gap(px(10.0)).px(px(pad_x)).rounded(px(radius)).bg(l.ink.opacity(fill)).when(p.held, |d| d.opacity(0.82))
                    .child(div().w(px(20.0)).flex().flex_none().items_center().justify_center().when(!compact, |d| d.size(px(30.0)).rounded(px(9.0)).bg(l.ink.opacity(0.055))).child(glyph(name, 17.0, l.ink)))
                    .child(div().flex_none().whitespace_nowrap().text_size(px(text_sz)).when(current || !compact, |d| d.font_weight(FontWeight::MEDIUM)).child(words)).children(note).child(div().flex_1().min_w_0())
                    .when(current, |d| d.child(glyph("check", 14.0, l.ink)))
                    .when(!current && keys.is_empty() && !compact, |d| d.child(glyph("chevron-right", 14.0, l.soft)))
                    .when(!current && !keys.is_empty(), |d| d.child(div().flex().flex_none().gap(px(3.0)).children(keys.iter().map(|k| key(k.clone())))))
            }).w_full().flex_none().h(px(row_h)).aria_label(words)
                .on_click(cx.listener(move |room, _, window, cx| {
                    room.parts.sides.close_plus();
                    if current { cx.notify(); return; }
                    match which {
                        Side::Aside => crate::aside::open(room, window, cx),
                        Side::Changes => crate::review::open_project(room, cx),
                        Side::Library => crate::library::open(room, cx),
                        Side::File => { crate::outputs::first(room, cx); }
                        Side::Terminal => room.open_terminal(cx),
                        Side::Canvas => { let here = if free { None } else { crate::canvas::project(room) }; crate::canvas::belong(room, here, cx) }
                        Side::Computer => room.open_computer(cx),
                        Side::Web => room.open_web(window, cx),
                        Side::Simulator => room.open_simulator(cx),
                        _ => room.turn_to(which, cx),
                    }
                }));
            line.into_any_element()
        }).collect()
    }
}
