//! Orders of the script for the page: made up things for the photos, and its buttons by name. Nothing is read, saved or sent.
//! `inbox demo|long|access|empty [off]`, `open receipts`, `check 0 2`, `done|later|mute|undo`, `ask`, `type …`, `answer`,
//! `detail receipts|0`, `draft …`, `prepare`, `send`, `step 1`, `back`, `tab needs|running|closed`, `only mail`,
//! `sources`, `scroll 300`, `scroll-list 300` (the list, with something open beside it too), `hold`, `at 120`, `free`.
//! `sweep [receipts|chosen]|expand|mail|chats|mute|confirm|run|fail|stop`: the sheet of «Limpiar», which here never touches any app.
use super::{motion::Motion, *};
mod made;
use bruh_core::inbox::{Line, Message, lines};

fn item(source: Source, n: usize, who: &str, place: &str, subject: &str, detail: &str, minutes: f64, asks: bool) -> Item {
    let name = who.to_lowercase().split_whitespace().next().unwrap_or("x").replace('í', "i").replace('é', "e").replace('á', "a");
    let address = match source {
        // Receipts, lists and notices come from addresses nobody reads.
        Source::Mail if (20..80).contains(&n) => format!("no-reply@{name}.example"),
        Source::Mail => format!("{name}@example.com"),
        Source::Slack => format!("C{n:04}"),
        Source::IMessage | Source::WhatsApp => format!("+5119990{n:04}"),
        Source::Agents => String::new(),
    };
    let body = if detail.is_empty() { subject.to_owned() } else { detail.to_owned() };
    let date = now() - minutes * 60.0;
    let talk = if source.local() { vec![Message { id: format!("m{n}"), text: body.clone(), date, ..Message::default() }] } else { vec![] };
    Item { id: format!("{}:{n}", source.key()), source, who: who.into(), address, thread: match source { Source::WhatsApp => format!("5119990{n:04}@s.whatsapp.net"), Source::IMessage | Source::Agents => String::new(), _ => format!("t{n}") }, place: place.into(), subject: subject.into(), detail: detail.into(), body, date, read: !asks && n % 3 == 0, talk: talk.into(),
        // As if each came from its own app, to show where each thing would really go.
        verified: source == Source::Mail, direct: source == Source::WhatsApp, ..Item::default() }.sorted(asks)
}
/// The same one, sorted again with something else known of it.
fn with(mut item: Item, change: impl FnOnce(&mut Item)) -> Item { change(&mut item); let asks = item.asks; item.sorted(asks) }
fn agent(n: usize, client: &str, who: &str, subject: &str, detail: &str, minutes: f64, weight: u8, running: bool) -> Item {
    Item { id: format!("chat:demo{n}"), source: Source::Agents, who: who.into(), address: format!("demo{n}"), thread: client.into(), subject: subject.into(), detail: detail.into(), body: detail.into(), date: now() - minutes * 60.0, read: weight < 3, weight, running, group: running.then_some(Kind::Working), ..Item::default() }
}

