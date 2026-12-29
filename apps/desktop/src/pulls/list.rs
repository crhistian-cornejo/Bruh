//! The list: its pages, what is sifted and the pull requests in the group of what they wait for. With room it is a table of one
//! line each; beside what is read, or in the panel of the chat, each takes two.
use super::{*, kit::{GROUP, ICON, INSET, NAME, PAIR, ROW, SIGNED, TOOLS, WHEN, figures, group, line, tool}};
use crate::{sides::list::{ago, place}, typing::menu::{self, Entry}};
use bruh_core::{model::now, pulls::{Checks, Decision, Group, Pull, State as Life, View, arrange}};

/// From this width each one goes in a single line.
const TABLE: f32 = 720.0;
/// And from this one its labels fit too.
const LABELS: f32 = 900.0;
/// How many of a group are drawn until the rest are asked for.
const FEW: usize = 25;

fn query(room: &Room, cx: &App) -> String {
    if !room.parts.pulls.searching && !in_panel(room) { return String::new(); }
    room.parts.pulls.search.as_ref().map(|f| f.read(cx).value().to_string()).unwrap_or_default()
}
/// The panel is of one project: what only makes sense among several is left out there.
fn sift(room: &Room) -> Sift { let s = room.parts.pulls.sift.clone(); if in_panel(room) { Sift { by_project: false, ..s } } else { s } }
/// All that are in sight, in the order they are seen: folded groups are skipped.
pub(super) fn order(room: &Room, cx: &App) -> Vec<At> {
    let kept = lists(room, &scope(room));
    let found: Vec<&List> = kept.iter().filter_map(|k| k.value.as_ref()).collect();
    let s = &room.parts.pulls;
    arrange(&found, &sift(room), &query(room, cx)).into_iter().filter(|g| !s.shut.contains(&g.key))
        .flat_map(|g| { let most = if s.long.contains(&g.key) { usize::MAX } else { FEW }; g.at.into_iter().take(most) }).map(|(l, i)| (found[l].repo.clone(), found[l].pulls[i].number)).collect()
}

