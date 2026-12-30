//! Technical spans in the current dictation hypothesis. All offsets refer to the unmodified input.
use std::collections::HashMap;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    pub range: Range<usize>,
    pub text: String,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    File,
    Symbol,
    Parameter,
    Value,
    Command,
}

struct Token {
    word: String,
    range: Range<usize>,
}

fn fold(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{301}' | '\u{308}'))
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            _ => c,
        })
        .collect()
}

fn tokens(raw: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = raw.char_indices().peekable();
    while let Some((start, mut prev)) = chars.next() {
        if prev.is_whitespace() && prev != '\n' && prev != '\r' {
            continue;
        }
        if prev.is_alphanumeric() {
            while let Some(&(_, c)) = chars.peek() {
                if !c.is_alphanumeric() && !matches!(c, '\u{301}' | '\u{308}') {
                    break;
                }
                if prev.is_ascii_digit() && c.is_alphabetic() {
                    break;
                }
                // Split both readFile and HTTPServer into the same words a speaker would use.
                if c.is_uppercase()
                    && (prev.is_lowercase() || (prev.is_uppercase() && chars.clone().nth(1).is_some_and(|(_, next)| next.is_lowercase())))
                {
                    break;
                }
                prev = c;
                chars.next();
            }
        }
        let end = chars.peek().map_or(raw.len(), |&(i, _)| i);
        out.push(Token { word: fold(&raw[start..end]), range: start..end });
    }
    out
}

fn word(t: &[Token], i: usize) -> &str {
    t.get(i).map_or("", |t| &t.word)
}

// A token boundary inside a written identifier or path is not a word boundary.
fn inside_name(t: &[Token], i: usize) -> bool {
    if i == 0 || i >= t.len() || t[i - 1].range.end != t[i].range.start {
        return false;
    }
    let left = word(t, i - 1);
    let right = word(t, i);
    let joins = |s: &str| s == "_" || s == "/" || s.chars().next().is_some_and(char::is_alphanumeric);
    let digit = |s: &str| s.as_bytes().first().is_some_and(u8::is_ascii_digit);
    (left == "," && digit(right) && i >= 2 && t[i - 2].range.end == t[i - 1].range.start && digit(word(t, i - 2)))
        || (joins(left) && joins(right))
        || (matches!(left, "." | "-") && i >= 2 && t[i - 2].range.end == t[i - 1].range.start && joins(word(t, i - 2)))
        || (matches!(right, "." | "-") && t.get(i + 1).is_some_and(|next| next.range.start == t[i].range.end && joins(&next.word)))
}

fn equals(t: &[Token], i: usize) -> Option<usize> {
    match word(t, i) {
        "=" | "equals" => Some(i + 1),
        "equal" if word(t, i + 1) == "to" => Some(i + 2),
        "igual" if word(t, i + 1) == "a" => Some(i + 2),
        "igual" => Some(i + 1),
        _ => None,
    }
}

fn small(w: &str) -> Option<u32> {
    Some(match w {
        "cero" | "zero" => 0,
        "un" | "uno" | "una" | "one" => 1,
        "dos" | "two" => 2,
        "tres" | "three" => 3,
        "cuatro" | "four" => 4,
        "cinco" | "five" => 5,
        "seis" | "six" => 6,
        "siete" | "seven" => 7,
        "ocho" | "eight" => 8,
        "nueve" | "nine" => 9,
        "diez" | "ten" => 10,
        "once" | "eleven" => 11,
        "doce" | "twelve" => 12,
        "trece" | "thirteen" => 13,
        "catorce" | "fourteen" => 14,
        "quince" | "fifteen" => 15,
        "dieciseis" | "sixteen" => 16,
        "diecisiete" | "seventeen" => 17,
        "dieciocho" | "eighteen" => 18,
        "diecinueve" | "nineteen" => 19,
        "veinte" | "twenty" => 20,
        "veintiun" | "veintiuno" | "veintiuna" => 21,
        "veintidos" => 22,
        "veintitres" => 23,
        "veinticuatro" => 24,
        "veinticinco" => 25,
        "veintiseis" => 26,
        "veintisiete" => 27,
        "veintiocho" => 28,
        "veintinueve" => 29,
        "treinta" | "thirty" => 30,
        "cuarenta" | "forty" => 40,
        "cincuenta" | "fifty" => 50,
        "sesenta" | "sixty" => 60,
        "setenta" | "seventy" => 70,
        "ochenta" | "eighty" => 80,
        "noventa" | "ninety" => 90,
        _ => return None,
    })
}

