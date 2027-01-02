//! Orders of a script for this part: it moves the pointer and presses keys as a hand would, and stops the clock of the
//! movements to photograph one half way.
use crate::room::Room;
use gpui::*;
use std::sync::atomic::Ordering;

/// In the next turn: what answers may change the window, which is being looked at now.
fn send(events: Vec<PlatformInput>, window: &mut Window, cx: &mut Context<Room>) {
    window.defer(cx, move |window, cx| for event in events { window.dispatch_event(event, cx); });
}
fn at(rest: &str) -> Point<Pixels> {
    let mut n = rest.split(' ').filter_map(|v| v.parse::<f32>().ok());
    point(px(n.next().unwrap_or(0.0)), px(n.next().unwrap_or(0.0)))
}
fn moved(position: Point<Pixels>, held: bool) -> PlatformInput { PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: held.then_some(MouseButton::Left), modifiers: Modifiers::default() }) }
fn down(position: Point<Pixels>) -> PlatformInput { PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position, modifiers: Modifiers::default(), click_count: 1, first_mouse: false }) }
fn up(position: Point<Pixels>) -> PlatformInput { PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers: Modifiers::default(), click_count: 1 }) }

#[cfg(target_os = "macos")]
fn float_native(window: &Window) -> isize { crate::float::native(window).map_or(0, |n| n.raw() as isize) }
#[cfg(target_os = "macos")]
mod real {
    use objc2::{class, msg_send, runtime::{AnyClass, AnyObject}};
    use objc2_foundation::{NSPoint, NSString};
    // SAFETY, all of it: on the main thread, with objects of the live app.
    pub fn who(ours: isize) -> String {
        unsafe {
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let on: bool = msg_send![app, isActive];
            let key: *mut AnyObject = msg_send![app, keyWindow];
            if key.is_null() { return format!("app activa {on}, ninguna ventana con teclado"); }
            let first: *mut AnyObject = msg_send![key, firstResponder];
            let name = |o: *mut AnyObject| if o.is_null() { "nada".into() } else { let c: *const AnyClass = msg_send![o, class]; (*c).name().to_string_lossy().into_owned() };
            format!("app activa {on}, teclado en {} (la nuestra: {}), responde {}", name(key), key as isize == ours, name(first))
        }
    }
    /// A click as the system gives it to our window, which decides who has the keyboard from then on.
    pub fn tap(ours: isize, x: f64, y: f64) {
        unsafe {
            let w = ours as *mut AnyObject;
            if w.is_null() { return; }
            let number: isize = msg_send![w, windowNumber];
            let host: *mut AnyObject = msg_send![w, contentView];
            let frame: objc2_foundation::NSRect = msg_send![host, frame];
            for kind in [1usize, 2] {
                let e: *mut AnyObject = msg_send![class!(NSEvent), mouseEventWithType: kind, location: NSPoint::new(x, frame.size.height - y), modifierFlags: 0usize, timestamp: 0.0f64, windowNumber: number, context: std::ptr::null_mut::<AnyObject>(), eventNumber: 0isize, clickCount: 1isize, pressure: 1.0f32];
                let _: () = msg_send![w, sendEvent: e];
            }
        }
    }
    pub fn first(ours: isize) -> String {
        unsafe {
            let w = ours as *mut AnyObject;
            if w.is_null() { return "sin ventana".into(); }
            let first: *mut AnyObject = msg_send![w, firstResponder];
            if first.is_null() { return "nada".into(); }
            let c: *const AnyClass = msg_send![first, class];
            (*c).name().to_string_lossy().into_owned()
        }
    }
    pub fn press(c: char) {
        unsafe {
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let key: *mut AnyObject = msg_send![app, keyWindow];
            if key.is_null() { return; }
            let number: isize = msg_send![key, windowNumber];
            let text = NSString::from_str(&c.to_string());
            for kind in [10usize, 11] {
                let e: *mut AnyObject = msg_send![class!(NSEvent), keyEventWithType: kind, location: NSPoint::new(0.0, 0.0), modifierFlags: 0usize, timestamp: 0.0f64, windowNumber: number, context: std::ptr::null_mut::<AnyObject>(), characters: &*text, charactersIgnoringModifiers: &*text, isARepeat: false, keyCode: 0u16];
                let _: () = msg_send![app, sendEvent: e];
            }
        }
    }
}

pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    match what {
        "hover" => send(vec![moved(at(rest), false)], window, cx),
        "click" => { let p = at(rest); send(vec![moved(p, false), down(p), up(p)], window, cx) }
        // Held and carried: `drag x y x2 y2`.
        "drag" => { let n: Vec<&str> = rest.split(' ').collect(); if let [x, y, x2, y2] = n[..] { let (a, b) = (at(&format!("{x} {y}")), at(&format!("{x2} {y2}"))); send(vec![moved(a, false), down(a), moved(b, true)], window, cx) } }
        "release" => send(vec![up(at(rest))], window, cx),
        "key" => { if let Ok(stroke) = Keystroke::parse(rest.to_owned().leak()) { window.defer(cx, move |window, cx| { window.dispatch_keystroke(stroke, cx); }); } }
        // Seconds into every movement that starts from now on; alone, the clock runs again.
        "freeze" => bruh_ui::beat::FROZEN.store(rest.parse::<f32>().map_or(u32::MAX, f32::to_bits), Ordering::Relaxed),
        "picker" => super::picker::toggle(room, window, cx),
        // Keeps at hand the one that answers: `favourite claude opus high`, or takes it out.
        "favourite" => { let n: Vec<&str> = rest.split(' ').collect(); if let [client, model, effort] = n[..] && let Some(client) = bruh_core::model::Client::PICKER.into_iter().find(|c| c.command() == client) { super::favourites::flip(room, &bruh_core::model::Engine::new(client, model, effort)); cx.notify(); } }
        "effort" => room.set(cx, |e, _, _| e.effort = if rest == "auto" { String::new() } else { rest.into() }),
        // A letter as the keyboard sends it, through the system and not straight to GPUI; says who had the keyboard.
        #[cfg(target_os = "macos")]
        "press" => {
            let (letters, field) = (rest.to_owned(), room.fields.text.clone());
            let ours = float_native(window);
            window.defer(cx, move |window, cx| {
                let had = window.focused(cx).is_some();
                let active = window.is_window_active();
                cx.spawn(async move |cx| {
                    for c in letters.chars() { real::press(c); }
                    cx.background_executor().timer(std::time::Duration::from_millis(300)).await;
                    let now = cx.read_entity(&field, |f, _| f.value().to_string());
                    println!("press: {} | foco gpui {had} | activa {active} | campo {now:?}", real::who(ours));
                }).detach();
            });
        }
        // Who has the keyboard inside our window, with no need of being the one in use.
        #[cfg(target_os = "macos")]
        "first" => println!("first: {}", real::first(float_native(window))),
        #[cfg(target_os = "macos")]
        "tap" => {
            // The system counts in points.
            let (p, ours) = (at(rest).map(|v| v * crate::zoom::now()), float_native(window));
            // Outside of what is being drawn now: the window answers it at once.
            cx.spawn(async move |_, _| real::tap(ours, f32::from(p.x) as f64, f32::from(p.y) as f64)).detach();
        }
        "focus" => room.fields.text.update(cx, |f, cx| f.focus(window, cx)),
        // Documents an answer brought: `brought /one.pdf|/other.xlsx`.
        "brought" => {
            let files: Vec<String> = rest.split('|').map(str::to_owned).collect();
            let id = room.desk.start(bruh_core::desk::New { title: "Papers".into(), ..Default::default() });
            room.desk.edit(&id, |c| { c.items.push(bruh_core::model::Item::mine("Busca y descarga los papers")); c.items.push(bruh_core::model::Item { files, ..bruh_core::model::Item::note("Descargué los tres trabajos y los dejé en tus documentos.", false) }); });
            room.show(Some(id), window, cx);
        }
        // What is on its way for an answer: `coming /one.pdf 300000 900000`, with «-» at the end when nobody knows it. `came` and
        // `lost` end the first of them. With `mine` before, as what the user attaches from another disk.
        "coming" => {
            let (mine, rest) = rest.strip_prefix("mine ").map_or((false, rest), |r| (true, r));
            let mut words: Vec<&str> = rest.rsplitn(3, ' ').collect(); words.reverse();
            let n = |s: &str| s.parse::<u64>().ok();
            let [path, had, all] = words[..] else { eprintln!("coming: faltan números"); return true };
            let one = bruh_core::coming::Coming::new(path.into());
            one.at(n(had).unwrap_or(0), n(all));
            if mine { room.parts.typing.coming.push(one); cx.notify(); } else {
                let id = room.chat.clone().unwrap_or_else(|| { let id = room.desk.start(bruh_core::desk::New { title: "Papers".into(), ..Default::default() }); room.desk.edit(&id, |c| c.items.push(bruh_core::model::Item::mine("Busca y descarga los papers"))); id });
                room.desk.expect(&id, &[one]);
                if room.chat.is_none() { room.show(Some(id), window, cx); }
            }
        }
        "came" | "lost" => if rest == "mine" {
            if !room.parts.typing.coming.is_empty() { let one = room.parts.typing.coming.remove(0); room.files.push(one.path().to_string_lossy().into_owned()); if room.parts.typing.coming.is_empty() { super::coming::release(room, cx); } cx.notify(); }
        } else if let Some(id) = room.chat.clone() && let Some(one) = room.desk.read(|s| s.coming.get(&id).and_then(|a| a.first().cloned())) {
            let how = if what == "came" { Ok(one.path().to_path_buf()) } else { Err("No se pudo descargar: la página no entrega el PDF. Queda el enlace: https://example.com/a.pdf".into()) };
            room.desk.came(&id, &one, &how);
        },
        // The whole way, with the net: it looks for papers and downloads the first ones, in the home of the script.
        "papers" => {
            let id = room.desk.start(bruh_core::desk::New { title: "Papers".into(), ..Default::default() });
            room.desk.edit(&id, |c| c.items.push(bruh_core::model::Item::mine("Busca y descarga los papers")));
            room.show(Some(id.clone()), window, cx);
            let (desk, about) = (room.desk.clone(), rest.to_owned());
            std::thread::spawn(move || {
                let run = |tool: &str, input| crate::scholar::run(&desk, &id, tool, &input, true, false, false);
                if let Err(why) = run("find_papers", serde_json::json!({"query": about, "only_free": true, "style": "APA 7", "count": 6})) { return eprintln!("papers: {why}"); }
                eprintln!("papers: {:?}", run("get_papers", serde_json::json!({"ids": crate::scholar::kept(&desk.home, 5), "topic": "Prueba"})));
            });
        }
        // An answer with the words of a file: `answered /reply.md`.
        "answered" => {
            let id = room.desk.start(bruh_core::desk::New { title: "Respuesta".into(), ..Default::default() });
            let words = std::fs::read_to_string(rest).unwrap_or_default();
            room.desk.edit(&id, |c| { c.items.push(bruh_core::model::Item::mine("Hazme una página")); c.items.push(bruh_core::model::Item::note(&words, false)); });
            room.show(Some(id), window, cx);
        }
        // One more answer in the conversation that is open: `replied /reply.md`.
        "replied" => if let Some(id) = room.chat.clone() {
            let words = std::fs::read_to_string(rest).unwrap_or_default();
            room.desk.edit(&id, |c| { c.items.push(bruh_core::model::Item::mine("¿Y qué dicen?")); c.items.push(bruh_core::model::Item::note(&words, false)); });
            cx.notify();
        },
        "launch" => room.parts.typing.send.sent = Some(std::time::Instant::now()),
        // `scene glass` sets one, `scene glass send` starts its great moment without sending anything, `scene none` puts it away.
        "scene" => {
            use crate::typing::scene::{self, Kind};
            let (name, more) = rest.split_once(' ').unwrap_or((rest, ""));
            let kind = scene::KINDS.into_iter().find(|k| format!("{k:?}").to_lowercase() == name);
            let words = match kind { Some(Kind::Fire) => "feliz año", Some(Kind::Water) => "investiga a fondo el mar", Some(Kind::Glass) => "hazlo sin errores", Some(Kind::Corn) => "noche de pelis con palomitas", None => "" };
            if more != "send" { room.fields.text.update(cx, |f, cx| { f.set_value(words, window, cx); f.focus(window, cx); }); room.parts.typing.scene.reset(words); room.parts.typing.scene.force(kind); }
            else { scene::leaves(room, cx); room.fields.text.update(cx, |f, cx| f.set_value("", window, cx)); }
        }
        "rage" => {
            let words = rest.replace("\\n", "\n");
            room.fields.text.update(cx, |f, cx| { f.set_value(words.clone(), window, cx); f.focus(window, cx); });
            room.parts.typing.rage.trigger_for_puppet(&words);
        }
        // Inline ghost prompt suggestion inside the composer: `prompts <text>` or `prompts clear`.
        "prompts" => if let Some(id) = room.chat.clone() {
            let last_id = room.desk.read(|s| s.chat(&id).and_then(|c| c.items.last()).map(|i| i.id.clone())).unwrap_or_default();
            if rest == "clear" || rest.is_empty() {
                room.desk.dismiss_prompts(&id);
            } else {
                room.desk.set_prompt(&id, last_id, Some(rest.to_owned()));
            }
        }
        _ => return false,
    }
    true
}
