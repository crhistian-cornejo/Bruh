//! Where the formulas of a text are: `$…$` and `\(…\)` in a line, `$$…$$`, `\[…\]` and `\begin{…}` on lines of their own, and
//! the fences that say they hold one. Plain logic: the dollar of a price must never be taken for one of these.

/// A formula inside a line.
#[derive(Debug, PartialEq)]
pub struct Found<'a> {
    /// The LaTeX, without what marks it.
    pub tex: &'a str,
    /// How much of the text it takes, marks included.
    pub len: usize,
    /// It asks for a line of its own.
    pub display: bool,
}

/// A run of letters this long, with no command before it, is a word and not a name of mathematics.
fn worded(tex: &str) -> bool { tex.split(|c: char| !c.is_alphabetic()).any(|w| w.chars().count() >= 4) }

/// Whether what two dollars hold reads as mathematics and not as the words between two prices.
fn mathlike(tex: &str) -> bool {
    let t = tex.trim();
    if t.is_empty() { return false; }
    // What prose does not write.
    if t.contains(['\\', '^', '_', '{', '=']) { return true; }
    let first = t.chars().next().unwrap_or(' ');
    // A name or a number: «x», «ab», «-1», «2n».
    if !t.contains(char::is_whitespace) && t.chars().count() <= 3 && (first.is_alphanumeric() || "-(|".contains(first)) && t.contains(char::is_alphanumeric) { return true; }
    if t.chars().all(|c| c.is_ascii_digit() || ".,".contains(c)) { return true; }
    if worded(t) { return false; }
    // «f(x)», «P(A|B)», «O(n log n)», «(a, b)».
    let closed = t.ends_with(')') || t.ends_with(']');
    let called = t.find(['(', '[']).is_some_and(|at| at <= 3 && t[..at].chars().all(|c| c.is_alphabetic() || c == '\''));
    (closed && called) || t.contains(['+', '*', '<', '>', '/', '|']) || t.contains(" - ")
}

/// The first `mark` of `text` that no backslash takes away.
fn closing(text: &str, mark: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if text[i..].starts_with(mark) { return Some(i); }
        // What a backslash takes is skipped, with the backslash.
        if bytes[i] == b'\\' { i += 1; }
        i += 1;
        while i < bytes.len() && !text.is_char_boundary(i) { i += 1; }
    }
    None
}

/// The formula that begins at `at`, if one does and closes in this same text.
pub fn at(src: &str, at: usize) -> Option<Found<'_>> {
    let rest = &src[at..];
    let before = src[..at].chars().next_back();
    if let Some(inside) = rest.strip_prefix("$$") {
        let end = closing(inside, "$$")?;
        let tex = inside[..end].trim();
        return (!tex.is_empty()).then_some(Found { tex, len: end + 4, display: true });
    }
    if let Some(inside) = rest.strip_prefix('$') {
        // «US$20», «$$ » and «$ x» open nothing.
        if before.is_some_and(|c| c.is_ascii_alphabetic() || c == '$') || inside.chars().next().is_none_or(|c| c.is_whitespace() || c == '$') { return None; }
        // Only the first dollar after it can close: if it cannot, this one is money.
        let end = closing(inside, "$")?;
        let tex = &inside[..end];
        if tex.ends_with(char::is_whitespace) || inside[end + 1..].chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '$') { return None; }
        return mathlike(tex).then_some(Found { tex, len: end + 2, display: false });
    }
    let (open, close, display) = if rest.starts_with("\\(") { ("\\(", "\\)", false) } else if rest.starts_with("\\[") { ("\\[", "\\]", true) } else { return None };
    let inside = &rest[open.len()..];
    let end = closing(inside, close)?;
    let tex = inside[..end].trim();
    // «\[1\]» in the middle of a sentence is a bracket that Markdown escapes.
    if tex.is_empty() || (display && !tex.contains(['\\', '^', '_', '{', '=', '+'])) { return None; }
    Some(Found { tex, len: end + 4, display })
}

