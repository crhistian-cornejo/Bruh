//! The skills that «/» offers (`ToolSkill`): the ones Codex reports and the folders of Claude (and its plugins), the agents and Cursor.
use crate::process;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{io::{BufRead, BufReader, Read, Write}, path::Path, process::Stdio, sync::mpsc, time::Duration};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Skill {
    pub name: String, pub path: String, pub enabled: bool, pub scope: String,
    /// What it is for, as its own header says.
    #[serde(skip)]
    pub about: String,
}
impl Skill {
    pub fn short(&self) -> &str { self.name.rsplit(':').next().unwrap_or(&self.name) }
    /// Where it comes from, beside its name.
    pub fn detail(&self) -> &str {
        if self.scope == "external" { return t!("Local"); }
        self.name.split_once(':').map_or("Codex", |(from, _)| from)
    }
}
/// Folders where users and projects keep skills (`SKILL.md`).
const FOLDERS: [&str; 4] = [".claude/skills", ".agents/skills", ".codex/skills", ".cursor/skills"];

/// Walks a skills directory up to `depth` levels deep (handling nested buckets like `.claude/skills/synced/<bucket>/<skill>/SKILL.md`).
fn scan_dir(root: &Path, depth: u8, all: &mut Vec<Skill>) {
    for dir in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let name = dir.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') { continue; }
        let candidate = dir.path();
        if !candidate.is_dir() { continue; }
        if let Ok(file) = candidate.join("SKILL.md").canonicalize() {
            let path = process::plain(&file).to_string_lossy().into_owned();
            if !all.iter().any(|s| s.path == path || s.name.eq_ignore_ascii_case(&name)) {
                all.push(Skill { name, path, enabled: true, scope: "external".into(), ..Skill::default() });
            }
        } else if depth > 0 {
            scan_dir(&candidate, depth - 1, all);
        }
    }
}

/// Claude's plugins keep each skill in `<plugin>/skills/<name>/SKILL.md`, a layout `scan_dir` does not walk.
/// Two places hold them: the plugins the account syncs (`plugins/synced/<bucket>/<plugin>`), and the installed
/// ones that `settings.json` switches on. A plugin that is switched off stays out, as it does for Claude.
fn claude_plugins(home: &Path, all: &mut Vec<Skill>) {
    let read = |file: &Path| std::fs::read_to_string(file).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let mut roots = Vec::new();
    for bucket in std::fs::read_dir(home.join(".claude/plugins/synced")).into_iter().flatten().flatten() {
        roots.extend(std::fs::read_dir(bucket.path()).into_iter().flatten().flatten().map(|plugin| plugin.path().join("skills")));
    }
    let switched: Vec<String> = read(&home.join(".claude/settings.json")).map(|settings| settings["enabledPlugins"].as_object().into_iter().flatten()
        .filter(|(_, on)| on.as_bool() == Some(true)).map(|(name, _)| name.clone()).collect()).unwrap_or_default();
    let installed = read(&home.join(".claude/plugins/installed_plugins.json")).unwrap_or_default();
    for name in switched {
        for entry in installed["plugins"][&name].as_array().into_iter().flatten() {
            if let Some(path) = entry["installPath"].as_str() { roots.push(Path::new(path).join("skills")); }
        }
    }
    for root in roots { scan_dir(&root, 0, all); }
}

/// Codex's answer and the folders of the others, by name.
pub fn available(codex: &str, home: &Path) -> Vec<Skill> {
    let mut all: Vec<Skill> = serde_json::from_str::<Vec<Skill>>(codex).unwrap_or_default().into_iter().filter(|s| s.enabled && s.scope != "repo" && Path::new(&s.path).is_file()).collect();
    for folder in FOLDERS { scan_dir(&home.join(folder), 2, &mut all); }
    claude_plugins(home, &mut all);
    // Read once here, away from the window: the form of an agent asks for it with every letter.
    for skill in &mut all { skill.about = about(&skill.path); }
    all.sort_by_key(|s| s.short().to_lowercase());
    all
}

