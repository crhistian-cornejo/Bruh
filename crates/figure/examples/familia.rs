//! A sheet to look at: the silhouettes, the moods of Bruh, his colours and a team. `cargo run --release --example familia -- <file.png>`
use bruh_figure::{LOOKS, Mood, Pose, Renderer, Shape, uniforms};
fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "familia.png".into());
    let mut renderer = Renderer::new().unwrap();
    let mut all: Vec<Pose> = Shape::ALL[..6].iter().map(|&shape| Pose { shape, ..Pose::default() }).collect();
    all.extend(Shape::ALL[..6].iter().map(|&shape| Pose { shape, head: true, ..Pose::default() }));
    all.extend(Mood::ALL.into_iter().map(|mood| Pose { mood, palette: mood.colors(), ..Pose::default() }));
    all.extend([Pose { shape: Shape::Original, ..Pose::default() }, Pose { mono: true, ..Pose::default() }]);
    all.extend(LOOKS.into_iter().map(|palette| Pose { palette, head: true, ..Pose::default() }));
    let (w, h, across) = (240usize, 252usize, 6);
    let rows = all.len().div_ceil(across);
    let mut sheet = vec![24u8; w * across * h * rows * 4];
    for (i, pose) in all.iter().enumerate() {
        let frame = renderer.render(&uniforms(pose, 1.6), w as u32, h as u32).unwrap();
        for y in 0..h {
            for x in 0..w {
                let (from, to) = ((y * w + x) * 4, ((i / across * h + y) * w * across + i % across * w + x) * 4);
                let left = 255 - frame[from + 3] as u32;
                for (k, b) in [2, 1, 0].into_iter().enumerate() {
                    sheet[to + k] = (frame[from + b] as u32 + 24 * left / 255).min(255) as u8
                }
                sheet[to + 3] = 255;
            }
        }
    }
    let mut encoder = png::Encoder::new(std::fs::File::create(&out).unwrap(), (w * across) as u32, (h * rows) as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().unwrap().write_image_data(&sheet).unwrap();
}
