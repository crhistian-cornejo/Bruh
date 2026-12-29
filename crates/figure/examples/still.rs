//! Him in every mood, in one PNG: `cargo run --release --example still -- <file.png>`
use bruh_figure::{Mood, Pose, Renderer, uniforms};

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "bruh.png".into());
    let mut renderer = Renderer::new().unwrap();
    let (w, h) = (240usize, 252usize);
    let mut sheet = vec![24u8; w * 5 * h * 2 * 4];
    for (i, mood) in Mood::ALL.into_iter().enumerate() {
        let frame = renderer.render(&uniforms(&Pose { mood, palette: mood.colors(), ..Pose::default() }, 1.6), w as u32, h as u32).unwrap();
        for y in 0..h {
            for x in 0..w {
                let (from, to) = ((y * w + x) * 4, ((i / 5 * h + y) * w * 5 + i % 5 * w + x) * 4);
                let left = 255 - frame[from + 3] as u32;
                for (k, b) in [2, 1, 0].into_iter().enumerate() {
                    sheet[to + k] = (frame[from + b] as u32 + 24 * left / 255).min(255) as u8
                }
                sheet[to + 3] = 255;
            }
        }
    }
    let mut encoder = png::Encoder::new(std::fs::File::create(&out).unwrap(), (w * 5) as u32, (h * 2) as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().unwrap().write_image_data(&sheet).unwrap();
}
