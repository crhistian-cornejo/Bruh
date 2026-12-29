//! Formulas: where they are in a text (`find`), how they are set (`set`) and how they are drawn (`draw`). RaTeX lays them
//! out as KaTeX does, with its fonts inside the program; nothing goes to the network.
pub mod find;
mod set;
mod draw;

pub use draw::{display, paint};
pub use set::{Formula, ROOM, set, tall};

/// How much larger than the words around it a formula is set: the letters of KaTeX sit lower than those of the system.
pub const INLINE: f32 = 1.16;
