//! A short conversation with a real client, to check what a pretended one cannot: `real claude claude-haiku-4-5` or `real codex`.
//! `real web grok` only makes it search, and says which pages reach Bruh.
//! `real head grok` says what fills the head of each one, and where it sums up.
//! `real peek /a/home` counts what fills each conversation kept there, without a message. The home must be a copy.
//! It spends a little of the user's quota, so it is an example and never a test.
use bruh_core::{desk::*, model::*};
use std::{collections::HashMap, fs, process::Command, time::{Duration, Instant}};
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The clients start this same program for the tools of Bruh.
    if let [mode, door] = &args[..] && mode == "mcp" { return bruh_core::door::serve(std::path::Path::new(door)); }
    if let [mode, door, rest @ ..] = &args[..] && mode == "tool" { std::process::exit(bruh_core::door::shell::run(std::path::Path::new(door), rest)); }
    if let [mode, home] = &args[..] && mode == "peek" { return peek(home); }
    if args.first().is_some_and(|a| a == "web") { return web(&args[1..]); }
    if args.first().is_some_and(|a| a == "head") { return head(&args[1..]); }
    let client = if args.first().is_some_and(|a| a == "codex") { Client::Codex } else { Client::Claude };
    let model = args.get(1).cloned().unwrap_or_default();
    let base = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-real-{}", std::process::id()));
    let project = base.join("proyecto");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("nota.txt"), "la palabra es faro\n").unwrap();
    for a in [&["init", "-q"][..], &["add", "-A"], &["-c", "user.name=Bruh", "-c", "user.email=bruh@example.com", "commit", "-qm", "inicio"]] { Command::new("git").args(a).current_dir(&project).status().unwrap(); }
    let desk = Desk::open(base.join("casa"), HashMap::new());
    let chat = desk.start(New { project: Some(project.to_string_lossy().into()), engine: Engine::new(client, &model, "low"), access: Access::Auto, ..New::default() });
    let turn = |what: &str| {
        let start = Instant::now();
        loop {
            let (busy, ask) = desk.read(|s| (s.live.contains_key(&chat), s.approvals.first().cloned()));
            if let Some(ask) = ask { println!("   pide: {} [{}] delicado={}", ask.title, ask.detail, ask.delicate); let _ = desk.decide(&ask.id, Answer::Allow, false); }
            if !busy { break; }
            if start.elapsed() > Duration::from_secs(180) { println!("   demasiado: lo detengo"); desk.stop(&chat); }
            std::thread::sleep(Duration::from_millis(60));
        }
        let c = desk.read(|s| s.chat(&chat).cloned().unwrap());
        let last = c.items.last().unwrap();
        println!("== {what} · {:.1} s · fallo={} · {}\n{}\n   pasos={:?}\n   cambios={:?}\n   contexto={:?} sesión={:?}", start.elapsed().as_secs_f64(), last.failed, last.model, last.text, last.steps.iter().map(|s| s.title.clone()).collect::<Vec<_>>(), last.changes.as_ref().map(|c| &c.files), c.context, c.sessions.first().map(|s| &s.id));
    };
    desk.send(&chat, "Lee nota.txt y crea eco.txt con solo la palabra que menciona. Responde con esa palabra y nada más.");
    turn("primer turno");
    desk.compact(&chat).map_err(|e| println!("compactar: {e}")).ok();
    turn("resumen");
    desk.send(&chat, "¿Qué palabra era? Solo la palabra, sin leer archivos.");
    turn("después del resumen");
    let first = desk.read(|s| s.chat(&chat).unwrap().items[0].id.clone());
    println!("== volver atrás: {:?} · eco.txt existe={}", desk.rewind(&chat, &first, true).map(|r| r.1), project.join("eco.txt").exists());
    println!("plan: {:?}", desk.read(|s| s.plans.clone()));
    desk.close();
    fs::remove_dir_all(&base).ok();
}
fn web(args: &[String]) {
    let Some(client) = Client::ALL.into_iter().find(|c| args.first().is_some_and(|a| a == c.command())) else { return println!("web <cliente> [modelo]") };
    let base = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-real-{}", std::process::id()));
    let desk = Desk::open(base.join("casa"), HashMap::new());
    let chat = desk.start(New { engine: Engine::new(client, args.get(1).map_or("", |m| m), "low"), access: Access::Read, ..New::default() });
    desk.send(&chat, "Busca en la web qué día salió Rust 1.0 y abre una de las páginas para confirmarlo. Responde en dos frases.");
    let start = Instant::now();
    while desk.read(|s| s.live.contains_key(&chat)) {
        if start.elapsed() > Duration::from_secs(150) { println!("demasiado: lo detengo"); desk.stop(&chat); break; }
        std::thread::sleep(Duration::from_millis(100));
    }
    let last = desk.read(|s| s.chat(&chat).unwrap().items.last().cloned().unwrap());
    println!("== {} · {:.0} s · fallo={}\n{}", client.name(), start.elapsed().as_secs_f64(), last.failed, last.text);
    for s in last.steps.iter().filter(|s| s.kind == Kind::Tool) { println!("   {} [{}] fallo={} webs={}", s.title, s.detail, s.failed, s.webs.len()); }
    for w in bruh_core::webs::behind(&last.steps, &last.text) { println!("   - {} {} {}", if w.named { "solo citada" } else { "vista" }, w.title, w.url); }
    desk.close();
    fs::remove_dir_all(&base).ok();
}
fn head(args: &[String]) {
    use bruh_core::{compact::{self, SumUp}, makeup};
    let Some(client) = Client::ALL.into_iter().find(|c| args.first().is_some_and(|a| a == c.command())) else { return println!("head <cliente> [modelo]") };
    let base = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-real-{}", std::process::id()));
    let desk = Desk::open(base.join("casa"), HashMap::new());
    let chat = desk.start(New { engine: Engine::new(client, args.get(1).map_or("", |m| m), "low"), access: Access::Read, ..New::default() });
    for (words, when) in [("Cuenta en 150 palabras qué es un faro", SumUp::Auto), ("Responde solo: adiós", SumUp::At(60)), ("Responde solo: ya", SumUp::Never)] {
        desk.prefer(|p| p.sum_at(when));
        let start = Instant::now();
        desk.send(&chat, words);
        while desk.read(|s| s.live.contains_key(&chat)) { if start.elapsed() > Duration::from_secs(60) { desk.stop(&chat); break; } std::thread::sleep(Duration::from_millis(50)); }
        let c = desk.read(|s| s.chat(&chat).cloned().unwrap());
        println!("== {} {when:?} · {:.1} s · {:?} · {:?} · compacta en {}", client.name(), start.elapsed().as_secs_f64(), c.items.last().map(|i| i.text.chars().take(80).collect::<String>()), c.context, compact::limit(&c, when));
        for p in makeup::of(&c) { println!("   {} {} {:?}", p.kind.key(), p.tokens, p.of.len()); }
        if let Some(m) = &c.makeup { println!("   suma {} · dice {} · sin cargar {}", makeup::of(&c).iter().map(|p| p.tokens).sum::<u64>(), m.limit, m.idle); }
    }
    desk.close();
    fs::remove_dir_all(&base).ok();
}
fn peek(home: &str) {
    use bruh_core::makeup;
    let desk = Desk::open(home.into(), HashMap::new());
    desk.browser(&serde_json::json!([]), std::sync::Arc::new(|_, _, _| Err("Solo cuenta".into()))).unwrap();
    for old in desk.read(|s| s.chats.clone()) {
        let start = Instant::now();
        desk.peek_head(&old);
        while desk.peeking(&old.id) && start.elapsed() < Duration::from_secs(30) { std::thread::sleep(Duration::from_millis(20)); }
        let c = desk.read(|s| s.chat(&old.id).cloned().unwrap());
        println!("== {} · {:.1} s · {:?} · compacta en {}", &c.id[..8], start.elapsed().as_secs_f64(), c.context, c.makeup.as_ref().map_or(0, |m| m.limit));
        for p in makeup::of(&c) { println!("   {} {} {:?}", p.kind.key(), p.tokens, p.of.iter().take(3).collect::<Vec<_>>()); }
    }
    desk.close();
}
