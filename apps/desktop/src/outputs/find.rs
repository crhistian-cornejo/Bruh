//! What the viewers of documents share: where a link points inside a file, and the bar that searches in it.
use crate::{look::*, sides::action};
use gpui_component::Sizable as _;
use gpui::{prelude::*, *};
use gpui_component::input::{Input, InputEvent, InputState};
use std::{path::{Path, PathBuf}, time::Duration};

/// The place of a document that a citation names: `#page=12&find=…`, `#sheet=Ventas&cell=B7`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Target { /// From 1, as people say it.
    pub page: Option<usize>, /// Of a file of code, from 1.
    pub line: Option<usize>, pub find: String, pub sheet: String, pub cell: String }
impl Target {
    pub fn read(anchor: &str) -> Target {
        let mut out = Target::default();
        for part in anchor.split('&') {
            let Some((name, value)) = part.split_once('=') else { continue };
            let value = crate::cards::document::unescape(&value.replace('+', " ")).trim().to_owned();
            match name { "page" => out.page = value.parse().ok().filter(|p| *p > 0), "line" => out.line = value.parse().ok().filter(|p| *p > 0), "find" | "search" => out.find = value, "sheet" => out.sheet = value, "cell" | "range" => out.cell = value, _ => {} }
        }
        out
    }
    pub fn is_empty(&self) -> bool { *self == Target::default() }
    /// What its chip says: «p. 12», «Ventas!B7».
    pub fn said(&self) -> String {
        match (self.page, self.sheet.is_empty(), self.cell.is_empty()) {
            (Some(p), ..) => tf!("p. {p}", p = p), (_, false, false) => format!("{}!{}", self.sheet, self.cell), (_, false, true) => self.sheet.clone(), (_, true, false) => self.cell.clone(), _ => String::new(),
        }
    }
}
/// A link to a file of the disk, and the place it names. A name may carry a `#` of its own.
pub fn place(url: &str) -> Option<(PathBuf, Target)> {
    let raw = url.strip_prefix("file://").unwrap_or(url);
    // `file:///C:/…` on Windows.
    let raw = if cfg!(windows) { raw.strip_prefix('/').filter(|r| r.as_bytes().get(1) == Some(&b':')).unwrap_or(raw) } else { raw };
    let path = |t: &str| PathBuf::from(crate::cards::document::unescape(t));
    let whole = path(raw);
    if !whole.is_absolute() { return None; }
    if whole.exists() { return Some((whole, Target::default())); }
    let (file, anchor) = raw.rsplit_once('#')?;
    let file = path(file);
    file.exists().then(|| (file, Target::read(anchor)))
}
/// Whether a link is to that file, whatever place of it it names. The disk is not asked: it is looked at on every frame.
pub fn names(url: &str, path: &Path) -> bool {
    let Some(raw) = url.strip_prefix("file://") else { return false };
    let raw = if cfg!(windows) { raw.strip_prefix('/').filter(|r| r.as_bytes().get(1) == Some(&b':')).unwrap_or(raw) } else { raw };
    raw.rsplit_once('#').is_some_and(|(file, _)| Path::new(&crate::cards::document::unescape(file)) == path)
}
/// Whether it is read beside the chat with its pages or its cells.
pub fn paged(path: &Path) -> bool { matches!(bruh_papers::kind(path), Some(bruh_papers::Kind::Pdf | bruh_papers::Kind::Sheet)) }

/// The yellow of a marker, over paper that is always white or over the window.
pub fn marker(now: bool) -> Hsla { if now { hsla(0.105, 1.0, 0.55, 0.55) } else { hsla(0.14, 1.0, 0.55, 0.36) } }