fn below_hundred(t: &[Token], i: usize) -> Option<(u32, usize)> {
    let w = word(t, i);
    let n = small(w)?;
    if n >= 20 && n % 10 == 0 {
        let j = match word(t, i + 1) {
            "y" => i + 2,
            "-" if w.ends_with("ty") => i + 2,
            _ if w.ends_with("ty") => i + 1,
            _ => return Some((n, i + 1)),
        };
        if let Some(d @ 1..=9) = small(word(t, j)) {
            return Some((n + d, j + 1));
        }
    }
    Some((n, i + 1))
}

fn group(t: &[Token], i: usize) -> Option<(u32, usize)> {
    let w = word(t, i);
    let (hundreds, end) = match w {
        "cien" => return Some((100, i + 1)),
        "ciento" => (100, i + 1),
        "doscientos" => (200, i + 1),
        "trescientos" => (300, i + 1),
        "cuatrocientos" => (400, i + 1),
        "quinientos" => (500, i + 1),
        "seiscientos" => (600, i + 1),
        "setecientos" => (700, i + 1),
        "ochocientos" => (800, i + 1),
        "novecientos" => (900, i + 1),
        _ if word(t, i + 1) == "hundred" => (small(w).filter(|v| (1..=9).contains(v))? * 100, i + 2),
        _ => return below_hundred(t, i),
    };
    let j = end + usize::from(word(t, end) == "and");
    Some(below_hundred(t, j).map_or((hundreds, end), |(n, k)| (hundreds + n, k)))
}

fn integer(t: &[Token], i: usize) -> Option<(String, usize)> {
    let w = word(t, i);
    let (n, end) = if !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit()) {
        if !matches!(word(t, i + 1), "mil" | "thousand") {
            return Some((w.to_owned(), i + 1));
        }
        (w.parse::<u32>().ok().filter(|n| *n < 1000)?, i + 1)
    } else if w == "mil" {
        (1, i)
    } else {
        group(t, i)?
    };
    if matches!(word(t, end), "mil" | "thousand") {
        let tail_start = end + 1 + usize::from(word(t, end + 1) == "and");
        let (tail, k) = group(t, tail_start).unwrap_or((0, end + 1));
        Some(((n * 1000 + tail).to_string(), k))
    } else {
        Some((n.to_string(), end))
    }
}

fn unit(w: &str) -> Option<&'static str> {
    Some(match w {
        "ms" | "milisegundo" | "milisegundos" | "millisecond" | "milliseconds" => "ms",
        "segundo" | "segundos" | "second" | "seconds" => "s",
        "hz" | "hercios" | "hertz" => "Hz",
        _ => return None,
    })
}

fn scale(w: &str) -> bool {
    matches!(w, "mil" | "thousand" | "hundred" | "millon" | "millones" | "million" | "millions" | "billion" | "billon" | "billones")
}

fn value(t: &[Token], i: usize) -> Option<(String, usize, bool)> {
    if i > 0 && scale(word(t, i - 1)) {
        return None;
    }
    let negative = matches!(word(t, i), "menos" | "minus" | "-");
    let (mut text, mut end) = integer(t, i + usize::from(negative))?;
    if negative {
        text.insert(0, '-');
    }
    if matches!(word(t, end), "punto" | "point" | "coma" | "." | ",") {
        let literal = matches!(word(t, end), "." | ",");
        let glued = t.get(end + 1).is_some_and(|next| t[end - 1].range.end == t[end].range.start && t[end].range.end == next.range.start);
        if (!literal || glued)
            && let Some((fraction, k)) = integer(t, end + 1)
        {
            // Without a locale a comma followed by three digits could be a grouping separator.
            if word(t, end) == "," && fraction.len() == 3 {
                return None;
            }
            text.push('.');
            text.push_str(&fraction);
            end = k;
            while let Some(n @ 0..=9) = small(word(t, end))
                && !matches!(word(t, end), "un" | "una")
            {
                text.push(char::from(b'0' + n as u8));
                end += 1;
            }
        }
    }
    if scale(word(t, end)) {
        return None;
    }
    let suffix = unit(word(t, end));
    if let Some(u) = suffix {
        text.push(' ');
        text.push_str(u);
        end += 1;
    }
    Some((text, end, suffix.is_some()))
}

