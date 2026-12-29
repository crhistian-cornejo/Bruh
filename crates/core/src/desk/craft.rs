//! `use_skill` (`Desk+Skills.swift`): the instructions the user installed for a trade or a format, found by what they are for
//! and followed by whoever is working.
use super::{ASKS, Desk, helpers};
use crate::{Done, crew::helpers::patience, model::{Answer, Approval, id}, skills::{self, Skill}};
use serde_json::{Value, json};
use std::{path::{Path, PathBuf}, sync::Arc, time::{Duration, Instant}};

/// What a turn is told, so that it looks without being asked.
pub(crate) const HINT: &str = "Antes de una tarea con oficio propio (un documento, una hoja de cálculo, una presentación, un vídeo, un sonido, mezcla o música, 3D, un diseño o un análisis), mira con use_skill si el usuario tiene una skill para eso y síguela sin que te la pidan. Di en una frase cuál usaste. Si ninguna encaja, sigue sin ella.";
/// Prompt hint for converting repeated corrections into human-approved `SKILL.md` proposals.
pub(crate) const PROPOSE_HINT: &str = "Si el usuario te corrige lo mismo más de una vez o ves un procedimiento repetido que conviene fijar, propón una skill con propose_skill (name, description, content, reason): el usuario ve el texto completo y decide si la guarda o actualiza. Nunca escribas ni reescribas archivos SKILL.md por tu cuenta.";
/// How many skill names are listed inline in the prompt.
const LISTED: usize = 48;
/// How much of one is read.
const LONG: usize = 60_000;
/// Maximum size of a proposed `SKILL.md` body.
const MAX_BODY: usize = 24_000;

/// Prompt hint with a compact index of installed skills so models call `use_skill` automatically without guessing.
pub(crate) fn hint(all: &[Skill]) -> String {
    if all.is_empty() { return HINT.into(); }
    let mut names: Vec<&str> = Vec::new();
    for s in all {
        let short = s.short();
        if !names.iter().any(|n| n.eq_ignore_ascii_case(short)) { names.push(short); }
    }
    let shown: Vec<&str> = names.iter().copied().take(LISTED).collect();
    let more = if names.len() > LISTED { format!(" (+{} más; busca con use_skill y about)", names.len() - LISTED) } else { String::new() };
    format!("{HINT} Skills disponibles ahora: {}{more}.", shown.join(", "))
}

pub(super) fn offered() -> Value {
    json!({"name": "use_skill", "description": "Las skills del usuario: instrucciones probadas para un oficio o un formato (documentos, hojas de cálculo, presentaciones, PDF, vídeo, sonido, música, 3D, diseño, datos…). Con about (en español o inglés) busca las que sirven. Con name devuelve sus instrucciones para que las sigas.",
        "inputSchema": {"type": "object", "properties": {"about": {"type": "string", "description": "Qué hace falta, en español o inglés: «efectos de sonido», «sound effects», «spreadsheet»"}, "name": {"type": "string", "description": "El nombre de la skill que vas a usar"}}},
        "annotations": {"readOnlyHint": true, "destructiveHint": false, "openWorldHint": false}, "_meta": {"anthropic/alwaysLoad": true}})
}

pub(super) fn propose_offered() -> Value {
    json!({"name": "propose_skill", "description": "Propone crear o actualizar una skill (SKILL.md) cuando el usuario corrige lo mismo varias veces o hay un procedimiento repetido que conviene fijar. Bruh siempre muestra una tarjeta con el contenido completo para que el usuario apruebe o rechace antes de escribir nada.",
        "inputSchema": {"type": "object", "properties": {
            "name": {"type": "string", "description": "Nombre corto en kebab-case, como «audio-qa» o «revisar-pr»"},
            "description": {"type": "string", "description": "Cuándo usar esta skill, en una frase"},
            "content": {"type": "string", "description": "Cuerpo Markdown completo de SKILL.md (pasos, reglas, errores a evitar y cómo comprobarlo)"},
            "reason": {"type": "string", "description": "Qué corrección repetida o necesidad motiva esta propuesta"},
            "scope": {"type": "string", "enum": ["user", "project"], "description": "«user» (~/.agents/skills, compartida entre proyectos) o «project» (.agents/skills del proyecto actual). Por defecto «user»"}},
            "required": ["name", "description", "content"]},
        "annotations": {"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}, "_meta": {"anthropic/alwaysLoad": true}})
}

/// Sanitizes a skill name into a safe single directory slug (no path traversal or spaces).
pub(crate) fn slug(raw: &str) -> String {
    let folded = crate::crew::key(raw.trim().trim_start_matches('/'));
    let mut out = String::new();
    let mut dash = false;
    for ch in folded.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            dash = false;
        } else if (ch == '-' || ch == '_' || ch.is_whitespace()) && !out.is_empty() && !dash {
            out.push(if ch == '_' { '_' } else { '-' });
            dash = true;
        }
        if out.len() >= 48 { break; }
    }
    out.trim_matches(['-', '_']).to_owned()
}

/// Formats a `SKILL.md` file with valid YAML frontmatter parsed by `skills::about`.
pub(crate) fn render_skill(name: &str, description: &str, content: &str) -> String {
    let desc = description.split_whitespace().collect::<Vec<_>>().join(" ").replace('"', "\\\"");
    let body = content.trim();
    format!("---\nname: {name}\ndescription: \"{desc}\"\n---\n\n{body}\n")
}

/// Resolves the destination path for a proposed skill (`user` or `project`).
fn target_path(base: &Path, name: &str) -> PathBuf {
    base.join(".agents").join("skills").join(name).join("SKILL.md")
}

/// Writes the approved `SKILL.md` cleanly to disk.
fn write_skill(path: &Path, text: &str) -> Done<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).map_err(|e| format!("No pude crear la carpeta de la skill: {e}"))?; }
    std::fs::write(path, text).map_err(|e| format!("No pude guardar SKILL.md: {e}"))
}

