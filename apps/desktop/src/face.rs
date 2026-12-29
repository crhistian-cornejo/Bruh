//! Bruh himself. He is drawn in a thread of his own with the same shader on Metal and on DirectX, and the window only shows the
//! last picture, so that he never makes the text wait.
use bruh_figure::*;
use futures::{StreamExt, channel::mpsc};
use gpui::{prelude::*, *};
use std::{sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};
#[cfg(target_os = "macos")]
use std::collections::VecDeque;

#[cfg(target_os = "macos")]
mod layer;

struct Wish {
    pose: Pose, size: (u32, u32), poke: bool, pet: bool, rest: u64, line: Option<(Arc<Sheet>, Sung)>,
    /// The layer he is drawn straight into, waiting for the drawing thread to take it, and the last picture put there.
    #[cfg(target_os = "macos")]
    under: Option<layer::Layer>,
    #[cfg(all(target_os = "macos", feature = "puppet"))]
    last: Option<Kept>,
}
#[cfg(all(target_os = "macos", feature = "puppet"))]
struct Kept(bruh_figure::Buffer);
// SAFETY: a CVPixelBuffer is made to cross threads; the drawing one does not write into one anybody else holds.
#[cfg(all(target_os = "macos", feature = "puppet"))]
unsafe impl Send for Kept {}
/// When each picture of him reached his layer and where the edge cut him, for `bench duck`.
#[cfg(feature = "puppet")]
pub static SEEN: Mutex<Option<Vec<(Instant, f32)>>> = Mutex::new(None);
enum Frame {
    Pixels(Vec<u8>, u32, u32),
    /// From now on he is in his layer and the window shows nothing of him.
    #[cfg(target_os = "macos")]
    Direct,
}
pub struct Face {
    wish: Arc<Mutex<Wish>>, awake: Arc<AtomicBool>, drawing: std::thread::Thread, image: Option<Arc<RenderImage>>, bounds: Bounds<Pixels>, width: f32,
    pub trouble: Option<String>, _frames: Task<()>,
}
impl Face {
    /// `width` in points. He keeps his proportions.
    pub fn new(width: f32, head: bool, window: &mut Window, cx: &mut Context<Self>) -> Face {
        let scale = window.scale_factor();
        let size = ((width * scale) as u32, (width * CANVAS.1 / CANVAS.0 * scale) as u32);
        let wish = Arc::new(Mutex::new(Wish { pose: Pose { head, palette: LOOKS[0], adaptive: true, still: cx.reduce_motion(), ..Pose::default() }, size, poke: false, pet: false, rest: 40, line: None, #[cfg(target_os = "macos")] under: None, #[cfg(all(target_os = "macos", feature = "puppet"))] last: None }));
        let awake = Arc::new(AtomicBool::new(true));
        let (send, mut frames) = mpsc::channel::<Result<Frame, String>>(1);
        let drawing = std::thread::Builder::new().name("cara".into()).spawn({ let (wish, awake) = (wish.clone(), awake.clone()); move || draw(wish, awake, send) }).expect("a thread for the face").thread().clone();
        let frames = cx.spawn_in(window, async move |this, cx| {
            while let Some(frame) = frames.next().await {
                let shown = this.update_in(cx, |face, window, cx| {
                    let old = match frame {
                        Ok(Frame::Pixels(bytes, w, h)) => {
                            let Some(made) = picture(bytes, w, h) else { return };
                            face.image.replace(made)
                        }
                        #[cfg(target_os = "macos")]
                        Ok(Frame::Direct) => face.image.take(),
                        Err(why) => { face.trouble = Some(why); None }
                    };
                    // The picture before this one leaves the memory of the card.
                    if let Some(old) = old { let _ = window.drop_image(old); }
                    cx.notify();
                });
                if shown.is_err() { return; }
            }
        });
        Face { wish, awake, drawing, image: None, bounds: Bounds::default(), width, trouble: None, _frames: frames }
    }
    /// Where an edge cuts him and how far he ducks behind it are seen at once: that is drawn now and not at the next beat of his rest.
    pub fn pose(&self, make: impl FnOnce(&mut Pose)) {
        let cut = { let mut w = self.wish.lock().unwrap(); let before = w.pose.hold; make(&mut w.pose); w.pose.hold != before };
        if cut { self.drawing.unpark(); }
    }
    /// For a window of its own, which draws the picture and hears the hand itself.
    pub fn picture(&self) -> Option<Arc<RenderImage>> { self.image.clone() }
    /// For a window where nothing fades him by opacity: on the Mac he goes straight into a layer of it, without copies and
    /// without the window being drawn again. Elsewhere nothing changes.
    pub fn direct(&self, window: &Window) {
        #[cfg(target_os = "macos")]
        if let Some(layer) = layer::Layer::under(window) { self.wish.lock().unwrap().under = Some(layer); }
        #[cfg(not(target_os = "macos"))]
        let _ = window;
    }
    /// For a photograph of the window, which only has what GPUI draws.
    #[cfg(feature = "puppet")]
    pub fn photo(&mut self, on: bool) {
        #[cfg(target_os = "macos")]
        if let Some(last) = &self.wish.lock().unwrap().last {
            self.image = on.then(|| bruh_figure::read(&last.0).and_then(|(mut bytes, w, h)| { straight(&mut bytes); picture(bytes, w, h) })).flatten();
        }
        #[cfg(not(target_os = "macos"))]
        let _ = on;
    }
    pub fn poke(&self) { self.wish.lock().unwrap().poke = true }
    pub fn pet(&self) { self.wish.lock().unwrap().pet = true }
    /// Milliseconds between pictures while nothing moves.
    pub fn rest(&self, ms: u64) { self.wish.lock().unwrap().rest = ms }
    /// The line of a song on his chest; `Sung::dark` is chosen where he is drawn, from the colour behind the words.
    pub fn sing(&self, line: Option<(Arc<Sheet>, Sung)>) { self.wish.lock().unwrap().line = line; }
    /// Big when he is alone and small beside a conversation.
    pub fn fit(&mut self, width: f32, scale: f32) {
        if self.width == width { return; }
        self.width = width;
        self.wish.lock().unwrap().size = ((width * scale) as u32, (width * CANVAS.1 / CANVAS.0 * scale) as u32);
        self.drawing.unpark();
    }
    /// With the window out of sight he does not spend anything.
    pub fn wake(&self, on: bool) { if self.awake.swap(on, Ordering::Relaxed) != on && on { self.drawing.unpark(); } }
    /// He follows the pointer wherever it is in the window.
    pub fn look(&self, at: Point<Pixels>) {
        let mid = self.bounds.center();
        let to = |v: Pixels, reach: f32| { let v = f32::from(v) / reach; v / (1.0 + v * v).sqrt() };
        self.pose(|p| p.look = [to(at.x - mid.x, 260.0), to(at.y - mid.y, 260.0)]);
    }
}
fn draw(wish: Arc<Mutex<Wish>>, awake: Arc<AtomicBool>, mut send: mpsc::Sender<Result<Frame, String>>) {
    let mut renderer = match Renderer::new() { Ok(r) => r, Err(why) => { let _ = send.try_send(Err(why.to_string())); return; } };
    let (mut him, mut last) = (Figure::new(), Instant::now());
    let mut shown = (0, 0);
    // The first picture already has its final shape.
    him.advance(&Pose { still: true, ..wish.lock().unwrap().pose.clone() }, 0.0);
    let (mut written, mut dark): (Option<Arc<Sheet>>, bool) = (None, false);
    // His layer, the two pictures it may still be showing (so they are not drawn over) and whether the window knows.
    #[cfg(target_os = "macos")]
    let (mut under, mut held, mut told): (Option<layer::Layer>, VecDeque<bruh_figure::Buffer>, bool) = (None, VecDeque::new(), false);
    let mut due = Instant::now();
    let mut cut = None;
    loop {
        // The window went away and took him along.
        if send.is_closed() { return; }
        // Asleep he stays as he was, but there is always a picture of him of the right size.
        if !awake.load(Ordering::Relaxed) && { let w = wish.lock().unwrap(); w.size == shown && w.pose.hold == cut && !him.ducking() } { std::thread::park_timeout(Duration::from_millis(500)); (last, due) = (Instant::now(), Instant::now()); continue; }
        let start = Instant::now();
        let (pose, (w, h), poke, pet, rest, line) = { let mut w = wish.lock().unwrap(); (w.pose.clone(), w.size, std::mem::take(&mut w.poke), std::mem::take(&mut w.pet), w.rest, w.line.clone()) };
        #[cfg(target_os = "macos")]
        if let Some(layer) = wish.lock().unwrap().under.take() { under = Some(layer); }
        if poke { him.poke(); }
        if pet { him.pet(); }
        cut = pose.hold;
        him.advance(&pose, (start - last).as_secs_f32().min(0.1));
        last = start;
        // A line on his chest moves with the song, at every frame as on the Mac app.
        let singing = line.is_some();
        let sung = line.map(|(sheet, sung)| {
            if !written.as_ref().is_some_and(|old| Arc::ptr_eq(old, &sheet)) { renderer.lyric(&sheet); written = Some(sheet); }
            dark = ink(him.uniforms(), dark);
            Sung { dark, ..sung }
        });
        him.motion.sing(sung);
        // `None` when there is nothing to tell the window: the picture is already in his layer.
        #[cfg(not(target_os = "macos"))]
        let direct: Option<Result<Option<Frame>, Failure>> = None;
        #[cfg(target_os = "macos")]
        let direct = under.is_some().then(|| {
            objc2::rc::autoreleasepool(|_| renderer.render_surface(him.uniforms(), w, h)).map(|buffer| {
                if !objc2::rc::autoreleasepool(|_| under.as_mut().is_some_and(|l| l.show(&buffer, (w, h)))) { return None; }
                #[cfg(feature = "puppet")]
                {
                    wish.lock().unwrap().last = Some(Kept(buffer.clone()));
                    if let Some(seen) = &mut *SEEN.lock().unwrap() { seen.push((Instant::now(), him.uniforms()[44][1])); }
                }
                held.push_back(buffer);
                if held.len() > 2 { held.pop_front(); }
                // Told again until it arrives, so the window never keeps an old picture over him.
                if !told { told = send.try_send(Ok(Frame::Direct)).is_ok(); }
                None
            })
        });
        let picture = direct.unwrap_or_else(|| renderer.render(him.uniforms(), w, h).map(|mut bytes| { straight(&mut bytes); Some(Frame::Pixels(bytes, w, h)) }));
        match picture {
            Ok(None) => shown = (w, h),
            Ok(Some(frame)) => match send.try_send(Ok(frame)) { Ok(()) => shown = (w, h), Err(why) => if why.is_disconnected() { return; } },
            // Where memory cannot be shared, the pixels are copied as on Windows.
            #[cfg(target_os = "macos")]
            Err(Failure::Missing(why)) if under.is_some() => { eprintln!("cara: sin superficie compartida: {why}"); if let Some(mut layer) = under.take() { layer.clear(); } }
            // The card can go away: a new driver, another screen.
            Err(Failure::Lost(_)) => match Renderer::new() { Ok(r) => { renderer = r; written = None; } Err(_) => std::thread::sleep(Duration::from_secs(2)) },
            Err(why) => { let _ = send.try_send(Err(why.to_string())); return; }
        }
        // The paces of the Mac app. Counted from the frame before, so a late wake does not make them slower.
        let beat = if pose.still { 100 } else if singing || him.moving() || pose.veil > 0.0 && pose.veil < 1.0 { 16 } else { rest };
        due = (due + Duration::from_millis(beat)).max(Instant::now());
        // Parked and not asleep: the edge of the chat may move under him meanwhile.
        std::thread::park_timeout(due.saturating_duration_since(Instant::now()));
    }
}
fn picture(bytes: Vec<u8>, width: u32, height: u32) -> Option<Arc<RenderImage>> {
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(width, height, bytes)?)])))
}
/// The renderer gives colours already multiplied by their alpha and GPUI wants them plain, or the edges get a dark rim.
pub fn straight(pixels: &mut [u8]) {
    for p in pixels.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a > 0 && a < 255 { for c in &mut p[..3] { *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8; } }
    }
}
/// Dark words on a light chest and light ones on a dark one, with room between the two so they do not flicker (BruhScene.swift).
fn ink(u: &Uniforms, dark: bool) -> bool {
    if u[38][1] > 0.5 { return false }
    let colour = u[30][1] + u[30][0] * 0.088 + 0.39;
    let wave = 0.56 + 0.42 * (std::f32::consts::TAU * (colour + 0.66667)).cos();
    let mix = (u[7][3] * 0.77).min(1.0) * 0.86;
    let light = (u[3][1] * 0.5 + u[5][1] * 0.25 + u[6][1] * 0.25) * (1.0 - mix) + wave * mix;
    if light > 0.69 { true } else if light < 0.52 { false } else { dark }
}
impl Render for Face {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity().downgrade();
        div().id("bruh").w(px(self.width)).h(px(self.width * CANVAS.1 / CANVAS.0)).cursor_pointer().relative().aria_label("Bruh")
            .child(canvas(move |b, _, cx| { let _ = me.update(cx, |f, _| f.bounds = b); }, |_, _, _, _| {}).absolute().size_full())
            .when_some(self.image.clone(), |d, i| d.child(img(ImageSource::Render(i)).size_full()))
            .on_click(cx.listener(|f, _, _, _| f.wish.lock().unwrap().poke = true))
            .on_hover(cx.listener(|f, on: &bool, _, _| if *on { f.wish.lock().unwrap().pet = true }))
    }
}
