//! Orders for a script: the notch with made up data on a screen with or without a camera, time stopped half way through a move and
//! its picture over a desktop, with the camera and the menu bar drawn where they are.
use super::{feed::*, island::Notch, platform, rules, work::{Act, Job, Place, Round, Stage}};
use crate::room::Room;
use bruh_core::model::{Approval, Client, Question};
use bruh_system::music::{Cue, Song};
use gpui::*;

/// This Mac's screen, or a made up one: `camera` or `pill`.
fn pretend(kind: &str, cx: &App) -> platform::Display {
    let mut display = platform::chosen(cx, "");
    // A laptop's screen with its camera, whatever this Mac shows now.
    if kind == "camera" { let width = display.screen.width; let side = (width - 179.0) / 2.0; display.screen = rules::Screen { width, safe_top: 32.0, left_area: side, right_area: side, menu_bar: 33.0 }; }
    // A screen without a camera, as an outside monitor or a PC.
    if kind == "pill" { display.screen = rules::Screen { width: display.screen.width, menu_bar: 33.0, ..Default::default() }; }
    display
}
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "notch" { return false; }
    let (word, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    if word == "on" {
        super::close(room, cx);
        let display = pretend(rest, cx);
        eprintln!("pantalla {:?} cámara {:?}", display.screen, rules::camera(&display.screen));
        super::open_on(room, display, window, cx);
        return true;
    }
    // `real 3` puts so many conversations of the desk at work, and `real end` ends the first that is: nothing here is told to the notch,
    // that has to find out by itself.
    if word == "real" {
        if rest == "end" {
            room.desk.stand(|s| {
                let first = s.live.iter().min_by(|a, b| a.1.started.total_cmp(&b.1.started)).map(|(id, _)| id.clone());
                if let Some(id) = first { s.live.remove(&id); if let Some(c) = s.chats.iter_mut().find(|c| c.id == id) { c.news = true; } }
            });
        } else {
            for n in 0..rest.parse().unwrap_or(1usize) {
                let engine = bruh_core::model::Engine::new(if n % 2 == 0 { Client::Claude } else { Client::Codex }, "", "");
                let id = room.desk.start(bruh_core::desk::New { title: format!("Conversación de prueba {}", n + 1), engine: engine.clone(), ..Default::default() });
                room.desk.stand(move |s| { let mut live = bruh_core::desk::Live::pretend("", vec![]); live.engine = engine; live.started += n as f64 * 0.01; s.live.insert(id, live); });
            }
        }
        eprintln!("en marcha {}, se cuenta aquí {}, pantalla con cámara {}", room.desk.read(|s| s.live.len()), super::tells_work(room), super::camera(cx));
        cx.notify();
        return true;
    }
    if word == "off" { super::close(room, cx); return true; }
    let Some(handle) = *room.parts.notch.window.borrow() else { eprintln!("el notch no está puesto"); return true };
    // `screen camera` and `screen pill`: it changes under the notch, which stays open.
    if word == "screen" { let display = pretend(rest, cx); let _ = handle.update(cx, |notch, window, cx| notch.refit(display, window, cx)); return true; }
    let (word, rest) = (word.to_owned(), rest.to_owned());
    // After the order the window is drawn, so that what moves starts from what was there.
    cx.defer(move |cx| {
        if word == "shot" { return shot(handle, &rest, cx); }
        // The events a drag of the system makes, one by one: `drop` lets a file fall in it, and `carry` takes the first one out.
        // The last step is the button coming up, and not GPUI's own, which would bring the app forward.
        // `swipe left` and `swipe right` are the events two fingers make, and `click back` one on the way back from the music.
        if word == "swipe" || word == "click" {
            let _ = AnyWindowHandle::from(handle).update(cx, |_, window, cx| window.draw(cx).clear(cx));
            let place = handle.update(cx, |n, _, _| { let (r, s) = (n.room_now().unwrap_or(n.shown), n.shown); point(px(s.x - r.x + rules::PANEL_PAD + 20.0), px(s.y - r.y + 17.0)) }).unwrap_or_default();
            let send = |event: PlatformInput, cx: &mut App| { let _ = AnyWindowHandle::from(handle).update(cx, |_, window, cx| { window.dispatch_event(event, cx); window.draw(cx).clear(cx); }); };
            let (modifiers, button) = (Modifiers::default(), MouseButton::Left);
            send(PlatformInput::MouseMove(MouseMoveEvent { position: place, pressed_button: None, modifiers }), cx);
            if word == "swipe" {
                let far = if rest == "left" { -9.0 } else { 9.0 };
                for step in 0..12 { send(PlatformInput::Scroll(ScrollEvent { position: place, delta: ScrollDelta::Pixels(point(px(far), px(1.0))), modifiers, touch_phase: if step == 0 { TouchPhase::Started } else { TouchPhase::Moved }, ..Default::default() }), cx); }
            } else {
                send(PlatformInput::MouseDown(MouseDownEvent { button, position: place, modifiers, click_count: 1, first_mouse: false }), cx);
                send(PlatformInput::MouseUp(MouseUpEvent { button, position: place, modifiers, click_count: 1 }), cx);
            }
            let _ = handle.update(cx, |n, _, _| eprintln!("{word} {rest}: música {} avisos {}", n.open, n.work.open));
            return;
        }
        if word == "drop" || word == "carry" {
            let held = |cx: &mut App| handle.update(cx, |n, _, _| (n.tray.files.len(), n.tray.open, n.tray.over)).ok();
            let at = |cx: &mut App| handle.update(cx, |n, _, _| { let (r, s) = (n.room_now().unwrap_or(n.shown), n.shown); point(px(s.x - r.x + rules::PANEL_PAD + 40.0), px(s.y - r.y + s.height - 60.0)) }).unwrap_or_default();
            // Off camera nothing draws on its own: without this the place would be the one it had before it opened.
            let _ = AnyWindowHandle::from(handle).update(cx, |_, window, cx| window.draw(cx).clear(cx));
            let place = at(cx);
            let send = |event: PlatformInput, cx: &mut App| { let _ = AnyWindowHandle::from(handle).update(cx, |_, window, cx| { window.dispatch_event(event, cx); window.draw(cx).clear(cx); }); };
            let moved = |position| PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: Some(MouseButton::Left), modifiers: Modifiers::default() });
            if word == "drop" {
                let file = std::env::temp_dir().join("bruh-archivos").join("Soltado.txt");
                let _ = std::fs::write(&file, "Soltado");
                send(PlatformInput::FileDrop(FileDropEvent::Entered { position: place, paths: ExternalPaths(vec![file].into()) }), cx);
                send(PlatformInput::FileDrop(FileDropEvent::Pending { position: place }), cx);
                eprintln!("encima: {:?} arrastrando={}", held(cx), cx.has_active_drag());
            } else {
                send(PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position: place, modifiers: Modifiers::default(), click_count: 1, first_mouse: false }), cx);
                for step in 1..5 { send(moved(place + point(px(6.0 * step as f32), px(0.0))), cx); }
                eprintln!("en la mano: {:?} arrastrando={}", held(cx), cx.has_active_drag());
            }
            send(PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: place, modifiers: Modifiers::default(), click_count: 1 }), cx);
            eprintln!("suelto: {:?} arrastrando={}", held(cx), cx.has_active_drag());
            return;
        }
        let _ = handle.update(cx, |notch, window, cx| {
            stage(notch, &word, &rest, cx);
            cx.notify();
            window.refresh();
        });
        let _ = AnyWindowHandle::from(handle).update(cx, |_, window, cx| window.draw(cx).clear(cx));
    });
    true
}

