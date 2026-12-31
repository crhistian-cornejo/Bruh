//! The copies kept to undo what an answer changed: what they take on the disk and their cleaning, by itself once a day and
//! whenever it is asked for in Ajustes › Proyectos y Git. They used to grow for ever, a whole copy for each folder.
use crate::room::Room;
use bruh_core::snapshot;
use gpui::*;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct State {
    size: Option<u64>, measured: Option<Instant>, cleaning: bool,
    /// What the cleaning asked for here gave back.
    freed: Option<u64>,
}

/// The app is up and at rest by then: the first cleaning moves all there was, and that is not for when it opens.
const SETTLED: Duration = Duration::from_secs(120);
const AGAIN: Duration = Duration::from_secs(3600);
/// The page draws itself many times, and it is measured once in a while.
const FRESH: Duration = Duration::from_secs(20);

/// Cleans once a day while the app is open. The script that looks at the window cleans only when it says so, or right
/// away with `BRUH_COPIES`, which is how this very loop is seen to work.
pub fn start(cx: &mut Context<Room>) {
    let soon = cfg!(feature = "puppet") && std::env::var_os("BRUH_COPIES").is_some();
    if std::env::var_os("BRUH_SCRIPT").is_some() && !soon { return; }
    cx.spawn(async move |this, cx| {
        let mut wait = if soon { Duration::from_secs(1) } else { SETTLED };
        loop {
            cx.background_executor().timer(wait).await;
            wait = AGAIN;
            let Ok(desk) = this.update(cx, |room, _| room.desk.clone()) else { break };
            let done = cx.background_executor().spawn(async move { snapshot::due(&desk.home).then(|| desk.tidy()) }).await;
            let Some(Ok(tidied)) = done else { continue };
            let _ = this.update(cx, |room, cx| { know(room, tidied.after); cx.notify(); });
        }
    }).detach();
}
fn know(room: &mut Room, size: u64) { let state = &mut room.parts.life.copies; (state.size, state.measured) = (Some(size), Some(Instant::now())); }
/// Measures them away from the window, for the page that says it.
pub fn measure(room: &mut Room, cx: &mut Context<Room>) {
    let state = &mut room.parts.life.copies;
    if state.cleaning || state.measured.is_some_and(|at| at.elapsed() < FRESH) { return; }
    state.measured = Some(Instant::now());
    let home = room.desk.home.clone();
    cx.spawn(async move |this, cx| {
        let size = cx.background_executor().spawn(async move { snapshot::size(&home) }).await;
        let _ = this.update(cx, |room, cx| if !room.parts.life.copies.cleaning && room.parts.life.copies.size != Some(size) { know(room, size); cx.notify(); });
    }).detach();
}
/// Cleans now, because it was asked for.
pub fn clean(room: &mut Room, cx: &mut Context<Room>) {
    let state = &mut room.parts.life.copies;
    if std::mem::replace(&mut state.cleaning, true) { return; }
    state.freed = None;
    let desk = room.desk.clone();
    cx.spawn(async move |this, cx| {
        let done = cx.background_executor().spawn(async move { desk.tidy() }).await;
        let _ = this.update(cx, |room, cx| {
            room.parts.life.copies.cleaning = false;
            match done {
                Ok(tidied) => { know(room, tidied.after); room.parts.life.copies.freed = Some(tidied.freed()); }
                Err(why) => room.notice = Some(why.into()),
            }
            cx.notify();
        });
    }).detach();
    cx.notify();
}
pub fn cleaning(room: &Room) -> bool { room.parts.life.copies.cleaning }
/// What the page says of them now: how much they take, and what the cleaning gave back.
pub fn told(room: &Room) -> String {
    let state = &room.parts.life.copies;
    // The figure and its unit do not part at the end of a line.
    let weight = |bytes| crate::cards::files::weight(bytes).replace(' ', "\u{a0}");
    match (state.cleaning, state.size, state.freed) {
        (true, ..) => t!("Limpiando…").into(),
        (_, None, _) => String::new(),
        (_, Some(size), None) => tf!("Ocupan {size}.", size = weight(size)),
        (_, Some(size), Some(0)) => tf!("No había nada que liberar. Ocupan {size}.", size = weight(size)),
        (_, Some(size), Some(freed)) => tf!("Liberé {freed}. Quedan {size}.", freed = weight(freed), size = weight(size)),
    }
}
/// `copies clean`, as the button does, and `copies busy` for how it looks meanwhile, which goes by too soon for a picture.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, cx: &mut Context<Room>) -> bool {
    match (what, rest.trim()) {
        ("copies", "clean") => clean(room, cx),
        ("copies", "busy") => { let state = &mut room.parts.life.copies; state.cleaning = !state.cleaning; cx.notify(); }
        _ => return false,
    }
    true
}
