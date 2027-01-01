//! «Proyecto en blanco»: a name and nothing else.
use super::{DETAILS, FIELD, INSET, enter, place};
use crate::{life::projects, look::*, room::Room, typing::menu::{Heard, Inside, PAD, Panel, ROW_INSET}};
use bruh_core::create;
use gpui::{prelude::*, *};
use gpui_component::input::{InputEvent, InputState};

pub struct Namer { room: WeakEntity<Room>, field: Entity<InputState>, busy: bool, error: Option<String>, _subs: Vec<Subscription> }
impl Namer {
    pub fn open(room: &WeakEntity<Room>, window: &mut Window, cx: &mut App) -> Panel {
        let room = room.clone();
        let namer = cx.new(|cx| {
            let field = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Nombre del proyecto")));
            let subs = vec![cx.subscribe(&field, |n: &mut Namer, _, e: &InputEvent, cx| if matches!(e, InputEvent::Change) { n.error = None; cx.notify(); })];
            Namer { room, field, busy: false, error: None, _subs: subs }
        });
        Panel::new(namer, cx)
    }
    fn name(&self, cx: &App) -> String { self.field.read(cx).value().trim().to_owned() }
    fn ready(&self, cx: &App) -> bool { !self.busy && create::named(&self.name(cx)) }
    fn go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(parent) = self.room.upgrade().and_then(|r| projects::for_new(r.read(cx))).filter(|_| self.ready(cx)) else { return };
        let (name, room) = (self.name(cx), self.room.clone());
        (self.busy, self.error) = (true, None);
        let work = cx.background_executor().spawn(async move { create::blank(&parent, &name) });
        cx.spawn_in(window, async move |this, cx| {
            let done = work.await;
            let _ = cx.update(|window, cx| {
                // Closed in that instant: it joins the list and nobody is moved.
                let here = this.upgrade().is_some();
                match done {
                    Ok(path) => { let path = path.to_string_lossy().into_owned(); let _ = room.update(cx, |room, cx| { room.desk.keep_space(&path); if here { enter(room, path, window, cx) } }); }
                    Err(why) => { let _ = this.update(cx, |n, cx| { (n.busy, n.error) = (false, Some(why)); cx.notify(); }); }
                }
            });
        }).detach();
        cx.notify();
    }
}
impl Focusable for Namer { fn focus_handle(&self, cx: &App) -> FocusHandle { self.field.focus_handle(cx) } }
impl Inside for Namer {
    const WIDE: f32 = 260.0;
    fn tall(&self, _: &App) -> f32 { FIELD + 1.0 + 2.0 * PAD + DETAILS }
    fn held(&self, cx: &App) -> bool { self.busy || !self.name(cx).is_empty() }
    fn key(&mut self, stroke: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> Heard {
        match stroke.key.as_str() {
            "enter" => { self.go(window, cx); Heard::Kept }
            "escape" => Heard::Back,
            "left" if self.field.read(cx).value().is_empty() => Heard::Back,
            "tab" | "up" | "down" => Heard::Kept,
            _ => Heard::Pass,
        }
    }
}
impl Render for Namer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (l, name, ready) = (Look::of(cx), self.name(cx), self.ready(cx));
        let title: SharedString = if self.busy { t!("Creando…").into() } else if name.is_empty() { t!("Crear proyecto").into() } else { tf!("Crear «{name}»", name = name).into() };
        let note = match &self.error { Some(why) => Some((why.clone(), l.bad)), None => place(&self.room, &name, cx).map(|p| (p, l.soft)) };
        div().size_full().flex().flex_col()
            .child(TextField::new(&self.field, cx).h(px(FIELD)).px(px(INSET)).rounded_none().bg(transparent_black()))
            .child(div().h(px(1.0)).mx(px(INSET)).flex_none().bg(l.ink.opacity(0.09)))
            .child(div().px(px(PAD)).py(px(PAD + ROW_INSET)).child(div().id("newproject-create").h(px(DETAILS - 2.0 * ROW_INSET)).px(px(INSET - PAD)).flex().items_center().gap(px(8.0)).rounded(corner::ROW)
                // The one that Enter presses is lit as soon as it can be.
                .when(ready, |d| d.bg(l.ink.opacity(0.10)).cursor_pointer().on_click(cx.listener(|n, _, window, cx| n.go(window, cx))))
                .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
                    .child(div().truncate().text_size(px(13.0)).line_height(px(16.0)).when(!ready && !self.busy, |d| d.opacity(0.5)).child(title))
                    .children(note.map(|(words, ink)| div().truncate().text_size(px(11.0)).line_height(px(14.0)).text_color(ink).child(words))))
                .when(self.busy, |d| d.child(Spinner::new(l.ink)))))
    }
}
