//! The user's own Perplexity, through the server it opens for other programs (`docs.perplexity.ai`, «Computer MCP»). It signs in with the
//! account in the browser and spends its plan: there is no key, and no other client in between. The session stays with the secrets,
//! and only Perplexity gets it.
//!
//! When its own program is here and signed in, it goes before the server: the plan gives programs credits that the server cannot use.
use std::{collections::{HashMap, HashSet}, io::{Read, Write}, net::TcpListener, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU64, Ordering::SeqCst}, mpsc}, time::{Duration, Instant}};

use base64::Engine;
use bruh_core::{connectors::{Errand, Found, Perplexity}, hand::Hand};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{Done, net::{Ask, Net}, prefs::Prefs, secrets::Secrets, words::{address, fold, now, quoted}};

const SLOT: &str = "perplexity.session";
/// The server, which is also who signs in and what the session is for.
const SERVER: &str = "https://www.perplexity.ai/rest/computer/mcp";
const SCOPE: &str = "asi:query";
const NO: &str = mark!("No se dio el permiso en Perplexity.");
const LOST: &str = mark!("Perplexity no respondió bien.");
/// What the user chose for when a message names no model: a mode or a model.
pub const CHOICE: &str = "perplexity.model";
/// The user signed out here: the program keeps its session, and Bruh leaves it alone.
const LEFT: &str = "perplexity.left";
const EFFORTS: [&str; 7] = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];
/// How long an errand is waited for. After that it goes on in their cloud, and its thread says how it went.
const LONGEST: Duration = Duration::from_secs(900);

#[derive(Clone)]
pub struct Account(Arc<Inner>);
struct Inner {
    net: Arc<dyn Net>, secrets: Arc<dyn Secrets>, prefs: Prefs, open: Box<dyn Fn(&str) + Send + Sync>, bell: Box<dyn Fn() + Send + Sync>,
    session: Mutex<Option<Session>>, line: Mutex<Option<Line>>, state: Mutex<State>, turn: AtomicU64, reading: AtomicBool,
    /// The threads that wait for the user, and what for.
    waits: Mutex<HashMap<String, Wait>>,
    /// Between two looks at a thread.
    pace: Duration,
    /// Its own program, if it is here.
    program: Option<PathBuf>,
}
#[derive(Clone, Default)]
struct State { connected: bool, /** Its program is signed in, and the user did not leave it. */ program: bool, waiting: bool, problem: String, standing: Standing, /** When it was last asked for, whether it came or not. */ tried: f64 }
#[derive(Clone, Serialize, Deserialize)]
struct Session { client: String, access: String, refresh: String, until: f64 }
/// What the server gave when it was greeted.
#[derive(Clone)]
struct Line { id: String, version: String }
#[derive(Clone, Debug, PartialEq)]
enum Wait { Question { id: String, fields: Vec<String> }, Connect(String) }

/// What is left of the plan and what may be chosen with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Standing {
    /// How much of what the plan includes is used, from 0 to 100, and when it renews.
    pub included: Option<(f64, Option<f64>)>,
    pub credits: Option<(f64, Option<f64>)>,
    /// What the plan gives only to programs: what is left, and of how much.
    pub gift: Option<(f64, f64)>,
    pub modes: Vec<(String, String)>,
    pub models: Vec<Model>,
    /// Where the credits are bought.
    pub page: String,
    /// When it was read. Zero, never.
    pub read: f64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model { pub id: String, pub label: String, pub efforts: Vec<String> }

/// The model or the mode of an order, and its effort: its program takes both in the same place.
fn wanted(order: &Value) -> (String, String) {
    let word = |name: &str| order[name].as_str().unwrap_or("").to_owned();
    (Some(word("model")).filter(|m| !m.is_empty()).unwrap_or_else(|| word("mode")), word("effort"))
}
/// Both kinds a program spends from, together: one goes down when the other is over.
fn left(usage: &Value) -> Option<f64> {
    let (own, gift) = (usage["balance"]["credits"].as_f64(), usage["engineering"]["credits_left"].as_f64());
    (own.is_some() || gift.is_some()).then(|| own.unwrap_or(0.0) + gift.unwrap_or(0.0))
}
impl Standing {
    fn of(usage: &Value, models: &Value) -> Standing {
        let text = |v: &Value| v.as_str().unwrap_or("").to_owned();
        let texts = |v: &Value| v.as_array().into_iter().flatten().filter_map(|e| e.as_str().map(str::to_owned)).collect();
        let page = text(&usage["billing_url"]);
        Standing {
            gift: None,
            included: usage["included"]["percent_used"].as_f64().map(|used| (used.clamp(0.0, 100.0), moment(&usage["included"]["resets_at"]))),
            credits: usage["credits"]["balance"].as_f64().map(|left| (left, moment(&usage["credits"]["renews_at"]))),
            modes: models["modes"].as_array().into_iter().flatten().map(|m| (text(&m["mode"]), text(&m["model"]))).filter(|m| !m.0.is_empty()).collect(),
            models: models["models"].as_array().into_iter().flatten().map(|m| Model { id: text(&m["id"]), label: m["label"].as_str().or(m["id"].as_str()).unwrap_or("").into(), efforts: texts(&m["efforts"]) }).filter(|m| !m.id.is_empty()).collect(),
            page: if page.starts_with("https://www.perplexity.ai/") { page } else { "https://www.perplexity.ai/account/usage".into() }, read: now(),
        }
    }
    /// The same, as its program tells it.
    fn told(usage: &Value, models: &Value) -> Standing {
        let text = |v: &Value| v.as_str().unwrap_or("").to_owned();
        let gift = &usage["engineering"];
        Standing {
            included: usage["included"]["percent_used"].as_f64().map(|used| (used.clamp(0.0, 100.0), moment(&usage["included"]["resets_at"]))),
            credits: usage["balance"]["credits"].as_f64().map(|left| (left, None)),
            gift: gift["credits_left"].as_f64().zip(gift["credits_total"].as_f64()).filter(|g| g.1 > 0.0),
            modes: models["modes"].as_array().into_iter().flatten().map(|m| (text(&m["mode"]), text(&m["description"]))).filter(|m| !m.0.is_empty()).collect(),
            models: models["models"].as_array().into_iter().flatten().map(|m| Model { id: text(&m["model"]), label: m["label"].as_str().or(m["model"].as_str()).unwrap_or("").into(), efforts: m["efforts"].as_array().into_iter().flatten().filter_map(|e| e.as_str().map(str::to_owned)).collect() }).filter(|m| !m.id.is_empty()).collect(),
            page: "https://www.perplexity.ai/account/usage".into(), read: now(),
        }
    }
    /// The mode or the model with that name, as the server calls it.
    fn choice(&self, name: &str) -> Option<Choice> {
        let name = fold(name.trim());
        if let Some((mode, _)) = self.modes.iter().find(|m| fold(&m.0) == name) { return Some(Choice::Mode(mode.clone())) }
        self.models.iter().find(|m| fold(&m.id) == name || fold(&m.label) == name).map(|m| Choice::Model(m.clone()))
    }
}
enum Choice { Mode(String), Model(Model) }

