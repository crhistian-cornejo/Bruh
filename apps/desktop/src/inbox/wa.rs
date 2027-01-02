//! WhatsApp by Bruh's own line: linking it with the phone, what arrives, what leaves and the files that are brought. Neither its app
//! nor a browser is opened. The user links it, after reading what it is; without that nothing is asked of WhatsApp.
use bruh_ui::components::{Cut, Key, Question, key};
use super::{motion::Motion, *};
use std::path::Path;
use bruh_core::extra::WHATSAPP;
use bruh_core::inbox::{Form, Media, Message, Reply};
use bruh_link::invite::Qr;
use bruh_system::waline::{self, News};

/// Where the linking goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    /// What it is and what it risks, before anything.
    Ask,
    /// Its program on its way, in hundredths: it does not come with Bruh.
    Bringing(u64),
    Waiting,
    Code(Qr),
    Late,
    /// Linked, with the history on its way in hundredths.
    Linked(u64),
    Leave,
    Failed(String),
}

/// One on its way: it is in the conversation from the moment it is sent.
struct Going { item: String, of: u64, n: usize, message: Message, kept: bool }

#[derive(Default)]
pub struct Wa {
    pub stage: Option<Stage>, open: Option<Motion>,
    going: Vec<Going>, made: u64,
    /// The files that wait beside the words, by conversation.
    pub files: HashMap<String, Vec<String>>,
    /// The message that is being answered, by conversation.
    pub replies: HashMap<String, Reply>,
    /// The messages whose file was asked for, and those WhatsApp no longer has it of. `turn` tells when they change.
    asked: HashSet<String>, lost: HashSet<String>, pub turn: usize,
    /// Something new came while nobody looked: it is read a moment later, with what else has come.
    late: bool,
    /// The user ended the link here: what it brought goes with it.
    leaving: bool,
    /// What was being sent when it turned out there was no link yet: to whom, and the words. It comes back to its field once linked.
    pub held: Option<(String, String)>,
    /// For a script: as if it were linked, without a line.
    pub fake: bool,
}
impl Wa {
    /// Whether its card is in sight, also while it leaves.
    pub fn seen(&self, clock: &motion::Clock) -> bool { self.stage.is_some() && self.open.as_ref().is_none_or(|m| m.goal() > 0.0 || m.moving(clock)) }
    pub fn moving(&self, clock: &motion::Clock) -> bool { self.open.as_ref().is_some_and(|m| m.moving(clock)) }
    /// Which of those on their way are among the messages already, before these are read again.
    pub fn kept(&self) -> Vec<(u64, usize)> { self.going.iter().filter(|g| g.kept).map(|g| (g.of, g.n)).collect() }
    /// What was just read says those itself; the others are put after it.
    pub fn settle(&mut self, items: &mut [Item], kept: &[(u64, usize)]) {
        self.going.retain(|g| !kept.contains(&(g.of, g.n)));
        for g in &self.going { if let Some(item) = items.iter_mut().find(|i| i.id == g.item) { Arc::make_mut(&mut item.talk).push(g.message.clone()); } }
    }
    /// WhatsApp no longer has its file.
    pub fn gone(&self, id: &str) -> bool { self.lost.contains(id) }
    pub fn absent(&self, id: &str) -> &'static str { if self.lost.contains(id) { t!("Ya no está en WhatsApp") } else if self.asked.contains(id) { t!("Descargando…") } else { t!("Descargar") } }
}

/// Whether this Bruh can have a line at all, and whether it has one.
pub fn offered(room: &Room) -> bool { room.parts.inbox.wa.fake || waline::line().is_some() }
pub fn linked(room: &Room) -> bool { room.parts.inbox.wa.fake && room.parts.inbox.wa.stage.is_none() || waline::linked() }

/// Once: the line is there, closed, and what it says comes to the window.
pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    // A script never reaches WhatsApp.
    if cfg!(feature = "puppet") { return; }
    let (tell, mut told) = mpsc::unbounded();
    let Some(_) = waline::open(&room.desk.home, move |news| { let _ = tell.unbounded_send(news); }) else { return };
    cx.spawn_in(window, async move |this, cx| while let Some(news) = told.next().await {
        if this.update_in(cx, |room, window, cx| heard(room, news, window, cx)).is_err() { return; }
    }).detach();
    turned(room, room.parts.inbox.marks.shows(Source::WhatsApp), cx);
}
/// With WhatsApp in the inbox the line is open; without it, closed. The link stays.
pub fn turned(room: &mut Room, on: bool, cx: &mut Context<Room>) {
    let Some(line) = waline::line() else { return };
    cx.background_executor().spawn(async move { if on { let _ = line.start(false); } else { line.stop(); } }).detach();
    let _ = room;
}

fn heard(room: &mut Room, news: News, window: &mut Window, cx: &mut Context<Room>) {
    let linking = room.parts.inbox.wa.stage.as_ref().is_some_and(|s| !matches!(s, Stage::Leave));
    match news {
        News::Code(code, _) => if linking { room.parts.inbox.wa.stage = Some(Qr::of(&code).map_or_else(Stage::Failed, Stage::Code)) },
        News::Bringing(part) => if matches!(room.parts.inbox.wa.stage, Some(Stage::Waiting | Stage::Bringing(_))) { room.parts.inbox.wa.stage = Some(if part >= 100 { Stage::Waiting } else { Stage::Bringing(part) }) },
        News::Late => { if linking { room.parts.inbox.wa.stage = Some(Stage::Late); } close_line(cx); }
        News::Linked => {
            let s = &mut room.parts.inbox;
            s.wa.stage = Some(Stage::Linked(0));
            // What was open was of the other database, and cannot be answered from here.
            s.detail = None; s.chat = None; s.view.fresh = true;
            s.found.remove(&Source::WhatsApp);
            s.heed.forget(Source::WhatsApp);
            read_local(room, cx);
        }
        News::Loading(part) => { if let Some(Stage::Linked(done)) = room.parts.inbox.wa.stage.as_mut() { *done = part.max(*done) } resume(room, window, cx) }
        News::Changed => { resume(room, window, cx); return changed(room, cx) }
        News::Missing(_, id) => { let w = &mut room.parts.inbox.wa; w.asked.remove(&id); w.lost.insert(id); w.turn += 1; }
        News::Kept(of, n) => { if let Some(g) = room.parts.inbox.wa.going.iter_mut().find(|g| (g.of, g.n) == (of, n)) { g.kept = true; } return; }
        News::Sent(of, done) => return left(room, of, done, window, cx),
        News::Out => {
            let leaving = std::mem::take(&mut room.parts.inbox.wa.leaving);
            let folder = room.desk.home.join("whatsapp");
            room.parts.inbox.found.remove(&Source::WhatsApp);
            if room.parts.inbox.wa.stage == Some(Stage::Leave) { shut(room, cx); }
            cx.spawn(async move |this, cx| {
                // The program lets go of its files first. Only what it brought is taken away, and only when the user ended it here.
                cx.background_executor().spawn(async move { if let Some(line) = waline::line() { line.stop(); } if leaving { let _ = std::fs::remove_dir_all(folder); } }).await;
                let _ = this.update(cx, |room, cx| { read_local(room, cx); cx.notify(); });
            }).detach();
        }
        News::Failed(why) => { if linking { room.parts.inbox.wa.stage = Some(Stage::Failed(why)); } else { say(room, why, None, cx); } }
        // Whoever asked for it is waiting for the answer already.
        News::Acted(..) => {}
        News::Online | News::Offline => {}
    }
    cx.notify();
}
fn close_line(cx: &App) { cx.background_executor().spawn(async { if let Some(line) = waline::line() { line.stop(); } }).detach(); }

/// In sight it is read at once; behind, with what comes in the next moment: a busy group would have it reading all day.
fn changed(room: &mut Room, cx: &mut Context<Room>) {
    if room.parts.stage.page == Page::Inbox { return read_one(room, Source::WhatsApp, cx); }
    if std::mem::replace(&mut room.parts.inbox.wa.late, true) { return; }
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(Duration::from_millis(1500)).await;
        let _ = this.update(cx, |room, cx| { room.parts.inbox.wa.late = false; read_one(room, Source::WhatsApp, cx); });
    }).detach();
}

