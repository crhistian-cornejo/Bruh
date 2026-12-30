//! Who answers when the user chose nobody (`Brain.automatic`, `lead`): ChatGPT while it has a plan and a session, else
//! Claude; without either, the first other account there is.
use crate::{catalog::{self, Lists}, model::{Client, Engine}};

impl Engine {
    /// Nothing chosen. A client chosen by hand always says its model, but the ones that have no list.
    pub fn automatic(&self) -> bool { self.model.is_empty() && self.client == Client::default() }
}
/// The model Bruh takes of each client (`generation`).
pub fn generation(client: Client, lists: &Lists) -> Engine {
    let (model, effort) = match client {
        Client::Codex => ("gpt-6.3-astra".to_owned(), "high"),
        Client::Claude => ("opus".into(), "high"),
        Client::Antigravity => (lists.antigravity.lines().filter(|l| l.to_lowercase().contains("neon")).flat_map(str::split_whitespace).find(|w| w.starts_with("gemini-") && w.to_lowercase().contains("neon")).unwrap_or("").to_owned(), "high"),
        Client::Grok => (if catalog::models(client, lists).iter().any(|m| m.id == "grok-4.7") { "grok-4.7".to_owned() } else { String::new() }, "high"),
        Client::Opencode => {
            let free = catalog::models(client, lists);
            let pick = free.iter().find(|m| m.id.contains("deepseek")).or_else(|| free.first());
            (pick.map(|m| m.id.clone()).unwrap_or_default(), if pick.is_some_and(|m| m.levels.iter().any(|l| l == "high")) { "high" } else { "" })
        }
        Client::Devin => {
            let all = catalog::models(client, lists);
            let model = ["6.3 astra", "6.2 sol"].iter().find_map(|name| all.iter().find(|m| m.name.to_lowercase().contains(name)));
            (model.map(|m| m.variants.get("high").unwrap_or(&m.id).clone()).unwrap_or_default(), "")
        }
        Client::Cursor | Client::Perplexity => (String::new(), ""),
    };
    Engine::new(client, &model, effort)
}
/// Takes over when ChatGPT runs out in the middle of a turn.
pub fn relief() -> Engine { Engine::new(Client::Claude, "fable", "high") }
/// The client that answers when nobody was chosen.
pub fn client(usable: impl Fn(Client) -> bool, spent: impl Fn(Client) -> bool) -> Client {
    let (codex, claude) = (usable(Client::Codex), usable(Client::Claude));
    if !codex && !claude {
        if let Some(other) = [Client::Antigravity, Client::Grok, Client::Opencode, Client::Devin, Client::Cursor].into_iter().find(|c| usable(*c)) { return other; }
    }
    if codex && !spent(Client::Codex) || !claude { Client::Codex } else { Client::Claude }
}

#[cfg(test)]
mod tests {
    use crate::model::Client;
    #[test]
    fn chatgpt_then_claude_then_whoever_is_there() {
        let pick = |there: &[Client], spent: bool| super::client(|c| there.contains(&c), |_| spent);
        assert_eq!(pick(&[Client::Codex, Client::Claude], false), Client::Codex);
        assert_eq!(pick(&[Client::Codex, Client::Claude], true), Client::Claude);
        assert_eq!(pick(&[Client::Codex], true), Client::Codex);
        assert_eq!(pick(&[Client::Claude], false), Client::Claude);
        assert_eq!(pick(&[Client::Opencode, Client::Grok], false), Client::Grok);
        assert_eq!(pick(&[], false), Client::Codex);
    }
}
