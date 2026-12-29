//! He swallows the window of the chat for a live conversation: a picture of it runs into his mouth like a cloth through a ring,
//! the nearest part first, while he goes to his place. The window itself is already away (`stage::swallow`).
use super::{hub::*, place::*};
use crate::feel::{ease_in_out, mix};
use gpui::{prelude::*, *};
use std::{sync::Arc, time::{Duration, Instant}};

/// How long he takes to have it all in.
pub const SECONDS: f32 = 0.74;
/// The lines the picture is cut in. Each goes at its own pace, and with these no step is seen on its edge.
const LINES: usize = 200;
/// How much later the farthest line begins than the nearest, for each unit of the way.
const LAG: f32 = 0.6;
/// The width of the last thread, in points.
const THREAD: f32 = 10.0;

pub struct Gulp { pub shown: Option<Shown<GulpView>>, picture: Arc<RenderImage>, from: Rect, area: Rect, start: Option<Instant> }
impl Gulp {
    #[cfg(feature = "puppet")]
    pub fn area(&self) -> Rect { self.area }
    pub fn ready(&self) -> bool { self.shown.is_some() }
    fn part(&self) -> f32 { self.start.map_or(0.0, |s| (s.elapsed().as_secs_f32() / SECONDS / super::slow()).min(1.0)) }
}

/// Where the line `along` of the window (0 its top, 1 its foot) is at `t`: its middle and how wide it is.
fn line(from: Rect, mouth: (f32, f32), thread: f32, along: f32, t: f32) -> (f32, f32, f32) {
    let y = from.y + from.h * along;
    let reach = (from.y - mouth.1).abs().max((from.bottom() - mouth.1).abs()).max(1.0);
    let far = (y - mouth.1).abs() / reach;
    let p = (t * (1.0 + LAG) - far * LAG).clamp(0.0, 1.0);
    // It narrows before it goes up, and it goes up faster the closer it is.
    let (narrow, fall) = (ease_in_out((p * 1.3).min(1.0)), p * p * (1.6 - 0.6 * p));
    (mix(from.mid().0, mouth.0, narrow), mix(y, mouth.1, fall), mix(from.w, thread, narrow))
}

impl Hub {
    /// Puts that picture over the window it is of, still. `go` lets it run.
    pub fn gulp(&mut self, picture: Arc<RenderImage>, from: Rect, cx: &mut Context<Self>) {
        self.gulped(cx);
        let screen = self.screen_of(from.mid());
        let top = Placement { perch: Perch::Top, along: 0.5, ..self.c.spot }.frame(screen);
        // As large as all it may cross, and never out of its screen.
        let all = from.union(self.at).union(top);
        let (x, y) = (all.x.max(screen.full.x).floor(), all.y.max(screen.full.y).floor());
        let area = Rect { x, y, w: (all.right().min(screen.full.right()) - x).ceil(), h: (all.bottom().min(screen.full.bottom()) - y).ceil() };
        let u = screen.unit;
        self.gulp = Some(Gulp { shown: None, picture, from, area, start: None });
        self.open(GULP, area, (area.w / u, area.h / u), 1, |hub, _, cx| cx.new(|cx| { let watch = cx.observe(&hub, |_, _, cx| cx.notify()); GulpView { hub, _watch: watch } }), |h, mut shown, _| {
            let mut ops = vec![];
            shown.pass(true, &mut ops);
            super::person::run_later(ops);
            if let Some(g) = &mut h.gulp { g.shown = Some(shown); }
        }, cx);
    }
    /// The window is away: he lets go of its edge, and in it goes.
    pub fn go(&mut self, cx: &mut Context<Self>) {
        self.unsit(cx);
        if let Some(g) = &mut self.gulp { g.start = Some(Instant::now()); }
        self.tick_soon(cx);
        cx.notify();
    }
    fn gulped(&mut self, cx: &mut Context<Self>) { self.rounds[GULP] += 1; if let Some(w) = self.gulp.take().and_then(|g| g.shown) { shut(w.window, cx) } }
    /// `true` while there is something of it to draw.
    pub fn tick_gulp(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(g) = &self.gulp else { return false };
        if g.start.is_none() { return false; }
        if g.part() < 1.0 { cx.notify(); return true; }
        self.gulped(cx);
        // Down it goes: his face gives the little jump of a swallow.
        if let Some(p) = &self.person { p.view.read(cx).face.read(cx).poke(); }
        cx.notify();
        false
    }
    /// The middle of his mouth.
    fn mouth(&self) -> (f32, f32) { let ((x, y), radius) = self.head(); (x, y + radius * 0.18) }
}

