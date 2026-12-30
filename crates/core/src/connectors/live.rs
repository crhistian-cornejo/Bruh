//! The list as it is now, read from the installed clients in the background, and connecting one more. Nothing here runs on the thread
//! of the window, and nothing is asked until someone looks.
use super::*;
use crate::{Done, process};
use serde_json::json;
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}, mpsc},
    time::{Duration, Instant},
};

/// Where the signing in to one app stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link { pub current: Option<String>, pub step: String, pub problem: String }
/// All the window needs to draw the connectors.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said { pub connectors: Vec<Connector>, pub offers: Vec<Offer>, pub loading: bool, pub error: String, pub link: Link }

#[derive(Default)]
struct State {
    apps: Vec<Connector>, servers: (Vec<String>, Vec<String>), claude: (Vec<String>, Vec<String>),
    error: String, loading: bool, link: Link, stop: Arc<AtomicBool>,
    claude_at: Option<Instant>, tried: Option<Instant>, found: Option<Instant>,
    /// Claude Code is on this computer. Looked for with the rest: the list is asked for while drawing.
    here: bool,
    /// Google Flow: whether the user turned it on, and how it is started when it is on this computer.
    wants_flow: bool, flow: Option<crate::flow::Server>,
    /// Who talks to Perplexity, signed in or not.
    perplexity: Option<Arc<dyn Perplexity>>,
}
type Bell = Arc<dyn Fn() + Send + Sync>;
#[derive(Default)]
struct Inner { file: Option<PathBuf>, state: Mutex<State>, bells: Mutex<Vec<Bell>>, /// A script looks at the window with made up apps: nothing is asked.
    still: AtomicBool }
#[derive(Clone, Default)]
pub struct Connections(Arc<Inner>);

