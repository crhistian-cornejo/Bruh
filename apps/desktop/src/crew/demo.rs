//! Script words for the screenshots: sample agents, tasks and helpers, the same as the ones the Swift pictures were taken with.
//! Nothing is sent to any model.
use super::{At, edit, go, helpers as seen};
use crate::{room::Room, stage};
use bruh_core::{crew::{ASKS, Member, Profile, Seat, Task, Run, seat, helpers::{Helper, State as Work}}, desk::Live, model::*};
use gpui::{prelude::*, *};

fn profile(n: usize, name: &str, client: Client, model: &str, effort: &str, role: &str) -> Profile {
    Profile { id: format!("demo-{name}"), name: name.into(), client, model: model.into(), effort: effort.into(), role: role.into(), tone: Some(n), can_edit: true, ..Profile::default() }
}
fn said(n: usize, text: &str, agent: &str, client: Client, model: &str, ago: f64) -> Item {
    Item { id: format!("demo-i{n}"), text: text.into(), mine: agent.is_empty(), agent: agent.into(), client: Some(client), model: model.into(), created: now() - ago, ..Item::default() }
}
/// Thousands of tokens of each task.
fn spent(all: &[u64]) -> Vec<bruh_core::crew::Spent> { all.iter().map(|n| bruh_core::crew::Spent { sent: n * 1000, ..Default::default() }).collect() }
fn members(folder: &str, more: bool) -> Vec<Member> {
    let mut revisor = profile(0, "revisor", Client::Claude, "claude-opus-5-5", "high", "Revisa errores de audio y propone arreglos pequeños.");
    (revisor.folder, revisor.soul) = (Some(folder.into()), "Directo y con humor seco. Prefiere arreglos pequeños.".into());
    let portadas = profile(1, "portadas", Client::Codex, "gpt-5.6", "", "Prepara portadas y textos para el equipo.");
    let correo = profile(2, "correo", Client::Claude, "claude-sonnet-5-5", "", "Revisa mi Gmail y resume lo urgente.");
    let mut notas = profile(3, "notas", Client::Claude, "claude-haiku-5-5", "", "Ordena las notas de las reuniones.");
    notas.can_edit = false;
    let pruebas = profile(4, "pruebas", Client::Claude, "claude-opus-5-5", "medium", "Corre las pruebas y avisa si algo falla.");
    let mut failed = said(4, "ChatGPT agotó su cuota. Se renueva el 24 de diciembre, 09:00.", "portadas", Client::Codex, "", 7200.0);
    failed.failed = true;
    let mut all = vec![
        Member { profile: revisor, items: vec![said(1, "Busca por qué suena un chasquido al pausar", "", Client::Claude, "", 900.0),
            said(2, "El chasquido venía de cortar la señal sin rampa. Añadí una rampa de **8 ms** al pausar.\n\n¿La pruebo con tu canción?", "revisor", Client::Claude, "claude-opus-5-5", 840.0)], session: None, spent: spent(&[42, 130, 88, 260, 61, 190, 74, 310, 120, 84]), news: 0, ..Member::default() },
        Member { profile: portadas, items: vec![said(3, "Haz tres ideas de portada para Cometa", "", Client::Codex, "", 7300.0), failed], session: None, spent: spent(&[210]), news: 0, ..Member::default() },
        Member { profile: correo, items: vec![], session: None, spent: vec![], news: 0, ..Member::default() },
        Member { profile: notas, items: vec![said(5, "Resume la reunión de hoy", "", Client::Claude, "", 11000.0),
            said(6, "Tres acuerdos: salir el viernes, cerrar el panel y probar en Windows.", "notas", Client::Claude, "claude-haiku-5-5", 10900.0)], session: None, spent: spent(&[33, 58, 41]), news: 0, ..Member::default() },
        Member { profile: pruebas, items: vec![], session: None, spent: vec![], news: 0, ..Member::default() },
    ];
    if more {
        for (i, name) in ["guia", "icono", "precios", "web"].into_iter().enumerate() {
            all.push(Member { profile: profile(5 + i, name, Client::Claude, "claude-sonnet-5-5", "", &format!("Ayuda con {name}.")), items: vec![], session: None, spent: vec![], news: 0, ..Member::default() });
        }
    }
    all
}
fn steps() -> Vec<Step> {
    vec![Step { id: "1".into(), kind: Kind::Command, title: "Ejecutó las pruebas".into(), detail: "swift test".into(), ..Step::default() },
        Step { id: "2".into(), kind: Kind::Edit, title: "Leyó Colores.swift".into(), detail: "Colores.swift".into(), ..Step::default() }]
}
fn folder() -> String {
    let at = bruh_core::store::home().join("cometa");
    let _ = std::fs::create_dir_all(&at);
    at.to_string_lossy().into_owned()
}
/// A conversation with the two first messages of the Swift pictures, in sight.
fn talk(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let id = room.desk.start(room.new.clone());
    room.desk.edit(&id, |c| {
        c.title = "Revisa el proyecto con dos agentes".into();
        c.items = vec![Item { id: "demo-q".into(), ..Item::mine("Revisa el proyecto con dos agentes") }, said(20, "Voy a repartir la revisión.", "", Client::Claude, "claude-opus-5-5", 60.0)];
        c.items[1].mine = false;
        c.updated = now();
    });
    room.show(Some(id), window, cx);
}
fn helpers() -> Vec<Helper> {
    let engine = |client, model: &str, effort: &str| Engine { client, model: model.into(), effort: effort.into() };
    let mut one = Helper::pretend("Revisar audio", "Revisa el código de audio de Cometa y busca por qué suena un chasquido al pausar.", engine(Client::Claude, "claude-opus-5-5", "high"));
    one.draft = "El chasquido viene de cortar la señal **sin rampa**.".into();
    one.steps = steps();
    let busy = |title: &str| Step { id: format!("demo-{title}"), title: title.into(), running: true, ..steps()[0].clone() };
    one.steps.push(busy("Revisando archivos"));
    let mut two = Helper::pretend("Pruebas", "Corre las pruebas.", engine(Client::Codex, "gpt-5.6", "medium"));
    two.steps = vec![busy("Ejecutando comandos")];
    let mut three = Helper::pretend("Documentación", "Revisa la guía.", engine(Client::Claude, "claude-haiku-5-5", ""));
    (three.state, three.answer, three.ended) = (Work::Done, "La guía está al día.".into(), Some(now() - 2.0));
    vec![one, two, three]
}

