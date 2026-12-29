//! The run button of a block of commands: how each one ended, the question before a delicate one and what is said when every
//! terminal is busy (`Runs.swift`, `ReplyText.swift`). Only the marks are kept, never the commands.
use crate::speech::tip::Named as _;
use crate::{feel::tap, look::*, room::Room, scenery::loops::spinner};
use bruh_core::delicate;
use gpui::{prelude::*, *};
use std::{collections::HashMap, path::PathBuf, time::Duration};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Run { Running, Done, Failed(i32) }

const MOST: usize = 400;
/// What the cards of the answers read and ask: they have no hold of the window.
#[derive(Default)]
pub struct Runs {
    states: HashMap<String, Run>,
    order: Vec<String>,
    file: Option<PathBuf>,
    asking: Option<String>,
    problem: Option<String>,
    pub room: Option<WeakEntity<Room>>,
}
impl Global for Runs {}
impl Runs {
    pub fn state(&self, mark: &str) -> Option<Run> { self.states.get(mark).copied() }
    pub fn start(&mut self, mark: &str) { self.states.insert(mark.to_owned(), Run::Running); }
    pub fn end(&mut self, mark: &str, code: i32) {
        self.states.insert(mark.to_owned(), if code == 0 { Run::Done } else { Run::Failed(code) });
        self.order.retain(|m| m != mark);
        self.order.push(mark.to_owned());
        while self.order.len() > MOST { let old = self.order.remove(0); self.states.remove(&old); }
    }
    /// What is kept, a line for each: `mark=code`.
    pub fn lines(&self) -> String {
        self.order.iter().filter_map(|m| match self.states.get(m) { Some(Run::Done) => Some(format!("{m}=0\n")), Some(Run::Failed(c)) => Some(format!("{m}={c}\n")), _ => None }).collect()
    }
    pub fn read(&mut self, text: &str) {
        for (mark, code) in text.lines().filter_map(|l| l.split_once('=')) {
            let Ok(code) = code.parse::<i32>() else { continue };
            // What ran since the file was asked for is newer.
            if self.states.contains_key(mark) { continue; }
            self.order.push(mark.to_owned());
            self.states.insert(mark.to_owned(), if code == 0 { Run::Done } else { Run::Failed(code) });
        }
    }
}

pub fn start(file: PathBuf, room: WeakEntity<Room>, cx: &mut Context<Room>) {
    let runs = cx.default_global::<Runs>();
    (runs.room, runs.file) = (Some(room), Some(file.clone()));
    cx.spawn(async move |_, cx| {
        let text = cx.background_executor().spawn(async move { std::fs::read_to_string(file).unwrap_or_default() }).await;
        cx.update(|cx| { cx.default_global::<Runs>().read(&text); cx.refresh_windows(); });
    }).detach();
}
/// Keeps it, off the thread of the window.
pub fn keep(cx: &mut App) {
    let runs = cx.default_global::<Runs>();
    let (Some(file), text) = (runs.file.clone(), runs.lines()) else { return };
    cx.background_executor().spawn(async move { let _ = std::fs::write(file, text); }).detach();
}