/// What stands in its way, in few words. That all is well needs none in the table: its group says it.
fn state(p: &Pull, l: &Look, all: bool) -> Option<(SharedString, Hsla)> {
    if p.state != Life::Open { return None; }
    if p.conflict { return Some((t!("Conflictos").into(), l.wait)); }
    match (p.checks, p.review) {
        (Checks::Failed, _) => Some((t!("Fallan").into(), l.bad)),
        (_, Decision::Changes) => Some((t!("Cambios pedidos").into(), l.wait)),
        (Checks::Running, _) if all => Some((t!("En marcha").into(), l.soft)),
        (Checks::Ok, _) if all => Some((t!("Todo pasa").into(), l.soft)),
        _ => None,
    }
}
fn signed(p: &Pull, l: &Look) -> (Div, Div) {
    (div().text_color(l.good).child(format!("+{}", p.added)), div().text_color(l.bad).child(format!("−{}", p.removed)))
}
fn label(one: &core::Label, framed: bool, l: &Look) -> Div {
    div().map(|d| if framed { d.flex_none() } else { d.min_w_0() }).flex().items_center().gap(px(5.0)).text_size(text::NOTE).when(framed, |d| d.h(px(22.0)).px(px(8.0)).rounded(px(6.0)).border_1().border_color(l.ink.opacity(0.11)))
        .child(div().size(px(6.0)).flex_none().rounded_full().bg(one.color.map_or(l.soft, |c| gpui::rgb(c).into()))).child(div().min_w_0().max_w(px(110.0)).truncate().child(one.name.clone()))
}
fn one(room: &Room, repo: &Repo, p: &Pull, width: f32, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let at = (repo.clone(), p.number);
    let on = room.parts.pulls.chosen.as_ref() == Some(&at);
    let (icon, ink) = sign(p, &l);
    let name = format!("{}#{}", repo.name, p.number);
    let when = ago(p.updated, now());
    let (more, less) = signed(p, &l);
    let row = line(SharedString::from(format!("pull {} {}", repo.named(), p.number)), tf!("Pull request {n}: {title}", n = p.number, title = p.title).into(), on, cx);
    let row = if width >= TABLE {
        row.h(px(ROW)).items_center().text_size(text::BODY).line_height(px(18.0))
            .child(div().w(px(ICON + 10.0)).flex_none().child(glyph(icon, ICON, ink)))
            .child(figures(div()).w(px(NAME)).flex_none().pr(px(10.0)).truncate().text_color(l.soft).child(name))
            .child(face(&p.author, &p.picture, 18.0, cx))
            .child(div().flex_1().min_w_0().pl(px(9.0)).pr(px(14.0)).truncate().font_weight(FontWeight::MEDIUM).child(p.title.clone()))
            .children(state(p, &l, false).map(|(words, ink)| div().flex_none().pr(px(12.0)).text_size(text::NOTE).text_color(ink).child(words)))
            .when(width >= LABELS, |d| d.child(div().flex_none().flex().gap(px(5.0)).children(p.labels.iter().take(2).map(|one| label(one, true, &l)))))
            .child(figures(more).w(px(SIGNED + 10.0)).flex_none().text_right())
            .child(figures(less).w(px(SIGNED)).flex_none().text_right())
            .child(figures(div()).w(px(WHEN + 8.0)).flex_none().text_right().text_color(l.soft).child(when))
    } else {
        row.h(px(PAIR)).items_start().pt(px(6.0))
            .child(div().w(px(ICON + 10.0)).h(px(18.0)).flex_none().flex().items_center().child(glyph(icon, ICON, ink)))
            .child(div().flex_1().min_w_0().flex().flex_col()
                .child(div().w_full().flex().items_center().gap(px(10.0)).line_height(px(18.0))
                    .child(div().flex_1().min_w_0().truncate().text_size(text::BODY).font_weight(FontWeight::MEDIUM).child(p.title.clone()))
                    .child(figures(div()).flex_none().text_size(text::NOTE).text_color(l.soft).child(when)))
                .child(figures(div()).w_full().h(px(17.0)).overflow_hidden().flex().items_center().gap(px(9.0)).whitespace_nowrap().text_size(text::NOTE).line_height(px(17.0)).text_color(l.soft)
                    .child(div().flex_none().child(name)).children(state(p, &l, true).map(|(words, ink)| div().flex_none().text_color(ink).child(words)))
                    .child(div().flex_none().flex().gap(px(6.0)).child(more).child(less)).children(p.labels.iter().take(2).map(|one| label(one, false, &l)))))
    };
    row.on_click(cx.listener(move |room, _, _, cx| {
        choose(room, Some(at.clone()), cx);
        // Beside the chat it has a tab of its own.
        if in_panel(room) { room.side = Some(Side::Pull); cx.notify(); }
    })).into_any_element()
}

