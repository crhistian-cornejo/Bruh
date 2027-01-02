//! The phone. It sees the same conversations as the window, and what it asks goes through here to the desk.
use crate::{crew::model_name, sides::marks::Marks, speech::{Quote, replies::brief}};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use bruh_core::{catalog, crew::{self, ASKS}, desk::{Desk, New, Status}, files, model::{Answer, Approval, Changes, Client, Engine, Item, Step}, quick::QuickKind, reply, review::{self, Kind}, snapshot::Album, store, todo::Stage};
use bruh_system::{chime::Timbre, secrets::Secrets};
use bruh_link::{Desk as Door, Host, Identity, Invitation, Options, Page, State, Update, words::{self, Device}};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashMap, path::Path, sync::{Arc, Mutex, Weak, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};
mod door;
mod github;
mod runs;
mod key;
mod strides;
mod told;
#[cfg(test)]
mod tests;
use told::*;
use door::*;
pub use key::keychain;

/// The newest messages of a conversation that travel.
const SHOWN: usize = 60;
/// The most an icon of an installed app may weigh to be sent to the phone.
const ICON: usize = 96 * 1024;
/// What travels of the changes of an answer and of its pictures.
const FILES_CHANGED: usize = 300;
const ROWS: usize = 2000;
const PATCH: usize = 200_000;
const PICTURES: usize = 8;
const PICTURE: u64 = 8 * 1024 * 1024;
/// The pictures an agent saw that travel with its answer, the last ones, and the most one may weigh to be read.
const SIGHTS: usize = 40;
const SIGHT: u64 = 24 * 1024 * 1024;
/// The longest side of one too heavy to travel as it is.
const SIDE: u32 = 4096;
/// Seconds without a key or a movement after which nobody is taken to be at the computer.
const AWAY: f64 = 180.0;
/// What travels of the work of an answer: its last steps, up to this many characters between all of them.
const STEPS: usize = 80;
const SAID: usize = 240_000;
const DETAIL: usize = 4_000;
/// The files of a conversation that are listed, and the most one may weigh to be sent.
const MADE: usize = 40;
const ATTACHMENTS: usize = 12;
const FILE: u64 = 24 * 1024 * 1024;
/// The conversations put away that travel, the last ones first.
const STORED: usize = 200;
/// The files «@» offers at a time.
const FILES: usize = 40;
/// The tasks of an agent whose tokens travel: the bars the card of the window draws.
const TASKS: usize = 16;

/// What it remembers between one day and the next. The file is only of this user, and has the key only while the keychain does not (`key.rs`).
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct Kept { on: bool, identity: Option<Identity>, devices: Vec<Device>, /** The server of the user's own that joins both ends from different networks. */ relay: String }
#[derive(Default)]
struct KeptState {
    data: Kept,
    /// The key once it has been read, wherever it is kept.
    identity: Option<Identity>,
    /// The keychain no longer has the key, and the user knows.
    lost: bool,
    /// Incremented whenever a new `Host` starts or stops so lingering callbacks from an older host are ignored.
    generation: u64,
    /// Highest device revision persisted for the current `generation`; out-of-order `seen` updates are ignored.
    revision: u64,
}
pub struct Remote { desk: Arc<Desk>, kept: Mutex<KeptState>, /// Serializes writes to `movil.json` so concurrent updates never race or clobber the temp file.
    saving: Mutex<()>, pub host: Mutex<Option<Host>>, rung: Arc<Bell>, pub code: Mutex<Option<Invitation>>, name: String,
    /// The name of each subscription, which only the window reads from its client.
    /// The subscription of each one, and its limits that count only for some models.
    plans: Mutex<HashMap<Client, (String, Vec<(String, f64, f64)>)>>,
    /// A phone has just been paired: the window says so with its sound.
    pub joined: AtomicBool,
    /// The last one paired, until the user says whether it may approve.
    fresh: Mutex<Option<String>>,
    /// A pending one-click link recovery, renewal or elevation prompt surfaced over the composer and in Settings.
    prompt: Mutex<Option<LinkPrompt>>,
    /// Where the key is kept, if not in the file.
    secrets: Option<Arc<dyn Secrets>>,
    /// Turning it on may wait for the keychain, and so for the user: one at a time, and the last thing that was wanted.
    turning: Mutex<()>,
    wished: AtomicBool,
    /// What went wrong, and whether the window has still to say it.
    trouble: Mutex<Option<String>>,
    untold: AtomicBool,
    /// The window shows every step of the work and not only what is seen, and so does the phone.
    whole: AtomicBool,
    /// What the window keeps of the list, and of its backdrop: the phone shows «Hechas» and the colours by them.
    marks: Mutex<Marks>,
    theme: Mutex<Option<words::Theme>>,
    tune: Mutex<Option<words::Tune>>,
    /// Who is at work, as the notch tells it.
    round: Mutex<Option<words::Round>>,
    github: github::Feed,
    /// Told what the phone does with a conversation that the window keeps in its marks.
    deeds: Mutex<Option<Box<dyn Fn(Deed) + Send>>>,
    /// The last words of each conversation that came from a phone.
    said: Mutex<HashMap<String, String>>,
    place: Whereabouts,
    /// The simulator of this computer, to pair its app with a click.
    pub simulator: Simulator }

/// The song as the phone takes it.
pub fn tune_of(view: &bruh_system::music::View, tempo: f32) -> Option<words::Tune> {
    let song = view.song.as_ref().filter(|s| !s.title.is_empty())?;
    let hex = |t: bruh_system::music::Tone| [t.r, t.g, t.b].iter().fold(0, |all, c| all << 8 | (c.clamp(0.0, 1.0) * 255.0).round() as u32);
    let tones = view.tones.unwrap_or(bruh_system::music::Pair::PLAIN);
    Some(words::Tune {
        title: song.title.chars().take(120).collect(), artist: song.artist.chars().take(120).collect(), playing: song.playing,
        began: if song.playing { bruh_core::model::now() - song.time() } else { 0.0 }, at: if song.playing { 0.0 } else { song.position },
        duration: song.duration, tempo: tempo.round() as u32, colors: [hex(tones.vivid), hex(tones.average)],
    })
}
/// A pending one-click action for the user's phone link, shown over the composer and in Settings → Acceso remoto.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkPrompt {
    /// Remote access is off or no phone is paired yet.
    Enable { reason: Option<String> },
    /// A paired phone's lease expired and can be renewed in one click without re-pairing.
    Renew { id: String, name: String, days: u32, reason: Option<String> },
    /// A paired phone (newly paired, asked from the phone, or asked by an agent) requests higher access.
    Elevate { id: String, name: String, want: words::Access, reason: Option<String> },
}

/// What the phone did with a conversation. Opening it counts as using it, as opening it here does.
#[derive(Clone, Debug, PartialEq)]
pub enum Deed { Used(String), Closed(String, bool), Gone(String) }

/// A point and the meters around it.
type Point = (f64, f64, f64);
/// Where the phone of the user is, asked for when a task needs it and forgotten soon.
#[derive(Default)]
struct Whereabouts { turn: Mutex<()>, asked: Mutex<Option<(words::Locate, std::sync::mpsc::Sender<Option<Point>>)>>, known: Mutex<Option<(Instant, Point)>> }
/// How long the phone has to say it, with the question of its system in between, and how long that is good for.
const ANSWERS: Duration = Duration::from_secs(40);
const FRESH: Duration = Duration::from_secs(180);

