//! Where something is written.
use crate::theme::{Look, corner};
use gpui::{prelude::*, *};
use gpui_component::{Sizable, input::{Input, InputState, Textarea, TextareaState}};

/// The control alone, with no ground and no border, to put inside something of one's own. It keeps the four points at each side
/// that leave room for the caret: `px_0` takes them.
pub fn plain_input(field: &Entity<InputState>) -> Input { Input::new(field).xsmall().appearance(false).bordered(false) }
/// The same for a text of several lines.
pub fn plain_area(field: &Entity<TextareaState>) -> Textarea { Textarea::new(field).xsmall().appearance(false).bordered(false) }

/// A field of one line on a ground of the ink of the screen. Its height, its ground, its corners and its border are changed as those
/// of any other element, and what is put in it goes before the words: an icon, or the name of what is written.
#[derive(IntoElement)]
pub struct TextField { base: Div, field: Entity<InputState>, words: f32, label: Option<SharedString>, align: TextAlign, off: bool, before: Vec<AnyElement> }
impl TextField {
    pub fn new(field: &Entity<InputState>, cx: &App) -> TextField {
        let base = div().h(px(28.0)).px(px(8.0)).flex().items_center().rounded(corner::ROW).bg(Look::of(cx).ink.opacity(0.07));
        TextField { base, field: field.clone(), words: 13.0, label: None, align: TextAlign::Left, off: false, before: vec![] }
    }
    /// With a line round it, as a button: for one in a row of settings.
    pub fn framed(self, cx: &App) -> TextField { let ink = Look::of(cx).ink; self.words(12.5).rounded(crate::theme::corner::ROW).bg(ink.opacity(0.05)).border_1().border_color(ink.opacity(0.12)) }
    pub fn words(mut self, points: f32) -> TextField { self.words = points; self }
    /// What is read aloud.
    pub fn label(mut self, words: impl Into<SharedString>) -> TextField { self.label = Some(words.into()); self }
    /// From which side it is written.
    pub fn align(mut self, side: TextAlign) -> TextField { self.align = side; self }
    pub fn disabled(mut self, off: bool) -> TextField { self.off = off; self }
    /// Escape in it. Whoever is behind hears the key too, unless `then` stops it.
    pub fn on_escape(mut self, then: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static) -> TextField {
        self.base = self.base.on_key_down(move |e, window, cx| if e.keystroke.key == "escape" { then(e, window, cx) });
        self
    }
}
impl Styled for TextField { fn style(&mut self) -> &mut StyleRefinement { self.base.style() } }
impl InteractiveElement for TextField { fn interactivity(&mut self) -> &mut Interactivity { self.base.interactivity() } }
impl ParentElement for TextField { fn extend(&mut self, all: impl IntoIterator<Item = AnyElement>) { self.before.extend(all) } }
impl RenderOnce for TextField {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let TextField { base, field, words, label, align, off, before } = self;
        let input = plain_input(&field).px_0().text_size(px(words)).text_align(align).disabled(off);
        base.text_size(px(words)).children(before).child(div().flex_1().min_w_0().child(match label { Some(said) => input.aria_label(said), None => input }))
    }
}
