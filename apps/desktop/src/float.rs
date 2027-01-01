//! Bruh out of the window: he floats over the desktop, hides in the edge of the screen as characters, and says things in his balloon.
//! `hub` keeps it all and looks at the pointer; each window over the desktop (`person`, `tab`, `balloon`, `menu`, `trip`) only draws.
mod aloud;
mod balloon;
mod gulp;
mod hub;
pub mod keys;
mod menu;
mod native;
mod person;
mod place;
pub(crate) mod pulse;
mod rise;
mod seat;
#[cfg(target_os = "macos")]
pub use seat::cut;
mod settings;
mod stream;
mod tab;
#[cfg(feature = "puppet")]
mod puppet;
mod remark;

use crate::{feel::Moving, room::Room};
use bruh_core::desk::{State as Desk, Status};
use bruh_figure::{Activity, Mood};
use bruh_system::{music::News as Tune, rhythm::Rhythm};
use gpui::*;

/// For whoever places a window beside him or under him.
#[allow(unused_imports)]
pub(crate) use {native::{Native, native, screens}, place::{Perch, Rect, Screen, under}};
/// For the card of a call, which is a panel of its own over the desktop.
pub(crate) use native::{dress, front, idle, pressed, keys_if_needed, place, pointer, shown};

/// Where whatever hangs from him goes: the middle of his head, also while he is put away, and how far around it is his.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Head { pub at: (f32, f32), pub radius: f32, pub screen: Rect, pub unit: f32,
    /// He is in the side tab: whether it is on the left.
    pub tab: Option<bool> }
/// `None` while he is not on the desktop at all.
pub fn head(room: &Room, cx: &App) -> Option<Head> {
    let h = room.parts.float.hub.as_ref()?.read(cx);
    h.on().then(|| { let (at, radius) = h.head(); Head { at, radius, screen: h.screen.usable, unit: h.screen.unit, tab: (h.c.hidden && !h.tabless()).then_some(h.c.tab.left) } })
}
fn with<R: Default>(room: &Room, cx: &mut App, what: impl FnOnce(&mut hub::Hub, &mut Context<hub::Hub>) -> R) -> R {
    let Some(hub) = &room.parts.float.hub else { return R::default() };
    hub.update(cx, |h, cx| { let out = what(h, cx); h.flush(cx); out })
}
/// Going somewhere right now, so what hangs from him has to follow.
pub fn moving(room: &Room, cx: &App) -> bool { room.parts.float.hub.as_ref().is_some_and(|h| { let h = h.read(cx); h.glide.is_some() || h.flight.is_some() || h.gulp.is_some() || h.drag.is_some() }) }
/// The characters of a trip are running.
pub fn flying(room: &Room, cx: &App) -> bool { room.parts.float.hub.as_ref().is_some_and(|h| h.read(cx).flight.is_some()) }
/// Up under the notch, or on the way there.
pub fn staged(room: &Room, cx: &App) -> bool { room.parts.float.hub.as_ref().is_some_and(|h| h.read(cx).staged) }
/// How the user dressed him, for a face of his in another window.
pub fn looks(room: &Room, cx: &App) -> Option<impl FnOnce(&mut bruh_figure::Pose) + use<>> {
    let him = room.parts.float.hub.as_ref()?.read(cx).pose(0.0);
    Some(move |p: &mut bruh_figure::Pose| (p.shape, p.palette, p.mono, p.dots, p.ascii) = (him.shape, him.palette, him.mono, him.dots, him.ascii))
}
/// The colours the user chose for him, for what is lit by him.
#[allow(dead_code)]
pub fn palette(room: &Room, cx: &App) -> bruh_figure::Palette { room.parts.float.hub.as_ref().map_or(bruh_figure::LOOKS[0], |h| { let h = h.read(cx); bruh_figure::LOOKS[if h.c.adaptive { 0 } else { h.c.palette }] }) }
/// Takes his balloon away: what matters now is in the card.
pub fn hush(room: &Room, cx: &mut App) { with(room, cx, |h, cx| h.bubble_hush(cx)) }
/// The stage of a live conversation: `ready_up` keeps his place, `go_up` takes him there and `go_down` back.
pub fn ready_up(room: &Room, cx: &mut App) -> bool { with(room, cx, |h, _| h.ready_up()) }
pub fn go_up(room: &Room, cx: &mut App) { with(room, cx, |h, cx| h.go_up(cx)) }
pub fn go_down(room: &Room, cx: &mut App) { with(room, cx, |h, cx| h.go_down(cx)) }
pub fn go_home(room: &Room, cx: &mut App) { with(room, cx, |h, cx| h.go_home(cx)) }
/// The big chat takes him.
pub fn unstage(room: &Room, cx: &mut App) { with(room, cx, |h, cx| { h.staged = false; h.restore(); if let Some(seat) = h.held.take_if(|_| !h.c.hidden) { h.sit(Some(seat), cx); } }) }
/// The picture of the big window over the window itself, then whether it is there, and into his mouth (`gulp`).
pub fn gulp(room: &Room, picture: std::sync::Arc<RenderImage>, from: Rect, cx: &mut App) { with(room, cx, |h, cx| h.gulp(picture, from, cx)) }
pub fn gulp_ready(room: &Room, cx: &App) -> bool { room.parts.float.hub.as_ref().is_some_and(|h| h.read(cx).gulp.as_ref().is_some_and(|g| g.ready())) }
pub fn gulp_go(room: &Room, cx: &mut App) { with(room, cx, |h, cx| h.go(cx)) }
pub use gulp::{PATIENCE, dressed};
/// The trip from the chat card into him.
pub fn jump(room: &Room, chat: Rect, cx: &mut App) { with(room, cx, |h, cx| h.jump(chat, cx)) }

