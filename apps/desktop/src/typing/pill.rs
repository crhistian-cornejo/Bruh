//! The project, as a tab that comes out from behind the top of the field: its folder, its branch and what it has not committed
//! (`ProjectPill.swift`).
use crate::speech::{swap::swap, tip::Named as _};
use super::{controls, git, head_of, menu::{self, Entry}};
use bruh_core::desk::Spot;
use crate::{dressing::{Turn, eased}, feel::{tap, tint}};
use crate::look::{Look, glyph};
use crate::room::Room;
use gpui::{prelude::*, *};
use std::{cell::Cell, path::{Path, PathBuf}, rc::Rc};

pub const INSET: f32 = 8.0;
/// What of it stays hidden behind the field.
pub const UNDER: f32 = 24.0;
/// The top corners of the tab, and the ones of the field it docks behind.
pub const RADIUS: f32 = 16.0;
pub const COMPOSER: f32 = 22.0;

/// How much each thing of the tab takes; the buttons at its end, by how many.
struct Parts { name: f32, branch: Option<f32>, /** What is to go up and to come down. */ moves: f32, /** The words of the next step. */ act: f32, worktree: Option<f32>, files: f32, count: f32, lines: f32, buttons: f32 }
#[derive(Clone, Copy, Debug, PartialEq)]
struct Show { files: bool, folder: bool, lines: bool, worktree: bool, count: bool, gap: f32 }
impl Show {
    /// The room of the names of the project and of its branch. Where it is tight they give way before the count does.
    fn names(&self) -> (f32, f32) { if self.gap < 8.0 { (52.0, 44.0) } else { (84.0, 64.0) } }
}
/// What of it is seen in `room`. It goes by what is written and not by the width alone: a long count or a branch pushed the buttons
/// out of the tab. What says least leaves first, the names shorten before the counts go, and the tip always has it all.
fn fitted(room: f32, p: &Parts) -> Show {
    let all = Show { files: true, folder: true, lines: true, worktree: true, count: true, gap: 8.0 };
    let steps = [all, Show { files: false, ..all }, Show { files: false, folder: false, ..all }, Show { files: false, folder: false, lines: false, gap: 5.0, ..all },
        Show { files: false, folder: false, lines: false, worktree: false, gap: 5.0, ..all }];
    let takes = |s: &Show| {
        let (name, branch) = s.names();
        let mut parts = vec![p.name.min(name), 18.0, 0.0];
        if s.folder { parts.push(16.0); }
        // Around the words of the branch go its icon, its arrow and its air; around «Worktree», its box.
        if let Some(b) = p.branch { parts.push(b.min(branch) + 38.0 + if s.lines { p.moves } else { 0.0 }); }
        if let Some(w) = p.worktree { parts.push(if s.worktree { 18.0 + w } else { 13.0 }); }
        if p.count > 0.0 { parts.push(if s.files { p.files + p.lines } else if s.lines && p.lines > 0.0 { p.lines } else { p.count }); }
        if p.act > 0.0 && s.lines { parts.push(p.act); }
        parts.extend((0..p.buttons as usize).map(|_| 24.0));
        parts.iter().sum::<f32>() + s.gap * (parts.len() - 1) as f32
    };
    steps.iter().find(|s| takes(s) <= room).copied().unwrap_or(Show { files: false, folder: false, lines: false, worktree: false, count: false, gap: 5.0 })
}

