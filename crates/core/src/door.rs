//! The browser for the agent. Its client starts `bruh-native mcp <file>`, which talks to the open app through a door on this
//! same computer. The file has the port and a pass that only lasts for that turn, and nobody else can read it.
pub mod chat;
pub mod shell;

use crate::{Done, store, text};
use serde_json::{Value, json};
use std::{collections::HashMap, io::{BufRead, BufReader, Write}, net::{TcpListener, TcpStream}, path::{Path, PathBuf}, sync::{Arc, Mutex}, time::Duration};

/// What does the work: opens, reads, presses. It says for which conversation.
pub type Page = Arc<dyn Fn(&str, &str, &Value) -> Done<Vec<Part>> + Send + Sync>;
/// What a tool gives back: words, or a picture in base64.
pub enum Part { Text(String), Png(String), Jpeg(String) }
impl From<String> for Part { fn from(text: String) -> Part { Part::Text(text) } }
pub struct Door { tools: Value, port: u16, folder: PathBuf, passes: Passes }
/// How the file of the pass of a client of outside begins (`clients::perplexity::here`).
pub(crate) const OUT: &str = "afuera-";
/// Each pass: for whom, and the only tools it may use when it is not all of them.
type Passes = Arc<Mutex<HashMap<String, (String, Option<&'static [&'static str]>)>>>;
impl Door {
    /// `more` are the tools of the computer, beside the ones of the browser.
    pub fn open(folder: PathBuf, more: &Value, page: Page) -> Done<Door> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let passes = Passes::default();
        let known = passes.clone();
        std::thread::spawn(move || for stream in listener.incoming().flatten() {
            let (known, page) = (known.clone(), page.clone());
            std::thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                let mut line = String::new();
                if BufReader::new(std::io::Read::take(&stream, 1 << 20)).read_line(&mut line).is_err() { return; }
                let ask: Value = serde_json::from_str(&line).unwrap_or_default();
                let who = known.lock().unwrap().get(text(&ask, "pass")).cloned();
                let reply = match who {
                    Some((_, Some(only))) if only == crate::clients::perplexity::here::TOOLS && !only.contains(&text(&ask, "tool")) => Err("Esa herramienta no se usa desde aquí.".into()),
                    Some((_, Some(only))) if only == crate::desk::console::TOOLS && !only.contains(&text(&ask, "tool")) => Err("Esa herramienta no se usa desde aquí.".into()),
                    Some((_, Some(only))) if !only.contains(&text(&ask, "tool")) => Err("En una automatización no hay nadie delante, así que esa herramienta no se usa.".into()),
                    Some((chat, _)) => page(&chat, text(&ask, "tool"), &ask["input"]),
                    None => Err("Ese permiso ya no sirve.".into()),
                };
                let reply = match reply { Ok(said) => json!({"ok": true, "content": said.iter().map(|p| match p { Part::Text(t) => json!({"type": "text", "text": t}), Part::Png(d) => json!({"type": "image", "data": d, "mimeType": "image/png"}), Part::Jpeg(d) => json!({"type": "image", "data": d, "mimeType": "image/jpeg"}) }).collect::<Vec<_>>()}), Err(why) => json!({"ok": false, "content": [{"type": "text", "text": why}]}) };
                let _ = (&stream).write_all(format!("{reply}\n").as_bytes());
            });
        });
        let mut tools = tools();
        if let Some(all) = tools.as_array_mut() { if cfg!(target_os = "macos") { all.push(places()); } all.push(here()); all.push(phone_link()); all.push(list_peers()); all.push(remote_thread()); all.extend(crate::phone::tools()); }
        if let (Some(all), Some(more)) = (tools.as_array_mut(), more.as_array()) { all.extend(more.iter().cloned()); }
        Ok(Door { tools, port, folder, passes })
    }
    /// A pass for a turn of that conversation.
    pub fn pass(&self, chat: &str) -> Done<Pass> { self.pass_for(chat, None) }
    /// The same, always in the same file: the program of a conversation waits between turns and was started with that path. The
    /// pass in it is new each time and goes away with its turn, so while it waits it can use nothing.
    pub fn pass_again(&self, chat: &str) -> Done<Pass> { self.write(chat, None, self.folder.join(format!("charla-{chat}.json"))) }
    /// The one of a client that works here from its own cloud: only the tools of the work, and always in the same file, that is
    /// not the one of the others. Its session was told where it is.
    pub fn pass_out(&self, chat: &str) -> Done<Pass> { self.write(chat, Some(crate::clients::perplexity::here::TOOLS), self.folder.join(format!("{OUT}{chat}.json"))) }
    /// The one of the terminal of the user, in a file it knows. It lasts until it is turned off or Bruh closes.
    pub(crate) fn pass_at(&self, path: PathBuf) -> Done<Pass> { self.write(crate::desk::CONSOLE, Some(crate::desk::console::TOOLS), path) }
    /// The same, for some tools only: the others are neither listed nor obeyed.
    pub fn pass_for(&self, chat: &str, only: Option<&'static [&'static str]>) -> Done<Pass> {
        self.write(chat, only, self.folder.join(format!("{}.json", crate::model::id())))
    }
    /// The file of that conversation before its turn, with the names of the tools and no pass: who starts early learns them, and can
    /// use none until the turn begins.
    pub fn sketch(&self, chat: &str) -> Done<PathBuf> {
        let path = self.folder.join(format!("charla-{chat}.json"));
        store::write(&path, json!({"port": self.port, "pass": "", "tools": self.tools.as_array().map(|all| all.iter().map(loaded).collect::<Vec<_>>())}).to_string().as_bytes())?;
        Ok(path)
    }
    fn write(&self, chat: &str, only: Option<&'static [&'static str]>, path: PathBuf) -> Done<Pass> {
        let pass = format!("{}{}", crate::model::id(), crate::model::id());
        store::write(&path, json!({"port": self.port, "pass": pass, "tools": self.tools.as_array().map(|all| all.iter().filter(|t| only.is_none_or(|o| o.contains(&text(t, "name")))).map(|t| if only.is_some() { t.clone() } else { loaded(t) }).collect::<Vec<_>>())}).to_string().as_bytes())?;
        self.passes.lock().unwrap().insert(pass.clone(), (chat.into(), only));
        Ok(Pass { path, pass, passes: self.passes.clone(), left: Default::default() })
    }
}
/// The ones nearly every conversation uses. Each tool that is loaded whole is read again with every message, so Claude is only told
/// the names of the others and asks for the one it needs.
const ALWAYS: [&str; 5] = ["tasks", "show_files", "background", "use_skill", "ask_user"];
fn loaded(tool: &Value) -> Value {
    let mut tool = tool.clone();
    if let Some(t) = tool.as_object_mut() { t.remove("_meta"); }
    if ALWAYS.contains(&text(&tool, "name")) { tool["_meta"] = json!({"anthropic/alwaysLoad": true}); }
    tool
}
/// It stops working when it is dropped.
pub struct Pass { pub path: PathBuf, pass: String, passes: Passes, /** Another pass is in that file now. */ left: std::cell::Cell<bool> }
impl Pass { pub(crate) fn leave_file(&self) { self.left.set(true); } }
impl Drop for Pass { fn drop(&mut self) { self.passes.lock().unwrap().remove(&self.pass); if !self.left.get() { let _ = std::fs::remove_file(&self.path); } } }