/// Him on the edge of the big window: the frame of his window in the units of `Spot` (its width sets the size he is drawn),
/// what the edge hides of him, and the NSWindow or HWND of the chat he sits over.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seat { pub frame: Rect, pub hold: bruh_figure::Hold, pub over: usize, /// How far he is inside of what it shows: from 1 it draws him itself, and his window rests.
    pub inside: f32 }
/// Seats him, or with `None` gives him back his place. The window of the chat must be let go of before it closes.
#[allow(dead_code)]
pub fn seat(room: &Room, at: Option<Seat>, cx: &mut App) {
    let Some(hub) = &room.parts.float.hub else { return };
    let ops = hub.update(cx, |h, cx| { h.sit(at, cx); std::mem::take(&mut h.ops) });
    person::run_later_in(ops, cx);
}
/// Whether he is put away in the edge of the screen.
#[allow(dead_code)]
pub fn hidden(room: &Room, cx: &App) -> bool { room.parts.float.hub.as_ref().is_some_and(|h| { let h = h.read(cx); h.on() && h.c.hidden }) }
/// Whether the floating desktop figure is currently visible on screen.
pub fn visible(room: &Room, cx: &App) -> bool { room.parts.float.hub.as_ref().is_some_and(|h| { let h = h.read(cx); h.on() && !h.c.hidden }) }
/// Brings him out of the edge.
#[allow(dead_code)]
pub fn reveal(room: &Room, cx: &mut App) { if let Some(hub) = &room.parts.float.hub { hub.update(cx, |h, cx| { h.reveal(cx); h.flush(cx) }) } }
/// Puts him away, to where the user chose.
pub fn put_away(room: &Room, cx: &mut App) { if let Some(hub) = &room.parts.float.hub { hub.update(cx, |h, cx| { h.put_away(cx); h.flush(cx) }) } }
/// Temporarily hides or restores his floating desktop windows while the start splash covers the screen.
pub fn veil(room: &Room, on: bool, cx: &mut App) { if let Some(hub) = &room.parts.float.hub { hub.update(cx, |h, cx| { h.veil(on); h.flush(cx) }) } }
/// Un-veils after first-launch onboarding by emerging from the side notch, breaking into characters
/// and assembling into the live humanoid seated on the app window.
pub fn arrive_from_notch(room: &Room, seat: Option<Seat>, cx: &mut App) {
    if let Some(hub) = &room.parts.float.hub {
        hub.update(cx, |h, cx| { h.arrive_from_notch(seat, cx); h.flush(cx) });
    }
}
/// Updates his hideout preference («tab», «notch» or «bar») immediately.
pub fn hide_in(room: &Room, place: &str, cx: &mut App) {
    if let Some(hub) = &room.parts.float.hub {
        hub.update(cx, |h, cx| { h.hide_in(place, cx); h.flush(cx) });
    }
}
/// Usage notice from him: warm mood for resets and available reserves, unsure for tight/exhausted limits.
/// `false` when he could not say it: he is not on the desktop, or is in a conversation.
pub fn tell_usage(room: &Room, news: Vec<crate::usage::Told>, good: bool, cx: &mut App) -> bool {
    // The small chat hangs over his head: there it goes on his chest.
    let chest = room.parts.stage.card_rect().is_some();
    with(room, cx, |h, cx| {
        h.chest = chest;
        let said = h.say_in_sight(balloon::Speech::news(news), cx);
        h.chest = false;
        if said { h.react(if good { Mood::Warm } else { Mood::Unsure }); }
        said
    })
}
/// Whether he is on the desktop at all, put away or not.
pub fn on(room: &Room, cx: &App) -> bool { room.parts.float.hub.as_ref().is_some_and(|h| h.read(cx).on()) }
/// Where his own place is, at his full size, on the screen he is on: where he goes back to when he is let go.
#[allow(dead_code)]
pub fn home(room: &Room, cx: &App) -> Option<Rect> { let h = room.parts.float.hub.as_ref()?.read(cx); h.on().then(|| h.c.spot.frame(h.screen)) }

