//! What every screen of Bruh is made of. Nothing here knows about conversations, agents or files: a screen asks for a piece and
//! gives it its words.
//!
//! - `theme`: the colours, the sizes of the words, the corners and the shadows.
//! - `controls`: buttons, chips, cards and the small texts.
//! - `icons`: the catalog of icons, and how each one moves under the pointer.
//! - `motion`: springs, curves, and what answers to the finger.
//! - `glass`: blur, veils, and the edges of a list that fade.
//! - `tips`: the name of a control, under the pointer.
#[macro_use]
extern crate bruh_lang;
pub mod controls;
pub mod glass;
pub mod icons;
pub mod motion;
pub mod theme;
pub mod tips;