/// A date as it comes: written, in seconds or in thousandths.
fn moment(value: &Value) -> Option<f64> {
    if let Some(n) = value.as_f64() { return Some(if n > 1e11 { n / 1000.0 } else { n }) }
    let text = value.as_str()?;
    chrono::DateTime::parse_from_rfc3339(text).map(|d| d.timestamp() as f64).ok()
        .or_else(|| Some(chrono::NaiveDate::parse_from_str(text.get(..10)?, "%Y-%m-%d").ok()?.and_hms_opt(0, 0, 0)?.and_utc().timestamp() as f64))
}

impl Account {
    /// `open` shows a page in the browser of the user, and `bell` rings when something here changed.
    pub fn new(net: Arc<dyn Net>, secrets: Arc<dyn Secrets>, prefs: Prefs, open: impl Fn(&str) + Send + Sync + 'static, bell: impl Fn() + Send + Sync + 'static) -> Self {
        let state = State { connected: secrets.has(SLOT), ..State::default() };
        Self(Arc::new(Inner { net, secrets, prefs, open: Box::new(open), bell: Box::new(bell), session: Mutex::default(), line: Mutex::default(), state: Mutex::new(state), turn: AtomicU64::new(0), reading: AtomicBool::new(false), waits: Mutex::default(), pace: Duration::from_secs(5), program: None }))
    }
    /// With its own program, if there is one. Whether it is signed in is looked at aside.
    pub fn with(mut self, program: Option<PathBuf>) -> Self {
        if let Some(inner) = Arc::get_mut(&mut self.0) { inner.program = program }
        self.notice(|_, _| {});
        self
    }
    /// Looks whether the program is signed in, and tells it.
    fn notice(&self, then: impl FnOnce(&Self, bool) + Send + 'static) {
        let me = self.clone();
        std::thread::spawn(move || {
            let on = !me.0.prefs.on(LEFT, false) && me.0.program.as_ref().is_some_and(|p| bruh_core::clients::perplexity::look(p, &["account", "status", "--json"]).is_ok_and(|s| s["signed_in"] == true));
            let news = std::mem::replace(&mut me.state().program, on) != on;
            if news { (me.0.bell)(); if on { me.refresh(0.0) } }
            then(&me, on);
        });
    }
    fn own(&self) -> Option<PathBuf> { self.0.program.clone().filter(|_| self.state().program) }
    fn state(&self) -> std::sync::MutexGuard<'_, State> { self.0.state.lock().unwrap() }
    pub fn connected(&self) -> bool { let state = self.state(); state.connected || state.program }
    /// There is a session with the server.
    fn lined(&self) -> bool { self.state().connected }
    pub fn waiting(&self) -> bool { self.state().waiting }
    pub fn problem(&self) -> String { self.state().problem.clone() }
    pub fn standing(&self) -> Standing { self.state().standing.clone() }
    pub fn reading(&self) -> bool { self.0.reading.load(SeqCst) }
    /// A made up one, for the photos.
    pub fn stand(&self, standing: Standing) { { let mut state = self.state(); (state.connected, state.standing) = (true, standing); } (self.0.bell)(); }

    // MARK: Signing in

