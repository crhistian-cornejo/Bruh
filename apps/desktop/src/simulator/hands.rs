//! What the models do in the phones: look, touch, type, swipe and press. Each conversation and each agent has a phone of its own of each
//! family, so two of them never touch the same one; and it works with the panel shut or with another phone in sight.
use super::Family;
#[cfg(target_os = "macos")]
use super::work;
use crate::room::Room;
use bruh_core::{crew::{ASKS, helpers::PASS}, door::Part, phone::{self, Act, Screen}, simulator::{Device, State as Power}};
use futures::{StreamExt, channel::{mpsc, oneshot}};
use gpui::*;
use serde_json::Value;
use std::{collections::HashMap, sync::{Mutex, OnceLock}, time::{Duration, Instant}};

type Answer = Result<Vec<Part>, String>;
struct Call { chat: String, tool: String, input: Value, reply: std::sync::mpsc::Sender<Answer> }
static LINE: OnceLock<Mutex<mpsc::UnboundedSender<Call>>> = OnceLock::new();
/// How long a picture for a model is at most: enough to read, and not a page of its memory.
const TALL: u32 = 1_000;

/// Who has a phone, and since when it was last used.
struct Held { who: String, family: Family, id: String, used: Instant }
/// The screen as somebody saw it last, and the size of the picture that was given with it.
#[derive(Clone, Default)]
struct Seen { screen: Screen, picture: (f64, f64) }
#[derive(Default)]
pub struct State {
    held: Vec<Held>,
    seen: HashMap<String, Seen>,
    #[cfg(target_os = "macos")]
    pilots: HashMap<String, std::sync::Arc<Mutex<bruh_system::simulator::Pilot>>>,
}
impl State {
    /// A phone that was turned off starts another day: what was known of it is of no use.
    pub fn forget(&mut self, id: &str) {
        self.seen.remove(id);
        #[cfg(target_os = "macos")]
        self.pilots.remove(id);
    }
    pub fn claim(&mut self, who: &str, family: Family, id: &str) {
        self.held.retain(|h| !(h.who == who && h.family == family) && h.id != id);
        self.held.push(Held { who: who.into(), family, id: id.into(), used: Instant::now() });
    }
    /// Whether some model used it a short while ago.
    pub fn busy(&self, id: &str, within: Duration) -> bool { self.held.iter().any(|h| h.id == id && h.used.elapsed() < within) }
}

/// Asked from the thread of a tool; it waits there for the answer.
pub fn ask(chat: &str, tool: &str, input: &Value) -> Answer {
    let (reply, answer) = std::sync::mpsc::channel();
    let shut = || "La ventana de Bruh está cerrada.".to_owned();
    LINE.get().ok_or_else(shut)?.lock().unwrap_or_else(|e| e.into_inner()).unbounded_send(Call { chat: chat.into(), tool: tool.into(), input: input.clone(), reply }).map_err(|_| shut())?;
    answer.recv_timeout(Duration::from_secs(40)).map_err(|_| "El teléfono tardó demasiado en contestar.".to_owned())?
}
pub fn start(cx: &mut Context<Room>) {
    let (send, mut calls) = mpsc::unbounded();
    match LINE.get() { Some(line) => *line.lock().unwrap_or_else(|e| e.into_inner()) = send, None => { let _ = LINE.set(Mutex::new(send)); } }
    cx.spawn(async move |room, cx| while let Some(Call { chat, tool, input, reply }) = calls.next().await {
        let room = room.clone();
        // One phone does not wait for the other.
        cx.spawn(async move |cx| { let _ = reply.send(answer(&room, cx, &chat, &tool, &input).await); }).detach();
    }).detach();
}