/// What is looked for, how many places say it and which one is seen.
pub struct Find { pub input: Entity<InputState>, pub said: String, pub count: usize, pub at: usize, pub open: bool, pub busy: bool, turn: u64, quiet: bool, hint: &'static str, lang: bruh_lang::Lang, _sub: Subscription }
/// What a viewer does when the search changes.
pub trait Finder: Sized + 'static {
    fn find(&mut self) -> &mut Find;
    /// Looks for it away from the window and calls `Find::done`.
    fn look(&mut self, what: String, turn: u64, cx: &mut Context<Self>);
    fn go(&mut self, at: usize, cx: &mut Context<Self>);
}
impl Find {
    pub fn new<V: Finder>(hint: &'static str, window: &mut Window, cx: &mut Context<V>) -> Find {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(bruh_lang::tr(hint)));
        let sub = cx.subscribe_in(&input, window, |v: &mut V, input, e: &InputEvent, _, cx| match e {
            InputEvent::Change => {
                let said = input.read(cx).value().trim().to_owned();
                let f = v.find();
                if f.said == said { return; }
                (f.open, f.said) = (!std::mem::take(&mut f.quiet), said);
                search(v, 140, cx);
            }
            InputEvent::PressEnter { shift, .. } => { let back = *shift; step(v, if back { -1 } else { 1 }, cx) }
            _ => {}
        });
        Find { input, said: String::new(), count: 0, at: 0, open: false, busy: false, turn: 0, quiet: false, hint, lang: bruh_lang::now(), _sub: sub }
    }
    /// The placeholder is set once: it is written again when the language changes.
    pub fn follow<V: 'static>(&mut self, window: &mut Window, cx: &mut Context<V>) {
        if self.lang == bruh_lang::now() { return; }
        self.lang = bruh_lang::now();
        let hint = bruh_lang::tr(self.hint);
        self.input.update(cx, |i, cx| i.set_placeholder(hint, window, cx));
    }
    /// An answer to an older question changes nothing.
    pub fn done(&mut self, turn: u64, count: usize) -> bool { if turn != self.turn { return false; } (self.count, self.busy, self.at) = (count, false, 0); true }
}
fn search<V: Finder>(v: &mut V, wait: u64, cx: &mut Context<V>) {
    let f = v.find();
    f.turn += 1;
    let turn = f.turn;
    if f.said.is_empty() { (f.count, f.at, f.busy) = (0, 0, false); v.look(String::new(), turn, cx); return cx.notify(); }
    f.busy = true;
    cx.notify();
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(Duration::from_millis(wait)).await;
        let _ = this.update(cx, |v, cx| if v.find().turn == turn { let what = v.find().said.clone(); v.look(what, turn, cx) });
    }).detach();
}
/// Looks for what a citation names, without the list of the rest.
pub fn seek<V: Finder>(v: &mut V, what: &str, window: &mut Window, cx: &mut Context<V>) {
    let f = v.find();
    (f.quiet, f.open) = (true, false);
    if f.said == what { f.quiet = false; let turn = f.turn + 1; f.turn = turn; return v.look(what.to_owned(), turn, cx); }
    f.said = what.to_owned();
    let input = f.input.clone();
    input.update(cx, |i, cx| i.set_value(what.to_owned(), window, cx));
    v.find().quiet = false;
    search(v, 0, cx);
}
pub fn step<V: Finder>(v: &mut V, by: i32, cx: &mut Context<V>) {
    let f = v.find();
    if f.count == 0 { return; }
    let at = (f.at as i32 + by).rem_euclid(f.count as i32) as usize;
    f.at = at;
    v.go(at, cx);
    cx.notify();
}
/// The field with its count and its arrows. `most` is where the search stops counting.
pub fn bar<V: Finder>(f: &Find, most: usize, cx: &mut Context<V>) -> Div {
    let l = Look::of(cx);
    let words = if f.said.is_empty() || f.busy { String::new() } else if f.count == 0 { t!("Nada").into() } else { tf!("{at} de {count}{more}", at = f.at + 1, count = f.count, more = if f.count == most { "+" } else { "" }) };
    let some = f.count > 0;
    div().h(px(34.0)).flex_none().flex().items_center().gap(px(2.0)).pl(px(11.0)).pr(px(4.0)).rounded(px(10.0)).bg(l.ink.opacity(0.055))
        .child(glyph("search", 14.0, l.soft))
        .child(div().flex_1().min_w_0().text_size(px(12.5)).on_key_down(cx.listener(|v: &mut V, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" && !v.find().said.is_empty() {
            let input = v.find().input.clone();
            input.update(cx, |i, cx| i.set_value("", window, cx));
            cx.stop_propagation();
        })).child(Input::new(&f.input).appearance(false).xsmall()))
        .when(!words.is_empty(), |d| d.child(div().flex_none().px(px(4.0)).text_size(px(11.0)).text_color(l.soft).font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))).child(words)))
        .when(some, |d| d
            .child(action("find-back", "chevron-up", t!("Anterior  ⇧↩"), false, cx).size(px(26.0)).on_click(cx.listener(|v: &mut V, _, _, cx| step(v, -1, cx))))
            .child(action("find-next", "chevron-down", t!("Siguiente  ↩"), false, cx).size(px(26.0)).on_click(cx.listener(|v: &mut V, _, _, cx| step(v, 1, cx))))
            .child(action("find-list", "list", if f.open { t!("Ocultar los resultados") } else { t!("Ver los resultados") }, f.open, cx).size(px(26.0)).on_click(cx.listener(|v: &mut V, _, _, cx| { let f = v.find(); f.open = !f.open; cx.notify(); }))))
}
/// A result: where it is and the words around it, with the ones that were looked for in bold.
pub fn result<V: Finder>(n: usize, place: String, around: String, hit: std::ops::Range<usize>, now: bool, wide: f32, cx: &mut Context<V>) -> AnyElement {
    let l = Look::of(cx);
    div().id(("hit", n)).w_full().h(px(30.0)).flex().items_center().gap(px(8.0)).px(px(9.0)).rounded(px(8.0)).cursor_pointer().when(now, |d| d.bg(l.ink.opacity(0.08))).hover(|s| s.bg(l.ink.opacity(0.1)))
        .child(div().flex_none().w(px(wide)).truncate().text_size(px(11.0)).text_color(l.soft).child(place))
        .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).child(StyledText::new(around).with_highlights([(hit, HighlightStyle { font_weight: Some(FontWeight::BOLD), background_color: Some(marker(false)), ..Default::default() })])))
        .on_click(cx.listener(move |v: &mut V, _, _, cx| { v.find().at = n; v.go(n, cx); cx.notify(); })).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Target, place};
    use std::path::Path;
    #[test]
    fn a_citation_says_where() {
        let t = Target::read("page=12&find=texto%20exacto");
        assert_eq!((t.page, t.find.as_str(), t.said().as_str()), (Some(12), "texto exacto", "p. 12"));
        assert_eq!(Target::read("sheet=Ventas&cell=B7").said(), "Ventas!B7");
        assert!(Target::read("L20").is_empty());
        let folder = std::env::temp_dir().join(format!("bruh-cita-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (plain, odd) = (folder.join("un informe.pdf"), folder.join("a#1.pdf"));
        for f in [&plain, &odd] { std::fs::write(f, "x").unwrap(); }
        let url = |p: &Path| { let p = p.to_string_lossy().replace('\\', "/").replace(' ', "%20"); format!("file://{}{p}", if p.starts_with('/') { "" } else { "/" }) };
        assert_eq!(place(&format!("{}#page=3", url(&plain))), Some((plain.clone(), Target { page: Some(3), ..Target::default() })));
        assert_eq!(place(&url(&odd)), Some((odd.clone(), Target::default())));
        assert_eq!((place("informe.pdf#page=3"), place(&format!("{}x", url(&plain)))), (None, None));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
