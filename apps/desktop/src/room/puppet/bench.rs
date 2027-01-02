//! How long things take (`bench …` in a script, only with `--features puppet`): conversations are made up, nothing is sent to any
//! model, and each figure is what the window really does, laying out and painting included.
use super::*;
use bruh_core::desk::Live;
use std::time::Instant;

/// An answer as long ones are: words, a list, code and a table.
fn answer(n: usize) -> String {
    format!("## Paso {n}\n\nRevisé el módulo y el cambio va en **dos partes**: primero la lectura y después `guardar_{n}`.\n\n- lee la configuración\n- valida cada campo\n- guarda al final\n\n```rust\nfn guardar_{n}(ruta: &Path, datos: &[u8]) -> Result<(), String> {{\n    // Se escribe al lado y luego se pone en su sitio.\n    let cerca = ruta.with_extension(\"nuevo\");\n    std::fs::write(&cerca, datos).map_err(|e| e.to_string())?;\n    std::fs::rename(&cerca, ruta).map_err(|e| e.to_string())\n}}\n```\n\n| Archivo | Cambios | Estado |\n|---|---|---|\n| store.rs | 12 | listo |\n| desk.rs | {n} | pendiente |\n\nCon esto queda resuelto el caso {n}.")
}
fn talk(id: &str, title: &str, items: usize, age: f64, heavy: bool) -> Chat {
    let items = (0..items).map(|n| {
        if n % 2 == 0 { return Item { id: format!("{id}-{n}"), mine: true, text: format!("Arregla el guardado número {n}, que a veces pierde datos al cerrar."), ..Item::default() }; }
        let steps = (0..if heavy { 15 } else { 4 }).map(|s| Step { id: format!("{id}-{n}-{s}"), kind: Kind::Command, title: "Ejecutó un comando".into(), detail: "cargo test -p bruh_core".into(), output: "running 40 tests\ntest store::keeps ... ok\n".repeat(if heavy { 100 } else { 20 }), ..Step::default() }).collect();
        Item { id: format!("{id}-{n}"), text: answer(n), client: Some(Client::Claude), model: "claude-opus-5-6".into(), steps, ..Item::default() }
    }).collect();
    Chat { id: id.into(), title: title.into(), items, updated: bruh_core::model::now() - age, ..Chat::default() }
}
fn ms(from: Instant) -> f64 { from.elapsed().as_secs_f64() * 1000.0 }
fn median(mut all: Vec<f64>) -> String {
    all.sort_by(f64::total_cmp);
    format!("mediana {:.2} ms, p95 {:.2} ms", all[all.len() / 2], all[(all.len() * 95 / 100).min(all.len() - 1)])
}
/// One frame as the window does it: what was notified is drawn again, the rest is kept.
fn frame(room: &Entity<Room>, window: &mut AsyncWindowContext) -> f64 {
    let _ = window.update(|_, cx| room.update(cx, |_, cx| cx.notify()));
    drawn(window)
}
/// The frame there is to draw, with what was notified already.
fn drawn(window: &mut AsyncWindowContext) -> f64 { window.update(|window, cx| { let at = Instant::now(); window.draw(cx).clear(cx); ms(at) }).unwrap_or(0.0) }

/// Seconds of processor this process has used.
#[cfg(target_os = "macos")]
fn burnt() -> f64 {
    unsafe extern "C" { fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32; }
    let mut u = [0i64; 18];
    // SAFETY: `rusage` is two `timeval` and fourteen longs, and it only fills them.
    unsafe { getrusage(0, &mut u) };
    [(u[0], u[1]), (u[2], u[3])].iter().map(|t| t.0 as f64 + (t.1 & 0xffff_ffff) as f64 / 1e6).sum()
}
#[cfg(not(target_os = "macos"))]
fn burnt() -> f64 { 0.0 }
/// Millions of instructions it has run: unlike the seconds, the same whatever pace the processor is going at.
#[cfg(target_os = "macos")]
fn steps() -> f64 {
    unsafe extern "C" { fn proc_pid_rusage(pid: i32, flavor: i32, info: *mut [u64; 64]) -> i32; }
    let mut info = [0u64; 64];
    // SAFETY: the fourth flavour is an identifier and thirty six counters: less than what it is given.
    unsafe { proc_pid_rusage(std::process::id() as i32, 4, &mut info) };
    info[31] as f64 / 1e6
}
#[cfg(not(target_os = "macos"))]
fn steps() -> f64 { 0.0 }

