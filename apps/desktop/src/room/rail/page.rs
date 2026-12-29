//! The page «Conversaciones» of the card and of the room, as `ConversationList.swift` when it is not the narrow one: the field that
//! finds, each project with its name over its own, what each says and the done ones under them.
use super::{rows::{fade_in, green, orange}, *};
use crate::sides::{self, dust, list::{fold, place}};
use gpui_component::input::{InputEvent, InputState};
use std::{collections::HashMap, rc::Rc};

/// How many of each project show at first.
const FEW: usize = 4;

/// What the page keeps while it is in sight.
struct Page { search: Entity<InputState>, fresh: bool }

impl Room {
    pub(crate) fn listing(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        sides::sweep(self, window, cx);
        let page = window.use_keyed_state("conversations-page", cx, |window, cx: &mut Context<Page>| {
            let search = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Buscar en tus conversaciones")));
            cx.subscribe(&search, |_, _, e: &InputEvent, cx| if matches!(e, InputEvent::Change) { cx.notify() }).detach();
            Page { search, fresh: true }
        });
        let search = page.read(cx).search.clone();
        if page.read(cx).fresh {
            page.update(cx, |p, _| p.fresh = false);
            // What was opened or asked the last time does not stay.
            let s = &mut self.parts.sides;
            s.wide.retain(|k| !k.starts_with("page:"));
            (s.asking, s.page_search) = (None, Some(search.clone()));
        }
        let query = search.read(cx).value().to_string();
        let l = Look::of(cx);
        let (all, said) = self.page_found(&query);
        let open = self.of(|c| c.project.clone()).flatten().or_else(|| self.chat.is_none().then(|| self.new.project.clone()).flatten());
        let marks = &self.parts.sides.marks;
        let parts = list::parts(all, open.as_deref(), |e| marks.rank(&e.id, e.project.as_deref().unwrap_or("")));
        let ash = dust::Ash::default();
        self.parts.sides.ash = ash.clone();

        let mut out = div().relative().w_full().flex().flex_col();
        if parts.is_empty() {
            let words = if !query.is_empty() { t!("Sin coincidencias") } else { t!("Aún no hay conversaciones") };
            out = out.child(div().p(px(16.0)).flex().justify_center().text_size(px(13.0)).line_height(px(16.0)).text_color(l.soft).child(words));
        }
        for (project, rows) in parts {
            out = out.child(self.part_title(project.as_deref(), &rows, cx));
            let key = format!("page:{}", project.clone().unwrap_or_default());
            let more = query.is_empty() && rows.len() > FEW + 1;
            let lines: Vec<AnyElement> = rows.iter().take(if more { FEW } else { rows.len() }).map(|e| self.page_row(e, said.get(&e.id), cx)).collect();
            out = out.children(lines);
            if more {
                let rest: Vec<AnyElement> = rows.iter().skip(FEW).map(|e| self.page_row(e, said.get(&e.id), cx)).collect();
                let light = self.parts.sides.light(&key, cx);
                out = out.child(drawer(SharedString::from(key.clone()), self.parts.sides.wide.contains(&key), move || div().flex().flex_col().children(rest).into_any_element()))
                    .child(lit(&light, l.ink.opacity(0.06)).child(self.more_line(&key, rows.len() - FEW, &light, cx)));
            }
        }
        if let Some(id) = self.parts.sides.asking.clone() { let width = self.parts.sides.page_width.get(); sides::prepare(self, &id, width, false, window, cx); }

        let written = !query.is_empty();
        let field = div().h(px(32.0)).flex_none().flex().items_center().gap(px(7.0)).px(px(8.0)).rounded_full().bg(l.ink.opacity(0.06))
            .on_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" {
                cx.stop_propagation();
                if let Some(f) = room.parts.sides.page_search.clone() { f.update(cx, |f, cx| f.set_value("", window, cx)); }
                room.fields.text.update(cx, |f, cx| f.focus(window, cx));
                cx.notify();
            }))
            .child(glyph("magnifyingglass", 16.0, l.soft))
            .child(div().flex_1().min_w_0().text_size(px(13.0)).child(Input::new(&search).appearance(false).px_0().text_size(px(13.0))))
            .when(written, |d| d.child(crate::feel::stir("page-unsearch", div().id("page-unsearch").flex_none().cursor_pointer().active(|s| s.opacity(0.82)).child(glyph("xmark.circle.fill", 16.0, l.soft))
                .on_click(cx.listener(|room, _, window, cx| { if let Some(f) = room.parts.sides.page_search.clone() { f.update(cx, |f, cx| f.set_value("", window, cx)); } cx.notify(); })))));
        div().size_full().flex().flex_col().gap(px(8.0)).child(field)
            .child(div().id("page-scroll").flex_1().min_h_0().overflow_y_scroll().child(out.child(dust::layer(&ash))))
            .into_any_element()
    }
    /// The conversations the words find, and what each says under its name: the piece where they are, or how long ago it was used.
    fn page_found(&self, query: &str) -> (Vec<Entry>, Rc<HashMap<String, SharedString>>) {
        let (now, wanted) = (now(), fold(query.trim()));
        // Reading every conversation costs, and the pointer alone draws this again: the same question a moment later has its answer.
        let asked = (self.desk.turn(), query.to_owned(), (now / 20.0) as i64);
        let known = self.parts.sides.paged.borrow().as_ref().filter(|(a, _)| *a == asked).map(|(_, s)| s.clone());
        let said: Rc<HashMap<String, SharedString>> = known.unwrap_or_else(|| Rc::new(self.desk.read(|state| state.talks().filter_map(|c| {
            // The name of a project finds all of its conversations.
            let named = !query.is_empty() && c.project.as_deref().is_some_and(|p| fold(&place(Some(p))).contains(&wanted));
            let piece = if named { String::new() } else { list::snippet(query, &c.title, c.items.iter().map(|i| i.text.as_str()))? };
            Some((c.id.clone(), if piece.is_empty() { list::since(c.updated, now).into() } else { piece.into() }))
        }).collect())));
        *self.parts.sides.paged.borrow_mut() = Some((asked, said.clone()));
        let mut all = self.entries("");
        all.retain(|e| said.contains_key(&e.id) || self.parts.sides.gone.iter().any(|g| g.entry.id == e.id));
        (all, said)
    }
    /// The name of a project, how many it has going on and a line to the end.
    fn part_title(&mut self, project: Option<&str>, rows: &[Entry], cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let remaining = rows.iter().filter(|e| !self.parts.sides.gone.iter().any(|g| g.entry.id == e.id)).count();
        let key = project.unwrap_or("");
        let path = match project {
            Some(p) => std::env::home_dir().and_then(|h| std::path::Path::new(p).strip_prefix(h).ok().map(|r| format!("~/{}", r.display()))).unwrap_or_else(|| p.to_owned()),
            None => t!("Conversaciones sin carpeta de trabajo").into(),
        };
        let line = div().w_full().flex().items_center().gap(px(6.0)).px(px(7.0)).pt(px(8.0)).pb(px(4.0)).text_size(px(11.5)).line_height(px(15.0)).when(remaining == 0 && !crate::scenery::on_place(cx), |d| d.opacity(0.42))
            .child(glyph(if project.is_none() { "folder-dashed" } else { "folder" }, 14.0, l.ink))
            .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(place(project)))
            .child(div().flex_none().text_color(l.soft).child(remaining.to_string()))
            .child(div().flex_1().h(px(1.0)).bg(l.ink.opacity(0.10)));
        crate::speech::tip::tip(format!("tip part {key}"), path).child(line).into_any_element()
    }
    /// A conversation: what it is doing, its name and what it says, and its two buttons.
    fn page_row(&mut self, e: &Entry, said: Option<&SharedString>, cx: &mut Context<Self>) -> AnyElement {
        if let Some(g) = self.parts.sides.gone.iter().find(|g| g.entry.id == e.id).cloned() { return self.leaving(g, false, cx); }
        let l = Look::of(cx);
        let id = e.id.clone();
        if self.parts.sides.asking.as_deref() == Some(&id) {
            let card = self.confirm_card(&id, false, true, cx);
            return div().pb(px(4.0)).child(fade_in(SharedString::from(format!("page-q{id}")), card, cx)).into_any_element();
        }
        let current = self.chat.as_ref() == Some(&id);
        let (working, pinned) = (e.status == Status::Working, e.pinned);
        let mark: AnyElement = match e.status {
            Status::Idle => glyph(if current { "message-circle-fill" } else { "message-circle" }, 14.0, if current { l.ink } else { l.soft }).into_any_element(),
            Status::Working => {
                let shape = self.desk.read(|s| crate::speech::matrix::Shape::from_chat(s, &id));
                state_mark_shape(&id, &e.status, shape, cx)
            }
            Status::Waiting => div().size(px(14.0)).flex().items_center().justify_center().child(glyph("hand.raised.fill", 14.0, l.ink)).into_any_element(),
            Status::Ready => glyph("checkmark.circle.fill", 14.0, green(&l, cx).opacity(0.88)).into_any_element(),
            Status::Failed => glyph("exclamationmark.circle.fill", 14.0, orange(&l, cx)).into_any_element(),
        };
        let words = div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
            .child(div().truncate().text_size(px(13.0)).line_height(px(16.0)).font_weight(FontWeight::MEDIUM).text_color(if e.done.is_none() || current { l.ink } else { crate::scenery::quiet_ink(&l, cx) }).child(e.title.clone()))
            .child(div().text_size(px(11.0)).line_height(px(13.0)).text_color(l.soft).line_clamp(2).text_ellipsis().children(said.cloned()));
        let show = id.clone();
        let open = div().id(SharedString::from(format!("page-o{id}"))).flex_1().min_w_0().self_stretch().flex().items_center().gap(px(8.0)).cursor_pointer().active(|s| s.opacity(0.82))
            .child(mark).child(words).child(div().w_0().flex_none())
            .on_click(cx.listener(move |room, _, window, cx| { room.show(Some(show.clone()), window, cx); cx.notify(); }));
        let button = |key: &str| div().id(SharedString::from(format!("page-{key}{id}"))).size(px(26.0)).flex_none().flex().items_center().justify_center();
        let (pin, arch, ask) = (id.clone(), id.clone(), id.clone());
        let pin = button("p").cursor_pointer().active(|s| s.opacity(0.82))
            .child(glyph(if pinned { "pin-fill" } else { "pin" }, 16.0, if pinned { l.ink } else { l.soft }))
            .on_click(cx.listener(move |room, _, _, cx| room.pin(&pin, cx)));
        let archive = button("a").child(glyph("archive", 14.0, l.soft))
            .map(|d| if working { d.opacity(0.5) } else { d.cursor_pointer().active(|s| s.opacity(0.82)).on_click(cx.listener(move |room, _, window, cx| { room.archive_chat(&arch, false, window, cx); })) });
        let bin = button("b").child(glyph("trash", 14.0, l.soft))
            .map(|d| if working { d.opacity(0.5) } else { d.cursor_pointer().active(|s| s.opacity(0.82)).on_click(cx.listener(move |room, _, _, cx| { room.parts.sides.asking = Some(ask.clone()); cx.notify(); })) });
        let named = |key: &str, words: &'static str, what: Stateful<Div>| crate::speech::tip::tip(format!("tip {key}{id}"), words).child(what);
        let passing = crate::scenery::passing(self, &id, "page", 11.0, cx);
        let row = div().pb(px(4.0)).child(div().relative().min_h(px(46.0)).flex().items_center().gap(px(8.0)).px(px(9.0)).rounded(px(11.0)).bg(l.ink.opacity(if current { 0.08 } else { 0.035 }))
            .children(passing).child(open)
            .child(named("pin", if pinned { t!("Desanclar") } else { t!("Anclar arriba") }, pin))
            .child(named("arch", if working { t!("Está trabajando. Detén la tarea para archivarla") } else { t!("Archivar conversación") }, archive))
            .child(named("bin", if working { t!("Está trabajando. Detén la tarea para borrarla") } else { t!("Borrar conversación") }, bin)))
            .when(self.risky.as_ref() == Some(&id), |d| d.child(self.still_has_changes(&id, cx)));
        div().w_full().child(row).into_any_element()
    }
}
