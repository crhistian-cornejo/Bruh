//! The button that copies what stands in a box. It keeps its own check, so any piece of text can have one without anybody
//! remembering it.
use crate::{feel::{tap, tint}, look::*};
use gpui::{prelude::*, *};
use std::time::Duration;

/// How long it says «Copiado».
const SAID: Duration = Duration::from_millis(1200);

/// Where it goes: over a corner of the box, or in the head that the box already has.
#[derive(Clone, Copy, PartialEq)]
enum Place { Corner, Head }

#[derive(IntoElement)]
struct Button { id: SharedString, group: SharedString, tip: &'static str, text: SharedString, place: Place }

/// At the top right of a box named `group`: it shows with the pointer over it, and faintly all the time in a narrow window.
pub fn corner(id: impl Into<SharedString>, group: impl Into<SharedString>, tip: &'static str, text: impl Into<SharedString>, _: &App) -> impl IntoElement {
    Button { id: id.into(), group: group.into(), tip, text: text.into(), place: Place::Corner }
}
/// In the head of a box of code, with its word.
pub fn head(id: impl Into<SharedString>, text: impl Into<SharedString>) -> impl IntoElement {
    Button { id: id.into(), group: Default::default(), tip: "", text: text.into(), place: Place::Head }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use crate::speech::tip::Named as _;
        let l = Look::of(cx);
        let said = window.use_keyed_state(self.id.clone(), cx, |_, _| (false, 0usize));
        let copied = said.read(cx).0;
        let pop = crate::feel::follow(SharedString::from(format!("copy-pop-{}", self.id)), if copied { 1.0 } else { 0.0 }, crate::feel::bouncy(0.28), window, cx);
        let narrow = window.viewport_size().width < px(560.0);
        let (place, text, tip) = (self.place, self.text, self.tip);
        let button = tap(self.id, move |p, _, _| {
            let ink = tint(l.soft, l.ink, p.light);
            let boost = 1.0 + 0.14 * pop * (1.0 - (pop - 0.5).abs() * 1.4).max(0.0);
            let mark = glyph(if copied { "check" } else { "copy" }, 14.0 * p.scale * boost, if place == Place::Head { l.soft } else { ink });
            let words = |w: &'static str| div().text_size(px(10.5 * p.scale)).line_height(px(14.0)).font_weight(FontWeight::MEDIUM).text_color(ink).child(w);
            let row = div().flex().items_center().gap(px(4.0));
            match place {
                Place::Head => row.child(mark).child(words(if copied { t!("Copiado") } else { t!("Copiar") })),
                // The ground goes first, so it is under the mark and not over it.
                Place::Corner => row.h(px(22.0 * p.scale)).min_w(px(24.0 * p.scale)).justify_center().px(px(if copied { 7.0 } else { 0.0 })).rounded(crate::look::corner::SMALL).relative()
                    .child(crate::frost::frosted(7.0, 0.0, l.paper.l < 0.5, Vec::new())).child(div().relative().child(mark)).when(copied, |d| d.child(words(t!("Copiado")).relative())),
            }
        }).on_click(move |_, _, cx| {
            cx.stop_propagation();
            crate::shortcuts::copy(text.to_string(), cx);
            let n = said.update(cx, |s, cx| { *s = (true, s.1 + 1); cx.notify(); s.1 });
            let said = said.clone();
            cx.spawn(async move |cx| {
                cx.background_executor().timer(SAID).await;
                // Pressed again meanwhile, the last press counts.
                said.update(cx, |s, cx| if s.1 == n { s.0 = false; cx.notify(); });
            }).detach();
        });
        if place == Place::Head { return button.aria_label(t!("Copiar")).into_any_element(); }
        let button = button.aria_label(tip).says(if copied { t!("Copiado") } else { tip }, "");
        let rest = if copied { 1.0 } else if narrow { 0.55 } else { 0.0 };
        div().absolute().top(px(4.0)).right(px(4.0)).opacity(rest).group_hover(self.group, |s| s.opacity(1.0)).child(button).into_any_element()
    }
}
