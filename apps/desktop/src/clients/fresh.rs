//! Newer versions of the clients: looked for when the window opens and every six hours, told in one line over the foot of the bar
//! and in «Cuentas», and put in place only when the user says so.
use crate::{look::{glyph, Look}, room::{settings::Page, Room}, speech::brand};
use bruh_core::model::Client;
use bruh_system::{chime::Chime, harness::{self, Known}};
use gpui::{prelude::FluentBuilder, *};
use std::{collections::HashMap, time::Duration};

#[derive(Clone, Debug, PartialEq)]
pub enum Step { Waiting, Updating, Done, Failed(String) }

#[derive(Default)]
pub struct Fresh { pub known: Vec<Known>, pub steps: HashMap<Client, Step>, looking: bool }
/// What the line takes from the lists over it.
pub const ROW: f32 = 40.0;
const SKIPPED: &str = "harness.skipped";

impl Fresh {
    pub fn of(&self, client: Client) -> Option<&Known> { self.known.iter().find(|k| k.client == client) }
    fn busy(&self) -> bool { self.steps.values().any(|s| matches!(s, Step::Waiting | Step::Updating)) }
}
/// The ones to tell about: with a version the user did not put aside, or with something going on.
fn told(room: &Room) -> Vec<Client> {
    let fresh = &room.parts.clients.fresh;
    let skipped: HashMap<Client, String> = room.body.prefs.get(SKIPPED).unwrap_or_default();
    fresh.known.iter().filter(|k| fresh.steps.contains_key(&k.client) || k.newer.as_ref().is_some_and(|v| skipped.get(&k.client) != Some(v))).map(|k| k.client).collect()
}
pub fn shows(room: &Room) -> bool { !told(room).is_empty() }

pub fn start(cx: &mut Context<Room>) {
    cx.spawn(async move |this, cx| {
        // Not among the first things: opening the window goes before.
        cx.background_executor().timer(Duration::from_secs(8)).await;
        while this.update(cx, look).is_ok() { cx.background_executor().timer(Duration::from_secs(6 * 3600)).await; }
    }).detach();
}
pub fn look(room: &mut Room, cx: &mut Context<Room>) {
    let fresh = &mut room.parts.clients.fresh;
    if fresh.looking || fresh.busy() || cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some() { return; }
    fresh.looking = true;
    let (tell, heard) = futures::channel::oneshot::channel();
    std::thread::spawn(move || { let _ = tell.send(harness::look(&bruh_system::net::Internet)); });
    cx.spawn(async move |this, cx| {
        let found = heard.await.unwrap_or_default();
        let _ = this.update(cx, |room, cx| {
            let fresh = &mut room.parts.clients.fresh;
            fresh.looking = false;
            if fresh.busy() { return; }
            fresh.steps.clear();
            fresh.known = found;
            cx.notify();
        });
    }).detach();
}

/// Its program is answering somebody, and changing it then would cut the answer.
fn answering(room: &Room, client: Client) -> bool { room.desk.read(|s| !s.crew.live.is_empty() || s.live.values().any(|l| l.engine.client == client || l.engine.automatic())) }

