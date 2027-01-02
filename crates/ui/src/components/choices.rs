//! A few options that exclude each other, in line and each as wide as its words.
use crate::{components::raised, controls::press, theme::{Look, corner, text}};
use gpui::{prelude::*, *};
use std::rc::Rc;

/// Its name for the window, what it says and whether it is the chosen one.
type Option3 = (SharedString, SharedString, bool);
type Heard = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// What each of them looks like.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Manner {
    /// Words alone, for what is filtered in a page.
    #[default] Bare,
    /// Each one a button, for the pages of something.
    Framed,
    /// A line under the chosen one, for the two or three parts of a screen.
    Lined,
    /// Chips, the chosen one full of ink: for many kinds that filter a long list.
    Filled,
    /// A light patch behind the chosen one, for the parts of a page that is all pictures.
    Patched,
    /// The same, round and with room for how many there are.
    Round,
}

#[derive(IntoElement)]
pub struct Choices { base: Div, all: Vec<Option3>, manner: Manner, air: Option<f32>, small: bool, counts: Vec<usize>, then: Option<Heard>, after: Vec<AnyElement> }
impl Choices {
    pub fn new(all: Vec<Option3>) -> Choices { Choices { base: div().flex().flex_none().items_center(), all, manner: Manner::Bare, air: None, small: false, counts: vec![], then: None, after: vec![] } }
    pub fn framed(self, on: bool) -> Choices { self.manner(if on { Manner::Framed } else { Manner::Bare }) }
    pub fn manner(mut self, manner: Manner) -> Choices { self.manner = manner; self }
    /// How much there is at each side of the words, when it is not the usual.
    pub fn air(mut self, points: f32) -> Choices { self.air = Some(points); self }
    /// For the foot of a small card: as tall as its line of notes.
    pub fn small(mut self) -> Choices { self.small = true; self }
    /// How many there are in each, after its words.
    pub fn counts(mut self, all: impl IntoIterator<Item = usize>) -> Choices { self.counts = all.into_iter().collect(); self }
    pub fn on_change(mut self, then: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Choices { self.then = Some(Rc::new(then)); self }
}
impl Styled for Choices { fn style(&mut self) -> &mut StyleRefinement { self.base.style() } }
/// What goes after them, in the same line.
impl ParentElement for Choices { fn extend(&mut self, all: impl IntoIterator<Item = AnyElement>) { self.after.extend(all) } }

/// Its shape, chosen or not.
fn dress(one: Stateful<Div>, manner: Manner, air: Option<f32>, on: bool, l: &Look) -> Stateful<Div> {
    let night = l.paper.l < 0.5;
    let ink = |light: f32| l.ink.opacity(light);
    let size = |d: Stateful<Div>, tall: f32, usual: f32, words: Pixels| d.h(px(tall)).px(px(air.unwrap_or(usual))).flex().items_center().text_size(words);
    match manner {
        Manner::Bare | Manner::Framed => {
            let framed = manner == Manner::Framed;
            let one = if framed { size(one, 28.0, 11.0, px(12.5)).rounded(crate::theme::corner::ROW).border_1().border_color(ink(0.11)) } else { size(one, 24.0, 8.0, text::NOTE).rounded(corner::SMALL) };
            let (line, over, ring) = (ink(0.2), ink(0.05), ink(0.18));
            one.whitespace_nowrap().font_weight(FontWeight::MEDIUM).map(|d| match (on, framed) {
                (true, _) => d.bg(ink(if night { 0.17 } else { 0.08 })).text_color(l.ink),
                // By night a button is a lighter patch: what is not chosen stays as its edge alone.
                (false, true) => d.when(!night, |d| d.bg(raised(l))).text_color(ink(if night { 0.7 } else { 0.85 })).hover(move |s| s.border_color(line)),
                (false, false) => d.text_color(l.soft).hover(move |s| s.bg(over)),
            }).focus_visible(move |s| s.bg(ring))
        }
        Manner::Lined => {
            let ring = ink(0.09);
            one.pb(px(7.0)).border_b_2().border_color(ink(if on { 1.0 } else { 0.0 })).text_size(text::BODY).font_weight(FontWeight::SEMIBOLD).text_color(if on { l.ink } else { l.soft }).focus_visible(move |s| s.bg(ring))
        }
        Manner::Filled => one.px(px(air.unwrap_or(10.0))).py(px(5.0)).rounded(crate::theme::corner::BUTTON).text_size(text::NOTE).text_color(if on { l.paper } else { l.ink }).bg(ink(if on { 1.0 } else { 0.05 })).focus_visible(move |s| s.opacity(0.7)),
        Manner::Patched => {
            let (over, ring, lit) = (ink(0.05), ink(0.15), l.ink);
            size(one, 32.0, 12.0, text::BODY).rounded(crate::theme::corner::ROW).font_weight(FontWeight::MEDIUM).text_color(if on { l.ink } else { l.soft })
                .map(|d| if on { d.bg(ink(0.09)) } else { d.hover(move |s| s.bg(over).text_color(lit)) }).focus_visible(move |s| s.bg(ring))
        }
        Manner::Round => {
            let (over, ring) = (ink(0.035), ink(0.15));
            size(one, 32.0, 14.0, text::BODY).gap(px(5.0)).rounded(crate::theme::corner::BUTTON).text_color(if on { l.ink } else { l.soft })
                .map(|d| if on { d.bg(ink(0.07)).font_weight(FontWeight::SEMIBOLD) } else { d.hover(move |s| s.bg(over)) }).focus_visible(move |s| s.bg(ring))
        }
    }
}
impl RenderOnce for Choices {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (l, Choices { mut base, all, manner, air, small, counts, then, after }) = (Look::of(cx), self);
        // The one asked for by the screen wins over the usual.
        let gap = px(match manner { Manner::Framed | Manner::Filled => 6.0, Manner::Bare => 2.0, Manner::Lined => 20.0, Manner::Patched | Manner::Round => 4.0 });
        let given = &mut base.style().gap;
        given.width.get_or_insert(gap.into());
        given.height.get_or_insert(gap.into());
        base.children(all.into_iter().enumerate().map(|(i, (id, words, on))| {
            let then = then.clone();
            dress(press(div().id(ElementId::Name(id))).focusable().tab_stop(true).aria_label(words.clone()).aria_selected(on), manner, air, on, &l).when(small, |d| d.h(px(20.0)).text_size(px(11.0))).child(words)
                .children(counts.get(i).map(|n| div().text_size(px(11.5)).font_weight(FontWeight::NORMAL).text_color(l.faint).child(n.to_string())))
                .on_click(move |_, window, cx| if let Some(then) = &then { then(&i, window, cx) })
        })).children(after)
    }
}
