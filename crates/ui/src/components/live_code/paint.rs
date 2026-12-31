//! How a scene is painted, line by line and by hand: with an element for each one, all of its column would be laid out again as it moves.
use super::{HIGH, LINE, Scene, Tones, diff::Kind, reel::{ANCHOR, Reel, Time, smooth}};
use crate::{motion::mix, theme::Look};
use bruh_code::Tone;
use gpui::*;
use std::sync::Arc;

pub const ROUND: f32 = 12.0;
/// Narrower than this the letters are smaller.
const NARROW: f32 = 520.0;
/// How far over what is not written yet the pen shines.
const TRAIL: f32 = 64.0;
pub struct Inks { pub look: Look, pub light: Hsla, pub tones: Tones, pub font: SharedString, /** What is over it inside the same frame. */ pub roof: f32 }

/// How far from the side the sheet begins at this height, for its corners are round and a clip is not.
fn corner(y: f32) -> f32 { let up = ROUND - y.min(HIGH - y).clamp(0.0, ROUND); ROUND - (ROUND * ROUND - up * up).max(0.0).sqrt() }
fn at(b: &Bounds<Pixels>, x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> { Bounds::new(b.origin + point(px(x), px(y)), size(px(w), px(h))) }

/// How many points each slice of the wave takes.
const SLICE: f32 = 3.0;
/// The light of what is being read: a wave of colour with no edge, that fades on both sides and leaves its trail behind. `down` is where
/// it is, from the top; `speed` from −1, up, to 1; `long` how far its trail reaches and `high` how tall its waves are.
#[allow(clippy::too_many_arguments)]
pub fn band(b: Bounds<Pixels>, down: f32, speed: f32, strong: f32, time: f32, (long, high): (f32, f32), colour: Hsla, window: &mut Window) {
    let (w, short, clear) = (f32::from(b.size.width), long * 0.3, colour.opacity(0.0));
    // The trail is as long as the light is fast: where it turns it has none, so it never jumps from one side to the other.
    let (above, below) = (short + (long - short) * speed.max(0.0), short + (long - short) * (-speed).max(0.0));
    window.with_content_mask(Some(ContentMask { bounds: b }), |window| for n in 0..(w / SLICE).ceil() as usize {
        let x = n as f32 * SLICE;
        let u = x / w;
        let y = down + high * ((u * 5.2 + time * 1.5).sin() + 0.55 * (u * 9.1 - time * 1.1).sin());
        // It is not the same all along, as light through water.
        let peak = colour.opacity(strong * (0.2 + 0.05 * (u * 6.3 - time * 0.9).sin()));
        window.paint_quad(fill(at(&b, x, y - above, SLICE.min(w - x), above), linear_gradient(180.0, linear_color_stop(clear, 0.0), linear_color_stop(peak, 1.0))));
        window.paint_quad(fill(at(&b, x, y, SLICE.min(w - x), below), linear_gradient(180.0, linear_color_stop(peak, 0.0), linear_color_stop(clear, 1.0))));
    });
}

impl Scene {
    pub(super) fn draw(&mut self, b: Bounds<Pixels>, inks: &Inks, window: &mut Window, cx: &mut App) {
        let (w, t, l, dark) = (f32::from(b.size.width), self.time, inks.look, inks.look.paper.l < 0.5);
        for reel in &mut self.leaving { reel.draw(b, w, &t, self.language, inks, window, cx); }
        let beside = self.reel.as_mut().map_or(0.0, |r| r.draw(b, w, &t, self.language, inks, window, cx));
        // A long line leaves under the edge, and the light goes over it.
        let edge = at(&b, w - 34.0, 0.0, 34.0, HIGH);
        window.paint_quad(quad(edge, Corners { top_left: px(0.0), top_right: px(ROUND), bottom_right: px(ROUND), bottom_left: px(0.0) }, linear_gradient(90.0, linear_color_stop(l.sheet.opacity(0.0), 0.0), linear_color_stop(l.sheet, 1.0)), px(0.0), transparent_black(), BorderStyle::default()));
        if let Some(reel) = &self.reel {
            let strong = reel.light.v(&t) * reel.come.v(&t);
            if strong > 0.01 {
                if t.still { window.paint_quad(fill(b, inks.light.opacity(0.07 * strong)).corner_radii(px(ROUND))); }
                else {
                    let down = mix(0.0, HIGH * ANCHOR, smooth((t.now - reel.born) / 0.55)) + (t.now * 1.3).sin() * 3.0;
                    band(b, down, (reel.pace / 20.0).clamp(-1.0, 1.0), strong * if dark { 1.35 } else { 1.05 }, t.now, ((HIGH * 0.42).clamp(60.0, 240.0), (HIGH * 0.022).clamp(5.0, 16.0)), inks.light, window);
                }
            }
        }
        // While it opens, its foot is the one of what is seen of it.
        let seen = b.intersect(&window.content_mask().bounds);
        window.paint_quad(quad(Bounds::new(b.origin - point(px(0.0), px(inks.roof)), size(b.size.width, seen.bottom() - b.origin.y + px(inks.roof))), px(ROUND), transparent_black(), px(1.0), l.line, BorderStyle::default()));
        if let Some(reel) = &mut self.reel && beside != reel.beside { reel.beside = beside; self.time.until = self.time.until.max(t.now + 0.02); }
    }
}
impl Reel {
    /// How far past its room the pen is.
    #[allow(clippy::too_many_arguments)]
    fn draw(&mut self, b: Bounds<Pixels>, w: f32, t: &Time, language: &str, inks: &Inks, window: &mut Window, cx: &mut App) -> f32 {
        let l = inks.look;
        let (letters, digits, left) = if w <= NARROW { (11.0, 9.5, 38.0) } else { (12.0, 10.5, 48.0) };
        let (come, gone, dim, dip) = (self.come.v(t), self.gone.v(t), self.dim.v(t), self.dip.v(t));
        let all = come * (1.0 - gone);
        if all < 0.005 { return 0.0; }
        let shift = (1.0 - come) * 26.0 - gone * 22.0;
        let base = HIGH * ANCHOR - self.y.x;
        let here = self.reads().then_some(HIGH * ANCHOR);
        let light = if l.paper.l < 0.5 { 0.2 } else { 0.13 };
        let font = |weight| Font { weight, ..font(inks.font.clone()) };
        let run = |len: usize, color: Hsla| TextRun { len, font: font(FontWeight::NORMAL), color, background_color: None, underline: None, strikethrough: None };
        let room = ContentMask { bounds: at(&b, left, 0.0, w - left, HIGH) };
        let mut beside = 0.0;
        // Only the ones in sight, and some more for the ones on their way to their place.
        let first = self.rows.partition_point(|r| r.top + base < -20.0 * LINE);
        let (pen, scroll) = (self.pen, self.x.x);
        for (n, r) in self.rows.iter_mut().enumerate().skip(first) {
            if r.top + base > HIGH + 20.0 * LINE { break; }
            let (y, h) = (r.top + r.off.v(t) + base, r.high.v(t));
            if y < -LINE || y > HIGH || h < 0.02 { continue; }
            let mid = y + LINE * h / 2.0;
            // What was read stays clearer than what is still to be; under the light, whole.
            let read = here.map_or(1.0, |here| { let away = (mid - here) / LINE; if away < 0.0 { mix(1.0, 0.6, (-away / 3.0).min(1.0)) } else { mix(1.0, 0.44, (away / 1.6).min(1.0)) } });
            let zone = r.kind != Kind::Same || r.mark.to > 0.0;
            let rim = (mid / (LINE * 1.5)).clamp(0.0, 1.0) * ((HIGH - mid) / (LINE * 1.5)).clamp(0.0, 1.0);
            let seen = mix(read, if zone { 1.0 } else { 0.5 }, dim) * mix(rim, 1.0, if zone { dim * 0.7 } else { 0.0 }) * h * dip * all;
            if seen < 0.005 { continue; }
            let (colour, tint) = (if r.bad { l.bad } else { l.good }, r.tint.v(t));
            let mark = r.mark.v(t) * (1.0 - tint);
            let y = y + shift;
            let tall = LINE * h;
            // Its ground and its side, inside the corners.
            let ground = if tint > 0.01 { Some(colour.opacity(0.13 * tint)) } else if mark > 0.01 { Some(inks.light.opacity(light * mark)) } else { None };
            let inset = corner(y.max(0.0)).max(corner((y + tall).min(HIGH)));
            if let Some(ground) = ground { window.paint_quad(fill(at(&b, inset, y, w - inset * 2.0, tall), ground.opacity(seen))); }
            let side = r.side.v(t).max(mark * 0.8);
            if side > 0.01 { window.paint_quad(fill(at(&b, inset, y, 3.0, tall), if mark > 0.01 { inks.light } else { colour }.opacity(0.85 * side * seen))); }
            let clip = ContentMask { bounds: at(&b, 0.0, y, w, tall) };
            window.with_content_mask(Some(clip), |window| {
                if self.numbered {
                    let number: SharedString = r.number.to_string().into();
                    let line = window.text_system().shape_line(number.clone(), px(digits), &[run(number.len(), l.faint.opacity(seen))], None);
                    let _ = line.paint(b.origin + point(px(left - 12.0) - line.width, px(y)), px(LINE), TextAlign::Left, None, window, cx);
                }
                let tones = r.tones.get_or_insert_with(|| Arc::new(bruh_code::ink(&r.text, language, 4_000))).clone();
                let mut runs: Vec<TextRun> = vec![];
                let mut from = 0;
                let ink = |tone: Option<Tone>| tone.map_or(l.ink, |tone| (inks.tones)(tone, cx)).opacity(seen);
                for (range, tone) in tones.iter() {
                    if range.start > from { runs.push(run(range.start - from, ink(None))); }
                    runs.push(run(range.len(), ink(Some(*tone))));
                    from = range.end;
                }
                if r.text.len() > from { runs.push(run(r.text.len() - from, ink(None))); }
                let line = window.text_system().shape_line(r.text.clone(), px(letters), &runs, None);
                let x = left - scroll;
                window.with_content_mask(Some(room.clone()), |window| {
                    if let Some(span) = r.span.as_ref().filter(|s| tint > 0.01 && s.end <= r.text.len()) {
                        let (a, z) = (f32::from(line.x_for_index(span.start)), f32::from(line.x_for_index(span.end)));
                        window.paint_quad(fill(at(&b, x + a, y + 1.5, z - a, LINE - 3.0), colour.opacity(0.2 * tint * seen)).corner_radii(px(2.0)));
                    }
                    let _ = line.paint(b.origin + point(px(x), px(y)), px(LINE), TextAlign::Left, None, window, cx);
                });
                if let Some((_, col)) = pen.filter(|p| p.0 == n) {
                    let col = f32::from(line.x_for_index(col.min(r.text.len())));
                    beside = col - (w - left - 70.0);
                    if !t.still {
                        let (long, glow) = (col.clamp(2.0, TRAIL), self.tail.v(t));
                        let right = x + col + 1.0;
                        window.with_content_mask(Some(room.clone()), |window| if glow > 0.01 { window.paint_quad(fill(at(&b, right - long, y + 1.0, long, LINE - 2.0), linear_gradient(90.0, linear_color_stop(inks.light.opacity(0.0), 0.0), linear_color_stop(inks.light.opacity(glow * all), 1.0))).corner_radii(px(3.0))); });
                        window.paint_quad(fill(at(&b, right - 2.0, y + 2.0, 2.0, LINE - 4.0), inks.light.opacity(all)).corner_radii(px(1.0)));
                    }
                }
            });
        }
        beside
    }
}
