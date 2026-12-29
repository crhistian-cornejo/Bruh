//! The pages an answer comes from, as they are seen: the icon of each site, the card of a citation and the light on the words it
//! holds up. Icons and pages are only asked of what the model looked at (`bruh_core::webs`), four at a time and away from the
//! interface; once here nothing moves nor asks for frames.
use super::{cites::{self, Cite}, loops, words::MONO};
use crate::{feel::{Moving, ease_out, follow, glide, lift, mix, smooth, snappy, tap, tint}, look::*, symbols::icon};
use bruh_core::webs::{Web, host, key};
use bruh_system::{net::Internet, webs::{Page, Shelf, passage}};
use gpui::{prelude::*, *};
use std::{collections::{HashMap, VecDeque}, ops::Range, rc::Rc, sync::Arc, time::{Duration, Instant}};

/// The icons are drawn at most at twenty points, on screens of two or three pixels each.
const SIDE: u32 = 64;
const WIDE: f32 = 340.0;
/// What it takes with the longest of its extracts.
const TALL: f32 = 275.0;
const PAGER: f32 = 35.0;
const AT_ONCE: usize = 4;

enum Job { Icon(String), Page(String), Link(String) }
enum Got { Icon(String, Option<(Arc<RenderImage>, bool)>), Page(String, Option<Page>), Link(String, Option<String>) }
#[derive(Clone)]
enum Art { Coming, /** Whether it fills its tile, or stands on it with some air. */ Here(Arc<RenderImage>, bool, Instant), Gone }
/// What the pointer rests on: a chip, by its line and its place there, or a page in the list under an answer.
#[derive(Clone, PartialEq)]
enum Aim { Chip { key: SharedString, line: usize, from: usize }, Page { key: SharedString, url: String }, /** A document of the disk, looked at from its sheet or its line. */ File { key: SharedString, path: std::path::PathBuf } }
impl Aim { fn key(&self) -> &str { match self { Aim::Chip { key, .. } | Aim::Page { key, .. } | Aim::File { key, .. } => key } } }
#[derive(Clone)]
struct Shown { aim: Aim, webs: Vec<Web>, claim: String, rect: Bounds<Pixels>, spots: Rc<[Bounds<Pixels>]> }

#[derive(Default)]
struct Webs {
    icons: HashMap<String, Art>, pages: HashMap<String, Option<Option<Rc<Page>>>>, links: HashMap<String, Option<String>>, jobs: VecDeque<Job>, busy: usize, tidied: bool,
    wanted: Option<Shown>, now: Option<Shown>, page: usize, held: bool, leaving: bool,
    /// Where its chip is, a piece for each line it takes, and where the card is.
    spots: Rc<[Bounds<Pixels>]>, area: Bounds<Pixels>,
    /// Every change of mind: a timer of before finds another number and does nothing.
    turn: usize,
    shown: Moving, x: Moving, y: Moving,
    /// What is lit among the words, that stays while its light goes out.
    aim: Option<Aim>, light: Moving,
    /// The card growing, its height, and its content coming in from the side it is turned to.
    rise: Moving, /** 1 over its chip, 0 under it. */ side: Moving, high: Moving, way: f32, slid: Moving,
    /// When the words of the page were first seen lit: the light sweeps them once.
    swept: Option<(String, Instant)>,
    /// The chips that are warm or pressed; the ones at rest are not kept.
    chips: HashMap<(SharedString, usize, usize), (Moving, Moving)>, pressed: Option<Aim>,
}
impl Global for Webs {}
fn webs(cx: &mut App) -> &mut Webs { cx.default_global::<Webs>() }

// MARK: What is asked of the internet

/// An icon ready for the screen, or nothing when it cannot be read or has nothing on it.
fn decode(bytes: &[u8]) -> Option<image::RgbaImage> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1_024)]).to_lowercase();
    let picture = if head.contains("<svg") || head.trim_start().starts_with("<?xml") {
        use resvg::{tiny_skia, usvg};
        // It comes from outside: it cannot name files of this computer.
        let nothing = usvg::ImageHrefResolver { resolve_data: usvg::ImageHrefResolver::default_data_resolver(), resolve_string: Box::new(|_, _| None) };
        let tree = usvg::Tree::from_data(bytes, &usvg::Options { image_href_resolver: nothing, ..usvg::Options::default() }).ok()?;
        let (w, h) = (tree.size().width(), tree.size().height());
        let scale = SIDE as f32 / w.max(h).max(1.0);
        let mut pixels = tiny_skia::Pixmap::new(SIDE, SIDE)?;
        resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale).post_translate((SIDE as f32 - w * scale) / 2.0, (SIDE as f32 - h * scale) / 2.0), &mut pixels.as_mut());
        image::RgbaImage::from_raw(SIDE, SIDE, pixels.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect())?
    } else {
        let (w, h) = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok()?;
        if w == 0 || h == 0 || w > 4_096 || h > 4_096 { return None; }
        let picture = image::load_from_memory(bytes).ok()?;
        if w.max(h) > SIDE { picture.resize(SIDE, SIDE, image::imageops::FilterType::CatmullRom) } else { picture }.into_rgba8()
    };
    // On its white tile, something white is nothing.
    picture.pixels().any(|p| p[3] > 40 && p.0[..3].iter().any(|c| *c < 235)).then_some(picture)
}
/// The icon of the site of an address as a small picture, for the phone. It is kept on the disk; the first time it waits for the net.
pub(crate) fn icon_of(url: &str) -> Option<Vec<u8>> {
    let picture = decode(&Shelf::new(&bruh_core::store::home()).icon(url, &Internet, &|b| decode(b).is_some())?)?;
    let mut out = std::io::Cursor::new(vec![]);
    picture.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}
/// An icon drawn up to its corners is a tile by itself.
fn fills(picture: &image::RgbaImage) -> bool {
    let (w, h) = picture.dimensions();
    let inset = (w / 5, h / 5);
    w == h && [(inset.0, 0), (0, inset.1), (w - 1 - inset.0, h - 1), (w - 1, h - 1 - inset.1)].iter().all(|(x, y)| picture.get_pixel(*x, *y)[3] > 230)
}
fn render_image(mut picture: image::RgbaImage) -> Arc<RenderImage> {
    for p in picture.chunks_exact_mut(4) { p.swap(0, 2); }
    Arc::new(RenderImage::new(vec![image::Frame::new(picture)]))
}

