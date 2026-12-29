//! The tools, each with the questions it needs before it does anything.
use crate::disk::DiskReport;
use crate::keys::{self, Key, Mods};
use crate::memory::Memory;
use crate::platform::{App, Copied, Grant, Installed, Node, Place, Platform, Rect, Spot, Stuck, Win};
use crate::pointer::{Cue, Follow, Pointer, Pressed, Show};
use crate::routes::Routes;
use crate::sight::{self, cut, tail};
use crate::trust::{Keep, Trust};
use crate::{Need, SYSTEM, discretion, files, tools, web};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(crate) type Done<T> = Result<T, String>;

/// What a tool answers to the model.
#[derive(Clone, PartialEq)]
pub enum Content {
    Text(String),
    /// A picture in JPEG: a window takes ten times less than in PNG.
    Image(Vec<u8>),
}
impl Content {
    /// As MCP wants it.
    pub fn json(&self) -> Value {
        match self {
            Content::Text(text) => json!({"type": "text", "text": text}),
            Content::Image(data) => json!({"type": "image", "data": STANDARD.encode(data), "mimeType": "image/jpeg"}),
        }
    }
    pub fn text(&self) -> &str {
        if let Content::Text(text) = self { text } else { "" }
    }
}
impl std::fmt::Debug for Content {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Content::Text(text) => write!(f, "{text:?}"),
            Content::Image(data) => write!(f, "Image({} bytes)", data.len()),
        }
    }
}
/// A question for the user. The window shows it and answers true or false.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Request {
    pub id: String,
    pub chat: String,
    pub title: String,
    pub reason: String,
    /// The exact words he would write, or the address he would open.
    pub detail: String,
    /// What the button of the yes says.
    pub yes: String,
    /// It sends, deletes, pays or accepts something.
    pub delicate: bool,
    /// Asked also with full access: a payment, or a permission only the system can give.
    pub firm: bool,
    /// What to give to `Hands::keep` when the answer is «Siempre». Without it there is no such answer.
    pub keep: Option<Keep>,
}
pub type Ask = Arc<dyn Fn(Request) -> bool + Send + Sync>;

/// What one task or conversation may do. It ends with it.
#[derive(Clone, Debug, Default)]
pub struct Pass {
    /// False when the user only wants a plan or an answer.
    pub controls: bool,
    /// A spoken conversation: nobody waits in silence, and no pictures travel.
    pub live: bool,
    /// Nobody is there to say yes: what would be asked is refused.
    pub alone: bool,
    /// Full access of this task alone, whatever the rest do: only a payment is still asked.
    pub full: bool,
    /// The user wants to be asked in this conversation, whatever the rest do.
    pub asks: bool,
    /// It has a level of its own, and that of the rest says nothing here.
    pub own: bool,
    /// Something of other people or private was read: from then on a long link could carry it away.
    pub outside: bool,
    /// Apps where the user already let him use the mouse and the keyboard.
    pub(crate) apps: HashSet<String>,
    pub(crate) seen: Option<Seen>,
}
impl Pass {
    /// The user wants to be asked before each app, whatever the rest of the conversations do.
    pub fn asking(mut self, asks: bool) -> Self {
        self.asks = asks;
        self
    }
    pub fn whole(mut self, full: bool) -> Self {
        self.full = full;
        self
    }
    pub fn new(controls: bool, live: bool, alone: bool) -> Self {
        Self { controls, live, alone, ..Self::default() }
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Seen {
    pub pid: u32,
    pub frame: Rect,
    pub scale: f64,
    pub spots: Vec<Spot>,
}
/// What the rest of Bruh lends to the hands. All of it may be left out.
#[derive(Clone)]
pub struct Links {
    /// Asks the model of the chat about a window: the question and, when words are not enough, its picture in JPEG.
    pub glance: Arc<dyn Fn(&str, Option<Vec<u8>>) -> Option<String> + Send + Sync>,
    /// Tells the live conversation that something changed.
    pub nudge: Arc<dyn Fn(&str) + Send + Sync>,
    /// The service of the call may use what it receives, so it does not get the words of the screen.
    pub discreet: Arc<dyn Fn() -> bool + Send + Sync>,
    /// The last things the user asked for, to know whether they named a browser.
    pub heard: Arc<dyn Fn() -> String + Send + Sync>,
    /// The disk was measured, for its drawing in the chat.
    pub measured: Arc<dyn Fn(&str, DiskReport) + Send + Sync>,
    /// Names that are said one way and written another.
    pub fix: Arc<dyn Fn(&str) -> String + Send + Sync>,
    /// A word for the model about the names the user says.
    pub hint: String,
    /// The text of a page of the web.
    pub fetch: Arc<dyn Fn(&str) -> Option<String> + Send + Sync>,
}
impl Default for Links {
    fn default() -> Self {
        Self {
            glance: Arc::new(|_, _| None),
            nudge: Arc::new(|_| ()),
            discreet: Arc::new(|| false),
            heard: Arc::new(String::new),
            measured: Arc::new(|_, _| ()),
            fix: Arc::new(str::to_owned),
            hint: String::new(),
            fetch: Arc::new(web::fetch),
        }
    }
}

pub(crate) struct Inner {
    pub os: Arc<dyn Platform>,
    ask: Ask,
    pub links: Links,
    pub passes: Mutex<HashMap<String, Pass>>,
    last: Mutex<Option<App>>,
    waiting: Mutex<HashSet<Grant>>,
    /// Counts the questions about the screen, so that a new one replaces the last.
    pub guide: AtomicU64,
    count: AtomicU64,
    /// There is one mouse and one keyboard: two chats never use them at once.
    acting: Mutex<()>,
    pub computer: crate::computer::Policy,
    pub trust: Trust,
    pub browser: crate::browser::Browser,
    pub routes: Routes,
    pub memory: Memory,
    pub pointer: Pointer,
    pub pace: f64,
}
#[derive(Clone)]
pub struct Hands(pub(crate) Arc<Inner>);

pub(crate) fn say(text: impl Into<String>) -> Vec<Content> {
    vec![Content::Text(text.into())]
}
pub(crate) fn number(value: &Value) -> Option<f64> {
    value.as_f64().or_else(|| value.as_str()?.trim().parse().ok())
}
pub(crate) fn words<'a>(input: &'a Value, name: &str) -> &'a str {
    input[name].as_str().unwrap_or("").trim()
}
pub(crate) fn flag(input: &Value, name: &str) -> bool {
    input[name].as_bool().unwrap_or(false)
}

