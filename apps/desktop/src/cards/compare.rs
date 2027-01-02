//! Two versions of a picture, or of the first page of a document. In the list of changes, one small beside the other; pressed, large over the page: side by side, one
//! under a line that is dragged, one through the other, or only what changed. Nothing large is kept once it is closed.
mod pixels;

use super::files::weight;
use crate::{feel::{Moving, smooth}, look::{Look, Slide, Slider, glyph, round, text}, speech::{brand, tip::Named as _}};
use bruh_core::{Done, review::Sides};
use gpui::{prelude::*, *};
use pixels::{Frame, Open};
use std::{cell::Cell, path::Path, rc::Rc, sync::Arc, time::Duration};

/// How both sides are read, away from the window.
pub type Read = Box<dyn FnOnce() -> Done<Sides> + Send>;

/// How a file is seen: as the picture it is, drawn from its words, or by its first page.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort { Raster, Vector, Page }
/// Nothing when there is nothing to look at. The pictures of the iPhone the window cannot open, and only the Mac draws the first
/// page of a document.
pub fn sort(path: &str) -> Option<Sort> {
    let path = Path::new(path);
    let ends = |all: &[&str]| path.extension().is_some_and(|e| all.iter().any(|a| e.eq_ignore_ascii_case(a)));
    if super::files::kind(path) == super::files::Media::Image { return (!ends(&["heic", "heif"])).then_some(if ends(&["svg"]) { Sort::Vector } else { Sort::Raster }); }
    use bruh_papers::Kind;
    (cfg!(target_os = "macos") && matches!(bruh_papers::kind(path), Some(Kind::Pdf | Kind::Sheet | Kind::Words | Kind::Slides))).then_some(Sort::Page)
}

/// The first page of a document that is only in memory, as the system draws it. What is written for that goes away at once.
fn first_page(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let folder = std::env::temp_dir().join(format!("bruh-compara-{}", bruh_core::model::id()));
    let file = folder.join(name);
    let page = std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(&file, bytes)).ok().and_then(|_| crate::outputs::thumbnail(&file, &folder)).and_then(|p| std::fs::read(p).ok());
    let _ = std::fs::remove_dir_all(folder);
    page
}
fn opened(read: Read, path: &str, svg: &SvgRenderer) -> Done<(Option<Open>, Option<Open>)> {
    let sort = sort(path).unwrap_or(Sort::Raster);
    let name = path.rsplit('/').next().unwrap_or(path);
    let open = |bytes: Vec<u8>| match sort {
        Sort::Page => pixels::open(&first_page(&bytes, name)?, false, svg).map(|o| Open { weight: bytes.len() as u64, size: ((o.size.0 / 2).max(1), (o.size.1 / 2).max(1)), ..o }),
        _ => pixels::open(&bytes, sort == Sort::Vector, svg),
    };
    let side = |bytes: Option<Vec<u8>>| bytes.map(|b| open(b).ok_or_else(|| if sort == Sort::Page { t!("Este documento no se puede ver aquí.") } else { t!("Esta imagen no se puede abrir.") }.to_owned())).transpose();
    let (before, after) = read()?;
    Ok((side(before)?, side(after)?))
}
fn ground(before: &Option<Open>, after: &Option<Open>) -> Option<bool> { pixels::clear(&[before, after].into_iter().flatten().map(|o| &o.pixels).collect::<Vec<_>>()) }
/// What a picture that lets the light through goes on: light under what is dark, and dark under what is light.
fn paper(dark_picture: bool) -> Hsla { if dark_picture { white() } else { rgb(0x1c1c1e).into() } }

/// One version, ready to be drawn.
#[derive(Clone)]
struct Piece { size: (u32, u32), weight: u64, image: Arc<RenderImage> }
impl Piece {
    fn measure(&self) -> String { format!("{} × {}", self.size.0, self.size.1) }
}

// MARK: In the list