/// Rung with every change of the desk.
#[derive(Default)]
struct Bell(Mutex<bool>, std::sync::Condvar);
impl Bell {
    fn ring(&self) { *self.0.lock().unwrap() = true; self.1.notify_one(); }
    fn wait(&self) { let mut rung = self.1.wait_while(self.0.lock().unwrap(), |rung| !*rung).unwrap(); *rung = false; }
}
impl Drop for Remote { fn drop(&mut self) { self.rung.ring(); } }
impl Remote {
    pub fn new(desk: Arc<Desk>, name: String, secrets: Option<Arc<dyn Secrets>>) -> Arc<Remote> {
        let me = Self::asleep(desk, name, secrets);
        let one = me.clone();
        std::thread::spawn(move || one.wake());
        me
    }
    /// Without what it does by itself at the start.
    fn asleep(desk: Arc<Desk>, name: String, secrets: Option<Arc<dyn Secrets>>) -> Arc<Remote> {
        let kept: Kept = store::load(&desk.home.join("movil.json")).unwrap_or_default();
        let on = kept.on;
        let me = Arc::new(Remote { desk: desk.clone(), kept: Mutex::new(KeptState { data: kept, ..KeptState::default() }), saving: Mutex::default(), host: Mutex::default(), rung: Arc::default(), code: Mutex::default(), name, plans: Mutex::default(), joined: AtomicBool::default(), fresh: Mutex::default(), prompt: Mutex::default(), secrets, turning: Mutex::default(), wished: AtomicBool::new(on), trouble: Mutex::default(), untold: AtomicBool::default(), whole: AtomicBool::default(), said: Mutex::default(), place: Whereabouts::default(), marks: Mutex::new(Marks::read(&desk.home.join("barra.json"))), theme: Mutex::default(), tune: Mutex::default(), round: Mutex::default(), github: github::Feed::default(), deeds: Mutex::default(), simulator: Simulator::default() });
        let weak = Arc::downgrade(&me);
        desk.listen(move || if let Some(me) = weak.upgrade() { me.rung.ring() });
        let weak = Arc::downgrade(&me);
        let changed = me.rung.clone();
        me.github.listen(move || changed.ring());
        let rung = me.rung.clone();
        // It sleeps until something changes: with no phone around it costs nothing.
        std::thread::spawn(move || loop {
            rung.wait();
            let Some(me) = weak.upgrade() else { return };
            me.tell();
            drop(me);
            std::thread::sleep(Duration::from_millis(200));
        });
        me
    }
    pub fn on(&self) -> bool { self.host.lock().unwrap().is_some() }
    /// Whether any paired phone is actively watching state or an open conversation.
    pub fn watching(&self) -> bool {
        self.host.lock().unwrap().as_ref().is_some_and(|h| {
            let (list, open) = h.watching();
            list || !open.is_empty()
        })
    }
    /// At once. The key may have to come from the keychain: from the window, `wish` and `settle`, unless it is on already.
    pub fn turn(self: &Arc<Self>, on: bool) -> Result<(), String> {
        let _one = self.turning.lock().unwrap();
        self.wish(on);
        self.flip(on).inspect_err(|_| self.wish(self.on()))
    }
    /// Starts the host explicitly on `port` (0 for default) and optional `relay` without reading process env vars.
    /// Used by headless `bruh-native dock` and isolated multi-machine tests.
    pub fn turn_at(self: &Arc<Self>, port: u16, relay: Option<String>) -> Result<(), String> {
        let _one = self.turning.lock().unwrap();
        self.wish(true);
        let old = self.host.lock().unwrap().take();
        if let Some(old) = old { old.stop(); }
        *self.code.lock().unwrap() = None;
        let generation = {
            let mut state = self.kept.lock().unwrap();
            state.generation += 1;
            state.revision = 0;
            if let Some(ref r) = relay {
                state.data.relay = r.clone();
            }
            state.generation
        };
        let identity = self.identity().inspect_err(|_| self.wish(false))?;
        let devices = self.kept.lock().unwrap().data.devices.clone();
        let effective_relay = relay.or_else(|| Some(self.relay()).filter(|r| !r.is_empty()));
        let host = Host::start(identity, devices, Options { name: self.name.clone(), port, relay: effective_relay, ..Options::default() }, Arc::new(Behind { remote: Arc::downgrade(self), generation })).inspect_err(|_| self.wish(false))?;
        *self.host.lock().unwrap() = Some(host);
        self.rung.ring();
        let guard = self.saving.lock().unwrap();
        let snapshot = {
            let mut state = self.kept.lock().unwrap();
            state.data.on = true;
            state.data.clone()
        };
        self.save_locked(&guard, &snapshot)
    }
    fn flip(self: &Arc<Self>, on: bool) -> Result<(), String> {
        // Stopped apart: the host may be waiting for an answer of this same desk.
        let old = self.host.lock().unwrap().take();
        if let Some(old) = old { old.stop(); }
        *self.code.lock().unwrap() = None;
        let generation = {
            let mut state = self.kept.lock().unwrap();
            state.generation += 1;
            state.revision = 0;
            state.generation
        };
        if on {
            let identity = self.identity()?;
            let devices = self.kept.lock().unwrap().data.devices.clone();
            // Another port only for a second copy beside the one in use, as when one is tried out.
            let port = std::env::var("BRUH_LINK_PORT").ok().and_then(|port| port.parse().ok()).unwrap_or(0);
            let relay = Some(self.relay()).filter(|r| !r.is_empty());
            let host = Host::start(identity, devices, Options { name: self.name.clone(), port, relay, ..Options::default() }, Arc::new(Behind { remote: Arc::downgrade(self), generation }))?;
            *self.host.lock().unwrap() = Some(host);
            self.rung.ring();
        }
        let guard = self.saving.lock().unwrap();
        let snapshot = {
            let mut state = self.kept.lock().unwrap();
            state.data.on = on;
            state.data.clone()
        };
        self.save_locked(&guard, &snapshot)
    }
    pub fn relay(&self) -> String { self.kept.lock().unwrap().data.relay.clone() }
    /// Whether a phone far away would get here now, when there is a relay.
    pub fn relayed(&self) -> Option<bool> { self.host.lock().unwrap().as_ref().and_then(Host::afar) }
    /// The name of its room, for the list of the relay.
    pub fn room(&self) -> Option<String> { self.kept.lock().unwrap().identity.as_ref().and_then(|i| bruh_link::relay::room(i).ok()) }
    /// Empty, it is taken out. One that is not good leaves things as they were.
    pub fn set_relay(self: &Arc<Self>, text: &str) -> Result<(), String> {
        let text = bruh_link::relay::clean(text)?;
        let old = std::mem::replace(&mut self.kept.lock().unwrap().data.relay, text);
        if !self.on() { return self.keep(); }
        self.turn(true).inspect_err(|_| {
            self.kept.lock().unwrap().data.relay = old;
            if let Err(why) = self.turn(true) { eprintln!("bruh: no pude restaurar el relevo anterior: {why}"); }
        })
    }
    pub fn plan(&self, client: Client, name: &str, apart: Vec<(String, f64, f64)>) {
        {
            let mut plans = self.plans.lock().unwrap();
            let kept = plans.entry(client).or_default();
            // A reading without the name does not forget it.
            let new = (if name.is_empty() { kept.0.clone() } else { name.to_owned() }, apart);
            if *kept == new { return; }
            *kept = new;
        }
        self.rung.ring();
    }
    /// Only a change is told: the window passes these at every change of its own.
    pub fn marks(&self, marks: &Marks) {
        { let mut kept = self.marks.lock().unwrap(); if *kept == *marks { return; } *kept = marks.clone(); }
        self.rung.ring();
    }
    /// Whether the whole process is shown.
    pub fn whole(&self, on: bool) { if self.whole.swap(on, Ordering::Relaxed) != on { self.rung.ring(); } }
    pub fn theme(&self, theme: Option<words::Theme>) {
        if std::mem::replace(&mut *self.theme.lock().unwrap(), theme) != theme { self.rung.ring(); }
    }
    /// What plays, at every beat of the window; the phone is told when the song changes, stops or jumps.
    pub fn tune(&self, tune: Option<words::Tune>) {
        { let mut kept = self.tune.lock().unwrap(); if match (&*kept, &tune) { (None, None) => true, (Some(a), Some(b)) => a.like(b), _ => false } { return; } *kept = tune; }
        self.rung.ring();
    }
    /// Who is at work. The window passes it at every change of its own, and the phone hears only of what it would draw.
    pub fn round(&self, round: Option<words::Round>) {
        if std::mem::replace(&mut *self.round.lock().unwrap(), round.clone()) != round { self.rung.ring(); }
    }
    pub fn on_deed(&self, told: impl Fn(Deed) + Send + 'static) { *self.deeds.lock().unwrap() = Some(Box::new(told)); }
    fn did(&self, deed: Deed) { if let Some(told) = &*self.deeds.lock().unwrap() { told(deed); } }
    /// Something that changes by itself changed, as a conversation whose hour ended.
    pub fn stir(&self) { self.rung.ring(); }
    fn save_locked(&self, _guard: &std::sync::MutexGuard<'_, ()>, snapshot: &Kept) -> Result<(), String> {
        store::keep(&self.desk.home.join("movil.json"), snapshot)
    }
    fn keep(&self) -> Result<(), String> {
        let guard = self.saving.lock().unwrap();
        let snapshot = self.kept.lock().unwrap().data.clone();
        self.save_locked(&guard, &snapshot)
    }
    /// Persists a device list update from the host only when its generation matches and its revision is strictly newer.
    fn apply_devices(&self, generation: u64, revision: u64, devices: &[Device]) -> Result<(), String> {
        let guard = self.saving.lock().unwrap();
        let snapshot = {
            let state = self.kept.lock().unwrap();
            if generation != state.generation || revision <= state.revision {
                return Ok(());
            }
            let mut next = state.data.clone();
            next.devices = devices.to_vec();
            next
        };
        self.save_locked(&guard, &snapshot)?;
        {
            let mut state = self.kept.lock().unwrap();
            if generation != state.generation || revision <= state.revision {
                return Ok(());
            }
            if state.data.devices.len() < devices.len() {
                self.joined.store(true, Ordering::Relaxed);
                *self.code.lock().unwrap() = None;
                *self.fresh.lock().unwrap() = devices.last().map(|d| d.id.clone());
            }
            state.revision = revision;
            state.data.devices = devices.to_vec();
        }
        self.desk.prefer(|_| {});
        Ok(())
    }
    pub fn invite(&self) -> Result<(), String> {
        let code = self.host.lock().unwrap().as_ref().ok_or(t!("Enciende primero el acceso desde el teléfono."))?.invite()?;
        *self.code.lock().unwrap() = Some(code);
        Ok(())
    }
    /// Turns the access on if it was off and opens an invitation in the app of the simulator, which pairs with it. It waits
    /// for `simctl`, so it is not to be called from the thread that draws.
    pub fn pair_simulator(self: &Arc<Self>) -> Result<(), String> {
        if !self.on() { self.turn(true)?; }
        let code = self.host.lock().unwrap().as_ref().ok_or(t!("No se pudo encender el acceso."))?.invite_here()?;
        *self.code.lock().unwrap() = None;
        let sent = bruh_core::process::order("xcrun").args(["simctl", "openurl", "booted", &code.code]).output();
        match sent {
            Ok(done) if done.status.success() => Ok(()),
            _ => Err(t!("El simulador no abrió el enlace. ¿Está Bruh instalado en él?").into()),
        }
    }
    /// The code goes off the screen as soon as it is of no use.
    pub fn tidy(&self) { let mut c = self.code.lock().unwrap(); if c.as_ref().is_some_and(|c| c.until <= bruh_link::now()) { *c = None; } }
    /// Each phone, and whether it is here now.
    pub fn devices(&self) -> Vec<(Device, bool)> { let host = self.host.lock().unwrap(); match &*host { Some(h) => h.devices().into_iter().map(|d| { let here = h.connected(&d.id); (d, here) }).collect(), None => self.kept.lock().unwrap().data.devices.iter().map(|d| (d.clone(), false)).collect() } }
    /// The phone just paired that may not approve yet. It is no longer offered once its access is chosen, here or in its row.
    pub fn offered(&self) -> Option<Device> {
        let id = self.fresh.lock().unwrap().clone()?;
        self.devices().into_iter().map(|(d, _)| d).find(|d| d.id == id && d.access == words::Access::Write)
    }
    pub fn answer_offer(&self, id: &str, yes: bool) -> Result<(), String> {
        if yes { self.limit(id, |d| d.access = words::Access::All)?; }
        self.fresh.lock().unwrap().take_if(|known| known == id);
        Ok(())
    }
    /// Overall traffic-light health across paired devices when remote access is on.
    pub fn health(&self) -> Option<words::Health> {
        if !self.on() { return None; }
        let now = bruh_link::now();
        let all: Vec<_> = self.devices().into_iter().map(|(d, here)| d.health(here, now)).collect();
        if all.is_empty() { return None; }
        for worst in [words::Health::Expired, words::Health::Expiring, words::Health::Online] {
            if all.contains(&worst) { return Some(worst); }
        }
        Some(words::Health::Idle)
    }
    /// Renews a device's lease in one click, reusing its configured window (or 7 days if it was permanent).
    pub fn renew(&self, id: &str, fallback_days: u32) -> Result<(), String> {
        self.limit(id, |d| {
            let days = if d.days > 0 { d.days } else if fallback_days > 0 { fallback_days } else { 7 };
            d.lend(days);
        })
    }
    /// Pending one-click prompt for the phone link (explicit recovery/elevation/pairing request, or a phone just paired).
    pub fn prompt(&self) -> Option<LinkPrompt> {
        let now = bruh_link::now();
        let devices = self.devices();
        let current = self.prompt.lock().unwrap().clone();
        if let Some(prompt) = current {
            let still_valid = match &prompt {
                LinkPrompt::Enable { .. } => !self.on() || devices.is_empty(),
                LinkPrompt::Renew { id, .. } => devices.iter().any(|(d, _)| d.id == *id && d.over(now)),
                LinkPrompt::Elevate { id, want, .. } => devices.iter().any(|(d, _)| d.id == *id && !d.over(now) && d.access < *want),
            };
            if still_valid { return Some(prompt); }
            *self.prompt.lock().unwrap() = None;
        }
        self.offered().map(|d| LinkPrompt::Elevate { id: d.id, name: d.name, want: words::Access::All, reason: None })
    }
    /// Applies or dismisses the current `LinkPrompt`. Returns `Ok(true)` when Settings → Acceso remoto should open (pairing).
    pub fn answer_prompt(self: &Arc<Self>, yes: bool) -> Result<bool, String> {
        let Some(prompt) = self.prompt() else { return Ok(false) };
        if !yes {
            *self.prompt.lock().unwrap() = None;
            if let LinkPrompt::Elevate { id, .. } = prompt {
                self.fresh.lock().unwrap().take_if(|known| known == &id);
            }
            return Ok(false);
        }
        match prompt {
            LinkPrompt::Enable { .. } => {
                if !self.on() { self.turn(true)?; }
                self.invite()?;
                *self.prompt.lock().unwrap() = None;
                Ok(true)
            }
            LinkPrompt::Renew { id, days, .. } => {
                self.renew(&id, days)?;
                *self.prompt.lock().unwrap() = None;
                Ok(false)
            }
            LinkPrompt::Elevate { id, want, .. } => {
                self.limit(&id, |d| d.access = want)?;
                *self.prompt.lock().unwrap() = None;
                self.fresh.lock().unwrap().take_if(|known| known == &id);
                Ok(false)
            }
        }
    }
    /// Records a paired phone's request to renew an expired lease or raise its access level, never granting automatically.
    pub(super) fn request_from_phone(&self, device: &Device, want: words::Access, reason: &str) {
        let reason = (!reason.trim().is_empty()).then(|| reason.trim().to_owned());
        let next = if device.over(bruh_link::now()) {
            Some(LinkPrompt::Renew { id: device.id.clone(), name: device.name.clone(), days: device.days, reason })
        } else if device.access < want {
            Some(LinkPrompt::Elevate { id: device.id.clone(), name: device.name.clone(), want, reason })
        } else {
            None
        };
        if let Some(prompt) = next {
            *self.prompt.lock().unwrap() = Some(prompt);
            self.desk.prefer(|_| {});
        }
    }
    /// Evaluates the phone link for an agent tool (`request_phone_link`) and optionally surfaces a one-click recovery card.
    pub fn check_for_agent(&self, want: words::Access, reason: Option<String>, show_card: bool) -> Value {
        let now = bruh_link::now();
        let devices = self.devices();
        let on = self.on();
        if !on || devices.is_empty() {
            if show_card {
                *self.prompt.lock().unwrap() = Some(LinkPrompt::Enable { reason });
                self.desk.prefer(|_| {});
            }
            return json!({
                "status": "link_missing",
                "on": on,
                "devices": devices.len(),
                "card_shown": show_card,
                "message": if show_card {
                    "No hay un teléfono vinculado activo. El usuario ya ve una tarjeta de un clic para activar el acceso remoto y mostrar el código."
                } else {
                    "No hay un teléfono vinculado activo."
                }
            });
        }
        let valid: Vec<_> = devices.iter().filter(|(d, _)| !d.over(now)).collect();
        let enough: Vec<_> = valid.iter().filter(|(d, _)| d.access >= want).collect();
        if !enough.is_empty() {
            let connected = enough.iter().any(|(_, here)| *here);
            let list: Vec<_> = enough.iter().map(|(d, here)| json!({
                "name": d.name,
                "access": d.access.key(),
                "health": d.health(*here, now),
                "connected": here,
            })).collect();
            return json!({
                "status": "ok",
                "connected": connected,
                "devices": list,
            });
        }
        if let Some((best, _)) = valid.iter().max_by_key(|(d, here)| (*here, d.access, d.seen)) {
            if show_card {
                *self.prompt.lock().unwrap() = Some(LinkPrompt::Elevate { id: best.id.clone(), name: best.name.clone(), want, reason });
                self.desk.prefer(|_| {});
            }
            return json!({
                "status": "link_access",
                "device": best.name,
                "current": best.access.key(),
                "needed": want.key(),
                "card_shown": show_card,
                "message": if show_card {
                    "El teléfono está vinculado pero necesita un nivel de acceso mayor. El usuario ya ve una tarjeta de un clic con el aviso de alcance para decidir."
                } else {
                    "El teléfono está vinculado pero no tiene el nivel de acceso necesario."
                }
            });
        }
        let (best, _) = devices.iter().max_by_key(|(d, _)| d.seen).expect("non-empty devices");
        if show_card {
            *self.prompt.lock().unwrap() = Some(LinkPrompt::Renew { id: best.id.clone(), name: best.name.clone(), days: best.days, reason });
            self.desk.prefer(|_| {});
        }
        json!({
            "status": "link_expired",
            "device": best.name,
            "card_shown": show_card,
            "message": if show_card {
                "El acceso del teléfono caducó. El usuario ya ve una tarjeta de un clic para renovarlo sin volver a emparejar."
            } else {
                "El acceso del teléfono caducó."
            }
        })
    }
    pub fn remove(&self, id: &str) -> Result<(), String> {
        let host = self.host.lock().unwrap();
        if let Some(h) = &*host { return h.remove(id); }
        let guard = self.saving.lock().unwrap();
        let mut snapshot = self.kept.lock().unwrap().data.clone();
        snapshot.devices.retain(|d| d.id != id);
        self.save_locked(&guard, &snapshot)?;
        self.kept.lock().unwrap().data.devices = snapshot.devices;
        Ok(())
    }
    /// Changes what a phone may do and until when, also with the access off.
    pub fn limit(&self, id: &str, change: impl FnOnce(&mut Device)) -> Result<(), String> {
        let host = self.host.lock().unwrap();
        if let Some(h) = &*host { return h.limit(id, change); }
        let guard = self.saving.lock().unwrap();
        let mut snapshot = self.kept.lock().unwrap().data.clone();
        if let Some(d) = snapshot.devices.iter_mut().find(|d| d.id == id) { change(d); }
        self.save_locked(&guard, &snapshot)?;
        self.kept.lock().unwrap().data.devices = snapshot.devices;
        Ok(())
    }
    fn tell(&self) {
        let (list, open) = { let host = self.host.lock().unwrap(); let Some(h) = &*host else { return }; h.watching() };
        let mut all = Vec::new();
        if list { all.push(Update::State(self.state())); }
        all.extend(open.iter().filter_map(|id| self.page(id)).map(Update::Page));
        if let Some(h) = &*self.host.lock().unwrap() { for one in all { h.push(one); } }
    }
    fn state(&self) -> State {
        let plans = self.plans.lock().unwrap().clone();
        let here = bruh_system::companion::senses();
        let away = here.locked() || here.idle() > AWAY;
        let connectors = self.connectors();
        let marks = self.marks.lock().unwrap().clone();
        let theme = *self.theme.lock().unwrap();
        let tune = self.tune.lock().unwrap().clone();
        let round = self.round.lock().unwrap().clone();
        let now = bruh_core::model::now();
        // Asked outside: it reads the desk too.
        let auto = self.desk.expected(&Engine::default()).client;
        self.desk.read(|s| State {
            engine: chosen(&s.prefs.engine),
            auto: auto.command().into(),
            away,
            theme,
            tune,
            round,
            today: day(s.talks().map(|c| (c.id.as_str(), c.project.as_deref(), c.items.as_slice())).chain(s.crew.members.iter().map(|m| (m.profile.id.as_str(), None, m.items.as_slice()))), bruh_core::routine::midnight()),
            locate: self.place.asked.lock().unwrap().as_ref().map(|a| a.0.clone()),
            version: env!("CARGO_PKG_VERSION").into(),
            talks: s.talks().take(80).map(|c| {
                let status = s.status_of(c);
                let last = c.items.iter().rev().find(|i| !i.mine);
                let line = match (&status, s.live.get(&c.id)) {
                    (Status::Waiting, _) => s.approvals.iter().find(|a| a.chat == c.id).map(|a| a.title.clone()).unwrap_or_default(),
                    (_, Some(l)) if !l.doing().is_empty() => l.doing().to_owned(),
                    (_, Some(l)) => l.steps.last().map(|p| p.title.clone()).unwrap_or(t!("Pensando…").into()),
                    _ => last.map(|i| first_line(&i.text)).unwrap_or_default(),
                };
                let done = marks.done_since(c, &status, now).is_some();
                words::Talk {
                    done,
                    id: c.id.clone(), title: c.title.clone(), project: name_of(c.project.as_deref().unwrap_or("")), model: c.engine.name(), engine: chosen(&c.engine), line, at: c.updated as u64,
                    failed: status == Status::Failed,
                    status: match status { Status::Working => words::Status::Working, Status::Waiting => words::Status::Needs, Status::Ready | Status::Failed => words::Status::Ready, Status::Idle => words::Status::Idle },
                    changes: last.and_then(|i| i.changes.as_ref()).map(sum), news: c.news, auto: c.automation.is_some(),
                    claim: c.claim.as_ref().map(|cl| words::ClaimInfo {
                        captain: cl.captain.clone(),
                        claim_id: cl.claim_id.clone(),
                        captain_title: cl.captain_title.clone(),
                        peer: cl.peer.clone(),
                        peer_name: cl.peer_name.clone(),
                    }),
                }
            }).collect(),
            // A key is written in this computer and never goes by the net.
            approvals: s.approvals.iter().filter(|a| a.secrets.is_empty()).map(|a| {
                let who = match a.chat.strip_prefix(ASKS) { Some(agent) => s.crew.member(agent).map(|m| format!("@{}", m.profile.name)), None => s.chat(&a.chat).map(|c| c.engine.name()) };
                card(a, who.unwrap_or_default(), &connectors)
            }).collect(),
            usage: s.plans.iter().flat_map(|(client, plan)| told::spent(*client, &plan.windows, plans.get(client))).collect(),
            agents: s.crew.members.iter().map(|m| {
                let p = &m.profile;
                let id = format!("{ASKS}{}", p.id);
                let asking = s.approvals.iter().find(|a| a.chat.strip_prefix(ASKS).is_some_and(|who| crew::owner(who) == p.id));
                let run = s.crew.at_work(&p.id);
                let (status, line) = match (asking, run) {
                    (Some(a), _) => (words::Status::Needs, a.title.clone()),
                    (None, Some(run)) => (words::Status::Working, crate::crew::doing_word(run.activity()).to_owned()),
                    _ => (words::Status::Idle, m.items.iter().rev().find(|i| !i.mine).map(|i| first_line(&i.text)).unwrap_or_default()),
                };
                let tone = p.tone.unwrap_or(0);
                words::Agent { changes: m.items.last().filter(|i| !i.mine && !i.failed).and_then(|i| i.changes.as_ref()).map(sum), sound: p.sound.clone(), spent: spending(&m.spent, run.map(|r| r.tokens)), id, name: p.name.clone(), tone: tone as u32, colors: crate::crew::avatar::told(crate::crew::avatar::guise(p)), role: p.role.clone(), model: model_name(p.client, &p.model), client: p.client.command().into(), engine: words::Engine { client: key_of(p.client), model: p.model.clone(), effort: p.effort.clone() }, status, line, at: run.map(|r| r.started).or(m.items.last().map(|i| i.created)).unwrap_or(0.0) as u64 }
            }).collect(),
            // What each one is told to do stays here: the phone only says which there are and when they start.
            runs: runs::recent(s, now),
            github: self.github.snapshot(s.talks().filter_map(|c| c.project.as_deref().map(|p| (p,c.updated)))
                .filter(|(p,_)| s.prefs.projects.iter().any(|known| known == p)).max_by(|a,b| a.1.total_cmp(&b.1))
                .map(|(p,_)| p).or_else(|| s.prefs.projects.first().map(String::as_str))),
            automations: s.routines.iter().map(|r| words::Automation {
                id: r.id.clone(), name: if r.name.trim().is_empty() { t!("Automatización").into() } else { r.name.clone() }, when: r.summary(), agent: s.crew.member(&r.agent).map(|m| m.profile.name.clone()).unwrap_or_default(),
                next: r.on.then(|| r.next(now)).flatten().map(|t| t as u64), on: r.on, failed: r.on && (r.failed || !r.problem.is_empty()), cloud: r.cloud,
            }).collect(),
            // The phone gets the place in the list and the name: the path stays here.
            projects: s.prefs.projects.iter().enumerate().map(|(i, p)| words::Project { id: i.to_string(), name: name_of(p) }).collect(),
            ..State::default()
        })
    }
    fn page(&self, id: &str) -> Option<Page> {
        self.desk.read(|s| {
            let whole = self.whole.load(Ordering::Relaxed);
            if let Some(agent) = id.strip_prefix(ASKS) {
                let m = s.crew.member(agent)?;
                let mut items = told(m.log(agent));
                items.extend(coming(s, id));
                items.extend(s.crew.waiting.get(agent).into_iter().flatten().enumerate().filter(|(_, t)| t.talk.is_none() && t.routine.is_none()).map(|(n, t)| words::Item { id: format!("espera-{agent}-{n}"), mine: true, text: said(&t.text), waiting: true, ..words::Item::default() }));
                let run = s.crew.live.get(agent);
                let mut rest = None;
                if let Some(r) = run.filter(|r| !r.steps.is_empty()) {
                    let told = words::Item { model: model_name(m.profile.client, &m.profile.model), client: m.profile.client.command().into(), agent: m.profile.name.clone(), at: r.started as u64, ..words::Item::default() };
                    let (item, writes) = at_work(told, &r.turn, &r.steps, &r.draft, whole);
                    items.push(item);
                    rest = writes;
                }
                return Some(Page { id: id.into(), items, todos: vec![], draft: run.map(|r| r.draft.clone()).unwrap_or_default(), rest, ..Page::default() });
            }
            let c = s.chat(id)?;
            let live = s.live.get(id);
            let mut items = told(&c.items);
            items.extend(coming(s, id));
            let mut rest = None;
            if let Some(l) = live.filter(|l| !l.steps.is_empty()) {
                let told = words::Item { model: c.engine.name(), client: if c.engine.automatic() { String::new() } else { c.engine.client.command().into() }, at: l.started as u64, ..words::Item::default() };
                let (item, writes) = at_work(told, &l.turn, &l.steps, &l.draft, whole);
                items.push(item);
                rest = writes;
            }
            Some(Page { id: id.into(), items, todos: s.todos.get(id).filter(|l| l.iter().all(|t| t.state != Stage::Broken)).into_iter().flatten().map(|t| words::Todo { text: t.text.clone(), done: t.state == Stage::Done, now: t.state == Stage::Doing }).collect(), draft: live.map(|l| l.draft.clone()).unwrap_or_default(), rest, quick: beside(s, id) })
        })
    }
    /// What is in the conversation of a chat or an agent.
    fn items(&self, talk: &str) -> Option<Vec<Item>> {
        self.desk.read(|s| match talk.strip_prefix(ASKS) { Some(agent) => s.crew.items(agent).map(<[Item]>::to_vec), None => s.chat(talk).map(|c| c.items.clone()) })
    }
    /// What an answer of a conversation changed; without saying which, the last one, as its row in the list counts it.
    fn changes(&self, talk: &str, item: &str) -> Result<Changes, String> {
        let items = self.items(talk).ok_or(t!("Esa conversación ya no está."))?;
        let found = match item { "" => items.iter().rev().find(|i| !i.mine), id => items.iter().find(|i| i.id == id) };
        found.and_then(|i| i.changes.clone()).ok_or_else(|| t!("Esos cambios ya no están.").into())
    }
    /// The lines of one of the files an answer changed. Only a file it names, so nothing outside its project can be asked for.
    fn diff(&self, talk: &str, item: &str, path: &str, whole: bool) -> Result<words::Diff, String> {
        let changes = self.changes(talk, item)?;
        let file = changes.files.iter().find(|f| f.path == path).ok_or(t!("Ese archivo no está entre los cambios."))?;
        let none = |note: &str| Ok(words::Diff { note: note.into(), ..words::Diff::default() });
        if review::secret(&file.path) { return none(t!("Aquí suele haber claves: míralo en el ordenador.")); }
        match Album::open(&self.desk.home, Path::new(&changes.folder)) {
            Ok(album) => Ok(rows(&album.text(&changes.before, &changes.after, &file.path, if whole { 100_000 } else { 3 }, review::LARGE))),
            Err(_) => none(t!("Ya no guardo esta copia.")),
        }
    }
    /// One picture of a message, by its place among them.
    fn picture(&self, talk: &str, item: &str, index: usize) -> Result<String, String> {
        let gone = t!("Esa imagen ya no está en el ordenador.");
        let items = self.items(talk).ok_or(t!("Esa conversación ya no está."))?;
        let item = items.iter().find(|i| i.id == item).ok_or(gone)?;
        let path = pictures(item).into_iter().nth(index).ok_or(gone)?;
        let real = Path::new(&path).canonicalize().map_err(|_| gone)?;
        // One the answer made in its project stays inside it, also through a link.
        if let Some(c) = item.changes.as_ref().filter(|c| !item.files.contains(&path) && !c.folder.is_empty()) {
            if !Path::new(&c.folder).canonicalize().is_ok_and(|folder| real.starts_with(folder)) { return Err(gone.into()); }
        }
        let about = std::fs::metadata(&real).map_err(|_| gone)?;
        if !about.is_file() { return Err(gone.into()); }
        if about.len() > PICTURE { return Err(t!("La imagen pesa demasiado para el teléfono: mírala en el ordenador.").into()); }
        let data = std::fs::read(real).map_err(|_| gone)?;
        if !pictured(&data) { return Err(gone.into()); }
        Ok(STANDARD.encode(data))
    }
    /// One picture an agent saw, by its name. The phone never says a path: only what a step of this conversation kept can be asked
    /// for. The turn that saw it may have ended meanwhile, and its message holds it with the same name.
    fn sight(&self, talk: &str, item: &str, id: &str, side: u32) -> Result<String, String> {
        let gone = t!("Esa imagen ya no está en el ordenador.");
        let live = self.desk.read(|s| match talk.strip_prefix(ASKS) {
            Some(agent) => s.crew.live.get(agent).and_then(|r| sighted(&r.steps, id)),
            None => s.live.get(talk).and_then(|l| sighted(&l.steps, id)),
        });
        let path = match live {
            Some(path) => path,
            None => {
                let items = self.items(talk).ok_or(t!("Esa conversación ya no está."))?;
                let told = items.iter().find(|i| i.id == item).and_then(|i| sighted(&i.steps, id));
                told.or_else(|| items.iter().rev().find_map(|i| sighted(&i.steps, id))).ok_or(gone)?
            }
        };
        let about = std::fs::metadata(&path).map_err(|_| gone)?;
        if !about.is_file() || about.len() > SIGHT { return Err(gone.into()); }
        let data = std::fs::read(&path).map_err(|_| gone)?;
        if !pictured(&data) { return Err(gone.into()); }
        let side = if side == 0 && about.len() > PICTURE { SIDE } else { side };
        Ok(STANDARD.encode(fitted(data, side)))
    }
    /// The icon of a site this conversation looked at, small, or nothing when it has none.
    fn site(&self, talk: &str, site: &str) -> Result<String, String> {
        let live = self.desk.read(|s| match talk.strip_prefix(ASKS) {
            Some(agent) => s.crew.live.get(agent).and_then(|r| strides::looked(r.steps.iter(), site)),
            None => s.live.get(talk).and_then(|l| strides::looked(l.steps.iter(), site)),
        });
        let url = live.or_else(|| strides::looked(self.items(talk)?.iter().flat_map(|i| &i.steps), site)).ok_or(t!("Esa conversación ya no está."))?;
        Ok(crate::speech::webs::icon_of(&url).map(|png| STANDARD.encode(png)).unwrap_or_default())
    }
    /// What was run and read to answer, and the files the conversation handed over. Without an item it is the turn in hand,
    /// or else the last answer with any step; a turn that was in hand when asked and has ended is that one too.
    fn work(&self, talk: &str, item: &str) -> Result<words::Work, String> {
        let items = self.items(talk).ok_or(t!("Esa conversación ya no está."))?;
        let live = self.desk.read(|s| match talk.strip_prefix(ASKS) {
            Some(agent) => s.crew.live.get(agent).map(|r| (format!("vivo-{}", r.turn), r.steps.clone())),
            None => s.live.get(talk).map(|l| (format!("vivo-{}", l.turn), l.steps.clone())),
        }).filter(|(_, steps)| !steps.is_empty());
        let last = || items.iter().rev().find(|i| !i.mine && !i.steps.is_empty()).map(|i| (i.id.clone(), i.steps.clone()));
        let (of, steps) = match (item, live) {
            ("", Some(live)) => live,
            (asked, Some(live)) if asked == live.0 => live,
            (asked, _) if asked.is_empty() || asked.starts_with("vivo-") => last().unwrap_or_default(),
            (asked, _) => items.iter().find(|i| i.id == asked).map(|i| (i.id.clone(), i.steps.clone())).ok_or(t!("Ese mensaje ya no está."))?,
        };
        let (steps, more) = shown(&steps);
        let changed = |i: &&Item| !i.mine && i.changes.as_ref().is_some_and(|c| !c.files.is_empty());
        // Those of this answer, or the last ones there were.
        let changed = items.iter().filter(changed).find(|i| i.id == of).or_else(|| items.iter().rev().find(changed)).map(|i| i.id.clone()).unwrap_or_default();
        let files = items.iter().rev().filter(|i| !i.mine).flat_map(|i| {
            bruh_core::outputs::produced(i).into_iter().enumerate().filter_map(move |(index, path)| {
                let (_, size) = handed(i, &path).ok()?;
                let name = Path::new(&path).file_name()?.to_string_lossy().into_owned();
                Some(words::Made { item: i.id.clone(), index: index as u32, name, size })
            })
        }).take(MADE).collect();
        Ok(words::Work { item: of, steps, more, changed, files })
    }
    /// One of those files (from an answer or attached by the user), by its message and its place.
    fn file(&self, talk: &str, item: &str, index: usize) -> Result<String, String> {
        let gone = t!("Ese archivo ya no está en el ordenador.");
        let items = self.items(talk).ok_or(t!("Esa conversación ya no está."))?;
        let item = items.iter().find(|i| i.id == item).ok_or(gone)?;
        let all = if item.mine { item.files.clone() } else { bruh_core::outputs::produced(item) };
        let path = all.into_iter().nth(index).ok_or(gone)?;
        let (real, size) = handed(item, &path)?;
        if size > FILE { return Err(t!("El archivo pesa demasiado para el teléfono: míralo en el ordenador.").into()); }
        Ok(STANDARD.encode(std::fs::read(real).map_err(|_| gone)?))
    }
    /// The user wrote this from a phone, there and to those agents.
    fn heard(&self, talk: &str, words: &str, team: &[String]) {
        let mut said = self.said.lock().unwrap();
        said.insert(talk.into(), words.into());
        for m in team { said.insert(format!("{ASKS}{}", if talk.starts_with(ASKS) { m.clone() } else { crew::seat(m, talk) }), words.into()); }
    }
    /// Whether the last thing the user said in a conversation came from a phone: what is written here afterwards is of who is here.
    fn afar(&self, talk: &str) -> bool {
        let Some(words) = self.said.lock().unwrap().get(talk).cloned() else { return false };
        let last = |all: &[Item]| all.iter().rev().find(|i| i.mine).is_some_and(|i| i.text.contains(words.trim()));
        self.desk.read(|s| match talk.strip_prefix(ASKS) { Some(agent) => s.crew.items(agent).is_some_and(last), None => s.chat(talk).is_some_and(|c| last(&c.items)) })
    }
    /// Where the user is, when they wrote from a phone; nothing when they are at this computer. It waits for the phone.
    pub fn whereabouts(&self, talk: &str) -> Result<Option<Point>, String> {
        if !self.afar(talk) { return Ok(None); }
        let _turn = self.place.turn.lock().unwrap();
        if let Some((when, point)) = *self.place.known.lock().unwrap() && when.elapsed() < FRESH { return Ok(Some(point)); }
        let (tell, told) = std::sync::mpsc::channel();
        *self.place.asked.lock().unwrap() = Some((words::Locate { id: bruh_core::model::id(), talk: talk.into() }, tell));
        self.stir();
        let said = told.recv_timeout(ANSWERS);
        *self.place.asked.lock().unwrap() = None;
        self.stir();
        match said {
            Ok(Some(point)) => { *self.place.known.lock().unwrap() = Some((Instant::now(), point)); Ok(Some(point)) }
            Ok(None) => Err(t!("El usuario no deja que Bruh sepa dónde está su móvil. Pregúntale desde dónde sale.").into()),
            Err(_) => Err(t!("El móvil no dijo dónde está: puede tener Bruh cerrado o ser de una versión anterior. Pregúntale al usuario desde dónde sale.").into()),
        }
    }
    /// A message of a conversation, as the window sends it: those agents get it, and a connector it names goes along.
    fn say(&self, chat: &str, words: &str, team: &[String]) {
        if team.is_empty() {
            let source = crate::crew::mention::named(words, &self.desk.connections.connectors());
            return self.desk.send_to(chat, words, vec![], source);
        }
        let workspace = self.desk.read(|s| s.chat(chat).and_then(|c| c.copy.as_ref().map(|copy| copy.root.clone()).or_else(|| c.project.clone())));
        self.desk.assign(chat, words, team, vec![], workspace);
    }
    /// What a new conversation and an agent can be set with, by what is known of the clients. Nothing is run to know it.
    fn setup(&self) -> words::Setup {
        let (lists, missing) = self.desk.lists();
        // As the rail of the window's picker: those installed that have something to offer.
        let here = crate::typing::catalog::rail(&lists, &missing);
        let spent: Vec<Client> = self.desk.read(|s| s.plans.iter().filter(|(_, plan)| plan.windows.iter().any(|w| w.1 >= 1.0)).map(|(client, _)| *client).collect());
        let families = here.into_iter().map(|client| words::Family {
            id: key_of(client), name: crate::typing::catalog::title(client).into(),
            models: catalog::offered(client, &lists).into_iter().map(|model| words::Model {
                name: catalog::short(&model.id, client, &lists),
                about: if spent.contains(&client) && client != Client::Opencode { t!("Sin cupo").into() } else { crate::typing::catalog::detail(client, &model.id).into() },
                levels: model.levels.iter().map(|level| words::Named { id: level.clone(), name: catalog::label(level).to_owned() }).collect(), id: model.id, preferred: model.preferred,
            }).collect(),
        }).collect();
        let engine = self.desk.read(|s| s.prefs.engine.clone());
        let connectors = self.connectors();
        let (mut keys, mut icons) = (std::collections::BTreeMap::new(), std::collections::BTreeMap::new());
        for name in &connectors {
            let key = bruh_core::connectors::key(name);
            // What Bruh brings no logo of goes with the icon of the app installed here, as this window shows it.
            if !crate::links::brought(&key) && let Some(png) = crate::links::picture(&key).filter(|png| png.len() <= ICON) { icons.insert(key.clone(), STANDARD.encode(png)); }
            if key != name.to_lowercase() { keys.insert(name.clone(), key); }
        }
        words::Setup {
            shapes: crate::crew::avatar::SHAPES.iter().map(|s| words::Named { id: s.key().into(), name: bruh_lang::tr(s.title()).into() }).collect(),
            skins: crate::crew::avatar::SKINS.iter().enumerate().map(|(i, name)| words::Skin { id: i.to_string(), name: bruh_lang::tr(name).into(), colors: crate::crew::avatar::colors(crate::crew::avatar::dressed(0, 0, i + 1)).to_vec() }).collect(),
            keys,
            icons,
            families,
            engine: chosen(&engine),
            connectors,
            sounds: Timbre::ALL.iter().map(|t| words::Named { id: t.key().into(), name: t.name().into() }).chain([words::Named { id: crew::SILENT.into(), name: t!("Sin sonido").into() }]).collect(),
        }
    }
    /// Only what the picker offers can be asked for.
    fn engine(&self, client: &str, model: &str, effort: &str) -> Result<Engine, String> {
        let setup = self.setup();
        let family = setup.families.iter().find(|f| f.id == client).ok_or(t!("Ese cliente no está en el ordenador."))?;
        let found = family.models.iter().find(|m| m.id == model);
        if !model.is_empty() && found.is_none() { return Err(t!("Ese modelo no está en el ordenador.").into()); }
        let effort = found.and_then(|m| m.levels.iter().find(|l| l.id == effort)).map(|l| l.id.clone()).unwrap_or_default();
        Ok(Engine::new(serde_json::from_value(json!(client)).map_err(|_| t!("Ese cliente no está en el ordenador."))?, model, &effort))
    }
    fn connectors(&self) -> Vec<String> { self.desk.connections.connectors().into_iter().filter(|c| !c.is_own()).map(|c| c.name).collect() }
    /// The skills «/» offers. If the window has not read them yet, the folders are read, without starting any program.
    fn skills(&self) -> Vec<words::Skill> {
        self.desk.installed_skills().iter().map(|skill| words::Skill { name: skill.short().into(), detail: skill.detail().into() }).collect()
    }
    /// The files of the folder a conversation works in, or of a project. The phone never says a path: only a conversation or a
    /// place in the list of projects.
    fn files(&self, talk: &str, project: &str, query: &str) -> Vec<String> {
        let folder = self.desk.read(|s| match s.chat(talk) {
            Some(chat) => chat.copy.as_ref().map(|copy| copy.root.clone()).or_else(|| chat.project.clone()),
            None => match talk.strip_prefix(ASKS) {
                Some(agent) => s.crew.member(agent).and_then(|m| m.profile.folder.clone()),
                None => project.parse::<usize>().ok().and_then(|i| s.prefs.projects.get(i).cloned()),
            },
        });
        folder.map_or_else(Vec::new, |folder| files::list(Path::new(&folder), query, FILES))
    }
    fn sheet(&self, id: &str) -> Option<words::Sheet> {
        self.desk.read(|s| {
            let p = &s.crew.member(id.strip_prefix(ASKS)?)?.profile;
            let tone = p.tone.unwrap_or(0);
            let folder = match &p.folder { None => String::new(), Some(folder) => s.prefs.projects.iter().position(|known| known == folder).map_or("*".into(), |i| i.to_string()) };
            Some(words::Sheet {
                id: id.into(), name: p.name.clone(), role: p.role.clone(), soul: p.soul.clone(), client: key_of(p.client), model: p.model.clone(), effort: p.effort.clone(),
                folder, folder_name: p.folder.as_deref().map(name_of).unwrap_or_default(), can_edit: p.can_edit, sound: p.sound.clone(), apps: p.apps.clone(), all_apps: p.all_apps,
                tone: tone as u32, colors: crate::crew::avatar::told(crate::crew::avatar::guise(p)),
                shape: Some(p.shape.clone()), skin: Some(p.skin.map(|s| s.to_string()).unwrap_or_default()),
            })
        })
    }
    /// Makes an agent or changes it, with the same checks as the editor of the window: only what it offers can be chosen, and
    /// what the agent already had is kept even if it is no longer offered.
    fn save(&self, sheet: words::Sheet) -> Result<String, String> {
        let old = match sheet.id.strip_prefix(ASKS) {
            Some(id) => Some(self.desk.read(|s| s.crew.member(id).map(|m| m.profile.clone())).ok_or(t!("Ese agente ya no está."))?),
            None if sheet.id.is_empty() => None,
            None => return Err(t!("Ese agente ya no está.").into()),
        };
        let mut profile = old.clone().unwrap_or_default();
        (profile.name, profile.role, profile.soul) = (crew::handle(&sheet.name), sheet.role.trim().into(), sheet.soul.trim().into());
        let setup = self.setup();
        let client: Client = serde_json::from_value(json!(sheet.client)).map_err(|_| t!("Ese cliente no está en el ordenador."))?;
        let family = setup.families.iter().find(|f| f.id == sheet.client);
        if family.is_none() && old.as_ref().is_none_or(|p| p.client != client) { return Err(t!("Ese cliente no está en el ordenador.").into()); }
        let kept = old.as_ref().filter(|p| p.client == client && p.model == sheet.model);
        let model = family.and_then(|f| f.models.iter().find(|m| m.id == sheet.model));
        if !sheet.model.is_empty() && model.is_none() && kept.is_none() { return Err(t!("Ese modelo no está en el ordenador.").into()); }
        let takes = sheet.effort.is_empty() || model.is_some_and(|m| m.levels.iter().any(|l| l.id == sheet.effort)) || kept.is_some_and(|p| p.effort == sheet.effort);
        if !takes { return Err(t!("Ese modelo no tiene ese esfuerzo.").into()); }
        (profile.client, profile.model, profile.effort) = (client, sheet.model, sheet.effort);
        profile.folder = match sheet.folder.as_str() {
            "" => None,
            "*" => profile.folder,
            place => Some(place.parse::<usize>().ok().and_then(|i| self.desk.read(|s| s.prefs.projects.get(i).cloned())).ok_or(t!("Ese proyecto ya no está en Bruh."))?),
        };
        if !(sheet.sound.is_empty() || sheet.sound == profile.sound || setup.sounds.iter().any(|s| s.id == sheet.sound)) { return Err(t!("Ese sonido no está.").into()); }
        profile.sound = sheet.sound;
        // A phone from before says nothing of its face, and then it stays as it was.
        if let Some(shape) = sheet.shape.filter(|s| s.is_empty() || setup.shapes.iter().any(|o| o.id == *s)) { profile.shape = shape; }
        if let Some(skin) = sheet.skin.filter(|s| s.is_empty() || setup.skins.iter().any(|o| o.id == *s)) { profile.skin = skin.parse().ok(); }
        profile.can_edit = sheet.can_edit;
        profile.all_apps = sheet.all_apps;
        let had = profile.apps.clone().unwrap_or_default();
        profile.apps = sheet.apps.map(|apps| apps.into_iter().filter(|app| setup.connectors.contains(app) || had.contains(app)).collect());
        let id = profile.id.clone();
        self.desk.put_agent(profile)?;
        Ok(format!("{ASKS}{id}"))
    }
    /// As the window deletes one: its automations go with it, because nobody is left to do them.
    fn remove_agent(&self, id: &str) -> Result<(), String> {
        let agent = id.strip_prefix(ASKS).filter(|agent| self.desk.read(|s| s.crew.member(agent).is_some())).ok_or(t!("Ese agente ya no está."))?;
        let routines: Vec<String> = self.desk.read(|s| s.routines.iter().filter(|r| r.agent == agent).map(|r| r.id.clone()).collect());
        for routine in routines { self.desk.drop_routine(&routine); }
        self.desk.remove_agent(agent);
        Ok(())
    }
    /// Erases conversations and says how many stayed for having work that is nowhere else. One that is working is not erased.
    fn erase(&self, talks: &[String], force: bool) -> Result<usize, String> {
        let mut kept = 0;
        for talk in talks {
            // It may have been put away since the phone read the list: then what is erased is that.
            if self.desk.read(|s| s.chat(talk).is_none() && s.archived.iter().any(|a| a.id == *talk)) { self.desk.delete_archived(talk)?; continue; }
            match self.desk.delete(talk, force) {
                Ok(()) => { self.said.lock().unwrap().remove(talk); self.did(Deed::Gone(talk.clone())); }
                Err(why) if Desk::risky(&why) => kept += 1,
                Err(why) => return Err(why),
            }
        }
        Ok(kept)
    }
    /// Closed by hand, or brought back, by the same marks as here. They are the window's: this copy only answers until it has them.
    fn close(&self, talk: &str, done: bool) -> Result<(), String> {
        let status = self.desk.read(|s| s.chat(talk).map(|c| s.status_of(c))).ok_or(t!("Esa conversación ya no está."))?;
        if done && matches!(status, Status::Working | Status::Waiting) { return Err(t!("Espera a que termine o detén la tarea.").into()); }
        let now = bruh_core::model::now();
        { let mut marks = self.marks.lock().unwrap(); if done { marks.close(talk, now) } else { marks.reopen(talk, now) } }
        self.did(Deed::Closed(talk.into(), done));
        self.rung.ring();
        Ok(())
    }
    /// Puts a conversation away, as the window does, and says how many stayed for having work that is nowhere else.
    fn archive(&self, talk: &str, force: bool) -> Result<usize, String> {
        let status = self.desk.read(|s| s.chat(talk).map(|c| s.status_of(c))).ok_or(t!("Esa conversación ya no está."))?;
        if matches!(status, Status::Working | Status::Waiting) { return Err(t!("Espera a que termine o detén la tarea.").into()); }
        match self.desk.archive(talk, force) {
            Ok(_) => { self.said.lock().unwrap().remove(talk); self.did(Deed::Gone(talk.into())); Ok(0) }
            Err(why) if Desk::risky(&why) => Ok(1),
            Err(why) => Err(why),
        }
    }
    /// Brings one back with its hours started again, or it would be put away at once for being old.
    fn restore(&self, id: &str) -> Result<String, String> {
        if !self.desk.read(|s| s.archived.iter().any(|a| a.id == id)) { return Err(t!("Esa conversación ya no está.").into()); }
        let talk = self.desk.unarchive(id)?;
        self.marks.lock().unwrap().reopen(&talk, bruh_core::model::now());
        self.did(Deed::Closed(talk.clone(), false));
        self.rung.ring();
        Ok(talk)
    }
    fn archived(&self) -> words::Archive {
        self.desk.read(|s| words::Archive {
            talks: s.archived.iter().take(STORED).map(|a| words::Stored {
                id: a.id.clone(), title: a.title.clone(), project: name_of(a.project.as_deref().unwrap_or("")), client: a.client.map(|c| c.command().to_owned()).unwrap_or_default(),
                line: first_line(&a.preview), at: a.archived_at as u64, messages: a.messages as u32,
            }).collect(),
            more: s.archived.len().saturating_sub(STORED) as u32,
        })
    }
    /// Takes a project off the list; its folder is never touched. With `erase`, its conversations go first, and it stays while any does.
    fn unlink(&self, place: &str, name: &str, erase: bool, force: bool) -> Result<usize, String> {
        let path = place.parse::<usize>().ok().and_then(|i| self.desk.read(|s| s.prefs.projects.get(i).cloned())).filter(|p| name_of(p) == name).ok_or(t!("Ese proyecto ya no está en Bruh."))?;
        if erase {
            let (inside, busy) = self.desk.read(|s| {
                let inside: Vec<_> = s.chats.iter().filter(|c| c.aside.is_none() && c.project.as_deref() == Some(path.as_str())).collect();
                (inside.iter().map(|c| c.id.clone()).collect::<Vec<_>>(), inside.iter().any(|c| matches!(s.status_of(c), Status::Working | Status::Waiting)))
            });
            // All or none: half a project erased because one of its tasks was working would be hard to understand.
            if busy { return Err(t!("Ese proyecto tiene tareas en marcha. Páralas o espera.").into()); }
            let kept = self.erase(&inside, force)?;
            if kept > 0 { return Ok(kept); }
        }
        self.desk.drop_project(&path);
        Ok(0)
    }
    /// The words with the message they answer in front, written as the window writes its own replies: the model is given the
    /// piece, and both screens show it as a quote. The piece is taken from the computer's copy, not from what the phone says.
    fn answering(&self, talk: &str, to: &str, words: &str) -> Result<String, String> {
        let items = self.items(talk).ok_or(t!("Esa conversación ya no está."))?;
        let from = items.iter().find(|i| i.id == to).ok_or(t!("El mensaje al que respondes ya no está."))?;
        let text = from.mine.then(|| Quote::unwrap(&from.text)).flatten().map_or_else(|| from.text.clone(), |(_, rest)| rest);
        let author = if from.mine { "Tú".into() } else if !from.agent.is_empty() { from.agent.clone() } else { model_name(from.client.unwrap_or_default(), &from.model) };
        Ok(Quote { text, author }.wrap(words))
    }
    /// The user's emoji on a message, as it should be: the desk only knows how to put or take the one it is given.
    fn feel(&self, talk: &str, item: &str, emoji: &str) -> Result<(), String> {
        if !emoji.is_empty() && !reply::EMOJI.contains(&emoji) { return Err(t!("Esa reacción no está entre las de Bruh.").into()); }
        let items = self.items(talk).ok_or(t!("Esa conversación ya no está."))?;
        let item = items.iter().find(|i| i.id == item).ok_or(t!("Ese mensaje ya no está."))?;
        let had = item.reactions.iter().find(|r| r.by.is_empty()).map(|r| r.emoji.as_str()).unwrap_or("");
        if had != emoji { self.desk.react(&item.id, if emoji.is_empty() { had } else { emoji }); }
        Ok(())
    }
}
/// Whether a simulator is running on this computer, asked aside and remembered for a moment: the settings page only reads it.
#[derive(Default)]
pub struct Simulator(Arc<Mutex<(Option<std::time::Instant>, bool, bool)>>);
impl Simulator {
    /// What is known now. When it is old it is asked again in the background, and `changed` is called if it was not right.
    pub fn booted(&self, changed: impl FnOnce() + Send + 'static) -> bool {
        if !cfg!(target_os = "macos") { return false; }
        let mut known = self.0.lock().unwrap();
        let (at, booted, asking) = *known;
        if !asking && at.is_none_or(|at| at.elapsed() > Duration::from_secs(4)) {
            known.2 = true;
            let shared = self.0.clone();
            std::thread::spawn(move || {
                let said = bruh_core::process::order("xcrun").args(["simctl", "list", "devices", "booted", "-j"]).output();
                let now = said.ok().and_then(|done| serde_json::from_slice::<Value>(&done.stdout).ok()).is_some_and(|all| any_booted(&all));
                let before = std::mem::replace(&mut *shared.lock().unwrap(), (Some(std::time::Instant::now()), now, false)).1;
                if now != before { changed(); }
            });
        }
        booted
    }
}
/// The answer of `simctl list devices booted -j`: the devices by runtime, iPhone and iPad being the ones with the app.
fn any_booted(all: &Value) -> bool {
    all["devices"].as_object().is_some_and(|runtimes| runtimes.iter().any(|(runtime, devices)| runtime.contains(".iOS-") && devices.as_array().is_some_and(|d| d.iter().any(|d| d["state"] == "Booted"))))
}
/// The app an approval is about, as its logo is named: the server of a tool of its own, or a connected app its title names.
fn app_of(title: &str, connectors: &[String]) -> String {
    if let Some((_, server)) = bruh_core::clients::used(title) {
        return bruh_core::connectors::key(&server.replace('_', " "));
    }
    let title = format!(" {} ", title.to_lowercase().replace(['?', '¿', ',', ':', '.'], " "));
    connectors.iter().find(|name| title.contains(&format!(" {} ", name.to_lowercase()))).map(|name| bruh_core::connectors::key(name)).unwrap_or_default()
}
fn card(a: &Approval, who: String, connectors: &[String]) -> words::Approval {
    words::Approval {
        app: app_of(&a.title, connectors),
        // «Permitir» is what every phone says already, in its own language.
        yes: if a.yes == bruh_lang::mark!("Permitir") || a.yes == t!("Permitir") { String::new() } else { a.yes.clone() },
        id: a.id.clone(), talk: a.chat.clone(), title: a.title.clone(), who, detail: if a.detail.is_empty() { a.reason.clone() } else { a.detail.clone() }, delicate: a.delicate,
        questions: a.questions.iter().map(|q| words::Question { text: q.text.clone(), several: q.many, choices: q.options.iter().map(|(l, d)| words::Choice { label: l.clone(), detail: d.clone() }).collect() }).collect(),
    }
}
fn sum(c: &Changes) -> words::Changes { words::Changes { files: c.files.len() as u32, added: c.added() as u32, removed: c.removed() as u32 } }
pub fn name_of(path: &str) -> String { Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }
