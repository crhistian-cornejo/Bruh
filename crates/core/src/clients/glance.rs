//! Commands that only look at the project, for a client that searches with the terminal. Everything that is not known to be
//! harmless is not: this list says yes, never no.
use super::trust::{real, secret};
use std::path::{Component, Path, PathBuf};

/// Whether all of it only reads what is in `folder`. On Windows the shell has other rules, and nothing passes.
pub(super) fn only_looks(command: &str, folder: &Path) -> bool {
    if cfg!(windows) || folder.as_os_str().is_empty() { return false; }
    let Some(parts) = split(command) else { return false };
    let mut at = folder.to_path_buf();
    !parts.is_empty() && parts.iter().all(|words| one(words, folder, &mut at))
}

pub(crate) struct Word { pub text: String, /// It has a `*`, `?` or `[` that the shell will open.
    pub open: bool }

/// The words of each command of a line. None if it has anything of the shell beyond pipes, `&&`, `||` and `;`.
pub(crate) fn split(line: &str) -> Option<Vec<Vec<Word>>> {
    let (mut all, mut words, mut word) = (vec![], vec![], None::<Word>);
    let mut letters = line.trim().chars().peekable();
    let fresh = || Word { text: String::new(), open: false };
    while let Some(c) = letters.next() {
        match c {
            '\'' => { let w = word.get_or_insert_with(fresh); loop { match letters.next()? { '\'' => break, c => w.text.push(c) } } }
            '"' => { let w = word.get_or_insert_with(fresh); loop { match letters.next()? { '"' => break, '$' | '`' => return None, '\\' => w.text.push(letters.next()?), c => w.text.push(c) } } }
            '\\' => { let next = letters.next().filter(|c| *c != '\n')?; word.get_or_insert_with(fresh).text.push(next) }
            ' ' | '\t' => words.extend(word.take()),
            '|' | ';' | '&' => {
                if letters.peek() == Some(&c) { letters.next(); } else if c == '&' { return None; }
                words.extend(word.take());
                all.push(std::mem::take(&mut words));
            }
            // The one redirection that writes nothing.
            '>' if word.as_ref().is_some_and(|w| w.text == "2") => { let rest: String = letters.clone().take(9).collect(); if rest != "/dev/null" { return None; } letters.nth(8); word = None; if letters.peek().is_some_and(|c| !" ;|&".contains(*c)) { return None; } }
            '$' | '`' | '<' | '>' | '(' | ')' | '{' | '}' | '\n' | '\r' | '!' | '#' => return None,
            c => { let w = word.get_or_insert_with(fresh); w.open |= "*?[".contains(c); w.text.push(c) }
        }
    }
    words.extend(word.take());
    if !words.is_empty() { all.push(words); }
    all.iter().all(|w| !w.is_empty()).then_some(all)
}

