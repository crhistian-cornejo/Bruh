//! The passwords of the user in the browser: the site of outside a model may be on because a login of it was lent, and the signing
//! in, which writes the password in the page without the model ever reading it.
use super::tools::{gone, opened, soon, theirs};
use crate::room::Room;
use bruh_core::{crew::ASKS, door::{Part, address, local}, model::{Answer, Approval}};
use bruh_system::logins::{Leave, Login, Logins, Secret, bare, same, site_of};
use futures::channel::oneshot;
use gpui::*;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::{Arc, Mutex}, time::Duration};

const OUTSIDE: &str = "Esa página no es de este equipo y el usuario no te ha dejado ningún acceso para ella: solo la ve él. Sin un acceso suyo solo puedes usar páginas de este equipo.";
const ALONE: &str = "En una automatización no hay nadie delante: solo puedes usar los accesos que el usuario dejó en «Siempre».";
const NO: &str = "El usuario no te deja usar ese sitio.";

/// What the browser keeps of all this while Bruh is open. Nothing of it goes to disk.
#[derive(Default)]
pub struct Lent {
    /// The site of outside a model is on now: the page may move inside it and nowhere else.
    site: Arc<Mutex<Option<String>>>,
    /// What the user answered to each conversation about each site.
    said: HashMap<(String, String), bool>,
    /// The passwords written in the page, so that none comes back in what is read of it.
    written: Vec<Secret>,
}
impl Lent {
    /// For the page itself, which asks before going anywhere.
    pub fn site(&self) -> Arc<Mutex<Option<String>>> { self.site.clone() }
    pub fn put(&self, site: Option<String>) { *self.site.lock().unwrap() = site; }
    /// The page is gone, and what was written in it with it.
    pub fn forget(&mut self) { self.written.clear(); self.put(None); }
    /// The page is gone, but not the leave of the user.
    pub fn unwrite(&mut self) { self.written.clear(); }
    pub fn wrote(&self) -> bool { !self.written.is_empty() }
    pub fn scrub(&self, text: String) -> String { scrub(text, self.written.iter().map(Secret::reveal)) }
}

/// Whether the page may go there. With a site lent, a model stays in it: not even this computer is reached from there.
pub fn may_go(url: &str, free: bool, lent: Option<&str>) -> bool {
    match lent {
        Some(site) if !free => url == "about:blank" || url == "about:srcdoc" || url.starts_with("https://") && site_of(url).is_some_and(|there| same(&there, site)),
        _ => super::may_go(url, free),
    }
}

/// The logins of the user, or the invented ones of a photo.
pub fn book(room: &Room) -> Arc<Logins> { room.parts.sides.nav.vault.demo.clone().unwrap_or_else(|| Arc::new(Logins::at(&room.desk.home, room.body.vault.clone()))) }
/// Who is asking, as the user knows them.
fn who(room: &Room, chat: &str) -> String { chat.strip_prefix(ASKS).and_then(|agent| room.desk.read(|s| s.crew.member(agent).map(|m| m.profile.name.clone()))).unwrap_or_else(|| "Bruh".into()) }
/// Nobody is there to answer.
fn alone(room: &Room, chat: &str) -> bool { room.body.may(chat).is_none_or(|m| m.2) }
/// Only this computer can say yes to these: not the phone.
fn card(chat: &str, title: String, reason: &str, yes: &str) -> Approval { Approval { chat: chat.into(), title, reason: reason.into(), yes: yes.into(), delicate: true, ..Approval::default() } }

