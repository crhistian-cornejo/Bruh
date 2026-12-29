//! The company he keeps: `Companion.swift` run from the window, what he says of it, and its page of Ajustes.
use crate::room::BackIn as _;
use super::eyes::{Discreet, Sight};
use crate::{room::Room, stage::Shape};
use bruh_system::companion::{Companion, Eye, Pace, Remark, senses};
use gpui::*;
use std::{collections::BTreeMap, sync::Arc, time::Duration};

/// The buttons of a notice.
#[derive(Clone, PartialEq, Debug)]
pub enum Press { Answer(String), Mute { bundle: String, app: String }, Pause }

#[derive(Default)]
pub struct State { it: Option<Companion>, task: Option<Task<()>> }

pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    room.parts.life.company.it = Some(Companion::new(room.body.prefs.clone(), Arc::new(Sight::new(room.body.hands.clone())), Arc::new(Discreet), senses()));
    run(room, window, cx);
}
/// It only has a clock while it is on or looking: off, nothing of it runs.
fn run(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let company = &mut room.parts.life.company;
    if !company.it.as_ref().is_some_and(|c| c.enabled || c.looking()) { company.task = None; return; }
    company.task = Some(cx.spawn_in(window, async move |this, cx| loop {
        let Ok(Some(wait)) = this.back_in(cx, |room, window, cx| tick(room, window, cx)) else { return };
        cx.background_executor().timer(wait).await;
    }));
}
/// He is doing something else and should not interrupt.
fn occupied(room: &Room, window: &Window, cx: &App) -> bool {
    let chat_open = room.parts.stage.shape != Shape::Away && window.is_window_active();
    crate::float::taken(room, cx) || chat_open || room.body.calling() || room.ear.0 || room.reading.is_some() || room.desk.read(|s| !s.live.is_empty() || !s.approvals.is_empty())
}
fn tick(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<Duration> {
    let busy = occupied(room, window, cx);
    let it = room.parts.life.company.it.as_mut()?;
    let before = (it.status.clone(), it.looking(), it.sent);
    let remark = it.poll(busy);
    if before != (it.status.clone(), it.looking(), it.sent) { cx.notify(); }
    let next = if it.looking() { Some(Duration::from_millis(400)) } else { it.enabled.then(|| Duration::from_secs(4)) };
    if let Some(remark) = remark { say(room, remark, cx); }
    next
}
fn say(room: &mut Room, remark: Remark, cx: &mut Context<Room>) {
    let aloud = room.body.prefs.on("companionVoice", false) && !room.ear.0;
    if aloud { room.body.voice().say(remark.text(), None); }
    crate::float::remark(room, remark, cx);
}
pub fn enable(room: &mut Room, on: bool, window: &mut Window, cx: &mut Context<Room>) {
    let Some(it) = room.parts.life.company.it.as_mut() else { return };
    it.enable(on);
    // The script that looks at the window never asks the system for anything.
    let grant = bruh_hands::Grant::Screen;
    if on && std::env::var_os("BRUH_SCRIPT").is_none() && room.body.hands.grants().iter().any(|g| g.grant == grant && !g.has) { room.body.hands.request(grant); }
    run(room, window, cx);
}
pub fn look(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some(it) = room.parts.life.company.it.as_mut() else { return };
    it.look(true);
    run(room, window, cx);
    cx.notify();
}
pub(super) fn told(room: &mut Room, words: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if !asks_to_look(words) || !room.files.is_empty() || room.goal || room.comparing { return false; }
    let id = match &room.chat { Some(id) => id.clone(), None => { let id = room.desk.start(room.new.clone()); room.chat = Some(id.clone()); id } };
    let said = words.to_owned();
    room.desk.edit(&id, move |c| c.items.push(bruh_core::model::Item::mine(&said)));
    look(room, window, cx);
    true
}
fn asks_to_look(words: &str) -> bool {
    let plain: String = words.to_lowercase().chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', c => c }).collect();
    ["que opinas de mi pantalla", "mira mi pantalla"].contains(&plain.trim_matches(|c: char| c.is_ascii_punctuation() || c == '¿' || c == '¡' || c.is_whitespace()))
}
pub(super) fn press(room: &mut Room, press: Press, window: &mut Window, cx: &mut Context<Room>) {
    match press {
        // His words go to the conversation, to go on from them.
        Press::Answer(text) => {
            let id = match &room.chat { Some(id) => id.clone(), None => room.desk.start(room.new.clone()) };
            room.desk.edit(&id, move |c| c.items.push(bruh_core::model::Item::note(&text, false)));
            crate::float::open(room, id, cx);
        }
        Press::Mute { bundle, app } => {
            let mut names: BTreeMap<String, String> = room.body.prefs.get("companionNames").unwrap_or_default();
            names.insert(bundle.clone(), app);
            room.body.prefs.set("companionNames", &names);
            if let Some(it) = room.parts.life.company.it.as_mut() { it.mute(&bundle); }
        }
        Press::Pause => if let Some(it) = room.parts.life.company.it.as_mut() { it.pause(3600.0); },
    }
    run(room, window, cx);
    cx.notify();
}

// MARK: What its page asks

/// How it is now, for its page.
pub struct View { pub on: bool, pub eye: Eye, pub pace: Pace, pub status: String, pub looking: bool, pub sent: u32, pub muted: Vec<(String, String)> }
pub fn view(room: &Room) -> Option<View> {
    let it = room.parts.life.company.it.as_ref()?;
    let names: BTreeMap<String, String> = room.body.prefs.get("companionNames").unwrap_or_default();
    let muted = it.muted.iter().map(|b| (b.clone(), names.get(b).cloned().unwrap_or_else(|| b.clone()))).collect();
    Some(View { on: it.enabled, eye: it.eye, pace: it.pace, status: it.status.clone(), looking: it.looking(), sent: it.sent, muted })
}
pub fn set_eye(room: &mut Room, eye: Eye) { if let Some(it) = room.parts.life.company.it.as_mut() { it.set_eye(eye); } }
pub fn set_pace(room: &mut Room, pace: Pace) { if let Some(it) = room.parts.life.company.it.as_mut() { it.set_pace(pace); } }
pub fn unmute(room: &mut Room, bundle: &str) { if let Some(it) = room.parts.life.company.it.as_mut() { it.unmute(bundle); } }

/// `company on|off|look`, and `company say` with a made-up notice, without looking at anything.
#[cfg(feature = "puppet")]
pub(super) fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "company" { return false; }
    match rest {
        "on" => enable(room, true, window, cx),
        "off" => enable(room, false, window, cx),
        "say" => say(room, Remark { problem: "No hay espacio para la exportación.".into(), step: "Elige una carpeta en otro disco como destino.".into(), evidence: "no space left".into(), app: "Cometa".into(), bundle: "com.ejemplo.cometa".into() }, cx),
        "state" => { let c = &room.parts.life.company; println!("company on={} clock={} looking={}", c.it.as_ref().is_some_and(|i| i.enabled), c.task.is_some(), c.it.as_ref().is_some_and(|i| i.looking())); }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn he_is_asked_to_look() {
        assert!(super::asks_to_look("¿Qué opinas de mi pantalla?") && super::asks_to_look("Mira mi pantalla."));
        assert!(!super::asks_to_look("mira mi pantalla y abre Notas"));
    }
}
