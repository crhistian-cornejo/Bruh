//! How long the user waits, from sending to the first word and to the end, with real clients and the whole path of a message:
//! `bench turns claude opus 3` (one conversation, three messages), `bench crew claude haiku 6` (six conversations at once) or
//! `bench agents claude haiku 4` (a conversation at work that hands out four parts and waits for them).
//! With `BENCH_TYPED=1` the message of `turns` takes four seconds to be written, as from the window; `BENCH_PROJECT` is where it works.
//! Each figure is a line of JSON. It spends a little of the user's quota, so it is an example and never a test.
use bruh_core::{desk::*, model::*};
use std::{collections::HashMap, sync::Arc, time::{Duration, Instant}};

fn wait(desk: &Arc<Desk>, chat: &str, from: Instant) -> (f64, f64) {
    let mut first = 0.0;
    loop {
        let (busy, said) = desk.read(|s| (s.live.contains_key(chat), s.live.get(chat).is_some_and(|l| !l.draft.is_empty())));
        if said && first == 0.0 { first = from.elapsed().as_secs_f64(); }
        if !busy { return (first, from.elapsed().as_secs_f64()); }
        if from.elapsed() > Duration::from_secs(90) { desk.stop(chat); }
        std::thread::sleep(Duration::from_millis(2));
    }
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [what, client, model, n, ..] = &args[..] else { return eprintln!("bench turns|crew|agents claude|codex <modelo> <cuántos>") };
    let (client, n) = (if client == "codex" { Client::Codex } else { Client::Claude }, n.parse::<usize>().unwrap_or(1));
    let base = std::env::temp_dir().canonicalize().unwrap().join(format!("bruh-real-{}", std::process::id()));
    let desk = Desk::open(base.join("casa"), HashMap::new());
    let new = || desk.start(New { engine: Engine::new(client, model, "low"), access: Access::Auto, project: std::env::var("BENCH_PROJECT").ok(), ..New::default() });
    let count = |n: usize| format!("Sin usar herramientas, escribe los números del {} al {} separados por espacios y nada más.", n * 100 + 1, n * 100 + 40);
    let told = |chat: &str, k: usize, (first, end): (f64, f64)| {
        let (failed, seconds, len) = desk.read(|s| s.chat(chat).and_then(|c| c.items.last()).map(|i| (i.failed, i.seconds, i.text.len())).unwrap_or_default());
        println!("{}", serde_json::json!({"what": what, "client": client.name(), "n": k + 1, "first": first, "end": end, "seconds": seconds, "failed": failed, "bytes": len}));
    };
    if what == "crew" {
        let chats: Vec<String> = (0..n).map(|_| new()).collect();
        let from = Instant::now();
        for (k, chat) in chats.iter().enumerate() { desk.send(chat, &count(k)); }
        std::thread::scope(|s| for (k, chat) in chats.iter().enumerate() { let (desk, told) = (&desk, &told); s.spawn(move || told(chat, k, wait(desk, chat, from))); });
    } else if what == "agents" {
        let chat = new();
        // The one in charge goes on writing: its parts are only given out while it works.
        desk.send(&chat, "Sin usar herramientas, escribe los números del 1 al 900 separados por espacios y nada más.");
        while !desk.read(|s| s.live.get(&chat).is_some_and(|l| !l.draft.is_empty())) { std::thread::sleep(Duration::from_millis(2)); }
        let from = Instant::now();
        let mut tasks: Vec<_> = (0..n).map(|k| serde_json::json!({"name": format!("Parte {k}"), "model": model, "effort": "low", "task": count(k)})).collect();
        // It answers with the first that ends; asked again, with the ones that were missing.
        loop {
            match desk.run_agents(&chat, &serde_json::json!({"tasks": std::mem::take(&mut tasks)})) {
                Ok(said) if said.starts_with("Modelos disponibles") => break,
                Ok(said) => if std::env::var_os("BENCH_SAID").is_some() { println!("{said}"); }
                Err(why) => return eprintln!("{why}"),
            }
            println!("{}", serde_json::json!({"what": what, "client": client.name(), "n": n, "told": from.elapsed().as_secs_f64()}));
        }
        desk.stop(&chat);
    } else {
        let chat = new();
        for k in 0..n {
            if std::env::var_os("BENCH_TYPED").is_some() { desk.foresee(&chat, &count(k), &[]); std::thread::sleep(Duration::from_secs(4)); }
            let from = Instant::now();
            desk.send(&chat, &count(k));
            told(&chat, k, wait(&desk, &chat, from));
            std::thread::sleep(Duration::from_millis(400));
        }
    }
    println!("descansa");
    std::thread::sleep(Duration::from_secs(args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0)));
    desk.close();
    std::fs::remove_dir_all(&base).ok();
}
