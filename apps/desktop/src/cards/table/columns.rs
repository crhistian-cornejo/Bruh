//! The viewport stays put while wide rows scroll underneath it.
use super::{Answer, share};
use crate::{look::*, speech::tip::Named as _};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};

const MIN: f32 = 64.0;

#[derive(Clone, Copy)]
struct Drag { column: usize, start: f32, left: f32, pair: f32 }

#[derive(Default)]
pub struct Columns {
    viewport: f32,
    manual: Vec<f32>,
    drag: Rc<Cell<Option<Drag>>>,
}

fn of(a: &mut Answer, at: usize) -> Option<&mut Columns> {
    use super::super::blocks::Block;
    match a.blocks.get_mut(at)? {
        Block::Table(t) => Some(&mut t.columns),
        Block::Chart(c) => Some(&mut c.columns),
        _ => None,
    }
}

impl Columns {
    pub fn widths(&self, natural: &[f32]) -> Vec<f32> {
        let room = if self.viewport > 0.0 { self.viewport } else { 700.0 };
        if !self.manual.is_empty() {
            let mut widths = self.manual.clone();
            let spare = room - widths.iter().sum::<f32>();
            if spare > 0.0 { *widths.last_mut().unwrap() += spare; }
            return widths;
        }
        let natural: Vec<_> = natural.iter().map(|n| n.max(MIN)).collect();
        let floor = natural.iter().map(|n| n.min(118.0)).sum::<f32>();
        share(&natural, room.max(floor))
    }

    fn resize(&mut self, drag: Drag, x: f32) {
        let left = (drag.left + x - drag.start).max(MIN);
        self.manual[drag.column] = left;
        self.manual[drag.column + 1] = (drag.pair - left).max(MIN);
    }

    pub fn viewport(&self, at: usize, widths: Vec<f32>, rows: Div, cx: &mut Context<Answer>) -> Div {
        let l = Look::of(cx);
        let mut content = rows.relative().flex_none().w(px(widths.iter().sum()));
        let widths = Rc::new(widths);
        let mut x = 0.0;
        for (column, pair) in widths.windows(2).enumerate() {
            x += pair[0];
            let active = self.drag.get().is_some_and(|d| d.column == column);
            let sizes = widths.clone();
            let group = SharedString::from(format!("grip-{at}-{column}"));
            content = content.child(div().id(group.clone()).group(group.clone()).absolute().left(px(x - 5.0)).top_0().w(px(10.0)).h_full()
                .cursor_col_resize().occlude().says(t!("Cambiar el ancho"), "")
                .child(div().absolute().left(px(4.5)).w(px(1.0)).h_full().bg(l.ink.opacity(if active { 0.6 } else { 0.07 }))
                    .group_hover(group, |s| s.bg(l.ink.opacity(0.42))))
                .on_mouse_down(MouseButton::Left, cx.listener(move |a, e: &MouseDownEvent, _, cx| {
                    let Some(cols) = of(a, at) else { return };
                    if e.click_count == 2 { cols.manual.clear(); }
                    else {
                        cols.manual = sizes.to_vec();
                        cols.drag.set(Some(Drag { column, start: e.position.x.into(), left: sizes[column], pair: sizes[column] + sizes[column + 1] }));
                    }
                    cx.stop_propagation();
                    cx.notify();
                })));
        }
        let (me, drag) = (cx.weak_entity(), self.drag.clone());
        let measure = me.clone();
        let bounds = canvas(move |b, _, cx| {
            let width = f32::from(b.size.width);
            let _ = measure.update(cx, |a, cx| if let Some(cols) = of(a, at) {
                if width > 0.0 && (cols.viewport - width).abs() > 0.5 { cols.viewport = width; cx.notify(); }
            });
        }, move |_, _, window, _| {
            // Capture also the final move and release outside the table.
            let (held, moving) = (drag.clone(), me.clone());
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| if phase == DispatchPhase::Capture && let Some(d) = held.get() {
                let _ = moving.update(cx, |a, cx| if let Some(cols) = of(a, at) {
                    if e.pressed_button == Some(MouseButton::Left) { cols.resize(d, e.position.x.into()); }
                    else { held.set(None); }
                    cx.notify();
                });
            });
            window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| if phase == DispatchPhase::Capture && e.button == MouseButton::Left && drag.take().is_some() {
                let _ = me.update(cx, |_, cx| cx.notify());
                cx.stop_propagation();
            });
        }).absolute().inset_0();
        div().relative().w_full().min_w_0().child(bounds)
            .child(div().id(("table-scroll", at)).w_full().overflow_x_scroll().restrict_scroll_to_axis().child(content))
    }
}

#[cfg(test)]
mod tests {
    use super::{Columns, Drag, MIN};

    #[test]
    fn the_adjacent_column_gives_way_then_the_table_scrolls() {
        let mut cols = Columns { viewport: 400.0, ..Default::default() };
        let sizes = [100.0, 150.0, 150.0];
        cols.manual = cols.widths(&sizes);
        let drag = Drag { column: 1, start: 250.0, left: 150.0, pair: 300.0 };
        cols.resize(drag, 300.0);
        assert_eq!(cols.widths(&sizes), [100.0, 200.0, 100.0]);
        cols.resize(drag, 400.0);
        assert_eq!(cols.widths(&sizes), [100.0, 300.0, MIN]);
        cols.resize(drag, 50.0);
        assert_eq!(cols.widths(&sizes), [100.0, MIN, 300.0 - MIN]);
        cols.viewport = 250.0;
        assert_eq!(cols.widths(&sizes), [100.0, MIN, 300.0 - MIN]);
        cols.manual.clear();
        assert_eq!(cols.widths(&sizes), [100.0, 118.0, 118.0]);
    }
}
