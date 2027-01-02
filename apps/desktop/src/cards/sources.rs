//! Under an answer, where it came from: the documents it cites, a line for each with its pages or cells to go to, and the pages of
//! the internet that were looked at for it, folded.
use crate::{feel::{tap, tint}, look::*, speech::webs as seen, outputs::find::{Target, place}, speech::tip::Named as _};
use gpui::{prelude::*, *};
use bruh_core::webs::Web;
use std::path::PathBuf;

/// The most places of one file that are shown.
const MOST: usize = 6;
pub struct Source { file: PathBuf, places: Vec<(String, String)>, more: usize }

/// The links of the answer that name a place inside a file that is there.
pub fn found(text: &str) -> Vec<Source> {
    let mut all: Vec<Source> = vec![];
    for piece in text.split("](file://").skip(1) {
        let Some((rest, _)) = piece.split_once(')').filter(|(r, _)| r.contains('#') && !r.contains('\n')) else { continue };
        let url = format!("file://{rest}");
        let Some((file, target)) = place(&url).filter(|(_, t)| !t.is_empty()) else { continue };
        let said = Target::said(&target);
        let said = if said.is_empty() { format!("«{}»", target.find.chars().take(24).collect::<String>()) } else { said };
        let at = all.iter().position(|s| s.file == file).unwrap_or_else(|| { all.push(Source { file, places: vec![], more: 0 }); all.len() - 1 });
        let source = &mut all[at];
        if source.places.iter().any(|p| p.0 == said) { continue; }
        if source.places.len() == MOST { source.more += 1; } else { source.places.push((said, url)); }
    }
    all.truncate(6);
    all
}
/// A document that an answer cites: the first place it names, how many, and how many of them do not agree.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cited { pub path: String, pub url: String, pub places: usize, pub wrong: usize }
/// Only what is read as a document: a line of code that is linked has its own way to be seen. `failed` are the links whose
/// citation was looked at and does not agree: the first of them is the one to go to.
pub(super) fn cited(all: &[Source], failed: &[&str]) -> Vec<Cited> {
    use bruh_papers::Kind;
    all.iter().filter(|s| matches!(bruh_papers::kind(&s.file), Some(Kind::Pdf | Kind::Sheet | Kind::Words | Kind::Slides))).filter_map(|s| {
        let bad: Vec<&&str> = failed.iter().filter(|u| crate::outputs::find::names(u, &s.file)).collect();
        let url = bad.first().map(|u| u.to_string()).or_else(|| s.places.first().map(|p| p.1.clone()))?;
        Some(Cited { path: s.file.to_string_lossy().into_owned(), url, places: s.places.len() + s.more, wrong: bad.len() })
    }).collect()
}
pub fn row(all: &[Source], id: &str, cx: &mut App) -> Option<AnyElement> {
    if all.is_empty() { return None; }
    let l = Look::of(cx);
    let lines: Vec<AnyElement> = all.iter().enumerate().map(|(n, s)| {
        let name = s.file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let (answer, file) = (id.to_owned(), s.file.clone());
        div().id(SharedString::from(format!("src-l-{id}-{n}"))).w_full().flex().flex_wrap().items_center().gap(px(4.0))
            // What comes from it lights in the answer, as with a page of the internet.
            .on_hover(move |on, _, cx| seen::point_at_file(&answer, on.then_some(file.as_path()), cx))
            .child(div().max_w(px(230.0)).flex().items_center().gap(px(6.0)).pr(px(4.0)).child(super::files::mark(&s.file, 17.0, cx)).child(div().min_w_0().truncate().text_size(px(12.0)).line_height(px(16.0)).font_weight(FontWeight::MEDIUM).child(name)))
            .children(s.places.iter().enumerate().map(|(k, (said, url))| {
                let (words, url, tip) = (SharedString::from(said.clone()), url.clone(), SharedString::from(tf!("Abrir en {said}", said = said)));
                tap(SharedString::from(format!("src-{id}-{n}-{k}")), move |p, _, _| div().h(px(22.0 * p.scale)).max_w(px(190.0)).px(px(8.0 * p.scale)).flex().items_center().rounded(crate::look::corner::BUTTON).border(px(0.5)).border_color(l.ink.opacity(0.13)).bg(l.ink.opacity(0.04 + 0.07 * p.light))
                    .text_size(px(11.5 * p.scale)).line_height(px(15.0)).text_color(tint(l.soft, l.ink, p.light)).child(div().min_w_0().truncate().child(words)))
                    .h(px(22.0)).says(tip.clone(), "").aria_label(tip).on_click(move |click, window, cx| super::follow(&url, click, window, cx))
            })).when(s.more > 0, |d| d.child(div().text_size(px(11.5)).text_color(l.soft).child(tf!("y {} más", s.more)))).into_any_element()
    }).collect();
    Some(div().w_full().mt(px(5.0)).pt(px(8.0)).border_t_1().border_color(l.ink.opacity(0.08)).flex().flex_col().gap(px(6.0)).children(lines).into_any_element())
}

