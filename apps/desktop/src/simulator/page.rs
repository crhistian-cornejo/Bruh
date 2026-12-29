//! The panel of the phones (`Sources/Simulator/SimulatorPage.swift`): which one it is at the top, its screen or the two of them, and the
//! bar of what is done to it.
use super::{Failure, Family, State, Work, droid::{self, Phase as DroidPhase}, early, join, other, pair, point as pointer, run, turn_to};
#[cfg(target_os = "macos")]
use super::{ios::{self, Phase}, work};
use crate::{feel::tap, look::*, room::Room, scenery::{accent, loops::spinner}, sides, speech::tip::Named as _, typing::menu};
use bruh_core::simulator::{Device, State as Power};
#[cfg(target_os = "macos")]
use bruh_system::simulator::{Button, Trouble};
use gpui::{prelude::*, *};
use std::path::PathBuf;

const MAC: bool = cfg!(target_os = "macos");
/// The buttons of the system: the one expected in the colour of the background, or of the Mac.
pub fn push(id: impl Into<ElementId>, words: &'static str, strong: bool, cx: &App) -> Stateful<Div> {
    let (l, fill) = (Look::of(cx), accent(cx));
    div().id(id).h(px(24.0)).px(px(12.0)).flex().flex_none().items_center().justify_center().rounded(px(6.0)).cursor_pointer().text_size(px(13.0)).child(words)
        .map(|d| if strong { d.bg(fill).text_color(white()).font_weight(FontWeight::MEDIUM).hover(|s| s.opacity(0.9)) } else { d.bg(l.ink.opacity(0.08)).hover(move |s| s.bg(l.ink.opacity(0.13))) })
}
pub fn waiting(words: &str, id: impl Into<ElementId>, cx: &App) -> Div {
    let l = Look::of(cx);
    div().h(px(24.0)).flex().items_center().gap(px(8.0)).text_size(px(12.0)).text_color(l.soft).child(spinner(id, l.ink).sized(14.0, 2.0)).child(words.to_owned())
}

