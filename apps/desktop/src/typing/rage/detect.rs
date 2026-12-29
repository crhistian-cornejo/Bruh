//! Which words set one off, and only while they are typed.
use super::*;

/// Returns `true` only when `new_text` resulted from typing 1–2 characters right at `cursor`
/// (rejecting pastes, draft restores, chat switches, and deletions).
pub fn typed_insertion(prev: &str, new_text: &str, cursor: usize) -> bool {
    if cursor == 0 || cursor > new_text.len() || !new_text.is_char_boundary(cursor) {
        return false;
    }
    if new_text.len() <= prev.len() {
        return false;
    }
    let tail_len = new_text.len() - cursor;
    if prev.len() < tail_len || !prev.is_char_boundary(prev.len() - tail_len) {
        return false;
    }
    let prev_head_len = prev.len() - tail_len;
    if prev[prev_head_len..] != new_text[cursor..] {
        return false;
    }
    // Find where the common prefix ends (handles dead-key replacement like `'` + `a` -> `á` as well).
    let shared_prefix = prev[..prev_head_len]
        .bytes()
        .zip(new_text[..cursor].bytes())
        .take_while(|(a, b)| a == b)
        .count();
    let mut prefix_start = shared_prefix;
    while prefix_start > 0 && !new_text.is_char_boundary(prefix_start) {
        prefix_start -= 1;
    }
    let inserted = &new_text[prefix_start..cursor];
    let count = inserted.chars().count();
    (1..=2).contains(&count) && !inserted.contains('\n')
}

/// Level 2 — Rage fuerte (ES LatAm + España + EN), longest phrases first.
pub(super) const FURY_PHRASES: &[&str] = &[
    // Español
    "puta madre",
    "maldita sea",
    "me cago en",
    "la cagaste",
    "gilipollas",
    "de mierda",
    "porqueria",
    "chingada",
    "no mames",
    "no jodas",
    "pelotudo",
    "pelotuda",
    "estupido",
    "estupida",
    "la puta",
    "cagaste",
    "imbecil",
    "pendejo",
    "pendeja",
    "cabrona",
    "huevona",
    "mierda",
    "carajo",
    "jodete",
    "hostia",
    "idiota",
    "inutil",
    "basura",
    "boludo",
    "boluda",
    "cabron",
    "huevon",
    "joder",
    "ostia",
    "verga",
    "weona",
    "coño",
    "weon",
    // English
    "bullshit",
    "goddamn",
    "fucking",
    "garbage",
    "useless",
    "stupid",
    "idiot",
    "trash",
    "fuck",
    "shit",
    "damn",
    "crap",
    "stfu",
    "wtf",
];

/// Level 1 — Frustración (ES + EN), longest phrases first.
pub(super) const WARM_PHRASES: &[&str] = &[
    // Español
    "no me entiendes",
    "no entiendes",
    "arreglalo ya",
    "arregla esto",
    "no funciona",
    "no inventes",
    "sigue igual",
    "lo rompiste",
    "ni siquiera",
    "te dije que",
    "ya te dije",
    "sigue roto",
    "hazlo bien",
    "sigue mal",
    "otra vez",
    "no sirve",
    "basta ya",
    "en serio",
    "deja de",
    // English
    "are you kidding",
    "still broken",
    "doesn't work",
    "doesnt work",
    "listen to me",
    "not working",
    "why did you",
    "do it right",
    "stop doing",
    "i told you",
    "seriously",
    "you broke",
    "fix this",
];

/// Level 1 words that wait for a following delimiter so prefixes like "against" never false-trigger.
pub(super) const WARM_DELIMITED: &[&str] = &["again"];

/// Cocina (EN + ES) — warm right-to-left orange sweep + single steam wisp, longest phrases first.
pub(super) const COOK_PHRASES: &[&str] = &[
    // Español
    "ponte a cocinar",
    "dejalo cocinar",
    "cocina fuerte",
    "cocina esto",
    "megacocina",
    "a cocinar",
    "cocinemos",
    "cocinalo",
    "cocinala",
    // English
    "let him cook",
    "let it cook",
    "let's cook",
    "ultracook",
    "supercook",
    "mega cook",
    "cook this",
    "lets cook",
    "megacook",
    "cook it",
];

