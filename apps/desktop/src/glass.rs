//! What Bruh shows over the rest of the screen: the pointer that goes and presses, the ring with its note, and the words he writes
//! on it. A clear window that lets every click through, and that is there only while there is something to see.
use bruh_hands::{Cue, platform::Point as Spot, pointer};
use gpui::{prelude::*, *};
use std::{cell::RefCell, rc::Rc, time::{Duration, Instant}};

const COLORS: [u32; 4] = [0x59bfffff, 0x8c80ffff, 0xff80ccff, 0xffbf73ff];
/// The window comes a moment later than the first cue, so what it draws lives apart from it.
pub struct Glass { pane: Option<(Entity<Pane>, DisplayId, Task<()>)>, window: Rc<RefCell<Option<WindowHandle<Pane>>>>, round: u64 }
struct Pane {
    area: Bounds<Pixels>, from: Spot, to: Spot, start: Instant, trip: f64, rect: Option<bruh_hands::Rect>, ring: bool, note: String, press: Option<Instant>, seen: bool, left: Instant, words: Option<(String, Instant, f64)>, still: bool,
}

impl Glass {
    pub fn new() -> Glass { Glass { pane: None, window: Rc::default(), round: 0 } }
    /// `origin` is where Bruh is: the pointer comes out of him. `ghosts` tells the hands which window the clicks go through.
    pub fn cue(&mut self, cue: Cue, origin: Point<Pixels>, ghosts: impl Fn(&[u64]) + 'static, cx: &mut App) -> Option<(u64, Duration)> {
        let place = match &cue { Cue::Go { rect, .. } | Cue::Move { rect } => Some(point(px((rect.x + rect.w / 2.0) as f32), px((rect.y + rect.h / 2.0) as f32))), Cue::Write { .. } => Some(origin), Cue::Looking { .. } => return None, _ => None };
        if let Some(at) = place {
            let display = cx.displays().into_iter().find(|d| d.bounds().contains(&at)).or_else(|| cx.primary_display())?;
            if self.pane.as_ref().is_none_or(|p| p.1 != display.id()) { self.close(cx); self.open(&*display, origin, ghosts, cx); }
        }
        let pane = self.pane.as_ref()?.0.clone();
        self.round += 1;
        let wait = pane.update(cx, |pane, cx| {
            cx.notify();
            let now = Instant::now();
            let real = |r: pointer::Bounds| bruh_hands::Rect { x: r.x, y: r.y, w: r.w, h: r.h };
            match cue {
                Cue::Go { rect, note, ring, trip } => {
                    let r = real(rect);
                    if pane.seen { pane.from = pane.at(now); }
                    (pane.to, pane.start, pane.trip, pane.rect, pane.ring, pane.note, pane.seen) = (pointer::tip(r, !note.is_empty()), now, trip.max(0.01), Some(r), ring, note, true);
                    90.0
                }
                Cue::Move { rect } => { let r = real(rect); pane.to = pointer::tip(r, !pane.note.is_empty()); pane.rect = Some(r); 90.0 }
                Cue::Press => { pane.press = Some(now); 90.0 }
                Cue::Leave => { pane.seen = false; pane.left = now; pane.note.clear(); pane.ring = false; 1.2 }
                Cue::Write { text, seconds } => { pane.words = Some((text, now, seconds)); seconds + 0.6 }
                Cue::Looking { .. } => 1.0,
            }
        });
        Some((self.round, Duration::from_secs_f64(wait)))
    }
    #[cfg(feature = "puppet")]
    pub fn shot(&self, to: &str, cx: &mut App) { if let Some(w) = &*self.window.borrow() { let to = to.to_owned(); let _ = AnyWindowHandle::from(*w).update(cx, |_, window, cx| { window.refresh(); window.draw(cx).clear(cx); match window.render_to_image() { Ok(i) => { let _ = i.save(&to); eprintln!("foto {to}"); } Err(e) => eprintln!("sin foto: {e}") } }); } else { eprintln!("el puntero no está abierto") } }
    /// Nothing new came since: the window goes away.
    /// Whether the pointer is out: his eyes are on it.
    pub fn pointing(&self, cx: &App) -> bool { self.pane.as_ref().is_some_and(|p| p.0.read(cx).seen) }
    pub fn rest(&mut self, round: u64, cx: &mut App) { if self.round == round { self.close(cx); } }
    pub fn close(&mut self, cx: &mut App) { self.pane = None; if let Some(w) = self.window.borrow_mut().take() { let _ = w.update(cx, |_, w, _| w.remove_window()); } }
    fn open(&mut self, display: &dyn PlatformDisplay, from: Point<Pixels>, ghosts: impl Fn(&[u64]) + 'static, cx: &mut App) {
        let (area, id, still) = (display.bounds(), display.id(), cx.reduce_motion());
        let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(area)), display_id: Some(id), titlebar: None, focus: false, show: true, kind: WindowKind::PopUp, is_movable: false, is_resizable: false, is_minimizable: false, inactive_frame_interval: None, window_background: WindowBackgroundAppearance::Transparent, ..WindowOptions::default() };
        let start = Spot { x: f32::from(from.x) as f64, y: f32::from(from.y) as f64 };
        let now = Instant::now();
        let pane = cx.new(|_| Pane { area, from: start, to: start, start: now, trip: 0.01, rect: None, ring: false, note: String::new(), press: None, seen: false, left: now - Duration::from_secs(1), words: None, still });
        let shown = pane.clone();
        let opening = cx.open_window(options, move |window, _| { if let Some(number) = clear(window) { ghosts(&[number]); } shown });
        let slot = self.window.clone();
        let task = cx.spawn(async move |_| { if let Ok(w) = opening.await { *slot.borrow_mut() = Some(w); } });
        self.pane = Some((pane, id, task));
    }
}
impl Pane {
    fn at(&self, now: Instant) -> Spot { let t = ((now - self.start).as_secs_f64() / self.trip).min(1.0); let e = if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }; pointer::way(self.from, self.to, e) }
}
impl Render for Pane {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let since = |t: Instant| (now - t).as_secs_f64();
        let moving = since(self.start) < self.trip + 0.8 || self.press.is_some_and(|p| since(p) < 0.8) || since(self.left) < 0.4 || self.words.as_ref().is_some_and(|w| since(w.1) < w.2 + 0.5);
        if moving && !self.still || self.words.is_some() { window.request_animation_frame(); }
        let corner = self.area.origin;
        let local = move |p: Spot| point(px(p.x as f32) - corner.x, px(p.y as f32) - corner.y);
        let screen = bruh_hands::Rect { x: f32::from(self.area.origin.x) as f64, y: f32::from(self.area.origin.y) as f64, w: f32::from(self.area.size.width) as f64, h: f32::from(self.area.size.height) as f64 };
        let there = if self.still { 1.0 } else { ((since(self.start) - self.trip * 0.8) / 0.5).clamp(0.0, 1.0) };
        let ring = self.rect.filter(|_| self.ring && self.seen).map(|r| pointer::ring(r, screen));
        let shown = if self.seen { 1.0 } else { (1.0 - since(self.left) / 0.3).max(0.0) };
        let (tip, press) = (local(if self.still { self.to } else { self.at(now) }), self.press.map(since));
        let drawn = canvas(|_, _, _| {}, move |_, _, window, _| {
            if let Some(r) = ring { around(Bounds::new(local(Spot { x: r.x, y: r.y }), size(px(r.w as f32), px(r.h as f32))), there as f32, window); }
            if let Some(t) = press { for (i, delay) in [0.0, 0.1].into_iter().enumerate() { let t = ((t - delay) / 0.58).clamp(0.0, 1.0) as f32; if t > 0.0 && t < 1.0 { let r = 5.0 + 33.0 * (1.0 - (1.0 - t).powi(2)); let ink: Hsla = if i == 0 { white() } else { rgba(COLORS[1]).into() }; circle(tip, r, px(if i == 0 { 2.5 } else { 4.0 }), ink.opacity(1.0 - t), window); } } }
            if shown > 0.0 { arrow(tip, shown as f32, window); }
        }).size_full().absolute();
        let note = ring.filter(|_| !self.note.is_empty() && there > 0.3).map(|r| { let at = local(pointer::note(r, screen, 208.0, 34.0)); div().absolute().left(at.x).top(at.y).max_w(px(228.0)).px(px(10.0)).py(px(6.0)).rounded(px(12.0)).bg(black().opacity(0.9)).border_1().border_color(white().opacity(0.18)).text_color(white()).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(self.note.clone()) });
        let words = self.words.clone().filter(|w| since(w.1) < w.2 + 0.4).map(|(text, start, seconds)| {
            let t = since(start);
            // They appear as they are written, and fade at the end.
            let count = if self.still { usize::MAX } else { (t * 38.0) as usize };
            div().absolute().inset_0().flex().items_center().justify_center().child(div().max_w(relative(0.7)).px(px(34.0)).py(px(22.0)).rounded(px(26.0)).bg(black().opacity(0.72)).text_color(white()).text_size(px(34.0)).font_weight(FontWeight::SEMIBOLD).opacity(((seconds + 0.4 - t) / 0.4).clamp(0.0, 1.0) as f32).child(text.chars().take(count).collect::<String>()))
        });
        div().size_full().relative().child(drawn).children(note).children(words)
    }
}
fn arrow(tip: Point<Pixels>, alpha: f32, window: &mut Window) {
    let bones = [(0.15, 0.15), (0.86, 0.38), (0.535, 0.52), (0.385, 0.80)].map(|(x, y)| point(tip.x + px(27.0 * (x - 0.05)), tip.y + px(27.0 * (y - 0.05))));
    for (width, colors) in [(12.0, true), (7.0, false)] {
        let ink = |i: usize| -> Hsla { if colors { let c: Hsla = rgba(COLORS[i % 3]).into(); c.opacity(0.95 * alpha) } else { white().opacity(alpha) } };
        for i in 0..4 { let mut p = PathBuilder::stroke(px(width)); p.move_to(bones[i]); p.line_to(bones[(i + 1) % 4]); if let Ok(p) = p.build() { window.paint_path(p, ink(i)); } }
        for (i, at) in bones.iter().enumerate() { window.paint_quad(fill(Bounds::centered_at(*at, size(px(width), px(width))), ink(i)).corner_radii(px(width / 2.0))); }
    }
    let mut p = PathBuilder::fill();
    p.add_polygon(&bones, true);
    if let Ok(p) = p.build() { window.paint_path(p, white().opacity(alpha)); }
}
fn circle(at: Point<Pixels>, r: f32, width: Pixels, ink: Hsla, window: &mut Window) { window.paint_quad(outline(Bounds::centered_at(at, size(px(r * 2.0), px(r * 2.0))), ink, BorderStyle::Solid).corner_radii(px(r)).border_widths(width)); }
/// The ring closes around the thing, going through his colours.
fn around(b: Bounds<Pixels>, t: f32, window: &mut Window) {
    let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
    let r = 14f32.min(h / 2.0).min(w / 2.0);
    let (x, y) = (f32::from(b.origin.x), f32::from(b.origin.y));
    let mut line = Vec::new();
    for (cx, cy, a) in [(x + w - r, y + r, -90.0), (x + w - r, y + h - r, 0.0), (x + r, y + h - r, 90.0), (x + r, y + r, 180.0)] { for i in 0..=8 { let a = f32::to_radians(a + 90.0 * i as f32 / 8.0); line.push(point(px(cx + r * a.cos()), px(cy + r * a.sin()))); } }
    line.push(line[0]);
    let steps = line.len() - 1;
    let until = (steps as f32 * t).ceil() as usize;
    for i in 0..until {
        let at = i as f32 / steps as f32 * 4.0;
        let (a, c): (Rgba, Rgba) = (rgba(COLORS[at as usize % 4]), rgba(COLORS[(at as usize + 1) % 4]));
        let m = at.fract();
        let ink = Rgba { r: a.r + (c.r - a.r) * m, g: a.g + (c.g - a.g) * m, b: a.b + (c.b - a.b) * m, a: 1.0 };
        let mut p = PathBuilder::stroke(px(3.5));
        p.move_to(line[i]); p.line_to(line[i + 1]);
        if let Ok(p) = p.build() { window.paint_path(p, ink); }
    }
}

