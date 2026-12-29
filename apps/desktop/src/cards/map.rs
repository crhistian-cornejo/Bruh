//! The picture under the pins: on the Mac a photo of MapKit, light or dark as the app, made out of sight and kept on disk; on
//! Windows, and while it comes, a drawing of its own without any network.
use crate::look::*;
use bruh_core::ui::{Region, mercator, unmercator};
use gpui::{prelude::*, *};
use std::{collections::HashMap, path::PathBuf, rc::Rc, sync::Arc};

/// The photo and where each point fell in it.
#[derive(Clone)]
pub struct Picture { pub image: Arc<RenderImage>, pub points: Rc<Vec<(f32, f32)>> }
enum Snapshot { Pending, Ready(Picture), Failed(std::time::Instant) }
#[derive(Default)]
struct Maps { made: HashMap<String, Snapshot>, folder: PathBuf, roads: HashMap<String, Road>, /** Who waits for each one: only they are drawn again when it comes. */ waiting: HashMap<String, Vec<EntityId>> }
impl Global for Maps {}
impl Maps {
    fn wait(&mut self, key: &str, who: EntityId) { let all = self.waiting.entry(key.into()).or_default(); if !all.contains(&who) { all.push(who); } }
}
fn arrived(key: &str, cx: &mut App) { for who in cx.default_global::<Maps>().waiting.remove(key).unwrap_or_default() { cx.notify(who); } }
pub fn keep_in(folder: PathBuf, cx: &mut App) { cx.default_global::<Maps>().folder = folder; }

/// The way between two points: still being worked out, or none.
#[derive(Clone, Debug)]
pub enum Road { Coming, None, Found { points: Rc<Vec<(f64, f64)>>, meters: f64, seconds: f64 } }
/// Worked out once by the maps of the Mac, which are not on Windows.
pub fn road(from: (f64, f64), to: (f64, f64), walk: bool, who: EntityId, cx: &mut App) -> Road {
    if cfg!(not(target_os = "macos")) { return Road::None; }
    let key = format!("{from:?}{to:?}{walk}");
    let maps = cx.default_global::<Maps>();
    if let Some(known) = maps.roads.get(&key).cloned() { if matches!(known, Road::Coming) { maps.wait(&key, who); } return known; }
    maps.roads.insert(key.clone(), Road::Coming);
    maps.wait(&key, who);
    cx.spawn(async move |cx| {
        let made = cx.background_executor().spawn(async move { way(from, to, walk) }).await;
        cx.update(|cx| { cx.default_global::<Maps>().roads.insert(key.clone(), made.map_or(Road::None, |(points, meters, seconds)| Road::Found { points: Rc::new(points), meters, seconds })); arrived(&key, cx); });
    }).detach();
    Road::Coming
}
type Line = (Vec<(f64, f64)>, f64, f64);
#[cfg(target_os = "macos")]
fn way(from: (f64, f64), to: (f64, f64), walk: bool) -> Option<Line> { bruh_system::places::way(from, to, walk).ok().filter(|w| w.points.len() > 1).map(|w| (w.points, w.meters, w.seconds)) }
#[cfg(not(target_os = "macos"))]
fn way(_: (f64, f64), _: (f64, f64), _: bool) -> Option<Line> { None }
/// «18 min · 6,2 km».
pub fn told(meters: f64, seconds: f64) -> String {
    let minutes = (seconds / 60.0).round().max(1.0) as u64;
    let time = match (minutes / 60, minutes % 60) { (0, m) => tf!("{} min", m), (h, 0) => format!("{h} h"), (h, m) => tf!("{h} h {m} min", h = h, m = m) };
    let far = if meters < 950.0 { format!("{} m", ((meters / 50.0).round() * 50.0).max(50.0) as i64) } else { format!("{} km", super::spec::number(meters / 1000.0, if meters < 20_000.0 { 1 } else { 0 })) };
    format!("{time} · {far}")
}