/// The subagents of a conversation work for it, and use its phone.
pub fn owner(chat: &str) -> &str { chat.strip_prefix(PASS).unwrap_or(chat) }
/// Whether that conversation or agent is at work now.
fn at_work(room: &Room, who: &str) -> bool { room.desk.read(|s| match who.strip_prefix(ASKS) { Some(agent) => s.crew.live.contains_key(agent), None => s.live.contains_key(who) }) }
pub fn devices(room: &Room, family: Family) -> Vec<Device> {
    let s = &room.parts.simulator;
    match family {
        Family::Droid => s.droid.phones.iter().map(|p| p.device.clone()).collect(),
        #[cfg(target_os = "macos")]
        Family::Ios => s.ios.devices.clone(),
        #[cfg(not(target_os = "macos"))]
        Family::Ios => vec![],
    }
}
/// The phone for somebody: the one they had; if not, the one in the panel or another that nobody at work is using, one that is on first.
fn free<'a>(all: &'a [Device], mine: Option<&str>, chosen: Option<&str>, taken: impl Fn(&str) -> bool) -> Option<&'a Device> {
    let by = |id: Option<&str>| all.iter().find(|d| Some(d.id.as_str()) == id);
    by(mine).or_else(|| by(chosen).filter(|d| !taken(&d.id))).or_else(|| all.iter().filter(|d| !taken(&d.id)).max_by_key(|d| d.state == Power::On))
}
pub fn choose(room: &Room, who: &str, family: Family) -> Option<Device> {
    let (all, s) = (devices(room, family), &room.parts.simulator);
    let mine = s.hands.held.iter().find(|h| h.who == who && h.family == family).map(|h| h.id.as_str());
    let chosen = match family { Family::Droid => s.droid.chosen.as_deref(), #[cfg(target_os = "macos")] Family::Ios => s.ios.chosen.as_deref(), #[cfg(not(target_os = "macos"))] Family::Ios => None };
    free(&all, mine, chosen, |id| s.hands.held.iter().any(|h| h.id == id && h.who != who && at_work(room, &h.who))).cloned()
}

/// How a phone is reached from a thread that waits.
#[derive(Clone)]
enum Body {
    Droid(bruh_system::android::Kit, bruh_core::android::Door),
    #[cfg(target_os = "macos")]
    Ios { id: String, developer: std::path::PathBuf, pilot: std::sync::Arc<Mutex<bruh_system::simulator::Pilot>>, turned: i32 },
}
fn body(room: &mut Room, family: Family, id: &str) -> Result<Body, String> {
    let s = &mut room.parts.simulator;
    let off = || "Ese teléfono está apagado: enciéndelo con phone_open.".to_owned();
    match family {
        Family::Droid => Ok(Body::Droid(s.droid.kit.clone().ok_or_else(off)?, s.droid.way(id).ok_or_else(off)?)),
        #[cfg(target_os = "macos")]
        Family::Ios => {
            let link = s.ios.link.as_ref().ok_or_else(off)?;
            if !s.hands.pilots.contains_key(id) {
                let made = link.pilot(id).ok_or("Bruh no sabe tocar el simulador de esta versión de Xcode.")?;
                s.hands.pilots.insert(id.into(), std::sync::Arc::new(Mutex::new(made)));
            }
            Ok(Body::Ios { id: id.into(), developer: link.developer.clone(), pilot: s.hands.pilots[id].clone(), turned: s.ios.held.get(id).copied().unwrap_or(0) })
        }
        #[cfg(not(target_os = "macos"))]
        Family::Ios => Err(off()),
    }
}
/// The part of the glass, as if it was upright, that is under a place of a screen that may be held on its side.
#[cfg(target_os = "macos")]
fn upright((x, y): (f64, f64), (w, h): (f64, f64), turned: i32) -> (f64, f64) {
    let (u, v) = (x / w.max(1.0), y / h.max(1.0));
    if w <= h { return (u, v); }
    match turned { 270 => (v, 1.0 - u), _ => (1.0 - v, u) }
}
impl Body {
    fn act(&self, act: &Act, _screen: &Screen) -> Result<(), String> {
        match self {
            Body::Droid(kit, door) => bruh_system::android::hands::act(kit, door, act),
            #[cfg(target_os = "macos")]
            Body::Ios { id, developer, pilot, turned } => {
                let pilot = pilot.lock().unwrap_or_else(|e| e.into_inner());
                let at = |p: (f64, f64)| upright(p, _screen.size, *turned);
                match act {
                    Act::Look | Act::Button(_) => Ok(()),
                    Act::Tap { x, y, long } => { let (x, y) = at((*x, *y)); pilot.tap(x, y, *long) }
                    Act::Swipe { from, to } => pilot.swipe(at(*from), at(*to)),
                    Act::Type { at: place, text, enter } => {
                        if let Some(p) = place { let (x, y) = at(*p); pilot.tap(x, y, false)?; std::thread::sleep(Duration::from_millis(700)); }
                        // By the clipboard and ⌘V, any language goes in whole.
                        if !text.is_empty() { bruh_system::simulator::clip(id, text, developer)?; pilot.press(0x19, Some(0xE3))?; }
                        if *enter { std::thread::sleep(Duration::from_millis(250)); pilot.press(0x28, None)?; }
                        Ok(())
                    }
                }
            }
        }
    }
    /// What there is on the screen, and its picture when it is wanted or when nothing else tells how it is.
    fn look(&self, picture: bool) -> Result<(Screen, Option<(Vec<u8>, (u32, u32))>), String> {
        let screen = match self {
            Body::Droid(kit, door) => bruh_system::android::hands::look(kit, &door.serial),
            #[cfg(target_os = "macos")]
            Body::Ios { pilot, .. } => pilot.lock().unwrap_or_else(|e| e.into_inner()).look(),
        };
        if !picture && screen.as_ref().is_ok_and(|s| !s.nodes.is_empty()) { return Ok((screen?, None)); }
        let folder = std::env::temp_dir().join(format!("bruh-mira-{}", bruh_core::model::id()));
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let file = folder.join("pantalla.png");
        let taken = match self {
            Body::Droid(kit, door) => bruh_system::android::capture(kit, &door.serial, &file),
            #[cfg(target_os = "macos")]
            Body::Ios { id, developer, .. } => { let (fine, why) = bruh_system::simulator::run(bruh_system::simulator::CONTROL, &["io".into(), id.clone(), "screenshot".into(), "--type=png".into(), file.to_string_lossy().into_owned()], Some(developer), None); if fine { Ok(()) } else { Err(why) } }
        };
        let shot = taken.and_then(|_| std::fs::read(&file).map_err(|e| e.to_string())).and_then(|b| bruh_system::images::small(&b, TALL).ok_or_else(|| "La captura llegó rota.".to_owned()));
        let _ = std::fs::remove_dir_all(&folder);
        let shot = shot?;
        // An app that does not say what it has can still be touched by the points of its picture.
        let (w, h) = shot.1;
        Ok((screen.unwrap_or(Screen { size: (w as f64, h as f64), nodes: vec![] }), Some(shot)))
    }
}
/// Runs what waits in a thread of its own.
async fn apart<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    let (send, hear) = oneshot::channel();
    std::thread::spawn(move || { let _ = send.send(work()); });
    hear.await.map_err(|_| "El teléfono dejó de contestar.".to_owned())
}
async fn answer(this: &WeakEntity<Room>, cx: &mut AsyncApp, chat: &str, tool: &str, input: &Value) -> Answer {
    let gone = |_| "La ventana de Bruh está cerrada.".to_owned();
    let who = owner(chat).to_owned();
    let (family, id, body, seen) = this.update(cx, |room, _| {
        let family = super::asked::which(input, last(room, &who));
        let device = choose(room, &who, family).filter(|d| d.state == Power::On).ok_or("No tienes ningún teléfono encendido: usa phone_open.")?;
        room.parts.simulator.hands.claim(&who, family, &device.id);
        let body = body(room, family, &device.id)?;
        let seen = room.parts.simulator.hands.seen.get(&device.id).cloned();
        Ok::<_, String>((family, device.id, body, seen))
    }).map_err(gone)??;
    let act = phone::act(tool, input, seen.as_ref().map(|s| &s.screen), seen.as_ref().map_or((0.0, 0.0), |s| s.picture))?;
    // The buttons of the iPhone go by the window, which knows how it is held.
    #[cfg(target_os = "macos")]
    if let (Family::Ios, Act::Button(name)) = (family, &act) { this.update(cx, |room, cx| work::button(room, &id, name, cx)).map_err(gone)??; }
    let _ = family;
    let look = act == Act::Look;
    let (now, hand, old) = (body.clone(), body, seen.clone().unwrap_or_default());
    if !look {
        apart(move || hand.act(&act, &old.screen)).await??;
        // The app answers and its movement ends before it is looked at.
        cx.background_executor().timer(Duration::from_millis(650)).await;
    }
    let (screen, shot) = apart(move || now.look(look)).await??;
    let mut said = screen.describe();
    if !look { said = format!("Hecho. Ahora se ve:\n{said}"); }
    let mut parts = vec![];
    let mut picture = seen.map_or((0.0, 0.0), |s| s.picture);
    if let Some((bytes, (w, h))) = shot {
        picture = (w as f64, h as f64);
        said = format!("Imagen de {w} × {h}.\n{said}");
        parts.push(Part::Jpeg(base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes)));
    }
    parts.insert(0, Part::Text(said));
    let _ = this.update(cx, |room, _| room.parts.simulator.hands.seen.insert(id, Seen { screen, picture }));
    Ok(parts)
}
/// The family it used last.
fn last(room: &Room, who: &str) -> Family { let s = &room.parts.simulator; s.hands.held.iter().filter(|h| h.who == who).max_by_key(|h| h.used).map_or(s.family(), |h| h.family) }

