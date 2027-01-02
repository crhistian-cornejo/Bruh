//! Orders of the script for the pictures: a conversation that arrives as a real one does, without asking any model.
use super::{Now, Passage, Quote, split, tip};
use crate::room::Room;
use bruh_core::model::{Approval, Client, Item, Kind, Question, Step, id, now};
use gpui::*;
use std::time::{Duration, Instant};

const ANSWER: &str = "Ya está revisado. **Lo que fallaba** era el cálculo del ancho: se medía antes de que la ventana terminara de abrirse.\n\n\
## Qué cambié\n\n\
- El ancho se mide cuando la lista ya está en pantalla.\n\
- El margen lateral pasa de `24` a `18` puntos.\n\
- La prueba de [ConversationList.swift](/Users/demo/Bruh/Sources/Chat/ConversationList.swift) ahora cubre la ventana pequeña.\n\n\
Si quieres, dejo también la animación de entrada igual en las dos ventanas; hoy la grande usa un muelle distinto y se nota al cambiar de una a otra.";

fn step(kind: Kind, title: &str, detail: &str, output: &str) -> Step { Step { id: id(), kind, title: title.into(), detail: detail.into(), output: output.into(), ..Step::default() } }
fn steps() -> Vec<Step> {
    vec![
        step(Kind::Tool, "Buscó en el proyecto", "", ""),
        step(Kind::Tool, "Leyó ConversationList.swift", "", ""),
        step(Kind::Command, "Compiló la app", "swift build -c release", "Compiling Bruh\nBuild complete! (12.4s)"),
        step(Kind::Edit, "Editó ConversationList.swift", "- .padding(.horizontal, 24)\n+ .padding(.horizontal, 18)", ""),
    ]
}
/// What Claude found and said of a question about the internet, with pages that are there: their icons are the real ones.
const CITED: &str = "**Rust 1.0 salió el 15 de mayo de 2015**, y desde entonces hay una versión nueva cada seis semanas. [Rust Blog](https://blog.rust-lang.org/2015/05/15/Rust-1.0/) [Wikipedia](https://es.wikipedia.org/wiki/Rust_(lenguaje_de_programaci%C3%B3n))\n\n\
## Qué lo hace distinto\n\n\
- La memoria se libera sin recolector de basura: cada valor tiene un solo dueño. [The Rust Book](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html)\n\
- El proyecto empezó en 2006 como algo personal de Graydon Hoare, que trabajaba en Mozilla. [Wikipedia](https://es.wikipedia.org/wiki/Rust_(lenguaje_de_programaci%C3%B3n)) El código está abierto en GitHub ([GitHub](https://github.com/rust-lang/rust)).\n\n\
Para empezar, según [MDN](https://developer.mozilla.org/en-US/docs/WebAssembly/Guides/Rust_to_Wasm), también compila a WebAssembly. Lo demás está en la [guía de instalación](https://www.rust-lang.org/tools/install).\n\n\
Sources:\n- [Rust Blog](https://blog.rust-lang.org/2015/05/15/Rust-1.0/)\n- [GitHub](https://github.com/rust-lang/rust)";
fn searches() -> Vec<Step> {
    let web = |title: &str, url: &str| bruh_core::webs::Web::new(title, url);
    let (blog, wiki, book) = (web("Announcing Rust 1.0", "https://blog.rust-lang.org/2015/05/15/Rust-1.0/"), web("Rust (lenguaje de programación) - Wikipedia, la enciclopedia libre", "https://es.wikipedia.org/wiki/Rust_(lenguaje_de_programaci%C3%B3n)"), web("What is Ownership? - The Rust Programming Language", "https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html"));
    let search = |query: &str, webs: Vec<_>| Step { tool: "websearch".into(), webs, ..step(Kind::Tool, "Buscó en internet", query, "Web search results") };
    vec![
        search("Rust 1.0 release date", vec![blog.clone(), wiki.clone(), web("rust-lang/rust: Empowering everyone to build reliable and efficient software", "https://github.com/rust-lang/rust")]),
        search("Rust ownership memoria sin recolector de basura WebAssembly", vec![book, web("Compiling from Rust to WebAssembly - WebAssembly | MDN", "https://developer.mozilla.org/en-US/docs/WebAssembly/Guides/Rust_to_Wasm"), web("Rust | LWN", "https://lwn.net/Kernel/Index/"), web("", "https://nada.invalid.example/una-pagina-que-no-responde")]),
        Step { tool: "webfetch".into(), webs: vec![web("", &blog.url)], ..step(Kind::Tool, "Leyó una página", &blog.url, "Rust 1.0") },
    ]
}
fn answer(text: &str, steps: Vec<Step>) -> Item {
    Item { id: id(), text: text.into(), created: now(), seconds: 34.0, client: Some(Client::Claude), model: "claude-opus-5-6".into(), steps, ..Item::default() }
}
/// A conversation of the script, on screen.
fn chat(room: &mut Room, title: &str, window: &mut Window, cx: &mut Context<Room>) -> String {
    let chat = room.desk.start(room.new.clone());
    let title = title.to_owned();
    room.desk.edit(&chat, |c| c.title = title);
    room.show(Some(chat.clone()), window, cx);
    chat
}
fn current(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> String {
    match room.chat.clone() { Some(c) => c, None => chat(room, "Ancho de la conversación", window, cx) }
}
fn push(room: &Room, chat: &str, item: Item) { room.desk.edit(chat, |c| c.items.push(item)); }
fn long(words: usize) -> String {
    let parts = ["La lista solo dibuja las filas que se ven, así que una respuesta larga cuesta lo que ocupa en pantalla y no lo que mide entera.",
        "Cada bloque guarda su texto ya leído y **no vuelve a leerlo** mientras no cambie, ni siquiera cuando llega el final.",
        "Los enlaces, el `código en línea` y las negritas se resuelven una vez; el resto es pintar letras en su sitio."];
    let mut all = String::new();
    let mut count = 0;
    for i in 0.. {
        if count >= words { break; }
        if i % 6 == 0 { all.push_str(&format!("## Apartado {}\n\n", i / 6 + 1)); }
        let part = parts[i % 3];
        count += part.split_whitespace().count() * 2;
        all.push_str(&format!("{}{} {}\n\n", if i % 4 == 3 { "- " } else { "" }, part, parts[(i + 1) % 3]));
    }
    all
}

/// A turn that works, then writes, and ends as an answer.
fn live(room: &mut Room, chat: String, text: String, work: Vec<Step>, window: &mut Window, cx: &mut Context<Room>) {
    let turn = id();
    room.parts.speech.demo = Some((chat.clone(), Now { turn: turn.clone(), started: now(), draft: String::new(), steps: vec![], phase: String::new(), compacting: false }));
    room.desk.edit(&chat, |_| {});
    cx.spawn_in(window, async move |room, cx| {
        let clock = cx.background_executor().clone();
        let wait = |ms: u64| clock.timer(Duration::from_millis(ms));
        let change = |cx: &mut AsyncWindowContext, make: &dyn Fn(&mut Now)| {
            room.update(cx, |room, _| {
                match &mut room.parts.speech.demo { Some((c, n)) if n.turn == turn => make(n), _ => return false }
                let c = chat.clone();
                room.desk.edit(&c, |_| {});
                true
            }).unwrap_or(false)
        };
        wait(900).await;
        for s in &work {
            let mut going = s.clone();
            (going.running, going.output) = (true, String::new());
            if !change(cx, &|n| n.steps.push(going.clone())) { return; }
            wait(700).await;
            if !change(cx, &|n| if let Some(last) = n.steps.last_mut() { *last = s.clone() }) { return; }
            wait(120).await;
        }
        wait(500).await;
        let mut at = 0;
        while at < text.len() {
            at = (at + 14).min(text.len());
            while !text.is_char_boundary(at) { at += 1; }
            if !change(cx, &|n| n.draft = text[..at].to_owned()) { return; }
            wait(60).await;
        }
        wait(300).await;
        let _ = room.update(cx, |room, _| {
            room.parts.speech.demo = None;
            push(room, &chat, answer(&text, work));
        });
    }).detach();
}

/// The steps that go up, with everything that can hang from them: a search and the pages it reads, files, pictures and tests. Each one
/// waits what is said from the one before, and takes what is said to bring what it brings.
fn belt(files: &[&str]) -> Vec<(u64, u64, Step)> {
    let web = |title: &str, url: &str| bruh_core::webs::Web::new(title, url);
    let page = |url: &str| Step { tool: "webfetch".into(), webs: vec![web("", url)], ..step(Kind::Tool, "Leyó una página", url, "") };
    let search = |query: &str, webs: Vec<_>| Step { tool: "websearch".into(), webs, ..step(Kind::Tool, "Buscó en internet", query, "Web search results") };
    let read = |file: &str, lines: u32| Step { tool: "read".into(), brought: lines, ..step(Kind::Tool, &format!("Leyó {file}"), &format!("/x/{file}"), "…") };
    let edit = |file: &str, change: &str| Step { tool: "edit".into(), ..step(Kind::Edit, &format!("Editó {file}"), change, "") };
    let run = |line: &str, output: &str, failed: bool| Step { tool: "bash".into(), failed, ..step(Kind::Command, "Ejecutó un comando", line, output) };
    let look = |n: usize| { let file = files.get(n % files.len().max(1)).copied().unwrap_or(""); Step { pictures: bruh_core::pictures::Picture::of(std::path::Path::new(file)).into_iter().collect(), tool: "read".into(), ..step(Kind::Tool, &format!("Leyó {}", file.rsplit('/').next().unwrap_or("")), file, "") } };
    let say = |words: &str| (350, 0, step(Kind::Note, "Nota", words, ""));
    vec![
        say("Busco primero en qué formato guardarlas."),
        (650, 420, search("avif o webp para fotos", vec![web("Using AVIF to compress images on your site", "https://web.dev/articles/compress-images-avif"), web("An image format for the Web: WebP", "https://developers.google.com/speed/webp"), web("Image file type and format guide", "https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/Image_types"), web("AVIF has landed", "https://jakearchibald.com/2020/avif-has-landed/"), web("AVIF", "https://en.wikipedia.org/wiki/AVIF")])),
        (1750, 520, page("https://web.dev/articles/compress-images-avif")), (0, 850, page("https://developers.google.com/speed/webp")), (0, 1180, page("https://jakearchibald.com/2020/avif-has-landed/")),
        (1900, 420, search("soporte de avif en navegadores", vec![web("AVIF image format", "https://caniuse.com/avif"), web("Image file type and format guide", "https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/Image_types"), web("AOMediaCodec/libavif", "https://github.com/AOMediaCodec/libavif")])),
        (1500, 520, page("https://caniuse.com/avif")), (0, 850, page("https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/Image_types")), (0, 1180, page("https://en.wikipedia.org/wiki/AVIF")),
        (1900, 0, step(Kind::Note, "Nota", "AVIF pesa menos y ya lo abren casi todos los navegadores. Ahora miro cómo entran los pasos.", "")),
        (900, 480, Step { tool: "grep".into(), brought: 3, ..step(Kind::Tool, "Buscó en el proyecto", "with_easing", "Found 3 files\nsteps.rs\nreplies.rs\nreveal.rs") }),
        (460, 560, read("steps.rs", 286)), (620, 560, read("loops.rs", 101)), (620, 560, read("reveal.rs", 252)),
        (860, 460, Step { tool: "skill".into(), ..step(Kind::Tool, "Usó Skill", r#"{"skill":"motion-design"}"#, "Lo que entra frena al llegar; lo que sale acelera.") }),
        (1300, 0, step(Kind::Note, "Nota", "Hoy se quedan quietos y solo se funden. Lo miro en claro y en oscuro.", "")),
        (900, 560, run("bruh shot --light --dark", "claro   chat-claro.png\noscuro  chat-oscuro.png", false)),
        (680, 280, look(0)), (1350, 300, look(1)), (1250, 300, look(2)), (1250, 300, look(3)), (1250, 300, look(4)),
        (1500, 0, step(Kind::Note, "Nota", "Ya lo veo: cada paso debe **empujar a los de arriba**. Lo cambio y lo pruebo.", "")),
        (900, 560, edit("steps.rs", "-     e.opacity(t)\n+     let up = (1.0 - t) * ROW;\n+     e.top(px(up))\n+         .opacity(tone(age))")), (560, 520, edit("sights.rs", "- let a = 1;\n+ let a = 2;\n+ let b = 3;")),
        (760, 800, run("cargo test -p app steps", "test result: FAILED. 11 passed; 1 failed", true)), (1150, 420, read("drawer.rs", 64)),
        (680, 480, edit("steps.rs", "-     let up = (1.0 - t) * ROW;\n+     let up = mix(ROW, 0.0, t);")), (760, 800, run("cargo test -p app steps", "test result: ok. 12 passed; 0 failed", false)),
        (1100, 300, look(5)),
    ]
}
/// Plays them, and writes the answer. `fast` makes everything take less: 2 is half.
fn play(room: &mut Room, chat: String, text: String, work: Vec<(u64, u64, Step)>, fast: f64, window: &mut Window, cx: &mut Context<Room>) {
    let turn = id();
    room.parts.speech.demo = Some((chat.clone(), Now { turn: turn.clone(), started: now(), ..Now::default() }));
    room.desk.edit(&chat, |_| {});
    cx.spawn_in(window, async move |room, cx| {
        let (clock, from) = (cx.background_executor().clone(), Instant::now());
        let change = |cx: &mut AsyncWindowContext, make: &dyn Fn(&mut Now)| room.update(cx, |room, _| {
            match &mut room.parts.speech.demo { Some((c, n)) if n.turn == turn && *c == chat => make(n), _ => return false }
            room.desk.edit(&chat, |_| {});
            true
        }).unwrap_or(false);
        // When each thing happens: it begins, or it is over.
        let (mut at, mut all) = (0u64, vec![]);
        for (n, (after, takes, _)) in work.iter().enumerate() { at += after; all.push((at, n, false)); if *takes > 0 { all.push((at + takes, n, true)); } }
        all.sort_by_key(|e| e.0);
        let end = all.last().map_or(0, |e| e.0) + 1300;
        for (when, n, over) in all {
            let left = Duration::from_millis((when as f64 / fast) as u64).saturating_sub(from.elapsed());
            clock.timer(left).await;
            let whole = &work[n].2;
            let one = if over || whole.kind == Kind::Note { Step { ended: now(), ..whole.clone() } } else { Step { running: true, output: String::new(), brought: 0, failed: false, pictures: vec![], webs: if whole.tool == "webfetch" { whole.webs.clone() } else { vec![] }, ..whole.clone() } };
            // What it says comes as it is written.
            if whole.kind == Kind::Note {
                let mut at = 0;
                while at < whole.detail.len() { at = (at + 9).min(whole.detail.len()); while !whole.detail.is_char_boundary(at) { at += 1; } if !change(cx, &|n| n.draft = whole.detail[..at].to_owned()) { return; } clock.timer(Duration::from_millis(28)).await; }
            }
            if !change(cx, &|now| { match now.steps.iter_mut().find(|s| s.id == one.id) { Some(old) => *old = Step { began: old.began, ..one.clone() }, None => now.steps.push(Step { began: bruh_core::model::now(), ..one.clone() }) } }) { return; }
        }
        clock.timer(Duration::from_millis((end as f64 / fast) as u64).saturating_sub(from.elapsed())).await;
        let mut at = 0;
        while at < text.len() { at = (at + 14).min(text.len()); while !text.is_char_boundary(at) { at += 1; } if !change(cx, &|n| n.draft = text[..at].to_owned()) { return; } clock.timer(Duration::from_millis(45)).await; }
        clock.timer(Duration::from_millis(300)).await;
        let _ = room.update(cx, |room, _| {
            let done = room.parts.speech.demo.take().map(|d| d.1.steps).unwrap_or_default();
            push(room, &chat, answer(&text, done));
        });
    }).detach();
}

/// A turn told by a file, one moment for each line: the step as it is by then, what its tool was given so far, and the files it leaves.
/// So the code that goes by is of files that are there, and changes them.
fn told(room: &mut Room, chat: String, file: &str, window: &mut Window, cx: &mut Context<Room>) {
    let all: Vec<serde_json::Value> = std::fs::read_to_string(file).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let turn = id();
    room.parts.speech.demo = Some((chat.clone(), Now { turn: turn.clone(), started: now(), ..Now::default() }));
    room.desk.edit(&chat, |_| {});
    cx.spawn_in(window, async move |room, cx| {
        let (clock, from) = (cx.background_executor().clone(), Instant::now());
        for one in all {
            clock.timer(Duration::from_secs_f64(one["at"].as_f64().unwrap_or(0.0)).saturating_sub(from.elapsed())).await;
            if let Some(path) = one["save"]["path"].as_str() { let _ = std::fs::create_dir_all(std::path::Path::new(path).parent().unwrap()); let _ = std::fs::write(path, one["save"]["text"].as_str().unwrap_or("")); }
            let going = room.update(cx, |room, _| {
                let Some((c, live)) = room.parts.speech.demo.as_mut().filter(|d| d.1.turn == turn) else { return false };
                if let Some(said) = one["say"].as_str() {
                    let (said, steps) = (said.to_owned(), std::mem::take(&mut live.steps));
                    room.parts.speech.demo = None;
                    push(room, &chat, answer(&said, steps));
                    return false;
                }
                let mut step: Step = serde_json::from_value(one["step"].clone()).unwrap_or_default();
                step.code = bruh_core::change::given(&step.tool, &one["input"]).map(|mut c| { c.over = one["over"] == true; for p in &mut c.pieces { p.known = one["known"] == true; } c.into() });
                let old = live.steps.iter().find(|s| s.id == step.id).map(|s| (s.began, s.ended)).unwrap_or((now(), 0.0));
                (step.began, step.ended) = (old.0, if step.running { 0.0 } else if old.1 > 0.0 { old.1 } else { now() });
                match live.steps.iter_mut().find(|s| s.id == step.id) { Some(old) => *old = step, None => live.steps.push(step) }
                let c = c.clone();
                room.desk.edit(&c, |_| {});
                true
            }).unwrap_or(false);
            if !going { return; }
        }
    }).detach();
}

pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    match what {
        // The steps that go up, as in a real turn: `carrusel a.png b.png …`, or `carrusel 2 a.png …` for one twice as fast.
        "carrusel" => {
            let (fast, files) = rest.split_once(' ').and_then(|(n, r)| Some((n.parse::<f64>().ok()?, r))).unwrap_or((1.0, rest));
            let files: Vec<&str> = files.split(' ').filter(|f| !f.is_empty()).collect();
            let chat = chat(room, "Formato de las capturas", window, cx);
            push(room, &chat, Item::mine("Busca el mejor formato para las capturas y haz que los pasos suban de uno en uno"));
            play(room, chat, "Listo. Cada paso entra por abajo y sube a los demás, que se apagan hasta salir. Las imágenes hacen lo mismo: suben, se ven grandes y **se apilan en su paso**.".into(), belt(&files), fast, window, cx);
        }
        // A command that has been going for a while, after two that ended.
        "espera" => {
            let chat = chat(room, "Las pruebas tardan", window, cx);
            push(room, &chat, Item::mine("Pasa todas las pruebas antes de cerrar"));
            let run = |id: &str, title: &str, ago: f64, over: bool| Step { id: id.into(), tool: "bash".into(), running: !over, began: now() - ago, ended: if over { now() - ago + 4.0 } else { 0.0 }, ..step(Kind::Command, title, "cargo test --workspace", "") };
            let steps = vec![run("e1", "Ver los cambios", 96.0, true), run("e2", "Compilar la app", 90.0, true), run("e3", "Pasar todas las pruebas del proyecto", 72.0, false)];
            room.parts.speech.demo = Some((chat.clone(), Now { turn: id(), started: now() - 100.0, steps, ..Now::default() }));
            room.desk.edit(&chat, |_| {});
        }
        // Files that are read and changed as they are told: `codigo /folder/guion.jsonl`.
        "codigo" => {
            let chat = chat(room, "El pulso a más de 300", window, cx);
            push(room, &chat, Item::mine("Que el pulso no baje de 0,28 s y que las ondas de la web vayan al compás"));
            told(room, chat, rest, window, cx);
        }
        // The list over the field, written as a checklist; «open» and «fold» choose how it is shown.
        "todos" => match rest {
            "open" | "fold" => room.body.prefs.set("tasksOpen", rest == "open"),
            // The one at work breaks, and those done took something.
            "broken" | "timed" => if let Some(chat) = room.chat.clone() { let broken = rest == "broken"; room.desk.stand(move |s| for (n, t) in s.todos.get_mut(&chat).into_iter().flatten().enumerate() {
                use bruh_core::todo::Stage;
                match t.state { Stage::Done => t.took = [1_300, 42_000, 125_000][n % 3], Stage::Doing if broken => t.state = Stage::Broken, Stage::Doing => t.began = (bruh_core::model::now() * 1000.0) as u64 - 7_000, _ => {} }
            }); }
            // Half way, with what was done for each: what the pill and its card say comes from there. `work over`, once it ended.
            "work" | "work over" => if let Some(chat) = room.chat.clone() {
                use bruh_core::todo::{Stage, Todo};
                let (from, over) = (now() - 74.0, rest.ends_with("over"));
                let at = |began: f64, long: f64, s: Step| Step { began: from + began, ended: if long > 0.0 { from + began + long } else { 0.0 }, running: long == 0.0, ..s };
                let tool = |title: &str, tool: &str| Step { tool: tool.into(), ..step(Kind::Tool, title, "", "") };
                let steps = vec![
                    at(1.0, 2.0, Step { brought: 128, ..tool("Leyó informe.md", "read") }),
                    at(6.0, 3.0, Step { added: 48, removed: 6, ..step(Kind::Edit, "Editó tema.css", "", "") }), at(10.0, 2.0, Step { added: 9, ..step(Kind::Edit, "Editó botones.css", "", "") }),
                    at(21.0, if over { 50.0 } else { 0.0 }, Step { tool: "bash".into(), ..step(Kind::Command, "Ejecutó las pruebas", "cargo test --workspace", "") }),
                ];
                let task = |id, text: &str, state, began: f64, took: u64| Todo { id, text: text.into(), state: if over { Stage::Done } else { state }, began: if began < 0.0 { 0 } else { ((from + began) * 1000.0) as u64 }, took: if over && took == 0 { 4_000 } else { took } };
                let list = vec![task(1, "Leer el informe", Stage::Done, 0.5, 4_500), task(2, "Cambiar los colores", Stage::Done, 5.5, 14_000), task(3, "Pasar las pruebas", Stage::Doing, 20.0, 0), task(4, "Abrir la pull request", Stage::Waiting, -1.0, 0), task(5, "Avisar al equipo", Stage::Waiting, -1.0, 0)];
                room.desk.stand(move |s| { if !over { let mut live = bruh_core::desk::Live::pretend("", steps); live.started = from; s.live.insert(chat.clone(), live); } else { s.live.remove(&chat); } s.todos.insert(chat, list); });
            }
            _ => if let Some(chat) = room.chat.clone() { let list = bruh_core::todo::parse(&rest.replace("\\n", "\n")); room.desk.stand(move |s| { if list.is_empty() { s.todos.remove(&chat); } else { s.todos.insert(chat, list); } }); }
        }
        // What an agent sees as it works: `vistas a.png b.png …`, each in a step of its own; `vistas hechas …`, already answered.
        "vistas" => {
            let (over, files) = rest.strip_prefix("hechas ").map_or((false, rest), |r| (true, r));
            let chat = chat(room, "Revisa cómo quedó la bandeja", window, cx);
            push(room, &chat, Item::mine("Abre la app, revisa cómo quedó y dime si falta algo"));
            let names = ["Abrió la bandeja", "Miró la lista en estrecho", "Abrió los ajustes", "Cambió a oscuro", "Volvió al chat", "Miró el resultado"];
            let mut work = vec![step(Kind::Command, "Compiló la app", "cargo build", "Finished")];
            for (n, file) in files.split(' ').filter(|f| !f.is_empty()).enumerate() {
                let pictures = bruh_core::pictures::Picture::of(std::path::Path::new(file)).into_iter().collect();
                work.push(Step { pictures, ..step(Kind::Tool, names[n % names.len()], "", "") });
            }
            let text = "La lista ya no se corta en estrecho y los colores se leen bien en oscuro. Falta una cosa: el botón de enviar queda pegado al borde.".to_owned();
            if over { push(room, &chat, answer(&text, work)); } else { live(room, chat, text, work, window, cx); }
        }
        // A turn by parts, as it is with the process hidden: `tramos piensa`, `hace`, `sigue`, `escribe` or `hecho`, each one the
        // next moment of the same turn. With pictures after it, they are what it looked at.
        "tramos" => {
            let (moment, files) = rest.split_once(' ').unwrap_or((rest, ""));
            let at = ["piensa", "hace", "sigue", "escribe", "hecho"].iter().position(|m| *m == moment).unwrap_or(0);
            let now = now();
            let timed = |id: &str, from: f64, to: f64, s: Step| Step { id: id.into(), began: now - from, ended: if to > 0.0 { now - to } else { 0.0 }, running: to == 0.0, ..s };
            let edit = |file: &str| step(Kind::Edit, &format!("Editó {file}"), "- let ancho = medir();\n- pintar(ancho);\n+ let ancho = ventana.ancho();\n+ if ancho > 0.0 { pintar(ancho); }\n+ guardar(ancho);", "");
            let mut all = vec![timed("t0", 64.0, if at == 0 { 0.0 } else { 59.0 }, step(Kind::Thinking, "Pensó", "Miro primero dónde se mide el ancho. Puede que se mida antes de que la ventana termine de abrirse, y entonces la lista sale cortada. ", ""))];
            if at >= 1 {
                all.push(step(Kind::Note, "Nota", "Se mide demasiado pronto. Lo cambio y paso las pruebas.", ""));
                all.push(timed("a", 58.0, 57.0, step(Kind::Tool, "Leyó letter.rs", "/x/letter.rs", "")));
                all.push(timed("b", 56.0, 50.0, edit("letter.rs")));
                all.push(timed("c", 49.0, if at == 1 { 0.0 } else { 17.0 }, step(Kind::Command, "Ejecutó un comando", "cargo test", "test result: ok. 491 passed; 0 failed")));
            }
            if at >= 2 {
                all.push(step(Kind::Note, "Nota 2", "Las pruebas pasan. Lo miro en la app, en estrecho y en oscuro.", ""));
                let names = ["Abrió la bandeja", "Miró la lista en estrecho", "Cambió a oscuro"];
                for (n, file) in files.split(' ').filter(|f| !f.is_empty()).enumerate() {
                    let pictures = bruh_core::pictures::Picture::of(std::path::Path::new(file)).into_iter().collect();
                    all.push(Step { pictures, ..timed(&format!("v{n}"), 16.0 - n as f64, 15.0 - n as f64, step(Kind::Tool, names[n % 3], "", "")) });
                }
                all.push(timed("w", 9.0, if at == 2 { 0.0 } else { 8.0 }, step(Kind::Tool, "Leyó la consola", "", "")));
            }
            let text = "Listo: la lista se mide cuando la ventana ya está abierta y no se corta en estrecho.";
            let chat = match room.chat.clone().filter(|_| at > 0) { Some(c) => c, None => { let c = chat(room, "La lista se corta", window, cx); push(room, &c, Item::mine("La lista sale cortada al abrir la ventana. Arréglalo y compruébalo")); c } };
            if at == 4 { room.desk.stand(|s| { s.live.remove(&chat); }); push(room, &chat, answer(text, all)); }
            else {
                let mut turn = bruh_core::desk::Live::pretend(if at == 3 { text } else { "" }, all);
                (turn.turn, turn.started) = ("tramos".into(), now - 65.0);
                room.desk.stand(|s| { s.live.insert(chat, turn); });
            }
            cx.notify();
        }
        // Many questions, short and long, for the guide at the edge.
        "guia" => {
            let chat = chat(room, "Ajustes del sitio", window, cx);
            for (n, mine) in ["Hola", "podrías mejorar los fondos de escenas y gradientes para que todo funcione a la perfección, sin esperas al abrir la página ni al elegir uno, también en un Mac más antiguo y con la batería baja", "Sigue donde lo dejaste.", "¿Pasan las pruebas en Windows?", "El título se corta cuando la ventana es estrecha: mira la captura y arréglalo sin cambiar el tamaño de la letra", "Hazlo corto", "Ahora ponlo en oscuro y compara las dos versiones lado a lado", "Perfecto, guárdalo", "Una cosa más: revisa los textos en inglés"].into_iter().enumerate() {
                push(room, &chat, Item::mine(mine));
                push(room, &chat, answer(&long(if n % 3 == 0 { 40 } else { 90 }), vec![]));
            }
        }
        "charla" => {
            let chat = chat(room, "Ancho de la conversación", window, cx);
            push(room, &chat, Item::mine("¿Por qué se corta el texto en la ventana pequeña?"));
            push(room, &chat, answer("Porque el ancho se medía antes de que la ventana terminara de abrirse, y la lista se quedaba con el valor viejo.\n\nPuedo arreglarlo y añadir una prueba para que no vuelva a pasar.", steps()[..2].to_vec()));
        }
        "molde" => {
            let chat = chat(room, "Busca el logo de Cometa y dime qué archivos cambiaron hoy", window, cx);
            let gpt = |text: &str, steps| Item { client: Some(Client::Codex), model: "gpt-5.6".into(), ..answer(text, steps) };
            push(room, &chat, Item::mine("Busca el logo de Cometa y dime qué archivos cambiaron hoy"));
            push(room, &chat, gpt("Las pruebas pasan. ¿Quieres que prepare el resumen para el equipo?", vec![]));
            push(room, &chat, Item::mine("Sí, y enséñame cómo quedó la función"));
            push(room, &chat, gpt("Quedó así:\n\n```swift\n/// Adds what was sold.\nfunc total(_ sales:[Double]) -> Double {\n    sales.reduce(0, +)\n}\n```\n\n1. Suma sin bucles.\n2. Devuelve **0** si no hay ventas.\n\nEl resumen ya está listo para el equipo.", vec![step(Kind::Command, "Ejecutó las pruebas", "swift test", "")]));
        }
        // What Antigravity lends from Anthropic answers, and then a model of Gemini takes over.
        "prestado" => {
            let chat = chat(room, "¿Pasan las pruebas?", window, cx);
            let by = |model: &str, text: &str| Item { client: Some(Client::Antigravity), model: model.into(), ..answer(text, vec![]) };
            push(room, &chat, Item::mine("¿Pasan las pruebas?"));
            push(room, &chat, by("claude-opus-5-5-high", "Las pruebas pasan. ¿Quieres que prepare el resumen para el equipo?"));
            push(room, &chat, Item::mine("Sí, hazlo corto"));
            push(room, &chat, by("gemini-4-neon-high", "Cometa ya tiene **modo oscuro** y portada animada. La guía de instalación está al día."));
        }
        "citado" => {
            let chat = chat(room, "hazlo corto, es para el chat del equipo", window, cx);
            push(room, &chat, Item::mine("¿Pasan las pruebas?"));
            push(room, &chat, answer("Las pruebas pasan. ¿Quieres que prepare el resumen para el equipo?", vec![]));
            let q = Quote { text: "¿Quieres que prepare el resumen para el equipo?".into(), author: "Bruh".into() };
            push(room, &chat, Item::mine(&q.wrap("hazlo corto, es para el chat del equipo")));
            push(room, &chat, answer("Cometa ya tiene **modo oscuro** y portada animada. La guía de instalación está al día.", vec![]));
        }
        "respuestas" => {
            let chat = chat(room, "como te llamas?", window, cx);
            let felt = |by: &str, emoji: &str| bruh_core::reply::Reaction { by: by.into(), emoji: emoji.into(), told: false };
            let said = "No hay captura nueva: un dispositivo apagado no tiene pantalla que fotografiar. La imagen de `previews/iphone-17e.png` es de cuando aún estaba encendido. Si quieres, lo enciendo, espero a que cargue la pantalla de inicio y hago otra captura con el mismo tamaño que la de antes, para poder compararlas una al lado de la otra.";
            push(room, &chat, Item::mine("¿sigue encendido el iPhone 17e? mándame una captura"));
            push(room, &chat, Item { reactions: vec![felt("", "👍")], ..answer(said, vec![]) });
            let q = Quote { text: said.into(), author: "Grok 4.7 Build Fast".into() };
            push(room, &chat, Item { reactions: vec![felt("Grok", "🎉")], ..Item::mine(&q.wrap("")) });
            let asked = room.front().and_then(|c| c.items.first().map(|i| i.id.clone())).unwrap_or_default();
            push(room, &chat, Item { reply: Some(bruh_core::reply::Reply { to: asked, author: "Tú".into(), text: "¿sigue encendido el iPhone 17e?".into() }), ..answer("Sigue apagado, igual que el resto de los simuladores de iOS 27.2.", vec![]) });
            push(room, &chat, Item { reactions: vec![felt("Grok", "❤️")], ..Item::mine(&q.wrap("gracias!")) });
        }
        "ir" => { let at = room.front().and_then(|c| c.items.last().map(|i| i.id.clone())).unwrap_or_default(); room.go_to_piece(&at, "", rest, cx); }
        "reaccionar" => { let at = room.front().and_then(|c| c.items.iter().rev().find(|i| !i.mine).map(|i| i.id.clone())).unwrap_or_default(); room.react_at(&at, point(px(560.0), px(420.0)), cx); }
        "cambios" => {
            let chat = current(room, window, cx);
            push(room, &chat, Item::mine("Cambia los colores del panel."));
            let file = |path: &str, added, removed| bruh_core::model::Changed { path: path.into(), added, removed, ..Default::default() };
            let mut item = answer("Listo, cambié los colores del panel.", steps()[3..].to_vec());
            item.changes = Some(bruh_core::model::Changes { folder: "/Users/demo/cometa".into(), files: vec![file("Sources/Panel/Colors.swift", 12, 9), file("Sources/Panel/PanelView.swift", 4, 1), file("web/panel.ts", 30, 2), file("README.md", 3, 0), file("core/src/model.rs", 1, 1), file("notas.txt", 2, 0)], ..Default::default() });
            push(room, &chat, item);
        }
        "demo" | "demo-larga-viva" => {
            let chat = current(room, window, cx);
            push(room, &chat, Item::mine(if rest.is_empty() { "Sí, arréglalo y déjalo probado." } else { rest }));
            let text = if what == "demo" { ANSWER.to_owned() } else { long(1500) };
            live(room, chat, text, steps(), window, cx);
        }
        // A question about the internet, answered with its sources: «viva», as it arrives.
        "webs" => {
            let chat = chat(room, "¿Desde cuándo existe Rust?", window, cx);
            push(room, &chat, Item::mine("¿Desde cuándo existe Rust y qué lo hace distinto? Búscalo en la web."));
            // «ciega», or the file of an answer: of a client that does not tell what its searches found.
            let blind = || { let mut all = searches(); all.retain(|s| s.tool == "websearch"); for s in &mut all { s.webs.clear(); s.output.clear(); } all };
            if rest == "ciega" { push(room, &chat, answer(CITED, blind())); }
            else if rest.starts_with('/') { push(room, &chat, answer(&std::fs::read_to_string(rest).unwrap_or_default(), blind())); }
            else if rest == "viva" { live(room, chat, CITED.into(), searches(), window, cx); } else { push(room, &chat, answer(CITED, searches())); }
        }
        "larga" => {
            let chat = chat(room, "Una respuesta larga", window, cx);
            push(room, &chat, Item::mine("Explícame con detalle cómo se dibuja la conversación."));
            let text = long(rest.parse().unwrap_or(3000));
            eprintln!("palabras {}", text.split_whitespace().count());
            push(room, &chat, answer(&text, steps()));
        }
        // Pull requests and addresses as pills, in what is asked and in the answer. After `pulls demo`, with their states.
        "prs" => {
            let chat = current(room, window, cx);
            let at = |name: &str, n: u32| format!("https://github.com/acme/{name}/pull/{n}");
            push(room, &chat, Item::mine(&format!("{rest} Revisa {} y compara con {}. La guía: https://docs.ejemplo.com/pagos/cobro/reintentos?v=2", at("tienda", 128), at("api", 4149)).trim()));
            push(room, &chat, answer(&format!("**Fusionada.** La [PR #128]({}) queda lista: el cobro ya no se repite.\n\n- [#4149]({}) toca el mismo archivo, sin choques.\n- [El arreglo de los avisos]({}) sigue abierto y {} ya está dentro.\n- Probado en http://localhost:3000/cobro con `cargo test`.", at("tienda", 128), at("api", 4149), at("api", 4131), at("datos", 2080)), steps()));
        }
        // An answer as it is in a file: `texto /ruta/respuesta.md`.
        "texto" => {
            let chat = current(room, window, cx);
            push(room, &chat, Item::mine("Cuéntame qué cambiaste."));
            push(room, &chat, answer(&std::fs::read_to_string(rest).unwrap_or_default(), steps()));
        }
        // A question about a line of code far longer than the bubble.
        "citada" => {
            let chat = current(room, window, cx);
            let code = ".child(div().flex().items_center().justify_between().px(px(9.0)).py(px(6.0)).border_b_1().border_color(ink.opacity(0.08)).child(name(at)))";
            push(room, &chat, Item::mine(&super::Quote { author: "code.rs:63".into(), text: code.into() }.wrap("que hace esto")));
        }
        "hecha" => {
            let chat = current(room, window, cx);
            push(room, &chat, Item::mine("Arréglalo."));
            let item = answer(ANSWER, steps());
            push(room, &chat, item);
        }
        "fila" => { let key = room.front().and_then(|c| c.items.iter().rev().find(|i| !i.steps.is_empty()).map(|i| { let at = i.steps.get(rest.parse().unwrap_or(2)).map(|s| s.id.clone()).unwrap_or_default(); (i.id.clone(), at) })); if let Some((item, step)) = key { let parts = room.front().and_then(|c| c.items.iter().find(|i| i.id == item).map(|i| split(&i.steps, &i.text, false).0)).unwrap_or_default(); if let Some(Passage::Work(_)) = parts.first() { let list = format!("{item}:{}", parts[0].id()); room.parts.speech.opened.insert(list.clone()); room.parts.speech.opened.insert(format!("{list}/{step}")); } room.remeasure(); } }
        "plegar" => { let s = &mut room.parts.speech; let all: Vec<String> = s.opened.drain().collect(); for k in all { s.folded.insert(k, Instant::now()); } room.remeasure(); }
        "encima" => room.parts.speech.hover = rest != "no",
        #[cfg(target_os = "macos")]
        "compartir" => { crate::speech::brand::share("Texto de prueba", point(px(520.0), px(480.0)), window); eprintln!("compartir: abierto"); }
        "proceso" => { room.body.prefs.set("verbose", rest != "no"); room.remeasure(); }
        "juntos" => { room.body.prefs.set(super::IN_ONE, rest != "no"); room.remeasure(); }
        "tarjeta" => { room.parts.speech.narrow = rest != "no"; room.remeasure(); }
        "menu" => { let at = room.front().and_then(|c| c.items.iter().rev().find(|i| !i.mine).map(|i| i.id.clone())); if let Some(i) = at { room.more_at(&i, point(px(rest.split(' ').next().and_then(|v| v.parse().ok()).unwrap_or(420.0)), px(rest.split(' ').nth(1).and_then(|v| v.parse().ok()).unwrap_or(600.0))), cx); } }
        "copiar" => { let at = room.front().and_then(|c| c.items.iter().rev().find(|i| !i.mine).map(|i| (i.id.clone(), i.text.clone()))); if let Some((i, text)) = at { room.copy(&format!("c{i}"), &text, cx); } }
        "deshacer" => { let at = room.front().and_then(|c| c.items.iter().rev().find(|i| i.changes.is_some()).map(|i| i.id.clone())); room.parts.speech.asking_undo = at; }
        "vuelve" => { room.back = room.front().and_then(|c| c.items.iter().rev().find(|i| i.mine).map(|i| i.id.clone())); room.remeasure(); }
        "elegir" => {
            // Or the one of an agent, by its id.
            let at = if rest.is_empty() { room.front().and_then(|c| c.items.iter().rev().find(|i| !i.mine).map(|i| i.id.clone())) } else { Some(rest.to_owned()) };
            if let Some(i) = at { room.parts.speech.pick().update(cx, |p, _| {
                p.begin(format!("m{i}").into(), 0, 0, 3, "Ya está revisado. Lo que fallaba era el cálculo del ancho: se medía antes de que la ventana terminara de abrirse.");
                (p.anchor, p.head, p.dragging, p.popup) = ((0, 0), (0, usize::MAX), false, Some(point(px(560.0), px(330.0))));
            }); }
        }
        "lleno" => if let Some(id) = room.chat.clone() { let used = (rest.parse::<f32>().unwrap_or(0.5) * 200_000.0) as u64; room.desk.edit(&id, |c| c.context = Some(bruh_core::model::Head { used, window: 200_000 })); }
        "muchos" => if let Some(id) = room.chat.clone() { room.desk.edit(&id, |c| { let some = c.items.clone(); for n in 0..5 { c.items.extend(some.iter().cloned().map(|mut i| { i.id = format!("{}-{n}", i.id); i })); } }); }
        "citar" => room.parts.speech.quote = Some(Quote { text: "se medía antes de que la ventana terminara de abrirse".into(), author: "Claude Opus 5.6".into() }),
        "aviso" => tip::show(rest, "", Bounds { origin: point(px(520.0), px(400.0)), size: size(px(25.0), px(25.0)) }, tip::Edge::Center, cx),
        "subir" => { room.scroll_talk(-rest.parse().unwrap_or(400.0), cx); eprintln!("subir: {}", room.talk_state()); }
        "estado" => eprintln!("estado: {}", room.talk_state()),
        "bajar" => room.to_end(cx),
        "preguntar" => {
            let chat = current(room, window, cx);
            let mut item = Approval { chat, title: "Ejecutar un comando".into(), reason: "Quiere compilar el proyecto para comprobar el cambio.".into(), detail: "swift build -c release".into(), yes: "Permitir".into(), lasting: true, ..Approval::default() };
            match rest {
                "opciones" => item = Approval { title: "Una pregunta".into(), reason: String::new(), detail: String::new(), questions: vec![Question { id: "q".into(), text: "¿En qué ventanas lo cambio?".into(), options: vec![("Las dos".into(), "La pequeña y la grande".into()), ("Solo la pequeña".into(), String::new())], many: false }], ..item },
                "delicado" => item.delicate = true,
                _ => {}
            }
            let desk = room.desk.clone();
            std::thread::spawn(move || eprintln!("respondió {:?}", desk.ask(item)));
        }
        // A conversation for each form of the matrix, or with a number, the open one goes on to that form.
        "matrices" => {
            let cases: [(&str, Kind, &str, &str); 8] = [
                ("Pensando la arquitectura", Kind::Thinking, "", "Pensando"), ("Leyendo rows.rs", Kind::Tool, "read_file", "Leyendo rows.rs"),
                ("Buscando referencias", Kind::Tool, "grep_search", "Buscando en el proyecto"), ("Editando matrix.rs", Kind::Edit, "edit_file", "Editando matrix.rs"),
                ("Pruebas del workspace", Kind::Command, "run_command", "Ejecutando las pruebas"), ("Coordinando agentes", Kind::Tool, "use_connector", "Usando un conector"),
                ("Esperando tu respuesta", Kind::Tool, "ask_user", "Esperando tu respuesta"), ("Compactando la sesión", Kind::Note, "", "Compactando el contexto…"),
            ];
            let live = |n: usize| {
                let (_, kind, tool, doing) = cases[n];
                let steps = if tool.is_empty() { vec![] } else { vec![Step { tool: tool.into(), running: true, ..step(kind, doing, "", "") }] };
                let mut live = bruh_core::desk::Live::pretend("", steps);
                (live.turn, live.phase, live.compacting) = ("matriz".into(), doing.into(), n == 7);
                live
            };
            if let (Ok(n), Some(id)) = (rest.parse::<usize>(), room.chat.clone()) { room.desk.stand(|s| { s.live.insert(id, live(n.min(7))); }); cx.notify(); return true; }
            for (n, case) in cases.iter().enumerate() {
                let id = chat(room, case.0, window, cx);
                push(room, &id, Item::mine(case.0));
                room.desk.stand(|s| { s.live.insert(id.clone(), live(n)); });
                room.show(Some(id), window, cx);
            }
        }
        // A turn at work that its client compacts half way: «compactando», then the line; «hecha» closes it, and «sola» is between turns.
        "compactar" => if let Some(id) = room.chat.clone() {
            let read = |file: &str| Step { tool: "read".into(), brought: 120, began: now() - 9.0, ended: now() - 7.0, ..step(Kind::Tool, &format!("Leyó {file}"), &format!("/x/{file}"), "…") };
            let line = || Step { ended: now(), ..Step::compacted(bruh_core::compact::told(369_157, 18_679)) };
            match rest {
                "sola" => push(room, &id, Item { auto: true, compacted: true, ..Item::note(&bruh_core::compact::told_idle(250_000, 9_000), false) }),
                "hecha" => { room.desk.stand(|s| { s.live.remove(&id); }); push(room, &id, answer("Listo, todo sigue en su sitio.", vec![read("rows.rs"), line(), read("talk.rs")])); }
                _ => {
                    let mut steps = vec![read("rows.rs")];
                    if rest == "ya" { steps.extend([line(), Step { running: true, ended: 0.0, ..read("talk.rs") }]); }
                    room.desk.stand(|s| {
                        let mut live = bruh_core::desk::Live::pretend("", steps);
                        if rest != "ya" { (live.compacting, live.phase) = (true, t!("Compactando el contexto…").into()); }
                        s.live.insert(id.clone(), live);
                        s.todos.insert(id.clone(), vec![bruh_core::todo::Todo { text: "Comprobar que la nueva tiene todo".into(), state: bruh_core::todo::Stage::Doing, ..Default::default() }]);
                    });
                }
            }
            room.remeasure();
            cx.notify();
        },
        "medir" => {
            let times: usize = rest.parse().unwrap_or(120);
            cx.spawn_in(window, async move |_, cx| {
                let mut took = vec![];
                for _ in 0..times {
                    cx.background_executor().timer(Duration::from_millis(16)).await;
                    let one = cx.update(|window, cx| { let from = Instant::now(); window.refresh(); window.draw(cx).clear(cx); from.elapsed().as_secs_f64() * 1000.0 });
                    match one { Ok(t) => took.push(t), Err(_) => return }
                }
                took.sort_by(|a, b| a.total_cmp(b));
                let n = took.len().max(1);
                eprintln!("cuadro ms: media {:.2} mediana {:.2} p95 {:.2} máx {:.2} ({n})", took.iter().sum::<f64>() / n as f64, took.get(n / 2).unwrap_or(&0.0), took.get(n * 95 / 100).unwrap_or(&0.0), took.last().unwrap_or(&0.0));
            }).detach();
        }
        _ => return false,
    }
    true
}