fn play(mark: &str, command: &str, window: &mut Window, cx: &mut App) {
    let room = cx.default_global::<Runs>().room.clone().and_then(|r| r.upgrade());
    let Some(room) = room else { return };
    if room.update(cx, |room, cx| super::play(room, command, mark, window, cx)) { return; }
    cx.default_global::<Runs>().problem = Some(mark.to_owned());
    let mark = mark.to_owned();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_secs(5)).await;
        cx.update(|cx| { let runs = cx.default_global::<Runs>(); if runs.problem.as_deref() == Some(&mark) { runs.problem = None; cx.refresh_windows(); } });
    }).detach();
    cx.refresh_windows();
}
fn words(text: &'static str, symbol: &'static str, l: Look, scale: f32) -> Div {
    div().flex().items_center().gap(px(4.0)).text_size(px(10.5 * scale)).line_height(px(14.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(glyph(symbol, 12.0 * scale, l.soft)).child(text)
}
/// «Ejecutar», or how it went. A command that was done only says so; one that failed can be tried again.
pub fn button(mark: String, command: String, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    let state = cx.try_global::<Runs>().and_then(|r| r.state(&mark));
    let id = SharedString::from(format!("run-{mark}"));
    let said = |tip: &'static str, what: Div| div().id(id.clone()).child(what).says(tip, "").into_any_element();
    let (title, symbol, tip): (&'static str, &'static str, SharedString) = match state {
        Some(Run::Running) => return said(t!("Se está ejecutando en la terminal de Bruh"), div().flex().items_center().gap(px(5.0)).text_size(px(10.5)).line_height(px(14.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft)
            .child(spinner(id.clone(), l.soft).sized(10.0, 1.4)).child(t!("En marcha"))),
        Some(Run::Done) => return said(t!("Ya se ejecutó en la terminal de Bruh"), words(t!("Ejecutado"), "check", l, 1.0)),
        Some(Run::Failed(code)) => (t!("Volver a intentarlo"), "rotate-cw", if code > 0 { tf!("Falló con el código {code}", code = code).into() } else { t!("Se cortó antes de terminar").into() }),
        None => (t!("Ejecutar"), "play", t!("Ejecutar en la terminal de Bruh").into()),
    };
    tap(id, move |p, _, _| words(title, symbol, l, p.scale))
        .says(tip.clone(), "")
        .on_click(move |_, window, cx| press(&mark, &command, window, cx)).into_any_element()
}
/// A delicate command asks first; asking again takes the question away.
pub fn press(mark: &str, command: &str, window: &mut Window, cx: &mut App) {
    if !delicate::delicate(command) { return play(mark, command, window, cx); }
    let runs = cx.default_global::<Runs>();
    runs.asking = if runs.asking.as_deref() == Some(mark) { None } else { Some(mark.to_owned()) };
    cx.refresh_windows();
}
/// What goes under the header of the block: the question before a delicate command, and why it could not run.
pub fn under(mark: &str, command: &str, cx: &App) -> Vec<AnyElement> {
    let l = Look::of(cx);
    let Some(runs) = cx.try_global::<Runs>() else { return vec![] };
    let mut all = vec![];
    if runs.asking.as_deref() == Some(mark) {
        let orange: Hsla = rgb(if l.paper.l < 0.5 { 0xff9f0a } else { 0xff9500 }).into();
        let answer = |id: &'static str, text: &'static str, weight: FontWeight, color: Hsla, run: Option<(String, String)>| {
            tap(SharedString::from(format!("{id}-{mark}")), move |p, _, _| div().text_size(px(11.5 * p.scale)).font_weight(weight).text_color(color).child(text))
                .on_click(move |_, window, cx| { cx.default_global::<Runs>().asking = None; if let Some((mark, command)) = &run { play(mark, command, window, cx) } cx.refresh_windows(); })
        };
        all.push(div().flex().items_center().gap(px(10.0)).px(px(9.0)).py(px(7.0)).bg(orange.opacity(0.12)).text_size(px(11.5)).line_height(px(15.0))
            .child(div().flex_1().min_w_0().child(delicate::consequence(command)))
            .child(answer("run-no", t!("Cancelar"), FontWeight::NORMAL, l.soft, None))
            .child(answer("run-yes", t!("Ejecutar"), FontWeight::SEMIBOLD, l.ink, Some((mark.to_owned(), command.to_owned())))).into_any_element());
    }
    if runs.problem.as_deref() == Some(mark) {
        all.push(div().px(px(9.0)).pt(px(6.0)).text_size(px(11.5)).line_height(px(15.0)).text_color(l.soft).child(t!("Todas las terminales están ocupadas. Cierra una o espera a que termine.")).into_any_element());
    }
    all
}

#[cfg(test)]
mod tests {
    use super::{Run, Runs};

    #[test]
    fn what_was_run_stays_marked() {
        let mut runs = Runs::default();
        let (one, two) = (bruh_system::shell::mark("a\nls"), bruh_system::shell::mark("b\nls"));
        runs.start(&one);
        assert!(one != two && runs.state(&one) == Some(Run::Running) && runs.lines().is_empty());
        runs.end(&one, 0);
        runs.end(&two, 3);
        let mut again = Runs::default();
        again.read(&runs.lines());
        assert!(again.state(&one) == Some(Run::Done) && again.state(&two) == Some(Run::Failed(3)));
        for i in 0..405 { runs.end(&format!("k{i}"), 0); }
        assert!(runs.lines().lines().count() == 400 && runs.state(&one).is_none());
    }
}
