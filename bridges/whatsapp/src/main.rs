//! `bruh-whatsapp <folder>`: WhatsApp's line, held open for Bruh and for nobody else. It is told what to do by lines of JSON on its
//! input and says what happens by lines on its output; the messages stay in the folder. It ends when Bruh does.
//! `bruh-whatsapp --read <database> <question>` answers as `sqlite3 -json` does, where the system does not bring it.
#![recursion_limit = "512"]
mod line;
mod store;
mod told;
use serde_json::{Value, json};
use std::{io::{BufRead, Write}, path::PathBuf};

/// One line to Bruh.
pub fn say(what: &Value) {
    let mut out = std::io::stdout().lock();
    // Nobody hears it: Bruh is gone.
    if writeln!(out, "{what}").and_then(|_| out.flush()).is_err() { std::process::exit(0); }
}

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--read") => {
            let (Some(path), Some(sql)) = (args.next(), args.next()) else { std::process::exit(2) };
            match store::answer(&PathBuf::from(path), &sql) { Ok(rows) => println!("{rows}"), Err(why) => { eprintln!("{why}"); std::process::exit(1) } }
        }
        Some(folder) => {
            let folder = PathBuf::from(folder);
            let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");
            let (tell, told) = tokio::sync::mpsc::unbounded_channel();
            std::thread::spawn(move || {
                for line in std::io::stdin().lock().lines() { let Ok(line) = line else { break }; if let Ok(what) = serde_json::from_str::<Value>(&line) { if tell.send(what).is_err() { return; } } }
                let _ = tell.send(json!({"do": "end"}));
            });
            if let Err(why) = runtime.block_on(line::run(folder, told)) { say(&json!({"is": "failed", "why": why})); }
        }
        None => { eprintln!("bruh-whatsapp <folder>"); std::process::exit(2) }
    }
}