impl Hands {
    pub fn new(platform: Arc<dyn Platform>, ask: Ask, show: Show) -> Self {
        Self::with(platform, ask, show, Links::default(), None, 1.0)
    }
    /// `folder` is where what the user allowed for good and the ways that worked are kept. `pace` is 1, or near 0 with less motion.
    pub fn with(os: Arc<dyn Platform>, ask: Ask, show: Show, links: Links, folder: Option<PathBuf>, pace: f64) -> Self {
        let place = |name: &str| folder.as_ref().map(|f| f.join(name));
        Self(Arc::new(Inner {
            pointer: Pointer::new(os.clone(), show, pace),
            os,
            ask,
            links,
            passes: Mutex::default(),
            last: Mutex::default(),
            waiting: Mutex::default(),
            guide: AtomicU64::new(0),
            count: AtomicU64::new(0),
            acting: Mutex::new(()),
            computer: crate::computer::Policy::new(place("ordenador.json")),
            trust: Trust::new(place("permisos.json")),
            browser: crate::browser::Browser::new(place("navegador.json")),
            routes: Routes::new(place("caminos.json")),
            memory: Memory::new(place("recuerdos.json")),
            pace,
        }))
    }
    pub fn trust(&self) -> &Trust {
        &self.0.trust
    }
    pub fn routes(&self) -> &Routes {
        &self.0.routes
    }
    pub fn memory(&self) -> &Memory {
        &self.0.memory
    }
    pub fn pointer(&self) -> &Pointer {
        &self.0.pointer
    }
    /// The windows of Bruh that let the mouse through.
    pub fn ghosts(&self, windows: &[u64]) {
        self.0.os.ghosts(windows);
    }
    pub fn keep(&self, what: &Keep) {
        self.0.trust.keep(what);
    }

    // Who may call.

    /// A task begins. Without this, or after `stop`, everything of the screen is refused.
    pub fn open(&self, chat: &str, pass: Pass) {
        self.0.passes.lock().unwrap().insert(chat.into(), pass);
    }
    pub fn has(&self, chat: &str) -> bool {
        self.0.passes.lock().unwrap().contains_key(chat)
    }
    /// The user changed what Bruh may do while the task or the call goes on.
    pub fn permit(&self, chat: &str, controls: bool) {
        self.change(chat, |p| p.controls = controls);
    }
    /// Mail or another app of the user was read in this chat.
    pub fn touched(&self, chat: &str) {
        self.change(chat, |p| p.outside = true);
    }
    /// The task ends. What was waiting for a yes is refused, whatever the window answers later.
    pub fn stop(&self, chat: &str) {
        let (gone, empty) = {
            let mut passes = self.0.passes.lock().unwrap();
            (passes.remove(chat), passes.is_empty())
        };
        let Some(gone) = gone else { return };
        self.0.guide.fetch_add(1, SeqCst);
        self.0.pointer.leave();
        if gone.live {
            self.looking("");
        }
        if empty {
            let os = self.0.os.clone();
            std::thread::spawn(move || os.rest());
        }
    }
    pub(crate) fn change(&self, chat: &str, work: impl FnOnce(&mut Pass)) {
        if let Some(pass) = self.0.passes.lock().unwrap().get_mut(chat) {
            work(pass);
        }
    }
    /// The level of that task alone. What it has already read or been allowed stays as it was.
    pub fn level(&self, chat: &str, access: crate::trust::Access) {
        self.change(chat, |p| (p.own, p.asks, p.full) = (true, access == crate::trust::Access::Ask, access == crate::trust::Access::Full));
    }
    pub(crate) fn pass(&self, chat: &str) -> Option<Pass> {
        self.0.passes.lock().unwrap().get(chat).cloned()
    }
    /// He acts without asking here, except for what is delicate.
    fn free(&self, chat: &str) -> bool {
        self.pass(chat).is_some_and(|p| !p.asks && (p.own || self.0.trust.autonomous()))
    }
    pub(crate) fn live(&self, chat: &str) -> bool {
        self.0.passes.lock().unwrap().get(chat).is_some_and(|p| p.live)
    }
    pub(crate) fn looking(&self, text: &str) {
        self.0.pointer.cue(Cue::Looking { text: text.into() });
    }
    pub(crate) fn hush(&self) -> bool {
        (self.0.links.discreet)()
    }
    pub(crate) fn nudge(&self, text: &str) {
        (self.0.links.nudge)(text);
    }

    // The user's yes.

    pub fn grants(&self) -> Vec<Need> {
        Grant::ALL.into_iter().map(|g| Need { name: g.name(), why: g.why(), has: self.0.os.has(g), grant: g }).collect()
    }
    /// After the user pressed a button for it in the settings.
    pub fn request(&self, grant: Grant) {
        self.0.os.request(grant);
    }

    fn approve(&self, mut item: Request, chat: &str) -> bool {
        let Some(pass) = self.pass(chat) else { return false };
        if (pass.full || !pass.own && self.0.trust.full() && !pass.alone) && pass.controls && !item.firm {
            return true;
        }
        if pass.alone {
            return false;
        }
        item.id = format!("manos-{}", self.0.count.fetch_add(1, SeqCst));
        item.chat = chat.into();
        // The task may have ended while the question was there.
        (self.0.ask)(item) && self.has(chat)
    }
    /// Asks for a permission of the system with a button. In a live conversation he says so instead of keeping silent.
    pub(crate) fn need(&self, grant: Grant, chat: &str) -> Done<()> {
        if self.0.os.has(grant) {
            return Ok(());
        }
        let name = grant.name();
        if !self.0.waiting.lock().unwrap().insert(grant) {
            return Err(format!("Falta el permiso de {name}. El botón para darlo ya está a la vista."));
        }
        if self.live(chat) {
            let (me, chat) = (self.clone(), chat.to_owned());
            std::thread::spawn(move || {
                if me.get(grant, &chat) {
                    me.nudge(&format!("Ya tienes el permiso de {name}. Haz ahora lo que el usuario te había pedido."));
                }
            });
            return Err(format!(
                "Aún no tienes permiso de {name}. Dile al usuario que pulse «Dar permiso», que apareció a tu lado. Te avisaré cuando lo dé."
            ));
        }
        if self.get(grant, chat) {
            return Ok(());
        }
        Err(format!("El usuario no dio el permiso de {name}. Puede darlo en Ajustes → Permisos. Si ya lo activó, hay que reiniciar Bruh."))
    }
    fn get(&self, grant: Grant, chat: &str) -> bool {
        let item = Request {
            title: tf!("Falta {}", grant.name()),
            reason: grant.why().into(),
            yes: t!("Dar permiso").into(),
            firm: true,
            ..Request::default()
        };
        let given = self.approve(item, chat) && {
            self.0.os.request(grant);
            self.until(120.0, 0.6, || (self.0.os.has(grant) || !self.has(chat)).then_some(())).is_some() && self.0.os.has(grant)
        };
        self.0.waiting.lock().unwrap().remove(&grant);
        given
    }
    /// Before pressing or writing. Ordinary things are asked once for each app; those that send, delete or buy, every time.
    pub(crate) fn allow(&self, app: &App, title: &str, detail: &str, heavy: bool, chat: &str) -> Done<()> {
        self.check_window(app)?;
        let refused = || Err("El usuario no lo permitió.".to_owned());
        let pass = self.pass(chat).ok_or("Esa tarea ya terminó.")?;
        if !pass.controls {
            return Err("El usuario pidió no cambiar nada. Puedes señalar con point_at.".into());
        }
        let (id, name) = (app.id.as_str(), named(app, "esta app"));
        if self.mine(app) || discretion::untouchable(id) {
            return Err(format!("En {name} no pulso ni escribo. Señala con point_at y que lo haga el usuario."));
        }
        if let Some(why) = self.0.os.barred(app) {
            return Err(why);
        }
        let known = self.0.trust.app(id);
        let item =
            Request { title: title.into(), detail: detail.into(), yes: t!("Permitir").into(), keep: Some(Keep::App(id.into())), ..Request::default() };
        // What sends, deletes, pays or accepts is asked every time, saying why. The rest, once and for good, or never in autonomous mode.
        if heavy {
            let reason = t!("Parece que envía, borra, paga o acepta algo. Si lo hago, puede que no se pueda deshacer.").into();
            if !self.approve(Request { reason, yes: t!("Hazlo").into(), delicate: true, firm: discretion::pays(title), keep: None, ..item }, chat) {
                return refused();
            }
        } else if discretion::commands(id) && !known {
            if !self.approve(Request { reason: tf!("En {name} lo que escribo se ejecuta como un comando.", name = name), ..item }, chat) {
                return refused();
            }
        } else if !pass.apps.contains(id) && !self.free(chat) && !known {
            let until = if pass.live { t!("«Permitir» vale hasta que termine la charla.") } else { t!("«Permitir» vale hasta que termine esta tarea.") };
            let reason = tf!("{until} Para enviar, borrar o pagar te preguntaré cada vez.", until = until);
            if !self.approve(
                Request { title: tf!("¿Dejo que Bruh use el ratón y el teclado en {name}?", name = name), reason, detail: String::new(), ..item },
                chat,
            ) {
                return refused();
            }
            self.change(chat, |p| _ = p.apps.insert(id.into()));
        }
        self.check_window(app)?;
        // The yes was given in a window of Bruh, which may have come to the front. The app gets it back, but never from another one.
        if self.0.os.front().is_some_and(|now| self.mine(&now)) {
            self.0.os.raise(app);
            self.until(1.0, 0.02, || self.still(app).then_some(()));
        }
        // The yes was for a task that goes on.
        if self.pass(chat).is_some_and(|p| p.controls) { Ok(()) } else { Err("Esa tarea ya terminó.".into()) }
    }

