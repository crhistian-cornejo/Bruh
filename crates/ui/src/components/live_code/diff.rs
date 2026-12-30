//! Which lines a change takes away, leaves and brings, told again with each letter that is written. Plain logic.
use std::ops::Range;

/// Past this many pairs of lines it does not look for the ones that stay.
const PAIRS: usize = 160_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key { /** A line of what was there. */ Old(usize), New(usize) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Same, /** Not known yet whether it goes. */ Marked, Goes, Comes, /** Its change was told already: it closes. */ Gone }
#[derive(Clone, Debug, PartialEq)]
pub struct Told { pub key: Key, pub kind: Kind, pub text: String, /** What is different in it from the line it changes. */ pub span: Option<Range<usize>> }

/// The lines both have, in order.
fn common(a: &[&str], b: &[&str], over: bool) -> Vec<(usize, usize)> {
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    // While it is written the end of what there is says nothing yet: a brace is of the first block that has one.
    let tail = if over { a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count() } else { 0 };
    let (n, m) = (a.len() - head - tail, b.len() - head - tail);
    let mut out: Vec<(usize, usize)> = (0..head).map(|i| (i, i)).collect();
    if n > 0 && m > 0 && n * m <= PAIRS {
        let (a, b, wide) = (&a[head..head + n], &b[head..head + m], m + 1);
        let mut w = vec![0u16; (n + 1) * wide];
        for i in (0..n).rev() { for j in (0..m).rev() { w[i * wide + j] = if a[i] == b[j] { w[(i + 1) * wide + j + 1] + 1 } else { w[(i + 1) * wide + j].max(w[i * wide + j + 1]) }; } }
        let (mut i, mut j) = (0, 0);
        while i < n && j < m {
            if a[i] == b[j] { out.push((head + i, head + j)); (i, j) = (i + 1, j + 1); }
            else if w[(i + 1) * wide + j] >= w[i * wide + j + 1] { i += 1 } else { j += 1 }
        }
    }
    out.extend((0..tail).map(|k| (head + n + k, head + m + k)));
    out
}
fn parts(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut from = None;
    for (i, c) in text.char_indices() {
        if c.is_alphanumeric() || c == '_' { from.get_or_insert(i); continue; }
        if let Some(f) = from.take() { out.push(&text[f..i]); }
        if !c.is_whitespace() { out.push(&text[i..i + c.len_utf8()]); }
    }
    if let Some(f) = from { out.push(&text[f..]); }
    out
}
/// Whether the new line is the old one, changed: they share half of what it was made of.
fn kin(old: &str, new: &str) -> bool { let (a, b) = (parts(old), parts(new)); !a.is_empty() && a.iter().filter(|p| b.contains(p)).count() * 2 >= a.len() }
/// What is different between two lines, without what they begin and end with alike.
fn differs(text: &str, other: &str) -> Option<Range<usize>> {
    let head: usize = text.chars().zip(other.chars()).take_while(|(a, b)| a == b).map(|(c, _)| c.len_utf8()).sum();
    let tail: usize = text[head..].chars().rev().zip(other[head..].chars().rev()).take_while(|(a, b)| a == b).map(|(c, _)| c.len_utf8()).sum();
    let long = text.len() - head - tail;
    // When almost all of it changed, to point at all of it says nothing.
    (long > 0 && long as f32 <= text.trim().len() as f32 * 0.7).then(|| head..head + long)
}