    /// Opens Perplexity's page and waits for the browser to come back, five minutes at most.
    pub fn connect(&self) {
        self.cancel();
        self.0.prefs.set(LEFT, false);
        if self.0.program.is_none() { return self.enter() }
        self.state().waiting = true;
        (self.0.bell)();
        let turn = self.0.turn.load(SeqCst);
        // Signed in from its program, there is nothing else to do.
        self.notice(move |me, on| if me.0.turn.load(SeqCst) == turn { if on { me.state().waiting = false; (me.0.bell)() } else { me.enter() } });
    }
    fn enter(&self) {
        self.cancel_wait();
        let turn = self.0.turn.load(SeqCst);
        { let mut state = self.state(); (state.waiting, state.problem) = (true, String::new()); }
        (self.0.bell)();
        let me = self.clone();
        std::thread::spawn(move || {
            let result = me.wait(turn);
            if me.0.turn.load(SeqCst) != turn { return }
            let good = matches!(result, Ok(true));
            { let mut state = me.state(); state.waiting = false; if let Err(why) = result { state.problem = why } }
            (me.0.bell)();
            if good { me.refresh(0.0) }
        });
    }
    /// False when nobody came back.
    fn wait(&self, turn: u64) -> Done<bool> {
        let (verifier, state) = (random(), random());
        // Any free door: the address of return is told when registering, which is done each time.
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|_| t!("No pude esperar la respuesta del navegador.").to_string())?;
        let port = listener.local_addr().map_err(|_| t!("No pude esperar la respuesta del navegador.").to_string())?.port();
        let back = format!("http://127.0.0.1:{port}/callback");
        let client = self.register(&back)?;
        if self.0.turn.load(SeqCst) != turn { return Ok(false) }
        listener.set_nonblocking(true).map_err(|_| t!("No pude esperar la respuesta del navegador.").to_string())?;
        (self.0.open)(&address(&format!("{SERVER}/authorize"), &[("client_id", &client), ("response_type", "code"), ("redirect_uri", &back), ("scope", SCOPE), ("state", &state), ("resource", SERVER),
            ("code_challenge_method", "S256"), ("code_challenge", &plain(&Sha256::digest(&verifier)))]));
        let end = Instant::now() + Duration::from_secs(300);
        while Instant::now() < end && self.0.turn.load(SeqCst) == turn {
            let Ok((mut line, _)) = listener.accept() else { std::thread::sleep(Duration::from_millis(100)); continue };
            let _ = (line.set_nonblocking(false), line.set_read_timeout(Some(Duration::from_secs(3))), line.set_write_timeout(Some(Duration::from_secs(3))));
            let mut data = [0; 8192];
            let read = line.read(&mut data).unwrap_or(0);
            let answer = code(&String::from_utf8_lossy(&data[..read]), &state);
            let (status, words) = match &answer { None => ("404 Not Found", t!("Esta página es de Bruh.")), Some(Ok(_)) => ("200 OK", t!("Listo. Ya puedes volver a Bruh.")), Some(Err(_)) => ("200 OK", bruh_lang::tr(NO)) };
            let page = format!("<!doctype html><meta charset=utf-8><title>Bruh</title><body style=\"font:17px system-ui;display:grid;place-items:center;height:90vh;background:#111;color:#eee\">{words}");
            let _ = write!(line, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
            let Some(answer) = answer else { continue };
            let session = self.trade(&client, &[("grant_type", "authorization_code"), ("code", &answer?), ("redirect_uri", &back), ("code_verifier", &verifier)], None)?;
            let mut kept = self.0.session.lock().unwrap();
            if self.0.turn.load(SeqCst) != turn { return Ok(false) }
            self.keep(&session)?;
            (*kept, *self.0.line.lock().unwrap()) = (Some(session), None);
            self.state().connected = true;
            return Ok(true);
        }
        Ok(false)
    }
    /// Perplexity gives each program its own name when asked: there is nothing to make by hand.
    fn register(&self, back: &str) -> Done<String> {
        let body = json!({"client_name": "Bruh", "redirect_uris": [back], "grant_types": ["authorization_code", "refresh_token"], "response_types": ["code"], "token_endpoint_auth_method": "none", "scope": SCOPE});
        let reply = self.0.net.ask(Ask::post(format!("{SERVER}/register"), "application/json", body.to_string().into(), 15.0))?;
        reply.json()["client_id"].as_str().filter(|_| (200..300).contains(&reply.status)).map(str::to_owned).ok_or_else(|| t!("Perplexity no aceptó la conexión. Inténtalo más tarde.").into())
    }
    fn cancel_wait(&self) { self.0.turn.fetch_add(1, SeqCst); self.state().waiting = false; }
    pub fn cancel(&self) { self.cancel_wait(); }
    /// Signs out. The session may be in the middle of renewing, so it is erased aside and this returns at once.
    pub fn leave(&self) {
        self.cancel_wait();
        self.0.prefs.set(LEFT, true);
        self.state().program = false;
        self.gone(String::new());
        let me = self.clone();
        std::thread::spawn(move || { let mut kept = me.0.session.lock().unwrap(); if !me.connected() { *kept = None; let _ = me.0.secrets.save(SLOT, None); } });
    }
    fn gone(&self, why: String) {
        { let mut state = self.state(); (state.connected, state.problem, state.standing) = (false, why, Standing::default()); }
        *self.0.line.lock().unwrap() = None;
        self.0.waits.lock().unwrap().clear();
        (self.0.bell)();
    }
    fn keep(&self, session: &Session) -> Done<()> { self.0.secrets.save(SLOT, Some(&serde_json::to_string(session).map_err(|e| e.to_string())?)) }
    fn trade(&self, client: &str, fields: &[(&str, &str)], old: Option<&str>) -> Done<Session> {
        #[derive(Deserialize)]
        struct Answer { access_token: String, refresh_token: Option<String>, expires_in: Option<f64> }
        let form = fields.iter().chain(&[("client_id", client), ("resource", SERVER)]).map(|(name, value)| format!("{name}={}", quoted(value))).collect::<Vec<_>>().join("&");
        let reply = self.0.net.ask(Ask::post(format!("{SERVER}/token"), "application/x-www-form-urlencoded", form.into(), 20.0))?;
        if let Some(a) = (reply.status == 200).then(|| serde_json::from_slice::<Answer>(&reply.body).ok()).flatten() {
            return Ok(Session { client: client.into(), refresh: a.refresh_token.or(old.map(Into::into)).unwrap_or_default(), access: a.access_token, until: now() + a.expires_in.unwrap_or(3600.0) - 60.0 });
        }
        // Only a session that Perplexity says is over is forgotten. Anything else may be the network.
        Err(if ["invalid_grant", "invalid_client"].contains(&reply.json()["error"].as_str().unwrap_or("")) { t!("La sesión de Perplexity caducó. Inicia sesión otra vez.") } else { t!("Perplexity no aceptó la conexión. Inténtalo más tarde.") }.into())
    }
    /// Two questions at once do not spend the same renewal: the second one waits here. `stale` is one the server no longer takes.
    fn token(&self, stale: Option<&str>) -> Done<String> {
        let mut kept = self.0.session.lock().unwrap();
        let out = || t!("Inicia sesión en Perplexity en Ajustes → Conectores.").to_string();
        if !self.lined() { return Err(out()) }
        if kept.is_none() { *kept = self.0.secrets.read(SLOT).and_then(|text| serde_json::from_str(&text).ok()) }
        // The keychain may have said no just this once, so the session is not taken for lost.
        let Some(session) = kept.clone() else { return Err(t!("No pude leer la sesión de Perplexity del llavero.").into()) };
        if session.until > now() && stale != Some(session.access.as_str()) { return Ok(session.access) }
        let fresh = if session.refresh.is_empty() { Err(t!("La sesión de Perplexity caducó. Inicia sesión otra vez.").to_string()) }
            else { self.trade(&session.client, &[("grant_type", "refresh_token"), ("refresh_token", &session.refresh)], Some(&session.refresh)) };
        match fresh {
            // The user signed out meanwhile.
            Ok(_) if !self.lined() => Err(out()),
            Ok(new) => { let _ = self.keep(&new); let access = new.access.clone(); *kept = Some(new); Ok(access) }
            Err(why) => {
                if why == t!("La sesión de Perplexity caducó. Inicia sesión otra vez.") { *kept = None; let _ = self.0.secrets.save(SLOT, None); self.gone(why.clone()); }
                Err(why)
            }
        }
    }

