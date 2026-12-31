//! Bruh's tools from a terminal, for a client that runs commands here and takes no tools: `bruh-native tool <file> <name> '<json>'`.
use super::call;
use crate::{Done, store, text};
use serde_json::Value;
use std::{io::Read, path::Path};

/// Says what the tool answered, and returns how the program ends.
pub fn run(file: &Path, rest: &[String]) -> i32 {
    match answer(file, rest, &store::home(), || { let mut all = String::new(); std::io::stdin().read_to_string(&mut all).map(|_| all).unwrap_or_default() }) {
        Ok(said) => { println!("{said}"); 0 }
        Err(why) => { eprintln!("{why}"); 1 }
    }
}
fn answer(file: &Path, rest: &[String], home: &Path, input: impl FnOnce() -> String) -> Done<String> {
    let listed: Value = serde_json::from_slice(&std::fs::read(file).map_err(|_| "La tarea ya terminó.")?).map_err(|e| e.to_string())?;
    let tools = listed["tools"].as_array().map(Vec::as_slice).unwrap_or_default();
    let Some(name) = rest.first() else {
        return Ok(tools.iter().map(|t| format!("- {}: {}", text(t, "name"), text(t, "description").split_inclusive(['.', ':']).next().unwrap_or("").trim_end_matches(':'))).collect::<Vec<_>>().join("\n"));
    };
    let tool = tools.iter().find(|t| text(t, "name") == name).ok_or_else(|| format!("No hay ninguna herramienta «{name}». Sin nombre se enumeran todas."))?;
    let help = || format!("{name}: {}\nJSON que toma: {}", text(tool, "description"), tool["inputSchema"]);
    let given = match rest.get(1).map(String::as_str) { None => "{}".to_owned(), Some("help" | "--help") => return Ok(help()), Some("-") => input(), Some(given) => given.to_owned() };
    let given: Value = serde_json::from_str(&given).ok().filter(Value::is_object).ok_or_else(|| format!("Eso no es un objeto JSON.\n{}", help()))?;
    let said = call(file, name, &given)?;
    let words = said.as_array().into_iter().flatten().filter(|p| p["type"] == "text").map(|p| text(p, "text").to_owned());
    // A terminal shows no pictures: they are left where they can be opened. `web_look` already says where its own is.
    let pictures = crate::pictures::keep(home, &said).into_iter().map(|p| format!("Foto: {}", p.path));
    Ok(words.chain(pictures).collect::<Vec<_>>().join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::door::{Door, Part};
    use serde_json::json;
    use std::sync::Arc;
    #[test]
    fn the_tools_of_the_work_from_a_terminal() {
        let home = std::env::temp_dir().join(format!("bruh-terminal-{}", crate::model::id()));
        // A picture of one dot.
        const DOT: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
        let page = |chat: &str, tool: &str, input: &Value| Ok(if tool == "web_look" { vec![Part::Text("vista".into()), Part::Png(DOT.into())] } else { vec![Part::Text(format!("{chat} {tool} {input}"))] });
        let door = Door::open(home.clone(), &json!([{"name": "agenda", "description": "Lo del día."}]), Arc::new(page)).unwrap();
        let pass = door.pass_out("c1").unwrap();
        let go = |rest: &[&str], typed: &str| answer(&pass.path, &rest.iter().map(|r| r.to_string()).collect::<Vec<_>>(), &home, || typed.into());
        let all = go(&[], "").unwrap();
        assert!(all.contains("- web_open: Abre una página") && !all.contains("agenda"), "{all}");
        assert_eq!(go(&["web_open", r#"{"url":"x"}"#], "").unwrap(), r#"c1 web_open {"url":"x"}"#);
        assert_eq!(go(&["web_open", "-"], r#"{"url":"l'a"}"#).unwrap(), r#"c1 web_open {"url":"l'a"}"#);
        assert!(go(&["web_open", "help"], "").unwrap().contains("\"url\"") && go(&["web_open", "hola"], "").unwrap_err().contains("\"url\""));
        // What was not given is not there, not even asked for by its name through the door.
        assert!(go(&["agenda"], "").is_err() && call(&pass.path, "agenda", &json!({})).is_err());
        let seen = go(&["web_look"], "").unwrap();
        let at = seen.lines().last().unwrap().strip_prefix("Foto: ").unwrap();
        assert!(seen.starts_with("vista\n") && Path::new(at).is_file(), "{seen}");
        // The other pass of the conversation is another file, and each ends by itself.
        let whole = door.pass_again("c1").unwrap();
        assert!(whole.path != pass.path);
        let path = pass.path.clone();
        drop(pass);
        assert!(!path.exists() && whole.path.exists());
        let _ = std::fs::remove_dir_all(home);
    }
}
