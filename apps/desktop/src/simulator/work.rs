//! What is done to the simulator (`Sources/Simulator/Simulator.swift`): its devices, its buttons and the apps that go in. Every tool of
//! Xcode runs in a thread of its own.
use super::{Failure, Work, ios::{Phase, Seen, State}};
use crate::room::Room;
use bruh_core::simulator::{self as core, Device, State as Power};
use bruh_system::simulator::{self as system, Button, CONTROL, Link, Trouble};
use futures::{StreamExt, channel::{mpsc, oneshot}};
use gpui::*;
use std::{path::{Path, PathBuf}, time::Duration};

/// Asks Xcode for its service the first time, or again after a trouble.
pub fn open(room: &mut Room, cx: &mut Context<Room>) {
    let s = &mut room.parts.simulator.ios;
    if s.phase == Phase::Looking || s.link.is_some() { return; }
    s.phase = Phase::Looking;
    apart(cx, Link::new, linked);
}
/// Something that waits, in a thread of its own; what it gives comes back to the window.
fn apart<T: Send + 'static>(cx: &mut Context<Room>, work: impl FnOnce() -> T + Send + 'static, then: impl FnOnce(&mut Room, T, &mut Context<Room>) + 'static) {
    let (send, hear) = oneshot::channel();
    std::thread::spawn(move || { let _ = send.send(work()); });
    cx.spawn(async move |room, cx| { if let Ok(found) = hear.await { let _ = room.update(cx, |room, cx| { then(room, found, cx); cx.notify(); }); } }).detach();
}
/// The devices of the last time, all as turned off until Xcode says how they are.
pub fn recall(s: &mut State) {
    s.devices = s.kept.seen.iter().map(|d| Device { id: d.id.clone(), name: d.name.clone(), system: d.system.clone(), state: Power::Off }).collect();
    s.chosen = core::pick(&s.devices, s.kept.device.as_deref()).map(|d| d.id.clone());
}
fn linked(room: &mut Room, found: Result<Link, Trouble>, cx: &mut Context<Room>) {
    let link = match found { Ok(link) => link, Err(why) => { let s = &mut room.parts.simulator.ios; s.devices.clear(); return s.phase = Phase::Trouble(why); } };
    // Which one is shown is chosen again with what is true now: one already on goes before the guess.
    room.parts.simulator.ios.chosen = None;
    let (tell, mut heard) = mpsc::unbounded();
    link.watch(move || { let _ = tell.unbounded_send(()); });
    (room.parts.simulator.ios.link, room.parts.simulator.ios.phase) = (Some(link), Phase::Ready);
    read(room);
    cx.spawn(async move |room, cx| {
        // Turning one on sends many notices together.
        while heard.next().await.is_some() {
            cx.background_executor().timer(Duration::from_millis(100)).await;
            while heard.try_recv().is_ok() {}
            if room.update(cx, |room, cx| { read(room); cx.notify(); }).is_err() { break; }
        }
    }).detach();
}
fn read(room: &mut Room) {
    let s = &mut room.parts.simulator.ios;
    let Some(link) = &s.link else { return };
    let now = core::sorted(link.devices().into_iter().map(|f| Device { id: f.id, name: f.name, system: f.system, state: Power::code(f.state) }).collect());
    let off: Vec<String> = now.iter().filter(|d| d.state == Power::Off).map(|d| d.id.clone()).collect();
    for id in &off { s.held.remove(id); }
    s.devices = now;
    if s.device().is_none() { s.chosen = core::pick(&s.devices, s.kept.device.as_deref()).map(|d| d.id.clone()); }
    let seen: Vec<Seen> = s.devices.iter().map(|d| Seen { id: d.id.clone(), name: d.name.clone(), system: d.system.clone() }).collect();
    let fresh = s.kept.seen != seen;
    s.kept.seen = seen;
    for id in &off { room.parts.simulator.hands.forget(id); }
    if fresh { keep(room); }
}
fn keep(room: &Room) {
    let (file, kept) = (room.desk.home.join("simulador.json"), room.parts.simulator.ios.kept.clone());
    std::thread::spawn(move || { if let Ok(bytes) = serde_json::to_vec(&kept) { let _ = std::fs::write(file, bytes); } });
}
pub fn choose(room: &mut Room, id: &str) {
    let s = &mut room.parts.simulator.ios;
    if s.chosen.as_deref() == Some(id) { return; }
    (s.kept.device, s.chosen, s.failure) = (Some(id.into()), Some(id.into()), None);
    keep(room);
}
pub fn choose_scheme(room: &mut Room, scheme: &str) {
    let Some(project) = &room.parts.simulator.ios.project else { return };
    let file = project.file.to_string_lossy().into_owned();
    room.parts.simulator.ios.kept.schemes.insert(file, scheme.into());
    keep(room);
}