    // What is in front.

    fn mine(&self, app: &App) -> bool {
        app.pid == std::process::id() || discretion::own(&app.id)
    }
    /// The app the user works in: never Bruh, even with his window in front.
    pub(crate) fn front(&self) -> Done<App> {
        let mut last = self.0.last.lock().unwrap();
        if let Some(app) = self.0.os.front().filter(|a| !self.mine(a)) {
            *last = Some(app);
        }
        let app = last.clone().filter(|a| self.0.os.alive(a)).ok_or("No hay ninguna app delante.")?;
        drop(last);
        self.check_window(&app)?;
        Ok(app)
    }
    /// The window tells him which app was in front before his own came up.
    pub fn remember_front(&self) {
        let _ = self.front();
    }
    fn still(&self, app: &App) -> bool {
        self.check_window(app).is_ok() && self.0.os.front().is_some_and(|now| now.pid == app.pid)
    }
    /// Looks again and again until it is there. The first look is at once.
    pub(crate) fn until<T>(&self, seconds: f64, step: f64, mut look: impl FnMut() -> Option<T>) -> Option<T> {
        let end = Instant::now() + Duration::from_secs_f64(seconds * self.0.pace);
        loop {
            if let Some(found) = look() {
                return Some(found);
            }
            if Instant::now() >= end {
                return None;
            }
            std::thread::sleep(Duration::from_secs_f64(step * self.0.pace));
        }
    }
    /// Where the thing is now. A control says it; the rest moves with its window.
    pub(crate) fn follow(&self, spot: &Spot, app: &App) -> Follow {
        let (os, rect) = (self.0.os.clone(), spot.rect);
        if let Some(node) = spot.node.clone().filter(|_| spot.path.is_empty()) {
            return Arc::new(move || os.rect(&node).map(|now| if now.w > rect.w * 3.0 { rect } else { now }));
        }
        let window = if spot.path.is_empty() && os.has(Grant::Accessibility) { os.window(app) } else { None };
        let Some(Win { node: Some(node), rect: first, .. }) = window else { return Arc::new(move || Some(rect)) };
        Arc::new(move || os.rect(&node).map(|now| rect.moved(now.x - first.x, now.y - first.y)))
    }
    /// Finds what the model names: a number or a point of the last look, or words.
    fn find(&self, input: &Value, chat: &str) -> Done<(App, Spot)> {
        let (app, os) = (self.front()?, &self.0.os);
        let seen = self.pass(chat).and_then(|p| p.seen).filter(|s| s.pid == app.pid);
        let text = input["target"]
            .as_str()
            .map(|t| t.trim().to_owned())
            .or_else(|| input["target"].is_number().then(|| input["target"].to_string()))
            .unwrap_or_default();
        if let (Some(x), Some(y)) = (number(&input["x"]), number(&input["y"])) {
            let seen = seen.ok_or("Mira antes la pantalla con look_at_screen.")?;
            let at = crate::platform::Point { x: seen.frame.x + x / seen.scale, y: seen.frame.y + y / seen.scale };
            if !seen.frame.has(at) {
                return Err("Ese punto está fuera de la ventana.".into());
            }
            // A whole panel says nothing about the point.
            if let Some(known) = os.has(Grant::Accessibility).then(|| os.under(&app, at)).flatten().filter(|s| s.rect.w < 420.0 && s.rect.h < 160.0) {
                return Ok((app, known));
            }
            let near = seen.spots.iter().find(|s| s.rect.grown(4.0, 4.0).has(at) && s.rect.h < 90.0);
            let here = Rect::new(at.x - 16.0, at.y - 14.0, 32.0, 28.0);
            return Ok((
                app,
                Spot { label: near.map(|n| n.label.clone()).unwrap_or_default(), rect: near.map_or(here, |n| n.rect), ..Spot::default() },
            ));
        }
        if text.is_empty() {
            return Err("Falta decir qué: target, o x e y.".into());
        }
        if let (Some(seen), Ok(i)) = (&seen, text.parse::<usize>())
            && let Some(spot) = i.checked_sub(1).and_then(|i| seen.spots.get(i))
        {
            return Ok((app, spot.clone()));
        }
        if !os.has(Grant::Accessibility) && !os.has(Grant::Screen) {
            self.need(Grant::Accessibility, chat)?;
        }
        if os.has(Grant::Accessibility) {
            os.wake(&app);
            let mut spots = os.controls(&app, false);
            // The menus are many. Look there only when the window does not have it.
            if sight::best(&text, &spots).map_or(0, |s| sight::score(&text, &s.label)) < 88 {
                spots.extend(os.menus(&app));
            }
            if let Some(spot) = sight::best(&text, &spots) {
                return Ok((app, spot));
            }
        }
        if os.has(Grant::Screen) {
            if let Some((window, picture)) = os.shown(&app).and_then(|w| os.shoot(&w, 2000).map(|p| (w, p)))
                && let Some(spot) = sight::best(&text, &os.words(&picture, window.rect))
            {
                return Ok((app, spot));
            }
        } else if self.live(chat) {
            self.need(Grant::Screen, chat)?;
        }
        let next = if self.live(chat) {
            "Usa screen_help con la pregunta completa del usuario: mira la ventana y lo encuentra aunque tenga otro nombre."
        } else {
            "Usa look_at_screen y da su número o x e y."
        };
        Err(format!("No encontré «{text}» en {}. {next}", named(&app, "la app")))
    }