// These are pronunciations of individual components. A correction must still resolve to a real name.
fn pronounced(w: &str) -> &str {
    match w {
        "vois" | "bois" => "voice",
        "miter" => "meter",
        "reit" => "rate",
        "ad" => "add",
        _ => w,
    }
}

fn ext_letter(w: &str) -> Option<char> {
    Some(match w {
        "c" | "ce" | "see" => 'c',
        "d" | "de" | "dee" => 'd',
        "h" | "hache" | "aitch" => 'h',
        "l" | "ele" | "el" => 'l',
        "m" | "eme" | "em" => 'm',
        "n" | "ene" | "en" => 'n',
        "o" | "oh" => 'o',
        "p" | "pe" | "pee" => 'p',
        "y" | "ye" | "why" => 'y',
        "r" | "erre" | "ar" => 'r',
        "s" | "ese" | "ess" => 's',
        "t" | "te" | "tee" => 't',
        "x" | "equis" | "ex" => 'x',
        "j" | "jota" | "jay" => 'j',
        _ => return None,
    })
}

fn component<'a>(t: &'a [Token], i: usize, after_dot: bool, spelled: &'a mut String) -> Option<(&'a str, usize)> {
    let w = word(t, i);
    if after_dot {
        let mut end = i;
        let mut matched = None;
        while end < i + 4
            && let Some(c) = ext_letter(word(t, end))
        {
            spelled.push(c);
            end += 1;
            if matches!(spelled.as_str(), "rs" | "ts" | "tsx" | "js" | "jsx" | "css" | "md" | "py" | "html" | "json") {
                matched = Some(end);
            }
        }
        if let Some(end) = matched {
            return Some((&spelled[..end - i], end));
        }
    }
    match w {
        "punto" | "dot" | "." => Some((".", i + 1)),
        "guion" if word(t, i + 1) == "bajo" => Some(("_", i + 2)),
        "under" if word(t, i + 1) == "score" => Some(("_", i + 2)),
        "underscore" | "_" => Some(("_", i + 1)),
        "guion" | "dash" | "hyphen" | "-" => Some(("-", i + 1)),
        _ if !w.is_empty() && w.chars().all(char::is_alphanumeric) => Some((w, i + 1)),
        _ => None,
    }
}

type Entry<'a> = (&'a str, Kind);
struct Names<'a> {
    // Collisions between e.g. readFile and read_file are ambiguous in speech.
    forms: HashMap<String, Option<Entry<'a>>>,
    literal: HashMap<&'a str, Option<Entry<'a>>>,
    depth: usize,
}

fn insert<'a, K: std::hash::Hash + Eq>(map: &mut HashMap<K, Option<Entry<'a>>>, key: K, entry: Entry<'a>) {
    map.entry(key)
        .and_modify(|old| {
            if *old != Some(entry) {
                *old = None;
            }
        })
        .or_insert(Some(entry));
}

impl<'a> Names<'a> {
    fn new(names: &'a [(String, Kind)]) -> Self {
        let mut lex = Self { forms: HashMap::new(), literal: HashMap::new(), depth: 0 };
        for (name, kind) in names {
            if name.is_empty() || name.len() > 255 || !name.chars().all(|c| c.is_alphanumeric() || "._-".contains(c)) {
                continue;
            }
            let parts = tokens(name);
            let entry = (name.as_str(), *kind);
            insert(&mut lex.literal, name, entry);
            lex.depth = lex.depth.max(parts.len());
            insert(&mut lex.forms, parts.iter().map(|t| t.word.as_str()).collect::<Vec<_>>().join(" "), entry);
            if name.contains('_') {
                insert(&mut lex.forms, parts.iter().filter(|t| t.word != "_").map(|t| t.word.as_str()).collect::<Vec<_>>().join(" "), entry);
            }
        }
        lex
    }

