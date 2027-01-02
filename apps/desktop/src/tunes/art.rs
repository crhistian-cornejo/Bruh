//! The pictures of the music, made here: the cover (its own or a made one), the slow light of its colours and the turning disc.
use bruh_system::{music::{Pair, Tone}, net::{Ask, Internet, Net}};
use gpui::*;
use image::{RgbaImage, imageops::FilterType};
use std::{collections::{HashMap, HashSet}, f32::consts::{PI, TAU}, sync::{Arc, OnceLock}, time::Instant};

pub fn color(t: Tone, a: f32) -> Hsla { Rgba { r: t.r as f32, g: t.g as f32, b: t.b as f32, a }.into() }
pub fn white_a(a: f32) -> Hsla { white().opacity(a) }

/// GPUI draws blue first.
pub fn render_image(mut rgba: RgbaImage) -> Arc<RenderImage> {
    for p in rgba.chunks_exact_mut(4) { p.swap(0, 2); }
    Arc::new(RenderImage::new(vec![image::Frame::new(rgba)]))
}

/// A cover ready to draw: the whole one for the big player and a small one, so it does not shimmer when it is drawn small.
#[derive(Clone)]
pub struct Art { pub large: Arc<RenderImage>, pub small: Arc<RenderImage>, /// The whole one with red first, made only for who paints with it.
    pixels: Arc<OnceLock<Arc<RgbaImage>>>, /// It far out of focus, by day and by night, and its colour.
    far: Arc<OnceLock<(Arc<RenderImage>, Arc<RenderImage>, Hsla)>>, /// When it came, so that it is let in softly.
    pub born: Instant }
impl Art {
    fn of(rgba: RgbaImage) -> Art {
        let small = image::imageops::resize(&rgba, 240, 240, FilterType::Triangle);
        Art { large: render_image(rgba), small: render_image(small), pixels: Arc::default(), far: Arc::default(), born: Instant::now() }
    }
    pub fn pixels(&self) -> &Arc<RgbaImage> {
        self.pixels.get_or_init(|| {
            let size = self.large.size(0);
            let mut all = RgbaImage::from_raw(size.width.0 as u32, size.height.0 as u32, self.large.as_bytes(0).unwrap_or_default().to_vec()).unwrap_or_else(|| RgbaImage::new(1, 1));
            for p in all.chunks_exact_mut(4) { p.swap(0, 2); }
            Arc::new(all)
        })
    }
    pub fn at(&self, side: f32) -> Arc<RenderImage> { if side <= 130.0 { self.small.clone() } else { self.large.clone() } }
    /// Cut to a square, as `scaledToFill` does.
    pub fn decode(bytes: &[u8], most: u32) -> Option<Art> {
        let picture = image::load_from_memory(bytes).ok()?;
        let side = picture.width().min(picture.height());
        if side == 0 { return None }
        let cut = picture.crop_imm((picture.width() - side) / 2, (picture.height() - side) / 2, side, side);
        Some(Art::of(cut.resize_exact(side.min(most), side.min(most), FilterType::Triangle).to_rgba8()))
    }
}

/// Where the covers already made wait, for every window.
#[derive(Default)]
pub struct Covers { made: HashMap<String, Art>, used: HashMap<String, u64>, tick: u64, asked: HashMap<usize, Option<String>>, fetched: HashSet<String>, last: usize, photos: HashMap<String, Photo>, tops: HashMap<String, Arc<RenderImage>> }
impl Global for Covers {}
impl Covers {
    fn take(&mut self, key: &str) -> Option<Art> {
        let art = self.made.get(key)?.clone();
        self.tick += 1;
        self.used.insert(key.to_owned(), self.tick);
        Some(art)
    }
    /// Keeps it and lets go of the ones that have not been seen for longest. They are fetched again if they are looked at.
    fn keep(&mut self, key: String, art: Art) -> Vec<Arc<RenderImage>> {
        self.tick += 1;
        self.used.insert(key.clone(), self.tick);
        self.made.insert(key, art);
        if self.made.len() <= 120 { return vec![] }
        let mut old: Vec<(u64, String)> = self.made.keys().map(|k| (self.used.get(k).copied().unwrap_or(0), k.clone())).collect();
        old.sort();
        let mut gone = vec![];
        for (_, key) in old.into_iter().take(30) {
            self.fetched.remove(&key);
            self.used.remove(&key);
            self.asked.retain(|_, k| k.as_ref() != Some(&key));
            if let Some(art) = self.made.remove(&key) { gone.extend([art.large, art.small]) }
        }
        gone
    }
}