fn pump(cx: &mut App) {
    let home = bruh_core::store::home();
    while webs(cx).busy < AT_ONCE {
        let Some(job) = webs(cx).jobs.pop_front() else { return };
        let w = webs(cx);
        w.busy += 1;
        let tidy = !std::mem::replace(&mut w.tidied, true);
        let shelf = Shelf::new(&home);
        cx.spawn(async move |cx| {
            let done = cx.background_executor().spawn(async move {
                if tidy { shelf.tidy(); }
                match job {
                    Job::Icon(url) => { let art = shelf.icon(&url, &Internet, &|b| decode(b).is_some()).and_then(|b| decode(&b)).map(|p| { let full = fills(&p); (render_image(p), full) }); Got::Icon(host(&url).to_owned(), art) }
                    Job::Page(url) => { let page = shelf.page(&url, &Internet); Got::Page(url, page) }
                    Job::Link(url) => { let to = shelf.led(&url, &Internet); Got::Link(url, to) }
                }
            }).await;
            cx.update(|cx| {
                let w = webs(cx);
                w.busy -= 1;
                match done {
                    Got::Icon(site, art) => { w.icons.insert(site, art.map_or(Art::Gone, |(a, full)| Art::Here(a, full, Instant::now()))); }
                    Got::Page(url, page) => { w.pages.insert(url, Some(page.map(Rc::new))); }
                    Got::Link(url, to) => { w.links.insert(url, to); }
                }
                pump(cx);
                cx.refresh_windows();
            });
        }).detach();
    }
}
/// The pages behind an answer. One that Google gives by an address of its own is known by where it leads, and until then it is only a link.
pub(crate) fn behind(steps: &[bruh_core::model::Step], text: &str, cx: &mut App) -> Vec<Web> {
    let mut all = bruh_core::webs::behind(steps, text);
    if !all.iter().any(|w| bruh_core::webs::leads(&w.url)) { return all; }
    all.retain_mut(|web| {
        if !bruh_core::webs::leads(&web.url) { return true; }
        let w = webs(cx);
        match w.links.get(&web.url) {
            Some(Some(to)) => { (web.link, web.named) = (std::mem::replace(&mut web.url, to.clone()), false); true }
            Some(None) => false,
            None => { w.links.insert(web.url.clone(), None); w.jobs.push_front(Job::Link(web.url.clone())); cx.defer(pump); false }
        }
    });
    let mut seen = std::collections::HashSet::new();
    all.retain(|w| seen.insert((key(&w.url), w.link.clone())));
    all
}
/// The icon of the site of a page that was looked at. It is asked for the first time it is seen.
fn art(url: &str, cx: &mut App) -> Art {
    let site = host(url);
    if let Some(known) = webs(cx).icons.get(site) { return known.clone(); }
    let w = webs(cx);
    w.icons.insert(site.to_owned(), Art::Coming);
    w.jobs.push_back(Job::Icon(url.to_owned()));
    // Not while something is being drawn.
    cx.defer(pump);
    Art::Coming
}
/// What the page says of itself: `None` while it comes, and `Some(None)` when it said nothing.
fn page(url: &str, cx: &mut App) -> Option<Option<Rc<Page>>> {
    if let Some(known) = webs(cx).pages.get(url) { return known.clone(); }
    let w = webs(cx);
    w.pages.insert(url.to_owned(), None);
    w.jobs.push_front(Job::Page(url.to_owned()));
    cx.defer(pump);
    None
}

// MARK: The icon of a site

/// Goes a little past its place and comes back, for what pops in.
fn pop(t: f32) -> f32 { let u = t.clamp(0.0, 1.0) - 1.0; 1.0 + 2.2 * u * u * u + 1.2 * u * u }
fn centred(at: Bounds<Pixels>, w: f32, h: f32) -> Bounds<Pixels> { let c = at.center(); Bounds::new(point(c.x - px(w / 2.0), c.y - px(h / 2.0)), size(px(w), px(h))) }

