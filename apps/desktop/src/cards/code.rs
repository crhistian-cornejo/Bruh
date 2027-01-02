//! Code with its language, colours and a button to copy it (`Code.swift`, `ReplyText.swift`). The reading of the colours
//! is in the crate `bruh_code`, which the phone uses too.
use super::Answer;
use bruh_core::review::Pair;
pub use bruh_code::{Tone, ink, language};
use crate::{feel::tap, look::*, room::Room, speech::tip::Named as _};
use gpui::{prelude::*, *};
use std::{ops::Range, sync::atomic::{AtomicBool, Ordering}};

/// The colours of the system the Swift app paints with, by night and by day.
pub fn colour(tone: Tone, dark: bool, l: Look) -> Hsla { bruh_code::hex(tone, dark).map_or(l.soft, |c| rgb(c).into()) }

/// The colours of one column of a diff, row by row, each run between two gaps read whole.
pub fn column(pairs: &[Pair], old: bool, language: &str) -> Vec<Vec<(Range<usize>, Tone)>> {
    bruh_code::column(pairs.iter().map(|p| (!p.gap()).then(|| if old { &p.left } else { &p.right }.as_ref().map(|line| line.shown.as_str()))), language)
}

/// Whether a line longer than its place goes on under it. When it does not, it is followed sideways.
static WRAPS: AtomicBool = AtomicBool::new(true);
pub fn wraps() -> bool { WRAPS.load(Ordering::Relaxed) }
pub fn read_wrap(room: &Room) { WRAPS.store(room.body.prefs.on("wrapLines", true), Ordering::Relaxed); }
pub fn turn_wrap(room: &mut Room, cx: &mut Context<Room>) {
    room.body.prefs.set("wrapLines", !wraps());
    read_wrap(room);
    // The rows of the conversation and of the changes are of another height.
    room.remeasure();
    crate::review::stale(room);
    cx.refresh_windows();
}

pub struct Code { pub text: SharedString, pub language: String, pub spans: Vec<(Range<usize>, Tone)> }
impl Code {
    pub fn new(text: String, language: &str) -> Code {
        let spans = ink(&text, language, 12_000);
        Code { text: text.into(), language: language.into(), spans }
    }
}

pub fn mono() -> &'static str { if cfg!(windows) { "Consolas" } else { "Menlo" } }
pub(crate) const TINT: f32 = 0.03;
/// The text with its colours.
pub fn coloured(text: SharedString, spans: &[(Range<usize>, Tone)], cx: &App) -> StyledText {
    let l = Look::of(cx);
    let dark = l.paper.l < 0.5;
    StyledText::new(text).with_highlights(spans.iter().map(|(r, t)| (r.clone(), HighlightStyle { color: Some(crate::scenery::over_scene(colour(*t, dark, l), cx)), ..Default::default() })))
}

/// Words written to be read, as a long prompt: they wrap. Code and drawings made of signs keep their lines.
pub fn prose(language: &str, text: &str) -> bool {
    matches!(language, "" | "text" | "txt" | "plaintext" | "plain" | "prompt" | "markdown" | "md" | "email") && !drawn(text)
}
/// A drawing made of signs: parted, it says nothing.
fn drawn(text: &str) -> bool { text.contains(['│', '├', '└', '┌', '─']) || text.lines().filter(|l| l.trim_start().starts_with('|')).count() > 1 }

