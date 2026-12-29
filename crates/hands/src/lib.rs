//! How Bruh uses the computer: looks at the window in front, points at things, presses, writes and opens, with the user's yes.
//!
//! The rules live here and are the same on every system. What a system does by itself is behind `Platform`: `mac` and `win`.
//! Nothing is drawn: the window gets a `Request` for each question and a `Cue` for the pointer.
//!
//! `run` waits: for the user, for the app and for the model. It is called from a thread that is not the one of the window.
#[macro_use]
extern crate bruh_lang;
pub mod browser;
pub mod computer;
pub mod discretion;
pub mod disk;
pub mod files;
mod guide;
mod hands;
mod keep;
pub mod keys;
mod look;
#[cfg(target_os = "macos")]
pub mod mac;
mod picture;
pub mod platform;
pub mod pointer;
pub mod quick;
pub mod memory;
pub mod routes;
pub mod sight;
mod tools;
pub mod trust;
pub mod web;
#[cfg(windows)]
pub mod win;

pub use guide::Step;
pub use look::page_text;
pub use hands::{Ask, Content, Hands, Links, Pass, Request};
pub use platform::{Grant, Platform, Rect};
pub use pointer::{Cue, Show};
pub use tools::{KINDS, NAMES};
pub use trust::{Access, Keep, Trust};

use std::sync::Arc;

pub(crate) const SYSTEM: &str = if cfg!(windows) { "Windows" } else { "macOS" };
pub(crate) const MACHINE: &str = if cfg!(windows) { "PC con Windows" } else { "Mac" };
/// What a permission lets Bruh do, and whether he has it.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Need {
    pub name: &'static str,
    pub why: &'static str,
    pub has: bool,
    #[serde(skip)]
    pub grant: Grant,
}

/// The system this was made for.
pub fn platform() -> Arc<dyn Platform> {
    #[cfg(target_os = "macos")]
    return Arc::new(mac::Mac::new());
    #[cfg(windows)]
    return Arc::new(win::Win::new());
    #[cfg(not(any(target_os = "macos", windows)))]
    compile_error!("Bruh uses the computer on the Mac and on Windows");
}
/// The tools for the model, with their schemas, as MCP wants them.
pub fn tools() -> serde_json::Value {
    #[cfg(target_os = "macos")]
    let panes = mac::PANES;
    #[cfg(windows)]
    let panes = win::PANES;
    tools::list(panes.iter().map(|p| p.0).collect())
}
