//! The gallery of templates: one press makes the agent and opens its chat; «Personalizar» opens the form with it instead.
mod catalog;
use super::{At, avatar, bits, edit, face, go};
use crate::{feel::{follow, smooth, spring}, look::*, room::Room, scenery::grain};
use bruh_figure::Mood;
use bruh_lang::tr;
use gpui::{prelude::*, *};
use gpui_component::{Sizable, input::Input};
use std::{collections::HashSet, f32::consts::PI, time::{Duration, Instant}};

/// How long the face answers before its chat opens.
const GESTURE: Duration = Duration::from_millis(220);

#[derive(Default)]
pub struct State {
    /// The card under the pointer.
    hot: Option<&'static str>,
    /// The ones whose wash has moved: their moving layer stays, so that each new picture of it takes the place of the old one.
    stirred: HashSet<&'static str>,
    /// The one just made, while its face answers.
    made: Option<(&'static str, Instant)>,
    /// Why the last one could not be made.
    problem: String,
}

/// The words of a name, to know what an agent is for when it was not made from a template of now.
fn parts(name: &str) -> Vec<String> { name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect() }
fn made_from(p: &bruh_core::crew::Profile, handle: &str) -> bool { catalog::ALL.iter().any(|t| t.handle == handle && t.made(p)) }
/// The agent of the user that looks after the pull requests. With none, it is made from its template.
pub(crate) fn looks_after_pulls(room: &Room) -> Option<String> {
    let found = room.desk.read(|s| {
        let all = || s.crew.members.iter().map(|m| &m.profile);
        all().find(|p| made_from(p, "pulls")).or_else(|| all().find(|p| parts(&p.name).iter().any(|w| ["pr", "prs", "pull", "pulls"].contains(&w.as_str())))).map(|p| p.name.clone())
    });
    if found.is_some() { return found; }
    let profile = room.desk.read(|s| catalog::ALL.iter().find(|t| t.handle == "pulls").map(|t| t.draft(&s.crew)))?;
    let name = profile.name.clone();
    room.desk.put_agent(profile).ok().map(|_| name)
}
/// The one that repairs the code of a branch, if there is one that may change it.
pub(crate) fn repairs(room: &Room) -> Option<String> {
    room.desk.read(|s| {
        let all = || s.crew.members.iter().map(|m| &m.profile).filter(|p| p.can_edit);
        all().find(|p| made_from(p, "revisor")).or_else(|| all().find(|p| {
            let words = parts(&p.name);
            words.iter().any(|w| ["code", "código", "codigo"].contains(&w.as_str())) && words.iter().any(|w| w.starts_with("review") || w.starts_with("revis"))
        })).map(|p| p.name.clone())
    })
}

pub fn tabs(room: &Room, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    div().flex_none().flex().items_center().justify_center().gap(px(20.0))
        .children([t!("Tus agentes"), t!("Plantillas")].into_iter().enumerate().map(|(i, title)| {
            let selected = room.parts.crew.templates == (i == 1);
            press(div().id(("agents-tab", i))).focusable().tab_stop(true).aria_selected(selected).pb(px(7.0)).border_b_2().border_color(l.ink.opacity(if selected { 1.0 } else { 0.0 }))
                .focus_visible(move |s| s.bg(l.ink.opacity(0.09)))
                .text_size(text::BODY).font_weight(FontWeight::SEMIBOLD).text_color(if selected { l.ink } else { l.soft })
                .child(title).on_click(cx.listener(move |room, _, _, cx| { let c = &mut room.parts.crew; (c.templates, c.gallery.hot) = (i == 1, None); c.gallery.problem.clear(); cx.notify(); }))
        }))
}

pub fn page(room: &mut Room, tabs: Div, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let Some(fields) = room.parts.crew.fields() else { return tabs.into_any_element() };
    let field = fields.template_search.clone();
    let query = field.read(cx).value().trim().to_lowercase();
    let group = room.parts.crew.category;
    let search = div().flex_1().min_w(px(150.0)).h(px(28.0)).px(px(9.0)).rounded_full().bg(l.ink.opacity(0.055)).flex().items_center()
        .child(glyph("search", 14.0, l.soft))
        .child(div().min_w_0().flex_1().child(Input::new(&field).xsmall().appearance(false).bordered(false).text_size(text::NOTE).aria_label(t!("Buscar plantillas"))));
    let filters = div().flex_none().flex().flex_wrap().items_center().gap(px(6.0))
        .children(catalog::GROUPS.iter().enumerate().map(|(i, title)| {
            press(div().id(("template-group", i))).focusable().tab_stop(true).aria_selected(group == i).px(px(10.0)).py(px(5.0)).rounded_full()
                .text_size(text::NOTE).text_color(if group == i { l.paper } else { l.ink })
                .bg(l.ink.opacity(if group == i { 1.0 } else { 0.05 })).focus_visible(move |s| s.opacity(0.7)).child(tr(title))
                .on_click(cx.listener(move |room, _, _, cx| { room.parts.crew.category = i; room.parts.crew.gallery.hot = None; cx.notify(); }))
        })).child(search);
    let problem = room.parts.crew.gallery.problem.clone();
    let mut list = div().id("template-list").flex().flex_col().gap(px(12.0)).pb(px(12.0));
    let mut found = false;
    let split = if group == 0 && query.is_empty() { catalog::FEATURED } else { 0 };
    for (featured, entries) in [(true, &catalog::ALL[..split]), (false, &catalog::ALL[split..])] {
        let cards: Vec<_> = entries.iter().filter(|t| t.matches(group, &query)).map(|t| card(room, t, featured, window, cx)).collect();
        if cards.is_empty() { continue; }
        found = true;
        if split > 0 {
            list = list.child(div().flex_none().pt(px(5.0)).text_size(text::BODY).font_weight(FontWeight::SEMIBOLD)
                .child(if featured { t!("Destacadas") } else { t!("Todas las plantillas") }));
        }
        list = list.child(div().flex_none().w_full().flex().flex_wrap().gap(px(10.0)).children(cards));
    }
    if !found { list = list.child(div().py(px(28.0)).text_center().text_color(l.soft).child(t!("No hay plantillas que coincidan."))); }
    div().flex_1().min_h_0().flex().flex_col().gap(px(12.0)).child(tabs).child(filters)
        .when(!problem.is_empty(), |d| d.child(div().flex_none().text_size(text::NOTE).text_color(l.bad).child(problem)))
        .child(bits::faded("templates-scroll", list, window, cx)).child(gate(cx)).into_any_element()
}

/// Out of the window the pointer moves no more for it, and a card would never hear that it was left.
fn gate(cx: &mut Context<Room>) -> impl IntoElement {
    let me = cx.weak_entity();
    canvas(|_, _, _| {}, move |_, _, window, _| window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
        if phase != DispatchPhase::Capture { return; }
        let _ = me.update(cx, |room, cx| if room.parts.crew.gallery.hot.take().is_some() { cx.notify(); });
    })).absolute().size_0()
}

