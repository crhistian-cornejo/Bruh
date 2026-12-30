//! Making (`Atelier+Making.swift`): what the box sends to the models and what is done with what they answer. Each one runs in a
//! client of its own that can only read, on a thread of its own, and is stopped with its hand.
use super::{refs, studio::{Studio, Work}};
use crate::room::Room;
use bruh_core::{board::{Board, Kind, Piece, Role, design, make::{self, Cast, Maker}, store as boards}, clients::{self, Ask}, hand::Hand, model::{Access, Client, Engine}};
use bruh_system::chime::Chime;
use futures::{StreamExt, channel::mpsc};
use gpui::{Context, Window};
use std::{path::{Path, PathBuf}, sync::{Arc, OnceLock}, time::Duration};

/// Which clients are in this machine, looked for once off the thread of the window.
static CLIENTS: OnceLock<Vec<Client>> = OnceLock::new();
pub fn look_for_clients(cx: &mut Context<Room>) {
    if CLIENTS.get().is_some() { return; }
    cx.spawn(async move |this, cx| {
        let found = cx.background_executor().spawn(async move { Client::ALL.into_iter().filter(|c| *c != Client::Cursor && c.find().is_some()).collect::<Vec<_>>() }).await;
        let _ = CLIENTS.set(found);
        let _ = this.update(cx, |_, cx| cx.notify());
    }).detach();
}
pub fn installed(client: Client) -> bool { CLIENTS.get().is_none_or(|c| c.contains(&client)) }

/// Whether Flow can be asked: turned on in «Conectores», and with its connector in this machine.
static FLOW: OnceLock<bool> = OnceLock::new();
pub fn flows(room: &Room) -> bool { room.body.prefs.on("flow", false) && *FLOW.get_or_init(|| bruh_core::flow::Server::own().is_some()) }
fn can(room: &Room, maker: Maker) -> bool { match maker { Maker::By(client) => installed(client), Maker::Flow => flows(room) } }
/// Keeps the chosen models among those that can draw, with at least one when there is any.
pub fn settle(room: &mut Room) {
    let front = room.of(|c| c.engine.clone()).unwrap_or_else(|| room.new.engine.clone());
    let offered = crate::typing::catalog::offered(room.parts.clients.lists(), &room.parts.clients.missing);
    let Some(s) = &mut room.parts.canvas.studio else { return };
    let mut kept: Vec<Engine> = vec![];
    for e in &s.engines { if installed(e.client) && !kept.iter().any(|k| k.client == e.client && k.model == e.model) { kept.push(e.clone()); } }
    if kept.is_empty() {
        // The model of the conversation; on automatic, the one its client is asked for, thinking hard (`available` in `Atelier.swift`).
        let first = if installed(front.client) && !front.model.is_empty() { Some(front) } else {
            let family = match front.client { Client::Claude => "opus", Client::Codex => "astra", _ => "" };
            offered.iter().find(|(c, m)| *c == front.client && installed(*c) && m.id.contains(family)).or_else(|| offered.iter().find(|(c, _)| installed(*c)))
                .map(|(c, m)| crate::typing::catalog::choose(*c, m, &Engine::new(*c, "", "high")))
        };
        kept.extend(first);
    }
    s.engines = kept;
}
pub fn name(engine: &Engine, lists: &bruh_core::catalog::Lists) -> String { if engine.model.is_empty() { crate::typing::catalog::title(engine.client).into() } else { crate::typing::catalog::short(&engine.model, engine.client, lists) } }
/// What the box sends: the words of a note, or the making of a picture or a clip.
pub fn send(room: &mut Room, text: String, window: &mut Window, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    s.notice.clear();
    // An address in the request is looked at first, as if it had been added.
    for link in design::links(&text) { refs::refer_link(room, link, window, cx); }
    go(room, text.trim().to_owned(), cx);
}
/// What waited for its references goes once they are all looked at.
pub fn resume(room: &mut Room, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    if s.refs.iter().all(refs::Reference::ready) { if let Some(text) = s.held.take() { s.notice.clear(); go(room, text, cx); } }
}

