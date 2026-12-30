//! What is seen of a design while it is made: a matrix of dots by its name, a light along the inside of its frame, the outline
//! of a page that has nothing yet, and each part as it is born: first its box, empty, and what it holds comes up in it.
//! With nothing under way there is none of it, and nobody asks for frames.
use super::{camera::View, shot::Element, studio::Studio, view::Paint, *};
use std::time::{Duration, Instant};

type Area = (f32, f32, f32, f32);
const BLUE: u32 = 0x2f7bff;
const SKY: u32 = 0x4fc3ff;
fn dye(c: u32, light: f32) -> Hsla { Hsla::from(rgb(c)).opacity(light.clamp(0.0, 1.0)) }

/// How long a part takes to come up, what waits each one for the one before, how late the last one can be and how many there are at once.
const LIFE: f32 = 0.62;
const WAIT: f32 = 0.024;
const LATE: f32 = 0.32;
const MOST: usize = 90;
/// How many times slower it goes: only a script that takes pictures of it asks for more than one.
#[cfg(feature = "puppet")]
pub static SLOW: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
#[cfg(feature = "puppet")]
fn slow() -> f32 { SLOW.load(std::sync::atomic::Ordering::Relaxed) as f32 }
#[cfg(not(feature = "puppet"))]
fn slow() -> f32 { 1.0 }
fn life() -> f32 { LIFE * slow() }

/// A part of a design that has just been drawn, and what was there before: the ground it covers.
pub struct Birth { piece: String, part: Element, ground: Option<Hsla>, at: Instant }

impl Studio {
    /// Those parts are new: each one comes up after the one before.
    pub fn born(&mut self, piece: &str, fresh: Vec<(Element, Option<Hsla>)>) {
        let now = Instant::now();
        self.births.retain(|b| now.saturating_duration_since(b.at).as_secs_f32() < life());
        let wait = WAIT.min(LATE / fresh.len().max(1) as f32) * slow();
        for (i, (part, ground)) in fresh.into_iter().take(MOST).enumerate() {
            if self.births.iter().any(|b| b.part.n == part.n && b.piece == piece) { continue; }
            self.births.push(Birth { piece: piece.into(), part, ground, at: now + Duration::from_secs_f32(wait * i as f32) });
        }
    }
    /// How much light there is in a design: the one of who is working in it.
    pub fn lit(&self, piece: &str) -> f32 {
        if self.busy(piece) || self.coming.iter().any(|c| c.1 == piece) { return 1.0; }
        self.team.iter().filter(|m| m.draws(piece)).map(|m| m.shine()).fold(0.0, f32::max)
    }
    /// How new a part is, from 1 to nothing: the list of layers says it too.
    pub fn newness(&self, piece: &str, n: usize) -> f32 {
        self.births.iter().find(|b| b.part.n == n && b.piece == piece).map_or(0.0, |b| 1.0 - b.at.elapsed().as_secs_f32() / life()).clamp(0.0, 1.0)
    }
}

/// The colour that was where a part is now: the one of the picture right out of it.
pub fn ground(image: &RenderImage, e: &Element, across: f64) -> Option<Hsla> {
    let (bytes, size) = (image.as_bytes(0)?, image.size(0));
    let (wide, tall) = (i32::from(size.width) as f64, i32::from(size.height) as f64);
    let k = wide / across.max(1.0);
    let (x, y) = if e.x > 5.0 { (e.x - 3.0, e.y + (e.h * 0.5).min(12.0)) } else if e.y > 5.0 { (e.x + 4.0, e.y - 3.0) } else { (e.x + 2.0, e.y + 2.0) };
    let (x, y) = (x * k, y * k);
    if x < 0.0 || y < 0.0 || x >= wide || y >= tall { return None; }
    let at = (y as usize * wide as usize + x as usize) * 4;
    let dot = bytes.get(at..at + 4)?;
    Some(Hsla::from(Rgba { r: f32::from(dot[2]) / 255.0, g: f32::from(dot[1]) / 255.0, b: f32::from(dot[0]) / 255.0, a: 1.0 }))
}

