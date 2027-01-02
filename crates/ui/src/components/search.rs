//! The field where something is looked for.
use crate::{controls::glyph, motion::{ease_out, tap}, theme::Look};
use gpui::{prelude::*, *};
use gpui_component::{Sizable, input::{Input, InputState}};
use std::{rc::Rc, time::Duration};

type Then = Rc<dyn Fn(&mut Window, &mut App)>;

/// A field with its magnifying glass and, when it can be emptied, a cross that comes while there is something written. Its height,
/// its ground and its corners are changed as those of any other element.
#[derive(IntoElement)]
pub struct SearchField { base: Div, field: Entity<InputState>, sign: f32, ink: Option<Hsla>, words: f32, label: Option<SharedString>, clear: Option<ElementId>, escapes: bool, then: Option<Then>, after: Vec<AnyElement> }
impl SearchField {
    pub fn new(field: &Entity<InputState>, cx: &App) -> SearchField {
        let base = div().flex().items_center().h(px(32.0)).px(px(10.0)).gap(px(7.0)).rounded(crate::theme::corner::BUTTON).bg(Look::of(cx).ink.opacity(0.06));
        SearchField { base, field: field.clone(), sign: 14.0, ink: None, words: 13.0, label: None, clear: None, escapes: false, then: None, after: vec![] }
    }
    /// How large its magnifying glass is.
    pub fn sign(mut self, points: f32) -> SearchField { self.sign = points; self }
    /// Another colour for its magnifying glass.
    pub fn ink(mut self, ink: Hsla) -> SearchField { self.ink = Some(ink); self }
    pub fn words(mut self, points: f32) -> SearchField { self.words = points; self }
    /// What is read aloud.
    pub fn label(mut self, words: impl Into<SharedString>) -> SearchField { self.label = Some(words.into()); self }
    /// With a cross that empties it, under this name.
    pub fn clearable(mut self, id: impl Into<ElementId>) -> SearchField { self.clear = Some(id.into()); self }
    /// Escape empties it too. Empty, the key goes on to whoever is behind.
    pub fn escapes(mut self) -> SearchField { self.escapes = true; self }
    /// Once it has been emptied.
    pub fn on_clear(mut self, then: impl Fn(&mut Window, &mut App) + 'static) -> SearchField { self.then = Some(Rc::new(then)); self }
}
impl Styled for SearchField { fn style(&mut self) -> &mut StyleRefinement { self.base.style() } }
impl InteractiveElement for SearchField { fn interactivity(&mut self) -> &mut Interactivity { self.base.interactivity() } }
/// What goes after its words: how many there are, or its keys.
impl ParentElement for SearchField { fn extend(&mut self, all: impl IntoIterator<Item = AnyElement>) { self.after.extend(all) } }
impl RenderOnce for SearchField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let SearchField { base, field, sign, ink, words, label, clear, escapes, then, after } = self;
        let (l, written, view) = (Look::of(cx), !field.read(cx).value().is_empty(), window.current_view());
        let empty: Then = { let field = field.clone(); Rc::new(move |window, cx| {
            field.update(cx, |f, cx| f.set_value("", window, cx));
            if let Some(then) = &then { then(window, cx) }
            // Who draws the list may not be looking at the field.
            cx.notify(view);
        }) };
        let input = Input::new(&field).xsmall().appearance(false).bordered(false).px_0().text_size(px(words));
        base.when(escapes && written, |d| { let empty = empty.clone(); d.on_key_down(move |e, window, cx| if e.keystroke.key == "escape" { cx.stop_propagation(); empty(window, cx); }) })
            .child(glyph("search", sign, ink.unwrap_or(l.soft)))
            .child(div().flex_1().min_w_0().text_size(px(words)).child(match label { Some(said) => input.aria_label(said), None => input }))
            .children(after)
            .children(clear.filter(|_| written).map(|id| {
                let come: SharedString = format!("come {id}").into();
                let cross = div().flex_none().child(tap(id, move |_, _, _| glyph("circle-x", 16.0, l.soft)).focusable().tab_stop(true).focus_visible(move |s| s.opacity(0.7)).aria_label(t!("Borrar la búsqueda")).on_click(move |_, window, cx| empty(window, cx)));
                if cx.reduce_motion() { return cross.into_any_element(); }
                cross.with_animation(come, Animation::new(Duration::from_millis(140)).with_easing(ease_out), |d, t| d.opacity(t)).into_any_element()
            }))
    }
}
