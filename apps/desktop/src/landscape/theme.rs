//! The themes of the engraved land. A theme is one entry of `Landscape` and one `Theme`: whatever it does not say is as in the
//! mountains of always, so those are the empty one and another theme never asks the scene to know about it.
//!
//! To add one: a variant here (and in `ALL`), a type that implements `Theme`, and its line in `Landscape::theme`.
use super::{engrave::{self, Piece, Style}, wind::Wind, world::{Land, Tree, Tuft}};
use gpui::RenderImage;
use std::{collections::HashMap, sync::Arc};

/// What is chosen for the engraved land.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Landscape { #[default] Usual, Viaduct, Balloons, Desert, Zen, Forest, Observatory, Spring, Summer, Autumn, Winter, Halloween, Christmas, NewYear }
/// In the order in which they are offered: timeless places, the seasons and then what is celebrated.
pub const ALL: [Landscape; 14] = [
    Landscape::Usual, Landscape::Viaduct, Landscape::Balloons,
    Landscape::Desert, Landscape::Zen, Landscape::Forest,
    Landscape::Observatory, Landscape::Spring, Landscape::Summer, Landscape::Autumn,
    Landscape::Winter, Landscape::Halloween, Landscape::Christmas, Landscape::NewYear,
];

impl Landscape {
    pub fn theme(self) -> &'static dyn Theme {
        match self {
            Landscape::Usual => &Usual,
            Landscape::Viaduct => &super::viaduct::Viaduct,
            Landscape::Balloons => &super::balloons::Balloons,
            Landscape::Desert => &super::desert::Desert,
            Landscape::Zen => &super::zen::Zen,
            Landscape::Forest => &super::forest::Forest,
            Landscape::Observatory => &super::observatory::Observatory,
            Landscape::Spring => &super::spring::Spring,
            Landscape::Summer => &super::summer::Summer,
            Landscape::Autumn => &super::autumn::Autumn,
            Landscape::Winter => &super::winter::Winter,
            Landscape::Halloween => &super::halloween::Halloween,
            Landscape::Christmas => &super::christmas::Christmas,
            Landscape::NewYear => &super::newyear::NewYear,
        }
    }
    /// As it is kept.
    pub fn key(self) -> &'static str { self.theme().key() }
    /// Anything unknown, or nothing kept yet, is the usual one.
    pub fn from_key(key: &str) -> Landscape { ALL.into_iter().find(|l| l.key() == key).unwrap_or_default() }
    pub fn title(self) -> &'static str { bruh_lang::tr(self.theme().title()) }
}

/// A picture of a theme and where its top left corner is in the world.
#[derive(Clone)]
pub struct Put { pub image: Arc<RenderImage>, pub x: f32, pub d: f32, pub wide: f32, pub tall: f32,
    /// Only this much of it is painted, as `x`, `d`, wide and tall.
    pub part: Option<[f32; 4]> }
impl Put {
    pub fn whole(image: Arc<RenderImage>, x: f32, d: f32, wide: f32, tall: f32) -> Put { Put { image, x, d, wide, tall, part: None } }
}
/// A small dot of light, of paper or of ink: `colour` `None` is the ink of the land, round like every mote.
#[derive(Clone, Copy, Debug)]
pub struct Dot { pub x: f32, pub d: f32, pub size: [f32; 2], pub colour: Option<u32>, pub level: f32, pub round: bool }
/// What a theme puts into a frame.
#[derive(Default)]
pub struct Shots {
    /// On the land, behind the meadow.
    pub stands: Vec<Put>,
    /// Over the land.
    pub air: Vec<Put>,
    /// Over the sun and the moon.
    pub sky: Vec<Put>,
    pub dots: Vec<Dot>,
}
/// How many times each thing of a theme was clicked, and when the last one was.
pub type Touched = HashMap<u16, (u32, f32)>;

