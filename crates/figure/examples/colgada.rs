//! Him holding on to the edge of a window, in each shape: `cargo run --release --example colgada -- <file.png> [grey of the wall] [how far down he looks, 0 to 1]`
use bruh_figure::{Figure, Hold, LOOKS, Pose, Renderer, Shape};

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "colgada.png".into());
    let wall: u32 = args.next().and_then(|n| n.parse().ok()).unwrap_or(232);
    let down: f32 = args.next().and_then(|n| n.parse().ok()).unwrap_or(0.0);
    let mut renderer = Renderer::new().unwrap();
    let (w, h) = (480usize, 504usize);
    let all = [Shape::Ears, Shape::Bear, Shape::Rabbit, Shape::Lock, Shape::Stone, Shape::Antenna];
    let mut sheet = vec![0u8; w * 3 * h * 2 * 4];
    for (i, shape) in all.into_iter().enumerate() {
        let hold = Some(Hold { edge: 22.0, duck: 0.0, side: -1.0, hands: true });
        let pose = Pose { shape, palette: LOOKS[[0, 3, 8, 1, 4, 7][i]], head: true, hold, look: [0.0, down], ..Pose::default() };
        let mut him = Figure::new();
        for _ in 0..180 { him.advance(&pose, 1.0 / 60.0) }
        let frame = renderer.render(him.uniforms(), w as u32, h as u32).unwrap();
        for y in 0..h {
            for x in 0..w {
                let (from, to) = ((y * w + x) * 4, ((i / 3 * h + y) * w * 3 + i % 3 * w + x) * 4);
                let left = 255 - frame[from + 3] as u32;
                for (k, b) in [2, 1, 0].into_iter().enumerate() { sheet[to + k] = (frame[from + b] as u32 + wall * left / 255).min(255) as u8 }
                sheet[to + 3] = 255;
            }
        }
    }
    let mut encoder = png::Encoder::new(std::fs::File::create(&out).unwrap(), (w * 3) as u32, (h * 2) as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().unwrap().write_image_data(&sheet).unwrap();
}