/// Tells the line which conversation is being read: what comes to it is read too, and its files are brought. Asked on every frame, so it
/// only looks when one of WhatsApp is open.
pub fn attend(room: &Room, window: &Window) {
    let Some(line) = waline::line() else { return };
    let s = &room.parts.inbox;
    let open = s.detail.as_ref().filter(|d| room.parts.stage.page == Page::Inbox && window.is_window_active() && !d.auto && d.kind.is_none() && d.ids.len() == 1).map(|d| &d.ids[0]);
    let chats = open.and_then(|id| s.found.get(&Source::WhatsApp)?.iter().find(|i| &i.id == id && i.direct)).map(|i| vec![i.thread.clone()]).unwrap_or_default();
    line.look(chats);
}

pub fn fetch(room: &mut Room, chat: &str, id: &str, cx: &mut Context<Room>) {
    let w = &mut room.parts.inbox.wa;
    if !w.asked.insert(id.to_owned()) { return; }
    w.lost.remove(id);
    w.turn += 1;
    if let Some(line) = waline::line() && let Err(why) = line.fetch(chat, id) { room.parts.inbox.wa.asked.remove(id); say(room, why, None, cx); }
    cx.notify();
}

pub fn attach(room: &mut Room, id: &str, paths: &[PathBuf], cx: &mut Context<Room>) {
    let files = room.parts.inbox.wa.files.entry(id.into()).or_default();
    for p in paths.iter().filter(|p| p.is_file()) { let p = p.to_string_lossy().into_owned(); if !files.contains(&p) { files.push(p); } }
    cx.notify();
}
pub fn choose(id: String, cx: &mut Context<Room>) {
    let asked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(t!("Adjuntar").into()) });
    cx.spawn(async move |this, cx| if let Ok(Ok(Some(paths))) = asked.await { let _ = this.update(cx, |room, cx| attach(room, &id, &paths, cx)); }).detach();
}

/// What is written next answers that message.
pub fn answer(room: &mut Room, id: &str, to: Reply, window: &mut Window, cx: &mut Context<Room>) {
    let s = &mut room.parts.inbox;
    s.wa.replies.insert(id.to_owned(), to);
    if let Some(field) = s.detail.as_ref().and_then(|d| d.drafts.get(id)).map(|d| d.0.clone()) { field.update(cx, |f, cx| f.focus(window, cx)); }
    cx.notify();
}

/// It leaves at once, with the words in sight and without another question: the user pressed the button of that very conversation.
pub fn send(room: &mut Room, item: &Item, window: &mut Window, cx: &mut Context<Room>) {
    let Some(field) = room.parts.inbox.detail.as_ref().and_then(|d| d.drafts.get(&item.id)).map(|d| d.0.clone()) else { return };
    let words = field.read(cx).value().trim().to_owned();
    let files = room.parts.inbox.wa.files.remove(&item.id).unwrap_or_default();
    if words.is_empty() && files.is_empty() { return; }
    let reply = room.parts.inbox.wa.replies.remove(&item.id);
    let paths: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
    let done = if room.parts.inbox.wa.fake { room.parts.inbox.wa.made += 1; Ok(room.parts.inbox.wa.made) } else { waline::line().ok_or_else(|| t!("WhatsApp no está conectado.").to_owned()).and_then(|l| l.send(&item.thread, &words, &paths, reply.as_ref().map(|r| r.id.as_str()))) };
    let of = match done {
        Ok(of) => of,
        Err(why) => { if let Some(reply) = reply { room.parts.inbox.wa.replies.insert(item.id.clone(), reply); } room.parts.inbox.wa.files.insert(item.id.clone(), files); if let Some(d) = room.parts.inbox.detail.as_mut() { d.errors.insert(item.id.clone(), why); } return cx.notify(); }
    };
    field.update(cx, |f, cx| f.set_value("", window, cx));
    let s = &mut room.parts.inbox;
    if let Some(d) = s.detail.as_mut() { d.errors.remove(&item.id); d.auto = false; }
    let said = |n: usize, text: String, media: Option<Media>| Message { id: format!("yendo{of}-{n}"), mine: true, text, date: now(), media, ..Message::default() };
    let mut going: Vec<Message> = if paths.is_empty() { vec![said(0, words, None)] } else {
        paths.iter().enumerate().map(|(n, p)| said(n, if n == 0 { words.clone() } else { String::new() }, Some(media(p)))).collect()
    };
    if let Some(first) = going.first_mut() { first.reply = reply; }
    if let Some(item) = s.found.get_mut(&Source::WhatsApp).and_then(|all| all.iter_mut().find(|i| i.id == item.id)) { Arc::make_mut(&mut item.talk).extend(going.iter().cloned()); }
    s.wa.going.extend(going.into_iter().enumerate().map(|(n, message)| Going { item: item.id.clone(), of, n, message, kept: false }));
    // Answered is read; the conversation stays where it is.
    if s.marks.open(std::slice::from_ref(item), now()) { super::keep(&room.parts.inbox, cx); }
    cx.notify();
}
/// A file as the conversation shows it until the line says the same.
fn media(path: &Path) -> Media {
    use crate::cards::files::{Media as Kind, kind};
    let ending = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // The same ones the line sends as such.
    let form = match kind(path) { Kind::Image if matches!(ending.as_str(), "jpg" | "jpeg" | "png") => Form::Photo, Kind::Video if matches!(ending.as_str(), "mp4" | "m4v") => Form::Video, _ => Form::Document };
    Media { form, path: path.to_string_lossy().into_owned(), name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), size: std::fs::metadata(path).map_or(0, |m| m.len()), ..Media::default() }
}
/// It left, or it did not: then what was written comes back to the field.
fn left(room: &mut Room, of: u64, done: Result<(), String>, window: &mut Window, cx: &mut Context<Room>) {
    let s = &mut room.parts.inbox;
    let Err(why) = done else { return };
    let gone: Vec<Going> = { let (gone, stay) = std::mem::take(&mut s.wa.going).into_iter().partition(|g| g.of == of); s.wa.going = stay; gone };
    let Some(first) = gone.first() else { return };
    let (id, words) = (first.item.clone(), first.message.text.clone());
    if let Some(d) = s.detail.as_mut() {
        d.errors.insert(id.clone(), why);
        if let Some(field) = d.drafts.get(&id).map(|d| d.0.clone()) && field.read(cx).value().is_empty() { field.update(cx, |f, cx| f.set_value(words, window, cx)); }
    }
    if let Some(reply) = first.message.reply.clone() { s.wa.replies.entry(id.clone()).or_insert(reply); }
    let files: Vec<PathBuf> = gone.iter().filter(|g| !g.kept).filter_map(|g| Some(PathBuf::from(&g.message.media.as_ref()?.path))).collect();
    attach(room, &id, &files, cx);
    read_one(room, Source::WhatsApp, cx);
}

