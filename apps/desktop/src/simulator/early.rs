//! The phone is already on when it is needed: opening a conversation whose project has an app for a phone starts it, out of sight. One that
//! nobody uses in a while is turned off again, because it takes a few gigabytes of memory.
use super::{Family, droid, hands};
#[cfg(target_os = "macos")]
use super::{ios, work};
use crate::room::{Room, Side};
use bruh_core::simulator::State as Power;
use gpui::*;
use std::{path::{Path, PathBuf}, time::Duration};

const KEY: &str = "simulatorEarly";
/// The user may only be passing through the conversation.
const PAUSE: Duration = Duration::from_secs(4);
const IDLE: Duration = Duration::from_secs(600);

#[derive(Default)]
pub struct State { folder: Option<PathBuf>, waiting: Option<Task<()>>, watch: Option<Task<()>> }

pub fn on(room: &Room) -> bool { room.body.prefs.on(KEY, true) }
pub fn flip(room: &mut Room) {
    let to = !on(room);
    room.body.prefs.set(KEY, to);
    room.parts.simulator.early = State::default();
}
/// Called with every drawing: it does something only when the folder in front is another.
pub fn follow(room: &mut Room, cx: &mut Context<Room>) {
    if crate::notch::scripted() || !on(room) { return; }
    let folder = room.of(|c| c.copy.as_ref().map(|c| c.path.clone()).or_else(|| c.project.clone())).flatten().map(PathBuf::from);
    if room.parts.simulator.early.folder == folder { return; }
    room.parts.simulator.early.folder = folder.clone();
    room.parts.simulator.early.waiting = folder.map(|folder| cx.spawn(async move |room, cx| {
        cx.background_executor().timer(PAUSE).await;
        let found = cx.background_executor().spawn(async move { apps(&folder) }).await;
        let _ = room.update(cx, |room, cx| begin(room, found, cx));
    }));
}
/// Whether it has an app for iPhone and for Android.
fn apps(folder: &Path) -> (bool, bool) { (cfg!(target_os = "macos") && bruh_core::simulator::find(folder).is_some(), bruh_core::android::find(folder).is_some()) }
/// The one that the user had last, when the project is for it; if not, the other.
fn which((ios, droid): (bool, bool), last: Family) -> Option<Family> {
    match (ios, droid) { (true, true) => Some(last), (true, _) => Some(Family::Ios), (_, true) => Some(Family::Droid), _ => None }
}
fn begin(room: &mut Room, found: (bool, bool), cx: &mut Context<Room>) {
    let Some(family) = which(found, room.parts.simulator.family()) else { return };
    match family {
        Family::Droid => droid::open(room, cx),
        #[cfg(target_os = "macos")]
        Family::Ios => work::open(room, cx),
        #[cfg(not(target_os = "macos"))]
        Family::Ios => return,
    }
    room.parts.simulator.early.waiting = Some(cx.spawn(async move |room, cx| for _ in 0..40 {
        cx.background_executor().timer(Duration::from_millis(500)).await;
        let Ok(done) = room.update(cx, |room, cx| light(room, family, cx)) else { return };
        if done { return; }
    }));
}
/// Turns it on as soon as its phones are known. True when there is nothing more to wait for.
fn light(room: &mut Room, family: Family, cx: &mut Context<Room>) -> bool {
    let known = match family { Family::Droid => room.parts.simulator.droid.phase != droid::Phase::Asleep, #[cfg(target_os = "macos")] Family::Ios => !matches!(room.parts.simulator.ios.phase, ios::Phase::Asleep | ios::Phase::Looking), #[cfg(not(target_os = "macos"))] Family::Ios => true };
    if !known { return false; }
    let all = hands::devices(room, family);
    // With one already on there is nothing to do, and with none made it is the user who decides.
    if all.is_empty() || all.iter().any(|d| d.state != Power::Off) { return true; }
    let chosen = match family { Family::Droid => room.parts.simulator.droid.chosen.clone(), #[cfg(target_os = "macos")] Family::Ios => room.parts.simulator.ios.chosen.clone(), #[cfg(not(target_os = "macos"))] Family::Ios => None };
    let Some(id) = chosen else { return true };
    match family {
        Family::Droid => droid::turn_on_one(room, &id, cx),
        #[cfg(target_os = "macos")]
        Family::Ios => work::turn_on_one(room, &id, cx, |_, _, _| {}),
        #[cfg(not(target_os = "macos"))]
        Family::Ios => {}
    }
    room.parts.simulator.early.watch = Some(cx.spawn(async move |room, cx| {
        let mut idle = Duration::ZERO;
        let step = Duration::from_secs(60);
        loop {
            cx.background_executor().timer(step).await;
            let Ok(used) = room.update(cx, |room, _| {
                let s = &room.parts.simulator;
                room.side == Some(Side::Simulator) && s.shows(family) || s.hands.busy(&id, step) || s.droid.work.is_some() || s.wanted > 0
            }) else { return };
            // Once it has been used it is like any other that the user turned on.
            if used { return; }
            idle += step;
            if idle < IDLE { continue; }
            let _ = room.update(cx, |room, cx| match family { Family::Droid => droid::turn_off_one(room, &id, cx), #[cfg(target_os = "macos")] Family::Ios => work::turn_off_one(room, &id, cx), #[cfg(not(target_os = "macos"))] Family::Ios => {} });
            return;
        }
    }));
    true
}

#[cfg(test)]
mod tests {
    use super::{Family, which};
    #[test]
    fn the_phone_of_the_project() {
        assert_eq!([which((true, true), Family::Droid), which((true, false), Family::Droid), which((false, true), Family::Ios), which((false, false), Family::Ios)], [Some(Family::Droid), Some(Family::Ios), Some(Family::Droid), None]);
    }
}