fn made_up() -> Vec<Item> {
    use Source::{IMessage as I, Mail as M, Slack as S, WhatsApp as W};
    vec![
        agent(1, "claude", "carreras", "¿Qué color lleva la portada?", "Dejé dos pruebas en la carpeta", 1.0, 3, false),
        agent(2, "codex", "carreras", "Se cierra al pausar", "Había dos relojes en marcha; queda uno.", 4.0, 2, false),
        agent(3, "claude", "carreras", "Mapa congelado en el túnel", "Leyendo ubicación.swift", 2.0, 1, true),
        agent(4, "codex", "Entrenador", "Pasos contados dos veces", "Ejecutando las pruebas", 6.0, 1, true),
        item(S, 11, "Tobías Vera", "#beta", "mi carrera desapareció tras actualizar", "Salí 40 minutos y al volver no está en la lista. ¿La puedo recuperar?", 3.0, true),
        item(W, 12, "Marisol Quiroga", "", "¿se perdió lo del domingo?", "¿se perdió lo del domingo? Corrí 21 km y no me aparece nada.", 7.0, true),
        item(M, 13, "Lucía Ferrer", "", "¿Dónde quedó mi primer 5K?", "Terminé mi primer 5K ayer y hoy ya no está en el historial. Me hacía ilusión guardarlo.", 11.0, true),
        item(I, 14, "Mamá", "", "¿vienes a cenar el viernes?", "¿vienes a cenar el viernes? Tu hermano llega a las 8.", 26.0, true),
        item(S, 15, "Rosa Aranda", "#equipo", "Subí las capturas de la tienda", "Míralas cuando puedas y dime si cambiamos el orden.", 34.0, false),
        item(I, 16, "Bruno Salas", "", "ya dejé las llaves abajo", "ya dejé las llaves abajo, en portería", 51.0, false),
        // A code still good, an alarm just now and codes that no longer open anything.
        item(M, 60, "Banco Ribera", "", "Tu código de verificación", "Tu código de verificación es 482910. Vence en 10 minutos.", 3.0, false),
        item(M, 61, "Cuenta Nube Clara", "", "Nuevo inicio de sesión en MacBook Pro", "Si no fuiste tú, cambia tu contraseña cuanto antes.", 8.0, false),
        item(M, 62, "Tienda Zancada", "", "Tu código de acceso", "Tu código de acceso es 730 164. Vence en 15 minutos.", 90.0, false),
        with(item(W, 63, "Pagos Colina", "", "Tu código de verificación es 209348", "Tu código de verificación es 209348. No lo compartas con nadie.", 300.0, false), |i| i.stranger = true),
        item(M, 64, "Correo Andino", "", "Tu paquete está en reparto hoy", "Llega entre las 14:00 y las 18:00.", 22.0, false),
        item(M, 65, "Librería Farola", "", "Tu envío ha sido enviado", "Tres libros, con entrega el lunes.", 240.0, false),
        with(item(W, 70, "+51 999 007 000", "", "Ganaste un préstamo aprobado", "Ganaste un préstamo aprobado, reclama en https://bit.ly/x", 38.0, false), |i| i.stranger = true),
        with(item(M, 71, "Premios Express", "", "Último intento de entrega de tu premio", "Confirma tus datos para recibirlo.", 95.0, false), |i| i.labels = vec!["spam".into()]),
        item(M, 20, "Taxis Faro", "", "Recibo de tu viaje al aeropuerto, S/ 42.00", "Gracias por viajar con nosotros.", 9.0, false),
        item(M, 21, "Imprenta Helecho", "", "Recibo: 200 dorsales", "Total pagado S/ 310.00", 14.0, false),
        item(M, 22, "Estacionamiento Puerto", "", "Recibo de 2 horas, S/ 9.00", "", 44.0, false),
        item(M, 23, "Nube Clara", "", "Tu factura de diciembre", "El cobro se hizo el día 1.", 130.0, false),
        item(M, 24, "Café Bruma", "", "Gracias por tu compra", "2 cafés y un pan de masa madre.", 300.0, false),
        item(M, 30, "Kilómetros Lentos Newsletter", "", "Correr despacio funciona", "Esta semana: por qué los rodajes suaves suman.", 12.0, false),
        item(M, 31, "Notas al Margen Newsletter", "", "Cinco lecturas de la semana", "Diseño, mapas y relojes.", 65.0, false),
        item(M, 32, "Boletín Cadencia", "", "La pisada importa menos", "Y otras tres ideas.", 5760.0, false),
        item(M, 34, "Mapas de Papel Newsletter", "", "Ríos que cambian de sitio", "Un atlas de 1890 frente a las fotos de hoy.", 5900.0, false),
        item(M, 33, "Ofertas Zancada", "", "-40 % en zapatillas solo hoy", "Hasta agotar stock.", 130.0, false),
        item(M, 35, "Café Bruma", "", "Cupón 2x1 en café", "Válido toda la semana en cualquier local.", 700.0, false),
        item(M, 40, "GitHub", "", "Falló una comprobación en carreras/main", "build-ios: 1 error", 18.0, false),
        item(M, 41, "Panel Vigía", "", "Alerta: la API respondió lento", "p95 de 2.3 s durante 6 minutos.", 75.0, false),
    ]
}
fn long() -> Vec<Item> {
    use Source::{Mail as M, Slack as S, WhatsApp as W};
    let endless = "y además quería contarte todo lo que pasó desde la última vez, que fue bastante y no cabe en una línea ni en dos ".repeat(12);
    let mut all = made_up();
    all.push(item(S, 90, "Maximiliano de la Santísima Trinidad Echeverría", "#un-canal-con-un-nombre-larguísimo-de-verdad", "Un asunto tan largo que no hay ancho de ventana en el que se pueda leer entero sin cortarlo por algún lado", &endless, 1.0, true));
    all.push(item(W, 91, "+51 999 000 000 111 222", "", "https://ejemplo.com/una/direccion/sin/espacios/que/no/se/puede/partir/en/ninguna/parte/porque/es/una/sola/palabra", "", 2.0, true));
    all.push(item(M, 92, "李雷 👩‍🚀", "", "🎉🎉🎉 مرحبا — ¿Te apuntas?", &endless, 2.0, true));
    all
}

