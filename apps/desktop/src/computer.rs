//! The computers of the agents beside the chat: their screen live, who has the mouse, and what is asked before they buy or publish.
//! What they are and what they may do is in `bruh_computer`.
mod glass;
mod page;
pub use page::{header, page};
use crate::{body::Body, room::{Room, Side}};
use bruh_computer::{brake::Stop, keeper::{Keeper, Phase, SHARED}, tools::{self, User}};
use bruh_core::{desk::Desk, model::{Answer, Approval, id}};
use bruh_hands::Content;
use gpui::*;
use serde_json::Value;
use std::{path::Path, sync::{Arc, Mutex}, time::Duration};

pub use tools::NAME;
/// Only where it can be. On the others the agents do not even hear of it.
pub fn offered() -> Vec<Value> { if bruh_computer::machine::installed() { vec![tools::offered()] } else { vec![] } }

/// What the threads of the agents and the window have in common.
pub struct Shared { pub keeper: Keeper, /** The one the user said yes to taking: the window opens its panel. */ show: Mutex<Option<String>> }
impl Shared {
    pub fn new(home: &Path, ring: impl Fn() + Send + Sync + 'static) -> Arc<Shared> { Arc::new(Shared { keeper: Keeper::new(home, ring), show: Mutex::default() }) }
    /// The tool, on the thread of the door.
    pub fn act(&self, body: &Body, chat: &str, input: &Value) -> Result<Vec<Content>, String> {
        if !body.hands.computer().enabled() { return Err(t!("El control del ordenador está desactivado en Ajustes.").into()); }
        let Some((controls, _, alone)) = body.may(chat) else { return Err("Esa tarea ya terminó.".into()) };
        // One computer for each agent, wherever it is called from, or one for all of a group that shares it.
        let name = body.desk.read(|s| s.machine_of(chat)).unwrap_or_else(|| SHARED.into());
        let name = name.as_str();
        let user = Someone { hands: &body.hands, shared: self, desk: &body.desk, chat, name, alone };
        tools::run(&self.keeper, name, chat, input, controls, |other| body.may(other).is_some() && !body.desk.read(|s| s.awaits_others(other)), &user)
    }
}
/// The cards of a computer, to take them away when the user goes to it by the panel.
fn card(name: &str) -> String { format!("computadora-{name}-") }
struct Someone<'a> { hands: &'a bruh_hands::Hands, shared: &'a Shared, desk: &'a Desk, chat: &'a str, name: &'a str, alone: bool }
impl Someone<'_> {
    /// Asked with any access: a yes given for the files of a project is not one for this.
    fn ask(&self, item: Approval) -> bool { !self.alone && matches!(self.desk.ask(Approval { chat: self.chat.into(), delicate: true, ..item }), Answer::Allow | Answer::Always) }
}
impl User for Someone<'_> {
    fn allows(&self, stop: &Stop) -> bool {
        let title = match (stop.what.as_str(), stop.pays) { ("", _) => t!("¿Pulso algo que no puedo leer?").into(), (what, true) => tf!("¿Pulso «{what}»? Puede ser un pago", what = what), (what, false) => tf!("¿Pulso «{what}»?", what = what) };
        let reason = if stop.pays { t!("Puede gastar dinero. En su computadora te lo pregunto siempre.") } else { t!("Parece que envía, borra, paga o acepta algo. Si lo hago, puede que no se pueda deshacer.") };
        self.ask(Approval { title, reason: reason.into(), detail: stop.place.clone(), yes: t!("Hazlo").into(), ..Approval::default() })
    }
    fn opens(&self, command: &str) -> bool {
        self.ask(Approval { title: t!("¿Dejo que su terminal use internet?").into(), reason: t!("Puede descargar y enviar datos. Vale solo para este comando.").into(), detail: command.into(), yes: t!("Permitir una vez").into(), ..Approval::default() })
    }
    fn helps(&self, reason: &str) -> bool {
        let yes = self.ask(Approval { id: format!("{}{}", card(self.name), id()), title: t!("Necesito tu ayuda en la computadora").into(), reason: reason.into(), yes: t!("Tomar el control").into(), ..Approval::default() });
        if yes { *self.shared.show.lock().unwrap() = Some(self.name.into()); }
        yes
    }
    fn waits(&self) -> bool { self.hands.computer().enabled() && self.desk.goes_on(self.chat) }
    fn browser(&self) -> Option<&bruh_hands::browser::Browser> { Some(self.hands.browser()) }
    fn patience(&self) -> Duration { self.desk.patience(self.chat) }
}

