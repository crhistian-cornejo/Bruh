//! Only to try the browser from a script: the pointer and the keys go to the page as the system would send them, because in its design
//! mode only what a person does counts, and the photo has the page in its place, which the window alone does not.
use super::{outbox, tools};
use crate::room::Room;
use bruh_core::door::Part;
use gpui::*;
use std::time::Duration;

/// `web-design on`, `web-wide 390`, `web-tap 120 300` (in px of the page), `web-at .title`, `web-move .title`, `web-key escape`,
/// `web-type words`, `web-undo 1 color`, `web-send`, `web-shot /file.png`, `web-tool web_look {"width":390}`.
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let two = || { let mut n = rest.split_whitespace().filter_map(|v| v.parse::<f64>().ok()); Some((n.next()?, n.next()?)) };
    match what {
        "web-design" => room.web.design(rest != "off"),
        "web-wide" => room.web.wide = rest.parse().ok(),
        "web-reload" => room.web.reload(),
        "web-back" => room.web.step(false),
        // A page that is covered draws nothing: for the photos it goes on drawing.
        #[cfg(target_os = "macos")]
        "web-awake" => if let Some(view) = &room.web.view {
            use wry::WebViewExtMacOS;
            // SAFETY: a switch of the view of the page, asked for before it is used.
            unsafe { let web = view.webview(); if objc2::msg_send![&*web, respondsToSelector: objc2::sel!(_setWindowOcclusionDetectionEnabled:)] { let _: () = objc2::msg_send![&*web, _setWindowOcclusionDetectionEnabled: false]; let _: () = objc2::msg_send![&*web, setHidden: true]; let _: () = objc2::msg_send![&*web, setHidden: false]; } else { eprintln!("se dormirá tapada") } }
            // The window too: covered, it draws nothing, and the page is never told how it is dressed.
            cx.spawn_in(window, async move |_, cx| while cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(cx); }).is_ok() { cx.background_executor().timer(Duration::from_millis(100)).await; }).detach();
        },
        "web-point" => { let done = room.web.point(rest.parse().unwrap_or(0), window); room.say(done, cx); }
        "web-menu" => outbox::order(room, window, cx),
        "web-undo" => { if let Some((n, prop)) = rest.split_once(' ') { room.web.notes.undo(n.parse().unwrap_or(0), prop); } else { room.web.notes.undo_all(); } room.web.show(None); }
        "web-resolve" => { room.web.notes.resolve(rest.parse().unwrap_or(0), true); room.web.show(None); }
        "web-send" => { let all = room.web.notes.waiting(); outbox::send(room, all, window, cx) }
        // What would be sent, without a model that answers.
        "web-words" => { let all = room.web.notes.waiting(); eprintln!("mensaje:\n{}", room.web.notes.request(&all)); }
        "web-field" => { let all = room.web.notes.waiting(); if !all.is_empty() { outbox::leave(room, window, cx); } }
        "web-launch" => super::launch::order(room, rest.parse().unwrap_or(0), window, cx),
        "web-notes" => eprintln!("notas: {:#?}\nen {} · diseño {}", room.web.notes.listed(&room.web.here()), room.web.here(), room.web.designing),
        "web-tap" => if let Some(at) = two() { press(room, at, true) },
        "web-hover" => if let Some(at) = two() { press(room, at, false) },
        // `web-pin .title`: the pointer goes to the sign of its note, at its corner; `web-press .title` presses it.
        "web-at" | "web-move" | "web-pin" | "web-press" => {
            let place = if what.starts_with("web-p") { "Math.min(r.right, innerWidth - 14) + ' ' + r.top" } else { "(r.left + r.width / 2) + ' ' + (r.top + Math.min(r.height / 2, 200))" };
            let said = room.web.ask(&format!("(e => {{ const r = e.getBoundingClientRect(); return {place} }})(document.querySelector({}))", serde_json::json!(rest)));
            let tap = matches!(what, "web-at" | "web-press");
            cx.spawn(async move |this, cx| {
                let Ok(Ok(at)) = said.await else { return eprintln!("eso no está en la página") };
                let n: Vec<f64> = at.split(' ').filter_map(|v| v.parse().ok()).collect();
                if let [x, y] = n[..] { let _ = this.update(cx, |room, _| press(room, (x, y), tap)); }
            }).detach();
        }
        "web-key" => key(room, rest),
        "web-type" => type_in(room, rest),
        "web-ask" => { let said = room.web.ask(rest); cx.spawn(async move |_, _| eprintln!("dice {:?}", said.await)).detach(); }
        "web-tool" => {
            let (tool, input) = rest.split_once(' ').unwrap_or((rest, "{}"));
            let (tool, input) = (tool.to_owned(), serde_json::from_str(input).unwrap_or_default());
            // Of the one in front now, also when another comes while it answers.
            let chat = room.chat.clone().unwrap_or_default();
            cx.spawn_in(window, async move |this, cx| {
                match tools::answer(&this, cx, &chat, &tool, &input).await {
                    Err(why) => eprintln!("{tool} {input}: error: {why}"),
                    Ok(all) => for part in all { match part {
                        Part::Text(said) => eprintln!("{tool} {input}: {said}"),
                        Part::Jpeg(data) | Part::Png(data) => {
                            use base64::{Engine as _, engine::general_purpose::STANDARD};
                            let to = std::env::temp_dir().join(format!("{tool}-{}.jpg", input["width"]));
                            let _ = std::fs::write(&to, STANDARD.decode(data).unwrap_or_default());
                            eprintln!("{tool} {input}: foto {}", to.display());
                        }
                    } },
                }
            }).detach();
        }
        "web-shot" => shot(room, rest.to_owned(), window, cx),
        // `go Título`: that conversation or group, as when it is pressed in the bar.
        "go" => { let id = room.desk.read(|s| s.chats.iter().find(|c| c.title == rest).map(|c| c.id.clone())); if id.is_none() { eprintln!("no hay «{rest}»"); } room.show(id, window, cx); crate::stage::open(room, crate::stage::Page::Chat, window, cx); }
        // `own nombre`: what the one in front has beside it, to know that nothing of another is there.
        "own" => { let pages = room.web.all_mut().filter(|w| w.opened()).count(); let tabs = &room.parts.terminal.tabs; eprintln!("al lado de {rest}: {:?} · web «{}» · {} terminales {:?} · {} páginas en total", room.side, room.web.address, tabs.all.len(), tabs.now().folder.as_ref().and_then(|f| f.file_name()), pages); }
        _ => return false,
    }
    true
}

