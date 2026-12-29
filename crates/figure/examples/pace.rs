//! How long a frame takes, from the pose to the pixels in memory.
//! `cargo run --release --example pace`
use bruh_figure::{Figure, Mood, Pose, Renderer, Rhythm};
use std::time::Instant;

fn main() {
    let start = Instant::now();
    let mut renderer = Renderer::new().unwrap();
    println!("{} · listo en {:.0} ms", renderer.card(), start.elapsed().as_secs_f64() * 1000.0);
    for (name, mono, dance) in [("en reposo", false, false), ("en blanco y negro", true, false), ("bailando", false, true)] {
        for (w, h) in [(200, 210), (400, 420), (640, 672)] {
            let (mut him, mut pixels) = (Figure::new(), Vec::new());
            let mut times: Vec<f64> = (0..240)
                .map(|i| {
                    let time = i as f32 / 60.0;
                    let rhythm = if dance { Rhythm::example(time, 6) } else { Rhythm::default() };
                    let start = Instant::now();
                    him.advance(&Pose { mood: Mood::Warm, mono, rhythm, ..Pose::default() }, 1.0 / 60.0);
                    renderer.render_into(him.uniforms(), w, h, &mut pixels).unwrap();
                    start.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            times.sort_by(f64::total_cmp);
            println!("{name:18} {w}×{h}: {:.2} ms de costumbre, {:.2} ms el 99 %", times[120], times[237]);
        }
    }
}
