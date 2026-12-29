use crate::clock::now;
use std::sync::Mutex;

/// How loud it was at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    pub at: f64,
    /// From 0 to 1.
    pub value: f32,
}

#[derive(Default)]
struct Rows {
    bars: Vec<Bar>,
    /// What is left of one buffer goes into the first bar of the next.
    sum: f32,
    held: usize,
    last: f64,
}

/// Loudness of a sound. Written by the audio thread and read by the drawing, without telling anyone.
#[derive(Default)]
pub struct Meter(Mutex<Rows>);

impl Meter {
    pub const STEP: f64 = 0.04;

    pub fn clear(&self) {
        *self.0.lock().unwrap() = Rows::default();
    }
    /// From a whisper to a raised voice, as 0 to 1.
    pub fn scale(rms: f32) -> f32 {
        ((20.0 * rms.max(0.000_01).log10() + 52.0) / 40.0).clamp(0.0, 1.0)
    }
    pub fn add(&self, samples: &[f32], rate: f64) {
        self.add_at(samples, rate, now());
    }
    /// `ending` is when the last sample sounded.
    pub fn add_at(&self, samples: &[f32], rate: f64, ending: f64) {
        let size = ((rate * Self::STEP) as usize).max(1);
        let mut rows = self.0.lock().unwrap();
        let mut fresh = Vec::new();
        for x in samples {
            rows.sum += x * x;
            rows.held += 1;
            if rows.held == size {
                fresh.push(Self::scale((rows.sum / size as f32).sqrt()));
                rows.sum = 0.0;
                rows.held = 0;
            }
        }
        if fresh.is_empty() {
            return;
        }
        // Buffers arrive unevenly. Bars keep a steady pace unless the sound really stopped.
        let expected = ending - (fresh.len() - 1) as f64 * Self::STEP;
        let mut at = if (rows.last + Self::STEP - expected).abs() < 0.15 { rows.last + Self::STEP } else { expected };
        for value in fresh {
            rows.bars.push(Bar { at, value });
            rows.last = at;
            at += Self::STEP;
        }
        let extra = rows.bars.len().saturating_sub(240);
        rows.bars.drain(..extra);
    }
    pub fn recent(&self) -> Vec<Bar> {
        self.0.lock().unwrap().bars.clone()
    }
    /// How loud it was just now.
    pub fn loudness(&self, now: f64) -> f32 {
        self.0.lock().unwrap().bars.iter().filter(|bar| now - bar.at < 0.3 && bar.at <= now).map(|bar| bar.value).fold(0.0, f32::max)
    }
    /// The five last bars, for the mouth of the figure. Sound comes in pieces, so they are a little late to move evenly.
    pub(crate) fn five(&self, now: f64) -> [f32; 5] {
        let rows = self.0.lock().unwrap();
        std::array::from_fn(|i| {
            let at = now - 0.10 - i as f64 * 0.05;
            rows.bars.iter().rev().find(|bar| bar.at <= at && at - bar.at < 0.12).map_or(0.0, |bar| bar.value)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Buffers that do not match the bars, arriving unevenly, still make evenly spaced bars.
    #[test]
    fn bars_are_even() {
        let meter = Meter::default();
        let sound: Vec<f32> = (0..4096).map(|i| (i as f32 * 0.05).sin() * 0.2).collect();
        for i in 0..30 {
            meter.add_at(&sound, 48_000.0, 100.0 + i as f64 * 4096.0 / 48_000.0 + if i % 3 == 0 { 0.03 } else { 0.0 });
        }
        let bars = meter.recent();
        assert_eq!(bars.len(), 30 * 4096 / 1920);
        assert!(bars.windows(2).all(|b| (b[1].at - b[0].at - Meter::STEP).abs() < 0.001) && bars.iter().all(|b| b.value > 0.5));
        assert!(Meter::scale(0.0) == 0.0 && Meter::scale(1.0) == 1.0);
        let last = bars.last().unwrap().at;
        assert!((last - (100.0 + 29.0 * 4096.0 / 48_000.0)).abs() < 0.15 && meter.loudness(last) > 0.5 && meter.loudness(last + 1.0) == 0.0);
    }
}
