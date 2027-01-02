//! Where the work is done: in a worktree of its own, in one that is already there or in the folder of the user, and in which branch.
//! The line over the field of a new conversation chooses it, and the surroundings of one that began.
use super::{git, menu::{self, Entry, Heard, Inside, PAD, Panel}, offer::{self, HEAD as GROUP, ROW}};
use crate::{feel::{Moving, ease_out, glide, stir}, look::*, room::Room};
use bruh_core::desk::Spot;
use bruh_ui::components::fading;
use gpui::{prelude::*, *};
use gpui_component::input::InputState;
use std::path::Path;

/// This computer, as the menus call it.
pub fn here() -> &'static str { if cfg!(target_os = "macos") { t!("Este Mac") } else { t!("Este equipo") } }
/// How it stands: the worktree it is in, whether it will have one of its own, and why it cannot be changed.
pub struct Stand { pub copy: Option<bruh_core::model::Copy>, pub apart: bool, pub begun: bool, pub fixed: Option<&'static str> }
pub fn stand(room: &Room) -> Stand {
    let chat = room.front();
    let begun = chat.as_ref().is_some_and(|c| !c.items.is_empty());
    let (copy, apart, access) = chat.map(|c| (c.copy.clone(), c.apart, c.access)).unwrap_or_else(|| (room.new.there().cloned(), room.new.apart, room.new.access));
    let looks = copy.is_none() && access.looks();
    // Models that are compared always go each in its own.
    let comparing = room.comparing && !begun;
    let fixed = if room.live() { Some(t!("Espera a que termine")) } else if comparing { Some(t!("Al comparar, cada modelo trabaja en el suyo")) } else if looks { Some(t!("Con permiso de solo mirar no hace falta")) } else { None };
    Stand { apart: copy.is_none() && (comparing || apart && !looks), copy, begun, fixed }
}
impl Stand {
    pub fn words(&self) -> String {
        match &self.copy { Some(copy) => if copy.branch.is_empty() { Path::new(&copy.root).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() } else { copy.branch.clone() }, None if self.apart => t!("Worktree nuevo").into(), None => t!("Tu carpeta").into() }
    }
}
/// Its own worktree, one that is there, or the folder.
pub fn ways(room: &Entity<Room>, cx: &App) -> Vec<Entry> {
    let (weak, state) = (room.downgrade(), room.read(cx));
    let s = stand(state);
    let free = s.fixed.is_none();
    let to = |on: bool| { let weak = weak.clone(); move |_: &mut Window, cx: &mut App| { let _ = weak.update(cx, |room, cx| super::apart(room, on, cx)); } };
    let any = !state.parts.typing.head.1.places.trees.is_empty();
    let other = weak.clone();
    let mut all = vec![
        Entry::header(s.fixed.unwrap_or(here())),
        // One that works in a worktree already has it.
        if s.begun && s.copy.is_some() { Entry::row(t!("En su worktree"), |_, _| {}).icon("folder-plus").on(true) } else { Entry::row(t!("Worktree nuevo"), to(true)).icon("folder-plus").on(s.apart).enabled(free) },
        Entry::row(t!("Tu carpeta"), to(false)).icon("folder").on(s.copy.is_none() && !s.apart).enabled(free || s.copy.is_none() && !s.apart),
    ];
    if any { all.insert(2, Entry { on: !s.begun && s.copy.is_some(), ..Entry::panel(t!("Un worktree que ya existe"), move |window, cx| Finder::open(&other, What::Trees, window, cx)).icon("folders").enabled(free) }); }
    all
}
/// How many branches are seen before the ones that are looked for.
const NEAR: usize = 8;
/// The branches of the folder, and with a field all there are.
pub fn branches(room: &Entity<Room>, cx: &App) -> Vec<Entry> {
    let (weak, state) = (room.downgrade(), room.read(cx));
    let all = &state.parts.typing.head.1.places;
    let s = stand(state);
    // While it works, it stays where it is.
    let still = !state.live();
    let names = local(all);
    let mut rows = vec![Entry::header(t!("Ramas de tu carpeta"))];
    rows.extend(names.iter().take(NEAR).map(|b| {
        let (weak, spot) = (weak.clone(), spot(b, all));
        Entry::row(super::controls::fit(b, 40), move |_, cx| { let _ = weak.update(cx, |room, cx| super::go(room, spot.clone(), cx)); }).icon("git-branch").on(s.copy.is_none() && *b == all.branch).enabled(still)
    }));
    if names.len() > NEAR || !all.remote.is_empty() {
        rows.push(Entry::line());
        rows.push(Entry::panel(t!("Buscar una rama"), move |window, cx| Finder::open(&weak, What::Branches, window, cx)).icon("search").enabled(still));
    }
    rows
}
/// The one that is open in the folder goes first: from a worktree it is the way back. Those of the worktrees are not in it.
fn local(all: &git::Places) -> Vec<String> {
    let mut names: Vec<String> = all.branches.iter().filter(|b| **b != all.branch && !all.trees.iter().any(|t| t.branch == **b)).cloned().collect();
    if all.branches.contains(&all.branch) { names.insert(0, all.branch.clone()); }
    names
}
fn spot(branch: &str, all: &git::Places) -> Spot { if branch == all.branch { Spot::Folder } else { Spot::Branch(branch.to_owned()) } }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What { Trees, Branches }
#[derive(Clone, Debug, PartialEq)]
struct Line { group: &'static str, name: String, detail: String, spot: Spot, on: bool }

/// A card with a field over what there is, in two groups.
pub struct Finder { room: WeakEntity<Room>, what: What, field: Entity<InputState>, scroll: ScrollHandle, said: String, hot: Option<usize>, top: Moving, shine: Moving, _sub: Subscription }
const TOP: f32 = 36.0;
const MOST: f32 = PAD + GROUP + ROW * 6.5;
impl Finder {
    pub fn open(room: &WeakEntity<Room>, what: What, window: &mut Window, cx: &mut App) -> Panel {
        let words = match what { What::Trees => t!("Buscar worktrees"), What::Branches => t!("Buscar una rama") };
        let finder = cx.new(|cx| {
            let field = cx.new(|cx| InputState::new(window, cx).placeholder(words));
            let sub = cx.observe(&field, |f: &mut Finder, field, cx| {
                let now = field.read(cx).value().trim().to_owned();
                if f.said != now { f.said = now; f.hot = (!f.said.is_empty()).then_some(0); f.scroll.set_offset(point(px(0.0), px(0.0))); cx.notify(); }
            });
            Finder { room: room.clone(), what, field, scroll: ScrollHandle::new(), said: String::new(), hot: None, top: Moving::new(PAD + GROUP), shine: Moving::new(0.0), _sub: sub }
        });
        Panel::new(finder, cx)
    }
    fn lines(&self, cx: &App) -> Vec<Line> {
        let Some(room) = self.room.upgrade() else { return vec![] };
        let room = room.read(cx);
        let all = &room.parts.typing.head.1.places;
        let copy = stand(room).copy;
        let lines = match self.what {
            What::Trees => {
                let home = bruh_core::process::home();
                let mut lines: Vec<Line> = all.trees.iter().map(|tree| {
                    let path = Path::new(&tree.root);
                    // The conversation that works there says more than its folder.
                    let title = room.desk.read(|s| s.chats.iter().filter(|c| c.aside.is_none() && !c.title.is_empty()).find(|c| c.copy.iter().any(|k| Path::new(&k.root) == path)).map(|c| c.title.clone()));
                    let on = copy.as_ref().is_some_and(|c| Path::new(&c.root) == path);
                    match title {
                        Some(name) => Line { group: t!("En uso"), name, detail: tree.branch.clone(), spot: Spot::Tree(tree.root.clone()), on },
                        None => Line { group: t!("Otros worktrees"), name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), detail: format!("{} · {}", tree.branch, git::shortened(path, &home)), spot: Spot::Tree(tree.root.clone()), on },
                    }
                }).collect();
                lines.sort_by_key(|l| l.group != t!("En uso"));
                lines
            }
            What::Branches => local(all).into_iter().map(|b| Line { group: t!("En tu carpeta"), detail: String::new(), spot: spot(&b, all), on: copy.is_none() && b == all.branch, name: b })
                .chain(all.remote.iter().map(|b| Line { group: t!("En el servidor"), name: b.clone(), detail: String::new(), spot: Spot::Remote(b.clone()), on: false })).collect(),
        };
        found(lines, &self.said)
    }
    fn plan(lines: &[Line]) -> (Vec<f32>, f32) { offer::plan(&(0..lines.len()).map(|i| (i == 0 || lines[i - 1].group != lines[i].group).then(|| lines[i].group.into())).collect::<Vec<_>>()) }
    fn step(&mut self, by: i32, cx: &mut Context<Self>) {
        let lines = self.lines(cx);
        if lines.is_empty() { return; }
        let count = lines.len() as i32;
        let at = self.hot.map_or(if by > 0 { 0 } else { count - 1 }, |h| (h as i32 + by).rem_euclid(count)) as usize;
        self.hot = Some(at);
        let (now, room) = (f32::from(-self.scroll.offset().y), f32::from(self.scroll.bounds().size.height));
        self.scroll.set_offset(point(px(0.0), px(-offer::reach(&Finder::plan(&lines).0, at, now, room))));
        cx.notify();
    }
    fn take(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(line) = self.lines(cx).into_iter().nth(at) else { return };
        let _ = self.room.update(cx, |room, cx| super::go(room, line.spot, cx));
        menu::close(cx);
    }
}
fn found(lines: Vec<Line>, typed: &str) -> Vec<Line> {
    let wanted = menu::plain(typed);
    if wanted.is_empty() { return lines; }
    lines.into_iter().filter(|l| menu::plain(&l.name).contains(&wanted) || menu::plain(&l.detail).contains(&wanted)).collect()
}
impl Focusable for Finder { fn focus_handle(&self, cx: &App) -> FocusHandle { self.field.focus_handle(cx) } }
impl Inside for Finder {
    const WIDE: f32 = 320.0;
    fn tall(&self, cx: &App) -> f32 { let lines = self.lines(cx); TOP + if lines.is_empty() { 48.0 } else { Finder::plan(&lines).1.min(MOST) } }
    fn held(&self, _: &App) -> bool { !self.said.is_empty() }
    fn key(&mut self, stroke: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> Heard {
        let m = &stroke.modifiers;
        if m.platform || m.control || m.alt { return Heard::Pass; }
        let empty = self.field.read(cx).value().is_empty();
        match stroke.key.as_str() {
            "down" => self.step(1, cx),
            "up" => self.step(-1, cx),
            "tab" => self.step(if m.shift { -1 } else { 1 }, cx),
            "enter" => if let Some(at) = self.hot { self.take(at, cx) },
            "left" | "escape" if empty => return Heard::Back,
            // First it takes away what was written, as any other field of search.
            "escape" => self.field.update(cx, |f, cx| f.set_value("", window, cx)),
            _ => return Heard::Pass,
        }
        Heard::Kept
    }
}
impl Render for Finder {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (l, still, lines) = (Look::of(cx), cx.reduce_motion(), self.lines(cx));
        let (tops, all) = Finder::plan(&lines);
        // The light goes from row to row, and comes on where it is asked for.
        if let Some(top) = self.hot.and_then(|h| tops.get(h)) {
            if still || self.shine.goal() == 0.0 { self.top.jump(*top) } else { self.top.to(*top, glide()) }
            if still { self.shine.jump(1.0) } else { self.shine.ease(1.0, 0.13, ease_out) }
        } else if still { self.shine.jump(0.0) } else { self.shine.ease(0.0, 0.13, ease_out) }
        if self.top.moving() || self.shine.moving() { window.request_animation_frame(); }
        let icon = "git-branch";
        let rows = lines.iter().enumerate().flat_map(|(i, line)| {
            let head = (i == 0 || lines[i - 1].group != line.group).then(|| offer::head(line.group.into(), tops[i], &l));
            let row = stir(("place", i), div().id(("place", i)).absolute().left(px(PAD)).right(px(PAD)).top(px(tops[i])).h(px(ROW)).px(px(8.0)).flex().items_center().gap(px(10.0)).cursor_pointer()
                .child(offer::words(offer::sign(icon, &l), line.name.clone().into(), line.detail.clone().into(), &l))
                .when(line.on, |d| d.child(glyph("check", 14.0, l.ink).flex_none()))
                .on_mouse_move(cx.listener(move |f, _, _, cx| if f.hot != Some(i) { f.hot = Some(i); cx.notify(); }))
                .on_click(cx.listener(move |f, _, _, cx| f.take(i, cx)))).into_any_element();
            head.into_iter().chain([row])
        }).collect::<Vec<_>>();
        let body = if rows.is_empty() { div().size_full().flex().items_center().justify_center().text_size(text::NOTE).text_color(l.soft).child(fading(t!("Sin coincidencias"))).into_any_element() } else {
            let light = div().absolute().left(px(PAD)).right(px(PAD)).top(px(self.top.value())).h(px(ROW)).rounded(corner::ROW).bg(l.ink.opacity(0.07 * self.shine.value()));
            let list = div().id("places").size_full().overflow_y_scroll().track_scroll(&self.scroll).child(div().relative().w_full().h(px(all)).child(light).children(rows));
            let scroll = self.scroll.clone();
            crate::frost::fade_edges(list, move |_| {
                let at = f32::from(-scroll.offset().y);
                let (top, foot) = crate::frost::bands(at, f32::from(scroll.max_offset().y) - at);
                (px(top), px(foot))
            }).size_full().into_any_element()
        };
        div().id("finder").size_full().flex().flex_col()
            .child(div().h(px(TOP - 1.0)).flex_none().px(px(13.0)).flex().items_center()
                .child(SearchField::new(&self.field, cx).flex_1().min_w_0().h_full().px_0().gap(px(8.0)).rounded_none().bg(transparent_black()).clearable("finder-clear")))
            .child(div().h(px(1.0)).flex_none().bg(l.ink.opacity(0.09)))
            .child(div().flex_1().min_h_0().child(body))
    }
}

#[cfg(test)]
mod tests {
    use super::{Line, Spot, found, git, local, spot};
    #[test]
    fn the_branches_of_the_worktrees_are_not_of_the_folder() {
        let tree = git::Tree { root: "/c/uno".into(), branch: "uno".into() };
        let all = git::Places { branch: "main".into(), branches: ["uno", "dos", "main"].map(String::from).into(), remote: vec![], trees: vec![tree] };
        assert_eq!(local(&all), ["main", "dos"]);
        assert_eq!((spot("main", &all), spot("dos", &all)), (Spot::Folder, Spot::Branch("dos".into())));
    }
    #[test]
    fn it_is_found_by_its_name_or_by_its_branch() {
        let line = |name: &str, detail: &str| Line { group: "", name: name.into(), detail: detail.into(), spot: Spot::Folder, on: false };
        let names = |typed: &str| found(vec![line("Un salúdo", "bruh/hola"), line("otro", "main")], typed).into_iter().map(|l| l.name).collect::<Vec<_>>();
        assert_eq!((names("saludo"), names("MAIN"), names("").len(), names("x")), (vec!["Un salúdo".to_owned()], vec!["otro".to_owned()], 2, vec![]));
    }
}