fn song(playing: bool) -> Tune {
    // A made up cover: a sunset in bands.
    let mut art = image::RgbaImage::new(128, 128);
    for (x, y, pixel) in art.enumerate_pixels_mut() {
        let sun = ((x as f32 - 64.0).powi(2) + (y as f32 - 70.0).powi(2)).sqrt() < 34.0 && (y / 9) % 3 != 2;
        *pixel = image::Rgba(if sun { [255, 214, 120, 255] } else { [40 + y as u8, 30 + (x / 3) as u8, 120u8.saturating_sub(y as u8 / 2), 255] });
    }
    let mut bytes = std::io::Cursor::new(Vec::new());
    art.write_to(&mut bytes, image::ImageFormat::Png).expect("a picture in memory");
    Tune {
        song: Song { app: "Spotify".into(), title: "Noches de neón en la costanera".into(), artist: "Las Mareas".into(), album: "Faro".into(), duration: 214.0, playing, position: 83.0, at: bruh_system::words::clock(), art_url: String::new(), media_id: String::new(), volume: None, shuffle: false, repeating: false, favorite: Some(false), browser: String::new(), link: String::new(), limited: false },
        tones: bruh_system::music::tones(bytes.get_ref()).unwrap_or(bruh_system::music::Pair::PLAIN), cover: picture(&bytes.into_inner()),
        lines: [(72.0, "Bajo la luz de la ciudad"), (81.0, "las olas vuelven a sonar"), (88.0, "y la noche no termina"), (95.0, "")].map(|(time, text)| Cue { time, text: text.into(), starts: vec![], end: 0.0, exact: false, position: 0.0 }).into(),
        offset: 0.0, next: Some("Marea baja".into()), thinking: false,
    }
}
/// What each of them is at, and what `act` changes the first one to.
fn act(i: usize) -> Act { use crate::speech::matrix::Shape::*; Act::new([Making, Searching, Making, Reading, Running, Thinking, Helping, Waiting, Packing][i % 9], i == 2) }
/// Made up conversations, agents and helpers, `done` of them over: the first, the third, the second…
/// The first `failed` of those went wrong.
fn team(count: usize, done: usize, failed: usize) -> Round {
    let now = bruh_core::model::now();
    let all = [("Revisar el diseño de la portada", "Claude · tienda-web", Client::Claude, Some(0.62)), ("Títulos y sonido", "ChatGPT · pelicula", Client::Codex, Some(0.3)), ("Ana", "Claude · informes", Client::Claude, None),
        ("Buscar referencias", "Gemini 4 Neon High", Client::Antigravity, None), ("Un hilo con un título tan largo que no cabe en la fila", "Grok · un-proyecto-de-nombre-largo", Client::Grok, Some(0.85)), ("Pruebas", "OpenCode", Client::Opencode, None), ("Traducir los textos", "Claude", Client::Claude, None)];
    let over = [0usize, 2, 1, 3, 4, 5, 6];
    let jobs: Vec<Job> = all.into_iter().take(count).enumerate().map(|(i, (title, who, client, share))| {
        let turn = over.iter().position(|o| *o == i).filter(|at| *at < done);
        let (ended, bad) = (turn.is_some(), turn.is_some_and(|at| at < failed));
        let place = if i == 2 { Place::Agent("ana".into()) } else { Place::Chat(format!("demo-{i}")) };
        Job { place, title: title.into(), who: who.into(), client, stage: if bad { Stage::Failed } else if ended { Stage::Done } else if i == 3 && count > 4 { Stage::Waiting } else { Stage::Working }, share: share.filter(|_| !ended), doing: ["Editando portada.css", "Buscando en la web", "Escribiendo", "Leyendo un documento de nombre larguísimo.md"][i % 4].into(), stops: !ended, act: act(if i == 3 && count > 4 { 7 } else { i }), began: now - 243.0, ended: if ended { now - if i == 1 { 0.0 } else { 0.5 } } else { 0.0 },
            gist: if bad { t!("Mira qué pasó en el chat.").into() } else if ended { super::work::discreet("**Hecho**: los títulos entran con el sonido y el corte final dura 42 segundos, guardado en `/Users/ana/peliculas/corte-final.mov`.") } else { String::new() } }
    }).collect();
    let over = if count > 0 && done >= count { now } else { 0.0 };
    Round { jobs, over }
}
fn stage(notch: &mut Notch, word: &str, rest: &str, cx: &mut Context<Notch>) {
    notch.staged = true;
    match word {
        "clear" => { notch.hovered = false; notch.freeze = None; notch.set_open(false, cx); notch.hear(None, cx); }
        // `music`, `music paused`, `music short` with words that fit and `music plain` without lyrics.
        "music" => {
            let mut tune = song(rest != "paused");
            if rest == "short" { (tune.song.title, tune.song.artist, tune.lines) = ("Faro".into(), "Mar".into(), Default::default()); }
            if rest == "plain" { tune.lines = Default::default(); }
            if rest == "bare" { (tune.cover, tune.lines, tune.song.favorite, tune.song.app) = (None, Default::default(), None, "Safari".into()); }
            // `music blue`: the same with the cover of another song.
            let other = match rest { "blue" => Some((0.1, 0.35, 0.95, 0.35, 0.3, 0.6)), "green" => Some((0.15, 0.8, 0.45, 0.6, 0.7, 0.3)), "grey" => Some((0.62, 0.62, 0.62, 0.4, 0.4, 0.4)), "pink" => Some((0.95, 0.25, 0.6, 0.5, 0.3, 0.7)), _ => None };
            if let Some((r, g, b, x, y, z)) = other { use bruh_system::music::Tone; tune.song.title = rest.into(); tune.tones = bruh_system::music::Pair { vivid: Tone { r, g, b }, average: Tone { r: x, g: y, b: z } }; }
            if tune.cover.is_none() { tune.tones = named(&tune.song.title); }
            notch.hear(Some(tune), cx);
        }
        "hides" => notch.hides = rest != "off",
        "up" => notch.avatar_up = rest != "off",
        "open" => notch.set_open(true, cx),
        // A click on it, as the pointer would.
        "press" => notch.press(cx),
        "close" => notch.set_open(false, cx),
        "hover" => notch.hover_changed(rest != "off", cx),
        "named" => notch.named = Some("Marcar como favorita"),
        "freeze" => notch.freeze = rest.parse().ok(),
        "thaw" => notch.freeze = None,
        // A command, `ask long` with one that scrolls, `ask lasting`, `ask question` with one choice and `ask two`; `ask off` answers.
        "ask" => {
            let one = |id: &str, title: &str, reason: &str, detail: String| Approval { id: id.into(), title: title.into(), reason: reason.into(), detail, ..Default::default() };
            let command = one("a", "¿Ejecuto este comando?", "Instala las dependencias y corre las pruebas.", "cd app && npm install".into());
            let all = match rest {
                "off" => vec![],
                "long" => vec![one("l", "¿Ejecuto este comando fuera de la zona segura?", "Compila el proyecto entero, corre todas las pruebas en paralelo y deja el resultado en una carpeta temporal que se borra al terminar.", (1..14).map(|i| format!("cargo test --package parte-{i} --release -- --nocapture --test-threads=4\n")).collect())],
                "lasting" => vec![Approval { lasting: true, ..command }],
                "question" => vec![Approval { questions: vec![Question { id: "q".into(), text: "¿Qué base de datos uso para las pruebas?".into(), options: vec![("La local".into(), "Más rápida, con datos de ejemplo".into()), ("La de ensayo".into(), "Igual que la real".into())], many: false }], ..one("q", "Tengo una pregunta", "", String::new()) }],
                "two" => vec![command, one("b", "¿Abro esta página?", "", "https://example.com".into())],
                _ => vec![command],
            };
            notch.asks(all, cx);
        }
        // `files 3` keeps so many made up ones, `tray` opens them, and `over` is a drag that is over it.
        "files" => { notch.takes = true; let at = std::env::temp_dir().join("bruh-archivos"); let _ = std::fs::create_dir_all(&at);
            let names = ["Atardecer.png", "Informe final del trimestre.txt", "Presupuesto.csv", "Notas.md", "Carpeta de fotos", "Guion.rtf", "Datos.json", "Lista.txt"];
            notch.tray.files = names.iter().take(rest.parse().unwrap_or(0)).map(|n| { let p = at.join(n); if n.ends_with(".png") { let _ = image::RgbImage::from_fn(320, 200, |x, y| image::Rgb([(90 + y / 2) as u8, (60 + x / 5) as u8, (190 - y / 2) as u8])).save(&p); } else if n.contains('.') { let _ = std::fs::write(&p, "Ejemplo\n".repeat(12)); } else { let _ = std::fs::create_dir_all(&p); } p }).collect(); }
        "tray" => notch.set_tray(rest != "off", cx),
        "over" => { notch.lure(rest != "off", cx); notch.tray.over = rest != "off"; }
        // `work 3 1`: three at work with one of them over, and `work 7 3 1` with one of those failed; `work off`. `work review` is all
        // over with a card, `work review 1` with one that failed, and `list` opens it.
        "work" => {
            let mut words = rest.split(' ');
            let first = words.next().unwrap_or("");
            let mut number = || words.next().and_then(|n| n.parse().ok()).unwrap_or(0);
            let (count, done, failed) = if first == "review" { (3, 3, number()) } else { (first.parse().unwrap_or(0), number(), number()) };
            let round = team(count, done, failed);
            let review = if first == "review" { round.last().cloned() } else { None };
            notch.follow_work(round, review, cx);
        }
        // `act 4`: the first one goes on to something else.
        "act" => { let mut round = notch.work.round.clone(); if let Some(j) = round.jobs.first_mut() { j.act = act(rest.parse().unwrap_or(0)); } notch.follow_work(round, None, cx); }
        "list" => notch.set_work(rest != "off", cx),
        // `row 1` is the pointer over the second row, and `turn` or `turn back` two fingers to a side.
        "row" => notch.work.over = rest.parse().ok().and_then(|i: usize| notch.work.round.jobs.get(i)).map(|j| j.place.clone()),
        "turn" => notch.turn(rest != "back", cx),
        "corners" => notch.scale = rules::corner_scale(rest),
        other => eprintln!("el notch no conoce «{other}»"),
    }
    notch.settle(cx);
}