fn notes(b: &Board, id: &str) -> Vec<String> { b.sources(id).iter().filter(|p| p.kind == Kind::Text && !p.prompt.is_empty()).map(|p| p.prompt.clone()).collect() }

fn go(room: &mut Room, text: String, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    if !s.refs.iter().all(refs::Reference::ready) {
        s.notice = tf!("Mirando {what}…", what = s.refs.iter().filter(|r| !r.ready()).map(refs::Reference::name).collect::<Vec<_>>().join(", "));
        s.held = Some(text);
        return cx.notify();
    }
    let files: Vec<PathBuf> = s.refs.iter().filter_map(|r| r.file.clone()).collect();
    let Some(pick) = s.pick.clone() else { return };
    let Some(piece) = s.board.piece(&pick.piece).cloned() else { return };
    if s.works.get(&piece.id).is_some_and(|w| !w.bad) { return; }
    if !matches!(piece.kind, Kind::Text | Kind::Film) { s.refs.clear(); }
    match piece.kind {
        Kind::Text => s.update(&piece.id, Some(t!("Escribir la nota")), |p| p.prompt = text),
        // A design is made by the conversation, in sight and by parts.
        Kind::Film | Kind::Page => {}
        _ => paint(room, &piece.id, text, files, cx),
    }
    cx.notify();
}

/// How one job of a client ends.
enum Said { End(clients::End), Late }
fn job(engine: Engine, prompt: String, files: Vec<PathBuf>, folder: PathBuf, limit: u64, draws: bool, cx: &mut Context<Room>) -> (Arc<Hand>, mpsc::UnboundedReceiver<Said>) {
    let hand = Arc::new(Hand::default());
    let (tell, told) = mpsc::unbounded::<Said>();
    let ask = Ask { engine, prompt, folder, access: Access::Read, draws, files: files.into_iter().map(|f| f.to_string_lossy().into_owned()).collect(), ..Ask::default() };
    let (held, late) = (hand.clone(), tell.clone());
    let timer = cx.background_executor().timer(Duration::from_secs(limit));
    let watch = cx.background_executor().spawn(async move { timer.await; let _ = late.unbounded_send(Said::Late); held.stop(); });
    let working = hand.clone();
    std::thread::spawn(move || {
        let _ = std::fs::create_dir_all(&ask.folder);
        let end = clients::run(&ask, &working, &mut |_| {});
        let _ = tell.unbounded_send(Said::End(end));
        // The clock goes with the job.
        drop(watch);
    });
    (hand, told)
}

fn fail(room: &mut Room, id: &str, engine: Option<Engine>, why: &str, cx: &mut Context<Room>) {
    room.parts.canvas.ui.shots.drafts.remove(id);
    let Some(s) = &mut room.parts.canvas.studio else { return };
    if why == t!("Cancelado") || why == "Cancelado" {
        s.works.remove(id);
        if s.board.piece(id).is_some_and(|p| p.kind == Kind::Page && p.html.is_empty()) { s.erase(id); }
    } else { s.works.insert(id.to_owned(), Work { engine, status: why.chars().take(280).collect(), bad: true, hand: None, makes: false }); }
    cx.notify();
}

impl Studio {
    pub fn stop(&mut self, id: &str) {
        let Some(work) = self.works.remove(id) else { return };
        if let Some(hand) = &work.hand { hand.stop(); }
        // A design that never began leaves no empty frame.
        if !work.bad && self.board.piece(id).is_some_and(|p| p.kind == Kind::Page && p.html.is_empty()) { self.adjust(|b| b.remove(id)); }
    }
}

// MARK: Pictures and video

