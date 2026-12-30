//! One bar for all the subagents of a task. What is done is solid; what is under way, dots in the order of Bayer, dense beside it and
//! loose further on, that only move while somebody works. How much is left is not known, and the bar does not say it: it says how many
//! have ended. At the other end stand the ones that ask to be looked at.
use crate::{look::*, pane::spark, scenery::{beat, dither::bayer}};
use gpui::{prelude::*, *};
use std::{cell::RefCell, rc::Rc, sync::Arc, time::Instant};

/// How one of them goes, in the order of the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Done, Works, Stuck, Failed, Stopped }
pub const KINDS: [Kind; 5] = [Kind::Done, Kind::Works, Kind::Stuck, Kind::Failed, Kind::Stopped];
/// How many there are of each.
pub type Tally = [usize; 5];
pub fn tally(all: impl Iterator<Item = Kind>) -> Tally { let mut n = [0; 5]; for k in all { n[k as usize] += 1; } n }

type Parts = [f32; 5];
fn parts(n: Tally) -> Parts { let all = n.iter().sum::<usize>().max(1) as f32; n.map(|n| n as f32 / all) }

/// Straight colours, red first.
#[derive(Clone, Copy, PartialEq)]
struct Inks { wash: [u8; 4], done: [u8; 4], soft: [u8; 4], bad: [u8; 4] }
fn inks(cx: &App) -> Inks {
    let l = Look::of(cx);
    let of = |c: Hsla| { let c = Rgba::from(c); [c.r, c.g, c.b, c.a].map(|v| (v * 255.0).round() as u8) };
    let dark = super::avatar::dark(cx);
    Inks { wash: of(l.ink.opacity(0.11)), done: of(green(dark)), soft: of(l.soft), bad: of(orange(dark)) }
}
pub fn green(dark: bool) -> Hsla { rgb(if dark { 0x30d158 } else { 0x34c759 }).into() }
pub fn orange(dark: bool) -> Hsla { rgb(if dark { 0xff9f0a } else { 0xff9500 }).into() }

/// The bar in pixels, BGRA. `d` are the pixels of a point and `t`, its seconds; without them it is still.
fn weave(w: usize, h: usize, d: f32, v: Parts, t: Option<f32>, k: Inks) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    let mut put = |x: usize, y: usize, c: [u8; 4], a: f32| if x < w && y < h {
        let at = (y * w + x) * 4;
        out[at..at + 4].copy_from_slice(&[c[2], c[1], c[0], (c[3] as f32 * a).round() as u8]);
    };
    for y in 0..h { for x in 0..w { put(x, y, k.wash, 1.0); } }
    let wide = w as f32;
    let whole = v[0] > 0.999;
    let done = if whole { w } else { (v[0] * wide).round() as usize };
    for y in 0..h { for x in 0..done { put(x, y, k.done, 1.0); } }
    let (cell, dot) = ((2.0 * d).round().max(2.0) as usize, (1.5 * d).round().max(1.0) as usize);
    let end = (v[0] + v[1]) * wide;
    if v[1] > 0.002 {
        let from = done as f32;
        let mut i = done / cell;
        while ((i * cell) as f32) < end {
            let x = i * cell;
            let u = ((x as f32 - from) / (end - from).max(1.0)).clamp(0.0, 1.0);
            let swell = t.map_or(0.0, |t| 0.2 * (x as f32 / d / 9.0 + t * 3.1).sin() * (1.0 - u * 0.5));
            let full = 0.98 * (1.0 - u).powf(1.25) + 0.07 + swell * (1.0 - (1.0 - u).powi(8));
            if x + 1 >= done { for j in 0..h.div_ceil(cell) { if full > bayer(i, j) { for a in 0..dot { for b in 0..dot { put(x + a, j * cell + b, k.done, 1.0); } } } } }
            i += 1;
        }
    }
    // Lines for who does not move, and an empty box for who could not or was stopped.
    let (mut from, gap) = (v[0] + v[1], 2.0 * d);
    for (n, part) in v.into_iter().enumerate().skip(2) {
        if part > 0.002 {
            let a = (from * wide + if from > 0.001 { gap } else { 0.0 }).round() as usize;
            let b = (((from + part) * wide).round() as usize).min(w);
            for y in 0..h { for x in a.saturating_sub(gap as usize)..b { put(x, y, [0; 4], 0.0); } }
            if n == Kind::Stuck as usize {
                let (step, line) = ((4.0 * d).round().max(2.0) as usize, dot);
                for x in (a..b).step_by(step) { for e in 0..line { if x + e < b { for y in 0..h { put(x + e, y, k.soft, 1.0); } } } }
            } else if b > a {
                let (g, c) = (1.5 * d, if n == Kind::Failed as usize { k.bad } else { k.soft });
                let (hw, hh) = ((b - a) as f32 / 2.0, h as f32 / 2.0);
                let r = hh.min(hw);
                for y in 0..h { for x in a..b {
                    let (qx, qy) = (((x - a) as f32 + 0.5 - hw).abs() - hw + r, (y as f32 + 0.5 - hh).abs() - hh + r);
                    let edge = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
                    let a = (0.5 - edge).clamp(0.0, 1.0) * (0.5 + edge + g).clamp(0.0, 1.0);
                    if a > 0.0 { put(x, y, c, a); }
                } }
            }
        }
        from += part;
    }
    out
}

