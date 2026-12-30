//! Where the canvas is looked at from, with the numbers of `CanvasPage.swift`: world units times `z`, plus `x`/`y`, is screen.
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View { pub x: f32, pub y: f32, pub z: f32 }
impl View {
    pub fn screen(&self, x: f64, y: f64) -> (f32, f32) { (x as f32 * self.z + self.x, y as f32 * self.z + self.y) }
    pub fn world(&self, x: f32, y: f32) -> (f64, f64) { (((x - self.x) / self.z) as f64, ((y - self.y) / self.z) as f64) }
    /// The same point stays under the pointer.
    pub fn zoomed(&self, at: (f32, f32), factor: f32) -> View {
        let z = (self.z * factor).clamp(0.06, 4.0);
        let k = z / self.z;
        View { x: at.0 - (at.0 - self.x) * k, y: at.1 - (at.1 - self.y) * k, z }
    }
}
/// Everything that is in the boxes (x, y, w, h), whole in a room of this size, leaving place for the bar and the titles.
pub fn fit(boxes: &[(f64, f64, f64, f64)], room: (f32, f32)) -> View {
    let (w, h) = room;
    if boxes.is_empty() { return View { x: w / 2.0, y: h / 2.0 - 60.0, z: 0.6 }; }
    let x0 = boxes.iter().map(|b| b.0).fold(f64::MAX, f64::min) as f32;
    let y0 = boxes.iter().map(|b| b.1).fold(f64::MAX, f64::min) as f32;
    let x1 = boxes.iter().map(|b| b.0 + b.2).fold(f64::MIN, f64::max) as f32;
    let y1 = boxes.iter().map(|b| b.1 + b.3).fold(f64::MIN, f64::max) as f32;
    let (bw, bh) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
    let (inner_w, inner_h) = ((w - 96.0).max(1.0), (h - 190.0).max(1.0));
    // A very tall design is seen by its width: its top at the top.
    let z = (inner_w / bw).min((inner_h / bh).max((inner_w / bw).min(0.34))).min(1.2).clamp(0.06, 4.0);
    View { x: w / 2.0 - (x0 + x1) / 2.0 * z, y: if bh * z > inner_h { 54.0 - y0 * z } else { 54.0 + (inner_h - bh * z) / 2.0 - y0 * z }, z }
}

/// The same beside what covers the left of the room.
pub fn beside(boxes: &[(f64, f64, f64, f64)], room: (f32, f32), aside: f32) -> View {
    let v = fit(boxes, (room.0 - aside, room.1));
    View { x: v.x + aside, ..v }
}

/// The view, which goes to where it is sent in 200 ms, leaving fast and settling.
pub struct Camera { to: View, from: View, since: Option<(Instant, f32)> }
impl Default for Camera { fn default() -> Camera { let v = View { x: 60.0, y: 60.0, z: 0.6 }; Camera { to: v, from: v, since: None } } }
impl Camera {
    pub fn view(&self) -> View { self.at(Instant::now()) }
    pub fn at(&self, now: Instant) -> View {
        let Some((start, long)) = self.since else { return self.to };
        let k = ((now - start).as_secs_f32() / long).clamp(0.0, 1.0);
        let k = 1.0 - (1.0 - k).powi(3);
        let mix = |a: f32, b: f32| a + (b - a) * k;
        View { x: mix(self.from.x, self.to.x), y: mix(self.from.y, self.to.y), z: mix(self.from.z, self.to.z) }
    }
    pub fn moving(&self) -> bool { self.since.is_some_and(|(start, long)| start.elapsed().as_secs_f32() < long) }
    pub fn goal(&self) -> View { self.to }
    pub fn go(&mut self, to: View, seconds: f32) {
        if seconds <= 0.0 { return self.set(to); }
        (self.from, self.to, self.since) = (self.view(), to, Some((Instant::now(), seconds)));
    }
    pub fn set(&mut self, view: View) { (self.to, self.from, self.since) = (view, view, None); }
    /// Moved by hand: from where it is now.
    pub fn pan(&mut self, dx: f32, dy: f32) { let v = self.view(); self.set(View { x: v.x + dx, y: v.y + dy, z: v.z }); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_zoom_keeps_the_point_and_a_fit_shows_everything() {
        let v = View { x: 60.0, y: 60.0, z: 0.6 };
        let at = (300.0, 200.0);
        let w = v.world(at.0, at.1);
        let next = v.zoomed(at, 1.25);
        let back = next.screen(w.0, w.1);
        assert!((back.0 - at.0).abs() < 0.01 && (back.1 - at.1).abs() < 0.01 && (next.z - 0.75).abs() < 1e-6);
        assert_eq!(v.zoomed(at, 1000.0).z, 4.0);
        assert_eq!(fit(&[], (800.0, 600.0)), View { x: 400.0, y: 240.0, z: 0.6 });
        let one = fit(&[(0.0, 0.0, 1280.0, 800.0)], (800.0, 800.0));
        assert!((one.z - 704.0 / 1280.0).abs() < 1e-6);
        assert!((one.screen(640.0, 0.0).0 - 400.0).abs() < 0.01);
        // Too tall to fit: by the width, from the top.
        let tall = fit(&[(0.0, 0.0, 1280.0, 6400.0)], (800.0, 800.0));
        assert!((tall.z - 0.34).abs() < 1e-6 && (tall.screen(0.0, 0.0).1 - 54.0).abs() < 0.01);
    }
}