/// `begun` is that the conversation started: its project stays. Before that it is chosen here, also when there is none yet.
pub fn view(room: &mut Room, project: Option<&str>, begun: bool, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let Some(project) = project else {
        let body = div().w_full().h(px(32.0)).flex().items_center().gap(px(8.0))
            .child(controls::sym("folder-dashed", 16.0, l.soft))
            .child(chooser(None, t!("Elegir proyecto").into(), &l, cx));
        return shell(body, Card::field(room), &l, cx);
    };
    let folder = room.of(|c| c.copy.as_ref().map(|k| k.path.clone())).unwrap_or_else(|| room.new.there().map(|c| c.path.clone())).unwrap_or_else(|| project.to_owned());
    let folder = PathBuf::from(folder);
    let head = head_of(room, &folder, cx);
    // Of a conversation, and not of a folder: when it goes to another worktree its branch is seen changing.
    let key = format!("{} {project}", room.chat.as_deref().unwrap_or("new"));
    let (head, news) = followed(&key, head, window, cx);
    let name = crate::remote::name_of(project);
    let said = git::shortened(&PathBuf::from(project), &bruh_core::process::home());
    let (green, red) = if l.paper.l < 0.5 { (rgb(0x30D158), rgb(0xFF453A)) } else { (rgb(0x28CD41), rgb(0xFF3B30)) };
    let shown = if cfg!(windows) { t!("Mostrar en el Explorador") } else { t!("Mostrar en Finder") };
    let to_reveal = folder.clone();
    let (files, added, removed) = (head.files, head.added, head.removed);
    let many = if files == 1 { t!("1 archivo").to_owned() } else { tf!("{files} archivos", files = files) };
    let some = |n: usize, sign: &str| if n > 0 { format!("{sign}{n}") } else { String::new() };
    let lines = [(some(added, "+"), green), (some(removed, "−"), red)];
    let moves = [some(head.up, "↑"), some(head.down, "↓")];
    let wide = |words: &str, size: f32, weight: FontWeight| {
        let run = TextRun { len: words.len(), font: Font { weight, ..window.text_style().font() }, color: black(), background_color: None, underline: None, strikethrough: None };
        f32::from(window.text_system().shape_line(words.to_owned().into(), px(size), &[run], None).width).ceil()
    };
    let plain = |words: &str| wide(words, 11.5, FontWeight::NORMAL);
    let boxed = worktree(room, &head, begun, true, &l, cx).is_some();
    let next = super::acts::said(room, &head, &folder);
    // The arrow that opens the others takes its own room.
    let called = wide(&controls::fit(&name, 34), 12.0, FontWeight::SEMIBOLD) + if begun { 0.0 } else { 16.0 };
    let show = fitted(f32::from(room.parts.typing.composer_at.get().size.width) - 2.0 * INSET - 27.0, &Parts {
        name: called,
        branch: (!head.branch.is_empty()).then(|| wide(&controls::fit(&head.branch, 28), 12.0, FontWeight::NORMAL)),
        moves: moves.iter().filter(|m| !m.is_empty()).map(|m| plain(m) + 5.0).sum(),
        worktree: boxed.then(|| wide("Worktree", 12.0, FontWeight::NORMAL)),
        files: if files > 0 { plain(&many) } else { 0.0 }, count: if files > 0 { plain(&files.to_string()) } else { 0.0 },
        lines: lines.iter().filter(|l| !l.0.is_empty()).map(|(t, _)| plain(t) + 6.0).sum(), buttons: if next.is_some() { 3.0 } else { 2.0 },
        act: next.as_deref().map_or(0.0, |n| wide(n, 12.0, FontWeight::MEDIUM) + 14.0),
    });
    let said_news = news.map(|n| match n {
        git::News::Commit(title) => tf!("Commit: {title}", title = controls::fit(&title, 40)),
        git::News::Up(1) => t!("1 commit subido").into(),
        git::News::Up(n) => tf!("{n} commits subidos", n = n),
        git::News::Down => t!("Cambios bajados").into(),
    }).unwrap_or_default();
    let told = swap(format!("pill-news {key}"), said_news.clone(), vec![(said_news, Some(l.ink))]).sized(11.5, FontWeight::NORMAL).gives();
    // Always there, with nothing in it when all is in a commit: so what was not committed is seen going.
    let changes = {
        let tip = tf!("Sin confirmar en git: {many}, {added} líneas nuevas y {removed} quitadas", many = many, added = added, removed = removed);
        let bare = !show.lines || added + removed == 0;
        let first = if files == 0 || !show.count { String::new() } else if show.files { many } else if bare { files.to_string() } else { String::new() };
        let part = |id: &str, words: String, color: Hsla| counted(&format!("pill-{id} {key}"), words, color).air(6.0);
        let parts = [part("files", first, l.soft), part("added", if show.lines { lines[0].0.clone() } else { String::new() }, lines[0].1.into()), part("removed", if show.lines { lines[1].0.clone() } else { String::new() }, lines[1].1.into())];
        div().id("pill-changes").flex().min_w_0().items_center().gap(px(6.0)).child(told).children(parts).when(files > 0 && show.count, |d| d.says(tip, ""))
    };
    // It keeps the room it was counted with: a short name is not cut because the branch beside it is long.
    let least = if show.count { called.min(show.names().0).ceil() } else { 40.0 };
    // The border takes the first point of the 34, as Swift draws it over them.
    let body = div().w_full().h(px(32.0)).flex().items_center().gap(px(show.gap))
        .when(show.folder, |d| d.child(controls::sym("folder", 16.0, l.ink)))
        .map(|d| if begun { d.child(div().id("pill-name").min_w(px(least)).truncate().font_weight(FontWeight::SEMIBOLD).child(controls::fit(&name, 34)).says(said, t!("Fijo en este chat"))) }
            else { d.child(chooser(Some(project), controls::fit(&name, 34), &l, cx).min_w(px(least + 10.0))) })
        .when(!head.branch.is_empty(), |d| d.child(branch(&head, show.lines, &key, &l, cx)))
        .when(!begun, |d| d.child(tap("pill-off", move |p, _, _| div().size(px(18.0 * p.scale)).flex().items_center().justify_center().rounded_full().bg(l.ink.opacity(0.12 * p.light)).child(controls::sym("x", 12.0 * p.scale, tint(l.soft, l.ink, p.light)))).size(px(18.0)).flex_none()
            .says(t!("Quitar el proyecto"), "").aria_label(SharedString::from(tf!("Quitar el proyecto {name}", name = name)))
            .on_click(cx.listener(move |room, _, window, cx| {
                crate::typing::additions::set_project(room, None, window, cx);
                cx.notify();
            }))))
        .children(worktree(room, &head, begun, show.worktree, &l, cx))
        .child(div().flex_1())
        .child(changes)
        .children(super::acts::chip(room, &head, &folder, show.lines, &l, cx))
        .child(tap("pill-reveal", move |p, _, cx| {
            let icon = if cfg!(target_os = "macos") {
                crate::links::app_icon("finder", cx).map(|image| {
                    let size = 16.0 * p.scale;
                    let side = size * 1.14;
                    div().size(px(size)).relative()
                        .child(img(ImageSource::Image(image)).absolute().left(px((size - side) / 2.0)).top(px((size - side) / 2.0)).size(px(side)))
                        .into_any_element()
                })
            } else {
                None
            };
            div().relative().w(px(24.0)).h(px(22.0)).flex().items_center().justify_center().rounded(px(11.0)).bg(l.ink.opacity(0.12 * p.light))
                .child(icon.unwrap_or_else(|| controls::sym("folder-open", 16.0 * p.scale, tint(l.soft, l.ink, p.light)).into_any_element()))
        }).w(px(24.0)).h(px(22.0)).flex_none()
            .says(shown, "").aria_label(shown).on_click(move |_, _, cx| cx.reveal_path(&to_reveal)));
    shell(body, Card::field(room), &l, cx)
}

