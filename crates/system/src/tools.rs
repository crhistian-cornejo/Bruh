//! The tools of every day as the models see them, with the words of Bruh (`Toolbox.swift`), and the two of music that are not
//! of [`daily`](crate::daily): `media` and `spotify`.
use crate::{Done, music::{self, Control, Players, finder}, net::Net, words::quoted};
use serde_json::{Value, json};

/// The music ones; the rest of the list is [`daily::NAMES`](crate::daily::NAMES).
pub const MUSIC: [&str; 3] = ["media", "spotify", "find_media"];

fn tool(name: &str, text: &str, fields: Value, needed: &[&str], reads: bool) -> Value {
    json!({"name": name, "description": text, "inputSchema": {"type": "object", "properties": fields, "required": needed},
           "annotations": {"readOnlyHint": reads, "destructiveHint": false, "openWorldHint": false}, "_meta": {"anthropic/alwaysLoad": true}})
}

/// What is offered on this computer. Windows has neither Shortcuts nor a way to order Spotify.
pub fn list() -> Vec<Value> {
    let text = json!({"type": "string"});
    let mut all = vec![
        tool("agenda", "Lo que hay en el calendario del usuario.", json!({"days": {"type": "integer", "description": "1 si se omite: hoy"}, "from": {"type": "string", "description": "Fecha de inicio, 2026-12-15"}}), &[], true),
        tool("add_event", "Añade un evento al calendario.", json!({"title": text, "start": {"type": "string", "description": "Hora local, 2026-12-15T09:30"}, "minutes": {"type": "integer", "description": "60 si se omite"}}), &["title", "start"], false),
        tool("add_reminder", "Crea un recordatorio, con aviso si lleva fecha.", json!({"title": text, "due": {"type": "string", "description": "Hora local, 2026-12-15T09:30"}}), &["title"], false),
        tool("timer", "Pone un temporizador que avisa en voz alta. Con minutes 0 lo quita.", json!({"minutes": {"type": "number"}, "label": text}), &["minutes"], false),
        tool("add_note", "Guarda una nota en la app Notas.", json!({"title": text, "text": text}), &["text"], false),
        tool("play_music", "Pone música en el reproductor propio de Bruh, que no necesita Spotify, Apple Music ni un navegador: una canción, un artista, un género o un ánimo («algo tranquilo para concentrarme»). Una sola llamada busca, la pone a sonar y deja más en cola. Úsala siempre que pidan música; no abras Spotify, YouTube ni ninguna web salvo que el usuario nombre esa app.", json!({"query": text}), &["query"], false),
        tool("media", "Controla la música que suena en Bruh: pausa, siguiente o anterior.", json!({"action": {"type": "string", "enum": ["play_pause", "next", "previous"]}}), &["action"], false),
        tool("find_media", "Encuentra una canción, un álbum, un artista o un vídeo y da su enlace exacto, en un segundo. Úsala siempre que el usuario busque música o vídeos, antes que buscar en la web. Al poner el enlace en la respuesta, el chat lo muestra como un reproductor con portada que se abre en Spotify, Apple Music o YouTube con un clic.",
            json!({"query": {"type": "string", "description": "Artista y título. Con latest, solo el artista"}, "what": {"type": "string", "enum": finder::WHATS, "description": "song si se omite. latest: lo último que publicó un artista"},
                   "service": {"type": "string", "enum": ["spotify", "apple_music", "youtube"], "description": "El que nombró el usuario. Si no dijo ninguno, omítelo"}}), &["query"], true),
        tool("send_message", "Envía un mensaje por WhatsApp o Mensajes (iMessage) a un contacto por su nombre, o a un número. El usuario ve a quién y qué antes de enviarlo. Úsala en vez de mirar o escribir en esas apps.",
            json!({"to": {"type": "string", "description": "Nombre como está en Contactos, o el número"}, "text": text, "app": {"type": "string", "description": "whatsapp o mensajes. whatsapp si se omite"}}), &["to", "text"], false),
    ];
    if !cfg!(windows) {
        all.push(tool("run_shortcut", "Ejecuta un atajo de la app Atajos. Sin name, los enumera. El usuario lo aprueba.", json!({"name": text}), &[], false));
        all.push(tool("spotify", "Maneja la app Spotify, solo si el usuario la nombra o pide sus favoritas; para poner música usa play_music. liked: reproduce tus canciones favoritas desde la número position. search: abre la búsqueda de query. uri: reproduce un spotify:… o enlace. shuffle/repeat con on. volume con level. now: lo que suena.",
            json!({"action": {"type": "string", "enum": ["liked", "search", "uri", "shuffle", "repeat", "volume", "now"]}, "query": text, "uri": text, "position": {"type": "integer"}, "on": {"type": "boolean"}, "level": {"type": "integer"}}), &["action"], false));
    }
    all
}

