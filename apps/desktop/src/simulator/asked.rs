//! The phones are always seen in Bruh. An agent asks for one (`phone_open`) and it is turned on here, hidden from the desktop; and when
//! one opens it by itself with a window of its own, that window is put away and the panel takes its place.
use super::{Family, claim_for, droid, hands, turn_to};
#[cfg(target_os = "macos")]
use super::{ios, work};
use crate::room::Room;
use bruh_core::{simulator::State as Power, stray::{self, Stray}};
use gpui::*;
use std::{collections::HashSet, time::Duration};

/// The commands already looked at.
#[derive(Default)]
pub struct State { seen: HashSet<String> }

/// Which one the agent names: with nothing said, the one that is in the panel.
pub(super) fn which(input: &serde_json::Value, now: Family) -> Family {
    match input["system"].as_str().unwrap_or("").to_lowercase().as_str() { "android" => Family::Droid, "ios" | "iphone" | "ipad" => Family::Ios, _ => now }
}
/// The one with that name, said as people do: «pixel 10» is `Pixel_10`.
fn named<'a>(all: impl Iterator<Item = (&'a str, &'a str)>, asked: &str) -> Option<String> {
    let plain = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let asked = plain(asked);
    if asked.is_empty() { return None; }
    let all: Vec<(String, String)> = all.map(|(id, name)| (id.to_owned(), plain(name))).collect();
    all.iter().find(|(id, name)| *name == asked || plain(id) == asked).or_else(|| all.iter().find(|(_, name)| name.contains(&asked))).map(|(id, _)| id.clone())
}
/// More phones than these at once and the computer has no memory left for the work.
const MOST: usize = 3;