/// The photo of that region, asked once. `None` while it comes, if it cannot be made and on Windows.
pub fn picture(region: Region, wide: f32, high: f32, dark: bool, at: &Rc<Vec<(f64, f64)>>, who: EntityId, cx: &mut App) -> Option<Picture> {
    if cfg!(windows) { return None; }
    let key = name(region, wide, high, dark, at);
    let maps = cx.default_global::<Maps>();
    match maps.made.get(&key) {
        Some(Snapshot::Ready(photo)) => return Some(photo.clone()),
        Some(Snapshot::Pending) => { maps.wait(&key, who); return None; }
        Some(Snapshot::Failed(at)) if at.elapsed().as_secs() < 60 => return None,
        _ => {}
    }
    let folder = maps.folder.clone();
    maps.made.insert(key.clone(), Snapshot::Pending);
    maps.wait(&key, who);
    let at: Vec<(f64, f64)> = at.to_vec();
    cx.spawn(async move |cx| {
        // With a bad line it is asked again, a few times and each one later, or the streets would never come.
        for wait in [2, 4, 8, 0] {
            let (folder, named, at) = (folder.clone(), key.clone(), at.clone());
            let made = cx.background_executor().spawn(async move { load(folder, &named, region, wide, high, dark, &at) }).await;
            if let Some((image, points)) = made { return cx.update(|cx| { cx.default_global::<Maps>().made.insert(key.clone(), Snapshot::Ready(Picture { image, points: Rc::new(points) })); arrived(&key, cx); }); }
            if wait > 0 { cx.background_executor().timer(std::time::Duration::from_secs(wait)).await; }
        }
        // Release watchers after the last attempt. A later visit can try again.
        cx.update(|cx| {
            let maps = cx.default_global::<Maps>();
            maps.waiting.remove(&key);
            maps.made.insert(key, Snapshot::Failed(std::time::Instant::now()));
        });
    }).detach();
    None
}
/// The name of its file: all that changes what it shows.
fn name(r: Region, wide: f32, high: f32, dark: bool, at: &[(f64, f64)]) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    let fix = |v: f64| (v * 1e6).round() as i64;
    (fix(r.lat), fix(r.lon), fix(r.lat_span), fix(r.lon_span), wide as u32, high as u32, dark).hash(&mut h);
    for &(a, b) in at { (fix(a), fix(b)).hash(&mut h); }
    format!("{:016x}", h.finish())
}
#[cfg(target_os = "macos")]
fn load(folder: PathBuf, key: &str, r: Region, wide: f32, high: f32, dark: bool, at: &[(f64, f64)]) -> Option<(Arc<RenderImage>, Vec<(f32, f32)>)> {
    let (png, points) = (folder.join(format!("{key}.png")), folder.join(format!("{key}.json")));
    let kept = std::fs::read(&png).ok().zip(std::fs::read(&points).ok().and_then(|b| serde_json::from_slice::<Vec<(f32, f32)>>(&b).ok())).filter(|k| k.1.len() == at.len());
    let (bytes, found) = match kept {
        Some(k) => k,
        None => {
            let shot = bruh_system::places::snapshot((r.lat, r.lon), (r.lat_span, r.lon_span), wide as f64, high as f64, dark, at).ok()?;
            let _ = std::fs::create_dir_all(&folder);
            prune(&folder);
            let _ = std::fs::write(&png, &shot.png);
            let _ = std::fs::write(&points, serde_json::to_vec(&shot.points).unwrap_or_default());
            (shot.png, shot.points)
        }
    };
    Some((super::frame::decode(&bytes, 2400)?, found))
}
#[cfg(not(target_os = "macos"))]
fn load(_: PathBuf, _: &str, _: Region, _: f32, _: f32, _: bool, _: &[(f64, f64)]) -> Option<(Arc<RenderImage>, Vec<(f32, f32)>)> { None }
/// A photo that is not kept: of a map that is being moved, where each one is seen once.
#[cfg(target_os = "macos")]
pub fn fresh(r: Region, wide: f32, high: f32, dark: bool, at: &[(f64, f64); 2]) -> Option<(Arc<RenderImage>, [(f32, f32); 2])> {
    let shot = bruh_system::places::snapshot((r.lat, r.lon), (r.lat_span, r.lon_span), wide as f64, high as f64, dark, at).ok()?;
    let image = super::frame::decode(&shot.png, 4000)?;
    Some((image, [*shot.points.first()?, *shot.points.get(1)?]))
}
#[cfg(not(target_os = "macos"))]
pub fn fresh(_: Region, _: f32, _: f32, _: bool, _: &[(f64, f64); 2]) -> Option<(Arc<RenderImage>, [(f32, f32); 2])> { None }
/// The oldest go when there are many.
#[cfg(target_os = "macos")]
fn prune(folder: &std::path::Path) {
    let mut all: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    if all.len() < 300 { return; }
    all.sort();
    for (_, p) in all.into_iter().take(100) { let _ = std::fs::remove_file(p); }
}