    fn resolve(&self, raw: &str, t: &[Token], i: usize, argument: bool) -> Option<(Entry<'a>, usize)> {
        let cue = argument
            || i.checked_sub(1).is_some_and(|j| {
                matches!(
                    word(t, j),
                    "funcion"
                        | "function"
                        | "metodo"
                        | "method"
                        | "parametro"
                        | "parameter"
                        | "variable"
                        | "archivo"
                        | "file"
                        | "llama"
                        | "call"
                        | "prueba"
                        | "test"
                        | "usa"
                        | "use"
                        | "abre"
                        | "open"
                )
            });
        let (mut key, mut sound) = (String::new(), String::new());
        let mut best = None;
        let mut j = i;
        let mut structured = false;
        let mut after_dot = false;
        for _ in 0..self.depth {
            let mut spelled = String::new();
            let Some((part, end)) = component(t, j, after_dot, &mut spelled) else { break };
            after_dot = part == ".";
            structured |= matches!(part, "." | "_" | "-");
            if !key.is_empty() {
                key.push(' ');
                sound.push(' ');
            }
            key.push_str(part);
            sound.push_str(pronounced(part));
            j = end;
            let source = &raw[t[i].range.start..t[j - 1].range.end];
            let entry = self.literal.get(source).or_else(|| self.forms.get(&key)).or_else(|| self.forms.get(&sound));
            if let Some(Some(&(name, kind))) = entry.map(Option::as_ref) {
                let literal = name == source && (name.len() > 2 || t.len() == 1);
                if !inside_name(t, j) && (literal || structured || cue || equals(t, j).is_some()) {
                    best = Some(((name, kind), j));
                }
            }
        }
        best
    }
}

fn flag(t: &[Token], i: usize) -> Option<(&'static str, usize)> {
    let (long, j) = match (word(t, i), word(t, i + 1)) {
        ("doble", "guion") | ("double", "dash" | "hyphen") | ("-", "-") => (true, i + 2),
        ("guion" | "dash" | "hyphen" | "-", _) => (false, i + 1),
        _ => return None,
    };
    let f = match (long, word(t, j)) {
        (true, "lib") => "--lib",
        (true, "release") => "--release",
        (true, "workspace") => "--workspace",
        (true, "package") => "--package",
        (false, "p" | "pe" | "pee") => "-p",
        (false, "q" | "cu" | "cue") => "-q",
        _ => return None,
    };
    Some((f, j + 1))
}

fn command(raw: &str, t: &[Token], i: usize, names: &Names<'_>) -> Option<(String, usize)> {
    let tool = word(t, i);
    let sub = word(t, i + 1);
    if t.get(i + 1).is_none_or(|sub| sub.range.start == t[i].range.end) {
        return None;
    }
    let recognized = match tool {
        "cargo" => matches!(sub, "test" | "check" | "build" | "clippy" | "fmt" | "run" | "bench"),
        "npm" => matches!(sub, "test" | "install"),
        "git" => matches!(sub, "status" | "diff" | "log"),
        _ => false,
    };
    if !recognized {
        return None;
    }
    let mut text = format!("{tool} {sub}");
    let mut end = i + 2;
    while tool == "cargo"
        && let Some((f, j)) = flag(t, end)
    {
        let package = matches!(f, "-p" | "--package");
        let argument = if package {
            let Some(((name, _), k)) = names.resolve(raw, t, j, true) else { break };
            end = k;
            Some(name)
        } else {
            end = j;
            None
        };
        text.push(' ');
        text.push_str(f);
        if let Some(name) = argument {
            text.push(' ');
            text.push_str(name);
        }
    }
    Some((text, end))
}

fn span(t: &[Token], i: usize, end: usize, text: String, kind: Kind) -> Term {
    Term { range: t[i].range.start..t[end - 1].range.end, text, kind }
}