/// Paints it at a place: a white tile, as most icons were drawn for one, with the globe until its own comes growing. Where there is
/// none, its initial.
pub(super) fn stamp(url: &str, at: Point<Pixels>, side: f32, light: f32, window: &mut Window, cx: &mut App) {
    if light <= 0.0 || side <= 0.0 { return; }
    let l = Look::of(cx);
    let art = art(url, cx);
    let tile = Bounds::new(at, size(px(side), px(side)));
    let round = px(side * 0.28);
    let ground = if matches!(art, Art::Gone) { tint(l.paper, l.ink, 0.12) } else { white() };
    window.paint_quad(quad(tile, round, ground.opacity(light), px(0.5), l.ink.opacity(0.2 * light), BorderStyle::Solid));
    let ink: Hsla = rgb(0x777777).into();
    let globe = |grown: f32, light: f32, window: &mut Window, cx: &mut App| { let _ = window.paint_svg(centred(tile, side * 0.72 * grown, side * 0.72 * grown), "icons/globe.svg".into(), None, TransformationMatrix::unit(), ink.opacity(light), cx); };
    match art {
        Art::Coming => globe(1.0, light, window, cx),
        Art::Here(picture, full, since) => {
            let gone = since.elapsed().as_secs_f32();
            let grown = if cx.reduce_motion() || gone >= 0.36 { 1.0 } else {
                window.request_animation_frame();
                if gone < 0.16 { globe(1.0 - 0.5 * gone / 0.16, light * (1.0 - gone / 0.16), window, cx); }
                mix(0.4, 1.0, pop(gone / 0.36))
            };
            let most = side * if full { grown.min(1.0) } else { 0.82 * grown };
            // One that is not square keeps its shape.
            let shape = picture.size(0);
            let (w, h) = (shape.width.0 as f32, shape.height.0 as f32);
            let place = centred(tile, most * w / w.max(h), most * h / w.max(h));
            let _ = window.paint_image(place, place, Corners::all(if full { round } else { px(side * 0.08) }), picture, 0, false);
        }
        Art::Gone => {
            let letter: SharedString = host(url).chars().find(|c| c.is_alphanumeric()).unwrap_or('w').to_uppercase().to_string().into();
            let run = TextRun { len: letter.len(), font: Font { weight: FontWeight::BOLD, ..window.text_style().font() }, color: l.ink.opacity(light), background_color: None, underline: None, strikethrough: None };
            let line = window.text_system().shape_line(letter, px(side * 0.6), &[run], None);
            let _ = line.paint(point(at.x + (px(side) - line.width) / 2.0, at.y), px(side), TextAlign::Left, None, window, cx);
        }
    }
}
/// The same as a piece of a row. While its page is being read it is smaller, and a ring goes round it.
pub(crate) fn tile(url: &str, side: f32) -> Tile { Tile { url: url.to_owned(), side, reading: None, scale: 1.0, up: 0.0, apart: 0.0 } }
#[derive(IntoElement)]
pub(crate) struct Tile { url: String, side: f32, reading: Option<bool>, scale: f32, up: f32, apart: f32 }
impl Tile {
    pub(crate) fn reading(mut self, on: bool) -> Tile { self.reading = Some(on); self }
    pub(crate) fn scaled(mut self, scale: f32) -> Tile { self.scale = scale; self }
    /// Cut out from the one it lies on, so two white tiles are not one.
    fn apart(mut self, light: f32) -> Tile { self.apart = light; self }
    fn lifted(mut self, up: f32) -> Tile { self.up = up; self }
}
impl RenderOnce for Tile {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (small, ring) = match self.reading {
            Some(on) => { let goal = if on { 1.0 } else { 0.0 }; (follow(ElementId::Name(format!("read {}", self.url).into()), goal, lift(), window, cx), follow(ElementId::Name(format!("ring {}", self.url).into()), goal, smooth(0.3), window, cx)) }
            None => (0.0, 0.0),
        };
        let (url, side, up, apart) = (self.url, self.side, self.up, self.apart);
        let shown = side * self.scale * mix(1.0, 0.74, small);
        div().flex_none().size(px(side)).child(canvas(|_, _, _| {}, move |b, _, window, cx| {
            let place = centred(b, shown, shown);
            if apart > 0.0 { let rim = shown + 3.0; let at = centred(b, rim, rim); window.paint_quad(fill(Bounds::new(point(at.origin.x, at.origin.y - px(up)), at.size), Look::of(cx).paper.opacity(apart)).corner_radii(px(rim * 0.28))); }
            stamp(&url, point(place.origin.x, place.origin.y - px(up)), shown, 1.0, window, cx);
            if ring <= 0.01 { return; }
            // A piece of a ring that turns; once it is read it closes and goes out.
            let turn = if cx.reduce_motion() { 0.0 } else { loops::turn(0.9) as f32 };
            let long = mix(0.999, 0.3, ring.min(1.0));
            let (middle, round) = (b.center(), px(side / 2.0 + 2.6));
            let on = |t: f32| { let a = (turn + t * long) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2; middle + point(round * a.cos(), round * a.sin()) };
            let mut path = PathBuilder::stroke(px(1.5));
            path.move_to(on(0.0));
            for n in 1..=3 { path.arc_to(point(round, round), px(0.0), false, true, on(n as f32 / 3.0)); }
            if let Ok(path) = path.build() { window.paint_path(path, Look::of(cx).ink.opacity(0.8 * (ring * 2.5).min(1.0))); }
            loops::beat(60, window, cx);
        }).size_full())
    }
}
/// The icons of some pages one over the other, each site once; under the pointer they part. After the fifth, how many more.
pub(crate) fn stack(id: impl Into<SharedString>, all: &[Web], side: f32) -> Stack {
    let mut sites: Vec<String> = vec![];
    for w in all { let face = w.face(); if !sites.iter().any(|s| host(s) == host(&face)) { sites.push(face); } }
    Stack { id: id.into(), more: sites.len().saturating_sub(5), sites: sites.into_iter().take(5).collect(), side, live: false, fan: false }
}
#[derive(IntoElement)]
pub(crate) struct Stack { id: SharedString, sites: Vec<String>, more: usize, side: f32, live: bool, fan: bool }
impl Stack {
    /// The turn is being written: each icon comes in, one after the other.
    pub(crate) fn live(mut self, on: bool) -> Stack { self.live = on; self }
    /// They part too while the pointer is on what holds them.
    pub(crate) fn fan(mut self, on: bool) -> Stack { self.fan = on; self }
}
impl RenderOnce for Stack {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (l, side, still) = (Look::of(cx), self.side, cx.reduce_motion());
        let name = |what: &str, of: &str| ElementId::Name(format!("stack {what} {} {of}", self.id).into());
        // The pointer: over all of them, and over which one.
        let hot = window.use_keyed_state(name("hot", ""), cx, |_, _| (false, None::<usize>));
        let (over, one) = *hot.read(cx);
        let open = follow(name("open", ""), if over || self.fan { 1.0 } else { 0.0 }, snappy(0.3), window, cx);
        // Those already here when it is first drawn, and the moment the last one came: the next waits its turn after it.
        let last = window.use_keyed_state(name("last", ""), cx, |_, _| Instant::now());
        let count = self.sites.len();
        let mut tiles = vec![];
        for (i, url) in self.sites.iter().enumerate() {
            let live = self.live && !still;
            let born = window.use_keyed_state(name("born", host(url)), cx, |_, cx| live.then(|| last.update(cx, |last, _| { let at = Instant::now().max(*last); *last = at + Duration::from_millis(110); at })));
            let t = born.read(cx).map_or(1.0, |at| Instant::now().saturating_duration_since(at).as_secs_f32() / 0.38);
            if t < 1.0 { window.request_animation_frame(); }
            let up = follow(name("up", host(url)), if one == Some(i) { 1.0 } else { 0.0 }, lift(), window, cx);
            let (grown, hot) = (pop(t), hot.clone());
            tiles.push(div().id(name("one", host(url))).relative().flex_none().when(i > 0, |d| d.ml(px(mix(-2.0, 3.0, open)))).left(px(-8.0 * (1.0 - grown))).opacity((t * 1.8).clamp(0.0, 1.0))
                .on_hover(move |on, _, cx| hot.update(cx, |h, cx| { if *on { h.1 = Some(i) } else if h.1 == Some(i) { h.1 = None } cx.notify(); }))
                .child(tile(url, side).scaled(mix(0.4, 1.0, grown) * (1.0 + 0.12 * up)).lifted(2.0 * up).apart(if i > 0 { 1.0 - open.clamp(0.0, 1.0) } else { 0.0 })));
        }
        div().id(self.id.clone()).flex_none().flex().items_center().on_hover(move |on, _, cx| hot.update(cx, |h, cx| { h.0 = *on; cx.notify(); })).children(tiles)
            .when(self.more > 0 && count > 0, |d| d.child(div().pl(px(5.0)).text_size(px(11.0)).text_color(l.faint).font_features(crate::cards::tabular()).child(format!("+{}", self.more))))
    }
}

