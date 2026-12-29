use super::Rhythm;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind { #[default] Quiet, Checking, Voice, Music }

impl Kind {
    pub fn title(self) -> &'static str { match self { Self::Quiet => t!("En pausa"), Self::Checking => t!("Buscando ritmo"), Self::Voice => t!("Voz filtrada"), Self::Music => t!("Música") } }
}

const LENGTH: usize = 384;

/// Causal gate for the system mix. It measures recurring onsets, not just volume.
/// Call every 10 ms. Nothing is sent to a classifier outside this process.
#[derive(Clone)]
pub struct MusicWall { flux: [f32; LENGTH], index: usize, elapsed: usize, silence: u32, voiced: u32, release: u32, evidence: u32, previous: [f32; 3], pub kind: Kind, pub pulse: f32 }

impl Default for MusicWall {
    fn default() -> Self { Self { flux: [0.0; LENGTH], index: 0, elapsed: 0, silence: 0, voiced: 0, release: 0, evidence: 0, previous: [0.0; 3], kind: Kind::Quiet, pulse: 0.0 } }
}

impl MusicWall {
    pub fn update(&mut self, rms: [f32; 3], beat: &Rhythm) {
        let rise = |i: usize| (rms[i] - self.previous[i]).max(0.0);
        let onset = rise(0) + rise(1) * 1.6 + rise(2) * 1.9;
        self.previous = rms;
        self.flux[self.index] = (onset / (0.025 + rms[0])).min(1.0);
        self.index = (self.index + 1) % LENGTH;
        self.elapsed += 1;
        self.silence = if rms[0] < 0.0025 { self.silence.saturating_add(1) } else { 0 };
        self.voiced = if beat.vocal > 0.56 { (self.voiced + 1).min(150) } else { self.voiced.saturating_sub(2) };
        if self.silence >= 38 {
            if self.silence == 38 {
                (self.elapsed, self.voiced, self.release, self.evidence, self.pulse) = (0, 0, 0, 0, 0.0);
                self.flux = [0.0; LENGTH];
            }
            self.kind = Kind::Quiet;
            return;
        }
        if self.voiced > 16 && (self.pulse < 0.62 || beat.confidence < 4 || self.voiced >= 48) {
            self.kind = Kind::Voice;
            (self.release, self.evidence) = (0, 0);
            return;
        }
        if !self.elapsed.is_multiple_of(10) { return }
        if self.elapsed >= 130 { self.pulse = self.periodicity() }
        let bass_lock = beat.confidence >= 2 && beat.age < beat.interval * 1.5;
        if self.pulse > 0.46 && (bass_lock || self.pulse > 0.61) && beat.vocal < 0.38 {
            self.evidence = (self.evidence + 1).min(6);
            if self.evidence >= 2 { self.kind = Kind::Music; self.release = 12 }
        } else {
            self.evidence = self.evidence.saturating_sub(1);
            self.release = self.release.saturating_sub(1);
            if self.release == 0 { self.kind = if beat.vocal > 0.38 { Kind::Voice } else { Kind::Checking } }
        }
    }

    /// Normalized, mean-centred onset correlation over 65–190 BPM. At least
    /// two cycles are required; a single transient or a steady tone won't pass.
    fn periodicity(&self) -> f32 {
        let length = LENGTH.min(self.elapsed);
        let first = (self.index + LENGTH - length) % LENGTH;
        let row: Vec<f32> = (0..length).map(|i| self.flux[(first + i) % LENGTH]).collect();
        let mut best = 0.0f32;
        for lag in 32..=92.min(length / 2) {
            let (mut a, mut b, mut aa, mut bb, mut ab) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for (x, y) in row.iter().zip(&row[lag..]) { a += x; b += y; aa += x * x; bb += y * y; ab += x * y }
            let count = (length - lag) as f32;
            let variance = (aa - a * a / count) * (bb - b * b / count);
            if variance > 0.004 && a.min(b) > 0.7 { best = best.max((ab - a * b / count) / variance.sqrt()) }
        }
        best.min(1.0)
    }
}
