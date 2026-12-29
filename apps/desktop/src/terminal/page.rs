//! The terminals one beside the other, with the button for another one, over the page of the one in front (`TerminalStage`).
use crate::speech::tip::Named as _;
use super::{screen, tabs::MOST};
use crate::{feel::{self, tap}, look::*, room::Room, speech::tip};
use gpui::{prelude::*, *};
use std::path::Path;

/// With the home of the user written short.
fn short(folder: &Path) -> String {
    match folder.strip_prefix(bruh_core::process::home()) { Ok(rest) if rest.as_os_str().is_empty() => "~".into(), Ok(rest) => Path::new("~").join(rest).display().to_string(), Err(_) => folder.display().to_string() }
}
/// A green dot: something is running there.
fn working() -> Div { div().flex_none().size(px(6.0)).rounded_full().bg(rgb(0x34c759)) }

/// The button for another one, after the last of them.
fn another(room: &Room, cx: &mut Context<Room>) -> AnyElement {
    let (l, full) = (Look::of(cx), room.parts.terminal.tabs.full());
    let add = tap("terminal-add", move |p, _, _| {
        div().size(px(28.0 * p.scale)).flex().items_center().justify_center().rounded(px(8.0)).bg(l.ink.opacity(if p.held { 0.12 } else { 0.06 * p.light })).child(glyph("plus", 15.0 * p.scale, l.soft))
    }).size(px(28.0)).aria_label(t!("Abrir otra terminal")).when(!full, |d| d.on_click(cx.listener(|room, _, _, cx| { super::add(room); cx.notify(); })));
    tip("terminal-another", if full { tf!("Ya hay {n} terminales", n = MOST) } else { t!("Otra terminal").into() }).keys(if full { "" } else if cfg!(target_os = "macos") { "⌘ T" } else { t!("Ctrl+Mayús+T") }).below()
        .child(div().flex_none().when(full, |d| d.opacity(0.35)).child(add)).into_any_element()
}

/// A long name keeps its start and its end.
fn middle(name: &str, most: f32, weight: FontWeight, window: &Window) -> String {
    let font = Font { weight, ..window.text_style().font() };
    let wide = |text: &str| {
        let run = TextRun { len: text.len(), font: font.clone(), color: black(), background_color: None, underline: None, strikethrough: None };
        f32::from(window.text_system().shape_line(text.to_owned().into(), px(12.0), &[run], None).width)
    };
    if wide(name) <= most { return name.to_owned(); }
    let all: Vec<char> = name.chars().collect();
    (2..all.len()).rev().map(|keep| all[..keep.div_ceil(2)].iter().chain(&['…']).chain(&all[all.len() - keep / 2..]).collect::<String>()).find(|t| wide(t) <= most).unwrap_or_else(|| "…".into())
}

