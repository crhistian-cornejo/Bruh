//! The surroundings of the conversation: where it works, with what and how full it is. A column of its own beside the chat, with its
//! button beside the one of the panel. What is opened in the panel takes its place, and it comes back after.
use super::super::*;
use crate::{sides::geometry::{HEAD, PLACE}, speech::tip::Named as _};
use super::home::grouped;
use std::time::Instant;
use crate::typing::git;

/// The home of the user as `~`: it says the same in less.
fn short(folder: &str) -> String {
    let home = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    let up = folder.trim_end_matches(['/', '\\']).rsplit_once(['/', '\\']).map_or("", |p| p.0);
    match up.strip_prefix(&home) { Some(rest) if !home.is_empty() => format!("~{rest}"), _ => up.to_owned() }
}

/// How long the row of the branch says what has just happened with git.
const TOLD: std::time::Duration = std::time::Duration::from_millis(3600);
#[derive(Default)]
struct Followed { head: git::Head, news: Option<(git::News, Instant)> }
/// What has just happened in the folder, by this look and the one before. Of a conversation: another one has its own.
fn news(key: &str, head: &git::Head, window: &mut Window, cx: &mut Context<Room>) -> Option<String> {
    let kept = window.use_keyed_state(SharedString::from(format!("place-head {key}")), cx, |_, _| Followed::default());
    let fresh = kept.update(cx, |k, _| {
        if head.branch.is_empty() || k.head == *head { return false; }
        let news = git::news(&k.head, head);
        k.head = head.clone();
        let any = news.is_some();
        if let Some(news) = news { k.news = Some((news, Instant::now())); }
        any
    });
    if fresh { cx.spawn(async move |this, cx| { cx.background_executor().timer(TOLD).await; let _ = this.update(cx, |_, cx| cx.notify()); }).detach(); }
    kept.read(cx).news.as_ref().filter(|n| n.1.elapsed() < TOLD).map(|n| match &n.0 {
        git::News::Commit(title) => tf!("Commit: {title}", title = crate::typing::controls::fit(title.as_str(), 40)),
        git::News::Up(1) => t!("1 commit subido").into(),
        git::News::Up(n) => tf!("{n} commits subidos", n = n),
        git::News::Down => t!("Cambios bajados").into(),
    })
}
/// What can be done with the folder: see it, and where the conversation works.
fn folder_entries(room: &Entity<Room>, folder: &str, cx: &App) -> Vec<crate::typing::menu::Entry> {
    use crate::typing::{menu::Entry, places};
    let (show, copy) = (folder.to_owned(), folder.to_owned());
    let mut all = vec![
        Entry::row(if cfg!(windows) { t!("Mostrar en el Explorador") } else { t!("Mostrar en Finder") }, move |_, cx| cx.reveal_path(std::path::Path::new(&show))).icon("folder-open"),
        Entry::row(t!("Copiar la ruta"), move |_, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))).icon("copy"),
    ];
    // Out of git there is nowhere else to work.
    if room.read(cx).parts.typing.head.1.born { all.push(Entry::line()); all.extend(places::ways(room, cx)); }
    all
}
fn branch_entries(room: &Entity<Room>, cx: &App) -> Vec<crate::typing::menu::Entry> {
    use crate::typing::{menu::Entry, places};
    let weak = room.downgrade();
    let mut all = vec![Entry::row(t!("Ver los cambios"), move |_, cx| { let _ = weak.update(cx, |room, cx| crate::review::open_project(room, cx)); }).icon("file-diff"), Entry::line()];
    all.extend(places::branches(room, cx));
    all
}