/// All that a theme may know to draw a frame of its own things. The world is the one of `world.rs`.
pub struct Cast<'a> {
    pub style: &'a Style,
    pub t: f32,
    /// From day, 0, to night, 1.
    pub night: f32,
    /// Less motion was asked for: a still picture.
    pub still: bool,
    /// The sides of the window, as `x` of the world, and its top, as `d`.
    pub from: f32,
    pub to: f32,
    pub top: f32,
    /// The middle of the moon, if there is one in this window.
    pub moon: Option<(f32, f32)>,
    /// The middle of whichever is up, the sun or the moon, if the window has room for one.
    pub orb: Option<(f32, f32)>,
    pub wind: &'a Wind,
    pub touched: &'a Touched,
    /// Where a click raised dust, and when.
    pub stir: Option<(f32, f32, f32)>,
    /// The drawing of its thing `n`, printed the first time.
    pub prop: &'a mut dyn FnMut(u16) -> Arc<RenderImage>,
    pub shots: Shots,
}

pub trait Theme: Sync {
    fn key(&self) -> &'static str;
    fn title(&self) -> &'static str;

    // The land.
    fn piece(&self, s: &Style, layer: usize, at: i32) -> Option<Piece> { engrave::piece(s, layer, at) }
    fn trees(&self, land: &Land, from: f32, to: f32) -> Vec<Tree> { land.trees(from, to) }
    fn tree(&self, s: &Style, t: &Tree) -> Arc<RenderImage> { engrave::tree(s, t.kind, t.seed, t.tall) }
    fn tufts(&self, land: &Land, from: f32, to: f32) -> Vec<Tuft> { land.tufts(from, to) }
    fn tuft(&self, s: &Style, kind: u8) -> Arc<RenderImage> { engrave::tuft(s, kind) }

    // The sky.
    fn orb(&self, s: &Style, night: bool) -> Arc<RenderImage> { engrave::orb(s, night) }
    /// How much lower than usual the sun stands, at most.
    fn sinks(&self) -> f32 { 0.0 }
    /// Rain, birds, fireflies, seeds in the air and leaves in the wind.
    fn fair(&self) -> bool { true }

    // Its own things.
    /// Whether something of its own hides the sky at `x`, `d`, in a window whose top is at `top`: no star shines through it.
    fn covers(&self, _land: &Land, _top: f32, _x: f32, _d: f32) -> bool { false }
    /// The drawing of one of them; only asked for what `cast` itself asks for.
    fn prop(&self, s: &Style, _n: u16) -> Arc<RenderImage> { engrave::tuft(s, 0) }
    fn cast(&self, _cast: &mut Cast) {}
    /// What of its own is under a click at `x`, `d`.
    fn touched(&self, _land: &Land, _x: f32, _d: f32) -> Option<u16> { None }
    /// Something of its own, or what a click began, moves fast enough at second `t` to ask for a quicker clock.
    fn busy(&self, _t: f32, _touched: &Touched) -> bool { false }
    /// Where in the world its small picture of the settings looks: the `x` of its middle.
    fn view(&self) -> f32 { 0.0 }
}

/// The mountains of always.
pub struct Usual;
impl Theme for Usual {
    fn key(&self) -> &'static str { "usual" }
    fn title(&self) -> &'static str { mark!("Montañas") }
    fn view(&self) -> f32 { 36.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_theme_comes_back_from_its_key_and_the_unknown_is_usual() {
        for theme in ALL { assert_eq!(Landscape::from_key(theme.key()), theme); }
        assert_eq!((Landscape::from_key(""), Landscape::from_key("carnival")), (Landscape::Usual, Landscape::Usual));
        assert_eq!(Landscape::default(), Landscape::Usual);
    }
    #[test]
    fn the_timeless_places_begin_with_the_bridge_and_the_balloons() {
        assert_eq!(ALL[..4], [Landscape::Usual, Landscape::Viaduct, Landscape::Balloons, Landscape::Desert]);
        assert_eq!((Landscape::Viaduct.key(), Landscape::Balloons.key()), ("viaduct", "balloons"));
    }
}
