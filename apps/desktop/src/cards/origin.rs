//! Under a chart that Bruh worked out from a file: what it is of, and folded, how it was made. From there it is done again, its
//! other versions are seen and its data and its program are taken away.
use super::{Answer, blocks::Block, chart::Chart, frame, spec::{ChartSpec, Origin}};
use crate::{feel::{tap, tint}, figures::{self, Now}, look::*};
use bruh_core::figures::Record;
use gpui::{prelude::*, *};
use std::rc::Rc;

#[derive(Default)]
pub struct State { open: bool, asked: bool, busy: bool, record: Option<Rc<Record>>, now: Option<Now>, /** Which of its versions is drawn. */ at: usize, said: Option<(bool, SharedString)> }

fn chart(a: &mut Answer, at: usize) -> Option<&mut Chart> { if let Some(Block::Chart(c)) = a.blocks.get_mut(at) { Some(c) } else { None } }

pub fn turn(a: &mut Answer, at: usize, cx: &mut Context<Answer>) {
    let Some(home) = super::shelf(cx).desk.as_ref().map(|d| d.home.clone()) else { return };
    let Some(c) = chart(a, at) else { return };
    c.trace.open = !c.trace.open;
    cx.notify();
    let Some(id) = c.spec.origin.as_ref().map(|o| o.id.clone()).filter(|_| c.trace.open && !c.trace.busy) else { return };
    // Its file is looked at each time it opens: it may have changed since.
    c.trace.asked = true;
    let look = cx.background_executor().spawn(async move { figures::known(&home, &id) });
    cx.spawn(async move |this, cx| {
        let found = look.await;
        let _ = this.update(cx, |a, cx| if let Some(c) = chart(a, at) {
            c.trace.asked = false;
            if let Some((record, now)) = found {
                // The one that is drawn may be an old one.
                if c.trace.record.is_none() { c.trace.at = (0..record.versions.len()).rev().find(|n| record.chart(*n).and_then(|v| ChartSpec::read(&v.to_string()).ok()).is_some_and(|s| s == *c.spec)).unwrap_or(0); }
                (c.trace.record, c.trace.now) = (Some(Rc::new(record)), Some(now));
            }
            cx.notify();
        });
    }).detach();
}
fn show(c: &mut Chart, version: usize) {
    let Some(spec) = c.trace.record.as_ref().and_then(|r| r.chart(version)).and_then(|v| ChartSpec::read(&v.to_string()).ok()) else { return };
    let (trace, listed) = (std::mem::take(&mut c.trace), c.listed);
    *c = Chart::new(spec);
    (c.trace, c.listed) = (trace, listed);
    c.trace.at = version;
}
pub fn again(a: &mut Answer, at: usize, cx: &mut Context<Answer>) {
    let Some(home) = super::shelf(cx).desk.as_ref().map(|d| d.home.clone()) else { return };
    let Some(c) = chart(a, at).filter(|c| !c.trace.busy) else { return };
    let Some(id) = c.spec.origin.as_ref().map(|o| o.id.clone()) else { return };
    (c.trace.busy, c.trace.said) = (true, None);
    cx.notify();
    let work = cx.background_executor().spawn(async move { figures::again(&home, &id) });
    cx.spawn(async move |this, cx| {
        let made = work.await;
        let _ = this.update(cx, |a, cx| if let Some(c) = chart(a, at) {
            c.trace.busy = false;
            c.trace.said = Some(match made {
                Ok((record, new)) => {
                    let last = record.versions.len().saturating_sub(1);
                    (c.trace.record, c.trace.now) = (Some(Rc::new(record)), Some(Now::Same));
                    if c.trace.at != last || new { show(c, last); }
                    (true, if new { tf!("El archivo cambió: esta es la versión {}.", last + 1).into() } else { t!("Repetida: da los mismos números.").into() })
                }
                Err(why) => (false, why.into()),
            });
            cx.notify();
        });
    }).detach();
}
fn take(a: &mut Answer, at: usize, cx: &mut Context<Answer>) {
    let Some(c) = chart(a, at) else { return };
    let (Some(record), version) = (c.trace.record.clone(), c.trace.at) else { return };
    let name = c.spec.title.clone().unwrap_or(t!("Figura").into()).replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "-");
    let chosen = cx.prompt_for_new_path(&bruh_core::process::home().join("Downloads"), Some(&name));
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(folder))) = chosen.await else { return };
        let done = figures::take(&record, version, &folder);
        let _ = this.update(cx, |a, cx| {
            match done { Ok(()) => cx.reveal_path(&folder), Err(why) => if let Some(c) = chart(a, at) { c.trace.said = Some((false, tf!("No pude guardarla: {why}", why = why).into())); } }
            cx.notify();
        });
    }).detach();
}

