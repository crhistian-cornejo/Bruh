//! What «#» and «/» offer over the field while they are typed: the projects and the skills (`SuggestionList`). One light goes
//! from row to row, the arrows move it and Tab or Return takes the one lit. «@» is apart, with the agents.
use super::menu_view::shade;
use crate::feel::{Moving, glide};
use crate::look::{Look, glyph};
use crate::room::Room;
use bruh_core::skills::Skill;
use gpui::{prelude::*, *};
use std::path::PathBuf;

/// The list over the field, for skills, projects and agents alike: the regular material with its hairline and shadow.
pub fn sheet(l: &Look) -> Div {
    div().p(px(8.0)).flex().flex_col().gap(px(5.0)).rounded(px(15.0)).border_1().border_color(l.ink.opacity(0.12)).text_color(l.ink)
        .child(crate::frost::frosted(15.0, 1.0, l.paper.l < 0.5, vec![shade(0.25, 12.0, 4.0)]))
        .child(crate::finish::lip(15.0, -1.0, crate::finish::edge_light(l)))
}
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
pub enum Entry { Project(PathBuf), Skill(Skill), /** A question beside the conversation. */ Aside, /** Another one that comes out of it. */ Thread }
impl Entry {
    pub fn name(&self) -> String {
        match self { Entry::Project(path) => path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), Entry::Skill(s) => s.short().into(), Entry::Aside => "side".into(), Entry::Thread => "hilo".into() }
    }
    fn detail(&self) -> String {
        match self { Entry::Project(path) => path.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), Entry::Skill(s) => s.detail().into(), Entry::Aside => t!("Pregunta al margen").into(), Entry::Thread => t!("Hilo aparte, con lo hablado aquí").into() }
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

pub struct Suggest { pub mark: char, pub items: Vec<Entry>, pub at: usize, spot: Moving, scroll: ScrollHandle }
impl Default for Suggest { fn default() -> Self { Suggest { mark: '#', items: vec![], at: 0, spot: Moving::new(0.0), scroll: ScrollHandle::new() } } }

impl Suggest {
    pub fn step(&mut self, by: i32) { if !self.items.is_empty() { self.at = (self.at as i32 + by).rem_euclid(self.items.len() as i32) as usize; self.scroll.scroll_to_item(self.at + 1); } }
    pub fn view(&mut self, loading: bool, window: &mut Window, cx: &mut Context<Room>) -> Div {
        let l = Look::of(cx);
        let place = self.at as f32 * 34.0;
        if cx.reduce_motion() { self.spot.jump(place) } else { self.spot.to(place, glide()) }
        if self.spot.moving() { window.request_animation_frame(); }
        let rows = self.items.iter().enumerate().map(|(i, entry)| {
            crate::feel::stir(("suggestion", i), div().id(("suggestion", i)).h(px(32.0)).px(px(8.0)).flex().flex_none().items_center().gap(px(8.0)).cursor_pointer()
                .child(div().size(px(24.0)).flex_none().flex().items_center().justify_center().child(glyph(match entry { Entry::Project(_) => "folder", Entry::Skill(_) => "toolbox", Entry::Aside => "messages-square", Entry::Thread => "git-fork" }, 18.0, l.ink)))
                .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).child(entry.name()))
                .child(div().flex_none().max_w(px(180.0)).truncate().text_size(px(10.0)).text_color(l.soft).child(entry.detail()))
                .on_mouse_move(cx.listener(move |room, _, _, cx| if room.parts.typing.suggest.at != i { room.parts.typing.suggest.at = i; cx.notify(); }))
                .on_click(cx.listener(move |room, _, window, cx| { room.parts.typing.suggest.at = i; super::take_suggestion(room, window, cx) })))
        }).collect::<Vec<_>>();
        let (count, empty) = (rows.len(), rows.is_empty());
        let head = div().px(px(6.0)).flex().items_center().gap(px(8.0))
            .child(div().flex_1().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(if self.mark == '#' { t!("Proyectos") } else { "Skills" }))
            .when(loading && self.mark == '/', |d| d.child(crate::scenery::loops::spinner("skills-loading", l.soft)))
            .child(div().text_size(px(10.0)).text_color(l.soft).child(t!("↑ ↓  Elegir    ⇥  Añadir")));
        // The light is the first child, so the rows are one further on.
        let list = div().id("suggestions").relative().h(px((count as f32 * 34.0).min(186.0))).overflow_y_scroll().track_scroll(&self.scroll).flex().flex_col().gap(px(2.0))
            .child(div().absolute().left_0().w_full().top(px(self.spot.value())).h(px(32.0)).rounded(px(9.0)).bg(l.ink.opacity(0.1)))
            .children(rows);
        sheet(&l)
            .child(head)
            .map(|d| if empty { d.child(div().py(px(8.0)).flex().justify_center().text_size(px(13.0)).text_color(l.soft).child(if self.mark == '#' { t!("Sin proyectos. Revisa la raíz en Ajustes.") } else { t!("Sin coincidencias") })) } else { d.child(list) })
    }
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
