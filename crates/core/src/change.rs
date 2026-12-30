//! The code a step has in its hands, for it to be seen as it happens: the file it reads or changes, and the texts of the change while
//! they are being written. It lives as long as the turn and is never saved: what is kept of an edit is its count and its lines.
use crate::text;
use serde_json::Value;
use std::{collections::HashMap, ops::Range};

/// Past this many letters it is not shown as it happens.
const MOST: usize = 400_000;
/// Lines that did not change left around the ones that did, when a client gives the whole file.
const AROUND: usize = 1;
/// The most lines that are told before a place for it not to be mistaken for another.
const FAR: usize = 12;

/// One place of the file: what was there and what takes its place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Piece { pub old: String, pub new: String, /** All of what was there is known: until then `old` is only its beginning. */ pub known: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Hands { /** From which line, from 0, and how many when it says so. */ Reads { from: usize, lines: Option<usize> }, #[default] Edits, /** It gives the whole file, new or not. */ Writes }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Code { /** Whole. */ pub path: String, pub hands: Hands, pub pieces: Vec<Piece>, /** Nothing more of it is to come. */ pub over: bool, /** The other files that the same step changed. */ pub also: Vec<Code> }

const OLD: [&str; 5] = ["old_string", "oldString", "old_str", "TargetContent", "Target"];
const NEW: [&str; 5] = ["new_string", "newString", "new_str", "ReplacementContent", "Replacement"];
const WHOLE: [&str; 5] = ["content", "CodeContent", "contents", "file_text", "Content"];
const PATH: [&str; 7] = ["file_path", "filePath", "path", "target_file", "AbsolutePath", "TargetFile", "Path"];
fn first<'a>(input: &'a Value, all: &[&str]) -> Option<&'a str> { all.iter().find_map(|k| input[*k].as_str()) }