/// Makes the agent and, once its face has answered, opens its chat.
fn take(room: &mut Room, t: &'static catalog::Template, window: &mut Window, cx: &mut Context<Room>) {
    // A second press while the face still answers would make a second one.
    if room.parts.crew.gallery.made.is_some() { return; }
    let profile = room.desk.read(|s| t.draft(&s.crew));
    let id = profile.id.clone();
    let done = room.desk.put_agent(profile);
    let gallery = &mut room.parts.crew.gallery;
    (gallery.hot, gallery.problem) = (None, done.clone().err().unwrap_or_default());
    if done.is_err() { return cx.notify(); }
    if cx.reduce_motion() { return go(room, At::Chat(id), window, cx); }
    gallery.made = Some((t.handle, Instant::now()));
    cx.notify();
    cx.spawn_in(window, async move |room, cx| {
        cx.background_executor().timer(GESTURE).await;
        let _ = room.update_in(cx, |room, window, cx| {
            room.parts.crew.gallery.made = None;
            // Who went somewhere else meanwhile is not pulled back.
            if room.parts.crew.at == At::List && room.parts.crew.templates { go(room, At::Chat(id), window, cx) } else { cx.notify() }
        });
    }).detach();
}

fn customize(room: &mut Room, t: &'static catalog::Template, window: &mut Window, cx: &mut Context<Room>) {
    room.parts.crew.gallery.hot = None;
    let draft = room.desk.read(|s| t.draft(&s.crew));
    edit(room, draft, window, cx);
}

/// The card of that template as under the pointer, for the photographs.
#[cfg(feature = "puppet")]
pub fn show_for_puppet(room: &mut Room, what: &str) {
    let gallery = &mut room.parts.crew;
    (gallery.templates, gallery.gallery.hot) = (true, catalog::ALL.iter().find(|t| t.handle == what).map(|t| t.handle));
    gallery.category = what.parse().ok().filter(|n| *n < catalog::GROUPS.len()).unwrap_or(0);
}