fn change(room: &mut Room, by: impl FnOnce(&mut State), cx: &mut Context<Room>) {
    by(&mut room.parts.pulls);
    room.parts.pulls.list_scroll.set_offset(point(px(0.0), px(0.0)));
    read_lists(room, false, cx);
    cx.notify();
}
type Turn = Rc<dyn Fn(&mut State)>;
fn entry(title: impl Into<SharedString>, on: bool, me: &WeakEntity<Room>, by: Turn) -> Entry {
    let me = me.clone();
    Entry::row(title, move |_, cx| { let by = by.clone(); let _ = me.update(cx, |room, cx| change(room, |s| by(s), cx)); }).on(on)
}
/// What is left in sight: a project, whose they are and a label.
fn filters(room: &mut Room, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Room>) {
    let me = cx.weak_entity();
    let s = &room.parts.pulls;
    let mut entries = vec![Entry::header(t!("De quién"))];
    let (mine, asked) = (s.sift.mine, s.sift.asked);
    entries.push(entry(t!("Mías"), mine, &me, Rc::new(move |s| { (s.sift.mine, s.sift.asked) = (!mine, false); })).icon("user"));
    entries.push(entry(t!("Piden mi revisión"), asked, &me, Rc::new(move |s| { (s.sift.mine, s.sift.asked) = (false, !asked); })).icon("eye"));
    let projects = room.desk.read(|s| s.prefs.projects.clone());
    if !in_panel(room) && projects.len() > 1 {
        entries.push(Entry::header(t!("Proyecto")));
        for path in projects {
            let on = s.only.as_ref() == Some(&path);
            entries.push(entry(place(Some(&path)), on, &me, Rc::new(move |s| s.only = (!on).then(|| path.clone()))).icon("folder"));
        }
    }
    let mut labels: Vec<String> = Vec::new();
    for one in lists(room, &scope(room)).iter().filter_map(|k| k.value.as_ref()).flat_map(|l| &l.pulls).flat_map(|p| &p.labels) { if !labels.contains(&one.name) { labels.push(one.name.clone()); } }
    if !labels.is_empty() { entries.push(Entry::header(t!("Etiqueta"))); }
    for name in labels.into_iter().take(10) {
        let on = s.sift.label.as_ref() == Some(&name);
        entries.push(entry(name.clone(), on, &me, Rc::new(move |s| s.sift.label = (!on).then(|| name.clone()))).icon("tag"));
    }
    menu::open(entries, Bounds::new(at, size(px(1.0), px(1.0))), true, window, cx);
}
/// How they go together and which goes first.
fn display(room: &mut Room, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Room>) {
    let me = cx.weak_entity();
    let s = room.parts.pulls.sift.clone();
    let mut entries = vec![];
    if !in_panel(room) {
        entries.push(Entry::header(t!("Agrupar por")));
        entries.push(entry(t!("Estado"), !s.by_project, &me, Rc::new(|s| s.sift.by_project = false)));
        entries.push(entry(t!("Proyecto"), s.by_project, &me, Rc::new(|s| s.sift.by_project = true)));
    }
    entries.push(Entry::header(t!("Primero")));
    entries.push(entry(t!("Las más recientes"), !s.largest, &me, Rc::new(|s| s.sift.largest = false)));
    entries.push(entry(t!("Las que más cambian"), s.largest, &me, Rc::new(|s| s.sift.largest = true)));
    menu::open(entries, Bounds::new(at, size(px(1.0), px(1.0))), true, window, cx);
}
fn views(room: &mut Room, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Room>) {
    let me = cx.weak_entity();
    let now = room.parts.pulls.sift.view;
    let entries = View::EVERY.into_iter().map(|v| entry(v.title(), v == now, &me, Rc::new(move |s| s.sift.view = v))).collect();
    menu::open(entries, Bounds::new(at, size(px(1.0), px(1.0))), true, window, cx);
}
/// The pages at the left and what sifts them at the right. When the pages do not fit, the one in sight opens the others.
fn tools(room: &Room, width: f32, cx: &mut Context<Room>) -> Div {
    let s = &room.parts.pulls;
    let sifted = s.sift.mine || s.sift.asked || s.sift.label.is_some() || s.only.is_some() && !in_panel(room);
    let arranged = s.sift.largest || s.sift.by_project && !in_panel(room);
    let view = s.sift.view;
    let need = View::EVERY.iter().map(|v| takes(v.title(), false) + 6.0).sum::<f32>() + 2.0 * (PAD + BUTTON + 6.0);
    let pages = if need <= width {
        choices(View::EVERY.into_iter().map(|v| (SharedString::from(format!("pulls {v:?}")), v.title().into(), v == view)).collect(), true, cx, |room, i, cx| change(room, |s| s.sift.view = View::EVERY[i], cx)).into_any_element()
    } else {
        button("pulls-view", "chevron-down", view.title(), false, cx).on_click(cx.listener(|room, e: &ClickEvent, window, cx| views(room, e.position(), window, cx))).into_any_element()
    };
    div().w_full().h(px(TOOLS)).flex_none().flex().items_center().gap(px(6.0)).px(px(PAD)).child(pages).child(div().flex_1())
        .child(tool("pulls-filter", "list-filter", t!("Filtrar"), sifted, cx, filters))
        .child(tool("pulls-display", "sliders-horizontal", t!("Agrupar y ordenar"), arranged, cx, display))
}
/// What is being sifted, told whole, each with its way out.
fn chips(room: &Room, cx: &mut Context<Room>) -> Option<Div> {
    let l = Look::of(cx);
    let s = &room.parts.pulls;
    let mut all: Vec<(&'static str, &'static str, String, Turn)> = Vec::new();
    if let Some(only) = s.only.as_ref().filter(|_| !in_panel(room)) { all.push(("folder", t!("Proyecto"), place(Some(only)), Rc::new(|s| s.only = None))); }
    if s.sift.mine { all.push(("user", t!("De quién"), t!("Mías").into(), Rc::new(|s| s.sift.mine = false))); }
    if s.sift.asked { all.push(("eye", t!("De quién"), t!("Piden mi revisión").into(), Rc::new(|s| s.sift.asked = false))); }
    if let Some(name) = &s.sift.label { all.push(("tag", t!("Etiqueta"), name.clone(), Rc::new(|s| s.sift.label = None))); }
    if all.is_empty() { return None; }
    let edge = l.ink.opacity(0.11);
    let over = l.ink.opacity(0.06);
    Some(div().w_full().flex_none().flex().flex_wrap().gap(px(6.0)).px(px(PAD)).pb(px(8.0)).children(all.into_iter().map(|(icon, name, value, by)| {
        div().h(px(26.0)).max_w_full().flex().items_center().rounded(EDGE).border_1().border_color(edge).bg(ground(&l)).text_size(text::NOTE).overflow_hidden()
            .child(div().h_full().flex_none().px(px(8.0)).flex().items_center().gap(px(6.0)).text_color(l.soft).child(glyph(icon, 13.0, l.soft)).child(name))
            .child(div().h_full().min_w_0().px(px(8.0)).flex().items_center().border_l_1().border_color(edge).font_weight(FontWeight::MEDIUM).child(div().min_w_0().truncate().child(value)))
            .child(press(div().id(SharedString::from(format!("unsift {icon}")))).focusable().tab_stop(true).aria_label(tf!("Quitar {name}", name = name)).h_full().w(px(26.0)).flex_none().flex().items_center().justify_center().border_l_1().border_color(edge)
                .hover(move |s| s.bg(over)).focus_visible(move |s| s.bg(over)).child(glyph("x", 12.0, l.soft)).on_click(cx.listener(move |room, _, _, cx| { let by = by.clone(); change(room, |s| by(s), cx) })))
    })))
}
/// The search of the panel, which has no line of names to put it in.
fn field(room: &Room, cx: &mut Context<Room>) -> Option<Div> {
    let l = Look::of(cx);
    let field = room.parts.pulls.search.clone().filter(|_| in_panel(room))?;
    let written = !field.read(cx).value().is_empty();
    let clear = |room: &mut Room, window: &mut Window, cx: &mut Context<Room>| { if let Some(f) = room.parts.pulls.search.clone() { f.update(cx, |f, cx| f.set_value("", window, cx)); } cx.notify(); };
    Some(div().px(px(PAD)).pb(px(8.0)).child(div().h(px(BUTTON)).flex().items_center().gap(px(7.0)).px(px(10.0)).rounded(EDGE).bg(ground(&l)).border_1().border_color(l.ink.opacity(0.11))
        .on_key_down(cx.listener(move |room, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" && written { cx.stop_propagation(); clear(room, window, cx); }))
        .child(glyph("search", 14.0, l.soft)).child(div().flex_1().min_w_0().text_size(text::BODY).child(gpui_component::input::Input::new(&field).appearance(false).px_0().text_size(text::BODY)))
        .when(written, |d| d.child(press(div().id("pulls-unsearch")).focusable().tab_stop(true).aria_label(t!("Borrar la búsqueda")).flex_none().child(glyph("circle-x", 15.0, l.soft)).on_click(cx.listener(move |room, _, window, cx| clear(room, window, cx)))))))
}
fn nothing(room: &Room, looked: bool, cx: &mut Context<Room>) -> AnyElement {
    let s = &room.parts.pulls.sift;
    if looked || s.mine || s.asked || s.label.is_some() {
        let out = (!looked).then(|| button("pulls-unsift", "x", t!("Quitar filtros"), false, cx).on_click(cx.listener(|room, _, _, cx| change(room, |s| { s.only = None; s.sift = Sift { view: s.sift.view, by_project: s.sift.by_project, largest: s.sift.largest, ..Sift::default() }; }, cx))).into_any_element());
        return blank("search", t!("Sin coincidencias"), "", out, cx);
    }
    match s.view {
        View::Open => blank("git-pull-request", t!("Ninguna pull request abierta"), t!("Cuando alguien abra una, saldrá aquí."), None, cx),
        View::Ready => blank("circle-check", t!("Ninguna lista para fusionar"), "", None, cx),
        View::Merged => blank("git-merge", t!("Ninguna fusionada"), "", None, cx),
        View::All => blank("git-pull-request", t!("Ninguna pull request"), "", None, cx),
    }
}
fn rows(room: &Room, found: &[&List], groups: Vec<Group>, width: f32, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let mut all: Vec<AnyElement> = Vec::new();
    for g in groups {
        let shut = room.parts.pulls.shut.contains(&g.key);
        let long = room.parts.pulls.long.contains(&g.key);
        let key = g.key.clone();
        let gap = if all.is_empty() { 0.0 } else { 8.0 };
        all.push(div().w_full().flex_none().pt(px(gap)).pb(px(2.0)).child(group(SharedString::from(format!("group {key}")), g.title.into(), g.at.len(), shut, cx)
            .on_click(cx.listener(move |room, _, _, cx| { let s = &mut room.parts.pulls.shut; if !s.remove(&key) { s.insert(key.clone()); } cx.notify(); }))).into_any_element());
        if shut { continue; }
        let left = g.at.len().saturating_sub(FEW);
        for (n, i) in g.at.iter().take(if long { usize::MAX } else { FEW }) { all.push(one(room, &found[*n].repo, &found[*n].pulls[*i], width, cx)); }
        if left > 0 {
            let key = g.key;
            let words: SharedString = if long { t!("Ver menos").into() } else { tf!("Ver más ({more})", more = left).into() };
            all.push(line(SharedString::from(format!("more {key}")), words.clone(), false, cx).h(px(GROUP)).items_center().pl(px(INSET + ICON + 8.5)).text_size(text::NOTE).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(words)
                .on_click(cx.listener(move |room, _, _, cx| { let s = &mut room.parts.pulls.long; if !s.remove(&key) { s.insert(key.clone()); } cx.notify(); })).into_any_element());
        }
    }
    // Of the busiest repositories only the last ones are brought.
    let (total, here) = found.iter().fold((0, 0), |sum, l| (sum.0 + l.total, sum.1 + l.pulls.len() as u64));
    if total > here { all.push(div().px(px(INSET)).pt(px(10.0)).text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(tf!("Se ven las últimas. En GitHub hay {n}.", n = total)).into_any_element()); }
    let scroll = room.parts.pulls.list_scroll.clone();
    let off = scroll.clone();
    crate::frost::fade_edges(
        div().id("pulls-list").size_full().overflow_y_scroll().track_scroll(&scroll).on_scroll(cx.listener(|_, _, _, cx| cx.notify())).child(div().w_full().flex().flex_col().px(px(PAD)).pb(px(PAD)).children(all)),
        move |_| {
            let at = f32::from(-off.offset().y);
            (px(if at > 2.0 { 14.0 } else { 0.0 }), px(if f32::from(off.max_offset().y) - at > 2.0 { 18.0 } else { 0.0 }))
        },
    ).size_full().into_any_element()
}

pub(super) fn column(room: &Room, width: f32, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let kept = lists(room, &scope(room));
    let found: Vec<&List> = kept.iter().filter_map(|k| k.value.as_ref()).collect();
    let words = query(room, cx);
    // A folder that is not in GitHub has none to show: it only matters when they are all like that.
    let trouble = kept.iter().filter_map(|k| k.trouble.clone()).find(|t| *t != Trouble::NoRepo);
    let body = if found.is_empty() {
        let loading = kept.is_empty() || kept.iter().any(|k| k.loading);
        match trouble.clone().or_else(|| kept.iter().find_map(|k| k.trouble.clone())) {
            Some(why) if !loading => stuck(&why, cx),
            _ => div().size_full().flex().flex_col().items_center().justify_center().gap(px(10.0)).child(crate::scenery::loops::spinner("pulls-loading", l.soft)).child(div().text_size(text::NOTE).text_color(l.soft).child(t!("Leyendo GitHub…"))).into_any_element(),
        }
    } else {
        let groups = arrange(&found, &sift(room), &words);
        if groups.is_empty() { nothing(room, !words.trim().is_empty(), cx) } else { rows(room, &found, groups, width, cx) }
    };
    // What there was stays; why it could not be read again is said over it.
    let notice = trouble.filter(|_| !found.is_empty()).map(|why| div().flex_none().mx(px(PAD)).mb(px(8.0)).flex().items_center().gap(px(7.0)).px(px(INSET)).py(px(6.0)).rounded(EDGE).bg(l.ink.opacity(0.05))
        .child(glyph("triangle-alert", 13.0, l.wait)).child(div().flex_1().min_w_0().text_size(text::NOTE).line_height(px(16.0)).line_clamp(3).child(why.words())));
    div().size_full().flex().flex_col().child(tools(room, width, cx)).children(field(room, cx)).children(chips(room, cx)).children(notice).child(div().flex_1().min_h_0().child(body)).into_any_element()
}
