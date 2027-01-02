//! The track of the effort, in the colours of Bruh: it fills from blue through violet and pink to amber as it climbs, with a weave of
//! points that closes as it goes, and the top levels come alive. At max it glows, at ultra a light sweeps along it, persistent keeps
//! its colours flowing. Its corners are those of the rows, so they follow the ones chosen in the settings.
use super::{catalog, since, touch};
use crate::feel::{Moving, mix, snappy};
use crate::look::Look;
use gpui::{prelude::*, *};
use std::{rc::Rc, time::Instant};

/// Those of the icon and of a calm Bruh, a little deeper so the white knob stands out.
const HEX: [u32; 5] = [0x5A9BFF, 0x7B78FB, 0xC574EC, 0xFF7BA6, 0xFFA65C];
thread_local!(static RAMP: std::cell::Cell<[u32; 5]> = const { std::cell::Cell::new(HEX) });
/// The track takes the colour of the background, and warms up from it as it climbs; with none, those of Bruh.
pub fn tinted(colour: Option<u32>) { RAMP.with(|r| r.set(colour.map_or(HEX, warming))); }
/// Five colours from this one: a little paler at rest, and round the wheel towards red as they climb, by the short way.
fn warming(colour: u32) -> [u32; 5] {
    let c = Hsla::from(rgb(colour));
    // From yellow back to red; from green and blue on, through violet.
    let turn = if c.h < 0.2 { -(c.h + 0.04).min(0.12) } else if c.h > 0.9 { 0.09 } else { ((1.0 - c.h) * 0.55).min(0.3) };
    std::array::from_fn(|i| {
        let t = i as f32 / 4.0;
        let c = Rgba::from(hsla((c.h + turn * t).rem_euclid(1.0), mix(c.s.max(0.45), (c.s + 0.2).clamp(0.6, 0.95), t), mix(c.l.clamp(0.5, 0.66) + 0.05, 0.62, t), 1.0));
        let part = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        part(c.r) << 16 | part(c.g) << 8 | part(c.b)
    })
}
fn ramp_of() -> [u32; 5] { RAMP.with(std::cell::Cell::get) }
/// How tall the track is, how wide its knob and the air around the knob.
pub const THICK: f32 = 28.0;
const KNOB: f32 = 17.0;
const RIM: f32 = 2.0;
/// From the end of the track to the middle of the knob at its first stop.
const END: f32 = KNOB / 2.0 + RIM;
/// A point of the weave, and when each one of a square of four by four lights.
const POINT: f32 = 2.0;
const ORDER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
/// Whether that point of the weave is lit, `part` of the way along the track: none at its start and one of each two at its end.
fn woven(column: usize, row: usize, part: f32) -> bool { (ORDER[row % 4 * 4 + column % 4] as f32) < (part * 9.5 - 1.0).clamp(0.0, 8.0) }

