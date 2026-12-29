//! Pictures of files, kept at the size they are seen. GPUI keeps every file it has painted whole and for ever: a picture of
//! 3200 × 1800 is 22 MB for a thumbnail of a chat, and a day of work filled hundreds. Here each one is brought down once, away from
//! the window, and the ones nobody has looked at for longest go when there are too many. Seen large, the viewer reads it whole.
use futures::channel::oneshot;
use gpui::*;
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{Arc, Mutex}, time::{Duration, Instant}};

type Found = Result<Arc<RenderImage>, ImageCacheError>;
/// The file and the box it covers, in pixels of the screen.
type Key = (PathBuf, u32, u32);
/// What all of them may weigh before the oldest go.
const MOST: usize = 64 << 20;
/// One painted this recently may be on the screen, also when its view has not been drawn again.
const FRESH: Duration = Duration::from_secs(8);

struct Kept { found: Option<Found>, weight: usize, used: Instant, waiting: Vec<EntityId>, _read: Task<()> }
#[derive(Default)]
struct All { kept: HashMap<Key, Kept> }
impl Global for All {}

/// The sizes they are made at, so that a window being stretched does not make one for each step.
fn step(pixels: f32) -> u32 {
    const STEPS: [u32; 14] = [48, 64, 96, 128, 192, 256, 384, 512, 768, 1024, 1536, 2048, 3072, 4096];
    STEPS.into_iter().find(|s| *s as f32 >= pixels).unwrap_or(u32::MAX)
}

/// The picture of a file to be shown in a box of `wide` × `high` points, whether it fills it or fits in it.
pub fn at(path: impl Into<PathBuf>, wide: f32, high: f32) -> ImageSource {
    let path = path.into();
    ImageSource::from(move |window: &mut Window, cx: &mut App| {
        let scale = window.scale_factor();
        look((path.clone(), step(wide * scale), step(high * scale)), window.current_view(), cx)
    })
}
/// The same for who paints it by hand. It is asked for the first time, and until it comes there is nothing or what there was of it.
pub fn get(path: &Path, wide: f32, high: f32, window: &Window, cx: &mut App) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
    let scale = window.scale_factor();
    look((path.to_path_buf(), step(wide * scale), step(high * scale)), window.current_view(), cx)
}
/// Whatever there is of a file, for while the whole of it is read.
pub fn ready(path: &Path, cx: &App) -> Option<Arc<RenderImage>> {
    let kept = &cx.try_global::<All>()?.kept;
    kept.iter().filter(|(k, _)| k.0 == path).filter_map(|(_, one)| one.found.as_ref()?.as_ref().ok()).max_by_key(|i| i.size(0).width.0).cloned()
}
/// Whether it has been read at some size, also when there was nothing to read: what waits for it may go on.
pub fn known(path: &Path, cx: &App) -> bool { cx.try_global::<All>().is_some_and(|all| all.kept.iter().any(|(k, one)| k.0 == path && one.found.is_some())) }
/// A turn may have written it anew.
pub fn forget(path: &Path, cx: &mut App) {
    if !cx.has_global::<All>() { return; }
    let all = &mut cx.global_mut::<All>().kept;
    let keys: Vec<Key> = all.keys().filter(|k| k.0 == path).cloned().collect();
    let gone: Vec<Kept> = keys.iter().filter_map(|k| all.remove(k)).collect();
    for one in gone { let_go(one, cx); }
}
fn let_go(one: Kept, cx: &mut App) {
    if let Some(Ok(image)) = one.found { cx.drop_image(image, None); }
    // Who was waiting for it asks again.
    if !one.waiting.is_empty() { cx.defer(move |cx| for view in one.waiting { cx.notify(view); }); }
}