/// The ones of «En marcha»: who works, who waits, who needs you and who ended.
fn at_work(s: &mut bruh_core::desk::State, dir: &str, how: &str) {
    let engine = |client, model: &str, effort: &str| Engine { client, model: model.into(), effort: effort.into() };
    let doing = |title: &str| vec![Step { id: format!("demo-{title}"), title: title.into(), running: true, ..steps()[0].clone() }];
    let talk = |id: &str, title: &str, asked: &str, e: Engine, ago: f64| Chat { id: format!("demo-c-{id}"), title: title.into(), project: Some(dir.into()), engine: e, items: vec![Item { created: now() - ago, ..Item::mine(asked) }], created: now() - ago, updated: now() - ago, ..Chat::default() };
    let answer = |text: &str, ago: f64| Item { created: now() - ago, client: Some(Client::Claude), ..Item::note(text, false) };
    let live = |e: &Engine, steps: Vec<Step>, ago: f64| { let mut l = Live::pretend("", steps); (l.engine, l.started) = (e.clone(), now() - ago); l };
    let run = |text: &str, steps: Vec<Step>, ago: f64, tokens: u64| { let mut r = Run::pretend(Task { text: text.into(), folder: Some(dir.into()), ..Task::default() }, "", steps); (r.started, r.tokens) = (now() - ago, tokens); r };
    s.chats.retain(|c| !c.id.starts_with("demo-c-"));
    s.live.clear(); s.queue.clear(); s.approvals.clear(); s.passing.clear(); s.crew.live.clear(); s.crew.waiting.clear(); s.crew.helpers.working.clear();
    if how == "nada" { return; }
    let (opus, sol) = (engine(Client::Claude, "claude-opus-5-6", "high"), engine(Client::Codex, "gpt-6.2-sol", ""));
    let long = how == "largo";
    let title = if long { "Rediseña el flujo de compra completo con pago en un paso, direcciones guardadas y recibos por correo para tiendas con varias monedas" } else { "Rediseña el pago" };
    let asked = if long { "Quiero que el pago quepa en una sola pantalla, que recuerde la dirección, que acepte tres monedas y que mande el recibo sin que nadie tenga que pedirlo otra vez" } else { "Que el pago quepa en una sola pantalla" };
    let shop = talk("pago", title, asked, opus.clone(), 412.0);
    s.live.insert(shop.id.clone(), live(&opus, doing(if long { "Editando app/tienda/pago/pantalla/confirmacion/resumen_del_pedido_con_varias_monedas.rs" } else { "Editando pago.rs" }), 412.0));
    let of = shop.id.clone();
    s.chats.push(shop);
    if how == "uno" { return; }
    let mut tests = Helper::pretend("Pruebas del pago", "Corre las pruebas del pago y apunta las que fallan", sol.clone());
    (tests.steps, tests.started, tests.spent) = (doing("Ejecutando cargo test"), now() - 200.0, 48_200);
    let mut texts = Helper::pretend("Textos", "Revisa los textos en inglés y en chino", engine(Client::Claude, "claude-haiku-5-5", ""));
    (texts.state, texts.started, texts.ended, texts.spent) = (Work::Done, now() - 300.0, Some(now() - 160.0), 12_900);
    texts.answer = "Todos traducidos: corregí dos en chino.".into();
    s.crew.helpers.working.insert(of.clone(), vec![tests, texts]);
    let mut asks = talk("subir", "Publica la guía", "Sube la guía nueva a la web", sol.clone(), 95.0);
    asks.project = Some("/demo/guia".into());
    s.live.insert(asks.id.clone(), live(&sol, vec![], 95.0));
    s.approvals.push(Approval { id: "demo-permiso".into(), chat: asks.id.clone(), title: "¿Ejecutar git push?".into(), detail: "git push origin guia".into(), ..Approval::default() });
    let mut cut = talk("correo", "Resumen de la semana", "Resume los correos de la semana", opus.clone(), 5_400.0);
    cut.items.push(Item { cut: true, ..answer("Bruh se cerró a mitad de esta tarea.", 5_100.0) });
    let mut stopped = talk("fotos", "Ordena las fotos", "Ordena las fotos del viaje por fecha", sol.clone(), 900.0);
    stopped.items.push(Item { stopped: true, ..answer("Detenido.", 700.0) });
    let mut done = talk("precios", "Tabla de precios", "Compara los tres planes en una tabla", opus.clone(), 2_000.0);
    done.items.push(answer("La tabla está en Precios.md, con los tres planes y sus límites.", 1_500.0));
    done.news = true;
    s.queue.insert(of, vec![bruh_core::hand::Extra::new("Después, prueba con una tarjeta rechazada", vec![])]);
    s.chats.extend([asks, cut, stopped, done]);
    if let Some(m) = s.crew.members.iter_mut().find(|m| m.profile.id == "demo-notas") { m.news = 1; for i in &mut m.items { i.created = now() - 600.0; } }
    s.crew.live.insert("demo-revisor".into(), run("Busca por qué suena un chasquido al pausar", doing("Leyendo Pausa.swift"), 64.0, 31_400));
    s.crew.waiting.insert("demo-revisor".into(), [Task { id: "demo-t".into(), text: "Prueba lo mismo en Windows".into(), folder: Some(dir.into()), ..Task::default() }].into());
    if how != "muchos" { return; }
    for (n, (name, task, step)) in [("demo-pruebas", "Corre la batería completa", "Ejecutando cargo test"), ("demo-correo", "Resume lo urgente de hoy", "Buscando en Gmail"), ("demo-portadas", "Tres ideas de portada para Cometa", "Editando portada.svg")].into_iter().enumerate() {
        s.crew.live.insert(name.into(), run(task, doing(step), 30.0 + 47.0 * n as f64, 9_000 * (n as u64 + 1)));
    }
    for (n, name) in ["Accesibilidad", "Búsqueda", "Informe de ventas", "Migración", "Panel de ajustes", "Recibos"].into_iter().enumerate() {
        let mut c = talk(&format!("mas-{n}"), name, "Déjalo listo para revisar", if n % 2 == 0 { opus.clone() } else { sol.clone() }, 60.0 * (n + 2) as f64);
        if n < 3 { s.live.insert(c.id.clone(), live(&c.engine, vec![], 60.0 * (n + 2) as f64)); } else { c.items.push(answer("Listo: quedó probado y con su nota.", 500.0 + 60.0 * n as f64)); c.news = true; }
        s.chats.push(c);
    }
}