#[derive(Default)]
pub struct State {
    pub shared: Option<Arc<Shared>>,
    /// The one in the panel. Without one, that of the conversations.
    chosen: Option<String>,
    glass: Option<(String, Entity<glass::Glass>)>,
    /// The window is behind others: its pictures wait.
    hidden: bool,
    _tidy: Option<Task<()>>,
}
impl State {
    pub fn new(shared: Arc<Shared>) -> State { State { shared: Some(shared), ..State::default() } }
    fn name(&self) -> &str { self.chosen.as_deref().unwrap_or(SHARED) }
}
/// Its panel is on the screen.
fn looked(room: &Room) -> bool { room.side == Some(Side::Computer) && room.parts.stage.roomy() }
fn shared(room: &Room) -> Arc<Shared> { room.parts.computer.shared.clone().expect("given when the window is made") }
pub fn possible() -> bool { bruh_computer::machine::possible() }

/// Once, with the window just made.
pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if !possible() { return; }
    let all = shared(room);
    // If Bruh was cut, they stayed on.
    std::thread::spawn({ let all = all.clone(); move || all.keeper.leave() });
    cx.on_app_quit(move |_, _| { if all.keeper.any() { all.keeper.leave(); } async {} }).detach();
    cx.observe_window_visibility(window, |room, _, window, cx| {
        room.parts.computer.hidden = !window.is_visible() && !crate::notch::scripted();
        let hidden = room.parts.computer.hidden;
        if let Some((_, glass)) = &room.parts.computer.glass { glass.update(cx, |g, cx| g.rest(hidden, cx)); }
    }).detach();
}
/// While one is on, somebody looks now and then whether it can sleep. With none, nobody does.
fn tidy(room: &mut Room, cx: &mut Context<Room>) {
    if room.parts.computer._tidy.is_some() || !shared(room).keeper.any() { return; }
    room.parts.computer._tidy = Some(cx.spawn(async move |this, cx| loop {
        cx.background_executor().timer(Duration::from_secs(30)).await;
        let Ok((all, body, watched)) = this.update(cx, |room, _| (shared(room), room.body.clone(), (looked(room) && !room.parts.computer.hidden).then(|| room.parts.computer.name().to_owned()))) else { return };
        let on = cx.background_executor().spawn(async move { all.keeper.tidy(watched.as_deref(), |chat| body.may(chat).is_some()); all.keeper.any() }).await;
        if !on { let _ = this.update(cx, |room, _| room.parts.computer._tidy = None); return; }
    }));
}
pub fn changed(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if !possible() { return; }
    let asked = shared(room).show.lock().unwrap().take();
    if let Some(name) = asked {
        choose(room, &name);
        show(room, cx);
        // The small chat has no panels.
        if !room.parts.stage.roomy() { crate::stage::grow(room, window, cx); }
    }
    tidy(room, cx);
}
/// Nothing goes over the window: here its line is opened and closed.
pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if !possible() { return None; }
    let name = room.parts.computer.name().to_owned();
    let seen = shared(room).keeper.one(&name).seen();
    if !looked(room) || seen.phase != Phase::On { room.parts.computer.glass = None; return None; }
    if room.parts.computer.glass.as_ref().is_none_or(|(n, _)| *n != name) {
        let all = shared(room);
        let glass = cx.new(|cx| glass::Glass::new(all, name.clone(), window, cx));
        room.parts.computer.glass = Some((name, glass));
    }
    if let Some((_, glass)) = &room.parts.computer.glass { 
        // Taken from here or by saying yes to its card: what is typed goes there.
        if glass.update(cx, |g, _| seen.held && !std::mem::replace(&mut g.held, seen.held)) { glass.read(cx).focus_handle(cx).focus(window, cx); }
        if !seen.held { glass.update(cx, |g, _| g.held = false); }
    }
    None
}
pub fn show(room: &mut Room, cx: &mut Context<Room>) { room.side = Some(Side::Computer); cx.notify(); }
/// Another conversation or agent comes to the front: an agent has its own computer, a group may have one for all, and the conversations share one.
pub fn turn(room: &mut Room) { room.parts.computer.chosen = room.parts.sides.agent.clone().or_else(|| room.chat.clone().filter(|chat| room.desk.read(|s| s.shares_machine(chat)))); }
fn choose(room: &mut Room, name: &str) { room.parts.computer.chosen = Some(name.into()).filter(|n| n != SHARED); }
/// What takes a while, away from the window. The keeper rings when something changes.
fn work(room: &Room, what: impl FnOnce(&Keeper, &str) + Send + 'static) {
    let (all, name) = (shared(room), room.parts.computer.name().to_owned());
    std::thread::spawn(move || what(&all.keeper, &name));
}
fn hold(room: &mut Room, user: bool, window: &mut Window, cx: &mut Context<Room>) {
    let name = room.parts.computer.name().to_owned();
    shared(room).keeper.hold(&name, user);
    if user {
        // Its card asked for this same thing.
        room.desk.withdraw(&card(&name));
    } else { room.fields.text.update(cx, |f, cx| f.focus(window, cx)); }
    cx.notify();
}
impl Room { pub fn open_computer(&mut self, cx: &mut Context<Self>) { show(self, cx) } }