pub fn page(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let (both, chosen) = (room.parts.simulator.both(), room.parts.simulator.family());
    let seen: &[Family] = if both { &[Family::Ios, Family::Droid] } else if chosen == Family::Ios { &[Family::Ios] } else { &[Family::Droid] };
    // With no room for two of them, the one chosen is seen whole.
    let drawn: Vec<Family> = seen.iter().copied().filter(|w| room.parts.simulator.drawn(*w)).collect();
    #[cfg(target_os = "macos")]
    if seen.contains(&Family::Ios) && room.parts.simulator.ios.phase == Phase::Asleep { cx.defer_in(window, |room, _, cx| work::open(room, cx)); }
    if seen.contains(&Family::Droid) && room.parts.simulator.droid.phase == DroidPhase::Asleep { cx.defer_in(window, |room, _, cx| { droid::open(room, cx); cx.notify(); }); }
    let names = both.then(|| {
        let cell = |room: &Room, which: Family, cx: &mut Context<Room>| div().min_w_0().flex().justify_center().map(|d| if drawn.len() > 1 { d.flex_1() } else { d }).child(name(room, which, which == chosen, cx));
        div().flex_none().flex().justify_center().gap(px(6.0)).px(px(8.0)).pt(px(2.0)).pb(px(4.0)).children(seen.iter().map(|w| cell(room, *w, cx)).collect::<Vec<_>>())
    });
    let stages: Vec<AnyElement> = drawn.iter().map(|which| column(room, *which, both, window, cx)).collect();
    let told: Vec<AnyElement> = seen.iter().flat_map(|which| said(&room.parts.simulator, *which, cx)).collect();
    let me = cx.weak_entity();
    div().size_full().relative().flex().flex_col()
        .child(canvas(move |b, _, cx| { let _ = me.update(cx, |room, cx| { let (s, now) = (&mut room.parts.simulator, f32::from(b.size.width)); if s.wide != now { let before = s.fits(); s.wide = now; if s.fits() != before { let me = cx.entity(); cx.defer(move |cx| me.update(cx, |_, cx| cx.notify())); } } }); }, |_, _, _, _| {}).absolute().size_full())
        .children(names)
        .child(div().flex_1().min_h_0().flex().when(both, |d| d.px(px(4.0)).pb(px(4.0))).children(stages))
        .children(told).child(bar(&room.parts.simulator, cx)).into_any_element()
}
/// What a phone is called, over it when there are two: the one that the bar serves is filled.
fn name(room: &Room, which: Family, chosen: bool, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let (tint, on_tint) = { let t = gpui_component::Theme::global(cx); (t.primary, t.primary_foreground) };
    let words = named(&room.parts.simulator, which).map(|d| SharedString::from(d.name.clone())).unwrap_or_else(|| if which == Family::Ios { "iPhone" } else { "Android" }.into());
    tap(("sim-name", which as usize), move |p, _, _| div().h(px(22.0)).max_w_full().flex().items_center().px(px(9.0)).rounded_full()
        .map(|d| if chosen { d.bg(tint).text_color(on_tint) } else { d.bg(l.ink.opacity(0.09 * p.light)).text_color(l.soft) })
        .child(div().min_w_0().truncate().text_size(px(11.5 * p.scale)).font_weight(FontWeight::SEMIBOLD).child(words.clone()))).max_w_full().h(px(22.0))
        .on_click(cx.listener(move |room, _, _, cx| { turn_to(room, which); cx.notify(); })).into_any_element()
}
/// One phone, and where an app is let go to install it.
fn column(room: &mut Room, which: Family, both: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let tint = gpui_component::Theme::global(cx).primary;
    let s = &room.parts.simulator;
    let (id, ready) = match which { Family::Ios => ("sim-ios", ios_ready(s)), Family::Droid => ("sim-droid", s.droid.on()) };
    let stage = stage(room, which, both, window, cx);
    let end = if which == Family::Ios { "app" } else { "apk" };
    let drop = div().id(id).group(id).relative().flex_1().min_w_0().h_full().child(stage)
        .when(ready, |d| d.child(div().absolute().inset(px(8.0)).rounded(px(16.0)).border_2().border_color(tint).invisible().group_drag_over::<ExternalPaths>(id, |s| s.visible())))
        .on_drop(cx.listener(move |room, paths: &ExternalPaths, _, cx| if let Some(app) = paths.paths().iter().find(|p| p.extension().is_some_and(|e| e == end)) { put(room, which, app.clone(), cx); }));
    // Touching a phone is choosing it.
    drop.when(both, |d| d.capture_any_mouse_down(cx.listener(move |room, _, _, cx| if room.parts.simulator.family() != which { turn_to(room, which); cx.notify(); }))).into_any_element()
}
fn named(s: &State, which: Family) -> Option<&Device> {
    match which { #[cfg(target_os = "macos")] Family::Ios => s.ios.device(), #[cfg(not(target_os = "macos"))] Family::Ios => None, Family::Droid => s.droid.device() }
}
fn ios_ready(_s: &State) -> bool { #[cfg(target_os = "macos")] return _s.ios.phase == Phase::Ready; #[cfg(not(target_os = "macos"))] false }
fn put(room: &mut Room, which: Family, app: PathBuf, cx: &mut Context<Room>) {
    match which {
        #[cfg(target_os = "macos")]
        Family::Ios => if room.parts.simulator.ios.work.is_none() { work::install(room, app, cx) },
        #[cfg(not(target_os = "macos"))]
        Family::Ios => {}
        Family::Droid => droid::install(room, app, cx),
    }
}
fn stage(room: &mut Room, which: Family, both: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let (side, end) = if both { (px(5.0), px(4.0)) } else { (px(14.0), px(10.0)) };
    if room.parts.simulator.point.as_ref().is_some_and(|p| p.family == which) {
        if let Some(still) = pointer::view(room, cx) { return div().size_full().px(side).py(end).child(still).into_any_element(); }
    }
    #[cfg(target_os = "macos")]
    if which == Family::Ios {
        let ready = room.parts.simulator.ios.phase == Phase::Ready && room.parts.simulator.ios.on();
        if ready {
            let me = cx.weak_entity();
            let phone = ios::view(room, window, cx);
            // Measure the stage so Xcode's view fits inside it; composited beneath GPUI via `NativeView`.
            let measure = canvas(move |b, _, cx| {
                let _ = me.update(cx, |room, cx| {
                    if room.parts.simulator.ios.room != b.size {
                        room.parts.simulator.ios.room = b.size;
                        let me = cx.entity();
                        cx.defer(move |cx| me.update(cx, |_, cx| cx.notify()));
                    }
                });
            }, |_, _, _, _| {}).absolute().inset_0();
            return div().size_full().px(side).py(end)
                .child(div().relative().size_full().flex().items_center().justify_center().child(measure).children(phone))
                .into_any_element();
        }
        return idle(&room.parts.simulator.ios, cx);
    }
    let _ = (which, window);
    match &room.parts.simulator.droid.glass {
        Some(glass) => div().size_full().px(side).py(end).child(glass.clone()).into_any_element(),
        _ => idle_droid(&room.parts.simulator.droid, cx),
    }
}
/// What went wrong in a phone, and what it is busy with.
fn said(s: &State, which: Family, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let (l, tint) = (Look::of(cx), accent(cx));
    let (wrong, busy): (Option<&Failure>, Option<&Work>) = match which {
        #[cfg(target_os = "macos")]
        Family::Ios => (s.ios.failure.as_ref(), s.ios.work.as_ref()),
        #[cfg(not(target_os = "macos"))]
        Family::Ios => (None, None),
        Family::Droid => (s.droid.failure.as_ref(), s.droid.work.as_ref()),
    };
    let key = which as usize;
    wrong.map(|f| failure(which, f, cx).into_any_element()).into_iter().chain(busy.map(|w| {
        let building = matches!(w, Work::Building(_));
        div().flex().flex_none().items_center().justify_center().gap(px(8.0)).px(px(12.0)).pb(px(6.0)).text_size(px(12.0)).text_color(l.soft)
            .child(spinner(("sim-work", key), l.ink).sized(14.0, 2.0)).child(div().min_w_0().truncate().child(w.words()))
            .when(building, |d| d.child(div().id(("sim-stop", key)).flex_none().cursor_pointer().text_color(tint).child(t!("Detener")).on_click(cx.listener(move |room, _, _, cx| {
                match which { #[cfg(target_os = "macos")] Family::Ios => work::stop(room), #[cfg(not(target_os = "macos"))] Family::Ios => {} Family::Droid => droid::stop(room) }
                cx.notify();
            })))).into_any_element()
    })).collect()
}

/// What there is while there is no screen.
#[cfg(target_os = "macos")]
fn idle(s: &ios::State, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let middle = || div().size_full().flex().flex_col().items_center().justify_center();
    // While Xcode's service starts, the device of the last time is already there; only its state is missing.
    match &s.phase {
        Phase::Asleep | Phase::Looking if s.device().is_none() => middle().child(spinner("sim-looking", l.ink).sized(16.0, 2.0)).into_any_element(),
        Phase::Trouble(t) => trouble(t, cx),
        Phase::Asleep | Phase::Looking | Phase::Ready => {
            if s.making { return middle().child(waiting(t!("Creando un iPhone…"), "sim-making", cx)).into_any_element(); }
            let Some(device) = s.device() else {
                return none("iphone", t!("Todavía no hay ningún iPhone"), t!("Bruh lo crea con el iOS que tienes en Xcode.").into(), vec![push("sim-make", t!("Crear iPhone"), true, cx).on_click(cx.listener(|room, _, _, cx| work::make(room, cx))).into_any_element()], l);
            };
            let state = if s.phase == Phase::Ready { Some(device.state) } else { None };
            resting(device, if device.tablet() { "ipad" } else { "smartphone" }, state, Family::Ios, cx)
        }
    }
}
#[cfg(target_os = "macos")]
fn trouble(t: &Trouble, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let (title, note): (&str, String) = match t {
        Trouble::NoXcode => (t!("Hace falta Xcode"), t!("El simulador viene con Xcode.").into()),
        Trouble::Setup => (t!("Xcode no ha terminado de instalarse"), t!("Ábrelo una vez y acepta instalar lo que falta.").into()),
        Trouble::Changed => (t!("Bruh no conoce esta versión de Xcode"), t!("Su simulador ha cambiado. Actualiza Bruh para volver a usarlo aquí.").into()),
        Trouble::Service(said) => (t!("El simulador no responde"), if said.is_empty() { t!("Vuelve a probar en unos segundos.").into() } else { said.clone() }),
    };
    let again = |cx: &mut Context<Room>| push("sim-again", t!("Volver a probar"), false, cx).on_click(cx.listener(|room, _, _, cx| { room.parts.simulator.ios.phase = Phase::Asleep; work::open(room, cx); }));
    let actions: Vec<AnyElement> = match t {
        Trouble::NoXcode => vec![push("sim-store", t!("Ver Xcode en la App Store"), false, cx).on_click(|_, _, cx| cx.open_url("macappstore://apps.apple.com/app/id497799835")).into_any_element(), again(cx).into_any_element()],
        Trouble::Setup => vec![push("sim-xcode", t!("Abrir Xcode"), false, cx).on_click(|_, _, _| { let _ = std::process::Command::new("/usr/bin/open").args(["-b", "com.apple.dt.Xcode"]).spawn(); }).into_any_element(), again(cx).into_any_element()],
        Trouble::Service(_) => vec![again(cx).into_any_element()],
        Trouble::Changed => vec![],
    };
    div().size_full().flex().flex_col().items_center().justify_center().gap(px(8.0)).px(px(24.0)).text_center()
        .child(glyph("iphone-slash", 40.0, l.soft)).child(div().text_size(px(17.0)).font_weight(FontWeight::BOLD).child(title))
        .child(div().text_size(px(13.0)).text_color(l.soft).child(note))
        .child(div().flex().flex_wrap().justify_center().gap(px(8.0)).mt(px(6.0)).children(actions)).into_any_element()
}

/// There is nothing yet, and what is done about it.
fn none(art: &'static str, title: &'static str, note: SharedString, actions: Vec<AnyElement>, l: Look) -> AnyElement {
    div().size_full().flex().flex_col().items_center().justify_center().gap(px(8.0)).px(px(20.0)).text_center()
        .child(glyph(art, 34.0, l.soft)).child(div().text_size(px(15.0)).font_weight(FontWeight::BOLD).child(title)).child(div().max_w(px(280.0)).text_size(px(12.5)).text_color(l.soft).child(note))
        .child(div().flex().flex_wrap().justify_center().gap(px(8.0)).mt(px(6.0)).children(actions)).into_any_element()
}
/// How much of the system of Android has come, and what stops it.
fn bringing(part: Option<f32>, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let stop = push("droid-stop", t!("Detener"), false, cx).on_click(cx.listener(|room, _, _, cx| { droid::stop_making(room); cx.notify(); }));
    div().size_full().flex().flex_col().items_center().justify_center().gap(px(12.0)).px(px(20.0))
        .child(div().text_size(px(15.0)).font_weight(FontWeight::BOLD).child(t!("Preparando Android")))
        .child(div().w(px(220.0)).h(px(4.0)).rounded_full().bg(l.ink.opacity(0.1)).child(div().h_full().rounded_full().bg(l.ink).w(relative(part.unwrap_or(0.0)))))
        .child(div().text_size(px(12.5)).text_color(l.soft).child(match part { Some(p) if p < 0.995 => tf!("Descargando su sistema: {n} %", n = (p * 100.0).round()), Some(_) => t!("Creando el teléfono…").to_owned(), None => t!("Buscando el sistema más nuevo…").to_owned() }))
        .child(stop).into_any_element()
}
fn idle_droid(s: &droid::State, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let empty = |title: &'static str, note: &'static str, actions: Vec<AnyElement>| none("smartphone", title, note.into(), actions, l);
    if let Some(part) = s.making { return bringing(part, cx); }
    match (&s.phase, s.device()) {
        (DroidPhase::Bare, _) => empty(t!("Hace falta Android Studio"), t!("El emulador viene con él."), vec![
            push("droid-get", t!("Ver Android Studio"), false, cx).on_click(|_, _, cx| cx.open_url("https://developer.android.com/studio")).into_any_element(),
            push("droid-again", t!("Volver a probar"), false, cx).on_click(cx.listener(|room, _, _, cx| { droid::open(room, cx); cx.notify(); })).into_any_element()]),
        (DroidPhase::Asleep, None) => div().size_full().flex().items_center().justify_center().child(spinner("droid-looking", l.ink).sized(16.0, 2.0)).into_any_element(),
        (_, None) => match droid::makes(s) {
            (false, _) => empty(t!("No hay teléfonos Android"), t!("Crea uno en Android Studio, en Device Manager."), vec![]),
            (true, here) => empty(t!("Todavía no hay ningún Android"), if here { t!("Bruh lo crea con el sistema que ya tienes.") } else { t!("Se descarga su sistema, unos 2,2 GB. Al crearlo aceptas la licencia de Android de Google.") },
                vec![push("droid-make", t!("Crear teléfono"), true, cx).on_click(cx.listener(|room, _, _, cx| droid::make(room, cx))).into_any_element()]),
        },
        _ if s.shut() => empty(t!("Lo tiene abierto Android Studio"), t!("Ciérralo allí y enciéndelo aquí."), vec![]),
        (_, Some(d)) => resting(d, "smartphone", Some(d.state), Family::Droid, cx),
    }
}
/// A phone that is off, or on its way. Without a state it is still being looked for.
fn resting(device: &Device, art: &'static str, state: Option<Power>, which: Family, cx: &mut Context<Room>) -> AnyElement {
    let (l, key) = (Look::of(cx), which as usize);
    div().size_full().flex().flex_col().items_center().justify_center().gap(px(14.0))
        .child(div().h(px(64.0)).flex().items_center().child(crate::symbols::icon(art).weight(crate::symbols::Weight::Light).size(px(56.0)).text_color(l.soft)))
        .child(div().flex().flex_col().items_center().gap(px(3.0)).px(px(14.0)).text_center()
            .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(device.name.clone())).child(div().text_size(px(12.0)).text_color(l.soft).child(device.system.clone())))
        .child(match state {
            None => waiting(t!("Buscando…"), ("sim-looking", key), cx).into_any_element(),
            Some(Power::Off) => push(("sim-on", key), t!("Encender"), true, cx).on_click(cx.listener(move |room, _, _, cx| {
                match which { #[cfg(target_os = "macos")] Family::Ios => work::turn_on(room, cx, |_, _, _| {}), #[cfg(not(target_os = "macos"))] Family::Ios => {} Family::Droid => droid::turn_on(room, cx) }
                cx.notify();
            })).into_any_element(),
            Some(Power::Stopping) => waiting(t!("Apagando…"), ("sim-off", key), cx).into_any_element(),
            // On, and its screen is on its way.
            Some(Power::On) => waiting(t!("Conectando…"), ("sim-joining", key), cx).into_any_element(),
            _ => waiting(t!("Encendiendo…"), ("sim-starting", key), cx).into_any_element(),
        }).into_any_element()
}
/// The errors of a build or of the device, with what takes them to the field.
fn failure(which: Family, Failure { title, lines }: &Failure, cx: &mut Context<Room>) -> Div {
    let key = which as usize;
    let l = Look::of(cx);
    let said = tf!("Al probar la app en el simulador: {title}.\n\n```\n{log}\n```\n", title = title, log = lines.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
    let close = tap(SharedString::from(format!("sim-close-{key}")), move |p, _, _| div().size(px(22.0 * p.scale)).flex().items_center().justify_center().rounded_full().bg(l.ink.opacity(0.1 * p.light)).child(glyph("x", 12.0, l.soft))).size(px(22.0))
        .says(t!("Cerrar"), "").aria_label(t!("Cerrar")).on_click(cx.listener(move |room, _, _, cx| { forget(room, which); cx.notify(); }));
    div().flex_none().px(px(12.0)).pb(px(8.0)).child(div().flex().flex_col().items_start().gap(px(7.0)).p(px(11.0)).rounded(px(12.0)).bg(l.ink.opacity(0.055))
        .child(div().w_full().flex().items_center().gap(px(7.0)).text_size(px(12.5)).child(glyph("triangle-alert", 16.0, l.ink)).child(div().flex_1().min_w_0().line_clamp(2).font_weight(FontWeight::SEMIBOLD).child(title.to_owned())).child(close))
        .when(!lines.is_empty(), |d| d
            .child(div().id(("sim-log", key)).w_full().max_h(px(110.0)).overflow_y_scroll().font_family("Menlo").text_size(px(11.0)).line_height(px(14.0)).child(lines.iter().take(40).cloned().collect::<Vec<_>>().join("\n")))
            .child(push(("sim-tell", key), t!("Llevar al chat"), false, cx).h(px(20.0)).text_size(px(11.0)).on_click(cx.listener(move |room, _, window, cx| {
                let said = said.clone();
                room.fields.text.update(cx, |f, cx| {
                    let mut text = f.value().to_string();
                    if !text.is_empty() && !text.ends_with(char::is_whitespace) { text.push(' '); }
                    text.push_str(&said);
                    f.set_value(text, window, cx);
                    f.focus(window, cx);
                });
                forget(room, which);
                cx.notify();
            })))))
}
fn forget(room: &mut Room, which: Family) {
    match which { #[cfg(target_os = "macos")] Family::Ios => room.parts.simulator.ios.failure = None, #[cfg(not(target_os = "macos"))] Family::Ios => {} Family::Droid => room.parts.simulator.droid.failure = None }
}

/// What is done to the phone that is chosen.
fn bar(s: &State, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    type Act = fn(&mut Room, &mut Context<Room>);
    let button = |id: &'static str, icon: &str, tip: SharedString, live: bool, cx: &mut Context<Room>, act: Act| {
        sides::action(id, icon, tip, false, cx).when(!live, |d| d.opacity(0.35)).on_click(cx.listener(move |room, _, _, cx| if live { act(room, cx); cx.notify(); }))
    };
    let which = s.family();
    let live = s.runs(which) || s.also() && s.runs(other(which));
    let begin = |id: &'static str, icon: &str, title: SharedString, cx: &mut Context<Room>| button(id, icon, title, live, cx, run);
    let second = MAC.then(|| also(s, cx));
    let pointed = s.point.is_some();
    let line = div().h(px(44.0)).flex_none().flex().items_center().gap(px(4.0)).px(px(12.0)).border_t_1().border_color(l.line.opacity(0.6));
    #[cfg(target_os = "macos")]
    if s.family() == Family::Ios {
        let s = &s.ios;
        let on = s.phase == Phase::Ready && s.on();
        let title: SharedString = s.project.as_ref().map(|p| tf!("Compilar y abrir {name}", name = p.name())).unwrap_or_else(|| t!("Elige con # un proyecto de Xcode para abrirlo aquí").into()).into();
        return line.child(begin("sim-run", "play", title, cx)).children(second).child(div().flex_1())
            .child(pointing(pointed, on, Family::Ios, cx))
            .child(button("sim-home", "house", t!("Pantalla de inicio").into(), on, cx, |room, cx| work::press(room, Button::Home, cx)))
            .child(button("sim-turn", "rotate-ccw", t!("Girar").into(), on, cx, |room, _| work::turn(room, 90)))
            .child(button("sim-look", "contrast", t!("Modo claro u oscuro").into(), on, cx, work::switch_look))
            .child(button("sim-shot", "camera", t!("Adjuntar una captura al chat").into(), on, cx, work::capture));
    }
    let s = &s.droid;
    let on = s.glass.is_some();
    let title: SharedString = s.project.as_ref().map(|p| tf!("Compilar y abrir {name}", name = bruh_core::android::title(p))).unwrap_or_else(|| t!("Elige con # un proyecto de Android para abrirlo aquí").into()).into();
    line.child(begin("droid-run", "play", title, cx)).children(second).child(div().flex_1())
        .child(pointing(pointed, on, Family::Droid, cx))
        .child(button("droid-back", "chevron-left", t!("Atrás").into(), on, cx, |room, cx| droid::press(room, droid::BACK, cx)))
        .child(button("droid-home", "house", t!("Pantalla de inicio").into(), on, cx, |room, cx| droid::press(room, droid::HOME, cx)))
        .child(button("droid-turn", "rotate-ccw", t!("Girar").into(), on, cx, |room, cx| droid::turn(room, 90, cx)))
        .child(button("droid-look", "contrast", t!("Modo claro u oscuro").into(), on, cx, droid::switch_look))
        .child(button("droid-shot", "camera", t!("Adjuntar una captura al chat").into(), on, cx, droid::capture))
}

/// Holds the screen still, to point at something and talk about it.
fn pointing(now: bool, on: bool, which: Family, cx: &mut Context<Room>) -> AnyElement {
    sides::action(("sim-point-at", which as usize), "square-mouse-pointer", if now { t!("Dejar de señalar") } else { t!("Señalar un elemento y llevarlo al chat") }, now, cx).when(!on, |d| d.opacity(0.35))
        .on_click(cx.listener(move |room, _, _, cx| if on { pointer::flip(room, which, cx); cx.notify(); })).into_any_element()
}
/// Opening the project of the chat in the other phone too.
fn also(s: &State, cx: &mut Context<Room>) -> AnyElement {
    let (l, on, to) = (Look::of(cx), s.also(), other(s.family()));
    let there = s.project(to);
    let (words, tip) = match (to, there) {
        (Family::Ios, true) => ("iPhone", t!("Abrir también en iPhone")), (Family::Ios, false) => ("iPhone", t!("Este proyecto no tiene app de iPhone")),
        (Family::Droid, true) => ("Android", t!("Abrir también en Android")), (Family::Droid, false) => ("Android", t!("Este proyecto no tiene app de Android")),
    };
    let (tint, on_tint) = { let t = gpui_component::Theme::global(cx); (t.primary, t.primary_foreground) };
    let ink = if on { on_tint } else { l.ink };
    tap("sim-also", move |p, _, _| div().h(px(24.0 * p.scale)).flex().items_center().gap(px(5.0)).pl(px(8.0)).pr(px(10.0)).rounded_full()
        .bg(if on { tint } else { l.ink.opacity(0.07 + 0.06 * if there { p.light } else { 0.0 }) }).text_color(ink).text_size(px(11.5)).font_weight(FontWeight::MEDIUM)
        .child(glyph(if on { "check" } else { "plus" }, 12.0, ink)).child(words)).h(px(24.0)).when(!there, |d| d.opacity(0.4)).says(tip, "").aria_label(tip)
        .on_click(cx.listener(move |room, _, _, cx| if there { join(room, !on, cx); })).into_any_element()
}

/// Which phone it is, the two at once and, behind the dots, what is needed less often. At the right of the tabs of the panel.
pub fn header(room: &mut Room, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let s = &room.parts.simulator;
    let (which, both) = (s.family(), s.both());
    let line = div().flex_1().min_w_0().flex().items_center().gap(px(7.0));
    let name = named(s, which).map(|d| d.name.clone()).unwrap_or_else(|| if which == Family::Ios { "iPhone" } else { "Android" }.into());
    let me = cx.weak_entity();
    // Without room for a name beside the buttons, only the phone: it is said over it and in the list.
    let short = both || s.wide > 0.0 && s.wide < 410.0;
    let device = tap("sim-device", { let name = name.clone(); move |p, _, _| div().h(px(26.0)).w_full().min_w_0().overflow_hidden().flex().items_center().gap(px(5.0)).px(px(8.0)).rounded_full().bg(l.ink.opacity(0.09 * p.light))
        // With the two in sight, their names are over them.
        .map(|d| if short { d.child(glyph("smartphone", 16.0, l.ink)) } else { d.child(div().min_w_0().truncate().text_size(px(12.5 * p.scale)).font_weight(FontWeight::SEMIBOLD).child(name.clone())) }).child(glyph("chevron-down", 12.0, l.soft).bold(true)) })
        .min_w_0().h(px(26.0)).ml(px(-4.0)).says(tf!("{name}: elegir otro dispositivo", name = name), "").aria_label(tf!("Dispositivo: {name}", name = name))
        .on_click(cx.listener(move |room, e: &ClickEvent, window, cx| {
            // Opening the list looks for the phones of the one that is not in sight.
            if room.parts.simulator.droid.phase == DroidPhase::Asleep { droid::open(room, cx); }
            let s = &room.parts.simulator;
            let mut entries = vec![];
            #[cfg(target_os = "macos")]
            {
                entries.push(menu::Entry::header("iPhone · iPad"));
                if s.ios.devices.is_empty() { entries.push(pick_row(&me, Family::Ios, None, false, false)); }
                let several = s.ios.devices.iter().any(|d| d.system != s.ios.devices[0].system);
                entries.extend(s.ios.devices.iter().map(|d| pick_row(&me, Family::Ios, Some(d), several, which == Family::Ios && s.ios.chosen.as_deref() == Some(d.id.as_str()))));
                entries.push(menu::Entry::header("Android"));
            }
            if s.droid.phones.is_empty() { entries.push(pick_row(&me, Family::Droid, None, false, false)); }
            entries.extend(s.droid.phones.iter().map(|p| pick_row(&me, Family::Droid, Some(&p.device), true, which == Family::Droid && s.droid.chosen.as_deref() == Some(p.device.id.as_str()))));
            menu::open(entries, Bounds::new(point(e.position().x - px(30.0), e.position().y - px(13.0)), size(px(60.0), px(26.0))), true, window, cx);
        }));
    let beside = MAC.then(|| sides::action("sim-both", "columns-2", if both { t!("Ver solo uno") } else { t!("Ver iPhone y Android a la par") }, both, cx).size(px(26.0))
        .on_click(cx.listener(move |room, _, _, cx| pair(room, !both, cx))));
    let me = cx.weak_entity();
    let more = sides::action("sim-more", "ellipsis", t!("Instalar, bloquear, apagar y más"), false, cx).size(px(26.0)).on_click(cx.listener(move |room, e: &ClickEvent, window, cx| {
        let row = |words: &'static str, act: fn(&mut Room, &mut Window, &mut Context<Room>)| { let me = me.clone(); menu::Entry::row(words, move |window, cx| { let _ = me.update(cx, |room, cx| { act(room, window, cx); cx.notify(); }); }) };
        let off = if bruh_lang::now() == bruh_lang::Lang::Es { "Apagar" } else { t!("Apagar el simulador") };
        let early = early::on(room);
        let s = &room.parts.simulator;
        let mut all = match which {
            #[cfg(target_os = "macos")]
            Family::Ios => {
                let (s, on) = (&s.ios, s.ios.on());
                let mut all = vec![row(t!("Instalar una app…"), pick).sf("doc.badge.plus", "file-plus").enabled(s.link.is_some() && s.work.is_none())];
                if s.schemes.len() > 1 {
                    let chosen = s.scheme();
                    all.push(menu::Entry::more(t!("Esquema"), s.schemes.iter().map(|name| {
                        let (me, one) = (me.clone(), name.clone());
                        menu::Entry::row(name.clone(), move |_, cx| { let _ = me.update(cx, |room, cx| { work::choose_scheme(room, &one); cx.notify(); }); }).on(chosen.as_ref() == Some(name))
                    }).collect()).sf("hammer", "wrench"));
                }
                all.extend([menu::Entry::line(), row(t!("Girar a la derecha"), |room, _, _| work::turn(room, -90)).sf("rotate.right", "rotate-cw").enabled(on),
                    row(t!("Bloquear"), |room, _, cx| work::press(room, Button::Lock, cx)).sf("lock", "lock").enabled(on),
                    menu::Entry::line(), row(off, |room, _, cx| work::turn_off(room, cx)).sf("power", "power").enabled(on)]);
                all
            }
            #[cfg(not(target_os = "macos"))]
            Family::Ios => vec![],
            Family::Droid => {
                let (s, on) = (&s.droid, s.droid.glass.is_some());
                vec![row(t!("Instalar un APK…"), pick).sf("doc.badge.plus", "file-plus").enabled(on && s.work.is_none()), menu::Entry::line(),
                    row(t!("Apps recientes"), |room, _, cx| droid::press(room, droid::RECENT, cx)).sf("square.on.square", "copy").enabled(on),
                    row(t!("Girar a la derecha"), |room, _, cx| droid::turn(room, -90, cx)).sf("rotate.right", "rotate-cw").enabled(on),
                    row(t!("Bloquear"), |room, _, cx| droid::press(room, droid::LOCK, cx)).sf("lock", "lock").enabled(on),
                    menu::Entry::line(), row(off, |room, _, cx| droid::turn_off(room, cx)).sf("power", "power").enabled(s.on())]
            }
        };
        // The same for the two: another phone, and having it on before it is asked for.
        let can = match which { Family::Droid => droid::makes(&s.droid).0 && s.droid.making.is_none(), #[cfg(target_os = "macos")] Family::Ios => s.ios.link.is_some() && !s.ios.making, #[cfg(not(target_os = "macos"))] Family::Ios => false };
        all.extend([menu::Entry::line(),
            row(t!("Crear otro teléfono"), |room, _, cx| match room.parts.simulator.family() { Family::Droid => droid::make(room, cx), #[cfg(target_os = "macos")] Family::Ios => work::make(room, cx), #[cfg(not(target_os = "macos"))] Family::Ios => {} }).sf("plus", "plus").enabled(can),
            row(t!("Encender al abrir un proyecto móvil"), |room, _, _| early::flip(room)).sf("bolt", "zap").on(early)]);
        menu::open(all, Bounds::new(point(e.position().x - px(13.0), e.position().y - px(13.0)), size(px(26.0), px(26.0))), true, window, cx);
    }));
    line.child(div().flex_1().min_w_0().flex().child(device)).children(beside).child(more).into_any_element()
}
/// A phone in the list. Without one, the row goes to its family, where it is said what is missing.
fn pick_row(me: &WeakEntity<Room>, which: Family, d: Option<&Device>, system: bool, on: bool) -> menu::Entry {
    let (me, id) = (me.clone(), d.map(|d| d.id.clone()));
    let note = d.map(|d| [if system { d.system.as_str() } else { "" }, if d.state == Power::On { t!("Encendido") } else { "" }].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ")).unwrap_or_default();
    let name = d.map(|d| d.name.clone()).unwrap_or_else(|| if which == Family::Ios { t!("Ver iPhone") } else { t!("Ver Android") }.into());
    menu::Entry::row(name, move |_, cx| { let _ = me.update(cx, |room, cx| {
        turn_to(room, which);
        if let Some(id) = &id { match which { #[cfg(target_os = "macos")] Family::Ios => work::choose(room, id), #[cfg(not(target_os = "macos"))] Family::Ios => {} Family::Droid => droid::choose(room, id) } }
        cx.notify();
    }); }).sf(match which { Family::Ios if d.is_some_and(|d| d.tablet()) => "ipad", Family::Ios => "iphone", _ => "smartphone" }, "smartphone").note(note).on(on)
}
fn pick(_: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let chosen = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(t!("Instalar").into()) });
    cx.spawn_in(window, async move |room, cx| {
        if let Ok(Ok(Some(paths))) = chosen.await { if let Some(app) = paths.into_iter().next() { let _ = room.update(cx, |room, cx| { let which = room.parts.simulator.family(); put(room, which, app, cx); cx.notify(); }); } }
    }).detach();
}
