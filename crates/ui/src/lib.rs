//! What every screen of Bruh is made of. Nothing here knows about conversations, agents or files: a screen asks for a piece and
//! gives it its words.
//!
//! - `theme`: the colours, the sizes of the words, the corners and the shadows.
//! - `components`: what is pressed, chosen, looked for and folded, each with its movement inside.
//! - `controls`: the smallest pieces: an icon at its size, a chip, a card and the small texts.
//! - `icons`: the catalog of icons, and how each one moves under the pointer.
//! - `motion`: springs, curves, and what answers to the finger.
//! - `finish`: the light on a top edge and the shadows that seat what floats.
//! - `glass`: blur, veils, and the edges of a list that fade.
//! - `tips`: the name of a control, under the pointer.
//! - `beat` and `spark`: what turns or shines for ever, at a low pace and without drawing again what is around it.
#[macro_use]
extern crate bruh_lang;
pub mod beat;
pub mod components;
pub mod controls;
pub mod finish;
pub mod glass;
pub mod icons;
pub mod motion;
pub mod spark;
pub mod theme;
pub mod tips;
