//! A key, a password or a token that a tool needs, asked for in a card and never in the chat. The model is told where it was left, not
//! what it is: each one goes to a file that only this user can read, and the file is gone when the turn ends. What is asked for by a
//! tool of Bruh itself (`instabox`) does not even touch a file.
use super::*;
use crate::crew::helpers::{PASS, patience};
use std::time::Instant;

const KEY: &str = "request_secret-";
/// Where they are left, inside the folder of Bruh.
const FOLDER: &str = "secretos";
const MOST: usize = 6;
/// A turn that goes on and on does not keep them for ever.
const LONGEST: Duration = Duration::from_secs(3_600);
const ASIDE: &str = "No lo pidas por el chat ni de otra forma: di qué se queda sin hacer y sigue con lo demás.";

/// Those of a time before, when Bruh closes and when it opens: no turn is left that could need them.
pub(super) fn sweep(home: &Path) { let _ = std::fs::remove_dir_all(home.join(FOLDER)); }

pub(super) fn offered() -> Value {
    json!({"name": "request_secret", "description": "Pide al usuario una clave, una contraseña o un token en una tarjeta privada del chat. Úsala siempre que necesites uno: nunca lo pidas por escrito. No verás el valor: te devuelve la ruta de un archivo que solo existe mientras dure tu turno. Si dice que aún no ha contestado, llámala otra vez con wait.",
        "inputSchema": {"type": "object", "properties": {
            "label": {"type": "string", "description": "Qué es, corto: STRIPE_SECRET_KEY o «Contraseña de la base de datos»"},
            "reason": {"type": "string", "description": "Para qué lo vas a usar, en una frase"},
            "url": {"type": "string", "description": "La página https donde se consigue"},
            "fields": {"type": "array", "description": "Solo si hacen falta varios a la vez, como usuario y contraseña", "items": {"type": "object", "properties": {"name": {"type": "string", "description": "Corto y sin espacios"}, "label": {"type": "string"}}, "required": ["name", "label"]}},
            "wait": {"type": "boolean", "description": "true para seguir esperando la tarjeta que ya está a la vista"}}, "required": []}})
}

/// What is asked for. `url` is the page where the user gets it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Need { pub label: String, pub reason: String, pub url: String, pub fields: Vec<Blank> }
/// One in sight, or answered and not collected yet.
pub(crate) struct Wanted { id: String, need: Need, end: Mutex<Option<Answer>> }
pub(super) enum Got { Secret(String, Vec<(String, Hidden)>), Refused, NotYet }

/// A name that can be the one of a file, and of a variable.
fn plain(name: &str) -> String {
    let name: String = name.trim().chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).take(48).collect();
    if name.chars().any(|c| c != '_') { name } else { "secreto".into() }
}
fn read(input: &Value) -> Done<Need> {
    let short = |v: &Value, key: &str, most: usize| text(v, key).split_whitespace().collect::<Vec<_>>().join(" ").chars().take(most).collect::<String>();
    let (label, url) = (short(input, "label", 80), short(input, "url", 300));
    if label.is_empty() { return Err("Falta label: qué necesitas.".into()); }
    let mut fields: Vec<Blank> = vec![];
    for f in input["fields"].as_array().into_iter().flatten().take(MOST) {
        let (name, label) = (plain(text(f, "name")), short(f, "label", 60));
        if !fields.iter().any(|b| b.name.eq_ignore_ascii_case(&name)) { fields.push(Blank { label: if label.is_empty() { name.clone() } else { label }, name }); }
    }
    if fields.is_empty() { fields.push(Blank { name: plain(&label), label: label.clone() }); }
    Ok(Need { label, reason: short(input, "reason", 400), url: if url.starts_with("https://") { url } else { String::new() }, fields })
}