/// The window as it is drawn, with the page over it where it is.
fn shot(room: &mut Room, to: String, window: &mut Window, cx: &mut Context<Room>) {
    let wide = f32::from(window.viewport_size().width);
    cx.spawn_in(window, async move |this, cx| {
        for _ in 0..3 { let _ = cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(cx); }); cx.background_executor().timer(Duration::from_millis(120)).await; }
        let Ok(Ok(drawn)) = cx.update(|window, _| window.render_to_image()) else { return eprintln!("sin foto") };
        // Behind the window is the glass of the system, which is not in the picture: a plain ground, as over a quiet desktop.
        let Ok(ground) = cx.update(|_, cx| { let c: Rgba = crate::look::Look::of(cx).paper.into(); image::Rgba([(c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8, 255]) }) else { return };
        let mut whole = image::RgbaImage::from_pixel(drawn.width(), drawn.height(), ground);
        image::imageops::overlay(&mut whole, &drawn, 0, 0);
        let _ = this.update(cx, |room, _| {
            let (Some(view), Some((at, _, asked)), true) = (&room.web.view, room.web.bounds, room.web.shown) else { let _ = whole.save(&to); return eprintln!("foto {to}, sin página a la vista") };
            let (at, _) = super::fit(at, asked);
            let dense = whole.width() as f32 / wide;
            let put = move |v: Pixels| (f32::from(v) * dense).round();
            crate::canvas::picture(view, f32::from(at.size.width) as f64, move |png| {
                let mut whole = whole.clone();
                if let Some(page) = png.and_then(|p| image::load_from_memory(&p).ok()) {
                    let page = page.resize_exact(put(at.size.width) as u32, put(at.size.height) as u32, image::imageops::FilterType::Lanczos3).into_rgba8();
                    image::imageops::overlay(&mut whole, &page, put(at.origin.x) as i64, put(at.origin.y) as i64);
                }
                let _ = whole.save(&to);
                eprintln!("foto {to}");
            });
        });
    }).detach();
    let _ = room;
}