/// The most a card grows, and how tall it is.
const CARD: (f32, f32) = (270.0, 164.0);
/// The height of its row: the same before it is read, so nothing moves when it arrives.
pub const ROW: f32 = CARD.1 + 22.0;
pub struct Small { before: Option<Piece>, after: Option<Piece>, ground: Option<bool>, page: bool }
impl Small {
    pub fn read(read: Read, path: &str, svg: &SvgRenderer) -> Done<Small> {
        let (before, after) = opened(read, path, svg)?;
        let ground = ground(&before, &after);
        // Twice its size, for the screens with two points in each.
        let small = |o: Option<Open>| o.map(|o| Piece { size: o.size, weight: o.weight, image: pixels::drawn(pixels::small(&o.pixels, CARD.0 * 2.0, CARD.1 * 2.0)) });
        Ok(Small { before: small(before), after: small(after), ground, page: sort(path) == Some(Sort::Page) })
    }
    /// Lets the graphics card forget it.
    pub fn drop(&self, cx: &mut App) { for one in [&self.before, &self.after].into_iter().flatten() { cx.drop_image(one.image.clone(), None); } }
}
/// Each version in a card of its own, with an arrow from one to the other. `wide` is the room there is.
pub fn tiles(small: &Small, wide: f32, cx: &App) -> Div {
    let l = Look::of(cx);
    let both = small.before.is_some() && small.after.is_some();
    let card = if both { ((wide - 24.0 - 38.0) / 2.0).clamp(60.0, CARD.0) } else { CARD.0.min(wide - 24.0) };
    let heavier = small.before.as_ref().zip(small.after.as_ref()).and_then(|(a, b)| pixels::heavier(a.weight, b.weight));
    let tile = |piece: &Piece, word: Option<&'static str>, more: Option<String>| {
        let (w, h) = (piece.size.0.max(1) as f32, piece.size.1.max(1) as f32);
        let k = ((card - 22.0) / w).min((CARD.1 - 46.0) / h).min(1.0);
        let (measure, heavy) = (piece.measure(), weight(piece.weight));
        let line = div().w_full().flex_none().flex().items_center().gap(px(7.0)).text_size(px(11.0)).line_height(px(14.0)).text_color(l.soft).whitespace_nowrap();
        // Alone it has room to say everything. Of a document, how large its page was drawn says nothing.
        let line = match word {
            Some(word) => line.child(div().flex_1().min_w_0().truncate().child(word)).when(!small.page, |d| d.child(measure)).child(heavy),
            None => line.justify_center().child(if small.page { heavy } else { measure }).children(more.map(|m| div().text_color(l.ink).child(m))),
        };
        div().w(px(card)).h(px(CARD.1)).flex_none().p(px(10.0)).rounded(px(12.0)).border_1().border_color(l.ink.opacity(0.09)).flex().flex_col().gap(px(8.0))
            .child(div().flex_1().min_h_0().w_full().flex().items_center().justify_center()
                .child(div().w(px((w * k).max(2.0))).h(px((h * k).max(2.0))).when_some(small.ground, |d, dark| d.bg(paper(dark))).child(img(piece.image.clone()).size_full().object_fit(ObjectFit::Fill))))
            .child(line)
    };
    let row = div().size_full().flex().items_center().px(px(12.0));
    match (&small.before, &small.after) {
        (Some(a), Some(b)) => row.justify_center().child(tile(a, None, None)).child(div().w(px(38.0)).flex_none().flex().justify_center().child(glyph("arrow.right", 15.0, l.ink))).child(tile(b, None, heavier)),
        (Some(a), None) => row.child(tile(a, Some(t!("Borrado")), None)),
        (None, Some(b)) => row.child(tile(b, Some(t!("Nuevo")), None)),
        (None, None) => row,
    }
}