/// What it takes for a model to be on that address: nothing, the yes of the user (the site and the card that asks it), or no way.
pub fn entry(room: &Room, chat: &str, url: &str) -> Result<Option<(String, Approval)>, String> {
    if url == "about:blank" || local(url) { return Ok(None); }
    let Some(site) = site_of(url) else { return Err(OUTSIDE.into()) };
    // Not even asked for: the user already said no to the whole site.
    if !room.web.policy.allows(url) { return Err(t!("El acceso a este sitio está bloqueado en Ajustes.").into()); }
    let all = book(room).lent(url);
    if all.is_empty() { return Err(OUTSIDE.into()); }
    if all.iter().any(|l| l.agents == Leave::Always) { return Ok(None); }
    if alone(room, chat) { return Err(ALONE.into()); }
    let site = bare(&site).to_owned();
    match room.page_of(chat).and_then(|w| w.lent.said.get(&(chat.to_owned(), site.clone()))) {
        Some(true) => Ok(None),
        Some(false) => Err(NO.into()),
        None => {
            let title = tf!("¿Dejo que {who} use {site}?", who = who(room, chat), site = site);
            Ok(Some((site, card(chat, title, t!("Podrá abrirlo y usarlo en el navegador de Bruh, con tu sesión, en esta conversación."), t!("Permitir")))))
        }
    }
}
/// Where the tool is going to be.
fn target(room: &Room, chat: &str, tool: &str, input: &Value) -> Option<String> {
    if tool != "web_open" { return room.page_of(chat).filter(|w| w.opened()).map(|w| w.here()); }
    let raw = input["url"].as_str().unwrap_or("");
    address(raw).or_else(|| super::place(raw).ok())
}
/// Whether this call may wait for the user, so the other pages do not wait with it.
pub fn asks(room: &Room, chat: &str, tool: &str, input: &Value) -> bool {
    tool == "web_login" || tool != "web_logins" && tool != "web_comments" && target(room, chat, tool, input).is_some_and(|url| matches!(entry(room, chat, &url), Ok(Some(_))))
}
/// The card, and its answer. It waits off the thread that draws.
async fn answered(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, card: Approval) -> Result<bool, String> {
    let desk = this.update(cx, |room, _| room.desk.clone()).map_err(gone)?;
    let (say, hear) = oneshot::channel();
    std::thread::spawn(move || { let _ = say.send(matches!(desk.ask(card), Answer::Allow | Answer::Always)); });
    hear.await.map_err(gone)
}
/// Asks the user, once for each conversation and site, before a model is on a page of outside.
pub async fn leave(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, chat: &str, tool: &str, input: &Value) -> Result<(), String> {
    let need = this.update(cx, |room, _| target(room, chat, tool, input).map_or(Ok(None), |url| entry(room, chat, &url))).map_err(gone)??;
    let Some((site, card)) = need else { return Ok(()) };
    let yes = answered(this, cx, card).await?;
    // A task that was stopped is not a no of the user.
    this.update(cx, |room, _| if yes || room.desk.goes_on(chat) { room.web_of(chat).lent.said.insert((chat.into(), site), yes); }).map_err(gone)?;
    if yes { Ok(()) } else { Err(NO.into()) }
}
/// Opens what a model asks for: this computer as always, and outside only where a login was lent.
pub fn open(room: &mut Room, chat: &str, raw: &str, window: &Window) -> Result<(), String> {
    match super::place(raw) {
        Ok(url) if address(raw).is_none() && !local(&url) => {
            if entry(room, chat, &url)?.is_some() { return Err(NO.into()); }
            let site = site_of(&url).ok_or(OUTSIDE)?;
            room.web_of(chat).open_lent(url, site, window)
        }
        _ => room.web_of(chat).open_local(raw, window),
    }
}

/// `web_logins` and `web_login`.
pub async fn answer(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, chat: &str, tool: &str, input: &Value) -> Result<Vec<Part>, String> {
    let said = if tool == "web_logins" { this.update(cx, |room, _| list(room, chat)).map_err(gone)?? } else { sign_in(this, cx, chat, input).await? };
    Ok(vec![Part::Text(said)])
}
/// What there is for the page in front: who and with which leave, and nothing more.
fn list(room: &Room, chat: &str) -> Result<String, String> {
    let web = opened(room, chat)?;
    let all = book(room).lent(&web.here());
    if all.is_empty() { return Ok("No hay ningún acceso que puedas usar en la página abierta.".into()); }
    let rows: Vec<String> = all.iter().map(|l| format!("- {} ({})", named(l), if l.agents == Leave::Always { "siempre" } else { "preguntando antes" })).collect();
    Ok(format!("Accesos para esta página. Usa web_login; con varios, di cuál con user.\n{}", rows.join("\n")))
}
fn named(login: &Login) -> &str { if login.user.is_empty() { "(sin usuario)" } else { &login.user } }

