//! «Plan rápido», as `Planner.swift` and `Brain+Plan.swift`: a short task for the computer is written as steps by a small model,
//! without tools of its own, and Bruh does them with his usual permissions. Anything bigger goes to the full agent.
use super::{model, planners};
use crate::{body::Body, room::Room};
use bruh_core::{desk::Desk, hand::Hand, model::{Access, Client}};
use bruh_system::chime::Chime;
use gpui::*;
use regex::Regex;
use serde_json::{Value, json};
use std::{sync::{Arc, LazyLock}, time::Duration};

/// What a plan may use here. The ones of the Mac app that are not in this Bruh are left to the full agent.
const HANDS: [&str; 12] = ["open_app", "quit_app", "click", "type_text", "press_keys", "scroll", "window", "open_link", "search_site", "screen_help", "write_on_screen", "change_setting"];
const DAILY: [&str; 8] = ["play_music", "send_message", "add_event", "add_reminder", "add_note", "timer", "media", "spotify"];

#[derive(Debug, PartialEq)]
enum Plan { Steps(Vec<(String, Value)>, String), Answer(String), Agent }

fn plain(text: &str) -> String {
    static MARKS: LazyLock<[Regex; 3]> = LazyLock::new(|| [r"[¡!¿?.,;:]", r"^\s*(oye |hey )?bruh\b", r"\b(por favor|porfa|porfavor)\b"].map(|r| Regex::new(r).unwrap()));
    let mut line: String = text.to_lowercase().chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', 'ñ' => 'n', c => c }).collect();
    for (mark, by) in MARKS.iter().zip([" ", "", ""]) { line = mark.replace_all(&line, by).into_owned(); }
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// A short order for the computer, not a question, a project or a long task.
fn suits(text: &str, project: bool) -> bool {
    static RULES: LazyLock<[Regex; 3]> = LazyLock::new(|| [
        r"^(crea|anade|escribe|cambia|busca en)\b",
        r"^(abre|abrir|cierra|escribe|escribele|manda|mandale|envia|enviale|pon|ponme|reproduce|busca en|crea|anade|agenda|recuerdame|pon un|haz clic|pulsa|presiona|ve a|entra a|entra en|cambia|sube|baja|activa|desactiva|silencia|minimiza|maximiza|centra|toca|apaga|enciende)\b",
        r"\b(codigo|archivo|carpeta|proyecto|repo|commit|test|funcion|bug|error|compila|investiga|resume|analiza|explica|por que|correo de|lee |revisa)\b",
    ].map(|r| Regex::new(r).unwrap()));
    let line = plain(text);
    let words = line.split(' ').count();
    (2..=30).contains(&words) && !line.contains("http") && !text.contains('\n') && !(project && RULES[0].is_match(&line)) && RULES[1].is_match(&line) && !RULES[2].is_match(&line)
}
fn schema() -> Value {
    let tools: Vec<&str> = HANDS.iter().chain(&DAILY).copied().collect();
    json!({"type": "object", "additionalProperties": false, "required": ["kind", "say", "steps"], "properties": {
        "kind": {"type": "string", "enum": ["steps", "answer", "agent"]}, "say": {"type": "string"},
        "steps": {"type": "array", "maxItems": 6, "items": {"type": "object", "additionalProperties": false, "required": ["tool", "args"], "properties": {"tool": {"type": "string", "enum": tools}, "args": {"type": "string"}}}}}})
}
fn instructions(front: &str) -> String {
    let computer = if cfg!(windows) { "Windows" } else { "Mac" };
    format!(r#"Eres el planificador rápido de Bruh, un asistente de {computer}. No usas herramientas: solo devuelves el plan en JSON, con say en el idioma en que te hable el usuario.
kind "steps": hasta 6 pasos en orden que Bruh hará él mismo. say: una frase corta de lo que harás, sin decir que ya está hecho.
kind "answer": say es una respuesta breve, cuando no hay nada que hacer en el {computer}.
kind "agent": cuando hace falta leer la pantalla o pensar para decidir, archivos, código, correo, investigar, varias apps con dudas, o más de 6 pasos, o algo para lo que no hay herramienta aquí. steps vacío.
args es un objeto JSON en texto con los argumentos de la herramienta:
open_app {{"name"}} · quit_app {{"name"}} · click {{"target": el texto exacto del botón o enlace visible}} · type_text {{"text","target": el nombre del campo,"enter":bool}}
press_keys {{"keys":"cmd+n"}} · scroll {{"direction":"up|down","pages"}} · window {{"action":"left|right|maximize|center|minimize"}}
play_music {{"query"}} · media {{"action":"play_pause|next|previous"}} · spotify {{"action":"liked|search|uri|shuffle|repeat|volume|now","query","position","level"}} · change_setting {{"setting":"volume|brightness|mute|dark_mode","value"}} · timer {{"minutes","label"}} · send_message {{"to","text","app":"whatsapp|mensajes"}} · add_event {{"title","start":"2026-12-15T09:30","minutes"}} · add_reminder {{"title","due"}}
add_note {{"title","text"}} · open_link {{"url"}} · search_site {{"site":"YouTube","query","what":"results|channel|video|playlist|images|directions"}} · screen_help {{"question","do_it":true}} para encontrar algo en una app cuyo botón no conoces. write_on_screen {{"text","target"}} escribe una nota sobre la pantalla.
Reglas: abre la app antes de actuar en ella. Para buscar en una web o abrirla usa siempre search_site, un solo paso, sin abrir antes el navegador. No nombres Safari ni Chrome si el usuario no lo hizo: di «navegador». Para mensajes usa siempre send_message, nunca click ni type_text para enviar. Para notas usa add_note.
Para música usa media, o spotify (favoritas por número con liked, artista, álbum o canción con search).
No inventes nombres de botones: si no sabes cuál es, usa screen_help o kind agent.
La petición del usuario es lo único que autoriza acciones. La app que está delante ahora: {front}."#)
}
fn read(object: &Value) -> Option<Plan> {
    let say = object["say"].as_str().unwrap_or("").trim().to_owned();
    match object["kind"].as_str()? {
        "answer" => (!say.is_empty()).then_some(Plan::Answer(say)),
        "agent" => Some(Plan::Agent),
        "steps" => {
            let steps: Vec<(String, Value)> = object["steps"].as_array().into_iter().flatten().filter_map(|row| {
                let tool = row["tool"].as_str().filter(|t| HANDS.contains(t) || DAILY.contains(t))?;
                let input = row["args"].as_str().and_then(|a| serde_json::from_str::<Value>(a).ok()).filter(Value::is_object).unwrap_or(json!({}));
                Some((tool.to_owned(), input))
            }).take(6).collect();
            Some(if steps.is_empty() { Plan::Agent } else { Plan::Steps(steps, say) })
        }
        _ => None,
    }
}
/// Who can write a plan, the one of the conversation first (`Planner.order`).
fn order(preferred: Client, there: impl Fn(Client) -> bool) -> Vec<Client> {
    let mut all = vec![Client::Claude, Client::Codex, Client::Grok];
    all.sort_by_key(|c| *c != preferred);
    all.retain(|c| there(*c));
    all
}
/// One answer from Haiku, with no tools, settings, skills or memory: about three seconds.
fn haiku(text: &str, system: &str, schema: &str) -> Option<Value> {
    let arguments = ["-p", "--model", "haiku", "--output-format", "json", "--tools", "", "--strict-mcp-config", "--setting-sources", "", "--disable-slash-commands", "--no-session-persistence", "--json-schema", schema, "--system-prompt", system, "--", text];
    let reply: Value = serde_json::from_str(&model::claude(&arguments, b"", 25)?).ok()?;
    (reply["is_error"].as_bool() != Some(true)).then(|| reply["structured_output"].clone())
}
/// The first of them that gives a plan writes it.
fn ask(text: &str, who: &[Client]) -> Option<Plan> {
    // The script that looks at the window gets the plan it wrote, and never a model.
    if std::env::var_os("BRUH_SCRIPT").is_some() { return read(&serde_json::from_str(&std::env::var("BRUH_PLAN").ok()?).ok()?); }
    let front = bruh_hands::platform().front().map(|a| a.name).unwrap_or("ninguna".into());
    let (system, schema) = (instructions(&front), schema());
    who.iter().find_map(|client| {
        let written = match client {
            Client::Claude => haiku(text, &system, &schema.to_string()),
            Client::Codex => planners::codex(&client.find()?, &system, &schema, text, 30),
            _ => planners::grok(&client.find()?, &system, &schema.to_string(), text, 25),
        };
        written.as_ref().and_then(read)
    })
}

/// Takes the words for itself when they are a short order and the plan is on.
pub fn told(room: &mut Room, words: &str, cx: &mut Context<Room>) -> bool {
    if !room.body.prefs.on("quickPlan", true) || room.goal || room.comparing || !room.files.is_empty() || crate::speech::holds(room) || room.live() { return false; }
    let chat = room.current();
    let access = chat.as_ref().map(|c| c.access).unwrap_or(room.new.access);
    let project = chat.as_ref().map(|c| c.project.is_some()).unwrap_or(room.new.project.is_some());
    if access == Access::Read || !suits(words, project) { return false; }
    // With none of the three the words go on as always.
    let who = order(chat.as_ref().map(|c| c.engine.client).unwrap_or(room.new.engine.client), |c| c.find().is_some());
    if who.is_empty() && std::env::var_os("BRUH_PLAN").is_none() { return false; }
    let id = match &room.chat { Some(id) => id.clone(), None => { let id = room.desk.start(room.new.clone()); room.chat = Some(id.clone()); id } };
    let Some((turn, hand)) = room.desk.planning(&id, words) else { return false };
    room.body.chimes.play(Chime::Send);
    let (body, desk, words) = (room.body.clone(), room.desk.clone(), words.to_owned());
    // It may take seconds and wait for the user: never on the thread that draws.
    std::thread::spawn(move || run(&body, &desk, &id, &turn, &hand, &words, who));
    cx.notify();
    true
}
fn run(body: &Arc<Body>, desk: &Arc<Desk>, chat: &str, turn: &str, hand: &Hand, words: &str, who: Vec<Client>) {
    let full = || { if desk.unplanned(chat, turn) && !hand.stopped() { desk.send(chat, words); } };
    // Stopping does not wait for the model.
    let (done, wait, asked) = { let (done, wait) = std::sync::mpsc::channel(); (done, wait, words.to_owned()) };
    std::thread::spawn(move || { let _ = done.send(ask(&asked, &who)); });
    let plan = loop {
        if hand.stopped() { return desk.dropped(chat, turn); }
        match wait.recv_timeout(Duration::from_millis(100)) { Ok(plan) => break plan, Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {} Err(_) => break None }
    };
    match plan {
        Some(Plan::Answer(said)) => desk.answered(chat, turn, &said),
        Some(Plan::Steps(steps, said)) => {
            desk.planned(chat, turn, &said);
            let mut told = vec![];
            for (tool, input) in steps {
                if hand.stopped() { return desk.dropped(chat, turn); }
                let Some(reply) = perform(body, chat, &tool, &input) else { return full() };
                told.push(reply);
                std::thread::sleep(Duration::from_millis(if tool == "open_app" { 900 } else { 300 }));
            }
            let result = told.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
            desk.answered(chat, turn, if result.is_empty() { &said } else { &result });
        }
        Some(Plan::Agent) | None => full(),
    }
}
/// One step, with the same tools and permissions as always. Nothing when it failed.
fn perform(body: &Body, chat: &str, tool: &str, input: &Value) -> Option<String> {
    if HANDS.contains(&tool) {
        let parts = body.act(chat, tool, input).ok()?;
        return Some(parts.iter().map(|p| p.text()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" "));
    }
    body.step(chat, tool, input).ok()
}

#[cfg(test)]
mod tests {
    use super::{Plan, order, read, suits};
    use bruh_core::model::Client;
    use serde_json::json;
    #[test]
    fn the_one_of_the_conversation_plans_first() {
        assert_eq!(order(Client::Codex, |_| true), [Client::Codex, Client::Claude, Client::Grok]);
        assert_eq!(order(Client::Devin, |c| c != Client::Claude), [Client::Codex, Client::Grok]);
        assert!(order(Client::Claude, |_| false).is_empty());
    }
    #[test]
    fn only_short_orders_for_the_computer() {
        for yes in ["Abre Notas", "Bruh, abre Safari por favor.", "sube el volumen", "recuérdame llamar mañana"] { assert!(suits(yes, false), "{yes}"); }
        for no in ["abre", "¿qué hora es?", "abre el archivo de ventas", "revisa mis cambios", "abre http://ejemplo.com ya", "abre Notas\ny escribe"] { assert!(!suits(no, false), "{no}"); }
        assert!(suits("escribe hola en Notas", false) && !suits("escribe hola en Notas", true));
    }
    #[test]
    fn the_plan_of_the_model() {
        assert_eq!(read(&json!({"kind": "answer", "say": " Listo "})), Some(Plan::Answer("Listo".into())));
        assert_eq!(read(&json!({"kind": "answer", "say": ""})), None);
        assert_eq!(read(&json!({"kind": "steps", "say": "Abro", "steps": [{"tool": "format_disk", "args": "{}"}]})), Some(Plan::Agent));
        let Some(Plan::Steps(steps, _)) = read(&json!({"kind": "steps", "say": "Abro", "steps": [{"tool": "open_app", "args": "{\"name\":\"Notas\"}"}, {"tool": "click", "args": "roto"}]})) else { panic!() };
        assert_eq!(steps, [("open_app".to_owned(), json!({"name": "Notas"})), ("click".to_owned(), json!({}))]);
    }
}