/// The cover of these bytes. It is opened away from the interface; until then, nothing.
pub fn cover(bytes: &Arc<Vec<u8>>, cx: &mut App) -> Option<(String, Art)> {
    let at = Arc::as_ptr(bytes) as usize;
    let covers = cx.default_global::<Covers>();
    if let Some(known) = covers.asked.get(&at) { let known = known.clone(); return known.and_then(|k| covers.take(&k).map(|a| (k, a))) }
    covers.asked.insert(at, None);
    let bytes = bytes.clone();
    cx.spawn(async move |cx| {
        let art = cx.background_executor().spawn(async move {
            let art = Art::decode(&bytes, 800)?;
            // The page that is painted from it does not stop to make this with each song.
            art.far.get_or_init(|| Photo::far(art.pixels()));
            Some(art)
        }).await;
        cx.update(|cx| {
            let covers = cx.default_global::<Covers>();
            covers.last += 1;
            let key = format!("c{}", covers.last);
            let gone = if let Some(art) = art { covers.asked.insert(at, Some(key.clone())); covers.keep(key, art) } else { vec![] };
            for image in gone { cx.drop_image(image, None); }
            cx.refresh_windows();
        });
    }).detach();
    None
}

/// A cover of a list or a suggestion, from its address. It is fetched once, away from the interface; until then, nothing.
pub fn remote(address: &str, cx: &mut App) -> Option<(String, Art)> {
    let covers = cx.default_global::<Covers>();
    if let Some(art) = covers.take(address) { return Some((address.to_owned(), art)) }
    if !covers.fetched.insert(address.to_owned()) || !address.starts_with("https://") { return None }
    let key = address.to_owned();
    cx.spawn(async move |cx| {
        let url = key.clone();
        let art = cx.background_executor().spawn(async move { bring(url).and_then(|b| Art::decode(&b, 420)) }).await;
        cx.update(|cx| { if let Some(art) = art { for image in cx.default_global::<Covers>().keep(key, art) { cx.drop_image(image, None); } cx.refresh_windows(); } });
    }).detach();
    None
}
/// The bytes of a picture, away from the interface.
fn bring(url: String) -> Option<Vec<u8>> {
    // The invented pictures of a script are in a folder.
    #[cfg(feature = "puppet")]
    if let Some(name) = url.split("/demo/").nth(1).and_then(|r| r.split('/').next()) { return std::env::var("BRUH_COVERS").ok().and_then(|f| std::fs::read(std::path::Path::new(&f).join(format!("{name}.jpg"))).ok()) }
    Internet.ask(Ask::get(url, 12.0)).ok().filter(|r| r.status == 200).map(|r| r.body)
}

// MARK: The picture of a page