/// Real files changed in the sample project, with their two pictures, so that the card can be undone.
fn changed(home: &std::path::Path, folder: &str) -> Option<Changes> {
    let at = std::path::Path::new(folder);
    let write = |name: &str, text: &str| { let file = at.join(name); if let Some(dir) = file.parent() { let _ = std::fs::create_dir_all(dir); } let _ = std::fs::write(file, text); };
    write("Audio/Pausa.swift", "func pause() {\n    player.stop()\n}\n");
    write("Notas.md", "# Notas\n");
    let album = bruh_core::snapshot::Album::open(home, at).ok()?;
    let before = album.take().ok()?;
    write("Audio/Pausa.swift", "func pause() {\n    ramp(over: 0.008)\n    player.pause()\n}\n");
    write("Audio/Rampa.swift", "func ramp(over seconds: Double) {}\n");
    let after = album.take().ok()?;
    let files = album.between(&before, &after).ok()?;
    Some(Changes { folder: folder.into(), before, after, files, ..Changes::default() })
}

pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "agents" { return false; }
    let (word, more) = rest.split_once(' ').unwrap_or((rest, ""));
    match word {
        "gif" => if let Some(fields) = room.parts.crew.fields() { fields.search.update(cx, |f, cx| f.set_value(more.to_owned(), window, cx)); },
        "demo" => {
            let mut all = members(&folder(), more == "muchos");
            // `demo 20`: as many as said, to see what so many weigh.
            for i in all.len()..more.parse().unwrap_or(0) { all.push(Member { profile: profile(i, &format!("agente{i}"), Client::Claude, "claude-sonnet-5-5", "", "Ayuda en lo que haga falta."), items: vec![], session: None, spent: vec![], news: 0, ..Member::default() }); }
            let dir = folder();
            room.desk.stand(move |s| { s.crew.members = all; s.crew.live.clear(); s.crew.waiting.clear(); if !s.prefs.projects.contains(&dir) { s.prefs.projects.push(dir); } });
        }
        // One of each number over their faces: a question, tasks under way and answers nobody has read.
        "avisos" => {
            room.desk.stand(|s| {
                for (n, m) in s.crew.members.iter_mut().enumerate() { if n == 3 { m.news = 2; } }
                let ids: Vec<String> = s.crew.members.iter().map(|m| m.profile.id.clone()).collect();
                if let Some(id) = ids.first() {
                    s.crew.live.insert(id.clone(), Run::pretend(Task { text: "Busca el chasquido".into(), ..Task::default() }, "", steps()));
                    s.crew.waiting.insert(id.clone(), [Task { text: "Y prueba en Windows".into(), ..Task::default() }].into());
                }
                if let Some(id) = ids.get(1) { s.approvals.push(Approval { id: "demo-aviso".into(), chat: format!("{}{id}", bruh_core::crew::ASKS), title: "¿Qué portada prefieres?".into(), ..Approval::default() }); }
            });
        }
        // The agent's last answer is given files that it changed.
        "changed" => {
            let Some(changes) = changed(&room.desk.home, &folder()) else { return true };
            let agent = format!("demo-{more}");
            room.desk.stand(move |s| { if let Some(i) = s.crew.members.iter_mut().find(|m| m.profile.id == agent).and_then(|m| m.items.iter_mut().rev().find(|i| !i.mine)) { i.changes = Some(changes); } });
        }
        // The agent's last answer links to a film or a picture.
        "media" => {
            let Some((name, file)) = more.split_once(' ') else { return true };
            let (agent, text) = (format!("demo-{name}"), format!("[Mira el vídeo terminado](<{file}>)\n\n19 segundos, con sonido."));
            room.desk.stand(move |s| { if let Some(i) = s.crew.members.iter_mut().find(|m| m.profile.id == agent).and_then(|m| m.items.iter_mut().rev().find(|i| !i.mine)) { i.text = text; } });
        }
        "long" => {
            let (agent, text) = (format!("demo-{more}"), "Reviso el paso final y las transiciones del vídeo exportado, con su sonido y sus colores.\n\n".repeat(16));
            room.desk.stand(move |s| { if let Some(i) = s.crew.members.iter_mut().find(|m| m.profile.id == agent).and_then(|m| m.items.iter_mut().rev().find(|i| !i.mine)) { i.text = text; } });
        }
        "fold" => { let key = format!("folded {more}"); if !room.parts.speech.opened.remove(&key) { room.parts.speech.opened.insert(key); } room.remeasure(); cx.notify(); }
        // The card of the reviewer while it is put back, and after it could not be.
        "undoing" => room.parts.speech.undoing = (more != "off").then(|| "demo-i2".into()),
        "failed" => { room.parts.speech.undo_failed.insert("demo-i2".into(), "Audio/Pausa.swift cambió después en las mismas líneas. No toqué nada, para no perder lo nuevo.".into()); }
        "empty" => room.desk.stand(|s| { s.crew.members.clear(); s.crew.live.clear(); s.crew.waiting.clear(); }),
        "work" => {
            let talk = (more == "talk").then(|| room.chat.clone()).flatten();
            let who = talk.as_ref().map_or("demo-pruebas".to_owned(), |t| seat("demo-pruebas", t));
            let task = Task { text: "Corre las pruebas de Cometa y dime cuál falla".into(), talk, ..Task::default() };
            let mut done = steps();
            done.push(Step { id: "3".into(), kind: Kind::Command, title: "Ejecutando las pruebas".into(), running: true, ..Step::default() });
            let run = Run::pretend(task, "Las pruebas van por la mitad: **18 de 40** pasan hasta ahora.", done);
            let queued = more.is_empty();
            room.desk.stand(move |s| {
                s.crew.live.insert(who, run);
                if queued { s.crew.waiting.insert("demo-pruebas".into(), [Task { text: "Después, sube los cambios a una rama".into(), ..Task::default() }].into()); }
            });
        }
        // What its automations found, the times they found nothing, and one of them at work.
        "rutinas" => {
            let ran = |n: usize, text: &str, name: &str, quiet: u32, ago: f64| Item { ran: Some(Ran { id: name.into(), name: name.into(), quiet }), ..said(n, text, "correo", Client::Claude, "claude-sonnet-5-5", ago) };
            let silent = |n: usize, name: &str, times: u32, ago: f64| ran(n, &bruh_core::routine::silent(name, times), name, times, ago);
            let items = vec![Item { created: now() - 9000.0, ..Item::mine("¿Algo urgente hoy?") }, said(60, "Nada urgente. La factura de la luz vence el viernes.", "correo", Client::Claude, "claude-sonnet-5-5", 8900.0), silent(61, "Monitor de gastos", 6, 5400.0),
                ran(62, "Encontré **dos gastos nuevos**: S/ 42.90 en el supermercado y S/ 18.00 en transporte. Ya están anotados.", "Monitor de gastos", 0, 1800.0), silent(63, "Limpieza de disco con un nombre bastante más largo de lo normal", 1, 700.0)];
            room.desk.stand(move |s| {
                if let Some(m) = s.crew.members.iter_mut().find(|m| m.profile.id == "demo-correo") { m.items = items; }
                s.crew.live.insert(bruh_core::crew::spot("demo-correo", "gastos"), Run::pretend(Task { text: "Revisa Gmail en busca de gastos".into(), title: "Monitor de gastos".into(), routine: Some("gastos".into()), ..Task::default() }, "", steps()));
            });
        }
        // All of them at once, to see their faces.
        "busy" => room.desk.stand(|s| for id in s.crew.members.iter().map(|m| m.profile.id.clone()).collect::<Vec<_>>() {
            s.crew.live.entry(id).or_insert_with(|| Run::pretend(Task { text: "Revisa la seguridad de esta Mac".into(), ..Task::default() }, "", steps()));
        }),
        // «En marcha» with something in each of its groups: `board`, `board uno`, `board muchos`, `board largo`, and `board nada`.
        "board" => { let (dir, more) = (folder(), more.to_owned()); room.desk.stand(move |s| at_work(s, &dir, &more)); }
        "talk" => talk(room, window, cx),
        // The reviewer called from a conversation, where it already answered, while it does something else in its own chat. Another is still at it there.
        "hilo" => {
            let id = room.desk.start(room.new.clone());
            let asked = Item { created: now() - 400.0, ..Item::mine("@revisor mira por qué chasquea el audio, y @portadas prepara tres ideas para Cometa") };
            let answer = said(31, "Era la rampa del pago: el sonido se cortaba de golpe. Ya baja en **8 ms** y no chasquea.", "revisor", Client::Claude, "claude-opus-5-5", 120.0);
            let (first, log) = (said(30, "Queda revisar el audio y elegir portada. Lo demás está listo.", "Bruh", Client::Claude, "claude-opus-5-5", 700.0), vec![asked.clone(), answer.clone()]);
            room.desk.edit(&id, |c| {
                c.title = "Preparar el lanzamiento de Cometa".into();
                c.items = vec![Item { created: now() - 760.0, ..Item::mine("¿Qué falta para publicar?") }, Item { agent: String::new(), ..first }, asked.clone(), answer];
                c.updated = now();
            });
            let talk = id.clone();
            room.desk.stand(move |s| {
                let doing = |title: &str| vec![steps()[1].clone(), Step { id: "9".into(), title: title.into(), running: true, ..steps()[0].clone() }];
                if let Some(m) = s.crew.members.iter_mut().find(|m| m.profile.id == "demo-revisor") { m.seats = vec![Seat { talk: talk.clone(), items: log, session: None }]; }
                if let Some(m) = s.crew.members.iter_mut().find(|m| m.profile.id == "demo-portadas") { m.seats = vec![Seat { talk: talk.clone(), items: vec![asked.clone()], session: None }]; }
                let run = |talk: Option<String>, text: &str, title: &str| Run::pretend(Task { text: text.into(), talk, ..Task::default() }, "", doing(title));
                s.crew.live.insert(seat("demo-portadas", &talk), run(Some(talk.clone()), &asked.text, "Dibujando la segunda portada"));
                if let Some(m) = s.crew.members.iter_mut().find(|m| m.profile.id == "demo-revisor") { m.items.push(Item::mine("Ahora prueba lo mismo en Windows")); }
                s.crew.live.insert("demo-revisor".into(), run(None, "Ahora prueba lo mismo en Windows", "Ejecutando cargo test"));
            });
            room.show(Some(id), window, cx);
        }
        // Three groups: one with only faces that one of them is answering, one with an emblem, and one with nothing said yet.
        "grupos" => {
            let who = |all: &[&str]| all.iter().map(|n| format!("demo-{n}")).collect::<Vec<_>>();
            let make = |name: &str, all: &[&str], emblem: &str, lead: Option<&str>, words: Vec<Item>, ago: f64| {
                let id = room.desk.put_band(None, name, Band { members: who(all), emblem: emblem.into(), lead: lead.map(|n| format!("demo-{n}")), ..Band::default() }).unwrap_or_default();
                room.desk.edit(&id, |c| { c.items = words; c.updated = now() - ago; });
                id
            };
            let team = make("Equipo de Cometa", &["revisor", "portadas", "notas"], "", None, vec![Item::mine("¿Qué falta para salir el viernes?"),
                said(50, "Queda probar el audio en Windows. El chasquido ya no está.", "revisor", Client::Claude, "claude-opus-5-5", 900.0), said(51, "Los tres acuerdos de la reunión están hechos menos cerrar el panel.", "notas", Client::Claude, "claude-haiku-5-5", 860.0)], 860.0);
            make("Lanzamiento", &["portadas", "correo", "pruebas"], "compass", None, vec![Item::mine("Preparad la nota de prensa"), said(52, "La primera versión está lista, con dos titulares para elegir y una foto de portada.", "portadas", Client::Codex, "gpt-5.6", 7200.0)], 7200.0);
            make("Arreglos rápidos", &["pruebas", "revisor"], "tools", Some("revisor"), vec![], 90_000.0);
            if more == "trabaja" { let talk = team.clone(); room.desk.stand(move |s| { s.crew.live.insert(seat("demo-portadas", &talk), Run::pretend(Task { text: "Tres ideas".into(), talk: Some(talk.clone()), ..Task::default() }, "", steps())); }); }
            // Its lead has shared out the work: two of them at it, one with subagents of its own, and the environment beside.
            if more == "reparte" {
                let (talk, dir) = (team.clone(), folder());
                room.desk.edit(&team, |c| { if let Some(b) = &mut c.band { b.memory = "- Las portadas, siempre en claro y en oscuro\n- El audio se prueba también en Windows\n- Se publica los viernes".into(); } c.project = Some(dir.clone()); c.items.push(Item::mine("Arregla el chasquido y prepara las portadas para el viernes")); c.updated = now(); });
                room.desk.stand(move |s| {
                    let edit = |file: &str, added: u32, removed: u32, running: bool| Step { id: file.into(), kind: Kind::Edit, tool: "edit".into(), title: format!("Editó {file}"), detail: file.into(), added, removed, running, ..Step::default() };
                    let asks = |to: &str| Step { id: to.into(), kind: Kind::Tool, tool: "ask_agent".into(), title: format!("Pidió ayuda a @{to}"), running: true, ..Step::default() };
                    let task = |text: &str, from: bool| Task { text: text.into(), talk: Some(talk.clone()), folder: Some(dir.clone()), from: from.then(|| bruh_core::crew::ask::From { name: "@revisor".into(), ..Default::default() }), ..Task::default() };
                    s.crew.live.insert(seat("demo-revisor", &talk), Run::pretend(task("Arregla el chasquido y prepara las portadas para el viernes", false), "", vec![asks("portadas"), asks("notas")]));
                    s.crew.live.insert(seat("demo-portadas", &talk), Run::pretend(task("Dibuja las dos portadas del lanzamiento", true), "", vec![edit("Portada.swift", 42, 6, false), edit("Colores.swift", 8, 3, true)]));
                    s.crew.live.insert(seat("demo-notas", &talk), Run::pretend(task("Busca de dónde sale el chasquido y corrígelo", true), "", vec![edit("Mezcla.swift", 17, 9, false), edit("Rampa.swift", 31, 0, true)]));
                    s.crew.helpers.working.insert(format!("{ASKS}{}", seat("demo-notas", &talk)), helpers());
                });
                room.show(Some(team.clone()), window, cx);
            }
            if more == "abre" { room.show(Some(team), window, cx); }
            if more == "vacio" { let id = room.desk.read(|s| s.bands().last().map(|c| c.id.clone())); room.show(id, window, cx); }
            if more == "form" { let id = room.desk.read(|s| s.bands().get(1).map(|c| c.id.clone())); if let Some(id) = id { super::bands::edit(room, &id, window, cx); } }
            if more == "nuevo" { super::bands::create(room, window, cx); }
        }
        // What is pending where one is, a group or an agent: after `grupos reparte`, `grupos abre` or `chat`. `largo` has long words.
        "pendientes" => if let Some(list) = super::pending::list(room) {
            use bruh_core::pace::{Duty, On, Stage, Wake};
            let (at, long) = (now(), more == "largo");
            let one = |id: &str, title: &str, agent: &str, state: Stage, on: On, every: u32, high: bool| Duty { id: id.into(), list: list.clone(), title: title.into(), agent: if agent.is_empty() || list.starts_with(ASKS) { String::new() } else { format!("demo-{agent}") }, state, on, every, high, last: at, created: at, updated: at, ..Duty::default() };
            let mut duties = vec![
                one("d1", "Elegir el titular de la nota de prensa", "portadas", Stage::Waiting, On::User, 0, true),
                one("d2", "Probar el audio en Windows", "revisor", Stage::Open, On::Outside, 0, false),
                one("d3", "Publicar la portada", "portadas", Stage::Waiting, On::Agent("demo-revisor".into()), 0, false),
                one("d4", "Mirar si hay errores nuevos en la web", "notas", Stage::Open, On::Outside, 120, false)];
            if long { duties[1].title = "Probar el audio en Windows con auriculares, con altavoces y con una pantalla por HDMI, y apuntar el retraso de cada uno".into(); }
            let who = if list.starts_with(ASKS) { list.clone() } else { format!("{ASKS}{}", seat("demo-revisor", &list)) };
            let wakes = vec![Wake { id: "w1".into(), who, at: at + 2_400.0, note: "Mirar si acabó la revisión de la tienda".into() }];
            match list.strip_prefix(ASKS) { Some(agent) => { let agent = agent.to_owned(); room.desk.stand(move |s| if let Some(m) = s.crew.members.iter_mut().find(|m| m.profile.id == agent) { m.profile.beat = 120; }) } None => room.desk.edit(&list, |c| if let Some(b) = &mut c.band { (b.beat, b.goal) = (60, "Sacar Cometa el viernes, con la web y la nota de prensa listas.".into()); }) }
            room.desk.stand(move |s| { s.pace.duties = duties; s.pace.wakes = wakes; });
        },
        // One of the group in sight asks for leave: after `grupos reparte`.
        "pide" => { let talk = room.chat.clone().unwrap_or_default(); room.desk.stand(move |s| s.approvals.push(Approval { id: "pide".into(), chat: format!("{ASKS}{}", seat("demo-portadas", &talk)), title: "Ejecutar un comando".into(), detail: "swift build".into(), ..Approval::default() })); }
        // It needs a key: after `grupos reparte`, and `clave varios` has two fields.
        "clave" => {
            let talk = room.chat.clone().unwrap_or_default();
            let blank = |name: &str, label: &str| bruh_core::model::Blank { name: name.into(), label: label.into() };
            let (title, secrets) = if more == "varios" { ("Acceso a la base de datos", vec![blank("usuario", "Usuario"), blank("clave", "Contraseña")]) } else { ("Clave de InstaBox", vec![blank("INSTABOX_API_KEY", "Clave de InstaBox")]) };
            room.desk.stand(move |s| s.approvals.push(Approval { id: "clave".into(), chat: format!("{ASKS}{}", seat("demo-portadas", &talk)), title: title.into(), reason: "Para que tus agentes usen tu computadora en la nube.".into(), detail: "https://dashboard.instabox.sh/api-keys".into(), secrets, ..Approval::default() }));
        }
        // What is written in the fields of that card.
        "escribe" => for (key, field) in room.parts.speech.others.iter().map(|(k, f)| (k.clone(), f.0.clone())).collect::<Vec<_>>() { if key.0 == "clave" { field.update(cx, |f, cx| f.set_value(more.to_owned(), window, cx)); } },
        // Who has the computer of the cloud: after `grupos reparte`. `pausa` is its lead going first, `otro` another group.
        "nube" => {
            let here = room.chat.clone().unwrap_or_default();
            let other = room.desk.read(|s| s.bands().iter().map(|c| c.id.clone()).find(|id| *id != here)).unwrap_or_default();
            let (pause, away, at) = (more == "pausa", more == "otro", now());
            room.desk.stand(move |s| {
                let mut turns = bruh_core::instabox::Turns::new(true);
                let (has, waits) = if away { (&other, &here) } else { (&here, &other) };
                let _ = (turns.enter(has, "uno", at), turns.enter(waits, "otro", at));
                if pause { let _ = turns.lead(bruh_core::instabox::First { band: here.clone(), who: "uno".into(), name: "revisor".into(), why: "Medir el chasquido sin nada más en marcha".into(), since: at, until: at + 600.0 }); }
                s.instabox = turns;
            });
        }
        // The reviewer at work in several conversations, one of them with its pull request, which stays in sight.
        "hilos" => {
            let dir = folder();
            let mut ids = Vec::new();
            for (n, title) in ["Arreglar el pago con Bizum", "Accesibilidad del carrito", "Quitar el parpadeo de la portada", "Fecha límite de la oferta de lanzamiento", "Preparar la versión 2.4", "Traducir los correos de la tienda"].into_iter().enumerate() {
                let id = room.desk.start(bruh_core::desk::New { project: Some(dir.clone()), title: title.to_owned(), ..room.new.clone() });
                room.desk.edit(&id, |c| {
                    (c.title, c.project, c.updated) = (title.into(), Some(dir.clone()), now() - 600.0 * (n * n * n) as f64);
                    c.items = vec![Item::mine(&format!("@revisor {title}")), Item { agent: String::new(), ..said(40 + n, "Hecho y probado.", "Bruh", Client::Claude, "claude-opus-5-6", 60.0) }];
                    if n % 2 == 1 || n == 0 { c.ship.pull = serde_json::json!({"number": 128 + n, "url": format!("https://github.com/acme/tienda/pull/{}", 128 + n), "title": title, "state": "OPEN"}); }
                    if n == 0 {
                        let step = |ago: f64, what: Mending, about: &str| Mend { at: now() - ago * 60.0, what, about: about.into(), tokens: if what == Mending::Fixed { 48_000 } else { 0 } };
                        (c.ship.fix, c.ship.waits, c.ship.log) = (true, "Espera a que acaben las comprobaciones.".into(), vec![step(156.0, Mending::Failed, "pruebas"), step(149.0, Mending::Fixed, "cobro.test.ts"), step(108.0, Mending::Asked, "pablo"), step(97.0, Mending::Fixed, "cobro.ts"), step(20.0, Mending::Conflict, "main"), step(12.0, Mending::Fixed, "rutas.ts"), step(4.0, Mending::Ready, "")]);
                    }
                    c.news = n == 3;
                });
                ids.push(id);
            }
            let all = ids.clone();
            room.desk.stand(move |s| {
                if let Some(m) = s.crew.members.iter_mut().find(|m| m.profile.id == "demo-revisor") { m.seats = all.iter().map(|id| Seat { talk: id.clone(), items: vec![Item::mine("mira esto")], session: None }).collect(); }
                s.approvals.push(Approval { id: "demo-hilos".into(), chat: all[2].clone(), title: "¿Publico el cambio?".into(), ..Approval::default() });
                for id in &all[..2] { s.live.insert(id.clone(), Live::pretend("", vec![])); }
            });
            room.show(ids.first().cloned(), window, cx);
        }
        // The place of an agent in the conversation in sight, as when its line there is pressed.
        "sitio" => if let Some(talk) = room.chat.clone() { super::open(room, seat(&format!("demo-{more}"), &talk), window, cx); },
        // The level of the agent in sight, as chosen in its menu.
        "permiso" => {
            let level = match more { "chat" => None, "ask" => Some(Access::Ask), "full" => Some(Access::Full), "read" => Some(Access::Read), _ => Some(Access::Auto) };
            let whose = match &room.parts.crew.at { At::Chat(id) => super::access::Whose::Agent(bruh_core::crew::owner(id).to_owned()), _ => super::access::Whose::Draft };
            super::access::choose(room, whose, level, cx);
        }
        // The environment beside it, or away.
        "place" => { if let Some(id) = room.chat.clone() { let dir = folder(); room.desk.edit(&id, move |c| c.project = Some(dir)); } crate::sides::toggle_place(room, cx); }
        // A key as the keyboard gives it: `agents key escape`.
        "key" => {
            let keystroke = Keystroke { key: more.to_owned(), ..Keystroke::default() };
            window.defer(cx, move |window, cx| { window.dispatch_event(PlatformInput::KeyDown(KeyDownEvent { keystroke, is_held: false, prefer_character_input: false }), cx); });
        }
        // One that has given no sign for many minutes.
        "stuck" => { let name = more.to_owned(); room.desk.stand(move |s| for h in s.crew.helpers.working.values_mut().flatten().filter(|h| h.name == name) { (h.started, h.heard) = (now() - 1500.0, now() - 480.0); for step in &mut h.steps { step.running = false; } }); }
        "helpers" => {
            if room.chat.is_none() { talk(room, window, cx); }
            let Some(chat) = room.chat.clone() else { return true };
            let mut all = helpers();
            if more == "muchos" {
                let one = |name: &str, client, model: &str, title: &str| {
                    let mut h = Helper::pretend(name, "Revisa su parte.", Engine { client, model: model.into(), effort: String::new() });
                    h.started = now() - 84.0;
                    h.steps = vec![Step { running: true, title: title.into(), ..steps()[0].clone() }];
                    h
                };
                all.extend([one("Textos", Client::Antigravity, "gemini-4-neon", "Lee la guía de estilo"), one("Datos", Client::Opencode, "glm-5.3", "Lee los productos"), one("Iconos", Client::Claude, "claude-sonnet-5-5", "Dibuja el carrito"), one("Rendimiento", Client::Codex, "gpt-5.6", "Mide la portada")]);
                all.extend(["Pagos", "Traducción"].map(|n| { let mut h = one(n, Client::Claude, "claude-haiku-5-5", "Listo"); (h.state, h.ended) = (Work::Done, Some(now())); h }));
            }
            room.desk.stand(move |s| { s.live.insert(chat.clone(), Live::pretend("", vec![])); s.crew.helpers.working.insert(chat, all); });
        }
        // The turn ends and the answer keeps who took part.
        "done" => {
            let Some(chat) = room.chat.clone() else { return true };
            room.desk.stand(move |s| {
                let mut all = s.crew.helpers.working.remove(&chat).unwrap_or_default();
                for h in &mut all { if h.state == Work::Working { h.ended = Some(now()); (h.state, h.answer) = if h.name == "Pruebas" { (Work::Failed, "ChatGPT agotó su cuota.".into()) } else { (Work::Done, "Añadí una rampa de 8 ms al pausar.".into()) }; } }
                s.live.remove(&chat);
                if let Some(c) = s.chats.iter_mut().find(|c| c.id == chat) {
                    c.items.push(Item { id: "demo-q2".into(), ..Item::mine("¿Cómo fue?") });
                    let mut answer = said(21, "Los dos terminaron: el audio está arreglado.", "", Client::Claude, "claude-opus-5-5", 1.0);
                    (answer.mine, answer.helpers) = (false, all.iter().map(Helper::record).collect());
                    c.items.push(answer);
                }
            });
        }
        "list" => room.show_agents(window, cx),
        // The gallery: `agents templates`, with the handle of one as under the pointer (`agents templates revisor`) or the number of a group.
        "templates" => { room.show_agents(window, cx); super::templates::show_for_puppet(room, more); }
        // The card of an agent of the list as with the pointer on it: `agents hover revisor`, and `agents hover` takes it away.
        "hover" => { room.show_agents(window, cx); room.parts.crew.templates = false; super::hovercard::show_for_puppet(if more.is_empty() { String::new() } else { format!("demo-{more}") }, cx); }
        "new" => room.create_agent(window, cx),
        "chat" => super::open(room, format!("demo-{more}"), window, cx),
        "form" => {
            if let Some(p) = room.desk.read(|s| s.crew.member(&format!("demo-{more}")).map(|m| m.profile.clone())) { edit(room, p, window, cx); stage::open(room, stage::Page::Agents, window, cx); }
        }
        // As written in the composer.
        "type" => { let text = more.to_owned(); room.fields.text.update(cx, |f, cx| { f.set_value(text, window, cx); f.focus(window, cx); }); }
        "helper" => {
            if let Some(h) = seen::latest_of_chat(room).iter().find(|h| h.name.starts_with(more)) { seen::open(room, h.id.clone(), window, cx); }
        }
        "panel" => { room.side = None; }
        // Moves the chat in sight as the wheel does, and says where each page is: `agents wheel -300`, or with nothing only says it.
        "wheel" => {
            let by = more.parse::<f32>().unwrap_or(0.0);
            if let At::Chat(id) = &room.parts.crew.at && let Some(end) = room.parts.crew.ends.get(&super::chat::place(id, true)) { let at = end.scroll.offset(); end.scroll.set_offset(point(at.x, at.y + px(by))); }
            for (name, end) in &room.parts.crew.ends { eprintln!("rueda: {name} {:.0} de {:.0}", -f32::from(end.scroll.offset().y), f32::from(end.scroll.max_offset().y)); }
        }
        "page" => { if more == "list" { go(room, At::List, window, cx); } }
        "about" => { if !more.is_empty() { super::about::show_for_puppet(room, more, 180.0); } else { super::about::hush(room, cx); } }
        _ => return false,
    }
    cx.notify();
    true
}
