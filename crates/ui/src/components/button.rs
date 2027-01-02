//! What is pressed: a button with its words, its drawing or both, and one that is only its drawing.
use crate::{icons::icon, motion::{Press, Tap, tap, tint}, theme::{Look, glass}};
use gpui::{prelude::*, *};

/// The measures of a button. A screen takes one of these, so that the ones of a line stand level.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Frame {
    pub tall: f32, pub least: f32, pub pad: f32, pub words: f32, /** Of its line of words, when it is not the usual one. */ pub line: Option<f32>, /** None is the one of the words around it. */ pub weight: Option<FontWeight>,
    /// None is a capsule.
    pub corner: Option<f32>, pub icon: f32, /** With a hair around it. */ pub edge: bool, /** The whole button sinks; otherwise its words, and its ground fills the place it is given. */ pub sinks: bool,
}
impl Frame {
    /// On its own, as the ones that answer a card.
    pub const REGULAR: Frame = Frame { tall: 30.0, least: 0.0, pad: 13.0, words: 13.0, line: None, weight: Some(FontWeight::MEDIUM), corner: None, icon: 16.0, edge: false, sinks: true };
    /// At the right of a row.
    pub const ROW: Frame = Frame { tall: 28.0, least: 28.0, pad: 11.0, words: 12.5, line: None, weight: Some(FontWeight::MEDIUM), corner: Some(9.0), icon: 14.0, edge: false, sinks: false };
    /// The one that ends a form.
    pub const DONE: Frame = Frame { pad: 13.0, weight: Some(FontWeight::SEMIBOLD), ..Frame::ROW };
    /// In a line of tools.
    pub const TOOL: Frame = Frame { tall: 28.0, least: 0.0, pad: 10.0, words: 12.5, line: None, weight: Some(FontWeight::MEDIUM), corner: Some(9.0), icon: 14.0, edge: true, sinks: true };
    /// Inside a dense panel.
    pub const SMALL: Frame = Frame { tall: 20.0, least: 0.0, pad: 10.0, words: 11.0, line: Some(14.0), weight: None, corner: Some(5.0), icon: 12.0, edge: false, sinks: false };
    /// Under a message.
    pub const CAPSULE: Frame = Frame { tall: 28.0, least: 0.0, pad: 11.0, words: 12.0, line: Some(16.0), weight: Some(FontWeight::MEDIUM), corner: None, icon: 11.0, edge: false, sinks: true };
}

/// How much a button calls.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone { /// The one that is expected, in the colour the user chose.
    Main, /// The same in another colour: its ground and its words.
    Fill(Hsla, Hsla), /// In the ink of the text.
    Ink, /// A light patch.
    Soft, /// The grey of the system.
    Grey, /// A hair around it.
    Outline }
impl Tone {
    /// Its ground, its edge and its words, for how it is being pressed.
    fn paint(self, l: &Look, p: Press) -> (Hsla, Hsla, Hsla) {
        let none = l.ink.opacity(0.0);
        match self {
            Tone::Main => Tone::Fill(l.main, l.on_main).paint(l, p),
            Tone::Fill(ground, words) => (ground.opacity(1.0 - 0.1 * p.light), none, words),
            Tone::Ink => (l.ink.opacity(if p.held { 0.75 } else { 0.92 + 0.08 * p.light }), none, l.paper),
            Tone::Soft => (tint(l.lift, l.line, p.light), none, l.ink),
            Tone::Grey => (l.ink.opacity(0.08 + 0.04 * p.light + if p.held { 0.05 } else { 0.0 }), none, l.ink),
            Tone::Outline => (raised(l), l.ink.opacity(0.11 + 0.08 * p.light), l.ink),
        }
    }
}
/// The ground of what stands a little over the page: a lighter patch by night, and white by day.
pub fn raised(l: &Look) -> Hsla { if l.paper.l < 0.5 { l.lift } else { l.float } }