/// Only pages of this computer: what runs there is the user's own.
pub fn local(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://")) else { return false };
    let place = rest.split(['/', '?', '#', '\\']).next().unwrap_or("");
    if place.contains('@') { return false; }
    let host = if let Some(end) = place.strip_prefix('[') { end.split(']').next().unwrap_or("") } else { place.split(':').next().unwrap_or("") }.to_lowercase();
    host == "localhost" || host.ends_with(".localhost") || host == "127.0.0.1" || host == "::1"
}
/// The same address by its name: this computer is always `localhost`, however the server or a model wrote it.
fn named(url: String) -> String {
    let Some((scheme, rest)) = url.split_once("://") else { return url };
    let end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
    let (place, after) = rest.split_at(end);
    for number in ["127.0.0.1", "0.0.0.0", "[::1]", "[::]"] {
        if let Some(port) = place.strip_prefix(number).filter(|p| p.is_empty() || p.starts_with(':')) { return format!("{scheme}://localhost{port}{after}"); }
    }
    url
}
/// What the user types: «3000», «localhost:3000/x».
pub fn address(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let full = if raw.is_empty() { return None } else if raw.chars().all(|c| c.is_ascii_digit()) { format!("http://localhost:{raw}") } else if raw.contains("://") { raw.into() } else { format!("http://{raw}") };
    let full = named(full);
    local(&full).then_some(full)
}

