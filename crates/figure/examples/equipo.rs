//! The team on its own, each in a PNG with nothing around: `cargo run --release --example equipo -- <folder>`
use bruh_figure::{LOOKS, Mood, Pose, Renderer, Shape, light, rgb, uniforms};
fn main() {
    let folder = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let mut renderer = Renderer::new().unwrap();
    let blue = rgb([0xdbedff, 0x78c5fa, 0x34a1f0, 0x5780ff, 0xa3afff, 0x4dd5d6, 0xccd6ff]);
    let green = light([0xdbffeb, 0x78fa8c, 0x34f078, 0x57ffb5, 0xa3ffde, 0x61d64d, 0xccfff6]);
    let of = |shape, palette, look, tilt| Pose { shape, palette, look, tilt, head: true, mood: Mood::Calm, ..Pose::default() };
    let all = [
        ("orejas", Pose { head: true, ..Pose::default() }),
        ("mechon", of(Shape::Lock, blue, [-0.55, -0.10], 0.10)),
        ("piedra", of(Shape::Stone, LOOKS[4], [0.55, 0.05], -0.06)),
        ("osito", of(Shape::Bear, green, [0.10, -0.55], 0.16)),
        ("conejo", of(Shape::Rabbit, LOOKS[8], [-0.35, 0.40], -0.14)),
        ("antena", of(Shape::Antenna, LOOKS[7], [0.50, -0.40], -0.12)),
    ];
    let (w, h) = (800u32, 840u32);
    for (name, pose) in all {
        let raw = renderer.render(&uniforms(&pose, 1.6), w, h).unwrap();
        let mut out = Vec::with_capacity(raw.len());
        for p in raw.chunks(4) {
            let a = p[3] as f32 / 255.0;
            out.extend([2, 1, 0].map(|k| if a > 0.0 { (p[k] as f32 / a).min(255.0) as u8 } else { 0 }));
            out.push(p[3]);
        }
        let mut e = png::Encoder::new(std::fs::File::create(format!("{folder}/{name}.png")).unwrap(), w, h);
        e.set_color(png::ColorType::Rgba);
        e.write_header().unwrap().write_image_data(&out).unwrap();
    }
}
