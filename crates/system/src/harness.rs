//! Whether the program of each client has a newer version, and putting it there. As monoBOT does: the version published is
//! compared with the installed one, the program's own updater does the work, and it only counts when the version really went up.
//! Unlike it, what is asked is the place it was installed from: Homebrew and npm do not publish at the same time.
use crate::{net::{Ask, Net}, Done};
use bruh_core::{model::Client, process};
use std::{path::{Path, PathBuf}, time::Duration};

/// A client that is here, with its version and the newest one when there is something to gain.
#[derive(Clone, Debug, PartialEq)]
pub struct Known { pub client: Client, pub installed: String, pub newer: Option<String> }

/// The first `1.2.3` in what a program says of itself.
pub fn version(said: &str) -> Option<String> {
    said.split(|c: char| !(c.is_ascii_digit() || c == '.')).map(|w| w.trim_matches('.')).find(|w| parts(w).is_some()).map(str::to_owned)
}
fn parts(version: &str) -> Option<[u64; 3]> {
    let mut all = version.split('.').map(|n| n.parse::<u64>().ok());
    let found = [all.next()??, all.next()??, all.next()??];
    all.next().is_none().then_some(found)
}
pub fn newer(there: &str, here: &str) -> bool { matches!((parts(there), parts(here)), (Some(a), Some(b)) if a > b) }

fn package(client: Client) -> Option<&'static str> {
    match client { Client::Claude => Some("@anthropic-ai/claude-code"), Client::Codex => Some("@openai/codex"), Client::Opencode => Some("opencode-ai"), Client::Grok => Some("@xai-official/grok"), _ => None }
}
/// Where the newest version of that program is said, looking at where it really lives. None for the ones that say it nowhere
/// (they update by themselves) and for the one that comes inside another app, which is updated with it.
pub fn feed(client: Client, program: &Path, stable: bool) -> Option<String> {
    let package = package(client)?;
    let names: Vec<&str> = program.iter().filter_map(|n| n.to_str()).collect();
    if names.windows(2).any(|w| w[0].ends_with(".app") && w[1] == "Contents") && !names.contains(&"Caskroom") { return None; }
    for (room, kind) in [("Cellar", "formula"), ("Caskroom", "cask")] {
        let Some(name) = names.iter().position(|n| *n == room).and_then(|at| names.get(at + 1)) else { continue };
        if !name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.@".contains(c)) { return None; }
        return Some(format!("https://formulae.brew.sh/api/{kind}/{name}.json"));
    }
    Some(format!("https://registry.npmjs.org/{package}/{}", if stable && client == Client::Claude { "stable" } else { "latest" }))
}
/// The version in the answer of npm, of a cask or of a formula.
pub fn published(answer: &serde_json::Value) -> Option<String> { answer["version"].as_str().or(answer["versions"]["stable"].as_str()).and_then(version) }

/// Who chose the slow channel of Claude Code is not told of what that channel does not have.
fn slow() -> bool {
    let home = std::env::var_os("CLAUDE_CONFIG_DIR").map_or_else(|| process::home().join(".claude"), PathBuf::from);
    std::fs::read(home.join("settings.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).is_some_and(|s| s["autoUpdatesChannel"] == "stable")
}
fn installed(program: &Path) -> Option<String> {
    let ran = process::run(&program.to_string_lossy(), &["--version"], &process::home(), 12).ok().filter(|r| r.ok)?;
    version(&ran.text())
}
fn one(net: &dyn Net, client: Client) -> Option<Known> {
    let program = client.find()?;
    let here = installed(&program)?;
    let real = std::fs::canonicalize(&program).unwrap_or(program);
    let there = feed(client, &real, slow()).and_then(|url| net.ask(Ask::get(url, 12.0).head("Accept", "application/json")).ok()).filter(|r| r.status == 200).and_then(|r| published(&r.json()));
    Some(Known { client, newer: there.filter(|t| newer(t, &here)), installed: here })
}
/// Looks at all of them at once. What does not answer is left out without a word: it is asked again later.
pub fn look(net: &dyn Net) -> Vec<Known> {
    std::thread::scope(|s| {
        let asked: Vec<_> = Client::ALL.into_iter().map(|c| s.spawn(move || one(net, c))).collect();
        asked.into_iter().filter_map(|a| a.join().ok().flatten()).collect()
    })
}

/// Runs the updater the program brings, which knows how it was installed, and says the version there is afterwards.
pub fn update(client: Client, wanted: &str) -> Done<String> {
    let gone = || tf!("No encuentro {name} en este equipo.", name = client.name());
    let program = client.find().ok_or_else(gone)?;
    let order = if client == Client::Opencode { "upgrade" } else { "update" };
    let ran = process::run(&program.to_string_lossy(), &[order], &process::home(), 600)?;
    // It may have moved, and an updater that ends well without doing anything has not updated.
    let mut now = None;
    for _ in 0..3 {
        now = client.find().and_then(|p| installed(&p));
        if now.as_deref().is_some_and(|v| !newer(wanted, v)) { break; }
        std::thread::sleep(Duration::from_millis(400));
    }
    match now {
        Some(v) if !newer(wanted, &v) => Ok(v),
        _ if !ran.ok => Err(last(&ran.err).or_else(|| last(&ran.text())).unwrap_or_else(|| t!("No se pudo actualizar.").into())),
        Some(v) => Err(tf!("Sigue en la {version}.", version = v)),
        None => Err(gone()),
    }
}
fn last(said: &str) -> Option<String> { said.lines().rev().map(str::trim).find(|l| !l.is_empty()).map(|l| l.chars().take(220).collect()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_version_is_found_in_what_each_one_says() {
        for (said, is) in [("2.1.357 (Claude Code)", "2.1.357"), ("codex-cli 0.180.0", "0.180.0"), ("grok 1.0.112 (87734434fd21)", "1.0.112"), ("opencode v2.5.1", "2.5.1")] { assert_eq!(version(said).as_deref(), Some(is)); }
        assert_eq!(version("no version"), None);
        assert!(newer("2.1.10", "2.1.9") && !newer("2.1.9", "2.1.10") && !newer("1.0.0", "1.0.0") && !newer("1.19.6", "2.5.1"));
    }
    #[test]
    fn each_one_is_asked_where_it_came_from() {
        let at = |c, p: &str| feed(c, Path::new(p), false);
        assert_eq!(at(Client::Opencode, "/opt/homebrew/Cellar/opencode/2.5.1/bin/opencode").as_deref(), Some("https://formulae.brew.sh/api/formula/opencode.json"));
        assert_eq!(at(Client::Claude, "/opt/homebrew/Caskroom/claude-code@latest/2.1.3/claude").as_deref(), Some("https://formulae.brew.sh/api/cask/claude-code@latest.json"));
        assert_eq!(at(Client::Grok, "/opt/homebrew/lib/node_modules/@xai-official/grok/bin/grok").as_deref(), Some("https://registry.npmjs.org/@xai-official/grok/latest"));
        assert_eq!(feed(Client::Claude, Path::new("/u/.local/share/claude/versions/2.1.3"), true).as_deref(), Some("https://registry.npmjs.org/@anthropic-ai/claude-code/stable"));
        assert_eq!(at(Client::Codex, "/Applications/ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex"), None);
        assert_eq!(at(Client::Devin, "/u/.local/bin/devin"), None);
        assert_eq!(published(&serde_json::json!({"versions": {"stable": "2.5.1"}})).as_deref(), Some("2.5.1"));
    }
}