/// For the one who points with the mouse: the whole picture, without making it small, and what there is in it.
pub fn still(room: &mut Room, family: Family, cx: &mut Context<Room>, then: impl FnOnce(&mut Room, Result<(Screen, Vec<u8>, (u32, u32)), String>, &mut Context<Room>) + 'static) {
    let id = match family { Family::Droid => room.parts.simulator.droid.chosen.clone(), #[cfg(target_os = "macos")] Family::Ios => room.parts.simulator.ios.chosen.clone(), #[cfg(not(target_os = "macos"))] Family::Ios => None };
    let body = id.ok_or_else(|| "No hay ningún teléfono.".to_owned()).and_then(|id| body(room, family, &id));
    cx.spawn(async move |room, cx| {
        let got = match body { Ok(b) => apart(move || b.look(true)).await.and_then(|r| r).and_then(|(s, p)| p.map(|(b, size)| (s, b, size)).ok_or_else(String::new)), Err(why) => Err(why) };
        let _ = room.update(cx, |room, cx| { then(room, got, cx); cx.notify(); });
    }).detach();
}

#[cfg(test)]
mod tests {
    use super::{free, owner};
    #[cfg(target_os = "macos")]
    use super::upright;
    use bruh_core::simulator::{Device, State as Power};
    #[test]
    fn each_one_has_a_phone_of_its_own() {
        let one = |id: &str, state| Device { id: id.into(), name: id.into(), system: String::new(), state };
        let all = [one("a", Power::On), one("b", Power::Off), one("c", Power::On)];
        let pick = |mine, taken: &[&str]| free(&all, mine, Some("a"), |id| taken.contains(&id)).map(|d| d.id.clone());
        assert_eq!((pick(None, &[]), pick(None, &["a"]), pick(None, &["a", "c"])), (Some("a".into()), Some("c".into()), Some("b".into())));
        // The one it had stays its own; with all of them in use there is none, and another is made.
        assert_eq!((pick(Some("b"), &["a"]), pick(None, &["a", "b", "c"])), (Some("b".into()), None));
        assert_eq!((owner("helper:x"), owner("agente:y"), owner("z")), ("x", "agente:y", "z"));
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn a_finger_on_a_phone_held_on_its_side() {
        assert_eq!(upright((100.0, 200.0), (400.0, 800.0), 90), (0.25, 0.25));
        assert_eq!((upright((0.0, 0.0), (800.0, 400.0), 90), upright((0.0, 0.0), (800.0, 400.0), 270)), ((1.0, 0.0), (0.0, 1.0)));
    }
}