/// Where he is, in the units of the system from the top left: points on the Mac and pixels on Windows, `unit` of them per point.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    /// His window on the desktop and the middle of his head.
    pub frame: Rect, pub head: (f32, f32),
    /// The part of his screen free of bars, and the units of a point there.
    pub screen: Rect, pub unit: f32,
    /// The edge he is stuck to, and whether he shows his body or only his head.
    pub perch: Perch, pub bust: bool,
}
/// What the hand does with him, or asks for from his menu.
#[derive(Clone, PartialEq, Debug)]
pub enum Touch {
    Click(Spot), Drag(Spot), Drop(Spot),
    /// He is asked for a conversation: a given one, or the one in hand.
    Open(Option<String>),
    /// He is put away in the edge: whatever goes beside him goes too.
    Away,
    Agents, Review, Usage,
}
/// Where he stands now, or `None` while he is not on the desktop. For whatever goes beside him.
#[allow(dead_code)]
pub fn spot(room: &Room, cx: &App) -> Option<Spot> { let hub = room.parts.float.hub()?; let hub = hub.read(cx); (hub.on() && !hub.c.hidden).then(|| hub.spot()) }
#[allow(dead_code)]
/// Tells `heard` every time he is touched. From then on a click no longer opens the window: whoever listens decides what opens.
pub fn watch(room: &mut Room, window: &mut Window, cx: &mut Context<Room>, heard: impl Fn(&mut Room, &Touch, &mut Window, &mut Context<Room>) + 'static) -> Option<Subscription> {
    let hub = room.parts.float.hub()?;
    hub.update(cx, |h, _| h.claimed = true);
    Some(cx.subscribe_in(&hub, window, move |room, _, touch: &Touch, window, cx| heard(room, touch, window, cx)))
}

/// What this part keeps in the window.
#[derive(Default)]
pub struct State { hub: Option<Entity<hub::Hub>>, seen: Vec<(String, Status)> }
impl State { fn hub(&self) -> Option<Entity<hub::Hub>> { self.hub.clone() } }