    // MARK: Talking to its server

    fn send(&self, token: &str, line: Option<&Line>, message: &Value, seconds: f64) -> Done<(crate::net::Reply, Option<String>)> {
        let mut ask = Ask::post(SERVER, "application/json", message.to_string().into(), seconds).most(24_000_000).head("Accept", "application/json, text/event-stream").head("Authorization", &format!("Bearer {token}"));
        if let Some(line) = line {
            ask = ask.head("MCP-Protocol-Version", &line.version);
            if !line.id.is_empty() { ask = ask.head("Mcp-Session-Id", &line.id) }
        }
        self.0.net.ask_head(ask, "mcp-session-id")
    }
    /// Greets the server once, and again only when it forgot. Its answer says how it wants to be spoken to.
    fn greet(&self, token: &str) -> Done<Result<Line, u16>> {
        if let Some(line) = self.0.line.lock().unwrap().clone() { return Ok(Ok(line)) }
        let hello = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "Bruh", "version": env!("CARGO_PKG_VERSION")}}});
        let (reply, id) = self.send(token, None, &hello, 30.0)?;
        if reply.status != 200 { return Ok(Err(reply.status)) }
        let said = answer(&reply.text(), 1).ok_or_else(|| bruh_lang::tr(LOST).to_string())?;
        let line = Line { id: id.unwrap_or_default(), version: said["result"]["protocolVersion"].as_str().unwrap_or("2025-06-18").into() };
        self.send(token, Some(&line), &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}), 15.0)?;
        *self.0.line.lock().unwrap() = Some(line.clone());
        Ok(Ok(line))
    }
    /// One of its tools. It is only sent again when the server did not even take it: an errand is paid each time.
    fn call(&self, tool: &str, input: Value, seconds: f64) -> Done<Value> {
        let mut stale = None;
        for _ in 0..3 {
            let token = self.token(stale.as_deref())?;
            stale = None;
            let line = match self.greet(&token)? { Ok(line) => line, Err(401) => { stale = Some(token); continue } Err(status) => return Err(refused(status)) };
            let message = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": tool, "arguments": input}});
            let (reply, _) = self.send(&token, Some(&line), &message, seconds)?;
            match reply.status {
                200 => return answer(&reply.text(), 2).ok_or_else(|| bruh_lang::tr(LOST).to_string()).and_then(|said| result(&said)),
                401 => stale = Some(token),
                // The greeting is no longer remembered.
                404 if !line.id.is_empty() => *self.0.line.lock().unwrap() = None,
                status => return Err(refused(status)),
            }
        }
        Err(refused(401))
    }

    /// Reads what is left and the models, which costs nothing, if what is known is older than `age`. It comes back at once.
    pub fn refresh(&self, age: f64) {
        // It is called each time a page is drawn: one that fails is not asked for again at once.
        let fresh = { let state = self.state(); !(state.connected || state.program) || age > 0.0 && (now() - state.standing.read < age || now() - state.tried < 60.0) };
        if fresh || self.0.reading.swap(true, SeqCst) { return }
        self.state().tried = now();
        let me = self.clone();
        std::thread::spawn(move || {
            let read = me.look();
            me.0.reading.store(false, SeqCst);
            if me.connected() { me.state().problem = read.err().unwrap_or_default(); }
            (me.0.bell)();
        });
    }
    fn look(&self) -> Done<Standing> {
        if let Some(program) = self.own() {
            let ask = |args: &[&str]| bruh_core::clients::perplexity::look(&program, args);
            let usage = ask(&["computer", "usage", "--json"])?;
            let models = ask(&["computer", "models", "--efforts", "--json"])?;
            if usage["code"].is_string() { if usage["recovery"] == "sign_in" { self.state().program = false } return Err(usage["error"].as_str().unwrap_or(bruh_lang::tr(LOST)).into()) }
            let new = Standing::told(&usage, &models);
            let mut state = self.state();
            if state.program { state.standing = new.clone() }
            return Ok(new);
        }
        let usage = self.call("usage_get", json!({}), 30.0);
        // What can be read is told, though the other did not come.
        let models = self.call("models_list", json!({}), 30.0);
        if let (Err(why), Err(_)) = (&usage, &models) { return Err(why.clone()) }
        let old = self.standing();
        let mut new = Standing::of(usage.as_ref().unwrap_or(&Value::Null), models.as_ref().unwrap_or(&Value::Null));
        if usage.is_err() { (new.included, new.credits, new.page) = (old.included, old.credits, old.page) }
        if models.is_err() { (new.modes, new.models) = (old.modes, old.models) }
        let mut state = self.state();
        if state.connected { state.standing = new.clone() }
        Ok(new)
    }

    // MARK: An errand

    /// Asks without holding whoever stops it: what already left is called off over there.
    fn patient(&self, tool: &'static str, input: Value, hand: &Hand) -> Done<Value> {
        let (tell, told) = mpsc::channel();
        let (me, given_up) = (self.clone(), Arc::new(Mutex::new(false)));
        let known = input["thread_id"].as_str().map(str::to_owned);
        let left = given_up.clone();
        std::thread::spawn(move || {
            let said = me.call(tool, input, 180.0);
            let left = left.lock().unwrap();
            if !*left { let _ = tell.send(said); }
            else if let Ok(said) = said { me.call_off(said["thread_id"].as_str().map(str::to_owned)) }
        });
        loop {
            match told.recv_timeout(Duration::from_millis(150)) {
                Ok(said) => return said,
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(bruh_lang::tr(LOST).into()),
                Err(mpsc::RecvTimeoutError::Timeout) if hand.stopped() => {
                    let mut gone = given_up.lock().unwrap();
                    // It may have come just now.
                    let thread = told.try_recv().ok().and_then(|s| s.ok()).and_then(|s| s["thread_id"].as_str().map(str::to_owned)).or(known);
                    *gone = true;
                    self.call_off(thread);
                    return Err(over());
                }
                Err(_) => {}
            }
        }
    }
    /// Out of credits: what is left of the plan, when it comes back and how to go on, with what is known now. Asking it spends nothing.
    fn broke(&self) -> String {
        let standing = self.look().unwrap_or_else(|_| self.standing());
        let when = |at: Option<f64>| crate::usage::renewal(at).map(|w| tf!(", se renueva {r}", r = w)).unwrap_or_default();
        let mut all = vec![t!("Perplexity dice que no te quedan créditos para tareas.").to_owned()];
        if let Some((used, at)) = standing.included { all.push(format!("{}{}.", tf!("Llevas el {n} % del uso incluido", n = used.round()), when(at))) }
        if let Some((left, at)) = standing.credits { all.push(format!("{}{}.", tf!("Créditos: {n}", n = grouped(left)), when(at))) }
        all.push(tf!("Revisa tu saldo y tu límite de gasto en {url}, o prueba con otro modelo.", url = if standing.page.is_empty() { "https://www.perplexity.ai/account/usage" } else { &standing.page }));
        all.join(" ")
    }
    fn call_off(&self, thread: Option<String>) {
        let Some(thread) = thread.filter(|t| !t.is_empty()) else { return };
        let me = self.clone();
        std::thread::spawn(move || { let _ = me.call("cancel_task", json!({"thread_id": thread}), 30.0); });
    }
    fn order(&self, errand: &Errand) -> Done<Value> {
        let mut input = json!({"message": errand.task});
        if !errand.thread.is_empty() { input["thread_id"] = json!(errand.thread) }
        let kept = self.0.prefs.text(CHOICE);
        let (name, asked) = if errand.model.is_empty() { (kept.as_str(), false) } else { (errand.model.as_str(), true) };
        if name.is_empty() && errand.effort.is_empty() { return Ok(input) }
        let mut standing = self.standing();
        if standing.models.is_empty() { standing = self.look()? }
        match standing.choice(name) {
            Some(Choice::Mode(mode)) => input["mode"] = json!(mode),
            Some(Choice::Model(model)) => {
                input["model"] = json!(model.id);
                let effort = errand.effort.to_lowercase();
                if !effort.is_empty() {
                    if !EFFORTS.contains(&effort.as_str()) || !model.efforts.contains(&effort) { return Err(format!("{} admite estos esfuerzos: {}.", model.label, if model.efforts.is_empty() { "ninguno".into() } else { model.efforts.join(", ") })) }
                    input["effort"] = json!(effort);
                }
                return Ok(input);
            }
            None if asked => return Err(format!("Tu plan no tiene «{name}». Tiene: {}.", names(&standing))),
            // The one kept is no longer in the plan: Perplexity chooses.
            None => {}
        }
        if errand.effort.is_empty() { Ok(input) } else { Err("El esfuerzo se elige junto a un modelo, no a un modo.".into()) }
    }
    /// What the user said to what a thread was waiting for.
    fn reply(&self, thread: &str, wait: &Wait, said: &str, hand: &Hand) -> Done<Value> {
        match wait {
            Wait::Connect(what) => {
                let mut input = json!({"thread_id": thread, "message": said});
                if !what.is_empty() { input["connector"] = json!(what) }
                self.patient("notify_connected", input, hand)
            }
            Wait::Question { id, fields } => self.patient("answer_question", json!({"thread_id": thread, "followup_uuid": id, "answers": answers(fields, said)?}), hand),
        }
    }
    /// Follows a thread until there is something to tell.
    fn follow(&self, mut said: Value, errand: &Errand, hand: &Hand, sure: &dyn Fn(&str) -> bool) -> Done<Found> {
        let end = Instant::now() + LONGEST;
        let (mut thread, mut request) = (errand.thread.clone(), String::new());
        let mut decided = HashSet::new();
        loop {
            if let Some(t) = said["thread_id"].as_str().filter(|t| !t.is_empty()) { thread = t.into() }
            if let Some(r) = said["request_id"].as_str().filter(|r| !r.is_empty()) { request = r.into() }
            let text = said["text"].as_str().unwrap_or("").trim().to_owned();
            let open = |text: String, note: &str| Ok(Found { text, thread: thread.clone(), open: true, note: note.into(), ..Found::default() });
            let (event, status) = (said["event"].as_str().unwrap_or(""), said["task_status"].as_str().unwrap_or(""));
            match (event, status) {
                ("error" | "failed", _) | (_, "failed" | "error") => return Err(if text.is_empty() { said["error_code"].as_str().map_or(bruh_lang::tr(LOST).into(), |c| format!("{} ({c})", bruh_lang::tr(LOST))) } else { text }),
                ("cancelled", _) | (_, "cancelled") => return Err("La tarea se canceló.".into()),
                ("insufficient_credits", _) => return Err(self.broke()),
                ("access_denied", _) => return Err("Tu plan de Perplexity no permite esta tarea.".into()),
                ("ask_user_question", _) => {
                    let Some((wait, words)) = question(&said["interactive"]) else { return open(elsewhere(&text), &there(&thread)) };
                    self.0.waits.lock().unwrap().insert(thread.clone(), wait);
                    return open(format!("{text}\n\n{}\n{words}", t!("Perplexity pregunta:")).trim().into(), ANSWER);
                }
                ("auth_required", _) => {
                    let what = said["connector"].as_str().unwrap_or("").to_owned();
                    let name = said["display_name"].as_str().filter(|n| !n.is_empty()).unwrap_or(if what.is_empty() { "una app" } else { &what }).to_owned();
                    self.0.waits.lock().unwrap().insert(thread.clone(), Wait::Connect(what));
                    return open(tf!("Perplexity necesita que conectes {name} en tu cuenta: {url}", name = name, url = said["auth_url"].as_str().unwrap_or("https://www.perplexity.ai/account/connectors")), "Lo hace el usuario. Cuando diga que ya está, sigue con el mismo hilo.");
                }
                ("interaction_required", _) => return open(match said["url"].as_str() { Some(url) => format!("{text}\n\n{}", tf!("Perplexity necesita que hagas algo en esta página: {url}", url = url)).trim().into(), None => elsewhere(&text) }, &there(&thread)),
                ("confirm_action", _) => {
                    let id = said["interactive"]["followup_uuid"].as_str().unwrap_or("").to_owned();
                    if id.is_empty() || !decided.insert(id.clone()) { return open(elsewhere(&text), &there(&thread)) }
                    let yes = sure(&describe(&text, &said["interactive"]));
                    if hand.stopped() { self.call_off(Some(thread)); return Err(over()) }
                    said = self.patient(if yes { "confirm_action_approve" } else { "confirm_action_deny" }, json!({"thread_id": thread, "followup_uuid": id}), hand)?;
                    // It only says that it goes on.
                    if said["event"].is_null() { said["event"] = json!("waiting") }
                    continue;
                }
                (_, "input_required") => {
                    // What it asks is only in the whole thread.
                    let whole = self.patient("read_thread", json!({"thread_id": thread}), hand)?;
                    let Some((wait, words)) = pending(&whole) else { return open(elsewhere(&text), &there(&thread)) };
                    self.0.waits.lock().unwrap().insert(thread.clone(), wait);
                    return open(format!("{}\n{words}", t!("Perplexity pregunta:")), ANSWER);
                }
                ("waiting" | "timeout", _) | ("", "") | (_, "working") => {
                    if thread.is_empty() { return Err(bruh_lang::tr(LOST).into()) }
                    if Instant::now() > end { return Ok(Found { text: t!("Perplexity sigue trabajando en su nube.").into(), thread, open: true, working: true, note: "Mira cómo va más tarde con el mismo hilo y sin task, que no gasta.".into(), ..Found::default() }) }
                    let next = Instant::now() + self.0.pace;
                    while Instant::now() < next {
                        if hand.stopped() { self.call_off(Some(thread)); return Err(over()) }
                        std::thread::sleep(Duration::from_millis(100).min(self.0.pace));
                    }
                    let mut look = json!({"thread_id": thread});
                    if !request.is_empty() { look["request_id"] = json!(request) }
                    said = self.watch(look, hand)?;
                }
                ("transcript", _) => return self.done(&whole_text(&said), &said, &thread, &errand.folder),
                _ => return self.done(&text, &said, &thread, &errand.folder),
            }
        }
    }
    /// Looking costs nothing and an errand is long: a moment without network does not lose it.
    fn watch(&self, look: Value, hand: &Hand) -> Done<Value> {
        let mut last = String::new();
        for turn in 0..4 {
            if turn > 0 { std::thread::sleep(self.0.pace) }
            match self.patient("read_thread", look.clone(), hand) { Ok(said) => return Ok(said), Err(why) => last = why }
            if hand.stopped() || !self.lined() { break }
        }
        Err(format!("{last} La tarea puede seguir en el hilo {}.", look["thread_id"].as_str().unwrap_or("")))
    }
    fn done(&self, text: &str, said: &Value, thread: &str, folder: &Path) -> Done<Found> {
        let mut found = Found { text: text.into(), thread: thread.into(), ..Found::default() };
        for one in said["sources"].as_array().into_iter().flatten() {
            let (Some(url), title) = (one["url"].as_str().filter(|u| u.starts_with("http")), one["title"].as_str().unwrap_or("")) else { continue };
            if !found.sources.iter().any(|s| s.1 == url) { found.sources.push((if title.is_empty() { one["domain"].as_str().unwrap_or(url) } else { title }.into(), url.into())) }
        }
        for one in said["files"].as_array().into_iter().flatten() {
            let name = safe(one["filename"].as_str().unwrap_or(""));
            match self.fetch(one["url"].as_str().unwrap_or(""), &folder.join(safe(thread)), &name) { Ok(path) => found.files.push(path), Err(_) => found.text += &format!("\n\nNo pude bajar «{name}». Está en el hilo, en perplexity.ai.") }
        }
        self.refresh(0.0);
        Ok(found)
    }
    /// The address is already signed: the session of the user never goes with it.
    fn fetch(&self, url: &str, folder: &Path, name: &str) -> Done<PathBuf> {
        let reply = self.0.net.ask(Ask::get(url, 180.0).most(200_000_000))?;
        if reply.status != 200 { return Err(bruh_lang::tr(LOST).into()) }
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        let path = (1..100).map(|n| if n == 1 { folder.join(name) } else { folder.join(format!("{n} {name}")) }).find(|p| !p.exists() || std::fs::read(p).is_ok_and(|old| old == reply.body)).ok_or("Hay demasiados archivos iguales.")?;
        std::fs::write(&path, &reply.body).map_err(|e| e.to_string())?;
        Ok(path)
    }
}

