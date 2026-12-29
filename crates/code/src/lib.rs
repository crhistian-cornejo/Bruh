//! The colours of code: which language a file is, its words and the tone of each stretch. The window of the computer and the
//! phone both paint with this, so the same line looks the same on the two.
use std::{collections::HashMap, ops::Range, path::Path, sync::{LazyLock, Mutex}};
use regex::Regex;

mod lex;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone { Comment, Str, Keyword, Number, Type, Call, Attribute, Added, Removed, Hunk }
/// The colour of a tone, as 0xRRGGBB, by night and by day. None is the soft ink of whoever paints: a comment.
pub fn hex(tone: Tone, dark: bool) -> Option<u32> {
    let pick = |n: u32, d: u32| Some(if dark { n } else { d });
    match tone {
        Tone::Comment => None,
        Tone::Str | Tone::Added => pick(0x30d158, 0x28cd41),
        Tone::Keyword => pick(0xff375f, 0xff2d55),
        Tone::Number => pick(0xff9f0a, 0xff9500),
        Tone::Type => pick(0x40c8e0, 0x59adc4),
        Tone::Call => pick(0x5e5ce6, 0x5856d6),
        Tone::Attribute => pick(0xac8e68, 0xa2845e),
        Tone::Removed => pick(0xff453a, 0xff3b30),
        Tone::Hunk => pick(0xbf5af2, 0xaf52de),
    }
}

const NAMES: &str = "makefile=makefile dockerfile=dockerfile gemfile=ruby rakefile=ruby podfile=ruby package.swift=swift .gitignore=shell .zshrc=shell .bashrc=shell .env=shell";
const EXTENSIONS: &str = "swift=swift m=objc mm=objc h=c c=c cc=cpp cpp=cpp cxx=cpp hpp=cpp hh=cpp js=javascript mjs=javascript cjs=javascript jsx=javascript ts=typescript mts=typescript cts=typescript tsx=typescript py=python pyi=python rb=ruby go=go rs=rust java=java kt=kotlin kts=kotlin scala=scala cs=csharp fs=fsharp php=php lua=lua r=r dart=dart ex=elixir exs=elixir erl=erlang hs=haskell clj=clojure zig=zig nim=nim sh=shell bash=shell zsh=shell fish=shell ps1=powershell bat=batch cmd=batch command=shell html=html htm=html xhtml=html vue=html svelte=html xml=xml plist=xml svg=xml xib=xml storyboard=xml css=css scss=css sass=css less=css json=json jsonc=json json5=json geojson=json ipynb=json yaml=yaml yml=yaml toml=toml ini=toml cfg=toml conf=toml properties=toml sql=sql graphql=graphql gql=graphql metal=cpp glsl=cpp frag=cpp vert=cpp wgsl=rust proto=c gradle=kotlin cmake=makefile mk=makefile diff=diff patch=diff log=log entitlements=xml strings=c pbxproj=c tf=toml nix=nix";
const ALIASES: &str = "js=javascript jsx=javascript node=javascript ts=typescript tsx=typescript py=python python3=python rb=ruby rs=rust golang=go sh=shell bash=shell zsh=shell console=shell terminal=shell h=c md=markdown mdx=markdown htm=html jsonl=json zsh=shell yml=yaml c++=cpp cxx=cpp objective-c=objc objectivec=objc cs=csharp c#=csharp kt=kotlin htm=html vue=html svelte=html svg=xml plist=xml scss=css less=css jsonc=json json5=json patch=diff docker=dockerfile make=makefile ps=powershell ps1=powershell metal=cpp glsl=cpp";
fn look_up(table: &'static str, key: &str) -> Option<&'static str> { table.split(' ').filter_map(|p| p.split_once('=')).find(|p| p.0 == key).map(|p| p.1) }
/// The language of a file worth reading as code.
pub fn language(path: &Path) -> Option<&'static str> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    look_up(NAMES, &name).or_else(|| look_up(EXTENSIONS, &path.extension()?.to_string_lossy().to_lowercase()))
}
const COMMON: &str = "if else for while do return break continue switch case default true false null";
/// The keywords of each language, and whether the common ones count too.
fn words(language: &str) -> Option<(bool, &'static str)> {
    Some(match language {
        "swift" => (true, "func let var class struct enum extension protocol import public private fileprivate internal open static final override mutating init deinit self Self super nil guard defer throw throws rethrows try catch async await actor some any in where is as inout typealias associatedtype subscript lazy weak unowned willSet didSet get set repeat fallthrough nonisolated isolated consuming borrowing sending macro"),
        "javascript" => (true, "function const let var class extends new this super import export from as async await yield try catch finally throw typeof instanceof in of delete void undefined static get set"),
        "typescript" => (true, "function const let var class extends implements interface type enum namespace declare abstract readonly public private protected new this super import export from as async await yield try catch finally throw typeof instanceof keyof in of satisfies undefined never unknown any void static get set override is infer asserts"),
        "python" => (false, "if elif else for while return break continue pass def class lambda import from as with try except finally raise yield async await global nonlocal assert del in is not and or None True False self match case"),
        "ruby" => (true, "when next def end class module begin rescue ensure raise yield unless until elsif then require require_relative attr_accessor attr_reader self nil and or not do"),
        "go" => (true, "func var const type struct interface map chan package import go defer select range fallthrough goto nil iota"),
        "rust" => (true, "in fn let mut const static struct enum trait impl pub crate mod use self Self super as where match loop move ref dyn unsafe async await type Some None Ok Err"),
        "c" => (true, "int char float double long short unsigned signed void struct union enum typedef static extern const volatile sizeof goto auto register inline restrict bool NULL include define ifdef ifndef endif pragma"),
        "cpp" => (true, "int char float double long short unsigned signed void bool auto struct class union enum typedef static extern const constexpr volatile sizeof template typename namespace using public private protected virtual override new delete this nullptr include define try catch throw final noexcept friend mutable operator explicit kernel vertex fragment device constant thread"),
        "objc" => (true, "int char float double long void struct enum typedef static const self super nil YES NO id instancetype interface implementation end property synthesize import"),
        "java" => (true, "class interface enum extends implements new this super import package public private protected static final abstract void int long double float boolean char byte short try catch finally throw throws var record instanceof synchronized transient volatile sealed permits yield"),
        "kotlin" => (true, "fun val var class object interface enum data sealed open override import package public private internal protected this super null when is in as try catch finally throw suspend companion"),
        "csharp" => (true, "class struct interface enum namespace using public private protected internal static readonly const void int string bool var new this base async await try catch finally throw get set override virtual abstract sealed partial foreach in is as record"),
        "php" => (true, "function class public private protected static new echo return use namespace require include foreach as array fn match interface trait extends implements final abstract const throw try catch"),
        "shell" => (false, "if then else elif fi for while until do done case esac in function return local export source alias echo exit set unset readonly shift"),
        "powershell" => (false, "if else elseif foreach for while function param return try catch finally throw"),
        "lua" => (false, "if then else elseif end for while do repeat until function local return break nil true false and or not in"),
        "dart" => (true, "class final const var void import library extends implements new this super async await try catch throw"),
        "elixir" => (false, "def defp defmodule do end if else case cond with fn true false nil import alias use"),
        "haskell" => (false, "module where import data type newtype class instance let in case of if then else do deriving"),
        "scala" => (true, "def val var class object trait extends with import new this match"),
        "zig" => (true, "fn const var pub struct enum union try catch defer comptime"),
        "graphql" => (false, "query mutation subscription fragment on type input enum schema"),
        "makefile" => (false, "ifeq ifneq ifdef ifndef else endif include define endef export"),
        _ => return None,
    })
}
const TYPED: [&str; 14] = ["swift", "typescript", "rust", "go", "java", "kotlin", "csharp", "cpp", "c", "objc", "dart", "scala", "zig", "haskell"];

