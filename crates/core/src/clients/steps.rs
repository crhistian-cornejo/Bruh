//! What each tool is called in the list of steps.
use super::edits;
use crate::{change, model::*, process, text, webs};
use serde_json::Value;

fn short(path: &str) -> String { path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned() }
/// Every title written whole. A step is kept in Spanish, for the app reads it to tell what was done.
const TITLES: &[&str] = &[mark!("Ejecutó un comando"), mark!("Miró una carpeta"), mark!("Buscó en el proyecto"), mark!("Buscó en internet"), mark!("Leyó una página"), mark!("Creó una imagen"), mark!("Ordenó sus tareas"), mark!("Pensó"), mark!("Nota"), mark!("Herramienta"),
    mark!("Abrió la web local"), mark!("Miró la web local"), mark!("Pulsó en la web local"), mark!("Escribió en la web local"), mark!("Leyó la consola"), mark!("Miró cómo se ve la web local"), mark!("Desplazó la web local"), mark!("Miró tus comentarios de la web"), mark!("Miró la pantalla"), mark!("Miró la ventana"), mark!("Leyó la ventana"), mark!("Dio varios pasos"), mark!("Señaló en la pantalla"), mark!("Pulsó en una app"), mark!("Escribió en una app"), mark!("Pulsó teclas"), mark!("Desplazó la ventana"), mark!("Movió una ventana"),
    mark!("Guardó un recuerdo"), mark!("Consultó la memoria"), mark!("Olvidó un recuerdo"), mark!("Usó el portapapeles"), mark!("Cerró una app"), mark!("Miró qué hay delante"), mark!("Leyó la página"), mark!("Buscó en una web"), mark!("Escribió sobre la pantalla"), mark!("Buscó archivos"), mark!("Mostró archivos"), mark!("Buscó sitios"), mark!("Cambió un ajuste"), mark!("Abrió algo"),
    mark!("Mostró un archivo"), mark!("Leyó un archivo"), mark!("Usó una skill"), mark!("Pidió ayuda a un agente"), mark!("Buscó imágenes"), mark!("Puso un diseño en el lienzo"), mark!("Miró el lienzo"), mark!("Cambió un diseño del lienzo"), mark!("Miró un diseño del lienzo"), mark!("Ordenó el lienzo"), mark!("Puso una pieza en el lienzo"), mark!("Usó un conector"), mark!("Se ocupó de tus automatizaciones"), mark!("Abrió los ajustes"), mark!("Buscó en un documento"), mark!("Leyó un documento"), mark!("Miró una página"), mark!("Midió el disco"), mark!("Miró el estado del equipo"), mark!("Usó el ordenador"), mark!("Miró sus herramientas"), mark!("Usó el segundo plano"), mark!("Te hizo una pregunta")];

/// The title of a step for the screen. What a model wrote itself stays as it wrote it.
pub fn said_title(title: &str) -> String {
    if let Some(known) = TITLES.iter().find(|known| **known == title) { return bruh_lang::tr(known).to_owned(); }
    if let Some(task) = title.strip_prefix("Encargó «").and_then(|rest| rest.strip_suffix('»')) { return tf!("Encargó «{}»", task); }
    if let Some(count) = title.strip_prefix("Editó ").and_then(|rest| rest.strip_suffix(" archivos")).filter(|n| n.parse::<usize>().is_ok()) { return tf!("Editó {} archivos", count); }
    if let Some(file) = title.strip_prefix("Editó ") { return tf!("Editó {}", file); }
    if let Some(file) = title.strip_prefix("Leyó ") { return tf!("Leyó {}", file); }
    if let Some(tool) = title.strip_prefix("Usó ") { return tf!("Usó {}", tool); }
    title.to_owned()
}
/// The span of a quota for the screen: kept in Spanish, for it is compared.
pub fn said_quota(name: &str) -> String {
    let number = |end: &str| name.strip_suffix(end).filter(|n| n.parse::<u64>().is_ok());
    if let Some(hours) = number(" horas") { return tf!("{} horas", hours); }
    if let Some(days) = number(" días") { return tf!("{} días", days); }
    match name { "Semana" => t!("Semana").to_owned(), "Plan" => t!("Plan").to_owned(), other => other.to_owned() }
}

