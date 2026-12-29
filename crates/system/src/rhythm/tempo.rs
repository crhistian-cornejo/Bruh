const SIZE: usize = 1024;
const RANGE: (f32, f32) = (62.0, 190.0);

/// Tempo from ten seconds of onsets. Kicks rarely fall on every beat, so the time between two of
/// them says little: what counts is the period at which the whole pattern repeats.
#[derive(Clone)]
pub struct Tempo { onsets: Vec<f32>, index: usize, filled: usize, silence: u32, last: [f32; 3], rival: f32, votes: u32, pub bpm: f32 }

impl Default for Tempo {
    fn default() -> Self { Self { onsets: vec![0.0; SIZE], index: 0, filled: 0, silence: 0, last: [-9.0; 3], rival: 0.0, votes: 0, bpm: 0.0 } }
}

impl Tempo {
    /// Call every 10 ms with the level of the low, mid and high bands.
    pub fn update(&mut self, bands: [f32; 3]) {
        self.silence = if bands.iter().all(|b| *b < 0.0015) { self.silence + 1 } else { 0 };
        if self.silence > 150 {
            if self.filled > 0 { *self = Self::default() }
            return;
        }
        // On a logarithmic scale a soft hat and a loud kick both count.
        let now = bands.map(|b| (b + 0.004).ln());
        let rise: [f32; 3] = std::array::from_fn(|i| if self.filled == 0 { 0.0 } else { (now[i] - self.last[i]).clamp(0.0, 1.6) });
        self.last = now;
        self.onsets[self.index] = rise[0] * 1.25 + rise[1] + rise[2] * 0.7;
        self.index = (self.index + 1) % SIZE;
        self.filled = SIZE.min(self.filled + 1);
        if self.filled < 300 || !self.index.is_multiple_of(32) { return }
        let Some(found) = self.estimate() else { return };
        if self.bpm == 0.0 || (found - self.bpm).abs() < self.bpm * 0.025 {
            self.bpm = if self.bpm == 0.0 { found } else { self.bpm + (found - self.bpm) * 0.35 };
            self.votes = 0;
        } else if self.rival > 0.0 && (found - self.rival).abs() < self.rival * 0.025 {
            // A new tempo has to hold before it replaces the one on screen.
            self.rival = found;
            self.votes += 1;
            if self.votes >= if self.filled < 700 { 2 } else { 6 } { self.bpm = found; self.votes = 0 }
        } else { self.rival = found; self.votes = 1 }
    }

    fn estimate(&self) -> Option<f32> {
        let n = self.filled;
        let first = (self.index + SIZE - n) % SIZE;
        let x: Vec<f32> = (0..n).map(|i| self.onsets[(first + i) % SIZE]).collect();
        // A short blur forgives hits that land between two frames.
        let mut y = x.clone();
        for i in 1..n - 1 { y[i] = 0.25 * x[i - 1] + 0.5 * x[i] + 0.25 * x[i + 1] }
        let mean = y.iter().sum::<f32>() / n as f32;
        for v in &mut y { *v -= mean }
        let longest = (n * 2 / 3).min(640);
        let r: Vec<f32> = (0..=longest).map(|lag| dot(&y[..n - lag], &y[lag..]) / (n - lag) as f32).collect();
        if r[0] <= 0.0004 { return None }
        let at = |lag: f32| {
            let i = lag as usize;
            (i < longest).then(|| (r[i] + (r[i + 1] - r[i]) * (lag - i as f32)) / r[0])
        };
        let mut best = (0.0f32, 0.0f32);
        let mut candidate = RANGE.0;
        while candidate <= RANGE.1 {
            let beat = 6000.0 / candidate;
            let (mut sum, mut weight) = (0.0f32, 0.0f32);
            for (k, w) in [(1.0f32, 1.0f32), (2.0, 1.0), (3.0, 0.3), (4.0, 1.6), (8.0, 1.2), (0.5, 0.35)] {
                if let Some(value) = at(beat * k) { sum += value * w; weight += w }
            }
            // Between a tempo and its double, people tap the one nearer to 120.
            let octave = (candidate / 122.0).log2();
            let score = if weight > 0.0 { sum / weight * (-0.5 * octave * octave / 0.55).exp() } else { 0.0 };
            if score > best.0 { best = (score, candidate) }
            candidate += 0.25;
        }
        (best.0 > 0.07).then_some(best.1)
    }
}

/// Eight sums at a time, which the compiler turns into one instruction.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let (a8, b8) = (a.chunks_exact(8), b.chunks_exact(8));
    let rest: f32 = a8.remainder().iter().zip(b8.remainder()).map(|(x, y)| x * y).sum();
    let mut sum = [0.0f32; 8];
    for (x, y) in a8.zip(b8) { for i in 0..8 { sum[i] += x[i] * y[i] } }
    sum.iter().sum::<f32>() + rest
}