/// The most pages that were only looked at.
const LOOKED: usize = 12;
/// The pages of the internet: their icons and how many, and under them each one, that lights up what it holds up in the answer.
pub fn webs(all: &[(Web, usize)], open: bool, id: &str, cx: &mut Context<super::Answer>) -> Option<AnyElement> {
    if all.is_empty() { return None; }
    let l = Look::of(cx);
    let cited = all.iter().filter(|w| w.1 > 0).count();
    // The icons of the ones it cites; of an answer that cites none, of the ones it looked at.
    let icons: Vec<Web> = all.iter().filter(|w| cited == 0 || w.1 > 0).map(|w| w.0.clone()).collect();
    let words = SharedString::from(seen::summary(all));
    let (stack, chev) = (seen::stack(format!("webs-{id}"), &icons, 18.0), crate::speech::chevron(format!("webs-c-{id}"), open, 10.0, l.soft, 0.0, 90.0));
    let said = words.clone();
    let head = tap(SharedString::from(format!("webs-head-{id}")), move |p, _, _| div().h(px(32.0)).flex().items_center().gap(px(8.0)).text_size(px(12.5)).line_height(px(16.0)).text_color(tint(l.soft, l.ink, p.light))
        .child(stack.fan(p.light > 0.5)).child(said).child(chev)).aria_label(words).on_click(cx.listener(|a, _, _, cx| { a.listed = !a.listed; cx.notify(); }));
    let shown: Vec<(Web, usize)> = all.iter().take(cited + LOOKED).cloned().collect();
    let (more, answer) = (all.len() - shown.len(), id.to_owned());
    let list = drawer(SharedString::from(format!("webs-in-{id}")), open, move |_, _| div().w_full().pt(px(4.0)).flex().flex_col().children(shown.into_iter().enumerate().map(|(n, (web, times))| {
        let side = match times { 0 => t!("Solo consultada").to_owned(), 1 => t!("Citada").to_owned(), n => tf!("Citada {n} veces", n = n) };
        let (answer, url) = (answer.clone(), web.url.clone());
        div().id(SharedString::from(format!("webs-r-{answer}-{n}"))).w_full().when(times == 0, |d| d.opacity(0.72))
            // What it holds up lights in the answer.
            .when(times > 0, |d| d.on_hover(move |on, _, cx| seen::point_at(&answer, on.then_some(url.as_str()), cx)))
            .child(seen::row(format!("webs-{n}-{}", web.url).into(), &web, Some(side), l))
    })).when(more > 0, |d| d.child(div().px(px(8.0)).pt(px(3.0)).text_size(px(11.5)).text_color(l.soft).child(tf!("y {} más", more)))).into_any_element());
    Some(div().w_full().mt(px(3.0)).flex().flex_col().items_start().child(head).child(list).into_any_element())
}

#[cfg(test)]
mod tests {
    #[test]
    fn each_file_once_with_its_places() {
        let file = std::env::temp_dir().join(format!("bruh-fuentes-{}.pdf", std::process::id()));
        std::fs::write(&file, "x").unwrap();
        let path = file.to_string_lossy().replace('\\', "/").replace(' ', "%20");
        let url = format!("file://{}{path}", if path.starts_with('/') { "" } else { "/" });
        let all = super::found(&format!("Sube [p. 3]({url}#page=3&find=renta) y baja [p. 7]({url}#page=7). Otra vez [aquí]({url}#page=3). Suelto: [doc]({url}), [no está](file:///nada.pdf#page=1)"));
        // Its sheet goes to the first place, and to the one that does not agree when there is one.
        let bad = format!("{url}#page=7");
        let (well, badly) = (super::cited(&all, &[]), super::cited(&all, &[&bad, "https://a.es/x"]));
        assert_eq!((well[0].places, well[0].wrong, well[0].url.contains("page=3")), (2, 0, true));
        assert_eq!((badly[0].wrong, badly[0].url.as_str()), (1, bad.as_str()));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].places.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["p. 3", "p. 7"]);
    }
}