/// How long the bar says what has just happened with git.
const TOLD: std::time::Duration = std::time::Duration::from_millis(3600);
#[derive(Default)]
struct Followed { head: git::Head, news: Option<(git::News, std::time::Instant)> }
/// What git says of the folder, and what has just happened in it. While another folder of the same conversation is being read, what is
/// known of the one before stays: the bar goes from one to the other and is never empty in between.
fn followed(key: &str, head: git::Head, window: &mut Window, cx: &mut Context<Room>) -> (git::Head, Option<git::News>) {
    let kept = window.use_keyed_state(SharedString::from(format!("pill-head {key}")), cx, |_, _| Followed::default());
    let fresh = kept.update(cx, |k, _| {
        if head.branch.is_empty() || k.head == head { return false; }
        let news = git::news(&k.head, &head);
        k.head = head;
        let any = news.is_some();
        if let Some(news) = news { k.news = Some((news, std::time::Instant::now())); }
        any
    });
    if fresh { cx.spawn(async move |this, cx| { cx.background_executor().timer(TOLD).await; let _ = this.update(cx, |_, cx| cx.notify()); }).detach(); }
    let k = kept.read(cx);
    (k.head.clone(), k.news.as_ref().filter(|n| n.1.elapsed() < TOLD).map(|n| n.0.clone()))
}
/// A count that only changes while there is one, and is seen coming and going.
fn counted(id: &str, words: String, color: Hsla) -> crate::speech::swap::Swap {
    swap(id.to_owned(), if words.is_empty() { "" } else { "some" }, vec![(words, Some(color))]).sized(11.5, FontWeight::NORMAL)
}