/// Turns a phone on for who asks, without opening the panel, and says how to use it. The one it gets is its own.
pub async fn answer(this: &WeakEntity<Room>, cx: &mut AsyncApp, chat: &str, input: &serde_json::Value) -> Result<String, String> {
    // It goes on being looked at while it starts, with its panel in sight or not.
    let _ = this.update(cx, |room, _| room.parts.simulator.wanted += 1);
    let said = wait(this, cx, chat, input).await;
    let _ = this.update(cx, |room, _| room.parts.simulator.wanted -= 1);
    said
}
async fn wait(this: &WeakEntity<Room>, cx: &mut AsyncApp, chat: &str, input: &serde_json::Value) -> Result<String, String> {
    let gone = |_| "La ventana de Bruh está cerrada.".to_owned();
    let who = hands::owner(chat).to_owned();
    let (family, name) = (this.update(cx, |room, _| which(input, room.parts.simulator.family())).map_err(gone)?, input["name"].as_str().unwrap_or("").to_owned());
    if family == Family::Ios && !cfg!(target_os = "macos") { return Err("El simulador de iPhone solo existe en un Mac.".into()); }
    this.update(cx, |room, cx| { if !room.parts.simulator.both() && !in_sight(room, &who) { turn_to(room, family); } claim_for(room, &who, cx); look(room, family, cx); }).map_err(gone)?;
    let (mut made, mut asked, mut mine): (bool, bool, Option<String>) = (false, false, None);
    // The answer of a tool has forty seconds: a phone that takes longer is said to be on its way.
    for _ in 0..150 {
        let said = this.update(cx, |room, cx| -> Result<Option<String>, String> {
            if !ready(room, family)? { return Ok(None); }
            let all = hands::devices(room, family);
            let one = match &mine {
                Some(id) => all.iter().find(|d| d.id == *id).cloned(),
                None if !name.is_empty() => { let id = named(all.iter().map(|d| (d.id.as_str(), d.name.as_str())), &name).ok_or_else(|| format!("No hay ninguno que se llame «{name}». Hay: {}.", all.iter().map(|d| d.name.as_str()).collect::<Vec<_>>().join(", ")))?; all.iter().find(|d| d.id == id).cloned() }
                None => hands::choose(room, &who, family),
            };
            let Some(one) = one else {
                if !made { made = true; make(room, family, &all, cx)?; }
                return Ok(None);
            };
            if mine.is_none() {
                mine = Some(one.id.clone());
                room.parts.simulator.hands.claim(&who, family, &one.id);
                // The one in the panel is not changed under the eyes of who is looking at another conversation's.
                if !in_sight(room, &who) { pick(room, family, &one.id); }
            }
            match one.state {
                Power::On => Ok(Some(format!("{} está encendido y a la vista en Bruh. {} Míralo con phone_look y úsalo con phone_tap, phone_type, phone_swipe y phone_button.", one.name, match family {
                    Family::Droid => format!("Es tuyo: instala y abre la app con «adb -s {}».", room.parts.simulator.droid.way(&one.id).map_or("emulator-5554".into(), |d| d.serial)),
                    Family::Ios => format!("Es tuyo, con UDID {}: instala y abre la app con «xcrun simctl».", one.id),
                }))),
                Power::Off if !asked => { asked = true; turn_on(room, family, &one.id, cx); Ok(None) }
                _ => Ok(None),
            }
        }).map_err(gone)??;
        if let Some(said) = said { return Ok(said); }
        cx.background_executor().timer(Duration::from_millis(220)).await;
    }
    Ok("Está arrancando en Bruh. Vuelve a llamar a phone_open en unos segundos y sigue: no lo abras de otra manera.".into())
}
/// Somebody else's conversation has the panel open, with its phone.
fn in_sight(room: &Room, who: &str) -> bool { room.side == Some(crate::room::Side::Simulator) && room.chat.as_deref().unwrap_or("") != who }
fn look(room: &mut Room, family: Family, cx: &mut Context<Room>) {
    match family {
        Family::Droid => droid::open(room, cx),
        #[cfg(target_os = "macos")]
        Family::Ios => work::open(room, cx),
        #[cfg(not(target_os = "macos"))]
        Family::Ios => {}
    }
}
fn turn_on(room: &mut Room, family: Family, id: &str, cx: &mut Context<Room>) {
    match family {
        Family::Droid => droid::turn_on_one(room, id, cx),
        #[cfg(target_os = "macos")]
        Family::Ios => work::turn_on_one(room, id, cx, |_, _, _| {}),
        #[cfg(not(target_os = "macos"))]
        Family::Ios => {}
    }
}
fn pick(room: &mut Room, family: Family, id: &str) {
    match family {
        Family::Droid => droid::choose(room, id),
        #[cfg(target_os = "macos")]
        Family::Ios => work::choose(room, id),
        #[cfg(not(target_os = "macos"))]
        Family::Ios => {}
    }
}
/// One more for who asks. What takes gigabytes is not brought without the user.
fn make(room: &mut Room, family: Family, all: &[bruh_core::simulator::Device], cx: &mut Context<Room>) -> Result<(), String> {
    if all.iter().filter(|d| d.state != Power::Off).count() >= MOST { return Err(format!("Ya hay {MOST} teléfonos encendidos y otros agentes los están usando. Espera a que terminen o pide al usuario que apague uno.")); }
    match family {
        Family::Droid => match droid::makes(&room.parts.simulator.droid) {
            (true, true) => droid::make(room, cx),
            (true, false) => return Err(if room.parts.simulator.droid.making.is_some() { "Bruh está descargando el sistema de Android. Avisa al usuario y vuelve a probar cuando acabe.".into() } else { "Todavía no hay ningún Android. Hay que descargar su sistema, unos 2,2 GB: pide al usuario que pulse «Crear teléfono» en el panel de Android de Bruh.".into() }),
            _ => return Err("No hay ningún teléfono de Android y faltan las herramientas para crearlo: se crea en Android Studio.".into()),
        },
        #[cfg(target_os = "macos")]
        Family::Ios => work::make(room, cx),
        #[cfg(not(target_os = "macos"))]
        Family::Ios => {}
    }
    Ok(())
}
/// Whether its phones are known. What is missing in this computer is said.
fn ready(room: &Room, family: Family) -> Result<bool, String> {
    let s = &room.parts.simulator;
    match family {
        Family::Droid => {
            if s.droid.phase == droid::Phase::Bare { return Err("Este equipo no tiene el emulador de Android: se instala con Android Studio.".into()); }
            if let Some(f) = &s.droid.failure { return Err(f.title.clone()); }
            Ok(s.droid.phase == droid::Phase::Ready)
        }
        #[cfg(target_os = "macos")]
        Family::Ios => {
            if matches!(s.ios.phase, ios::Phase::Trouble(_)) { return Err("El simulador de Xcode no está disponible: el panel de Bruh dice qué falta.".into()); }
            if let Some(f) = &s.ios.failure { return Err(f.title.clone()); }
            Ok(s.ios.phase == ios::Phase::Ready)
        }
        #[cfg(not(target_os = "macos"))]
        Family::Ios => Err(String::new()),
    }
}

