//! The pieces a screen is put together with, each with its movement inside. A screen says what it wants and what happens when it is
//! touched; how it lights, sinks, slides or turns is here, once.
//!
//! They are used as the components of React: made with what they need, told apart by their methods, and given to a parent.
//!
//! ```ignore
//! Switch::new("sounds", on).on_change(cx.listener(|room, on: &bool, _, cx| room.sounds(*on, cx)))
//! Button::new("save", t!("Guardar")).tone(Tone::Main).on_click(cx.listener(|room, _, _, cx| room.save(cx)))
//! SearchField::new(&field, cx).clearable("clear")
//! ```
//!
//! What they keep between two drawings (where a knob is, how far an arrow has turned) is kept under their name, so nobody has to
//! hold it for them. Who asked for less motion sees where things end, and at rest none asks for frames.
mod avatar;
mod button;
mod chevron;
mod choices;
mod dialog;
mod drawer;
mod unseen;
mod empty_state;
mod live_code;
pub mod menu;
mod page;
mod progress;
mod question;
mod search;
mod shimmer;
mod skeleton;
mod slider;
mod spinner;
mod surfaces;
mod switch;
mod tabs;
mod text_field;
pub use avatar::Avatar;
pub use button::{Button, Frame, IconButton, Tone, chosen, raised};
pub use chevron::Chevron;
pub use choices::{Choices, Manner};
pub use dialog::{Dialog, sheet};
pub use drawer::{Drawer, drawer};
pub use unseen::{Unseen, unseen};
pub use empty_state::EmptyState;
pub use live_code::{Bar, HEAD, HIGH, Hands, LINE, LiveCode, Page, Piece, Scene, Sheet, Told, band};
pub use page::{Lit, blue, cards, choice, done, group, group_icon, keys, row, section};
pub use progress::Progress;
pub use question::{Coat, Cut, Key, Question, key};
pub use search::SearchField;
pub use shimmer::{FOCUS, Single, fading, shimmer, sweep};
pub use skeleton::{Skeleton, bone};
pub use slider::{Slide, Slider};
pub use spinner::{Spinner, comet};
pub use surfaces::{faded, hairline, inset};
pub use switch::{Shape, Switch, lever};
pub use tabs::Tabs;
pub use text_field::{TextField, plain_input, plain_area};
