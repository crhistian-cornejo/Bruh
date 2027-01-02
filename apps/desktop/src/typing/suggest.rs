//! What «#» and «/» offer by the word while they are typed: the projects, and the orders of Bruh and the skills. `offer` draws it, and
//! «@» is apart, with the agents.
use super::offer::{self, Light};
use crate::{look::Look, room::Room};
use bruh_core::skills::Skill;
use gpui::{prelude::*, *};
use std::path::PathBuf;

/// The word being typed at the end, if it starts with «#» or «/»: the mark and what follows it.
pub fn token(text: &str) -> Option<(char, &str)> {
    let word = text.rsplit(char::is_whitespace).next()?;
    let mark = word.chars().next().filter(|c| matches!(c, '#' | '/'))?;
    let typed = &word[1..];
    // «PR #2» is a pull request.
    if mark == '#' && !typed.is_empty() && bruh_core::pulls::refs::spoken(text).last().is_some_and(|s| s.range.end == text.len()) { return None; }
    (!typed.contains(['/', '#', '@'])).then_some((mark, typed))
}
/// The draft without the word that was chosen from.
pub fn without(text: &str) -> &str { &text[..text.len() - text.rsplit(char::is_whitespace).next().map_or(0, str::len)] }

#[derive(Clone, PartialEq)]
pub enum Entry { Project(PathBuf), Skill(Skill), /** A question beside the conversation. */ Aside, /** Another one that comes out of it. */ Thread, /** Multi-agent swarm with deterministic limits and atomic queue. */ Swarm }
impl Entry {
    pub fn name(&self) -> String {
        match self { Entry::Project(path) => path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), Entry::Skill(s) => s.short().into(), Entry::Aside => "side".into(), Entry::Thread => "hilo".into(), Entry::Swarm => "swarm".into() }
    }
    fn detail(&self) -> String {
        match self { Entry::Project(path) => path.parent().map(|p| super::git::shortened(p, &bruh_core::process::home())).unwrap_or_default(), Entry::Skill(s) => s.about.lines().next().map(str::trim).filter(|a| !a.is_empty()).unwrap_or(s.detail()).into(), Entry::Aside => t!("Pregunta al margen").into(), Entry::Thread => t!("Hilo aparte, con lo hablado aquí").into(), Entry::Swarm => t!("Enjambre con límites y cola atómica").into() }
    }
}
/// The best matches first. Names that only resemble what was typed appear when nothing else does (`CatalogEntry.search`).
pub fn search(typed: &str, all: Vec<Entry>) -> Vec<Entry> {
    let wanted = super::menu::plain(typed);
    if wanted.is_empty() { return all; }
    let rank = |entry: &Entry| {
        let name = super::menu::plain(&entry.name());
        if name == wanted { return Some(0); }
        if name.starts_with(&wanted) { return Some(1); }
        if let Some(at) = name.find(&wanted) { return Some(if name[..at].chars().next_back().is_some_and(char::is_alphanumeric) { 3 } else { 2 }); }
        matches!(entry, Entry::Skill(s) if super::menu::plain(&s.name).contains(&wanted)).then_some(4)
    };
    let mut found: Vec<(u8, Entry)> = all.iter().filter_map(|e| Some((rank(e)?, e.clone()))).collect();
    if found.is_empty() && wanted.chars().count() > 3 { found = all.into_iter().filter(|e| near(&wanted, &super::menu::plain(&e.name()))).map(|e| (0, e)).collect(); }
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, e)| e).collect()
}
/// One wrong, missing, extra or swapped letter at the start of the name.
fn near(text: &str, name: &str) -> bool {
    let a: Vec<char> = text.chars().collect();
    let b: Vec<char> = name.chars().take(a.len() + 1).collect();
    let Some(i) = (0..a.len()).find(|&i| i >= b.len() || a[i] != b[i]) else { return true };
    let rest = |x: usize, y: usize| b.get(y..).unwrap_or(&[]).starts_with(a.get(x..).unwrap_or(&[]));
    rest(i + 1, i + 1) || rest(i + 1, i) || rest(i, i + 1) || (i + 1 < a.len() && i + 1 < b.len() && a[i] == b[i + 1] && a[i + 1] == b[i] && rest(i + 2, i + 2))
}

#[derive(Default)]
pub struct Suggest { pub mark: Option<char>, pub items: Vec<Entry>, pub light: Light }

/// The list by the word, `from` where it begins.
pub fn view(room: &mut Room, from: usize, loading: bool, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let s = &mut room.parts.typing.suggest;
    let (mark, items) = (s.mark, s.items.clone());
    let mut light = std::mem::take(&mut s.light);
    let title = if mark == Some('#') { t!("Proyectos") } else { "Skills" };
    let skill = |e: &Entry| matches!(e, Entry::Skill(_));
    // The orders of Bruh go apart from the skills.
    let heads = (0..items.len()).map(|i| if mark == Some('#') || skill(&items[i]) { (i == 0 || mark == Some('/') && !skill(&items[i - 1])).then(|| title.into()) } else { (i == 0 || skill(&items[i - 1])).then(|| t!("Comandos").into()) }).collect();
    let empty = if mark == Some('#') { t!("Sin proyectos. Revisa la raíz en Ajustes.") } else if loading { t!("Buscando…") } else { t!("Sin coincidencias") };
    let card = offer::card(room, from, title.into(), empty.into(), heads, &mut light, None, |_, i, _, _| {
        let entry = &items[i];
        let icon = match entry { Entry::Project(_) => "folder", Entry::Skill(_) => "sparkles", Entry::Aside => "messages-square", Entry::Thread => "git-fork", Entry::Swarm => "layers" };
        offer::Face { id: format!("suggestion-{i}").into(), picture: offer::sign(icon, &l), name: entry.name().into(), detail: entry.detail().into() }
    }, |room, i| std::mem::replace(&mut room.parts.typing.suggest.light.at, i) != i, |room, i, window, cx| { room.parts.typing.suggest.light.at = i; super::take_suggestion(room, window, cx) }, window, cx);
    room.parts.typing.suggest.light = light;
    card
}

#[cfg(test)]
mod tests {
    use super::{Entry, search, token, without};
    use std::path::PathBuf;
    #[test]
    fn a_mark_at_the_end_asks_for_its_list() {
        assert_eq!((token("mira #com"), token("/rev"), token("mira #com "), token("a#b"), token("src/x"), token("/a/b"), token("")), (Some(('#', "com")), Some(('/', "rev")), None, None, None, None, None));
        assert_eq!((token("revisa PR #12"), token("revisa PR #")), (None, Some(('#', ""))));
        assert_eq!(without("mira #com"), "mira ");
        let all: Vec<Entry> = ["/p/el-cometa", "/p/Cometa", "/p/otro"].map(|p| Entry::Project(PathBuf::from(p))).into();
        let found = |typed: &str| search(typed, all.clone()).iter().map(Entry::name).collect::<Vec<_>>();
        assert_eq!(found("com"), ["Cometa", "el-cometa"]);
        assert_eq!((found("comrta"), found("zzz")), (vec!["Cometa".to_owned()], vec![]));
    }
}