impl Connections {
    /// `file` keeps what Claude said last, so that the list is there before the first lookup.
    pub fn at(file: Option<PathBuf>) -> Connections {
        let mut state = State::default();
        if let Some(kept) = file.as_deref().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok()) { state.claude.0 = kept; }
        Connections(Arc::new(Inner { file, state: Mutex::new(state), ..Inner::default() }))
    }
    /// Rings when something arrived.
    pub fn listen(&self, bell: impl Fn() + Send + Sync + 'static) { self.0.bells.lock().unwrap().push(Arc::new(bell)); }
    fn change(&self, make: impl FnOnce(&mut State)) {
        make(&mut self.0.state.lock().unwrap());
        for bell in self.0.bells.lock().unwrap().clone() { bell(); }
    }

    /// Those of the Claude account that are ready, as `claude mcp list` names them.
    pub fn claude_ready(&self) -> Vec<String> { self.0.state.lock().unwrap().claude.0.clone() }
    /// The servers of the user in Codex that are ready.
    pub fn codex_ready(&self) -> Vec<String> { self.0.state.lock().unwrap().servers.0.clone() }
    /// Those there are to use: the apps of Codex, those only in Claude and then the servers of their own, without repeating an app.
    pub fn connectors(&self) -> Vec<Connector> { merge(&self.0.state.lock().unwrap()) }
    pub fn said(&self) -> Said {
        let s = self.0.state.lock().unwrap();
        let connectors = merge(&s);
        let mut offers = offers(&s.claude.1, &s.servers.1, &connectors, s.here);
        if let Some(own) = s.perplexity.as_ref().filter(|p| !p.connected()) {
            // Before any other way there is to it, which would spend the plan of a client too.
            offers.retain(|o| o.id() != "perplexity");
            offers.insert(0, Offer { name: "Perplexity".into(), line: t!("Investiga y crea con tu plan").into(), way: Way::Own });
            if own.waiting() { return Said { connectors, offers, loading: s.loading, error: s.error.clone(), link: Link { current: Some("perplexity".into()), step: t!("Termina en el navegador").into(), problem: String::new() } }; }
            if s.link == Link::default() && !own.problem().is_empty() { return Said { connectors, offers, loading: s.loading, error: s.error.clone(), link: Link { problem: own.problem(), ..Link::default() } }; }
        }
        Said { connectors, offers, loading: s.loading, error: s.error.clone(), link: s.link.clone() }
    }

    /// Made up apps, for the photos of a script and for tests.
    pub fn pretend(&self, apps: Vec<Connector>, claude_pending: Vec<String>, error: &str) {
        self.0.still.store(true, Ordering::SeqCst);
        self.change(|s| { s.claude = (vec![], claude_pending); s.apps = apps; s.servers = Default::default(); s.error = error.into(); s.loading = false; });
    }

    /// One that is being connected, for the photos; nothing is started.
    pub fn pretend_link(&self, name: &str, step: &str) { self.change(|s| s.link = Link { current: (!name.is_empty()).then(|| super::key(name)), step: step.into(), ..Link::default() }); }

    /// Asks the clients what there is. Cheap when it was asked a moment ago, so it can be called whenever the list is shown.
    pub fn refresh(&self, force: bool) {
        if self.0.still.load(Ordering::SeqCst) { return; }
        let ago = |at: Option<Instant>, seconds: u64| at.is_none_or(|t| t.elapsed() > Duration::from_secs(seconds));
        let (claude, codex) = {
            let mut s = self.0.state.lock().unwrap();
            let claude = force || ago(s.claude_at, 1800);
            let codex = !s.loading && (force || ago(s.tried, 120) && (s.apps.is_empty() || ago(s.found, 120)));
            if claude { s.claude_at = Some(Instant::now()); }
            if codex { (s.loading, s.tried) = (true, Some(Instant::now())); s.error.clear(); }
            (claude, codex)
        };
        if claude { let me = self.clone(); std::thread::spawn(move || me.ask_claude()); }
        if codex {
            let me = self.clone();
            std::thread::spawn(move || if let Some(text) = output("codex", &["mcp", "list", "--json"], 25, None) { let found = codex_servers(&text); me.change(|s| s.servers = found); });
            let me = self.clone();
            std::thread::spawn(move || {
                let said = ask_codex("app/installed", json!({"forceRefresh": true}), 25);
                me.change(|s| {
                    s.loading = false;
                    match said {
                        Ok(result) if result["apps"].is_array() => { s.apps = codex_apps(&result["apps"]); s.found = Some(Instant::now()); }
                        _ => s.error = t!("No se pudieron consultar las apps de Codex. Revisa tu sesión.").into(),
                    }
                });
            });
            self.change(|_| {});
        }
    }
    fn ask_claude(&self) {
        let here = process::find("claude").is_some();
        self.change(|s| s.here = here);
        let Some(text) = output("claude", &["mcp", "list"], 60, None) else { return };
        let found = claude_list(&text);
        if let Some(file) = &self.0.file { let _ = crate::store::keep(file, &found.0); }
        self.change(|s| s.claude = found);
    }

    // MARK: Google Flow

    /// The switch of the settings. Whether its connector and Node are here is looked for apart: it reads the disk.
    pub fn flow(&self, on: bool) {
        self.change(|s| { s.wants_flow = on; if !on { s.flow = None; } });
        if !on { return; }
        let me = self.clone();
        std::thread::spawn(move || { let found = crate::flow::Server::own(); me.change(|s| if s.wants_flow { s.flow = found; }); });
    }
    /// The one the tests start instead.
    pub fn flow_with(&self, server: crate::flow::Server) { self.change(|s| { s.wants_flow = true; s.flow = Some(server); }); }
    pub(super) fn flow_server(&self) -> Option<crate::flow::Server> { self.0.state.lock().unwrap().flow.clone() }

    // MARK: Perplexity

    pub fn perplexity_with(&self, line: Arc<dyn Perplexity>) { self.change(|s| s.perplexity = Some(line)); }
    pub(crate) fn perplexity_line(&self) -> Option<Arc<dyn Perplexity>> { self.0.state.lock().unwrap().perplexity.clone() }
    /// Something changed in a connector of Bruh's own.
    pub fn ring(&self) { self.change(|_| {}); }

    // MARK: Connecting one

    pub fn cancel(&self) {
        if let Some(own) = self.perplexity_line() { own.cancel(); }
        self.change(|s| { s.stop.store(true, Ordering::SeqCst); s.link.current = None; s.link.step.clear(); });
    }
    /// Signs in to an app, or adds it. It ends in the browser, with the same sign-in Claude or Codex would show.
    pub fn connect(&self, offer: Offer) {
        self.cancel();
        if offer.way == Way::Own { if let Some(own) = self.perplexity_line() { own.sign_in(); } return self.ring(); }
        let client = offer.client();
        let stop = Arc::new(AtomicBool::new(false));
        let installed = process::find(client.program()).is_some();
        self.change(|s| {
            s.link = Link::default();
            if !installed { s.link.problem = tf!("{} no está instalado.", client.name()); return; }
            s.link.current = Some(offer.id());
            s.link.step = if matches!(offer.way, Way::Plugin(_)) { t!("Instalando en Codex…") } else { t!("Abriendo el navegador…") }.into();
            s.stop = stop.clone();
        });
        if !installed { return; }
        let me = self.clone();
        std::thread::spawn(move || {
            let mut child = match me.begin(&offer) {
                Ok(child) => child,
                Err(why) => return me.fail(&stop, format!("{}: {why}", offer.name)),
            };
            if !stop.load(Ordering::SeqCst) { me.change(|s| if s.link.current.is_some() { s.link.step = t!("Termina en el navegador").into() }); }
            // The account appears where the client keeps it, so that is where to look.
            let end = Instant::now() + Duration::from_secs(300);
            let mut done = false;
            'waiting: while Instant::now() < end {
                for _ in 0..40 { if stop.load(Ordering::SeqCst) { break 'waiting; } std::thread::sleep(Duration::from_millis(100)); }
                if ready(&offer) { done = true; break; }
            }
            if let Some(child) = &mut child { crate::hand::end(child.id()); let _ = child.wait(); }
            if stop.load(Ordering::SeqCst) { return; }
            if !done { return me.fail(&stop, tf!("No terminó el inicio de sesión de {}. Puedes volver a intentarlo.", offer.name)); }
            me.change(|s| s.link = Link::default());
            me.refresh(true);
        });
    }
    fn fail(&self, stop: &AtomicBool, why: String) {
        if stop.load(Ordering::SeqCst) { return; }
        self.change(|s| s.link = Link { problem: why, ..Link::default() });
    }
    /// Starts the sign-in. What keeps running is given back to end it later.
    fn begin(&self, offer: &Offer) -> Done<Option<Child>> {
        match &offer.way {
            Way::Own => Ok(None),
            Way::Plugin(plugin) => {
                let result = ask_codex("plugin/install", json!({"pluginName": plugin, "remoteMarketplaceName": "openai-curated-remote"}), 60)?;
                for app in result["appsNeedingAuth"].as_array().into_iter().flatten() {
                    if let Some(page) = app["installUrl"].as_str().filter(|u| safe_page(u)) { open(page); }
                }
                Ok(None)
            }
            Way::Server(name) => spawn("codex", &["mcp", "login", name]).map(Some),
            Way::Claude(server) => sign_in_claude(&claude_server(server)),
            Way::Remote(address) => {
                let name = offer.id();
                // One with that name may be there from before, with its address or another of the user's: it is not written over.
                match output("claude", &["mcp", "get", &name], 30, None) {
                    Some(told) if !told.contains(address) => return Err(tf!("Claude Code ya tiene otro servidor llamado {}.", name)),
                    Some(_) => {}
                    None => { output("claude", &["mcp", "add", "--transport", "http", "--scope", "user", &name, address], 30, None).ok_or(t!("Claude Code no pudo añadirlo."))?; }
                }
                sign_in_claude(&name)
            }
        }
    }
}

fn merge(s: &State) -> Vec<Connector> {
    let known: Vec<&str> = s.apps.iter().map(|c| c.name.as_str()).collect();
    let mut only: Vec<&String> = s.claude.0.iter().filter(|c| !c.starts_with(SERVER_MARK) && !known.contains(&c.as_str()) && c.as_str() != "Google Flow").collect();
    only.sort();
    // First, as it is Bruh's own.
    let mut all: Vec<Connector> = s.flow.iter().map(|_| Connector::flow()).collect();
    let own = s.perplexity.as_ref().is_some_and(|p| p.connected());
    if own { all.push(Connector::perplexity()); }
    all.extend(s.apps.iter().filter(|c| key(&c.name) != "google flow" && !(own && key(&c.name) == "perplexity")).cloned());
    all.extend(only.into_iter().map(|c| Connector::new(format!("claude.{c}"), c)));
    // Servers of their own often repeat an app that is already there.
    let mut keys: Vec<String> = all.iter().map(|c| key(&c.name)).collect();
    let servers = s.claude.0.iter().filter(|c| c.starts_with(SERVER_MARK)).map(|c| Connector::new(format!("claude.{c}"), title(c)))
        .chain(s.servers.0.iter().map(|n| Connector::new(format!("codexmcp.{n}"), title(&format!("{SERVER_MARK}{n}")))));
    for one in servers { let k = key(&one.name); if !keys.contains(&k) { keys.push(k); all.push(one); } }
    all
}

/// With the plan of the user, never with a key that would be charged apart.
fn clean(order: &mut Command) {
    for (name, _) in std::env::vars_os() {
        let n = name.to_string_lossy();
        if n == "CLAUDE_CONFIG_DIR" || n == "CODEX_HOME" { continue; }
        if n.contains("API_KEY") || n.contains("TOKEN") || n.starts_with("CODEX_") || n.starts_with("CLAUDE") { order.env_remove(&name); }
    }
    order.env("PATH", process::path()).env("NO_COLOR", "1").current_dir(std::env::temp_dir());
    #[cfg(unix)]
    { use std::os::unix::process::CommandExt; order.process_group(0); }
}
fn spawn(program: &str, args: &[&str]) -> Done<Child> {
    let path = process::find(program).ok_or_else(|| tf!("No encuentro {program}.", program = program))?;
    let mut order = process::order(path);
    order.args(args);
    clean(&mut order);
    order.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    order.spawn().map_err(|e| tf!("No pude abrir {program}: {e}", program = program, e = e))
}
/// What it wrote, when it ended well within its time.
fn output(program: &str, args: &[&str], seconds: u64, stop: Option<&AtomicBool>) -> Option<String> {
    let mut order = process::order(process::find(program)?);
    order.args(args);
    clean(&mut order);
    order.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = order.spawn().ok()?;
    let mut out = child.stdout.take()?;
    let reading = std::thread::spawn(move || { let mut all = Vec::new(); let _ = out.read_to_end(&mut all); all });
    let end = Instant::now() + Duration::from_secs(seconds);
    let good = loop {
        if let Ok(Some(status)) = child.try_wait() { break status.success(); }
        if Instant::now() > end || stop.is_some_and(|s| s.load(Ordering::SeqCst)) { crate::hand::end(child.id()); let _ = child.wait(); break false; }
        std::thread::sleep(Duration::from_millis(40));
    };
    let text = String::from_utf8_lossy(&reading.join().ok()?).into_owned();
    good.then_some(text)
}
/// One question to `codex app-server`. It waits for the answer, so never call it from the thread of the window.
fn ask_codex(method: &str, params: serde_json::Value, seconds: u64) -> Done<serde_json::Value> {
    let path = process::find("codex").ok_or(t!("Codex no está instalado."))?;
    let mut order = process::order(path);
    order.args(["app-server", "--listen", "stdio://"]);
    clean(&mut order);
    order.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = order.spawn().map_err(|e| tf!("No pude abrir Codex: {e}", e = e))?;
    let (mut input, output) = (child.stdin.take().ok_or(t!("Codex no respondió."))?, child.stdout.take().ok_or(t!("Codex no respondió."))?);
    let (line, lines) = mpsc::channel();
    std::thread::spawn(move || for row in BufReader::new(output).lines().map_while(Result::ok) { if line.send(row).is_err() { return; } });
    let mut send = move |value: serde_json::Value| { let _ = input.write_all(format!("{value}\n").as_bytes()); };
    send(json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "bruh", "version": env!("CARGO_PKG_VERSION")}, "capabilities": {"experimentalApi": true}}}));
    let end = Instant::now() + Duration::from_secs(seconds);
    let answer = loop {
        let Ok(row) = lines.recv_timeout(end.saturating_duration_since(Instant::now())) else { break Err(t!("Codex no respondió.").into()) };
        let Ok(event) = serde_json::from_str::<serde_json::Value>(&row) else { continue };
        if event["method"].is_string() { continue; }
        match event["id"].as_u64() {
            Some(1) => { send(json!({"method": "initialized", "params": {}})); send(json!({"id": 2, "method": method, "params": params})); }
            Some(2) => break if event["result"].is_object() { Ok(event["result"].clone()) } else { Err(t!("Codex no pudo añadirla ahora.").into()) },
            _ => {}
        }
    };
    crate::hand::end(child.id());
    let _ = child.wait();
    answer
}
fn ready(offer: &Offer) -> bool {
    match &offer.way {
        Way::Own => true,
        Way::Claude(server) => output("claude", &["mcp", "get", &claude_server(server)], 30, None).is_some_and(|t| t.contains('✔')),
        Way::Remote(_) => output("claude", &["mcp", "get", &offer.id()], 30, None).is_some_and(|t| t.contains('✔')),
        Way::Server(name) => output("codex", &["mcp", "list", "--json"], 30, None).is_some_and(|t| codex_servers(&t).0.contains(name)),
        Way::Plugin(_) => ask_codex("app/installed", json!({"forceRefresh": true}), 25).is_ok_and(|r| codex_apps(&r["apps"]).iter().any(|c| key(&c.name) == offer.id())),
    }
}
/// Claude only signs in to these from a terminal: on the Mac it gets one without a window.
#[cfg(unix)]
fn sign_in_claude(server: &str) -> Done<Option<Child>> {
    let claude = process::find("claude").filter(|p| !process::sealed(p)).ok_or(t!("No encuentro claude."))?;
    let mut order = process::order("/usr/bin/script");
    order.args(["-q", "/dev/null"]).arg(claude).args(["mcp", "login", server]);
    clean(&mut order);
    order.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    order.spawn().map(Some).map_err(|e| tf!("No pude abrir claude: {e}", e = e))
}
/// Windows has no terminal without a window to lend it: it gets one the user sees.
#[cfg(windows)]
fn sign_in_claude(server: &str) -> Done<Option<Child>> {
    use std::os::windows::process::CommandExt;
    let claude = process::find("claude").filter(|p| !process::sealed(p)).ok_or(t!("No encuentro claude."))?;
    let mut order = Command::new("cmd");
    order.raw_arg(format!("/C start \"Bruh\" /WAIT \"{}\" mcp login \"{}\"", claude.display(), server.replace('"', "")));
    clean(&mut order);
    order.creation_flags(0x0800_0000);
    order.spawn().map(Some).map_err(|e| tf!("No pude abrir claude: {e}", e = e))
}
/// A page in the browser of the user.
pub fn open(url: &str) {
    #[cfg(target_os = "macos")]
    let child = Command::new("/usr/bin/open").arg(url).spawn();
    #[cfg(windows)]
    let child = process::order("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(not(any(target_os = "macos", windows)))]
    let child = Command::new("xdg-open").arg(url).spawn();
    if let Ok(mut child) = child { std::thread::spawn(move || child.wait()); }
}