/// Enjambre (EN + ES) — 7 cursors surrounding and clicking the phrase, longest phrases first.
pub(super) const SWARM_PHRASES: &[&str] = &[
    // Español
    "lanzar enjambre",
    "modo enjambre",
    "en enjambre",
    "enjambrealo",
    "en manada",
    "enjambre",
    // English
    "swarm this",
    "swarm mode",
    "swarm them",
    "swarm it",
];

/// Zerg (EN + ES) — 4 purple zerglings scurrying over and under the phrase, longest phrases first.
pub(super) const ZERG_PHRASES: &[&str] = &[
    // Español
    "ataque zerg",
    "horda zerg",
    "plaga zerg",
    "modo zerg",
    "zerguealo",
    "a lo zerg",
    "en horda",
    // English
    "zerg rush",
    "zerg this",
    "zerg them",
    "zerglings",
    "zergling",
    "zerg it",
];

/// Técnicas — words of the trade, whole and once finished. None that is also said in ordinary Spanish or English (`main`, `test`,
/// `null`), or half of what one writes would move.
pub(super) const DECODE_WORDS: &[&str] = &[
    // Bruh
    "bruh",
    // Git
    "git", "github", "gitlab", "push", "pull", "commit", "commits", "merge", "rebase", "checkout", "worktree", "stash", "fork",
    "diff", "cherry-pick", "hotfix",
    // Code
    "unwrap", "async", "await", "mutex", "struct", "enum", "regex", "refactor", "debug", "deploy", "parser", "linter", "runtime",
    "segfault", "webhook", "endpoint", "backend", "frontend", "middleware", "payload", "localhost", "shader", "kernel",
    // Tools and languages
    "rust", "cargo", "clippy", "gpui", "wgsl", "wasm", "python", "javascript", "typescript", "docker", "kubernetes", "linux",
    "npm", "sudo", "grep", "curl", "ssh", "api", "sdk", "cli", "json", "yaml", "toml", "html", "css", "sql",
];

/// Technical acronyms & keywords ignored by the ALL CAPS detector.
pub(super) const TECH_ACRONYMS: &[&str] = &[
    "HTML", "JSON", "HTTP", "HTTPS", "GPUI", "RUST", "UUID", "RGBA", "HSLA", "WASM", "SIMD",
    "LLVM", "CUDA", "WGSL", "POSIX", "ASCII", "CORS", "GRPC", "YAML", "TOML", "AUTH", "TODO",
    "FIXME", "NOTE", "WARN", "INFO", "DEBUG", "TRACE", "ERROR", "FATAL", "CRASH", "FAIL", "KILL",
    "NULL", "NONE", "TRUE", "FALSE", "SELF", "IMPL", "ENUM", "TYPE", "CONST", "STATIC", "ASYNC",
    "AWAIT", "MATCH", "WHERE", "RETURN", "PUBLIC", "EXPORT", "IMPORT", "SELECT", "FROM", "JOIN",
    "DROP", "TABLE", "INDEX", "INSERT", "UPDATE", "DELETE", "CREATE", "ALTER", "GROUP", "ORDER",
    "LIMIT", "METAL", "SWIFT", "MACOS", "LINUX", "WINDOWS", "CLAUDE", "CODEX", "GEMINI", "GROK",
    "OPENAI", "LOCAL", "HOST", "PORT", "PATH", "FILE", "DATA", "TEST", "PROD", "MAIN", "HEAD",
    "DIFF", "PUSH", "PULL", "MERGE", "FETCH", "CLONE", "BUILD", "CARGO", "CRATE", "FLOAT",
    "POINT", "PIXEL", "COLOR", "STYLE", "STATE", "EVENT", "VALUE", "TOKEN", "PARSE", "REGEX",
];

