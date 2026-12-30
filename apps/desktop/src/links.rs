//! The connectors in the window (`Sources/Connectors`): their page, the tray under the field and the one chosen for the next message.
mod chat;
mod apps;
mod dock;
mod logo;
mod page;
pub use chat::{answered, welcome_chosen};
pub use dock::tray;
pub use logo::{bare, brought, logo, mark};
pub use apps::{installed as app_icon, picture};
pub use page::{page, refresh_tool};

use crate::{room::Room, stage::{Shape, View}};
use bruh_core::connectors::Connector;
use gpui::{prelude::*, *};
use gpui_component::input::InputState;

#[derive(Default)]
pub struct State {
    /// The one that goes with the next message.
    pub chosen: Option<Connector>,
    /// The search of the card and the one of the big window: their words differ.
    search: Option<[Entity<InputState>; 2]>,
    /// The language their placeholders were written in.
    lang: Option<bruh_lang::Lang>,
    /// «Por conectar» instead of «Conectados», in the big one.
    pending: bool,
    /// Every app left to connect, and not only the first ones.
    all: bool,
    /// The page is on the screen, and so was the window: what is done once each time they appear.
    open: bool, seen: bool,
    scroll: ScrollHandle,
    _held: Vec<Subscription>,
}

/// What the two search fields say while empty.
pub(crate) const HINTS: [&str; 2] = [mark!("Buscar una app"), mark!("Buscar conectores")];

pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let search = HINTS.map(|hint| cx.new(|cx| InputState::new(window, cx).placeholder(bruh_lang::tr(hint))));
    room.parts.links._held = search.iter().map(|input| cx.observe(input, |_, _, cx| cx.notify())).collect();
    room.parts.links.search = Some(search);
    room.parts.links.lang = Some(bruh_lang::now());
    room.desk.connections.flow(room.body.prefs.on("flow", false));
    // A script looks at made up apps, never at those of whoever runs it.
    #[cfg(feature = "puppet")]
    if std::env::var_os("BRUH_SCRIPT").is_some() { room.desk.connections.pretend(vec![], vec![], ""); }
}

/// Each time the window is drawn: the list is asked for when it comes into sight, never while nobody looks.
pub fn over(room: &mut Room) {
    let shown = room.parts.stage.shape != Shape::Away;
    let s = &mut room.parts.links;
    if shown && !s.seen { room.desk.connections.refresh(false); }
    s.seen = shown;
    if room.parts.stage.view() != View::Connectors { s.open = false; }
}

pub fn choose(room: &mut Room, connector: Connector, window: &mut Window, cx: &mut Context<Room>) {
    room.parts.links.chosen = Some(connector);
    room.parts.stage.choosing = false;
    room.fields.text.update(cx, |f, cx| f.focus(window, cx));
    cx.notify();
}

/// Before a message leaves. False when what was chosen is gone, and it is said.
pub fn there(room: &mut Room, cx: &mut Context<Room>) -> bool {
    let Some(chosen) = &room.parts.links.chosen else { return true };
    if room.desk.connections.connectors().contains(chosen) { return true; }
    room.notice = Some(t!("Esa conexión ya no está disponible. Elige otra.").into());
    cx.notify();
    false
}

/// Orders of the photo scripts: `conectores perplexity [vacio]|demo|vacio|abrir|elegir <n>|quitar|pendientes|mas|buscar <t>|enlazando`.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "conectores" { return false; }
    let (word, more) = rest.split_once(' ').unwrap_or((rest, ""));
    let apps = || ["Google Flow", "Gmail", "Google Drive", "Google Calendar", "Notion", "GitHub", "Apple Music"].map(|n| Connector::new(format!("demo.{n}"), n)).to_vec();
    match word {
        "demo" => room.desk.connections.pretend(apps(), vec!["Canva".into(), "Slack".into(), "Linear".into()], ""),
        "error" => room.desk.connections.pretend(apps(), vec![], "No se pudieron consultar las apps de Codex. Revisa tu sesión."),
        "vacio" => room.desk.connections.pretend(vec![], vec![], ""),
        // Ones Bruh does not bring a logo for: those installed here show their own icon.
        "propias" => room.desk.connections.pretend(["Calculator", "Terminal", "Notes", "Una cualquiera"].map(|n| Connector::new(format!("demo.{n}"), n)).to_vec(), vec![], ""),
        // The user's own Perplexity, signed in with made up figures.
        "perplexity" => room.body.perplexity.stand(bruh_system::perplexity::Standing {
            included: (more != "vacio").then(|| (42.0, Some(bruh_system::words::now() + 70.0 * 3600.0))), credits: (more != "vacio").then_some((9340.0, None)), gift: (more != "vacio").then_some((81250.0, 105000.0)),
            modes: ["light", "standard", "high", "ultra"].map(|m| (m.into(), String::new())).to_vec(),
            models: [("uno", "Un modelo con un nombre bastante largo", vec![]), ("dos", "Modelo Dos", vec!["low".to_owned(), "high".into()])].map(|(id, label, efforts)| bruh_system::perplexity::Model { id: id.into(), label: label.into(), efforts }).to_vec(), page: String::new(), read: bruh_system::words::now() }),
        "enlazando" => room.desk.connections.pretend_link(more, "Abriendo el navegador…"),
        "largo" => { let c = Connector::new("demo.largo", "Una aplicación con un nombre larguísimo de verdad"); room.parts.links.chosen = Some(c); }
        "abrir" => { room.parts.stage.choosing = true; }
        "cerrar" => { room.parts.stage.choosing = false; }
        "elegir" => if let Some(c) = room.desk.connections.connectors().into_iter().find(|c| c.name == more) { choose(room, c, window, cx) },
        "quitar" => room.parts.links.chosen = None,
        "pendientes" => room.parts.links.pending = true,
        "mas" => room.parts.links.all = true,
        "buscar" => if let Some(search) = &room.parts.links.search { for input in search.clone() { input.update(cx, |f, cx| f.set_value(more.to_owned(), window, cx)); } },
        "bajar" => room.parts.links.scroll.scroll_to_bottom(),
        _ => return false,
    }
    cx.notify();
    true
}