/// Whether a tool writes in files, and if it gives them whole.
fn hands(tool: &str) -> Option<Hands> {
    Some(match tool.to_lowercase().as_str() {
        "edit" | "multiedit" | "edit_file" | "search_replace" | "replace_file_content" | "multi_replace_file_content" => Hands::Edits,
        "write" | "write_to_file" | "write_file" => Hands::Writes,
        "read" | "view_file" | "read_file" => Hands::Reads { from: 0, lines: None },
        _ => return None,
    })
}
/// What a tool says of the code it touches, from all it was given.
pub fn given(tool: &str, input: &Value) -> Option<Code> {
    let hands = hands(tool)?;
    let path = first(input, &PATH).filter(|p| !p.is_empty())?.to_owned();
    let piece = |v: &Value| Some(Piece { old: first(v, &OLD).unwrap_or("").into(), new: first(v, &NEW)?.into(), known: true });
    let (hands, pieces) = match hands {
        Hands::Reads { .. } => {
            let n = |all: [&str; 3]| all.iter().find_map(|k| input[*k].as_u64()).map(|n| n as usize);
            let from = n(["offset", "StartLine", "start_line"]).unwrap_or(1).saturating_sub(1);
            (Hands::Reads { from, lines: n(["limit", "limit", "limit"]).or_else(|| Some(n(["EndLine", "end_line", "endLine"])?.saturating_sub(from))) }, vec![])
        }
        Hands::Writes => (Hands::Writes, first(input, &WHOLE).map(|new| Piece { old: String::new(), new: new.into(), known: true }).into_iter().collect()),
        Hands::Edits => {
            let many = input["edits"].as_array().or(input["ReplacementChunks"].as_array());
            (Hands::Edits, match many { Some(all) => all.iter().filter_map(piece).collect(), None => piece(input).into_iter().collect() })
        }
    };
    Code { path, hands, pieces, over: true, ..Code::default() }.fits()
}
impl Code {
    fn fits(self) -> Option<Code> { (self.pieces.iter().map(|p| p.old.len() + p.new.len()).sum::<usize>() <= MOST).then_some(self) }
    /// A path from the folder it works in.
    pub fn within(mut self, folder: &std::path::Path) -> Code { if std::path::Path::new(&self.path).is_relative() { self.path = folder.join(&self.path).to_string_lossy().into_owned(); } self.also = self.also.into_iter().map(|c| c.within(folder)).collect(); self }
    /// Whether it changes something, and does not only look.
    pub fn changes(&self) -> bool { !matches!(self.hands, Hands::Reads { .. }) }
    /// The lines that come and go, in all of its files.
    pub fn count(&self) -> (usize, usize) {
        let own = self.pieces.iter().map(|p| crate::clients::between(&p.old.lines().collect::<Vec<_>>(), &p.new.lines().collect::<Vec<_>>()));
        own.chain(self.also.iter().map(Code::count)).fold((0, 0), |a, c| (a.0 + c.0, a.1 + c.1))
    }
    /// The text of a file before and after, which may be all of it: only the places that changed are kept, with a line around each.
    pub fn between(path: &str, old: Option<&str>, new: &str) -> Option<Code> {
        let Some(old) = old.filter(|o| !o.is_empty()) else { return Code { path: path.into(), hands: Hands::Writes, pieces: vec![Piece { old: String::new(), new: new.into(), known: true }], over: true, ..Code::default() }.fits() };
        let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
        let places = places(&a, &b);
        let pieces = places.iter().enumerate().map(|(n, (x, y))| {
            // What is around it is of no other place: they are written one after the other.
            let (free, room) = (x.start - if n > 0 { places[n - 1].0.end } else { 0 }, places.get(n + 1).map_or(a.len(), |p| p.0.start) - x.end);
            let (mut up, down) = (AROUND.min(free), AROUND.min(room));
            // Alone, one line may be in many places of the file: it is told with the ones before it.
            if x.len() + up + down < 4 { up = (up + 2).min(free); }
            while up < free && up < FAR && a.windows(x.len() + up + down).filter(|w| *w == &a[x.start - up..x.end + down]).count() > 1 { up = (up + 2).min(free); }
            Piece { old: a[x.start - up..x.end + down].join("\n"), new: b[y.start - up..y.end + down].join("\n"), known: true }
        }).collect();
        Code { path: path.into(), hands: Hands::Edits, pieces, over: true, ..Code::default() }.fits()
    }
    /// The pieces of a patch, one for each of its hunks.
    pub fn patch(path: &str, diff: &str) -> Option<Code> {
        let mut pieces: Vec<(Vec<&str>, Vec<&str>)> = vec![];
        for line in diff.lines() {
            if line.starts_with("@@") { pieces.push(Default::default()); continue; }
            let Some((old, new)) = pieces.last_mut() else { continue };
            match line.as_bytes().first() {
                Some(b'-') => old.push(&line[1..]),
                Some(b'+') => new.push(&line[1..]),
                Some(b' ') => { old.push(&line[1..]); new.push(&line[1..]); }
                // An empty line may have lost its space on the way.
                None => { old.push(""); new.push(""); }
                _ => {}
            }
        }
        let pieces: Vec<Piece> = pieces.into_iter().map(|(old, new)| Piece { old: old.join("\n"), new: new.join("\n"), known: true }).collect();
        if pieces.is_empty() { return None; }
        Code { path: path.into(), hands: Hands::Edits, pieces, over: true, ..Code::default() }.fits()
    }
    /// One file of a change of Codex: whole when it comes or goes, and a patch when it changes.
    pub(crate) fn codex(change: &Value) -> Option<Code> {
        let (path, diff) = (text(change, "path"), text(change, "diff"));
        match text(&change["kind"], "type") {
            "add" => Code::between(path, None, diff),
            "delete" => Code { path: path.into(), hands: Hands::Edits, pieces: vec![Piece { old: diff.trim_end_matches('\n').into(), new: String::new(), known: true }], over: true, ..Code::default() }.fits(),
            _ => Code::patch(path, diff),
        }
    }
    /// The first file that a command of the terminal reads: many agents look at the code that way, and not with a tool of theirs.
    pub(crate) fn looked(command: &str) -> Option<Code> {
        let all = crate::clients::split(command)?;
        // Codex gives it inside of the shell that runs it.
        if let [words] = &all[..] && let [shell, flag, inner] = &words[..] && shell.text.ends_with("sh") && flag.text.starts_with('-') && flag.text.ends_with('c') { return Code::looked(&inner.text); }
        let mut at = std::path::PathBuf::new();
        all.iter().find_map(|words| {
            let (name, args) = (words[0].text.as_str(), &words[1..]);
            if name == "cd" { at.push(&args.first()?.text); return None; }
            let number = |t: &str| t.trim_start_matches(['-', 'n']).parse::<usize>().ok();
            let (from, lines, rest) = match name {
                "cat" | "nl" | "bat" => (0, None, args),
                "head" => match args { [flag, n, rest @ ..] if flag.text == "-n" => (0, number(&n.text), rest), [n, rest @ ..] if n.text.starts_with('-') => (0, number(&n.text), rest), rest => (0, Some(10), rest) },
                "sed" => {
                    let [flag, part, rest @ ..] = args else { return None };
                    let (a, b) = part.text.split(';').next()?.strip_suffix('p').filter(|_| flag.text == "-n")?.split_once(',')?;
                    let a = a.parse::<usize>().ok()?.max(1);
                    (a - 1, b.parse::<usize>().ok().map(|b| (b + 1).saturating_sub(a)), rest)
                }
                _ => return None,
            };
            let file = rest.iter().find(|a| !a.open && !a.text.starts_with(['-', '~']) && std::path::Path::new(&a.text).extension().is_some())?;
            Some(Code { path: at.join(&file.text).to_string_lossy().into_owned(), hands: Hands::Reads { from, lines }, over: true, ..Code::default() })
        })
    }
    /// The files that a client of ACP gives before and after.
    pub(crate) fn acp(content: &Value) -> Option<Code> {
        let all: Vec<Code> = content.as_array()?.iter().filter(|c| c["type"] == "diff").filter_map(|c| Code::between(text(c, "path"), c["oldText"].as_str(), text(c, "newText"))).collect();
        let mut one = all.first()?.clone();
        one.pieces.extend(all.into_iter().skip(1).filter(|c| c.path == one.path).flat_map(|c| c.pieces));
        one.fits()
    }
}

