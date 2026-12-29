//! Orders of a script for the card: `call <what>`. The call is made up in the window's own line, so he goes up and the card shows
//! as with a real one; nothing talks to a model or opens the microphone.
use crate::room::{CallLine, Room};
use bruh_core::model::{Answer, Approval, Question};
use bruh_voice::Phase;
use gpui::*;

pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "call" { return false; }
    let (word, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    let line = |phase, mine, text: &str| CallLine { phase: Some(phase), mine, text: text.into(), provider: "Phonic".into(), ..CallLine::default() };
    // Each made-up state starts without what the one before was doing.
    if !matches!(word, "shot" | "state" | "hover" | "pick" | "type" | "ask" | "answered" | "pointing" | "scene" | "film" | "aide") { (room.parts.call.muted, room.parts.call.pointing) = (false, false); room.looking.clear(); }
    match word {
        "his" => room.line = line(Phase::Speaking, false, "Claro, ya la abro y la apunto"),
        "mine" => room.line = line(Phase::Listening, true, "Abre Notas y apunta la lista de la compra"),
        "molde" => room.line = line(Phase::Listening, true, "¿Qué archivos cambiaron hoy?"),
        // A longer answer, in several lines.
        "long" => room.line = line(Phase::Speaking, false, "Hoy cambiaste veintisiete archivos en Bruh. Lo más grande fue la ventana de automatizaciones, y todavía hay un chat trabajando en la app del iPhone."),
        // The one of all of Bruh, as its button begins it but with nobody at the other end: `call own`, and `call hang`.
        "own" => { let _ = super::begin(room, window, cx); room.line = line(Phase::Connecting, false, ""); }
        "hang" => room.line = CallLine::default(),
        "say" => room.line = line(Phase::Listening, true, rest),
        "tell" => room.line = line(Phase::Speaking, false, rest),
        // A tool of his, answered by the window: `call aide open_in_bruh {"place": "settings", "name": "fondo"}`.
        "aide" => {
            let (tool, input) = rest.split_once(' ').unwrap_or((rest, "{}"));
            let (reply, answer) = std::sync::mpsc::channel();
            crate::aide::answer(room, crate::body::Wish { tool: tool.into(), input: serde_json::from_str(input).unwrap_or_default(), reply }, window, cx);
            println!("{tool}: {:?}", answer.try_recv());
        }
        "quiet" => room.line = line(Phase::Listening, false, ""),
        "connecting" => room.line = line(Phase::Connecting, false, ""),
        "muted" => { room.line = line(Phase::Listening, false, ""); room.parts.call.muted = true; }
        "notice" => room.line = CallLine { notice: "Se cortó la conexión un momento. Sigo aquí.".into(), ..line(Phase::Listening, false, "") },
        "pointing" => room.parts.call.pointing = rest != "off",
        // Answered by the model of the chat, waiting for it, and running a tool.
        "chat" => room.line = CallLine { provider: "Sonnet 5.6".into(), notice: "Gemini llegó a su límite gratis por ahora.".into(), ..line(Phase::Listening, false, "") },
        "thinking" => { room.line = CallLine { provider: "Sonnet 5.6".into(), ..line(Phase::Listening, true, "Ordena mis descargas por fecha") }; room.looking = "Pensando…".into(); }
        "tool" => { room.line = line(Phase::Listening, false, ""); room.looking = "Leyendo la ventana de Notas".into(); }
        "off" => room.line = CallLine::default(),
        "ask" => ask(room, rest),
        "answered" => { for a in room.desk.read(|s| s.approvals.iter().map(|a| a.id.clone()).collect::<Vec<_>>()) { let done = room.desk.decide(&a, Answer::Deny, false); room.say(done, cx); } }
        "hover" | "pick" | "type" => {
            let Some(view) = room.parts.call.view.clone() else { eprintln!("la tarjeta no está puesta"); return true };
            let (word, rest) = (word.to_owned(), rest.to_owned());
            let shown = room.parts.call.window.borrow().to_owned();
            cx.defer(move |cx| {
                let _ = shown.map(|w| w.update(cx, |_, window, cx| view.update(cx, |card, cx| {
                    match word.as_str() {
                        "hover" => (card.hover, card.forced) = (rest != "off", rest != "off"),
                        "pick" => if let Some(a) = card.scene.asks.first() && let Some(q) = a.questions.first() && let Some(option) = q.options.get(rest.parse().unwrap_or(0)) {
                            let picked = (a.id.clone(), q.id.clone(), option.0.clone());
                            card.picked = vec![picked];
                        },
                        _ => if let Some(f) = card.others.values().next() { f.0.clone().update(cx, |f, cx| f.set_value(rest.clone(), window, cx)); },
                    }
                    card.tick(cx);
                    cx.notify();
                })));
            });
        }
        "shot" => shot(room, rest, cx),
        // All that is over the desktop, him, the window he swallows and what is said: `call scene /a.png`, or many of them one after
        // another with their moment in the name, `call film /folder/name 1500`.
        // Nothing of it is drawn out of sight: it is drawn for a moment first, so that what moves gets to its place.
        "scene" => {
            let (to, me) = (rest.to_owned(), cx.entity());
            cx.spawn(async move |_, cx| {
                for _ in 0..14 { let _ = cx.update(|cx| scene(&me, cx)); cx.background_executor().timer(std::time::Duration::from_millis(30)).await; }
                if let Some(p) = cx.update(|cx| scene(&me, cx)) { println!("foto {to} {:?}", p.save(&to)); }
            }).detach();
        }
        "film" => {
            let (to, long) = rest.rsplit_once(' ').map(|(a, b)| (a.to_owned(), b.parse::<u128>().unwrap_or(1500))).unwrap_or((rest.into(), 1500));
            let me = cx.entity();
            cx.spawn(async move |_, cx| {
                let (from, mut all) = (std::time::Instant::now(), vec![]);
                while from.elapsed().as_millis() < long {
                    let at = from.elapsed().as_millis();
                    if let Some(p) = cx.update(|cx| scene(&me, cx)) { all.push((at, p)); }
                    cx.background_executor().timer(std::time::Duration::from_millis(12)).await;
                }
                for (at, p) in &all { let _ = p.save(format!("{to}-{at:04}.png")); }
                println!("película {to}: {}", all.len());
            }).detach();
        }
        "state" => {
            let card = room.parts.call.view.as_ref().map(|v| { let v = v.read(cx); (v.scene.staged, v.scene.anchor, v.placed(), v.hover) });
            println!("call live={} own={} shape={:?} seen={} card={card:?} staged={} head={:?}", room.line.phase.is_some(), super::above(room), room.parts.stage.shape, room.parts.call.window.borrow().is_some(), crate::float::staged(room, cx), crate::float::head(room, cx));
        }
        other => eprintln!("la tarjeta no conoce «{other}»"),
    }
    true
}
fn ask(room: &mut Room, kind: &str) {
    let desk = room.desk.clone();
    let chat = desk.read(|s| s.chats.first().map(|c| c.id.clone())).unwrap_or_else(|| desk.start(room.new.clone()));
    let question = kind == "question";
    let item = Approval {
        id: "muestra".into(), chat, title: if question { "Tengo una pregunta".into() } else { "¿Ejecuto este comando?".into() },
        reason: "Instala las dependencias y corre las pruebas antes de subir.".into(), detail: if question { String::new() } else { "cd app && npm install\nnpm test -- --watch=false".into() },
        questions: if question { vec![Question { id: "q".into(), text: "¿Qué base de datos uso para las pruebas?".into(), options: vec![("La local".into(), "Más rápida, con datos de ejemplo".into()), ("La de ensayo".into(), String::new())], many: false }] } else { vec![] },
        delicate: false, yes: String::new(), lasting: kind == "lasting", ..Approval::default()
    };
    std::thread::spawn(move || eprintln!("respondió {:?}", desk.ask(item)));
}
/// The card alone, over a plain colour so what is clear shows.
fn shot(room: &mut Room, to: &str, cx: &mut Context<Room>) {
    let (shown, to) = (room.parts.call.window.borrow().to_owned(), to.to_owned());
    cx.defer(move |cx| {
        let Some(window) = shown else { println!("call: no hay tarjeta"); return };
        let got = AnyWindowHandle::from(window).update(cx, |_, window, cx| { for _ in 0..2 { window.refresh(); window.draw(cx).clear(cx); } window.render_to_image() });
        match got {
            Ok(Ok(mut picture)) => {
                for p in picture.pixels_mut() {
                    let a = p.0[3] as u32;
                    for (i, under) in [74u32, 92, 112].into_iter().enumerate() { p.0[i] = (p.0[i] as u32 + under * (255 - a) / 255).min(255) as u8; }
                    p.0[3] = 255;
                }
                match picture.save(&to) { Ok(()) => println!("foto {to}"), Err(why) => println!("foto {to}: {why}") }
            }
            other => println!("call: sin foto {:?}", other.map(|r| r.map(|_| ()))),
        }
    });
}
/// The top of the screen as the user has it: at one pixel for each point, over the plain colour of a desktop.
fn scene(room: &Entity<Room>, cx: &mut App) -> Option<image::RgbaImage> {
    let (screen, card) = { let r = room.read(cx); (crate::float::screens().first()?.full, r.parts.call.view.as_ref().and_then(|v| v.read(cx).placed()).zip(*r.parts.call.window.borrow())) };
    let mut all = crate::float::scene(room, cx);
    if let Some((at, window)) = card && let Ok(Ok(p)) = AnyWindowHandle::from(window).update(cx, |_, window, cx| { window.refresh(); window.draw(cx).clear(cx); window.render_to_image() }) { all.push((p, at)); }
    let mut whole = image::RgbaImage::from_pixel(screen.w as u32, screen.h as u32, image::Rgba([74, 92, 112, 255]));
    for (p, at) in all {
        let p = image::imageops::resize(&p, at.w.max(1.0) as u32, at.h.max(1.0) as u32, image::imageops::FilterType::Triangle);
        image::imageops::overlay(&mut whole, &p, (at.x - screen.x) as i64, (at.y - screen.y) as i64);
    }
    Some(whole)
}