/// Without a link nothing is sent, and the app of WhatsApp is never opened for it: linking is offered there and then.
pub fn first_link(room: &mut Room, item: &Item, words: String, cx: &mut Context<Room>) {
    room.parts.inbox.wa.held = Some((item.address.clone(), words));
    show(room, Stage::Ask, cx);
}
/// Just linked, the conversation it was for opens with its words in the field, for the user to send.
fn resume(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let s = &room.parts.inbox;
    // The user went on to something else meanwhile: it waits.
    if s.detail.as_ref().is_some_and(|d| !d.auto) || room.parts.stage.page != Page::Inbox { return; }
    let Some((address, words)) = s.wa.held.clone() else { return };
    let Some(id) = s.found.get(&Source::WhatsApp).and_then(|all| all.iter().find(|i| i.direct && i.address == address)).map(|i| i.id.clone()) else { return };
    room.parts.inbox.wa.held = None;
    super::detail::show(room, None, vec![id.clone()], window, cx);
    super::detail::draft(room, &id, &words, window, cx);
}

/// Opens the card of linking, or of ending it.
pub fn show(room: &mut Room, stage: Stage, cx: &mut Context<Room>) {
    let still = cx.reduce_motion();
    let s = &mut room.parts.inbox;
    let from = s.wa.open.as_ref().map_or(0.0, |m| m.value(&s.clock));
    s.wa.open = Some(Motion::spring(s.clock.now(), from, 1.0, if still { 0.0 } else { 320.0 }));
    s.wa.stage = Some(stage);
    cx.notify();
}
pub fn shut(room: &mut Room, cx: &mut Context<Room>) {
    let still = cx.reduce_motion();
    let s = &mut room.parts.inbox;
    if s.wa.stage.is_none() { return; }
    if !matches!(s.wa.stage, Some(Stage::Linked(_))) { s.wa.held = None; }
    s.wa.open = Some(Motion::new(s.clock.now(), 1.0, 0.0, if still { 0.0 } else { 150.0 }));
    // Half way there is nothing to keep open.
    if !matches!(s.wa.stage, Some(Stage::Linked(_) | Stage::Leave)) && !s.wa.fake { close_line(cx); }
    cx.notify();
}
/// Whether there was a card to close.
pub fn back(room: &mut Room, cx: &mut Context<Room>) -> bool {
    let open = room.parts.inbox.wa.stage.is_some() && room.parts.inbox.wa.open.as_ref().is_some_and(|m| m.goal() > 0.0);
    if open { shut(room, cx); }
    open
}
fn link(room: &mut Room, cx: &mut Context<Room>) {
    room.parts.inbox.wa.stage = Some(Stage::Waiting);
    cx.notify();
    if room.parts.inbox.wa.fake { return; }
    if !room.parts.inbox.marks.shows(Source::WhatsApp) { super::turn(room, Source::WhatsApp, true, cx); }
    let Some(line) = waline::line() else { return };
    cx.spawn(async move |this, cx| {
        let done = cx.background_executor().spawn(async move { line.stop(); line.start(true) }).await;
        if let Err(why) = done { let _ = this.update(cx, |room, cx| { room.parts.inbox.wa.stage = Some(Stage::Failed(why)); cx.notify(); }); }
    }).detach();
}
fn leave(room: &mut Room, cx: &mut Context<Room>) {
    room.parts.inbox.wa.leaving = true;
    let Some(line) = waline::line() else { return shut(room, cx) };
    if let Err(why) = line.leave() { room.parts.inbox.wa.leaving = false; room.parts.inbox.wa.stage = Some(Stage::Failed(why)); }
    cx.notify();
}