fn tab(room: &Room, id: u64, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let tabs = &room.parts.terminal.tabs;
    let Some(one) = tabs.all.iter().find(|t| t.id == id) else { return div().into_any_element() };
    let (on, hot, busy, lone) = (tabs.now().id == id, room.parts.terminal.hot == Some(id), one.working, tabs.all.len() == 1);
    let weight = if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM };
    let name = tabs.name(id);
    let label = middle(&name, 150.0, weight, window);
    let folder = one.folder.as_deref().map(short).unwrap_or_default();
    let ground = feel::follow(("terminal-tab", id as usize), if on { 0.1 } else if hot { 0.06 } else { 0.0 }, feel::smooth(0.13), window, cx);
    let shut = feel::follow(("terminal-shut", id as usize), if on || hot { 1.0 } else { 0.0 }, feel::smooth(0.13), window, cx);
    let open = tap(("terminal-open", id as usize), move |p, _, _| {
        div().h(px(28.0 * p.scale)).flex().items_center().gap(px(6.0)).pl(px(9.0)).when(lone, |d| d.pr(px(10.0))).text_size(px(12.0 * p.scale)).font_weight(weight).whitespace_nowrap()
            .child(if busy { working().into_any_element() } else { glyph("square-terminal", 14.0 * p.scale, l.soft).into_any_element() })
            .child(label.clone())
    }).h(px(28.0)).aria_label(SharedString::from(if busy { tf!("{name}, con algo en marcha", name = name) } else { name.clone() }))
        .when(!folder.is_empty(), |d| d.says(folder.clone(), ""))
        .on_click(cx.listener(move |room, _, _, cx| { super::pick(room, id); cx.notify(); }));
    let close = tap(("terminal-close", id as usize), move |p, _, _| div().w(px(22.0 * p.scale)).h(px(28.0 * p.scale)).flex().items_center().justify_center().child(glyph("x", 12.0 * p.scale, l.soft)))
        .w(px(22.0)).h(px(28.0)).aria_label(SharedString::from(tf!("Cerrar {name}", name = name))).says(t!("Cerrar la terminal"), "")
        .on_click(cx.listener(move |room, _, window, cx| super::ask_close(room, id, window, cx)));
    div().id(("terminal-capsule", id as usize)).flex_none().flex().items_center().rounded(px(8.0)).bg(l.ink.opacity(ground))
        .on_hover(cx.listener(move |room, over: &bool, _, cx| {
            let hot = &mut room.parts.terminal.hot;
            if *over { *hot = Some(id); } else if *hot == Some(id) { *hot = None; }
            cx.notify();
        }))
        .when(on, |d| d.child(crate::finish::raised(8.0, (ground / 0.1).clamp(0.0, 1.0), &l)))
        // The only one cannot be closed.
        .child(open).when(!lone, |d| d.child(div().opacity(shut).child(close))).into_any_element()
}

/// They have their own row even when there is only one: beside the tabs of the panel, its name was taken for one of them.
pub fn stage(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    slide(room, window, cx);
    let ids: Vec<u64> = room.parts.terminal.tabs.all.iter().map(|t| t.id).collect();
    let all: Vec<AnyElement> = ids.into_iter().map(|id| tab(room, id, window, cx)).collect();
    let row = div().flex_none().w_full().h(px(28.0)).flex().items_center().gap(px(4.0)).px(px(12.0))
        .child(div().id("terminal-tabs").min_w_0().flex().items_center().gap(px(4.0)).overflow_x_scroll().restrict_scroll_to_axis().track_scroll(&room.parts.terminal.scroll).children(all))
        .child(another(room, cx));
    div().flex_1().min_h_0().flex().flex_col().gap(px(8.0)).child(row).child(screen::view(room, window, cx)).into_any_element()
}
/// The row goes to the chosen tab when it changes, or when there is another room for it.
fn slide(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let state = &mut room.parts.terminal;
    let wide = state.scroll.bounds().size.width;
    if wide != state.wide { (state.wide, state.reveal) = (wide, Some(state.tabs.now().id)); }
    if let Some(id) = state.reveal {
        let found = state.tabs.all.iter().position(|t| t.id == id).and_then(|i| state.scroll.bounds_for_item(i));
        match found {
            Some(item) if item.size.width > px(0.0) => {
                let (view, now) = (state.scroll.bounds(), f32::from(state.scroll.offset().x));
                let to = now + f32::from(view.left() - item.left()).max(0.0) - f32::from(item.right() - view.right()).max(0.0);
                if to != now {
                    let mut move_to = feel::Moving::new(now);
                    if cx.reduce_motion() { move_to.jump(to) } else { move_to.to(to, feel::smooth(0.2)) }
                    state.slide = Some(move_to);
                }
                state.reveal = None;
            }
            // A new one is not laid out yet.
            _ => window.request_animation_frame(),
        }
    }
    if let Some(slide) = &state.slide {
        state.scroll.set_offset(point(px(slide.value()), px(0.0)));
        if slide.moving() { window.request_animation_frame() } else { state.slide = None }
    }
}