pub fn blend_hex(a: u32, b: u32, t: f64) -> u32 {
    let one = |shift: u32| { let (x, y) = ((a >> shift & 255) as f64, (b >> shift & 255) as f64); ((x + (y - x) * t).round() as u32) << shift };
    one(16) | one(8) | one(0)
}
/// The colour of the track at a point between 0 and 1.
pub fn blend(at: f64) -> u32 { let x = at.clamp(0.0, 1.0) * 4.0; let i = (x as usize).min(3); { let all = ramp_of(); blend_hex(all[i], all[i + 1], x - i as f64) } }
fn luminance(c: u32) -> f64 {
    let one = |shift: u32| { let v = (c >> shift & 255) as f64 / 255.0; if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    0.2126 * one(16) + 0.7152 * one(8) + 0.0722 * one(0)
}
/// The same one to write with: on a light menu, as much darker as it takes to be read.
pub fn ink_hex(at: f64, dark: bool) -> u32 {
    let base = blend(at);
    if dark { return base; }
    (0..=25).map(|i| blend_hex(base, 0, i as f64 * 0.04)).find(|c| 1.05 / (luminance(*c) + 0.05) >= 4.8).unwrap_or(0)
}
/// How alive the track is: 0 normally, 1 at max, 2 at ultra, 3 persistent.
pub fn fire(level: &str) -> u8 { match level { "max" => 1, "ultra" => 2, "persistent" => 3, _ => 0 } }
/// The stop under a point of a track this wide, with `stops` of them.
pub fn stop_at(x: f32, width: f32, stops: usize) -> usize {
    if stops < 2 || width <= 2.0 * END { return 0; }
    (((x - END) / (width - 2.0 * END)) * (stops - 1) as f32).round().clamp(0.0, (stops - 1) as f32) as usize
}
fn colour(hex: u32, alpha: f32) -> Hsla { Hsla::from(rgb(hex)).opacity(alpha) }

/// What the knob remembers between drawings.
pub struct Knob { pos: Moving, grow: Moving, dragging: bool, last: Option<usize>, born: Instant, fresh: bool, waiting: bool }
impl Default for Knob { fn default() -> Self { Knob { pos: Moving::new(0.5), grow: Moving::new(1.0), dragging: false, last: None, born: Instant::now(), fresh: true, waiting: false } } }

/// Paints a ramp of colours, each with its place in points from the left, in a box with round corners. Each pair is the whole box cut
/// to its piece, so the corners are of one box and follow the ones the user chose.
fn ramp(window: &mut Window, of: Bounds<Pixels>, round: f32, stops: &[(f32, Hsla)]) {
    let full = f32::from(of.size.width);
    for pair in stops.windows(2) {
        let ((a, from), (b, to)) = (pair[0], pair[1]);
        let (x0, x1) = (a.max(0.0), b.min(full));
        if x1 - x0 < 0.05 { continue; }
        // The colours at both ends of the piece, for a gradient that is of the whole box.
        let piece = Bounds::new(of.origin + point(px(x0), px(0.0)), size(px(x1 - x0), of.size.height));
        let at = |x: f32| crate::feel::tint(from, to, (x - a) / (b - a).max(0.01));
        window.with_content_mask(Some(ContentMask { bounds: piece, ..Default::default() }), |window| {
            window.paint_quad(fill(of, linear_gradient(90.0, linear_color_stop(at(x0), x0 / full), linear_color_stop(at(x1), x1 / full))).corner_radii(px(round)));
        });
    }
}

/// Who is told which stop was chosen.
pub type Pick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The track: `stop` is nothing while Bruh chooses, and the knob rests in the middle. `s` is the size of the card around.
pub fn track(knob: Entity<Knob>, stops: usize, stop: Option<usize>, level: String, pick: Pick, s: f32) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, cx| {
            let l = Look::of(cx);
            let (still, enabled) = (cx.reduce_motion(), stops > 1);
            let part = match stop { Some(at) if stops > 1 => at as f32 / (stops - 1) as f32, _ => 0.5 };
            let (pos, grow, t) = knob.update(cx, |k, _| {
                if still || std::mem::take(&mut k.fresh) { k.pos.jump(part) } else { k.pos.to(part, snappy(0.18)) }
                let grow = if k.dragging { 1.06 } else { 1.0 };
                if still { k.grow.jump(grow) } else { k.grow.to(grow, snappy(0.18)) }
                k.last = stop;
                (k.pos.value(), k.grow.value(), since(k.born))
            });
            let fire = if enabled && stop.is_some() { fire(&level) } else { 0 };
            let (left, width) = (f32::from(bounds.origin.x), f32::from(bounds.size.width));
            let mid = f32::from(bounds.center().y);
            let (thick, end, run) = (THICK * s, END * s, width - 2.0 * END * s);
            let round = f32::from(crate::look::corner::ROW) * s;
            let x = end + run * pos;
            let whole = Bounds::new(point(px(left), px(mid - thick / 2.0)), size(px(width), px(thick)));
            window.paint_quad(fill(whole, l.ink.opacity(0.08)).corner_radii(px(round)));
            if stop.is_some() && enabled {
                let full = x + end;
                let part_of = Bounds::new(whole.origin, size(px(full), px(thick)));
                if fire > 0 { window.paint_drop_shadows(part_of, Corners::all(px(round)), &[BoxShadow { color: colour(blend(part as f64), 0.5), offset: point(px(0.0), px(0.0)), blur_radius: px(4.0 * s), spread_radius: px(0.0), inset: false }]); }
                if fire == 3 {
                    // Persistent: the warm end flows without end.
                    let shift = if still { 0.0 } else { (t % 2.4) / 2.4 };
                    let embers = [4usize, 3, 2, 3, 4, 3, 2, 3, 4];
                    let all: Vec<_> = embers.iter().enumerate().map(|(i, c)| ((-shift + i as f32 * 0.25) * width, colour(ramp_of()[*c], 1.0))).collect();
                    ramp(window, part_of, round, &all);
                } else {
                    // The ramp runs along the whole track, past the end of the fill.
                    let all: Vec<_> = ramp_of().iter().enumerate().map(|(i, c)| (i as f32 * 0.25 * width, colour(*c, 1.0))).collect();
                    ramp(window, part_of, round, &all);
                }
                // The weave, closer the further it goes, up to the knob.
                let (step, light) = (POINT * s, white().opacity(0.42));
                let (columns, rows) = (((x - KNOB * s / 2.0 - RIM * s) / step).max(0.0) as usize, (thick / step) as usize);
                for column in 0..columns {
                    let along = column as f32 * step / width;
                    for row in 0..rows {
                        if woven(column, row, along) { window.paint_quad(fill(Bounds::new(whole.origin + point(px(column as f32 * step), px(row as f32 * step)), size(px(step), px(step))), light)); }
                    }
                }
                if fire == 2 && !still {
                    // Ultra: a light sweeps along it.
                    let (band, at) = (44.0 * s, -44.0 * s + (x + 44.0 * s) * ((t % 1.6) / 1.6));
                    ramp(window, part_of, round, &[(at, white().opacity(0.0)), (at + band / 2.0, white().opacity(0.55)), (at + band, white().opacity(0.0))]);
                }
            }
            // A line for each level that is left.
            if stops > 1 {
                for i in 0..stops {
                    let at = end + run * i as f32 / (stops - 1) as f32;
                    if (at - x).abs() < KNOB * s / 2.0 + 2.0 || enabled && stop.is_some() && at < x { continue; }
                    window.paint_quad(fill(Bounds::new(point(px(left + at - 0.5), px(mid - 4.0 * s)), size(px(1.0), px(8.0 * s))), l.ink.opacity(0.26)));
                }
            }
            let center = point(px(left + x), px(mid));
            let boxed = |w: f32, h: f32| Bounds::new(center - point(px(w / 2.0), px(h / 2.0)), size(px(w), px(h)));
            let (wide, tall) = (KNOB * s * grow, (THICK - 2.0 * RIM) * s);
            window.paint_drop_shadows(boxed(wide, tall), Corners::all(px(round - RIM * s)), &[crate::look::shadow(0.25, 1.5, 0.5)]);
            window.paint_quad(fill(boxed(wide, tall), white()).corner_radii(px(round - RIM * s)));
            if fire > 0 {
                // Inside the knob at the top levels: a line of colour that breathes.
                let beat = if still { 0.5 } else { ((t as f64 * [2.2, 3.2, 4.2][fire as usize - 1]).sin() as f32 + 1.0) / 2.0 };
                let (w, h) = (3.0 * s, (7.0 + fire as f32 + 3.0 * beat) * s);
                window.paint_quad(fill(boxed(w, h), colour(blend(part as f64), mix(0.65, 1.0, beat))).corner_radii(px(w / 2.0)));
            }
            let moving = { let k = knob.read(cx); k.pos.moving() || k.grow.moving() };
            if moving { window.request_animation_frame(); }
            // What lives on for ever goes at a slow pace, and only while it is drawn.
            else if fire >= 1 && !still && !knob.read(cx).waiting {
                knob.update(cx, |k, _| k.waiting = true);
                let (knob, timer) = (knob.clone(), cx.background_executor().timer(std::time::Duration::from_millis(33)));
                cx.spawn(async move |cx| { timer.await; let _ = cx.update_entity(&knob, |k, cx| { k.waiting = false; cx.notify(); }); }).detach();
            }
            if enabled { window.set_cursor_style(CursorStyle::PointingHand, &hitbox); }
            let choose = { let (knob, pick) = (knob.clone(), pick.clone()); move |at: Pixels, window: &mut Window, cx: &mut App| {
                let next = stop_at(f32::from(at) - left, width, stops);
                if knob.read(cx).last == Some(next) { return; }
                knob.update(cx, |k, _| k.last = Some(next));
                touch::click();
                pick(next, window, cx);
            } };
            let (down, hit, pressed) = (choose.clone(), hitbox.clone(), knob.clone());
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || e.button != MouseButton::Left || !enabled || !hit.is_hovered(window) { return; }
                pressed.update(cx, |k, cx| { k.dragging = true; cx.notify(); });
                down(e.position.x, window, cx);
                cx.stop_propagation();
            });
            let (moved, dragged) = (choose.clone(), knob.clone());
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && dragged.read(cx).dragging {
                    if e.pressed_button == Some(MouseButton::Left) { moved(e.position.x, window, cx); } else { dragged.update(cx, |k, cx| { k.dragging = false; cx.notify(); }); }
                }
            });
            let up = knob.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| if phase == DispatchPhase::Capture && up.read(cx).dragging { up.update(cx, |k, cx| { k.dragging = false; cx.notify(); }); });
        },
    ).w_full().h(px(THICK * s))
}