// MARK: Large

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode { Beside, Slide, Through, Change }
const MODES: [Mode; 4] = [Mode::Beside, Mode::Slide, Mode::Through, Mode::Change];
impl Mode {
    fn name(self) -> &'static str { match self { Mode::Beside => t!("Lado a lado"), Mode::Slide => t!("Deslizar"), Mode::Through => t!("Papel cebolla"), Mode::Change => t!("Diferencia") } }
    fn icon(self) -> &'static str { match self { Mode::Beside => "columns-2", Mode::Slide => "arrow-left-right", Mode::Through => "layers", Mode::Change => "contrast" } }
}
/// What the card has above and below the stage.
const AROUND: f32 = 88.0;
/// The corners of the stage.
const STAGE: f32 = 10.0;
/// How large it is seen: all of it, or so many times its size.
const ZOOMS: [f32; 3] = [0.0, 1.0, 2.0];

struct Full { before: Option<Piece>, after: Option<Piece>, frame: Frame, ground: Option<bool>, changed: Option<(f32, Arc<RenderImage>)> }
impl Full {
    fn read(read: Read, path: &str, svg: &SvgRenderer, ink: [u8; 3], under: [u8; 3]) -> Done<Full> {
        let (before, after) = opened(read, path, svg)?;
        let changed = before.as_ref().zip(after.as_ref()).map(|(a, b)| { let (share, made) = pixels::changed(a, b, ink, under); (share, pixels::drawn(made)) });
        let (ground, frame) = (ground(&before, &after), Frame::of(before.as_ref().map(|o| o.size), after.as_ref().map(|o| o.size)));
        let piece = |o: Option<Open>| o.map(|o| Piece { size: o.size, weight: o.weight, image: pixels::drawn(o.pixels) });
        Ok(Full { before: piece(before), after: piece(after), frame, ground, changed })
    }
}

/// One picture over the stage: which part of the frame it takes, and between which shares of its width it is seen.
struct Layer { image: Arc<RenderImage>, part: (f32, f32), seen: (f32, f32) }

pub struct Compare {
    path: String,
    full: Option<Full>,
    problem: String,
    mode: Mode,
    zoom: usize,
    /// How large it is now, on its way to what was asked.
    scale: Moving,
    /// The stage and the frame that scale was for: on another it is set at once.
    fitted: (f32, f32, bool),
    pan: (f32, f32),
    /// Where the line is, and how much of the new one is seen through the old.
    line: f32,
    mix: f32,
    /// The hand on the stage: where it was, or that it carries the line.
    hand: Option<Hand>,
    stage: Rc<Cell<Bounds<Pixels>>>,
    focus: FocusHandle,
}
#[derive(Clone, Copy)]
enum Hand { Line, Move { from: Point<Pixels>, pan: (f32, f32) } }

