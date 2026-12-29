//! His face for the bar, with the limit of the model in use around it (`Usage.icon`). Drawn in a thread of its own, which sleeps
//! until something changes; each face is rendered once.
use bruh_figure::{Activity, Figure, Mood, Palette, Pose, Renderer};
use std::{collections::HashMap, sync::mpsc};

/// Pixels of a side: 21 points on a screen of twice the density.
pub const SIDE: usize = 42;

#[derive(Clone, Copy, PartialEq)]
pub struct Want { pub mood: Mood, pub colour: bool, pub used: Option<f64>, pub activity: Option<Activity> }

/// The pictures come out in `done`, RGBA with plain alpha, in the order they were asked for.
pub fn worker(done: futures::channel::mpsc::UnboundedSender<(Want, Vec<u8>)>) -> mpsc::Sender<Want> {
    let (ask, asked) = mpsc::channel::<Want>();
    let _ = std::thread::Builder::new().name("icono".into()).spawn(move || {
        let mut faces = HashMap::new();
        while let Ok(mut want) = asked.recv() {
            while let Ok(newer) = asked.try_recv() { want = newer; }
            // The renderer is let go once the face is drawn: a new one is only needed for a mood not seen yet.
            let face = faces.entry((want.mood as u8, want.colour, want.activity.map(|a| a as u8))).or_insert_with(|| Renderer::new().ok().and_then(|mut r| head(&mut r, want.mood, want.activity, want.colour)));
            if done.unbounded_send((want, compose(face.as_deref(), &want))).is_err() { return; }
        }
    });
    ask
}
/// His head, 200 pixels wide, with alpha already multiplied. In one ink only its shape is left, the eyes cut out.
fn head(renderer: &mut Renderer, mood: Mood, activity: Option<Activity>, colour: bool) -> Option<Vec<u8>> {
    const BLACK: Palette = [[0.0, 0.0, 0.0, 1.0]; 7];
    // In colour what he does tints him; in one ink only his eyes tell it.
    let pose = Pose { mood, activity, head: true, adaptive: colour, palette: if colour { mood.colors() } else { BLACK }, ..Pose::default() };
    let mut him = Figure::new();
    for _ in 0..60 { him.advance(&pose, 1.0 / 60.0); }
    let all = renderer.render(him.uniforms(), 320, 336).ok()?;
    let mut head = Vec::with_capacity(200 * 200 * 4);
    for row in 68..268 { head.extend_from_slice(&all[(row * 320 + 60) * 4..(row * 320 + 260) * 4]); }
    for p in head.chunks_exact_mut(4) {
        if colour { p.swap(0, 2); continue; }
        let light = p[0].min(p[1]).min(p[2]) as f32 / 255.0;
        // The glow around the head is not part of its shape.
        let body = ((p[3] as f32 / 255.0 - 0.5) / 0.4).clamp(0.0, 1.0);
        let alpha = (255.0 * body * (1.0 - ((light - 0.5) / 0.3).clamp(0.0, 1.0))) as u8;
        p.copy_from_slice(&[0, 0, 0, alpha]);
    }
    Some(head)
}
fn compose(face: Option<&[u8]>, want: &Want) -> Vec<u8> {
    // The ink is black with its alpha: on the Mac it is a template and the system paints it.
    let ink: [f32; 3] = if want.colour { [142.0; 3] } else if cfg!(windows) { [255.0; 3] } else { [0.0; 3] };
    let mut out = vec![0u8; SIDE * SIDE * 4];
    let inset = if want.used.is_none() { 1.0 } else { 5.6 };
    let size = SIDE as f32 - inset * 2.0;
    let step = 200.0 / size;
    let arc = want.used.map(|used| {
        let tone = match bruh_system::usage::tone(used) { bruh_system::usage::Tone::Red => [255.0, 69.0, 58.0], bruh_system::usage::Tone::Orange => [255.0, 159.0, 10.0], bruh_system::usage::Tone::Green => [50.0, 215.0, 75.0] };
        ((used / 100.0).clamp(0.02, 1.0) as f32, if want.colour { tone } else { ink })
    });
    for y in 0..SIDE {
        for x in 0..SIDE {
            let mut pixel = [0.0f32; 4];
            if let Some(face) = face {
                // The average of what falls on this pixel.
                let (mut sum, mut count) = ([0.0f32; 4], 0.0);
                for (i, j) in (0..4).flat_map(|i| (0..4).map(move |j| (i, j))) {
                    let (u, v) = ((x as f32 + (i as f32 + 0.5) / 4.0 - inset) * step, (y as f32 + (j as f32 + 0.5) / 4.0 - inset) * step);
                    count += 1.0;
                    if (0.0..200.0).contains(&u) && (0.0..200.0).contains(&v) {
                        let p = &face[(v as usize * 200 + u as usize) * 4..][..4];
                        for k in 0..4 { sum[k] += p[k] as f32; }
                    }
                }
                let a = sum[3] / count;
                // The ink of Windows is white, over the dark of its taskbar.
                let c = |k: usize| if want.colour { if a > 0.0 { sum[k] / count * 255.0 / a } else { 0.0 } } else { if cfg!(windows) { 255.0 } else { 0.0 } };
                pixel = [c(0), c(1), c(2), a / 255.0];
            }
            if let Some((part, colour)) = arc {
                // The ring: a radius of 9.3 points and a width of 2, from the top, clockwise, with round ends.
                let (mid, radius, half) = (SIDE as f32 / 2.0, 18.6, 2.0);
                let (dx, dy) = (x as f32 + 0.5 - mid, y as f32 + 0.5 - mid);
                let off = (dx.hypot(dy) - radius).abs();
                over(&mut pixel, ink, 0.22 * (half + 0.5 - off).clamp(0.0, 1.0));
                let turn = (dx.atan2(-dy) / std::f32::consts::TAU).rem_euclid(1.0);
                let end = |at: f32| { let a = at * std::f32::consts::TAU; (dx - a.sin() * radius).hypot(dy + a.cos() * radius) };
                let far = if turn <= part { off } else { end(0.0).min(end(part)) };
                over(&mut pixel, colour, (half + 0.5 - far).clamp(0.0, 1.0));
            }
            let at = (y * SIDE + x) * 4;
            out[at..at + 4].copy_from_slice(&[pixel[0] as u8, pixel[1] as u8, pixel[2] as u8, (pixel[3] * 255.0) as u8]);
        }
    }
    out
}
fn over(under: &mut [f32; 4], colour: [f32; 3], alpha: f32) {
    let a = alpha + under[3] * (1.0 - alpha);
    if a <= 0.0 { return; }
    for k in 0..3 { under[k] = (colour[k] * alpha + under[k] * under[3] * (1.0 - alpha)) / a; }
    under[3] = a;
}

#[cfg(test)]
mod tests {
    use super::{SIDE, Want, compose};
    #[test]
    fn the_ring_grows_with_what_was_used() {
        let lit = |used| compose(None, &Want { mood: bruh_figure::Mood::Calm, colour: false, used, activity: None }).chunks(4).filter(|p| p[3] > 128).count();
        assert_eq!(compose(None, &Want { mood: bruh_figure::Mood::Calm, colour: false, used: None, activity: None }), vec![0; SIDE * SIDE * 4]);
        assert!(lit(Some(10.0)) < lit(Some(50.0)) && lit(Some(50.0)) < lit(Some(100.0)));
    }
}
