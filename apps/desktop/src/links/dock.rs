//! The apps, as a tray that comes out from behind the foot of the field: which ones there are before a conversation begins, the one
//! chosen for the next message, and the one being connected. The project does the same over it (`typing::pill`).
use super::logo;
use crate::{feel::{Moving, curve, ease_out, mix, tap, tint}, look::*, room::Room, scenery::beat, speech::{sweep, tip::Named as _}, typing::{controls, pill}};
use bruh_core::connectors::{Connector, key};
use gpui::{prelude::*, *};
use std::time::Instant;

/// What is seen of it under the field.
const TALL: f32 = 34.0;
/// How the field uncovers it: it takes a moment to leave, crosses quickly and settles for long.
const SLIDE: f32 = 0.6;
fn slide(t: f32) -> f32 { curve(0.7, 0.0, 0.15, 1.0)(t) }

/// The wave: each logo hops after the one before while a light crosses the words. One turn answers the pointer; while something is
/// awaited they follow one another.
const TURN: f32 = 0.65;
const HOP: f32 = 0.42;
const NEXT: f32 = 0.08;
const RISE: f32 = 3.5;
fn hop(t: f32, n: usize) -> f32 {
    let x = (t - NEXT * n as f32) / HOP;
    if (0.0..=1.0).contains(&x) { (1.0 - (x * std::f32::consts::TAU).cos()) / 2.0 } else { 0.0 }
}
/// Where the middle of the light is, along the words: it comes from before them and leaves past their end.
fn light(t: f32) -> f32 { mix(-0.35, 1.35, t / TURN) }

/// What it says.
#[derive(Clone, PartialEq)]
enum Says { Chosen(Connector), Linking(String, String), Yours(Vec<String>, usize), None }
/// The ones shown before any is connected.
const FIRST: [&str; 6] = ["Gmail", "Slack", "Google Drive", "Notion", "Google Calendar", "GitHub"];

/// The apps at the right: discs one over the other, that come apart under the pointer. The last one keeps its place.
const DISC: f32 = 20.0;
const OVER: f32 = -6.0;
const APART: f32 = 4.0;
fn stack(names: &[String], apart: f32, l: &Look) -> Div {
    div().flex_none().flex().items_center().children(names.iter().enumerate().map(|(n, name)| {
        // The logos are drawn for white; one that Bruh does not bring may be a symbol in the ink of the text.
        let ground = if logo::brought(&key(name)) { white() } else { l.paper };
        div().flex_none().size(px(DISC)).when(n > 0, |d| d.ml(px(mix(OVER, APART, apart)))).rounded_full().bg(ground).border_1().border_color(black().opacity(0.12))
            .flex().items_center().justify_center().child(logo::bare(name, 13.0, l))
    }))
}

struct Kept { says: Says, open: Moving, seen: Moving, hot: bool, lit: Moving, /// The words in full ink: under the pointer, once the light has crossed them, or it would not be seen.
    dark: Moving, wave: Option<Instant>, /// The pointer is over the discs, and how far apart they are.
    near: bool, apart: Moving }

/// How much of the tray is uncovered, and the tray, which goes behind the field.
pub struct Tray { pub tall: f32, pub view: AnyElement }