impl Room {
    /// How the branch stands and the next step with it, rendered inline instead of wrapping «Todo al día» and «…» onto separate rows.
    fn git_card(&self, l: &Look, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (folder, head) = &self.parts.typing.head;
        let (folder, head) = (folder.clone(), head.clone());
        crate::typing::acts::place_card(self, &head, &folder, l, cx)
    }
    /// What the buttons of the corner take of the header of the chat: the panel and the surroundings have them over their own.
    pub(crate) fn corner(&self) -> f32 {
        // Divided, each thread has its own in its header.
        if self.divided() { return 0.0; }
        let s = &self.parts.sides;
        crate::sides::corner_takes(self) * (1.0 - s.panel.value().clamp(0.0, 1.0)) * (1.0 - s.place_in.value().clamp(0.0, 1.0))
    }
    /// Laid out once at its whole width and uncovered by the edge of the chat, as the panel.
    pub(crate) fn place_slot(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let shown = self.parts.sides.place_in.value().clamp(0.0, 1.0);
        if shown <= 0.001 { return None; }
        let l = Look::of(cx);
        let what = crate::pane::of(self, crate::pane::Kind::Place, cx);
        Some(div().w(px(PLACE * shown)).h_full().flex_none().relative().overflow_hidden()
            .child(div().absolute().top_0().bottom_0().left_0().w(px(PLACE)).opacity(shown).border_l_1().border_color(l.ink.opacity(0.09)).child(what)).into_any_element())
    }
    pub(crate) fn surroundings(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let all = self.surrounding_rows(window, cx);
        let head = div().h(px(HEAD)).flex_none().pl(px(18.0)).flex().items_center().window_control_area(WindowControlArea::Drag).text_size(px(13.0)).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Entorno"));
        div().size_full().flex().flex_col().child(head)
            .child(div().id("place").flex_1().min_h_0().overflow_y_scroll().px(px(10.0)).pt(px(4.0)).pb(px(14.0))
                // In a column of its own, which grows: straight in the one that scrolls, its rows were squeezed when they did not fit.
                .child(div().w_full().flex().flex_col().children(all))).into_any_element()
    }
    pub(super) fn surrounding_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let l = Look::of(cx);
        let chat = self.front();
        let folder = chat.as_ref().map(|c| c.copy.as_ref().map(|c| c.root.clone()).or_else(|| c.project.clone())).unwrap_or_else(|| self.new.folder());
        // What was read of another folder is not of this one.
        let read = self.parts.sides.place.clone().filter(|p| Some(&p.folder) == folder.as_ref());
        let counts = self.parts.sides.counts.clone().filter(|c| Some(&c.0) == folder.as_ref());
        let apart = chat.as_ref().is_some_and(|c| c.copy.is_some());
        let row = |id: &'static str| div().id(id).h(px(32.0)).px(px(8.0)).flex().items_center().gap(px(10.0)).rounded(crate::look::corner::ROW).text_size(px(13.0)).line_height(px(17.0));
        let icon = |i: &'static str| div().w(px(18.0)).flex_none().flex().justify_center().child(glyph(i, 16.0, l.soft));
        let line = |id: &'static str, face: Option<&'static str>, words: String, note: Option<AnyElement>| row(id).children(face.map(icon))
            .child(div().flex_none().max_w(px(190.0)).truncate().child(words)).child(div().flex_1().min_w_0().flex().justify_end().children(note));
        let live = |d: Stateful<Div>| d.cursor_pointer().hover(move |s| s.bg(l.ink.opacity(0.06)));
        let soft = |words: String| div().min_w_0().truncate().text_size(px(12.0)).text_color(l.soft).child(words).into_any_element();
        // What opens a menu says it with an arrow.
        let valued = |words: String| div().min_w_0().flex().items_center().gap(px(5.0)).child(soft(words)).child(glyph("chevron-down", 11.0, l.soft).flex_none()).into_any_element();
        let rule = || div().h(px(1.0)).mx(px(8.0)).my(px(7.0)).flex_none().bg(l.ink.opacity(0.08)).into_any_element();
        let mut all: Vec<AnyElement> = vec![];
        match &folder {
            Some(folder) => {
                let (path, me) = (folder.clone(), cx.entity().downgrade());
                let face = live(line("place-folder-face", Some("folder"), name_of(folder), Some(valued(if apart { t!("Worktree").into() } else { short(folder) })))).w_full();
                all.push(crate::typing::menu::trigger("place-folder", true, move |_, cx| me.upgrade().map(|room| folder_entries(&room, &path, cx)).unwrap_or_default(), face).flex_col().says_aside(folder.clone()).into_any_element());
            }
            None if crate::interface::new() => {
                let me = cx.entity().downgrade();
                let face = live(line("place-folder-face", Some("folder-dashed"), t!("Sin proyecto").into(), Some(valued(t!("Elegir").into())))).w_full();
                all.push(crate::typing::menu::trigger("place-folder", true, move |_, cx| me.upgrade().map(|room| crate::typing::pill::projects(&room, None, cx)).unwrap_or_default(), face).flex_col().into_any_element());
            }
            None => all.push(line("place-folder", Some("folder-dashed"), t!("Sin proyecto").into(), None).text_color(l.soft).into_any_element()),
        }
        if let Some(read) = &read {
            let moves = [("↑", read.up), ("↓", read.down)].iter().filter(|m| m.1 > 0).map(|m| format!("{}{}", m.0, m.1)).collect::<Vec<_>>().join(" ");
            let moves = (!moves.is_empty()).then(|| soft(moves));
            let clean = {
                let (h_folder, head) = &self.parts.typing.head;
                let (h_folder, head) = (h_folder.clone(), head.clone());
                (!read.branch.is_empty() && head.branch == read.branch).then(|| crate::typing::acts::clean_pill(self, &head, &h_folder, &l, cx)).flatten()
            };
            if !read.branch.is_empty() {
                let me = cx.entity().downgrade();
                let head = self.parts.typing.head.1.clone();
                let told = news(&format!("{} {}", self.chat.as_deref().unwrap_or("new"), read.folder), &head, window, cx).map(soft);
                // How it stands is always whole: what gives way is the name of the branch, which its label says in full.
                let note = div().flex_none().max_w(px(150.0)).flex().items_center().gap(px(5.0)).children(told.or(clean).or(moves)).child(glyph("chevron-down", 11.0, l.soft).flex_none());
                let face = live(row("place-branch-face")).w_full().child(icon("git-branch")).child(div().flex_1().min_w_0().truncate().child(read.branch.clone())).child(note);
                all.push(crate::typing::menu::trigger("place-branch", true, move |_, cx| me.upgrade().map(|room| branch_entries(&room, cx)).unwrap_or_default(), face).flex_col().says_aside(tf!("Rama de git: {}", read.branch)).into_any_element());
            }
            all.extend(self.git_card(&l, cx));
            if let Some(rules) = read.rules.first().cloned() {
                let names = read.rules.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy()).collect::<Vec<_>>().join(", ");
                all.push(crate::feel::stir("place-rules-stir", live(line("place-rules", Some("file-text"), t!("Instrucciones").into(), Some(soft(names)))).on_click(cx.listener(move |room, _, _, cx| crate::outputs::open_at(room, rules.clone(), Default::default(), cx)))).into_any_element());
            }
        }
        if folder.is_some() {
            crate::library::follow(self, cx);
            let many = crate::library::count(self);
            all.push(crate::feel::stir("place-documents-stir", live(line("place-documents", Some("files"), t!("Documentos").into(), (many > 0).then(|| soft(many.to_string())))).on_click(cx.listener(|room, _, _, cx| crate::library::open(room, cx)))).into_any_element());
        }
        all.extend(crate::web::launch::rows(self, false, cx));
        // The same in every conversation, with a project or without.
        let known = self.body.hands.memory().count();
        all.push(crate::feel::stir("place-memory-stir", live(line("place-memory", Some("brain"), t!("Memoria").into(), (known > 0).then(|| soft(if known == 1 { t!("1 recuerdo").into() } else { tf!("{n} recuerdos", n = known) }))))
            .on_click(cx.listener(|room, _, window, cx| room.configure(Some(settings::Page::Memory), window, cx)))).into_any_element());
        if let Some(chat_ref) = chat.as_ref() {
            if let Some(card) = self.head_card(chat_ref, folder.as_deref(), cx) {
                all.push(rule());
                all.push(card);
            }
        }
        let apps = self.desk.connections.connectors().len();
        all.push(rule());
        all.push(live(line("place-apps", None, t!("Conectores").into(), Some(div().flex().items_center().gap(px(5.0)).when(apps > 0, |d| d.child(soft(apps.to_string()))).child(glyph("chevron-right", 12.0, l.soft)).into_any_element())))
            .on_click(cx.listener(|room, _, window, cx| room.configure(Some(settings::Page::Connectors), window, cx))).into_any_element());
        if let Some((_, files, added, removed)) = counts.filter(|c| c.1 > 0) {
            let figures = div().flex().gap(px(5.0)).text_size(px(12.0)).whitespace_nowrap().font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])))
                .when(added > 0, |d| d.child(div().text_color(l.good).child(format!("+{}", grouped(added))))).when(removed > 0, |d| d.child(div().text_color(l.bad).child(format!("−{}", grouped(removed)))));
            all.push(rule());
            all.push(live(line("place-changes", None, t!("Cambios").into(), Some(figures.into_any_element()))).says_aside(if files == 1 { t!("1 archivo").to_owned() } else { tf!("{n} archivos", n = files) })
                .on_click(cx.listener(|room, _, _, cx| crate::review::open_project(room, cx))).into_any_element());
        }
        let behind = self.behind(cx);
        if !behind.is_empty() { all.push(rule()); all.extend(behind); }
        if let Some(left) = crate::crew::pending::place(self, cx) { all.push(rule()); all.push(left); }
        if let Some(squad) = crate::crew::squad::place(self, window, cx) { all.push(rule()); all.push(squad); }
        if let Some(team) = crate::crew::team::place(self, window, cx) { all.push(rule()); all.push(team); }
        all
    }
}
