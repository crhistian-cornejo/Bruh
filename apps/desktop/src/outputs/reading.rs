//! What the model does with the PDF that is open, as it happens: a light that goes down and up the page it asked for and on to
//! the next one, the words it was looking for as the light finds them, and each passage it cites as soon as it writes it.
use super::{find::Target, paper::PaperView};
use bruh_papers::pdf::{Hit, Paper};
use gpui::{prelude::*, *};
use std::time::{Duration, Instant};

/// Down the page, up again, and the rest before the next one.
const DOWN: f32 = 1.9;
const UP: f32 = 1.6;
const PAGE: f32 = DOWN + UP;
/// What it takes to come to a page and to leave it.
const EDGE: f32 = 0.35;
/// With no more news than this the light goes out, though the turn goes on.
const LONG: Duration = Duration::from_secs(90);
/// The most pages one question walks through.
const WALK: usize = 8;

/// What of a document a model asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Asked { /** Pages, from 0. */ Pages(Vec<usize>), /** Some words, wherever they are. */ Words(String), /** It does not say where. */ Somewhere }
impl Asked {
    /// Of the tools of documents, what each one asks.
    pub fn of(tool: &str, input: &serde_json::Value) -> Asked {
        let text = |key: &str| input[key].as_str().map(|t| t.trim().to_owned()).or(input[key].as_u64().map(|n| n.to_string())).unwrap_or_default();
        match tool {
            "doc_search" => Asked::Words(text("query")),
            "doc_page" => text("page").parse::<usize>().ok().filter(|p| *p > 0).map_or(Asked::Somewhere, |p| Asked::Pages(vec![p - 1])),
            _ => {
                let said = text("pages");
                let (a, b) = said.split_once(['-', '–']).unwrap_or((&said, &said));
                match (a.trim().parse::<usize>(), b.trim().parse::<usize>()) { (Ok(a), Ok(b)) if a > 0 && b >= a => Asked::Pages((a - 1..b.min(a + WALK - 1)).collect()), _ if said.is_empty() => Asked::Pages((0..WALK).collect()), _ => Asked::Somewhere }
            }
        }
    }
}

#[derive(Default)]
pub struct Live {
    pages: Vec<usize>, since: Option<Instant>, born: Option<Instant>, leaving: Option<Instant>, at: usize,
    /// The places of what it looks for, and of what it cites. The last one cited arrives with a light of its own.
    pub found: Vec<Hit>, pub cited: Vec<Hit>, fresh: Option<(usize, Instant)>,
    /// The user moved the page by hand in this turn: it does not follow any more.
    pub hands: bool,
    token: u64,
}
/// Where the light is: the page, how far down it from 0 to 1, how fast it goes, from -1 up to 1 down, how strong it is, and for
/// how long it has been moving.
pub struct Light { pub page: usize, pub down: f32, pub speed: f32, pub strong: f32, pub time: f32 }