fn look(key: Key, view: EntityId, cx: &mut App) -> Option<Found> {
    if let Some(one) = cx.default_global::<All>().kept.get_mut(&key) {
        one.used = Instant::now();
        if one.found.is_some() { return one.found.clone(); }
        if !one.waiting.contains(&view) { one.waiting.push(view); }
        return ready(&key.0, cx).map(Ok);
    }
    let whole = ImageAssetLoader::load(Resource::Path(Arc::from(key.0.as_path())), cx);
    let (wide, high) = (key.1, key.2);
    let read = cx.background_spawn(async move {
        // Many at once would each hold a whole picture: a few at a time weigh little and end as soon.
        let _turn = Turn::mine().await;
        whole.await.map(|image| brought_down(image, wide, high))
    });
    let own = key.clone();
    let task = cx.spawn(async move |cx| {
        let found = read.await;
        cx.update(|cx| {
            let Some(one) = cx.global_mut::<All>().kept.get_mut(&own) else { return };
            one.weight = found.as_ref().map_or(0, |i| (0..i.frame_count()).filter_map(|n| i.as_bytes(n)).map(<[u8]>::len).sum());
            one.found = Some(found);
            one.used = Instant::now();
            for view in std::mem::take(&mut one.waiting) { cx.notify(view); }
            tidy(cx);
        });
    });
    // At another size it is there already: it stays while this one is made.
    let before = ready(&key.0, cx).map(Ok);
    cx.global_mut::<All>().kept.insert(key, Kept { found: None, weight: 0, used: Instant::now(), waiting: vec![view], _read: task });
    before
}
/// Leave to read one. The last who asked goes first: it is the one being looked at.
struct Turn;
static LINE: Mutex<(usize, Vec<oneshot::Sender<Turn>>)> = Mutex::new((0, vec![]));
impl Turn {
    async fn mine() -> Option<Turn> {
        let wait = {
            let mut line = LINE.lock().unwrap();
            if line.0 < 3 { line.0 += 1; return Some(Turn); }
            let (give, wait) = oneshot::channel();
            line.1.push(give);
            wait
        };
        wait.await.ok()
    }
}
impl Drop for Turn {
    fn drop(&mut self) {
        let next = { let mut line = LINE.lock().unwrap(); let next = line.1.pop(); if next.is_none() { line.0 -= 1; } next };
        // Who no longer waits gives it back, and it goes to the one behind.
        if let Some(next) = next { drop(next.send(Turn)); }
    }
}
/// The ones out of sight for longest go, until what is left weighs little.
fn tidy(cx: &mut App) {
    let all = &mut cx.global_mut::<All>().kept;
    let ages = all.iter().map(|(k, one)| (k.clone(), one.used, one.weight)).collect();
    let gone: Vec<Kept> = extra(ages, MOST, Instant::now()).iter().filter_map(|k| all.remove(k)).collect();
    for one in gone { let_go(one, cx); }
}
fn extra<K>(mut all: Vec<(K, Instant, usize)>, most: usize, now: Instant) -> Vec<K> {
    let mut weight: usize = all.iter().map(|a| a.2).sum();
    all.sort_by_key(|a| a.1);
    all.into_iter().take_while(|a| {
        let goes = weight > most && now.duration_since(a.1) > FRESH;
        if goes { weight -= a.2; }
        goes
    }).map(|a| a.0).collect()
}

