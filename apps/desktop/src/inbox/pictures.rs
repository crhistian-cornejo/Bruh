//! Small pictures, of people and of what they send: decoded away from the window at the size they are drawn, and kept in a cache
//! of a set size. A new picture of someone is a new file, so the old one simply leaves.
use gpui::{App, AppContext as _, Global, RenderImage};
use std::{collections::{HashMap, VecDeque}, path::PathBuf, sync::Arc};

const KEPT: usize = 180;
/// The sides they are decoded to.
pub const FACE: u32 = 96;
pub const SHOT: u32 = 720;

#[derive(Clone)]
pub enum Shot { Loading, /// With its width over its height.
    Ready(Arc<RenderImage>, f32), Gone }
type Key = (PathBuf, u32);
#[derive(Default)]
struct Cache { shots: HashMap<Key, Shot>, order: VecDeque<Key> }
impl Global for Cache {}

/// The picture in a file, no larger than `side`. While it is being read the window is not waiting.
pub fn shot(path: &str, side: u32, cx: &mut App) -> Shot {
    if path.is_empty() { return Shot::Gone; }
    let key = (PathBuf::from(path), side);
    let cache = cx.default_global::<Cache>();
    if let Some(found) = cache.shots.get(&key) {
        let found = found.clone();
        if cache.order.back() != Some(&key) { cache.order.retain(|k| *k != key); cache.order.push_back(key); }
        return found;
    }
    cache.shots.insert(key.clone(), Shot::Loading);
    cache.order.push_back(key.clone());
    let mut dropped = vec![];
    while cache.order.len() > KEPT {
        let Some(old) = cache.order.pop_front() else { break };
        if let Some(Shot::Ready(image, _)) = cache.shots.remove(&old) { dropped.push(image); }
    }
    for image in dropped { cx.drop_image(image, None); }
    let at = key.0.clone();
    let read = cx.background_spawn(async move { decode(&at, side) });
    cx.spawn(async move |cx| {
        let found = read.await.map_or(Shot::Gone, |(image, ratio)| Shot::Ready(image, ratio));
        cx.update(|cx| {
            if let Some(slot) = cx.default_global::<Cache>().shots.get_mut(&key) { *slot = found; }
            cx.refresh_windows();
        });
    }).detach();
    Shot::Loading
}
fn decode(path: &std::path::Path, side: u32) -> Option<(Arc<RenderImage>, f32)> {
    // By what it holds: a `.thumb` is a JPEG.
    let whole = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let ratio = whole.width() as f32 / whole.height().max(1) as f32;
    let mut small = if whole.width() > side || whole.height() > side { whole.thumbnail(side, side) } else { whole }.to_rgba8();
    // The window takes them as BGRA.
    for pixel in small.pixels_mut() { pixel.0.swap(0, 2); }
    Some((Arc::new(RenderImage::new(vec![image::Frame::new(small)])), ratio))
}