fn ease(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// The page of the walk, the place in it, its speed and how much of the light there is after so many seconds. At the last page it stays, down and up.
fn walk(len: usize, secs: f32) -> (usize, f32, f32, f32) {
    let at = ((secs / PAGE) as usize).min(len.saturating_sub(1));
    let t = if at + 1 == len { (secs - at as f32 * PAGE) % PAGE } else { secs - at as f32 * PAGE };
    let there = ease(t / EDGE) * ease((PAGE - t) / EDGE);
    let speed = |t: f32| 4.0 * t * (1.0 - t);
    if t < DOWN { (at, ease(t / DOWN), speed(t / DOWN), there) } else { let t = (t - DOWN) / UP; (at, 1.0 - ease(t), -speed(t), there) }
}

impl Live {
    pub fn on(&self) -> bool { self.since.is_some() }
    pub fn page(&self) -> Option<usize> { self.since.and(self.leaving.is_none().then(|| self.pages.get(self.at).copied()).flatten()) }
    pub fn light(&self) -> Option<Light> {
        let time = self.since?.elapsed().as_secs_f32();
        let (at, down, speed, there) = walk(self.pages.len(), time);
        let come = self.born.map_or(1.0, |b| (b.elapsed().as_secs_f32() / 0.25).min(1.0));
        let go = self.leaving.map_or(1.0, |b| 1.0 - (b.elapsed().as_secs_f32() / 0.35).min(1.0));
        Some(Light { page: *self.pages.get(at)?, down, speed, strong: come * go * there, time })
    }
    /// How strong the light of the passage just cited is, for the place of the list.
    pub fn glow(&self, n: usize) -> f32 { self.fresh.filter(|f| f.0 == n).map_or(0.0, |f| 1.0 - (f.1.elapsed().as_secs_f32() / 1.4).min(1.0)) }
}
impl PaperView {
    /// A new turn: what the last one cited goes, and the page follows again.
    pub fn turn(&mut self, cx: &mut Context<Self>) { self.live = Live { token: self.live.token + 1, ..Live::default() }; cx.notify(); }
    pub fn read(&mut self, asked: Asked, cx: &mut Context<Self>) {
        self.live.token += 1;
        let (token, paper) = (self.live.token, self.paper());
        match asked {
            Asked::Pages(all) => { let len = paper.len(); self.live.found.clear(); self.walk(all.into_iter().filter(|p| *p < len).collect(), cx) }
            Asked::Somewhere => { self.live.found.clear(); self.walk(vec![self.seen()], cx) }
            Asked::Words(what) => {
                cx.spawn(async move |this, cx| {
                    let (hits, pages) = cx.background_executor().spawn(async move {
                        let hits = paper.find(&what, 200);
                        let mut pages: Vec<usize> = vec![];
                        // The index names everything and says nothing: only when it is nowhere else.
                        for real in [true, false] { if pages.is_empty() { for h in &hits { if !pages.contains(&h.page) && pages.len() < WALK && (!real || !bruh_papers::tools::contents(&paper.words(h.page).text)) { pages.push(h.page); } } } }
                        (hits, pages)
                    }).await;
                    let _ = this.update(cx, |v, cx| if v.live.token == token { let pages = if pages.is_empty() { vec![v.seen()] } else { pages }; v.live.found = hits; v.walk(pages, cx) });
                }).detach();
            }
        }
    }
    fn walk(&mut self, pages: Vec<usize>, cx: &mut Context<Self>) {
        if pages.is_empty() { return; }
        let now = Instant::now();
        if !self.live.on() || self.live.leaving.is_some() { self.live.born = Some(now); }
        (self.live.pages, self.live.since, self.live.leaving, self.live.at) = (pages, Some(now), None, 0);
        self.follow(0, cx);
        cx.notify();
    }
    fn follow(&mut self, at: usize, cx: &mut Context<Self>) { if !self.live.hands && let Some(page) = self.live.pages.get(at) { let page = *page; self.glide(page, 0.0, cx); } }
    /// It stopped reading: the light fades where it is.
    pub fn rest(&mut self, cx: &mut Context<Self>) { if self.live.on() && self.live.leaving.is_none() { self.live.leaving = Some(Instant::now()); self.live.found.clear(); cx.notify(); } }
    /// A passage it has just written down. It is marked for as long as this answer is the last one.
    pub fn cite(&mut self, target: Target, cx: &mut Context<Self>) {
        let Some(page) = target.page.map(|p| p - 1).filter(|p| *p < self.paper().len()) else { return };
        let (token, paper) = (self.live.token, self.paper());
        self.rest(cx);
        cx.spawn(async move |this, cx| {
            let hit = cx.background_executor().spawn(async move { quoted(&paper, page, &target.find) }).await;
            let _ = this.update(cx, |v, cx| {
                if v.live.token != token { return; }
                let down = hit.as_ref().and_then(|h| h.spots.first()).map_or(0.0, |s| s.y.max(0.01));
                if let Some(hit) = hit && !v.live.cited.contains(&hit) { v.live.cited.push(hit); v.live.fresh = Some((v.live.cited.len() - 1, Instant::now())); }
                if !v.live.hands { v.glide(page, down, cx); }
                cx.notify();
            });
        }).detach();
    }
    /// Once a frame while there is light: the walk goes on, and ends. `true`: another frame.
    pub(super) fn beat(&mut self, still: bool, cx: &mut Context<Self>) -> bool {
        let Some(since) = self.live.since else { return self.live.fresh.is_some_and(|f| f.1.elapsed().as_secs_f32() < 1.4) };
        if since.elapsed() > LONG { self.rest(cx); }
        if self.live.leaving.is_some_and(|b| still || b.elapsed().as_secs_f32() >= 0.35) { (self.live.since, self.live.leaving) = (None, None); return true; }
        let at = walk(self.live.pages.len(), since.elapsed().as_secs_f32()).0;
        if at != self.live.at { self.live.at = at; self.follow(at, cx); }
        true
    }
}
/// The passage on its page, or on the pages beside it: a model is one page off now and then.
fn quoted(paper: &Paper, page: usize, what: &str) -> Option<Hit> {
    if what.is_empty() { return None; }
    paper.find(what, 200).into_iter().filter(|h| h.page.abs_diff(page) <= 1).min_by_key(|h| h.page.abs_diff(page))
}
/// How many points each slice of the wave takes.
const SLICE: f32 = 3.0;
/// The light over a page: a wave of colour with no edge, that fades on both sides and leaves its trail behind.
pub fn band(light: &Light, colour: Hsla, still: bool) -> AnyElement {
    // Without movement the page is only tinted.
    if still { return div().absolute().inset_0().bg(colour.opacity(0.07)).border_2().border_color(colour.opacity(0.4)).into_any_element(); }
    let (down, speed, strong, time) = (light.down, light.speed, light.strong, light.time);
    canvas(|_, _, _| (), move |b: Bounds<Pixels>, _, window, _| {
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let long = (h * 0.26).clamp(70.0, 240.0);
        let short = long * 0.3;
        // The trail is as long as the light is fast: where it turns it has none, so it never jumps from one side to the other.
        let (above, below) = (short + (long - short) * speed.max(0.0), short + (long - short) * (-speed).max(0.0));
        let high = (h * 0.022).clamp(6.0, 16.0);
        let clear = colour.opacity(0.0);
        window.with_content_mask(Some(ContentMask { bounds: b }), |window| for n in 0..(w / SLICE).ceil() as usize {
            let x = n as f32 * SLICE;
            let u = x / w;
            let y = down * h + high * ((u * 5.2 + time * 1.5).sin() + 0.55 * (u * 9.1 - time * 1.1).sin());
            // It is not the same all along, as light through water.
            let peak = colour.opacity(strong * (0.2 + 0.05 * (u * 6.3 - time * 0.9).sin()));
            let at = |y: f32, tall: f32| Bounds::new(point(b.origin.x + px(x), b.origin.y + px(y)), size(px(SLICE.min(w - x)), px(tall)));
            window.paint_quad(fill(at(y - above, above), linear_gradient(180.0, linear_color_stop(clear, 0.0), linear_color_stop(peak, 1.0))));
            window.paint_quad(fill(at(y, below), linear_gradient(180.0, linear_color_stop(peak, 0.0), linear_color_stop(clear, 1.0))));
        });
    }).absolute().inset_0().into_any_element()
}
/// The light of a message, as it is by day: paper is always white.
pub fn colour(cx: &App) -> Hsla { let c = crate::scenery::daylight(cx); Hsla { l: c.l.min(0.58), a: 1.0, ..c } }

#[cfg(test)]
mod tests {
    use super::{Asked, DOWN, PAGE, WALK, walk};
    use serde_json::json;
    #[test]
    fn what_each_tool_asks() {
        assert_eq!(Asked::of("doc_page", &json!({"page": 4})), Asked::Pages(vec![3]));
        assert_eq!(Asked::of("doc_read", &json!({"pages": "3-5"})), Asked::Pages(vec![2, 3, 4]));
        assert_eq!(Asked::of("doc_read", &json!({"pages": 7})), Asked::Pages(vec![6]));
        assert_eq!(Asked::of("doc_read", &json!({"pages": "1-900"})), Asked::Pages((0..WALK).collect()));
        assert_eq!(Asked::of("doc_read", &json!({})), Asked::Pages((0..WALK).collect()));
        assert_eq!(Asked::of("doc_read", &json!({"pages": "todas"})), Asked::Somewhere);
        assert_eq!(Asked::of("doc_search", &json!({"query": " renta "})), Asked::Words("renta".into()));
    }
    #[test]
    fn the_light_goes_down_and_up_each_page_and_stays_on_the_last() {
        assert_eq!(walk(3, 0.0), (0, 0.0, 0.0, 0.0));
        assert!(walk(3, DOWN * 0.5).2 > 0.99 && walk(3, DOWN - 0.01).1 > 0.99 && walk(3, DOWN).2.abs() < 0.01);
        assert!(walk(3, DOWN + 0.2).2 < 0.0);
        // It leaves a page before it comes to the next one.
        assert!(walk(3, PAGE - 0.01).3 < 0.01 && walk(3, PAGE + 0.01).3 < 0.01);
        assert_eq!(walk(3, PAGE + 0.01).0, 1);
        assert_eq!(walk(3, PAGE * 9.0 + 0.3).0, 2);
        assert!(walk(3, PAGE * 9.0 + 0.3).2 > 0.0);
    }
}
