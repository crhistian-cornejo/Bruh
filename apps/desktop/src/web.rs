//! The browser for the web that is being made: the page, where it is seen and how it is talked to. The models use it before the eyes
//! of the user and only with what this computer serves; the user can also go outside, point at something, comment it and try changes on it.
pub mod bar;
pub mod launch;
pub mod logins;
mod notes;
mod outbox;
#[cfg(feature = "puppet")]
pub mod puppet;
pub mod tools;

use crate::room::Room;
use crate::own::Owned;
use bruh_core::{door::{address, local}, model::id};
use futures::channel::{mpsc, oneshot};
use gpui::{prelude::*, *};
use serde_json::{Value, json};
use std::{sync::{Arc, atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}}, time::Instant};
use wry::{PageLoadEvent, PermissionResponse, WebView, WebViewBuilder};

const EYES: &str = include_str!("web/eyes.js");
const DESIGN: &str = include_str!("web/design.js");
/// The longest thing a page may say: the most a card holds, and little more.
const LOUDEST: usize = 64 << 10;
/// The size it has while nobody has placed it: the panel may stay shut and a model still looks at it.
const DESK: (f32, f32) = (1024.0, 768.0);
/// Pages that stay in memory at once. Of the others only the address and the notes are kept, and they are opened again when looked at.
const AWAKE: usize = 6;

/// What the page tells the window: it went somewhere, it is whole, or what the user does in its design mode.
pub enum Told { Went(String), Whole, Said(Value) }
/// How the card of the design mode is dressed. `key` tells one from another.
pub struct Skin { pub key: String, pub look: Value, pub words: Value, pub still: bool }
/// Before a page goes from sight it returns the keyboard to the window: the system leaves it with nobody, and what is written
/// after gets lost.
pub fn let_go(view: &WebView) { let _ = view.focus_parent(); }