/// Once, with the window just made.
pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let hub = hub::Hub::make(room, window, cx);
    // With him on the desktop, closing the chat only puts the window away: he stays, and a click on him brings it back.
    let (kept, main) = (hub.downgrade(), native::native(window));
    window.on_window_should_close(cx, move |_, cx| {
        let stays = kept.upgrade().is_some_and(|h| h.read(cx).on());
        if stays { if let Some(main) = main { cx.spawn(async move |_| native::out(main)).detach(); } }
        !stays
    });
    room.parts.float.hub = Some(hub);
}
/// Swift's words for what an activity is (`Activity`).
pub fn acting(doing: &str) -> Activity {
    match doing {
        "Ejecutando comandos" => Activity::Terminal, "Revisando archivos" => Activity::Files, "Buscando archivos" => Activity::Search, "Editando archivos" => Activity::Editing,
        "Aplicando cambios" => Activity::Changing, "Creando" => Activity::Creating, "Esperando permiso" => Activity::Approval, "Buscando en la web" => Activity::Web,
        "Usando herramientas" => Activity::Tool, "Escribiendo" => Activity::Writing, _ => Activity::Thinking,
    }
}
/// What he carries (`avatarActivity`): the conversation in front, or else the agents at work.
pub fn doing(s: &Desk, chat: &str) -> Option<&'static str> {
    if !s.approvals.is_empty() { return Some(mark!("Esperando permiso")); }
    if let Some(live) = s.live.get(chat).or_else(|| s.live.values().next()) {
        return Some(match live.steps.last().filter(|s| s.running) { Some(step) => step.doing(), None if !live.draft.is_empty() => mark!("Escribiendo"), None => mark!("Pensando") });
    }
    if s.crew.live.len() > 1 { return Some(mark!("Usando herramientas")); }
    s.crew.live.values().next().map(|run| run.activity())
}
/// Something of the desk changed.
pub fn changed(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some(hub) = room.parts.float.hub.clone() else { return };
    let chat = room.chat.clone().unwrap_or_default();
    let (seen, busy, draft, working, step, asking, quiet) = room.desk.read(|s| {
        let now = (!s.unmoved(&room.parts.float.seen)).then(|| s.statuses());
        let live = s.live.get(&chat).or_else(|| s.live.values().next());
        (now, s.live.contains_key(&chat), live.is_some_and(|l| !l.draft.is_empty()), !s.live.is_empty() || !s.crew.live.is_empty(), doing(s, &chat), !s.approvals.is_empty(), s.prefs.quiet)
    });
    // What ended or asks since the last look.
    let seen = seen.unwrap_or_default();
    let before: std::collections::HashMap<String, Status> = if seen.is_empty() { Default::default() } else { std::mem::replace(&mut room.parts.float.seen, seen.clone()).into_iter().collect() };
    let was = |id: &str| before.get(id);
    let asks = seen.iter().any(|(id, now)| *now == Status::Waiting && was(id).is_some_and(|w| *w != Status::Waiting));
    let ended: Vec<String> = seen.iter().filter(|(id, now)| was(id) == Some(&Status::Working) && matches!(now, Status::Ready | Status::Idle | Status::Failed)).map(|(id, _)| id.clone()).collect();
    let news: Vec<(String, String)> = if ended.is_empty() { vec![] } else {
        room.desk.read(|s| ended.into_iter().filter_map(|id| { let last = s.chat(&id)?.items.last().filter(|i| !i.mine)?; Some((notice(&last.text, last.failed), id)) }).map(|(text, id)| (id, text)).collect())
    };
    let away = !window.is_window_active();
    hub.update(cx, |h, cx| {
        h.desk(hub::Work { busy, draft, working, step, asking, reading: room.reading.is_some(), listening: room.ear.0 }, cx);
        // A permission has its own card: from the edge he only shows there is something.
        if asks && h.c.hidden { h.news(true, cx); }
        for (chat, text) in news { h.tell(chat, text, quiet, away, cx); }
    });
}
/// What he would say of the last answer of that conversation.
pub fn notice_of(room: &Room, chat: &str) -> Option<String> { room.desk.read(|s| s.chat(chat)?.items.last().filter(|i| !i.mine).map(|i| notice(&i.text, i.failed))) }
/// What he says when an answer is ready, as `Brain.notice` words it.
fn notice(answer: &str, failed: bool) -> String {
    if failed { return t!("No pude terminar. Mira qué pasó en el chat.").into(); }
    let short = gist(answer);
    if short.is_empty() { t!("Ya tengo tu respuesta.").into() } else { tf!("Ya tengo tu respuesta: {short}", short = short) }
}
/// The first sentence of an answer, without the marks of the text; empty when it has none.
pub(crate) fn gist(answer: &str) -> String {
    let line = answer.lines().find(|l| !l.trim().is_empty() && !l.starts_with("```") && !l.starts_with('|')).unwrap_or("");
    let mut plain = line.replace("**", "").replace("__", "").replace('`', "");
    while let Some((open, mid)) = plain.find('[').and_then(|a| plain[a..].find("](").map(|b| (a, a + b))) {
        let Some(end) = plain[mid..].find(')') else { break };
        plain = format!("{}{}{}", &plain[..open], &plain[open + 1..mid], &plain[mid + end + 1..]);
    }
    // A bullet only opens a line: at its end, «•••» is what covers a key.
    let clean = plain.trim_start_matches(|c| "#>*-• \t".contains(c)).trim_end_matches(|c| "#>*- \t".contains(c));
    if clean.chars().count() > 110 {
        let cut: String = clean.chars().take(110).collect();
        let mut words: Vec<&str> = cut.split(' ').filter(|w| !w.is_empty()).collect();
        words.pop();
        words.join(" ") + "…"
    } else { clean.to_string() }
}
/// He takes what has just happened: something went well or badly.
pub fn react(room: &Room, mood: bruh_figure::Mood, cx: &mut App) { if let Some(hub) = &room.parts.float.hub { hub.update(cx, |h, _| h.react(mood)); } }
/// The voices of a live conversation, as the face of the window gets them.
pub fn spoke(room: &Room, talk: Option<bruh_figure::Talk>, cx: &mut App) { if let Some(hub) = &room.parts.float.hub { hub.update(cx, |h, _| h.talk = talk); } }
/// The song as it moves him now.
pub fn heard(room: &Room, rhythm: &Rhythm, active: bool, cx: &mut App) { if let Some(hub) = &room.parts.float.hub { hub.update(cx, |h, _| h.heard(rhythm, active)); } }
/// The line of the song on his chest, or nothing.
pub fn sing(room: &Room, line: Option<(std::sync::Arc<bruh_figure::Sheet>, bruh_figure::Sung)>, cx: &mut App) { if let Some(hub) = &room.parts.float.hub { hub.read(cx).sing(line, cx); } }
/// What the music wants to say.
pub fn tune(room: &Room, news: &Tune, cx: &mut App) { if let Some(hub) = &room.parts.float.hub { hub.update(cx, |h, cx| h.tune(news, cx)); } }
/// Whether he is already saying something, greeting or put away: not a moment to add a notice.
pub fn taken(room: &Room, cx: &App) -> bool { room.parts.float.hub.as_ref().is_some_and(|h| { let h = h.read(cx); h.on() && (h.c.hidden || h.bubble.is_some() || h.greeting()) }) }
/// A notice of the company, with its buttons.
pub fn remark(room: &Room, remark: bruh_system::companion::Remark, cx: &mut App) { if let Some(hub) = &room.parts.float.hub { hub.update(cx, |h, cx| { let speech = balloon::Speech { remark: Some(remark.clone()), ..balloon::Speech::plain(remark.text()) }; h.speak(speech, cx); h.flush(cx) }) } }
/// The window of the chat, on that conversation.
pub fn open(room: &Room, chat: String, cx: &mut App) { if let Some(hub) = &room.parts.float.hub { hub.update(cx, |h, cx| { h.open_chat(Some(chat), cx); h.flush(cx) }) } }
/// Words that are an order for Bruh himself, such as «escóndete». `true` when they were.
pub fn told(room: &mut Room, words: &str, cx: &mut Context<Room>) -> bool {
    let Some(hub) = room.parts.float.hub.clone() else { return false };
    let Some(away) = asked(words) else { return false };
    if !hub.read(cx).on() { return false; }
    hub.update(cx, |h, cx| if away { h.put_away(cx) } else { h.reveal(cx) });
    true
}
/// Whether he is asked to go (`true`) or to come back.
fn asked(words: &str) -> Option<bool> {
    let plain: String = words.to_lowercase().chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', c => c }).filter(|c| c.is_alphanumeric() || *c == ' ').collect();
    match plain.split_whitespace().collect::<Vec<_>>().join(" ").as_str() {
        "escondete" | "ocultate" | "esconde a bruh" | "oculta a bruh" => Some(true),
        "aparece" | "muestrate" | "vuelve" | "sal de ahi" => Some(false),
        _ => None,
    }
}
/// What goes over the whole window, if anything.
pub fn over(_: &mut Room, _: &mut Window, _: &mut Context<Room>) -> Option<AnyElement> { None }
/// His colours follow his mood, or stay as they were chosen: asked from the welcome.
pub fn adapt(room: &Room, on: bool, cx: &mut App) { if let Some(hub) = &room.parts.float.hub { hub.update(cx, |h, cx| { h.c.adaptive = on; h.save(); h.flush(cx); h.tick_soon(cx); cx.notify(); }); } }
/// Its rows in Ajustes › Aspecto, if it has any.
pub fn settings(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let found = room.parts.sides.nav.lit;
    room.parts.float.hub.clone().map(|hub| settings::rows(&hub, found, window, cx))
}
/// Whether «Se esconde en» is the notch: there he hides, and only then is there one.
pub fn in_notch(room: &Room) -> bool { room.body.prefs.text("hideout") == "notch" }
/// An order of the script that looks at the window. `true` when it was for this part.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, _: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "float" { return false; }
    if let Some(hub) = room.parts.float.hub.clone() { puppet::order(&hub, rest, cx); }
    true
}

