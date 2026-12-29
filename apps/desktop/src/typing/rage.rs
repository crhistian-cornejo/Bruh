//! Micro-animations in the composer for rage prompting and playful command cues
//! (`megacook`, `swarm it`, `zerg it` + Spanish variants), and technical words that decode as they are finished (`git`, `unwrap`).
//! Triggers only while typing (never on paste, deletion, or programmatic updates), plays once for ~0.5–0.7 s
//! anchored over the exact word/phrase via `TextareaState::range_to_bounds`, and respects `reduce_motion`.
use crate::feel::{ease_out, mix, tint};
use crate::look::{Look, text};
use gpui::{prelude::*, *};
use gpui_component::input::{TextDecoration, TextareaState};
use std::{f32::consts::{PI, TAU}, ops::Range, time::{Duration, Instant}};
mod detect;
mod paint;
#[cfg(test)]
mod tests;
pub use paint::*;
pub use detect::*;

/// Which micro-animation reacted to the prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Nivel 1 — Frustración: breve temblor + tinte ámbar/naranja.
    Warm,
    /// Nivel 2 — Rage fuerte: sacudida marcada + tinte rojo + vapor y chispas rojas sobre la palabra.
    Fury,
    /// Cocina — barrido cálido naranja de derecha a izquierda + hilito de vapor (megacook / cocínalo).
    Cook,
    /// Enjambre — cursores rodeando y picando la frase (swarm it / enjambre).
    Swarm,
    /// Zerg — pequeños zerglings morados correteando arriba y abajo de la frase (zerg it / plaga zerg).
    Zerg,
    /// Técnicas — las letras se revuelven y se descifran de izquierda a derecha (git, push, unwrap, bruh).
    Decode,
}

impl Level {
    pub fn duration(self) -> f32 {
        match self {
            Level::Warm => 0.52,
            Level::Fury => 0.68,
            Level::Cook => 0.62,
            Level::Swarm => 0.64,
            Level::Zerg => 0.72,
            Level::Decode => 0.60,
        }
    }
    fn reduced_duration(self) -> f32 {
        match self {
            Level::Warm => 0.42,
            Level::Fury => 0.50,
            Level::Cook => 0.48,
            Level::Swarm => 0.48,
            Level::Zerg => 0.50,
            Level::Decode => 0.40,
        }
    }
    fn accent(self, dark: bool) -> Hsla {
        match (self, dark) {
            (Level::Warm, true) => rgb(0xFF9F0A).into(),
            (Level::Warm, false) => rgb(0xD96B00).into(),
            (Level::Fury, true) => rgb(0xFF453A).into(),
            (Level::Fury, false) => rgb(0xD7261E).into(),
            (Level::Cook, true) => rgb(0xFF7A33).into(),
            (Level::Cook, false) => rgb(0xD9480F).into(),
            (Level::Swarm, true) => rgb(0xD4D4D8).into(),
            (Level::Swarm, false) => rgb(0x52525B).into(),
            (Level::Zerg, true) => rgb(0xC084FC).into(),
            (Level::Zerg, false) => rgb(0x7E22CE).into(),
            (Level::Decode, true) => rgb(0x5EC8E5).into(),
            (Level::Decode, false) => rgb(0x0E7490).into(),
        }
    }
    /// Whether the overlay repaints the matched characters themselves (so the underlying text is hidden).
    fn hides_text(self) -> bool {
        matches!(self, Level::Warm | Level::Fury | Level::Cook | Level::Decode)
    }
}

/// A matched trigger in the original UTF-8 text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    pub range: Range<usize>,
    pub level: Level,
}

/// An animation currently playing over a word or phrase in the composer.
#[derive(Clone, Debug)]
pub struct Hit {
    pub range: Range<usize>,
    pub text: String,
    pub level: Level,
    pub started: Instant,
    pub seed: u64,
}

/// Cooldown between consecutive triggers so rapid typing never turns noisy.
const COOLDOWN: Duration = Duration::from_millis(450);
/// Window after `on_paste` during which edits are treated as pasted text.
const PASTE_GUARD: Duration = Duration::from_millis(260);

/// State kept in `typing::State` for composer rage-prompting detection and playback.
#[derive(Default)]
pub struct Rage {
    last_text: String,
    pasted_at: Option<Instant>,
    last_fired: Option<Instant>,
    last_start: Option<usize>,
    active: Option<Hit>,
}

impl Rage {
    /// Remember that a paste just happened so the ensuing text change is ignored.
    pub fn note_paste(&mut self) {
        self.pasted_at = Some(Instant::now());
    }

    /// Clear any active animation and sync state (e.g. chat switch or message sent).
    pub fn reset(&mut self, text: &str) {
        self.last_text.clear();
        self.last_text.push_str(text);
        self.active = None;
        self.last_start = None;
    }