// MARK: What the pointer rests on

/// What the words of a line do while a citation is looked at: the pieces lit, how much, and what is left of the rest.
pub(super) struct Glow { pub lit: Vec<Range<usize>>, pub light: f32, pub rest: f32, /** Where the chip under the pointer begins. */ pub chip: Option<usize> }
pub(super) fn glow(key: &str, line: usize, whole: &super::blocks::Line, window: &mut Window, cx: &mut App) -> Option<Glow> {
    let w = cx.try_global::<Webs>()?;
    let aim = w.aim.as_ref().filter(|a| a.key() == key)?;
    let light = w.light.value();
    if light <= 0.001 && !w.light.moving() { return None; }
    if w.light.moving() { window.request_animation_frame(); }
    let lit = if let Aim::File { path, .. } = aim { held(whole, path) } else { whole.cites.iter().filter(|c| match aim {
        Aim::Chip { line: at, from, .. } => *at == line && *from == c.range.start,
        Aim::Page { url, .. } => c.webs.iter().any(|w| bruh_core::webs::key(&w.url) == *url),
        Aim::File { .. } => false,
    }).map(|c| c.claim.clone()).collect() };
    let chip = match aim { Aim::Chip { line: at, from, .. } if *at == line => Some(*from), _ => None };
    Some(Glow { lit, light, chip, rest: 1.0 - 0.64 * light })
}
fn aim(at: Option<Aim>, cx: &mut App) {
    let still = cx.reduce_motion();
    let w = webs(cx);
    let goal = if at.is_some() { 1.0 } else { 0.0 };
    if at.is_some() { w.aim = at; }
    if still { w.light.jump(goal) } else { w.light.ease(goal, 0.2, ease_out) }
    cx.refresh_windows();
}
/// A page of the list under an answer: the sentences that cite it light up.
pub(crate) fn point_at(answer: &str, url: Option<&str>, cx: &mut App) {
    match url {
        Some(url) => aim(Some(Aim::Page { key: format!("m{answer}").into(), url: key(url) }), cx),
        None => aim(None, cx),
    }
}
/// The same for a document of the disk.
pub(crate) fn point_at_file(answer: &str, path: Option<&std::path::Path>, cx: &mut App) { aim(path.map(|p| Aim::File { key: format!("m{answer}").into(), path: p.to_owned() }), cx) }
/// What a document holds up in a line: each sentence with the link that cites it.
fn held(line: &super::blocks::Line, path: &std::path::Path) -> Vec<Range<usize>> {
    let mut floor = 0;
    line.links.iter().filter(|(_, url)| url.starts_with("file://")).filter_map(|(range, url)| {
        let said = super::cites::claim(&line.text, floor, range.clone());
        floor = range.end;
        crate::outputs::find::names(url, path).then(|| said.start.min(range.start)..said.end.max(range.end))
    }).collect()
}
/// The citation of a document that the pointer rests on: its sheet, over the field, comes out while it does.
#[derive(Default)]
struct Rested { key: SharedString, path: std::path::PathBuf, spot: Bounds<Pixels> }
impl Global for Rested {}
pub(super) fn rest_on(key: &SharedString, url: &str, hit: &Hitbox, window: &mut Window) {
    let (key, url, hit) = (key.clone(), url.to_owned(), hit.clone());
    window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble { return; }
        let (on, was) = (hit.is_hovered(window), cx.try_global::<Rested>().is_some_and(|r| r.spot == hit.bounds && r.key == key));
        if on == was { return; }
        let path = if on { crate::outputs::find::place(&url).map(|p| p.0).unwrap_or_default() } else { Default::default() };
        cx.set_global(if on { Rested { key: key.clone(), path, spot: hit.bounds } } else { Rested::default() });
        cx.refresh_windows();
    });
}
/// The document of an answer whose citation is under the pointer. Words that went away leave nothing rested on.
pub(crate) fn rested(answer: &str, window: &Window, cx: &App) -> Option<std::path::PathBuf> {
    cx.try_global::<Rested>().filter(|r| r.spot.contains(&window.mouse_position()) && r.key.strip_prefix('m') == Some(answer)).map(|r| r.path.clone())
}
fn later(wait: u64, cx: &mut App, then: impl FnOnce(&mut App) + 'static) {
    let w = webs(cx);
    w.turn += 1;
    let turn = w.turn;
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_millis(wait)).await;
        cx.update(|cx| if webs(cx).turn == turn { then(cx) });
    }).detach();
}
/// Its content comes in from the side it is turned to.
fn slide(w: &mut Webs, way: f32) { w.way = way; w.slid.jump(1.0); w.slid.to(0.0, snappy(0.28)); w.swept = None; }
/// To the next page of the citation, or the one before. Whether there was a card to turn.
pub(crate) fn turn(by: isize, cx: &mut App) -> bool {
    if !out(cx) { return false; }
    let still = cx.reduce_motion();
    let w = webs(cx);
    let count = w.now.as_ref().map_or(0, |n| n.webs.len());
    if count < 2 { return false; }
    let page = w.page.saturating_add_signed(by).min(count - 1);
    if page != w.page { w.page = page; slide(w, by.signum() as f32); if still { w.slid.jump(0.0) } }
    cx.refresh_windows();
    true
}
fn enter(over: Shown, cx: &mut App) {
    let w = webs(cx);
    if w.now.as_ref().is_some_and(|n| n.aim == over.aim) {
        w.wanted = None;
        if std::mem::take(&mut w.leaving) { w.turn += 1; w.shown.ease(1.0, 0.14, ease_out); w.rise.to(1.0, snappy(0.3)); aim(Some(over.aim), cx); }
        return;
    }
    if w.wanted.as_ref().is_some_and(|n| n.aim == over.aim) { return; }
    // What the card will say is asked for meanwhile.
    for web in over.webs.iter().filter(|w| !w.named) { page(&web.url, cx); }
    let w = webs(cx);
    // Only passing over it says nothing. With the card already out, the next one is at hand.
    let wait = if w.now.is_some() { 40 } else { 120 };
    w.wanted = Some(over);
    later(wait, cx, |cx| {
        let still = cx.reduce_motion();
        let w = webs(cx);
        let Some(over) = w.wanted.take() else { return };
        let (x, y) = (f32::from(over.rect.center().x), f32::from(over.rect.top()));
        // Out already, it travels; from nothing, it comes in where it is.
        if w.now.is_some() && !still { w.x.to(x, glide()); w.y.to(y, glide()); slide(w, 1.0); } else { w.x.jump(x); w.y.jump(y); w.shown.jump(0.0); w.rise.jump(0.0); w.high.jump(0.0); w.slid.jump(0.0); }
        if still { w.shown.jump(1.0); w.rise.jump(1.0); } else { w.shown.ease(1.0, 0.16, ease_out); w.rise.to(1.0, snappy(0.3)); }
        w.swept = None;
        (w.page, w.held, w.leaving) = (0, false, false);
        w.spots = over.spots.clone();
        let at = over.aim.clone();
        w.now = Some(over);
        aim(Some(at), cx);
    });
}
fn leave(from: &Aim, cx: &mut App) {
    let Some(w) = cx.try_global::<Webs>() else { return };
    if w.wanted.as_ref().is_some_and(|n| n.aim == *from) { let w = webs(cx); w.wanted = None; w.turn += 1; }
    let w = webs(cx);
    // There is time to reach the card.
    if w.now.as_ref().is_some_and(|n| n.aim == *from) && !w.held && !w.leaving && w.wanted.is_none() { w.leaving = true; later(160, cx, close); }
}
/// Puts the card away. What is lit goes out with it.
pub(crate) fn close(cx: &mut App) {
    if cx.try_global::<Webs>().is_none_or(|w| w.now.is_none()) { return; }
    let still = cx.reduce_motion();
    let w = webs(cx);
    (w.wanted, w.held, w.leaving) = (None, false, true);
    if still { w.shown.jump(0.0) } else { w.shown.ease(0.0, 0.12, ease_out); w.rise.to(0.0, smooth(0.14)); }
    aim(None, cx);
    later(130, cx, |cx| { let w = webs(cx); (w.now, w.leaving) = (None, false); cx.refresh_windows(); });
}
/// Whether the card is out: Escape is for it before anything else.
pub(crate) fn out(cx: &App) -> bool { cx.try_global::<Webs>().is_some_and(|w| w.now.is_some() && w.shown.goal() > 0.0) }