/// The tab itself, behind the top of the field.
fn shell(body: Div, field: Card, l: &Look, cx: &mut Context<Room>) -> Div {
    let (ground, lit) = (crate::scenery::field(0.06, cx), crate::scenery::field(0.085, cx));
    let edge = l.ink.opacity(0.10);
    div().mx(px(INSET)).mb(px(-UNDER)).h(px(34.0 + UNDER)).flex().flex_col().child(
        div().id("pill").size_full().pl(px(17.0)).pr(px(10.0)).pt(px(1.0)).flex().items_start().relative().hover(|s| s.opacity(1.0)).text_size(px(12.0)).text_color(l.ink).child(dock(RADIUS, field, INSET, UNDER, vec![ground], Some(lit), edge)).child(body))
}

/// The project of a conversation that has not begun, and with a click the others.
fn chooser(now: Option<&str>, said: String, l: &Look, cx: &mut Context<Room>) -> Stateful<Div> {
    let (ink, soft) = (l.ink, l.soft);
    let face = div().flex().min_w_0().items_center().gap(px(4.0)).h(px(22.0)).px(px(5.0)).rounded(px(7.0)).cursor_pointer().hover(move |s| s.bg(ink.opacity(0.08)))
        .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(said)).child(controls::sym("chevron-down", 12.0, soft));
    let me = cx.entity().downgrade();
    let now = now.map(str::to_owned);
    let open = menu::is_open(cx);
    let label = SharedString::from(t!("Elegir proyecto"));
    menu::trigger("pill-project", false, move |_, cx| me.upgrade().map(|room| projects(&room, now.as_deref(), cx)).unwrap_or_default(), face).min_w(px(40.0)).flex_shrink(1.0).mx(px(-5.0))
        .when(!open, |d| d.says(label.clone(), "")).aria_label(label)
}
pub(super) fn projects(room: &Entity<Room>, now: Option<&str>, cx: &App) -> Vec<Entry> {
    let weak = room.downgrade();
    let to = |title: String, path: Option<String>| { let weak = weak.clone(); Entry::row(title, move |window, cx| { let _ = weak.update(cx, |room, cx| { crate::typing::additions::set_project(room, path.clone(), window, cx); cx.notify(); }); }).roomy() };
    let mut rows = vec![to(t!("Sin proyecto").into(), None).icon("folder-dashed").on(now.is_none()), Entry::line()];
    let all = room.read(cx).desk.read(|s| s.prefs.projects.clone());
    let any = !all.is_empty();
    for path in all {
        let chosen = now == Some(path.as_str());
        rows.push(to(crate::remote::name_of(&path), Some(path)).art("folder").on(chosen));
    }
    // With no projects the line under «Sin proyecto» already parts them.
    if any { rows.push(Entry::line()); }
    rows.extend(crate::newproject::entries(&weak));
    rows
}