/// Detect a rage-prompting trigger ending right at `cursor`.
pub fn detect(text: &str, cursor: usize) -> Option<Match> {
    if cursor == 0 || cursor > text.len() || !text.is_char_boundary(cursor) {
        return None;
    }
    let prefix = &text[..cursor];
    let (norm, starts, ends) = normalize_with_map(prefix);

    // 1. Level 2 phrases (highest priority).
    if let Some(range) = match_phrase_list(&norm, &starts, &ends, FURY_PHRASES) {
        return Some(Match { range, level: Level::Fury });
    }
    // 2. Playful command cues (Cook, Swarm, Zerg — instant on last letter).
    if let Some(range) = match_phrase_list(&norm, &starts, &ends, COOK_PHRASES) {
        return Some(Match { range, level: Level::Cook });
    }
    if let Some(range) = match_phrase_list(&norm, &starts, &ends, SWARM_PHRASES) {
        return Some(Match { range, level: Level::Swarm });
    }
    if let Some(range) = match_phrase_list(&norm, &starts, &ends, ZERG_PHRASES) {
        return Some(Match { range, level: Level::Zerg });
    }
    // 3. Level 2 structural ALL CAPS (triggered when finishing 2+ uppercase words with a delimiter).
    if let Some(range) = match_all_caps(prefix) {
        return Some(Match { range, level: Level::Fury });
    }
    // 4. Level 1 phrases (instant on last letter).
    if let Some(range) = match_phrase_list(&norm, &starts, &ends, WARM_PHRASES) {
        return Some(Match { range, level: Level::Warm });
    }
    // 5. Level 1 delimited words (e.g. "again " so "against" never fires).
    if let Some(range) = match_delimited_list(&norm, &starts, &ends, WARM_DELIMITED) {
        return Some(Match { range, level: Level::Warm });
    }
    // 6. Level 1 punctuation bursts ("???", "!!!", "?!", "!?").
    if let Some(range) = match_punctuation(prefix) {
        return Some(Match { range, level: Level::Warm });
    }
    // 7. Technical words, once finished: "git " so that "github" is not half of it. Not in a path, a mention nor a command.
    if let Some(range) = match_delimited_list(&norm, &starts, &ends, DECODE_WORDS)
        && !prefix[..range.start].ends_with(['/', '\\', '.', '-', '_', '@', '#', '$'])
    {
        return Some(Match { range, level: Level::Decode });
    }
    None
}

pub(super) fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '\''
}

pub(super) fn is_delimiter(c: char) -> bool {
    c.is_whitespace() || matches!(c, '!' | '?' | '.' | ',' | ';' | ':')
}

/// Normalize accents/case while keeping `ñ` distinct from `n` (so "cono" never matches "coño"),
/// returning a byte-level mapping back to exact UTF-8 boundaries in `src`.
pub(super) fn normalize_with_map(src: &str) -> (String, Vec<usize>, Vec<usize>) {
    let mut norm = String::with_capacity(src.len());
    let mut starts = Vec::with_capacity(src.len());
    let mut ends = Vec::with_capacity(src.len());

    let mut push_mapped = |c: char, orig_start: usize, orig_end: usize| {
        let mut buf = [0u8; 4];
        let s = c.encode_utf8(&mut buf);
        for _ in s.bytes() {
            starts.push(orig_start);
            ends.push(orig_end);
        }
        norm.push_str(s);
    };

    for (orig_start, ch) in src.char_indices() {
        let orig_end = orig_start + ch.len_utf8();
        let folded = match ch {
            'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => Some('a'),
            'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => Some('e'),
            'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => Some('i'),
            'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => Some('o'),
            'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => Some('u'),
            'ñ' | 'Ñ' => Some('ñ'),
            'ç' | 'Ç' => Some('c'),
            '’' | '‘' => Some('\''),
            _ => None,
        };
        if let Some(c) = folded {
            push_mapped(c, orig_start, orig_end);
        } else if ch.is_ascii() {
            push_mapped(ch.to_ascii_lowercase(), orig_start, orig_end);
        } else {
            for lc in ch.to_lowercase() {
                push_mapped(lc, orig_start, orig_end);
            }
        }
    }
    (norm, starts, ends)
}

