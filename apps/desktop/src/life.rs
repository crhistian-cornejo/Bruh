//! What the settings promise beyond the chat: the company he keeps, reading aloud, the quick plan and the folders of projects.
mod aloud;
pub mod commits;
pub mod company;
pub mod copies;
mod eyes;
mod model;
mod notices;
mod orders;
mod plan;
mod planners;
mod titles;
pub use titles::again as name_again;
pub mod projects;

use crate::room::BackIn as _;
use crate::room::Room;
use gpui::*;

pub use aloud::hush;
pub use company::Press;
pub use notices::{announce, native as native_notices};

#[derive(Default)]
pub struct State { company: company::State, aloud: aloud::State, projects: projects::State, copies: copies::State, named: std::collections::HashMap<String, usize> }
pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) { company::start(room, window, cx); projects::look(room, false, cx); titles::old(room, cx); copies::start(cx); }
pub fn changed(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) { aloud::changed(room, cx); projects::changed(room, window, cx); titles::changed(room, cx); crate::clients::learn_perplexity(room, cx); }
/// The window in front goes with the next message.
pub fn attach_window(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    // The script that looks at the window never takes a picture of the user's screen.
    if std::env::var_os("BRUH_SCRIPT").is_some() { return; }
    if room.files.len() >= 10 {
        crate::stage::open(room, crate::stage::Page::Chat, window, cx);
        room.notice = Some(t!("Puedes adjuntar hasta 10 archivos.").into());
        return cx.notify();
    }
    let policy = room.body.hands.clone();
    let os = bruh_hands::platform();
    if eyes::other(&os).is_some_and(|app| !eyes::allows(&policy, &app)) {
        crate::stage::open(room, crate::stage::Page::Chat, window, cx);
        room.notice = Some(t!("Revisa los permisos de la aplicación y del navegador en Ajustes.").into());
        return cx.notify();
    }
    if !os.has(bruh_hands::Grant::Screen) {
        crate::float::react(room, bruh_figure::Mood::Unsure, cx);
        crate::stage::open(room, crate::stage::Page::Chat, window, cx);
        os.request(bruh_hands::Grant::Screen);
        room.notice = Some(t!("Activa Bruh en la lista de Grabación de pantalla y prueba otra vez.").into());
        return cx.notify();
    }
    let chat = room.chat.clone();
    let home = room.desk.home.clone();
    // With Bruh in front it steps aside a moment, which gives the front back to the app that had it.
    let aside = eyes::other(&os).is_none();
    cx.spawn_in(window, async move |this, cx| {
        if aside { let _ = cx.update(|_, cx| cx.hide()); cx.background_executor().timer(std::time::Duration::from_millis(350)).await; }
        let saved = cx.background_executor().spawn(async move {
            let data = eyes::snapshot(&os, &policy)?;
            let folder = home.join("adjuntos").join(bruh_core::model::id());
            std::fs::create_dir_all(&folder).ok()?;
            let file = folder.join("Ventana.png");
            std::fs::write(&file, data).ok().map(|_| file)
        }).await;
        let _ = this.back_in(cx, |room, window, cx| {
            if aside { cx.activate(true); window.activate_window(); }
            if room.chat != chat {
                if let Some(file) = saved { let _ = std::fs::remove_file(file); }
                return;
            }
            crate::stage::open(room, crate::stage::Page::Chat, window, cx);
            crate::float::react(room, if saved.is_some() { bruh_figure::Mood::Delighted } else { bruh_figure::Mood::Unsure }, cx);
            match saved {
                Some(file) if room.files.len() < 10 => room.files.push(file.to_string_lossy().into_owned()),
                Some(_) => room.notice = Some(t!("Puedes adjuntar hasta 10 archivos.").into()),
                None => room.notice = Some(t!("No encuentro una ventana abierta que capturar.").into()),
            }
            cx.notify();
        });
    }).detach();
}
/// Something said in the field that is an order for this part. `true` when it was.
pub fn told(room: &mut Room, words: &str, window: &mut Window, cx: &mut Context<Room>) -> bool { company::told(room, words, window, cx) || orders::told(room, words, window, cx) || plan::told(room, words, cx) }
/// A button of one of his notices.
pub fn press(room: &mut Room, press: Press, window: &mut Window, cx: &mut Context<Room>) { company::press(room, press, window, cx) }
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool { company::order(room, what, rest, window, cx) || copies::order(room, what, rest, cx) }
