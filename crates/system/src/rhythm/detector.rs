use std::sync::Mutex;

use super::{Arrangement, MusicWall, Rhythm, Section, Tempo, VoiceScore, energy};
use crate::words::clock;

/// Measures fixed 10 ms windows, whatever the size of the device's buffer.
pub struct Detector {
    window: u32,
    voice: VoiceScore,
    arrangement: Arrangement,
    wall: MusicWall,
    tempo: Tempo,
    sub_pole: f32, bass_pole: f32, treble_pole: f32,
    peak: f32, stereo: f32, treble_bed: f32, sub: f32, bass: f32, low: f32, mid: f32,
    transients: [f32; 3], previous_bands: [f32; 3], sums: [f32; 3],
    samples: u32, windows: u32,
    floor: f32, previous: f32, average: f32, fast: f32, last_rms: f32,
    trace_count: u32, trace_sum: f32,
    rhythm: Rhythm,
}

impl Detector {
    pub fn new(rate: f64) -> Self {
        let pole = |hertz: f64| (1.0 - (-2.0 * std::f64::consts::PI * hertz / rate).exp()) as f32;
        Self {
            window: ((rate * 0.01).round() as u32).max(1), voice: VoiceScore::new(rate), arrangement: Arrangement::default(), wall: MusicWall::default(),
            tempo: Tempo::default(), sub_pole: pole(80.0), bass_pole: pole(155.0), treble_pole: pole(3800.0),
            peak: 0.0, stereo: 0.0, treble_bed: 0.0, sub: 0.0, bass: 0.0, low: 0.0, mid: 0.0, transients: [0.0; 3], previous_bands: [0.0; 3], sums: [0.0; 3],
            samples: 0, windows: 0, floor: 0.0, previous: 0.0, average: 0.0, fast: 0.0, last_rms: 0.0, trace_count: 0, trace_sum: 0.0, rhythm: Rhythm::default(),
        }
    }
    pub fn rhythm(&self) -> &Rhythm { &self.rhythm }

    /// `x` is the middle of both channels and `side` half their difference.
    pub fn sample(&mut self, x: f32, side: f32) {
        self.voice.sample(x);
        self.stereo += x * side;
        self.peak = self.peak.max(x.abs());
        self.bass += self.bass_pole * (x - self.bass);
        self.low += self.bass_pole * (self.bass - self.low);
        self.mid += self.treble_pole * (x - self.mid);
        self.sub += self.sub_pole * (self.low - self.sub);
        for (sum, v) in self.transients.iter_mut().zip([self.sub, self.mid - self.low, side]) { *sum += v * v }
        // Short, signed waveform, stored independently of the device buffer size.
        self.trace_sum += x;
        self.trace_count += 1;
        if self.trace_count >= (self.window / 12).max(1) {
            let signal = self.trace_sum / self.trace_count as f32;
            self.rhythm.waveform[self.rhythm.trace_index] = signal / (0.08 + signal.abs());
            self.rhythm.trace_index = (self.rhythm.trace_index + 1) & 63;
            (self.trace_count, self.trace_sum) = (0, 0.0);
        }
        for (sum, v) in self.sums.iter_mut().zip([x, self.low, x - self.mid]) { *sum += v * v }
        self.samples += 1;
        if self.samples == self.window { self.measure() }
    }