#[derive(Default)]
struct Loom { now: Option<Parts>, last: Option<Instant>, made: Option<((usize, usize, [u32; 5], u32, Inks), Arc<RenderImage>)> }
impl Loom {
    /// Goes towards `to`. `true` once it is there.
    fn go(&mut self, to: Parts, still: bool) -> (Parts, bool) {
        let dt = self.last.replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32().min(0.1));
        let k = 1.0 - (-dt * 7.0).exp();
        let mut now = self.now.filter(|_| !still).unwrap_or(to);
        for (v, to) in now.iter_mut().zip(to) { *v += (to - *v) * k; }
        let there = now.iter().zip(to).all(|(v, to)| (v - to).abs() < 0.002);
        if there { now = to; }
        self.now = Some(now);
        (now, there)
    }
}

/// The bar, as wide as what holds it.
pub fn bar(id: impl Into<ElementId>, tall: f32, n: Tally, window: &mut Window, cx: &mut App) -> AnyElement {
    let kept = window.use_keyed_state(id, cx, |_, _| Rc::new(RefCell::new(Loom::default()))).read(cx).clone();
    div().w_full().h(px(tall)).child(canvas(|_, _, _| {}, move |b, _, window, cx| {
        let kept = kept.clone();
        spark::paint(b, window, cx, move |b, window, cx| {
            let (still, d) = (cx.reduce_motion(), window.scale_factor());
            let works = n[Kind::Works as usize] > 0;
            let mut loom = kept.borrow_mut();
            let (v, there) = loom.go(parts(n), still);
            let (w, h) = ((f32::from(b.size.width) * d).round() as usize, (f32::from(b.size.height) * d).round() as usize);
            if w == 0 || h == 0 { return; }
            let t = (works && !still).then(|| (beat::clock() % 3600.0) as f32);
            let key = (w, h, v.map(f32::to_bits), t.map_or(u32::MAX, f32::to_bits), inks(cx));
            let image = match &loom.made {
                Some((k, image)) if *k == key => image.clone(),
                _ => {
                    let Some(made) = image::RgbaImage::from_raw(w as u32, h as u32, weave(w, h, d, v, t, key.4)) else { return };
                    let image = Arc::new(RenderImage::new(vec![image::Frame::new(made)]));
                    if let Some((_, old)) = loom.made.replace((key, image.clone())) { let _ = window.drop_image(old); }
                    image
                }
            };
            let _ = window.paint_image(b, b, Corners::all(b.size.height / 2.0), image, 0, false);
            if !still && (works || !there) { beat::pace(24, window, cx); } else { loom.last = None; }
        });
    }).size_full()).into_any_element()
}

/// A little of its part of the bar, beside its words.
pub fn sample(kind: Kind, cx: &App) -> AnyElement {
    let (l, dark) = (Look::of(cx), super::avatar::dark(cx));
    let place = div().w(px(14.0)).h(px(7.0)).flex_none();
    match kind {
        Kind::Done => place.rounded_full().bg(green(dark)).into_any_element(),
        Kind::Failed | Kind::Stopped => place.rounded_full().border(px(1.5)).border_color(if kind == Kind::Failed { orange(dark) } else { l.soft }).into_any_element(),
        _ => place.child(canvas(|_, _, _| {}, move |b, _, window, _| if kind == Kind::Works {
            for x in 0..4 { for y in 0..2 { window.paint_quad(fill(Bounds::new(b.origin + point(px(x as f32 * 3.5 + 0.75), px(y as f32 * 3.5 + 0.75)), size(px(2.0), px(2.0))), green(dark)).corner_radii(px(1.0))); } }
        } else {
            for x in 0..4 { window.paint_quad(fill(Bounds::new(b.origin + point(px(x as f32 * 4.0), px(0.0)), size(px(1.5), b.size.height)), l.soft)); }
        }).size_full()).into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Inks, parts, weave};
    const K: Inks = Inks { wash: [0, 0, 0, 28], done: [52, 199, 89, 255], soft: [86, 86, 86, 255], bad: [255, 149, 0, 255] };
    fn green(p: &[u8]) -> usize { p.chunks_exact(4).filter(|p| p[1] == 199).count() }
    #[test]
    fn it_says_how_many_are_done_and_moves_only_with_work() {
        let (w, h) = (400, 16);
        let of = |n, t| weave(w, h, 2.0, parts(n), t, K);
        assert_eq!(green(&of([4, 0, 0, 0, 0], None)), w * h);
        assert_eq!(green(&of([0, 0, 0, 2, 2], None)), 0);
        // Two of four: the first half is solid and the other one has loose dots, fewer the further.
        let half = of([2, 2, 0, 0, 0], Some(0.0));
        let column = |x: usize| (0..h).filter(|y| half[(y * w + x) * 4 + 1] == 199).count();
        assert!((0..200).all(|x| column(x) == h));
        let band = |from: usize| (from..from + 40).map(column).sum::<usize>();
        assert!(band(204) > band(300) && band(300) > band(358));
        assert_ne!(of([2, 2, 0, 0, 0], Some(0.0)), of([2, 2, 0, 0, 0], Some(0.7)));
        // Who failed is an empty box at the end, apart from the rest.
        let failed = of([3, 0, 0, 1, 0], None);
        assert_eq!(&failed[(8 * w + 302) * 4..][..4], &[0; 4]);
        assert_eq!(failed[(8 * w + 398) * 4 + 2], 255);
    }
}
