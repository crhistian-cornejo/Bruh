//! The automations by themselves, in the middle of the window: their button in the bar, the list with its form and the conversations
//! they opened. Where they send what they find and the cloud stay in the settings, one press away.
use super::super::{kit, *};
use crate::{scenery::loops::spinner, sides::{self, geometry::{CORNER, ROUND}, list::{ago, place}}, speech::tip::{Edge, tip}, stage::{self, Page as Place}};
use bruh_core::model::now;

const PAD: f32 = 14.0;
const COLUMN: f32 = 660.0;
/// How many of the conversations they opened are listed.
const FEW: usize = 20;

/// The button at the foot of the bar. Its name says how many are on, and something turns on its shoulder while one works.
pub fn rail_button(room: &mut Room, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let on = room.parts.stage.page == Place::Automations;
    let (ids, live): (Vec<String>, usize) = room.desk.read(|s| (s.routines.iter().map(|r| r.id.clone()).collect(), s.routines.iter().filter(|r| r.on).count()));
    let working = ids.iter().any(|id| room.desk.running(id));
    let name = if live > 0 { format!("{} · {}", t!("Automatizaciones"), tf!("{n} activas", n = live)) } else { t!("Automatizaciones").to_owned() };
    let button = crate::sides::action("rail-automations", "calendar-clock", name, on, cx)
        .on_click(cx.listener(move |room, _, window, cx| stage::open(room, if on { Place::Chat } else { Place::Automations }, window, cx)));
    div().relative().flex_none().child(button)
        .when(working, |d| d.child(div().absolute().top(px(2.0)).right(px(1.0)).p(px(1.5)).rounded_full().bg(l.paper).child(spinner("rail-automations-working", l.ink).sized(9.0, 1.5))))
        .into_any_element()
}

/// Opens it from wherever the user is, also from the settings, which cover the window.
pub fn visit(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.side == Some(Side::Settings) { room.leave_settings(window, cx); }
    stage::open(room, Place::Automations, window, cx);
}

/// Escape and the way back: the form gives way to the list, and the list to the chat. `true` if it was here.
pub fn back(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if room.parts.stage.page != Place::Automations || room.side == Some(Side::Settings) { return false; }
    let auto = &mut room.parts.sides.nav.auto;
    if auto.removing.take().is_some() { cx.notify(); return true; }
    if auto.form.is_some() { room.close_form(cx); return true; }
    stage::open(room, Place::Chat, window, cx);
    true
}

pub fn page(room: &mut Room, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    // What the search of the settings lit there is not lit here.
    cx.default_global::<kit::Lit>().0 = None;
    let editing = room.parts.sides.nav.auto.form.is_some();
    let mut body = room.scheduled(window, cx);
    if !editing { body.extend(opened(room, cx)); }
    let foot = room.routine_foot(cx);
    let scroll = match &room.parts.sides.nav.auto.form {
        Some(form) => form.scroll.clone(),
        None => window.use_keyed_state("automations-list", cx, |_, _| ScrollHandle::new()).read(cx).clone(),
    };
    div().id("automatizaciones").size_full().flex().flex_col().pt(px(if roomy { ROUND } else { PAD })).text_color(l.ink)
        .child(head(room, roomy, editing, cx))
        .child(div().id(if editing { "automations-form" } else { "automations-list" }).flex_1().min_h_0().w_full().overflow_y_scroll().track_scroll(&scroll).pt(px(14.0)).pb(px(26.0)).px(px(PAD)).flex().flex_col().items_center()
            .child(div().w_full().max_w(px(COLUMN)).flex_none().flex().flex_col().gap(px(22.0)).children(body)))
        .children(foot).into_any_element()
}

fn head(room: &mut Room, roomy: bool, editing: bool, cx: &mut Context<Room>) -> AnyElement {
    let (left, right) = crate::crew::margins(room, roomy);
    let says = if editing { t!("Volver a las automatizaciones") } else { t!("Volver al chat") };
    let way = tip("tip automations-back", says).edge(Edge::Leading).below()
        .child(sides::back("automations-back", says, cx).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_click(cx.listener(|room, _, window, cx| { back(room, window, cx); })));
    let more = (!editing).then(|| sides::action("automations-more", "settings", t!("Avisos, tapa y nube"), false, cx).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|room, _, window, cx| room.configure(Some(Page::Automations), window, cx))));
    let line = div().id("automations-head").h(px(30.0)).flex_none().w_full().relative().flex().items_center().pl(px(PAD + left)).pr(px(PAD + right.min(CORNER)));
    let line = if roomy { line.window_control_area(WindowControlArea::Drag).on_mouse_down(MouseButton::Left, |e, window, _| if e.click_count == 2 { window.titlebar_double_click() } else { window.start_window_move() }) } else { line };
    let title = match &room.parts.sides.nav.auto.form { Some(f) if f.existing => t!("Editar automatización"), Some(_) => t!("Nueva automatización"), None => t!("Automatizaciones") };
    line.child(div().absolute().inset_0().flex().items_center().justify_center().text_size(text::BODY).font_weight(FontWeight::SEMIBOLD).child(title))
        .child(way).child(div().flex_1()).children(more).into_any_element()
}

/// The conversations they opened, the newest first. What an agent does stays in the chat of the agent.
fn opened(room: &mut Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    let mut all: Vec<_> = room.entries("").into_iter().filter(|e| e.alone).collect();
    if all.is_empty() { return None; }
    all.sort_by(|a, b| b.updated.total_cmp(&a.updated));
    all.truncate(FEW);
    let (many, time) = (all.len(), now());
    let rows = all.into_iter().enumerate().map(|(n, e)| {
        let end = if e.status == bruh_core::desk::Status::Idle {
            div().text_size(text::SMALL).text_color(l.soft).child(ago(e.updated, time)).into_any_element()
        } else {
            let shape = if e.status == bruh_core::desk::Status::Working { room.desk.read(|s| crate::speech::matrix::Shape::from_chat(s, &e.id)) } else { crate::speech::matrix::Shape::Thinking };
            crate::room::state_mark_shape(&e.id, &e.status, shape, cx)
        };
        let art = div().size(px(28.0)).flex_none().flex().items_center().justify_center().child(glyph("message-circle", 18.0, l.soft)).into_any_element();
        let row = kit::row(e.title.clone(), place(e.project.as_deref()), Some(art), Some(end), false, cx);
        super::corners(div(), n == 0, n + 1 == many).id(SharedString::from(format!("opened-{}", e.id))).w_full().cursor_pointer().hover(|s| s.bg(l.ink.opacity(0.04))).active(|s| s.bg(l.ink.opacity(0.07))).child(row)
            .on_click(cx.listener(move |room, _, window, cx| { room.show(Some(e.id.clone()), window, cx); stage::open(room, Place::Chat, window, cx); })).into_any_element()
    }).collect();
    Some(kit::group(t!("Conversaciones que abrieron"), None, rows, "", cx).into_any_element())
}