/// The page of one conversation, agent or group (`crate::own`).
pub struct Web {
    /// Tells it from the others in what they say.
    n: u64,
    /// When it was last in front or in use, and whether it was let go to save memory.
    used: Instant, asleep: bool,
    policy: bruh_hands::browser::Browser,
    controlled: Arc<AtomicBool>,
    view: Option<WebView>, tell: mpsc::UnboundedSender<(u64, Told)>, pub address: String, bounds: Option<(Bounds<Pixels>, f32, Option<f32>)>, shown: bool,
    /// The design mode, and whether the page is heard, which lasts a moment more.
    pub error: Option<String>,
    pub designing: bool, hears: Arc<AtomicBool>,
    /// Whether it may go to pages that are not of this computer: only while the user takes it there.
    free: Arc<AtomicBool>, outside: Arc<AtomicBool>,
    /// Begins each message of the design mode, and the page never sees it.
    word: String,
    pub notes: notes::Notes, /** The note to open as soon as its page is whole. */ wanted: Option<u32>,
    /// How wide the user wants to see the page, and what a model asks for while it looks. Without it, all the room there is.
    pub wide: Option<f32>, trial: Option<f32>, scale: f32,
    skin: Option<Skin>,
    /// Whether it was already put in front of the user.
    pub(crate) seen: bool,
    /// The logins the user lent to the models, and the site of outside they are on.
    pub lent: logins::Lent,
}
impl Web {
    pub fn new(policy: bruh_hands::browser::Browser) -> (Owned<Web>, mpsc::UnboundedReceiver<(u64, Told)>) {
        let (tell, told) = mpsc::unbounded();
        (Owned::new(Web::with(policy, tell)), told)
    }
    /// An empty one, for someone else.
    pub fn another(&self) -> Web { Web::with(self.policy.clone(), self.tell.clone()) }
    fn with(policy: bruh_hands::browser::Browser, tell: mpsc::UnboundedSender<(u64, Told)>) -> Web {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Web { n: NEXT.fetch_add(1, Relaxed), used: Instant::now(), asleep: false, policy, controlled: Arc::default(), seen: false, view: None, error: None, tell, address: String::new(), bounds: None, shown: false, designing: false, hears: Arc::default(), free: Arc::default(), outside: Arc::default(), word: id(), notes: Default::default(), wanted: None, wide: None, trial: None, scale: 1.0, skin: None, lent: Default::default() }
    }
    /// Where the user wants to go: a page of this computer, or one of outside by https.
    pub fn open(&mut self, raw: &str, window: &Window) -> Result<(), String> { let url = place(raw)?; self.controlled.store(false, Relaxed); self.lent.put(None); let free = !local(&url); self.go(url, free, window) }
    /// Where a model wants to go: only what this computer serves.
    pub fn open_local(&mut self, raw: &str, window: &Window) -> Result<(), String> {
        let url = address(raw).and_then(|_| place(raw).ok()).filter(|u| local(u)).ok_or(t!("Aquí solo se abren páginas de este equipo, como localhost:3000."))?;
        if !self.policy.allows(&url) { return Err(t!("El acceso a este sitio está bloqueado en Ajustes.").into()); }
        // Blocked by its number, it is not reached by its name.
        if !self.policy.allows(&if raw.contains("://") { raw.trim().to_owned() } else { format!("http://{}", raw.trim()) }) { return Err(t!("El acceso a este sitio está bloqueado en Ajustes.").into()); }
        self.controlled.store(true, Relaxed);
        self.lent.put(None);
        self.go(url, false, window)
    }
    /// A page of outside whose login the user lent to a model: it moves inside that site and nowhere else.
    pub fn open_lent(&mut self, url: String, site: String, window: &Window) -> Result<(), String> {
        if !self.policy.allows(&url) { return Err(t!("El acceso a este sitio está bloqueado en Ajustes.").into()); }
        self.controlled.store(true, Relaxed);
        self.lent.put(Some(site));
        self.go(url, false, window)
    }
    fn go(&mut self, url: String, free: bool, window: &Window) -> Result<(), String> {
        self.free.store(free, Relaxed);
        self.asleep = false;
        if let Some(view) = &self.view { view.load_url(&url).map_err(|e| e.to_string())?; } else {
            let (n, said, loads) = (self.n, self.tell.clone(), self.tell.clone());
            let (free, home, hears) = (self.free.clone(), self.free.clone(), self.hears.clone());
            let (outside, asks, asks_free) = (self.outside.clone(), self.outside.clone(), self.free.clone());
            let (word, lent) = (self.word.clone(), self.lent.site());
            let (controlled, policy) = (self.controlled.clone(), self.policy.clone());
            let view = WebViewBuilder::new().with_url(&url).with_initialization_script(EYES).with_initialization_script(DESIGN.replace("%word%", &word))
                .with_devtools(cfg!(debug_assertions)).with_incognito(true).with_visible(false)
                .with_bounds(wry::Rect { position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(), size: wry::dpi::LogicalSize::new(DESK.0 as f64, DESK.1 as f64).into() })
                // From this computer it does not leave, not even through a link or a redirection of the page. Outside, only by https.
                .with_navigation_handler(move |url| logins::may_go(&url, free.load(Relaxed), lent.lock().unwrap().as_deref()) && (!controlled.load(Relaxed) || policy.allows(&url)))
                .with_on_page_load_handler(move |event, url| {
                    let there = local(&url);
                    if matches!(event, PageLoadEvent::Started) {
                        outside.store(!there && url != "about:blank", Relaxed);
                        if there { home.store(false, Relaxed); }
                    }
                    let _ = loads.unbounded_send((n, if matches!(event, PageLoadEvent::Started) { Told::Went(url) } else { Told::Whole }));
                })
                // A page of outside gets neither the camera, nor the microphone, nor anything else that is asked for.
                .with_permission_handler(move |_| if asks.load(Relaxed) || asks_free.load(Relaxed) { PermissionResponse::Deny } else { PermissionResponse::Allow })
                .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny).with_download_started_handler(|_, _| false)
                .with_ipc_handler(move |m| if hears.load(Relaxed) && let Some(v) = heard(&word, m.body()) { let _ = said.unbounded_send((n, Told::Said(v))); })
                .build_as_child(window).map_err(|e| tf!("No pude abrir el navegador: {why}", why = e))?;
            #[cfg(target_os = "macos")]
            round(&view);
            self.view = Some(view);
            self.shown = false;
        }
        self.error = None;
        self.address = url;
        Ok(())
    }
    pub fn opened(&self) -> bool { self.view.is_some() || self.asleep }
    /// Out of memory. Its address, its notes and what the user allowed in it stay.
    fn sleep(&mut self) {
        let Some(view) = self.view.take() else { return };
        let_go(&view);
        (self.asleep, self.shown, self.bounds, self.designing) = (true, false, None, false);
        self.hears.store(false, Relaxed);
        self.lent.unwrite();
    }
    /// Opens it again where it was. Answers whether it had to.
    pub fn wake(&mut self, window: &Window) -> bool {
        if !self.asleep { return false; }
        if let Err(why) = self.go(self.address.clone(), self.free.load(Relaxed), window) { self.error = Some(why); }
        true
    }
    /// Where it is now, which the page itself may have changed.
    pub fn here(&self) -> String { self.view.as_ref().and_then(|v| v.url().ok()).filter(|u| !u.is_empty()).unwrap_or_else(|| self.address.clone()) }
    pub fn reload(&self) { self.controlled.store(false, Relaxed); if let Some(v) = &self.view { let _ = v.reload(); } }
    pub fn can(&self, forward: bool) -> bool { self.view.as_ref().is_some_and(|v| if forward { v.can_go_forward() } else { v.can_go_back() }.unwrap_or(false)) }
    /// Back or forward, wherever the user was: it was them who went there.
    pub fn step(&self, forward: bool) {
        let Some(v) = &self.view else { return };
        self.controlled.store(false, Relaxed);
        self.free.store(true, Relaxed);
        let _ = if forward { v.go_forward() } else { v.go_back() };
    }
    /// What a model does in the page cannot take it out of this computer.
    pub fn leash(&self) { self.controlled.store(true, Relaxed); self.free.store(false, Relaxed); }
    /// The notes stay: they are of the address, and it may be opened again.
    pub fn close(&mut self) { if let Some(v) = self.view.take() { let_go(&v); } self.error = None; self.asleep = false; self.address.clear(); self.shown = false; self.bounds = None; self.designing = false; self.hears.store(false, Relaxed); self.outside.store(false, Relaxed); self.leash(); self.lent.forget(); }

    // MARK: Where it is seen

    /// Puts the page where the window left room for it, as wide as was asked for: with less room than that, it is seen smaller.
    pub fn place(&mut self, at: Bounds<Pixels>) {
        let Some(view) = &self.view else { return };
        let asked = self.trial.or(self.wide);
        let now = Some((at, crate::zoom::now(), asked));
        if self.bounds != now || !self.shown {
            let (seat, scale) = fit(at, asked);
            let _ = view.zoom((crate::zoom::now() * scale) as f64);
            let _ = view.set_bounds(crate::zoom::rect(seat));
            (self.bounds, self.shown) = (now, true);
            let _ = view.set_visible(true);
            if self.scale != scale { self.scale = scale; self.show(None); }
        }
    }
    pub fn hide(&mut self) { if self.shown { if let Some(v) = &self.view { let_go(v); let _ = v.set_visible(false); } self.shown = false; } }
    /// As wide as a model asks for, while it looks. Out of sight there is no panel to fit in.
    fn try_wide(&mut self, wide: Option<f32>) {
        self.trial = wide;
        if self.shown { if let Some((at, ..)) = self.bounds { self.place(at); } return; }
        let Some(view) = &self.view else { return };
        let (w, h) = wide.map_or(DESK, |w| (w, if w < 600.0 { 844.0 } else { DESK.1.max(w * 0.625) }));
        let _ = view.zoom(1.0);
        let _ = view.set_bounds(wry::Rect { position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(), size: wry::dpi::LogicalSize::new(w as f64, h as f64).into() });
        self.bounds = None;
    }

    // MARK: The design mode

    /// Whether this page has notes to be read on it, with the mode off too.
    fn reads(&self) -> bool { self.notes.pinned(&self.here()) }
    pub fn design(&mut self, on: bool) {
        if self.designing == on || self.view.is_none() { return; }
        self.designing = on;
        if on { self.hears.store(true, Relaxed); }
        self.show(None);
        let Some(view) = &self.view else { return };
        if on { let _ = view.focus(); return; }
        let_go(view);
        // What was half written comes before the answer to this: until then it is still heard.
        if self.reads() { return; }
        let hears = self.hears.clone();
        let _ = view.evaluate_script_with_callback("0", move |_| hears.store(false, Relaxed));
    }
    /// Opens the card of a note, in its page.
    fn point(&mut self, n: u32, window: &Window) -> Result<(), String> {
        let Some(at) = self.notes.get(n).map(|m| m.page.clone()) else { return Ok(()) };
        if self.view.is_none() || notes::page(&self.here()) != at { self.wanted = Some(n); return self.open(&at, window); }
        self.design(true);
        self.show(Some(n));
        if let Some(v) = &self.view { let _ = v.focus(); }
        Ok(())
    }
    /// Says the page all it has to show: whether it is on, how it looks and the notes of its address, whole each time. It goes as
    /// JSON, so nothing of what was written can run.
    pub fn show(&self, open: Option<u32>) {
        let (Some(view), Some(skin)) = (&self.view, &self.skin) else { return };
        // Its signs are heard as long as they are there.
        if self.designing || self.reads() { self.hears.store(true, Relaxed); }
        let all = json!({"on": self.designing, "still": skin.still, "scale": self.scale, "look": skin.look, "words": skin.words, "marks": self.notes.told(&self.here()), "rev": self.notes.rev, "ack": self.notes.heard, "open": open});
        let _ = view.evaluate_script(&format!("window.__bruhDesign?.({}, {all})", json!(self.word)));
    }
    /// The colours and the words of the app. The page is only told when they change.
    pub fn dress(&mut self, skin: Skin) {
        if self.skin.as_ref().is_some_and(|s| s.key == skin.key) { return; }
        self.skin = Some(skin);
        self.show(None);
    }
    /// The page went somewhere: what it said before is of another one.
    fn went(&mut self, url: &str) { self.notes.heard = 0; if url != "about:blank" { self.address = url.into(); } }
    /// The page is whole: it is told again what there is of it.
    fn whole(&mut self) {
        let open = self.wanted.take().filter(|n| self.notes.get(*n).is_some_and(|m| m.page == notes::page(&self.here())));
        if open.is_some() && !self.designing { self.design(true); }
        if self.designing || !self.notes.is_empty() { self.show(open); }
        if open.is_some() && let Some(v) = &self.view { let _ = v.focus(); }
    }
    /// What the card of the page says. Out of the design mode nothing is heard.
    fn said(&mut self, v: &Value) {
        let n = v["n"].as_u64().unwrap_or(0) as u32;
        match v["k"].as_str() {
            Some("save") => { self.notes.save(v); }
            Some("lost") => { let at = self.here(); return self.notes.lost(&at, v); }
            Some("drop") => self.notes.drop(n),
            Some("undo") => self.notes.undo(n, v["prop"].as_str().unwrap_or("")),
            Some("done") => { self.notes.resolve(n, true); }
            Some("off") => return self.design(false),
            Some("moved") => {}
            _ => return,
        }
        self.show(None);
    }
    /// While a picture is taken, what the design mode draws is out of the way.
    fn veil(&self, on: bool) { if let (Some(view), true) = (&self.view, self.designing || self.reads()) { let _ = view.evaluate_script(&format!("window.__bruhDesign?.({}, {{ veil: {on} }})", json!(self.word))); } }

    /// Runs something in the page. What it throws comes back as an error.
    pub fn ask(&self, script: &str) -> oneshot::Receiver<Result<String, String>> {
        let (send, hear) = oneshot::channel();
        let send = std::sync::Mutex::new(Some(send));
        let whole = format!("(() => {{ try {{ return JSON.stringify({{ ok: true, said: String({script}) }}) }} catch (e) {{ return JSON.stringify({{ ok: false, said: String(e?.message || e) }}) }} }})()");
        if let Some(view) = &self.view {
            let _ = view.evaluate_script_with_callback(&whole, move |raw| {
                // The page answers JSON, and each system wraps it once more in its own.
                let mut v: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
                if let Some(inner) = v.as_str() { v = serde_json::from_str(inner).unwrap_or(Value::Null); }
                let said = v["said"].as_str().unwrap_or(t!("La página no contestó.")).to_owned();
                if let Some(send) = send.lock().unwrap().take() { let _ = send.send(if v["ok"] == true { Ok(said) } else { Err(said) }); }
            });
        }
        hear
    }
}
/// Its foot follows the curve of the frame of the window: the page is a view of the system, over all that GPUI draws.
#[cfg(target_os = "macos")]
fn round(view: &WebView) {
    use objc2::{msg_send, runtime::AnyObject};
    use wry::WebViewExtMacOS as _;
    let web = view.webview();
    // What is flipped has its foot at the greatest y.
    // SAFETY: a live view of this thread, and the plain properties of its layer.
    unsafe {
        let _: () = msg_send![&*web, setWantsLayer: true];
        let layer: *mut AnyObject = msg_send![&*web, layer];
        if layer.is_null() { return; }
        let flipped: bool = msg_send![layer, isGeometryFlipped];
        let own: bool = msg_send![&*web, isFlipped];
        let corner: usize = if flipped || own { 1 << 3 } else { 1 << 1 };
        let _: () = msg_send![layer, setCornerRadius: crate::dressing::eased(crate::sides::geometry::SHELL_RADIUS) as f64];
        let _: () = msg_send![layer, setMaskedCorners: corner];
        let _: () = msg_send![layer, setMasksToBounds: true];
    }
}
/// What the user writes as an address: of this computer as always, and outside only by https. «ejemplo.com» is https too.
fn place(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    let bad = || t!("No entiendo esa dirección. Prueba con localhost:3000 o con una https.").to_owned();
    let whole = match address(raw) {
        Some(home) => home,
        None if raw.starts_with("https://") => raw.into(),
        None if raw.contains("://") => return Err(t!("Fuera de este equipo solo se abren direcciones https.").into()),
        None if raw.contains(char::is_whitespace) => return Err(bad()),
        None => format!("https://{raw}"),
    };
    // Written as the system takes it: it falls with one that is not well made.
    let url = url::Url::parse(&whole).ok().filter(|u| u.username().is_empty() && u.password().is_none()).ok_or_else(bad)?;
    let there = local(url.as_str()) || url.scheme() == "https" && url.host_str().is_some_and(|h| h.contains('.') || h.starts_with('['));
    if there { Ok(url.into()) } else { Err(bad()) }
}
/// Whether the page may go there. `free`: the user took it outside. What a page carries inside is not another place.
fn may_go(url: &str, free: bool) -> bool { url == "about:blank" || local(url) || free && ["https://", "about:", "blob:", "data:"].iter().any(|s| url.starts_with(s)) }
/// What a page says, when it is the design mode who says it and it is not too much.
fn heard(word: &str, body: &str) -> Option<Value> { if body.len() > LOUDEST { return None; } serde_json::from_str::<Value>(body.strip_prefix(word)?).ok().filter(|v| v["k"].is_string()) }
/// Where a page that wide goes in that room, in the middle, and how much smaller it is seen when it does not fit.
fn fit(room: Bounds<Pixels>, wide: Option<f32>) -> (Bounds<Pixels>, f32) {
    let Some(wide) = wide else { return (room, 1.0) };
    let there = f32::from(room.size.width).max(1.0);
    let scale = (there / wide).min(1.0);
    let w = px((wide * scale).round().min(there));
    (Bounds::new(point(room.origin.x + ((room.size.width - w) / 2.0).round(), room.origin.y), size(w, room.size.height)), scale)
}
/// The room the page takes. The window tells it where it is each time it draws.
pub fn hole(place: impl Fn(Bounds<Pixels>, &mut App) + 'static) -> impl IntoElement { canvas(move |b, _, cx| place(b, cx), |_, _, _, _| {}).size_full() }

/// Another one comes to the front, with its own page. The one before goes on out of sight, for the model that uses it.
pub fn turn(room: &mut Room, who: &str) {
    room.web.hide();
    room.web.used = Instant::now();
    room.web.turn(who, Web::another);
    room.web.used = Instant::now();
    rest(room);
}
/// The pages nobody has used for longest go out of memory, but never the one of who is at work.
pub fn rest(room: &mut Room) {
    let awake: Vec<(String, Instant)> = room.web.others().filter(|(_, w)| w.view.is_some()).map(|(who, w)| (who.clone(), w.used)).collect();
    let mut idle: Vec<_> = room.desk.read(|s| awake.iter().filter(|(who, _)| !s.live.contains_key(who) && !s.crew.live.keys().any(|a| crate::own::of_agent(bruh_core::crew::owner(a)) == *who)).cloned().collect());
    idle.sort_by_key(|(_, used)| *used);
    let over = (awake.len() + usize::from(room.web.view.is_some())).saturating_sub(AWAKE);
    for (who, _) in idle.into_iter().take(over) { room.web.of_mut(&who, Web::another).sleep(); }
}
impl Room {
    /// The page of the conversation a model works for, if it has one.
    pub(crate) fn page_of(&self, chat: &str) -> Option<&Web> { self.web.of(&self.whose_tools(chat)) }
    /// The same one to use it, made if it was not there.
    pub(crate) fn web_of(&mut self, chat: &str) -> &mut Web {
        self.settle_own();
        let who = self.whose_tools(chat);
        let web = self.web.of_mut(&who, Web::another);
        web.used = Instant::now();
        web
    }
}

/// The address in the field is the one of the page in front.
pub fn address_of_front(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let at = room.web.address.clone();
    room.fields.address.update(cx, |f, cx| if f.value().as_ref() != at { f.set_value(at, window, cx) });
}
/// The news of a page, one by one. The ones out of sight only keep theirs.
pub fn told(room: &mut Room, n: u64, what: Told, window: &mut Window, cx: &mut Context<Room>) {
    let front = room.web.n == n;
    let Some(web) = room.web.all_mut().find(|w| w.n == n) else { return };
    match what {
        Told::Went(url) => web.went(&url),
        Told::Whole => web.whole(),
        Told::Said(v) => {
            web.said(&v);
            // It goes to the field of the conversation it is beside.
            if v["k"] == "chat" { if front { outbox::add(room, &v, window, cx); } return; }
            let opened = (v["k"] == "open").then(|| web.point(v["n"].as_u64().unwrap_or(0) as u32, window));
            // A page that draws itself changes its address without loading anything.
            let moved = v["k"] == "moved";
            if moved { web.address = web.here(); }
            if let Some(done) = opened { room.say(done, cx); }
            if !moved { return cx.notify(); }
        }
    }
    if !front { return; }
    address_of_front(room, window, cx);
    cx.notify();
}

#[cfg(test)]
mod tests {
    // Not all of it: GPUI has a `test` of its own.
    use super::{Bounds, LOUDEST, fit, heard, may_go, place, point, px, size};
    #[test]
    fn the_user_goes_to_this_computer_or_outside_by_https() {
        for (raw, url) in [("3000", "http://localhost:3000/"), ("localhost:5173/a b", "http://localhost:5173/a%20b"), ("https://example.com/a?b=1", "https://example.com/a?b=1"), ("example.com", "https://example.com/"), (" https://ñandú.pe ", "https://xn--and-6ma2c.pe/")] {
            assert_eq!(place(raw).as_deref(), Ok(url), "{raw}");
        }
        for bad in ["", "hola", "hola mundo.com", "http://example.com", "file:///etc/passwd", "javascript:alert(1)", "https://yo@example.com", "https://localhost@evil.com", "data:text/html,x", "https://"] { assert!(place(bad).is_err(), "{bad}"); }
    }
    #[test]
    fn a_page_of_here_never_takes_it_outside() {
        for (url, home, free) in [("http://localhost:3000/", true, true), ("https://example.com/", false, true), ("http://example.com/", false, false), ("file:///etc/passwd", false, false), ("about:srcdoc", false, true), ("about:blank", true, true), ("tel:1", false, false)] {
            assert_eq!((may_go(url, false), may_go(url, true)), (home, free), "{url}");
        }
    }
    #[test]
    fn only_the_design_mode_is_heard_and_not_for_long() {
        assert_eq!(heard("abc", r#"abc{"k":"off"}"#).unwrap()["k"], "off");
        for bad in [r#"{"k":"off"}"#, r#"abd{"k":"off"}"#, "abc", "abc[]", r#"abc{"n":1}"#, "abcno"] { assert!(heard("abc", bad).is_none(), "{bad}"); }
        assert!(heard("abc", &format!(r#"abc{{"k":"save","comment":"{}"}}"#, "x".repeat(LOUDEST))).is_none());
    }
    #[test]
    fn a_page_wider_than_its_room_is_seen_smaller_and_a_phone_in_the_middle() {
        let room = Bounds::new(point(px(100.0), px(50.0)), size(px(560.0), px(700.0)));
        let (at, scale) = fit(room, Some(390.0));
        assert_eq!((f32::from(at.origin.x), f32::from(at.size.width), scale), (185.0, 390.0, 1.0));
        let (at, scale) = fit(room, Some(820.0));
        assert!(f32::from(at.size.width) == 560.0 && (scale - 560.0 / 820.0).abs() < 1e-6 && at.origin.x == room.origin.x);
        assert_eq!(fit(room, None), (room, 1.0));
    }
}