/// Skills installed inside a specific project folder.
pub fn in_folder(folder: &Path) -> Vec<Skill> {
    let mut all = Vec::new();
    for sub in FOLDERS { scan_dir(&folder.join(sub), 2, &mut all); }
    for skill in &mut all { skill.about = about(&skill.path); }
    all.sort_by_key(|s| s.short().to_lowercase());
    all
}
/// What the header of a `SKILL.md` says it is for, also when it takes several lines.
pub(crate) fn about(path: &str) -> String {
    let mut start = Vec::new();
    if std::fs::File::open(path).map(|f| f.take(4096).read_to_end(&mut start)).is_err() { return String::new(); }
    let text = String::from_utf8_lossy(&start);
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some("---") { return String::new(); }
    let mut out: Option<Vec<&str>> = None;
    for line in lines {
        if line.trim() == "---" { break; }
        match &mut out {
            None => if let Some(rest) = line.strip_prefix("description:") { let rest = rest.trim(); out = Some(if [">", "|", ">-", "|-"].contains(&rest) { vec![] } else { vec![rest] }); },
            Some(all) => if line.starts_with([' ', '\t']) { all.push(line.trim()) } else { break },
        }
    }
    out.unwrap_or_default().join(" ").trim().trim_matches(['"', '\'']).to_owned()
}

/// The same trade in the words of a role and in those of a skill, which is usually written in English. They are beginnings of words.
pub(crate) const TRADES: [&[&str]; 20] = [
    &["audio", "sonido", "sonoro", "sound", "podcast"],
    &["musica", "music", "cancion", "song", "melodia", "acorde", "ableton"],
    &["mezcla", "mix", "mixing"],
    &["master"],
    &["video", "pelicula", "film", "footage", "reel"],
    &["edita", "editar", "edicion", "edit", "montaje", "recorta"],
    &["subtitulo", "caption", "subtitle"],
    &["youtube", "youtuber", "yt"],
    &["imagen", "image", "ilustracion", "illustration", "portada", "cover", "foto", "photo", "poster", "cartel"],
    &["diseno", "disena", "design", "interfaz", "interface", "ui", "ux", "pantalla", "screen", "figma"],
    &["animacion", "anima", "animar", "animation", "motion", "transicion", "transition"],
    &["documento", "document", "docx", "word"],
    &["pdf"],
    &["calculo", "excel", "spreadsheet", "xlsx"],
    &["presentacion", "presentation", "diapositiva", "slide", "pptx", "powerpoint"],
    &["datos", "data", "grafica", "chart", "dashboard", "visualization"],
    &["guion", "script"],
    &["miniatura", "thumbnail"],
    &["comentario", "comment"],
    &["correo", "email", "gmail", "newsletter"],
];
/// How many an agent gets by itself: each one is read whole before working.
const SUITED: usize = 3;
pub(crate) fn words(text: &str) -> Vec<String> { crate::crew::key(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect() }
/// «vídeos» is «video», but «documentation» is not «document». The very short ones only when they are the whole word.
pub(crate) fn trade(words: &[String], stems: &[&str]) -> bool { words.iter().any(|w| stems.iter().any(|s| w == s || s.len() > 3 && w.starts_with(s) && w.len() - s.len() <= 3)) }

/// The ones that suit who does that, the best first. Without one that clearly does, none.
pub fn suited<'a>(role: &str, all: &'a [Skill]) -> Vec<&'a Skill> {
    let role = words(role);
    let asked: Vec<&[&str]> = TRADES.into_iter().filter(|stems| trade(&role, stems)).collect();
    let names: Vec<Vec<String>> = all.iter().map(|s| words(s.short())).collect();
    let mut ranked: Vec<(usize, &Skill)> = all.iter().zip(&names).filter_map(|(skill, name)| {
        // Its first words say what it is; further on it tells what else it touches.
        let lead = words(&skill.about.chars().take(110).collect::<String>());
        let mut score: usize = asked.iter().map(|stems| if trade(name, stems) { 3 } else if trade(&lead, stems) { 2 } else { 0 }).sum();
        let family = name.first()?;
        let called = role.contains(family) || TRADES.iter().any(|stems| stems.contains(&family.as_str()) && trade(&role, stems));
        if role.iter().any(|w| w.chars().count() > 4 && name.contains(w)) { score += 3; }
        // The pieces of one tool («remotion-…») are for whoever works with it.
        if !called && names.iter().filter(|n| n.first() == Some(family)).count() > 2 { score = score.saturating_sub(2); }
        (score > 1).then_some((score, skill))
    }).collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0));
    ranked.into_iter().take(SUITED).map(|(_, s)| s).collect()
}
/// The ones a message mentions as «/name» or «$name», as Codex writes them, each a word of its own, in the order they are written and once each.
pub fn mentioned<'a>(words: &str, all: &'a [Skill]) -> Vec<&'a Skill> {
    let mut found: Vec<&Skill> = Vec::new();
    for skill in words.split_whitespace().filter_map(|w| written(w, all)) { if !found.contains(&skill) { found.push(skill); } }
    found
}
/// The one a word names. A whole name wins over another that only ends the same; between two that only end the same, neither.
pub fn written<'a>(word: &str, all: &'a [Skill]) -> Option<&'a Skill> {
    let w = word.strip_prefix(['/', '$'])?.trim_end_matches([',', '.', ';', ':', '!', '?', ')']).to_lowercase();
    if let Some(whole) = all.iter().find(|s| s.name.to_lowercase() == w) { return Some(whole); }
    let mut same = all.iter().filter(|s| s.short().to_lowercase() == w);
    same.next().filter(|_| same.next().is_none())
}
/// Asks Codex which ones it has. It only lists: no model is asked anything.
pub fn codex(program: &str, folder: &Path) -> Option<String> {
    let mut child = process::order(program).args(["app-server", "--listen", "stdio://"]).env("PATH", process::path()).current_dir(folder)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let (mut input, output) = (child.stdin.take()?, child.stdout.take()?);
    let folder = folder.to_string_lossy().into_owned();
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || {
        let mut write = |v: Value| writeln!(input, "{v}").and_then(|_| input.flush()).is_ok();
        if !write(json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "bruh_native", "title": "Bruh", "version": env!("CARGO_PKG_VERSION")}, "capabilities": {"experimentalApi": true}}})) { return; }
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            let Ok(event) = serde_json::from_str::<Value>(&line) else { continue };
            match event["id"].as_u64() {
                Some(1) => { write(json!({"method": "initialized", "params": {}})); write(json!({"id": 2, "method": "skills/list", "params": {"cwds": [folder], "forceReload": true}})); }
                Some(2) => { let _ = tell.send(event["result"]["data"][0]["skills"].to_string()); return; }
                _ => {}
            }
        }
    });
    let answer = told.recv_timeout(Duration::from_secs(15)).ok();
    let _ = child.kill();
    let _ = child.wait();
    answer
}