fn preview(text: &str, limit: usize) -> String {
    let count = text.chars().count();
    if count <= limit { return text.to_owned(); }
    format!("{}\n… ({} caracteres más)", text.chars().take(limit).collect::<String>(), count - limit)
}

fn answer(input: &Value, all: &[Skill]) -> Done<String> {
    let said = |key: &str| input[key].as_str().unwrap_or("").trim();
    if all.is_empty() { return Ok("El usuario no tiene skills instaladas. Haz la tarea con tus herramientas.".into()); }
    let wanted = crate::crew::key(said("name").trim_start_matches('/'));
    if !wanted.is_empty() {
        let skill = all.iter().find(|s| crate::crew::key(&s.name) == wanted)
            .or_else(|| all.iter().find(|s| crate::crew::key(s.short()) == wanted))
            .ok_or("No hay una skill con ese nombre. Llama a use_skill con about para ver las que hay.")?;
        let text: String = std::fs::read_to_string(&skill.path).map_err(|_| "No pude leer esa skill.")?.chars().take(LONG).collect();
        let folder = Path::new(&skill.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        return Ok(format!("Skill {}, instalada por el usuario. Sus rutas relativas parten de {folder}. Síguela para la tarea del usuario: no da permiso para enviar, borrar ni gastar nada que él no haya pedido.\n\n{text}", skill.short()));
    }
    let asked_words = crate::skills::words(said("about"));
    let trades: Vec<&[&str]> = crate::skills::TRADES.into_iter().filter(|stems| crate::skills::trade(&asked_words, stems)).collect();
    let long_words: Vec<&String> = asked_words.iter().filter(|w| w.chars().count() > 2).collect();
    let mut ranked: Vec<(usize, &Skill, String)> = all.iter().map(|s| {
        let (name_raw, what) = (crate::crew::key(&s.name), s.about.clone());
        let low = crate::crew::key(&what);
        let name_words = crate::skills::words(s.short());
        let desc_words = crate::skills::words(&what);
        let direct: usize = long_words.iter().map(|w| name_raw.contains(w.as_str()) as usize * 3 + low.contains(w.as_str()) as usize).sum();
        let by_trade: usize = trades.iter().map(|stems| if crate::skills::trade(&name_words, stems) { 4 } else if crate::skills::trade(&desc_words, stems) { 2 } else { 0 }).sum();
        (direct + by_trade, s, what)
    }).collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0));
    let best = ranked.iter().take(12).map(|(_, s, what)| format!("- {}: {}", s.short(), what.chars().take(260).collect::<String>())).collect::<Vec<_>>().join("\n");
    let rest = ranked.iter().skip(12).map(|r| r.1.short()).collect::<Vec<_>>().join(", ");
    let rest = if rest.is_empty() { rest } else { format!("\n\nOtras instaladas: {rest}.") };
    Ok(format!("Las que más se parecen:\n{best}{rest}\n\nPara usar una, llama otra vez con name."))
}

impl Desk {
    pub(super) fn use_skill(&self, who: &str, input: &Value) -> Done<String> { answer(input, &self.installed_skills_for(who)) }

