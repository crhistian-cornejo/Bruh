//! The page of the changes (`ReviewView.swift`): which side is which, every file, and a place to write below. Its menus
//! go in the line of the panel, beside its tabs (`ReviewBar`), and under it the strip of answers when there are several.
use crate::speech::tip::Named as _;
use super::{list::{self, Ink}, *};
use crate::{look::*, typing::menu::{self, Entry}};
use gpui::prelude::*;
use gpui_component::input::Textarea;

pub fn counts(added: u64, removed: u64, ink: &Ink) -> Div {
    div().flex().flex_none().gap(px(5.0)).font(ink.mono.clone()).text_size(text::SMALL).font_weight(FontWeight::MEDIUM)
        .when(added > 0, |d| d.child(div().text_color(ink.more).child(format!("+{added}"))))
        .when(removed > 0, |d| d.child(div().text_color(ink.less).child(format!("−{removed}"))))
}

pub fn page(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let ink = Ink::of(window, cx);
    let l = ink.l;
    let width = room.side_width(Side::Changes, window);
    list::settle(room, width);
    // The header is drawn before: it takes the new width in the next drawing.
    if room.parts.review.tight != (width < 440.0) { room.parts.review.tight = width < 440.0; cx.notify(); }
    super::follow(room, window, cx);
    let body = if room.parts.review.files.is_empty() {
        let s = &room.parts.review;
        let words = if s.source.is_none() { t!("Aún no hay cambios") } else { bruh_lang::tr(s.empty) };
        div().size_full().flex().flex_col().items_center().justify_center().gap(px(12.0)).px(px(20.0)).text_center().opacity(if s.loading { 0.0 } else { 1.0 })
            .child(crate::scenery::Illustration::Changes.on_silk(crate::scenery::cloth::low(window), l.ink)).child(div().text_size(text::BODY).font_weight(FontWeight::BOLD).child(words))
            .when(s.source.is_none(), |d| d.child(div().max_w(px(258.0)).text_size(text::BODY).line_height(px(18.0)).text_color(l.soft).child(t!("Pide algo en un proyecto y aquí verás cada línea que cambie."))))
            .into_any_element()
    } else {
        let stuck = list::sticky(room, &ink, cx);
        let s = &room.parts.review;
        let state = s.list.clone();
        let sides = div().h(px(22.0)).flex_none().flex().items_center().gap(px(1.0)).text_size(text::SMALL).font_weight(FontWeight::MEDIUM).text_color(l.soft)
            .children([t!("Original"), t!("Con los cambios")].map(|words| div().flex_1().pl(px(list::START - 48.0)).child(words)));
        let rows = gpui::list(state.clone(), cx.processor(|room, at, window, cx| {
            // The room to leave under the last line, so nothing stays behind what is written below.
            let last = at + 1 == room.parts.review.rows.len();
            let row = list::row(room, at, window, cx);
            if last { div().pb(px(84.0)).child(row).into_any_element() } else { row }
        })).size_full();
        let focus = s.focus.clone().unwrap_or_else(|| cx.focus_handle());
        let held = s.drag.is_some();
        div().size_full().flex().flex_col().when(!s.one, |d| d.child(sides))
            .child(div().id("review-lines").flex_1().min_h_0().relative().overflow_hidden().track_focus(&focus)
                .on_key_down(cx.listener(list::key))
                .on_mouse_up(MouseButton::Left, cx.listener(|room, _, window, cx| list::release(room, window, cx)))
                .on_mouse_up_out(MouseButton::Left, cx.listener(|room, _, window, cx| list::release(room, window, cx)))
                // Past an edge, the page goes on under the pointer.
                .on_mouse_move(cx.listener(move |room, e: &MouseMoveEvent, _, cx| {
                    if !held || e.pressed_button != Some(MouseButton::Left) { return; }
                    let view = room.parts.review.list.viewport_bounds();
                    let by = if e.position.y < view.top() + px(22.0) { -16.0 } else if e.position.y > view.bottom() - px(22.0) { 16.0 } else { return };
                    room.parts.review.list.scroll_by(px(by));
                    cx.notify();
                }))
.on_scroll(cx.listener(|_, _, _, cx| cx.notify()))
                .when(!crate::cards::code::wraps(), |d| d.on_scroll(cx.listener(|room, e: &ScrollEvent, _, cx| {
                    let by = e.delta.pixel_delta(px(16.0));
                    if by.x.abs() <= by.y.abs() { return; }
                    let s = &mut room.parts.review;
                    let longest = s.patches.values().flat_map(|p| p.iter()).flat_map(|p| [&p.left, &p.right]).flatten().map(|l| l.shown.len()).max().unwrap_or(0);
                    s.across = (s.across - f32::from(by.x)).clamp(0.0, longest as f32 * 7.3);
                    cx.notify();
                })))
                .child(rows).children(stuck))
            .into_any_element()
    };
    let s = &room.parts.review;
    let notice = (!s.problem.is_empty()).then(|| div().flex().items_center().gap(px(9.0)).px(px(14.0)).py(px(7.0)).rounded(crate::look::corner::TILE).bg(ink.ground).border_1().border_color(l.ink.opacity(0.1))
        .text_size(text::NOTE).occlude().child(div().min_w_0().text_color(l.wait).line_clamp(3).child(s.problem.clone()))
        .child(crate::feel::stir("problem-x", div().id("problem-x").cursor_pointer().child(glyph("xmark", 14.0, l.soft)).on_click(cx.listener(|room, _, _, cx| { room.parts.review.problem.clear(); cx.notify(); })))));
    // Beside the chat, which has its own field, this one only comes with notes to send.
    let composer = (!s.files.is_empty() && !s.notes.is_empty()).then(|| composer(room, &ink, cx));
    div().size_full().relative().flex().flex_col().border_t_1().border_color(l.ink.opacity(0.06)).child(div().flex_1().min_h_0().child(body))
        .child(div().absolute().left(px(20.0)).right(px(20.0)).bottom(px(14.0)).flex().flex_col().items_center().gap(px(8.0)).children(notice).children(composer))
        .into_any_element()
}
fn composer(room: &Room, ink: &Ink, cx: &mut Context<Room>) -> AnyElement {
    let s = &room.parts.review;
    let (l, can, count) = (ink.l, ready(room, cx), s.notes.len());
    let Some(field) = s.comment.clone() else { return div().into_any_element() };
    let chip = crate::feel::stir("notes", div().id("notes").h(px(28.0)).flex_none().flex().items_center().gap(px(4.0)).px(px(9.0)).rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(0.1)).cursor_pointer()
        .text_size(text::NOTE).font_weight(FontWeight::SEMIBOLD).child(glyph("text.bubble.fill", 14.0, l.ink)).child(count.to_string())
        .says(t!("Comentarios"), "")
        .on_click(cx.listener(|room, e: &ClickEvent, window, cx| {
            let me = cx.weak_entity();
            let mut entries: Vec<Entry> = room.parts.review.notes.iter().map(|n| {
                let (me, path) = (me.clone(), n.path.clone());
                let words = format!("{}:{}{} · {}", leaf(&n.path), n.line, n.last.map(|l| format!("–{l}")).unwrap_or_default(), n.text.chars().take(50).collect::<String>());
                Entry::row(words, move |_, cx| { let _ = me.update(cx, |room, cx| jump(room, &path, cx)); }).icon("message-square")
            }).collect();
            entries.push(Entry::line());
            entries.push(Entry::row(t!("Quitar todos"), move |_, cx| { let _ = me.update(cx, |room, cx| { let s = &mut room.parts.review; s.notes.clear(); s.stale = true; cx.notify(); }); }).icon("trash"));
            menu::open(entries, Bounds::new(e.position(), size(px(1.0), px(1.0))), false, window, cx);
        })));
    let send_button = div().id("send-notes").size(px(28.0)).flex_none().flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(if can { 1.0 } else { 0.10 }))
        .child(glyph("arrow.up", 16.0, if can { ink.ground } else { l.soft })).when(can, |d| d.cursor_pointer())
        .says(if room.live() { t!("Tarea en curso") } else { t!("Enviar a Bruh") }, if cfg!(windows) { t!("Ctrl+Intro") } else { t!("⌘ Intro") })
        .on_click(cx.listener(|room, _, window, cx| send(room, window, cx)));
    let ground: Hsla = if ink.dark { crate::feel::tint(ink.ground, white(), 0.053) } else { ink.ground };
    div().w_full().max_w(px(560.0)).flex().items_end().gap(px(8.0)).pl(px(6.0)).pr(px(6.0)).py(px(6.0)).rounded(px(20.0)).bg(ground.opacity(0.94)).border_1().border_color(l.ink.opacity(0.09)).occlude()
        .shadow(vec![shadow(0.12, 12.0, 4.0)])
        .child(chip)
        .child(div().flex_1().min_w_0().text_size(text::BODY).child(Textarea::new(&field).appearance(false)))
        .child(send_button).into_any_element()
}