pub struct GulpView { hub: Entity<Hub>, _watch: Subscription }
impl Render for GulpView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let h = self.hub.read(cx);
        let Some(g) = &h.gulp else { return div().into_any_element() };
        let (picture, from, area, t, mouth) = (g.picture.clone(), g.from, g.area, g.part(), h.mouth());
        let u = h.screen_of(from.mid()).unit;
        canvas(|_, _, _| {}, move |_, _, window, _| {
            let at = |x: f32, y: f32| point(px((x - area.x) / u), px((y - area.y) / u));
            if t <= 0.0 { let _ = window.paint_image(Bounds::new(at(from.x, from.y), size(px(from.w / u), px(from.h / u))), Bounds::new(at(from.x, from.y), size(px(from.w / u), px(from.h / u))), Corners::default(), picture, 0, false); return; }
            for i in 0..LINES {
                let (a, b) = (i as f32 / LINES as f32, (i + 1) as f32 / LINES as f32);
                let ((x, y, w), (x1, y1, w1)) = (line(from, mouth, THREAD * u, a, t), line(from, mouth, THREAD * u, b, t));
                let tall = y1 - y;
                // All of it already in.
                if tall < 0.05 * u { continue; }
                let (x, w) = ((x + x1) / 2.0, (w + w1) / 2.0);
                // The whole picture at the size this line has now, seen only through the line.
                let whole = tall / (b - a);
                let image = Bounds::new(at(x - w / 2.0, y - a * whole), size(px(w / u), px(whole / u)));
                let _ = window.paint_image(Bounds::new(at(x - w / 2.0, y), size(px(w / u), px(tall / u + 0.6))), image, Corners::default(), picture.clone(), 0, false);
            }
        }).size_full().into_any_element()
    }
}

/// The picture of the window as he takes it: with its round corners, over the colour of its paper where the window lets the
/// desktop show, and in the order of colours that GPUI draws.
pub fn dressed(mut picture: image::RgbaImage, round: f32, paper: [u8; 3]) -> RenderImage {
    let (w, h) = (picture.width() as f32, picture.height() as f32);
    let r = round.min(w / 2.0).min(h / 2.0);
    for (x, y, p) in picture.enumerate_pixels_mut() {
        let a = p.0[3] as u32;
        let [red, green, blue, _] = p.0;
        let over = |c: u8, under: u8| ((c as u32 * a + under as u32 * (255 - a)) / 255) as u8;
        let (dx, dy) = ((r - x as f32 - 0.5).max(x as f32 + 0.5 - (w - r)).max(0.0), (r - y as f32 - 0.5).max(y as f32 + 0.5 - (h - r)).max(0.0));
        let inside = if dx > 0.0 && dy > 0.0 { (r - dx.hypot(dy) + 0.5).clamp(0.0, 1.0) } else { 1.0 };
        p.0 = [over(blue, paper[2]), over(green, paper[1]), over(red, paper[0]), (inside * 255.0).round() as u8];
    }
    RenderImage::new(vec![image::Frame::new(picture)])
}

/// Longer than this nobody waits for the picture: the window just goes.
pub const PATIENCE: Duration = Duration::from_millis(350);

#[cfg(test)]
mod tests {
    use super::{Rect, dressed, line};
    const WINDOW: Rect = Rect { x: 200.0, y: 100.0, w: 1000.0, h: 700.0 };
    #[test]
    fn the_nearest_goes_in_first_and_no_line_passes_another() {
        for mouth in [(1100.0, 80.0), (720.0, 60.0), (700.0, 400.0), (300.0, 900.0)] {
            for step in 0..=20 {
                let t = step as f32 / 20.0;
                let ys: Vec<f32> = (0..=100).map(|i| line(WINDOW, mouth, 10.0, i as f32 / 100.0, t).1).collect();
                assert!(ys.windows(2).all(|p| p[1] >= p[0] - 0.01), "{mouth:?} {t}");
            }
        }
        // From above, its top is already a thread while its foot has not moved.
        let (top, foot) = (line(WINDOW, (720.0, 60.0), 10.0, 0.0, 0.35), line(WINDOW, (720.0, 60.0), 10.0, 1.0, 0.35));
        assert!(top.2 < 700.0 && foot == (700.0, 800.0, 1000.0), "{top:?} {foot:?}");
    }
    #[test]
    fn it_begins_as_the_window_and_ends_in_his_mouth() {
        for along in [0.0, 0.4, 1.0] {
            assert_eq!(line(WINDOW, (720.0, 60.0), 10.0, along, 0.0), (700.0, 100.0 + 700.0 * along, 1000.0));
            let (x, y, w) = line(WINDOW, (720.0, 60.0), 10.0, along, 1.0);
            assert!((x - 720.0).abs() < 0.1 && (y - 60.0).abs() < 0.1 && (w - 10.0).abs() < 0.1);
        }
    }
    #[test]
    fn the_picture_has_round_corners_and_nothing_clear_in_the_middle() {
        let clear = image::RgbaImage::from_pixel(40, 30, image::Rgba([200, 100, 50, 0]));
        let made = dressed(clear, 10.0, [10, 20, 30]);
        let bytes = made.as_bytes(0).unwrap();
        let at = |x: usize, y: usize| &bytes[(y * 40 + x) * 4..][..4];
        assert_eq!((at(0, 0)[3], at(39, 29)[3]), (0, 0));
        assert_eq!(at(20, 15), [30, 20, 10, 255]);
    }
}