/// The result of a tool, as text.
pub(super) fn said(value: &Value) -> String { process::tail(&match value { Value::Null => String::new(), Value::String(s) => s.clone(), other => other.to_string() }, 8_000) }

/// The list of tasks has its own place over the field, and so have the agents and the threads: none is a step.
pub(super) fn elsewhere(name: &str) -> bool { matches!(name, "mcp__bruh__tasks" | "mcp__bruh__run_agents" | "mcp__bruh__deep_research" | "mcp__bruh__suggest_thread") }
/// Going in and out of the plan, asking the user and writing the file where the client keeps it: the user sees the plan and the
/// question themselves.
pub(super) fn planning(name: &str, input: &Value) -> bool {
    let file = ["file_path", "path"].iter().map(|k| text(input, k)).find(|p| !p.is_empty()).unwrap_or("").replace('\\', "/");
    matches!(name, "ExitPlanMode" | "exit_plan_mode" | "enter_plan_mode" | "ask_user_question") || file.contains("/.claude/plans/") || file.contains("/.grok/sessions/") && file.ends_with("/plan.md")
}
/// Each client names its tools its own way.
pub(super) fn tool(id: &str, name: &str, input: &Value) -> Step {
    let first = |all: &[&str]| all.iter().map(|k| text(input, k)).find(|v| !v.is_empty()).unwrap_or("").to_owned();
    let all = || if input.is_null() || input.as_object().is_some_and(|o| o.is_empty()) { String::new() } else { input.to_string() };
    let file = first(&["file_path", "filePath", "path", "target_file", "target_directory", "notebook_path", "AbsolutePath", "TargetFile", "Path"]);
    let (kind, title, detail) = match name.to_lowercase().as_str() {
        "bash" | "powershell" | "shell" | "run_command" | "exec_command" | "run_terminal_command" => (Kind::Command, if text(input, "description").is_empty() { "Ejecutó un comando".into() } else { text(input, "description").to_owned() }, first(&["command", "CommandLine"])),
        "edit" | "multiedit" | "notebookedit" | "edit_file" | "search_replace" | "replace_file_content" | "multi_replace_file_content" => {
            let lines = |key: &[&str], mark: &str| Some(first(key)).filter(|t| !t.is_empty()).map(|t| t.lines().map(|l| format!("{mark}{l}")).collect::<Vec<_>>().join("\n"));
            let change = [lines(&["old_string", "oldString", "Target"], "- "), lines(&["new_string", "newString", "Replacement"], "+ ")].into_iter().flatten().collect::<Vec<_>>().join("\n");
            (Kind::Edit, format!("Editó {}", short(&file)), if change.is_empty() { file.clone() } else { change })
        }
        "write" | "write_to_file" | "write_file" => (Kind::Edit, format!("Editó {}", short(&file)), file.clone()),
        "read" | "view_file" | "read_file" => (Kind::Tool, format!("Leyó {}", short(&file)), file.clone()),
        "ls" | "list_dir" | "list_directory" | "list_files" => (Kind::Tool, "Miró una carpeta".into(), file.clone()),
        "grep" | "glob" | "grep_search" | "find_by_name" => (Kind::Tool, "Buscó en el proyecto".into(), first(&["pattern", "Query", "Pattern"])),
        "websearch" | "web_search" | "search_web" | "web search" | "web search:" => (Kind::Tool, "Buscó en internet".into(), first(&["query", "Query"])),
        "webfetch" | "web_fetch" | "read_url_content" => (Kind::Tool, "Leyó una página".into(), first(&["url", "Url"])),
        "generate_image" => (Kind::Tool, "Creó una imagen".into(), first(&["Prompt", "prompt"])),
        "task" | "agent" => (Kind::Tool, format!("Encargó «{}»", text(input, "description")), text(input, "prompt").to_owned()),
        "execute" => (Kind::Tool, "Miró sus herramientas".into(), first(&["code"])),
        "todowrite" | "taskcreate" | "taskupdate" | "todo_write" => (Kind::Tool, "Ordenó sus tareas".into(), String::new()),
        "mcp__bruh__ask_user" => (Kind::Tool, web("ask_user").into(), text(&input["questions"][0], "question").into()),
        "mcp__bruh__request_secret" => (Kind::Tool, web("request_secret").into(), text(input, "label").into()),
        "mcp__bruh__computer" => (Kind::Tool, machine(text(input, "action")).into(), first(&["url", "command", "text", "key", "reason"])),
        _ if name.starts_with("mcp__bruh__") => (Kind::Tool, web(&name[11..]).into(), first(&["url", "text", "fact", "ref", "query", "path", "command", "id"])),
        _ => (Kind::Tool, format!("Usó {}", name.rsplit("__").next().unwrap_or(name).replace('_', " ").trim_end_matches([':', ' '])), all()),
    };
    let code = change::given(name, input).map(Into::into);
    Step { id: id.into(), kind, title, detail, running: true, tool: called(name), code, ..Step::default() }
}
/// How many lines it read or places it found, from all that the tool said.
pub(super) fn measure(step: &mut Step, said: &str) {
    if step.failed { return; }
    let lines = || said.lines().map(str::trim).filter(|l| !l.is_empty());
    // «12→text» or «12<tab>text»: the way a file is given, with what Claude is told after it left out.
    let numbered = |l: &str| { let l = l.trim_start(); let n = l.bytes().take_while(u8::is_ascii_digit).count(); n > 0 && l[n..].starts_with(['\t', '→']) };
    step.brought = match step.tool.as_str() {
        "read" | "view_file" | "read_file" => match said.lines().filter(|l| numbered(l)).count() { 0 if step.webs.is_empty() && step.pictures.is_empty() => said.trim_end().lines().count(), n => n },
        "grep" | "glob" | "grep_search" | "find_by_name" => match lines().next() {
            None => 0,
            Some(first) if first.starts_with("No ") && first.ends_with(" found") => 0,
            // It says how many before it names them.
            Some(first) => first.strip_prefix("Found ").and_then(|r| r.split(' ').next()?.parse().ok()).unwrap_or_else(|| lines().count()),
        },
        _ => 0,
    } as u32;
}
/// The name without the server it comes from.
fn called(name: &str) -> String {
    let name = name.rsplit("__").next().unwrap_or(name).to_lowercase();
    // One name for the two things done on the internet, whoever does them.
    match name.as_str() { "web_search" | "search_web" | "web search" | "web search:" => "websearch".into(), "web_fetch" | "read_url_content" => "webfetch".into(), _ => name }
}
/// What the agent does in its own computer.
fn machine(action: &str) -> &'static str { match action { "open" => "Abrió una web en su computadora", "look" | "read" => "Miró su computadora", "click" => "Pulsó en su computadora", "type" | "key" => "Escribió en su computadora", "shell" => "Usó la terminal de su computadora", "hand_over" => "Te pidió ayuda en su computadora", _ => "Usó su computadora" } }
pub(super) fn web(name: &str) -> &'static str { match name { "phone_open" => "Abrió un teléfono en Bruh", "phone_look" => "Miró el teléfono", "phone_tap" => "Tocó el teléfono", "phone_type" => "Escribió en el teléfono", "phone_swipe" => "Deslizó en el teléfono", "phone_button" => "Pulsó un botón del teléfono", "web_open" => "Abrió la web local", "web_read" => "Miró la web local", "web_click" => "Pulsó en la web local", "web_type" => "Escribió en la web local", "web_console" => "Leyó la consola", "web_look" => "Miró cómo se ve la web local", "web_scroll" => "Desplazó la web local", "web_comments" => "Miró tus comentarios de la web", "web_logins" => "Miró tus accesos", "web_login" => "Entró con un acceso guardado",
    "screen_help" => "Miró la pantalla", "look_at_screen" => "Miró la ventana", "read_screen" => "Leyó la ventana", "do_steps" => "Dio varios pasos", "point_at" => "Señaló en la pantalla", "click" => "Pulsó en una app", "type_text" => "Escribió en una app", "press_keys" => "Pulsó teclas", "scroll" => "Desplazó la ventana", "window" => "Movió una ventana",
    "remember" => "Guardó un recuerdo", "recall" => "Consultó la memoria", "forget" => "Olvidó un recuerdo", "clipboard" => "Usó el portapapeles", "quit_app" => "Cerró una app", "whats_in_front" => "Miró qué hay delante", "read_page" => "Leyó la página", "search_site" => "Buscó en una web", "write_on_screen" => "Escribió sobre la pantalla", "search_files" => "Buscó archivos", "show_files" => "Mostró archivos", "my_location" => "Miró dónde estás", "request_phone_link" => "Comprobó el enlace del móvil", "list_peers" => "Miró los equipos enlazados", "remote_thread" => "Dirigió un hilo en otro equipo", "places_search" => "Buscó sitios", "change_setting" => "Cambió un ajuste", "open_item" | "open_app" | "open_link" => "Abrió algo",
    "reveal_in_finder" => "Mostró un archivo", "deep_research" => "Investigó a fondo", "read_file" => "Leyó un archivo", "ask_agent" => "Pidió ayuda a un agente", "request_secret" => "Pidió una clave", "instabox" => "Usó la computadora de InstaBox", "sheet_fill" => "Propuso cambios en una hoja", "read_thread" => "Leyó otro hilo", "tell_thread" => "Escribió a otro hilo", "adopt_thread" => "Adoptó otro hilo", "release_thread" => "Soltó otro hilo", "use_skill" => "Usó una skill", "propose_skill" => "Propuso una skill", "find_images" => "Buscó imágenes", "find_papers" => "Buscó papers", "find_similar" => "Buscó papers similares", "get_papers" => "Descargó papers", "cite_papers" => "Escribió las referencias", "make_figure" => "Hizo una figura", "search_science" => "Consultó una base de ciencias", "add_design" => "Puso un diseño en el lienzo", "read_canvas" => "Miró el lienzo", "edit_design" => "Cambió un diseño del lienzo", "look_design" => "Miró un diseño del lienzo", "arrange_canvas" => "Ordenó el lienzo", "add_media" => "Puso una pieza en el lienzo", "make_art" => "Dibujó un material", "use_connector" => "Usó un conector", "open_settings" => "Abrió los ajustes", "doc_search" => "Buscó en un documento", "doc_read" => "Leyó un documento", "doc_page" => "Miró una página", "disk_usage" => "Midió el disco", "mac_status" => "Miró el estado del equipo", "background" => "Usó el segundo plano", "ask_user" => "Te hizo una pregunta", "automations" => "Se ocupó de tus automatizaciones", "merge_thread" => "Integró ramas hijas", _ => "Usó el ordenador" } }
