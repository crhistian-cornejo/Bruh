/// Samples of each piece: 16 ms, one channel, at 16 kHz.
pub const FRAME: usize = earshot::FRAME_SIZE;

/// Tells a voice from music and noise, as `Audio/` does for the Swift app. The dance uses it to find the verses.
#[derive(Default)]
pub struct Detector(earshot::Detector);

impl Detector {
    /// From 0 to 1. `frame` has exactly [`FRAME`] samples.
    pub fn score(&mut self, frame: &[f32]) -> f32 {
        self.0.predict(frame).as_f32()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silence_is_not_a_voice() {
        let mut detector = Detector::default();
        assert!((0..50).all(|_| detector.score(&[0.0; FRAME]) < 0.5));
    }
}