/// Blue, violet and coral, in turn: a place wears the same one in the list, on the map and along its way. Dark enough for a white
/// figure, bright enough for the streets of the day and of the night.
const ACCENTS: [u32; 3] = [0x1F6BEB, 0x7A52E0, 0xD0472F];
pub fn accent(place: usize) -> Hsla { rgb(ACCENTS[place % ACCENTS.len()]).into() }
/// The way to a place. The streets of the night are dark, so there it is lighter.
pub fn trail(place: usize, dark: bool) -> Hsla { if dark { crate::feel::tint(accent(place), white(), 0.28) } else { accent(place) } }
/// The number of a place, as its row and its pin show it.
pub fn mark(place: usize, side: f32) -> Div {
    div().flex_none().size(px(side)).rounded_full().flex().items_center().justify_center().bg(accent(place)).text_color(white())
        .text_size(px(side * 0.46 + 1.3)).font_weight(FontWeight::BOLD).font_features(super::frame::tabular()).child((place + 1).to_string())
}
/// How far the ring of the chosen one goes past its pin.
pub const RING: f32 = 5.0;
/// The number over the streets: a white rim keeps it apart from them, and the chosen one has a ring of its colour (`chosen`, from 0 to 1).
pub fn pin(place: usize, side: f32, chosen: f32) -> Div {
    // A shadow that spreads keeps the corner of what throws it, so the ring is a circle of its own.
    let ring = (chosen > 0.01).then(|| div().absolute().inset(px(-RING * chosen)).rounded_full().bg(accent(place).opacity(0.3 * chosen.min(1.0))));
    div().size(px(side)).cursor_pointer().children(ring).child(mark(place, side).absolute().inset_0().border_2().border_color(white()).shadow(vec![shadow(0.3, 4.0, 1.5)]))
}
/// What floats over the streets: almost solid, for glass alone is lost over them.
pub fn plate(l: Look) -> Div { div().relative().flex().items_center().bg(l.paper.opacity(0.97)).border_1().border_color(l.ink.opacity(0.1)).shadow(vec![shadow(0.16, 4.0, 1.0)]) }

/// What holds all the points in a box and leaves free the strips where something floats (top, right, bottom and left): its middle
/// in the plane of the map and how many degrees go across.
pub fn fit(points: &[(f64, f64)], wide: f32, high: f32, free: [f32; 4]) -> Option<(f64, f64, f64)> {
    if points.is_empty() { return None; }
    let (mut west, mut east, mut south, mut north) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for &(lat, lon) in points { let y = mercator(lat); (west, east, south, north) = (west.min(lon), east.max(lon), south.min(y), north.max(y)); }
    let (wide, high) = (wide.max(1.0) as f64, high.max(1.0) as f64);
    // In a small box the strips give way before the places.
    let strips = |a: f32, z: f32, all: f64| { let (a, z) = (a as f64, z as f64); let k = (all * 0.6 / (a + z).max(1.0)).min(1.0); (a * k, z * k) };
    let ((top, bottom), (left, right)) = (strips(free[0], free[2], high), strips(free[3], free[1], wide));
    // Never nearer than a few streets, nor farther than the world.
    let each = ((east - west) / (wide - left - right)).max((north - south) / (high - top - bottom)).max(0.006 / wide.min(high)).min(340.0 / wide);
    Some(((west + east) / 2.0 + (right - left) / 2.0 * each, (south + north) / 2.0 + (top - bottom) / 2.0 * each, each * wide))
}
/// The same, as the region that is asked of the maps.
pub fn frame(points: &[(f64, f64)], wide: f32, high: f32, free: [f32; 4]) -> Option<Region> {
    let (x, y, across) = fit(points, wide, high, free)?;
    let half = across * high as f64 / wide.max(1.0) as f64 / 2.0;
    let (north, south) = (unmercator(y + half), unmercator(y - half));
    Some(Region { lat: (north + south) / 2.0, lon: x, lat_span: north - south, lon_span: across })
}