/// The ranges of a line that are formulas, leaving out what is inside code.
pub fn spans(line: &str) -> Vec<(std::ops::Range<usize>, Found<'_>)> {
    let mut all = vec![];
    let mut i = 0;
    while i < line.len() {
        let rest = &line[i..];
        let c = rest.chars().next().unwrap_or(' ');
        if c == '`' {
            let ticks = rest.bytes().take_while(|b| *b == b'`').count();
            i += match rest[ticks..].find(&rest[..ticks]) { Some(end) => ticks * 2 + end, None => ticks };
            continue;
        }
        if c == '$' || c == '\\' {
            if let Some(f) = at(line, i) { let len = f.len; all.push((i..i + len, f)); i += len; continue; }
            // An escaped sign, or two dollars that close nothing, are passed whole.
            if c == '\\' { i += 1 + rest[1..].chars().next().map_or(0, char::len_utf8); continue; }
            if rest.starts_with("$$") { i += 2; continue; }
        }
        i += c.len_utf8();
    }
    all
}

/// The cells of a line of a table. A bar inside a formula or code, or after a backslash, does not part them.
pub fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let kept = spans(line);
    let (mut out, mut now, mut i, mut code) = (vec![], String::new(), 0, false);
    while i < line.len() {
        if let Some((range, _)) = kept.iter().find(|(r, _)| r.start == i) { now.push_str(&line[range.clone()]); i = range.end; continue; }
        let c = line[i..].chars().next().unwrap_or(' ');
        if c == '\\' && line[i + 1..].starts_with('|') { now.push('|'); i += 2; continue; }
        if c == '`' { code = !code; }
        if c == '|' && !code { out.push(std::mem::take(&mut now).trim().to_owned()); } else { now.push(c); }
        i += c.len_utf8();
    }
    // The bar that closes the line leaves nothing after it.
    if !now.trim().is_empty() || out.is_empty() { out.push(now.trim().to_owned()); }
    out
}

/// A formula on lines of its own.
#[derive(Debug, PartialEq)]
pub struct Display {
    pub tex: String,
    /// How many lines it takes.
    pub lines: usize,
    /// `false` while its end has not arrived.
    pub closed: bool,
}

/// The environments that stand alone, without dollars around.
const ENVIRONMENTS: [&str; 8] = ["equation", "align", "aligned", "gather", "gathered", "multline", "eqnarray", "cases"];

/// The formula that begins on the first of these lines. A blank line breaks it: what was opened and left is only text.
pub fn display(lines: &[&str]) -> Option<Display> {
    let first = lines.first()?.trim();
    let environment;
    let (open, close, keep): (&str, &str, bool) = if first.starts_with("$$") { ("$$", "$$", false) }
        else if first.starts_with("\\[") { ("\\[", "\\]", false) }
        else {
            let name = first.strip_prefix("\\begin{")?.split('}').next()?;
            if !ENVIRONMENTS.contains(&name.trim_end_matches('*')) { return None; }
            environment = format!("\\end{{{name}}}");
            ("", environment.as_str(), true)
        };
    let mut tex = String::new();
    for (n, line) in lines.iter().enumerate() {
        let line = line.trim();
        let line = if n == 0 { &line[open.len()..] } else { line };
        // The empty end of what is being written is not yet a blank line.
        if n > 0 && line.is_empty() && n + 1 < lines.len() { return None; }
        if let Some(end) = closing(line, close) {
            // Words after its end make it a sentence, and the sentence reads its own formulas.
            if !line[end + close.len()..].trim().chars().all(|c| ".,;:".contains(c)) { return None; }
            tex.push_str(&line[..if keep { end + close.len() } else { end }]);
            let tex = tex.trim().to_owned();
            return (!tex.is_empty()).then_some(Display { tex, lines: n + 1, closed: true });
        }
        // «$$ is the process» and a stray sign do not swallow what follows.
        if n == 0 && !keep && !line.trim().is_empty() && !line.contains('\\') { return None; }
        if !line.is_empty() { tex.push_str(line); tex.push('\n'); }
    }
    Some(Display { tex: tex.trim().to_owned(), lines: lines.len(), closed: false })
}

/// The LaTeX of a fence that says it holds mathematics. A whole document of LaTeX is code.
pub fn fenced<'a>(language: &str, text: &'a str) -> Option<&'a str> {
    if !matches!(language, "math" | "latex" | "tex" | "katex") { return None; }
    if ["\\documentclass", "\\usepackage", "\\begin{document}", "\\section", "\\newcommand"].iter().any(|w| text.contains(w)) { return None; }
    let t = text.trim();
    let bare = |open: &str, close: &str| t.strip_prefix(open).and_then(|r| r.strip_suffix(close)).filter(|r| !r.contains(open)).map(str::trim);
    let t = bare("$$", "$$").or_else(|| bare("\\[", "\\]")).unwrap_or(t);
    (!t.is_empty()).then_some(t)
}

