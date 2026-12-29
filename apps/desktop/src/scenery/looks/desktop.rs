//! AppKit only targets the visible Space of each screen. Follow Space changes until stopped or Bruh quits.
mod paper;

use super::{Kept, Look, engraving, hsla, ink_bytes};
use block2::RcBlock;
use futures::{StreamExt, channel::mpsc::{UnboundedSender, unbounded}};
use gpui::{prelude::*, *};
use objc2::{MainThreadMarker, rc::Retained, runtime::{AnyObject, NSObjectProtocol, ProtocolObject}};
use objc2_app_kit::{NSScreen, NSWorkspace, NSWorkspaceActiveSpaceDidChangeNotification};
use objc2_foundation::{NSDictionary, NSNotification, NSURL};
use paper::{Files, Mate, Paper};
use std::{cell::RefCell, ptr::NonNull, rc::Rc};

pub(super) enum State {
    Idle,
    Preparing,
    Following { files: Rc<RefCell<Files>>, _observer: Observer, _changes: Task<()> },
}
impl Global for State {}

pub(super) struct Observer(Retained<ProtocolObject<dyn NSObjectProtocol>>);
impl Drop for Observer {
    fn drop(&mut self) {
        // SAFETY: this is the token returned by this workspace's notification center.
        unsafe { NSWorkspace::sharedWorkspace().notificationCenter().removeObserver(AsRef::<AnyObject>::as_ref(&*self.0)) }
    }
}

fn pixels(screen: &NSScreen) -> paper::Size {
    let size = screen.frame().size;
    let scale = screen.backingScaleFactor();
    let (w, h) = (size.width * scale, size.height * scale);
    // Bound the offscreen textures even for scaled or very wide virtual displays.
    let factor = (6144.0 / w.max(h)).min(1.0);
    ((w * factor).round().max(1.) as u32, (h * factor).round().max(1.) as u32)
}

/// How many pixels a point has in the picture of a screen.
fn side(screen: &NSScreen) -> u32 { (pixels(screen).0 as f64 / screen.frame().size.width.max(1.0)).round().max(1.0) as u32 }

/// The picture on a screen. A script has desktops of its own: it never reads or changes the user's.
fn shown(screen: &NSScreen, at: usize, scripted: bool) -> Option<std::path::PathBuf> {
    if scripted { return PRETENDED.lock().unwrap().get(&at).cloned(); }
    NSWorkspace::sharedWorkspace().desktopImageURLForScreen(screen)?.to_file_path()
}
static PRETENDED: std::sync::Mutex<std::collections::BTreeMap<usize, std::path::PathBuf>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
fn put(screen: &NSScreen, at: usize, file: &std::path::Path, scripted: bool) -> Result<(), String> {
    if shown(screen, at, scripted).as_deref() == Some(file) { return Ok(()); }
    let url = NSURL::from_file_path(file).ok_or(t!("No se pudo preparar el fondo."))?;
    if scripted {
        if url.to_file_path().as_deref() != Some(file) || !file.is_file() { return Err(t!("No se pudo preparar el fondo.").into()); }
        eprintln!("wallpaper: {:?} {}", pixels(screen), file.display());
        PRETENDED.lock().unwrap().insert(at, file.to_owned());
        return Ok(());
    }
    // SAFETY: no scaling overrides. AppKit receives a file URL and an empty options dictionary.
    unsafe { NSWorkspace::sharedWorkspace().setDesktopImageURL_forScreen_options_error(&url, screen, &NSDictionary::new()) }.map_err(|e| e.localizedDescription().to_string())
}
fn screens() -> Retained<objc2_foundation::NSArray<NSScreen>> { NSScreen::screens(MainThreadMarker::new().expect("AppKit runs on the main thread")) }

fn apply(files: &Files, dark: bool, scripted: bool) -> Result<(), String> {
    let screens = screens();
    let mut failure = None;
    if screens.is_empty() { return Err(t!("No se detectó ninguna pantalla.").into()); }
    for (at, screen) in screens.iter().enumerate() {
        let Some(two) = files.get(&pixels(&screen)) else {
            failure = Some(t!("Cambió la resolución de una pantalla. Vuelve a aplicar el fondo.").to_owned());
            continue;
        };
        if let Err(why) = put(&screen, at, &two[dark as usize], scripted) { failure = Some(why); }
    }
    failure.map_or(Ok(()), Err)
}