/// The card, over the page.
pub fn card(room: &mut Room, l: &Look, cx: &mut Context<Room>) -> Option<AnyElement> {
    let home = room.desk.home.clone();
    let s = &mut room.parts.inbox;
    let clock = s.clock;
    if s.wa.open.as_ref().is_some_and(|m| m.goal() == 0.0 && !m.moving(&clock)) { (s.wa.open, s.wa.stage) = (None, None); }
    let stage = s.wa.stage.clone()?;
    let held = s.wa.held.is_some();
    let p = s.wa.open.as_ref().map_or(1.0, |m| m.value(&clock)).clamp(0.0, 1.0);
    let dark = l.paper.l < 0.5;
    // The only one that takes something away is asked as any other question of the app.
    if stage == Stage::Leave {
        let card = Question::new("trash", t!("¿Desvincular WhatsApp?")).ink(l.bad).says(t!("Bruh deja de recibir y enviar, y borra de este equipo los mensajes que trajo. En tu teléfono no cambia nada."))
            .key(key("wa-no", t!("Cancelar"), Key::Keep, Cut::FULL, cx).on_click(cx.listener(|room, _, _, cx| shut(room, cx))))
            .key(key("wa-fuera", t!("Desvincular"), Key::Loses, Cut::FULL, cx).on_click(cx.listener(|room, _, _, cx| leave(room, cx))));
        return Some(Dialog::held("wa", div().w_full().max_w(px(380.0)).occlude().child(card), p, if dark { 0.34 } else { 0.12 }).on_leave(cx.listener(|room, _, _, cx| shut(room, cx))).into_any_element());
    }
    let words = |t: &str| div().w_full().text_size(px(12.5)).line_height(px(18.0)).text_color(l.soft).child(t.to_owned());
    let foot = |all: Vec<AnyElement>| div().w_full().flex().justify_end().gap(px(6.0)).pt(px(6.0)).children(all).into_any_element();
    let no = |label: &str, cx: &mut Context<Room>| compose::button("wa-no".into(), None, label, false, false, l, cx).on_click(cx.listener(|room, _, _, cx| shut(room, cx))).into_any_element();
    let yes = |label: &str, cx: &mut Context<Room>| compose::button("wa-si".into(), None, label, true, false, l, cx).on_click(cx.listener(|room, _, _, cx| link(room, cx))).into_any_element();
    let spin = |t: &str| div().w_full().h(px(244.0)).flex().flex_col().items_center().justify_center().gap(px(10.0)).child(bruh_ui::components::Spinner::new(l.soft)).child(div().text_size(px(12.0)).text_color(l.soft).child(t.to_owned())).into_any_element();
    let bar = |part: u64| Progress::new(part.max(3) as f32 / 100.0).glides("wa-parte").into_any_element();
    let bringing = (stage == Stage::Ask && !WHATSAPP.current(&home)).then(|| WHATSAPP.megas()).flatten();
    let (title, body): (&str, Vec<AnyElement>) = match stage {
        Stage::Ask => (if held { t!("Vincula WhatsApp para enviar") } else { t!("WhatsApp en Bruh") }, vec![
            words(if held { t!("Se hace una vez, con tu teléfono. Después sale desde aquí, sin abrir WhatsApp. Tu mensaje queda escrito.") } else { t!("Recibe y envía desde aquí, con fotos, vídeos y documentos. Sin abrir WhatsApp ni un navegador.") }).into_any_element(),
            div().w_full().flex().gap(px(8.0)).p(px(10.0)).rounded(px(14.0)).bg(l.ink.opacity(0.05)).child(div().pt(px(2.0)).child(glyph("shield-alert", 16.0, l.ink)))
                .child(div().flex_1().min_w_0().text_size(px(12.0)).line_height(px(17.0)).child(t!("No es un programa oficial. WhatsApp no lo permite en sus condiciones y podría bloquear tu número."))).into_any_element(),
            words(&bringing.map_or_else(|| t!("Al abrir una conversación, quien te escribe ve que la leíste.").to_owned(), |n| tf!("Al abrir una conversación, quien te escribe ve que la leíste. Al vincular se descarga lo que falta, una sola vez: {n} MB.", n = n))).into_any_element(),
            foot(vec![no(t!("Cancelar"), cx), yes(t!("Entendido, vincular"), cx)])]),
        Stage::Bringing(part) => (t!("WhatsApp en Bruh"), vec![
            words(&if part == 0 { t!("Descargando lo necesario…").to_owned() } else { tf!("Descargando lo necesario… {n} %", n = part) }).into_any_element(),
            bar(part), foot(vec![no(t!("Cancelar"), cx)])]),
        Stage::Waiting => (t!("WhatsApp en Bruh"), vec![spin(t!("Pidiendo el código…"))]),
        Stage::Code(qr) => (t!("Lee el código con tu teléfono"), vec![
            div().w_full().flex().justify_center().child(square(qr)).into_any_element(),
            words(t!("En WhatsApp: Ajustes › Dispositivos vinculados › Vincular un dispositivo. El código cambia solo.")).into_any_element()]),
        Stage::Late => (t!("El código caducó"), vec![words(t!("Nadie lo leyó a tiempo.")).into_any_element(), foot(vec![no(t!("Cancelar"), cx), yes(t!("Otro código"), cx)])]),
        Stage::Linked(part) => (t!("WhatsApp vinculado"), vec![
            words(&if part >= 100 { t!("Tus conversaciones ya están aquí.").to_owned() } else if part == 0 { t!("Trayendo tus conversaciones…").to_owned() } else { tf!("Trayendo tus conversaciones… {n} %", n = part) }).into_any_element(),
            bar(part),
            foot(vec![compose::button("wa-listo".into(), None, t!("Listo"), true, false, l, cx).on_click(cx.listener(|room, _, window, cx| { shut(room, cx); resume(room, window, cx); })).into_any_element()])]),
        Stage::Leave => return None,
        Stage::Failed(why) => (t!("No se pudo vincular"), vec![words(&why).into_any_element(), foot(vec![no(t!("Cerrar"), cx), yes(t!("Reintentar"), cx)])]),
    };
    let head = div().w_full().flex().items_center().gap(px(9.0)).child(rows::mark(Source::WhatsApp, "", 22.0, l)).child(div().flex_1().min_w_0().text_size(px(14.0)).line_height(px(19.0)).font_weight(FontWeight::SEMIBOLD).child(title))
        .child(compose::act("wa-cerrar".into(), "x", t!("Cerrar"), l, cx.listener(|room, _, _, cx| shut(room, cx))));
    let card = floating(l, 22.0, 0.11).id("wa-tarjeta").occlude().w(px(320.0)).max_w_full().max_h_full().overflow_y_scroll().shadow(vec![shadow(if dark { 0.5 } else { 0.16 }, 26.0, 10.0)])
        .p(px(14.0)).flex().flex_col().gap(px(10.0)).child(head).children(body);
    Some(Dialog::held("wa", card, p, if dark { 0.34 } else { 0.12 }).on_leave(cx.listener(|room, _, _, cx| shut(room, cx))).into_any_element())
}
