//! A month preview of the weekdays on which an automation repeats.
use super::super::*;
use chrono::{Datelike, Local, Months, TimeDelta};

pub(super) fn calendar(days: &[u32], window: &mut Window, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let today = Local::now().date_naive();
    let month = window.use_keyed_state("routine-calendar-month", cx, move |_, _| today.with_day(1).unwrap());
    let first = *month.read(cx);
    let index = ((first.year() - today.year()) * 12 + first.month() as i32 - today.month() as i32) as f32;
    let slide = (index - crate::feel::follow("routine-month", index, crate::feel::smooth(0.27), window, cx)).clamp(-1.0, 1.0);
    let name = bruh_lang::month(first.month());
    let title = match bruh_lang::now() {
        bruh_lang::Lang::Zh => format!("{}年{name}", first.year()),
        _ => {
            let mut letters = name.chars();
            let initial = letters.next().unwrap_or_default().to_uppercase();
            format!("{initial}{} {}", letters.as_str(), first.year())
        }
    };
    let mut heading = div().w_full().h(px(36.0)).flex().items_center().px(px(5.0))
        .child(div().flex_1().text_size(text::LEAD).font_weight(FontWeight::SEMIBOLD).child(title));
    for (next, icon, label) in [(false, "chevron-left", t!("Mes anterior")), (true, "chevron-right", t!("Mes siguiente"))] {
        let month = month.clone();
        heading = heading.child(div().id(("routine-month-arrow", next as usize)).size(px(32.0)).rounded(crate::look::corner::BUTTON)
            .flex().items_center().justify_center().cursor_pointer().focusable().tab_stop(true).aria_label(label)
            .hover(|s| s.bg(l.ink.opacity(0.06))).focus_visible(|s| s.border_1().border_color(l.ink))
            .child(glyph(icon, 15.0, l.ink)).on_click(cx.listener(move |_, _, _, cx| {
                month.update(cx, |first, _| {
                    let step = Months::new(1);
                    if let Some(date) = if next { first.checked_add_months(step) } else { first.checked_sub_months(step) } {
                        *first = date;
                    }
                });
                cx.notify();
            })));
    }

    let active = |day: usize| days.is_empty() || days.contains(&(day as u32));
    let strength: [f32; 7] = std::array::from_fn(|day| crate::feel::follow(("routine-calendar-selection", day),
        if active(day) { 1.0 } else { 0.0 }, crate::feel::smooth(0.18), window, cx));
    let cell = |id: usize, day: usize, label: String| div().id(("routine-calendar-cell", id))
        .flex_1().min_w_0().h_full().flex().items_center().justify_center().rounded(px(7.0))
        .cursor_pointer().focusable().tab_stop(true).aria_label(label).aria_selected(active(day))
        .hover(|s| s.bg(l.ink.opacity(0.05))).focus_visible(|s| s.border_1().border_color(l.ink))
        .on_click(cx.listener(move |room, _, _, cx| room.toggle_day(day as u32, cx)));

    let weekdays = div().flex().w_full().h(px(28.0)).children((0..7).map(|day| {
        cell(day, day, bruh_lang::weekday(day).into()).child(div().rounded_full().px(px(5.0))
            .bg(l.ink.opacity(0.86 * strength[day])).text_color(if strength[day] >= 0.5 { l.paper } else { l.soft })
            .text_size(text::SMALL).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD)
            .child(bruh_lang::weekday_short(day)))
    }));
    let mut grid = div().w_full().max_w(px(360.0)).flex().flex_col().child(heading).child(weekdays);
    let offset = first.weekday().num_days_from_monday() as i64;
    for week in 0..6 {
        grid = grid.child(div().relative().left(px(36.0 * slide)).opacity(1.0 - slide.abs()).flex().w_full().h(px(30.0)).children((0..7).map(|day| {
            let slot = week * 7 + day;
            let Some(date) = first.checked_add_signed(TimeDelta::days(slot as i64 - offset)) else {
                return div().flex_1().into_any_element();
            };
            let current = date.month() == first.month();
            let label = format!("{}, {}, {}", bruh_lang::weekday(day), bruh_lang::day_month_long(date.day(), date.month()), date.year());
            cell(slot + 7, day, label).child(div().size(px(23.0 + 2.0 * strength[day])).rounded_full().flex().items_center().justify_center()
                .bg(l.ink.opacity(strength[day] * if current { 0.13 } else { 0.055 }))
                .text_color(if current { l.ink } else { l.faint }).text_size(text::NOTE)
                .when(date == today, |d| d.border_1().border_color(l.ink).font_weight(FontWeight::SEMIBOLD))
                .child(date.day().to_string())).into_any_element()
        })));
    }
    div().w_full().h(px(244.0)).flex_none().flex().justify_center().text_color(l.ink).child(grid)
}
