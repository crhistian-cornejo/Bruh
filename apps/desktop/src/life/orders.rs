//! What Bruh obeys by himself, without any model: the short orders for the computer (`Quick.swift`), his own commands
//! (`Brain.receive`) and the questions about the music (`MusicAsk`). Anything else goes on as always.
use crate::{room::{Room, Side}, room::settings, stage::{self, Page}};
use bruh_core::{desk::Desk, model::Access};
use bruh_hands::quick::{Music as Tune, Order};
use bruh_system::{chime::Chime, music::{Control, MusicAsk, Summary, players}};
use gpui::*;
use std::time::Duration;

/// Orders for Bruh itself that do not wait for the task in progress (`Brain.instant`).
const INSTANT: [&str; 14] = ["cancela", "para", "detente", "ajustes", "abre ajustes", "musica", "abre musica", "muestra los agentes", "abre los agentes",
    "muestra la actividad", "revisar cambios", "muestra los cambios", "muestra el diff", "muestra la musica"];

#[derive(Debug, PartialEq)]
enum Own<'a> { Listen, Cancel, Settings, Chat, Agents, Music, Preview, Follow, Fresh, Review, Quiet, Show(&'a str, bool) }

/// Lowercase, without accents nor the marks around it, as `Brain.receive` compares.
fn folded(text: &str) -> String {
    let line: String = text.trim().to_lowercase().chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', 'ñ' => 'n', c => c }).collect();
    line.trim_matches(|c: char| c.is_ascii_punctuation() && c != '/' || "¡¿«»…".contains(c)).to_owned()
}
fn own<'a>(command: &str, text: &'a str) -> Option<Own<'a>> {
    Some(match command {
        "abre" => Own::Listen,
        "cancela" | "para" | "detente" => Own::Cancel,
        "ajustes" | "abre ajustes" => Own::Settings,
        "abre la burbuja" | "abre el chat" | "muestra el texto" | "muestra la transcripcion" => Own::Chat,
        c if c.starts_with("abre un bubble") || c.starts_with("abre el bubble") => Own::Chat,
        "muestra la actividad" | "muestra los agentes" | "abre los agentes" => Own::Agents,
        "abre musica" | "musica" | "muestra la musica" | "/musica" => Own::Music,
        "baila" | "prueba el baile" => Own::Preview,
        "sigue la musica" | "baila con la musica" => Own::Follow,
        "nueva conversacion" | "nuevo chat" => Own::Fresh,
        "revisar cambios" | "muestra los cambios" | "muestra el diff" => Own::Review,
        "deja de bailar" => Own::Quiet,
        c => {
            let press = c.starts_with("haz clic en ");
            let head = if press { "haz clic en " } else if c.starts_with("muestrame donde esta ") { "muestrame donde esta " } else { return None };
            // The name keeps its capitals and accents: the same number of letters was taken from the front.
            let at = text.char_indices().nth(head.len()).map(|(i, _)| i)?;
            Own::Show(text[at..].trim_end_matches(['.', '?', '!']), press)
        }
    })
}

/// «@Safari abre»: the app named with «@» and an order to open it (`ScreenGuide.run`).
fn named<'a>(words: &str, apps: &'a [bruh_hands::platform::Installed]) -> Option<&'a bruh_hands::platform::Installed> {
    let rest = words.strip_prefix('@')?;
    apps.iter().filter(|a| rest.to_lowercase().starts_with(&a.name.to_lowercase()))
        .filter(|a| rest.get(a.name.len()..).is_some_and(|r| ["abre", "abrir", "abre la app", "abrir app", "activar", "muestra", "abrelo"].contains(&folded(r).as_str())))
        .max_by_key(|a| a.name.len())
}