async fn sign_in(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, chat: &str, input: &Value) -> Result<String, String> {
    let (login, ask, book, who) = this.update(cx, |room, _| {
        match room.body.may(chat) { None => return Err("Esa tarea ya terminó.".to_owned()), Some((false, ..)) => return Err("El usuario pidió no cambiar nada.".into()), _ => {} }
        let here = opened(room, chat)?.here();
        let (book, who) = (book(room), who(room, chat));
        let mut all = book.lent(&here);
        if let Some(user) = input["user"].as_str().map(str::trim).filter(|u| !u.is_empty()) { all.retain(|l| l.user.eq_ignore_ascii_case(user)); }
        if all.len() > 1 { return Err(format!("Hay varios accesos: di cuál con user ({}).", all.iter().map(named).collect::<Vec<_>>().join(", "))); }
        let login = all.pop().ok_or("No hay ningún acceso que puedas usar en la página abierta. Míralo con web_logins.")?;
        if login.agents != Leave::Always && alone(room, chat) { return Err(ALONE.into()); }
        let ask = (login.agents != Leave::Always).then(|| card(chat, tf!("¿Dejo que {who} entre en {site} como {user}?", who = who, site = login.site, user = named(&login)), t!("No verá la contraseña: Bruh la escribe en la página."), t!("Permitir")));
        Ok((login, ask, book, who))
    }).map_err(gone)??;
    if let Some(card) = ask && !answered(this, cx, card).await? { return Err(format!("El usuario no te deja entrar con {}.", named(&login))); }
    // The keychain may ask the user, so it is read away from the window.
    let (vault, id) = (book.clone(), login.id.clone());
    let password = cx.background_executor().spawn(async move { vault.secret(&id) }).await.ok_or("No pude leer esa contraseña en el llavero.")?;
    let send = input["submit"] == true;
    let filled = this.update(cx, |room, _| {
        // Time has passed: the real address of the page and the leave are looked at again in this very moment.
        let (url, there) = room.page_of(chat).map(|w| (w.here(), w.opened())).unwrap_or_default();
        let site = site_of(&url).filter(|s| there && same(&login.site, s)).ok_or("La página cambió de sitio: no escribí nada.")?;
        if !book.lent(&url).iter().any(|l| l.id == login.id) { return Err("Ese acceso ya no está permitido: no escribí nada.".to_owned()); }
        // A yes to signing in is one to being there.
        if !local(&url) { room.web_of(chat).lent.said.insert((chat.into(), bare(&site).to_owned()), true); }
        theirs(room, chat)?;
        let origin = url::Url::parse(&url).map_err(|e| e.to_string())?.origin().ascii_serialization();
        let script = format!("window.__bruh.fill({}, {}, {}, {send})", json!(origin), json!(login.user), json!(password.reveal()));
        let web = room.web_of(chat);
        web.lent.written.push(password);
        Ok(web.ask(&script))
    }).map_err(gone)??;
    let done = soon(cx, filled).await?;
    let (vault, id) = (book.clone(), login.id.clone());
    cx.background_executor().spawn(async move { if let Err(why) = vault.used(&id, &who) { eprintln!("acceso: {why}"); } }).await;
    let user = named(&login);
    Ok(match done.as_str() {
        "sent" => { cx.background_executor().timer(Duration::from_millis(500)).await; format!("Entré con {user}. Mira con web_read cómo quedó.") }
        "user" => format!("Escribí el usuario {user}, pero esta página aún no pide la contraseña. Pasa al paso siguiente y llama otra vez a web_login."),
        _ => format!("Entré con {user}: usuario y contraseña escritos, sin enviar el formulario. Púlsalo con web_click o usa submit."),
    })
}

/// What is read of a page with every password taken out, also as an address or JSON would write it.
fn scrub<'a>(mut text: String, secrets: impl Iterator<Item = &'a str>) -> String {
    const DOTS: &str = "••••••";
    // One or two letters are no password, and taking them out would leave nothing to read.
    for secret in secrets.filter(|s| s.chars().count() > 2) {
        let quoted = json!(secret).to_string();
        for written in [secret, &quoted[1..quoted.len() - 1]] { text = text.replace(written, DOTS); }
        let coded: Vec<String> = text.split(|c: char| c.is_whitespace() || "&?=#".contains(c)).filter(|w| (w.contains('%') || w.contains('+')) && decoded(w).contains(secret)).map(str::to_owned).collect();
        for word in coded { text = text.replace(&word, DOTS); }
    }
    text
}
/// A piece of an address as it was before being written in it.
fn decoded(word: &str) -> String {
    let (bytes, mut out, mut i) = (word.as_bytes(), Vec::with_capacity(word.len()), 0);
    let hex = |b: Option<&u8>| b.and_then(|b| (*b as char).to_digit(16));
    while i < bytes.len() {
        match (bytes[i], hex(bytes.get(i + 1)), hex(bytes.get(i + 2))) {
            (b'%', Some(a), Some(b)) => { out.push((a * 16 + b) as u8); i += 3; }
            (b, ..) => { out.push(if b == b'+' { b' ' } else { b }); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::{may_go, scrub};
    #[test]
    fn a_model_on_a_lent_site_stays_in_it() {
        let site = Some("github.com");
        for good in ["https://github.com/login", "https://www.github.com/", "about:blank", "about:srcdoc"] { assert!(may_go(good, false, site), "{good}"); }
        for bad in ["https://evil-github.com/", "https://github.com.evil.com/", "https://github.com@evil.com/", "https://gist.github.com/", "https://github.com:8443/", "http://github.com/", "http://localhost:3000/", "data:text/html,x", "file:///etc/passwd"] { assert!(!may_go(bad, false, site), "{bad}"); }
        // Without one, and when the user takes it, it is as it was.
        assert!(may_go("http://localhost:3000/", false, None) && !may_go("https://github.com/", false, None) && may_go("https://example.com/", true, site));
    }
    #[test]
    fn no_password_comes_back_in_what_is_read() {
        let secret = "cla ve\"&%ñ";
        for said in ["escribió cla ve\"&%ñ ahí", "log: {\"p\":\"cla ve\\\"&%ñ\"}", "Dirección: https://a.test/?u=ana&p=cla+ve%22%26%25%C3%B1&x=1", "Dirección: https://a.test/cla%20ve%22%26%25%c3%b1"] {
            let clean = scrub(said.into(), [secret].into_iter());
            assert!(!clean.contains("cla") && clean.contains("••••••"), "{clean}");
        }
        assert_eq!(scrub("a+b ab %41".into(), ["ab"].into_iter()), "a+b ab %41");
        assert_eq!(scrub("nada que quitar + 100%".into(), ["secreta"].into_iter()), "nada que quitar + 100%");
    }
}