/// The window's picture over a desktop as large as the panel, with the menu bar and the camera where they are.
fn shot(handle: WindowHandle<Notch>, to: &str, cx: &mut App) {
    // Twice: the first draw may move and resize the window, and only the next one is laid out at its new size.
    let taken = AnyWindowHandle::from(handle).update(cx, |_, window, cx| { for _ in 0..2 { window.refresh(); window.draw(cx).clear(cx); } window.render_to_image() });
    // Read once it is drawn: drawing is what moves the window's room.
    let Ok((room, screen)) = handle.update(cx, |notch, _, _| (notch.room_now(), notch.display.screen)) else { return };
    let (Some(room), Ok(Ok(front))) = (room, taken) else { eprintln!("sin foto del notch"); return };
    let scale = front.width() as f32 / room.width.max(1.0);
    let camera = rules::camera(&screen);
    let center = camera.map_or(screen.width / 2.0, |c| c.center);
    let (width, height) = (600.0f32.max(room.width + 24.0), (room.y + room.height + 24.0).max(120.0));
    let left = center - width / 2.0;
    let mut back = image::RgbaImage::new((width * scale) as u32, (height * scale) as u32);
    for (x, y, pixel) in back.enumerate_pixels_mut() {
        let (px, py) = (x as f32 / scale + left, y as f32 / scale);
        let mut color = [70.0 + 60.0 * (py / height), 104.0 + 30.0 * (px - left) / width, 140.0];
        if py < screen.menu_bar { color = color.map(|v| v * 0.5 + 40.0); }
        if let Some(c) = camera && py < c.height && (px - c.center).abs() < c.width / 2.0 { color = [8.0, 8.0, 10.0]; }
        *pixel = image::Rgba([color[0] as u8, color[1] as u8, color[2] as u8, 255]);
    }
    let (from_x, from_y) = (((room.x - left) * scale) as i64, (room.y * scale) as i64);
    for (x, y, pixel) in front.enumerate_pixels() {
        let (bx, by) = (from_x + x as i64, from_y + y as i64);
        if bx < 0 || by < 0 || bx >= back.width() as i64 || by >= back.height() as i64 { continue; }
        let alpha = pixel[3] as f32 / 255.0;
        let under = back.get_pixel_mut(bx as u32, by as u32);
        // The picture comes with its colours already weighed by their alpha.
        for i in 0..3 { under[i] = (pixel[i] as f32 + under[i] as f32 * (1.0 - alpha)).min(255.0) as u8; }
    }
    match back.save(to) { Ok(()) => eprintln!("foto {to} ({:.0}×{:.0} en {:.0},{:.0})", room.width, room.height, room.x, room.y), Err(e) => eprintln!("sin foto: {e}") }
}