/// Takes the words for itself when they are an order it can obey. `true` when it did.
pub fn told(room: &mut Room, words: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if words.starts_with('@') && room.files.is_empty() {
        let apps = room.body.hands.installed();
        if let Some(app) = named(words, &apps) { let order = Order::Open(app.clone()); obey(room, words, order, cx); return true; }
    }
    // With something attached, quoted, mentioned or aimed at, the words are for the model.
    if room.goal || room.comparing || !room.files.is_empty() || crate::speech::holds(room) || crate::canvas::pointed(room).is_some() || words.contains('@') || words.trim().is_empty() { return false; }
    let command = folded(words);
    let access = room.of(|c| c.access).unwrap_or(room.new.access);
    // Orders for the computer go first, as `desktopCommand` does, and they do not wait for a task in progress.
    if access != Access::Read && let Some(order) = room.body.hands.order(words) {
        // «Sigue la música» also asks him to dance along when nothing was paused.
        if !matches!(order, Order::Music(Tune::Play) if command == "sigue la musica" && room.music.is_none()) { obey(room, words, order, cx); return true; }
    }
    if room.live() && !INSTANT.contains(&command.as_str()) { return false; }
    if let Some(what) = own(&command, words) { act(room, words, what, window, cx); return true; }
    if let Some(ask) = MusicAsk::parse(words) { music(room, words, ask, cx); return true; }
    false
}

/// The conversation in front, born if it was not.
fn here(room: &mut Room) -> String {
    match &room.chat { Some(id) => id.clone(), None => { let id = room.desk.start(room.new.clone()); room.chat = Some(id.clone()); id } }
}
fn answer(room: &mut Room, words: &str, said: &str, failed: bool, cx: &mut Context<Room>) {
    let id = here(room);
    room.desk.exchange(&id, words, said, failed);
    room.list.scroll_to_end();
    cx.notify();
}
/// Something that takes seconds: the conversation shows it at work and it can be stopped.
fn slow(room: &mut Room, words: &str, work: impl FnOnce(&Desk, &str) -> Result<String, String> + Send + 'static, cx: &mut Context<Room>) {
    let id = here(room);
    let Some((turn, _)) = room.desk.planning(&id, words) else { return };
    let desk = room.desk.clone();
    std::thread::spawn(move || {
        let said = work(&desk, &id).unwrap_or_else(|why| why);
        desk.answered(&id, &turn, &said);
    });
    room.list.scroll_to_end();
    cx.notify();
}

fn obey(room: &mut Room, words: &str, order: Order, cx: &mut Context<Room>) {
    room.body.chimes.play(Chime::Send);
    match order {
        Order::Music(what) => { let said = tune(room, what); answer(room, words, &said, false, cx); }
        Order::Play(what) => {
            let body = room.body.clone();
            slow(room, words, move |_, _| body.play(&what), cx)
        }
        Order::Liked(number) => slow(room, words, move |_, _| bruh_system::music::liked(number), cx),
        order => {
            let (hands, id, asked) = (room.body.hands.clone(), here(room), words.to_owned());
            let desk = room.desk.clone();
            std::thread::spawn(move || { let said = hands.obey(order); desk.exchange(&id, &asked, &said, false); });
            cx.notify();
        }
    }
}
/// Play, pause, next and the rest, with the player that is followed or the one that is open.
fn tune(room: &mut Room, what: Tune) -> String {
    let control = match what { Tune::Play => Control::Play, Tune::Pause => Control::Pause, Tune::Next => Control::Next, Tune::Previous => Control::Previous, Tune::Shuffle => Control::Shuffle, Tune::Repeat => Control::Repeating };
    let song = room.music.as_ref().and_then(|m| m.view.song.as_ref().map(|s| (s.shuffle, s.repeating)));
    match &mut room.music {
        Some(m) => m.control(control),
        None => { std::thread::spawn(move || { let p = players(); let app = if p.open("Music") && !p.open("Spotify") { "Music" } else { "Spotify" }; if p.open(app) || control.opens() && p.launch(app) { let _ = p.read(app, control); } }); }
    }
    if room.music.is_some() && song.is_none() && control != Control::Play { return t!("No encontré música sonando.").into(); }
    match what {
        Tune::Next => t!("Siguiente."), Tune::Previous => t!("Anterior."), Tune::Pause => t!("En pausa."), Tune::Play => t!("Sonando."),
        Tune::Shuffle => if song.is_some_and(|s| s.0) { t!("Aleatorio quitado.") } else { t!("Aleatorio puesto.") },
        Tune::Repeat => if song.is_some_and(|s| s.1) { t!("Repetir quitado.") } else { t!("Repetir puesto.") },
    }.into()
}