pub fn update(room: &mut Room, client: Client, cx: &mut Context<Room>) {
    let fresh = &mut room.parts.clients.fresh;
    let Some(wanted) = fresh.of(client).and_then(|k| k.newer.clone()) else { return };
    if matches!(fresh.steps.get(&client), Some(Step::Waiting | Step::Updating | Step::Done)) { return; }
    fresh.steps.insert(client, Step::Waiting);
    cx.notify();
    cx.spawn(async move |this, cx| {
        loop {
            match this.update(cx, |room, cx| { let free = !answering(room, client); if free { room.parts.clients.fresh.steps.insert(client, Step::Updating); cx.notify(); } free }) { Ok(true) => break, Ok(false) => cx.background_executor().timer(Duration::from_secs(2)).await, Err(_) => return }
        }
        let (tell, heard) = futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            // Windows does not change a program that is open, and one that waits for a message still is.
            bruh_core::clients::retire(client);
            let done = harness::update(client, &wanted);
            // The list Codex keeps may bring the models of the new version.
            let list = (client == Client::Codex).then(|| std::fs::read_to_string(bruh_core::catalog::codex_home().join("models_cache.json")).unwrap_or_default());
            let _ = tell.send((done, list));
        });
        let (done, list) = heard.await.unwrap_or_else(|_| (Err(t!("No se pudo actualizar.").into()), None));
        let well = done.is_ok();
        let _ = this.update(cx, |room, cx| {
            let fresh = &mut room.parts.clients.fresh;
            match done {
                Ok(version) => {
                    if let Some(known) = fresh.known.iter_mut().find(|k| k.client == client) { (known.installed, known.newer) = (version, None); }
                    fresh.steps.insert(client, Step::Done);
                    if let Some(list) = list.filter(|l| !l.is_empty()) { room.parts.clients.lists.codex = list; }
                    room.body.chimes.play(Chime::On);
                    super::ask(room, client, cx);
                }
                Err(why) => { fresh.steps.insert(client, Step::Failed(why)); room.body.chimes.play(Chime::Fail); }
            }
            cx.notify();
        });
        if !well { return; }
        // Said, and gone.
        cx.background_executor().timer(Duration::from_secs(5)).await;
        let _ = this.update(cx, |room, cx| { let steps = &mut room.parts.clients.fresh.steps; if steps.get(&client) == Some(&Step::Done) { steps.remove(&client); cx.notify(); } });
    }).detach();
}
/// Puts these versions aside: only a newer one is told again. They stay in «Cuentas».
fn skip(room: &mut Room, cx: &mut Context<Room>) {
    let mut skipped: HashMap<Client, String> = room.body.prefs.get(SKIPPED).unwrap_or_default();
    let fresh = &mut room.parts.clients.fresh;
    fresh.steps.retain(|_, s| !matches!(s, Step::Failed(_)));
    skipped.extend(fresh.known.iter().filter_map(|k| Some((k.client, k.newer.clone()?))));
    room.body.prefs.set(SKIPPED, skipped);
    cx.notify();
}