/// Where two texts differ, from the top: the lines of one that go and the ones of the other that take their place. What both have only
/// once and in the same order is what holds them together.
fn places(a: &[&str], b: &[&str]) -> Vec<(Range<usize>, Range<usize>)> {
    fn part(a: &[&str], b: &[&str], x: Range<usize>, y: Range<usize>, out: &mut Vec<(Range<usize>, Range<usize>)>) {
        let head = a[x.clone()].iter().zip(&b[y.clone()]).take_while(|(p, q)| p == q).count();
        let (x, y) = (x.start + head..x.end, y.start + head..y.end);
        let tail = a[x.clone()].iter().rev().zip(b[y.clone()].iter().rev()).take_while(|(p, q)| p == q).count();
        let (x, y) = (x.start..x.end - tail, y.start..y.end - tail);
        if x.is_empty() && y.is_empty() { return; }
        let mut once: HashMap<&str, [(usize, usize); 2]> = HashMap::new();
        for (side, (all, at)) in [(a, &x), (b, &y)].into_iter().enumerate() { for i in at.clone() { let o = &mut once.entry(all[i]).or_default()[side]; *o = (o.0 + 1, i); } }
        let mut held: Vec<(usize, usize)> = once.into_iter().filter(|(l, s)| !l.trim().is_empty() && s[0].0 == 1 && s[1].0 == 1).map(|(_, s)| (s[0].1, s[1].1)).collect();
        held.sort_unstable();
        // The longest run of them that is in order in both.
        let (mut ends, mut back) = (Vec::<usize>::new(), vec![None; held.len()]);
        for n in 0..held.len() {
            let at = ends.partition_point(|e| held[*e].1 < held[n].1);
            back[n] = at.checked_sub(1).map(|p| ends[p]);
            if at < ends.len() { ends[at] = n; } else { ends.push(n); }
        }
        let (mut run, mut n) = (vec![], ends.last().copied());
        while let Some(k) = n { run.push(held[k]); n = back[k]; }
        if run.is_empty() { return out.push((x, y)); }
        let (mut i, mut j) = (x.start, y.start);
        for (p, q) in run.into_iter().rev().chain([(x.end, y.end)]) { part(a, b, i..p, j..q, out); (i, j) = (p + 1, q + 1); }
    }
    let mut all = vec![];
    part(a, b, 0..a.len(), 0..b.len(), &mut all);
    // Two with hardly anything between them are one.
    let mut out: Vec<(Range<usize>, Range<usize>)> = vec![];
    for (x, y) in all { match out.last_mut() { Some(l) if x.start - l.0.end <= 2 * AROUND => (l.0.end, l.1.end) = (x.end, y.end), _ => out.push((x, y)) } }
    out
}

