//! Words that take the place of others: what leaves goes up out of focus, what comes rises into its place, and the room they take
//! goes from one to the other.
use super::{loops, sights::{Face, print}};
use crate::{feel::{Moving, curve, ease_in, ease_out}, look::*};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc, time::Instant};

/// The one movement of the work: rows, pictures, heights and words share it. It leaves at once and takes its time to arrive.
pub(crate) fn rise(t: f32) -> f32 { curve(0.22, 1.0, 0.36, 1.0)(t) }
/// How far words come from and go to, and how much out of focus: the copies of `loops` spread half of what a real blur does.
const FAR: f32 = 9.0;
const HAZE: f32 = 2.6;
/// What is left at each side for letters out of focus, which are not cut.
const AIR: f32 = 5.0;
const TALL: f32 = 28.0;

/// What goes before the words, in a row that says what somebody else is doing.
#[derive(Clone)]
pub(crate) enum Sign { Icon(&'static str), Picture(String) }
/// How large a picture is there.
pub(crate) const MINI: (f32, f32) = (22.0, 15.0);
impl Sign { fn wide(&self) -> f32 { match self { Sign::Icon(_) => 14.0, Sign::Picture(_) => MINI.0 } } }

#[derive(Clone)]
struct Said { mark: SharedString, sign: Option<Sign>, words: Vec<(SharedString, Option<Hsla>)>, wide: f32, at: Option<Instant> }
struct Kept { now: Said, old: Option<Said>, wide: Moving }

/// `mark` says what it is about: the same one with other words, as a count that goes up, only changes them.
pub(crate) fn swap(id: impl Into<SharedString>, mark: impl Into<SharedString>, words: Vec<(String, Option<Hsla>)>) -> Swap {
    Swap { id: id.into(), mark: mark.into(), sign: None, at: None, words: words.into_iter().map(|(w, c)| (w.into(), c)).collect(), size: 13.0, weight: FontWeight::NORMAL, shine: false, gives: false, comes: false, from: None, stays: 0.0, air: 0.0, haze: 0.0 }
}
#[derive(IntoElement)]
pub(crate) struct Swap { id: SharedString, mark: SharedString, sign: Option<Sign>, /** Where its sign is in the window. */ at: Option<Rc<Cell<Point<Pixels>>>>, words: Vec<(SharedString, Option<Hsla>)>, size: f32, weight: FontWeight, shine: bool, gives: bool, comes: bool, from: Option<(SharedString, Option<Hsla>)>, stays: f32, air: f32, haze: f32 }
impl Swap {
    /// With a sign before it, that says where it is.
    pub(crate) fn signed(mut self, sign: Option<Sign>, at: Rc<Cell<Point<Pixels>>>) -> Swap { (self.sign, self.at) = (sign, Some(at)); self }
    pub(crate) fn sized(mut self, size: f32, weight: FontWeight) -> Swap { (self.size, self.weight) = (size, weight); self }
    pub(crate) fn shining(mut self, on: bool) -> Swap { self.shine = on; self }
    /// It gives way when there is no room, and fades at its end.
    pub(crate) fn gives(mut self) -> Swap { self.gives = true; self }
    /// The first words it has come in too, instead of being there.
    pub(crate) fn comes(mut self, on: bool) -> Swap { self.comes = on; self }
    /// What was in its place before it was drawn.
    pub(crate) fn after(mut self, was: Option<(SharedString, Option<Hsla>)>) -> Swap { self.from = was; self }
    /// The least that words stay, so that what goes by in a blink is not a flicker.
    pub(crate) fn stays(mut self, seconds: f32) -> Swap { self.stays = seconds; self }
    /// The gap of its row before it, that goes with it when it has nothing to say.
    pub(crate) fn air(mut self, gap: f32) -> Swap { self.air = gap; self }
    pub(crate) fn haze(mut self, points: f32) -> Swap { self.haze = points; self }
}
impl RenderOnce for Swap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (still, now) = (cx.reduce_motion(), Instant::now());
        let (size, font) = (self.size, Font { weight: self.weight, ..window.text_style().font() });
        let measure = |words: &[(SharedString, Option<Hsla>)], window: &mut Window| words.iter().filter(|w| !w.0.is_empty()).enumerate().map(|(n, (w, color))| {
            let run = TextRun { len: w.len(), font: font.clone(), color: color.unwrap_or(black()), background_color: None, underline: None, strikethrough: None };
            f32::from(window.text_system().shape_line(w.clone(), px(size), &[run], None).width).ceil() + if n > 0 { 6.0 } else { 0.0 }
        }).sum::<f32>();
        let wide = measure(&self.words, window) + self.sign.as_ref().map_or(0.0, |s| s.wide() + 6.0);
        let fresh = Said { mark: self.mark, sign: self.sign, words: self.words, wide, at: None };
        let was = self.from.map(|w| { let words = vec![w]; let wide = measure(&words, window); Said { mark: "".into(), sign: None, words, wide, at: Some(now) } });
        let (first, comes) = (fresh.clone(), self.comes);
        let kept = window.use_keyed_state(ElementId::Name(self.id), cx, move |_, _| Kept {
            wide: Moving::new(was.as_ref().map_or(first.wide, |w| w.wide)), now: Said { at: (comes || was.is_some()).then_some(now), ..first }, old: was,
        });
        let stays = self.stays;
        let (new, old, room, moving) = kept.update(cx, |k, _| {
            let mut waits = false;
            if k.now.mark == fresh.mark { (k.now.words, k.now.wide) = (fresh.words, fresh.wide); }
            else if !still && k.now.at.is_some_and(|at| (now - at).as_secs_f32() < stays) { waits = true; }
            else { let old = std::mem::replace(&mut k.now, Said { at: Some(now), ..fresh }); k.old = Some(Said { at: Some(now), ..old }); }
            if still { k.old = None; k.now.at = None; k.wide.jump(k.now.wide); } else { k.wide.ease(k.now.wide, 0.34, rise); }
            if k.old.as_ref().is_some_and(|o| o.at.is_none_or(|at| (now - at).as_secs_f32() > 0.24)) { k.old = None; }
            (k.now.clone(), k.old.clone(), k.wide.value(), waits || k.old.is_some() || k.wide.moving() || k.now.at.is_some_and(|at| (now - at).as_secs_f32() < 0.42))
        });
        if moving { window.request_animation_frame(); }
        let (gives, shine, haze) = (self.gives, self.shine, self.haze);
        let (tone, place) = (Look::of(cx).soft, self.at);
        let sign = |s: &Said, new: bool, cx: &App| s.sign.as_ref().map(|sign| {
            let place = place.clone().filter(|_| new);
            let what = match sign { Sign::Icon(name) => glyph(name, 14.0, tone).into_any_element(), Sign::Picture(path) => print(path, Face { round: 4.0, turned: 0.0, rim: 0.0, lift: 0.0, at: MINI }, cx).into_any_element() };
            div().relative().flex_none().w(px(sign.wide())).h(px(if matches!(sign, Sign::Icon(_)) { 14.0 } else { MINI.1 })).child(what).child(canvas(move |b, _, _| if let Some(place) = place { place.set(b.origin) }, |_, _, _, _| {}).absolute().inset_0())
        });
        let (sign, before) = (sign(&new, true, cx), old.as_ref().and_then(|o| sign(o, false, cx)));
        let line = move |s: Said, sign: Option<Div>, light: f32, up: f32, soft: f32| div().absolute().top(px(up)).left(px(AIR)).when(gives, |d| d.right(px(AIR))).h(px(TALL)).flex().items_center().gap(px(6.0)).opacity(light).children(sign)
            .children(s.words.into_iter().filter(|w| !w.0.is_empty()).map(|(w, color)| div().min_w_0().when(!gives, |d| d.flex_none()).flex().when_some(color, |d, c| d.text_color(c)).child(if shine { loops::shimmer(w) } else { loops::fading(w) }.haze(soft))));
        let coming = { let t = new.at.map_or(1.0, |at| (now - at).as_secs_f32()); line(new, sign, ease_out((t / 0.3).min(1.0)), FAR * (1.0 - rise((t / 0.42).min(1.0))), (HAZE * (1.0 - ease_out((t / 0.36).min(1.0)))).max(haze)) };
        let leaving = old.map(|o| { let t = o.at.map_or(1.0, |at| (now - at).as_secs_f32()); line(o, before, 1.0 - ease_in((t / 0.17).min(1.0)), -FAR * ease_in((t / 0.22).min(1.0)), HAZE * ease_in((t / 0.17).min(1.0))) });
        div().relative().h(px(TALL)).w(px(room + 2.0 * AIR)).mr(px(-AIR)).ml(px(-AIR - self.air * (1.0 - (room / 12.0).clamp(0.0, 1.0)))).overflow_hidden()
            .map(|d| if gives { d.min_w_0().flex_shrink_1() } else { d.flex_none() }).text_size(px(size)).line_height(px(18.0)).font_weight(self.weight).children(leaving).child(coming)
    }
}