    fn measure(&mut self) {
        let n = self.samples as f32;
        let rms = self.sums.map(|s| (s / n).sqrt());
        let spectrum = self.transients.map(|s| (s / n).sqrt());
        let r = &mut self.rhythm;
        // L = mid + side, R = mid - side. The cross term measures actual
        // L/R energy imbalance separately from the width of the mix.
        let total = rms[0] * rms[0] + spectrum[2] * spectrum[2];
        let pan = -2.0 * self.stereo / (n * (total + 0.00008));
        r.pan += 0.115 * (pan - r.pan);
        self.stereo = 0.0;
        let flick = (rms[2] - self.previous_bands[2].max(self.treble_bed * 1.35)).max(0.0);
        r.hat = (r.hat * 0.84).max((flick / (0.009 + self.treble_bed * 1.6)).min(1.0));
        self.treble_bed += 0.026 * (rms[2] - self.treble_bed);
        self.transients = [0.0; 3];
        r.sub = (spectrum[0] * 7.0).min(1.0).max(r.sub * 0.90);
        r.snare = ((spectrum[1] - self.previous_bands[1]) * 11.0).min(1.0).max(r.snare * 0.81);
        r.sparkle = ((rms[2] - self.previous_bands[2]) * 36.0).min(1.0).max(r.sparkle * 0.77);
        r.side += 0.09 * ((spectrum[2] / (rms[0] + 0.015)).min(1.0) - r.side);
        self.previous_bands = [spectrum[0], spectrum[1], rms[2]];
        self.samples = 0;
        self.sums = [0.0; 3];
        r.vocal = self.voice.value;
        r.peak = self.peak.max(r.peak * 0.93);
        self.peak = 0.0;
        r.age += 0.01;
        let bass = rms[1];
        self.windows = self.windows.saturating_add(1);
        r.drop_age += 0.01;
        let power = rms[0] + bass * 0.7;
        self.fast += 0.17 * (power - self.fast);
        r.attack = (r.attack * 0.85).max(((rms[0] - self.last_rms) * 8.0).clamp(0.0, 1.0));
        self.last_rms = rms[0];
        let returning = matches!(r.section, Section::BreakDown | Section::Build);
        let threshold = if returning { 1.45 } else { 1.85 };
        if self.windows > 115 && r.drop_age > 2.6 && self.fast > (self.average * threshold).max(0.075) && power > 0.11 && bass > 0.024
            && self.fast - self.average > if returning { 0.037 } else { 0.055 }
        {
            r.drop_age = 0.0;
            r.drop = (0.47 + (self.fast - self.average) * 3.0).min(1.0);
        }
        self.average += if self.windows <= 100 { 1.0 / self.windows as f32 } else { 0.006 } * (power - self.average);
        if bass > 0.009f32.max(self.floor * 1.52).max(rms[0] * 0.22) && bass - self.previous > 0.002f32.max(self.floor * 0.16) && r.age > 0.24 {
            let interval = r.age;
            if (0.30..=0.88).contains(&interval) {
                if (interval - r.interval).abs() < 0.07 {
                    r.confidence = (r.confidence + 1).min(8);
                    r.interval += 0.28 * (interval - r.interval);
                } else { r.interval = interval; r.confidence = 1 }
            } else if interval > 0.88 { r.confidence = 0 }
            r.beat = r.beat.wrapping_add(1);
            r.age = 0.0;
        }
        self.floor += 0.046 * (bass - self.floor);
        self.previous = bass;
        r.level = energy(rms[0]).max(r.level * 0.94);
        r.bass = (bass * 5.0).min(1.0).max(r.bass * 0.88);
        r.treble = (rms[2] * 12.0).min(1.0).max(r.treble * 0.84);
        self.tempo.update([rms[1], spectrum[1], rms[2]]);
        r.tempo = self.tempo.bpm;
        self.arrangement.update(r, power);
        r.section = self.arrangement.section;
        self.wall.update(rms, r);
        r.kind = self.wall.kind;
        r.pulse = self.wall.pulse;
    }
}

/// The detector behind a door: the sound comes in by one thread and whoever draws looks from another.
pub struct Bands { rate: f64, work: Mutex<(Detector, f64)>, latest: Mutex<Rhythm> }

impl Bands {
    pub fn new(rate: f64) -> Self { Self { rate, work: Mutex::new((Detector::new(rate), 0.0)), latest: Mutex::default() } }
    pub fn reset(&self) { self.work.lock().unwrap().0 = Detector::new(self.rate) }

    /// `channels` in one row, or the right one apart in `second`.
    pub fn process(&self, audio: &[f32], channels: usize, second: Option<&[f32]>) {
        let channels = channels.max(1);
        let frames = audio.len() / channels;
        let mut work = self.work.lock().unwrap();
        // Digital silence has nothing to measure.
        let silent = audio.iter().all(|s| *s == 0.0) && second.is_none_or(|s| s.iter().all(|s| *s == 0.0));
        work.1 = if silent { work.1 + frames as f64 / self.rate } else { 0.0 };
        if work.1 > 1.5 { return }
        for i in 0..frames {
            let left = audio[i * channels];
            let right = if channels > 1 { audio[i * channels + 1] } else { second.and_then(|s| s.get(i)).copied().unwrap_or(left) };
            work.0.sample((left + right) * 0.5, (left - right) * 0.5);
        }
        *self.latest.lock().unwrap() = Rhythm { timestamp: clock(), ..work.0.rhythm.clone() };
    }
    /// What was measured last, or nothing when it is old.
    pub fn snapshot(&self) -> Rhythm {
        let value = self.latest.lock().unwrap().clone();
        if clock() - value.timestamp < 0.25 { value } else { Rhythm::default() }
    }
}
