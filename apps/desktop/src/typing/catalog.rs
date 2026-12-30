//! What the picker offers, from the lists each client gives (`bruh_core::catalog`), and how its rows are named and found.
use bruh_core::{catalog as models, model::{Client, Engine}};
use std::collections::HashSet;
pub use models::{LEVELS, Lists, ModelOption, about, effort, keep, label, levels, short};

/// The name of the family, as section headers and search know it.
pub fn title(client: Client) -> &'static str { match client { Client::Codex => "GPT", Client::Opencode => t!("Gratis"), other => other.brand() } }
/// The clients of the rail: the installed ones with models to offer, or all of them when none has any.
pub fn rail(lists: &Lists, missing: &HashSet<Client>) -> Vec<Client> {
    let there: Vec<Client> = Client::PICKER.into_iter().filter(|c| !missing.contains(c) && !models::offered(*c, lists).is_empty()).collect();
    if there.is_empty() { Client::PICKER.to_vec() } else { there }
}
/// The models of each family, in the order of the rail.
pub fn offered(lists: &Lists, missing: &HashSet<Client>) -> Vec<(Client, ModelOption)> {
    Client::PICKER.into_iter().filter(|c| !missing.contains(c)).flat_map(|c| models::offered(c, lists).into_iter().map(move |m| (c, m))).collect()
}
/// The engine for a row, keeping the effort when it can.
pub fn choose(client: Client, model: &ModelOption, now: &Engine) -> Engine {
    // Each step of Perplexity costs more credits: coming from another client it begins at its own, not at the effort of that one.
    if client == Client::Perplexity && now.client != client && !model.preferred.is_empty() { return Engine::new(client, &model.id, &model.preferred); }
    Engine::new(client, &model.id, &keep(&model.levels, &model.preferred, &models::effort(now)))
}
/// Whether that row is what the engine already says.
pub fn chosen(engine: &Engine, client: Client, model: &ModelOption, lists: &Lists) -> bool {
    engine.client == client && (models::same(&engine.model, &model.id, client) || models::option(engine, lists).is_some_and(|m| m.id == model.id))
}
/// What a row says beside the name (`detail`).
pub fn detail(client: Client, id: &str) -> &'static str {
    if client == Client::Opencode { return if id.contains("mimo") { t!("Ve imágenes") } else { t!("Rápido") }; }
    if client == Client::Perplexity { return if models::same(id, "standard", client) { t!("Elige el modelo por ti") } else { "" }; }
    let family = models::split(id).0;
    match about(family) { "" => about(id), words => words }
}
/// Every word has to be in the name of the model or of its family.
pub fn found(query: &str, client: Client, name: &str) -> bool {
    let all = super::menu::plain(&format!("{} {} {name}", title(client), client.name()));
    super::menu::plain(query).split_whitespace().all(|w| all.contains(w))
}

#[cfg(test)]
mod tests {
    use super::{Lists, choose, detail, found, offered, rail};
    use bruh_core::model::{Client, Engine};
    #[test]
    fn only_what_is_installed_is_offered() {
        let lists = Lists::default();
        let none = Default::default();
        assert_eq!(rail(&lists, &none), [Client::Claude]);
        assert_eq!(offered(&lists, &[Client::Claude].into()).len(), 0);
        assert_eq!(rail(&lists, &[Client::Claude].into()), Client::PICKER);
        let with_devin = Lists { devin: r#"{"families":[{"family_label":"SWE-2.1","variants":[{"model_uid":"swe-2-1-medium","label":"SWE-2.1 Medium"},{"model_uid":"swe-2-1-high","label":"SWE-2.1 High"}]}]}"#.into(), ..Lists::default() };
        assert_eq!(rail(&with_devin, &none), [Client::Claude, Client::Devin]);
        assert!(offered(&with_devin, &none).iter().any(|(c, m)| *c == Client::Devin && m.name == "SWE-2.1"));
        assert!(found("devin swe", Client::Devin, "SWE-2.1"));
    }
    #[test]
    fn the_effort_is_kept_when_the_model_has_it() {
        let all = offered(&Lists::default(), &Default::default());
        let now = Engine::new(Client::Claude, "opus", "max");
        assert_eq!(choose(Client::Claude, &all[0].1, &now).effort, "max");
        assert_eq!(detail(Client::Claude, "opus"), "Trabajo complejo");
        assert!(found("claude opus", Client::Claude, "Opus 5.5") && found("GPT sol", Client::Codex, "GPT-6.2 Sol") && !found("claude sol", Client::Codex, "GPT-6.2 Sol"));
    }
}
