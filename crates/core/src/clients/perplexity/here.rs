//! Perplexity at work on this computer and not in its cloud: in the folder of the conversation, with the tools of Bruh. Its program
//! needs this computer connected to the account of the user, and whoever has the account could then use it from anywhere. So it is
//! only connected while a turn needs it, and only in a conversation with «Acceso total».
use super::look;
use crate::{Done, hand::Hand, process};
use serde_json::Value;
use std::{io::{BufRead, BufReader}, path::Path, process::{Child, Stdio}, sync::Mutex};

/// Goes before the session of one that works here, to tell it from one of its cloud: each stays where it began.
const MARK: &str = "aqui:";
pub fn marked(thread: &str) -> String { format!("{MARK}{thread}") }
pub fn is(session: &str) -> bool { session.starts_with(MARK) }
/// The session as its program knows it.
pub fn bare(session: &str) -> &str { session.strip_prefix(MARK).unwrap_or(session) }

/// Bruh's tools it has: the ones of the work. It is another company's cloud that reads what they say, so the ones that tell about the
/// user (their mail, their agenda, what is remembered of them, their other conversations) are not given.
pub const TOOLS: &[&str] = &[
    "tasks", "show_files", "background", "ask_user", "use_skill", "propose_skill", "suggest_thread", "merge_thread", "automations",
    "web_open", "web_read", "web_click", "web_type", "web_scroll", "web_look", "web_console", "web_comments",
    "phone_open", "phone_look", "phone_tap", "phone_type", "phone_swipe", "phone_button",
    "read_canvas", "add_design", "edit_design", "look_design", "arrange_canvas", "add_media", "make_art",
    "doc_search", "doc_read", "doc_page", "make_figure",
];

