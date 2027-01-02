//! The panel of a computer: its screen, or what is missing for it, and under it who has the control.
use super::{hold, choose, shared, work};
use crate::{look::*, room::Room, sides, simulator::{push, waiting}, speech::tip::Named as _, feel::tap, typing::menu};
use bruh_computer::{keeper::{Making, Phase, SHARED}, machine};
use gpui::{prelude::*, *};

/// Whose it is.
fn owner(room: &Room, name: &str) -> SharedString {
    if name == SHARED { return "Bruh".into(); }
    room.desk.read(|s| s.crew.member(name).map(|m| m.profile.name.clone()).or_else(|| s.chat(name).map(|c| c.title.clone()))).unwrap_or_else(|| t!("Agente").into()).into()
}
pub fn page(room: &mut Room, _: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let (all, name) = (shared(room), room.parts.computer.name().to_owned());
    let (mut seen, who) = (all.keeper.one(&name).seen(), owner(room, &name));
    // Its task ended, though nobody has tidied up yet.
    if seen.chat.as_deref().is_some_and(|chat| room.body.may(chat).is_none()) { (seen.chat, seen.needed) = (None, None); }
    // One of a group says who has it, and not only whose it is.
    let user: SharedString = seen.chat.as_deref().and_then(|chat| chat.strip_prefix(bruh_core::crew::ASKS)).map_or_else(|| who.clone(), |place| owner(room, bruh_core::crew::owner(place)));
    let rest = |title: SharedString, note: SharedString, actions: Vec<AnyElement>| div().size_full().flex().flex_col().items_center().justify_center().gap(px(8.0)).px(px(24.0)).text_center()
        .child(crate::symbols::icon("monitor").weight(crate::symbols::Weight::Light).size(px(52.0)).text_color(l.soft)).child(div().text_size(px(15.0)).font_weight(FontWeight::BOLD).child(title))
        .child(div().max_w(px(320.0)).text_size(px(12.5)).line_height(px(17.0)).text_color(l.soft).child(note))
        .child(div().flex().flex_wrap().justify_center().gap(px(8.0)).mt(px(6.0)).children(actions)).into_any_element();
    let titled: SharedString = tf!("La computadora de {who}", who = who).into();
    if !machine::installed() {
        return rest(t!("Hace falta «container», de Apple").into(), t!("Se instala con Homebrew: brew install container").into(), vec![
            push("pc-get", t!("Ver container"), false, cx).on_click(|_, _, cx| cx.open_url("https://github.com/apple/container")).into_any_element(),
            push("pc-again", t!("Volver a probar"), false, cx).on_click(cx.listener(|_, _, _, cx| cx.notify())).into_any_element()]);
    }
    if !all.keeper.prepared() {
        let ready = |cx: &mut Context<Room>, words| push("pc-prepare", words, true, cx).on_click(cx.listener(|room, _, _, _| work(room, |k, _| k.prepare()))).into_any_element();
        return match all.keeper.making() {
            Making::Now(_) => rest(titled, t!("Se está descargando. Tarda unos minutos y solo se hace una vez.").into(), vec![waiting(t!("Preparando…"), cx).into_any_element()]),
            Making::Bad(why) => rest(t!("No se pudo preparar").into(), why.chars().take(200).collect::<String>().into(), vec![ready(cx, t!("Volver a probar"))]),
            Making::No => rest(titled, t!("Un Linux aparte con navegador, para que haga cosas en la web. No ve tu Mac ni tus archivos. Ocupa unos 3 GB.").into(), vec![ready(cx, t!("Preparar"))]),
        };
    }
    let stage = match seen.phase {
        Phase::On => match &room.parts.computer.glass { Some((_, glass)) => div().size_full().px(px(12.0)).py(px(6.0)).child(glass.clone()).into_any_element(), None => div().into_any_element() },
        Phase::Starting => rest(titled, "".into(), vec![waiting(t!("Encendiendo…"), cx).into_any_element()]),
        Phase::Stopping => rest(titled, "".into(), vec![waiting(t!("Apagando…"), cx).into_any_element()]),
        Phase::Off => rest(titled, seen.wrong.clone().map(|w| w.chars().take(200).collect::<String>().into()).unwrap_or_else(|| t!("Está apagada. Conserva sus sesiones y archivos.").into()),
            vec![push("pc-on", t!("Encender"), true, cx).on_click(cx.listener(|room, _, _, _| work(room, |k, n| { let _ = k.wake(n); }))).into_any_element()]),
    };
    let bar = (seen.phase == Phase::On).then(|| {
        let said: SharedString = match (&seen.needed, seen.held, &seen.chat) {
            (Some(why), _, _) => why.clone().into(),
            (_, true, Some(_)) => tf!("La tienes tú. {who} espera.", who = user).into(),
            (_, true, None) => t!("La tienes tú.").into(),
            (_, _, Some(_)) => tf!("{who} la está usando.", who = user).into(),
            _ => t!("Nadie la está usando.").into(),
        };
        let held = seen.held;
        div().min_h(px(44.0)).flex_none().flex().items_center().gap(px(10.0)).px(px(14.0)).py(px(8.0)).border_t_1().border_color(l.line.opacity(0.6))
            .child(div().flex_1().min_w_0().text_size(px(12.5)).line_height(px(17.0)).line_clamp(3).text_color(if seen.needed.is_some() { l.ink } else { l.soft }).child(said))
            .child(push("pc-hold", if held { t!("Devolver el control") } else { t!("Tomar el control") }, held || seen.needed.is_some(), cx).on_click(cx.listener(move |room, _, window, cx| hold(room, !held, window, cx))))
    });
    div().size_full().flex().flex_col().child(div().flex_1().min_h_0().child(stage)).children(bar).into_any_element()
}
/// Whose computer it is and, behind the dots, what is needed less often.
pub fn header(room: &mut Room, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let (all, now) = (shared(room), room.parts.computer.name().to_owned());
    let who = owner(room, &now);
    let mut names: Vec<String> = all.keeper.all().into_iter().map(|(n, _)| n).collect();
    names.sort_by_key(|n| n != SHARED);
    let several = names.len() > 1;
    let me = cx.weak_entity();
    let title = tap("pc-whose", move |p, _, _| div().h(px(26.0)).min_w_0().flex().items_center().gap(px(5.0)).px(px(8.0)).rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(if several { 0.09 * p.light } else { 0.0 }))
        .child(div().min_w_0().truncate().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(who.clone())).when(several, |d| d.child(glyph("chevron-down", 12.0, l.soft).bold(true)))).min_w_0().h(px(26.0)).ml(px(-4.0))
        .when(several, |d| d.says(t!("Elegir otra computadora"), "")).on_click(cx.listener(move |room, e: &ClickEvent, window, cx| {
            if !several { return; }
            let rows = names.iter().map(|n| { let (me, n) = (me.clone(), n.clone()); let on = room.parts.computer.name() == n;
                menu::Entry::row(owner(room, &n), move |_, cx| { let _ = me.update(cx, |room, cx| { choose(room, &n); cx.notify(); }); }).on(on) }).collect();
            menu::open(rows, Bounds::new(point(e.position().x - px(30.0), e.position().y - px(13.0)), size(px(60.0), px(26.0))), true, window, cx);
        }));
    let me = cx.weak_entity();
    let more = sides::action("pc-more", "ellipsis", t!("Apagar y borrar"), false, cx).size(px(26.0)).on_click(cx.listener(move |room, e: &ClickEvent, window, cx| {
        let row = |words: &'static str, act: fn(&bruh_computer::keeper::Keeper, &str)| { let me = me.clone(); menu::Entry::row(words, move |_, cx| { let _ = me.update(cx, |room, _| work(room, act)); }) };
        let (on, ready) = { let k = &shared(room).keeper; (k.one(room.parts.computer.name()).seen().phase == Phase::On, k.prepared()) };
        menu::open(vec![row(t!("Apagar"), |k, n| k.sleep(n)).sf("power", "power").enabled(on), menu::Entry::line(),
            menu::Entry::more(t!("Borrar sesiones y archivos"), vec![menu::Entry::header(t!("No se puede deshacer")), row(t!("Borrar todo"), |k, n| { if let Err(why) = k.erase(n) { eprintln!("computadora: {why}"); } })]).sf("trash", "trash").enabled(ready)],
            Bounds::new(point(e.position().x - px(13.0), e.position().y - px(13.0)), size(px(26.0), px(26.0))), true, window, cx);
    }));
    div().flex_1().min_w_0().flex().items_center().gap(px(7.0)).child(div().flex_1().min_w_0().flex().child(title)).child(more).into_any_element()
}