fn one(words: &[Word], folder: &Path, at: &mut PathBuf) -> bool {
    let (name, args) = (words[0].text.as_str(), &words[1..]);
    let has = |bad: &[&str]| args.iter().any(|a| bad.iter().any(|b| a.text == *b || b.starts_with("--") && a.text.starts_with(b) || b.len() == 2 && a.text.starts_with('-') && !a.text.starts_with("--") && a.text[1..].contains(&b[1..])));
    let plain = args.iter().filter(|a| !a.text.starts_with('-')).count();
    let fine = match name {
        "ls" | "pwd" | "wc" | "stat" | "du" | "basename" | "dirname" | "cat" | "head" | "nl" | "cut" | "echo" | "grep" | "egrep" | "fgrep" | "true" => true,
        "tail" => !has(&["-f", "-F", "--follow", "--retry"]),
        "find" => !args.iter().any(|a| ["-exec", "-ok", "-delete", "-fprint", "-fls", "-files0"].iter().any(|b| a.text.starts_with(b))),
        "file" => !has(&["-C", "--compile", "-m", "--magic-file", "-f", "--files-from"]),
        "tree" => !has(&["-o", "--output"]),
        "sort" => !has(&["-o", "--output", "--compress-program", "-T", "--temporary-directory", "--files0-from"]),
        // The second file of `uniq` is where it writes.
        "uniq" => plain <= 1,
        "rg" => !has(&["--pre", "--hostname-bin", "--ignore-file", "--search-zip", "-z"]),
        "sed" => args.len() >= 2 && args[0].text == "-n" && args[1].text.strip_suffix('p').is_some_and(|lines| !lines.is_empty() && lines.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '$')) && args[2..].iter().all(|a| !a.text.starts_with('-')),
        "git" => args.first().is_some_and(|a| ["status", "log", "show", "diff", "ls-files", "blame", "grep", "rev-parse"].contains(&a.text.as_str())) && !has(&["--output", "--ext-diff", "--textconv", "--open-files-in-pager", "-O", "--no-index", "--contents"]),
        "cd" => {
            if args.len() != 1 || args[0].open || !inside(&args[0].text, folder, at) { return false; }
            *at = at.join(&args[0].text);
            return true;
        }
        _ => false,
    };
    fine && args.iter().all(|a| {
        // What the shell opens can be a hidden file: only the names of the files are told that way.
        if a.open && name != "ls" { return false; }
        let value = if a.text.starts_with("--") { a.text.split_once('=').map_or("", |v| v.1) } else if a.text.starts_with('-') { if a.text.contains('/') { return false; } "" } else { &a.text };
        value.is_empty() || inside(value, folder, at)
    })
}
/// A path of the project, or a word that is no path. Links are followed to where they lead.
fn inside(text: &str, folder: &Path, at: &Path) -> bool {
    let path = Path::new(text);
    if text.starts_with('~') || path.components().any(|c| c == Component::ParentDir) || secret(path) || text.contains(".env") { return false; }
    let whole = at.join(path);
    whole.starts_with(folder) && real(&whole).starts_with(real(folder)) || path.is_absolute() && real(&whole).starts_with(real(folder))
}

#[cfg(all(test, unix))]
mod tests {
    use super::only_looks;
    #[test]
    fn only_what_reads_the_project_passes() {
        let folder = std::env::temp_dir().join(format!("bruh-mira-{}", crate::model::id()));
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::os::unix::fs::symlink("/etc", folder.join("fuera")).unwrap();
        let may = |c: &str| only_looks(c, &folder);
        let whole = format!("cat {}/src/a.rs", folder.display());
        for good in ["find . -name \"code.rs\" -maxdepth 6", "find . -maxdepth 3 -not -path '*/.*'", "find . \\( -name a.rs -o -name b.rs \\) 2>/dev/null | head -5", "ls -la src/*.rs", "grep -rn \"pub enum Act\" src", "rg -n 'fn (a|b)' src | wc -l",
            "cd src && cat a.rs", "sed -n '1,40p' src/a.rs", "git log --oneline -5; git show HEAD", "git diff HEAD -- src/a.rs", "sort src/a.rs | uniq -c", &whole] { assert!(may(good), "{good}"); }
        for bad in ["", "rm a", "find . -delete", "find . -name a -exec rm {} \\;", "find . -fprintf x a", "cat a > b", "cat a 2>b", "cat a 2>/dev/nullx", "echo $(rm a)", "echo \"$HOME\"", "echo `rm a`", "cat /etc/passwd", "cat ~/.ssh/id", "cat ../x", "cat fuera/passwd",
            "cd fuera && cat passwd", "cd .. && ls", "cat .env", "cat .e*", "cat src/k.pem", "grep -f/etc/passwd x", "grep --file=/etc/passwd x", "ls & rm a", "ls\nrm a", "ls || rm a", "sort -o a b", "sort --output=a b", "uniq a b", "rg --pre sh x", "sed -i s/a/b/ a", "sed -n '1w x' a", "tail -f a",
            "git push", "git -c core.pager=sh log", "git diff --output=x", "git grep -Osh x", "FOO=1 ls", "env ls", "python3 -c 1", "ls; sudo ls"] { assert!(!may(bad), "{bad}"); }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