/// The line over the foot of the bar.
pub fn line(room: &Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    let told = told(room);
    let first = *told.first()?;
    let l = Look::of(cx);
    let fresh = &room.parts.clients.fresh;
    let step = |want: fn(&Step) -> bool| told.iter().copied().filter(|c| fresh.steps.get(c).is_some_and(want)).collect::<Vec<_>>();
    let names = |of: &[Client]| match of { [one] => one.name().to_owned(), many => tf!("{n} programas", n = many.len()) };
    let (going, waiting, bad) = (step(|s| *s == Step::Updating), step(|s| *s == Step::Waiting), step(|s| matches!(s, Step::Failed(_))));
    let idle: Vec<Client> = told.iter().copied().filter(|c| !fresh.steps.contains_key(c)).collect();
    let small = |id: &'static str, words: &'static str| div().id(id).flex_none().h(px(22.0)).px(px(9.0)).flex().items_center().rounded(crate::look::corner::BUTTON).cursor_pointer().bg(l.ink.opacity(0.09)).hover(|d| d.bg(l.ink.opacity(0.15))).text_size(px(11.0)).font_weight(FontWeight::MEDIUM).text_color(l.ink).child(words);
    let spin = || bruh_ui::components::Spinner::new(l.soft).sized(12.0, 1.6).into_any_element();
    let (words, tip, end) = if !going.is_empty() { (tf!("Actualizando {name}…", name = names(&going)), String::new(), spin()) }
        else if !waiting.is_empty() { (tf!("{name}, al terminar", name = names(&waiting)), t!("Se actualiza cuando acabe la respuesta en curso").to_owned(), spin()) }
        else if !bad.is_empty() { (tf!("{name} no se actualizó", name = names(&bad)), String::new(), small("fresh-why", t!("Ver")).on_click(cx.listener(|room, _, window, cx| room.configure(Some(Page::Accounts), window, cx))).into_any_element()) }
        else if idle.is_empty() { (tf!("{name} al día", name = names(&told)), String::new(), glyph("check", 14.0, l.soft).into_any_element()) }
        else {
            let each: Vec<String> = idle.iter().filter_map(|c| { let k = fresh.of(*c)?; Some(format!("{} {} → {}", c.name(), k.installed, k.newer.as_ref()?)) }).collect();
            let words = match (&idle[..], fresh.of(first).and_then(|k| k.newer.clone())) { ([one], Some(version)) => format!("{} {version}", one.name()), _ => tf!("{n} nuevas", n = idle.len()) };
            let all = idle.clone();
            (words, each.join("\n"), small("fresh-go", t!("Actualizar")).on_click(cx.listener(move |room, _, _, cx| for client in &all { update(room, *client, cx) })).into_any_element())
        };
    let logos = div().flex().flex_none().items_center().children(told.iter().take(3).enumerate().map(|(i, c)| brand::logo(Some(*c), 15.0).when(i > 0, |d| d.ml(px(3.0)))));
    let said = div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(l.ink).child(words);
    let said = if tip.is_empty() { said.into_any_element() } else { crate::speech::tip("fresh-tip", tip).child(said).into_any_element() };
    let still = !fresh.busy() && (!idle.is_empty() || !bad.is_empty());
    Some(div().id("fresh-line").flex_none().mt(px(6.0)).h(px(ROW - 6.0)).pl(px(9.0)).pr(px(if still { 4.0 } else { 10.0 })).flex().items_center().gap(px(7.0)).rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.05))
        .child(logos).child(div().flex_1().min_w_0().child(said)).child(end)
        .when(still, |d| d.child(crate::speech::tip("fresh-later", t!("Ahora no")).child(crate::feel::stir("fresh-off", div().id("fresh-off").size(px(18.0)).flex().items_center().justify_center().rounded(crate::look::corner::SMALL).cursor_pointer().hover(|d| d.bg(l.ink.opacity(0.09))).child(glyph("x", 12.0, l.faint)).on_click(cx.listener(|room, _, _, cx| skip(room, cx)))))))
        .into_any_element())
}

/// What the row of «Cuentas» says under the name, and the button beside its state.
pub fn note(room: &Room, client: Client) -> String {
    let fresh = &room.parts.clients.fresh;
    match (fresh.steps.get(&client), fresh.of(client)) {
        (Some(Step::Failed(why)), _) => why.clone(),
        (_, Some(Known { installed, newer: Some(newer), .. })) => format!("/{} · {installed} → {newer}", client.command()),
        (_, Some(known)) => format!("/{} · {}", client.command(), known.installed),
        _ => format!("/{}", client.command()),
    }
}
#[cfg(feature = "puppet")]
pub fn pretend(room: &mut Room, rest: &str) {
    let fresh = &mut room.parts.clients.fresh;
    let one = |client, installed: &str, newer: Option<&str>| Known { client, installed: installed.into(), newer: newer.map(Into::into) };
    fresh.known = vec![one(Client::Grok, "1.0.112", Some("1.0.116")), one(Client::Claude, "2.1.357", (rest == "many").then_some("2.1.360")), one(Client::Codex, "0.180.0", None), one(Client::Opencode, "2.5.1", None)];
    fresh.steps = match rest { "going" => Some(Step::Updating), "waiting" => Some(Step::Waiting), "done" => Some(Step::Done), "failed" => Some(Step::Failed("EACCES: permission denied, mkdir '/opt/homebrew/lib/node_modules/@xai-official'".into())), _ => None }.map(|s| (Client::Grok, s)).into_iter().collect();
}
