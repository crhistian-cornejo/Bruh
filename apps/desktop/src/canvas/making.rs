//! Making (`Atelier+Making.swift`): what the box sends to the models and what is done with what they answer. Each one runs in a
//! client of its own that can only read, on a thread of its own, and is stopped with its hand.
use super::{refs, studio::{Aim, Pick, Plan, Studio, Work}};
use crate::room::Room;
use bruh_core::{board::{Board, Kind, Piece, Role, Wire, design, make::{self, Cast, Maker}, design::Format, store as boards}, clients::{self, Ask, Heard}, hand::Hand, model::{Access, Client, Engine}};
use bruh_system::chime::Chime;
use futures::{StreamExt, channel::mpsc};
use gpui::{Context, Window};
use std::{path::{Path, PathBuf}, sync::{Arc, OnceLock}, time::{Duration, Instant}};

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
/// Says so when no model can draw, before what was written is taken from the box.
pub fn lacks_model(room: &mut Room) -> bool {
    settle(room);
    let Some(s) = &mut room.parts.canvas.studio else { return true };
    if !s.engines.is_empty() { return false; }
    s.notice = t!("Conecta Claude, ChatGPT o Gemini en Ajustes para diseñar.").into();
    true
}

/// What the box sends: a new design, a change or the making of a picture.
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

/// What the references give a request: the pictures to attach and the words to add.
#[derive(Clone, Default)]
struct Look { files: Vec<PathBuf>, words: String }
fn look(s: &Studio) -> Look {
    let pages: Vec<String> = s.refs.iter().filter(|r| r.link.is_some() && !r.notes.is_empty()).map(|r| r.notes.clone()).collect();
    Look { files: s.refs.iter().filter_map(|r| r.file.clone()).collect(), words: design::look(s.refs.iter().filter(|r| r.link.is_none() && r.file.is_some()).count(), &pages) }
}
fn notes(b: &Board, id: &str) -> Vec<String> { b.sources(id).iter().filter(|p| p.kind == Kind::Text && !p.prompt.is_empty()).map(|p| p.prompt.clone()).collect() }
fn pictures(b: &Board, id: &str) -> Vec<(String, String)> { b.sources(id).iter().filter(|p| matches!(p.kind, Kind::Image | Kind::Character)).filter_map(|p| p.file.as_ref().map(|f| (p.name.clone(), boards::address(f, &b.id)))).collect() }

fn go(room: &mut Room, text: String, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    if !s.refs.iter().all(refs::Reference::ready) {
        s.notice = tf!("Mirando {what}…", what = s.refs.iter().filter(|r| !r.ready()).map(refs::Reference::name).collect::<Vec<_>>().join(", "));
        s.held = Some(text);
        return cx.notify();
    }
    let look = look(s);
    if s.pick.is_none() { if let Some(plan) = s.asked() {
        if text.is_empty() { return; }
        s.plan = None;
        s.refs.clear();
        // The workshop of pictures: the piece is put down with what was asked, and made.
        if plan.kind != Kind::Page {
            s.add(plan.kind, Format::Page, None, None);
            let Some(id) = s.pick.as_ref().map(|p| p.piece.clone()) else { return };
            s.update(&id, None, |p| p.prompt = text.clone());
            paint(room, &id, text, look.files, cx);
            return cx.notify();
        }
        return draw(room, text, plan, look, cx);
    } }
    let Some(pick) = s.pick.clone() else { return };
    let Some(piece) = s.board.piece(&pick.piece).cloned() else { return };
    if s.works.get(&piece.id).is_some_and(|w| !w.bad) { return; }
    if !matches!(piece.kind, Kind::Text | Kind::Film) { s.refs.clear(); }
    match piece.kind {
        Kind::Text => s.update(&piece.id, Some(t!("Escribir la nota")), |p| p.prompt = text),
        Kind::Film => {}
        Kind::Page => {
            if text.is_empty() { return; }
            if piece.html.is_empty() {
                let prompt = design::create(&text, piece.w, piece.h, &notes(&s.board, &piece.id), &pictures(&s.board, &piece.id)) + &look.words;
                let engine = s.engines.first().cloned();
                write(room, Write { id: piece.id, prompt, engine, element: None, again: false, said: String::new(), files: look.files }, cx);
            } else { change(room, piece, pick, text, look, cx); }
        }
        _ => paint(room, &piece.id, text, look.files, cx),
    }
    cx.notify();
}