/// Where the choice of the maker is kept. It is the user's, for every canvas.
pub fn key(kind: Kind) -> &'static str { if kind == Kind::Video { "canvas.filmer" } else { "canvas.painter" } }
/// Who makes it: the one chosen, or the one of the model of the canvas when it can.
pub fn maker(room: &Room, kind: Kind) -> Option<Maker> {
    let there: Vec<Maker> = make::makers(kind).iter().copied().filter(|m| can(room, *m)).collect();
    if there.contains(&Maker::Flow) && room.body.prefs.get::<String>(key(kind)).is_some_and(|k| k == make::FLOW) { return Some(Maker::Flow); }
    let front = room.parts.canvas.studio.as_ref().and_then(|s| s.engines.first()).map(|e| e.client);
    room.body.prefs.get::<Client>(key(kind)).into_iter().chain(front).map(Maker::By).find(|m| there.contains(m)).or_else(|| there.first().copied())
}
/// Who writes the whole prompt first. Nobody when the user wants his words as they are.
pub fn writer(room: &Room) -> Option<Engine> {
    let prefs = &room.body.prefs;
    if !prefs.on("canvas.writes", true) { return None; }
    if let Some(kept) = prefs.get::<Engine>("canvas.writer").filter(|e| installed(e.client)) { return Some(kept); }
    let mut engine = room.parts.canvas.studio.as_ref()?.engines.first()?.clone();
    // To write a paragraph it does not have to think long.
    if crate::typing::catalog::levels(&engine, room.parts.clients.lists()).iter().any(|l| l == "low") { engine.effort = "low".into(); }
    Some(engine)
}
/// Whether this job is still the one of that piece: it may have been stopped, or the canvas changed for another.
fn mine(room: &Room, board: &str, id: &str, hand: &Arc<Hand>) -> bool {
    room.parts.canvas.studio.as_ref().is_some_and(|s| s.board.id == board && s.works.get(id).is_some_and(|x| x.hand.as_ref().is_some_and(|h| Arc::ptr_eq(h, hand))))
}