fn regex(pattern: &str) -> Regex {
    static MADE: LazyLock<Mutex<HashMap<String, Regex>>> = LazyLock::new(Default::default);
    MADE.lock().unwrap().entry(pattern.to_owned()).or_insert_with(|| Regex::new(pattern).expect("pattern")).clone()
}

/// What a capital letter does not give away.
fn types(language: &str) -> Option<&'static str> {
    Some(match language {
        "rust" => r"\b(?:u8|u16|u32|u64|u128|usize|i8|i16|i32|i64|i128|isize|f32|f64|bool|char|str)\b",
        "typescript" => r"\b(?:string|number|boolean|object|symbol|bigint)\b",
        "go" => r"\b(?:int|int8|int16|int32|int64|uint|uint8|uint16|uint32|uint64|float32|float64|string|bool|byte|rune|error|any)\b",
        _ => return None,
    })
}
const NUMBERS: &str = r"\b(?:0[xX][0-9a-fA-F_]+|0[bB][01_]+|0[oO][0-7_]+|\d[\d_']*(?:\.\d+)?(?:[eE][+-]?\d+)?)(?:_?(?:u8|u16|u32|u64|usize|i8|i16|i32|i64|isize|f32|f64)|[fFLlunUmd]{1,3})?\b";

/// Lays the word rules over what is left of the code.
fn rules(plain: &str, language: &str, paint: &mut [Option<Tone>]) {
    let mut run = |pattern: &str, tone: Tone, keep: &dyn Fn(&str, Range<usize>) -> bool| {
        let rule = regex(pattern);
        let mut from = 0;
        while let Some(m) = rule.find_at(plain, from) {
            // A match refused by its neighbours must not eat the ones inside it, as with a lookbehind.
            if keep(plain, m.range()) { paint[m.range()].fill(Some(tone)); from = m.end().max(m.start() + 1); } else { from = m.start() + 1; }
            while from < plain.len() && !plain.is_char_boundary(from) { from += 1; }
            if from >= plain.len() { break; }
        }
    };
    let any: &dyn Fn(&str, Range<usize>) -> bool = &|_, _| true;
    let after = |t: &str, r: &Range<usize>| t[r.end..].trim_start().chars().next();
    let literals = r"\b(?:true|false|null)\b";
    let declared: &dyn Fn(&str, Range<usize>) -> bool = &|t, r| {
        let before = t[..r.start].trim_end_matches([' ', '\t']);
        // A key of YAML may open an entry of a list.
        let before = before.strip_suffix('-').map_or(before, |b| b.trim_end_matches([' ', '\t']));
        after(t, &r) == Some(':') && (before.is_empty() || before.ends_with(['\n', '{', ';', ',']))
    };
    match language {
        "json" => { run(NUMBERS, Tone::Number, any); run(literals, Tone::Keyword, any); }
        "css" => {
            run(r"(?m)^[^\n{}]+\{", Tone::Keyword, any);
            run(r"#[0-9a-fA-F]{3,8}\b|\b\d+(?:\.\d+)?(?:px|em|rem|%|ms|s|vh|vw|deg|fr|pt|ch)?", Tone::Number, any);
            run(r"[\w-]+", Tone::Type, declared);
            run(r"@[\w-]+", Tone::Attribute, any);
        }
        "yaml" => { run(NUMBERS, Tone::Number, any); run(literals, Tone::Keyword, any); run(r"[\w.-]+", Tone::Type, declared); }
        "toml" => { run(NUMBERS, Tone::Number, any); run(literals, Tone::Keyword, any); run(r"[A-Za-z_][\w.-]*", Tone::Type, &|t, r| after(t, &r) == Some('=')); run(r"(?m)^[ \t]*\[\[?[^\]\n]*\]\]?", Tone::Keyword, any); }
        "markdown" => {
            run(r"(?m)^[ \t]*(?:[-*+]|\d{1,3}\.) ", Tone::Number, any);
            run(r"\*\*[^*\n]+\*\*", Tone::Attribute, any);
            run(r"!?\[[^\]\n]*\]\([^)\n]*\)", Tone::Type, any);
            run(r"(?m)^>[^\n]*", Tone::Comment, any);
            run(r"(?m)^ {0,3}#{1,6} [^\n]*", Tone::Keyword, any);
            run(r"`[^`\n]+`|(?ms)^```.*?(?:^```|\z)", Tone::Str, any);
        }
        _ => {
            run(NUMBERS, Tone::Number, any);
            if TYPED.contains(&language) { run(r"\b[A-Z][A-Za-z0-9_]*\b", Tone::Type, any); }
            if let Some(own) = types(language) { run(own, Tone::Type, any); }
            run(r"\b[a-z_][A-Za-z0-9_]*\b", Tone::Call, &|t, r| after(t, &r) == Some('('));
            if language == "sql" { run(r"(?i)\b(?:select|from|where|and|or|not|insert|into|values|update|set|delete|create|table|index|view|drop|alter|join|left|right|inner|outer|on|group|by|order|having|limit|offset|as|distinct|null|is|in|like|union|all|primary|key|foreign|references|default|exists|case|when|then|else|end|with|returning|asc|desc|between|unique|check|constraint|begin|commit|if)\b", Tone::Keyword, any); }
            else if language == "dockerfile" { run(r"(?m)^\s*(?:FROM|RUN|CMD|COPY|ADD|ENV|ARG|WORKDIR|EXPOSE|ENTRYPOINT|USER|LABEL|VOLUME)\b", Tone::Keyword, any); }
            else {
                let (common, own) = words(language).or_else(|| words("javascript")).unwrap();
                let all = if common { format!("{COMMON} {own}") } else { own.to_owned() };
                // Not the name of a field: `x.default`, `thread.type`.
                run(&format!(r"\b(?:{})\b", all.split(' ').collect::<Vec<_>>().join("|")), Tone::Keyword, &|t, r| !t[..r.start].ends_with('.') || t[..r.start].ends_with(".."));
            }
            run(r"@[A-Za-z_][\w.]*|#(?:if|else|elseif|endif|available|selector|Preview|warning|error)\b", Tone::Attribute, &|t, r| !t[r.clone()].starts_with('@') || !t[..r.start].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.'));
            match language {
                "rust" => { run(r"#!?\[[^\]\n]*\]", Tone::Attribute, any); run(r"\b[a-z_]\w*!", Tone::Call, &|t, r| !t[r.end..].starts_with('=')); }
                "c" | "cpp" | "objc" | "csharp" => run(r"(?m)^[ \t]*#[ \t]*[a-z]+", Tone::Attribute, any),
                "shell" | "php" | "powershell" => run(r"\$\{?[A-Za-z_0-9@#?*]\w*\}?", Tone::Type, any),
                _ => {}
            }
        }
    }
}

/// The colour of each stretch of the text; past `limit` it stays plain.
pub fn ink(text: &str, language: &str, limit: usize) -> Vec<(Range<usize>, Tone)> {
    let lower = language.to_lowercase();
    let language = look_up(ALIASES, &lower).unwrap_or(&lower);
    if ["", "text", "txt", "plaintext", "output", "log"].contains(&language) || text.len() >= limit { return vec![]; }
    let paint = paint(text, language);
    let mut out: Vec<(Range<usize>, Tone)> = vec![];
    for (i, tone) in paint.into_iter().enumerate() {
        let Some(tone) = tone else { continue };
        match out.last_mut() { Some((r, t)) if r.end == i && *t == tone => r.end = i + 1, _ => out.push((i..i + 1, tone)) }
    }
    out
}
fn paint(text: &str, language: &str) -> Vec<Option<Tone>> {
    let mut lex = lex::Lex::new(text, language);
    match language {
        "diff" => {
            for line in text.split_inclusive('\n') {
                let from = line.as_ptr() as usize - text.as_ptr() as usize;
                let tone = match line.as_bytes().first() { Some(b'+') => Tone::Added, Some(b'-') => Tone::Removed, _ if line.starts_with("@@") => Tone::Hunk, _ => continue };
                lex.paint[from..from + line.trim_end_matches(['\n', '\r']).len()].fill(Some(tone));
            }
        }
        "markdown" => rules(text, language, &mut lex.paint),
        // Outside its tags a page is text: an apostrophe there opens nothing.
        "html" | "xml" => {
            let mut i = 0;
            while let Some(at) = text[i..].find('<').map(|n| i + n) {
                let rest = &text[at..];
                if rest.starts_with("<!--") { i = rest.find("-->").map_or(text.len(), |n| at + n + 3); lex.paint[at..i].fill(Some(Tone::Comment)); continue; }
                if !rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || "/!?".contains(c)) { i = at + 1; continue; }
                let (to, open) = lex.tag(at, false);
                i = to.max(at + 1);
                // What a page carries inside these two is another language.
                let inner = rest[1..].split(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or_default().to_ascii_lowercase();
                let other = match inner.as_str() { "script" => "javascript", "style" => "css", _ => continue };
                if !open || language != "html" { continue; }
                // Lowering ASCII alone keeps every byte where it was.
                let end = text[i..].to_ascii_lowercase().find(&format!("</{inner}")).map_or(text.len(), |n| i + n);
                lex.paint[i..end].copy_from_slice(&paint(&text[i..end], other));
                i = end;
            }
        }
        _ => {
            lex.code(0, false);
            rules(&String::from_utf8_lossy(&lex.plain), language, &mut lex.paint);
            // A string before a colon is the name of a field.
            if ["json", "yaml", "toml"].contains(&language) {
                for r in &lex.strings { if text[r.end..].trim_start().starts_with(':') { lex.paint[r.clone()].fill(Some(Tone::Type)); } }
            }
        }
    }
    lex.paint
}

/// The language of a file for colouring: the one it is known by, or else its ending in small letters.
pub fn of_path(path: &Path) -> String {
    language(path).map_or_else(|| path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default(), str::to_owned)
}

/// The colours of one column of a diff, row by row. Each run between two gaps is read whole, so that a comment or a string
/// of several lines keeps its colour on all of them. A row is `None` at a gap and `Some(None)` with nothing on this side.
pub fn column<'a>(rows: impl IntoIterator<Item = Option<Option<&'a str>>>, language: &str) -> Vec<Vec<(Range<usize>, Tone)>> {
    let mut out = vec![];
    let (mut text, mut run) = (String::new(), Vec::<(usize, Range<usize>)>::new());
    // One gap more than there are, to close the last run.
    for row in rows.into_iter().map(Some).chain([None]) {
        if let Some(line) = row { out.push(vec![]); if let Some(line) = line { if let Some(line) = line { let from = text.len(); text.push_str(line); run.push((out.len() - 1, from..text.len())); text.push('\n'); } continue; } }
        let spans = ink(&text, language, 400_000);
        let mut first = 0;
        for (row, at) in run.drain(..) {
            while first < spans.len() && spans[first].0.end <= at.start { first += 1; }
            out[row] = spans[first..].iter().take_while(|s| s.0.start < at.end).map(|(r, t)| (r.start.max(at.start) - at.start..r.end.min(at.end) - at.start, *t)).filter(|s| !s.0.is_empty()).collect();
        }
        text.clear();
    }
    out
}
