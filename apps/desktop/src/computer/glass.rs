//! The screen of a computer, painted here. The mouse and the keyboard only go in while the user has the control.
use super::Shared;
use bruh_computer::rfb::{self, News, Screen};
use futures::{StreamExt, channel::mpsc};
use gpui::{prelude::*, *};
use std::sync::Arc;

pub struct Glass {
    shared: Arc<Shared>, name: String,
    /// Nothing while the window is out of sight.
    screen: Option<Arc<Screen>>,
    picture: Option<Arc<RenderImage>>,
    seen: (u32, u32), room: Bounds<Pixels>,
    pub held: bool,
    /// The buttons that are down in there.
    buttons: u8, wheel: f32,
    pub count: u64,
    focus: FocusHandle, _hear: Option<Task<()>>,
}
/// Longer than this is not something that is typed.
const PASTE: usize = 4000;
impl Glass {
    pub fn new(shared: Arc<Shared>, name: String, _: &mut Window, cx: &mut Context<Self>) -> Glass {
        let mut made = Glass { shared, name, screen: None, picture: None, seen: (1280, 800), room: Bounds::default(), held: false, buttons: 0, wheel: 0.0, count: 0, focus: cx.focus_handle(), _hear: None };
        made.listen(cx);
        made
    }
    pub fn rest(&mut self, on: bool, cx: &mut Context<Self>) { if on { (self.screen, self._hear) = (None, None); } else if self.screen.is_none() { self.listen(cx); } }
    fn listen(&mut self, cx: &mut Context<Self>) {
        let (shared, name) = (self.shared.clone(), self.name.clone());
        self._hear = Some(cx.spawn(async move |me, cx| loop {
            let (tell, mut heard) = mpsc::unbounded();
            let machine = shared.keeper.one(&name).machine.clone();
            let opened = cx.background_executor().spawn(async move { Screen::open(&machine, move |news| { let _ = tell.unbounded_send(news); }) }).await;
            if let Ok(screen) = opened {
                if me.update(cx, |me, _| me.screen = Some(Arc::new(screen))).is_err() { return; }
                while let Some(mut news) = heard.next().await {
                    // Several may have come while the window was busy: only the last one is there.
                    while let Ok(more) = heard.try_recv() { news = more; }
                    if news == News::Gone || me.update(cx, |me, cx| me.take(cx)).is_err() { break; }
                }
            }
            // Cut: it was turned off, or its line fell and there is another one.
            if me.update(cx, |me, _| me.screen = None).is_err() { return; }
            let (again, who) = (shared.clone(), name.clone());
            cx.background_executor().spawn(async move { again.keeper.check(&who) }).await;
            cx.background_executor().timer(std::time::Duration::from_secs(1)).await;
        }));
    }
    fn take(&mut self, cx: &mut Context<Self>) {
        let Some(f) = self.screen.as_ref().and_then(|s| s.frame()) else { return };
        self.count += 1;
        self.seen = (f.width, f.height);
        let Some(whole) = image::RgbaImage::from_raw(f.width, f.height, f.pixels) else { return };
        if let Some(old) = self.picture.replace(Arc::new(RenderImage::new(vec![image::Frame::new(whole)]))) { cx.drop_image(old, None); }
        cx.notify();
    }
    fn seat(&self) -> Bounds<Pixels> {
        let (w, h) = (f32::from(self.room.size.width), f32::from(self.room.size.height));
        let k = (w / self.seen.0 as f32).min(h / self.seen.1 as f32).max(0.0);
        Bounds::centered_at(self.room.center(), size(px(self.seen.0 as f32 * k), px(self.seen.1 as f32 * k)))
    }
    fn at(&self, p: Point<Pixels>) -> (u32, u32) {
        let glass = self.seat();
        let part = |v: Pixels, from: Pixels, long: Pixels, all: u32| ((f32::from(v - from) / f32::from(long).max(1.0)).clamp(0.0, 1.0) * (all - 1) as f32).round() as u32;
        (part(p.x, glass.origin.x, glass.size.width, self.seen.0), part(p.y, glass.origin.y, glass.size.height, self.seen.1))
    }
    fn mine(&self) -> Option<&Screen> { self.screen.as_deref().filter(|_| self.held) }
    fn point(&self, p: Point<Pixels>) { if let Some(s) = self.mine() { let (x, y) = self.at(p); s.point(x, y, self.buttons); } }
    fn button(&mut self, which: MouseButton, down: bool, p: Point<Pixels>) {
        let bit = match which { MouseButton::Left => 1, MouseButton::Middle => 2, MouseButton::Right => 4, _ => return };
        if !down && self.buttons & bit == 0 { return; }
        if down { self.buttons |= bit } else { self.buttons &= !bit }
        self.point(p);
    }
    fn roll(&mut self, e: &ScrollEvent) {
        if self.mine().is_none() { return; }
        // Each turn of the wheel moves a page some fifty points.
        self.wheel += f32::from(e.delta.pixel_delta(px(50.0)).y);
        let (x, y) = self.at(e.position);
        while self.wheel.abs() >= 50.0 { let down = self.wheel < 0.0; if let Some(s) = self.mine() { s.wheel(x, y, down); } self.wheel += if down { 50.0 } else { -50.0 }; }
    }
    pub fn write(&self, words: &str) {
        let Some(screen) = self.screen.clone().filter(|_| self.held) else { return };
        let words: String = words.chars().take(PASTE).collect();
        // Its line may be full, and the window does not wait for it.
        std::thread::spawn(move || screen.write(&words));
    }
    fn key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let Some(screen) = self.mine() else { return };
        // ⌘ is the Control of in there. What is copied in the Mac is written, as nothing of it goes in by itself.
        if k.modifiers.secondary(cx) || k.modifiers.control {
            if k.key == "v" && k.modifiers.secondary(cx) { if let Some(words) = cx.read_from_clipboard().and_then(|c| c.text()) { self.write(&words); } return cx.stop_propagation(); }
            // What belongs to the window stays in the window.
            if k.modifiers.secondary(cx) && ["q", "w", "m", "h", ","].contains(&k.key.as_str()) { return; }
            let Some(sym) = rfb::named(&k.key).or_else(|| k.key.chars().next().filter(|_| k.key.chars().count() == 1).map(rfb::sym)) else { return };
            held(screen, &[Some(rfb::CONTROL), k.modifiers.shift.then_some(rfb::SHIFT)], sym);
        } else if let Some(sym) = rfb::named(&k.key) { held(screen, &[k.modifiers.shift.then_some(rfb::SHIFT), k.modifiers.alt.then_some(rfb::ALT)], sym); }
        else if let Some(c) = k.key_char.as_deref().filter(|c| !c.is_empty()) { screen.write(c); } else { return; }
        cx.stop_propagation();
    }
    fn measured(&mut self, b: Bounds<Pixels>, cx: &mut Context<Self>) {
        if self.room == b { return; }
        self.room = b;
        // While the window draws nobody hears a notice.
        let me = cx.entity();
        cx.defer(move |cx| me.update(cx, |_, cx| cx.notify()));
    }
}
fn held(screen: &Screen, with: &[Option<u32>], sym: u32) {
    for m in with.iter().flatten() { screen.key(*m, true); }
    screen.press(sym);
    for m in with.iter().rev().flatten() { screen.key(*m, false); }
}
impl Focusable for Glass { fn focus_handle(&self, _: &App) -> FocusHandle { self.focus.clone() } }
impl Render for Glass {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.weak_entity();
        let (glass, origin, l) = (self.seat(), self.room.origin, crate::look::Look::of(cx));
        let ring = if self.held { crate::scenery::accent(cx) } else { l.ink.opacity(0.12) };
        div().size_full().relative().child(canvas(move |b, _, cx| { let _ = me.update(cx, |me, cx| me.measured(b, cx)); }, |_, _, _, _| {}).absolute().size_full())
            .when(self.picture.is_none(), |d| d.child(div().absolute().inset_0().flex().items_center().justify_center().child(crate::scenery::loops::spinner("computer-first", l.ink).sized(16.0, 2.0))))
            .when_some(self.picture.clone(), |d, picture| d.child(div().id("computer-glass").track_focus(&self.focus).absolute()
                .left(glass.origin.x - origin.x).top(glass.origin.y - origin.y).w(glass.size.width).h(glass.size.height).rounded(px(8.0)).overflow_hidden().cursor_default()
                .child(img(ImageSource::Render(picture)).size_full().rounded(px(8.0)))
                .child(div().absolute().inset_0().rounded(px(8.0)).border(px(if self.held { 2.0 } else { 1.0 })).border_color(ring))
                .on_any_mouse_down(cx.listener(|me, e: &MouseDownEvent, window, cx| if me.held { me.focus.focus(window, cx); me.button(e.button, true, e.position); cx.stop_propagation(); }))
                .on_scroll(cx.listener(|me, e, _, cx| if me.held { me.roll(e); cx.stop_propagation(); }))
                .on_key_down(cx.listener(|me, e, _, cx| me.key(e, cx)))))
            .on_mouse_move(cx.listener(|me, e: &MouseMoveEvent, _, _| if me.held && (me.buttons != 0 || me.seat().contains(&e.position)) { if e.pressed_button.is_none() { me.buttons = 0; } me.point(e.position); }))
            .capture_any_mouse_up(cx.listener(|me, e: &MouseUpEvent, _, _| me.button(e.button, false, e.position)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|me, e: &MouseUpEvent, _, _| me.button(e.button, false, e.position)))
    }
}
