//! Who writes the message of a commit when the user writes none: the small model of the account that works in the conversation, and no
//! other. It sees the changes and nothing else, without tools.
use super::{model, planners};
use bruh_core::{git::words::{self, Words}, model::Client};
use std::path::Path;

/// The rules and the question in one, for who takes no rules apart.
pub(super) fn alone(rules: &str, schema: &str, brief: &str) -> String { format!("{rules}\nResponde solo con un objeto JSON que cumpla este esquema, sin usar herramientas ni texto alrededor:\n{schema}\n\nPetición: {brief}") }

fn ask(client: Client, model: &str, brief: &str) -> Option<Words> {
    // The script that looks at the window never asks a model.
    if std::env::var_os("BRUH_SCRIPT").is_some() { return None; }
    let schema = words::schema();
    let whole = || alone(words::RULES, &schema.to_string(), brief);
    let said = match client {
        // It goes by its input: the changes may be longer than what a command takes.
        Client::Claude => model::claude(&["-p", "--model", "haiku", "--tools", "", "--strict-mcp-config", "--setting-sources", "", "--disable-slash-commands", "--no-session-persistence", "--system-prompt", words::RULES], alone("", &schema.to_string(), brief).as_bytes(), 60).and_then(|t| planners::object(&t)),
        Client::Codex => planners::codex(&client.find()?, words::RULES, &schema, brief, 60),
        Client::Grok => planners::grok(&client.find()?, words::RULES, &schema.to_string(), brief, 60),
        Client::Opencode => planners::opencode(&client.find()?, model, &whole(), 60),
        Client::Antigravity => planners::antigravity(&client.find()?, &whole(), 60),
        Client::Devin | Client::Cursor | Client::Perplexity => None,
    };
    words::read(&said?)
}
/// The words for what the folder has now. With nobody to ask, or when nothing useful came back, plain ones that are true.
pub fn write(client: Client, model: &str, folder: &Path, pull: bool) -> Words {
    let made = words::brief(folder, pull).ok().and_then(|brief| ask(client, model, &brief));
    made.unwrap_or_else(|| words::plain(folder, pull))
}