/// Recompute on each partial transcript. A longer hypothesis can extend an earlier span.
pub fn terms(raw: &str, names: &[(String, Kind)]) -> Vec<Term> {
    let t = tokens(raw);
    let names = Names::new(names);
    let mut out = Vec::new();
    let mut i = 0;
    while i < t.len() {
        if inside_name(&t, i) {
            i += 1;
            continue;
        }
        if let Some((text, end)) = command(raw, &t, i, &names)
            && !inside_name(&t, end)
        {
            out.push(span(&t, i, end, text, Kind::Command));
            i = end;
        } else if let Some(((name, kind), end)) = names.resolve(raw, &t, i, false) {
            if kind == Kind::Parameter
                && let Some(j) = equals(&t, end)
                && let Some((v, k, _)) = value(&t, j)
                && !inside_name(&t, k)
            {
                out.push(span(&t, i, k, format!("{name} = {v}"), kind));
                i = k;
            } else {
                out.push(span(&t, i, end, name.to_owned(), kind));
                i = end;
            }
        } else if let Some((v, end, has_unit)) = value(&t, i) {
            // A trailing unit can apply to both ends of a spoken range.
            let range = i > 0
                && matches!(word(&t, i - 1), "de" | "desde" | "from")
                && matches!(word(&t, end), "a" | "hasta" | "to")
                && value(&t, end + 1).is_some_and(|(_, _, unit)| unit);
            // «Un segundo intento» and similar ordinal phrases are common outside assignments.
            let ordinal = matches!(word(&t, i), "un" | "a") && matches!(word(&t, i + 1), "segundo" | "second");
            if ((has_unit && !ordinal) || range) && !inside_name(&t, end) {
                out.push(span(&t, i, end, v, Kind::Value));
                i = end;
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Vec<(String, Kind)> {
        use Kind::*;
        [
            ("voice.rs", File),
            ("meter.rs", File),
            ("finish", Symbol),
            ("add_at", Symbol),
            ("rate", Parameter),
            ("ending", Parameter),
            ("bruh_voice", Symbol),
        ]
        .map(|(s, k)| (s.into(), k))
        .into()
    }

    fn check(raw: &str, names: &[(String, Kind)], expected: &[(&str, &str, Kind)]) {
        let spans = terms(raw, names);
        assert!(spans.windows(2).all(|s| s[0].range.end <= s[1].range.start));
        let actual: Vec<_> = spans.iter().map(|s| (&raw[s.range.clone()], s.text.as_str(), s.kind)).collect();
        assert_eq!(actual, expected, "{raw}");
    }

    #[test]
    fn spanish_dictation() {
        use Kind::*;
        check(
            "🎙️ En vois punto erre ese baja la espera de finish de novecientos a seiscientos milisegundos",
            &names(),
            &[
                ("vois punto erre ese", "voice.rs", File),
                ("finish", "finish", Symbol),
                ("novecientos", "900", Value),
                ("seiscientos milisegundos", "600 ms", Value),
            ],
        );
        check(
            "En míter punto erre ese prueba ad guion bajo at con réit igual a cuarenta y ocho mil y énding igual a uno punto cinco",
            &names(),
            &[
                ("míter punto erre ese", "meter.rs", File),
                ("ad guion bajo at", "add_at", Symbol),
                ("réit igual a cuarenta y ocho mil", "rate = 48000", Parameter),
                ("énding igual a uno punto cinco", "ending = 1.5", Parameter),
            ],
        );
    }

    #[test]
    fn cargo_arguments_form_one_span() {
        for command in [
            "cargo test guion pe bruh guion bajo vois doble guion lib",
            "cargo test -p bruh_voice --lib",
            "cargo test dash pee bruh underscore voice double dash lib",
        ] {
            check(&format!("ejecuta {command}, por favor"), &names(), &[(command, "cargo test -p bruh_voice --lib", Kind::Command)]);
        }
        check("cargo test -p desconocido y luego termina", &names(), &[("cargo test", "cargo test", Kind::Command)]);
    }

    #[test]
    fn spelled_extensions_stop_at_the_next_word() {
        use Kind::*;
        let names = ["main.py", "home.html", "main.css", "api.ts", "info.json"].map(|s| (s.into(), File));
        check(
            "main punto pe ye en home punto hache te eme ele y main punto ce ese ese de api punto te ese en info punto jota ese o ene",
            &names,
            &[
                ("main punto pe ye", "main.py", File),
                ("home punto hache te eme ele", "home.html", File),
                ("main punto ce ese ese", "main.css", File),
                ("api punto te ese", "api.ts", File),
                ("info punto jota ese o ene", "info.json", File),
            ],
        );
    }

    #[test]
    fn typed_and_spoken_names_share_the_project_spelling() {
        use Kind::*;
        let names =
            [("readHTTPFile".into(), Symbol), ("sync_worker.ts".into(), File), ("UserView.tsx".into(), File), ("step_count".into(), Parameter)];
        check(
            "call read http file in user view dot tee ess ex, open sync worker punto te ese",
            &names,
            &[
                ("read http file", "readHTTPFile", Symbol),
                ("user view dot tee ess ex", "UserView.tsx", File),
                ("sync worker punto te ese", "sync_worker.ts", File),
            ],
        );
        check(
            "readHTTPFile, UserView.tsx. step_count=2.05",
            &names,
            &[("readHTTPFile", "readHTTPFile", Symbol), ("UserView.tsx", "UserView.tsx", File), ("step_count=2.05", "step_count = 2.05", Parameter)],
        );
        check(
            "step count equals forty-eight thousand and then speak",
            &names,
            &[("step count equals forty-eight thousand", "step_count = 48000", Parameter)],
        );
    }

    #[test]
    fn numeric_grammar_stops_at_a_conjunction_or_punctuation() {
        use Kind::*;
        check(
            "rate equal to minus two hundred and five point zero six and ending = 0",
            &names(),
            &[("rate equal to minus two hundred and five point zero six", "rate = -205.06", Parameter), ("ending = 0", "ending = 0", Parameter)],
        );
        check(
            "de veintidós a mil cuatrocientos treinta y tres milisegundos.",
            &[],
            &[("veintidós", "22", Value), ("mil cuatrocientos treinta y tres milisegundos", "1433 ms", Value)],
        );
        check("ending equals one thousand and five", &names(), &[("ending equals one thousand and five", "ending = 1005", Parameter)]);
        check("rate=20ms", &names(), &[("rate=20ms", "rate = 20 ms", Parameter)]);
        check("rate igual a cinco millones", &names(), &[("rate", "rate", Parameter)]);
        check("rate = 1,000ms", &names(), &[("rate", "rate", Parameter)]);
        check("rate = 1,000", &names(), &[("rate", "rate", Parameter)]);
        check("rate igual a ocho, cinco días después", &names(), &[("rate igual a ocho", "rate = 8", Parameter)]);
    }

    #[test]
    fn partial_hypotheses_can_extend_a_term() {
        use Kind::*;
        check("en mi\u{301}ter punto erre", &names(), &[]);
        check("en mi\u{301}ter punto erre ese", &names(), &[("mi\u{301}ter punto erre ese", "meter.rs", File)]);
        check("rate igual a", &names(), &[("rate", "rate", Parameter)]);
        check("rate igual a dos", &names(), &[("rate igual a dos", "rate = 2", Parameter)]);
    }

    #[test]
    fn everyday_speech_and_ambiguous_or_embedded_names() {
        let names = [
            ("read_file".into(), Kind::Symbol),
            ("readFile".into(), Kind::Symbol),
            ("rate".into(), Kind::Parameter),
            ("a".into(), Kind::Symbol),
            ("voice.rs".into(), Kind::File),
        ];
        for raw in [
            "🙂 Voy a llevar dos o tres cosas de uno a cinco.",
            "we agreed to read file names",
            "call read file",
            "en vois punto te ese",
            "mirate",
            "lo dejó en un segundo plano",
            "cargoTest",
            "réit de sol",
            "rateLimit, max_rate, max-rate, voice.rsx y voice.rs.bak",
            "lee vois, punto erre ese",
        ] {
            check(raw, &names, &[]);
        }
        check("call read_file", &names, &[("read_file", "read_file", Kind::Symbol)]);
        check("readFile", &names, &[("readFile", "readFile", Kind::Symbol)]);
    }
}