fn quoted(path: &Path) -> String { format!("'{}'", path.display().to_string().replace('\'', r"'\''")) }
/// How it calls them. Its program takes no tools of this computer, but it has the terminal.
pub fn hint(program: &Path, door: &Path) -> String {
    let call = format!("{} tool {}", quoted(program), quoted(door));
    format!("Trabajas en el equipo del usuario, en la carpeta de esta conversación, y no en tu nube: lo que instalas, arrancas y cambias está en su equipo y él lo ve. No le digas que está en otro entorno ni le des un zip.

Las herramientas de Bruh que se nombran aquí las usas desde la terminal. Cada una es este comando, con su nombre y su JSON entre comillas simples:
{call} NOMBRE 'JSON'
Por ejemplo:
{call} background '{{\"name\":\"Servidor web\",\"command\":\"npm run dev\"}}'
{call} web_open '{{\"url\":\"http://localhost:4321\"}}'
{call} web_look '{{\"width\":390}}'
{call} show_files '{{\"paths\":[\"/ruta/captura.jpg\"]}}'
Sin nombre las enumera todas, y «NOMBRE help» dice qué toma cada una. Si el JSON lleva comillas simples o es largo, pon «-» en su lugar y dáselo por la entrada con un heredoc. Las fotos las deja en un archivo y dice dónde: ábrelo para verlas. Usa estas herramientas y no las tuyas parecidas: tu navegador no llega a este equipo y el usuario no lo ve.")
}

/// The turns that need this computer connected, and who takes the connection away when it was Bruh who made it.
#[derive(Default)]
struct Line { turns: usize, keeper: Option<Child> }
static LINE: Mutex<Line> = Mutex::new(Line { turns: 0, keeper: None });

/// While it lives, this computer is connected.
pub struct Held(());
impl Drop for Held {
    fn drop(&mut self) {
        let mut line = LINE.lock().unwrap();
        line.turns -= 1;
        if line.turns > 0 { return }
        // Its input closes, and it disconnects. It is waited for, so that the next turn does not connect in the middle.
        if let Some(mut keeper) = line.keeper.take() { drop(keeper.stdin.take()); let _ = keeper.wait(); }
    }
}

enum No { SignIn, Other(String) }
/// Connects this computer for a turn. `asks` is told when the user has to say yes in their browser, which is only the first time.
pub fn hold(program: &Path, folder: &Path, hand: &Hand, open: &dyn Fn(&str), asks: &dyn Fn()) -> Done<Held> {
    let tried = match join(program, folder) { Err(No::SignIn) => { asks(); sign_in(program, hand, open)?; join(program, folder) } tried => tried };
    tried.map_err(|no| match no { No::SignIn => refused(), No::Other(why) => tf!("No pude conectar este equipo con Perplexity: {why}", why = why) })
}
fn refused() -> String { t!("Perplexity no tiene permiso para trabajar en este equipo. Vuelve a pedirlo y acéptalo en la página que se abre.").into() }

fn join(program: &Path, folder: &Path) -> Result<Held, No> {
    let mut line = LINE.lock().unwrap();
    if line.turns == 0 {
        let now = look(program, &["device", "status", "--json"]).map_err(No::Other)?;
        // The user connected it by hand: it is theirs, and it stays when the turn ends.
        if now["state"] != "connected" { line.keeper = Some(connect(program, folder, &now)?); }
    }
    line.turns += 1;
    Ok(Held(()))
}
fn connect(program: &Path, folder: &Path, now: &Value) -> Result<Child, No> {
    // First who will take it away: if Bruh falls half way, its input closes just the same.
    let mut order = process::order("/bin/sh");
    order.args(["-c", "cat >/dev/null; exec \"$0\" device disconnect --force --json"]).arg(program).env("PATH", process::path()).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(unix)]
    { use std::os::unix::process::CommandExt; order.process_group(0); }
    let mut keeper = order.spawn().map_err(|e| No::Other(e.to_string()))?;
    // How the user left a connection of theirs is not changed.
    let new = now["custom_name"] != true;
    let at = now["workspace"].as_str().filter(|w| Path::new(w).is_dir()).map_or_else(|| folder.to_string_lossy().into_owned(), str::to_owned);
    let mut args = vec!["device", "connect", "--json", "-C", &at];
    if new { args.extend(["--name", "Bruh", "--no-terminal", "--no-ide", "--no-events"]); }
    let said = look(program, &args);
    if said.as_ref().is_ok_and(|s| s["state"] == "connected") {
        // Nothing of its cloud comes here by itself: only what is sent here.
        if new { let _ = look(program, &["device", "edit", "--switch-mode", "never", "--json"]); }
        return Ok(keeper);
    }
    drop(keeper.stdin.take());
    let _ = keeper.wait();
    Err(match said {
        Ok(s) if matches!(s["code"].as_str(), Some("sign_in_required" | "credentials_rejected")) => No::SignIn,
        Ok(s) => No::Other(s["error"].as_str().unwrap_or(t!("Perplexity no respondió bien.")).to_owned()),
        Err(why) => No::Other(why),
    })
}
/// The page where the user says yes to this computer, waited for until they answer, it expires or the turn is stopped.
fn sign_in(program: &Path, hand: &Hand, open: &dyn Fn(&str)) -> Done<()> {
    let who = look(program, &["account", "status", "--json"])?;
    let mail = who["email"].as_str().ok_or(t!("Inicia sesión en Perplexity en Ajustes → Conectores."))?;
    let mut order = process::order(program);
    order.args(["login", "--device-auth", "--device-only", "--events", "--expect-email", mail]).env("PATH", process::path()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(unix)]
    { use std::os::unix::process::CommandExt; order.process_group(0); }
    let mut child = order.spawn().map_err(|e| tf!("No pude abrir {}: {e}", "Perplexity", e = e))?;
    *hand.child.lock().unwrap() = Some(child.id());
    if hand.stopped() { hand.stop(); }
    let mut good = false;
    for line in BufReader::new(child.stdout.take().expect("piped")).lines().map_while(Result::ok) {
        hand.touch();
        let Ok(event) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(url) = event["url"].as_str().filter(|u| u.starts_with("https://")) { open(url) }
        good |= event["event"] == "succeeded";
    }
    let _ = child.wait();
    *hand.child.lock().unwrap() = None;
    if good { Ok(()) } else { Err(refused()) }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A program that notes what it is asked and answers as the real one: it wants a yes until it is given, and says whether it is connected.
    fn pretend(connected: bool, signed: bool) -> (PathBuf, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let at = std::env::temp_dir().join(format!("bruh-aqui-{}", crate::model::id()));
        std::fs::create_dir_all(&at).unwrap();
        if connected { std::fs::write(at.join("on"), "").unwrap(); }
        if signed { std::fs::write(at.join("yes"), "").unwrap(); }
        let program = at.join("perplexity");
        std::fs::write(&program, r#"#!/bin/sh
at=$(dirname "$0"); echo "$*" >> "$at/asked"
case "$1 $2" in
"device status") if [ -e "$at/on" ]; then echo '{"state":"connected"}'; else echo '{"state":"offline"}'; fi;;
"device connect") if [ -e "$at/yes" ]; then touch "$at/on"; echo '{"state":"connected"}'; else echo '{"code":"sign_in_required","error":"x"}'; exit 3; fi;;
"device disconnect") rm -f "$at/on";;
"account status") echo '{"email":"ana@example.com"}';;
"login --device-auth") echo '{"event":"authorization_required","url":"https://www.perplexity.ai/x"}'; if [ -e "$at/no" ]; then echo '{"event":"failed"}'; else touch "$at/yes"; echo '{"event":"succeeded"}'; fi;;
*) echo '{}';;
esac
"#).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        (at, program)
    }
    /// The connection is one for the whole program, so what tests it goes one after another.
    #[test]
    fn it_is_connected_only_while_a_turn_needs_it() {
        let hold = |program: &Path, pages: &Mutex<Vec<String>>, asked: &Mutex<u32>| super::hold(program, &std::env::temp_dir(), &Hand::default(), &|u| pages.lock().unwrap().push(u.into()), &|| *asked.lock().unwrap() += 1);
        let (pages, asked) = (Mutex::default(), Mutex::default());
        let (at, program) = pretend(false, false);
        // The first time the user says yes in a page. Two turns share the connection, and the last one takes it away.
        let one = hold(&program, &pages, &asked).unwrap();
        let two = hold(&program, &pages, &asked).unwrap();
        assert_eq!((pages.lock().unwrap().len(), *asked.lock().unwrap()), (1, 1));
        drop(one);
        assert!(at.join("on").exists());
        drop(two);
        assert!(!at.join("on").exists());
        let said = std::fs::read_to_string(at.join("asked")).unwrap();
        assert!(said.contains("--no-terminal --no-ide") && said.contains("--switch-mode never"), "{said}");
        // Allowed once, it is not asked again.
        drop(hold(&program, &pages, &asked).unwrap());
        assert!(*asked.lock().unwrap() == 1 && !at.join("on").exists());
        let _ = std::fs::remove_dir_all(at);
        // What the user connected by hand stays.
        let (at, program) = pretend(true, true);
        drop(hold(&program, &pages, &asked).unwrap());
        assert!(at.join("on").exists() && !std::fs::read_to_string(at.join("asked")).unwrap().contains("disconnect"));
        let _ = std::fs::remove_dir_all(at);
        // A no is a no: nothing is connected.
        let (at, program) = pretend(false, false);
        std::fs::write(at.join("no"), "").unwrap();
        assert!(hold(&program, &pages, &asked).is_err() && !at.join("on").exists());
        let _ = std::fs::remove_dir_all(at);
    }
    #[test]
    fn its_sessions_are_told_apart() {
        assert!(is(&marked("t1")) && !is("t1") && bare(&marked("t1")) == "t1" && bare("t1") == "t1");
    }
    #[test]
    fn what_tells_about_the_user_is_not_given() {
        for private in ["use_connector", "agenda", "recall", "clipboard", "read_thread", "send_message", "my_location", "web_login", "read_screen"] { assert!(!TOOLS.contains(&private), "{private}"); }
        let said = hint(Path::new("/Applications/Bruh Native.app/x"), Path::new("/a/l'b.json"));
        assert!(said.contains(r"'/Applications/Bruh Native.app/x' tool '/a/l'\''b.json' web_open '{"), "{said}");
    }
}