fn draw(room: &mut Room, want: String, plan: Plan, look: Look, cx: &mut Context<Room>) {
    settle(room);
    let Some(s) = &mut room.parts.canvas.studio else { return };
    let engines = s.engines.clone();
    let mut made: Vec<(String, Engine)> = vec![];
    let (fx, fy, fw, fh) = plan.frame;
    s.edit(&tf!("Diseñar «{name}»", name = want.chars().take(30).collect::<String>()), |b| {
        for (i, engine) in engines.iter().enumerate() {
            let mut piece = Piece::new(Kind::Page, t!("Diseño nuevo"), fx + i as f64 * (fw + 90.0), fy, fw, fh);
            if i > 0 || b.pieces.iter().any(|p| p.x < fx + fw && p.x + p.w > fx && p.y < fy + fh && p.y + p.h > fy) { (piece.x, piece.y) = b.place(fw, fh, made.last().map(|m| m.0.as_str()), false); }
            (piece.prompt, piece.client, piece.model) = (want.clone(), Some(engine.client), Some(engine.model.clone()));
            let id = piece.id.clone();
            b.pieces.push(piece);
            if let Some(from) = &plan.from { if b.allows(from, &id) { b.links.push(Wire::of(from, &id)); } }
            made.push((id, engine.clone()));
        }
    });
    for (id, engine) in made {
        let Some(s) = &room.parts.canvas.studio else { return };
        let prompt = design::create(&want, fw, fh, &notes(&s.board, &id), &pictures(&s.board, &id)) + &look.words;
        write(room, Write { id, prompt, engine: Some(engine), element: None, again: false, said: String::new(), files: look.files.clone() }, cx);
    }
    if let Some(s) = &mut room.parts.canvas.studio { s.aim = Some(Aim::Fit(false)); }
}

fn change(room: &mut Room, piece: Piece, pick: Pick, want: String, look: Look, cx: &mut Context<Room>) {
    settle(room);
    let Some(s) = &mut room.parts.canvas.studio else { return };
    let engines = s.engines.clone();
    // With several models chosen, the others try it on copies beside it.
    for (i, engine) in engines.into_iter().enumerate() {
        let Some(s) = &mut room.parts.canvas.studio else { return };
        let mut target = piece.clone();
        if i > 0 {
            target.id = bruh_core::model::id();
            (target.x, target.y) = s.board.place(piece.w, piece.h, Some(&piece.id), false);
            let copy = target.clone();
            s.edit(&tf!("Otra versión de «{name}»", name = piece.name), |b| b.pieces.push(copy));
        }
        match pick.n {
            Some(n) => {
                let (id, source, want, look) = (target.id.clone(), piece.html.clone(), want.clone(), look.clone());
                let script = format!("(()=>{{source.x={};return piece('x',{n})}})()", serde_json::json!(source));
                super::shot::call(room, script, cx, move |room, part, cx| {
                    if part.is_empty() { if let Some(s) = &mut room.parts.canvas.studio { s.notice = t!("Ese elemento ya no está en el diseño").into(); } return cx.notify(); }
                    let prompt = design::element(&want, &source, &part) + &look.words;
                    write(room, Write { id, prompt, engine: Some(engine), element: Some(n), again: false, said: want, files: look.files }, cx);
                });
            }
            None => {
                let prompt = design::change(&want, &piece.html, &notes(&s.board, &piece.id), &pictures(&s.board, &piece.id)) + &look.words;
                write(room, Write { id: target.id, prompt, engine: Some(engine), element: None, again: false, said: want.clone(), files: look.files.clone() }, cx);
            }
        }
    }
    if let Some(s) = &mut room.parts.canvas.studio { s.pick = Some(Pick::of(&piece.id)); }
}