/// A line being written, without the formula it has not finished: its signs would show and then change.
pub fn settled(text: &str) -> &str {
    let start = text.rfind('\n').map_or(0, |i| i + 1);
    // Inside a fence that is still open nothing is a formula.
    let inside = text[..start].lines().fold(None, |inside, l| match crate::speech::fence(l.trim_start(), inside) { Some(sign) if inside.is_none() => Some(sign), Some(_) => None, None => inside });
    if inside.is_some() { return text; }
    let line = &text[start..];
    // A line that is a formula of its own has its own place to wait.
    let alone = line.trim_start();
    if alone.starts_with("$$") || alone.starts_with("\\[") || alone.starts_with("\\begin{") || alone.starts_with("```") || alone.starts_with("~~~") { return text; }
    let done = spans(line);
    let mut i = 0;
    while i < line.len() {
        if let Some((range, _)) = done.iter().find(|(r, _)| r.start == i) { i = range.end; continue; }
        let rest = &line[i..];
        let c = rest.chars().next().unwrap_or(' ');
        if c == '`' {
            let ticks = rest.bytes().take_while(|b| *b == b'`').count();
            match rest[ticks..].find(&rest[..ticks]) { Some(end) => i += ticks * 2 + end, None => return text }
            continue;
        }
        if c == '\\' {
            if (rest.starts_with("\\(") && closing(&rest[2..], "\\)").is_none()) || (rest.starts_with("\\[") && closing(&rest[2..], "\\]").is_none()) { return &text[..start + i]; }
            i += 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
            continue;
        }
        if c == '$' {
            let marks = if rest.starts_with("$$") { 2 } else { 1 };
            let inside = &rest[marks..];
            let next = inside.chars().next();
            let opens = !line[..i].ends_with(|c: char| c.is_ascii_alphabetic()) && next.is_none_or(|n| n == '\\' || n == '{' || n == '(' || n.is_alphabetic() || (marks == 2 && !n.is_whitespace()));
            if opens && closing(inside, if marks == 2 { "$$" } else { "$" }).is_none() { return &text[..start + i]; }
            i += marks;
            continue;
        }
        i += c.len_utf8();
    }
    text
}

/// A line parted where a formula asks for its own place: a `$$` in the middle of a sentence, or one too long to sit in it.
pub enum Part<'a> { Words(&'a str), Formula(&'a str) }
pub fn parted(line: &str, tall: impl Fn(&str) -> bool) -> Vec<Part<'_>> {
    let mut out = vec![];
    let mut from = 0;
    for (range, found) in spans(line) {
        if !found.display && !tall(found.tex) { continue; }
        // The stop that closes the sentence goes with the formula, not alone under it.
        let after = line[range.end..].trim_start();
        let stop = after.starts_with(['.', ',', ';', ':']) && after[1..].chars().next().is_none_or(char::is_whitespace);
        if range.start > from && !line[from..range.start].trim().is_empty() { out.push(Part::Words(line[from..range.start].trim())); }
        out.push(Part::Formula(found.tex));
        from = if stop { line.len() - after.len() + 1 } else { range.end };
    }
    if from == 0 && out.is_empty() { return vec![Part::Words(line)]; }
    if !line[from..].trim().is_empty() { out.push(Part::Words(line[from..].trim())); }
    out
}

#[cfg(test)]
mod tests {
    use super::{Display, Part, cells, display, fenced, parted, settled, spans};

    fn found(line: &str) -> Vec<(&str, bool)> { spans(line).into_iter().map(|(_, f)| (f.tex, f.display)).collect() }