/// A button. It lights under the pointer, sinks under the finger and its icon moves. It takes `on_click`, `says`, `aria_label` and
/// the sizes of its place as any other element.
#[derive(IntoElement)]
pub struct Button { tap: Tap, words: SharedString, icon: Option<SharedString>, frame: Frame, tone: Tone, ink: Option<Hsla> }
impl Button {
    pub fn new(id: impl Into<ElementId>, words: impl Into<SharedString>) -> Button {
        let words = words.into();
        Button { tap: tap(id, |_, _, _| div()).aria_label(words.clone()), words, icon: None, frame: Frame::REGULAR, tone: Tone::Soft, ink: None }.frame(Frame::REGULAR)
    }
    /// Before its size or its corners are changed by hand: it sets both.
    pub fn frame(mut self, frame: Frame) -> Button {
        self.frame = frame;
        self.tap = self.tap.h(px(frame.tall)).min_w(px(frame.least));
        self
    }
    pub fn tone(mut self, tone: Tone) -> Button { self.tone = tone; self }
    /// Another colour for its words, as the red of what cannot be undone.
    pub fn ink(mut self, ink: Hsla) -> Button { self.ink = Some(ink); self }
    /// Before its words, or alone when it has none.
    pub fn icon(mut self, name: impl Into<SharedString>) -> Button { self.icon = Some(name.into()).filter(|n: &SharedString| !n.is_empty()); self }
    /// There is nothing to press yet.
    pub fn dim(mut self, on: bool) -> Button { if on { self.tap = self.tap.opacity(0.4).cursor_default(); } self }
    /// It is reached with Tab, and says so around it.
    pub fn reached(mut self, cx: &App) -> Button {
        let ring = Look::of(cx).ink.opacity(0.18);
        let corner = self.frame.corner.map_or(crate::theme::corner::BUTTON, px);
        self.tap = self.tap.rounded(corner).focusable().tab_stop(true).focus_visible(move |s| s.bg(ring));
        self
    }
}
impl Styled for Button { fn style(&mut self) -> &mut StyleRefinement { self.tap.style() } }
impl InteractiveElement for Button { fn interactivity(&mut self) -> &mut Interactivity { self.tap.interactivity() } }
impl StatefulInteractiveElement for Button {}
impl ParentElement for Button { fn extend(&mut self, all: impl IntoIterator<Item = AnyElement>) { self.tap.extend(all) } }
impl RenderOnce for Button {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (l, Button { tap, words, icon: sign, frame: f, tone, ink }) = (Look::of(cx), self);
        tap.faced(move |p, _, _| {
            let (ground, edge, usual) = tone.paint(&l, p);
            let (ink, s) = (ink.unwrap_or(usual), p.scale);
            let whole = if f.sinks { s } else { 1.0 };
            div().flex().items_center().justify_center().whitespace_nowrap().bg(ground).text_color(ink).text_size(px(f.words * s))
                .map(|d| if f.sinks { d.h(px(f.tall * s)) } else { d.size_full() })
                .map(|d| if words.is_empty() { d.w(px(f.tall * whole)) } else { d.px(px(f.pad * whole)) })
                .map(|d| match f.corner { Some(c) => d.rounded(px(c)), None => d.rounded(crate::theme::corner::BUTTON) })
                .when_some(f.weight, |d, weight| d.font_weight(weight))
                .when_some(f.line, |d, line| d.line_height(px(line)))
                .when(f.edge, |d| d.border_1().border_color(edge))
                .when_some(sign, |d, name| d.gap(px(6.0)).child(icon(&name).size(px(f.icon * s)).text_color(ink)))
                .when(!words.is_empty(), |d| d.child(words))
        })
    }
}