    /// Observe a composer change. Returns `true` if a new animation just started or an active one changed.
    pub fn observe(&mut self, new_text: &str, cursor: usize, now: Instant) -> bool {
        let prev = std::mem::replace(&mut self.last_text, new_text.to_owned());
        if new_text.is_empty() {
            let had = self.active.take().is_some();
            self.last_start = None;
            return had;
        }
        // Cancel an active hit if its text was edited away or shifted out of bounds.
        let mut changed = false;
        if let Some(hit) = &self.active {
            let still_matches = new_text.get(hit.range.clone()).is_some_and(|s| s == hit.text);
            if !still_matches {
                self.active = None;
                changed = true;
            }
        }
        if self.pasted_at.is_some_and(|t| now.duration_since(t) < PASTE_GUARD) {
            return changed;
        }
        if !typed_insertion(&prev, new_text, cursor) {
            // Deleting back into the previous trigger lets the user re-type the last letter to replay it.
            if new_text.len() < prev.len() && self.last_start.is_some_and(|s| cursor >= s) {
                self.last_start = None;
            }
            return changed;
        }
        let Some(found) = detect(new_text, cursor) else {
            return changed;
        };
        // A technical word is common and quiet: it never cuts a louder effect short, nor makes the next one wait.
        if found.level == Level::Decode {
            let busy = self.active.as_ref().is_some_and(|h| h.level != Level::Decode && now.duration_since(h.started).as_secs_f32() < h.level.duration());
            let Some(slice) = new_text.get(found.range.clone()).filter(|_| !busy) else { return changed };
            self.active = Some(Hit { seed: hash_seed(slice, found.range.start), text: slice.to_owned(), range: found.range, level: found.level, started: now });
            return true;
        }
        // Avoid double-firing on the same starting word (e.g. "fuck" -> "fucking").
        if self.last_start == Some(found.range.start)
            && self.last_fired.is_some_and(|t| now.duration_since(t) < Duration::from_secs(2))
        {
            return changed;
        }
        // Respect cooldown unless escalating directly from Warm to Fury on a new word.
        let escalating = found.level == Level::Fury
            && self.active.as_ref().is_some_and(|h| h.level == Level::Warm);
        if !escalating && self.last_fired.is_some_and(|t| now.duration_since(t) < COOLDOWN) {
            return changed;
        }
        let Some(slice) = new_text.get(found.range.clone()) else {
            return changed;
        };
        self.last_fired = Some(now);
        self.last_start = Some(found.range.start);
        self.active = Some(Hit {
            seed: hash_seed(slice, found.range.start),
            text: slice.to_owned(),
            range: found.range,
            level: found.level,
            started: now,
        });
        true
    }

    /// Trigger directly for puppet screenshots/verification without going through paste guards.
    #[cfg(feature = "puppet")]
    pub fn trigger_for_puppet(&mut self, text: &str) -> bool {
        self.last_text = text.to_owned();
        let Some(found) = detect(text, text.len()) else {
            self.active = None;
            return false;
        };
        let Some(slice) = text.get(found.range.clone()) else {
            return false;
        };
        let now = Instant::now();
        self.last_fired = Some(now);
        self.last_start = Some(found.range.start);
        self.active = Some(Hit {
            seed: hash_seed(slice, found.range.start),
            text: slice.to_owned(),
            range: found.range,
            level: found.level,
            started: now,
        });
        true
    }

    /// Drop the active hit once its duration has elapsed. Returns the live hit and its age in seconds.
    pub fn live(&mut self, reduced: bool) -> Option<(&Hit, f32)> {
        let hit = self.active.as_ref()?;
        let age = crate::typing::since(hit.started);
        let max = if reduced { hit.level.reduced_duration() } else { hit.level.duration() };
        if age >= max {
            self.active = None;
            return None;
        }
        Some((self.active.as_ref()?, age))
    }

    /// Decoration to apply on the composer `TextareaState` while a hit is live:
    /// - Full motion: hide the underlying word only for effects that repaint/move the letters (`Warm`, `Fury`, `Cook`).
    /// - Reduced motion: show a calm static tint with no movement.
    pub fn decoration(&mut self, text: &str, dark: bool, reduced: bool) -> Option<TextDecoration> {
        let (hit, _) = self.live(reduced)?;
        if text.get(hit.range.clone()) != Some(hit.text.as_str()) {
            self.active = None;
            return None;
        }
        let style = if reduced {
            HighlightStyle { color: Some(hit.level.accent(dark)), ..HighlightStyle::default() }
        } else if hit.level.hides_text() {
            // A clear colour would not do: it is laid over the ink, and leaves the ink as it was.
            HighlightStyle { fade_out: Some(1.0), ..HighlightStyle::default() }
        } else {
            return None;
        };
        Some(TextDecoration::new(hit.range.clone(), style))
    }
}