/// Lets the mouse through, keeps it over the rest, and gives its number for the hands.
#[cfg(target_os = "macos")]
fn clear(window: &Window) -> Option<u64> {
    use objc2::{msg_send, runtime::AnyObject};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw() else { return None };
    let view = handle.ns_view.as_ptr() as *mut AnyObject;
    // SAFETY: GPUI gives the view of a window that is alive, on the thread of the interface.
    unsafe {
        let host: *mut AnyObject = msg_send![view, window];
        if host.is_null() { return None; }
        let _: () = msg_send![host, setIgnoresMouseEvents: true];
        let _: () = msg_send![host, setHasShadow: false];
        // In every space, still, and beside apps in full screen.
        let _: () = msg_send![host, setCollectionBehavior: (1usize | 1 << 4 | 1 << 8)];
        let number: isize = msg_send![host, windowNumber];
        u64::try_from(number).ok()
    }
}
#[cfg(windows)]
fn clear(window: &Window) -> Option<u64> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw() else { return None };
    let host = handle.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    // SAFETY: the window is alive and belongs to this thread.
    unsafe {
        let style = GetWindowLongPtrW(host, GWL_EXSTYLE);
        SetWindowLongPtrW(host, GWL_EXSTYLE, style | (WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST) as isize);
        SetLayeredWindowAttributes(host, 0, 255, LWA_ALPHA);
    }
    Some(handle.hwnd.get() as u64)
}