/// The branch it works in, with the commits it has to push and to pull, and with a click all the others and the worktrees of the project.
fn branch(head: &git::Head, moves: bool, key: &str, l: &Look, cx: &mut Context<Room>) -> Stateful<Div> {
    let (name, up, down) = (head.branch.as_str(), head.up, head.down);
    let (ink, soft) = (l.ink, l.soft);
    let said = controls::fit(name, 28);
    let face = div().id("pill-branch-face").group("pill-branch").flex().min_w_0().items_center().gap(px(4.0)).h(px(22.0)).px(px(5.0)).rounded(px(7.0)).text_color(soft).cursor_pointer()
        .hover(move |s| s.bg(ink.opacity(0.08)).text_color(ink))
        .child(controls::sym("git-branch", 14.0, soft)).child(swap(format!("pill-branch {key}"), said.clone(), vec![(said, None)]).sized(12.0, FontWeight::NORMAL).gives())
        .children([("up", "↑", up), ("down", "↓", down)].map(|(id, sign, n)| counted(&format!("pill-{id} {key}"), if moves && n > 0 { format!("{sign}{n}") } else { String::new() }, soft).air(4.0)))
        .child(controls::sym("chevron-down", 12.0, soft));
    let me = cx.entity().downgrade();
    let open = menu::is_open(cx);
    let mut says = vec![tf!("Rama de git: {}", name)];
    if up > 0 { says.push(if up == 1 { t!("1 commit por subir").to_owned() } else { tf!("{n} commits por subir", n = up) }); }
    if down > 0 { says.push(if down == 1 { t!("1 commit por bajar").to_owned() } else { tf!("{n} commits por bajar", n = down) }); }
    let label = SharedString::from(says.join(" · "));
    menu::trigger("pill-branch", false, move |_, cx| me.upgrade().map(|room| places(&room, cx)).unwrap_or_default(), face).min_w(px(40.0)).flex_shrink(1.0).mx(px(-3.0))
        .when(!open, |d| d.says(label.clone(), "")).aria_label(label)
}
/// How many branches are seen before «Más ramas».
const NEAR: usize = 8;
fn places(room: &Entity<Room>, cx: &App) -> Vec<Entry> {
    let weak = room.downgrade();
    let state = room.read(cx);
    let all = &state.parts.typing.head.1.places;
    let copy = state.of(|c| c.copy.clone()).unwrap_or_else(|| state.new.there().cloned());
    // While it works, it stays where it is.
    let still = !state.live();
    let home = bruh_core::process::home();
    let to = |title: &str, spot: Spot| { let weak = weak.clone(); Entry::row(controls::fit(title, 44), move |_, cx| { let _ = weak.update(cx, |room, cx| super::go(room, spot.clone(), cx)); }).art("branch").enabled(still) };
    let inside = |b: &String| copy.is_none() && *b == all.branch;
    // The one that is open in the folder goes first: from a worktree it is the way back.
    let mut names: Vec<&String> = all.branches.iter().filter(|b| **b != all.branch && !all.trees.iter().any(|t| t.branch == **b)).collect();
    if let Some(now) = all.branches.iter().find(|b| **b == all.branch) { names.insert(0, now); }
    let row = |b: &&String| to(b, if **b == all.branch { Spot::Folder } else { Spot::Branch((*b).clone()) }).on(inside(b));
    let mut rows = vec![Entry::header(t!("En tu carpeta"))];
    rows.extend(names.iter().take(NEAR).map(row));
    let mut rest: Vec<Entry> = names.iter().skip(NEAR).map(row).collect();
    if !all.remote.is_empty() {
        rest.push(Entry::header(t!("En el servidor")));
        rest.extend(all.remote.iter().take(60).map(|b| to(b, Spot::Remote(b.clone()))));
    }
    if !rest.is_empty() { rows.push(Entry::more(t!("Más ramas"), rest).icon("ellipsis")); }
    if !all.trees.is_empty() {
        rows.push(Entry::header("Worktrees"));
        for tree in &all.trees {
            // The conversation that works there says more than its folder.
            let path = Path::new(&tree.root);
            let title = state.desk.read(|s| s.chats.iter().filter(|c| c.aside.is_none() && !c.title.is_empty()).find(|c| c.copy.iter().chain(&c.left).any(|k| Path::new(&k.root) == path)).map(|c| c.title.clone()));
            let note = title.unwrap_or_else(|| git::shortened(path, &home));
            rows.push(to(&tree.branch, Spot::Tree(tree.root.clone())).note(controls::fit(&note, 48)).on(copy.as_ref().is_some_and(|c| Path::new(&c.root) == path)));
        }
    }
    rows
}