/// The round step of a scale or a grid that fits in about `most`.
pub fn nice(most: f64) -> f64 {
    let power = 10f64.powf(most.max(1e-9).log10().floor());
    power * if most >= power * 5.0 { 5.0 } else if most >= power * 2.0 { 2.0 } else { 1.0 }
}
/// Paper with a faint graticule of the real world and a scale: where the places lie between them, with no network.
/// `screen` says where a point of the world falls in the box, from 0 to 1.
pub fn schematic(b: Bounds<Pixels>, region: Region, zoom: f32, screen: impl Fn((f64, f64)) -> (f32, f32), l: Look, window: &mut Window, cx: &mut App) {
    window.paint_quad(fill(b, l.ink.opacity(0.035)).corner_radii(px(9.0)));
    let (left, top, wide, high) = (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height));
    let step = nice(region.lon_span / zoom as f64 / 5.0);
    let line = |a: (f32, f32), z: (f32, f32), window: &mut Window| {
        let mut path = PathBuilder::stroke(px(1.0));
        path.move_to(point(px(a.0), px(a.1)));
        path.line_to(point(px(z.0), px(z.1)));
        if let Ok(path) = path.build() { window.paint_path(path, l.ink.opacity(0.07)); }
    };
    // Far enough on each side to cover the box at any zoom.
    let (first_lon, first_lat) = (((region.lon - region.lon_span) / step).floor(), ((region.lat - region.lat_span) / step).floor());
    for i in 0..60 {
        let (lon, lat) = ((first_lon + i as f64) * step, (first_lat + i as f64) * step);
        let x = screen((region.lat, lon)).0;
        let y = screen((lat, region.lon)).1;
        if (0.0..=1.0).contains(&x) { line((left + x * wide, top), (left + x * wide, top + high), window); }
        if (0.0..=1.0).contains(&y) { line((left, top + y * high), (left + wide, top + y * high), window); }
    }
    let meters = region.meters() / zoom as f64;
    let long = nice(meters * 80.0 / wide.max(1.0) as f64);
    let bar = (long / meters.max(1.0)) as f32 * wide;
    let (x, y) = (left + 10.0, top + high - 11.0);
    window.paint_quad(fill(Bounds::new(point(px(x), px(y)), size(px(bar), px(1.5))), l.soft));
    let words = if long >= 1000.0 { format!("{} km", super::spec::number(long / 1000.0, 1)) } else { format!("{} m", long as i64) };
    super::chart::write(&words, point(px(x), px(y - 15.0)), 0.0, 10.0, FontWeight::MEDIUM, l.soft, window, cx);
    super::chart::write("N ↑", point(px(left + wide - 10.0), px(top + 8.0)), 1.0, 10.0, FontWeight::SEMIBOLD, l.soft, window, cx);
}

#[cfg(test)]
mod tests {
    use super::{ACCENTS, frame, nice, told};
    /// How much one colour stands out from another, as the rules of the web measure it.
    fn contrast(a: u32, b: u32) -> f64 {
        let light = |c: u32| [(16, 0.2126), (8, 0.7152), (0, 0.0722)].iter().map(|&(s, k)| { let v = ((c >> s) & 255) as f64 / 255.0; k * if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }).sum::<f64>();
        let (x, y) = (light(a), light(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }
    #[test]
    fn a_white_number_is_read_on_every_accent() { for c in ACCENTS { assert!(contrast(c, 0xFFFFFF) >= 4.5, "{c:06X}: {:.2}", contrast(c, 0xFFFFFF)); } }
    #[test]
    fn the_places_stay_out_of_the_strips() {
        let all = [(-12.1486, -77.0216), (-12.1432, -77.0198), (-12.1519, -77.0228), (-12.1457, -77.0171)];
        for (wide, high) in [(320.0, 200.0), (340.0, 340.0), (900.0, 230.0)] {
            let r = frame(&all, wide, high, [46.0, 24.0, 26.0, 24.0]).unwrap();
            for p in all.map(|p| r.place(p)) {
                let (x, y) = (p.0 * wide, p.1 * high);
                assert!(x > 23.0 && x < wide - 23.0 && y > 45.0 && y < high - 25.0, "{wide}x{high}: {x} {y}");
            }
        }
        // One alone is seen with the streets around it, and strips larger than the box do not turn it over.
        let one = frame(&all[..1], 100.0, 60.0, [80.0; 4]).unwrap();
        assert!(one.lon_span >= 0.006 && one.lat_span > 0.0 && frame(&[], 1.0, 1.0, [0.0; 4]).is_none());
    }
    #[test]
    fn a_way_is_told_short() { assert_eq!((told(6230.0, 1080.0), told(420.0, 20.0), told(84_000.0, 7500.0)), ("18 min · 6,2 km".into(), "1 min · 400 m".into(), "2 h 5 min · 84 km".into())); }
    #[test]
    fn steps_are_round() { assert_eq!((nice(437.0), nice(1800.0), nice(0.0071), nice(90.0)), (200.0, 1000.0, 0.005, 50.0)); }
}