fn act(room: &mut Room, words: &str, what: Own, window: &mut Window, cx: &mut Context<Room>) {
    match what {
        Own::Listen => answer(room, words, t!("Te escucho. ¿Qué necesitas?"), false, cx),
        Own::Cancel => { room.stop(cx); room.body.chimes.play(Chime::Stop); answer(room, words, t!("Cancelado."), false, cx); }
        Own::Settings => { stage::open(room, Page::Chat, window, cx); room.side = Some(Side::Settings); room.open_page(settings::Page::General, cx); }
        Own::Chat => stage::open(room, Page::Chat, window, cx),
        Own::Agents => stage::open(room, Page::Agents, window, cx),
        Own::Music => stage::open(room, Page::Music, window, cx),
        Own::Preview => {
            if room.music.is_none() { room.tune(true, cx); }
            if let Some(m) = &mut room.music { m.preview(); }
            crate::float::react(room, bruh_figure::Mood::Delighted, cx);
            answer(room, words, t!("¡Vamos! Seis segundos a 128 BPM."), false, cx);
        }
        Own::Follow => {
            if room.music.is_none() { room.tune(true, cx); }
            let problem = room.music.as_mut().map(|m| { m.start(); m.view.problem.clone() }).unwrap_or_default();
            if !problem.is_empty() { answer(room, words, &problem, true, cx); }
        }
        Own::Fresh => room.show(None, window, cx),
        Own::Review => crate::review::open(room, None, None, cx),
        Own::Quiet => { if let Some(m) = &mut room.music { m.stop(false); } cx.notify(); }
        Own::Show(target, press) => show(room, words, target.to_owned(), press, cx),
    }
}
/// «Muéstrame dónde está X» and «haz clic en X», straight to the hands (`Brain.show`).
fn show(room: &mut Room, words: &str, target: String, press: bool, cx: &mut Context<Room>) {
    let body = room.body.clone();
    slow(room, words, move |_, chat| {
        let reply = body.act(chat, if press { "click" } else { "point_at" }, &serde_json::json!({"target": target}));
        match reply {
            Ok(all) => { let said = all.first().map(|c| c.text().to_owned()).unwrap_or_default(); Ok(if press { said } else { said.split(" El usuario ya").next().unwrap_or("").to_owned() }) }
            Err(why) => Err(why.split(" Usa look_at").next().unwrap_or(t!("No se pudo.")).to_owned()),
        }
    }, cx);
}

fn music(room: &mut Room, words: &str, ask: MusicAsk, cx: &mut Context<Room>) {
    if room.music.is_none() { room.tune(true, cx); }
    let Some(m) = &mut room.music else { return };
    let said = match ask {
        MusicAsk::Playing => MusicAsk::now_playing(m.view.song.as_ref(), m.listening.now.as_ref(), m.view.elsewhere.as_ref()),
        MusicAsk::Keep => m.keep_playing(),
        MusicAsk::Today => MusicAsk::today(&Summary::new(m.listening.plays(), crate::tunes::since_today())),
        MusicAsk::Recommend => {
            m.recommend();
            let id = here(room);
            let desk = room.desk.clone();
            let Some((turn, hand)) = desk.planning(&id, words) else { return };
            cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(Duration::from_millis(300)).await;
                if hand.stopped() { return desk.dropped(&id, &turn); }
                let Ok(found) = this.update(cx, |room, _| room.music.as_ref().map(|m| (!m.view.picking).then(|| m.view.picks.clone()))) else { return };
                match found { Some(None) => {} Some(Some(picks)) => return desk.answered(&id, &turn, &MusicAsk::picks(&picks)), None => return desk.dropped(&id, &turn) }
            }).detach();
            room.list.scroll_to_end();
            return cx.notify();
        }
    };
    answer(room, words, &said, false, cx);
}

#[cfg(test)]
mod tests {
    use super::{Own, folded, own};

    #[test]
    fn his_own_commands() {
        let said = |text: &'static str| own(&folded(text), text);
        assert_eq!([said("¡Cancela!"), said("Abre Ajustes."), said("abre el chat"), said("Nueva conversación"), said("/música")], [Some(Own::Cancel), Some(Own::Settings), Some(Own::Chat), Some(Own::Fresh), Some(Own::Music)]);
        assert_eq!(said("Haz clic en Enviar."), Some(Own::Show("Enviar", true)));
        assert_eq!(said("Muéstrame dónde está Configuración"), Some(Own::Show("Configuración", false)));
        assert_eq!([said("para qué sirve esto"), said("abre ajustes del proyecto y cambia el puerto")], [None, None]);
    }
}