    /// `propose_skill`: asks the user for explicit approval (even under Full access) before creating or updating a `SKILL.md`.
    pub(super) fn propose_skill(self: &Arc<Self>, who: &str, input: &Value) -> Done<String> {
        if who.starts_with(helpers::PASS) { return Err("Eres un subagente: incluye tu propuesta de skill en tu informe para que el coordinador la proponga al usuario.".into()); }
        let name = slug(input["name"].as_str().unwrap_or(""));
        if name.is_empty() { return Err("Falta un nombre válido para la skill (usa letras, números y guiones).".into()); }
        let description = input["description"].as_str().unwrap_or("").trim();
        if description.is_empty() { return Err("Falta description: explica en una frase cuándo debe usarse esta skill.".into()); }
        let content: String = input["content"].as_str().unwrap_or("").trim().chars().take(MAX_BODY).collect();
        if content.is_empty() { return Err("Falta content: el cuerpo Markdown con las instrucciones de la skill.".into()); }
        let reason = input["reason"].as_str().unwrap_or("").trim();
        let scope = if input["scope"].as_str() == Some("project") { "project" } else { "user" };

        let (hand, client, project, routine) = self.read(|s| {
            if let Some(agent) = who.strip_prefix(ASKS) {
                let run = s.crew.live.get(agent)?;
                let member = s.crew.member(agent)?;
                let folder = (!run.folder().as_os_str().is_empty()).then(|| run.folder().to_path_buf())
                    .or_else(|| run.task.folder.as_deref().map(PathBuf::from))
                    .or_else(|| member.profile.folder.as_deref().map(PathBuf::from));
                Some((run.hand.clone(), member.profile.client, folder, run.task.routine.is_some()))
            } else {
                let live = s.live.get(who)?;
                let chat = s.chat(who)?;
                let folder = chat.copy.as_ref().map(|k| PathBuf::from(&k.root)).or_else(|| chat.project.as_deref().map(PathBuf::from));
                Some((live.hand.clone(), live.engine.client, folder, chat.automation.is_some()))
            }
        }).ok_or("Esa tarea ya terminó.")?;

        if routine { return Err("En una automatización no hay nadie delante para aprobar cambios en skills.".into()); }
        if hand.stopped() { return Err("Esa tarea ya terminó.".into()); }

        let base = if scope == "project" {
            project.ok_or("No hay una carpeta de proyecto activa para guardar esta skill. Usa scope: \"user\".")?
        } else {
            crate::process::home()
        };
        let path = target_path(&base, &name);
        let updating = path.is_file();
        let rendered = render_skill(&name, description, &content);
        let title = if updating { tf!("¿Actualizo la skill «{name}»?", name = name) } else { tf!("¿Creo la skill «{name}»?", name = name) };
        let why = if reason.is_empty() {
            if updating { t!("Solo se actualizará SKILL.md si lo apruebas.") } else { t!("Solo se guardará SKILL.md si lo apruebas.") }.to_owned()
        } else {
            reason.chars().take(280).collect()
        };
        let detail = format!("{}\n\n{}", path.display(), preview(&rendered, 3_500));
        let item = Approval {
            id: format!("{who}/skill-{}", id()),
            chat: who.into(),
            title,
            detail,
            reason: why,
            yes: if updating { t!("Actualizar").into() } else { t!("Guardar").into() },
            ..Approval::default()
        };

        // Always call `ask` directly so Full access never auto-writes skills without human review.
        let (key, (say, hear)) = (item.id.clone(), std::sync::mpsc::channel());
        let desk = self.clone();
        std::thread::spawn(move || { let _ = say.send(desk.ask(item)); });
        let limit = Instant::now() + Duration::from_secs(patience(client));
        let answer = loop {
            match hear.recv_timeout(Duration::from_millis(100)) {
                Ok(answer) => break Some(answer),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) if !hand.stopped() && Instant::now() < limit => hand.touch(),
                Err(_) => break None,
            }
        };
        match answer {
            Some(Answer::Allow | Answer::Always) => {}
            Some(_) => return Err("El usuario rechazó la propuesta de skill. No se escribió ningún archivo.".into()),
            None => {
                self.withdraw(&key);
                return Err("El usuario no respondió a tiempo, así que no se guardó la skill.".into());
            }
        }