/// Runs a tool of Xcode and says how it ended. The ones that are `kept` can be stopped, and then nobody waits for them.
fn launch(room: &mut Room, tool: String, words: Vec<String>, kept: bool, cx: &mut Context<Room>, then: impl FnOnce(&mut Room, bool, String, &mut Context<Room>) + 'static) {
    let s = &mut room.parts.simulator.ios;
    let developer = s.link.as_ref().map(|l| l.developer.clone());
    let pid = kept.then(|| s.pid.clone());
    let job = kept.then(|| { s.job += 1; s.job });
    apart(cx, move || system::run(&tool, &words, developer.as_deref(), pid), move |room, (fine, said), cx| {
        if job.is_none_or(|j| room.parts.simulator.ios.job == j) { then(room, fine, said, cx); }
    });
}
fn control(room: &mut Room, words: &[&str], cx: &mut Context<Room>, then: impl FnOnce(&mut Room, bool, String, &mut Context<Room>) + 'static) {
    launch(room, CONTROL.into(), words.iter().map(|w| w.to_string()).collect(), false, cx, then);
}
fn fail(s: &mut State, title: impl Into<String>, said: &str) { s.failure = Some(Failure { title: title.into(), lines: core::last(said) }); }
fn mark(s: &mut State, id: &str, state: Power) { if let Some(d) = s.devices.iter_mut().find(|d| d.id == id) { d.state = state; } }

pub fn turn_on(room: &mut Room, cx: &mut Context<Room>, then: impl FnOnce(&mut Room, bool, &mut Context<Room>) + 'static) {
    match room.parts.simulator.ios.chosen.clone() { Some(id) => turn_on_one(room, &id, cx, then), None => then(room, false, cx) }
}
/// The same for one that may not be the one in sight.
pub fn turn_on_one(room: &mut Room, id: &str, cx: &mut Context<Room>, then: impl FnOnce(&mut Room, bool, &mut Context<Room>) + 'static) {
    let s = &mut room.parts.simulator.ios;
    let Some(device) = s.devices.iter().find(|d| d.id == id).cloned() else { return then(room, false, cx) };
    s.failure = None;
    if device.state == Power::Off { s.ours.insert(device.id.clone()); mark(s, &device.id, Power::Starting); }
    // Its service says that it is on when it has only begun to start: this one waits until it can be used.
    control(room, &["bootstatus", &device.id, "-b"], cx, move |room, done, said, cx| {
        read(room);
        if !done { fail(&mut room.parts.simulator.ios, tf!("No se pudo encender {name}", name = device.name), &said); }
        then(room, done, cx);
    });
    cx.notify();
}
pub fn turn_off(room: &mut Room, cx: &mut Context<Room>) {
    if let Some(id) = room.parts.simulator.ios.chosen.clone() { turn_off_one(room, &id, cx); }
}
pub fn turn_off_one(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    let s = &mut room.parts.simulator.ios;
    let Some(id) = s.devices.iter().find(|d| d.id == id && d.state == Power::On).map(|d| d.id.clone()) else { return };
    s.ours.remove(&id);
    mark(s, &id, Power::Stopping);
    control(room, &["shutdown", &id], cx, |room, _, _, _| read(room));
    cx.notify();
}

