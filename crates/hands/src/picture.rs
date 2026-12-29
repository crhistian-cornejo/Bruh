//! The picture of a window for the model: fewer pixels cost it fewer tokens, and words stay readable at this size.
use crate::platform::Picture;
use jpeg_encoder::{ColorType, Encoder};

impl Picture {
    pub fn jpeg(&self, limit: usize) -> Option<Vec<u8>> {
        let longest = self.width.max(self.height);
        if longest == 0 || self.bytes.len() < self.width * self.height * 4 || longest > u16::MAX as usize {
            return None;
        }
        let small = if limit > 0 && longest > limit { Some(self.smaller(limit as f64 / longest as f64)) } else { None };
        let from = small.as_ref().unwrap_or(self);
        let mut out = Vec::with_capacity(from.width * from.height / 6);
        Encoder::new(&mut out, 60).encode(&from.bytes, from.width as u16, from.height as u16, ColorType::Bgra).ok()?;
        Some(out)
    }
    /// The same one, or a smaller one whose longest side is that.
    #[cfg(windows)]
    pub(crate) fn fitted(&self, limit: usize) -> Picture {
        let longest = self.width.max(self.height);
        if limit > 0 && longest > limit { self.smaller(limit as f64 / longest as f64) } else { self.clone() }
    }
    /// Each new pixel is the middle of the ones it covers.
    fn smaller(&self, scale: f64) -> Picture {
        let (width, height) = (((self.width as f64 * scale) as usize).max(1), ((self.height as f64 * scale) as usize).max(1));
        let mut bytes = Vec::with_capacity(width * height * 4);
        let edges = |i: usize, new: usize, old: usize| (i * old / new, ((i + 1) * old / new).max(i * old / new + 1).min(old));
        for y in 0..height {
            let (top, end) = edges(y, height, self.height);
            for x in 0..width {
                let (left, right) = edges(x, width, self.width);
                let mut sum = [0u32; 4];
                for row in top..end {
                    let start = (row * self.width + left) * 4;
                    for pixel in self.bytes[start..start + (right - left) * 4].chunks_exact(4) {
                        (0..4).for_each(|i| sum[i] += u32::from(pixel[i]));
                    }
                }
                let all = ((end - top) * (right - left)) as u32;
                bytes.extend(sum.map(|s| (s / all) as u8));
            }
        }
        Picture { width, height, bytes }
    }
}
