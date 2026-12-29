//! What the front page of the repository shows: the twelve shapes, each in a PNG, and the frames of a dance that closes.
//! `cargo run --release --example portada -- <folder>`
use bruh_figure::{Figure, Mood, Pose, Renderer, Rhythm, Shape, uniforms};

fn save(path: String, raw: &[u8], w: u32, h: u32) {
    let mut out = Vec::with_capacity(raw.len());
    for p in raw.chunks(4) {
        let a = p[3] as f32 / 255.0;
        out.extend([2, 1, 0].map(|k| if a > 0.0 { (p[k] as f32 / a).min(255.0) as u8 } else { 0 }));
        out.push(p[3]);
    }
    let mut e = png::Encoder::new(std::fs::File::create(path).unwrap(), w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_compression(png::Compression::Fast);
    e.write_header().unwrap().write_image_data(&out).unwrap();
}

fn main() {
    let folder = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let mut renderer = Renderer::new().unwrap();
    for (i, shape) in Shape::ALL.into_iter().enumerate() {
        let pose = Pose { shape, mood: Mood::Calm, ..Pose::default() };
        save(format!("{folder}/forma-{i:02}.png"), &renderer.render(&uniforms(&pose, 1.6), 480, 504).unwrap(), 480, 504);
    }
    // A moment of calm, a song already past its drop, and calm again: so the end meets the beginning.
    let mut him = Figure::new();
    let dt = 1.0 / 25.0;
    for n in 0..260 {
        let t = (n - 100) as f32 * dt;
        let sings = (0.6..4.6).contains(&t);
        // A little quieter than a real one: the face has to be known at 220 points.
        let song = |t: f32| { let r = Rhythm::example(t + 4.2, 1); Rhythm { level: r.level * 0.5, bass: r.bass * 0.7, sub: r.sub * 0.35, drop: 0.0, ..r } };
        let pose = Pose { rhythm: if sings { song(t) } else { Rhythm::default() }, intensity: if sings { 0.42 } else { 0.0 }, ..Pose::default() };
        him.advance(&pose, dt);
        let mut u = *him.uniforms();
        // Without the torn rows of a change of song.
        u[38][2] = 0.0;
        if n >= 100 { save(format!("{folder}/baile-{:03}.png", n - 100), &renderer.render(&u, 600, 630).unwrap(), 600, 630) }
    }
}