/// The size at which a picture still covers its box, or none when it is no bigger than that.
fn covering((w, h): (u32, u32), wide: u32, high: u32) -> Option<(u32, u32)> {
    let scale = (wide as f64 / w.max(1) as f64).max(high as f64 / h.max(1) as f64);
    // One a little bigger is left alone: it would be softened for nothing.
    (scale < 0.8).then(|| (((w as f64 * scale).round() as u32).max(1), ((h as f64 * scale).round() as u32).max(1)))
}
fn brought_down(image: Arc<RenderImage>, wide: u32, high: u32) -> Arc<RenderImage> {
    let size = image.size(0);
    let Some((w, h)) = covering((size.width.0 as u32, size.height.0 as u32), wide, high) else { return image };
    let mut frames = Vec::with_capacity(image.frame_count());
    for n in 0..image.frame_count() {
        let size = image.size(n);
        let Some(whole) = image.as_bytes(n).and_then(|b| image::ImageBuffer::<image::Rgba<u8>, &[u8]>::from_raw(size.width.0 as u32, size.height.0 as u32, b)) else { return image };
        frames.push(image::Frame::from_parts(smaller(&whole, w, h), 0, 0, image.delay(n)));
    }
    Arc::new(RenderImage::new(frames))
}
/// Brought down by the mean of what falls in each point, weighing each colour by how much of it is seen: otherwise what is clear
/// around a logo leaves a dark rim.
pub(crate) fn smaller<C: std::ops::Deref<Target = [u8]>>(whole: &image::ImageBuffer<image::Rgba<u8>, C>, w: u32, h: u32) -> image::RgbaImage {
    if whole.as_raw().deref().chunks_exact(4).all(|p| p[3] == 255) { return image::imageops::thumbnail(whole, w, h); }
    // Whole numbers all the way: `thumbnail` rounds numbers with decimals by adding half, which here is half of all the light.
    let (wide, high) = whole.dimensions();
    let span = |n: u32, of: u32, all: u32| { let from = (n as u64 * all as u64 / of as u64) as u32; (from, (((n + 1) as u64 * all as u64 / of as u64) as u32).clamp(from + 1, all.max(from + 1))) };
    let mut out = image::RgbaImage::new(w, h);
    for (x, y, to) in out.enumerate_pixels_mut() {
        let ((left, right), (top, bottom)) = (span(x, w, wide), span(y, h, high));
        let (mut sum, mut seen) = ([0u64; 3], 0u64);
        for row in top..bottom { for column in left..right {
            let from = whole.get_pixel(column, row);
            for (s, v) in sum.iter_mut().zip(from.0) { *s += v as u64 * from[3] as u64; }
            seen += from[3] as u64;
        } }
        if seen == 0 { continue; }
        let count = (right - left) as u64 * (bottom - top) as u64;
        let part = |v: u64| ((v + seen / 2) / seen) as u8;
        *to = image::Rgba([part(sum[0]), part(sum[1]), part(sum[2]), ((seen + count / 2) / count) as u8]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{LINE, Turn, covering, extra, smaller, step};
    use futures::{FutureExt, executor::block_on};
    use std::time::{Duration, Instant};
    #[test]
    fn a_picture_keeps_its_shape_and_covers_its_box() {
        assert_eq!(covering((3200, 1800), 818, 460), Some((818, 460)));
        assert_eq!(covering((3200, 1800), 128, 128), Some((228, 128)));
        assert_eq!(covering((1000, 20000), 512, 512), Some((512, 10240)));
        assert_eq!(covering((300, 200), 512, 512), None);
        assert_eq!(covering((550, 550), 512, 512), None);
        assert_eq!((step(10.0), step(128.0), step(129.0), step(9000.0)), (48, 128, 192, u32::MAX));
    }
    #[test]
    fn the_oldest_go_and_what_is_seen_stays() {
        let now = Instant::now() + Duration::from_secs(1000);
        let ago = |s: u64| now - Duration::from_secs(s);
        assert_eq!(extra(vec![("new", ago(1), 50), ("old", ago(100), 50), ("older", ago(200), 50)], 100, now), ["older"]);
        assert_eq!(extra(vec![("a", ago(1), 500), ("b", ago(2), 500)], 100, now), Vec::<&str>::new());
        assert_eq!(extra(vec![("a", ago(100), 40)], 100, now), Vec::<&str>::new());
    }
    #[test]
    fn the_last_who_asked_goes_first_and_who_left_takes_no_turn() {
        let busy: Vec<_> = (0..3).map(|_| block_on(Turn::mine())).collect();
        let (mut old, mut left, mut new) = (Box::pin(Turn::mine()), Box::pin(Turn::mine()), Box::pin(Turn::mine()));
        assert!([&mut old, &mut left, &mut new].into_iter().all(|t| t.now_or_never().is_none()));
        drop(left);
        let mut busy = busy.into_iter();
        drop(busy.next());
        let mine = (&mut new).now_or_never().expect("the last one");
        assert!((&mut old).now_or_never().is_none());
        drop(mine);
        assert!((&mut old).now_or_never().is_some());
        drop(busy);
        assert_eq!(LINE.lock().unwrap().0, 0);
    }
    #[test]
    fn what_is_clear_does_not_darken_the_edge() {
        let mut raw = Vec::new();
        for n in 0..64 { raw.extend(if n % 2 == 0 { [200, 100, 50, 255] } else { [0, 0, 0, 0] }); }
        let whole = image::ImageBuffer::from_raw(8, 8, raw.as_slice()).unwrap();
        let small = smaller(&whole, 2, 2);
        for p in small.pixels() { assert!(p[0].abs_diff(200) <= 1 && p[1].abs_diff(100) <= 1 && p[2].abs_diff(50) <= 1 && p[3].abs_diff(128) <= 1, "{p:?}"); }
    }
}