/// What a page is painted from: a portrait or a cover, the same far out of focus, and its colour.
#[derive(Clone)]
pub struct Photo { pub key: String, pub pixels: Arc<RgbaImage>, pub wash: Arc<RenderImage>, pub night: Arc<RenderImage>, pub mean: Hsla }
impl Photo {
    fn of(key: String, pixels: Arc<RgbaImage>) -> Photo {
        let (wash, night, mean) = Photo::far(&pixels);
        Photo { key, pixels, wash, night, mean }
    }
    fn far(pixels: &RgbaImage) -> (Arc<RenderImage>, Arc<RenderImage>, Hsla) {
        // Upside down, so that under a portrait goes on the colour it ends with.
        let tiny = image::imageops::flip_vertical(&image::imageops::blur(&image::imageops::resize(pixels, 48, 48, FilterType::Triangle), 7.0));
        let sum = tiny.pixels().fold([0.0f32; 3], |s, p| [s[0] + p[0] as f32, s[1] + p[1] as f32, s[2] + p[2] as f32]).map(|v| v / (48.0 * 48.0 * 255.0));
        // At night a white cover would wash the words away: what is too bright comes down, with its colour.
        let mut dim = tiny.clone();
        for p in dim.pixels_mut() { let k = night(p.0); for c in 0..3 { p[c] = (p[c] as f32 * k) as u8; } }
        let large = |i: &RgbaImage| render_image(image::imageops::resize(i, 256, 256, FilterType::CatmullRom));
        (large(&tiny), large(&dim), Rgba { r: sum[0], g: sum[1], b: sum[2], a: 1.0 }.into())
    }
    /// Cut to a box that wide and tall, darker at the left where the name goes, and gone at its foot. It is made once for each shape.
    pub fn top(&self, wide: f32, tall: f32, keep: f32, cx: &mut App) -> Arc<RenderImage> {
        let shape = ((wide / tall.max(1.0)) * 8.0).round().max(1.0);
        let key = format!("{}·{shape}·{keep}", self.key);
        if let Some(known) = cx.default_global::<Covers>().tops.get(&key) { return known.clone() }
        let made = render_image(fade(&self.pixels, shape / 8.0, keep));
        let covers = cx.default_global::<Covers>();
        if covers.tops.len() > 24 { covers.tops.clear(); }
        covers.tops.insert(key, made.clone());
        made
    }
    /// For the head of a page: it melts into the ground at its foot and at its left, where the name is; `under` when the name goes under it
    /// instead, and `seam` when something else goes on at its right.
    pub fn melt(&self, wide: f32, tall: f32, under: bool, seam: bool, cx: &mut App) -> Arc<RenderImage> {
        let shape = ((wide / tall.max(1.0)) * 16.0).round().max(1.0);
        let key = format!("{}·melt {shape}·{under}·{seam}", self.key);
        if let Some(known) = cx.default_global::<Covers>().tops.get(&key) { return known.clone() }
        let mut out = crop(&self.pixels, shape / 16.0);
        let (w, h) = (out.width() as f32, out.height() as f32);
        for (x, y, p) in out.enumerate_pixels_mut() {
            let (u, v) = (x as f32 / w, y as f32 / h);
            let left = if under { 1.0 } else { smooth(u / 0.46) };
            let right = if seam { 1.0 - smooth((u - 0.74) / 0.26) } else { 1.0 };
            p[3] = (255.0 * left * right * (1.0 - if under { smooth((v - 0.58) / 0.34) } else { smooth((v - 0.68) / 0.32) })) as u8;
        }
        let made = render_image(out);
        let covers = cx.default_global::<Covers>();
        if covers.tops.len() > 24 { covers.tops.clear(); }
        covers.tops.insert(key, made.clone());
        made
    }
}
/// How much of a pixel is left at night: all of it, unless it shines more than a third.
pub fn night(p: [u8; 4]) -> f32 { let light = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0; if light > 0.32 { 0.32 / light } else { 1.0 } }
/// Where a picture is cut to fill that shape: in the middle across, and a little over the middle, where faces are.
pub fn cut(wide: u32, tall: u32, shape: f32) -> (u32, u32, u32, u32) {
    let (w, h) = (wide as f32, tall as f32);
    if w / h > shape { let cw = (h * shape).max(1.0); (((w - cw) / 2.0) as u32, 0, cw as u32, tall) } else { let ch = (w / shape).max(1.0); (0, ((h * 0.42 - ch / 2.0).clamp(0.0, h - ch)) as u32, wide, ch as u32) }
}
fn smooth(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn crop(pixels: &RgbaImage, shape: f32) -> RgbaImage {
    let (x, y, w, h) = cut(pixels.width(), pixels.height(), shape);
    let wide = w.clamp(1, 1400);
    let tall = ((wide as f32 / shape) as u32).max(1);
    let part = image::imageops::crop_imm(pixels, x, y, w.max(1), h.max(1)).to_image();
    if (wide, tall) == part.dimensions() { part } else { image::imageops::resize(&part, wide, tall, FilterType::Triangle) }
}
fn fade(pixels: &RgbaImage, shape: f32, keep: f32) -> RgbaImage {
    let mut out = crop(pixels, shape);
    let (wide, tall) = out.dimensions();
    for (px, py, p) in out.enumerate_pixels_mut() {
        let (u, v) = (px as f32 / wide as f32, py as f32 / tall as f32);
        let night = 1.0 - (0.5 * (1.0 - u / 0.62).max(0.0)).max(0.22 * (1.0 - v / 0.16).max(0.0));
        for c in 0..3 { p[c] = (p[c] as f32 * night) as u8; }
        p[3] = (255.0 * (1.0 - smooth((v - keep) / (1.0 - keep)))) as u8;
    }
    out
}
/// The portrait at this address, whole. It is fetched once, away from the interface; until then, nothing.
pub fn portrait(address: &str, cx: &mut App) -> Option<Photo> {
    let covers = cx.default_global::<Covers>();
    if let Some(photo) = covers.photos.get(address) { return Some(photo.clone()) }
    let key = format!("whole {address}");
    if !covers.fetched.insert(key) || !address.starts_with("https://") { return None }
    let address = address.to_owned();
    cx.spawn(async move |cx| {
        let url = address.clone();
        let photo = cx.background_executor().spawn(async move {
            let picture = image::load_from_memory(&bring(url.clone())?).ok()?;
            let picture = if picture.width() > 1100 { picture.resize(1100, 1100, FilterType::Triangle) } else { picture };
            (picture.width() > 0 && picture.height() > 0).then(|| Photo::of(url, Arc::new(picture.to_rgba8())))
        }).await;
        cx.update(|cx| if let Some(photo) = photo { keep(photo, cx); cx.refresh_windows(); });
    }).detach();
    None
}
fn keep(photo: Photo, cx: &mut App) {
    let covers = cx.default_global::<Covers>();
    let photos = &mut covers.photos;
    if photos.len() > 24 { photos.clear(); covers.fetched.retain(|k| !k.starts_with("whole ")); }
    covers.photos.insert(photo.key.clone(), photo);
}
/// The same from a cover that is already here.
pub fn from_cover(key: &str, art: &Art, cx: &mut App) -> Photo {
    if let Some(photo) = cx.default_global::<Covers>().photos.get(key) { return photo.clone() }
    let (wash, night, mean) = art.far.get_or_init(|| Photo::far(art.pixels())).clone();
    let photo = Photo { key: key.to_owned(), pixels: art.pixels().clone(), wash, night, mean };
    keep(photo.clone(), cx);
    photo
}

/// A cover for what has none, always the same for the same name.
pub fn blank(name: &str, mark: f32, cx: &mut App) -> (String, Art) {
    let key = format!("b{:.2}{name}", mark);
    let covers = cx.default_global::<Covers>();
    if let Some(art) = covers.take(&key) { return (key, art) }
    let art = Art::of(blank_pixels(name, mark, 384));
    for image in covers.keep(key.clone(), art.clone()) { cx.drop_image(image, None); }
    (key, art)
}
pub fn hue(name: &str) -> f32 { (name.chars().fold(7u32, |a, c| a.wrapping_mul(31).wrapping_add(c as u32)) % 360) as f32 / 360.0 }
pub fn hsb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - f * s), v * (1.0 - (1.0 - f) * s));
    match (i as i32).rem_euclid(6) { 0 => [v, t, p], 1 => [q, v, p], 2 => [p, v, t], 3 => [p, q, v], 4 => [t, p, v], _ => [v, p, q] }
}
/// `mark` is the size of its note over a side of one.
fn blank_pixels(name: &str, mark: f32, n: u32) -> RgbaImage {
    let h = hue(name);
    let (a, b) = (hsb(h, 0.62, 0.78), hsb((h + 0.13).fract(), 0.7, 0.42));
    let m = mark * n as f32;
    RgbaImage::from_fn(n, n, |x, y| {
        let t = (x + y) as f32 / (2 * n - 2) as f32;
        let ink = note_ink((x as f32 + 0.5 - n as f32 / 2.0) / m, (y as f32 + 0.5 - n as f32 / 2.0) / m, m) * 0.92;
        let c = |i: usize| { let base = a[i] + (b[i] - a[i]) * t; ((base + (1.0 - base) * ink) * 255.0).round() as u8 };
        image::Rgba([c(0), c(1), c(2), 255])
    })
}
/// How much of the note of `music.note` there is at a point, in units of its size, from its middle.
fn note_ink(x: f32, y: f32, pixels: f32) -> f32 {
    // Nearly all of a cover is outside of it.
    if x.abs() > 0.6 || y.abs() > 0.6 { return 0.0; }
    let soft = |d: f32| (0.5 - d * pixels).clamp(0.0, 1.0);
    // The head, a leaning ellipse.
    let (dx, dy) = (x + 0.151, y - 0.364);
    let (c, s) = (0.906f32, -0.423f32);
    let (u, v) = (dx * c + dy * s, -dx * s + dy * c);
    let head = soft((((u / 0.178).powi(2) + (v / 0.138).powi(2)).sqrt() - 1.0) * 0.15);
    let stem = soft((x + 0.028).abs().max((y - 0.04).abs() - 0.36 + 0.042) - 0.042);
    // The flag, a slanted beam: how far outside the farthest of its sides.
    const BEAM: [(f32, f32); 5] = [(-0.070, -0.362), (0.262, -0.482), (0.308, -0.450), (0.308, -0.236), (-0.070, -0.108)];
    let flag = (0..BEAM.len()).map(|i| {
        let (from, to) = (BEAM[i], BEAM[(i + 1) % BEAM.len()]);
        let (ex, ey) = (to.0 - from.0, to.1 - from.1);
        ((x - from.0) * ey - (y - from.1) * ex) / (ex * ex + ey * ey).sqrt()
    }).fold(f32::MIN, f32::max);
    head.max(stem).max(soft(flag))
}