/// Puppet: `computer show|on|off|take|give|prepare|say|need why|type words|ask stop|ask web|ask help|do {json}`.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "computer" { return false; }
    let (word, more) = rest.split_once(' ').unwrap_or((rest, ""));
    let more = more.to_owned();
    match word {
        "show" => show(room, cx),
        "choose" => choose(room, &more),
        "on" => work(room, |k, n| eprintln!("computadora: {:?}", k.wake(n))),
        "off" => work(room, |k, n| k.sleep(n)),
        "prepare" => work(room, |k, _| k.prepare()),
        "take" => hold(room, true, window, cx), "give" => hold(room, false, window, cx),
        "need" => work(room, move |k, n| k.need(n, Some(&more))),
        "type" => if let Some((_, g)) = &room.parts.computer.glass { g.read(cx).write(&more); }
        "say" => { let k = &shared(room).keeper; eprintln!("computadora: {:?} {:?} {:?}", k.one(room.parts.computer.name()).seen(), k.making(), room.parts.computer.glass.as_ref().map(|(_, g)| g.read(cx).count)); }
        // What an agent gets, asked as the conversation in front.
        "do" | "ask" => {
            let (all, body, chat) = (shared(room), room.body.clone(), room.chat.clone().unwrap_or_default());
            let ask = word == "ask";
            std::thread::spawn(move || {
                if !ask { return eprintln!("computadora: {:?}", all.act(&body, &chat, &serde_json::from_str(&more).unwrap_or_default())); }
                let user = Someone { hands: &body.hands, shared: &all, desk: &body.desk, chat: &chat, name: SHARED, alone: false };
                eprintln!("respuesta: {}", match more.as_str() { "web" => user.opens("pip install requests"), "help" => user.helps("Inicia sesión en tienda.pe para ver tus pedidos."), _ => user.allows(&Stop { pays: true, what: "Comprar ahora".into(), place: "tienda.pe\nTu pedido\nS/ 129.90".into() }) });
            });
        }
        _ => {}
    }
    cx.notify();
    true
}
