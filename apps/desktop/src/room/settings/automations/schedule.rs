//! A single inline editor opens beneath the value it changes.
use super::super::*;
use super::{Form, calendar, wheel::{self, Wheel}};
use crate::{feel, typing::menu::{self, Entry}};
use bruh_core::routine;
use gpui_component::input::Input;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Panel { Time, Week, Frequency, Until }

fn days_choice(days: &[u32], cx: &mut Context<Room>) -> AnyElement {
    let (me, now) = (cx.entity().downgrade(), days.to_vec());
    let label = routine::days(days);
    menu::trigger("routine-days", true, move |_, _| {
        let row = |days: Vec<u32>| {
            let (me, on) = (me.clone(), days == now);
            Entry::row(routine::days(&days), move |_, cx| { let _ = me.update(cx, |room, cx| { if let Some(form) = &mut room.parts.sides.nav.auto.form { form.days = days.clone(); form.problem.clear(); } cx.notify(); }); }).on(on)
        };
        let mut all: Vec<Entry> = [vec![], (0..5).collect(), vec![5, 6]].into_iter().map(&row).collect();
        all.push(Entry::line());
        all.extend((0..7).map(|d| row(vec![d])));
        all
    }, kit::chosen("routine-days", label.into(), Look::of(cx))).mr(px(-8.0)).into_any_element()
}

pub(super) fn rows(form: &Form, window: &mut Window, cx: &mut Context<Room>) -> Vec<AnyElement> {
    use Panel::*;
    let l = Look::of(cx);
    let clock = form.clock(cx);
    let (hour, minute) = clock.as_ref().copied().unwrap_or((form.hour, form.minute));
    let mut rows = Vec::new();
    for (panel, id, name, icon) in [
        (Time, "routine-time", t!("Hora"), "clock"),
        (Week, "routine-week", t!("Repetición"), "calendar"),
        (Frequency, "routine-every", t!("Frecuencia"), "repeat"),
        (Until, "routine-until", t!("Hasta"), "clock"),
    ] {
        if panel == Until && form.item.every == 0 { continue; }
        let open = form.panel == Some(panel);
        let reveal = feel::follow(id, if open { 1.0 } else { 0.0 }, feel::fold(open), window, cx).clamp(0.0, 1.0);
        let value = match panel {
            Time => form.time.read(cx).value().to_string(),
            Week => routine::days(&form.days),
            Frequency => wheel::frequency(form.item.every),
            Until => format!("{:02}:{minute:02}", form.item.until.max(hour)),
        };
        let ink = if panel == Time && clock.is_err() { l.bad } else if open { l.hue } else { l.ink };
        let control = if open && panel == Time {
            div().id("routine-typed-time").rounded(px(9.0)).w(px(78.0)).bg(l.ink.opacity(0.075)).text_color(ink)
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(Input::new(&form.time).appearance(false).bordered(false).px_0().h(px(30.0)).text_align(TextAlign::Center).text_size(text::TITLE)).into_any_element()
        } else if open && panel == Week {
            days_choice(&form.days, cx)
        } else {
            div().min_w_0().flex().items_center().justify_center().h(px(30.0)).rounded(px(9.0)).text_color(ink)
                .when(matches!(panel, Time | Until), |d| d.min_w(px(78.0)).bg(l.ink.opacity(0.06)).text_size(text::TITLE))
                .child(div().min_w_0().truncate().child(value.clone())).into_any_element()
        };
        let line = div().id(id).w_full().h(px(46.0)).px(px(16.0)).flex().items_center().gap(px(10.0))
            .cursor_pointer().focusable().tab_stop(true).aria_label(format!("{name} {value}")).aria_selected(open)
            .hover(|s| s.bg(l.ink.opacity(0.035))).focus_visible(|s| s.bg(l.ink.opacity(0.055)))
            .child(glyph(icon, 17.0, l.ink))
            .child(div().flex_1().min_w(px(78.0)).child(if panel == Week && open { t!("Cada semana") } else { name }))
            .child(control).child(glyph(if open { "chevron-up" } else { "chevron-down" }, 13.0, l.soft))
            .on_click(cx.listener(move |room, _, _, cx| {
                if let Some(f) = &mut room.parts.sides.nav.auto.form {
                    f.panel = (!open).then_some(panel);
                    cx.notify();
                }
            }));
        let mut row = div().w_full().relative().flex().flex_col().text_size(text::BODY).child(line);
        // Follow only the opening motion. Once it settles, the user owns the scroll again.
        let previous = window.use_keyed_state(("routine-reveal", panel as usize), cx, |_, _| 0.0f32);
        let growing = previous.update(cx, |prior, _| std::mem::replace(prior, reveal) < reveal);
        if open && growing {
            let scroll = form.scroll.clone();
            row = row.child(canvas(move |bounds, window, _| {
                let more = bounds.bottom() + px(8.0) - scroll.bounds().bottom();
                if more > px(0.0) {
                    scroll.set_offset(scroll.offset() - point(px(0.0), more));
                    window.request_animation_frame();
                }
            }, |_, _, _, _| {}).absolute().inset_0());
        }
        if reveal > 0.001 {
            let (content, height) = match panel {
                Week => (calendar::calendar(&form.days, window, cx), 244.0),
                _ => {
                    let wheel = match panel { Time => Wheel::Hour, Frequency => Wheel::Frequency, _ => Wheel::Until };
                    (wheel.picker(form, window, cx), wheel::HEIGHT)
                }
            };
            row = row.child(div().w_full().h(px((height + 8.0) * reveal)).overflow_hidden().opacity(reveal).child(content));
        }
        rows.push(row.into_any_element());
    }
    rows
}