pub(super) fn paint(room: &mut Room, id: &str, text: String, extra: Vec<PathBuf>, cx: &mut Context<Room>) {
    settle(room);
    let writer = writer(room);
    let Some(kind) = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(id)).map(|p| p.kind) else { return };
    let maker = maker(room, kind);
    let Some(s) = &mut room.parts.canvas.studio else { return };
    let only = std::mem::take(&mut s.only);
    s.update(id, None, |p| p.prompt = text);
    let Some(piece) = s.board.piece(id).cloned() else { return };
    let (notes, cast) = (notes(&s.board, id), make::cast(&s.board, id));
    if make::said(&piece, &notes).is_empty() && (cast.is_empty() || writer.is_none()) && piece.detail.is_empty() { s.notice = t!("Escribe qué quieres ver, o conecta una nota").into(); return; }
    if only && writer.is_none() { s.notice = t!("Elige antes qué modelo escribe el prompt").into(); return; }
    if !only {
        if let Some(waiting) = cast.iter().find(|c| c.file.is_empty()) { s.notice = tf!("Genera antes «{name}», que está conectada", name = waiting.name); return; }
        let Some(maker) = maker else {
            s.notice = if kind == Kind::Video { t!("Para crear vídeos conecta Grok o activa Google Flow en Ajustes. Mientras, puedes escribir el prompt y copiarlo.").into() } else { t!("Para crear imágenes conecta ChatGPT, Gemini o Grok en Ajustes").into() };
            return;
        };
        let (many, most) = (cast.iter().filter(|c| c.role == Role::Look).count() + extra.len(), maker.most(kind));
        if many > most { s.notice = tf!("{maker} mira hasta {n} imágenes a la vez. Desconecta alguna.", maker = maker.name(), n = most); return; }
    }
    let key = make::key(&piece, &notes, &cast);
    match writer {
        Some(engine) if only || piece.detail.trim().is_empty() || piece.wrote != key => write_prompt(room, piece, &notes, &cast, engine, extra, key, only, cx),
        Some(_) => create(room, id, piece.detail, extra, cx),
        None => create(room, id, make::said(&piece, &notes), extra, cx),
    }
}
/// The model that writes turns the few words into the whole prompt, and what makes it goes after.
#[allow(clippy::too_many_arguments)]
fn write_prompt(room: &mut Room, piece: Piece, notes: &[String], cast: &[Cast], engine: Engine, extra: Vec<PathBuf>, key: String, only: bool, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    let (board, folder) = (s.board.id.clone(), boards::folder(&s.home, &s.board.id));
    // It looks at the same pictures; of a clip, at its still.
    let mut files: Vec<PathBuf> = cast.iter().filter_map(|c| if c.kind == Kind::Video { s.board.piece(&c.piece)?.poster.clone() } else { Some(c.file.clone()).filter(|f| !f.is_empty()) }).map(|f| folder.join(f)).collect();
    files.extend(extra.iter().cloned());
    files.truncate(8);
    let (hand, mut told) = job(engine.clone(), make::brief(&piece, notes, cast), files, folder, 240, false, cx);
    s.works.insert(piece.id.clone(), Work { engine: Some(engine.clone()), status: t!("Escribiendo el prompt").into(), bad: false, hand: Some(hand.clone()), makes: false });
    cx.notify();
    let id = piece.id;
    cx.spawn(async move |this, cx| {
        let mut late = false;
        let end = loop { match told.next().await { Some(Said::End(end)) => break end, Some(Said::Late) => late = true, None => return } };
        super::within(&this, cx, &board, |room, cx| {
            if !mine(room, &board, &id, &hand) { return; }
            let detail = if end.ok { make::clean(&end.text) } else { String::new() };
            if detail.is_empty() {
                let why = if late { t!("Tardó demasiado").into() } else if end.stopped { t!("Cancelado").into() } else if end.ok { t!("No devolvió un prompt").into() } else { end.text };
                return fail(room, &id, Some(engine), &why, cx);
            }
            let Some(s) = &mut room.parts.canvas.studio else { return };
            s.update(&id, None, |p| (p.detail, p.wrote) = (detail.clone(), key));
            s.works.remove(&id);
            if only { room.body.chimes.play(Chime::Made); cx.notify(); } else { create(room, &id, detail, extra, cx); }
        });
    }).detach();
}
/// A picture of a clip where another begins or ends.
fn frame_of(clip: &Path, end: bool, place: &Path) -> Option<PathBuf> {
    use bruh_system::film;
    let long = film::length(clip)?;
    // The very last instant has no picture in some files.
    let frame = if end { film::still(clip, long - 0.05).or_else(|| film::still(clip, long - 0.4)) } else { film::still(clip, 0.0) }?;
    std::fs::create_dir_all(place).ok()?;
    let out = place.join(format!("{}-{}.jpg", clip.file_stem()?.to_string_lossy(), if end { "fin" } else { "inicio" }));
    picture_of(frame, &out).map(|_| out)
}
/// Writes it down, and says its size.
fn picture_of(f: bruh_system::film::Frame, out: &Path) -> Option<(u32, u32)> {
    let rgb: Vec<u8> = f.bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    image::RgbImage::from_raw(f.width, f.height, rgb)?.save(out).ok()?;
    Some((f.width, f.height))
}
/// The still of a clip that is kept in the folder of a canvas, beside it, with its size.
pub fn still_of(folder: &Path, file: &str) -> Option<(String, (u32, u32))> {
    let path = folder.join(file);
    let name = format!("{}-cartel.jpg", Path::new(file).file_stem()?.to_string_lossy());
    let size = picture_of(bruh_system::film::poster(&path, bruh_system::film::length(&path).unwrap_or_default())?, &folder.join(&name))?;
    Some((name, size))
}