#[cfg(test)]
mod tests {
    use super::{Skill, available, mentioned, suited};
    #[test]
    fn the_ones_that_suit_a_role() {
        let one = |name: &str, about: &str| Skill { name: name.into(), about: about.into(), enabled: true, ..Skill::default() };
        let all = [one("earshot", "Make sounds with earshot whenever a product needs a sound"), one("ffmpeg-skill", "Edit video and audio with local FFmpeg"), one("imagegen", "Generate or edit raster images"),
            one("remotion-docs", "Search Remotion documentation"), one("remotion-create", "Create a new Remotion video"), one("remotion-maps", "Remotion Map animation knowledge"),
            one("yt-seo", "Write the description of a YouTube video"), one("yt-plan", "Plan a week of YouTube uploads"), one("yt-audit", "Audit a YouTube channel")];
        let names = |role: &str| suited(role, &all).iter().map(|s| s.name.as_str()).collect::<Vec<_>>();
        assert_eq!(names("Revisa errores de audio y propone arreglos pequeños."), ["earshot", "ffmpeg-skill"]);
        assert_eq!(names("Edita vídeos")[0], "ffmpeg-skill");
        assert_eq!(names("Prepara portadas"), ["imagegen"]);
        // The pieces of a tool only for who names it; and never more than a few.
        assert!(names("Hace vídeos con Remotion").iter().all(|n| n.starts_with("remotion")));
        assert_eq!(names("Lleva mi canal de YouTube").len(), 3);
        assert!(names("Documenta el código y ordena las notas").is_empty() && names("").is_empty());
    }
    #[test]
    fn folders_and_mentions() {
        let home = std::env::temp_dir().join(format!("bruh-skills-{}", std::process::id()));
        std::fs::create_dir_all(home.join(".claude/skills/revisar")).unwrap();
        std::fs::write(home.join(".claude/skills/revisar/SKILL.md"), "x").unwrap();
        std::fs::create_dir_all(home.join(".claude/skills/synced/bucket1/docx")).unwrap();
        std::fs::write(home.join(".claude/skills/synced/bucket1/docx/SKILL.md"), "---\ndescription: Word docs\n---\n").unwrap();
        std::fs::create_dir_all(home.join(".codex/skills/audio-mix")).unwrap();
        std::fs::write(home.join(".codex/skills/audio-mix/SKILL.md"), "---\ndescription: Mixing audio\n---\n").unwrap();
        let all = available("[]", &home);
        assert_eq!(all.iter().map(|s| s.short()).collect::<Vec<_>>(), ["audio-mix", "docx", "revisar"]);
        assert_eq!(all[2].detail(), "Local");
        let proj = home.join("mi-proyecto");
        std::fs::create_dir_all(proj.join(".agents/skills/local-only")).unwrap();
        std::fs::write(proj.join(".agents/skills/local-only/SKILL.md"), "---\ndescription: Repo helper\n---\n").unwrap();
        assert_eq!(super::in_folder(&proj).iter().map(|s| s.short()).collect::<Vec<_>>(), ["local-only"]);
        let names = |text: &str, all: &[Skill]| mentioned(text, all).iter().map(|s| s.name.clone()).collect::<Vec<_>>();
        assert_eq!(names("usa /Revisar, por favor", &all), ["revisar"]);
        assert_eq!(names("usa $revisar y cobra $5", &all), ["revisar"]);
        assert!(names("mira src/revisar", &all).is_empty() && names("/otra", &all).is_empty());
        let one = |name: &str| Skill { name: name.into(), ..Skill::default() };
        let several = [one("earshot"), one("cinetic"), one("otro:cinetic")];
        assert_eq!(names("usa /earshot y /cinetic, y otra vez /earshot", &several), ["earshot", "cinetic"]);
        let _ = std::fs::remove_dir_all(home);
    }
    #[test]
    fn claude_plugins_only_while_switched_on() {
        let home = std::env::temp_dir().join(format!("bruh-plugins-{}", std::process::id()));
        let plugin = |dir: &std::path::Path, name: &str| {
            let skill = dir.join("skills").join(name);
            std::fs::create_dir_all(&skill).unwrap();
            std::fs::write(skill.join("SKILL.md"), format!("---\ndescription: {name} for tests\n---\n")).unwrap();
        };
        let synced = home.join(".claude/plugins/synced/bucket1/canva");
        plugin(&synced, "canva-autofill");
        let on = home.join(".claude/plugins/cache/cloudflare/cloudflare/1.0.4");
        plugin(&on, "wrangler");
        let off = home.join(".claude/plugins/cache/other/off/1.0.0");
        plugin(&off, "hidden");
        std::fs::write(home.join(".claude/settings.json"), r#"{"enabledPlugins":{"cloudflare@cloudflare":true,"off@other":false}}"#).unwrap();
        std::fs::write(home.join(".claude/plugins/installed_plugins.json"), format!(
            r#"{{"version":2,"plugins":{{"cloudflare@cloudflare":[{{"installPath":"{}"}}],"off@other":[{{"installPath":"{}"}}]}}}}"#, on.display(), off.display())).unwrap();
        let all = available("[]", &home);
        assert_eq!(all.iter().map(|s| s.short()).collect::<Vec<_>>(), ["canva-autofill", "wrangler"]);
        let _ = std::fs::remove_dir_all(home);
    }
    #[cfg(unix)]
    #[test]
    fn codex_lists_them_without_a_turn() {
        use std::os::unix::fs::PermissionsExt;
        let home = std::env::temp_dir().join(format!("bruh-skills-codex-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let fake = home.join("codex");
        std::fs::write(&fake, "#!/bin/sh\nread a; echo '{\"id\":1,\"result\":{}}'; read b; read c; echo '{\"id\":2,\"result\":{\"data\":[{\"skills\":[{\"name\":\"a:b\"}]}]}}'; sleep 5\n").unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(super::codex(&fake.to_string_lossy(), &home).as_deref(), Some(r#"[{"name":"a:b"}]"#));
        let _ = std::fs::remove_dir_all(home);
    }
}