impl Compare {
    pub fn new(path: String, read: Read, window: &mut Window, cx: &mut Context<Self>) -> Compare {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        cx.on_release(|me: &mut Compare, cx| if let Some(full) = me.full.take() {
            for image in [full.before.map(|p| p.image), full.after.map(|p| p.image), full.changed.map(|c| c.1)].into_iter().flatten() { cx.drop_image(image, None); }
        }).detach();
        let l = Look::of(cx);
        let bytes = |c: Hsla| { let c = Rgba::from(c); [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u8) };
        // What changed goes in the colour of the background the user chose; without one, in the red of what goes.
        let (svg, ink, under, name) = (cx.svg_renderer(), bytes(crate::scenery::chosen(cx).unwrap_or(l.bad)), bytes(l.float), path.clone());
        cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { Full::read(read, &name, &svg, ink, under) }).await;
            let _ = this.update(cx, |me, cx| { match found { Ok(full) => me.full = Some(full), Err(why) => me.problem = why } cx.notify(); });
        }).detach();
        Compare { path, full: None, problem: String::new(), mode: Mode::Beside, zoom: 0, scale: Moving::new(1.0), fitted: (0.0, 0.0, false), pan: (0.0, 0.0), line: 0.5, mix: 0.5, hand: None, stage: Rc::default(), focus }
    }
    fn both(&self) -> bool { self.full.as_ref().is_some_and(|f| f.before.is_some() && f.after.is_some()) }
    fn turn(&mut self, mode: Mode, cx: &mut Context<Self>) { if self.mode != mode && self.both() { (self.mode, self.hand) = (mode, None); cx.notify(); } }
    fn closer(&mut self, zoom: usize, cx: &mut Context<Self>) { if self.zoom != zoom { self.zoom = zoom; cx.notify(); } }
    fn key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let at = MODES.iter().position(|m| *m == self.mode).unwrap_or(0);
        match e.keystroke.key.as_str() {
            "escape" => super::close(cx),
            "right" => self.turn(MODES[(at + 1).min(3)], cx),
            "left" => self.turn(MODES[at.saturating_sub(1)], cx),
            "+" | "=" => self.closer((self.zoom + 1).min(2), cx),
            "-" => self.closer(self.zoom.saturating_sub(1), cx),
            "0" => self.closer(0, cx),
            _ => return,
        }
        cx.stop_propagation();
    }
    /// The size it should have on this stage.
    fn goal(&self, frame: Frame, stage: (f32, f32)) -> f32 {
        if self.zoom > 0 { return ZOOMS[self.zoom]; }
        let whole = ((stage.0 - 24.0) / frame.size.0).min((stage.1 - 24.0) / frame.size.1);
        // Never larger than it is, but for an icon, which would be a speck.
        whole.min((160.0 / frame.size.0.max(frame.size.1)).max(1.0)).max(0.001)
    }
    /// How far it can be moved: until its edge reaches the one of the stage.
    fn kept(&self, pan: (f32, f32), frame: Frame, scale: f32) -> (f32, f32) {
        let stage = self.stage.get().size;
        let most = |of: f32, room: Pixels| ((of * scale - f32::from(room)) / 2.0 + 12.0).max(0.0);
        let far = |of: f32, room: Pixels| if of * scale <= f32::from(room) { 0.0 } else { most(of, room) };
        let (x, y) = (far(frame.size.0, stage.width), far(frame.size.1, stage.height));
        (pan.0.clamp(-x, x), pan.1.clamp(-y, y))
    }
    /// Takes the line under the pointer.
    fn carry(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(frame) = self.full.as_ref().map(|f| f.frame) else { return };
        let (stage, wide) = (self.stage.get(), frame.size.0 * self.scale.value());
        let left = f32::from(stage.center().x) + self.pan.0 - wide / 2.0;
        self.line = ((f32::from(at.x) - left) / wide.max(1.0)).clamp(0.0, 1.0);
        cx.notify();
    }
    fn press(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        if self.mode == Mode::Slide && self.both() { self.hand = Some(Hand::Line); self.carry(e.position, cx) } else { self.hand = Some(Hand::Move { from: e.position, pan: self.pan }) }
    }
    fn drag(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.hand.is_some() && e.pressed_button != Some(MouseButton::Left) { self.hand = None; }
        match self.hand {
            Some(Hand::Line) => self.carry(e.position, cx),
            Some(Hand::Move { from, pan }) => self.shift((pan.0 + f32::from(e.position.x - from.x), pan.1 + f32::from(e.position.y - from.y)), cx),
            None => {}
        }
    }
    fn shift(&mut self, pan: (f32, f32), cx: &mut Context<Self>) {
        let Some(frame) = self.full.as_ref().map(|f| f.frame) else { return };
        let pan = self.kept(pan, frame, self.scale.value());
        if pan != self.pan { self.pan = pan; cx.notify(); }
    }
    fn wheel(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let by = e.delta.pixel_delta(px(16.0));
        self.shift((self.pan.0 + f32::from(by.x), self.pan.1 + f32::from(by.y)), cx);
    }

    /// The room where it is seen, with what goes on it from the bottom up: each group with how much of it is seen.
    fn stage(&self, id: &'static str, layers: Vec<(f32, Layer)>, frame: Frame, scale: f32, ground: Option<bool>, first: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let l = Look::of(cx);
        let pan = self.pan;
        let place = move |b: Bounds<Pixels>| {
            let all = size(px(frame.size.0 * scale), px(frame.size.1 * scale));
            Bounds::new(point(b.center().x - all.width / 2.0 + px(pan.0), b.center().y - all.height / 2.0 + px(pan.1)), all)
        };
        let me = cx.entity();
        let measure = self.stage.clone();
        let sheets = layers.into_iter().map(|(seen, layer)| div().absolute().inset_0().opacity(seen).child(canvas(|_, _, _| (), move |b, _, window, _| {
            window.with_content_mask(Some(ContentMask { bounds: b, ..Default::default() }), |window| {
                let all = place(b);
                let image = Bounds::new(all.origin, size(px(layer.part.0 * scale), px(layer.part.1 * scale)));
                let (from, to) = (all.origin.x + all.size.width * layer.seen.0, all.origin.x + all.size.width * layer.seen.1);
                let cut = Bounds::from_corners(point(from.max(image.left()), image.top()), point(to.min(image.right()), image.bottom()));
                if cut.size.width <= px(0.0) { return; }
                // Where it reaches a corner of the stage it is as round as the stage: what is clipped there is clipped square.
                let cut = cut.intersect(&b);
                let (left, right, top, bottom) = (cut.left() <= b.left(), cut.right() >= b.right(), cut.top() <= b.top(), cut.bottom() >= b.bottom());
                let turn = |on: bool| px(if on { STAGE } else { 0.0 });
                let corners = Corners { top_left: turn(left && top), top_right: turn(right && top), bottom_left: turn(left && bottom), bottom_right: turn(right && bottom) };
                if let Some(dark) = ground { window.paint_quad(fill(cut, paper(dark)).corner_radii(corners)); }
                let _ = window.paint_image(cut, image, corners, layer.image.clone(), 0, false);
            });
        }).size_full()));
        div().id(id).relative().flex_1().min_w_0().min_h_0().w_full().rounded(px(STAGE)).overflow_hidden().bg(l.ink.opacity(0.045))
            .cursor(if self.mode == Mode::Slide && self.both() { CursorStyle::ResizeLeftRight } else if self.zoom > 0 { if self.hand.is_some() { CursorStyle::ClosedHand } else { CursorStyle::OpenHand } } else { CursorStyle::Arrow })
            // Where the stage is, known after it is laid out: the next drawing fits the picture to it.
            .when(first, |d| d.child(canvas(move |b, window, cx| if measure.get() != b { measure.set(b); window.defer(cx, move |_, cx| me.update(cx, |_, cx| cx.notify())); }, |_, _, _, _| {}).absolute().inset_0()))
            .children(sheets)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_scroll(cx.listener(Self::wheel))
    }
    fn caption(&self, words: &'static str, piece: &Piece, more: Option<String>, cx: &App) -> Div {
        let l = Look::of(cx);
        let page = sort(&self.path) == Some(Sort::Page);
        div().flex_1().min_w_0().flex().flex_wrap().items_center().justify_center().gap_x(px(6.0)).text_size(px(11.0)).line_height(px(15.0)).text_color(l.soft)
            .child(div().font_weight(FontWeight::MEDIUM).text_color(l.ink).child(words)).when(!page, |d| d.child(piece.measure())).child(weight(piece.weight)).children(more.map(|m| div().text_color(l.ink).child(m)))
    }
    /// The stage and what is said under it.
    fn body(&mut self, narrow: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(full) = &self.full else {
            let words = self.problem.clone();
            return div().flex_1().flex().items_center().justify_center().text_size(text::NOTE).text_color(Look::of(cx).soft)
                .map(|d| if words.is_empty() { d.child(gpui_component::spinner::Spinner::new()) } else { d.child(words) }).into_any_element();
        };
        let (frame, ground) = (full.frame, full.ground);
        let (before, after, changed) = (full.before.clone(), full.after.clone(), full.changed.as_ref().map(|c| c.1.clone()));
        let at = self.stage.get().size;
        let stage = (f32::from(at.width), f32::from(at.height));
        if stage.0 > 24.0 && stage.1 > 24.0 {
            let goal = self.goal(frame, stage);
            if self.fitted != (stage.0, stage.1, true) || cx.reduce_motion() { self.scale.jump(goal); self.fitted = (stage.0, stage.1, true) } else { self.scale.to(goal, smooth(0.28)) }
            if self.scale.moving() { window.request_animation_frame(); }
        }
        let scale = self.scale.value();
        self.pan = self.kept(self.pan, frame, scale);
        let whole = |p: &Piece, part: (f32, f32)| Layer { image: p.image.clone(), part, seen: (0.0, 1.0) };
        let (Some(a), Some(b)) = (&before, &after) else {
            // Only one: it is new, or it was deleted.
            let Some((piece, words)) = after.as_ref().map(|p| (p, t!("Imagen nueva"))).or(before.as_ref().map(|p| (p, t!("Imagen borrada")))) else { return div().flex_1().into_any_element() };
            let caption = self.caption(words, piece, None, cx);
            return div().flex_1().min_h_0().flex().flex_col().gap(px(8.0)).child(self.stage("only", vec![(1.0, whole(piece, frame.size))], frame, scale, ground, true, cx)).child(div().flex_none().flex().child(caption)).into_any_element();
        };
        let (was, is) = (self.caption(t!("Antes"), a, None, cx), self.caption(t!("Después"), b, pixels::heavier(a.weight, b.weight), cx));
        if self.mode == Mode::Beside {
            let left = self.stage("was", vec![(1.0, whole(a, frame.before))], frame, scale, ground, true, cx);
            let right = self.stage("is", vec![(1.0, whole(b, frame.after))], frame, scale, ground, false, cx);
            let half = |stage: Stateful<Div>, caption: Div| div().flex_1().min_w_0().min_h_0().flex().flex_col().gap(px(8.0)).child(stage).child(div().flex_none().flex().child(caption));
            return div().flex_1().min_h_0().flex().gap(px(8.0)).when(narrow, |d| d.flex_col()).child(half(left, was)).child(half(right, is)).into_any_element();
        }
        let layers = match self.mode {
            Mode::Slide => vec![(1.0, Layer { seen: (0.0, self.line), ..whole(a, frame.before) }), (1.0, Layer { seen: (self.line, 1.0), ..whole(b, frame.after) })],
            // The old one stays whole under the new one: both half clear would let the ground through. One with holes has to go away too.
            Mode::Through => vec![(if ground.is_some() || frame.before != frame.after { 1.0 - self.mix } else { 1.0 }, whole(a, frame.before)), (self.mix, whole(b, frame.after))],
            _ => changed.into_iter().map(|image| (1.0, Layer { image, part: frame.size, seen: (0.0, 1.0) })).collect(),
        };
        let mut seen = self.stage("both", layers, frame, scale, if self.mode == Mode::Slide { ground } else { None }, true, cx);
        // Through one another they share one ground, which does not fade with them.
        if let Some(dark) = ground.filter(|_| self.mode == Mode::Through) { seen = seen.bg(paper(dark)); }
        if self.mode == Mode::Slide {
            let x = stage.0 / 2.0 + self.pan.0 + frame.size.0 * scale * (self.line - 0.5);
            let high = (frame.size.1 * scale).min(stage.1);
            let top = ((stage.1 - frame.size.1 * scale) / 2.0 + self.pan.1).max(0.0);
            seen = seen.child(div().absolute().left(px(x - 2.0)).top(px(top)).w(px(4.0)).h(px(high)).bg(white()).border_x_1().border_color(black().opacity(0.22)))
                .child(div().absolute().left(px(x - 14.0)).top(px(stage.1 / 2.0 - 14.0)).size(px(28.0)).rounded_full().bg(white()).shadow_md().flex().items_center().justify_center().child(glyph("arrow-left-right", 15.0, black().opacity(0.8))));
        }
        let slider = matches!(self.mode, Mode::Slide | Mode::Through).then(|| {
            let slide = self.mode == Mode::Slide;
            let wide = if narrow { 150.0 } else { 220.0 };
            div().flex_none().child(Slider::new("compare-slider", if slide { self.line } else { self.mix }, 0.0..1.0).wide(wide).colour(crate::scenery::control(cx)).on_change(cx.listener(move |me, to: &Slide, _, cx| { if slide { me.line = to.value } else { me.mix = to.value } cx.notify(); })))
        });
        div().flex_1().min_h_0().flex().flex_col().gap(px(8.0)).child(seen).child(div().flex_none().min_h(px(20.0)).flex().items_center().gap(px(8.0)).child(was).children(slider).child(is)).into_any_element()
    }
}