/// Puts on each screen the picture of the look there is now, if what it has is one of Bruh's. Tells of those it knows no other of.
fn match_look(dark: bool, scripted: bool) -> Vec<std::path::PathBuf> {
    let mut alone = Vec::new();
    for (at, screen) in screens().iter().enumerate() {
        let Some(file) = shown(&screen, at, scripted) else { continue };
        match paper::mate(&file) {
            Mate::Known(two) => if let Err(why) = put(&screen, at, &two[dark as usize], scripted) { eprintln!("fondo del Mac: {why}"); },
            Mate::Unknown => alone.push(file),
            Mate::Foreign => {}
        }
    }
    alone
}
/// Makes the two of a picture from before they went by pairs.
fn pair_up(file: &std::path::Path) -> Result<(), String> {
    let Some(paper) = Paper::of(file) else { return Ok(()) };
    let size = image::image_dimensions(file).map_err(|e| e.to_string())?;
    paper.prepare(vec![(size, 2)])?.values().try_for_each(|two| paper::note(two, Some(file)))
}
/// From the start of Bruh to its end: when it goes from light to dark, or back, the wallpaper it put goes with it. A desktop that is
/// not in sight cannot be changed, so each one is put right when it is visited.
pub(in crate::scenery) fn watch(cx: &mut App) {
    super::super::kept(cx);
    let scripted = crate::notch::scripted();
    let (tell, mut told) = unbounded::<()>();
    let observer = visited(tell.clone());
    let mut was = cx.global::<Kept>().dark;
    cx.observe_global::<Kept>(move |cx| { let dark = cx.global::<Kept>().dark; if std::mem::replace(&mut was, dark) != dark { let _ = tell.unbounded_send(()); } }).detach();
    cx.spawn(async move |cx| {
        let _observer = observer;
        // Until the first window is drawn nobody has asked the system which look it is.
        cx.background_executor().timer(std::time::Duration::from_secs(3)).await;
        let mut tried = std::collections::HashSet::new();
        loop {
            while told.try_recv().is_ok() {}
            let look = |cx: &mut App| cx.global::<Kept>().dark;
            let dark = cx.update(look);
            let alone = cx.update(|_| match_look(dark, scripted)).into_iter().filter(|f| tried.insert(f.clone())).collect::<Vec<_>>();
            if !alone.is_empty() {
                cx.background_executor().spawn(async move { for file in alone { if let Err(why) = pair_up(&file) { eprintln!("fondo del Mac: {why}"); } } }).await;
                let dark = cx.update(look);
                cx.update(|_| match_look(dark, scripted));
            }
            if told.next().await.is_none() { return; }
        }
    }).detach();
}

/// When the grain of the background there is on the Mac changes, its picture is made again, once the hand rests.
pub(in crate::scenery) fn follow_grain(cx: &mut App) {
    super::super::kept(cx);
    let scripted = crate::notch::scripted();
    let (tell, mut told) = unbounded::<()>();
    let mut was = cx.global::<Kept>().choice.grain;
    cx.observe_global::<Kept>(move |cx| { let now = cx.global::<Kept>().choice.grain; if std::mem::replace(&mut was, now) != now { let _ = tell.unbounded_send(()); } }).detach();
    cx.spawn(async move |cx| {
        while told.next().await.is_some() {
            loop {
                cx.background_executor().timer(std::time::Duration::from_millis(600)).await;
                let mut more = false;
                while told.try_recv().is_ok() { more = true; }
                if !more { break; }
            }
            let (paper, ours) = cx.update(|cx| {
                let paper = chosen(cx);
                let ours: Vec<_> = screens().iter().enumerate().filter_map(|(at, screen)| {
                    let file = shown(&screen, at, scripted).filter(|f| paper::key(f) == Some(paper.choice.backdrop.key()))?;
                    let Mate::Known(two) = paper::mate(&file) else { return None };
                    Some((pixels(&screen), side(&screen), two))
                }).collect();
                (paper, ours)
            });
            if ours.is_empty() || crate::scenery::grain::strength(paper.choice.backdrop, paper.choice.grain).is_none() { continue; }
            let made = cx.background_executor().spawn(async move {
                let files = paper.prepare(ours.iter().map(|(size, side, _)| (*size, *side)).collect())?;
                for (size, _, old) in &ours { if let Some(new) = files.get(size) { paper::replace(old, new)?; } }
                Ok::<_, String>(files)
            }).await;
            cx.update(|cx| match made {
                Ok(files) => {
                    if let Some(State::Following { files: kept, .. }) = cx.try_global::<State>() { kept.borrow_mut().extend(files); }
                    match_look(cx.global::<Kept>().dark, scripted);
                }
                Err(why) => eprintln!("fondo del Mac: {why}"),
            });
        }
    }).detach();
}

fn failed(window: &mut Window, cx: &mut App, why: &str) {
    cx.set_global(State::Idle);
    let _ = window.prompt(PromptLevel::Warning, t!("No se pudo aplicar el fondo a todas las pantallas."), Some(why), &[t!("Entendido")], cx);
}

/// Tells each time another Space comes into sight, until it is let go.
fn visited(tell: UnboundedSender<()>) -> Observer {
    let block = RcBlock::new(move |_: NonNull<NSNotification>| { let _ = tell.unbounded_send(()); });
    // SAFETY: callbacks only send an event. All access to screens and UI stays on the main thread.
    Observer(unsafe { NSWorkspace::sharedWorkspace().notificationCenter()
        .addObserverForName_object_queue_usingBlock(Some(NSWorkspaceActiveSpaceDidChangeNotification), None, None, &block) })
}

