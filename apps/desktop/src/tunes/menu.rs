//! A short menu that hangs under what opens it.
use crate::speech::tip::Named as _;
use crate::{feel::{self, RowLight, row, rows}, look::{Look, glyph}};
use gpui::{prelude::*, *};
use std::rc::Rc;

#[derive(Clone)]
pub enum Entry { Row(SharedString, bool, Rc<dyn Fn(&mut App)>), Line }
impl Entry { pub fn row(words: impl Into<SharedString>, on: bool, run: impl Fn(&mut App) + 'static) -> Entry { Entry::Row(words.into(), on, Rc::new(run)) } }

#[derive(Default)]
struct Open(bool);
pub fn button(id: &'static str, help: &'static str, face: Div, entries: Vec<Entry>, window: &mut Window, cx: &mut App) -> AnyElement {
    let open = window.use_keyed_state(id, cx, |_, _| Open::default());
    let light = window.use_keyed_state(SharedString::from(format!("{id}-light")), cx, |_, _| RowLight::new(f32::from(crate::look::corner::ROW)));
    hung(id, help, face, |_, _| {}, move |_, cx| {
        let l = Look::of(cx);
        let mut list = rows(&light, l.ink.opacity(0.08)).gap(px(1.0)).p(px(5.0)).min_w(px(190.0));
        for (i, entry) in entries.into_iter().enumerate() {
            list = list.child(match entry {
                Entry::Line => div().h(px(1.0)).mx(px(8.0)).my(px(4.0)).bg(l.line).into_any_element(),
                Entry::Row(words, on, run) => {
                    let close = open.clone();
                    crate::feel::stir((id, i), row(&light, (id, i)).h(px(26.0)).flex().items_center().gap(px(6.0)).px(px(8.0)).cursor_pointer().text_size(px(13.0))
                        .child(div().w(px(14.0)).children(on.then(|| glyph("check", 14.0, l.ink)))).child(words)
                        .on_click(move |_, _, cx| { close.update(cx, |o, cx| { o.0 = false; cx.notify(); }); run(cx) })).into_any_element()
                }
            });
        }
        list.into_any_element()
    }, window, cx)
}
/// The same, with anything inside. `shut` hears when it closes.
pub fn hung(id: &'static str, help: &'static str, face: Div, shut: impl Fn(&mut Window, &mut App) + 'static, inside: impl FnOnce(&mut Window, &mut App) -> AnyElement, window: &mut Window, cx: &mut App) -> AnyElement {
    let open = window.use_keyed_state(id, cx, |_, _| Open::default());
    let shown = open.read(cx).0;
    let toggle = open.clone();
    let opener = feel::tap(SharedString::from(format!("{id}-open")), move |p, _, _| face.opacity(1.0 - 0.15 * p.light))
        .aria_label(help).says(help, "")
        .on_click(move |_, _, cx| toggle.update(cx, |o, cx| { o.0 = !o.0; cx.notify(); }));
    let mut all = div().flex_none().relative().child(opener);
    if shown {
        let l = Look::of(cx);
        let list = inside(window, cx);
        let shade = BoxShadow { color: black().opacity(0.1), offset: point(px(0.0), px(6.0)), blur_radius: px(22.0), spread_radius: px(0.0), inset: false };
        let close = open.clone();
        let panel = div().id(SharedString::from(format!("{id}-menu"))).occlude().mt(px(4.0)).rounded(px(14.0)).bg(l.card).border_1().border_color(l.line).shadow(vec![shade]).text_color(l.ink).max_h(px(420.0)).overflow_y_scroll().child(list)
            .on_mouse_down_out(move |_, window, cx| { shut(window, cx); close.update(cx, |o, cx| { o.0 = false; cx.notify(); }) });
        let panel = if cx.reduce_motion() { panel.into_any_element() } else { feel::arrive(SharedString::from(format!("{id}-in")), panel, 0.16, point(0.0, -5.0), feel::ease_out).into_any_element() };
        all = all.child(div().absolute().left_0().bottom_0().child(deferred(anchored().snap_to_window_with_margin(px(8.0)).child(panel)).with_priority(2)));
    }
    all.into_any_element()
}