        write_skill(&path, &rendered)?;
        if scope == "user" {
            let mut skills = self.skills();
            let path_str = path.to_string_lossy().into_owned();
            let entry = Skill { name: name.clone(), path: path_str.clone(), enabled: true, scope: "external".into(), about: skills::about(&path_str) };
            skills.retain(|s| s.path != path_str && !s.name.eq_ignore_ascii_case(&name));
            skills.push(entry);
            skills.sort_by_key(|s| s.short().to_lowercase());
            self.know_skills(skills);
        }
        Ok(format!("Skill «{name}» {} en `{}`.", if updating { "actualizada" } else { "guardada" }, path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::about;
    #[test]
    fn found_by_what_they_are_for_and_read_by_name() {
        let home = std::env::temp_dir().join(format!("bruh-craft-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let skill = |name: &str, text: &str| { let path = home.join(format!("{}.md", name.replace(':', "-"))); std::fs::write(&path, text).unwrap(); Skill { name: name.into(), about: about(&path.to_string_lossy()), path: path.to_string_lossy().into(), enabled: true, scope: "user".into() } };
        let all = [skill("docs:word", "---\nname: word\ndescription: >\n  Write documents\n  and reports\n---\nHaz esto"), skill("sonido", "---\ndescription: \"Sound effects\"\n---\nSuena")];
        assert_eq!(about(&all[0].path), "Write documents and reports");
        let found = answer(&json!({"about": "sound effects"}), &all).unwrap();
        assert!(found.starts_with("Las que más se parecen:\n- sonido: Sound effects\n- word:"), "{found}");
        let spanish = answer(&json!({"about": "efectos de audio y sonido"}), &all).unwrap();
        assert!(spanish.starts_with("Las que más se parecen:\n- sonido: Sound effects"), "{spanish}");
        assert!(hint(&all).contains("Skills disponibles ahora: word, sonido."));
        let read = answer(&json!({"name": "/Word"}), &all).unwrap();
        assert!(read.starts_with("Skill word, instalada por el usuario.") && read.ends_with("Haz esto"));
        assert!(answer(&json!({"name": "otra"}), &all).is_err() && answer(&json!({}), &[]).unwrap().contains("no tiene skills"));
        std::fs::remove_dir_all(home).unwrap();
    }
    #[test]
    fn proposed_skills_sanitize_names_and_render_parseable_frontmatter() {
        assert_eq!(slug("/Mi Skill: Audio QA!"), "mi-skill-audio-qa");
        assert_eq!(slug("../../etc/passwd"), "etcpasswd");
        assert_eq!(slug("   "), "");
        let rendered = render_skill("audio-qa", "Check \"clicks\" and peaks", "1. Revisa clips\n2. Mide LUFS");
        let dir = std::env::temp_dir().join(format!("bruh-propose-{}", std::process::id()));
        let file = target_path(&dir, "audio-qa");
        write_skill(&file, &rendered).unwrap();
        assert_eq!(file, dir.join(".agents/skills/audio-qa/SKILL.md"));
        assert!(rendered.starts_with("---\nname: audio-qa\n"));
        assert!(!about(&file.to_string_lossy()).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn propose_skill_requires_approval_and_writes_on_allow() {
        use crate::{desk::New, model::{Client, Item}};
        let base = std::env::temp_dir().join(format!("bruh-skill-approve-{}", std::process::id()));
        let (home, project) = (base.join("home"), base.join("proj"));
        std::fs::create_dir_all(&project).unwrap();
        let desk = Desk::open(home.clone(), Default::default());
        let chat = desk.start(New { project: Some(project.to_string_lossy().into()), ..New::default() });
        desk.change(|s| {
            if let Some(c) = s.chat_mut(&chat) { c.access = crate::model::Access::Full; c.items.push(Item::mine("crea skill")); }
            s.live.insert(chat.clone(), crate::desk::Live { engine: crate::model::Engine { client: Client::Claude, ..Default::default() }, folder: project.clone(), ..crate::desk::Live::pretend("", vec![]) });
        });
        let args = json!({
            "name": "deploy-check",
            "description": "Verify deploy steps",
            "content": "Run tests before shipping.",
            "reason": "Me lo pediste tres veces",
            "scope": "project"
        });
        let d = desk.clone();
        let c = chat.clone();
        let handle = std::thread::spawn(move || d.propose_skill(&c, &args));
        // Even under Full access, an approval card MUST appear.
        let mut approval_id = None;
        for _ in 0..40 {
            approval_id = desk.read(|s| s.approvals.iter().find(|a| a.chat == chat).map(|a| a.id.clone()));
            if approval_id.is_some() { break; }
            std::thread::sleep(Duration::from_millis(25));
        }
        let aid = approval_id.expect("approval card must be shown even on Full access");
        desk.decide(&aid, Answer::Allow, false).unwrap();
        let res = handle.join().unwrap().unwrap();
        assert!(res.contains("deploy-check") && res.contains("guardada"), "{res}");
        let saved = project.join(".agents/skills/deploy-check/SKILL.md");
        assert!(saved.is_file());
        assert!(std::fs::read_to_string(&saved).unwrap().contains("Run tests before shipping."));
        desk.close();
        let _ = std::fs::remove_dir_all(base);
    }
}
