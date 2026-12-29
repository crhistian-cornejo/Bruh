//! The pull requests a text names: by their address or as «PR #2». Plain logic, without asking GitHub anything.
use super::Repo;
use std::ops::Range;

/// The pull request of an address of github.com, whatever part of it the address points to.
pub fn of_url(url: &str) -> Option<(Repo, u64)> {
    let repo = Repo::from_url(url).filter(|r| r.host == "github.com")?;
    let rest = url.trim().strip_prefix("https://github.com/")?.splitn(3, '/').nth(2)?.strip_prefix("pull/")?;
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let number = rest[..end].parse().ok().filter(|n| *n > 0)?;
    rest[end..].chars().next().is_none_or(|c| matches!(c, '/' | '?' | '#')).then_some((repo, number))
}
/// The addresses of web pages in a text, without the punctuation of the sentence around them.
pub fn urls(text: &str) -> Vec<Range<usize>> {
    let mut all: Vec<Range<usize>> = vec![];
    for (at, _) in text.match_indices("http") {
        let rest = &text[at..];
        if !(rest.starts_with("https://") || rest.starts_with("http://")) || all.last().is_some_and(|l| l.end > at) || text[..at].chars().next_back().is_some_and(char::is_alphanumeric) { continue; }
        // Its own brackets are part of it; the one it is written between is not.
        let mut deep = 0i32;
        let end = rest.char_indices().find(|(_, c)| match c { '(' => { deep += 1; false } ')' if deep == 0 => true, ')' => { deep -= 1; false } c => c.is_whitespace() || "<>\"`|]»".contains(*c) }).map_or(rest.len(), |f| f.0);
        let url = rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', '*', '_', '\'']);
        if url.split_once("://").is_some_and(|(_, r)| !r.is_empty()) { all.push(at..at + url.len()); }
    }
    all
}

/// «PR #2» or «pull request #2» in some words: all of it, and where its number with the «#» is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spoken { pub range: Range<usize>, pub number: u64, pub mark: Range<usize> }
pub fn spoken(text: &str) -> Vec<Spoken> {
    const NAMES: [&str; 3] = ["pull request", "pull-request", "pr"];
    text.match_indices('#').filter_map(|(at, _)| {
        let rest = &text[at + 1..];
        let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        let number = rest[..end].parse().ok().filter(|n| (1..10_000_000).contains(n))?;
        if rest[end..].starts_with(|c: char| c.is_alphanumeric() || c == '_') { return None; }
        let before = text[..at].trim_end_matches([' ', '\u{00A0}']);
        let name = NAMES.iter().find(|n| before.len() >= n.len() && before.is_char_boundary(before.len() - n.len()) && before[before.len() - n.len()..].eq_ignore_ascii_case(n))?;
        let start = before.len() - name.len();
        // Not the end of another word, nor part of an address or of code.
        text[..start].chars().next_back().is_none_or(|c| c.is_whitespace() || "(«\"'¿¡[—–:*".contains(c)).then_some(Spoken { range: start..at + 1 + end, number, mark: at..at + 1 + end })
    }).collect()
}
/// How one is written where only text fits: «PR #2» instead of its address.
pub fn short(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for range in urls(text) {
        let Some((_, number)) = of_url(&text[range.clone()]) else { continue };
        out.push_str(&text[from..range.start]);
        let low = out.trim_end().to_lowercase();
        let said = low.ends_with("pull request") || low.rsplit(|c: char| !c.is_alphanumeric()).next() == Some("pr");
        out.push_str(&if said { format!("#{number}") } else { format!("PR #{number}") });
        from = range.end;
    }
    out.push_str(&text[from..]);
    out
}
/// The text with the address of each one it names, for whoever answers to know which it is.
pub fn addressed(text: &str, url: impl Fn(u64) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for one in spoken(text) {
        let Some(url) = url(one.number) else { continue };
        out.push_str(&text[from..one.range.start]);
        out.push_str(&url);
        from = one.range.end;
    }
    out.push_str(&text[from..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_address_says_which_one() {
        let of = |url| of_url(url).map(|(r, n)| (r.slug(), n));
        for end in ["", "/", "/files", "/files#diff-1", "#issuecomment-9", "?w=1"] { let url = format!("https://github.com/acme/tienda/pull/2{end}"); assert_eq!(of_url(&url).map(|(r, n)| (r.slug(), n)), Some(("acme/tienda".into(), 2)), "{end}"); }
        for other in ["https://github.com/acme/tienda/issues/2", "https://github.com/acme/tienda/pull/", "https://github.com/acme/tienda/pull/2x", "https://github.com/acme/tienda/pull/0", "https://github.com/acme/tienda/pulls", "https://example.com/acme/tienda/pull/2", "http://github.com/acme/tienda/pull/2", "PR #2"] { assert_eq!(of(other), None, "{other}"); }
    }
    #[test]
    fn addresses_end_where_the_sentence_goes_on() {
        let found = |text: &str| urls(text).into_iter().map(|r| text[r].to_owned()).collect::<Vec<_>>();
        assert_eq!(found("mira (https://a.com/x_(y)), y «http://b.com». Ya: https://"), ["https://a.com/x_(y)", "http://b.com"]);
        assert_eq!(found("https://a.com/?u=https://b.com/c fin"), ["https://a.com/?u=https://b.com/c"]);
    }
    #[test]
    fn only_a_number_that_is_said_to_be_one_counts() {
        let found = |text: &str| spoken(text).into_iter().map(|s| (text[s.range].to_owned(), text[s.mark].to_owned(), s.number)).collect::<Vec<_>>();
        assert_eq!(found("Revisa PR #2, el pull request #31 y la PR#4."), [("PR #2".to_owned(), "#2".to_owned(), 2), ("pull request #31".into(), "#31".into(), 31), ("PR#4".into(), "#4".into(), 4)]);
        assert!(found("el paso #2, APR #3, PR #4b, `PR #5`, PR # 6, PR #0 y https://x.com/PR#7").is_empty());
        assert!(found("ñ#2 é PR").is_empty());
    }
    #[test]
    fn it_goes_with_its_address_and_is_told_by_its_number() {
        let url = |n: u64| (n == 2).then(|| "https://github.com/acme/tienda/pull/2".to_owned());
        assert_eq!(addressed("Revisa PR #2 y PR #3.", url), "Revisa https://github.com/acme/tienda/pull/2 y PR #3.");
        assert_eq!(short("@PR-reviewer Revisa https://github.com/acme/tienda/pull/2/files y ya"), "@PR-reviewer Revisa PR #2 y ya");
        assert_eq!(short("La PR https://github.com/acme/tienda/pull/2 y https://a.com"), "La PR #2 y https://a.com");
    }
}