    // Pointing, pressing and writing.

    /// Several steps one after another. Each goes through `run`, so it is allowed or refused as on its own.
    fn steps(&self, input: &Value, chat: &str) -> Done<Vec<Content>> {
        const MAY: [&str; 6] = ["click", "type_text", "press_keys", "scroll", "open_app", "window"];
        let steps = input["steps"].as_array().filter(|s| !s.is_empty() && s.len() <= 8).ok_or("Da de 1 a 8 pasos en steps.")?;
        if let Some(other) = steps.iter().map(|s| words(s, "tool")).find(|t| !MAY.contains(t)) {
            return Err(format!("«{other}» no va en do_steps. Valen: {}.", MAY.join(", ")));
        }
        let (mut told, mut before) = (vec![], "");
        for (i, step) in steps.iter().enumerate() {
            let tool = words(step, "tool");
            // A window that opens takes a moment to be there.
            if before == "open_app" {
                std::thread::sleep(Duration::from_secs_f64(0.6 * self.0.pace));
            }
            // What the last step brought up may not be there yet. Not finding it changed nothing, so it is tried again.
            let mut done = self.run(chat, tool, step);
            if i > 0 && done.as_ref().is_err_and(|why| why.starts_with("No encontré")) {
                done = self.until(1.5, 0.15, || Some(self.run(chat, tool, step)).filter(Result::is_ok)).unwrap_or(done);
            }
            match done {
                Ok(reply) => told.push(format!("{}. {}", i + 1, reply.first().map_or("Hecho.", Content::text))),
                Err(why) => {
                    told.push(format!("{}. {why}", i + 1));
                    let left = steps.len() - i - 1;
                    return Err(format!("{}\nMe detuve ahí{}.", told.join("\n"), if left > 0 { format!(" y no hice los {left} que quedaban") } else { String::new() }));
                }
            }
            before = tool;
        }
        if flag(input, "read") && let Ok(seen) = self.tree(&Value::Null, chat) {
            told.extend(seen.first().map(|c| c.text().to_owned()));
        }
        Ok(say(told.join("\n")))
    }