pub fn tray(room: &Room, begun: bool, speaking: bool, window: &mut Window, cx: &mut Context<Room>) -> Option<Tray> {
    let l = Look::of(cx);
    let chosen = room.parts.links.chosen.clone();
    let shown = !speaking && (!begun || chosen.is_some());
    let said = shown.then(|| room.desk.connections.said());
    let now = said.as_ref().map(|said| match (chosen, &said.link.current) {
        (Some(chosen), _) => Says::Chosen(chosen),
        (None, Some(id)) => Says::Linking(id.clone(), said.link.step.clone()),
        (None, None) if said.connectors.is_empty() => Says::None,
        (None, None) => Says::Yours(some(&said.connectors), said.connectors.len()),
    });
    // With apps already in sight, asking again in the background is not something one waits for.
    let waits = said.as_ref().is_some_and(|s| matches!(now, Some(Says::Linking(..))) || s.loading && s.connectors.is_empty());
    let still = cx.reduce_motion();
    let kept = window.use_keyed_state("connectors-tray", cx, |_, _| {
        let at = Moving::new(if shown { 1.0 } else { 0.0 });
        Kept { says: now.clone().unwrap_or(Says::None), open: at, seen: at, hot: false, lit: Moving::new(0.0), dark: Moving::new(0.0), wave: None, near: false, apart: Moving::new(0.0) }
    });
    let (moving, waving) = kept.update(cx, |k, _| {
        // What leaves keeps saying what it said.
        if let Some(now) = now { k.says = now; }
        let (goal, hot) = (if shown { 1.0 } else { 0.0 }, if k.hot && shown { 1.0 } else { 0.0 });
        let apart = if k.near && shown { 1.0 } else { 0.0 };
        if still { k.apart.jump(apart); k.open.jump(goal); k.seen.jump(goal); k.lit.jump(hot); k.dark.jump(hot); k.wave = None; } else {
            k.open.ease(goal, SLIDE, slide);
            k.seen.ease(goal, if shown { 0.3 } else { 0.16 }, ease_out);
            k.lit.ease(hot, 0.13, ease_out);
            k.apart.ease(apart, 0.28, ease_out);
            // A turn always ends; the next one starts where it ended, so that nothing jumps.
            if k.wave.is_some_and(|from| crate::typing::since(from) >= TURN) { k.wave = waits.then(Instant::now); }
            if waits && k.wave.is_none() { k.wave = Some(Instant::now()); }
            k.dark.ease(if k.wave.is_some() { 0.0 } else { hot }, 0.2, ease_out);
        }
        ([k.open, k.seen, k.lit, k.dark, k.apart].iter().any(Moving::moving), k.wave.is_some())
    });
    if moving || waving && !waits { window.request_animation_frame(); } else if waving { beat::again("connectors-wave".into(), 60.0, window, cx); }
    let k = kept.read(cx);
    let (open, seen, lit) = (k.open.value().clamp(0.0, 1.0), k.seen.value().clamp(0.0, 1.0), k.lit.value());
    let apart = k.apart.value().clamp(0.0, 1.0);
    let tall = TALL * open;
    if tall < 0.5 { return None; }
    let at = k.wave.map(|from| crate::typing::since(from).min(TURN));
    let says = k.says.clone();
    let logos = |names: &[String]| div().flex_none().flex().items_center().gap(px(5.0)).children(names.iter().enumerate().map(|(n, name)| {
        let up = at.map_or(0.0, |t| hop(t, n)) * RISE;
        div().relative().top(px(-up)).child(logo::loose(name, 16.0, &l))
    }));
    let soft = tint(l.soft, l.ink, k.dark.value());
    let line = |words: String| div().min_w_0().flex().text_color(soft).child(sweep(words, l.ink, at.map(light)));
    // Beside a long name in a narrow field the note would be a word cut in two.
    let noted = |name: &str| name.chars().count() < 20 || f32::from(room.parts.typing.composer_at.get().size.width) > 440.0;
    let plug = || div().flex_none().child(controls::sym("plug", 15.0, soft));
    let (tip, inside, off) = match &says {
        Says::Chosen(c) => (t!("Elegir otra app").to_owned(), vec![
            logos(std::slice::from_ref(&c.name)), div().flex_none().max_w(px(220.0)).truncate().font_weight(FontWeight::SEMIBOLD).text_color(l.ink).child(c.name.clone()),
            div().flex_1().min_w_0().truncate().text_color(l.soft).when(noted(&c.name), |d| d.child(t!("Para tu próximo mensaje")))], Some(c.name.clone())),
        Says::Linking(id, step) => (t!("Ver conectores").to_owned(), vec![logos(std::slice::from_ref(id)), line(step.clone())], None),
        Says::Yours(_, all) => (if *all == 1 { t!("1 app conectada").to_owned() } else { tf!("{all} apps conectadas", all = all) }, vec![plug(), line(t!("Conecta tus apps a Bruh").into())], None),
        Says::None => (t!("Gmail, Drive y más").to_owned(), vec![plug(), line(t!("Conecta tus apps a Bruh").into())], None),
    };
    let label = SharedString::from(match &says { Says::Chosen(c) => tf!("{name}, para tu próximo mensaje", name = c.name), Says::Linking(_, step) => step.clone(), Says::Yours(..) | Says::None => t!("Conecta tus apps a Bruh").into() });
    let shows = match &says { Says::Yours(names, _) => names.clone(), Says::None => FIRST.map(str::to_owned).to_vec(), _ => vec![] };
    let none = says == Says::None;
    let (over, near) = (kept.clone(), kept.clone());
    let connectors = |room: &mut Room, window: &mut Window, cx: &mut Context<Room>| room.configure(Some(crate::room::settings::Page::Connectors), window, cx);
    let row = div().id("connectors-tray").absolute().bottom_0().left_0().right_0().h(px(TALL)).pl(px(17.0)).pr(px(10.0)).flex().items_center().gap(px(8.0)).text_size(px(12.0)).line_height(px(16.0)).opacity(seen)
        .children(inside)
        .when(!shows.is_empty(), |d| d.child(div().flex_1()).child(div().id("connectors-stack").flex_none().h_full().flex().items_center().child(stack(&shows, apart, &l))
            .when(shown, |d| d.cursor_pointer().aria_label(SharedString::from(t!("Ver conectores")))
                .on_hover(move |on, _, cx| near.update(cx, |k, cx| { k.near = *on; cx.notify(); }))
                .on_click(cx.listener(move |room, _, window, cx| { cx.stop_propagation(); connectors(room, window, cx); })))))
        .when_some(off, |d, name| d.child(tap("connector-off", move |p, _, _| div().size(px(18.0 * p.scale)).flex().items_center().justify_center().rounded_full().bg(l.ink.opacity(0.12 * p.light)).child(controls::sym("x", 12.0 * p.scale, tint(l.soft, l.ink, p.light)))).size(px(18.0)).flex_none()
            .says(t!("Quitar conector"), "").aria_label(SharedString::from(tf!("Quitar {name}", name = name)))
            .on_click(cx.listener(|room, _, _, cx| { cx.stop_propagation(); room.parts.links.chosen = None; cx.notify(); }))))
        .when(shown, |d| d.cursor_pointer().says(tip, "").aria_label(label)
            .on_hover(move |on, _, cx| over.update(cx, |k, cx| {
                if *on && !k.hot && k.wave.is_none() && !cx.reduce_motion() { k.wave = Some(Instant::now()); }
                k.hot = *on;
                cx.notify();
            }))
            // With none yet there is nothing to choose from: it goes where they are connected.
            .on_click(cx.listener(move |room, _, window, cx| if none { connectors(room, window, cx) } else { room.parts.stage.choosing = true; cx.notify(); })));
    // The field is only a breath of ink: what it covers has to end where it begins, or it would be seen through it.
    let view = div().absolute().left(px(pill::INSET)).right(px(pill::INSET)).bottom_0().h(px(tall + pill::UNDER))
        .child(pill::dock_below(pill::RADIUS, pill::Card::field(room), pill::INSET, pill::UNDER, vec![crate::scenery::field(0.06, cx), l.ink.opacity(0.025 * lit)], l.ink.opacity(0.10)))
        .child(div().absolute().left_0().right_0().bottom_0().h(px(tall)).overflow_hidden().child(row));
    Some(Tray { tall, view: view.into_any_element() })
}
/// Six of the connected ones, those whose logo Bruh brings first.
fn some(all: &[Connector]) -> Vec<String> {
    let (known, other): (Vec<_>, Vec<_>) = all.iter().partition(|c| logo::brought(&key(&c.name)));
    known.into_iter().chain(other).take(FIRST.len()).map(|c| c.name.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::{Connector, FIRST, HOP, NEXT, TURN, hop, light, logo, slide, some};
    #[test]
    fn the_wave_ends_where_it_begins() {
        assert!(NEXT * 2.0 + HOP < TURN, "the last logo lands before the next turn");
        for n in 0..3 { assert!(hop(0.0, n) < 1e-6 && hop(TURN, n) < 1e-6 && (hop(NEXT * n as f32 + HOP / 2.0, n) - 1.0).abs() < 1e-5); }
        // The light is off the words at both ends.
        assert!(light(0.0) <= -0.3 && light(TURN) >= 1.3);
        assert!(slide(0.0) == 0.0 && slide(1.0) == 1.0 && slide(0.2) < 0.1 && slide(0.6) > 0.8);
    }
    #[test]
    fn the_ones_with_a_logo_go_first() {
        let all = ["Una cualquiera", "Gmail", "Otra", "Notion", "Slack"].map(|n| Connector::new(n, n));
        assert_eq!(some(&all), ["Gmail", "Notion", "Slack", "Una cualquiera", "Otra"]);
        assert_eq!(some(&[all.to_vec(), all.to_vec()].concat()).len(), FIRST.len());
        assert_eq!(some(&all[..1]), ["Una cualquiera"]);
        assert!(FIRST.iter().all(|n| logo::brought(&super::key(n))));
    }
}