fn follow(files: Files, scripted: bool, window: &mut Window, cx: &mut App) {
    let (sender, mut changes) = unbounded();
    let observer = visited(sender);
    let handle = window.window_handle();
    let files = Rc::new(RefCell::new(files));
    let kept = files.clone();
    let task = cx.spawn(async move |cx| {
        while changes.next().await.is_some() {
            if let Err(why) = cx.update(|cx| apply(&kept.borrow(), cx.global::<Kept>().dark, scripted)) {
                cx.update(|cx| {
                    cx.set_global(State::Idle);
                    let _ = handle.update(cx, |_, window, cx| failed(window, cx, &why));
                });
                break;
            }
        }
    });
    cx.set_global(State::Following { files, _observer: observer, _changes: task });
}

/// The ink of the text over what is chosen, by day or by night: an engraving is drawn with it.
fn ink_of(choice: super::Choice, dark: bool, cx: &App) -> [u8; 3] {
    let mut look = Look::of(cx);
    look.ink = hsla(if dark { 0xECECEC } else { 0x1B1B1B });
    super::super::tone(&mut look, choice.backdrop, dark, choice.solid);
    ink_bytes(look.ink)
}

/// What there is chosen, to be made into a picture.
fn chosen(cx: &App) -> Paper {
    let choice = cx.global::<Kept>().choice;
    Paper { choice, print: choice.land(engraving::feast::today()), inks: [false, true].map(|dark| ink_of(choice, dark, cx)) }
}

fn request(window: &mut Window, cx: &mut App) {
    match cx.try_global::<State>() {
        Some(State::Preparing) => return,
        Some(State::Following { .. }) => { cx.set_global(State::Idle); return; }
        _ => {}
    }
    let paper = chosen(cx);
    let screens = screens().iter().map(|s| (pixels(&s), side(&s))).collect();
    let title = tf!("¿Usar «{name}» como fondo del Mac?", name = paper.name());
    let scripted = crate::notch::scripted();
    let answer = (!scripted).then(|| window.prompt(PromptLevel::Info, &title,
        Some(t!("Se pondrá en todas las pantallas y cambiará entre claro y oscuro con Bruh mientras esté abierto. Visita cada escritorio para aplicarlo allí. Puedes detenerlo aquí; los fondos ya puestos se conservan.")),
        &[PromptButton::ok(t!("Aplicar fondo")), PromptButton::cancel(t!("Cancelar"))], cx));
    let handle = window.window_handle();
    cx.set_global(State::Preparing);
    cx.spawn(async move |cx| {
        if let Some(answer) = answer {
            if answer.await != Ok(0) { cx.update(|cx| cx.set_global(State::Idle)); return; }
        }
        let result = cx.background_executor().spawn(async move { paper.prepare(screens) }).await;
        cx.update(|cx| {
            cx.set_global(State::Idle);
            let _ = handle.update(cx, |_, window, cx| match result.and_then(|files| apply(&files, cx.global::<Kept>().dark, scripted).map(|_| files)) {
                Ok(files) => follow(files, scripted, window, cx),
                Err(why) => failed(window, cx, &why),
            });
        });
    }).detach();
}

/// To say from a script what there is on the first screen.
#[cfg(feature = "puppet")]
pub(in crate::scenery) fn pretend(file: &str) { PRETENDED.lock().unwrap().insert(0, file.into()); }

pub(super) fn button(cx: &App) -> impl IntoElement {
    let (label, busy) = match cx.try_global::<State>() {
        Some(State::Preparing) => (t!("Preparando…"), true),
        Some(State::Following { .. }) => (t!("Detener en el Mac"), false),
        _ => (t!("Usar en el Mac"), false),
    };
    let dark = cx.global::<Kept>().dark;
    let ink = hsla(if dark { 0xF7F7F7 } else { 0x1B1B1B });
    let paper = hsla(if dark { 0x242424 } else { 0xFFFFFF });
    div().id("mac-wallpaper").flex_none().flex().items_center().gap(px(7.0)).h(px(34.0)).px(px(12.0))
        .rounded(px(10.0)).text_color(ink).text_size(px(12.5)).font_weight(FontWeight::MEDIUM)
        .bg(paper.opacity(0.93)).border_1().border_color(ink.opacity(0.10)).aria_label(label)
        .when(!busy, |d| d.focusable().tab_stop(true).focus_visible(move |s| s.border_color(ink))
            .cursor_pointer().hover(move |s| s.bg(paper)).active(move |s| s.bg(paper.opacity(0.82)))
            .on_click(|_, window, cx| request(window, cx)))
        .child(crate::look::glyph("monitor", 16.0, ink)).child(label)
}