impl Desk {
    /// The `request_secret` tool.
    pub fn request_secret(self: &Arc<Self>, who: &str, input: &Value) -> Done<String> {
        let need = if input["wait"] == true { None } else { Some(read(input)?) };
        let (id, all) = match self.want(who, need)? {
            Got::Secret(id, all) => (id, all),
            Got::Refused => return Ok(format!("El usuario no quiso darlo. {ASIDE}")),
            Got::NotYet => return Ok("El usuario todavía no ha contestado y la tarjeta sigue a la vista. Llama otra vez a request_secret con wait: true, o avanza en lo que no dependa de ella.".into()),
        };
        let folder = self.home.join(FOLDER).join(&id);
        let mut rows = vec![];
        for (name, value) in &all {
            let path = folder.join(name);
            crate::store::write(&path, value.0.as_bytes())?;
            rows.push(format!("- {name}: {}", path.display()));
        }
        // It ended between the answer and here: nobody is left to take them away later.
        if !self.goes_on(who) { let _ = std::fs::remove_dir_all(&folder); return Err("Esa tarea ya terminó.".into()); }
        Ok(format!("El usuario lo guardó. Cada valor está en su archivo:\n{}\nÚsalo desde el archivo, como VAR=\"$(cat archivo)\" o < archivo. No lo leas, no lo imprimas ni lo copies en tu respuesta o en el código. Se borra al acabar tu turno: si tiene que durar, llévalo ahora a su sitio.", rows.join("\n")))
    }
    /// Asks for it and waits as long as the client of who calls does. Without `need` it goes on waiting for the one in sight.
    pub(super) fn want(self: &Arc<Self>, who: &str, need: Option<Need>) -> Done<Got> {
        if who.starts_with(PASS) { return Err("Eres un subagente: no puedes pedir claves al usuario. Di en tu respuesta cuál hace falta.".into()); }
        let Some((hand, client)) = self.hand_of(who) else { return Err("Esa tarea ya terminó.".into()) };
        let alone = self.read(|s| match who.strip_prefix(ASKS) { Some(agent) => s.crew.live.get(agent).is_some_and(|r| r.may().1), None => s.chat(who).is_some_and(|c| c.automation.is_some()) });
        if alone { return Err(format!("En una automatización no hay nadie delante. {ASIDE}")); }
        let wanted = {
            let mut all = self.wanted.lock().unwrap();
            match all.get(who) {
                Some(there) if need.as_ref().is_none_or(|n| *n == there.need) => there.clone(),
                Some(there) if there.end.lock().unwrap().is_none() => return Err("Ya hay una tarjeta tuya a la vista. Espera su respuesta con wait antes de pedir otra.".into()),
                _ => {
                    let Some(need) = need else { return Err("No hay ninguna tarjeta esperando.".into()) };
                    let new = Arc::new(Wanted { id: format!("{KEY}{}", id()), need, end: Mutex::default() });
                    all.insert(who.into(), new.clone());
                    self.show(who, &new, &hand);
                    new
                }
            }
        };
        let limit = Instant::now() + Duration::from_secs(patience(client));
        loop {
            // Taken, not copied: it is given once.
            let end = wanted.end.lock().unwrap().take();
            if let Some(end) = end {
                self.forget_wanted(who, &wanted.id);
                return Ok(match end { Answer::Secret(all) => Got::Secret(wanted.id.clone(), all), _ => Got::Refused });
            }
            if hand.stopped() || self.closed.load(Ordering::SeqCst) { return Err("Esa tarea ya terminó.".into()); }
            if Instant::now() >= limit { return Ok(Got::NotYet); }
            hand.touch();
            std::thread::sleep(Duration::from_millis(80));
        }
    }
    fn forget_wanted(&self, who: &str, id: &str) { let mut all = self.wanted.lock().unwrap(); if all.get(who).is_some_and(|w| w.id == id) { all.remove(who); } }
    /// Puts the card in sight, and somebody who keeps the answer until it is collected and clears everything when the turn ends.
    fn show(self: &Arc<Self>, who: &str, wanted: &Arc<Wanted>, hand: &Arc<Hand>) {
        // Those of an agent are taken away with its turn by how their name begins.
        let card = if who.starts_with(ASKS) { format!("{who}/{}", wanted.id) } else { wanted.id.clone() };
        let Need { label, reason, url, fields } = wanted.need.clone();
        let item = Approval { id: card, chat: who.into(), title: label, reason, detail: url, secrets: fields, delicate: true, ..Approval::default() };
        let (desk, who, wanted, hand) = (Arc::downgrade(self), who.to_owned(), wanted.clone(), hand.clone());
        std::thread::spawn(move || {
            let Some(strong) = desk.upgrade() else { return };
            let answer = strong.ask(item);
            *wanted.end.lock().unwrap() = Some(answer);
            let folder = strong.home.join(FOLDER).join(&wanted.id);
            drop(strong);
            let since = Instant::now();
            while since.elapsed() < LONGEST {
                let Some(desk) = desk.upgrade() else { break };
                if hand.stopped() || !desk.hand_of(&who).is_some_and(|(now, _)| Arc::ptr_eq(&now, &hand)) { break; }
                drop(desk);
                std::thread::sleep(Duration::from_millis(500));
            }
            wanted.end.lock().unwrap().take();
            if let Some(desk) = desk.upgrade() { desk.forget_wanted(&who, &wanted.id); }
            let _ = std::fs::remove_dir_all(folder);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_asked_for_gets_a_name_of_its_own() {
        let one = read(&json!({"label": " STRIPE_SECRET_KEY ", "reason": "Crear\nel cobro", "url": "http://malo.example"})).unwrap();
        assert_eq!((one.label.as_str(), one.reason.as_str(), one.url.as_str()), ("STRIPE_SECRET_KEY", "Crear el cobro", ""));
        assert_eq!(one.fields, [Blank { name: "STRIPE_SECRET_KEY".into(), label: "STRIPE_SECRET_KEY".into() }]);
        let two = read(&json!({"label": "Base de datos", "url": "https://a.example/claves", "fields": [{"name": "../usuario", "label": "Usuario"}, {"name": "clave"}, {"name": "CLAVE", "label": "Otra"}]})).unwrap();
        assert_eq!(two.fields.iter().map(|f| (f.name.as_str(), f.label.as_str())).collect::<Vec<_>>(), [("___usuario", "Usuario"), ("clave", "clave")]);
        assert!(read(&json!({"reason": "x"})).is_err() && plain("¿?") == "secreto");
    }
    #[test]
    fn what_was_written_is_never_printed() { assert!(!format!("{:?}", Answer::Secret(vec![("a".into(), Hidden("sk_inventada".into()))])).contains("inventada")); }
}