/// A round button that is only its drawing, 30 points wide unless told another size.
#[derive(IntoElement)]
pub struct IconButton { tap: Tap, name: SharedString, on: bool, glass: bool, ink: Option<Hsla> }
impl IconButton {
    /// `label` is what is read aloud. What shows under the pointer is given with `says` or a `tip` around it.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, label: impl Into<SharedString>) -> IconButton {
        IconButton { tap: tap(id, |_, _, _| div()).size(px(30.0)).aria_label(label.into()), name: name.into(), on: false, glass: false, ink: None }
    }
    /// What it opens is open.
    pub fn on(mut self, on: bool) -> IconButton { self.on = on; self }
    /// On glass, for the ones that stand alone over a page.
    pub fn glass(mut self) -> IconButton { self.glass = true; self }
    pub fn ink(mut self, ink: Option<Hsla>) -> IconButton { self.ink = ink; self }
}
impl Styled for IconButton { fn style(&mut self) -> &mut StyleRefinement { self.tap.style() } }
impl InteractiveElement for IconButton { fn interactivity(&mut self) -> &mut Interactivity { self.tap.interactivity() } }
impl StatefulInteractiveElement for IconButton {}
impl ParentElement for IconButton { fn extend(&mut self, all: impl IntoIterator<Item = AnyElement>) { self.tap.extend(all) } }
impl RenderOnce for IconButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (mut l, IconButton { tap, name, on, glass: over, ink }) = (Look::of(cx), self);
        l.ink = ink.unwrap_or(l.ink);
        tap.faced(move |p, _, _| {
            let lit = l.ink.opacity((if on { 0.09 } else { 0.0 }) * (1.0 - p.light) + 0.13 * p.light);
            div().size(relative(p.scale)).relative().flex().items_center().justify_center().rounded(crate::theme::corner::BUTTON)
                .map(|d| if over { let (fill, rim) = glass(&l); d.bg(fill).border(px(0.5)).border_color(rim).child(div().absolute().inset_0().rounded(crate::theme::corner::BUTTON).bg(l.ink.opacity(0.13 * p.light))) } else { d.bg(lit) })
                .child(icon(&name).size(px(18.0 * p.scale)).text_color(l.ink.opacity(if on || over { 1.0 } else { 0.82 + 0.18 * p.light })))
        })
    }
}

/// What a menu shows closed: the chosen one and its arrow, with nothing around them until the pointer comes.
pub fn chosen(id: impl Into<ElementId>, words: impl Into<SharedString>, sign: Option<&'static str>, cx: &App) -> Tap {
    let (l, words) = (Look::of(cx), words.into());
    tap(id, move |p, _, _| div().h_full().px(px(8.0)).flex().items_center().gap(px(6.0)).rounded(crate::theme::corner::ROW).bg(l.ink.opacity(if p.held { 0.12 } else { 0.07 * p.light }))
        .children(sign.map(|name| icon(name).size(px(18.0)).text_color(l.ink)))
        .child(div().text_size(px(13.0)).whitespace_nowrap().child(words)).child(icon("chevron-down").size(px(12.0)).text_color(l.soft))).h(px(28.0)).flex_none()
}

#[cfg(test)]
mod tests {
    use super::{Frame, Tone, raised};
    use crate::{motion::Press, theme::Look};
    /// What a button says can be read on its ground, by day and by night, at rest and held.
    #[test]
    fn a_button_is_read_in_any_state() {
        for l in [Look::new(false), Look::new(true)] {
            for tone in [Tone::Main, Tone::Ink, Tone::Soft, Tone::Grey, Tone::Outline] {
                for p in [Press { light: 0.0, scale: 1.0, held: false }, Press { light: 1.0, scale: 0.95, held: true }] {
                    let (ground, _, words) = tone.paint(&l, p);
                    // As it is seen: over the paper.
                    let seen = l.paper.l + (ground.l - l.paper.l) * ground.a;
                    assert!((seen - words.l).abs() > 0.45, "{tone:?} at {}: {seen} and {}", p.light, words.l);
                }
            }
            assert_eq!(raised(&l), if l.paper.l < 0.5 { l.lift } else { l.float });
        }
    }
    #[test]
    fn the_words_fit_in_their_button() {
        for f in [Frame::REGULAR, Frame::ROW, Frame::DONE, Frame::TOOL, Frame::SMALL, Frame::CAPSULE] { assert!(f.line.unwrap_or(f.words * 1.3) <= f.tall && f.icon <= f.tall && f.corner.is_none_or(|c| c <= f.tall / 2.0), "{f:?}"); }
    }
}