/// The files Codex changes in one go, each one a step: what is told of each is its own.
pub(super) fn changed(item: &Value, done: bool) -> Vec<Step> {
    let failed = matches!(text(item, "status"), "failed" | "declined");
    item["changes"].as_array().into_iter().flatten().enumerate().map(|(n, change)| {
        let (id, path) = (text(item, "id"), text(change, "path"));
        let mut step = Step { id: if n == 0 { id.into() } else { format!("{id}/{n}") }, kind: Kind::Edit, title: format!("Editó {}", short(path)), detail: path.into(), tool: "filechange".into(), running: !done, failed, code: change::Code::codex(change).map(Into::into), ..Step::default() };
        if done && !failed { edits::codex(&mut step, change); }
        step
    }).collect()
}
pub(super) fn codex(item: &Value, done: bool) -> Option<Step> {
    let mut step = Step { id: text(item, "id").into(), running: !done, failed: matches!(text(item, "status"), "failed" | "declined"), ..Step::default() };
    step.tool = if text(item, "type") == "mcpToolCall" { called(text(item, "tool")) } else { text(item, "type").to_lowercase() };
    match text(item, "type") {
        "commandExecution" => {
            (step.kind, step.title, step.detail) = (Kind::Command, "Ejecutó un comando".into(), text(item, "command").into());
            step.output = process::tail(text(item, "aggregatedOutput"), 8_000);
            step.failed |= item["exitCode"].as_i64().is_some_and(|c| c != 0);
        }
        "reasoning" => {
            let said = item["summary"].as_array().into_iter().flatten().filter_map(|s| s.as_str().or(s["text"].as_str())).collect::<Vec<_>>().join("\n\n");
            if said.trim().is_empty() { return None; }
            (step.kind, step.title, step.detail) = (Kind::Thinking, "Pensó".into(), said);
        }
        "mcpToolCall" if text(item, "server") == "bruh" && matches!(text(item, "tool"), "tasks" | "run_agents" | "deep_research" | "suggest_thread") => return None,
        "mcpToolCall" => { let name = text(item, "tool"); (step.title, step.detail) = (if text(item, "server") == "bruh" { web(name).into() } else { format!("Usó {name}") }, item["arguments"].to_string()); }
        "webSearch" => {
            // It searches, opens and looks inside of a page with the same tool, and seldom tells what a search found.
            let act = &item["action"];
            let asked = [text(item, "query"), text(act, "query"), act["queries"][0].as_str().unwrap_or("")].into_iter().find(|q| !q.is_empty()).unwrap_or("");
            // With another way of opening it does not even tell that: nothing was asked, and the only result is the page.
            let only = item["results"].as_array().filter(|all| all.len() == 1 && asked.is_empty()).map_or("", |all| text(&all[0], "url"));
            let url = Some(text(act, "url")).filter(|u| !u.is_empty()).unwrap_or(only);
            if !url.is_empty() { (step.tool, step.title, step.detail) = ("webfetch".into(), "Leyó una página".into(), url.into()); }
            else { (step.title, step.detail, step.webs) = ("Buscó en internet".into(), asked.into(), webs::listed(&item["results"])); }
            if done { webs::learn(&mut step, ""); }
        }
        _ => return None,
    }
    Some(step)
}