/// Some ways to choose from in one small strip: the chosen one opens to say its name, in the colour of the background when it `leads`.
fn strip(id: &'static str, all: Vec<(Option<&'static str>, &'static str)>, chosen: usize, leads: bool, window: &mut Window, cx: &mut App, pick: impl Fn(usize, &mut App) + Clone + 'static) -> Div {
    let l = Look::of(cx);
    let (fill, on_fill) = if leads { crate::scenery::main_colours(cx) } else { (l.ink.opacity(0.13), l.ink) };
    div().flex_none().h(px(26.0)).p(px(2.0)).flex().items_center().rounded(crate::look::corner::TILE).bg(l.ink.opacity(0.06)).children(all.into_iter().enumerate().map(|(n, (icon, name))| {
        let on = n == chosen;
        let t = crate::feel::follow((id, n), if on { 1.0 } else { 0.0 }, smooth(0.24), window, cx);
        let ink = crate::feel::tint(l.soft, on_fill, t);
        let pick = pick.clone();
        let face = div().id((id, n)).h(px(22.0)).px(px(if icon.is_some() { 7.0 } else { 8.0 })).flex().items_center().rounded(crate::look::corner::BUTTON).cursor_pointer().bg(fill.opacity(fill.a * t)).text_size(px(11.0)).font_weight(FontWeight::MEDIUM).text_color(ink).whitespace_nowrap()
            .aria_label(name).when(!on, |d| d.hover(|s| s.bg(l.ink.opacity(0.07)))).on_click(move |_, _, cx| pick(n, cx));
        match icon {
            None => face.child(name).into_any_element(),
            Some(icon) => face.child(glyph(icon, 13.0, ink)).child(div().overflow_hidden().max_w(px(96.0 * t)).opacity(t).child(div().pl(px(5.0)).child(name))).when(!on, |d| d.says(name, "")).into_any_element(),
        }
    }))
}