/// The frame of a piece of code: its language and what can be done with it over the code itself.
fn framed(at: impl Into<ElementId>, code: &Code, side: Div, under: Vec<AnyElement>, cx: &App) -> Div {
    let l = Look::of(cx);
    let name = if code.language.is_empty() { t!("Texto").to_owned() } else { code.language.clone() };
    let wraps = wraps() && !drawn(&code.text) || prose(&code.language, &code.text);
    let inner = div().px(px(9.0)).py(px(7.0)).font_family(mono()).text_size(px(crate::coding::sized(12.0))).line_height(px(crate::coding::sized(17.0))).child(coloured(code.text.clone(), &code.spans, cx));
    let body = if wraps { inner.w_full().min_w_0().into_any_element() }
        else { div().id(at).w_full().flex().overflow_x_scroll().restrict_scroll_to_axis().child(inner.flex_none().whitespace_nowrap()).into_any_element() };
    div().w_full().min_w_0().flex().flex_col().rounded(px(12.0)).bg(l.ink.opacity(TINT)).border_1().border_color(l.ink.opacity(0.11)).overflow_hidden()
        .child(div().flex().items_center().justify_between().px(px(9.0)).py(px(5.0)).bg(l.ink.opacity(0.05)).child(div().text_size(px(10.5)).line_height(px(14.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).flex().items_center().gap(px(6.0)).children(crate::speech::brand::tongue(&code.language, 14.0, cx)).child(name)).child(side))
        .children(under)
        .child(body)
}
/// The same box for an answer that is still being written, and for what is not held by one.
pub fn boxed(id: &SharedString, code: &Code, cx: &App) -> AnyElement {
    let side = div().flex().items_center().child(super::copy::head(format!("copy {id}"), code.text.clone()));
    framed(SharedString::from(format!("code {id}")), code, side, vec![], cx).into_any_element()
}
/// A source shown as it was written, under a name.
pub fn plain(id: SharedString, name: &str, text: &str, cx: &App) -> AnyElement { boxed(&id, &Code { text: text.to_owned().into(), language: name.into(), spans: vec![] }, cx) }

/// A page that can be set going, and not a piece of one.
fn page(code: &Code) -> bool {
    if !matches!(code.language.to_lowercase().as_str(), "html" | "htm") { return false; }
    let low = code.text.to_lowercase();
    ["<!doctype html", "<html", "<body", "<script", "<style", "<canvas"].iter().any(|t| low.contains(t))
}
/// Sets the page of a block going beside the chat.
fn play(at: usize, text: SharedString) -> impl IntoElement {
    tap(("play-code", at), move |p, _, cx| { let l = Look::of(cx); div().flex().items_center().gap(px(4.0)).text_size(px(10.5 * p.scale)).line_height(px(14.0)).font_weight(FontWeight::MEDIUM).text_color(crate::feel::tint(l.soft, l.ink, p.light))
        .child(glyph("play", 13.0 * p.scale, l.soft)).child(t!("Ver en marcha")) })
        .on_click(move |_, window, cx| crate::outputs::play(&text, window, cx))
}

pub fn block(at: usize, code: &Code, copied: bool, answer: &str, cx: &mut Context<Answer>) -> AnyElement {
    // Only shell can be run. The same command in another answer is another one.
    let run = bruh_core::term::commands(&code.text, &code.language).map(|command| (bruh_system::shell::mark(&format!("{answer}\n{command}")), command));
    let l = Look::of(cx);
    let text = code.text.clone();
    let entity = cx.entity();
    let copy = tap(("copy-code", at), move |p, _, _| {
        div().flex().items_center().gap(px(4.0)).text_size(px(10.5 * p.scale)).line_height(px(14.0)).font_weight(FontWeight::MEDIUM).text_color(crate::feel::tint(l.soft, l.ink, p.light))
            .child(glyph(if copied { "check" } else { "copy" }, 14.0 * p.scale, l.soft)).child(if copied { t!("Copiado") } else { t!("Copiar") })
    }).on_click(move |_, _, cx| { crate::shortcuts::copy(text.to_string(), cx); entity.update(cx, |a, cx| a.flash(at, cx)); });
    // Only over a code that would not fit: in the rest it would change nothing.
    let long = !prose(&code.language, &code.text) && !drawn(&code.text) && code.text.lines().any(|l| l.chars().count() > 60);
    let on = wraps();
    let wrap = long.then(|| tap(("wrap-code", at), move |p, _, _| div().size(px(14.0)).flex().items_center().justify_center().child(glyph("text-wrap", 14.0 * p.scale, crate::feel::tint(if on { l.soft } else { l.faint }, l.ink, p.light))))
        .says(if on { t!("No ajustar las líneas") } else { t!("Ajustar las líneas") }, "")
        .on_click(|_, _, cx| if let Some(room) = super::shelf(cx).room.clone() { let _ = room.update(cx, turn_wrap); }));
    let side = div().flex().items_center().gap(px(8.0)).children(wrap).children(run.as_ref().map(|(mark, command)| div().pr(px(8.0)).child(crate::terminal::run_button(mark.clone(), command.clone(), cx)))).child(copy);
    let side = if page(code) { div().flex().items_center().gap(px(8.0)).child(play(at, code.text.clone())).child(side) } else { side };
    let under = run.map(|(mark, command)| crate::terminal::run_under(&mark, &command, cx)).unwrap_or_default().into_iter().map(IntoElement::into_any_element).collect();
    framed(("code", at), code, side, under, cx).into_any_element()
}

#[cfg(test)]
mod tests;