#[cfg(test)]
mod tests {
    use super::{changed, measure, tool};
    use serde_json::json;
    #[test]
    fn a_step_knows_how_much_it_brought() {
        let count = |name: &str, said: &str| { let mut s = tool("a", name, &json!({"file_path": "/x/a.rs", "pattern": "fn"})); measure(&mut s, said); s.brought };
        // The way Claude is given a file, with what it is told after it.
        assert_eq!(count("Read", "     1→use a;\n     2→\n     3→fn b() {}\n\n<system-reminder>\nNada.\n</system-reminder>"), 3);
        assert_eq!(count("read_file", "use a;\n\nfn b() {}\n"), 3);
        assert_eq!((count("Grep", "Found 14 files\na.rs\nb.rs"), count("Glob", "a.rs\nb.rs\n"), count("Grep", "No matches found"), count("Glob", "No files found")), (14, 2, 0, 0));
        // Of the rest it says nothing.
        assert_eq!(count("Bash", "uno\ndos"), 0);
    }
    #[test]
    fn each_file_codex_changes_is_a_step() {
        let item = json!({"id": "c1", "type": "fileChange", "status": "completed", "changes": [{"path": "/x/a.rs", "kind": {"type": "update"}, "diff": "@@ -1 +1,2 @@\n-a\n+b\n+c\n"}, {"path": "/x/b.md", "kind": {"type": "add"}, "diff": "uno\n"}]});
        let told = |done| changed(&item, done).into_iter().map(|s| (s.id, s.title, s.added, s.removed)).collect::<Vec<_>>();
        assert_eq!(told(true), [("c1".into(), "Editó a.rs".into(), 2, 1), ("c1/1".into(), "Editó b.md".into(), 1, 0)]);
        assert_eq!(told(false).iter().map(|s| (s.2, s.3)).collect::<Vec<_>>(), [(0, 0), (0, 0)]);
    }
}