fn fill(s: &mut State, items: Vec<Item>) {
    s.fake = true;
    s.marks = Marks { on: [Source::Mail, Source::Slack, Source::IMessage, Source::WhatsApp].into(), ..Marks::default() };
    s.found.clear();
    s.reading.clear();
    for item in items { s.found.entry(item.source).or_default().push(item); }
    let time = now();
    for items in s.found.values_mut() { s.marks.place(items, time); }
    for source in Source::ALL { s.reading.insert(source, Reading::Read); }
    (s.tab, s.only, s.toast, s.ask, s.detail) = (Tab::Needs, None, None, None, None);
    s.view.fresh = true;
    s.sweep = None;
    s.open.clear(); s.folds.clear(); s.checked.clear(); s.moves.clear(); s.sent.clear(); s.sent_at.clear(); s.chat = None; s.dbs.clear(); s.choosing = None;
}

/// A mail made up whole, in place of what a connector would bring.
fn mail(room: &mut Room, kind: &str, cx: &mut Context<Room>) {
    use bruh_core::inbox::letter::{Enclosed, Letter};
    let Some(item) = room.parts.inbox.detail.as_ref().and_then(|d| d.ids.first().cloned()).and_then(|id| super::all(room).into_iter().find(|i| i.id == id)) else { return };
    let home = std::env::var_os("BRUH_NATIVE_HOME").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let file = |name: &str, mime: &str, size: u64, here: bool| Enclosed { name: name.into(), mime: mime.into(), size, cid: String::new(), path: if here { home.join(name).to_string_lossy().into_owned() } else { String::new() } };
    let mut letter = Letter { to: "yo@example.com, equipo@example.com".into(), ..Letter::default() };
    match kind {
        "coming" => { room.parts.inbox.mails.pretend(&item.id, Ok(())); return cx.notify(); }
        "failed" => { room.parts.inbox.mails.pretend(&item.id, Err("Gmail no devolvió el correo entero.".into())); return cx.notify(); }
        "words" => letter.text = "Hola:\n\nTerminé mi primer 5K ayer y hoy ya no está en el historial. Me hacía ilusión guardarlo.\n\nLa carrera era esta: https://carreras.example/5k?id=42.\n\nGracias,\nLucía".into(),
        "bare" => {
            letter.html = "<p>Hola:</p><p>Terminé mi <b>primer 5K</b> ayer y hoy ya no está en el historial. Me hacía ilusión guardarlo. Te paso la foto de la meta:</p><p><img src='cid:meta.png@x' width='420' alt=''></p><ul><li>Salida: 9:10</li><li>Meta: 9:41</li></ul><p>¿Se puede recuperar? <a href='https://carreras.example'>Mira la carrera</a>.</p><p>Gracias,<br>Lucía</p><blockquote>El lunes escribiste: «si algo falla, avísanos».</blockquote>".into();
            letter.files = vec![file("meta.png", "image/png", 0, true), file("Dorsal 1042.pdf", "application/pdf", 184_000, false), file("tiempos.xlsx", "", 0, false), file("meta.png", "image/png", 0, true)];
            letter.files[0].cid = "meta.png@x".into();
        }
        _ => {
            letter.html = include_str!("demo/boletin.html").into();
            letter.files = vec![file("meta.png", "image/png", 0, true)];
            letter.files[0].cid = "portada".into();
        }
    }
    super::letter::here(room, &item, letter, false, cx);
}

