//! What he hears, already measured. Who listens (WASAPI on Windows, Core Audio on the Mac) fills it in.

/// How many ways of dancing there are.
pub const STYLES: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    Quiet,
    Intro,
    Verse,
    Build,
    Drop,
    BreakDown,
    Groove,
    Instrumental,
}

#[derive(Clone, Debug)]
pub struct Rhythm {
    pub style: usize,
    pub pulse: f32,
    pub sub: f32,
    pub snare: f32,
    pub sparkle: f32,
    pub side: f32,
    pub pan: f32,
    pub hat: f32,
    pub detailed: bool,
    pub section: Section,
    pub vocal: f32,
    pub peak: f32,
    pub level: f32,
    pub bass: f32,
    pub treble: f32,
    pub beat: u32,
    pub interval: f32,
    /// Seconds since the last beat.
    pub age: f32,
    /// Beats per minute, or zero until they are known.
    pub tempo: f32,
    pub drop: f32,
    pub drop_age: f32,
    pub attack: f32,
    pub waveform: [f32; 64],
    pub trace_index: usize,
}

impl Default for Rhythm {
    fn default() -> Self {
        Self {
            style: 0,
            pulse: 0.0,
            sub: 0.0,
            snare: 0.0,
            sparkle: 0.0,
            side: 0.0,
            pan: 0.0,
            hat: 0.0,
            detailed: true,
            section: Section::Quiet,
            vocal: 0.0,
            peak: 0.0,
            level: 0.0,
            bass: 0.0,
            treble: 0.0,
            beat: 0,
            interval: 0.48,
            age: 2.0,
            tempo: 0.0,
            drop: 0.0,
            drop_age: 10.0,
            attack: 0.0,
            waveform: [0.0; 64],
            trace_index: 0,
        }
    }
}

impl Rhythm {
    /// Seconds between beats.
    pub fn period(&self) -> f32 {
        if self.tempo > 0.0 { 60.0 / self.tempo } else { self.interval }
    }
    pub fn trace(&self, i: usize) -> f32 {
        self.waveform[(self.trace_index + i) & 63]
    }

    /// A made up song at 128 beats a minute, with its build and its drop at 1.875 s. For demos and tests.
    pub fn example(time: f32, style: usize) -> Self {
        let phase = time % 0.46875;
        let age = time - 1.875;
        let power = if age < 0.0 { 0.32 } else { 0.88 + 0.12 * (time * 7.0).cos() };
        let beat = (time / 0.46875) as u32 + 1;
        let high = power * (-(phase - 0.23).abs() * 28.0).exp();
        let mut waveform = [0.0; 64];
        for (i, value) in waveform.iter_mut().enumerate() {
            let x = i as f32;
            *value = power * (0.62 * (x * 0.29 - time * 13.0).sin() + 0.27 * (x * 0.68 + time * 4.0).sin());
        }
        Self {
            style,
            level: power,
            bass: power * (-phase * 10.0).exp(),
            treble: high,
            beat,
            interval: 0.46875,
            age: phase,
            tempo: 128.0,
            pulse: 0.92,
            side: 0.6,
            sub: power * (-phase * 6.0).exp(),
            snare: if beat.is_multiple_of(2) { power * (-phase * 16.0).exp() } else { 0.0 },
            sparkle: high,
            section: if age < 0.0 {
                Section::Build
            } else if age < 1.7 {
                Section::Drop
            } else {
                Section::Groove
            },
            pan: (time * 4.0).sin() * 0.6,
            hat: (-(phase - 0.23).abs() * 42.0).exp(),
            peak: power * (-phase * 8.0).exp(),
            drop: if age < 0.0 { 0.0 } else { 1.0 },
            drop_age: age.max(0.0),
            attack: power * (-phase * 22.0).exp(),
            waveform,
            ..Self::default()
        }
    }
}