/// Makes a phone when there is none, or when all of them are in use, and leaves it chosen.
pub fn make(room: &mut Room, cx: &mut Context<Room>) {
    let s = &mut room.parts.simulator.ios;
    if s.making { return; }
    let Some(developer) = s.link.as_ref().map(|l| l.developer.clone()) else { return };
    (s.making, s.failure) = (true, None);
    let taken: Vec<String> = s.devices.iter().map(|d| d.name.clone()).collect();
    apart(cx, move || system::make(Some(&developer), &taken), |room, made, _| {
        room.parts.simulator.ios.making = false;
        match made { Ok(id) => { read(room); choose(room, &id); } Err(why) => fail(&mut room.parts.simulator.ios, t!("No se pudo crear el iPhone"), &why) }
    });
    cx.notify();
}
/// A button that a model presses, in the phone it has.
pub fn button(room: &mut Room, id: &str, name: &str, cx: &mut Context<Room>) -> Result<(), String> {
    match name {
        "home" => { push(room, id, Button::Home, cx); Ok(()) }
        "lock" => { push(room, id, Button::Lock, cx); Ok(()) }
        "rotate" => if turn_one(room, id, 90) { Ok(()) } else { Err("No pude girarlo.".into()) },
        _ => Err("El iPhone no tiene ese botón: home, lock o rotate. Para volver, toca el botón de la app.".into()),
    }
}
/// A button of the device, down and up again as a finger does.
pub fn press(room: &mut Room, button: Button, cx: &mut Context<Room>) {
    let s = &room.parts.simulator.ios;
    if let Some(id) = s.on().then(|| s.chosen.clone()).flatten() { push(room, &id, button, cx); }
}
fn push(room: &Room, id: &str, button: Button, cx: &mut Context<Room>) {
    let Some(hand) = room.parts.simulator.ios.link.as_ref().and_then(|l| l.hand(id)) else { return };
    hand.send(&button, true);
    cx.spawn(async move |_, cx| {
        cx.background_executor().timer(Duration::from_millis(80)).await;
        hand.send(&button, false);
        // The hand is kept until the message arrives.
        cx.background_executor().timer(Duration::from_millis(500)).await;
        drop(hand);
    }).detach();
}
pub fn turn(room: &mut Room, step: i32) {
    let s = &room.parts.simulator.ios;
    if let Some(id) = s.on().then(|| s.chosen.clone()).flatten() { turn_one(room, &id, step); }
}
fn turn_one(room: &mut Room, id: &str, step: i32) -> bool {
    let s = &mut room.parts.simulator.ios;
    let next = (s.held.get(id).copied().unwrap_or(0) + step).rem_euclid(360);
    let done = s.link.as_ref().is_some_and(|l| l.hold(id, core::way(next)));
    if done { s.held.insert(id.into(), next); }
    done
}
pub fn switch_look(room: &mut Room, cx: &mut Context<Room>) {
    let Some(id) = room.parts.simulator.ios.device().map(|d| d.id.clone()) else { return };
    control(room, &["ui", &id.clone(), "appearance"], cx, move |room, done, said, cx| {
        if done { control(room, &["ui", &id, "appearance", if said.contains("dark") { "light" } else { "dark" }], cx, |_, _, _, _| {}); }
    });
}
/// The screen as it is now, without the frame, attached to the chat.
pub fn capture(room: &mut Room, cx: &mut Context<Room>) {
    let s = &room.parts.simulator.ios;
    let Some(id) = s.on().then(|| s.chosen.clone()).flatten() else { return };
    let folder = std::env::temp_dir().join(format!("bruh-{}", uuid_like()));
    if std::fs::create_dir_all(&folder).is_err() { return; }
    let file = folder.join("captura.png");
    let to = file.to_string_lossy().into_owned();
    control(room, &["io", &id, "screenshot", "--type=png", &to], cx, move |room, fine, said, cx| {
        if fine && file.exists() { room.attach(std::slice::from_ref(&file), cx); } else { fail(&mut room.parts.simulator.ios, t!("No se pudo capturar la pantalla"), &said); }
        let _ = std::fs::remove_dir_all(&folder);
    });
}
fn uuid_like() -> String { format!("{}-{}", std::process::id(), std::time::UNIX_EPOCH.elapsed().map(|d| d.as_nanos()).unwrap_or(0)) }