/// Whether `review::header` has meaningful controls to show (avoids rendering an empty `Cambios ⌄` bar over the empty state).
pub fn has_header(room: &Room) -> bool {
    let s = &room.parts.review;
    s.shipping || !s.files.is_empty() || s.sources.len() > 1 || git(room)
}

/// The answer on the page, its files and what else can be done, at the right of the tabs.
pub fn header(room: &mut Room, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let s = &room.parts.review;
    if s.shipping {
        return div().flex_1().min_w_0().flex().items_center().gap(px(6.0)).text_size(text::NOTE)
            .child(crate::feel::stir("back-to-lines", div().id("back-to-lines").flex().items_center().gap(px(4.0)).cursor_pointer().font_weight(FontWeight::SEMIBOLD).child(glyph("chevron.left", 12.0, l.soft)).child(t!("Cambios"))
                .on_click(cx.listener(|room, _, _, cx| { room.parts.review.shipping = false; cx.notify(); }))))
            .into_any_element();
    }
    let title = s.source.as_ref().map_or_else(|| t!("Cambios").to_owned(), |s| s.title.clone());
    let shared = s.source.as_ref().is_some_and(|s| matches!(&s.scope, Scope::Talk(turns) if turns.iter().any(|t| t.mixed)));
    let shared = if shared { t!("Otra conversación trabajó a la vez aquí, así que no sé de quién es cada cambio.") } else { "" };
    let help = s.source.as_ref().map(|s| [s.detail.as_str(), room.parts.review.branch.as_str(), shared].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ")).unwrap_or_default();
    let chevron = || glyph("chevron.down", 10.0, l.soft);
    let tight = s.tight;
    let sources = div().id("review-sources").min_w_0().flex().items_center().gap(px(4.0)).cursor_pointer().font_weight(FontWeight::SEMIBOLD)
        .child(div().min_w_0().truncate().child(title.clone())).child(chevron())
        .when(!help.is_empty(), |d| d.says(help.clone(), ""))
        .on_click(cx.listener(|room, e: &ClickEvent, window, cx| { let entries = source_entries(room, cx); menu::open(entries, under(e), true, window, cx); }));
    let how_many = if s.files.len() == 1 { t!("1 archivo").to_owned() } else { tf!("{n} archivos", n = s.files.len()) };
    let files = div().id("review-files").map(|d| if tight { d.min_w_0() } else { d.flex_none() }).flex().items_center().gap(px(4.0)).cursor_pointer().map(|d| if tight { d.font_weight(FontWeight::SEMIBOLD) } else { d.text_color(l.soft) })
        .child(div().min_w_0().truncate().child(how_many)).child(chevron())
        .says(if tight { title } else { t!("Ir a un archivo").to_owned() }, if cfg!(windows) { "Alt ↑ ↓" } else { "⌥↑ ⌥↓" })
        .on_click(cx.listener(move |room, e: &ClickEvent, window, cx| {
            let mut entries = file_entries(room, cx);
            // Narrow, the name of what is compared did not fit and left three dots: it goes at the head of the only menu.
            if tight {
                let mut heads = scope_entries(room, false, cx);
                let answers = scope_entries(room, true, cx);
                let name = room.parts.review.source.as_ref().filter(|s| s.scope == Scope::Answer).map_or_else(|| t!("Respuestas de Bruh").to_owned(), |s| s.title.clone());
                if !answers.is_empty() { heads.push(Entry::more(name, answers)); }
                heads.push(Entry::line());
                entries.splice(0..0, heads);
            }
            menu::open(entries, under(e), true, window, cx);
        }));
    let more = crate::feel::stir("review-more", div().id("review-more").w(px(22.0)).h(px(20.0)).flex_none().flex().items_center().justify_center().cursor_pointer().child(glyph("ellipsis", 14.0, l.soft))
        .says(t!("Más opciones"), "")
        .on_click(cx.listener(|room, e: &ClickEvent, window, cx| more_menu(room, e.position(), window, cx))));
    let any = !room.parts.review.files.is_empty();
    // One press goes from what is seen to the other; the menu has the automatic one.
    let two = !room.parts.review.one;
    let columns = crate::feel::stir("review-columns", div().id("review-columns").w(px(22.0)).h(px(20.0)).flex_none().flex().items_center().justify_center().rounded(corner::SMALL).cursor_pointer().when(two, |d| d.bg(l.ink.opacity(0.09)))
        .child(glyph("columns-2", 16.0, if two { l.ink } else { l.soft })).says(if two { t!("Ver en una columna") } else { t!("Ver en dos columnas") }, "")
        .on_click(cx.listener(move |room, _, _, cx| set_columns(room, if two { Columns::One } else { Columns::Two }, cx))));
    div().flex_1().min_w_0().ml(px(-6.0 + 6.0)).flex().items_center().gap(px(8.0)).text_size(text::NOTE).whitespace_nowrap()
        .child(div().flex_1().min_w_0().flex().map(|d| if tight && any { d.child(files) } else { d.child(sources).when(any, |d| d.child(div().flex_1().min_w(px(8.0))).child(files)) }))
        // Narrow there is no room for it beside the files: it stays in the menu.
        .when(any, |d| d.when(!tight, |d| d.child(columns)).child(more))
        // With nothing to list, the project's branch is still in reach.
        .when(!any && git(room), |d| d.child(crate::feel::stir("review-ship", div().id("review-ship").cursor_pointer().child(glyph("arrow.triangle.branch", 14.0, l.soft)).says(t!("Rama y pull request"), "")
            .on_click(cx.listener(|room, _, _, cx| { room.parts.review.shipping = true; cx.notify(); })))))
        .into_any_element()
}
/// Where the menu of a word of the header opens.
fn under(e: &ClickEvent) -> Bounds<Pixels> { Bounds::new(point(e.position().x - px(20.0), e.position().y - px(8.0)), size(px(40.0), px(18.0))) }
/// What can be compared: how much of the work, and each answer of Bruh.
fn source_entries(room: &Room, cx: &mut Context<Room>) -> Vec<Entry> { [scope_entries(room, false, cx), scope_entries(room, true, cx)].concat() }
/// The scopes, or the answers one by one.
fn scope_entries(room: &Room, answers: bool, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.weak_entity();
    let s = &room.parts.review;
    let now = s.source.as_ref().map(|s| s.id.clone());
    let place = |s: &Source| match s.scope { Scope::Loose => 0, Scope::Branch => 1, Scope::Talk(_) => 2, Scope::Answer => 3 };
    let mut of: Vec<&Source> = s.sources.iter().filter(|s| (s.scope == Scope::Answer) == answers).collect();
    of.sort_by_key(|s| place(s));
    let head = (!of.is_empty()).then(|| Entry::header(if answers { t!("Respuestas de Bruh") } else { t!("Alcance") }));
    head.into_iter().chain(of.into_iter().map(|source| {
        let (me, chosen) = (me.clone(), source.clone());
        Entry::row(source.title.clone(), move |_, cx| { let _ = me.update(cx, |room, cx| choose(room, chosen.clone(), None, cx)); }).note(source.detail.clone()).on(now.as_ref() == Some(&source.id))
    })).collect()
}
/// The files, each with how much it changed.
fn file_entries(room: &Room, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.weak_entity();
    room.parts.review.files.iter().map(|f| {
        let (me, path) = (me.clone(), f.path.clone());
        let much: Vec<String> = [('+', f.added), ('−', f.removed)].into_iter().filter(|c| c.1 > 0).map(|c| format!("{}{}", c.0, c.1)).collect();
        Entry::row(leaf(&f.path).to_owned(), move |_, cx| { let _ = me.update(cx, |room, cx| jump(room, &path, cx)); }).note(much.join(" "))
    }).collect()
}
/// The conversation in front works in a project under git.
fn git(room: &Room) -> bool { room.front().is_some_and(|c| c.project.is_some() && c.ship.git.is_object()) }
fn more_menu(room: &mut Room, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Room>) {
    let s = &room.parts.review;
    let Some(source) = s.source.clone() else { return };
    let (all_shut, whole, busy) = (s.folded.len() >= s.files.len(), s.whole, room.live());
    let me = cx.weak_entity();
    let does = |run: Box<dyn Fn(&mut Room, &mut Window, &mut Context<Room>)>| { let me = me.clone(); move |window: &mut Window, cx: &mut App| { let _ = me.update(cx, |room, cx| run(room, window, cx)); } };
    let mut entries = vec![
        Entry::row(t!("Que Bruh lo revise"), does(Box::new(|room, window, cx| examine(room, window, cx)))).icon("glasses").enabled(!busy),
        Entry::line(),
        Entry::row(t!("Archivos completos"), does(Box::new(move |room, _, cx| {
            room.parts.review.whole = !whole;
            let at = whole_file(room);
            cx.background_executor().spawn(async move { if whole { let _ = std::fs::remove_file(at); } else { let _ = std::fs::write(at, ""); } }).detach();
            load(room, cx);
        }))).icon("file-text").on(whole),
        Entry::more(t!("Columnas"), [(Columns::Auto, t!("Según el ancho")), (Columns::One, t!("Una")), (Columns::Two, t!("Dos"))].into_iter()
            .map(|(to, words)| Entry::row(words, does(Box::new(move |room, _, cx| set_columns(room, to, cx)))).on(s.columns == to)).collect()).icon("columns-2"),
        Entry::row(t!("Ajustar las líneas"), does(Box::new(|room, _, cx| crate::cards::code::turn_wrap(room, cx)))).icon("text-wrap").on(crate::cards::code::wraps()),
        if all_shut { Entry::row(t!("Mostrar todos"), does(Box::new(|room, _, cx| fold_all(room, false, cx)))).sf("rectangle.expand.vertical", "chevrons-up-down") }
        else { Entry::row(t!("Ocultar todos"), does(Box::new(|room, _, cx| fold_all(room, true, cx)))).icon("fold-vertical") },
        Entry::line(),
    ];
    match &source.changes {
        Some(changes) => entries.push(Entry::row(if changes.undone { t!("Ya está deshecho") } else { t!("Deshacer todo…") }, does(Box::new(|room, window, cx| {
            let asked = crate::question::Asked::new("undo", t!("¿Dejar los archivos como estaban antes de esta respuesta?"), t!("Deshacer todo"), |room, _, cx| undo(room, None, cx)).loses();
            crate::question::ask(room, asked, window, cx);
        }))).icon("undo").enabled(!working(room, &source.folder) && !changes.undone)),
        None => { let again = s.sources.iter().find(|n| n.id == source.id).unwrap_or(&source).clone(); entries.push(Entry::row(t!("Actualizar"), does(Box::new(move |room, _, cx| choose(room, again.clone(), None, cx)))).icon("rotate-cw")) }
    }
    // What only Bruh Native does with the project's git.
    if git(room) {
        entries.push(Entry::line());
        entries.push(Entry::row(t!("Rama y pull request…"), does(Box::new(|room, _, cx| { room.parts.review.shipping = true; cx.notify(); }))).icon("git-branch"));
    }
    menu::open(entries, Bounds::new(point(at.x - px(11.0), at.y - px(10.0)), size(px(22.0), px(20.0))), true, window, cx);
}
