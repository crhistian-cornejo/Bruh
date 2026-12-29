use image::imageops::FilterType;

/// Two colours from a cover: its most vivid one and its average, to tint the waveform.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Tone { pub r: f64, pub g: f64, pub b: f64 }

impl Tone {
    pub fn brightness(self) -> f64 { self.r.max(self.g).max(self.b) }
    pub fn saturation(self) -> f64 {
        let (hi, lo) = (self.brightness(), self.r.min(self.g).min(self.b));
        if hi == 0.0 { 0.0 } else { (hi - lo) / hi }
    }
    fn times(self, k: f64) -> Self { Self { r: (self.r * k).min(1.0), g: (self.g * k).min(1.0), b: (self.b * k).min(1.0) } }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair { pub vivid: Tone, pub average: Tone }

impl Pair {
    /// Without a cover.
    pub const PLAIN: Self = Self { vivid: Tone { r: 0.45, g: 0.30, b: 0.95 }, average: Tone { r: 0.95, g: 0.42, b: 0.50 } };

    /// The waveform's gradient: the cover's colours brightened enough to read on a dark panel. The last one is white at 0.9.
    pub fn gradient(self) -> [Tone; 3] {
        let lift = |t: Tone, floor: f64| t.times((floor / t.brightness().max(0.001)).max(1.0));
        [lift(self.average, 0.75), lift(self.vivid, 0.95), Tone { r: 1.0, g: 1.0, b: 1.0 }]
    }
    /// Nine colours for the light behind the player. Dark enough for white words on any cover.
    pub fn mesh(self) -> [Tone; 9] {
        let shade = |t: Tone, level: f64, turn: f64| {
            // The two channels that are not the strongest change places a little, for a neighbour colour.
            let turned = Tone { r: t.r * (1.0 - turn) + t.g * turn, g: t.g * (1.0 - turn) + t.b * turn, b: t.b * (1.0 - turn) + t.r * turn };
            turned.times(level / t.brightness().max(0.001))
        };
        let (v, a) = (self.vivid, self.average);
        [shade(a, 0.30, 0.0), shade(v, 0.42, 0.0), shade(v, 0.34, 0.35), shade(v, 0.46, 0.2), shade(a, 0.36, 0.0), shade(v, 0.44, 0.0), shade(a, 0.14, 0.0), shade(v, 0.26, 0.25), shade(a, 0.18, 0.0)]
    }
    /// For what is lit over that light.
    pub fn glow(self) -> Tone {
        let k = (0.92 / self.vivid.brightness().max(0.001)).max(1.0) * 0.8;
        let light = |x: f64| (x * k + 0.2).min(1.0);
        Tone { r: light(self.vivid.r), g: light(self.vivid.g), b: light(self.vivid.b) }
    }
}

/// The colours of a picture, as it comes in its file.
pub fn tones(data: &[u8]) -> Option<Pair> {
    if data.len() >= 24_000_000 { return None }
    let small = image::load_from_memory(data).ok()?.resize_exact(12, 12, FilterType::Triangle).to_rgb8();
    let (mut sum, mut best, mut score) = (Tone::default(), Tone::default(), -1.0);
    for pixel in small.pixels() {
        let [r, g, b] = pixel.0.map(|x| x as f64 / 255.0);
        let tone = Tone { r, g, b };
        (sum.r, sum.g, sum.b) = (sum.r + r, sum.g + g, sum.b + b);
        // Vivid and not too dark nor washed out.
        let value = tone.saturation() * (0.35 + tone.brightness()) * if tone.brightness() < 0.15 { 0.2 } else { 1.0 };
        if value > score { (score, best) = (value, tone) }
    }
    let n = 144.0;
    Some(Pair { vivid: best, average: Tone { r: sum.r / n, g: sum.g / n, b: sum.b / n } })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_vivid_one_wins_over_grey() {
        let picture = image::RgbImage::from_fn(8, 8, |_, y| image::Rgb(if y < 2 { [230, 20, 30] } else { [120, 120, 120] }));
        let mut data = std::io::Cursor::new(vec![]);
        picture.write_to(&mut data, image::ImageFormat::Png).unwrap();
        let tones = super::tones(&data.into_inner()).unwrap();
        assert!(tones.vivid.r > 0.8 && tones.vivid.g < 0.2 && tones.average.r > tones.average.b, "{tones:?}");
        assert!(tones.mesh().iter().all(|t| t.brightness() < 0.6) && (super::Pair::PLAIN.glow().b - 0.96).abs() < 1e-9);
        assert_eq!(super::tones(b"nada"), None);
    }
}