/// The one that makes it is asked, with the whole prompt and the pictures it is made with.
fn create(room: &mut Room, id: &str, text: String, extra: Vec<PathBuf>, cx: &mut Context<Room>) {
    let Some(maker) = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(id)).map(|p| p.kind).and_then(|k| maker(room, k)) else { return };
    let Some(s) = &mut room.parts.canvas.studio else { return };
    let Some(piece) = s.board.piece(id).cloned() else { return };
    // Only its tool matters: the model that calls it is the quick one.
    let client = match maker { Maker::By(client) => client, Maker::Flow => Client::default() };
    let engine = Engine { client, model: if client == Client::Codex { "gpt-6.2-sol".into() } else { String::new() }, effort: "low".into() };
    let (board, folder, cast) = (s.board.id.clone(), boards::folder(&s.home, &s.board.id), make::cast(&s.board, id));
    // Its place while the pictures are being got ready, so it can be stopped too.
    let waiting = Arc::new(Hand::default());
    let work = |hand: &Arc<Hand>| Work { engine: (maker != Maker::Flow).then(|| engine.clone()), status: t!("Creando").into(), bad: false, hand: Some(hand.clone()), makes: true };
    s.works.insert(id.to_owned(), work(&waiting));
    cx.notify();
    let id = id.to_owned();
    let video = piece.kind == Kind::Video;
    let (began, going) = (work(&waiting), engine.clone());
    cx.spawn(async move |this, cx| {
        let ready = cx.background_executor().spawn({ let folder = folder.clone(); let place = std::env::temp_dir().join("bruh-lienzo"); async move {
            cast.into_iter().map(|c| {
                let path = folder.join(&c.file);
                let path = if c.kind == Kind::Video { frame_of(&path, c.role != Role::Last, &place)? } else { path };
                Some((c, path.to_string_lossy().into_owned()))
            }).collect::<Option<Vec<_>>>()
        } }).await;
        let started = super::within(&this, cx, &board, |room, cx| {
            if !mine(room, &board, &id, &waiting) { return None; }
            let Some(given) = ready else { fail(room, &id, Some(engine.clone()), t!("No pude leer uno de los vídeos conectados"), cx); return None };
            let extra: Vec<String> = extra.iter().map(|f| f.to_string_lossy().into_owned()).collect();
            if maker == Maker::Flow {
                match make::scene(&piece, &text, &make::Hands { cast: &given, extra: &extra }) { Ok(scene) => flow(id.clone(), board.clone(), scene, waiting.clone(), cx), Err(why) => fail(room, &id, None, &why, cx) }
                return None;
            }
            let ask = make::order(client, &piece, &text, &make::Hands { cast: &given, extra: &extra });
            let used: Vec<String> = given.into_iter().map(|g| g.1).chain(extra).collect();
            // ChatGPT draws from what it is shown; the others open the files by themselves.
            let shown = if client == Client::Codex { used.iter().map(PathBuf::from).collect() } else { vec![] };
            let (hand, told) = job(going, ask, shown, folder, if video { 1200 } else { 600 }, true, cx);
            if let Some(s) = &mut room.parts.canvas.studio { s.works.insert(id.clone(), Work { hand: Some(hand.clone()), ..began }); }
            Some((hand, told, used))
        });
        let Some(Some((hand, mut told, used))) = started else { return };
        let mut late = false;
        let end = loop { match told.next().await { Some(Said::End(end)) => break end, Some(Said::Late) => late = true, None => return } };
        // The last file it speaks of that is really there, and is not one of those it was given.
        let made = if end.ok { let text = end.text.clone(); cx.background_executor().spawn(async move { make::found(&text, video).into_iter().rfind(|f| !used.contains(f) && Path::new(f).is_file()) }).await } else { None };
        super::within(&this, cx, &board, |room, cx| {
            if !mine(room, &board, &id, &hand) { return; }
            if let Some(made) = made { return arrive(room, &id, PathBuf::from(made), maker, cx); }
            let why: String = if late { t!("Tardó demasiado").into() } else if end.stopped { t!("Cancelado").into() }
                else if video && make::private(&end.text) {
                    if let Some(s) = &mut room.parts.canvas.studio { s.notice = t!("Grok no crea vídeos con su modo privado activado. Se cambia en Grok con /privacy: sin él, xAI puede guardar lo que le envías.").into(); }
                    t!("El modo privado de Grok no lo permite").into()
                }
                else if !end.ok { end.text } else if video { t!("No devolvió un vídeo").into() } else { t!("No devolvió una imagen").into() };
            fail(room, &id, Some(engine), &why, cx)
        });
    }).detach();
}
/// Flow makes it on its page: one at a time, and it can take minutes.
fn flow(id: String, board: String, scene: bruh_core::flow::Scene, hand: Arc<Hand>, cx: &mut Context<Room>) {
    cx.spawn(async move |this, cx| {
        let work = hand.clone();
        let (tell, told) = futures::channel::oneshot::channel();
        // On a thread of its own: it waits for minutes, and those of the app are few.
        std::thread::spawn(move || { let _ = tell.send(match bruh_core::flow::Server::own() { Some(server) => bruh_core::flow::make(&scene, &server, &work), None => Err(t!("Falta el conector de Flow o Node en este equipo.").into()) }); });
        let Ok(made) = told.await else { return };
        super::within(&this, cx, &board, |room, cx| if mine(room, &board, &id, &hand) { match made { Ok(file) => arrive(room, &id, file, Maker::Flow, cx), Err(why) => fail(room, &id, None, &why, cx) } });
    }).detach();
}
/// Asks it how it is, for the settings: it opens its window if it was closed.
pub fn check_flow(room: &mut Room, cx: &mut Context<Room>) {
    if room.parts.canvas.flow.as_deref() == Some("") { return; }
    room.parts.canvas.flow = Some(String::new());
    cx.notify();
    cx.spawn(async move |this, cx| {
        let (tell, told) = futures::channel::oneshot::channel();
        std::thread::spawn(move || { let _ = tell.send(match bruh_core::flow::Server::own() { Some(server) => bruh_core::flow::check(&server), None => Err(t!("Falta el conector de Flow o Node en este equipo.").into()) }); });
        let said = match told.await { Ok(Ok(Some(n))) => tf!("Conectado. Te quedan {n} créditos.", n = n), Ok(Ok(None)) => t!("Conectado").into(), Ok(Err(why)) => why, Err(_) => return };
        let _ = this.update(cx, |room, cx| { room.parts.canvas.flow = Some(said); cx.notify(); });
    }).detach();
}
fn arrive(room: &mut Room, id: &str, made: PathBuf, maker: Maker, cx: &mut Context<Room>) {
    let Some(s) = &room.parts.canvas.studio else { return };
    let (home, board) = (s.home.clone(), s.board.id.clone());
    let video = s.board.piece(id).is_some_and(|p| p.kind == Kind::Video);
    let id = id.to_owned();
    cx.spawn(async move |this, cx| {
        let kept = cx.background_executor().spawn({ let (home, board) = (home.clone(), board.clone()); async move {
            let file = boards::keep(&home, &board, &made).ok()?;
            let folder = boards::folder(&home, &board);
            let (poster, size) = if video { still_of(&folder, &file).map_or((None, None), |(p, s)| (Some(p), Some(s))) } else { (None, image::image_dimensions(folder.join(&file)).ok()) };
            Some((file, poster, size))
        } }).await;
        super::within(&this, cx, &board, |room, cx| {
            if !room.parts.canvas.studio.as_ref().is_some_and(|s| s.board.id == board && s.works.contains_key(&id)) { return; }
            let Some((file, poster, size)) = kept else { return fail(room, &id, None, t!("No se pudo guardar el archivo"), cx) };
            let Some(s) = &mut room.parts.canvas.studio else { return };
            let Some(mut piece) = s.board.piece(&id).cloned() else { return };
            s.works.remove(&id);
            let said = piece.prompt.clone();
            piece.renew(&said, |p| {
                (p.file, p.poster) = (Some(file), poster);
                (p.client, p.model) = match maker { Maker::By(client) => (Some(client), None), Maker::Flow => (None, Some(make::FLOW.into())) };
                // It takes the shape of what arrived, keeping its width.
                if let Some((w, h)) = size { p.h = (p.w * h.max(1) as f64 / w.max(1) as f64).round(); }
            });
            if [bruh_lang::Lang::Es, bruh_lang::Lang::En, bruh_lang::Lang::Zh].iter().any(|l| piece.name == bruh_lang::in_lang(*l, piece.kind.named())) {
                // Without words of the user, it is called as those who are in it.
                let cast = make::cast(&s.board, &id);
                let name: String = if piece.prompt.is_empty() { cast.iter().take(2).map(|c| c.name.as_str()).collect::<Vec<_>>().join(" + ") }
                    else { piece.prompt.lines().next().unwrap_or("").trim().to_owned() };
                let name = bruh_core::titles::short(&name);
                let mut letters = name.chars();
                if let Some(first) = letters.next() { piece.name = first.to_uppercase().chain(letters).collect(); }
            }
            s.edit(&tf!("Crear «{name}»", name = piece.name), |b| if let Some(p) = b.piece_mut(&id) { let at = (p.x, p.y); *p = piece; (p.x, p.y) = at; boards::arrived(&home, b); });
            room.body.chimes.play(Chime::Made);
            cx.notify();
        });
    }).detach();
}

