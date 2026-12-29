//! What can be done by voice. Simple things run at once and the rest goes to Bruh's chat, with its usual permissions.
use crate::wire::Provider;
use serde_json::{Value, json};

pub const DELEGATE: &str = "encargar_a_bruh";
/// They touch the user's files or tell what is on the screen, so the free service does not get them.
#[rustfmt::skip]
pub const PERSONAL: [&str; 15] = ["bruh_now", "read_screen", "search_files", "show_files", "open_item", "reveal_in_finder", "look_at_screen", "clipboard", "agenda", "read_page", "whats_in_front", "remember", "recall", "forget", "use_connector"];
/// Whole documents, which read aloud would send out or never end.
pub const LONG: [&str; 3] = ["read_file", "use_skill", "run_agents"];
/// They may wait for the user or for the screen, so the service waits for them longer.
#[rustfmt::skip]
const SLOW: [&str; 37] = [
    "bruh_now", "open_in_bruh", "find_images",
    "read_screen", "do_steps", "open_link", "screen_help", "look_at_screen", "point_at", "click", "type_text", "press_keys", "scroll", "window", "media", "clipboard", "quit_app", "read_page", "search_site", "find_media", "whats_in_front",
    "spotify", "write_on_screen", "add_design", "read_canvas", "use_connector", "use_skill", "run_agents", "tasks", "agenda", "add_event", "add_reminder", "timer", "add_note", "run_shortcut", "play_music", "send_message",
];
pub(crate) fn patience(name: &str) -> u32 {
    if SLOW.contains(&name) { 170_000 } else { 30_000 }
}
pub(crate) fn name(tool: &Value) -> &str {
    tool["name"].as_str().unwrap_or_default()
}

/// Of all the tools of Bruh, those that this service gets, and the errand to the chat.
/// Each one has `name`, `description` and `inputSchema`, as MCP writes them.
pub fn offered(provider: Provider, tools: &[Value]) -> Vec<Value> {
    let mut own: Vec<Value> = tools
        .iter()
        .filter(|tool| !LONG.contains(&name(tool)) && name(tool) != DELEGATE && (provider == Provider::Phonic || !PERSONAL.contains(&name(tool))))
        .cloned()
        .collect();
    own.push(json!({
        "name": DELEGATE,
        "description": format!("Encarga una tarea al modelo elegido en el chat: programar, editar archivos, ejecutar comandos, investigar, correo, calendario, documentos, o una tarea del {} de varios pasos que no puedas hacer tú con tus herramientas. Abrir apps, música, volumen, mensajes, notas, recordatorios y clics hazlos tú directamente, que es al instante. Avisará al terminar.", crate::talk::MACHINE),
        "inputSchema": {"type": "object", "properties": {"pedido": {"type": "string", "description": "El pedido del usuario, completo y con sus palabras"}}, "required": ["pedido"]},
    }));
    own
}

/// How much the chat lets Bruh do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// «Solo leer» or planning, with the name that the chat shows.
    Look(&'static str),
    Ask,
    Autonomous,
    Full,
}

/// What the voice has to know about its permissions, so that it neither asks aloud nor promises what it cannot do.
pub fn access(reach: Reach) -> String {
    match reach {
        Reach::Look(name) => format!(" El chat está en «{name}»: mira y explica, pero no cambies nada."),
        Reach::Full => " Tienes acceso total, como en el chat: haz lo que te pide sin pedir confirmación, y solo eso. Únicamente pagar muestra un botón.".into(),
        Reach::Autonomous => " Tienes acceso completo, como en el chat: haz lo que te pide sin preguntar antes si puede ser. Solo enviar, borrar, pagar o publicar muestran un botón.".into(),
        Reach::Ask => " Antes de usar una app aparece un botón para que él lo permita.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_free_service_gets_nothing_that_looks_into_files() {
        let all: Vec<Value> = PERSONAL.iter().chain(&LONG).chain(&["open_app"]).map(|name| json!({"name": name})).collect();
        let names = |p| offered(p, &all).iter().map(|t| name(t).to_owned()).collect::<Vec<_>>();
        let (free, paid) = (names(Provider::Gemini), names(Provider::Phonic));
        assert!(PERSONAL.iter().all(|p| !free.iter().any(|n| n == p) && paid.iter().any(|n| n == p)));
        assert!(!paid.contains(&"read_file".into()) && free.contains(&DELEGATE.into()) && free.contains(&"open_app".into()));
        assert!(patience("open_link") == 170_000 && patience("open_app") == 30_000);
    }
}