pub fn foot(at: usize, chart: &Chart, origin: &Origin, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let t = &chart.trace;
    let words = SharedString::from(if origin.how.is_empty() { origin.source.clone() } else { format!("{} · {}", origin.how, origin.source) });
    let said = words.clone();
    let chev = crate::speech::chevron(format!("origin-c-{at}"), t.open, 10.0, l.soft, 0.0, 90.0);
    let head = tap(("origin", at), move |p, _, _| { let ink = tint(l.soft, l.ink, p.light); div().h(px(24.0)).w_full().flex().items_center().gap(px(6.0)).text_size(text::SMALL).line_height(px(15.0)).text_color(ink)
        .child(glyph("table", 13.0, ink)).child(div().min_w_0().truncate().child(said)).child(chev) })
        .w_full().h(px(24.0)).aria_label(words).on_click(cx.listener(move |a, _, _, cx| turn(a, at, cx)));

    let line = |name: &'static str, value: AnyElement| div().w_full().flex().items_start().gap(px(8.0)).text_size(text::SMALL).line_height(px(16.0)).child(div().w(px(64.0)).flex_none().text_color(l.soft).child(name)).child(div().flex_1().min_w_0().child(value));
    let mut inside = div().w_full().pt(px(4.0)).pb(px(2.0)).flex().flex_col().gap(px(5.0));
    if let Some(record) = t.record.clone() {
        let version = record.versions.get(t.at).cloned().unwrap_or_default();
        let path = figures::file(&record);
        // An old version is of the file as it was then.
        let now = if t.now == Some(Now::Same) && record.versions.last().is_some_and(|v| v.hash != version.hash) { Some(Now::Changed) } else { t.now };
        let state = match now { Some(Now::Changed) => t!("Cambió desde que se hizo la figura."), Some(Now::Gone) => t!("Ya no está donde estaba."), _ => t!("No ha cambiado desde entonces.") };
        let url = format!("file://{}{}", if cfg!(windows) { "/" } else { "" }, path.to_string_lossy().replace('\\', "/").replace('%', "%25"));
        let name = div().id(("origin-file", at)).max_w_full().truncate().when(t.now != Some(Now::Gone), |d| d.cursor_pointer().hover(|d| d.underline()).on_click(move |click, window, cx| super::follow(&url, click, window, cx))).child(record.source.clone());
        let mut rows = tf!("{} de {} filas", version.used, version.rows);
        if version.blank > 0 { rows += &if version.blank == 1 { t!(" · 1 celda sin dato quedó fuera").to_owned() } else { tf!(" · {} celdas sin dato quedaron fuera", version.blank) }; }
        inside = inside
            .child(line(t!("Archivo"), div().flex().flex_col().child(name).child(div().text_color(if now == Some(Now::Same) { l.soft } else { l.ink }).child(state)).into_any_element()))
            .child(line(t!("Cálculo"), div().child(record.how.clone()).into_any_element()))
            .child(line(t!("Datos"), div().child(rows).into_any_element()));
        if record.versions.len() > 1 {
            let shown = t.at;
            inside = inside.child(line(t!("Versiones"), div().flex().flex_wrap().gap(px(4.0)).children(record.versions.iter().enumerate().map(|(n, v)| {
                let (on, words) = (n == shown, SharedString::from(format!("{} · {}", n + 1, bruh_core::routine::at_day(v.at))));
                let tip = words.clone();
                tap(("origin-v", at * 100 + n), move |p, _, _| div().h(px(20.0)).px(px(8.0)).flex().items_center().rounded(crate::look::corner::SMALL).bg(if on { l.ink } else { l.ink.opacity(0.06 + 0.05 * p.light) }).text_color(if on { l.paper } else { l.ink }).child(words))
                    .h(px(20.0)).aria_label(tip).on_click(cx.listener(move |a, _, _, cx| { if let Some(c) = super::origin::chart(a, at) { c.trace.said = None; show(c, n); } cx.notify(); }))
            })).into_any_element()));
        }
        let (me, other) = (cx.entity(), cx.entity());
        inside = inside.child(div().pt(px(3.0)).flex().flex_wrap().items_center().gap(px(6.0))
            .when(t.now != Some(Now::Gone), |d| d.child(frame::action(("origin-again", at), "refresh-cw", if t.busy { t!("Repitiendo…") } else { t!("Repetir el cálculo") }, cx, move |_, cx| me.update(cx, |a, cx| again(a, at, cx)))))
            .child(frame::action(("origin-take", at), "code", t!("Guardar código y datos"), cx, move |_, cx| other.update(cx, |a, cx| take(a, at, cx)))));
    } else {
        inside = inside.child(div().text_size(text::SMALL).line_height(px(16.0)).text_color(l.soft).child(if t.asked { t!("Mirando cómo se hizo…") } else { t!("Bruh ya no guarda cómo se hizo.") }));
    }
    if let Some((good, words)) = t.said.clone() { inside = inside.child(div().text_size(text::SMALL).line_height(px(16.0)).text_color(if good { l.ink } else { l.bad }).child(words)); }
    let list = drawer(SharedString::from(format!("origin-in-{at}")), t.open, move |_, _| inside.into_any_element());
    div().w_full().pt(px(4.0)).border_t_1().border_color(l.ink.opacity(0.07)).flex().flex_col().child(head).child(list).into_any_element()
}