/// Looking for places needs the maps of the system, so only the Mac offers it. It reads and changes nothing.
fn places() -> Value {
    json!({"name": "places_search", "description": "Busca sitios reales en los mapas del Mac (restaurantes, hoteles, tiendas, museos…): devuelve nombre, dirección, coordenadas, categoría, teléfono y web. Para lo que esté cerca del usuario, pide antes my_location y pasa su lat y lon.",
        "inputSchema": {"type": "object", "properties": {"query": {"type": "string", "description": "Qué buscar: «cevicherías», «hotel con piscina»"}, "near": {"type": "string", "description": "Dónde, con ciudad y país para no confundir: «Barranco, Lima, Perú»"}, "lat": {"type": "number", "description": "En vez de near: buscar alrededor de este punto, lo más cercano primero"}, "lon": {"type": "number"}}, "required": ["query"]},
        "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": true}})
}
/// Where the user is: of the phone when they write from it, and if not, of this computer. The system asks them the first time.
fn here() -> Value {
    json!({"name": "my_location", "description": "Dice dónde está el usuario ahora: lat, lon, precisión en metros y dirección. Si escribe desde su móvil, es la del móvil; si no, la del equipo. Úsala solo cuando pida algo cerca de él, desde donde está o que dependa de su zona. El sistema le pide permiso la primera vez.",
        "inputSchema": {"type": "object", "properties": {}}, "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false}})
}
/// Checks the phone link status and, if missing/expired/limited, surfaces a one-click recovery card on the computer.
fn phone_link() -> Value {
    json!({"name": "request_phone_link", "description": "Comprueba el enlace con el móvil del usuario y, si falta, caducó o tiene menos permiso del necesario, muestra en Bruh una tarjeta de un clic para emparejar, renovar o ampliar el acceso con aviso claro de alcance. Nunca cambia permisos por sí sola.",
        "inputSchema": {"type": "object", "properties": {
            "access": {"type": "string", "enum": ["view", "write", "all"], "description": "Nivel necesario (view, write o all). Por defecto write."},
            "reason": {"type": "string", "description": "Motivo corto que verá el usuario en la tarjeta."}
        }}, "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false}})
}
/// Lists linked Bruh peer computers/servers, their health, capabilities and recent conversations.
fn list_peers() -> Value {
    json!({"name": "list_peers", "description": "Lista otros ordenadores o servidores enlazados con Bruh (su estado de salud, acceso, capacidades y conversaciones recientes). Bloqueada en turnos llegados por un enlace remoto (linkFence).",
        "inputSchema": {"type": "object", "properties": {
            "refresh": {"type": "boolean", "description": "Si es true, consulta en vivo el estado actual de cada equipo."}
        }}, "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false}})
}
/// Starts, reads, adopts (in place with claim_id fencing), messages, stops or releases a thread on a linked peer computer.
fn remote_thread() -> Value {
    json!({"name": "remote_thread", "description": "Dirige conversaciones en otro ordenador enlazado con Bruh sin mover su repo ni su historial: crear un hilo nuevo (new), leerlo (read), adoptarlo en su sitio con claim_id (adopt), enviarle un mensaje (send), detenerlo (stop) o soltarlo (release). Si el enlace caducó o falta permiso, muestra una tarjeta de recuperación en un clic. Bloqueada en turnos llegados por enlace remoto (linkFence).",
        "inputSchema": {"type": "object", "properties": {
            "peer": {"type": "string", "description": "Nombre o id del equipo enlazado"},
            "action": {"type": "string", "enum": ["new", "read", "adopt", "send", "stop", "release"], "description": "Qué hacer en el otro equipo"},
            "talk": {"type": "string", "description": "Id de la conversación remota (requerido para read, adopt, send, stop, release)"},
            "text": {"type": "string", "description": "Mensaje a enviar (para new y send)"},
            "project": {"type": "string", "description": "Id de proyecto remoto opcional (para new)"},
            "claim_id": {"type": "string", "description": "El claim_id devuelto por adopt (recomendado en send/stop/release para respetar el control local)"}
        }, "required": ["peer", "action"]}})
}
fn tools() -> Value {
    let make = |name: &str, about: &str, fields: Value, need: Value| json!({"name": name, "description": about, "inputSchema": {"type": "object", "properties": fields, "required": need}});
    json!([
        make("web_open", "Abre una página de este equipo (localhost) en el navegador de Bruh, a la vista del usuario, y dice qué hay en ella. Primero arranca el servidor. También abre la https de un sitio para el que el usuario te dejó un acceso (web_logins).", json!({"url": {"type": "string"}}), json!(["url"])),
        make("web_read", "Dice qué hay ahora en la página abierta: textos, botones y campos, cada uno con su referencia.", json!({}), json!([])),
        make("web_click", "Pulsa un elemento de la página por su referencia, y dice cómo queda.", json!({"ref": {"type": "string"}}), json!(["ref"])),
        make("web_type", "Escribe en un campo por su referencia. Con enter, además lo envía.", json!({"ref": {"type": "string"}, "text": {"type": "string"}, "enter": {"type": "boolean"}}), json!(["ref", "text"])),
        make("phone_open", "Enciende el emulador de Android o el simulador de iPhone dentro de Bruh, en su panel (el usuario lo abre cuando quiera). Si no hay ninguno, lo crea. Después míralo y úsalo con phone_look, phone_tap, phone_type y phone_swipe. Es la única forma de abrir uno: no lances «emulator» ni abras Simulator.app.", json!({"system": {"type": "string", "enum": ["android", "iphone"]}, "name": {"type": "string", "description": "Cuál, si el usuario lo dijo: «Pixel 10»"}}), json!(["system"])),
        make("web_console", "Los mensajes y errores de la consola de la página abierta.", json!({}), json!([])),
        make("web_look", "Una foto de lo que se ve ahora en la página abierta, para juzgar su diseño. Con width la ves a ese ancho (390 móvil, 820 tableta, 1280 ordenador) y luego queda como estaba. Para el resto de la página, usa antes web_scroll.", json!({"width": {"type": "integer", "minimum": 240, "maximum": 1920, "description": "Ancho en px. Sin él, el que tiene"}}), json!([])),
        make("web_scroll", "Desplaza la página abierta casi una pantalla arriba o abajo, o hasta un elemento por su referencia, y dice qué parte se ve.", json!({"to": {"type": "string", "enum": ["up", "down"]}, "ref": {"type": "string", "description": "Hasta este elemento, en vez de to"}}), json!([])),
        make("web_comments", "Los comentarios que el usuario dejó sobre elementos de su página y los cambios de texto y estilo que probó en ella, con su selector y el antes y el después. Esos cambios solo están en el navegador: llévalos al código fuente. Con resolve marcas uno como resuelto cuando esté hecho.", json!({"resolve": {"type": "integer", "description": "El número del que ya está hecho"}}), json!([])),
    ])
}
fn call(file: &Path, name: &str, input: &Value) -> Done<Value> {
    let at: Value = serde_json::from_slice(&std::fs::read(file).map_err(|_| "La tarea ya terminó.")?).map_err(|e| e.to_string())?;
    let stream = TcpStream::connect(("127.0.0.1", at["port"].as_u64().unwrap_or(0) as u16)).map_err(|_| "Bruh no está abierto.")?;
    (&stream).write_all(format!("{}\n", json!({"pass": at["pass"], "tool": name, "input": input})).as_bytes()).map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line).map_err(|e| e.to_string())?;
    let reply: Value = serde_json::from_str(&line).map_err(|_| "Bruh no contestó.")?;
    if reply["ok"] == true { Ok(reply["content"].clone()) } else { Err(text(&reply["content"][0], "text").into()) }
}
/// The other side: what the client starts. It reads and answers MCP by the standard input and output.
pub fn serve(file: &Path) {
    let (input, mut output) = (std::io::stdin(), std::io::stdout());
    for line in input.lock().lines().map_while(Result::ok) {
        let Ok(ask) = serde_json::from_str::<Value>(&line) else { continue };
        if ask["id"].is_null() { continue; }
        let params = &ask["params"];
        let result = match text(&ask, "method") {
            "initialize" => json!({"protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities": {"tools": {}}, "serverInfo": {"name": "bruh", "version": env!("CARGO_PKG_VERSION")}}),
            "tools/list" => json!({"tools": std::fs::read(file).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| v["tools"].clone()).unwrap_or_else(|| json!([]))}),
            "tools/call" => match call(file, text(params, "name"), &params["arguments"]) { Ok(said) => json!({"content": said, "isError": false}), Err(why) => json!({"content": [{"type": "text", "text": why}], "isError": true}) }
            "ping" => json!({}),
            _ => { let _ = writeln!(output, "{}", json!({"jsonrpc": "2.0", "id": ask["id"], "error": {"code": -32601, "message": "Method not found"}})); let _ = output.flush(); continue }
        };
        let _ = writeln!(output, "{}", json!({"jsonrpc": "2.0", "id": ask["id"], "result": result}));
        let _ = output.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_is_always_used_is_loaded_whole() {
        let whole = |t: Value| loaded(&t)["_meta"]["anthropic/alwaysLoad"] == true;
        assert!(whole(json!({"name": "tasks"})));
        assert!(!whole(json!({"name": "click", "_meta": {"anthropic/alwaysLoad": true}})));
    }
    #[test]
    fn only_this_computer() {
        for good in ["http://localhost:3000/a", "http://127.0.0.1", "https://app.localhost:1/x?y", "http://[::1]:80/"] { assert!(local(good), "{good}"); }
        for bad in ["http://localhost.evil.com", "http://localhost@evil.com", "http://evil.com/localhost", "file:///etc/passwd", "http://evil.com#localhost", "javascript:1", "http://evil.com\\@localhost"] { assert!(!local(bad), "{bad}"); }
        for (raw, at) in [("127.0.0.1:4173", "http://localhost:4173"), ("http://0.0.0.0:8080/a?b=127.0.0.1", "http://localhost:8080/a?b=127.0.0.1"), ("https://[::1]:3000/x", "https://localhost:3000/x"), ("http://[::]:80", "http://localhost:80")] { assert_eq!(address(raw).as_deref(), Some(at), "{raw}"); }
        for bad in ["http://127.0.0.1.evil.com", "http://127.0.0.1@evil.com", "0.0.0.0.evil.com"] { assert!(address(bad).is_none(), "{bad}"); }
        assert_eq!(address("3000").as_deref(), Some("http://localhost:3000"));
        assert_eq!((address("localhost:5173/x").as_deref(), address("evil.com")), (Some("http://localhost:5173/x"), None));
    }
    #[test]
    fn the_browser_is_looked_at_moved_and_commented() {
        let all = tools();
        let one = |name: &str| all.as_array().unwrap().iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("{name}")).clone();
        assert_eq!((one("web_look")["inputSchema"]["properties"]["width"]["type"].as_str(), one("web_look")["inputSchema"]["required"].clone()), (Some("integer"), json!([])));
        assert_eq!(one("web_scroll")["inputSchema"]["properties"]["to"]["enum"], json!(["up", "down"]));
        assert!(one("web_comments")["inputSchema"]["properties"]["resolve"].is_object());
    }
    #[test]
    fn a_pass_for_some_tools_only() {
        let folder = std::env::temp_dir().join(format!("bruh-solo-{}", crate::model::id()));
        let door = Door::open(folder.clone(), &json!([{"name": "agenda"}, {"name": "click"}]), Arc::new(|_, tool, _| Ok(vec![tool.to_owned().into()]))).unwrap();
        let pass = door.pass_for("c1", Some(&["agenda"])).unwrap();
        let listed: Value = serde_json::from_slice(&std::fs::read(&pass.path).unwrap()).unwrap();
        assert_eq!(listed["tools"], json!([{"name": "agenda"}]));
        assert!(call(&pass.path, "agenda", &json!({})).is_ok() && call(&pass.path, "click", &json!({})).unwrap_err().contains("no hay nadie"));
        let _ = std::fs::remove_dir_all(folder);
    }
    #[test]
    fn between_turns_a_conversation_has_no_pass() {
        let folder = std::env::temp_dir().join(format!("bruh-otra-{}", crate::model::id()));
        let door = Door::open(folder.clone(), &json!([]), Arc::new(|chat, _, _| Ok(vec![chat.to_owned().into()]))).unwrap();
        let first = door.pass_again("c1").unwrap();
        let (path, old) = (first.path.clone(), std::fs::read(&first.path).unwrap());
        drop(first);
        assert!(call(&path, "web_read", &json!({})).unwrap_err().contains("ya terminó"));
        let second = door.pass_again("c1").unwrap();
        assert!(second.path == path && std::fs::read(&path).unwrap() != old && call(&path, "web_read", &json!({})).is_ok());
        let _ = std::fs::remove_dir_all(folder);
    }
    #[test]
    fn the_pass_ends_with_the_turn() {
        let folder = std::env::temp_dir().join(format!("bruh-puerta-{}", crate::model::id()));
        let door = Door::open(folder.clone(), &json!([]), Arc::new(|chat, tool, input| Ok(vec![format!("{chat} {tool} {}", input["url"]).into()]))).unwrap();
        let pass = door.pass("c1").unwrap();
        assert_eq!(call(&pass.path, "web_open", &json!({"url": "x"})).unwrap()[0]["text"], "c1 web_open \"x\"");
        let copy = folder.join("copia.json");
        std::fs::copy(&pass.path, &copy).unwrap();
        let path = pass.path.clone();
        drop(pass);
        assert!(!path.exists() && call(&copy, "web_open", &json!({})).unwrap_err().contains("ya no sirve"));
        let _ = std::fs::remove_dir_all(folder);
    }
}