/// Whether the conversation works in a worktree of its own or in the project itself, and it can be changed at any time but while it
/// works. With leave only to look nothing is written, so none is made.
fn worktree(room: &Room, head: &git::Head, begun: bool, named: bool, l: &Look, cx: &mut Context<Room>) -> Option<AnyElement> {
    let chat = room.front();
    let (copy, apart, access) = chat.map(|c| (c.copy.clone(), c.apart, c.access)).unwrap_or_else(|| (room.new.there().cloned(), room.new.apart, room.new.access));
    if copy.is_none() && !head.born { return None; }
    let looks = copy.is_none() && access.looks();
    // Models that are compared always go each in its own.
    let comparing = room.comparing && !begun;
    let on = copy.is_some() || comparing || apart && !looks;
    let fixed = comparing || looks || room.live();
    let tip = match copy {
        Some(copy) => tf!("Trabaja en su worktree, en la rama {branch}", branch = copy.branch),
        None if looks => t!("Con permiso de solo mirar no hace falta").into(),
        None if comparing => t!("Al comparar, cada modelo trabaja en el suyo").into(),
        None if on => t!("Trabajará en una copia, sin tocar tu carpeta").into(),
        None => t!("Trabajará en tu carpeta").into(),
    };
    let (ink, soft, paper, still) = (l.ink, l.soft, l.paper, cx.reduce_motion());
    let face = move |p: crate::feel::Press, _: &mut Window, _: &mut App| {
        let lit = if fixed { 0.0 } else { p.light };
        let mark = on.then(|| {
            let mark = div().absolute().inset_0().flex().items_center().justify_center().rounded(px(4.0)).bg(ink).child(glyph("check", 12.0, paper));
            if still { mark.into_any_element() }
            else { mark.with_animation("pill-worktree-mark", Animation::new(std::time::Duration::from_millis(160)).with_easing(ease_out_quint()), |e, t| e.opacity(t)).into_any_element() }
        });
        div().flex().items_center().gap(px(5.0)).h(px(22.0)).text_color(tint(soft, ink, if on { 1.0 } else { lit })).when(fixed, |d| d.opacity(0.6))
            .child(div().relative().size(px(13.0 * p.scale)).flex_none().rounded(px(4.0)).border_1().border_color(tint(soft, ink, lit)).children(mark))
            .when(named, |d| d.child("Worktree"))
    };
    let said = SharedString::from(format!("Worktree: {tip}"));
    Some(tap("pill-worktree", face).flex_none().says(tip, "").aria_label(said)
        .when(!fixed, |d| d.on_click(cx.listener(|room, _, _, cx| super::apart(room, cx)))).into_any_element())
}

/// The card something docks behind: its usual radius, and where it is when it is the field, whose height says how far its corner turns.
pub struct Card { pub radius: f32, pub at: Option<Rc<Cell<Bounds<Pixels>>>> }
impl Card { pub fn field(room: &Room) -> Card { Card { radius: COMPOSER, at: Some(room.parts.typing.composer_at.clone()) } } }