// MARK: The light

/// The nine points, the middle one and the middle of each side turning around their place. The corners stay.
pub fn points(t: f64) -> [[f32; 2]; 9] {
    let sway = |x: f64, y: f64, turn: f64| [(x + 0.16 * (t * 0.31 + turn).sin()) as f32, (y + 0.16 * (t * 0.24 + turn * 1.7).cos()) as f32];
    let edge = |phase: f64| (0.5 + 0.18 * (t * 0.22 + phase).sin()) as f32;
    [[0.0, 0.0], [edge(0.0), 0.0], [1.0, 0.0], [0.0, edge(1.4)], sway(0.5, 0.5, 0.6), [1.0, edge(2.6)], [0.0, 1.0], [edge(3.9), 1.0], [1.0, 1.0]]
}
fn cross(a: [f32; 2], b: [f32; 2]) -> f32 { a[0] * b[1] - a[1] * b[0] }
fn sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] { [a[0] - b[0], a[1] - b[1]] }
/// Where a point falls inside a four cornered patch, from 0 to 1 each way.
fn inverse(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> Option<(f32, f32)> {
    let (e, f, g, h) = (sub(b, a), sub(d, a), [a[0] - b[0] + c[0] - d[0], a[1] - b[1] + c[1] - d[1]], sub(p, a));
    let (k2, k1, k0) = (cross(g, f), cross(e, f) + cross(h, g), cross(h, e));
    let solve = |v: f32| {
        let (dx, dy) = (e[0] + g[0] * v, e[1] + g[1] * v);
        let u = if dx.abs() > dy.abs() { (h[0] - f[0] * v) / dx } else { (h[1] - f[1] * v) / dy };
        ((-0.01..=1.01).contains(&u) && (-0.01..=1.01).contains(&v)).then_some((u.clamp(0.0, 1.0), v.clamp(0.0, 1.0)))
    };
    if k2.abs() < 1e-5 { return solve(-k0 / k1) }
    let w = k1 * k1 - 4.0 * k0 * k2;
    if w < 0.0 { return None }
    let w = w.sqrt();
    solve((-k1 - w) / (2.0 * k2)).or_else(|| solve((-k1 + w) / (2.0 * k2)))
}
/// Smooth through three colours, from 0 to 2.
fn through(c: [[f32; 3]; 3], s: f32) -> [f32; 3] {
    let (k, t) = if s < 1.0 { (0, s) } else { (1, s - 1.0) };
    std::array::from_fn(|i| {
        let tangent = |n: usize| match n { 0 => c[1][i] - c[0][i], 1 => (c[2][i] - c[0][i]) * 0.5, _ => c[2][i] - c[1][i] };
        let (p0, p1, m0, m1) = (c[k][i], c[k + 1][i], tangent(k), tangent(k + 1));
        let (t2, t3) = (t * t, t * t * t);
        ((2.0 * t3 - 3.0 * t2 + 1.0) * p0 + (t3 - 2.0 * t2 + t) * m0 + (-2.0 * t3 + 3.0 * t2) * p1 + (t3 - t2) * m1).clamp(0.0, 1.0)
    })
}
/// The nine colours of a cover, between two covers while it changes.
pub fn mesh_colors(from: Pair, to: Pair, t: f32) -> [[f32; 3]; 9] {
    let (a, b) = (from.mesh(), to.mesh());
    std::array::from_fn(|i| { let m = |x: f64, y: f64| x as f32 + (y - x) as f32 * t; [m(a[i].r, b[i].r), m(a[i].g, b[i].g), m(a[i].b, b[i].b)] })
}
/// The light, small: it has no edges, so it is drawn stretched.
pub fn mesh(colors: &[[f32; 3]; 9], t: f64, w: u32, h: u32) -> RgbaImage {
    let p = points(t);
    RgbaImage::from_fn(w, h, |x, y| {
        // One pixel of each side is left over: it keeps the stretched picture away from its neighbours in the card.
        let at = [((x as f32 - 0.5) / (w - 2) as f32).clamp(0.0, 1.0), ((y as f32 - 0.5) / (h - 2) as f32).clamp(0.0, 1.0)];
        let (s, v) = [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().find_map(|(i, j)| {
            let k = j * 3 + i;
            inverse(at, p[k], p[k + 1], p[k + 4], p[k + 3]).map(|(u, v)| (i as f32 + u, j as f32 + v))
        }).unwrap_or((at[0] * 2.0, at[1] * 2.0));
        let rows = std::array::from_fn(|j| through([colors[j * 3], colors[j * 3 + 1], colors[j * 3 + 2]], s));
        let c = through(rows, v);
        image::Rgba([(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255])
    })
}
/// Draws a picture made by `mesh` over a rounded rectangle.
pub fn paint_stretched(window: &mut Window, b: Bounds<Pixels>, radius: f32, image: Arc<RenderImage>) {
    let tiles = image.size(0);
    let (dx, dy) = (b.size.width / (tiles.width.0 - 2) as f32, b.size.height / (tiles.height.0 - 2) as f32);
    let whole = Bounds::new(point(b.origin.x - dx, b.origin.y - dy), size(b.size.width + dx * 2.0, b.size.height + dy * 2.0));
    let _ = window.paint_image(b, whole, Corners::all(px(radius)), image, 0, false);
}
/// Native-resolution surface-anchored film grain overlaid once over the stretched colour mesh to eliminate dark-tone banding
/// and give desktop music widgets the same tactile glass/paper tooth as the notch.
pub fn grain_overlay(w: u32, h: u32) -> RgbaImage {
    // One piece is made once and laid side by side: point by point, a whole window took longer than a frame each time it was resized.
    const SIDE: u32 = 512;
    static PIECE: OnceLock<Vec<u8>> = OnceLock::new();
    let piece = PIECE.get_or_init(|| (0..SIDE * SIDE).flat_map(|n| {
        let g = crate::scenery::grain::grit((n % SIDE) as i32, (n / SIDE) as i32, 0x243f_6a88);
        let (ink, a) = if g >= 0.0 { (255, g * 0.088) } else { (0, -g * 0.118) };
        [ink, ink, ink, (a * 255.0).round().clamp(0.0, 255.0) as u8]
    }).collect());
    let (long, line) = (w as usize * 4, SIDE as usize * 4);
    let mut bytes = Vec::with_capacity(long * h as usize);
    for y in 0..h {
        let from = &piece[(y % SIDE) as usize * line..][..line];
        let end = bytes.len() + long;
        while bytes.len() < end { let left = (end - bytes.len()).min(line); bytes.extend_from_slice(&from[..left]); }
    }
    RgbaImage::from_raw(w, h, bytes).expect("exact grain overlay buffer")
}

// MARK: The disc

/// The middle of the record: the cover, round and turned. `n` pixels a side.
pub fn label(art: &RgbaImage, n: u32, degrees: f32) -> RgbaImage {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (half, scale) = (n as f32 / 2.0, art.width() as f32 / n as f32);
    let max = art.width() as f32 - 1.001;
    let raw = art.as_raw();
    let w = art.width() as usize;
    let mut out = vec![0u8; (n * n * 4) as usize];
    for (i, px) in out.chunks_exact_mut(4).enumerate() {
        let (dx, dy) = ((i as u32 % n) as f32 + 0.5 - half, (i as u32 / n) as f32 + 0.5 - half);
        let inside = (half - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
        if inside <= 0.0 { continue }
        let sx = (((dx * cos + dy * sin) + half) * scale - 0.5).clamp(0.0, max);
        let sy = (((-dx * sin + dy * cos) + half) * scale - 0.5).clamp(0.0, max);
        let (x, y) = (sx as usize, sy as usize);
        let (fx, fy) = (((sx - x as f32) * 256.0) as u32, ((sy - y as f32) * 256.0) as u32);
        let at = (y * w + x) * 4;
        for c in 0..3 {
            let top = raw[at + c] as u32 * (256 - fx) + raw[at + 4 + c] as u32 * fx;
            let low = raw[at + w * 4 + c] as u32 * (256 - fx) + raw[at + w * 4 + 4 + c] as u32 * fx;
            px[c] = ((top * (256 - fy) + low * fy) >> 16) as u8;
        }
        px[3] = (inside * 255.0) as u8;
    }
    RgbaImage::from_raw(n, n, out).expect("its own size")
}
/// The light of the room on the record: two soft wedges on the grooves, that do not turn with it.
pub fn sheen(n: u32) -> RgbaImage {
    const STOPS: [(f32, f32); 7] = [(0.0, 0.0), (0.09, 0.20), (0.18, 0.0), (0.5, 0.0), (0.59, 0.15), (0.68, 0.0), (1.0, 0.0)];
    let half = n as f32 / 2.0;
    let inner = half - n as f32 * 0.245;
    RgbaImage::from_fn(n, n, |x, y| {
        let (dx, dy) = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
        let r = (dx * dx + dy * dy).sqrt();
        let ring = (half - r).clamp(0.0, 1.0) * (r - inner).clamp(0.0, 1.0);
        let turn = (dy.atan2(dx) + TAU) % TAU / (2.0 * PI);
        let alpha = STOPS.windows(2).find(|w| turn <= w[1].0).map_or(0.0, |w| w[0].1 + (w[1].1 - w[0].1) * (turn - w[0].0) / (w[1].0 - w[0].0));
        image::Rgba([255, 255, 255, (alpha * ring * 255.0).round() as u8])
    })
}

#[cfg(test)]
mod tests {
    use super::{hue, inverse, mesh, mesh_colors, points, through};
    use bruh_system::music::Pair;
    #[test]
    fn the_cover_of_a_name_is_always_the_same() {
        assert_eq!(hue("Luz de neón"), hue("Luz de neón"));
        // 7 · 31 + "a" = 314
        assert!((hue("a") - 314.0 / 360.0).abs() < 1e-6);
    }
    #[test]
    fn the_light_has_no_holes_and_its_corners_stay() {
        for t in [0.0, 7.5, 1234.5] {
            let p = points(t);
            assert_eq!([p[0], p[2], p[6], p[8]], [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]);
            for y in 0..20 { for x in 0..20 {
                let at = [x as f32 / 19.0, y as f32 / 19.0];
                assert!([(0, 0), (1, 0), (0, 1), (1, 1)].iter().any(|(i, j)| { let k = j * 3 + i; inverse(at, p[k], p[k + 1], p[k + 4], p[k + 3]).is_some() }), "{at:?} {t}");
            } }
        }
        let colors = mesh_colors(Pair::PLAIN, Pair::PLAIN, 1.0);
        let picture = mesh(&colors, 3.0, 34, 20);
        assert!((picture.get_pixel(1, 1).0[0] as f32 / 255.0 - colors[0][0]).abs() < 0.03);
    }
    #[test]
    fn colours_pass_through_the_three() {
        let c = [[0.1; 3], [0.5; 3], [0.2; 3]];
        assert!((through(c, 0.0)[0] - 0.1).abs() < 1e-5 && (through(c, 1.0)[0] - 0.5).abs() < 1e-5 && (through(c, 2.0)[0] - 0.2).abs() < 1e-5);
    }
    #[test]
    fn grain_overlay_balances_light_and_dark_tooth() {
        let g = super::grain_overlay(64, 64);
        let lights = g.pixels().filter(|p| p.0[0] == 255 && p.0[3] > 0).count();
        let darks = g.pixels().filter(|p| p.0[0] == 0 && p.0[3] > 0).count();
        assert!(lights > 1200 && darks > 1200, "lights={lights} darks={darks}");
    }
}