impl Perplexity for Account {
    fn connected(&self) -> bool { Account::connected(self) }
    fn waiting(&self) -> bool { Account::waiting(self) }
    fn problem(&self) -> String { Account::problem(self) }
    fn sign_in(&self) { self.connect() }
    fn cancel(&self) { Account::cancel(self) }
    fn asked(&self, thread: &str) -> bool { self.0.waits.lock().unwrap().contains_key(thread) }
    fn about(&self) -> Done<String> {
        let standing = self.look()?;
        let when = |at: Option<f64>| crate::usage::renewal(at).map(|w| format!(", se renueva {w}")).unwrap_or_default();
        let mut all = vec!["Perplexity de tu cuenta:".to_owned()];
        if let Some((used, at)) = standing.included { all.push(format!("Uso incluido: {used:.0} % usado{}.", when(at))) }
        if let Some((left, at)) = standing.credits { all.push(format!("Créditos: quedan {left:.0}{}.", when(at))) }
        if let Some((left, total)) = standing.gift { all.push(format!("Créditos solo para programas: quedan {left:.0} de {total:.0}. Son los primeros que se gastan desde Bruh.")) }
        all.push(format!("Modelos y modos: {}.", names(&standing)));
        Ok(all.join("\n"))
    }
    fn program(&self) -> Option<PathBuf> { self.own() }
    fn spent(&self) { self.refresh(0.0) }
    fn credits(&self) -> Option<f64> {
        let usage = bruh_core::clients::perplexity::look(&self.own()?, &["computer", "usage", "--json"]).ok()?;
        left(&usage)
    }
    fn chosen(&self) -> (String, String) { self.order(&Errand::default()).map(|o| wanted(&o)).unwrap_or_default() }
    fn run(&self, errand: &Errand, hand: &Hand, sure: &dyn Fn(&str) -> bool) -> Done<Found> {
        if let Some(program) = self.own() {
            // It is waited for to its end, so there is nothing to look at afterwards.
            if errand.task.is_empty() { return Err("Ese hilo ya terminó y su respuesta es la que te dio. Para seguirlo, pasa también task.".into()) }
            let (model, effort) = wanted(&self.order(errand)?);
            let found = bruh_core::clients::perplexity::errand(&program, &Errand { model, effort, ..errand.clone() }, hand);
            self.refresh(0.0);
            return found;
        }
        if errand.task.is_empty() {
            // Its last word, whatever it is.
            let said = self.patient("read_thread", json!({"thread_id": errand.thread}), hand)?;
            let status = said["web_state"]["task_status"].as_str().or(said["task_status"].as_str()).unwrap_or("").to_owned();
            let mut said = said;
            if status != "working" && !status.is_empty() { said["task_status"] = json!(status) }
            if status == "working" { return Ok(Found { text: format!("{}\n{}", t!("Perplexity sigue trabajando en su nube."), whole_text(&said)).trim().into(), thread: errand.thread.clone(), open: true, working: true, ..Found::default() }) }
            return self.follow(said, errand, hand, sure);
        }
        let wait = self.0.waits.lock().unwrap().remove(&errand.thread);
        let said = match &wait {
            Some(wait) => match self.reply(&errand.thread, wait, &errand.task, hand) {
                Ok(mut said) => { if said["event"].is_null() { said["event"] = json!("waiting") } said }
                // What was not taken is still waited for.
                Err(why) => { self.0.waits.lock().unwrap().insert(errand.thread.clone(), wait.clone()); return Err(why) }
            },
            None => {
                let order = self.order(errand)?;
                self.patient("call_perplexity_computer", order, hand).map_err(|why| if hand.stopped() { why } else { format!("{why} Si llegó a empezar, está en perplexity.ai.") })?
            }
        };
        self.follow(said, errand, hand, sure)
    }
}