const NOW: &str = "if player state is stopped then return \"\"\nreturn name of current track & \", de \" & artist of current track";
/// One order to Spotify by AppleScript. The words travel as arguments, never inside the script.
fn tell(body: &str, words: &[&str]) -> (bool, String) {
    let script = format!("on run argv\ntell application \"Spotify\"\n{body}\nend tell\nend run");
    let (good, said) = crate::process::run("/usr/bin/osascript", &[&["-e", &script], words].concat(), 30.0);
    (good, said.trim().to_owned())
}

/// `find_media`: it only looks, on the internet.
pub fn find(net: &dyn Net, players: &dyn Players, country: &str, input: &Value) -> Done<String> {
    let text = |key: &str| input[key].as_str().unwrap_or("").trim().to_owned();
    let (query, what) = (text("query"), Some(text("what")).filter(|w| !w.is_empty()).unwrap_or("song".into()));
    if query.is_empty() { return Err("Falta query.".into()) }
    let service = finder::service(&text("service"), &what, "Auto", players.installed("Spotify"));
    finder::find(net, &query, &what, service, None, country).ok_or("No encontré eso. Prueba con el artista y el título.".into())
}

/// `media` and `spotify`. It takes seconds: never on the thread that draws.
pub fn music(players: &dyn Players, name: &str, input: &Value) -> Done<String> {
    let action = input["action"].as_str().unwrap_or("");
    if name == "media" {
        let control = match action { "play_pause" => Control::Toggle, "next" => Control::Next, "previous" => Control::Previous, _ => return Err("Acciones: play_pause, next, previous.".into()) };
        let app = if players.open("Music") && !players.open("Spotify") { "Music" } else { "Spotify" };
        if !players.open(app) && !players.wake(app) { return Err("No encontré un reproductor.".into()) }
        return match players.read(app, control) {
            Ok(Some(song)) => Ok(format!("{}: {} — {}", if song.playing { "Suena" } else { "En pausa" }, song.title, song.artist)),
            Ok(None) => Ok("Hecho.".into()),
            Err(_) => Err("macOS no dejó controlar la música. Hace falta permitirlo en Privacidad → Automatización.".into()),
        };
    }
    if cfg!(windows) { return Err("En Windows no puedo manejar Spotify así. Usa media.".into()) }
    if !players.installed("Spotify") { return Err("Spotify no está instalado.".into()) }
    // Behind everything: an order to a closed app would bring it to the front.
    if action != "search" && !players.wake("Spotify") { return Err("Spotify no respondió.".into()) }
    let done = |body: &str, words: &[&str]| { let (good, said) = tell(body, words); if good { Ok(said) } else { Err("Spotify no respondió.".to_string()) } };
    match action {
        "liked" => music::liked(input["position"].as_u64().unwrap_or(1) as usize),
        "uri" => {
            let uri = input["uri"].as_str().filter(|u| u.starts_with("spotify:") || u.contains("open.spotify.com")).ok_or("Falta uri, como spotify:album:… o un enlace de open.spotify.com.")?;
            let said = done(&format!("play track (item 1 of argv)\ndelay 0.8\n{NOW}"), &[uri])?;
            Ok(if said.is_empty() { "Hecho.".into() } else { format!("Suena: {said}") })
        }
        "shuffle" | "repeat" => {
            let on = input["on"].as_bool().unwrap_or(true);
            done(&format!("set {} to {on}", if action == "shuffle" { "shuffling" } else { "repeating" }), &[])?;
            Ok(format!("{} {}.", if action == "shuffle" { "Aleatorio" } else { "Repetir" }, if on { "activado" } else { "desactivado" }))
        }
        "volume" => {
            let level = input["level"].as_i64().unwrap_or(50).clamp(0, 100).to_string();
            done("set sound volume to (item 1 of argv as integer)", &[&level])?;
            Ok(format!("Volumen de Spotify al {level} %."))
        }
        "now" => { let said = done(NOW, &[])?; Ok(if said.is_empty() { "No suena nada en Spotify.".into() } else { format!("Suena: {said}") }) }
        "search" => {
            let query = input["query"].as_str().unwrap_or("").trim();
            if query.is_empty() { return Err("Falta query.".into()) }
            if !players.visit(&format!("spotify:search:{}", quoted(query))) { return Err("No pude abrir Spotify.".into()) }
            Ok(format!("Abrí la búsqueda de «{query}» en Spotify. Falta pulsar el resultado: puedes usar click o point_at."))
        }
        _ => Err("Acciones: liked (position), search (query), uri, shuffle, repeat, volume, now.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_tool_of_every_day_has_its_schema() {
        let all = list();
        let names: Vec<&str> = all.iter().filter_map(|t| t["name"].as_str()).collect();
        for name in crate::daily::NAMES.into_iter().chain(MUSIC) {
            assert!(names.contains(&name) || cfg!(windows) && ["run_shortcut", "spotify"].contains(&name), "{name}");
        }
        assert!(music(&*music::players(), "media", &json!({"action": "stop"})).is_err());
    }
}
