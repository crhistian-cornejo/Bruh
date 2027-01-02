//! The parts of the window, each in its own file, and the few moments in which the window calls them.
use crate::{palette, life, stage, card, float, callcard, notch, tunes, speech, cards, typing, sides, scenery, clients, usage, crew};
use crate::terminal;
use crate::review;
use crate::outputs;
use crate::simulator;
use crate::computer;
use crate::room::Room;
use crate::links;
use crate::inbox;
use crate::canvas;
use crate::{archive, aside, recent, science};
use gpui::*;

/// Something of Bruh goes over the window. Non-composited system views that sit above GPUI (like `WKWebView` pages)
/// hide while these are open; the iOS Simulator composites beneath GPUI via `NativeView` so overlays draw directly over it.
pub fn covered(room: &Room, cx: &App) -> bool {
    typing::menu::is_open(cx) || cards::zoomed(cx) || room.parts.palette.shown() || room.parts.recent.shown() || room.parts.science.shown() || outputs::asking_to_erase(room) || room.parts.scenery.onboarding.is_some()
}

#[derive(Default)]
pub struct Parts {
    pub stage: stage::State,
    pub card: card::State,
    pub float: float::State,
    pub notch: notch::State,
    pub call: callcard::State,
    pub tunes: tunes::State,
    pub speech: speech::State,
    pub typing: typing::State,
    pub sides: sides::State,
    pub scenery: scenery::State,
    pub links: links::State,
    pub canvas: canvas::State,
    pub terminal: terminal::State,
    pub review: review::State,
    pub clients: clients::State,
    pub usage: usage::State,
    #[cfg(target_os = "macos")]
    pub dock: crate::dock::State,
    pub life: life::State,
    pub outputs: outputs::State,
    pub explorer: crate::own::Owned<crate::explorer::State>,
    pub library: crate::library::State,
    pub launch: crate::web::launch::State,
    #[cfg_attr(windows, allow(dead_code))]
    pub simulator: simulator::State,
    pub computer: computer::State,
    pub crew: crew::State,
    pub inbox: inbox::State,
    pub pulls: crate::pulls::State,
    pub archive: archive::State,
    pub aside: aside::State,
    pub swarm: crate::swarm::State,
    pub recent: recent::State,
    pub question: crate::question::State,
    pub palette: palette::State,
    pub science: science::State,
    pub spaces: crate::spaces::State,
    pub social: crate::social::State,
    pub panes: crate::pane::State,
}
pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    crate::pane::start(room, cx);
    float::start(room, window, cx);
    // After him, who it goes beside.
    stage::start(room, window, cx);
    notch::start(room, window, cx);
    callcard::start(room, window, cx);
    tunes::start(room, window, cx);
    speech::start(room, window, cx);
    cards::start(room, window, cx);
    typing::start(room, window, cx);
    sides::start(room, window, cx);
    scenery::start(room, window, cx);
    links::start(room, window, cx);
    canvas::start(room, window, cx);
    terminal::start(room, window, cx);
    review::start(room, window, cx);
    crate::pulls::start(room, cx);
    clients::start(room, window, cx);
    usage::start(room, window, cx);
    life::start(room, window, cx);
    outputs::start(room, window, cx);
    simulator::start(room, window, cx);
    computer::start(room, window, cx);
    crew::start(room, window, cx);
    inbox::start(room, window, cx);
    aside::start(room, window, cx);
}
pub fn changed(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    float::changed(room, window, cx);
    callcard::changed(room, window, cx);
    tunes::changed(room, window, cx);
    speech::changed(room, window, cx);
    cards::changed(room, window, cx);
    typing::changed(room, window, cx);
    sides::changed(room, window, cx);
    scenery::changed(room, window, cx);
    canvas::changed(room, window, cx);
    terminal::changed(room, window, cx);
    review::changed(room, window, cx);
    usage::changed(room, window, cx);
    #[cfg(target_os = "macos")]
    crate::dock::changed(room);
    life::changed(room, window, cx);
    outputs::changed(room, window, cx);
    simulator::changed(room, window, cx);
    computer::changed(room, window, cx);
    crew::changed(room, window, cx);
    aside::changed(room, window, cx);
    crate::names::follow(room, cx);
}
pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Vec<AnyElement> {
    links::over(room);
    inbox::letter::sync(room, window, cx);
    inbox::attend(room, window);
    [
        float::over(room, window, cx),
        callcard::over(room, window, cx),
        tunes::over(room, window, cx),
        speech::over(room, window, cx),
        cards::over(room, window, cx),
        typing::over(room, window, cx),
        sides::over(room, window, cx),
        // After the sides, which say what is beside the chat.
        canvas::over(room, window, cx),
        scenery::over(room, window, cx),
        terminal::over(room, window, cx),
        review::over(room, window, cx),
        usage::over(room, window, cx),
        outputs::over(room, window, cx),
        simulator::over(room, window, cx),
        computer::over(room, window, cx),
        crew::over(room, window, cx),
        archive::over(room, window, cx),
        recent::over(room, window, cx),
        science::over(room, window, cx),
        palette::over(room, window, cx),
        crate::question::over(room, cx),
    ].into_iter().flatten().collect()
}
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    crate::hello::order(what, rest)
        || crate::landscape::order(what, rest, window, cx)
        || stage::order(room, what, rest, window, cx)
        || float::order(room, what, rest, window, cx)
        || notch::order(room, what, rest, window, cx)
        || callcard::order(room, what, rest, window, cx)
        || tunes::order(room, what, rest, window, cx)
        || speech::order(room, what, rest, window, cx)
        || cards::order(room, what, rest, window, cx)
        || typing::order(room, what, rest, window, cx)
        || sides::order(room, what, rest, window, cx)
        || scenery::order(room, what, rest, window, cx)
        || links::order(room, what, rest, window, cx)
        || room.auto_order(what, rest, window, cx)
        || room.vault_order(what, rest, window, cx)
        || canvas::order(room, what, rest, window, cx)
        || terminal::order(room, what, rest, window, cx)
        || review::order(room, what, rest, window, cx)
        || clients::order(room, what, rest, window, cx)
        || usage::order(room, what, rest, window, cx)
        || life::order(room, what, rest, window, cx)
        || outputs::order(room, what, rest, window, cx)
        || computer::order(room, what, rest, window, cx)
        || simulator::order(room, what, rest, window, cx)
        || crate::room::panel::jobs::order(room, what, rest, window, cx)
        || crew::order(room, what, rest, window, cx)
        || inbox::order(room, what, rest, window, cx)
        || crate::pulls::order(room, what, rest, window, cx)
        || archive::order(room, what, rest, window, cx)
        || crate::question::order(room, what, rest, window, cx)
        || aside::order(room, what, rest, window, cx)
        || crate::threads::order(room, what, rest, window, cx)
        || crate::waits::order(room, what, rest, cx)
        || crate::explorer::order(room, what, rest, window, cx)
        || crate::library::order(room, what, rest, window, cx)
        || palette::order(room, what, rest, window, cx)
        || crate::newproject::order(room, what, rest, window, cx)
        || science::order(room, what, rest, window, cx)
        || crate::spaces::order(room, what, rest, cx)
        || crate::social::order(room, what, rest, window, cx)
        || crate::web::puppet::order(room, what, rest, window, cx)
        || recent::order_of(room, what, rest, window, cx)
}
