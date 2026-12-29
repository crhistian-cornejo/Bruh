//! What the computer is playing, as sound. It is measured and thrown away: nothing is kept nor sent.
use std::sync::Arc;

use crate::{Done, rhythm::Bands};

/// Listens to some programs, or to the whole computer without Bruh himself, until it is dropped.
pub struct Capture { pub bands: Arc<Bands>, #[allow(dead_code)] keep: Box<dyn std::any::Any + Send> }

impl Capture { pub fn new(bands: Arc<Bands>, keep: impl std::any::Any + Send) -> Self { Self { bands, keep: Box::new(keep) } } }

pub trait Ear: Send + Sync {
    /// The programs with sound of «Spotify», «Music», «Ableton Live» or, for YouTube Music, of that browser. Fast.
    fn sources(&self, app: &str, browser: &str) -> Vec<u32>;
    /// Without programs, the whole computer. The user may be asked for permission the first time.
    fn listen(&self, sources: &[u32]) -> Done<Capture>;
}

/// The sound of this computer.
pub fn ear() -> Arc<dyn Ear> { Arc::new(crate::os::audio::Tap::default()) }