pub(super) fn match_phrase_list(
    norm: &str,
    starts: &[usize],
    ends: &[usize],
    phrases: &[&str],
) -> Option<Range<usize>> {
    for &phrase in phrases {
        if let Some(head) = norm.strip_suffix(phrase) {
            let boundary_ok = head.chars().next_back().is_none_or(|c| !is_word_char(c));
            if boundary_ok {
                let ns = head.len();
                let ne = norm.len();
                return Some(starts[ns]..ends[ne - 1]);
            }
        }
    }
    None
}

pub(super) fn match_delimited_list(
    norm: &str,
    starts: &[usize],
    ends: &[usize],
    words: &[&str],
) -> Option<Range<usize>> {
    let last = norm.chars().next_back()?;
    if !is_delimiter(last) {
        return None;
    }
    let trimmed = &norm[..norm.len() - last.len_utf8()];
    for &word in words {
        if let Some(head) = trimmed.strip_suffix(word) {
            let boundary_ok = head.chars().next_back().is_none_or(|c| !is_word_char(c));
            if boundary_ok {
                let ns = head.len();
                let ne = trimmed.len();
                return Some(starts[ns]..ends[ne - 1]);
            }
        }
    }
    None
}

/// Detect 2+ consecutive ALL-CAPS words ending right before a typed delimiter (space/punctuation).
pub(super) fn match_all_caps(prefix: &str) -> Option<Range<usize>> {
    let last = prefix.chars().next_back()?;
    if !is_delimiter(last) {
        return None;
    }
    let body = &prefix[..prefix.len() - last.len_utf8()];
    if body.is_empty() {
        return None;
    }

    // Walk backwards collecting consecutive uppercase-only alphabetic words separated by single spaces.
    let mut words: Vec<(usize, usize, usize)> = vec![]; // (start, end, char_count)
    let mut end = body.len();
    loop {
        let slice = &body[..end];
        let start = slice
            .char_indices()
            .rev()
            .take_while(|&(_, c)| !c.is_whitespace())
            .last()
            .map(|(i, _)| i)?;
        let word = &body[start..end];
        if !is_caps_rage_word(word) {
            break;
        }
        words.push((start, end, word.chars().count()));
        if start == 0 {
            break;
        }
        // Must be separated by a single space from the previous word.
        let before = &body[..start];
        if !before.ends_with(' ') {
            break;
        }
        end = start - 1;
        if end == 0 || body[..end].ends_with(char::is_whitespace) {
            break;
        }
    }

    if words.len() < 2 {
        return None;
    }
    let long_words = words.iter().filter(|w| w.2 >= 4).count();
    let total_letters: usize = words.iter().map(|w| w.2).sum();
    let qualifies = long_words >= 2 || (words.len() >= 3 && long_words >= 1 && total_letters >= 7);
    if !qualifies {
        return None;
    }
    let range_start = words.last()?.0;
    let range_end = words.first()?.1;
    Some(range_start..range_end)
}

pub(super) fn is_caps_rage_word(word: &str) -> bool {
    let count = word.chars().count();
    if count < 2 {
        return false;
    }
    if !word.chars().all(|c| c.is_alphabetic() && c.is_uppercase()) {
        return false;
    }
    !TECH_ACRONYMS.contains(&word)
}

/// Detect punctuation bursts right as they cross the threshold: `???`, `!!!`, `?!`, `!?`.
pub(super) fn match_punctuation(prefix: &str) -> Option<Range<usize>> {
    let last = prefix.chars().next_back()?;
    if last != '?' && last != '!' {
        return None;
    }
    let run_start = prefix
        .char_indices()
        .rev()
        .take_while(|&(_, c)| c == '?' || c == '!')
        .last()
        .map(|(i, _)| i)?;
    let run = &prefix[run_start..];
    let len = run.len(); // '?' and '!' are 1 byte each.
    let mixed_just_formed = len == 2 && (run == "?!" || run == "!?");
    let triple_just_formed = len == 3 && (run == "???" || run == "!!!");
    (mixed_just_formed || triple_just_formed).then_some(run_start..prefix.len())
}
