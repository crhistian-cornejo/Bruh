//! Names that speech recognition does not know or writes as something else.
use fancy_regex::{Regex, RegexBuilder};
use std::collections::HashSet;
use std::sync::LazyLock;

#[rustfmt::skip]
pub const NAMES: [&str; 53] = [
    "Bruh", "Claude", "Claude Code", "Claude Desktop", "Claude Opus", "Claude Sonnet", "Claude Haiku", "Claude Fable", "Anthropic", "ChatGPT", "Codex", "OpenAI", "GPT", "Sora",
    "Gemini", "Gemini Neon", "Gemini Hydrogen", "Gemini Carbon", "Gemini Argon", "Antigravity", "DeepMind", "NotebookLM", "Grok", "Cursor", "Devin", "OpenCode", "Copilot",
    "Perplexity", "Llama", "DeepSeek", "Qwen", "Kimi", "Mistral", "MCP", "prompt", "tokens",
    "GitHub", "Xcode", "Swift", "TypeScript", "Python", "Figma", "Notion", "Ableton Live", "Spotify", "YouTube", "Finder", "Safari", "Chrome", "Terminal", "Midjourney", "ElevenLabs", "Phonic",
];

/// For the services, which take whole phrases of up to fifty letters.
pub fn boosted(extra: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let all = NAMES.iter().map(|name| name.to_string()).chain(extra.iter().cloned());
    all.filter(|name| !name.is_empty() && name.chars().count() <= 50 && seen.insert(name.to_lowercase())).take(90).collect()
}

#[rustfmt::skip]
static RULES: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    [
        // «Cloud» is nearly always Claude here, except in the names of real clouds.
        (r"(?<!google )(?<!adobe )(?<!creative )(?<!oracle )(?<!alibaba )(?<!sound )(?<!the )(?<![\w.\-/@])(?:cloud|clod|claud|clou|klaud|klod|clauds|cloude)(?![\w\-/@]|\.\w)(?! (?:storage|run|functions|computing|drive|sql|shell|console|platform|native))", "Claude"),
        (r"\bclaude (?:code|coud|cod|kod)\b", "Claude Code"),
        (r"\bclaude (?:desktop|des top|destop|escritorio)\b", "Claude Desktop"),
        (r"\b(?:chat ?g\.? ?p\.? ?t\.?|chat ?gpt|chat ?yi ?pi ?ti|chat ?ge ?pe ?te|chad ?gpt|chatgept)(?![\w])", "ChatGPT"),
        (r"\b(?:c[óo]dex|kodex|code x|codec's|coudex)\b", "Codex"),
        (r"\b(?:antropic|anthropic|antr[óo]pik|entropic)\b", "Anthropic"),
        (r"\b(?:gemini|yemini|y[ée]minai|geminai|jeminai|jemini)\b", "Gemini"),
        (r"\bgemini (?:hydrogen|hidrogen|jaidroyen|haidroyen|hidr[óo]geno)\b", "Gemini Hydrogen"),
        (r"\bgemini (?:neon|ne[óo]n|nion)\b", "Gemini Neon"),
        (r"\bgemini (?:carbon|carb[óo]n)\b", "Gemini Carbon"),
        (r"\bgemini (?:argon|arg[óo]n)\b", "Gemini Argon"),
        (r"\bclaude (?:opus|opos)\b", "Claude Opus"),
        (r"\bclaude (?:sonnet|sonet|soneto)\b", "Claude Sonnet"),
        (r"\bclaude (?:haiku|jaiku|haicu)\b", "Claude Haiku"),
        (r"\b(?:open ai|openai|open ei ai)\b", "OpenAI"),
        (r"\b(?:git ?hub|guit ?jab|git ?jab)\b(?![./])", "GitHub"),
        (r"\b(?:anti ?gravity|antigraviti)\b", "Antigravity"),
    ].map(|(rule, name)| (RegexBuilder::new(rule).case_insensitive(true).build().expect("rule"), name)).into()
});

/// Only for what was spoken. What is typed stays as it is.
pub fn fix(text: &str) -> String {
    RULES.iter().fold(text.to_owned(), |text, (rule, name)| rule.replace_all(&text, *name).into_owned())
}

pub const HINT: &str = "Al transcribir voz, «cloud» casi siempre es Claude, la IA de Anthropic. Otros nombres que usa: Claude Code, Claude Desktop, Codex, ChatGPT, Gemini (Neon, Hydrogen, Carbon, Argon), Antigravity, Cursor, Grok y Devin.";

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_said_one_way_and_written_another() {
        for (heard, meant) in [
            ("abre cloud desktop", "abre Claude Desktop"),
            ("pregúntale a Cloud.", "pregúntale a Claude."),
            ("usa cloud code y códex", "usa Claude Code y Codex"),
            ("abre chat gpt", "abre ChatGPT"),
            ("con gemini hidrógeno", "con Gemini Hydrogen"),
        ] {
            assert_eq!(fix(heard), meant);
        }
        for same in
            ["abre Google Cloud", "mis fotos de iCloud", "cloudflare", "soundcloud", "entra a cloud.google.com", "cloud storage", "Claude Code"]
        {
            assert_eq!(fix(same), same);
        }
    }
    #[test]
    fn the_services_get_each_name_once() {
        let names = boosted(&["Claude".into(), "Otro".into(), "x".repeat(51)]);
        assert!(
            names.iter().filter(|n| *n == "Claude").count() == 1 && names.contains(&"Otro".into()) && names.iter().all(|n| n.chars().count() <= 50)
        );
    }
}
