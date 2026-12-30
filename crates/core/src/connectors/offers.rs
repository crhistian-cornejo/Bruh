//! What can be connected and is not yet (`ConnectorOffer.swift`).
use super::{Connector, SERVER_MARK, key, title};
use crate::model::Client;

/// The sign-in it takes: a server of Claude, one of the user's in Codex, an app of the Codex shop, or a server that is added to
/// Claude Code first, by its address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way { Claude(String), Server(String), Plugin(&'static str), Remote(&'static str), /** Bruh signs in himself, with no client. */ Own }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer { pub name: String, pub line: String, pub way: Way }
impl Offer {
    pub fn id(&self) -> String { key(&self.name) }
    pub fn client(&self) -> Client { if matches!(self.way, Way::Claude(_) | Way::Remote(_)) { Client::Claude } else { Client::Codex } }
    pub fn verb(&self) -> &'static str { if matches!(self.way, Way::Plugin(_)) { t!("Instalar") } else { t!("Iniciar sesión") } }
}

/// Name, what it does and its name in the shop of Codex, when it has one there.
pub const CATALOGUE: [(&str, &str, Option<&str>); 36] = [
    ("Canva", mark!("Crea y edita diseños"), Some("canva")),
    ("Figma", mark!("Lee y crea diseños"), Some("figma")),
    ("Spotify", mark!("Busca música y crea listas"), Some("plugin_asdk_app_68de829bf7648191acd70a907364c67c")),
    ("Adobe", mark!("Retoca fotos, vídeos y PDF"), Some("plugin_asdk_app_69312da8e4dc81919370cb86fd172b6c")),
    ("Vercel", mark!("Publica y revisa tus webs"), Some("vercel")),
    ("Slack", mark!("Busca en tus canales"), Some("slack")),
    ("Linear", mark!("Tareas de producto"), Some("linear")),
    ("Supabase", mark!("Consulta tus bases de datos"), Some("supabase")),
    ("Stripe", mark!("Cobros, clientes y facturas"), Some("stripe")),
    ("Buffer", mark!("Programa tus publicaciones"), Some("buffer")),
    ("Metricool", mark!("Métricas de tus redes"), Some("plugin_asdk_app_69d73fc8aa5c8191bec1583760b130c7")),
    ("DeepL", mark!("Traduce textos y archivos"), Some("plugin_asdk_app_6a4df46ad864819185a140122a0f835d")),
    ("Dropbox", mark!("Busca en tus archivos"), Some("plugin_asdk_app_69b31dc2110c8191b8b47dc98fe5a052")),
    ("Hugging Face", mark!("Modelos, datos y demos"), Some("huggingface")),
    ("Airtable", mark!("Tablas y bases de datos"), Some("airtable")),
    ("Trello", mark!("Tableros y tarjetas"), Some("plugin_asdk_app_6a20b18a639081918c1b438f8381b27e")),
    ("Todoist", mark!("Tus listas de tareas"), Some("plugin_asdk_app_6943b73823548191a9f9216c6790c453")),
    ("Miro", mark!("Pizarras y diagramas"), Some("plugin_asdk_app_6a392799cb58819185f82dc01ac13dad")),
    ("Asana", mark!("Tareas y proyectos"), Some("asana")),
    ("Atlassian", mark!("Jira y Confluence"), Some("plugin_asdk_app_6a83901dde988191b3f3cefdcc19acfa")),
    ("ClickUp", mark!("Tareas y documentos"), Some("clickup")),
    ("monday.com", mark!("Proyectos y CRM"), Some("monday-com")),
    ("Netlify", mark!("Publica y revisa tus webs"), Some("netlify")),
    ("Cloudflare", mark!("Dominios, Workers y datos"), Some("plugin_asdk_app_6abc2a9552748191b465859a06e90da3")),
    ("Neon", mark!("Bases de datos Postgres"), None),
    ("Sentry", mark!("Errores de tus apps"), None),
    ("Perplexity", mark!("Investiga y crea con tu plan"), None),
    ("Microsoft Teams", mark!("Resume chats y reuniones"), Some("teams")),
    ("Microsoft Outlook Calendar", mark!("Tu agenda de Outlook"), Some("outlook-calendar")),
    ("Zoom", mark!("Resúmenes de tus reuniones"), Some("zoom")),
    ("Granola", mark!("Notas de tus reuniones"), Some("granola")),
    ("Box", mark!("Busca en tus archivos"), Some("box")),
    ("HubSpot", mark!("Clientes y ventas"), Some("hubspot")),
    ("Amplitude", mark!("Analítica de producto"), None),
    ("Datadog", mark!("Métricas y alertas"), None),
    ("Hex", mark!("Cuadernos de datos"), None),
];

/// Servers their own makers keep, with the sign-in in the browser: nothing to install and no key to paste.
pub const REMOTE: [(&str, &str); 3] = [
    ("Cloudflare", "https://mcp.cloudflare.com/mcp"),
    ("Neon", "https://mcp.neon.tech/mcp"),
    ("Sentry", "https://mcp.sentry.dev/mcp"),
];

/// `claude` and `servers` are the ones that only lack a sign-in; `connected`, the ones there already are. `here` says whether
/// Claude Code is on this computer: without it, what it would add is offered by Codex when it can.
pub fn offers(claude: &[String], servers: &[String], connected: &[Connector], here: bool) -> Vec<Offer> {
    let mut taken: Vec<String> = connected.iter().map(|c| key(&c.name)).collect();
    let mut all: Vec<Offer> = Vec::new();
    let mut add = |all: &mut Vec<Offer>, name: String, way: Way| {
        let known = CATALOGUE.iter().find(|c| key(c.0) == key(&name));
        // What Claude Code lists of its own plugins is only offered when it is a known app.
        if known.is_none() && matches!(&way, Way::Claude(s) if s.starts_with(SERVER_MARK)) { return; }
        let id = key(&name);
        if taken.contains(&id) { return; }
        taken.push(id);
        let offer = Offer { name: known.map(|k| k.0.into()).unwrap_or(name), line: String::new(), way };
        let line = known.map(|k| bruh_lang::tr(k.1).into()).unwrap_or_else(|| tf!("Ya está en {}", offer.client().name()));
        all.push(Offer { line, ..offer });
    };
    for one in claude.iter().filter(|c| !c.starts_with(SERVER_MARK)).chain(claude.iter().filter(|c| c.starts_with(SERVER_MARK))) { add(&mut all, title(one), Way::Claude(one.clone())); }
    for server in servers { add(&mut all, title(&format!("{SERVER_MARK}{server}")), Way::Server(server.clone())); }
    if here { for (name, address) in REMOTE { add(&mut all, name.into(), Way::Remote(address)); } }
    for (name, _, plugin) in CATALOGUE { if let Some(plugin) = plugin { add(&mut all, name.into(), Way::Plugin(plugin)); } }
    all.sort_by_key(|o| CATALOGUE.iter().position(|c| key(c.0) == o.id()).unwrap_or(900));
    all
}
