//! Orders of a script: sample accounts and lists, so that nothing has to ask the clients of this computer.
use crate::room::Room;
use bruh_core::model::{Client, Engine};
use gpui::*;

const CODEX: &str = r#"{"models":[{"slug":"gpt-6.3-astra","display_name":"GPT-6.3-Astra","visibility":"list","default_reasoning_level":"medium","supported_reasoning_levels":[{"effort":"low"},{"effort":"medium"},{"effort":"high"},{"effort":"xhigh"}]},{"slug":"gpt-6.2-sol","display_name":"GPT-6.2-Sol","visibility":"list","supported_reasoning_levels":[{"effort":"low"},{"effort":"medium"},{"effort":"high"}]}]}"#;

pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let state = &mut room.parts.clients;
    match what {
        // As the mould of Swift: not looked at yet.
        "accounts" if rest == "pending" => { state.accounts.clear(); state.missing.clear(); }
        "accounts" => {
            state.accounts = Client::ALL.into_iter().zip(["Disponible", "Disponible", "Sin instalar", "Sin instalar", "Revisar sesión", "Verificando sesión", "Disponible"]).map(|(c, w)| (c, w.to_owned())).collect();
            state.missing = [Client::Devin, Client::Cursor].into();
        }
        // One model of Codex with its levels, as its list would give them.
        "codex" => {
            let mut words = rest.split(' ');
            let Some(model) = words.next() else { return true };
            let levels: Vec<String> = words.map(|l| format!(r#"{{"effort":"{l}"}}"#)).collect();
            state.lists.codex = format!(r#"{{"models":[{{"slug":"{model}","display_name":"{model}","visibility":"list","supported_reasoning_levels":[{}]}}]}}"#, levels.join(","));
        }
        // Every family with a list of its own, or none.
        "lists" => {
            state.lists = Default::default();
            state.missing.clear();
            if rest != "none" {
                state.lists.codex = CODEX.into();
                state.lists.grok = "grok-4.7 grok-4.7-build-fast".into();
                // With what it lends from Anthropic, as `agy models` lists it.
                state.lists.antigravity = "gemini-4-neon-high\tGemini 4 Neon (High)\ngemini-4-neon-low\tGemini 4 Neon (Low)\ngemini-4-flash-high\tGemini 4 Flash (High)\nclaude-opus-5-5-low\tClaude Opus 5.5 (Low)\nclaude-opus-5-5-medium\tClaude Opus 5.5 (Medium)\nclaude-opus-5-5-high\tClaude Opus 5.5 (High)\nclaude-sonnet-5-5-low\tClaude Sonnet 5.5 (Low)\nclaude-sonnet-5-5-medium\tClaude Sonnet 5.5 (Medium)\nclaude-sonnet-5-5-high\tClaude Sonnet 5.5 (High)".into();
                state.lists.devin = r#"{"families":[{"family_label":"Adaptive","variants":[{"model_uid":"adaptive","label":"Adaptive"}]},{"family_label":"SWE-2.1","variants":[{"model_uid":"swe-2-1-medium","label":"SWE-2.1 Medium"},{"model_uid":"swe-2-1-low","label":"SWE-2.1 Low"},{"model_uid":"swe-2-1-high","label":"SWE-2.1 High"},{"model_uid":"swe-2-1-xhigh","label":"SWE-2.1 XHigh"},{"model_uid":"swe-2-1-max","label":"SWE-2.1 Max"}]},{"family_label":"SWE-2 Flash","variants":[{"model_uid":"swe-2-flash-medium","label":"SWE-2 Flash Medium"},{"model_uid":"swe-2-flash-high","label":"SWE-2 Flash High"},{"model_uid":"swe-2-flash-max","label":"SWE-2 Flash Max"}]}]}"#.into();
                state.lists.opencode = "opencode/deepseek-v4.1-flash-free opencode/mimo-v3-free".into();
            }
        }
        "skills" => {
            let one = |name: &str, scope: &str| bruh_core::skills::Skill { name: name.into(), path: format!("/ejemplo/{name}/SKILL.md"), enabled: true, scope: scope.into(), ..Default::default() };
            let what = |name: &str, about: &str| bruh_core::skills::Skill { about: about.into(), ..one(name, "external") };
            room.desk.know_skills(if rest == "none" { vec![] } else { vec![one("imagegen", "system"), one("openai-docs", "system"), one("revisar", "external"), one("skill-creator", "system"), one("github:yeet", "user"), what("earshot", "Make sounds whenever a product needs a sound"), what("ffmpeg-skill", "Edit video and audio with local FFmpeg")] });
        }
        "queue" => if let Some(chat) = room.chat.clone() { room.desk.hold(&chat, rest); }
        // What is on its way into the task, as the model has not read it yet.
        "adding" => if let Some(chat) = room.chat.clone() { room.desk.adding(&chat, rest); }
        "fresh" => super::fresh::pretend(room, rest),
        "missing" => state.missing = Client::ALL.into_iter().filter(|c| rest.split(' ').any(|w| w == c.command())).collect(),
        "level" if rest == "warn" => state.warning = true,
        "level" if rest == "full" => { room.body.prefs.set("fullKnown", true); room.choose_access(bruh_core::model::Access::Full, cx); }
        "level" if rest == "plan" => { let level = room.level(); room.plan_first(true, level, cx); }
        "level" => { let level = match rest { "ask" => bruh_core::model::Access::Ask, _ => bruh_core::model::Access::Auto }; room.choose_access(level, cx); }
        "engine" => {
            let mut words = rest.split(' ');
            let Some(client) = words.next().and_then(|w| Client::ALL.into_iter().find(|c| c.command() == w)) else { room.set(cx, |e, _, _| *e = Engine::default()); return true };
            let engine = Engine::new(client, words.next().unwrap_or(""), words.next().unwrap_or(""));
            room.set(cx, |e, _, _| *e = engine.clone());
        }
        _ => return false,
    }
    let _ = window;
    super::tell_desk(room);
    cx.notify();
    true
}