/// The steps of a turn that ended: their code is no longer in anyone's hands, so it does not stay in memory with the conversation.
pub(crate) fn put_down(mut steps: Vec<crate::model::Step>) -> Vec<crate::model::Step> { for s in &mut steps { s.code = None; } steps }

#[derive(Clone, Copy, PartialEq)]
enum At { /** Outside of any text. */ Out, Name, Said }
/// The input of a tool as the model writes it, in crumbs of JSON that begin and end anywhere.
pub(crate) struct Coming { pub id: String, pub tool: String, pub code: Code, /** How many braces are open. */ deep: usize, at: At, value: bool, name: String, /** What follows a backslash. */ sign: Option<String>, /** The first half of a letter told in two. */ half: Option<u16>, long: usize, /** How much of it was told, and when. */ pub told: Option<std::time::Instant>, /** Something new was heard since. */ pub news: bool }
impl Coming {
    /// Only of the tools that change code: the rest are told once they are whole.
    pub fn new(id: &str, tool: &str) -> Option<Coming> {
        let hands = hands(tool).filter(|h| !matches!(h, Hands::Reads { .. }))?;
        Some(Coming { id: id.into(), tool: tool.into(), code: Code { hands, ..Code::default() }, deep: 0, at: At::Out, value: false, name: String::new(), sign: None, half: None, long: 0, told: None, news: false })
    }
    /// Its file is known whole.
    pub fn ready(&self) -> bool { !self.code.path.is_empty() && !(self.at == At::Said && PATH.contains(&self.name.as_str())) }
    pub fn heard(&mut self, crumb: &str) { if self.long <= MOST { for c in crumb.chars() { self.letter(c); } } }
    fn letter(&mut self, c: char) {
        if self.at == At::Out {
            match c {
                '"' if self.value => { self.at = At::Said; self.begins(); }
                '"' => { self.at = At::Name; self.name.clear(); }
                ':' => self.value = true,
                '{' | '[' => (self.value, self.deep) = (false, self.deep + 1),
                // With the last one, all of it was said.
                '}' | ']' => { (self.value, self.deep) = (false, self.deep.saturating_sub(1)); if self.deep == 0 { (self.code.over, self.news) = (true, true); } }
                ',' => self.value = false,
                _ => {}
            }
            return;
        }
        if let Some(mut sign) = self.sign.take() {
            sign.push(c);
            let out = match sign.as_bytes()[0] {
                b'n' => '\n', b't' => '\t', b'r' => '\r', b'b' => '\u{8}', b'f' => '\u{c}',
                b'u' if sign.len() < 5 => { self.sign = Some(sign); return; }
                b'u' => {
                    let code = u16::from_str_radix(&sign[1..], 16).unwrap_or(0xfffd);
                    let pair: Vec<u16> = self.half.take().into_iter().chain([code]).collect();
                    if (0xd800..0xdc00).contains(&code) { self.half = Some(code); return; }
                    char::decode_utf16(pair).last().and_then(Result::ok).unwrap_or('\u{fffd}')
                }
                _ => c,
            };
            return self.push(out);
        }
        match c {
            '\\' => self.sign = Some(String::new()),
            '"' => { if self.at == At::Said { self.ends(); } self.at = At::Out; }
            _ => self.push(c),
        }
    }
    fn is(&self, all: &[&str]) -> bool { all.contains(&self.name.as_str()) }
    fn begins(&mut self) {
        self.news = true;
        let whole = self.is(&WHOLE) && self.code.hands == Hands::Writes;
        // It may say what it puts before what it takes away.
        let half = self.code.pieces.last().is_some_and(|p| !p.known && p.old.is_empty() && !p.new.is_empty());
        if whole || self.is(&OLD) && !half { self.code.pieces.push(Piece { known: whole, ..Piece::default() }); }
        else if self.is(&NEW) && self.code.pieces.last().is_none_or(|p| !p.new.is_empty()) { self.code.pieces.push(Piece::default()); }
    }
    fn ends(&mut self) { self.news = true; if self.is(&OLD) && let Some(p) = self.code.pieces.last_mut() { p.known = true; } }
    fn push(&mut self, c: char) {
        if self.at == At::Name { return self.name.push(c); }
        self.long += c.len_utf8();
        if self.is(&PATH) { self.code.path.push(c); return; }
        let (old, new) = (self.is(&OLD), self.is(&NEW) || self.is(&WHOLE) && self.code.hands == Hands::Writes);
        let Some(piece) = self.code.pieces.last_mut() else { return };
        if old { piece.old.push(c); self.news = true; } else if new { piece.new.push(c); self.news = true; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn piece(old: &str, new: &str) -> Piece { Piece { old: old.into(), new: new.into(), known: true } }

    #[test]
    fn what_comes_in_crumbs_is_what_came_whole() {
        let input = json!({"replace_all": false, "file_path": "/x/añ\"o.rs", "old_string": "let a = \"b\\n\";\n\tuno\u{1F600}", "new_string": "\\\\ {[,:]} «é»\n"});
        let said = input.to_string().replace('😀', "\\ud83d\\ude00");
        for step in [1, 3, 7, 500] {
            let mut c = Coming::new("1", "Edit").unwrap();
            let all: Vec<char> = said.chars().collect();
            let mut before = String::new();
            for crumb in all.chunks(step) {
                c.heard(&crumb.iter().collect::<String>());
                // What was there only grows, and nothing of a sign cut in two is ever seen.
                if let Some(p) = c.code.pieces.first() { assert!(p.old.starts_with(&before)); before = p.old.clone(); }
            }
            let whole = given("Edit", &input).unwrap();
            assert_eq!((c.code.path.as_str(), &c.code.pieces), (whole.path.as_str(), &whole.pieces), "{step}");
        }
    }
    #[test]
    fn it_is_known_what_is_still_to_come() {
        let mut c = Coming::new("1", "Edit").unwrap();
        c.heard(r#"{"file_path": "/x/a.r"#);
        assert!(!c.ready());
        c.heard(r#"s", "old_string": "uno\"#);
        assert!(c.ready() && c.code.pieces[0].old == "uno" && !c.code.pieces[0].known);
        c.heard(r#"ndos", "new_"#);
        assert!(c.code.pieces[0].known && c.code.pieces[0].old == "uno\ndos");
        c.heard(r#"string": "tres"#);
        assert_eq!(c.code.pieces, [piece("uno\ndos", "tres")]);
        assert!(Coming::new("1", "Read").is_none() && Coming::new("1", "Bash").is_none());
        // Several in one go.
        let mut c = Coming::new("1", "MultiEdit").unwrap();
        c.heard(r#"{"file_path":"/x/a","edits":[{"old_string":"a","new_string":"b"},{"old_string":"c","new_string":""}]}"#);
        assert_eq!(c.code.pieces, [piece("a", "b"), piece("c", "")]);
        let mut c = Coming::new("1", "Write").unwrap();
        c.heard(r#"{"file_path":"/x/a","content":"uno\n"#);
        assert_eq!((c.code.pieces.clone(), &c.code.hands, c.code.over), (vec![piece("", "uno\n")], &Hands::Writes, false));
        c.heard("{}\"}");
        assert!(c.code.over && c.code.pieces[0].new == "uno\n{}");
    }
    #[test]
    fn places_far_apart_are_told_apart() {
        let text = |swap: &[(usize, &str)]| (0..80).map(|n| swap.iter().find(|s| s.0 == n).map_or(if n % 4 == 3 { "}".into() } else { format!("a{n}") }, |s| s.1.to_owned())).collect::<Vec<_>>().join("\n");
        let (old, new) = (text(&[]), text(&[(10, "b\nc"), (12, "d"), (61, "")]));
        let code = Code::between("/x/a", Some(&old), &new).unwrap();
        // The two that are together are one, and each is found where it is.
        assert_eq!(code.pieces.len(), 2);
        let mut done = old.clone();
        for p in &code.pieces { assert_eq!(old.matches(&p.old).count(), 1, "{}", p.old); done = done.replacen(&p.old, &p.new, 1); }
        assert_eq!(done, new);
        // Whatever it is, writing its places one after the other leaves the new one.
        let mut seed = 5u32;
        let mut next = |most: u32| { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345); (seed >> 16) % most };
        for _ in 0..400 {
            let a: Vec<String> = (0..40).map(|n| if next(3) == 0 { "}".into() } else { format!("l{n}") }).collect();
            let mut b = a.clone();
            for _ in 0..next(5) { let at = next(b.len() as u32) as usize; match next(3) { 0 => { b.remove(at); } 1 => b.insert(at, format!("n{}", next(99))), _ => b[at] = "z".into() } }
            let (a, b): (Vec<&str>, Vec<&str>) = (a.iter().map(String::as_str).collect(), b.iter().map(String::as_str).collect());
            let (mut out, mut at): (Vec<&str>, usize) = (vec![], 0);
            for (x, y) in places(&a, &b) { out.extend(&a[at..x.start]); out.extend(&b[y]); at = x.end; }
            out.extend(&a[at..]);
            assert_eq!(out, b);
        }
    }
    #[test]
    fn a_file_read_with_the_terminal_is_read_too() {
        // Joined with the bar of the system, which on Windows is the other one.
        let read = |c: &str| Code::looked(c).map(|c| (c.path.replace('\\', "/"), c.hands));
        let of = |path: &str, from, lines| Some((path.to_owned(), Hands::Reads { from, lines }));
        assert_eq!(read("cat src/a.rs; cat b.css"), of("src/a.rs", 0, None));
        assert_eq!(read("rg -n x . | head -5 && cd src && nl -ba a.rs"), of("src/a.rs", 0, None));
        assert_eq!(read("/bin/zsh -lc \"git status; sed -n '20,60p;80,90p' /x/a.rs\""), of("/x/a.rs", 19, Some(41)));
        assert_eq!(read("head -n 30 a.rs"), of("a.rs", 0, Some(30)));
        assert_eq!(read("head -30 a.rs"), of("a.rs", 0, Some(30)));
        for none in ["", "cargo test", "cat *.rs", "cat > a.rs", "rg x a.rs | head -5", "sed -i s/a/b/ a.rs", "python3 - <<'E'\nopen('a.rs')\nE"] { assert_eq!(read(none), None, "{none}"); }
    }
    #[test]
    fn each_client_gives_it_its_own_way() {
        let gemini = given("multi_replace_file_content", &json!({"TargetFile": "/x/a", "ReplacementChunks": [{"TargetContent": "a", "ReplacementContent": "b"}]})).unwrap();
        assert_eq!((gemini.path.as_str(), gemini.pieces), ("/x/a", vec![piece("a", "b")]));
        let gemini = given("edit_file", &json!({"Path": "/x/a", "Target": "a", "Replacement": "b"})).unwrap();
        assert_eq!((gemini.path.as_str(), gemini.pieces), ("/x/a", vec![piece("a", "b")]));
        let codex = Code::codex(&json!({"path": "a", "kind": {"type": "update"}, "diff": "--- a\n+++ a\n@@ -1,2 +1,2 @@\n x\n--- y\n+z\n@@ -9 +9 @@\n-u\n+v\n"})).unwrap();
        assert_eq!(codex.pieces, [piece("x\n-- y", "x\nz"), piece("u", "v")]);
        let whole = Code::acp(&json!([{"type": "diff", "path": "/x/a", "oldText": "1\n2\n3\n4\n5\n6\n7\n", "newText": "1\n2\n3\n4\ncinco\n6\n7\n"}])).unwrap();
        assert_eq!(whole.pieces, [piece("2\n3\n4\n5\n6", "2\n3\n4\ncinco\n6")].map(|p| if whole.pieces[0].old.starts_with('4') { piece("4\n5\n6", "4\ncinco\n6") } else { p }));
        assert_eq!(Code::acp(&json!([{"type": "diff", "path": "/x/b", "newText": "x\n"}])).unwrap().hands, Hands::Writes);
        assert_eq!(given("Read", &json!({"file_path": "a.rs", "offset": 40, "limit": 20})).unwrap().within(std::path::Path::new("/x")), Code { path: std::path::Path::new("/x").join("a.rs").to_string_lossy().into(), hands: Hands::Reads { from: 39, lines: Some(20) }, over: true, ..Code::default() });
        assert!(given("Bash", &json!({"command": "ls"})).is_none() && given("Edit", &json!({})).is_none());
        assert!(given("Write", &json!({"file_path": "/x/a", "content": "a".repeat(MOST + 1)})).is_none());
    }
}