/// Paints the chip of a citation, that comes in with its words: a quiet ground and the icons of its first two sites, that part under
/// the pointer.
pub(super) fn chip(hits: &[Hitbox], key: &SharedString, line: usize, cite: &Cite, from: Point<Pixels>, high: Pixels, shown: f32, window: &mut Window, cx: &mut App) {
    let l = Look::of(cx);
    let still = cx.reduce_motion();
    let at = Aim::Chip { key: key.clone(), line, from: cite.range.start };
    let name = (key.clone(), line, cite.range.start);
    let over = hits.iter().any(|h| h.is_hovered(window));
    let w = webs(cx);
    let open = w.now.as_ref().is_some_and(|n| n.aim == at) && !w.leaving;
    let (hot, down) = (over || open, over && w.pressed.as_ref() == Some(&at));
    let (mut warm, mut sunk) = (0.0, 0.0);
    if hot || w.chips.contains_key(&name) {
        let (a, b) = w.chips.entry(name.clone()).or_default();
        let (to, press) = (if hot { 1.0 } else { 0.0 }, if down { 1.0 } else { 0.0 });
        if still { a.jump(to); b.jump(0.0); } else { a.ease(to, 0.13, ease_out); b.to(press, if down { smooth(0.06) } else { lift() }); }
        (warm, sunk) = (a.value(), b.value());
        let moving = a.moving() || b.moving();
        if !moving && !hot { w.chips.remove(&name); }
        if moving { window.request_animation_frame(); }
    }
    let page = open.then_some(w.page);
    let scale = if still { 1.0 } else { mix(0.5, 1.0, pop(shown)) } * (1.0 - 0.05 * sunk);
    for hit in hits {
        let (wide, tall) = (f32::from(hit.bounds.size.width), (f32::from(hit.bounds.size.height) - 3.0).clamp(1.0, 20.0));
        let pill = centred(hit.bounds, wide * scale, tall * scale);
        window.paint_quad(fill(pill, tint(l.ink.opacity(0.06 * shown), l.hue.opacity(0.2 * shown), warm)).corner_radii(px(6.0 * scale)));
        if over { window.set_cursor_style(CursorStyle::PointingHand, hit); }
    }
    // The second goes under the first.
    for (n, web) in cite.webs.iter().take(2).enumerate().rev() {
        let left = 3.0 + n as f32 * mix(5.0, 9.0, warm);
        let place = Bounds::new(point(from.x + px(left), from.y + (high - px(14.0)) / 2.0), size(px(14.0), px(14.0)));
        let place = centred(place, 14.0 * scale, 14.0 * scale);
        // Of two, the one whose page is on the card.
        let light = if page.is_some_and(|p| cite.webs.len() > 1 && p != n) { mix(1.0, 0.45, warm) } else { 1.0 };
        stamp(&web.face(), place.origin, 14.0 * scale, shown * light, window, cx);
    }
    let (hits, end): (Rc<[Hitbox]>, _) = (hits.into(), at.clone());
    window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && hits.iter().any(|h| h.is_hovered(window)) { webs(cx).pressed = Some(at.clone()); window.refresh(); });
    window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| if phase == DispatchPhase::Capture && webs(cx).pressed.as_ref() == Some(&end) { webs(cx).pressed = None; window.refresh(); });
}
/// From the paint of its words: a chip that answers to the pointer.
pub(super) fn over_chip(hits: &[Hitbox], key: &SharedString, line: usize, cite: &Cite, text: &str, window: &mut Window, cx: &mut App) {
    let Some(first) = hits.first() else { return };
    let at = Aim::Chip { key: key.clone(), line, from: cite.range.start };
    if let Some(w) = cx.try_global::<Webs>() { if w.now.as_ref().is_some_and(|n| n.aim == at) {
        let (rect, still) = (first.bounds, cx.reduce_motion());
        let w = webs(cx);
        w.spots = hits.iter().map(|h| h.bounds).collect();
        // The text over it grew: the card goes with its chip.
        if w.now.as_ref().is_some_and(|n| n.rect != rect) {
            if let Some(n) = &mut w.now { n.rect = rect; }
            let (x, y) = (f32::from(rect.center().x), f32::from(rect.top()));
            if still { w.x.jump(x); w.y.jump(y); } else { w.x.to(x, glide()); w.y.to(y, glide()); }
        }
    } }
    let over = Shown { aim: at.clone(), webs: cite.webs.clone(), claim: text[cite.claim.clone()].to_owned(), rect: first.bounds, spots: hits.iter().map(|h| h.bounds).collect() };
    let hits: Rc<[Hitbox]> = hits.into();
    window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble { return; }
        if e.pressed_button.is_none() && hits.iter().any(|h| h.is_hovered(window)) { enter(over.clone(), cx) } else { leave(&at, cx) }
    });
    window.on_mouse_event(|_: &ScrollEvent, phase, _, cx| if phase == DispatchPhase::Capture && !cx.try_global::<Webs>().is_some_and(|w| w.held) { close(cx) });
}

