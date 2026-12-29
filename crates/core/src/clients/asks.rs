//! The requests of Claude and Codex, told as the card asks them (`Approval.swift`).
use crate::{delicate::delicate, model::*, text};
use serde_json::{Value, json};

fn questions(list: &Value, key: &str) -> Vec<Question> {
    list.as_array().into_iter().flatten().filter(|q| !text(q, key).is_empty()).map(|q| Question {
        id: text(q, key).into(), text: text(q, "question").into(), many: q["multiSelect"] == true,
        options: q["options"].as_array().into_iter().flatten().filter(|o| !text(o, "label").is_empty()).map(|o| (text(o, "label").to_owned(), text(o, "description").to_owned())).collect(),
    }).collect()
}
/// «mcp__claude_ai_Gmail__send_message» is «send message de Gmail».
fn outside(name: &str) -> String {
    let parts: Vec<&str> = name.split("__").collect();
    if parts.len() < 3 { return name.into(); }
    let server = parts[1].strip_prefix("claude_ai_").or_else(|| parts[1].strip_prefix("plugin_").and_then(|r| r.split_once('_')).map(|p| p.1)).unwrap_or(parts[1]);
    tf!("{tool} de {app}", tool = parts[2].replace('_', " "), app = server)
}
/// The tool and the app a title «¿Uso X de Y?» asks about, whatever the language it was written in.
pub fn used(title: &str) -> Option<(String, String)> {
    [bruh_lang::Lang::Es, bruh_lang::Lang::En, bruh_lang::Lang::Zh].into_iter().find_map(|lang| {
        let pattern = bruh_lang::in_lang(lang, mark!("¿Uso {tool} de {app}?"));
        let (tool, app) = (pattern.find("{tool}")?, pattern.find("{app}")?);
        let tool_first = tool < app;
        let (first, second) = if tool_first { ("{tool}", "{app}") } else { ("{app}", "{tool}") };
        let (head, rest) = pattern.split_once(first)?;
        let (middle, tail) = rest.split_once(second)?;
        let inner = title.strip_prefix(head)?.strip_suffix(tail)?;
        // The names of apps are short and those of tools can hold the middle words: cut beside the app.
        let (one, two) = if tool_first { inner.rsplit_once(middle)? } else { inner.split_once(middle)? };
        Some(if tool_first { (one.to_owned(), two.to_owned()) } else { (two.to_owned(), one.to_owned()) })
    })
}
pub(super) fn claude(id: &str, request: &Value) -> Option<Approval> {
    let (name, input) = (text(request, "tool_name"), &request["input"]);
    let t = |k: &str| text(input, k).to_owned();
    let mut item = Approval { id: id.into(), ..Approval::default() };
    item.tool = name.into();
    match name {
        "AskUserQuestion" => { item.title = t!("Tengo una pregunta").into(); item.questions = questions(&input["questions"], "question"); if item.questions.is_empty() { return None; } }
        "Bash" | "PowerShell" => {
            item.detail = t("command");
            item.delicate = delicate(&item.detail);
            item.title = if item.delicate { t!("¿Ejecuto este comando delicado?") } else if input["dangerouslyDisableSandbox"] == true { t!("¿Ejecuto este comando fuera de la zona segura?") } else { t!("¿Ejecuto este comando?") }.into();
            item.reason = t("description");
        }
        "SandboxNetworkAccess" => { item.title = t!("¿Dejo que el comando se conecte a internet?").into(); item.detail = t("host"); }
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => {
            item.title = t!("¿Edito este archivo?").into();
            item.detail = if t("file_path").is_empty() { t("notebook_path") } else { t("file_path") };
        }
        "Read" => { item.title = t!("¿Leo este archivo?").into(); item.detail = t("file_path"); }
        "WebFetch" => { item.title = t!("¿Abro esta página?").into(); item.reason = t!("En esta conversación leí archivos o correos tuyos. Comprueba que la dirección te suena.").into(); item.detail = t("url"); }
        "mcp__bruh__open_link" => { item.title = t!("¿Abro este enlace en tu navegador?").into(); item.detail = t("url"); }
        _ => { item.title = tf!("¿Uso {}?", outside(name)); item.reason = text(request, "description").into(); item.detail = serde_json::to_string_pretty(input).unwrap_or_default(); item.delicate = true; }
    }
    Some(item)
}
pub(super) fn grok(params: &Value) -> Option<Approval> {
    let questions = questions(&params["questions"], "question");
    (!questions.is_empty()).then(|| Approval { id: format!("grok-{}", crate::model::id()), title: t!("Tengo una pregunta").into(), questions, ..Approval::default() })
}
pub(super) fn codex(event: &Value) -> Option<(Approval, Value)> {
    let (id, params) = (&event["id"], &event["params"]);
    let mut item = Approval { id: format!("codex-{}", crate::model::id()), reason: text(params, "reason").into(), ..Approval::default() };
    let kind = match text(event, "method") {
        "item/commandExecution/requestApproval" => {
            let command = text(params, "command");
            item.delicate = delicate(command);
            if let Some(host) = params["networkApprovalContext"]["host"].as_str() { item.title = t!("¿Dejo que el comando se conecte a internet?").into(); item.detail = format!("{host}\n{command}").trim().into(); }
            else { item.title = t!("¿Ejecuto este comando fuera de la zona segura?").into(); item.detail = command.into(); }
            "decision"
        }
        "item/fileChange/requestApproval" => { item.title = t!("¿Aplico estos cambios de archivos?").into(); item.detail = text(params, "grantRoot").into(); "decision" }
        "item/permissions/requestApproval" => {
            item.title = t!("¿Amplío los permisos de esta tarea?").into();
            item.detail = serde_json::to_string_pretty(&params["permissions"]).unwrap_or_default();
            item.delicate = true;
            let wanted: serde_json::Map<String, Value> = params["permissions"].as_object().into_iter().flatten().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.clone(), v.clone())).collect();
            return Some((item, json!({"kind": "permissions", "id": id, "wanted": wanted})));
        }
        // Codex asks this way before a tool that changes something. A form with fields or a page cannot be a yes or a no.
        "mcpServer/elicitation/request" => {
            if params["requestedSchema"]["properties"].as_object().is_some_and(|p| !p.is_empty()) || params["url"].is_string() { return None; }
            let meta = &params["_meta"];
            let app = meta["connector_name"].as_str().or(params["serverName"].as_str()).unwrap_or(t!("un conector"));
            item.title = match meta["tool_title"].as_str().or(meta["tool_name"].as_str()) { Some(tool) => tf!("¿Uso {tool} de {app}?", tool = tool, app = app), None => tf!("¿Dejo que {app} siga?", app = app) };
            item.reason = text(params, "message").into();
            if let Some(tool) = meta["tool_name"].as_str() { item.tool = tool.into(); }
            if meta["tool_params"].is_object() { item.detail = serde_json::to_string_pretty(&meta["tool_params"]).unwrap_or_default(); }
            item.delicate = true;
            "elicitation"
        }
        "item/tool/requestUserInput" => { item.title = t!("Tengo una pregunta").into(); item.questions = questions(&params["questions"], "id"); "questions" }
        _ => return None,
    };
    Some((item, json!({"kind": kind, "id": id})))
}
/// «…try again at Dec 18th, 2026 11:27 PM.»
pub(super) fn renewal(text: &str) -> Option<f64> {
    let found = regex::Regex::new(r"at ([A-Z][a-z]{2} \d{1,2})(?:st|nd|rd|th)?, (\d{4} \d{1,2}:\d{2} [AP]M)").ok()?.captures(text)?;
    let date = chrono::NaiveDateTime::parse_from_str(&format!("{} {}", &found[1], &found[2]), "%b %d %Y %I:%M %p").ok()?;
    Some(date.and_local_timezone(chrono::Local).earliest()?.timestamp() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_when_the_quota_comes_back() {
        assert!(renewal("Upgrade or try again at Dec 18th, 2026 11:27 PM.").is_some_and(|t| crate::clients::when(t) == "18 de diciembre, 23:27"));
        assert_eq!(renewal("nada"), None);
    }
    #[test]
    fn a_tool_of_another_is_named_by_its_app() {
        assert_eq!(outside("mcp__claude_ai_Gmail__send_message"), "send message de Gmail");
        assert_eq!(outside("mcp__plugin_design_figma__get_file"), "get file de figma");
        assert_eq!(outside("Algo"), "Algo");
    }
}
