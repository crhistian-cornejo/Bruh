use std::f64::consts::PI;

/// Changes the rate of a sound, piece by piece. The Mac's microphone runs at 44.1 kHz, which does not divide evenly into 16,
/// and a plain mean leaves a noise there that makes the services hear another language. This filter leaves none.
pub struct Resampler {
    pub from: u32,
    pub to: u32,
    up: usize,
    down: usize,
    width: usize,
    /// One row of `width` weights for each place between two samples, the newest sample first.
    weights: Vec<f32>,
    past: Vec<f32>,
    /// The next sample to give, in steps of 1/up from the first sample of `past` that is not history.
    at: usize,
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}
/// The Bessel function of the Kaiser window.
fn bessel(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..32 {
        term *= (x / 2.0 / k as f64).powi(2);
        sum += term;
    }
    sum
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        let (from, to) = (from.max(1), to.max(1));
        let shared = gcd(from, to);
        let (up, down) = ((to / shared) as usize, (from / shared) as usize);
        let ratio = (from as f64 / to as f64).max(1.0);
        let width = (64.0 * ratio).ceil() as usize;
        // What the slower side cannot carry is taken out before it folds back.
        let cut = 0.5 / ratio * 0.925;
        let (centre, beta) = ((width - 1) as f64 / 2.0, 8.5);
        let mut weights = Vec::with_capacity(up * width);
        for phase in 0..up {
            let row: Vec<f64> = (0..width)
                .map(|j| {
                    let t = j as f64 + phase as f64 / up as f64 - centre;
                    let wave = if t.abs() < 1e-9 { 2.0 * cut } else { (2.0 * PI * cut * t).sin() / (PI * t) };
                    let edge = 1.0 - (t / (centre + 1.0)).powi(2);
                    wave * bessel(beta * edge.max(0.0).sqrt()) / bessel(beta)
                })
                .collect();
            let sum: f64 = row.iter().sum();
            weights.extend(row.iter().map(|w| (w / sum) as f32));
        }
        Self { from, to, up, down, width, weights, past: vec![0.0; width - 1], at: 0 }
    }
    /// The samples that delay the sound inside the filter. As many zeros push out its end.
    pub fn delay(&self) -> usize {
        self.width / 2
    }
    pub fn push(&mut self, samples: &[f32], out: &mut Vec<f32>) {
        if self.up == self.down {
            return out.extend_from_slice(samples);
        }
        self.past.extend_from_slice(samples);
        loop {
            let start = self.at / self.up;
            if start >= samples.len() {
                break;
            }
            let row = &self.weights[self.at % self.up * self.width..][..self.width];
            let window = &self.past[start..start + self.width];
            out.push(window.iter().rev().zip(row).map(|(x, w)| x * w).sum());
            self.at += self.down;
        }
        self.at -= samples.len() * self.up;
        self.past.drain(..samples.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wave(pitch: f64, rate: u32, count: usize) -> Vec<f32> {
        (0..count).map(|i| (i as f64 * 2.0 * PI * pitch / rate as f64).sin() as f32).collect()
    }
    /// How much of the tone is there, and how much of everything else.
    fn tone(pitch: f64, from: u32, to: u32) -> (f64, f64) {
        let (mut change, mut out) = (Resampler::new(from, to), Vec::new());
        // Uneven pieces, as they come.
        for piece in wave(pitch, from, from as usize).chunks(777) {
            change.push(piece, &mut out);
        }
        assert!(out.len().abs_diff(to as usize) <= 1, "{}", out.len());
        let out: Vec<f64> = out[to as usize / 4..to as usize * 3 / 4].iter().map(|x| *x as f64).collect();
        let (mut a, mut b) = (0.0, 0.0);
        for (i, x) in out.iter().enumerate() {
            let turn = 2.0 * PI * pitch * i as f64 / to as f64;
            a += x * turn.cos();
            b += x * turn.sin();
        }
        let (count, level) = (out.len() as f64, 2.0 * f64::hypot(a, b) / out.len() as f64);
        (level, (2.0 * out.iter().map(|x| x * x).sum::<f64>() / count - level * level).max(0.0).sqrt())
    }
    /// The tone comes out alone, and what 16 kHz cannot carry does not come back as noise.
    #[test]
    fn it_leaves_no_noise() {
        for from in [44_100, 48_000, 96_000, 24_000] {
            let (voice, hiss) = (tone(5000.0, from, 16_000), tone(if from == 24_000 { 9500.0 } else { 12_000.0 }, from, 16_000));
            assert!(voice.0 > 0.98 && voice.1 < 0.003 && hiss.0 < 0.003 && hiss.1 < 0.003, "{from} {voice:?} {hiss:?}");
        }
        for to in [44_100, 48_000, 96_000] {
            let voice = tone(5000.0, 24_000, to);
            assert!(voice.0 > 0.98 && voice.1 < 0.003, "{to} {voice:?}");
        }
    }
}