fn card(room: &mut Room, t: &'static catalog::Template, featured: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let still = cx.reduce_motion();
    let shape = avatar::SHAPES.iter().position(|s| *s == t.shape).unwrap() + 1;
    let tone = avatar::with_portrait(avatar::dressed(0, shape, t.skin + 1), t.portrait);
    let dark = avatar::dark(cx);
    let gallery = &room.parts.crew.gallery;
    let hot = gallery.hot == Some(t.handle) && (window.is_window_active() || cfg!(feature = "puppet"));
    let made = gallery.made.filter(|m| m.0 == t.handle).map(|m| m.1);
    // The face looks up at the pointer, and hops when it is taken.
    let rest = avatar::pose(tone, Mood::Warm).mood;
    let mood = if made.is_some() { Mood::Delighted } else if !hot { Mood::Warm } else if rest == Mood::Listening { Mood::Curious } else { Mood::Listening };
    let lift = follow(SharedString::from(format!("template-lift-{}", t.handle)), if hot && !still { 1.0 } else { 0.0 }, spring(0.32, 0.35), window, cx);
    let hop = made.map_or(0.0, |from| {
        let k = (from.elapsed().as_secs_f32() / GESTURE.as_secs_f32()).min(1.0);
        if k < 1.0 { window.request_animation_frame(); }
        (k * PI).sin()
    });
    // The wash breathes only under the pointer: a still layer gives way to a moving one, so that nothing jumps and nothing moves at rest.
    let breath = follow(SharedString::from(format!("template-breath-{}", t.handle)), if hot && !still { 1.0 } else { 0.0 }, smooth(0.45), window, cx).clamp(0.0, 1.0);
    if breath > 0.0 { room.parts.crew.gallery.stirred.insert(t.handle); }
    let stops = avatar::wash_stops(tone, dark);
    // Never quite gone: what is not painted forgets its picture without giving it back.
    let layer = |id: String, seen: f32, moving: bool| div().absolute().inset_0().opacity(seen.max(0.001)).child(grain::paint_corner(id.into(), stops, dark, corner::PANEL, moving));
    let wash = layer(format!("template-{}", t.handle), 1.0 - breath, false);
    let live = room.parts.crew.gallery.stirred.contains(t.handle).then(|| layer(format!("template-live-{}", t.handle), breath, breath > 0.001));
    let portrait = div().relative().top(px(-3.0 * lift - 7.0 * hop)).child(face(room, tone, mood, if featured { 78.0 } else { 36.0 }, None, window, cx));
    let picture = if featured {
        div().rounded_t(corner::PANEL).h(px(116.0)).flex().items_center().justify_center()
    } else { div().pt(px(12.0)).pl(px(13.0)).flex() };
    let button = |id: String| press(div().id(SharedString::from(id))).focusable().tab_stop(true).flex_none().px(px(9.0)).py(px(4.0)).rounded(corner::SMALL)
        .border_1().text_size(text::NOTE).font_weight(FontWeight::MEDIUM).focus_visible(move |s| s.bg(l.ink.opacity(0.14)).border_color(l.ink.opacity(0.6)));
    // A second click of the same press changes nothing: the page it came from is already another.
    let custom = button(format!("template-custom-{}", t.handle)).border_color(l.ink.opacity(0.0)).text_color(l.soft).hover(move |s| s.bg(l.ink.opacity(0.07)).text_color(l.ink))
        .aria_label(SharedString::from(tf!("Personalizar {name}", name = tr(t.title)))).child(t!("Personalizar"))
        .on_click(cx.listener(move |room, e: &ClickEvent, window, cx| { cx.stop_propagation(); if e.click_count() < 2 { customize(room, t, window, cx) } }));
    let take_it = button(format!("template-use-{}", t.handle)).border_color(l.ink.opacity(0.16)).hover(move |s| s.bg(l.ink.opacity(0.07)))
        .aria_label(SharedString::from(tf!("Crear el agente {name}", name = tr(t.title)))).child(t!("Crear agente"))
        .on_click(cx.listener(move |room, e: &ClickEvent, window, cx| { cx.stop_propagation(); if e.click_count() < 2 { take(room, t, window, cx) } }));
    press(div().id(t.handle)).flex_grow(1.0).flex_basis(relative(0.32)).min_w(px(216.0)).rounded(corner::PANEL).overflow_hidden()
        .border_1().border_color(l.ink.opacity(if hot { 0.2 } else { 0.09 })).bg(l.ink.opacity(if hot { 0.05 } else { 0.025 }))
        .on_hover(cx.listener(move |room, on: &bool, _, cx| {
            let hot = &mut room.parts.crew.gallery.hot;
            if *on { *hot = Some(t.handle) } else if *hot == Some(t.handle) { *hot = None }
            cx.notify();
        }))
        .relative().flex().flex_col().child(wash).children(live).child(picture.child(portrait))
        .child(div().flex_grow(1.0).p(px(13.0)).flex().flex_col().gap(px(6.0))
            .child(div().text_size(px(14.0)).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(tr(t.title)))
            .child(div().flex_grow(1.0).text_size(text::NOTE).line_height(px(17.0)).text_color(l.soft).child(tr(t.role)))
            .child(div().pt(px(7.0)).flex().flex_wrap().items_center().justify_between().gap(px(5.0)).ml(px(-9.0)).child(custom).child(take_it)))
        .on_click(cx.listener(move |room, e: &ClickEvent, window, cx| if e.click_count() < 2 { take(room, t, window, cx) })).into_any_element()
}