fn words_of(rest: &str) -> &str { rest.split(' ').nth(1).unwrap_or("") }
pub async fn run(room: &Entity<Room>, rest: &str, cx: &mut AsyncWindowContext) {
    let mut words = rest.split(' ');
    let what = words.next().unwrap_or("");
    let first: usize = words.next().and_then(|w| w.parse().ok()).unwrap_or(0);
    let second: usize = words.next().and_then(|w| w.parse().ok()).unwrap_or(0);
    match what {
        // `bench load 500 300`: 500 conversations, two of them long.
        "load" => { let _ = cx.update(|_, cx| room.update(cx, |room, _| room.desk.stand(|s| {
            s.chats = (0..first).map(|n| if n < 2 { talk(&format!("larga{n}"), &format!("Larga {n}"), second, n as f64, words.clone().next() == Some("pesada")) } else { talk(&format!("c{n}"), &format!("Conversación {n} sobre el guardado"), 10, 60.0 * n as f64, false) }).collect();
        }))); }
        // Changing to a long conversation and back: until its first drawing.
        "switch" => {
            let (mut shows, mut draws) = (vec![], vec![]);
            for n in 0..first.max(1) {
                let id = format!("larga{}", n % 2);
                let Ok(took) = cx.update(|window, cx| room.update(cx, |room, cx| { let at = Instant::now(); room.show(Some(id), window, cx); ms(at) })) else { return };
                shows.push(took);
                draws.push(took + frame(room, cx));
                cx.background_executor().timer(Duration::from_millis(250)).await;
            }
            eprintln!("bench switch: show() {}; hasta el primer dibujo {}", median(shows), median(draws));
        }
        "frame" => { let all = (0..first.max(1)).map(|_| frame(room, cx)).collect(); eprintln!("bench frame [{}]: {}", second, median(all)); }
        // What each column costs when it is the only one with something new: millions of instructions of one drawing. `bench panes 20`.
        "panes" => {
            use std::sync::atomic::Ordering::Relaxed;
            crate::pane::ALONE.store(true, Relaxed);
            for kind in crate::pane::KINDS {
                let (mut all, mut ran) = (vec![], vec![]);
                for n in 0..first.max(1) + 2 {
                    let _ = cx.update(|_, cx| room.update(cx, |room, cx| room.parts.panes.nudge(kind, cx)));
                    let from = steps();
                    let took = drawn(cx);
                    if n >= 2 { all.push(took); ran.push(steps() - from); }
                }
                ran.sort_by(f64::total_cmp);
                eprintln!("bench panes {:?}: {:.1} M instrucciones; {}", kind, ran[ran.len() / 2], median(all));
            }
            let (mut all, mut ran) = (vec![], vec![]);
            for _ in 0..first.max(1) { let from = steps(); all.push(frame(room, cx)); ran.push(steps() - from); }
            ran.sort_by(f64::total_cmp);
            eprintln!("bench panes todas: {:.1} M instrucciones; {}", ran[ran.len() / 2], median(all));
            crate::pane::ALONE.store(false, Relaxed);
        }
        // Going to each place of the app, as a press does it: until its first drawing, and the worst of the ones that follow while it
        // comes in. Twice each: the first time there may be something to read or to make. `bench places 3`.
        "places" => {
            use crate::stage::Page;
            crate::pane::ALONE.store(true, std::sync::atomic::Ordering::Relaxed);
            type Go = Box<dyn Fn(&mut Room, &mut Window, &mut Context<Room>)>;
            let page = |p: Page| -> Go { Box::new(move |room, window, cx| crate::stage::open(room, p, window, cx)) };
            let side = |s: Side| -> Go { Box::new(move |room, _, cx| { room.side = Some(s); cx.notify(); }) };
            let mut all: Vec<(String, Go)> = vec![];
            for (name, p) in [("hilos", Page::Threads), ("agentes", Page::Agents), ("bandeja", Page::Inbox), ("archivadas", Page::Archived), ("automatizaciones", Page::Automations), ("pull requests", Page::Pulls), ("uso", Page::Usage), ("música", Page::Music), ("chat", Page::Chat)] { all.push((name.into(), page(p))); }
            all.push(("chat nuevo".into(), Box::new(|room, window, cx| room.show(None, window, cx))));
            all.push(("conversación larga".into(), Box::new(|room, window, cx| room.show(Some("larga0".into()), window, cx))));
            all.push(("panel: documentos".into(), Box::new(|room, _, cx| crate::library::open(room, cx))));
            all.push(("panel: archivos".into(), Box::new(|room, _, cx| crate::explorer::open(room, cx))));
            all.push(("panel: cambios".into(), Box::new(|room, _, cx| crate::review::open_project(room, cx))));
            for (name, s) in [("panel: inicio", Side::Home), ("panel: tareas", Side::Tasks), ("panel: hilos", Side::Threads)] { all.push((name.into(), side(s))); }
            all.push(("panel: cerrar".into(), Box::new(|room, _, cx| { room.side = None; cx.notify(); })));
            all.push(("modelos".into(), Box::new(crate::typing::picker::toggle)));
            all.push(("modelos, cerrar".into(), Box::new(crate::typing::picker::toggle)));
            all.push(("barra lateral".into(), Box::new(|room, _, cx| crate::sides::toggle_rail(room, cx))));
            all.push(("barra lateral, volver".into(), Box::new(|room, _, cx| crate::sides::toggle_rail(room, cx))));
            for p in settings::GROUPS.iter().flat_map(|g| g.1.iter().copied()) { all.push((format!("ajustes: {}", p.title()), Box::new(move |room, window, cx| room.configure(Some(p), window, cx)))); }
            all.push(("ajustes, salir".into(), Box::new(|room, window, cx| room.leave_settings(window, cx))));
            for (name, go) in &all {
                let (mut firsts, mut rests, mut acts) = (vec![], vec![], vec![]);
                for _ in 0..first.max(1) {
                    let Ok(took) = cx.update(|window, cx| room.update(cx, |room, cx| { let at = Instant::now(); go(room, window, cx); ms(at) })) else { return };
                    acts.push(took);
                    firsts.push(took + frame(room, cx));
                    let mut worst = 0.0f64;
                    for _ in 0..14 { cx.background_executor().timer(Duration::from_millis(16)).await; worst = worst.max(frame(room, cx)); }
                    rests.push(worst);
                    if first > 1 { let _ = cx.update(|window, cx| room.update(cx, |room, cx| crate::stage::open(room, Page::Chat, window, cx))); frame(room, cx); }
                }
                let least = |all: &[f64]| all.iter().copied().fold(f64::MAX, f64::min);
                eprintln!("bench places {name}: primera {:.1} ms (acción {:.1}), después {:.1}; peor al entrar {:.1}", firsts[0], acts[0], least(&firsts), rests.iter().copied().fold(0.0, f64::max));
            }
            crate::pane::ALONE.store(false, std::sync::atomic::Ordering::Relaxed);
        }
        // A step of the landscape of a new chat, with nobody touching anything.
        "step" => {
            crate::pane::ALONE.store(true, std::sync::atomic::Ordering::Relaxed);
            let mut all = vec![];
            for n in 0..first.max(1) + 3 {
                let _ = cx.update(|_, cx| crate::landscape::nudge(cx));
                let took = drawn(cx);
                if n >= 3 { all.push(took); }
                cx.background_executor().timer(Duration::from_millis(10)).await;
            }
            crate::pane::ALONE.store(false, std::sync::atomic::Ordering::Relaxed);
            eprintln!("bench step: {}", median(all));
        }
        // The window at its own pace for some seconds: the landscape alone (`bench pace 6`), or so many answers arriving at once
        // (`bench work 6 3`). What it says is the processor it takes, putting the picture on the screen aside.
        "pace" | "work" => {
            crate::pane::ALONE.store(true, std::sync::atomic::Ordering::Relaxed);
            let Ok(Some(chat)) = cx.update(|_, cx| room.read(cx).chat.clone().or(Some(String::new()))) else { return };
            let work = what == "work";
            let all: Vec<String> = std::iter::once(chat).chain((2..second.max(1) + 1).map(|n| format!("c{n}"))).collect();
            let (from, spent, ran, mut n, mut draws) = (Instant::now(), burnt(), steps(), 0usize, vec![]); crate::pane::DRAWN.with(|d| d.set([0; 9]));
            let text: String = (0..12).map(answer).collect::<Vec<_>>().join("\n\n");
            while from.elapsed().as_secs() < first.max(1) as u64 {
                let next = Instant::now() + if work { cx.update(|window, _| crate::scenery::beat::wait(24.0, window)).unwrap_or_default() } else { Duration::from_millis(83) };
                let _ = cx.update(|window, cx| if work { room.update(cx, |room, cx| {
                    let mut at = ((from.elapsed().as_secs_f64() * 720.0) as usize).min(text.len());
                    while !text.is_char_boundary(at) { at += 1; }
                    room.desk.stand(|s| for id in &all { s.live.entry(id.clone()).or_insert_with(|| Live::pretend("", vec![])).draft = text[..at].to_owned(); });
                    room.changed(window, cx);
                }) } else { crate::landscape::nudge(cx) });
                draws.push(drawn(cx));
                n += 1;
                cx.background_executor().timer(next.saturating_duration_since(Instant::now())).await;
            }
            crate::pane::ALONE.store(false, std::sync::atomic::Ordering::Relaxed);
            eprintln!("bench {what} {}: {:.0} M instrucciones/s, {:.1} % de un núcleo, {} dibujos; dibujo {}", all.len(), (steps() - ran) / from.elapsed().as_secs_f64(), (burnt() - spent) / from.elapsed().as_secs_f64() * 100.0, n, median(draws));
            eprintln!("  dibujos de barra, columna, entorno, panel, cabecera, palabras, campo, dock y lista: {:?}", crate::pane::DRAWN.with(|d| d.get()));
            let _ = cx.update(|window, cx| room.update(cx, |room, cx| { room.desk.stand(|s| { s.live.clear(); }); room.changed(window, cx); }));
        }
        // So many conversations with a tool at work and nothing new to say, one with its list of tasks: only what turns moves. The
        // window goes at its own pace. `bench tools 5 4 inside`: with what turns in its column, as it used to be.
        "tools" => {
            use std::sync::atomic::Ordering::Relaxed;
            use bruh_core::todo::{Stage, Todo};
            let inside = words.next() == Some("inside");
            crate::pane::ALONE.store(true, Relaxed); crate::pane::spark::OFF.store(inside, Relaxed);
            let Ok(Some(chat)) = cx.update(|_, cx| room.read(cx).chat.clone()) else { return };
            let _ = cx.update(|window, cx| room.update(cx, |room, cx| {
                let step = |n: usize| Step { id: format!("tool{n}"), kind: Kind::Command, title: "Ejecutando un comando".into(), detail: "cargo test --workspace".into(), tool: "bash".into(), running: n == 5, ..Step::default() };
                room.desk.stand(|s| {
                    for id in std::iter::once(chat.clone()).chain((2..second.max(1) + 1).map(|n| format!("c{n}"))) { s.live.insert(id, Live::pretend("", (0..6).map(step).collect())); }
                    let task = |id, text: &str, state| Todo { id, text: text.into(), state, began: 0, took: 0 };
                    s.todos.insert(chat.clone(), vec![task(1, "Leer el módulo", Stage::Done), task(2, "Pasar las pruebas", Stage::Doing), task(3, "Contar lo hecho", Stage::Waiting)]);
                });
                room.changed(window, cx);
            }));
            // What comes in has to be in its place.
            for _ in 0..90 { drawn(cx); cx.background_executor().timer(Duration::from_millis(16)).await; }
            let (from, spent, ran, mut draws) = (Instant::now(), burnt(), steps(), vec![]); crate::pane::DRAWN.with(|d| d.set([0; 9]));
            while from.elapsed().as_secs() < first.max(1) as u64 {
                let next = Instant::now() + cx.update(|window, _| crate::scenery::beat::wait(24.0, window)).unwrap_or_default();
                draws.push(drawn(cx));
                cx.background_executor().timer(next.saturating_duration_since(Instant::now())).await;
            }
            let took = from.elapsed().as_secs_f64();
            eprintln!("bench tools {}{}: {:.0} M instrucciones/s, {:.1} % de un núcleo, {:.0} dibujos/s; dibujo {}", second.max(1), if inside { " (dentro)" } else { "" }, (steps() - ran) / took, (burnt() - spent) / took * 100.0, draws.len() as f64 / took, median(draws));
            eprintln!("  dibujos de barra, columna, entorno, panel, cabecera, palabras, campo, dock y lista: {:?}; en su capa: {:?}", crate::pane::DRAWN.with(|d| d.get()), cx.update(|_, cx| room.read(cx).parts.panes.sparks(cx)).unwrap_or_default());
            if words.next().is_none() {
                crate::pane::ALONE.store(false, Relaxed); crate::pane::spark::OFF.store(false, Relaxed);
                let _ = cx.update(|window, cx| room.update(cx, |room, cx| { room.desk.stand(|s| { s.live.clear(); s.todos.clear(); }); room.changed(window, cx); }));
            }
        }
        // A scene of the field: set and then untouched, its great moment, and what is left after it. `bench scene glass`. The frames are
        // the ones it asks for, no more than sixty in a second.
        "scene" => {
            use crate::typing::scene::KINDS;
            crate::pane::ALONE.store(true, std::sync::atomic::Ordering::Relaxed);
            if !KINDS.into_iter().any(|k| format!("{k:?}").to_lowercase() == words_of(rest)) { return; }
            let order = |more: &str, cx: &mut AsyncWindowContext| { let said = format!("{}{more}", words_of(rest)); let _ = cx.update(|window, cx| room.update(cx, |room, cx| { crate::parts::order(room, "scene", &said, window, cx); cx.notify(); })); };
            let scene = cx.update(|_, cx| room.read(cx).parts.typing.scene.clone()).unwrap_or_default();
            for (name, more, long) in [("puesta", "", 5.0), ("al enviar", " send", 4.0), ("después", "-", 2.0)] {
                if more != "-" { order(more, cx); }
                let (from, spent, ran, mut draws, mut last) = (Instant::now(), burnt(), steps(), vec![], 0.0);
                while from.elapsed().as_secs_f64() < long {
                    let next = Instant::now() + Duration::from_micros(16_600);
                    if scene.busy() || draws.is_empty() { draws.push(frame(room, cx)); last = from.elapsed().as_secs_f64(); }
                    cx.background_executor().timer(next.saturating_duration_since(Instant::now())).await;
                }
                eprintln!("bench scene {} {name}: {:.0} M instrucciones y {:.2} s de un núcleo en {long:.0} s, {} dibujos, el último a los {last:.2} s; dibujo {}", words_of(rest), steps() - ran, burnt() - spent, draws.len(), median(draws));
            }
            crate::pane::ALONE.store(false, std::sync::atomic::Ordering::Relaxed);
        }
        // Something nobody thought of changes twice, as from the phone, and nothing else moves: the field has to be drawn after it.
        "late" => {
            crate::pane::ALONE.store(true, std::sync::atomic::Ordering::Relaxed);
            for used in [1000, 2000] {
                cx.background_executor().timer(Duration::from_millis(400)).await;
                crate::pane::DRAWN.with(|d| d.set([0; 9]));
                let _ = cx.update(|_, cx| { let room = room.read(cx); if let Some(id) = &room.chat { room.desk.edit(id, |c| c.context = Some(Head { used, window: 200_000 })); } });
            }
            for wait in [600, 2200] {
                cx.background_executor().timer(Duration::from_millis(wait)).await;
                eprintln!("bench late, tras {wait} ms: campo dibujado {} veces", crate::pane::DRAWN.with(|d| d.get()[crate::pane::Kind::Field as usize]));
            }
            crate::pane::ALONE.store(false, std::sync::atomic::Ordering::Relaxed);
        }
        // Text arriving in pieces, as a client sends it: the whole draft each time.
        "stream" => {
            let Ok(Some(chat)) = cx.update(|_, cx| room.read(cx).chat.clone()) else { return };
            let whole: String = (0..first.max(1)).map(answer).collect::<Vec<_>>().join("\n\n");
            let (mut changes, mut draws, mut at) = (vec![], vec![], 0);
            while at < whole.len() {
                at = (at + second.max(40)).min(whole.len());
                while !whole.is_char_boundary(at) { at += 1; }
                let draft = whole[..at].to_owned();
                let Ok(took) = cx.update(|window, cx| room.update(cx, |room, cx| {
                    room.desk.stand(|s| { s.live.entry(chat.clone()).or_insert_with(|| Live::pretend("", vec![])).draft = draft.clone(); });
                    let at = Instant::now();
                    room.changed(window, cx);
                    ms(at)
                })) else { return };
                changes.push(took);
                // Only what that said to be new, as the window does it.
                draws.push(drawn(cx));
                cx.background_executor().timer(Duration::from_millis(40)).await;
            }
            eprintln!("bench stream ({} trozos, {} bytes): changed() {}; dibujo {}", changes.len(), whole.len(), median(changes), median(draws));
            let _ = cx.update(|window, cx| room.update(cx, |room, cx| { room.desk.stand(|s| { s.live.clear(); }); room.changed(window, cx); }));
        }
        // One letter more in the search of the bar: until the list is drawn.
        "search" => {
            let _ = cx.update(|window, cx| room.update(cx, |room, cx| room.seek(true, window, cx)));
            let mut all = vec![];
            for n in 1.."guardado".len() + 1 {
                let _ = cx.update(|window, cx| room.update(cx, |room, cx| if let Some(f) = room.parts.sides.search.clone() { f.update(cx, |f, cx| f.set_value("guardado"[..n].to_owned(), window, cx)); }));
                all.push(frame(room, cx));
                cx.background_executor().timer(Duration::from_millis(60)).await;
            }
            eprintln!("bench search (por tecla): {}", median(all));
            let again = (0..20).map(|_| frame(room, cx)).collect();
            eprintln!("bench search (cada dibujo con la búsqueda puesta): {}", median(again));
            let _ = cx.update(|window, cx| room.update(cx, |room, cx| room.seek(false, window, cx)));
        }
        // What the drawing copies of the conversation in front.
        "clone" => { let all = (0..50).filter_map(|_| cx.update(|_, cx| room.update(cx, |room, _| { let at = Instant::now(); let c = std::hint::black_box(room.current()); let took = ms(at); drop(c); took })).ok()).collect::<Vec<_>>(); eprintln!("bench clone de la conversación: {}", median(all)); }
        // Only what finds, without drawing the list: the words of `guardado` are in the titles, «caso 3» only deep and «zzz» nowhere.
        "find" => for q in ["", "guardado", "caso 319", "zzz"] {
            let all = (0..30).filter_map(|_| cx.update(|_, cx| room.update(cx, |room, _| { let at = Instant::now(); let n = std::hint::black_box(room.entries(q)).len(); (ms(at), n) })).ok()).collect::<Vec<_>>();
            eprintln!("bench find «{q}» ({} halladas): {}", all.first().map_or(0, |a| a.1), median(all.into_iter().map(|a| a.0).collect()));
        }
        // Opening the panel of the simulator: until it names a device and until Xcode's service has answered. Nothing is turned on.
        #[cfg(target_os = "macos")]
        "simulator" => {
            let at = Instant::now();
            let _ = cx.update(|_, cx| room.update(cx, |room, cx| crate::simulator::show(room, cx)));
            let drawn = frame(room, cx);
            let mut named = None;
            for _ in 0..1500 {
                let Ok((there, ready)) = cx.update(|_, cx| { let s = &room.read(cx).parts.simulator.ios; (s.device().is_some(), matches!(s.phase, crate::simulator::Phase::Ready | crate::simulator::Phase::Trouble(_))) }) else { return };
                if there && named.is_none() { named = Some(ms(at)); }
                if ready { break; }
                cx.background_executor().timer(Duration::from_millis(10)).await;
            }
            eprintln!("bench simulador: primer dibujo {drawn:.1} ms; con dispositivo a la vista {:.0} ms; servicio de Xcode listo {:.0} ms", named.unwrap_or(f64::NAN), ms(at));
        }
        // The big window taken by hand up to the bar of the system and back, `first` times: he ducks behind its edge. Lower down he
        // only goes along, which is what to compare it with. What counts is how often a new place of him reaches the screen.
        #[cfg(target_os = "macos")]
        "duck" => for (name, near) in [("lejos", 260.0), ("contra la barra", 0.0)] {
            let mut moves = vec![];
            *crate::face::SEEN.lock().unwrap() = Some(vec![]);
            let from = Instant::now();
            for _ in 0..first.max(1) { for n in 0..240 {
                let t = (n as f32 / 239.0 * std::f32::consts::TAU).cos() * 0.5 + 0.5;
                let Ok(Some((native, to))) = cx.update(|_, cx| room.read(cx).ducking(near + t * 90.0)) else { return };
                let at = Instant::now();
                crate::stage::carry(native, to);
                moves.push(ms(at));
                cx.background_executor().timer(Duration::from_micros(8300)).await;
            } }
            let took = from.elapsed().as_secs_f64();
            let seen = crate::face::SEEN.lock().unwrap().take().unwrap_or_default();
            let gaps: Vec<f64> = seen.windows(2).map(|p| (p[1].0 - p[0].0).as_secs_f64() * 1000.0).collect();
            let places = seen.windows(2).filter(|p| p[0].1 != p[1].1).count();
            eprintln!("bench duck {name}: {:.0} pasos/s de la ventana, cada uno {}; él {:.0} dibujos/s, {:.0} sitios/s, hueco mayor {:.0} ms, huecos {}", moves.len() as f64 / took, median(moves), seen.len() as f64 / took, places as f64 / took,
                gaps.iter().copied().fold(0.0, f64::max), if gaps.is_empty() { "—".into() } else { median(gaps) });
        },
        _ => eprintln!("no conozco «bench {what}»"),
    }
}