// MARK: SwiftUI

/// The design written again as a SwiftUI view, and then shown with its code.
pub fn turn_swift(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    settle(room);
    let Some(s) = &mut room.parts.canvas.studio else { return };
    let Some(piece) = s.board.piece(id).cloned() else { return };
    super::open::show_code(room, id, super::open::Code::Swift, cx);
    let Some(s) = &mut room.parts.canvas.studio else { return };
    if piece.swift.is_some() || s.busy(id) { return; }
    let Some(engine) = s.engines.first().cloned() else { s.notice = t!("Conecta Claude, ChatGPT o Gemini en Ajustes para diseñar").into(); return };
    let name = design::identifier(&piece.name);
    let prompt = design::swift(&piece.html, &name, None);
    translate(room, piece, engine, prompt, false, cx);
}
/// One request for it. What does not compile is asked for once more, with its errors.
fn translate(room: &mut Room, piece: Piece, engine: Engine, prompt: String, again: bool, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    let (board, id) = (s.board.id.clone(), piece.id.clone());
    let (hand, mut told) = job(engine.clone(), prompt, vec![], boards::folder(&s.home, &board), 900, false, cx);
    s.works.insert(id.clone(), Work { engine: Some(engine.clone()), status: if again { t!("Corrigiendo lo que no compiló") } else { t!("Escribiendo SwiftUI") }.into(), bad: false, hand: Some(hand.clone()), makes: false });
    cx.notify();
    cx.spawn(async move |this, cx| {
        let end = loop { match told.next().await { Some(Said::End(end)) => break end, Some(Said::Late) => {} None => return } };
        // It may have been stopped, or the canvas changed for another, at any time.
        let mine = |room: &Room| room.parts.canvas.studio.as_ref().is_some_and(|s| s.board.id == board && s.works.get(&id).is_some_and(|x| x.hand.as_ref().is_some_and(|h| Arc::ptr_eq(h, &hand))));
        let Some(code) = end.ok.then(|| design::swift_code(&end.text)).flatten() else {
            let why = if end.stopped { t!("Cancelado").into() } else if end.ok { t!("No devolvió código Swift").into() } else { end.text };
            super::within(&this, cx, &board, |room, cx| if mine(room) { fail(room, &id, Some(engine), &why, cx) });
            return;
        };
        super::within(&this, cx, &board, |room, cx| if mine(room) { if let Some(w) = room.parts.canvas.studio.as_mut().and_then(|s| s.works.get_mut(&id)) { w.status = t!("Comprobando que compila").into(); } cx.notify(); });
        let errors = cx.background_executor().spawn({ let code = code.clone(); async move { design::compiles(&code) } }).await;
        super::within(&this, cx, &board, |room, cx| {
            if !mine(room) { return; }
            let wrong = errors.as_deref().filter(|e| !e.is_empty());
            if let Some(errors) = wrong.filter(|_| !again) {
                let prompt = design::swift(&piece.html, &design::identifier(&piece.name), Some((errors, &code)));
                return translate(room, piece, engine, prompt, true, cx);
            }
            let Some(s) = &mut room.parts.canvas.studio else { return };
            s.works.remove(&id);
            if wrong.is_some() { s.notice = t!("El código Swift tiene errores que revisar al compilarlo").into(); }
            else if errors.is_none() { s.notice = if cfg!(target_os = "macos") { t!("Bruh no pudo comprobar que compila: hace falta Xcode") } else { t!("Bruh no pudo comprobar que compila: hace falta un Mac con Xcode") }.into(); }
            // The design may have changed while it was being translated.
            if s.board.piece(&id).is_some_and(|p| p.html == piece.html) { s.update(&id, None, |p| p.swift = Some(code)); }
            room.body.chimes.play(Chime::Made);
            cx.notify();
        });
    }).detach();
}

/// Sample jobs for the script of the photos: nothing is sent to any model.
#[cfg(feature = "puppet")]
pub fn pretend(room: &mut Room, id: &str, status: &str, bad: bool) {
    if let Some(s) = &mut room.parts.canvas.studio { s.works.insert(id.to_owned(), Work { engine: Some(Engine::default()), status: status.into(), bad, hand: None, makes: false }); }
}
