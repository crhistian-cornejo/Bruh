//! Google Flow among the connectors. It is not in any account of the clients: Bruh drives it from this computer (`crate::flow`), so
//! `use_connector` makes the picture or the clip here and nobody else is asked.
use super::Connector;
use crate::{Done, desk::Desk, flow::{self, Scene}, hand::Hand, model::{Access, Answer, Approval}};
use serde_json::{Value, json};
use std::{path::Path, sync::Arc};

/// How it is told apart from the rest. The first app kept it under this name too, and old conversations carry it.
pub const FLOW: &str = "local.flow";
const RATIOS: [&str; 5] = ["16:9", "9:16", "1:1", "4:3", "3:4"];

impl Connector {
    pub fn flow() -> Connector { Connector::new(FLOW, "Google Flow") }
    pub fn is_flow(&self) -> bool { self.id == FLOW }
}
/// What `use_connector` takes for it, besides the task.
pub(super) fn fields() -> Value {
    json!({"type": "object", "description": "Solo con Google Flow. Imagen si se omite; task es la descripción de la toma", "properties": {
        "video": {"type": "boolean"}, "ratio": {"type": "string", "enum": RATIOS, "description": "En vídeo, 16:9 o 9:16"},
        "seconds": {"type": "integer", "description": "Solo vídeo, de 3 a 15. 8 si se omite"}, "quality": {"type": "string", "enum": ["360p", "720p"], "description": "Solo vídeo. 360p gasta un tercio"},
        "references": {"type": "array", "items": {"type": "string"}, "description": "Rutas de imágenes para guiarse"},
        "first": {"type": "string", "description": "Ruta del primer fotograma, en vez de references"}, "last": {"type": "string", "description": "Ruta del último, junto a first"}}})
}
/// What was asked, checked before anything leaves the computer.
fn scene(task: &str, asked: &Value) -> Done<Scene> {
    let video = asked["video"] == true;
    let picture = |v: &Value| -> Done<Option<String>> {
        let Some(path) = v.as_str().filter(|p| !p.is_empty()) else { return Ok(None) };
        // Only pictures: what goes here is sent to Google.
        let good = Path::new(path).is_absolute() && Path::new(path).is_file() && Path::new(path).extension().and_then(|e| e.to_str()).is_some_and(|e| ["png", "jpg", "jpeg", "webp", "heic", "gif"].contains(&e.to_lowercase().as_str()));
        if good { Ok(Some(path.into())) } else { Err(format!("«{path}» no es una imagen de este equipo. Da su ruta completa.")) }
    };
    let (first, last) = (picture(&asked["first"])?, picture(&asked["last"])?);
    if last.is_some() && first.is_none() { return Err("El último fotograma va junto al primero: da también first.".into()); }
    let mut looks = Vec::new();
    for one in asked["references"].as_array().into_iter().flatten() { looks.extend(picture(one)?); }
    if first.is_some() && !looks.is_empty() { return Err("Flow admite references o first y last, no las dos cosas.".into()); }
    let ratio = asked["ratio"].as_str().filter(|r| RATIOS.contains(r)).unwrap_or("16:9");
    if video && !["16:9", "9:16"].contains(&ratio) { return Err("Un vídeo de Flow es 16:9 o 9:16.".into()); }
    Ok(Scene { video, prompt: task.into(), ratio: ratio.into(), seconds: asked["seconds"].as_u64().map_or(8, |n| n.clamp(3, 15) as u32), quality: asked["quality"].as_str().map(str::to_owned), first, last, looks })
}

impl Desk {
    pub(super) fn film(&self, chat: &str, task: &str, asked: &Value, access: Access, alone: bool, hand: &Arc<Hand>, cards: &str) -> Done<String> {
        if access.looks() { return Err("Este chat es de solo lectura y Google Flow crea archivos. Díselo al usuario.".into()); }
        let server = self.connections.flow_server().ok_or("Google Flow ya no está activado en Ajustes → Conectores.")?;
        let scene = scene(task, asked)?;
        // Paying is what full access does not cover, and nobody is there to say yes. A picture costs nothing.
        if alone && scene.video { return Err("Un vídeo gasta créditos y en una automatización no hay nadie que lo apruebe. Haz solo imágenes.".into()); }
        // Google sees the words and the pictures, and a clip is paid: the user reads all of it before.
        let sent: Vec<&String> = scene.first.iter().chain(&scene.last).chain(&scene.looks).collect();
        let detail = std::iter::once(scene.prompt.clone()).chain(sent.iter().map(|f| f.to_string())).collect::<Vec<_>>().join("\n");
        let reason = if scene.video { tf!("Gasta hasta {n} créditos de tu cuenta de Google.", n = scene.price()) } else { t!("Usa tu cuenta de Google. Las imágenes no gastan créditos.").into() };
        let title = if scene.video { t!("Crear un vídeo con Google Flow") } else { t!("Crear una imagen con Google Flow") };
        let item = Approval { id: format!("{cards}flow-{}", crate::model::id()), chat: chat.into(), title: title.into(), detail, reason, yes: t!("Crear").into(), ..Approval::default() };
        if !matches!(self.allowed(chat, item), Answer::Allow | Answer::Always) { return Err("El usuario no lo permitió. No se gastó nada; no lo intentes por otra vía.".into()); }
        if hand.stopped() { return Err("Esa tarea ya terminó.".into()); }
        let made = flow::make(&scene, &server, hand).map_err(|why| format!("Google Flow no pudo: {why} No lo repitas sin que el usuario lo pida."))?;
        Ok(format!("{} con Google Flow: {}\nEnséñaselo al usuario con show_files.", if scene.video { "Vídeo creado" } else { "Imagen creada" }, made.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_scene_is_checked_before_it_leaves() {
        let one = scene("un faro", &Value::Null).unwrap();
        assert!(!one.video && one.price() == 0 && one.ratio == "16:9");
        assert_eq!(scene("x", &json!({"video": true, "seconds": 90, "ratio": "9:16"})).unwrap().seconds, 15);
        assert!(scene("x", &json!({"video": true, "ratio": "1:1"})).is_err());
        assert!(scene("x", &json!({"references": ["/etc/passwd"]})).is_err());
        assert!(scene("x", &json!({"last": ""})).is_ok());
    }
    #[test]
    fn it_belongs_to_no_client() {
        let flow = Connector::flow();
        assert!(flow.own(crate::model::Client::Codex, &[]).is_none() && flow.own(crate::model::Client::Claude, &["Google Flow".into()]).is_none());
    }
}