/// One job of a client, heard as it goes.
enum Said { Draft(String), End(clients::End), Late }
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
        let end = clients::run(&ask, &working, &mut |heard| if let Heard::Draft(text) = heard { let _ = tell.unbounded_send(Said::Draft(text)); });
        let _ = tell.unbounded_send(Said::End(end));
        // The clock goes with the job.
        drop(watch);
    });
    (hand, told)
}

struct Write { id: String, prompt: String, engine: Option<Engine>, element: Option<usize>, again: bool, said: String, files: Vec<PathBuf> }
fn write(room: &mut Room, w: Write, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    let Some(engine) = w.engine.clone().or_else(|| s.engines.first().cloned()) else { s.notice = t!("Conecta Claude, ChatGPT o Gemini en Ajustes para diseñar").into(); return };
    let board = s.board.id.clone();
    let folder = boards::folder(&s.home, &board);
    let before = s.board.piece(&w.id).map(|p| p.html.clone()).unwrap_or_default();
    let (hand, mut told) = job(engine.clone(), w.prompt.clone(), w.files.clone(), folder, 900, false, cx);
    s.works.insert(w.id.clone(), Work { engine: Some(engine.clone()), status: if w.again { t!("Repasando") } else { t!("Pensando") }.into(), bad: false, hand: Some(hand.clone()), makes: false });
    cx.spawn(async move |this, cx| {
        let (mut shown, mut size, mut late) = (Instant::now() - Duration::from_secs(5), 0, false);
        while let Some(said) = told.next().await {
            let alive = this.update(cx, |room, cx| {
                // Stopped, or another canvas: nobody is waiting for it.
                let Some(s) = room.parts.canvas.studio.as_mut().filter(|s| s.board.id == board && s.works.get(&w.id).is_some_and(|x| x.hand.as_ref().is_some_and(|h| Arc::ptr_eq(h, &hand)))) else { return false };
                match said {
                    Said::Draft(text) => {
                        if text.is_empty() { return true; }
                        let status = if w.element.is_none() && before.is_empty() { t!("Dibujando") } else { t!("Cambiando") };
                        let fresh = s.works.get_mut(&w.id).is_some_and(|x| { let new = x.status != status; x.status = status.into(); new });
                        // A new design is seen while it is being drawn.
                        if before.is_empty() && w.element.is_none() && text.len() > size + 900 && shown.elapsed() > Duration::from_millis(1100) {
                            if let Some(draft) = design::page(&text, false) { (shown, size) = (Instant::now(), text.len()); room.parts.canvas.ui.shots.drafts.insert(w.id.clone(), draft); }
                        }
                        if fresh { cx.notify(); }
                    }
                    Said::Late => late = true,
                    Said::End(end) => {
                        let why = if late { Some(t!("Tardó demasiado").to_owned()) } else if end.stopped { Some(t!("Cancelado").into()) } else if !end.ok { Some(end.text.clone()) } else { None };
                        match why {
                            Some(why) => fail(room, &w.id, Some(engine.clone()), &why, cx),
                            None => answered(room, &w, &engine, &before, end.text, cx),
                        }
                        return false;
                    }
                }
                true
            });
            if !matches!(alive, Ok(true)) { break; }
        }
    }).detach();
}
fn answered(room: &mut Room, w: &Write, engine: &Engine, before: &str, reply: String, cx: &mut Context<Room>) {
    if let Some(element) = w.element {
        let Some(part) = design::fragment(&reply) else { return fail(room, &w.id, Some(engine.clone()), t!("No devolvió el elemento"), cx) };
        let script = format!("swap({},{element},{})", serde_json::json!(before), serde_json::json!(part));
        let (id, engine, said) = (w.id.clone(), engine.clone(), w.said.clone());
        let was = before.is_empty();
        return super::shot::call(room, script, cx, move |room, html, cx| {
            if html.is_empty() { fail(room, &id, Some(engine), t!("El elemento cambió mientras tanto"), cx) } else { keep(room, &id, &engine, was, &said, html, cx) }
        });
    }
    if let Some(whole) = design::page(&reply, true) { keep(room, &w.id, engine, before.is_empty(), &w.said, whole, cx) }
    else if let Some(patched) = (!before.is_empty()).then(|| design::patched(before, &reply)).flatten() { keep(room, &w.id, engine, false, &w.said, patched, cx) }
    // A change that does not fit in the page is asked for again, this time whole.
    else if !before.is_empty() && !w.again {
        let again = Write { id: w.id.clone(), prompt: w.prompt.clone() + "\n\nResponde con el documento completo: los bloques no coincidieron con el texto original.", engine: Some(engine.clone()), element: None, again: true, said: w.said.clone(), files: w.files.clone() };
        write(room, again, cx)
    } else { fail(room, &w.id, Some(engine.clone()), t!("No devolvió un diseño"), cx) }
}
fn keep(room: &mut Room, id: &str, engine: &Engine, new: bool, said: &str, html: String, cx: &mut Context<Room>) {
    room.parts.canvas.ui.shots.drafts.remove(id);
    let Some(s) = &mut room.parts.canvas.studio else { return };
    let Some(name) = s.board.piece(id).map(|p| p.name.clone()) else { return };
    s.works.remove(id);
    let title = design::title(&html);
    let what = if new { tf!("Diseñar «{name}»", name = title.clone().unwrap_or(name)) } else { tf!("Cambiar «{name}»", name = name) };
    s.update(id, Some(&what), |p| {
        p.renew(said, |p| { p.html = html; p.swift = None; p.client = Some(engine.client); p.model = Some(engine.model.clone()); });
        if new { if let Some(title) = title { p.name = title; } }
    });
    room.body.chimes.play(Chime::Made);
    cx.notify();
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

fn paint(room: &mut Room, id: &str, text: String, extra: Vec<PathBuf>, cx: &mut Context<Room>) {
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
        let end = loop { match told.next().await { Some(Said::End(end)) => break end, Some(Said::Late) => late = true, Some(_) => {} None => return } };
        let _ = this.update(cx, |room, cx| {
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
        let started = this.update(cx, |room, cx| {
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
        let Ok(Some((hand, mut told, used))) = started else { return };
        let mut late = false;
        let end = loop { match told.next().await { Some(Said::End(end)) => break end, Some(Said::Late) => late = true, Some(_) => {} None => return } };
        // The last file it speaks of that is really there, and is not one of those it was given.
        let made = if end.ok { let text = end.text.clone(); cx.background_executor().spawn(async move { make::found(&text, video).into_iter().rfind(|f| !used.contains(f) && Path::new(f).is_file()) }).await } else { None };
        let _ = this.update(cx, |room, cx| {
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
        let _ = this.update(cx, |room, cx| if mine(room, &board, &id, &hand) { match made { Ok(file) => arrive(room, &id, file, Maker::Flow, cx), Err(why) => fail(room, &id, None, &why, cx) } });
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
        let _ = this.update(cx, |room, cx| {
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
            s.edit(&tf!("Crear «{name}»", name = piece.name), |b| if let Some(p) = b.piece_mut(&id) { let at = (p.x, p.y); *p = piece; (p.x, p.y) = at; });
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
        let end = loop { match told.next().await { Some(Said::End(end)) => break end, Some(_) => {}, None => return } };
        // It may have been stopped, or the canvas changed for another, at any time.
        let mine = |room: &Room| room.parts.canvas.studio.as_ref().is_some_and(|s| s.board.id == board && s.works.get(&id).is_some_and(|x| x.hand.as_ref().is_some_and(|h| Arc::ptr_eq(h, &hand))));
        let Some(code) = end.ok.then(|| design::swift_code(&end.text)).flatten() else {
            let why = if end.stopped { t!("Cancelado").into() } else if end.ok { t!("No devolvió código Swift").into() } else { end.text };
            let _ = this.update(cx, |room, cx| if mine(room) { fail(room, &id, Some(engine), &why, cx) });
            return;
        };
        let _ = this.update(cx, |room, cx| if mine(room) { if let Some(w) = room.parts.canvas.studio.as_mut().and_then(|s| s.works.get_mut(&id)) { w.status = t!("Comprobando que compila").into(); } cx.notify(); });
        let errors = cx.background_executor().spawn({ let code = code.clone(); async move { design::compiles(&code) } }).await;
        let _ = this.update(cx, |room, cx| {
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