/// The pointer goes there, and presses. In px of the page.
#[cfg(target_os = "macos")]
fn press(room: &Room, at: (f64, f64), tap: bool) {
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    use objc2_foundation::{NSPoint, NSRect};
    use wry::WebViewExtMacOS;
    let Some(view) = &room.web.view else { return };
    let (web, window) = (view.webview(), view.ns_window());
    let zoom = (crate::zoom::now() * room.web.scale) as f64;
    // SAFETY: events made here, given to the view of the page on the thread that draws, with the types AppKit has for them.
    unsafe {
        let bounds: NSRect = msg_send![&*web, bounds];
        let flipped: bool = msg_send![&*web, isFlipped];
        let y = if flipped { at.1 * zoom } else { bounds.size.height - at.1 * zoom };
        let place: NSPoint = msg_send![&*web, convertPoint: NSPoint::new(at.0 * zoom, y), toView: std::ptr::null::<AnyObject>()];
        let number: isize = msg_send![&*window, windowNumber];
        let event = |kind: usize, clicks: isize| -> Retained<AnyObject> { msg_send![class!(NSEvent), mouseEventWithType: kind, location: place, modifierFlags: 0usize, timestamp: std::time::SystemTime::UNIX_EPOCH.elapsed().map_or(0.0, |d| d.as_secs_f64() % 1e6), windowNumber: number, context: std::ptr::null::<AnyObject>(), eventNumber: 0isize, clickCount: clicks, pressure: 1.0f32] };
        // A window that is not in front hears nothing of a pointer that only passes. With the button down it does, and to the page it moves the same.
        let _: () = msg_send![&*web, mouseDragged: &*event(6, 0)];
        if tap {
            let _: () = msg_send![&*web, mouseDown: &*event(1, 1)];
            let _: () = msg_send![&*web, mouseUp: &*event(2, 1)];
        }
    }
}
#[cfg(not(target_os = "macos"))]
fn press(_: &Room, _: (f64, f64), _: bool) { eprintln!("solo en el Mac"); }

/// `escape`, `up`, `down`, `enter`, `tab`, or a letter with ⌘ as `cmd-a`.
#[cfg(target_os = "macos")]
fn key(room: &Room, name: &str) {
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    use objc2_foundation::{NSPoint, NSString};
    use wry::WebViewExtMacOS;
    let Some(view) = &room.web.view else { return };
    let (web, window) = (view.webview(), view.ns_window());
    let (words, code, flags) = match name { "escape" => ("\u{1b}", 53u16, 0usize), "up" => ("\u{f700}", 126, 1 << 23), "down" => ("\u{f701}", 125, 1 << 23), "enter" => ("\r", 36, 0), "cmd-enter" => ("\r", 36, 1 << 20), "tab" => ("\t", 48, 0), "cmd-a" => ("a", 0, 1 << 20), "shift-up" => ("\u{f700}", 126, 1 << 23 | 1 << 17), _ => return eprintln!("no conozco esa tecla") };
    let words = NSString::from_str(words);
    // SAFETY: as in `press`.
    unsafe {
        if name == "cmd-a" { let _: () = msg_send![&*web, selectAll: std::ptr::null::<AnyObject>()]; return; }
        let number: isize = msg_send![&*window, windowNumber];
        for kind in [10usize, 11] {
            let event: Retained<AnyObject> = msg_send![class!(NSEvent), keyEventWithType: kind, location: NSPoint::new(0.0, 0.0), modifierFlags: flags, timestamp: 0.0f64, windowNumber: number, context: std::ptr::null::<AnyObject>(), characters: &*words, charactersIgnoringModifiers: &*words, isARepeat: false, keyCode: code];
            if kind == 10 { let _: () = msg_send![&*web, keyDown: &*event]; } else { let _: () = msg_send![&*web, keyUp: &*event]; }
        }
    }
}
#[cfg(not(target_os = "macos"))]
fn key(_: &Room, _: &str) { eprintln!("solo en el Mac"); }

/// Written where the caret of the page is.
#[cfg(target_os = "macos")]
fn type_in(room: &Room, words: &str) {
    use objc2::msg_send;
    use objc2_foundation::{NSNotFound, NSRange, NSString};
    use wry::WebViewExtMacOS;
    let Some(view) = &room.web.view else { return };
    let words = NSString::from_str(words);
    // SAFETY: the method of `NSTextInputClient`, which the view of the page has.
    unsafe { let _: () = msg_send![&*view.webview(), insertText: &*words, replacementRange: NSRange::new(NSNotFound as usize, 0)]; }
}
#[cfg(not(target_os = "macos"))]
fn type_in(_: &Room, _: &str) { eprintln!("solo en el Mac"); }