/// An amount as it is read: «12 340».
pub fn grouped(amount: f64) -> String {
    let digits = (amount.max(0.0).floor() as u64).to_string();
    digits.chars().enumerate().flat_map(|(i, c)| (i > 0 && (digits.len() - i) % 3 == 0).then_some('\u{a0}').into_iter().chain([c])).collect()
}

/// The code in the first line of what the browser brings back, only if it answers to this request.
fn code(request: &str, state: &str) -> Option<Done<String>> {
    let line = request.split("\r\n").next()?.strip_prefix("GET ")?;
    if !line.starts_with("/callback?") { return None }
    let url = url::Url::parse(&format!("http://127.0.0.1{}", line.split(' ').next()?)).ok()?;
    let field = |name: &str| url.query_pairs().find(|(n, _)| n == name).map(|(_, v)| v.into_owned());
    if field("state")? != state { return None }
    // It says who answers, so that nobody else's code is taken for its own (RFC 9207).
    if field("iss").is_some_and(|who| who.trim_end_matches('/') != SERVER) { return None }
    Some(field("code").filter(|c| !c.is_empty()).ok_or(bruh_lang::tr(NO).into()))
}
/// The answer to that question, written whole or as a stream of events.
fn answer(body: &str, id: u64) -> Option<Value> {
    let mine = |v: &Value| v["id"] == id && (v.get("result").is_some() || v.get("error").is_some());
    if let Ok(whole) = serde_json::from_str::<Value>(body) { return Some(whole).filter(mine) }
    body.replace("\r\n", "\n").split("\n\n").filter_map(|event| {
        let data: Vec<&str> = event.lines().filter_map(|l| l.strip_prefix("data:")).map(|l| l.strip_prefix(' ').unwrap_or(l)).collect();
        serde_json::from_str::<Value>(&data.join("\n")).ok()
    }).find(mine)
}
/// What a tool gave, or its complaint.
fn result(said: &Value) -> Done<Value> {
    if let Some(error) = said.get("error") { return Err(error["message"].as_str().unwrap_or(bruh_lang::tr(LOST)).into()) }
    let result = &said["result"];
    let text = result["content"].as_array().into_iter().flatten().find_map(|c| c["text"].as_str()).unwrap_or("");
    let whole = serde_json::from_str::<Value>(text).ok().filter(Value::is_object).or_else(|| Some(result["structuredContent"].clone()).filter(Value::is_object));
    // A task that ended badly says how in the same shape as the rest.
    match whole { Some(whole) if result["isError"] != true || whole["event"].is_string() => Ok(whole), _ if text.is_empty() => Err(bruh_lang::tr(LOST).into()), _ => Err(text.chars().take(600).collect()) }
}
fn refused(status: u16) -> String {
    match status {
        401 => t!("Perplexity no aceptó la sesión. Inicia sesión otra vez."),
        403 => t!("Tu cuenta de Perplexity no permite usarla desde otros programas."),
        429 => t!("Perplexity pide esperar un poco."),
        _ => bruh_lang::tr(LOST),
    }.into()
}
fn over() -> String { "La tarea se detuvo.".into() }
fn names(standing: &Standing) -> String { standing.modes.iter().map(|m| m.0.clone()).chain(standing.models.iter().map(|m| m.label.clone())).collect::<Vec<_>>().join(", ") }
fn elsewhere(text: &str) -> String { format!("{text}\n\n{}", t!("Perplexity te espera en su página: abre la tarea en perplexity.ai.")).trim().into() }
fn there(thread: &str) -> String { format!("Lo hace el usuario, en el hilo {thread}.") }
/// For the model that asked in the name of the user.
const ANSWER: &str = "Si no lo sabes con certeza, pregúntaselo al usuario. Contesta con el mismo hilo.";