    #[test]
    fn formulas_in_a_line() {
        assert_eq!(found("Si $x$ y $y_1 = x^2$, entonces $f(x)$ y \\(a+b\\)."), [("x", false), ("y_1 = x^2", false), ("f(x)", false), ("a+b", false)]);
        assert_eq!(found("Queda $$E = mc^2$$ y $\\frac{1}{2}$"), [("E = mc^2", true), ("\\frac{1}{2}", false)]);
        assert_eq!(found("Los $n$-ésimos, de $a$ a $b$, con $O(n \\log n)$ y $5$."), [("n", false), ("a", false), ("b", false), ("O(n \\log n)", false), ("5", false)]);
        assert_eq!(found("Cuesta $\\$5$ y \\[x^2 + 1\\]"), [("\\$5", false), ("x^2 + 1", true)]);
    }
    #[test]
    fn money_is_not_mathematics() {
        for line in ["cuesta $5 y luego $10", "US$ 20 y US$ 30", "US$20 más US$5", "entre $5-$10", "$5, o $6 si es tarde", "son 5$ y 10$", "vale $ 5 y $ 7", "$1,200.50 al mes y $900 de luz", "usa $HOME y $PATH",
            "$HOME/$USER/bin", "`$x$` en código", "escapado \\$x\\$", "[\\[1\\]] y \\[nota\\]", "paga $50 (o $60) hoy", "de $3 millones a $4 millones", "$ y $$", "el $PATH: $HOME", "ganó 3$ por cada 2$ que puso", "$100 + envío = $120"] {
            assert!(found(line).is_empty(), "{line}: {:?}", found(line));
        }
    }
    #[test]
    fn formulas_on_their_own_lines() {
        let all = |t: &str| display(&t.split('\n').collect::<Vec<_>>());
        let one = |tex: &str, lines: usize, closed: bool| Some(Display { tex: tex.into(), lines, closed });
        assert_eq!(all("$$x = 1$$"), one("x = 1", 1, true));
        assert_eq!(all("$$\nx = 1\ny = 2\n$$\nfin"), one("x = 1\ny = 2", 4, true));
        assert_eq!(all("\\[\n\\int_0^1 x\\,dx\n\\]."), one("\\int_0^1 x\\,dx", 3, true));
        assert_eq!(all("$$\\begin{aligned}\na &= b\n\\end{aligned}$$"), one("\\begin{aligned}\na &= b\n\\end{aligned}", 3, true));
        assert_eq!(all("\\begin{align*}\na &= b \\\\\n\\end{align*}"), one("\\begin{align*}\na &= b \\\\\n\\end{align*}", 3, true));
        assert_eq!(all("$$\nx ="), one("x =", 2, false));
        assert_eq!(all("$$"), one("", 1, false));
        assert_eq!(all("$$\nx =\n"), one("x =", 3, false));
        // Neither a broken one, nor a sentence, nor the sign of the shell.
        for t in ["$$\nx\n\nfin", "$$x$$ es la raíz", "$$ es el proceso", "\\begin{itemize}", "hola $$x$$"] { assert_eq!(all(t), None, "{t}"); }
    }
    #[test]
    fn fences_that_hold_mathematics() {
        assert_eq!(fenced("math", " x^2 "), Some("x^2"));
        assert_eq!(fenced("latex", "$$\na\n$$"), Some("a"));
        assert_eq!(fenced("latex", "\\documentclass{article}\n\\begin{document}"), None);
        assert_eq!(fenced("python", "x"), None);
    }
    #[test]
    fn what_is_half_written_waits() {
        assert_eq!(settled("La raíz $x = \\frac{-b"), "La raíz ");
        assert_eq!(settled("Sea $x"), "Sea ");
        assert_eq!(settled("Sea $"), "Sea ");
        assert_eq!(settled("uno $a$ y \\(b +"), "uno $a$ y ");
        assert_eq!(settled("- El área $\\pi r^"), "- El área ");
        for whole in ["cuesta $5 y", "US$", "Sea $x$ ya", "`$x` en código", "```sh\necho $HOME", "$$\nx = 1", "uno\n\\[x"] { assert_eq!(settled(whole), whole); }
    }
    #[test]
    fn a_formula_that_asks_for_its_line_parts_the_sentence() {
        let say = |line: &str| parted(line, |t| t.len() > 20).iter().map(|p| match p { Part::Words(w) => format!("w:{w}"), Part::Formula(f) => format!("f:{f}") }).collect::<Vec<_>>();
        assert_eq!(say("Queda $$a$$. Y sigue"), ["w:Queda", "f:a", "w:Y sigue"]);
        assert_eq!(say("con $x$ basta"), ["w:con $x$ basta"]);
        assert_eq!(say("la $a + b + c + d + e + f + g + h = 0$"), ["w:la", "f:a + b + c + d + e + f + g + h = 0"]);
    }
    #[test]
    fn a_bar_inside_a_formula_stays_in_its_cell() {
        assert_eq!(cells("| $P(A|B)$ | a \\| b | `x|y` |"), ["$P(A|B)$", "a | b", "`x|y`"]);
        assert_eq!(cells("| a || b |"), ["a", "", "b"]);
    }
}