/// The project of the chat, looked for again when the folder changes or the panel comes back.
pub fn follow(room: &mut Room, folder: Option<PathBuf>, cx: &mut Context<Room>) {
    let s = &mut room.parts.simulator.ios;
    if s.followed.as_ref() == Some(&folder) { return; }
    s.followed = Some(folder.clone());
    let Some(folder) = folder else { (s.project, s.schemes) = (None, vec![]); return };
    apart(cx, move || core::find(&folder), |room, found, _| {
        let s = &mut room.parts.simulator.ios;
        if s.project != found { (s.project, s.schemes) = (found, vec![]); }
    });
}
/// Builds the project of the chat and opens it. The device is turned on meanwhile, if it was off.
pub fn run(room: &mut Room, cx: &mut Context<Room>) {
    let s = &mut room.parts.simulator.ios;
    let (Some(link), Some(project), Some(device), None) = (&s.link, s.project.clone(), s.device().cloned(), &s.work) else { return };
    let tool = link.developer.join("usr/bin/xcodebuild").to_string_lossy().into_owned();
    (s.failure, s.work) = (None, Some(Work::Building(project.name())));
    if device.state == Power::Off { turn_on(room, cx, |_, _, _| {}); }
    if !room.parts.simulator.ios.schemes.is_empty() { return build(room, tool, cx); }
    launch(room, tool.clone(), core::list_args(&project), true, cx, move |room, _, said, cx| {
        let s = &mut room.parts.simulator.ios;
        s.schemes = core::schemes(&said);
        if s.schemes.is_empty() { s.work = None; return fail(s, tf!("No se pudo abrir «{name}»", name = project.name()), &said); }
        build(room, tool, cx);
    });
}
/// Outside the project, which may be in iCloud Drive or in git.
fn place(file: &Path, name: &str) -> PathBuf { bruh_core::process::home().join("Library/Caches/bruh-simulador").join(format!("{name}-{}", system::mark(file))) }
fn build(room: &mut Room, tool: String, cx: &mut Context<Room>) {
    let s = &mut room.parts.simulator.ios;
    let Some(project) = s.project.clone() else { return s.work = None };
    let Some(scheme) = s.scheme() else { return end(s, tf!("«{name}» no tiene ningún esquema que compilar", name = project.name())) };
    let folder = place(&project.file, &project.name());
    launch(room, tool, core::make_args(&project, &scheme, &folder), true, cx, move |room, done, said, cx| {
        let s = &mut room.parts.simulator.ios;
        if !done {
            let lines = core::errors(&said, project.file.parent().unwrap_or(&project.file));
            (s.work, s.failure) = (None, Some(Failure { title: tf!("«{scheme}» no compila", scheme = scheme), lines: if lines.is_empty() { core::last(&said) } else { lines } }));
            return;
        }
        match core::product(&folder, &scheme) { Some(made) => install(room, made, cx), None => end(s, tf!("«{scheme}» no produce una app para el simulador", scheme = scheme)) }
    });
}
pub fn stop(room: &mut Room) {
    let s = &mut room.parts.simulator.ios;
    system::stop(&s.pid);
    (s.job, s.work) = (s.job + 1, None);
}
fn end(s: &mut State, title: String) { (s.work, s.failure) = (None, Some(Failure { title, lines: vec![] })); }

/// Puts an app in the device and opens it.
pub fn install(room: &mut Room, file: PathBuf, cx: &mut Context<Room>) {
    if room.parts.simulator.ios.link.is_none() || room.parts.simulator.ios.device().is_none() { return; }
    apart(cx, move || core::app(&file, &system::info(&file)), |room, app, cx| {
        let s = &mut room.parts.simulator.ios;
        let Some(id) = s.device().map(|d| d.id.clone()) else { return s.work = None };
        let app = match app { Ok(app) => app, Err(why) => return end(s, why) };
        (s.failure, s.work) = (None, Some(Work::Installing(app.name.clone())));
        turn_on(room, cx, move |room, on, cx| {
            if !on { return room.parts.simulator.ios.work = None; }
            control(room, &["install", &id.clone(), &app.file.to_string_lossy()], cx, move |room, done, said, cx| {
                if !done { room.parts.simulator.ios.work = None; return fail(&mut room.parts.simulator.ios, tf!("No se pudo instalar {name}", name = app.name), &said); }
                // The one that was open is the old version.
                control(room, &["launch", "--terminate-running-process", &id, &app.id], cx, move |room, done, said, _| {
                    room.parts.simulator.ios.work = None;
                    if !done { fail(&mut room.parts.simulator.ios, tf!("{name} no se abre", name = app.name), &said); }
                });
            });
        });
    });
}
/// Bruh closes: what he turned on does not stay behind, using memory.
pub fn close(room: &mut Room) {
    let s = &mut room.parts.simulator.ios;
    system::stop(&s.pid);
    s.screen = None;
    let developer = s.link.as_ref().map(|l| l.developer.clone());
    for id in s.ours.drain() { system::shut_down(&id, developer.as_deref()); }
}