/// What the buttons in sight would act on: what is chosen, what is being read, or the things of the open kind.
fn target(room: &Room) -> Vec<String> {
    let s = &room.parts.inbox;
    if !s.checked.is_empty() { return s.checked.iter().cloned().collect(); }
    if let Some(d) = &s.detail { return d.ids.clone(); }
    let time = now();
    let shown: Vec<Item> = super::all(room).into_iter().filter(|i| page::shows(s, i, time) && s.only.is_none_or(|o| i.source == o) && super::listed(s, i, time)).collect();
    lines(&shown, &s.open, s.only, page::urgent(s.tab, time)).into_iter().find_map(|line| match line { Line::Group(k, members) if !k.section() && s.open.contains(&k) => Some(members.into_iter().map(|i| shown[i].id.clone()).collect()), _ => None }).unwrap_or_default()
}
/// The things in sight, one after another.
fn in_sight(room: &Room) -> Vec<String> {
    let (s, time) = (&room.parts.inbox, now());
    let shown: Vec<Item> = super::all(room).into_iter().filter(|i| page::shows(s, i, time) && s.only.is_none_or(|o| i.source == o) && super::listed(s, i, time)).collect();
    lines(&shown, &s.open, s.only, page::urgent(s.tab, time)).into_iter().flat_map(|line| match line { Line::One(i) => vec![i], Line::Group(_, members) => members }).map(|i| shown[i].id.clone()).collect()
}

pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "inbox" { return false; }
    let (word, more) = rest.split_once(' ').unwrap_or((rest, ""));
    let kind = || Kind::named(more);
    match word {
        "" => stage::open(room, Page::Inbox, window, cx),
        "demo" | "long" => { fill(&mut room.parts.inbox, if word == "demo" { made_up() } else { long() }); stage::open(room, Page::Inbox, window, cx); super::shown(room, window, cx); }
        // Chats with pictures, films and papers, read from made up databases by the engine of the real ones.
        "chats" => {
            let home = std::env::var_os("BRUH_NATIVE_HOME").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
            let (items, dbs) = made::chats(&home, now());
            fill(&mut room.parts.inbox, items);
            room.parts.inbox.dbs = dbs;
            stage::open(room, Page::Inbox, window, cx);
            super::shown(room, window, cx);
        }
        // `wa ask|waiting|code|late|linked 40|leave|failed|off`: the card of linking; `wa on`: as if it were linked, sending to nobody.
        "wa" => {
            let (name, n) = more.split_once(' ').unwrap_or((more, "0"));
            room.parts.inbox.wa.fake = true;
            use super::wa::Stage;
            let stage = match name {
                "ask" => Stage::Ask, "held" => { room.parts.inbox.wa.held = Some((String::new(), String::new())); Stage::Ask } "bringing" => Stage::Bringing(n.parse().unwrap_or(0)), "waiting" => Stage::Waiting, "late" => Stage::Late, "leave" => Stage::Leave, "linked" => Stage::Linked(n.parse().unwrap_or(0)), "failed" => Stage::Failed("WhatsApp pide una versión más nueva de Bruh.".into()),
                // Words of the length of the real ones, which lead nowhere.
                "code" => Stage::Code(bruh_link::invite::Qr::of(&format!("2@{}", "MuestraDeBruh0123456789".repeat(9))).unwrap()),
                "on" => { if let Some(all) = room.parts.inbox.found.get_mut(&Source::WhatsApp) { for i in all { i.direct = true; if i.thread.is_empty() { i.thread = "muestra@g.us".into(); } } } room.parts.inbox.detail = None; return true; }
                "file" => { if let Some(id) = room.parts.inbox.detail.as_ref().and_then(|d| d.ids.first().cloned()) { super::wa::attach(room, &id, &[std::path::PathBuf::from(n)], cx); } return true; }
                "fetch" => { let found = super::all(room).into_iter().find_map(|i| Some((i.thread.clone(), i.talk.iter().find(|m| i.direct && m.media.as_ref().is_some_and(|f| f.path.is_empty()))?.id.clone()))); if let Some((chat, id)) = found { super::wa::fetch(room, &chat, &id, cx); } return true; }
                _ => { super::wa::shut(room, cx); return true; }
            };
            super::wa::show(room, stage, cx);
        }
        "chat" => if let Some(id) = super::all(room).into_iter().find(|i| i.who.contains(more) || i.id.contains(more)).map(|i| i.id) { super::detail::open(room, None, vec![id], window, cx) },
        "empty" => {
            fill(&mut room.parts.inbox, vec![]);
            if more == "off" { room.parts.inbox.fake = false; room.parts.inbox.marks = Marks::default(); room.parts.inbox.reading.clear(); }
            stage::open(room, Page::Inbox, window, cx);
        }
        "access" => {
            let s = &mut room.parts.inbox;
            fill(s, made_up().into_iter().filter(|i| i.source == Source::Agents).collect());
            s.reading = [(Source::Mail, Reading::NotConnected), (Source::Slack, Reading::Failed("Tu plan se quedó sin cupo por ahora.".into())), (Source::IMessage, Reading::NeedsAccess), (Source::WhatsApp, Reading::Missing)].into();
            stage::open(room, Page::Inbox, window, cx);
        }
        "open" => if let Some(kind) = kind() { super::fold(room, kind, cx) },
        "check" => { let all = in_sight(room); let ids: Vec<String> = more.split(' ').filter_map(|n| n.parse::<usize>().ok()).filter_map(|n| all.get(n).cloned()).collect(); super::check(room, &ids, window, cx) }
        "done" | "later" | "mute" | "spare" | "reopen" => { let ids = target(room); super::deed(room, &ids, match word { "done" => Deed::Done, "later" => Deed::Later, "mute" => Deed::Mute, "spare" => Deed::Spare, _ => Deed::Reopen }, cx) }
        "clean" => super::sweep::open_all(room, cx),
        "undo" => super::undo(room, cx),
        "ask" => { let ids = target(room); super::ask(room, ids, window, cx) }
        "type" => if let Some(ask) = &room.parts.inbox.ask { ask.field.clone().update(cx, |f, cx| f.set_value(more.to_owned(), window, cx)) },
        "answer" => {
            let ids = target(room);
            let drafts = super::all(room).iter().filter(|i| ids.contains(&i.id) && i.answers()).map(|i| (i.id.clone(), format!("Hola, {}. Lo estoy mirando y te cuento hoy.", i.who.split_whitespace().next().unwrap_or("")))).collect::<Vec<_>>();
            let text = if !more.is_empty() { more.to_owned() } else if drafts.is_empty() { "Son avisos y recibos: ninguno espera respuesta.".to_owned() } else { format!("{} esperan respuesta: la más urgente es la del historial perdido. Dejé borradores para que los revises.", drafts.len()) };
            if let Some(ask) = room.parts.inbox.ask.as_mut() { ask.answer = Some(Ok(Reply { text, drafts })); ask.busy = false; }
        }
        "thinking" => if let Some(ask) = room.parts.inbox.ask.as_mut() { ask.busy = true },
        "review" => super::review(room, window, cx),
        // `letter dressed|bare|words|coming|failed`: a made up mail in the one being read, and `letter shot x.png` its page.
        "letter" => match more.split_once(' ') {
            // A page of the system is in no photo of the window: whether it is in sight is said in words.
            _ if more == "seen" => eprintln!("carta a la vista: {}", super::letter::seen(room)),
            Some(("shot", to)) => super::letter::photo(room, to.to_owned()),
            _ => mail(room, more, cx),
        },
        "detail" => match (kind(), more.parse::<usize>()) {
            (Some(kind), _) => { let ids = super::all(room).into_iter().filter(|i| i.group == Some(kind)).map(|i| i.id).collect(); super::detail::open(room, Some(kind), ids, window, cx) }
            (_, Ok(n)) => if let Some(id) = in_sight(room).get(n).cloned() { super::detail::open(room, None, vec![id], window, cx) },
            // `detail people`: all who wait for an answer.
            _ => { let ids = super::all(room).into_iter().filter(|i| i.answers()).map(|i| i.id).collect(); super::detail::open(room, None, ids, window, cx) }
        },
        "draft" | "prepare" | "send" => {
            let first = room.parts.inbox.detail.as_ref().and_then(|d| d.ids.iter().find(|id| d.drafts.contains_key(*id)).cloned());
            if let Some(id) = first { match word { "draft" => super::detail::draft(room, &id, more, window, cx), "prepare" => super::prepare(room, &id, window, cx), _ => super::send(room, &id, window, cx) } }
        }
        // Bruh writing into the first answer, without asking anyone: it begins, its words arrive, and a moment of it is held.
        "write" | "words" => {
            let first = room.parts.inbox.detail.as_ref().and_then(|d| d.ids.iter().find(|id| d.drafts.contains_key(*id)).cloned());
            let asking = room.parts.inbox.ask.is_some();
            let Some(id) = asking.then(|| super::ASK.to_owned()).or(first) else { return true };
            if word == "write" {
                if let Some(d) = room.parts.inbox.detail.as_mut() { d.writing.insert(id.clone(), Default::default()); }
                super::awake(room, &id, cx);
            } else {
                if let Some(d) = room.parts.inbox.detail.as_mut() { d.writing.remove(&id); }
                super::detail::draft(room, &id, more, window, cx);
                super::settle(room, &id, crate::alive::words(more).len(), true, cx);
            }
        }
        "age" => { for alive in room.parts.inbox.alive.values_mut() { alive.hold(more.parse().unwrap_or(1.0)); } cx.notify(); }
        "cancel" => { let writing: Vec<String> = room.parts.inbox.alive.keys().cloned().collect(); for id in writing { super::hush(room, &id, cx); } }
        // `offer names|alone|off`: what is offered over the list. `press imessage:+51…`: the notice of a conversation.
        "offer" => { let s = &mut room.parts.inbox; s.nameless = more == "names"; s.marks.hushed = more == "off"; s.marks.answered.clear(); }
        "press" => { super::pressed(room, &format!("bandeja:{more}"), window, cx); }
        "step" => super::detail::step(room, more.parse().unwrap_or(1), window, cx),
        "back" => { super::back(room, window, cx); }
        "tab" => super::tab(room, match more { "later" => Tab::Later, "closed" => Tab::Closed, _ => Tab::Needs }, cx),
        "only" => super::only(room, Source::named(more), cx),
        "on" | "off" => if let Some(source) = Source::named(more) { super::turn(room, source, word == "on", cx) },
        "sources" => { let open = room.parts.inbox.choosing.is_none(); page::choose(room, open, cx) }
        "scroll" => { let y = -px(more.parse().unwrap_or(300.0)); let s = &room.parts.inbox; if s.detail.is_some() { s.view.cards.set_offset(point(px(0.0), y)) } else { s.view.scroll.set_offset(point(px(0.0), y)) } }
        "scroll-list" => { room.parts.inbox.view.scroll.set_offset(point(px(0.0), -px(more.parse().unwrap_or(300.0)))); cx.notify(); }
        "sweep" => match more {
            "" => super::sweep::open_all(room, cx),
            "chosen" => { let ids = target(room); super::sweep::open_ids(room, &ids, cx) }
            "expand" => super::sweep::expand(room, cx),
            "mail" | "chats" | "mute" => if let Some(w) = room.parts.inbox.sweep.as_mut() { w.flip(more); cx.notify(); },
            "confirm" => super::sweep::go(room, super::sweep::Stage::Confirm, cx),
            "run" => super::sweep::run(room, window, cx),
            "fail" => { if let Some(w) = room.parts.inbox.sweep.as_mut() { w.trip = true; } super::sweep::run(room, window, cx) }
            // What Escape does: it stops what is under way, or closes the sheet.
            "stop" => { super::sweep::back(room, cx); }
            _ => if let Some(kind) = kind() { super::sweep::open_kind(room, kind, cx) },
        },
        // Up through the open conversation, and the page of what came before.
        "up" => { if let Some(chat) = &room.parts.inbox.chat { chat.up(more.parse().unwrap_or(8)) } cx.notify(); }
        "older" => super::chat::more(room, cx),
        // The clock of the page stops here, and `at` moves it on by hand: how the movements are photographed half way.
        "hold" => { let at = Instant::now(); room.parts.inbox.held = Some(at); room.parts.inbox.clock.hold(Some(at)); }
        "at" => { let s = &mut room.parts.inbox; if let (Some(from), Ok(ms)) = (s.held, more.parse::<u64>()) { s.clock.hold(Some(from + Duration::from_millis(ms))); } }
        "free" => { room.parts.inbox.held = None; room.parts.inbox.clock.hold(None); }
        "settled" => { let s = &mut room.parts.inbox; s.view.entered = None; s.view.empty = Some(Motion::still(1.0)); }
        "count" => eprintln!("esperan {}", super::waiting(room)),
        // How many times the page has been drawn: between two of these, at rest, it must not grow.
        "frames" => eprintln!("dibujos {}", DRAWN.load(std::sync::atomic::Ordering::Relaxed)),
        "talk" => if let Some(chat) = &room.parts.inbox.chat { eprintln!("  abierta: {} mensajes", chat.count()) } else { for i in super::all(room).iter().filter(|i| !i.talk.is_empty()) { eprintln!("  {} {} · {} mensajes · {} {}", i.source.key(), i.who, i.talk.len(), if i.past { "no espera" } else { "espera" }, if i.picture.is_empty() { "sin foto" } else { "con foto" }); } }
        "status" => { let s = &room.parts.inbox; eprintln!("fuentes {:?} leídas {:?}", s.marks.on, s.reading); for i in super::all(room).iter().take(12) { eprintln!("  {} {} · {} · {}", i.source.key(), i.who, i.subject, i.weight); } }
        _ => return false,
    }
    true
}

/// Draws of the page since the start, to see that at rest there are none.
pub static DRAWN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// With `BRUH_UNSEEN` a script draws without putting anything in sight of whoever is at the computer: its photos come from the
/// window itself, and a test copy on their screen looks like their own Bruh asking for something.
pub fn unseen(cx: &mut Context<Room>) {
    if std::env::var_os("BRUH_UNSEEN").is_none() { return; }
    #[cfg(target_os = "macos")]
    cx.spawn(async move |_, cx| loop {
        if let Some(main) = objc2::MainThreadMarker::new() {
            for window in objc2_app_kit::NSApplication::sharedApplication(main).windows().iter() { window.setAlphaValue(0.0); window.setIgnoresMouseEvents(true); }
        }
        cx.background_executor().timer(std::time::Duration::from_millis(12)).await;
    }).detach();
    #[cfg(not(target_os = "macos"))]
    let _ = cx;
}
