use super::*;
use serde_json::json;

fn names(all: &[Connector]) -> Vec<&str> { all.iter().map(|c| c.name.as_str()).collect() }

#[test]
fn reads_what_claude_lists() {
    let text = "Checking MCP server health…\n\nclaude.ai Gmail: https://gmail.example/mcp - ✔ Connected\nclaude.ai Notion: https://x/mcp - ! Needs authentication\nplugin:design:figma: https://mcp.figma.com/mcp (HTTP) - ✔ Connected\nlocal: npx thing - ✔ Connected\nbruh: /Applications/Bruh.app/Contents/MacOS/bruh-native mcp /tmp/x - ✔ Connected\nclaude.ai Rota: https://x - ✘ Failed to connect";
    let (ready, pending) = claude_list(text);
    assert_eq!(ready, ["Gmail", "mcp:plugin:design:figma", "mcp:local"]);
    assert_eq!(pending, ["Notion"]);
}
#[test]
fn reads_the_servers_of_codex_that_are_the_users() {
    let text = r#"warning
[{"name":"splice","enabled":true,"auth_status":"o_auth","transport":{"type":"streamable_http"}},
 {"name":"own","enabled":true,"auth_status":"not_logged_in","transport":{"type":"stdio","command":"npx"}},
 {"name":"theirs","enabled":true,"transport":{"type":"stdio","command":"/Applications/ChatGPT.app/x"}},
 {"name":"off","enabled":false,"transport":{"type":"stdio","command":"npx"}}]"#;
    assert_eq!(codex_servers(text), (vec!["splice".to_owned()], vec!["own".to_owned()]));
    assert_eq!(codex_servers("nothing"), (vec![], vec![]));
}
#[test]
fn the_apps_of_codex_come_the_usual_first() {
    let apps = json!([
        {"id": "a1", "runtimeName": "Zoom", "enabled": true, "callable": true},
        {"id": "a2", "runtimeName": "Google Drive", "enabled": true, "callable": true},
        {"id": "a3", "runtimeName": "Gmail", "enabled": true, "callable": true},
        {"id": "a4", "runtimeName": "Off", "enabled": false, "callable": true},
        {"id": "a5", "runtimeName": "", "enabled": true, "callable": true},
    ]);
    assert_eq!(names(&codex_apps(&apps)), ["Gmail", "Google Drive", "Zoom"]);
}
#[test]
fn a_server_is_called_as_people_know_it() {
    for (key, name) in [("mcp:plugin:design:figma", "Figma"), ("mcp:huggingface", "Hugging Face"), ("mcp:plugin:adobe:mcp", "Adobe"), ("mcp:sentry", "Sentry"), ("Gmail", "Gmail")] {
        assert_eq!(title(key), name, "{key}");
    }
    assert_eq!(claude_server("Gmail"), "claude.ai Gmail");
    assert_eq!(claude_server("mcp:plugin:design:figma"), "plugin:design:figma");
}
#[test]
fn what_a_connector_is_and_where_it_goes() {
    let gmail = Connector::new("app_1", "Gmail");
    let flow = Connector::new("local.flow", "Google Flow");
    let claude = Connector::new("claude.Gmail", "Gmail");
    assert!(claude.claude_only() && !gmail.claude_only());
    assert_eq!(claude.claude_key(), "Gmail");
    assert_eq!(gmail.claude_key(), "Gmail");
    assert_eq!(gmail.in_claude(&["gmail".to_owned()]).unwrap().id, "claude.gmail");
    assert_eq!(gmail.in_claude(&[]), None);
    assert_eq!(claude.own(Client::Codex, &[]), None);
    assert_eq!(gmail.own(Client::Codex, &[]), Some(gmail.clone()));
    assert_eq!(gmail.group(), Group::Google);
    assert_eq!(flow.group(), Group::Media);
    assert_eq!(Connector::new("x", "Google Meet").group(), Group::Google);
    assert_eq!(gmail.blurb(), "Lee, busca y redacta correos");
    assert_eq!(Connector::new("codexmcp.zzz", "Zzz").blurb(), "Servidor tuyo en Codex");
    assert_eq!(Connector::new("claude.Zzz", "Zzz").blurb(), "Desde tu cuenta de Claude");
    let groups: Vec<&str> = grouped(&[flow, gmail, Connector::new("x", "Zzz")]).iter().map(|g| g.0.title()).collect();
    assert_eq!(groups, ["Google", "Crear y multimedia", "Más apps"]);
}
#[test]
fn how_claude_calls_its_tools() {
    assert_eq!(tools_of("Google Drive"), "mcp__claude_ai_Google_Drive");
    assert_eq!(tools_of("monday.com"), "mcp__claude_ai_monday_com");
    assert_eq!(tools_of("mcp:plugin:design:figma"), "mcp__plugin_design_figma");
    let reading = reading("Gmail");
    assert!(reading.contains(&"mcp__claude_ai_Gmail__search_*".to_owned()) && reading.contains(&"mcp__claude_ai_Gmail__notion-get-*".to_owned()));
    assert!(!reading.iter().any(|r| r.contains("send") || r.contains("create")));
}
#[test]
fn what_cleans_up_is_writing_and_never_reading() {
    let (writing, reading) = (writing("Gmail"), reading("Gmail"));
    for verb in ["trash", "archive", "modify", "spam"] {
        assert!(writing.contains(&format!("mcp__claude_ai_Gmail__{verb}_*")), "{verb}");
        assert!(!reading.iter().any(|r| r.contains(verb)), "{verb}");
    }
}
#[test]
fn what_is_left_to_connect() {
    let connected = [Connector::new("a", "Canva")];
    let all = offers(&["Slack".to_owned(), "mcp:plugin:x:figma".to_owned(), "mcp:unknown".to_owned(), "Mine".to_owned()], &["splice".to_owned(), "linear".to_owned()], &connected, true);
    let find = |n: &str| all.iter().find(|o| o.name == n);
    assert!(find("Canva").is_none(), "already there");
    assert_eq!(find("Slack").unwrap().way, Way::Claude("Slack".into()));
    assert_eq!(find("Figma").unwrap().way, Way::Claude("mcp:plugin:x:figma".into()));
    assert_eq!(find("Linear").unwrap().way, Way::Server("linear".into()));
    assert_eq!(find("Splice").unwrap().line, "Ya está en ChatGPT");
    assert_eq!(find("Mine").unwrap().line, "Ya está en Claude");
    assert!(find("Unknown").is_none(), "a plugin server nobody named is left out");
    assert_eq!(find("Vercel").unwrap().verb(), "Instalar");
    assert_eq!(find("Slack").unwrap().verb(), "Iniciar sesión");
    // With Claude Code here, what its maker keeps goes there; without it, Codex has it or nobody does.
    let cloud = find("Cloudflare").unwrap();
    assert_eq!((&cloud.way, cloud.client(), cloud.verb()), (&Way::Remote("https://mcp.cloudflare.com/mcp"), crate::model::Client::Claude, "Iniciar sesión"));
    let without = offers(&[], &[], &connected, false);
    assert!(matches!(without.iter().find(|o| o.name == "Cloudflare").unwrap().way, Way::Plugin(_)) && without.iter().all(|o| o.name != "Neon"));
    let order: Vec<&str> = all.iter().take(3).map(|o| o.name.as_str()).collect();
    assert_eq!(order, ["Figma", "Spotify", "Adobe"]);
}
#[test]
fn the_list_does_not_repeat_an_app() {
    let links = Connections::default();
    links.pretend(vec![Connector::new("app_1", "Gmail")], vec![], "");
    assert_eq!(names(&links.connectors()), ["Gmail"]);
    let kept = std::env::temp_dir().join(format!("bruh-links-{}.json", std::process::id()));
    std::fs::write(&kept, r#"["Gmail","Notion","mcp:plugin:design:notion","mcp:splice"]"#).unwrap();
    let links = Connections::at(Some(kept.clone()));
    assert_eq!(names(&links.connectors()), ["Gmail", "Notion", "Splice"]);
    assert_eq!(links.connectors()[2].id, "claude.mcp:splice");
    let _ = std::fs::remove_file(kept);
}
#[test]
fn only_the_pages_of_the_company_are_opened() {
    for good in ["https://chatgpt.com/x", "https://a.chatgpt.com", "https://auth.openai.com/o?a=1"] { assert!(safe_page(good), "{good}"); }
    for bad in ["http://chatgpt.com", "https://chatgpt.com.evil.net", "https://evil.net/https://chatgpt.com", "https://chatgpt.com@evil.net", "file:///etc", "https://openai.com"] { assert!(!safe_page(bad), "{bad}"); }
}
#[test]
fn what_it_is_told_to_do_with_one() {
    assert_eq!(orders("Gmail", true, false, false), "Usa el conector Gmail en modo de consulta, sin modificar datos.");
    assert!(orders("Gmail", false, false, false).contains("antes de ejecutarla, Bruh le enseña los datos exactos"));
    assert!(orders("Gmail", false, true, true).starts_with("No tienes el conector Gmail entre tus herramientas"));
}
#[test]
fn what_a_turn_may_use() {
    let claude = ["Gmail".to_owned(), "Notion".to_owned()];
    let gmail = Connector::new("claude.Gmail", "Gmail");
    let free = Apps::of(Client::Claude, Some(gmail.clone()), &claude, &[], false);
    assert_eq!(free.reads, ["Notion"]);
    assert!(!free.strict() && free.denied().is_empty());
    assert!(free.allowed().starts_with("WebSearch,mcp__claude_ai_Gmail__get_*") && !free.allowed().contains("WebFetch"));
    let project = Apps::of(Client::Claude, Some(gmail.clone()), &claude, &[], true);
    assert_eq!(project.denied(), ["mcp__claude_ai_Notion"]);
    let nothing = Apps::of(Client::Claude, None, &claude, &[], true);
    assert!(nothing.strict() && nothing.allowed() == "WebSearch,WebFetch");
    let drive = Connector::new("app_2", "Google Drive");
    assert!(Apps::of(Client::Codex, Some(drive), &claude, &[], false).codex_flags().is_empty());
    let splice = Connector::new("codexmcp.splice", "Splice");
    let flags = Apps::of(Client::Codex, Some(splice), &[], &["splice".to_owned(), "other".to_owned(), "bad name".to_owned()], true).codex_flags();
    assert_eq!(flags, ["-c", "features.apps=false", "-c", "mcp_servers.other.enabled=false"]);
}
#[test]
fn outside_a_project_only_what_is_spoken_of_is_loaded() {
    let claude = ["Gmail".to_owned(), "Google Calendar".to_owned(), "Notion".to_owned()];
    let of = |said: &[&str]| Apps::spoken(Client::Claude, None, &claude, &[], said);
    assert!(of(&["Haz un plan de doce meses para la empresa"]).strict());
    // Neither inside another word.
    assert!(of(&["Una nación y sus correosos trámites"]).strict());
    let mail = of(&["¿Qué correos tengo sin leer?"]);
    assert_eq!((mail.strict(), mail.reads.clone()), (false, vec!["Gmail".to_owned()]));
    assert_eq!(mail.denied(), ["mcp__claude_ai_Google_Calendar", "mcp__claude_ai_Notion"]);
    // Private mail and any web address still do not go together.
    assert!(!mail.allowed().contains("WebFetch"));
    // Spoken of before, it stays for the messages that follow.
    assert_eq!(of(&["Busca en Notion la nota", "¿Y la otra?"]).reads, ["Notion"]);
    let chosen = Apps::spoken(Client::Claude, Some(Connector::new("claude.Gmail", "Gmail")), &claude, &[], &["Lee mi correo"]);
    assert!(chosen.reads.is_empty() && !chosen.strict());
    let codex = Apps::spoken(Client::Codex, None, &[], &["splice".to_owned(), "other".to_owned()], &["Busca un bombo en Splice"]);
    assert_eq!(codex.hides, ["other"]);
}
#[test]
fn searching_by_name() {
    let all = ["Google Drive", "Gmail", "Google Calendar", "Notion", "Metricool"].map(String::from);
    let find = |q: &str| search(q, &all, |s| s.as_str()).into_iter().map(String::as_str).collect::<Vec<_>>();
    assert_eq!(find(""), ["Google Drive", "Gmail", "Google Calendar", "Notion", "Metricool"]);
    assert_eq!(find("g"), ["Google Drive", "Gmail", "Google Calendar"]);
    assert_eq!(find("drive"), ["Google Drive"]);
    assert_eq!(find("Notoin"), ["Notion"]);
    assert_eq!(find("gmial"), ["Gmail"]);
    assert!(find("zzz").is_empty());
}