impl Render for Compare {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = Look::of(cx);
        let (rim, corner) = super::silhouette(cx);
        let small = corner > 0.0;
        let view = window.viewport_size();
        // A card over the page, no larger than what it takes to look well. In the small chat it is the whole of it.
        let wide = if small { f32::from(view.width) - rim * 2.0 } else { (f32::from(view.width) - 48.0).min(1080.0) };
        let high = (f32::from(view.height) - 96.0).clamp(220.0, 760.0);
        let narrow = wide < 640.0;
        // As tall as the picture asks for, from the same top: the buttons stay under the pointer while the ways are tried.
        let asked = match self.full.as_ref() {
            None => 300.0,
            Some(_) if narrow || self.zoom > 0 => high,
            Some(full) => {
                let room = if self.mode == Mode::Beside && self.both() { (wide - 30.0) / 2.0 } else { wide - 22.0 };
                (full.frame.size.1 * self.goal(full.frame, (room, high - AROUND)) + 24.0 + AROUND).clamp(260.0, high)
            }
        };
        let tall = crate::feel::follow("compare-tall", asked, smooth(0.3), window, cx);
        let path = self.path.clone();
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", &path));
        let told = self.full.as_ref().and_then(|f| f.changed.as_ref()).map(|c| pixels::told(c.0));
        let page = (sort(&path) == Some(Sort::Page)).then(|| t!("Primera página").to_owned());
        let under = [Some(folder.to_owned()).filter(|f| !f.is_empty() && !narrow), page, told].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        let title = div().flex_1().min_w_0().flex().items_center().gap(px(8.0)).child(brand::badge(&path, 15.0, cx))
            .child(div().flex_1().min_w_0().flex().flex_col()
                .child(div().truncate().text_size(px(12.5)).line_height(px(15.0)).font_weight(FontWeight::SEMIBOLD).child(name.to_owned()))
                .when(!under.is_empty(), |d| d.child(div().truncate().text_size(px(10.5)).line_height(px(13.0)).text_color(l.soft).child(under))));
        let close = round("compare-close", "x", t!("Cerrar"), cx).size(px(24.0)).on_click(|_, _, cx| super::close(cx));
        let (ways, sizes) = (cx.entity(), cx.entity());
        let at = MODES.iter().position(|m| *m == self.mode).unwrap_or(0);
        let modes = self.both().then(|| strip("compare-modes", MODES.map(|m| (Some(m.icon()), m.name())).into(), at, true, window, cx, move |n, cx| ways.update(cx, |me, cx| me.turn(MODES[n], cx))));
        let zooms = self.full.is_some().then(|| strip("compare-zoom", vec![(None, t!("Ajustar")), (None, "100 %"), (None, "200 %")], self.zoom, false, window, cx, move |n, cx| sizes.update(cx, |me, cx| me.closer(n, cx))));
        let head = div().flex_none().min_h(px(30.0)).flex().items_center().gap(px(8.0)).child(title);
        let head = if narrow {
            div().flex_none().flex().flex_col().gap(px(6.0)).child(head.child(close)).child(div().flex().flex_wrap().items_center().justify_between().gap(px(6.0)).children(modes).children(zooms))
        } else { head.children(modes).children(zooms).child(close) };
        let body = self.body(narrow, window, cx);
        // Changing the way of looking, the new one comes up in place of the other.
        let body = div().flex_1().min_h_0().flex().flex_col().child(body);
        let body = if cx.reduce_motion() || self.full.is_none() { body.into_any_element() } else {
            body.with_animation(("compare-mode", self.mode as usize), Animation::new(Duration::from_millis(170)).with_easing(crate::feel::ease_out), |e, t| e.opacity(0.25 + 0.75 * t)).into_any_element()
        };
        let card = div().id("compare").track_focus(&self.focus).occlude().bg(l.float).text_color(l.ink).p(px(10.0)).flex().flex_col().gap(px(8.0))
            .border_1().border_color(if small { white().opacity(if l.ink.l > 0.5 { 0.15 } else { 0.6 }) } else { l.line })
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(Self::drag))
            .on_mouse_up(MouseButton::Left, cx.listener(|me, _, _, cx| if me.hand.take().is_some() { cx.notify() }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|me, _, _, cx| if me.hand.take().is_some() { cx.notify() }))
            .aria_label(tf!("Cambios en {name}", name = name)).child(head).child(body);
        let all = if small { div().absolute().inset(px(rim)).child(card.size_full().rounded(px(corner))) } else {
            div().absolute().inset_0().occlude().flex().justify_center()
                .child(div().id("compare-veil").absolute().inset_0().child(crate::frost::veil(14.0, black().opacity(0.28), 0.0)).on_click(|_, _, cx| super::close(cx)))
                .child(card.relative().mt(px((f32::from(view.height) - high) / 2.0)).w(px(wide)).h(px(tall)).rounded(px(18.0)).shadow(vec![crate::look::shadow(0.28, 40.0, 14.0)]))
        };
        if cx.reduce_motion() { return all.into_any_element(); }
        all.with_animation("compare-in", Animation::new(Duration::from_millis(160)).with_easing(crate::feel::ease_out), |e, t| e.opacity(t)).into_any_element()
    }
}

/// `mode 0…3`, `zoom 0…2`, `line 0.3`, `mix 0.3`: for the photos.
#[cfg(feature = "puppet")]
pub fn order(me: &Entity<Compare>, rest: &str, cx: &mut App) {
    let (what, n) = rest.split_once(' ').unwrap_or((rest, "0"));
    let n: f32 = n.parse().unwrap_or(0.0);
    me.update(cx, |me, cx| match what {
        "mode" => me.turn(MODES[(n as usize).min(3)], cx),
        "zoom" => me.closer((n as usize).min(2), cx),
        "line" => { me.line = n; cx.notify() }
        "mix" => { me.mix = n; cx.notify() }
        _ => {}
    });
}