// MARK: The card

/// «5 mar 2026», in the language of the app.
fn day(date: &str) -> Option<String> {
    let mut parts = date.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?.parse::<u32>().ok()?, parts.next()?.parse::<u32>().ok()?);
    let name = bruh_lang::month_short(month);
    Some(match bruh_lang::now() { bruh_lang::Lang::Zh => format!("{year}年{name}{day}日"), bruh_lang::Lang::En => format!("{name} {day}, {year}"), bruh_lang::Lang::Es => format!("{day} {name} {year}") })
}
/// Cut between two words: the text of several lines does not end by itself in «…».
fn brief(text: &str, most: usize) -> String {
    if text.chars().count() <= most { return text.to_owned(); }
    let cut: String = text.chars().take(most).collect();
    format!("{}…", cut.rsplit_once(' ').map_or(cut.as_str(), |c| c.0).trim_end_matches([',', '.', ';', ':']))
}
/// What a page is called: by its own title, by the one of the search or by its address.
fn title(web: &Web, page: Option<&Page>) -> String {
    if !web.title.is_empty() { return web.title.clone(); }
    page.map(|p| p.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| address(&web.url))
}
fn address(url: &str) -> String { let rest = url.split_once("://").map_or(url, |r| r.1); rest.strip_prefix("www.").unwrap_or(rest).split(['?', '#']).next().unwrap_or("").trim_end_matches('/').to_owned() }

/// The same for a line of the work.
pub(super) fn short(web: &Web) -> String { address(&web.url) }