/// «Esfuerzo», whose it is, the level in its colour and the track under them.
pub fn slider(knob: Entity<Knob>, model: String, levels: Vec<String>, effort: String, pick: impl Fn(String, &mut Window, &mut App) + 'static, s: f32, cx: &App) -> Div {
    let l = Look::of(cx);
    let z = move |v: f32| px(v * s);
    let fixed = levels.len() < 2;
    let stop = (!fixed).then(|| levels.iter().position(|x| *x == effort).unwrap_or(0));
    let level = stop.map(|i| levels[i].clone()).unwrap_or_default();
    let part = match stop { Some(i) => i as f64 / (levels.len() - 1) as f64, None => 0.0 };
    let words = if fixed { t!("Lo elige Bruh").to_owned() } else { catalog::label(&level).to_owned() };
    let ink = if stop.is_none() { l.soft } else { colour(ink_hex(part, l.paper.l < 0.5), 1.0) };
    let all = levels.clone();
    let pick: Pick = Rc::new(move |i, window, cx| if let Some(next) = all.get(i) { pick(next.clone(), window, cx) });
    div().flex().flex_col().gap(z(6.0)).px(z(6.0)).pt(z(3.0)).pb(z(5.0))
        .child(div().flex().items_center().gap(z(4.0)).px(z(2.0)).h(z(16.0))
            .child(div().flex_none().text_size(z(12.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Esfuerzo")))
            .child(div().min_w_0().truncate().text_size(z(11.0)).text_color(l.soft).child(model))
            .child(div().flex_1().min_w(z(6.0)))
            .child(div().flex_none().text_size(z(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(ink).child(crate::finish::morph("effort-words", words, 0.18))))
        .child(track(knob, levels.len(), stop, level, pick, s))
}

#[cfg(test)]
mod tests {
    use super::{blend, fire, ink_hex, stop_at, woven};
    #[test]
    fn colours_run_from_blue_to_amber() {
        assert_eq!((blend(0.0), blend(0.5), blend(1.0)), (0x5A9BFF, 0xC574EC, 0xFFA65C));
        assert_eq!(ink_hex(0.3, true), blend(0.3));
        // On white the words are darker.
        assert!(ink_hex(1.0, false) < blend(1.0));
    }
    #[test]
    fn the_weave_closes_as_it_climbs() {
        let lit = |part| (0..16).filter(|i| woven(i % 4, i / 4, part)).count();
        assert_eq!((lit(0.0), lit(1.0)), (0, 8));
        assert!((1..20).all(|i| lit(i as f32 / 20.0) <= lit((i + 1) as f32 / 20.0)));
    }
    #[test]
    fn the_stop_under_the_finger_and_the_ends() {
        assert_eq!((stop_at(-40.0, 222.0, 5), stop_at(11.0, 222.0, 5), stop_at(61.0, 222.0, 5), stop_at(900.0, 222.0, 5)), (0, 0, 1, 4));
        assert_eq!(stop_at(100.0, 222.0, 1), 0);
        assert_eq!((fire("high"), fire("max"), fire("ultra"), fire("persistent")), (0, 1, 2, 3));
    }
}
