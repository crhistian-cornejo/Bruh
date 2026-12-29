use earshot::{Detector, FRAME_SIZE};

/// How much a sound is like speech, from the clock of the device itself. Nothing is allocated per frame.
pub struct VoiceScore { detector: Box<Detector>, rate: f64, cursor: f64, sum: f32, count: f32, buffer: [f32; FRAME_SIZE], index: usize, pub value: f32 }

impl VoiceScore {
    pub fn new(rate: f64) -> Self {
        Self { detector: Box::default(), rate, cursor: 0.0, sum: 0.0, count: 0.0, buffer: [0.0; FRAME_SIZE], index: 0, value: 0.0 }
    }
    pub fn sample(&mut self, value: f32) {
        self.sum += value;
        self.count += 1.0;
        self.cursor += 16_000.0;
        if self.cursor < self.rate { return }
        self.cursor -= self.rate;
        self.buffer[self.index] = self.sum / self.count;
        (self.count, self.sum) = (0.0, 0.0);
        self.index += 1;
        if self.index == FRAME_SIZE {
            let score = self.detector.predict(&self.buffer[..]).as_f32();
            self.value += (score - self.value) * 0.085;
            self.index = 0;
        }
    }
}