/// The card of the citation under the pointer, over the window: over its chip when it fits, and under it when it does not.
pub(super) fn card(window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let (over, at, moving) = { let w = cx.try_global::<Webs>()?; (w.now.clone()?, w.page, [&w.shown, &w.x, &w.y, &w.rise, &w.high, &w.slid].iter().any(|m| m.moving())) };
    let (shown, x, y, rise, high, goal, slid) = { let w = webs(cx); (w.shown.value(), w.x.value(), w.y.value(), w.rise.value(), w.high.value(), w.high.goal(), w.way * w.slid.value()) };
    if moving { window.request_animation_frame(); }
    let (l, still) = (Look::of(cx), cx.reduce_motion());
    let count = over.webs.len();
    let at = at.min(count - 1);
    let web = over.webs[at].clone();
    // One that only the answer names is never opened by itself: what it says stays unknown, and the card tells so.
    let page = if web.named { Some(None) } else { page(&web.url, cx) };
    let known = page.clone().flatten();
    let date = known.as_ref().and_then(|p| day(&p.date));
    let head = div().w_full().flex().items_center().gap(px(7.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(l.faint)
        .child(tile(&web.face(), 16.0))
        .child(div().min_w_0().truncate().font_weight(FontWeight::MEDIUM).text_color(l.soft).child(host(&web.url).to_owned()))
        .children(date.map(|d| div().flex_none().child(format!("· {d}"))));
    // The page's own words, with the ones that say the same lit; or what it says it is about.
    let extract = known.as_ref().and_then(|p| passage(&p.words, &over.claim));
    // Of a page that does not say, how it begins.
    let about = known.as_ref().map(|p| if p.about.is_empty() { p.words.lines().find(|l| l.chars().count() >= 90 && l.ends_with('.')).unwrap_or("").to_owned() } else { p.about.clone() }).filter(|a| !a.is_empty());
    let said = div().w_full().text_size(px(12.5)).line_height(px(18.5)).text_color(l.soft);
    let body = match (extract, about) {
        _ if web.named => Some(said.text_color(l.faint).child(t!("Enlace de la respuesta, sin comprobar"))),
        (Some((words, lit)), _) => {
            // The light goes over them once, as a marker does.
            let w = webs(cx);
            let since = match &w.swept { Some((of, since)) if *of == web.url => *since, _ => { let now = Instant::now(); w.swept = Some((web.url.clone(), now)); now } };
            let t = if still { 1.0 } else { (since.elapsed().as_secs_f32() - 0.12) / 0.5 };
            if t < 1.0 { window.request_animation_frame(); }
            let part = ease_out(t.clamp(0.0, 1.0));
            let count = (words[lit.clone()].chars().count() as f32 * part).round() as usize;
            let end = words[lit.clone()].char_indices().nth(count).map_or(lit.end, |(i, _)| lit.start + i);
            let mut lights = vec![(lit.start..end, HighlightStyle { color: Some(l.ink), background_color: Some(l.hue.opacity(0.18)), ..HighlightStyle::default() })];
            lights.retain(|(r, _)| !r.is_empty());
            Some(said.line_clamp(7).child(StyledText::new(words).with_highlights(lights)))
        }
        (None, Some(about)) => Some(said.child(brief(&about, 170))),
        // Its place, while the page comes.
        _ if page.is_none() => Some(said.flex().flex_col().gap(px(8.0)).py(px(5.0)).children([1.0, 0.72].map(|w| div().h(px(9.0)).w(relative(w)).rounded_full().bg(l.ink.opacity(0.07))))),
        _ => None,
    };
    let (url, link) = (web.url.clone(), address(&web.url));
    let link = tap("cite-url", move |p, _, _| div().w_full().h(px(26.0)).px(px(8.0)).rounded(px(7.0)).flex().items_center().gap(px(6.0)).bg(l.ink.opacity(0.05 + 0.05 * p.light)).text_color(tint(l.soft, l.ink, p.light))
        .child(div().flex_1().min_w_0().truncate().font_family(MONO).text_size(px(11.0)).child(link))
        .child(icon("arrow-up-right").size(px(14.0)).flex_none().text_color(tint(l.soft, l.ink, p.light))))
        .w_full().mt(px(3.0)).aria_label(tf!("Abrir {}", host(&web.url))).on_click(move |_, _, cx| { cx.stop_propagation(); cx.open_url(&url); close(cx); });
    let arrow = |id: &'static str, name: &'static str, words: &'static str, by: isize, can: bool| {
        tap(id, move |p, _, _| div().w(px(28.0 * p.scale)).h(px(26.0 * p.scale)).rounded(px(8.0)).flex().items_center().justify_center().bg(l.ink.opacity(if can { 0.08 * p.light } else { 0.0 })).child(icon(name).size(px(14.0)).text_color(l.soft.opacity(if can { 1.0 } else { 0.3 })).fixed(!can)))
            .w(px(28.0)).h(px(26.0)).aria_label(words).when(!can, |d| d.cursor_default()).on_click(move |_, _, cx| { cx.stop_propagation(); turn(by, cx); })
    };
    // It stays at the foot of the card while what is over it changes and grows.
    let pager = (count > 1).then(|| div().absolute().bottom_0().left_0().right_0().h(px(PAGER)).when(shown >= 1.0, |d| d.bg(l.float)).rounded_b(px(15.0)).px(px(10.0)).pb(px(9.0)).flex().items_center().gap(px(4.0)).text_size(px(12.0)).text_color(l.faint).font_features(crate::cards::tabular())
        .child(arrow("cite-back", "chevron-left", t!("Anterior"), -1, at > 0))
        .child(div().flex().child(div().font_weight(FontWeight::SEMIBOLD).text_color(l.ink).child(format!("{}", at + 1))).child(format!("/{count}")))
        .child(arrow("cite-next", "chevron-right", t!("Siguiente"), 1, at + 1 < count)));
    let rim = 6.0 + crate::scenery::rim(cx);
    let view = window.viewport_size();
    let wide = WIDE.min(f32::from(view.width) - 2.0 * rim);
    let chip = f32::from(over.rect.size.height);
    // It is decided by the place of the chip and not by how tall this page is: it does not jump when it is turned.
    let (above, under) = (f32::from(over.rect.top()) - 9.0 - rim, f32::from(view.height) - f32::from(over.rect.bottom()) - 7.0 - rim);
    let up = if above >= TALL || above >= under { 1.0 } else { 0.0 };
    let side = { let w = webs(cx); if goal == 0.0 || still { w.side.jump(up) } else { w.side.to(up, glide()) } if w.side.moving() { window.request_animation_frame(); } w.side.value() };
    let off = 10.0 * (1.0 - rise);
    let top = mix(y + chip + 4.0 - off, (y - 6.0 - high).max(rim) + off, side);
    let left = (x - wide / 2.0).clamp(rim, (f32::from(view.width) - wide - rim).max(rim));
    // As tall as what it holds, and from one to the next it grows or shrinks.
    let measure = canvas(move |b, window, cx| {
        let tall = f32::from(b.size.height);
        let w = webs(cx);
        if (w.high.goal() - tall).abs() < 0.5 { return; }
        if w.high.goal() == 0.0 || still { w.high.jump(tall) } else { w.high.to(tall, smooth(0.28)) }
        window.on_next_frame(|window, _| window.refresh());
    }, |_, _, _, _| {}).absolute().inset_0();
    let watch = canvas(move |b, _, cx| webs(cx).area = if high > 0.0 { b } else { Bounds::default() }, |_, _, window, cx| {
        // Its chip may be gone with the page it was on, and could not say that the pointer left it. A press elsewhere puts it away too.
        let of = webs(cx).now.as_ref().map(|n| n.aim.clone());
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
            if phase != DispatchPhase::Capture { return; }
            let w = webs(cx);
            if !w.area.contains(&e.position) && !w.spots.iter().any(|s| s.contains(&e.position)) { if let Some(of) = &of { w.held = false; leave(of, cx) } }
        });
        window.on_mouse_event(|e: &MouseDownEvent, phase, _, cx| if phase == DispatchPhase::Capture && !webs(cx).area.contains(&e.position) && !webs(cx).spots.iter().any(|s| s.contains(&e.position)) { close(cx) });
    }).absolute().inset_0();
    let content = div().relative().flex_none().w_full().flex().flex_col().child(measure)
        .child(div().relative().left(px(22.0 * slid)).opacity((1.0 - slid.abs()).clamp(0.0, 1.0)).pt(px(13.0)).px(px(14.0)).pb(px(12.0)).flex().flex_col().gap(px(6.0)).child(head)
            .child(div().w_full().text_size(px(14.0)).line_height(px(19.0)).font_weight(FontWeight::SEMIBOLD).text_color(l.ink).line_clamp(2).child(title(&web, known.as_deref())))
            .children(body).child(link))
        .when(count > 1, |d| d.child(div().flex_none().h(px(PAGER))));
    let card = floating(&l, 16.0, 0.12).id("cite-card").relative().w(px(wide)).when(high > 0.0, |d| d.h(px(high))).flex().flex_col().overflow_hidden().shadow(vec![shadow(0.22, 12.0, 4.0)])
        // Until it is known how tall it is, it would come out of its place.
        .opacity(if high > 0.0 { shown } else { 0.0 })
        .child(watch).child(content).children(pager)
        // Nor does it answer to the pointer, that it would find under itself for a frame.
        .when(high > 0.0, |d| d.occlude().on_hover(|on, _, cx| { let w = webs(cx); w.held = *on; if *on { if w.shown.goal() > 0.0 && std::mem::take(&mut w.leaving) { w.turn += 1; } } else if w.now.is_some() { w.leaving = true; later(160, cx, close); } }));
    Some(deferred(anchored().position(point(px(left), px(top))).child(card)).with_priority(3).into_any_element())
}

