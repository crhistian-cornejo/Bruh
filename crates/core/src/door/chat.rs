//! Talking with an agent, a group or a conversation from a terminal, with Bruh open: `bruh-native chat [who] [words]`.
use super::call;
use crate::{Done, desk::console::FILE, text};
use serde_json::{Value, json};
use std::{io::{BufRead, IsTerminal, Read, Write}, path::Path, time::{Duration, Instant}};

const LOOK: Duration = Duration::from_millis(400);
/// A message that started nothing in this time will not.
const DEAF: Duration = Duration::from_secs(8);

fn usage() -> String { t!("bruh-native chat                     quién hay\nbruh-native chat <quién>             hablar, línea a línea\nbruh-native chat <quién> <mensaje>   un mensaje y su respuesta; con - lo lee de la entrada\nbruh-native chat <quién> --pending   lo que tiene pendiente").into() }

pub fn run(home: &Path, rest: &[String]) -> i32 {
    let (file, mut out) = (home.join(FILE), std::io::stdout());
    let done = match rest {
        [] => list(&file).map(|all| println!("{all}")),
        [one] if matches!(one.as_str(), "help" | "--help" | "-h") => { println!("{}", usage()); Ok(()) }
        [who, flag] if flag == "--pending" => ask(&file, "duties", &json!({"to": who})).map(|all| println!("{}", if all.is_empty() { t!("No hay nada pendiente.") } else { &all })),
        [who, dash] if dash == "-" => { let mut words = String::new(); std::io::stdin().read_to_string(&mut words).map_err(|e| e.to_string()).and_then(|_| say(&file, who, &words, &mut out)) }
        [who] => talk(&file, who, &mut out),
        [who, words @ ..] => say(&file, who, &words.join(" "), &mut out),
    };
    match done { Ok(()) => 0, Err(why) => { eprintln!("{why}"); 1 } }
}
fn ask(file: &Path, tool: &str, input: &Value) -> Done<String> {
    if !file.exists() { return Err(t!("Abre Bruh y enciende «Hablar desde la terminal» en Ajustes, General.").into()); }
    call(file, tool, input).map(|said| text(&said[0], "text").to_owned())
}
fn told(file: &Path, tool: &str, input: &Value) -> Done<Value> { serde_json::from_str(&ask(file, tool, input)?).map_err(|e| e.to_string()) }

fn list(file: &Path) -> Done<String> {
    let all = told(file, "talks", &json!({}))?;
    let all = all.as_array().map(Vec::as_slice).unwrap_or_default();
    let part = |kind: &str, title: &str| {
        let rows: Vec<String> = all.iter().filter(|r| r["kind"] == kind).map(|r| {
            let mut notes: Vec<String> = vec![];
            if r["asks"] == true { notes.push(t!("te necesita").into()); } else if r["busy"] == true { notes.push(t!("trabajando").into()); }
            match r["pending"].as_u64() { None | Some(0) => {} Some(1) => notes.push(t!("1 pendiente").into()), Some(n) => notes.push(tf!("{n} pendientes", n = n)) }
            format!("  {}{}", text(r, "name"), if notes.is_empty() { String::new() } else { format!("  ({})", notes.join(", ")) })
        }).collect();
        (!rows.is_empty()).then(|| format!("{title}\n{}", rows.join("\n")))
    };
    let parts: Vec<String> = [part("agent", t!("Agentes")), part("group", t!("Grupos")), part("thread", t!("Hilos"))].into_iter().flatten().collect();
    Ok(if parts.is_empty() { t!("Aún no hay nadie con quien hablar.").into() } else { parts.join("\n\n") })
}
/// Says it and waits for what it answers. What an agent writes could move the cursor or change the title of the window: it goes as plain text.
fn say(file: &Path, who: &str, words: &str, out: &mut impl Write) -> Done<()> {
    let sent = told(file, "say", &json!({"to": who, "text": words}))?;
    let (to, mut after) = (text(&sent, "to").to_owned(), text(&sent, "after").to_owned());
    // By its place: a title may change with the first message.
    let who = to.strip_prefix(crate::crew::ASKS).map_or(to.clone(), |_| who.to_owned());
    let (from, mut heard, mut noted) = (Instant::now(), false, String::new());
    loop {
        let now = told(file, "heard", &json!({"to": who, "after": after}))?;
        for one in now["said"].as_array().into_iter().flatten() {
            (heard, after) = (true, text(one, "id").to_owned());
            writeln!(out, "{}: {}", plain(text(one, "who")), plain(text(one, "text"))).map_err(|e| e.to_string())?;
        }
        let asks = now["asks"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
        if asks != noted { if !asks.is_empty() { eprintln!("{}", tf!("Espera tu permiso en Bruh: {what}", what = plain(&asks))); } noted = asks; }
        if now["busy"] != true && (heard || from.elapsed() > DEAF) { return if heard { Ok(()) } else { Err(t!("No contestó.").into()) }; }
        std::thread::sleep(LOOK);
    }
}
fn talk(file: &Path, who: &str, out: &mut impl Write) -> Done<()> {
    // Who it is, before the first word is written for nobody.
    ask(file, "duties", &json!({"to": who}))?;
    let (input, sees) = (std::io::stdin(), std::io::stdin().is_terminal());
    let prompt = |out: &mut dyn Write| if sees { let _ = write!(out, "> "); let _ = out.flush(); };
    prompt(out);
    for line in input.lock().lines().map_while(Result::ok) {
        if !line.trim().is_empty() { if let Err(why) = say(file, who, &line, out) { eprintln!("{why}"); } }
        prompt(out);
    }
    if sees { let _ = writeln!(out); }
    Ok(())
}
fn plain(words: &str) -> String { words.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect() }

#[cfg(test)]
mod tests {
    #[test]
    fn what_an_agent_writes_does_not_move_the_terminal() { assert_eq!(super::plain("a\u{1b}]0;x\u{7}b\r\n\tc"), "a]0;xb\n\tc"); }
}