fn ease(from: f32, to: f32, t: f32) -> f32 { let t = ((t - from) / (to - from)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// What is left of the ground over a part: all of it while only its box is there.
fn cover(t: f32) -> f32 { 1.0 - ease(0.16, 0.72, t) }
/// Its box: there at once, and out when what it holds is seen.
fn frame(t: f32) -> f32 { if t < 0.0 { 0.0 } else { ease(0.0, 0.08, t) * (1.0 - ease(0.55, 1.0, t)) } }

/// Over the design and never out of it: its edge, and a light that goes round it from the edge in.
pub fn aura((x, y, w, h): Area, light: f32, still: bool) -> AnyElement {
    let turn = if still { 0.12 } else { crate::scenery::beat::turn(2.8) } * std::f32::consts::TAU;
    let far = (w.min(h) * 0.03).clamp(2.0, 10.0);
    let lights = [(BLUE, 0.0, 0.38), (SKY, std::f32::consts::PI, 0.42)].into_iter().map(|(c, k, most)| BoxShadow { color: dye(c, most * light), offset: point(px((turn + k).cos() * far * 0.8), px((turn + k).sin() * far * 0.8)), blur_radius: px(far * 1.6), spread_radius: px(0.0), inset: true }).collect();
    let edge = if w > 260.0 { 2.0 } else { 1.5 };
    div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h)).rounded(px(2.0)).overflow_hidden().shadow(lights).border(px(edge)).border_color(dye(BLUE, 0.55 * light)).into_any_element()
}
/// A shine that crosses a box from side to side; `at` goes from 0 to 1.
fn shine(at: f32, light: f32) -> Div {
    div().absolute().top_0().bottom_0().left(relative(-0.6 + 1.7 * at)).w(relative(0.6)).flex()
        .child(div().flex_1().bg(linear_gradient(90.0, linear_color_stop(dye(SKY, 0.0), 0.0), linear_color_stop(dye(SKY, light), 1.0))))
        .child(div().flex_1().bg(linear_gradient(90.0, linear_color_stop(dye(SKY, light), 0.0), linear_color_stop(dye(SKY, 0.0), 1.0))))
}
/// Over a picture or a clip that is being made.
pub fn working((x, y, w, h): Area, radius: f32, still: bool) -> AnyElement {
    let frame = div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h)).rounded(px(radius)).overflow_hidden();
    if still { frame.bg(dye(BLUE, 0.08)) } else { frame.child(shine(crate::scenery::beat::turn(1.6), 0.22)) }.into_any_element()
}

/// The dots of who is drawing: three rows where light runs from left to right, each dot on or off as a sign would.
const COLS: usize = 9;
const ROWS: usize = 3;
const STEP: f32 = 5.0;
pub const DOTS: f32 = COLS as f32 * STEP;
fn dot(col: usize, row: usize, turn: f32) -> f32 {
    let far = (turn * COLS as f32 - col as f32).rem_euclid(COLS as f32) / COLS as f32;
    // Some fall out of step, always the same ones in each turn.
    let odd = ((col * 7 + row * 13 + 3) % 5) as f32 * 0.07;
    (1.0 - (far + odd) * 1.35).clamp(0.0, 1.0)
}
pub fn matrix(light: f32, still: bool) -> impl IntoElement {
    let turn = if still { 0.8 } else { crate::scenery::beat::turn(1.05) };
    canvas(|_, _, _| {}, move |b, _, window, _| for col in 0..COLS { for row in 0..ROWS {
        let on = dot(col, row, turn);
        if on < 0.04 { continue; }
        let at = Bounds::new(b.origin + point(px(col as f32 * STEP), px(row as f32 * STEP)), size(px(3.4), px(3.4)));
        window.paint_quad(fill(at, dye(BLUE, on * light)).corner_radii(px(1.7)));
    } }).flex_none().w(px(DOTS)).h(px(ROWS as f32 * STEP - 1.6))
}

/// The parts that have just been drawn, each in its box. It asks for another frame while there is any.
pub fn births(room: &Room, view: View, size: (f32, f32), still: bool, window: &mut Window) -> Vec<AnyElement> {
    let Some(s) = &room.parts.canvas.studio else { return vec![] };
    if still || s.births.is_empty() { return vec![]; }
    let now = Instant::now();
    let mut any = false;
    // The grounds go under every box, and the one of what holds others over theirs: they are not seen before it.
    let (mut grounds, mut boxes) = (vec![], vec![]);
    for b in &s.births {
        let t = if b.at > now { -(b.at - now).as_secs_f32() / life() } else { (now - b.at).as_secs_f32() / life() };
        if t >= 1.0 { continue; }
        any = true;
        let Some(p) = s.board.piece(&b.piece).filter(|p| !p.hidden) else { continue };
        // Where it is by now: what came after may have moved it.
        let e = room.parts.canvas.ui.shots.element(&p.id, b.part.n).unwrap_or(&b.part);
        let ((x, y), w, h) = (view.screen(p.x + e.x, p.y + e.y), e.w as f32 * view.z, e.h as f32 * view.z);
        if w < 2.0 || h < 2.0 || x > size.0 || y > size.1 || x + w < 0.0 || y + h < 0.0 { continue; }
        let place = |out: f32| div().absolute().left(px(x - out)).top(px(y - out)).w(px(w + out * 2.0)).h(px(h + out * 2.0)).rounded(px(2.5));
        let cover = cover(t);
        if let Some(c) = b.ground.filter(|_| cover > 0.0) { grounds.push(place(0.5).bg(c.opacity(cover)).into_any_element()); }
        let light = frame(t);
        // Letters inside of something that is new too come up with it: a box for each word would only be noise.
        if light <= 0.0 || h < 7.0 || w < 10.0 { continue; }
        let large = e.w > p.w * 0.7 && e.h > 200.0;
        boxes.push(place(1.0).border(px(1.2)).border_color(dye(BLUE, 0.85 * light)).when(!large, |d| d.overflow_hidden().bg(linear_gradient(110.0, linear_color_stop(dye(SKY, 0.24 * light), 0.0), linear_color_stop(dye(BLUE, 0.05 * light), 0.7)))
            .child(shine((t * 1.25).clamp(0.0, 1.0), 0.32 * light))).into_any_element());
    }
    if any { window.request_animation_frame(); }
    grounds.reverse();
    grounds.extend(boxes);
    grounds
}