/// A card down to the one it docks behind (`DockNotch`): its top corners have `top`, and its foot follows the round corners of the
/// card `below`, that starts `step` wider on each side and `under` points above its end. Both are only a breath of ink, so they cannot
/// lie one over the other. `fills` go one over another, and `lit` takes the place of the last under the pointer. The radii are the
/// usual ones: here they become the chosen ones, as in every box.
pub fn dock(top: f32, below: Card, step: f32, under: f32, fills: Vec<Hsla>, lit: Option<Hsla>, line: Hsla) -> impl IntoElement { docked(top, below, step, under, fills, lit, line, false) }
/// The same upside down, for what comes out from behind the foot of the field.
pub fn dock_below(foot: f32, above: Card, step: f32, under: f32, fills: Vec<Hsla>, line: Hsla) -> impl IntoElement { docked(foot, above, step, under, fills, None, line, true) }
/// The light of a row at the top of one, with its corners and a straight foot.
pub fn cap(top: f32, light: Hsla) -> impl IntoElement { docked(top, Card { radius: 0.0, at: None }, 0.0, 0.0, vec![light], None, transparent_black(), false) }
#[allow(clippy::too_many_arguments)]
fn docked(top: f32, below: Card, step: f32, under: f32, fills: Vec<Hsla>, lit: Option<Hsla>, line: Hsla, over: bool) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, _| {
        let near = b.contains(&window.mouse_position());
        let w = f32::from(b.size.width);
        let down = f32::from(b.size.height) - under;
        // Read as it is painted: the field has its place by then. It is measured inside its border, of one point.
        let half = below.at.as_ref().map(|at| f32::from(at.get().size.height) / 2.0 + 1.0).filter(|h| *h > 1.0).unwrap_or(f32::MAX);
        let card = Turn::of(eased(below.radius), half);
        // Where its sides meet the corner of the card below, which starts `step` before them.
        let side = |x: f32| down + card.drop(step + x);
        // While it comes out there is no more room for its corners than what is seen of it.
        let turn = Turn::of(eased(top), side(0.0).min(w / 2.0));
        let at = |x: f32, y: f32| point(b.origin.x + px(x), if over { b.bottom() - px(y) } else { b.origin.y + px(y) });
        let trace = |mut path: PathBuilder, i: f32, close: bool| {
            let corner = turn.inside(i);
            path.move_to(at(i, side(i)));
            for (x, y) in corner.points() { path.line_to(at(i + x, i + y)); }
            for (x, y) in corner.points().rev() { path.line_to(at(w - i - x, i + y)); }
            path.line_to(at(w - i, side(i)));
            if close {
                let long = (card.reach - step).max(0.0);
                let foot = (0..=16).map(|n| long * n as f32 / 16.0);
                for x in foot.clone() { path.line_to(at(w - x, side(x))); }
                for x in foot.rev() { path.line_to(at(x, side(x))); }
                path.close();
            }
            path.build()
        };
        for (at, fill) in fills.iter().enumerate() {
            let fill = lit.filter(|_| near && at + 1 == fills.len()).unwrap_or(*fill);
            if let Ok(path) = trace(PathBuilder::fill(), 0.0, true) { window.paint_path(path, fill); }
        }
        if line.a > 0.0 && let Ok(path) = trace(PathBuilder::stroke(px(1.0)), 0.5, false) { window.paint_path(path, line); }
    }).absolute().inset_0()
}

#[cfg(test)]
mod tests {
    use super::{Parts, fitted};
    #[test]
    fn a_long_count_leaves_before_it_pushes_the_buttons_out() {
        let p = Parts { name: 70.0, branch: Some(120.0), moves: 0.0, worktree: Some(52.0), files: 60.0, count: 26.0, lines: 72.0, act: 0.0, buttons: 2.0 };
        assert!(fitted(900.0, &p).files);
        let mut last = 6;
        for room in (150..900).rev() {
            let s = fitted(room as f32, &p);
            let seen = [s.files, s.folder, s.lines, s.worktree, s.count].iter().filter(|on| **on).count();
            assert!(seen <= last, "at {room} something came back");
            last = seen;
        }
        assert_eq!(last, 0);
        // The width of the picture it was seen in: the words go and the lines stay.
        let s = fitted(420.0, &p);
        assert!(!s.files && s.count);
        // Beside the terminal, in the narrowest column.
        assert!(fitted(308.0, &p).count);
    }
}
