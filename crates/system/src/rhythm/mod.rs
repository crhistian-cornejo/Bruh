//! What he hears, measured every 10 ms: beat, tempo, drops, parts of the song and whether it is music at all.
mod arrangement;
mod dance;
mod detector;
mod moment;
mod tempo;
mod voice;
mod wall;

pub use arrangement::{Arrangement, Section};
pub use dance::{DanceOffer, DanceSet, STYLES, Studio};
pub use detector::{Bands, Detector};
pub use moment::{Moment, MomentDirector};
pub use tempo::Tempo;
pub use voice::VoiceScore;
pub use wall::{Kind, MusicWall};

/// What a moment of sound is like. The names are the ones of `bruh_figure::Rhythm`, plus what only the listener needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Rhythm {
    pub style: usize,
    pub kind: Kind,
    pub pulse: f32, pub sub: f32, pub snare: f32, pub sparkle: f32, pub side: f32, pub pan: f32, pub hat: f32,
    pub detailed: bool,
    pub section: Section,
    pub vocal: f32, pub peak: f32, pub level: f32, pub bass: f32, pub treble: f32,
    pub beat: u32,
    pub interval: f32,
    /// Seconds since the last beat.
    pub age: f32,
    pub confidence: u32,
    /// Beats per minute, or zero until they are known.
    pub tempo: f32,
    /// When it was measured, in `words::clock`.
    pub timestamp: f64,
    pub drop: f32, pub drop_age: f32, pub attack: f32,
    pub waveform: [f32; 64],
    pub trace_index: usize,
}

impl Default for Rhythm {
    fn default() -> Self {
        Self {
            style: 0, kind: Kind::Quiet, pulse: 0.0, sub: 0.0, snare: 0.0, sparkle: 0.0, side: 0.0, pan: 0.0, hat: 0.0, detailed: true,
            section: Section::Quiet, vocal: 0.0, peak: 0.0, level: 0.0, bass: 0.0, treble: 0.0, beat: 0, interval: 0.48, age: 2.0,
            confidence: 0, tempo: 0.0, timestamp: 0.0, drop: 0.0, drop_age: 10.0, attack: 0.0, waveform: [0.0; 64], trace_index: 0,
        }
    }
}

impl Rhythm {
    /// Seconds between beats.
    pub fn period(&self) -> f32 { if self.tempo > 0.0 { 60.0 / self.tempo } else { self.interval } }
    pub fn trace(&self, i: usize) -> f32 { self.waveform[(self.trace_index + i) & 63] }
    pub fn bpm(&self) -> Option<u32> { (self.tempo > 0.0).then(|| self.tempo.round() as u32) }

    /// Only a tap isolated to a confirmed music track can override the speech gate.
    /// The waveform stays apart from the motion gate, for diagnostics.
    pub fn classified(&self, isolated_song: bool, players_only: bool) -> Self {
        if isolated_song {
            if self.level <= 0.005 { return Self::default() }
            let mut music = self.clone();
            music.kind = Kind::Music;
            if music.section == Section::Quiet { music.section = Section::Intro }
            return music;
        }
        if players_only { Self::default() } else { self.clone() }
    }
    /// What moves him: nothing, unless it is music.
    pub fn motion(&self) -> Self { if self.kind == Kind::Music { self.clone() } else { Self { kind: self.kind, ..Self::default() } } }

    /// A made up song at 128 beats a minute, with its build and its drop at 1.875 s.
    pub fn example(time: f32, style: usize) -> Self {
        let phase = time % 0.46875;
        let age = time - 1.875;
        let power = if age < 0.0 { 0.32 } else { 0.88 + 0.12 * (time * 7.0).cos() };
        let beat = (time / 0.46875) as u32 + 1;
        let high = power * (-(phase - 0.23).abs() * 28.0).exp();
        let waveform = std::array::from_fn(|i| {
            let x = i as f32;
            power * (0.62 * (x * 0.29 - time * 13.0).sin() + 0.27 * (x * 0.68 + time * 4.0).sin())
        });
        Self {
            style, kind: Kind::Music, level: power, bass: power * (-phase * 10.0).exp(), treble: high, beat, interval: 0.46875, age: phase,
            confidence: 5, tempo: 128.0, pulse: 0.92, side: 0.6, sub: power * (-phase * 6.0).exp(),
            snare: if beat.is_multiple_of(2) { power * (-phase * 16.0).exp() } else { 0.0 }, sparkle: high,
            section: if age < 0.0 { Section::Build } else if age < 1.7 { Section::Drop } else { Section::Groove },
            pan: (time * 4.0).sin() * 0.6, hat: (-(phase - 0.23).abs() * 42.0).exp(), peak: power * (-phase * 8.0).exp(),
            drop: if age < 0.0 { 0.0 } else { 1.0 }, drop_age: age.max(0.0), attack: power * (-phase * 22.0).exp(), waveform,
            ..Self::default()
        }
    }
}

/// How loud he feels a level of sound.
pub fn energy(rms: f32) -> f32 { ((rms - 0.003).max(0.0).sqrt() * 1.72).clamp(0.0, 1.0) }

#[cfg(feature = "figure")]
impl From<&Rhythm> for bruh_figure::Rhythm {
    fn from(r: &Rhythm) -> Self {
        use bruh_figure::Section as To;
        Self {
            style: r.style, pulse: r.pulse, sub: r.sub, snare: r.snare, sparkle: r.sparkle, side: r.side, pan: r.pan, hat: r.hat, detailed: r.detailed,
            section: match r.section {
                Section::Quiet => To::Quiet, Section::Intro => To::Intro, Section::Verse => To::Verse, Section::Build => To::Build,
                Section::Drop => To::Drop, Section::BreakDown => To::BreakDown, Section::Groove => To::Groove, Section::Instrumental => To::Instrumental,
            },
            vocal: r.vocal, peak: r.peak, level: r.level, bass: r.bass, treble: r.treble, beat: r.beat, interval: r.interval, age: r.age, tempo: r.tempo,
            drop: r.drop, drop_age: r.drop_age, attack: r.attack, waveform: r.waveform, trace_index: r.trace_index,
        }
    }
}

#[cfg(test)]
mod tests;