/// Something changed in what the agents do: whether one of them has just opened a phone on its own.
pub fn watch(room: &mut Room, cx: &mut Context<Room>) {
    let seen = &room.parts.simulator.asked.seen;
    let new: Vec<(String, String, Stray)> = room.desk.read(|s| s.live.iter().flat_map(|(id, l)| l.steps.iter().map(move |s| (id.as_str(), s))).chain(s.crew.live.values().flat_map(|r| r.steps.iter().map(|s| ("", s))))
        .filter(|(_, s)| s.running && !seen.contains(&s.id)).filter_map(|(chat, s)| Some((s.id.clone(), chat.to_owned(), stray::opens(&s.detail)?))).collect());
    for (id, chat, stray) in new {
        room.parts.simulator.asked.seen.insert(id);
        gather(room, chat, stray, cx);
    }
}
/// The panel takes the place of its window as soon as there is one. Only what opens from now on: one the user had open is theirs.
fn gather(_room: &mut Room, chat: String, stray: Stray, cx: &mut Context<Room>) {
    let family = match stray { Stray::Android => Family::Droid, Stray::Iphone => Family::Ios };
    let before: HashSet<u32> = bruh_system::android::running().values().map(|d| d.pid).collect();
    let since = bruh_core::model::now() - 4.0;
    // One that is starting shows itself again after being put away, so it is watched for a few seconds more.
    let mut left = None;
    cx.spawn(async move |room, cx| for _ in 0..120 {
        if left == Some(0) { break; }
        cx.background_executor().timer(Duration::from_millis(250)).await;
        let put = match family {
            Family::Droid => {
                let new: Vec<u32> = bruh_system::android::running().values().map(|d| d.pid).filter(|p| !before.contains(p)).collect();
                #[cfg(target_os = "macos")]
                { new.into_iter().any(bruh_system::simulator::put_away) }
                // On Windows its window stays: the panel only offers it.
                #[cfg(not(target_os = "macos"))]
                { !new.is_empty() }
            }
            #[cfg(target_os = "macos")]
            Family::Ios => bruh_system::simulator::put_apple_away(since),
            #[cfg(not(target_os = "macos"))]
            Family::Ios => { let _ = since; break }
        };
        if let Some(n) = &mut left { *n -= 1; continue; }
        if !put { continue; }
        left = Some(24);
        let _ = room.update(cx, |room, cx| { turn_to(room, family); claim_for(room, &chat, cx); look(room, family, cx); });
    }).detach();
}

#[cfg(test)]
mod tests {
    use super::{Family, named, which};
    #[test]
    fn a_phone_is_found_by_the_name_people_say() {
        let all = [("Pixel_10", "Pixel 10"), ("Pixel_10_Pro", "Pixel 10 Pro")];
        assert_eq!(named(all.into_iter(), "pixel 10").as_deref(), Some("Pixel_10"));
        assert_eq!(named(all.into_iter(), "10 pro").as_deref(), Some("Pixel_10_Pro"));
        assert_eq!(named(all.into_iter(), "Galaxy"), None);
        assert_eq!(which(&serde_json::json!({"system": "iPhone"}), Family::Droid), Family::Ios);
        assert_eq!(which(&serde_json::json!({}), Family::Droid), Family::Droid);
    }
}