/// The lines of a place that changes, with what is written so far, and where the pen is. What is not known to go is only marked.
pub fn sequence(old: &[&str], shown: &str, over: bool) -> (Vec<Told>, Option<(Key, usize)>) {
    let mut whole: Vec<&str> = if over && shown.is_empty() { vec![] } else { shown.split('\n').collect() };
    let partial = if over { None } else { whole.pop() };
    let (mut rows, mut pen, mut i, mut j) = (vec![], None, 0, 0);
    let plain = |key, kind, text: &str| Told { key, kind, text: text.to_owned(), span: None };
    for (a, b) in common(old, &whole, over).into_iter().chain([(old.len(), whole.len())]) {
        let last = a == old.len();
        let gone: Vec<usize> = (i..a).collect();
        let mut come: Vec<Told> = (j..b).map(|n| plain(Key::New(n), Kind::Comes, whole[n])).collect();
        if let Some(partial) = partial.filter(|_| last) {
            match gone.first() {
                // It goes over what was already there: only the pen moves.
                Some(&next) if old[next].starts_with(partial) => pen = Some((Key::Old(next), partial.len())),
                _ if !partial.trim().is_empty() || old.is_empty() => { come.push(plain(Key::New(b), Kind::Comes, partial)); pen = Some((Key::New(b), partial.len())); }
                _ => {}
            }
        }
        let mut paired = vec![false; come.len()];
        let (mut goes, mut waits) = (vec![], vec![]);
        for g in gone {
            let pair = (0..come.len()).find(|&c| !paired[c] && kin(old[g], &come[c].text));
            let mut row = plain(Key::Old(g), Kind::Goes, old[g]);
            if let Some(c) = pair { paired[c] = true; row.span = differs(old[g], &come[c].text); if over { come[c].span = differs(&come[c].text, old[g]); } }
            if over || !last || pair.is_some() { goes.push(row); } else { waits.push(Told { kind: Kind::Marked, ..row }); }
        }
        rows.extend(goes.into_iter().chain(come).chain(waits));
        if !last { rows.push(plain(Key::Old(a), Kind::Same, old[a])); (i, j) = (a + 1, b + 1); }
    }
    (rows, pen)
}

#[cfg(test)]
mod tests {
    use super::{Key, Kind, differs, sequence};
    fn seen(old: &str, shown: &str, over: bool) -> Vec<String> {
        let old: Vec<&str> = if old.is_empty() { vec![] } else { old.split('\n').collect() };
        sequence(&old, shown, over).0.into_iter().map(|r| format!("{}{}", match r.kind { Kind::Same => ' ', Kind::Marked => '?', Kind::Goes => '-', Kind::Comes => '+', Kind::Gone => 'x' }, r.text)).collect()
    }
    #[test]
    fn it_only_goes_when_it_is_known() {
        let old = "fn a() {\n    let b = 1;\n}";
        // The pen goes over what is the same.
        assert_eq!(seen(old, "fn a", false), ["?fn a() {", "?    let b = 1;", "?}"]);
        assert_eq!(sequence(&["fn a() {"], "fn a", false).1, Some((Key::Old(0), 4)));
        assert_eq!(seen(old, "fn a() {\n    let c", false), [" fn a() {", "+    let c", "?    let b = 1;", "?}"]);
        assert_eq!(seen(old, "fn a() {\n    let c = 1", false), [" fn a() {", "-    let b = 1;", "+    let c = 1", "?}"]);
        assert_eq!(seen(old, "fn a() {\n    let c = 2;\n    c\n}", true), [" fn a() {", "-    let b = 1;", "+    let c = 2;", "+    c", " }"]);
        assert_eq!(seen("", "uno\ndos", false), ["+uno", "+dos"]);
        assert_eq!(seen("uno\ndos", "", true), ["-uno", "-dos"]);
        assert_eq!(seen("uno", "uno", true), [" uno"]);
    }
    #[test]
    fn what_ends_is_always_what_was_written() {
        let (old, new) = ("a\nb\n\nc {\n}\nd {\n}", "a\n\nb2\nc {\n  x\n}\ne\nd {\n}\n");
        for n in 0..=new.len() { for over in [false, true] {
            let (rows, _) = sequence(&old.split('\n').collect::<Vec<_>>(), &new[..n], over);
            // Nothing of what was there is ever lost, in its order.
            assert_eq!(rows.iter().filter(|r| r.kind != Kind::Comes).map(|r| r.text.as_str()).collect::<Vec<_>>().join("\n"), old);
            if over && n > 0 { assert_eq!(rows.iter().filter(|r| r.kind != Kind::Goes).map(|r| r.text.as_str()).collect::<Vec<_>>().join("\n"), &new[..n]); }
        } }
    }
    #[test]
    fn it_points_at_what_changed() {
        assert_eq!(differs("let año = 1;", "let año = 22;"), Some(11..12));
        assert_eq!(differs("todo otro", "nada igual a eso"), None);
        assert_eq!(differs("igual", "igual"), None);
        assert_eq!(differs("aa", "aaa"), None);
    }
}