/// How many times slower a script wants to see his way up.
#[cfg(feature = "puppet")]
static SLOW: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
fn slow() -> f32 { #[cfg(feature = "puppet")] { SLOW.load(std::sync::atomic::Ordering::Relaxed).max(1) as f32 } #[cfg(not(feature = "puppet"))] { 1.0 } }
/// What is seen of him over the desktop, for a picture of all of it.
#[cfg(feature = "puppet")]
pub fn scene(room: &Entity<Room>, cx: &mut App) -> Vec<(image::RgbaImage, Rect)> { room.read(cx).parts.float.hub.clone().map(|hub| puppet::scene(&hub, cx)).unwrap_or_default() }

/// Goes to 1 with the spring that shows what he says.
pub(crate) fn appearing(still: bool) -> Moving { let mut m = Moving::new(0.0); if still { m.ease(1.0, 0.15, crate::feel::ease_out) } else { m.to(1.0, crate::feel::spring(0.34, 0.28)) } m }

#[cfg(test)]
mod tests {
    use super::{asked, notice};
    #[test]
    fn orders_for_him() {
        assert_eq!(asked("¡Escóndete!"), Some(true));
        assert_eq!(asked("  sal de ahí "), Some(false));
        assert_eq!(asked("esconde el archivo"), None);
    }
    #[test]
    fn he_tells_the_first_sentence() {
        assert_eq!(notice("\n## **Listo**: mira [la nota](a.md)\nmás", false), "Ya tengo tu respuesta: Listo: mira la nota");
        assert_eq!(notice("```\n```", false), "Ya tengo tu respuesta.");
        assert_eq!(notice("Listo", true), "No pude terminar. Mira qué pasó en el chat.");
        assert!(notice(&"palabra ".repeat(30), false).ends_with("palabra…"));
    }
}

#[cfg(test)]
mod activity_tests {
    use super::{Activity, acting};
    use bruh_core::model::{Kind, Step};
    #[test]
    fn files_the_web_changes_and_making_have_their_colours() {
        let of = |tool: &str, kind| acting(Step { tool: tool.into(), kind, ..Step::default() }.doing());
        assert_eq!([of("read", Kind::Tool), of("websearch", Kind::Tool), of("filechange", Kind::Edit), of("generate_image", Kind::Tool), of("grep", Kind::Tool)],
            [Activity::Files, Activity::Web, Activity::Changing, Activity::Creating, Activity::Search]);
        // What was saved without the name is told by its kind.
        assert_eq!([of("", Kind::Command), of("", Kind::Edit), of("", Kind::Thinking)], [Activity::Terminal, Activity::Editing, Activity::Thinking]);
    }
}