    fn point(&self, input: &Value, chat: &str) -> Done<Vec<Content>> {
        self.0.guide.fetch_add(1, SeqCst);
        let ((app, spot), live) = (self.find(input, chat)?, self.live(chat));
        let mut note = words(input, "note").to_owned();
        if spot.path.len() > 1 {
            note = tf!("Abre «{}» y elige «{}»", spot.path[0], spot.path[1..].join(" → "));
        } else if note.is_empty() {
            note = if spot.label.is_empty() { t!("Haz clic aquí").into() } else { tf!("Haz clic en «{}»", cut(&spot.label, 60)) };
        }
        let what = spot.path.first().unwrap_or(&spot.label).clone();
        let pressed: Option<Pressed> = live.then(|| {
            let me = self.clone();
            Box::new(move || {
                let what = if me.hush() { "lo que señalaste".into() } else { format!("«{}»", cut(&what, 60)) };
                me.nudge(&format!(
                    "El usuario acaba de hacer clic en {what}. Si falta otro paso, señálalo con point_at. Si ya está, dilo en una frase."
                ));
            }) as Pressed
        });
        self.0.pointer.go(spot.rect, cut(&note, 180), true, 14.0, Some(self.follow(&spot, &app)), pressed);
        if live && self.hush() {
            return Ok(say("Señalado. El usuario ya lo ve rodeado, con una nota. Dile que siga el puntero."));
        }
        let label = if spot.path.is_empty() { spot.label } else { spot.path.join(" → ") };
        let label = if label.is_empty() { String::new() } else { format!(" «{label}»") };
        Ok(say(format!("Señalado{label} en {}. El usuario ya lo ve rodeado, con esta nota: {note}.", named(&app, "la app"))))
    }
    fn click(&self, input: &Value, chat: &str) -> Done<Vec<Content>> {
        self.need(Grant::Accessibility, chat)?;
        let (app, spot) = self.find(input, chat)?;
        let name = named(&app, "la app");
        let label = if spot.path.is_empty() { spot.label.clone() } else { spot.path.join(" → ") };
        let told = if label.is_empty() || (self.live(chat) && self.hush()) { "el punto".into() } else { format!("«{label}»") };
        let heavy = label.is_empty() || discretion::weighty(&label);
        let (right, twice) = (input["button"] == "right", flag(input, "double"));
        let (follow, pointer) = (self.follow(&spot, &app), &self.0.pointer);
        // The user sees where before saying yes.
        let fresh = !self.pass(chat).is_some_and(|p| p.apps.contains(&app.id));
        pointer.go(spot.rect, "", heavy || fresh, 170.0, Some(follow.clone()), None);
        let title =
            if label.is_empty() { tf!("¿Hago clic donde señalo, en {name}?", name = name) } else { tf!("¿Pulso «{}» en {name}?", cut(&label, 80), name = name) };
        self.allow(&app, &title, "", heavy, chat).inspect_err(|_| pointer.leave())?;
        let _one = self.0.acting.lock().unwrap();
        // It may have changed while the user decided.
        let same = spot.label.is_empty() || spot.node.as_ref().is_none_or(|n| self.0.os.facts(n).is_some_and(|f| cut(&f.label, 160) == spot.label));
        if follow().is_none() || !same {
            pointer.leave();
            return Err("Eso ya no está donde estaba. Mira otra vez.".into());
        }
        pointer.press();
        let done = self.tap(&spot, &app, right, twice);
        pointer.rest(2.5);
        Ok(say(format!("{} {told} en {name}.", if done? { "Pulsado:" } else { "Clic en" })))
    }
    /// Presses a control: by itself when the app allows it, and else with a real click that leaves the user's pointer where it was.
    /// True when the control said it was pressed.
    pub(crate) fn tap(&self, spot: &Spot, app: &App, right: bool, twice: bool) -> Done<bool> {
        let os = &self.0.os;
        self.check_window(app)?;
        if let Some(node) = &spot.node
            && !right
            && !twice
            && os.press(node)
        {
            return Ok(true);
        }
        if !spot.path.is_empty() {
            return Err("Ese menú no se dejó abrir.".into());
        }
        let at = self.follow(spot, app)().ok_or("Eso ya no está donde estaba.")?.middle();
        if !os.covers(app, at) {
            return Err("Otra ventana tapa ese punto, así que no hice clic.".into());
        }
        if os.click(app, at, right, twice) { Ok(false) } else { Err(format!("{SYSTEM} no dejó hacer clic.")) }
    }
    /// Puts the cursor in a field, and returns it when it is there.
    fn enter(&self, spot: &Spot, app: &App) -> Done<Option<Node>> {
        let os = &self.0.os;
        let there =
            || os.focused(app).filter(|n| os.facts(n).is_some_and(|f| f.writes() && f.rect.is_some_and(|r| r.grown(12.0, 12.0).meets(&spot.rect))));
        if let Some(node) = &spot.node {
            os.focus(node);
        }
        if let Some(found) = self.until(0.24, 0.015, there) {
            return Ok(Some(found));
        }
        // Pages that only listen to the mouse.
        self.tap(&Spot { node: None, ..spot.clone() }, app, false, false)?;
        Ok(self.until(0.96, 0.02, there))
    }
    fn write(&self, input: &Value, chat: &str) -> Done<Vec<Content>> {
        const SECRET: &str = "Es un campo de contraseña. Eso lo escribe el usuario.";
        let (text, enter, target) = (input["text"].as_str().unwrap_or(""), flag(input, "enter"), words(input, "target"));
        if text.is_empty() {
            return Err("Falta el texto.".into());
        }
        self.need(Grant::Accessibility, chat)?;
        let (app, os, pointer) = (self.front()?, &self.0.os, &self.0.pointer);
        let name = named(&app, "la app");
        let (mut field, mut spot) = (os.focused(&app), None);
        if !target.is_empty() {
            os.wake(&app);
            let fields: Vec<(Spot, String)> = os
                .controls(&app, true)
                .into_iter()
                .filter(|s| WRITES.contains(&s.role.as_str()))
                .filter_map(|s| s.node.as_ref().and_then(|n| os.facts(n)).filter(|f| f.writes()).map(|f| (s, f.tag)))
                .collect();
            let Some(found) = sight::field(target, &fields) else {
                let known: Vec<String> =
                    fields.iter().take(8).map(|(_, tag)| format!("«{}»", if tag.is_empty() { "sin nombre" } else { cut(tag, 40) })).collect();
                let more = if known.is_empty() {
                    " La app no dice dónde se escribe: usa screen_help para ponerte en él, o search_site si es el buscador de una web.".into()
                } else {
                    format!(" Hay: {}.", known.join(", "))
                };
                return Err(format!("No encontré el campo «{target}» en {name}.{more}"));
            };
            field = found.node.clone();
            spot = Some(found);
        }
        let facts = field.as_ref().and_then(|n| os.facts(n));
        if facts.as_ref().is_some_and(|f| f.secret) {
            return Err(SECRET.into());
        }
        let line = enter || text.contains(['\n', '\r']);
        let search = facts.as_ref().is_some_and(|f| f.search || sight::searches(&f.tag));
        if let Some(spot) = &spot {
            pointer.go(spot.rect, "", false, 170.0, Some(self.follow(spot, &app)), None);
        }
        let sends = discretion::sends(&app.id, facts.as_ref().map(|f| f.tag.as_str()), os.browser(&app.id));
        let title = if line { tf!("¿Escribo esto y pulso Intro en {name}?", name = name) } else { tf!("¿Escribo esto en {name}?", name = name) };
        self.allow(&app, &title, text, line && !search && (!self.free(chat) || sends), chat).inspect_err(|_| pointer.leave())?;
        let _one = self.0.acting.lock().unwrap();
        if !self.still(&app) {
            pointer.leave();
            return Err("Cambió la app que estaba delante, así que no escribí.".into());
        }
        let done = (|| {
            let mut before = facts.as_ref().and_then(|f| f.value.clone());
            if let Some(spot) = &spot {
                pointer.press();
                let ready = self.enter(spot, &app)?.ok_or_else(|| format!("No pude poner el cursor en «{target}», así que no escribí nada."))?;
                let now = os.facts(&ready).unwrap_or_default();
                if now.secret {
                    return Err(SECRET.into());
                }
                // What was looked for before is replaced, not continued.
                if (search || flag(input, "replace")) && now.value.as_deref().is_some_and(|v| !v.is_empty()) {
                    if !os.keys(&app, &keys::Chord { key: Key::Letter('a'), mods: Mods::CMD, name: "a".into() }) {
                        return Err(format!("{SYSTEM} no dejó pulsar esas teclas."));
                    }
                    std::thread::sleep(Duration::from_secs_f64(0.06 * self.0.pace));
                }
                before = now.value;
                field = Some(ready);
            } else {
                // The yes may have taken a while, and the cursor may be somewhere else.
                field = os.focused(&app);
                let now = field.as_ref().and_then(|n| os.facts(n));
                if now.as_ref().is_some_and(|f| f.secret) {
                    return Err(SECRET.into());
                }
                before = now.as_ref().and_then(|f| f.value.clone()).or(before.filter(|_| now.is_some()));
                if let Some(rect) = now.and_then(|f| f.rect) {
                    pointer.go(rect, "", false, 30.0, None, None);
                }
            }
            self.check_window(&app)?;
            if !os.write(&app, text) {
                return Err(format!("{SYSTEM} no dejó escribir."));
            }
            // The field says what it has now. Return is only pressed on what was really written.
            let mut sure = false;
            if let (Some(field), Some(before)) = (&field, &before) {
                let mut now = before.clone();
                sure = self
                    .until(0.75, 0.015, || {
                        now = os.facts(field).and_then(|f| f.value).unwrap_or_else(|| now.clone());
                        (now != *before && sight::holds(&now, text)).then_some(())
                    })
                    .is_some()
                    || sight::holds(&now, text);
                if !sure && now == *before {
                    return Err("El texto no entró en el campo, así que no pulsé nada más. Di en target en qué campo va.".into());
                }
            }
            if enter {
                if !self.still(&app) {
                    return Err("Escribí, pero cambió la app que estaba delante, así que no pulsé Intro.".into());
                }
                os.keys(&app, &keys::Chord { key: Key::Return, mods: Mods::NONE, name: "return".into() });
            }
            let (end, doubt) =
                (if enter { " y enviado con Intro." } else { "." }, if sure { "" } else { " No pude comprobar cómo quedó: míralo si importa." });
            Ok(say(format!("Escrito en {name}{end}{doubt}")))
        })();
        pointer.rest(2.5);
        done
    }
    /// In autonomous mode, what edits, saves or closes is not asked either. Return and space depend on where the cursor is.
    fn light(&self, name: &str, mods: Mods, app: &App) -> bool {
        if keys::edits(name, mods) {
            return true;
        }
        if !(Mods { shift: false, ..mods } == Mods::NONE && ["return", "enter", "intro", "space", "espacio"].contains(&name)) {
            return false;
        }
        let facts = self.0.os.focused(app).and_then(|n| self.0.os.facts(&n));
        if name.starts_with("sp") || name.starts_with("esp") {
            return facts.is_some_and(|f| !f.role.is_empty() && f.role != "AXButton");
        }
        facts.is_some_and(|f| f.writes() && !discretion::sends(&app.id, Some(&f.tag), self.0.os.browser(&app.id)))
    }
    fn keys(&self, text: &str, chat: &str) -> Done<Vec<Content>> {
        let (text, os) = (text.trim(), &self.0.os);
        let chord = keys::chord(text).filter(|c| if let Key::Letter(l) = c.key { os.writes(l) } else { true });
        let chord =
            chord.ok_or_else(|| format!("No entiendo esas teclas. Ejemplo: {}+shift+t, return, esc.", if cfg!(windows) { "ctrl" } else { "cmd" }))?;
        self.need(Grant::Accessibility, chat)?;
        let app = self.front()?;
        let (name, moves) = (named(&app, "la app"), keys::moves(&chord.name));
        let secret = || !moves && os.focused(&app).and_then(|n| os.facts(&n)).is_some_and(|f| f.secret);
        if secret() {
            return Err("Es un campo de contraseña. Eso lo escribe el usuario.".into());
        }
        let heavy = !keys::harmless(&chord.name, chord.mods) && !(self.free(chat) && self.light(&chord.name, chord.mods, &app));
        self.allow(&app, &tf!("¿Pulso {text} en {name}?", text = text, name = name), "", heavy, chat)?;
        let _one = self.0.acting.lock().unwrap();
        if !self.still(&app) {
            return Err("Cambió la app que estaba delante, así que no pulsé nada.".into());
        }
        // The yes may have taken a while, and the cursor may be somewhere else.
        if secret() {
            return Err("Es un campo de contraseña. Eso lo escribe el usuario.".into());
        }
        if os.keys(&app, &chord) { Ok(say(format!("Pulsado {text} en {name}."))) } else { Err(format!("{SYSTEM} no dejó pulsar esas teclas.")) }
    }
    fn scroll(&self, input: &Value, chat: &str) -> Done<Vec<Content>> {
        self.need(Grant::Accessibility, chat)?;
        let (app, os) = (self.front()?, &self.0.os);
        let (pages, up) = (number(&input["pages"]).unwrap_or(1.0).clamp(1.0, 10.0), input["direction"] == "up");
        self.allow(&app, "", "", false, chat)?;
        let window = os.window(&app).ok_or("No hay una ventana que mover.")?;
        let middle = window.rect.middle();
        let _one = self.0.acting.lock().unwrap();
        self.check_window(&app)?;
        if !os.covers(&app, middle) {
            return Err(format!("Otra ventana tapa la de {}.", named(&app, "la app")));
        }
        self.0.pointer.go(Rect::new(middle.x - 14.0, middle.y - 14.0, 28.0, 28.0), "", false, 6.0, None, None);
        let done = os.scroll(&app, middle, up, window.rect.h * 0.75 * pages);
        self.0.pointer.rest(1.2);
        if !done {
            return Err(format!("{SYSTEM} no dejó mover la página."));
        }
        Ok(say(format!("{} por la ventana. Mira otra vez antes de señalar por número.", if up { "Subí" } else { "Bajé" })))
    }
    /// Places the window in front and says what it did.
    pub fn arrange(&self, place: Place) -> String {
        if !self.0.os.has(Grant::Accessibility) {
            return t!("Activa Accesibilidad en Ajustes → Permisos.").into();
        }
        let Ok(app) = self.front() else { return t!("Primero abre la aplicación.").into() };
        let name = named(&app, t!("la app"));
        if self.mine(&app) {
            return t!("Primero abre la aplicación.").into();
        }
        // A browser that is describing its page moves its window in pieces.
        self.0.os.rest();
        match self.0.os.place(&app, place) {
            Ok(()) if place == Place::Minimized => tf!("Minimicé {name}.", name = name),
            Ok(()) => tf!("Ajusté la ventana de {name}.", name = name),
            Err(Stuck::Lost) => tf!("No encuentro una ventana activa de {name}.", name = name),
            Err(Stuck::Minimize) => t!("Esa ventana no permite minimizar.").into(),
            Err(Stuck::Size) => t!("La ventana no admite ese tamaño.").into(),
            Err(Stuck::Move) => t!("No pude mover esa ventana.").into(),
        }
    }
    fn clipboard(&self, input: &Value, chat: &str) -> Done<Vec<Content>> {
        if let Some(text) = input["text"].as_str().filter(|t| !t.is_empty()) {
            return if self.0.os.copy(text) { Ok(say("Copiado.")) } else { Err(format!("{SYSTEM} no dejó copiar.")) };
        }
        match self.0.os.copied() {
            Copied::Secret => Err("Lo copiado es una contraseña y no la leo.".into()),
            Copied::Text(text) if !text.is_empty() => {
                if !self.free(chat) && !self.0.trust.flag("clipboard") {
                    let item = Request {
                        title: t!("¿Leo lo que tienes copiado?").into(),
                        detail: cut(&text, 300).into(),
                        yes: t!("Permitir una vez").into(),
                        keep: Some(Keep::Flag("clipboard".into())),
                        ..Request::default()
                    };
                    if !self.approve(item, chat) {
                        return Err("El usuario no lo permitió.".into());
                    }
                }
                Ok(say(discretion::clean(cut(&text, 8000))))
            }
            _ => Err("No hay texto copiado.".into()),
        }
    }
    pub(crate) fn quit(&self, wanted: &str, chat: &str) -> Done<Vec<Content>> {
        let key = |text: &str| sight::plain(text).join(" ");
        if !self.pass(chat).is_some_and(|p| p.controls) {
            return Err("El usuario pidió no cambiar nada.".into());
        }
        let wanted = key(wanted);
        let app =
            self.0.os.apps().into_iter().find(|a| !wanted.is_empty() && !self.mine(a) && key(&a.name) == wanted).ok_or("Esa app no está abierta.")?;
        self.check_window(&app)?;
        // The app itself asks about what is not saved.
        Ok(say(if self.0.os.quit(&app) { format!("Le pedí a {} que se cierre.", app.name) } else { "No se dejó cerrar.".into() }))
    }