/// The parts of a page before there is any: the place of each, in parts of the page.
const WIDE: [Area; 13] = [(0.06, 0.05, 0.10, 0.03), (0.70, 0.05, 0.06, 0.03), (0.79, 0.05, 0.06, 0.03), (0.88, 0.045, 0.07, 0.04), (0.06, 0.19, 0.44, 0.07), (0.06, 0.28, 0.36, 0.07), (0.06, 0.39, 0.30, 0.022), (0.06, 0.425, 0.26, 0.022), (0.06, 0.49, 0.12, 0.055),
    (0.56, 0.17, 0.38, 0.40), (0.06, 0.63, 0.28, 0.25), (0.36, 0.63, 0.28, 0.25), (0.66, 0.63, 0.28, 0.25)];
const TALL: [Area; 9] = [(0.07, 0.04, 0.26, 0.022), (0.83, 0.04, 0.10, 0.022), (0.07, 0.11, 0.74, 0.045), (0.07, 0.165, 0.52, 0.045), (0.07, 0.235, 0.66, 0.014), (0.07, 0.30, 0.86, 0.28), (0.07, 0.61, 0.41, 0.17), (0.52, 0.61, 0.41, 0.17), (0.07, 0.82, 0.86, 0.06)];
/// A page that is about to be drawn: the boxes of one, with a light that goes down them.
pub fn outline(words: String, wide: f32, high: f32, p: Paint, still: bool) -> AnyElement {
    let parts: &[Area] = if wide > high { &WIDE } else { &TALL };
    let turn = if still { 0.0 } else { crate::scenery::beat::turn(1.7) };
    let size = (wide * 0.03).min(12.0);
    div().absolute().inset_0().overflow_hidden().children(parts.iter().map(|(x, y, w, h)| {
        // The light passes by each one at its own moment.
        let near = if still { 0.35 } else { ((turn - (x * 0.35 + y * 0.65)) * std::f32::consts::TAU).cos().max(0.0).powi(2) };
        div().absolute().left(relative(*x)).top(relative(*y)).w(relative(*w)).h(relative(*h)).rounded(px(2.5)).border_1().border_color(dye(BLUE, 0.16 + 0.64 * near))
            .bg(linear_gradient(110.0, linear_color_stop(dye(SKY, 0.03 + 0.22 * near), 0.0), linear_color_stop(dye(BLUE, 0.02 + 0.05 * near), 1.0)))
    })).when(size >= 5.0, |d| d.child(div().absolute().left_0().right_0().bottom(px(size * 0.7)).flex().justify_center().text_size(px(size)).font_weight(FontWeight::MEDIUM).text_color(p.soft).child(words)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{COLS, Element, LATE, LIFE, MOST, ROWS, cover, dot, frame};
    use std::time::Instant;
    fn part(n: usize) -> Element { Element { n, tag: "p".into(), name: String::new(), x: 0.0, y: 0.0, w: 9.0, h: 9.0, d: 0, s: vec![] } }
    #[test]
    fn first_the_box_and_then_what_it_holds() {
        assert_eq!((cover(-0.5), cover(0.1), cover(1.0)), (1.0, 1.0, 0.0));
        assert_eq!((frame(-0.1), frame(1.0)), (0.0, 0.0));
        assert!(frame(0.12) > 0.99 && cover(0.4) < cover(0.2) && frame(0.8) < 0.6);
    }
    #[test]
    fn all_of_them_have_come_up_in_less_than_a_second() {
        let mut s = super::Studio::new("/nowhere".into(), None);
        s.born("a", (0..200).map(|n| (part(n), None)).collect());
        assert_eq!(s.births.len(), MOST);
        assert!((s.births[MOST - 1].at - Instant::now()).as_secs_f32() + LIFE < LATE + LIFE + 0.01);
        assert!(LATE + LIFE < 1.0);
        // One that goes on growing does not begin again.
        s.born("a", vec![(part(3), None)]);
        assert_eq!(s.births.iter().filter(|b| b.part.n == 3).count(), 1);
        assert!(s.newness("a", 0) > 0.9 && s.newness("a", 999) == 0.0);
    }
    #[test]
    fn the_light_of_the_dots_runs_and_some_are_always_off() {
        for turn in [0.0, 0.3, 0.7] {
            let on = (0..COLS).flat_map(|c| (0..ROWS).map(move |r| dot(c, r, turn))).filter(|v| *v > 0.04).count();
            assert!(on > 6 && on < COLS * ROWS, "{on}");
        }
    }
}
