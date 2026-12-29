//! The bar in its two halves: the workspaces, which are the folders of projects with the chats of each, and the chats that have no
//! folder. The pinned ones of both go over them, and the order chosen for the list is the one of both.
use super::{*, rows::Chevron};
use crate::sides::marks::Since;
use crate::life::projects;

/// What the halves are folded with, which no folder may have.
pub(super) const SPACES: &str = "part:spaces";
pub(super) const CHATS: &str = "part:chats";
/// How many chats with no folder are seen at first.
const FEW: usize = 8;

impl Room {
    pub(super) fn halves(&mut self, entries_key: u64, all: &[Entry], cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        if !cx.has_active_drag() { self.parts.sides.target = None; }
        let held = list::pinned(all, &self.parts.sides.marks.pins);
        let light = self.parts.sides.light("recent", cx);
        let pins = (!held.is_empty()).then(|| lit(&light, l.ink.opacity(0.06)).pt(px(geometry::APART)).children(self.pinned_part(&held, "", &light, cx)));
        let (loose, homed): (Vec<Entry>, Vec<Entry>) = all.iter().filter(|e| !e.pinned && e.done.is_none()).cloned().partition(|e| e.project.is_none());
        let shut = |room: &Self, key: &str| room.parts.sides.marks.folded.contains(key);

        let folded = shut(self, SPACES);
        // What is folded is not made, once it has finished folding.
        let body = if self.unfolding("in part:spaces", !folded) { Some(self.project_list(entries_key, all, cx)) } else { None };
        // Folded it says how many folders there are, not how many chats.
        let folders = self.desk.read(|s| s.prefs.spaces.iter().map(String::as_str).chain(all.iter().filter_map(|e| e.project.as_deref())).collect::<HashSet<_>>().len());
        let spaces = self.part_head(SPACES, t!("Proyectos"), folders, folded, None, vec![self.filter_menu(cx), self.spaces_menu(cx)], cx);
        let busy = self.busy(SPACES, &homed, folded, cx);
        let spaces = div().flex().flex_col().child(spaces).child(busy).child(drawer("drawer-spaces", !folded, move || div().flex().flex_col().children(body).into_any_element()));

        let folded = shut(self, CHATS);
        let since = self.parts.sides.marks.since;
        let seen = if since == Since::All { loose.len() } else { self.lately(list::newest(&loose)).len() };
        let body = if self.unfolding("in part:chats", !folded) { Some(self.loose_list(all, &loose, cx)) } else { None };
        let add = action("rail-chat-add", "square-pen", t!("Chat nuevo, sin carpeta"), false, cx).on_click(cx.listener(|room, _, window, cx| room.begin_in(None, window, cx)));
        let chats = self.part_head(CHATS, t!("Chats"), seen, folded, (since != Since::All).then(|| since.name()), vec![self.since_menu(cx), add.into_any_element()], cx);
        let busy = self.busy(CHATS, &loose, folded, cx);
        let chats = div().flex().flex_col().pb(px(6.0)).child(chats).child(busy).child(drawer("drawer-chats", !folded, move || div().flex().flex_col().children(body).into_any_element()));
        div().flex().flex_col().children(pins).child(spaces).child(chats).into_any_element()
    }
    /// The name of a half with its buttons, each in the column of the ones at the top. A click on the name folds it.
    fn part_head(&mut self, key: &'static str, words: &'static str, count: usize, folded: bool, note: Option<&'static str>, buttons: Vec<AnyElement>, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        // A conversation dropped on the name of the chats leaves its folder.
        let takes = key == CHATS;
        let aimed = takes && self.aimed(key, cx);
        let name = crate::feel::stir(SharedString::from(format!("fold {key}")), div().id(SharedString::from(format!("fold {key}"))).flex_1().min_w_0().h_full().flex().items_center().gap(px(5.0)).cursor_pointer()
            .child(div().min_w_0().truncate().text_size(text::NOTE).text_color(l.soft).font_weight(FontWeight::MEDIUM).child(words))
            // What the filter leaves is said beside the name, so that nobody misses the rest.
            .children(note.map(|note| div().min_w_0().truncate().text_size(text::SMALL).text_color(l.faint).child(note)))
            .when(folded && count > 0, |d| d.child(div().text_size(text::SMALL).text_color(l.faint).child(count.to_string())))
            .child(div().opacity(if folded || crate::scenery::on_place(cx) { 1.0 } else { 0.55 }).child(Chevron { key: format!("s{key}").into(), open: !folded, color: l.faint }))
            .on_click(cx.listener(move |room, _, _, cx| { room.parts.sides.marks.flip(key); room.parts.sides.keep(); cx.notify(); })));
        div().id(key).h(px(28.0)).mt(px(geometry::APART)).mr(px(-OUT)).pl(px(geometry::EDGE)).flex_none().flex().items_center().rounded(corner::ROW).when(aimed, |d| d.bg(l.ink.opacity(0.07)))
            .when(takes, |d| d.on_drag_move::<Carried>(cx.listener(move |room, ev: &DragMoveEvent<Carried>, _, cx| room.aim(key, ev, cx)))
                .on_drop(cx.listener(|room, held: &Carried, _, cx| room.drop_on_project(&held.id, None, cx))))
            .child(name).children(buttons).into_any_element()
    }
    /// What is at work or waits for him stays in sight with its half folded.
    fn busy(&mut self, key: &'static str, all: &[Entry], folded: bool, cx: &mut Context<Self>) -> AnyElement {
        let on: Vec<&Entry> = all.iter().filter(|e| folded && list::stays_visible(&e.status)).collect();
        let light = self.parts.sides.light(key, cx);
        let ink = Look::of(cx).ink;
        // It has a name of its own because, while it folds, the same rows are in the list too.
        let rows: Vec<AnyElement> = on.into_iter().map(|e| { let row = self.chat_row(e, key == SPACES, &light, cx); div().id(SharedString::from(format!("busy {}", e.id))).child(row).into_any_element() }).collect();
        lit(&light, ink.opacity(0.06)).children(rows).into_any_element()
    }
    /// The chats with no folder, in the order of the bar.
    fn loose_list(&mut self, all: &[Entry], loose: &[Entry], cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let light = self.parts.sides.light(CHATS, cx);
        let boards: Vec<_> = crate::canvas::found(self, "").into_iter().filter(|c| c.project.is_none()).collect();
        if loose.is_empty() && boards.is_empty() { return div().into_any_element(); }
        let (by, since) = (self.parts.sides.marks.by, self.parts.sides.marks.since);
        let shelf: Vec<AnyElement> = boards.iter().map(|c| crate::canvas::line(self, c, &light, cx)).collect();
        let mut out = lit(&light, l.ink.opacity(0.06)).children(shelf);
        if by != By::State {
            let marks = &self.parts.sides.marks;
            // By date is the last time each was used, whatever the order left by hand.
            let rows = if by == By::Date { list::newest(loose) } else { list::groups(loose, &marks.pins, &marks.order, None, true).into_iter().next().map(|g| g.1).unwrap_or_default() };
            let rows = self.lately(rows);
            if rows.is_empty() && !loose.is_empty() { return out.child(empty(t!("Nada en este tiempo"), cx)).into_any_element(); }
            return out.child(self.cut_rows(CHATS, &rows, true, false, &light, cx)).into_any_element();
        }
        if since != Since::All && self.lately(list::newest(loose)).is_empty() { return out.child(empty(t!("Nada en este tiempo"), cx)).into_any_element(); }
        for (key, rows) in self.states(all) {
            // Here only the ones with no folder are seen.
            let rows: Vec<Entry> = rows.into_iter().filter(|e| e.project.is_none()).collect();
            if rows.is_empty() { continue; }
            let shut = self.parts.sides.marks.folded.contains(key);
            let line = self.section(key, list::part_name(key), rows.len(), Some(shut), cx);
            let body = self.cut_rows(key, &rows, !shut, false, &light, cx);
            out = out.child(div().flex().flex_col().pb(px(4.0)).child(line).child(body));
        }
        out.into_any_element()
    }
    /// The ones of the time asked for in «Desde».
    pub(super) fn lately(&self, rows: Vec<Entry>) -> Vec<Entry> { list::within(rows, self.parts.sides.marks.since, now(), self.chat.as_deref()) }
    pub(super) fn states(&self, all: &[Entry]) -> Vec<(&'static str, Vec<Entry>)> {
        list::by_state(all).into_iter().map(|(key, rows)| (key, self.lately(rows))).filter(|g| !g.1.is_empty()).collect()
    }
    /// How many are in sight before «Ver más»: with a time chosen, what was asked for is seen whole.
    pub(super) fn many(&self, usual: usize) -> usize { if self.parts.sides.marks.since == Since::All { usual } else { MATCHES } }
    /// The single list and the parts by state are cut in the same way in both layouts.
    pub(super) fn cut_rows(&mut self, key: &str, rows: &[Entry], open: bool, listed: bool, light: &Entity<crate::feel::RowLight>, cx: &mut Context<Self>) -> AnyElement {
        let (first, rest) = list::preview(rows, self.many(if listed { MANY } else { FEW }), 2, self.chat.as_deref());
        let wide = self.parts.sides.wide.contains(key);
        let seen = self.unfolding(&format!("in {key}"), open);
        let mut alerts = Vec::new();
        let mut ordinary = Vec::new();
        for group in first.chunk_by(|_, next| next.under) {
            let alert = group.iter().any(|e| list::needs_attention(&e.status));
            if !seen && !alert { continue; }
            let into = if alert { &mut alerts } else { &mut ordinary };
            into.extend(group.iter().map(|e| self.chat_row(e, listed, light, cx)));
        }
        let more = !rest.is_empty();
        let last = more.then(|| self.more_line(key, rest.len(), light, cx));
        let rest: Vec<AnyElement> = if more && self.unfolding(key, wide && open) { rest.into_iter().map(|e| self.chat_row(e, listed, light, cx)).collect() } else { vec![] };
        let key = key.to_owned();
        div().flex().flex_col().children(alerts).child(drawer(SharedString::from(format!("drawer-{key}")), open, move || {
            div().flex().flex_col().children(ordinary)
                .when(more, |d| d.child(drawer(SharedString::from(format!("wide-{key}")), wide, move || crate::frost::well(SharedString::from(format!("well-{key}")), px(258.0), rest).into_any_element())))
                .children(last).into_any_element()
        })).into_any_element()
    }
    /// A new conversation in that folder, or in none.
    pub(super) fn begin_in(&mut self, project: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.show(None, window, cx);
        let opened = self.parts.sides.marks.folded.remove(project.as_deref().unwrap_or(CHATS));
        self.new.project = project;
        if opened { self.parts.sides.keep(); }
        cx.notify();
    }
}

/// A folder of his becomes a workspace: it stays in the bar and what comes next is in it.
pub(super) fn choose(chat: Option<String>, cx: &mut Context<Room>) {
    let paths = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(t!("Usar como proyecto").into()) });
    cx.spawn(async move |this, cx| {
        if let Ok(Ok(Some(paths))) = paths.await {
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |room, cx| {
                let path = path.to_string_lossy().into_owned();
                match &chat { Some(id) => { let done = room.desk.enter_space(id, &path, room.new.apart); room.say(done, cx); } None => { room.desk.keep_space(&path); projects::enter(room, Some(path)); } }
                cx.notify();
            });
        }
    }).detach();
}
/// What he had in a chat, in a project of its own.
pub(super) fn grow(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    let Some(parent) = projects::for_new(room) else { return };
    let title = room.desk.read(|s| s.chat(id).map(|c| c.title.clone())).unwrap_or_default();
    let done = room.desk.grow(id, &parent, &bruh_core::spaces::name_for(&title)).map(|_| ());
    room.say(done, cx);
    cx.notify();
}