// MARK: The list under an answer

/// What an answer came from: how many times each page is cited, and the ones it only looked at after them.
pub(crate) fn listed(text: &str, all: &[Web]) -> Vec<(Web, usize)> {
    let mut out = cites::counted(text, all);
    for w in all { if !out.iter().any(|(o, _)| o.url == w.url) { out.push((w.clone(), 0)); } }
    out
}
pub(crate) fn summary(all: &[(Web, usize)]) -> String {
    let cited = all.iter().filter(|w| w.1 > 0).count();
    match (cited, all.len()) {
        (0, 1) => t!("Consultó 1 web").into(),
        (0, n) => tf!("Consultó {n} webs", n = n),
        (1, 1) => t!("1 fuente").into(),
        (c, n) if c == n => tf!("{n} fuentes", n = n),
        (1, n) => tf!("1 fuente citada de {n} webs", n = n),
        (c, n) => tf!("{c} fuentes citadas de {n} webs", c = c, n = n),
    }
}
/// A page in a list: its icon, its title over its site, and at the end what is said of it.
pub(crate) fn row(id: SharedString, web: &Web, side: Option<String>, l: Look) -> crate::feel::Tap {
    let (name, site, icon, url) = (title(web, None), host(&web.url).to_owned(), web.face(), web.url.clone());
    let aria = SharedString::from(name.clone());
    tap(id, move |p, _, _| div().w_full().min_w_0().px(px(8.0)).py(px(7.0)).rounded(px(9.0)).flex().items_center().gap(px(9.0)).bg(l.ink.opacity(0.06 * p.light)).text_size(px(12.5)).line_height(px(17.0))
        .child(tile(&icon, 20.0).scaled(1.0 + 0.1 * p.light))
        .child(div().flex_1().min_w_0().flex().flex_col().child(div().w_full().truncate().font_weight(FontWeight::MEDIUM).text_color(l.ink).child(name)).child(div().w_full().truncate().text_size(px(11.5)).text_color(l.faint).child(site)))
        .children(side.map(|s| div().flex_none().text_size(px(11.5)).text_color(l.faint).child(s))))
        .w_full().min_w_0().aria_label(aria).on_click(move |e: &ClickEvent, window, cx| { cx.stop_propagation(); crate::cards::follow(&url, e, window, cx) })
}

#[cfg(test)]
mod tests {
    use super::{Web, address, day, decode, listed, summary};
    #[test]
    fn an_icon_of_any_kind_or_none() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 5"><rect width="10" height="5" fill="#f00"/><image href="/etc/hosts" width="5" height="5"/></svg>"##;
        let drawn = decode(svg).unwrap();
        assert_eq!((drawn.dimensions(), drawn.get_pixel(32, 32).0, drawn.get_pixel(32, 2).0[3]), ((64, 64), [255, 0, 0, 255], 0));
        assert!(super::fills(&image::RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255]))) && !super::fills(&drawn));
        // Nothing on it, a page instead of a picture or half a file: the next one is tried.
        for bad in [&br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 5"/>"##[..], b"<!doctype html><p>404", b"\x89PNG\r\n", b""] { assert!(decode(bad).is_none()); }
    }
    #[test]
    fn says_what_it_came_from() {
        let all: Vec<Web> = ["https://a.com/1", "https://b.com/2", "https://c.com/3"].map(|u| Web::new("", u)).into();
        let list = listed("Uno. [C](https://c.com/3) Dos. [A](https://a.com/1) y [C](https://c.com/3)", &all);
        assert_eq!(list.iter().map(|(w, n)| (w.url.as_str(), *n)).collect::<Vec<_>>(), [("https://c.com/3", 2), ("https://a.com/1", 1), ("https://b.com/2", 0)]);
        assert_eq!((summary(&list), summary(&list[..2]), summary(&list[2..])), ("2 fuentes citadas de 3 webs".into(), "2 fuentes".into(), "Consultó 1 web".into()));
        assert_eq!((super::brief("Uno, dos y tres", 6), super::brief("Uno", 6)), ("Uno…".into(), "Uno".into()));
        assert_eq!((day("2026-03-05").as_deref(), day("nada"), address("https://www.a.com/x/?q=1").as_str()), (Some("5 mar 2026"), None, "a.com/x"));
    }
}