    // Opening things.

    /// An app by the name the user gives it.
    pub fn app(&self, name: &str) -> Option<Installed> {
        let fixed = sight::fold(&(self.0.links.fix)(name));
        let wanted = fixed.trim().trim_end_matches(".app").trim_end_matches(".exe").to_owned();
        if wanted.is_empty() {
            return None;
        }
        if GENERIC.contains(&wanted.as_str())
            && let Some(own) = self.0.os.standard()
        {
            return Some(own);
        }
        // «Claude Desktop» is Claude, and «Chrome» is Google Chrome.
        let settings = if cfg!(windows) { "settings" } else { "system settings" };
        let short = match wanted.as_str() {
            "vscode" | "vs code" => "visual studio code".into(),
            "ajustes" | "ajustes del sistema" | "configuracion del sistema" => settings.into(),
            _ => [" desktop", " app", " de escritorio", " para mac", " para windows"]
                .iter()
                .fold(wanted.clone(), |name, end| name.strip_suffix(end).map(str::to_owned).unwrap_or(name)),
        };
        let all: Vec<(Vec<String>, Installed)> =
            self.0.os.installed().into_iter().map(|a| (a.others.iter().chain([&a.name]).map(|n| sight::fold(n)).collect(), a)).collect();
        let pick = |test: &dyn Fn(&str) -> bool| all.iter().find(|(names, _)| names.iter().any(|n| test(n))).map(|(_, a)| a.clone());
        pick(&|n| n == wanted)
            .or_else(|| pick(&|n| n == short))
            .or_else(|| pick(&|n| n.starts_with(&short)))
            .or_else(|| if short.chars().count() < 4 { None } else { pick(&|n| format!(" {n} ").contains(&format!(" {short} "))) })
    }
    /// A model that says «Safari» when the user only said «el navegador» gets the user's own.
    fn meant(&self, app: Installed) -> Installed {
        let Some(standard) = self.0.os.standard().filter(|s| self.0.os.browser(&app.id) && s.id != app.id) else { return app };
        let heard = format!(" {} ", sight::plain(&(self.0.links.heard)()).join(" "));
        let said = app.others.iter().chain([&app.name]).any(|whole| {
            let short = whole.replace("Google ", "").replace("Microsoft ", "").replace(" Browser", "");
            [whole, &short].iter().any(|n| !n.is_empty() && heard.contains(&format!(" {} ", sight::plain(n).join(" "))))
        });
        if said { app } else { standard }
    }
    /// Opens a page and waits until the browser is in front. The name of the browser.
    fn visit(&self, url: &str, app: Option<Installed>) -> Option<String> {
        let app = app.or_else(|| self.0.os.standard());
        if !self.browser_url(url) || app.as_ref().is_some_and(|a| self.check_app(&a.id).is_err()) || !web::proper(url) || !self.0.os.visit(url, app.as_ref()) {
            return None;
        }
        if let Some(app) = &app {
            self.until(3.0, 0.04, || self.0.os.front().filter(|f| f.id.eq_ignore_ascii_case(&app.id)));
        }
        Some(app.map_or_else(|| "el navegador".into(), |a| a.name))
    }
    /// Opens a site, or what is looked for in it, and says what is there now.
    pub(crate) fn site(&self, site: &str, query: &str, what: &str, browser: Option<Installed>) -> Option<String> {
        let (mut url, mut told) = web::address(site, query, what);
        if !self.browser_url(&url) { return None; }
        if web::site(site).is_some_and(|s| s.name == "YouTube")
            && !query.is_empty()
            && let Some(kind) = [("channel", "el canal"), ("video", "el primer vídeo"), ("playlist", "la primera lista")].iter().find(|k| k.0 == what)
            && let Some(direct) = (self.0.links.fetch)(&url).and_then(|page| web::first(what, &page))
        {
            url = direct;
            told = if what == "channel" { format!("{} «{query}» de YouTube", kind.1) } else { format!("{} de «{query}» en YouTube", kind.1) };
        }
        self.visit(&url, browser).map(|name| format!("Abierto en {name}: {told}."))
    }
    fn search(&self, input: &Value) -> Done<Vec<Content>> {
        let (site, query, what) = (words(input, "site"), words(input, "query"), input["what"].as_str().unwrap_or("results"));
        if site.is_empty() && query.is_empty() {
            return Err("Falta el sitio o lo que hay que buscar.".into());
        }
        let named = Some(words(input, "browser"))
            .filter(|b| !b.is_empty())
            .and_then(|b| self.app(b))
            .map(|a| self.meant(a))
            .filter(|a| self.0.os.browser(&a.id));
        let told = self.site(site, query, what, named).ok_or_else(|| format!("{SYSTEM} no pudo abrir el navegador."))?;
        let next = " Si el usuario quiere uno, púlsalo con click y las palabras de su título, o lee la página con read_page.";
        Ok(say(if query.is_empty() || what != "results" { told } else { told + next }))
    }
    fn link(&self, url: &str, chat: &str) -> Done<Vec<Content>> {
        if !self.browser_url(url) { return Err(t!("El acceso a este sitio está bloqueado en Ajustes.").into()); }
        if !web::proper(url) {
            return Err("Solo abro direcciones http y https.".into());
        }
        let pass = self.pass(chat).ok_or("Esa tarea ya terminó.")?;
        // An address can carry data out. Alone, only in autonomous mode and while nothing private was read, or when nothing fits in it.
        if !(self.free(chat) && pass.controls && !pass.alone && (!pass.outside || web::bare(url))) {
            let item = Request {
                title: t!("¿Abro este enlace?").into(),
                reason: t!("Una dirección puede llevar datos.").into(),
                detail: url.into(),
                yes: t!("Abrir").into(),
                ..Request::default()
            };
            if !self.approve(item, chat) {
                return Err("El usuario no lo permitió.".into());
            }
        }
        if let Some(browser) = self.0.os.standard() { self.check_app(&browser.id)?; }
        if self.browser_url(url) && self.0.os.visit(url, None) { Ok(say("Abierto en el navegador.")) } else { Err(format!("{SYSTEM} no pudo abrirlo.")) }
    }
    fn open_app(&self, name: &str) -> Done<Vec<Content>> {
        let found = self.app(name).ok_or("No encuentro esa app.")?;
        self.check_app(&found.id)?;
        if !self.0.os.launch(&found) {
            return Err(format!("{SYSTEM} no pudo abrirla."));
        }
        let other = self.0.os.standard().filter(|s| self.0.os.browser(&found.id) && s.id != found.id);
        let care = other
            .map_or(String::new(), |s| format!(". Ojo: el navegador predeterminado del usuario es {}. Úsalo, salvo que haya nombrado este.", s.name));
        Ok(say(format!("Abierta: {}{care}", found.name)))
    }
    fn open_item(&self, raw: &Value) -> Done<Vec<Content>> {
        let path = files::file(raw)?;
        if files::runs(&path) {
            self.check_app(if cfg!(windows) { "explorer.exe" } else { "com.apple.finder" })?;
            self.0.os.reveal(&path);
            return Ok(say(format!(
                "Ese archivo ejecuta algo al abrirse, así que solo lo mostré en {}.",
                if cfg!(windows) { "el Explorador" } else { "Finder" }
            )));
        }
        if self.0.os.open(&path) {
            Ok(say(format!("Abierto: {}", path.file_name().unwrap_or_default().to_string_lossy())))
        } else {
            Err(format!("{SYSTEM} no pudo abrirlo."))
        }
    }