/// What it asks, in words and with what its answer needs.
fn question(asked: &Value) -> Option<(Wait, String)> {
    let id = ["followup_uuid", "answer_submission_uuid"].iter().find_map(|k| asked[*k].as_str()).filter(|i| !i.is_empty())?;
    let (mut fields, mut words) = (vec![], vec![]);
    for one in asked["questions"].as_array()? {
        let Some(says) = one["question"].as_str().filter(|q| !q.is_empty()) else { continue };
        let head = one["header"].as_str().filter(|h| !h.is_empty());
        let options: Vec<&str> = one["options"].as_array().into_iter().flatten().filter_map(|o| o["label"].as_str().or(o.as_str())).collect();
        fields.push(head.unwrap_or(says).to_owned());
        words.push(format!("- {}{says}{}", head.map(|h| format!("{h}: ")).unwrap_or_default(), if options.is_empty() { String::new() } else { format!(" ({})", options.join(" / ")) }));
    }
    if fields.is_empty() { return None }
    if fields.len() > 1 { words.push(format!("Contesta con una línea por pregunta: {}", fields.iter().map(|f| format!("«{f}: …»")).collect::<Vec<_>>().join(", "))) }
    Some((Wait::Question { id: id.into(), fields }, words.join("\n")))
}
/// The last question left without an answer in a whole thread.
fn pending(whole: &Value) -> Option<(Wait, String)> {
    let entries = whole["web_state"]["entries"].as_array()?;
    entries.iter().rev().flat_map(|e| e["interactions"].as_array().into_iter().flatten().rev()).find_map(|i| question(&i["request"]))
}
fn answers(fields: &[String], said: &str) -> Done<Value> {
    if let [one] = fields { return Ok(json!({one: said.trim()})) }
    let mut all = serde_json::Map::new();
    for field in fields {
        let found = said.lines().find_map(|l| { let l = l.trim_start_matches(['-', '*', ' ']); let (head, rest) = (l.get(..field.len())?, l.get(field.len()..)?); (fold(head) == fold(field)).then(|| rest.trim_start_matches([':', ' ']).trim()) });
        all.insert(field.clone(), json!(found.filter(|f| !f.is_empty()).ok_or_else(|| format!("Falta contestar «{field}». Escribe una línea por pregunta: «{field}: respuesta».", field = field))?));
    }
    Ok(Value::Object(all))
}
/// What it wants to do, with everything it says of it: the user reads it before the yes.
fn describe(text: &str, asked: &Value) -> String {
    fn gather(value: &Value, name: &str, all: &mut Vec<String>) {
        match value {
            Value::String(s) if !s.trim().is_empty() && !name.ends_with("uuid") && !name.ends_with("_id") && !all.iter().any(|a| a == s) => all.push(s.clone()),
            Value::Array(items) => for one in items { gather(one, name, all) },
            Value::Object(fields) => for (name, one) in fields { gather(one, name, all) },
            _ => {}
        }
    }
    let mut all: Vec<String> = Some(text.to_owned()).filter(|t| !t.is_empty()).into_iter().collect();
    gather(asked, "", &mut all);
    let all = all.join("\n");
    if all.chars().count() > 4000 { all.chars().take(4000).collect::<String>() + "…" } else if all.is_empty() { "Perplexity no dijo qué va a hacer.".into() } else { all }
}
/// What a whole thread says last.
fn whole_text(said: &Value) -> String {
    let last = said["web_state"]["entries"].as_array().and_then(|e| e.last());
    said["text"].as_str().filter(|t| !t.trim().is_empty()).or_else(|| last.and_then(|e| e["text"].as_str().or(e["answer"].as_str()))).unwrap_or("").trim().into()
}
/// A name that stays in its folder, whatever they called the file.
fn safe(name: &str) -> String {
    let clean: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let clean: String = clean.trim().trim_start_matches('.').chars().take(120).collect();
    if clean.is_empty() { "archivo".into() } else { clean }
}
fn plain(data: &[u8]) -> String { base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(data) }
/// 48 bytes from the system's own generator.
fn random() -> String { plain(&(0..3).flat_map(|_| uuid::Uuid::new_v4().into_bytes()).collect::<Vec<_>>()) }

#[cfg(test)]
mod tests;
