//! Which one it is: finds what the model names among the things of a window.
use crate::platform::{Rect, Spot};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

const FILLER: [&str; 24] = [
    "el", "la", "los", "las", "un", "una", "de", "del", "en", "the", "a", "of", "boton", "button", "icono", "icon", "opcion", "option", "menu",
    "pestana", "tab", "enlace", "link", "campo",
];
/// Without accents nor capitals.
pub fn fold(text: &str) -> String {
    text.nfd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect()
}
pub fn plain(text: &str) -> Vec<String> {
    fold(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

/// From 0 to 100: how much a label is what was asked for.
pub fn score(asked: &str, label: &str) -> i64 {
    let (all, there) = (plain(asked), plain(label));
    let core: Vec<String> = all.iter().filter(|w| !FILLER.contains(&w.as_str())).cloned().collect();
    let want = if core.is_empty() { all.clone() } else { core };
    if want.is_empty() || there.is_empty() {
        return 0;
    }
    if all == there || want == there {
        return 100;
    }
    let (long, short) = (there.join(" "), want.join(" "));
    let extra = ((there.len() as i64 - want.len() as i64) * 3).clamp(0, 18);
    if format!(" {long} ").contains(&format!(" {short} ")) {
        return if long.starts_with(&short) { 88 } else { 80 } - extra;
    }
    if want.iter().all(|word| there.iter().any(|w| w.starts_with(word.as_str()))) {
        return 70 - extra;
    }
    // The label is only a part of what was asked: «ajustes de sonido» against «sonido».
    let part: Vec<&String> = there.iter().filter(|w| !FILLER.contains(&w.as_str())).collect();
    if !part.is_empty() && part.iter().all(|w| want.contains(w)) {
        return 40 + (30.0 * part.len() as f64 / want.len() as f64) as i64;
    }
    let shared = want.iter().filter(|w| there.contains(w)).count();
    if shared * 2 > want.len() { (35 * shared / want.len()) as i64 } else { 0 }
}
pub fn best(asked: &str, spots: &[Spot]) -> Option<Spot> {
    best_from(asked, spots, 50)
}
pub fn best_from(asked: &str, spots: &[Spot], least: i64) -> Option<Spot> {
    let mut top: Option<(&Spot, f64)> = None;
    for spot in spots {
        let base = score(asked, &spot.label);
        if base < least {
            continue;
        }
        // What can be pressed wins over a title with the same words, and what is in sight over a closed menu.
        let points = base as f64 + if spot.pressable() { 6.0 } else { 0.0 }
            - if spot.path.is_empty() { 0.0 } else { 5.0 }
            - (spot.rect.area() / 200_000.0).min(4.0);
        if points > top.map_or(-1.0, |t| t.1) {
            top = Some((spot, points));
        }
    }
    let mut found = top?.0.clone();
    if let Some(rect) = part(asked, &found.words) {
        found.rect = rect;
    }
    Some(found)
}
/// The place of some words inside a longer line.
fn part(asked: &str, words: &[(String, Rect)]) -> Option<Rect> {
    let want = plain(asked);
    let have: Vec<(String, Rect)> = words.iter().flat_map(|(word, rect)| plain(word).into_iter().map(|w| (w, *rect))).collect();
    if want.is_empty() || have.len() < want.len() {
        return None;
    }
    let at = have.windows(want.len()).find(|run| run.iter().zip(&want).all(|(a, b)| a.0 == *b))?;
    Some(at[1..].iter().fold(at[0].1, |rect, (_, next)| rect.with(next)))
}

/// A field to look for something: in it, Return only searches.
pub fn searches(text: &str) -> bool {
    plain(text).iter().any(|w| ["buscar", "busca", "buscador", "busqueda", "search", "find", "filtrar"].contains(&w.as_str()))
}
/// The field the model names, or the one to search when it only says «el buscador». Each comes with what it is for.
pub fn field(asked: &str, fields: &[(Spot, String)]) -> Option<Spot> {
    let named: Vec<Spot> =
        fields.iter().map(|(spot, tag)| if tag.is_empty() { spot.clone() } else { Spot { label: tag.clone(), ..spot.clone() } }).collect();
    if let Some(found) = best(asked, &named) {
        return Some(found);
    }
    if searches(asked)
        && let Some(found) = named.iter().find(|s| searches(&s.label))
    {
        return Some(found.clone());
    }
    if let [only] = fields { Some(only.0.clone()) } else { None }
}
/// The text is in the field, whatever the app did to its spaces.
pub fn holds(value: &str, text: &str) -> bool {
    let tight = |t: &str| t.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    tight(value).contains(&tight(text))
}
/// The beginning of a text, in letters.
pub fn cut(text: &str, letters: usize) -> &str {
    text.char_indices().nth(letters).map_or(text, |(at, _)| &text[..at])
}
pub fn tail(text: &str, letters: usize) -> &str {
    let all = text.chars().count();
    if all <= letters { text } else { text.char_indices().nth(all - letters).map_or(text, |(at, _)| &text[at..]) }
}
