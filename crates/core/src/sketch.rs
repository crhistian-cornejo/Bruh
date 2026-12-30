//! What a model is putting on the canvas while it writes it: the input of its tool, read before it is whole. With it a design is
//! seen as it is drawn, and the pointer of who draws it goes to the part it is in.
use serde_json::Value;

/// The tools whose input is worth watching.
const DRAWS: [&str; 3] = ["add_design", "edit_design", "add_media"];
/// Told again after this much more, or this long.
const MORE: usize = 24;
const EVERY: std::time::Duration = std::time::Duration::from_millis(80);
/// More than a design may weigh is not followed.
const MOST: usize = 2_000_000;

/// One of them, as it is so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sketch { pub id: String, pub tool: String, pub raw: String }
impl Sketch {
    /// What it says so far, with what is open closed.
    pub fn input(&self) -> Value { partial(&self.raw) }
}

/// The one being written by a client that says it in pieces.
pub struct Coming { pub sketch: Sketch, told: Option<std::time::Instant>, size: usize }
impl Coming {
    pub fn new(id: &str, name: &str) -> Option<Coming> {
        let tool = name.strip_prefix("mcp__bruh__").filter(|t| DRAWS.contains(t))?;
        Some(Coming { sketch: Sketch { id: id.into(), tool: tool.into(), raw: String::new() }, told: None, size: 0 })
    }
    /// Takes one more piece, and says whether there is enough new to tell it.
    pub fn heard(&mut self, crumb: &str) -> bool {
        if self.sketch.raw.len() + crumb.len() > MOST { return false; }
        self.sketch.raw += crumb;
        let long = self.sketch.raw.len();
        // The first words say which piece it is about: they are told at once.
        let new = if self.told.is_none() { long > 40 } else { long >= self.size + MORE };
        if !new || self.told.is_some_and(|t| t.elapsed() < EVERY) { return false; }
        (self.told, self.size) = (Some(std::time::Instant::now()), long);
        true
    }
    pub fn told(&self) -> bool { self.told.is_some() }
}

/// A JSON text that stops half way, closed where it can be: what is left out is only the word it was in the middle of naming.
pub fn partial(raw: &str) -> Value {
    if let Ok(whole) = serde_json::from_str(raw) { return whole; }
    // What closes each thing that is open, and the last place where everything before was whole.
    let (mut open, mut inside, mut sign, mut safe): (Vec<char>, bool, usize, (usize, Vec<char>)) = (vec![], false, 0, (0, vec![]));
    let mut slash = 0;
    for (at, c) in raw.char_indices() {
        if inside {
            // A sign goes whole or not at all: `\u` takes four more.
            if sign > 0 { sign = if sign == 1 && c == 'u' && slash == at - 1 { 4 } else { sign - 1 }; continue; }
            match c { '\\' => (sign, slash) = (1, at), '"' => inside = false, _ => {} }
            continue;
        }
        match c {
            '"' => inside = true,
            '{' => { open.push('}'); safe = (at + 1, open.clone()); }
            '[' => { open.push(']'); safe = (at + 1, open.clone()); }
            '}' | ']' => { open.pop(); safe = (at + 1, open.clone()); }
            ',' => safe = (at, open.clone()),
            _ => {}
        }
    }
    let close = |text: &str, open: &[char]| -> Option<Value> { serde_json::from_str(&format!("{text}{}", open.iter().rev().collect::<String>())).ok() };
    // In the middle of a text, all of it that came is worth having.
    if inside {
        let text = if sign > 0 { &raw[..slash] } else { raw };
        if let Some(v) = close(&format!("{text}\""), &open) { return v; }
    } else if let Some(v) = close(raw, &open) { return v; }
    close(&raw[..safe.0], &safe.1).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_half_written_is_read_as_far_as_it_goes() {
        let whole = r#"{"name":"Inicio","html":"<h1 id=\"t\">Holaá\n</h1>","operations":[{"op":"set_text","layer":"t"},{"op":"remove"}],"n":12}"#;
        // Cut anywhere it is still something, and what is already whole does not change.
        for (at, _) in whole.char_indices().skip(1) {
            let v = partial(&whole[..at]);
            assert!(v.is_object(), "{}", &whole[..at]);
            if at > 17 { assert_eq!(v["name"], "Inicio", "{}", &whole[..at]); }
        }
        assert_eq!(partial(r#"{"name":"Ini"#)["name"], "Ini");
        assert_eq!(partial(r#"{"html":"<p>a\"#)["html"], "<p>a");
        assert_eq!(partial(r#"{"html":"<p>a\u00e"#)["html"], "<p>a");
        assert_eq!(partial(r#"{"name":"A","ht"#)["name"], "A");
        assert_eq!(partial(r#"{"operations":[{"op":"set_text","layer":"tit"#)["operations"][0]["layer"], "tit");
        assert_eq!(partial(""), Value::Null);
    }
    #[test]
    fn only_what_draws_is_followed_and_not_with_every_letter() {
        assert!(Coming::new("1", "Read").is_none() && Coming::new("1", "mcp__bruh__read_canvas").is_none());
        let mut c = Coming::new("1", "mcp__bruh__add_design").unwrap();
        assert!(!c.heard("{\"name\":"));
        assert!(c.heard(&"a".repeat(60)) && !c.heard(&"b".repeat(2000)), "not twice at once");
    }
}