    /// One tool of the model, whole: it looks, asks, does it and says what happened.
    pub fn run(&self, chat: &str, tool: &str, input: &Value) -> Done<Vec<Content>> {
        let os = &self.0.os;
        if (tools::SCREEN.contains(&tool) || matches!(tool, "open_app" | "open_link" | "open_item" | "reveal_in_finder" | "open_settings")) && !self.computer().enabled() {
            return Err(t!("El control del ordenador está desactivado en Ajustes.").into());
        }
        if tools::SCREEN.contains(&tool) {
            let pass = self.pass(chat).ok_or("Esa tarea ya terminó.")?;
            if pass.alone && !pass.full {
                return Err("En una automatización no hay nadie delante, así que esa herramienta no se usa.".into());
            }
        } else if self.pass(chat).is_some_and(|p| p.alone && !p.full) {
            return Err("En una automatización no hay nadie delante, así que esa herramienta no se usa.".into());
        }
        if ["read_screen", "read_page", "look_at_screen", "whats_in_front", "clipboard", "screen_help"].contains(&tool) {
            self.touched(chat);
        }
        match tool {
            "screen_help" => self.help(input, chat),
            "remember" => self.0.memory.keep(input["fact"].as_str().unwrap_or("")).map(say),
            "recall" => Ok(say(self.0.memory.list(words(input, "about")))),
            "forget" => Ok(say(self.0.memory.forget(input["fact"].as_str().unwrap_or("")))),
            "look_at_screen" => self.look(chat),
            "read_screen" => self.tree(input, chat),
            "do_steps" => self.steps(input, chat),
            "read_page" => self.read_page(chat),
            "whats_in_front" => Ok(say(self.around()?)),
            "point_at" => self.point(input, chat),
            "click" => self.click(input, chat),
            "type_text" => self.write(input, chat),
            "press_keys" => self.keys(input["keys"].as_str().unwrap_or(""), chat),
            "scroll" => self.scroll(input, chat),
            "window" => {
                self.need(Grant::Accessibility, chat)?;
                let place = match words(input, "action") {
                    "left" => Place::Left,
                    "right" => Place::Right,
                    "maximize" => Place::Full,
                    "center" => Place::Center,
                    "minimize" => Place::Minimized,
                    _ => return Err("Acciones: center, left, maximize, minimize, right".into()),
                };
                Ok(say(self.arrange(place)))
            }
            "clipboard" => self.clipboard(input, chat),
            "quit_app" => self.quit(words(input, "name"), chat),
            "write_on_screen" => {
                let text = words(input, "text");
                if text.is_empty() {
                    return Err("Falta text.".into());
                }
                // On something that can be read on the screen, the pointer goes there with the words.
                if !words(input, "target").is_empty() {
                    return self.point(&json!({"target": input["target"], "note": cut(text, 180)}), chat);
                }
                self.0.pointer.cue(Cue::Write { text: cut(text, 220).into(), seconds: number(&input["seconds"]).unwrap_or(6.0).clamp(2.0, 60.0) });
                Ok(say("Escrito en pantalla."))
            }
            "search_site" => self.search(input),
            "search_files" => files::search(os.as_ref(), input).map(say),
            "open_item" => self.open_item(&input["path"]),
            "reveal_in_finder" => {
                self.check_app(if cfg!(windows) { "explorer.exe" } else { "com.apple.finder" })?;
                let shown = os.reveal(&files::file(&input["path"])?);
                if shown {
                    Ok(say(if cfg!(windows) { "Mostrado en el Explorador." } else { "Mostrado en Finder." }))
                } else {
                    Err(format!("{SYSTEM} no pudo mostrarlo."))
                }
            }
            "open_app" => self.open_app(words(input, "name")),
            "open_settings" => {
                self.check_app(if cfg!(windows) { "systemsettings.exe" } else { "com.apple.systempreferences" })?;
                let pane = sight::fold(input["pane"].as_str().unwrap_or("general"));
                let Some(known) = os.panes().iter().find(|p| p.0 == pane) else {
                    return Err(format!("Paneles: {}", os.panes().iter().map(|p| p.0).collect::<Vec<_>>().join(", ")));
                };
                if os.settings(known.1) { Ok(say("Ajustes abiertos.")) } else { Err(format!("{SYSTEM} no pudo abrir Ajustes.")) }
            }
            "open_link" => self.link(words(input, "url"), chat),
            "disk_usage" => {
                let report = DiskReport::now(os.as_ref())?;
                let told = report.summary();
                (self.0.links.measured)(chat, report);
                Ok(say(told))
            }
            "mac_status" => {
                let mut status = os.status();
                if let Some(apps) = status.get_mut("apps") {
                    *apps = Value::Array(os.apps().into_iter().filter(|a| self.check_app(&a.id).is_ok()).map(|a| Value::String(a.name)).collect());
                }
                Ok(say(status.to_string()))
            }
            "change_setting" => {
                let value = input["value"].as_i64().unwrap_or(-1);
                let level = u8::try_from(value).ok().filter(|v| *v <= 100);
                match words(input, "setting") {
                    "volume" => {
                        let level = level.ok_or("El volumen va de 0 a 100.")?;
                        if os.volume(Some(level), 0) { Ok(say(format!("Volumen: {level} %"))) } else { Err("No pude cambiar el volumen.".into()) }
                    }
                    "mute" => {
                        if os.volume((value > 0).then_some(0), 0) { Ok(say(if value > 0 { "Silenciado." } else { "Con sonido." })) } else { Err("No pude cambiar el sonido.".into()) }
                    }
                    "brightness" => {
                        let level = level.ok_or("El brillo va de 0 a 100.")?;
                        if os.set_brightness(level) { Ok(say(format!("Brillo: {level} %"))) } else { Err("Esta pantalla no deja cambiar el brillo desde aquí.".into()) }
                    }
                    "dark_mode" => {
                        if os.dark_mode(value > 0) { Ok(say(format!("Modo oscuro: {}", value > 0))) } else { Err(format!("{SYSTEM} no dejó cambiarlo. Usa open_settings.")) }
                    }
                    _ => Err("Solo puedo cambiar volume, mute, brightness y dark_mode. Para lo demás usa open_settings.".into()),
                }
            }
            _ => Err("Herramienta desconocida.".into()),
        }
    }
}
const WRITES: [&str; 4] = ["AXTextField", "AXTextArea", "AXSearchField", "AXComboBox"];
/// «El navegador», «internet»: no browser in particular.
pub(crate) const GENERIC: [&str; 13] = [
    "navegador",
    "el navegador",
    "mi navegador",
    "navegador web",
    "navegador predeterminado",
    "navegador por defecto",
    "mi navegador predeterminado",
    "browser",
    "el browser",
    "mi browser",
    "default browser",
    "internet",
    "la web",
];
pub(crate) fn named(app: &App, other: &str) -> String {
    if app.name.is_empty() { other.into() } else { app.name.clone() }
}
pub(crate) fn ending(text: &str, letters: usize) -> &str {
    tail(text, letters)
}
