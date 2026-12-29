//! The simulator of iOS (`Sources/Simulator/`): the devices of the user's Xcode, the screen of one of them, live, and what is done to it.
//! It is only on a Mac.
use super::{Failure, Work, work};
use crate::room::{Room, Side};
use bruh_core::simulator::{Device, Project, State as Power};
use bruh_system::simulator::{Link, Screen, Trouble};
use gpui::*;
use std::{collections::{HashMap, HashSet}, path::PathBuf, sync::{Arc, atomic::AtomicI32}};

#[derive(Default, PartialEq, Debug)]
pub enum Phase { #[default] Asleep, Looking, Ready, Trouble(Trouble) }
/// What is kept from one time to the next.
#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Kept { pub device: Option<String>, pub schemes: HashMap<String, String>, pub seen: Vec<Seen> }
/// A device as it was the last time, to show it while Xcode's service starts.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Seen { pub id: String, pub name: String, pub system: String }

/// Xcode's simulator view composited beneath GPUI via `NativeView`, so popovers and menus draw directly on top of it.
/// `native` stays before `screen` so GPUI detaches its container before `Screen::drop` disconnects from CoreSimulator.
pub struct Mounted {
    pub id: String,
    pub native: NativeView,
    pub screen: Screen,
}

/// What this part keeps in the window. It outlives the panel, so an app open in the device stays open with the panel closed.
#[derive(Default)]
pub struct State {
    pub phase: Phase,
    pub link: Option<Link>,
    pub devices: Vec<Device>,
    pub chosen: Option<String>,
    pub work: Option<Work>,
    pub failure: Option<Failure>,
    /// How each device is held, in degrees to its left.
    pub held: HashMap<String, i32>,
    pub project: Option<Project>,
    pub schemes: Vec<String>,
    /// The folder whose project was looked for.
    pub followed: Option<Option<PathBuf>>,
    pub kept: Kept,
    /// The ones that Bruh turned on. They are turned off with him.
    pub ours: HashSet<String>,
    /// The tool that can be stopped, and which run it is: what comes from a stopped one is not heard.
    pub pid: Arc<AtomicI32>,
    pub job: u64,
    /// The view of Xcode composited beneath GPUI, and of which device.
    pub screen: Option<Mounted>,
    /// Last measured stage area in GPUI logical pixels.
    pub room: Size<Pixels>,
    pub tries: u32,
    pub trying: bool,
    /// A phone is being made.
    pub making: bool,
}
impl State {
    pub fn device(&self) -> Option<&Device> { self.devices.iter().find(|d| Some(&d.id) == self.chosen.as_ref()) }
    pub fn on(&self) -> bool { self.device().is_some_and(|d| d.state == Power::On) }
    pub fn degrees(&self) -> i32 { self.chosen.as_ref().and_then(|c| self.held.get(c)).copied().unwrap_or(0) }
    pub fn scheme(&self) -> Option<String> {
        let p = self.project.as_ref()?;
        bruh_core::simulator::pick_scheme(&self.schemes, p, self.kept.schemes.get(&*p.file.to_string_lossy()).map(String::as_str))
    }
}

/// Once, with the window just made.
pub(super) fn start(room: &mut Room, _: &mut Window, cx: &mut Context<Room>) {
    room.parts.simulator.ios.kept = std::fs::read(room.desk.home.join("simulador.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    work::recall(&mut room.parts.simulator.ios);
    cx.on_app_quit(|room, _| { work::close(room); async {} }).detach();
}
/// Whether the simulator panel is actively mounted in the main window.
/// Because `NativeView` composites beneath GPUI's Metal layer, menus (`+`, Running, device picker) and popovers paint
/// directly over the live simulator without needing to hide it.
fn seen(room: &Room) -> bool {
    room.side == Some(Side::Simulator)
        && room.parts.stage.roomy()
        && room.parts.stage.lay.is_none()
        && !room.parts.sides.hides_room()
        && room.parts.simulator.drawn(super::Family::Ios)
}
/// With every frame the screen cleans up when leaving the panel, and the project follows the folder of the chat.
pub(super) fn over(room: &mut Room, folder: Option<PathBuf>, cx: &mut Context<Room>) {
    if room.side != Some(Side::Simulator) { (room.parts.simulator.ios.screen, room.parts.simulator.ios.followed) = (None, None); return; }
    // The project is known even with the other phone in sight: from there it can be opened in both.
    if !room.parts.simulator.shows(super::Family::Ios) { room.parts.simulator.ios.screen = None; return work::follow(room, folder, cx); }
    if !room.parts.simulator.ios.on() { room.parts.simulator.ios.screen = None; }
    work::follow(room, folder, cx);
}
pub fn hide(_room: &mut Room) {}
/// Returns the composited `NativeView` element sized to the fitted iPhone bezel, creating and connecting it on first draw.
pub(super) fn view(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if !seen(room) { return None; }
    let bg: Hsla = if crate::scenery::covers(cx) {
        crate::look::Look::of(cx).sheet
    } else {
        // Match `panel.rs`'s `sheet.opacity(0.9)` composited over `scenery::ground(cx)` so the 4 bezel corners blend seamlessly.
        let under: Rgba = crate::scenery::ground(cx).into();
        let over: Rgba = crate::look::Look::of(cx).sheet.opacity(0.9).into();
        let a = over.a + under.a * (1.0 - over.a);
        let mix = |o: f32, u: f32| if a > 0.001 { (o * over.a + u * under.a * (1.0 - over.a)) / a } else { 0.0 };
        Rgba { r: mix(over.r, under.r), g: mix(over.g, under.g), b: mix(over.b, under.b), a }.into()
    };
    let s = &mut room.parts.simulator.ios;
    let Some(id) = s.device().filter(|d| d.state == Power::On).map(|d| d.id.clone()) else { (s.screen, s.tries) = (None, 0); return None };
    if s.screen.as_ref().is_some_and(|m| m.id != id) { (s.screen, s.tries) = (None, 0); }
    if s.screen.is_none() && !s.trying {
        // A device that has just been turned on takes a moment to have a screen.
        match s.link.as_ref().and_then(|l| l.screen(&id)) {
            Some(screen) => {
                // SAFETY: `screen.raw_view()` is a live, unattached host `NSView` owned by `screen` on the main thread.
                if let Ok(native) = unsafe { NativeView::new(screen.raw_view(), window, cx) } {
                    s.screen = Some(Mounted { id, native, screen });
                }
            }
            // Often at first, so the picture does not wait, and then calmly: twenty seconds in all.
            None if s.tries < 54 => {
                let wait = if s.tries < 20 { 150 } else { 500 };
                (s.tries, s.trying) = (s.tries + 1, true);
                cx.spawn(async move |room, cx| {
                    cx.background_executor().timer(std::time::Duration::from_millis(wait)).await;
                    let _ = room.update(cx, |room, cx| { room.parts.simulator.ios.trying = false; cx.notify(); });
                }).detach();
            }
            None => {}
        }
    }
    let degrees = s.degrees();
    let room_size = s.room;
    let mounted = s.screen.as_mut()?;
    let rgba: Rgba = bg.into();
    mounted.screen.set_background(rgba.r, rgba.g, rgba.b, rgba.a);
    mounted.native.set_background(bg, cx);
    mounted.screen.turn(degrees);
    let zoom = crate::zoom::now() as f64;
    let (w_pts, h_pts) = mounted.screen.fit(f32::from(room_size.width) as f64 * zoom, f32::from(room_size.height) as f64 * zoom)?;
    let (w, h) = (px((w_pts / zoom) as f32), px((h_pts / zoom) as f32));
    Some(div().w(w).h(h).child(mounted.native.clone()).into_any_element())
}
#[cfg(feature = "puppet")]
fn view_of(window: &Window) -> Option<*mut std::ffi::c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw() else { return None };
    Some(handle.ns_view.as_ptr())
}

#[cfg(feature = "puppet")]
pub(super) fn order(room: &mut Room, word: &str, more: &str, window: &mut Window) {
    match word {
        "say" => {
            let s = &room.parts.simulator.ios;
            eprintln!("simulador: {:?}, {} dispositivos, elegido {:?}, proyecto {:?}", s.phase, s.devices.len(), s.device().map(|d| format!("{} {} {:?}", d.name, d.system, d.state)), s.project.as_ref().map(|p| p.name()));
        }
        // Makes a view of Xcode with no device and turns it, to know that its functions answer as they are called.
        "probe" => {
            let s = &room.parts.simulator.ios;
            if let Some(mut screen) = s.link.as_ref().and_then(Link::blank) {
                if let Some(parent) = view_of(window) { unsafe { screen.attach(parent) }; }
                screen.turn(90);
                eprintln!("simulador: vista de Xcode creada, girada {}°, tamaño a escala 1 = {:?}", screen.turned(), screen.size(1.0));
                screen.turn(0);
                eprintln!("simulador: y de vuelta {}°", screen.turned());
            } else { eprintln!("simulador: sin vista"); }
        }
        // The screen and the hand of the chosen device, without turning it on or pressing anything.
        "reach" => {
            let s = &room.parts.simulator.ios;
            if let (Some(link), Some(id)) = (s.link.as_ref(), s.chosen.clone()) {
                eprintln!("simulador: pantalla {}, botones {}", link.screen(&id).is_some(), link.hand(&id).is_some());
            }
        }
        "fail" => room.parts.simulator.ios.failure = Some(Failure { title: "«Demo» no compila".into(), lines: vec!["Sources/App.swift:12:9: error: cannot find 'saluda' in scope".into(), "Sources/App.swift:20:1: error: expected '}' in struct".into()] }),
        "work" => room.parts.simulator.ios.work = (!more.is_empty()).then(|| Work::Building(more.into())),
        "trouble" => room.parts.simulator.ios.phase = Phase::Trouble(match more { "xcode" => Trouble::NoXcode, "setup" => Trouble::Setup, "changed" => Trouble::Changed, _ => Trouble::Service(String::new()) }),
        _ => {}
    }
}
