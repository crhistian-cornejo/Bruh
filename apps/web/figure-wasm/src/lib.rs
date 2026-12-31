//! How Bruh and his agents move, for the website: the arithmetic of `crates/figure` as it is, with a plain C door for JavaScript.
//! Nothing is drawn here. `src/figure.glsl` draws, from the numbers each call leaves in `out`.
mod agent;
mod bruh;
#[path = "../../../../crates/figure/src/mood.rs"]
#[allow(dead_code)]
mod mood;
#[path = "../../../../crates/figure/src/motion.rs"]
#[allow(dead_code)]
mod motion;
#[path = "../../../../crates/figure/src/rest.rs"]
#[allow(dead_code)]
mod rest;
#[path = "../../../../crates/figure/src/rhythm.rs"]
#[allow(dead_code)]
mod rhythm;
#[path = "../../../../crates/figure/src/work.rs"]
#[allow(dead_code)]
mod work;

pub use agent::Agent;
pub use bruh::Bruh;
pub use mood::{Activity, LOOKS, Mood, OUTLINE, Palette, Perch, Shape, light, rgb};
pub use motion::{Hold, Motion, SIZE, Talk};
pub use rhythm::{Rhythm, Section};

// What `crates/figure/src/lib.rs` says of them. That file also brings the graphics card, so these few are written again.
pub type V = [f32; 4];
pub type Uniforms = [V; SIZE];

#[derive(Clone, Debug)]
pub struct Pose {
    pub mood: Mood,
    pub shape: Shape,
    pub palette: Palette,
    pub activity: Option<Activity>,
    pub adaptive: bool,
    pub head: bool,
    pub mono: bool,
    pub dots: bool,
    pub ascii: bool,
    pub look: [f32; 2],
    pub tilt: f32,
    pub answering: bool,
    pub veil: f32,
    pub still: bool,
    pub perch: Option<Perch>,
    pub hold: Option<Hold>,
    pub talk: Option<Talk>,
    pub rhythm: Rhythm,
    pub intensity: f32,
}
impl Default for Pose {
    fn default() -> Self {
        Self {
            mood: Mood::Calm,
            shape: Shape::Ears,
            palette: LOOKS[0],
            activity: None,
            adaptive: true,
            head: false,
            mono: false,
            dots: false,
            ascii: false,
            look: [0.0; 2],
            tilt: 0.0,
            answering: false,
            veil: 0.0,
            still: false,
            perch: None,
            hold: None,
            talk: None,
            rhythm: Rhythm::default(),
            intensity: 0.85,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Figure {
    pub motion: Motion,
}
impl Figure {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn advance(&mut self, pose: &Pose, seconds: f32) {
        self.motion.follow(pose);
        let elapsed = seconds.clamp(0.0, 0.1);
        // The springs are tuned for steps of a sixtieth.
        let steps = (elapsed * 60.0).round().max(1.0) as usize;
        for _ in 0..steps {
            self.motion.tick(elapsed / steps as f32)
        }
    }
    pub fn uniforms(&self) -> &Uniforms {
        &self.motion.u
    }
}

/// What one frame needs: the vectors of the shader and, after them, where the light that crosses the head is and how strong, how far
/// the picture is over its place and how much it is squashed.
#[repr(C)]
pub struct Out {
    pub uniforms: Uniforms,
    pub shine: [f32; 2],
    pub up: f32,
    pub squash: f32,
}
static mut OUT: Out = Out { uniforms: [[0.0; 4]; SIZE], shine: [0.0; 2], up: 0.0, squash: 0.0 };

#[unsafe(no_mangle)]
pub extern "C" fn out() -> *const Out {
    &raw const OUT
}
fn show(made: Out) {
    // SAFETY: a page runs this in one thread, and JavaScript only reads it between two calls.
    unsafe { *(&raw mut OUT) = made }
}

// SAFETY of all that follow: `it` is what `agent_new` or `bruh_new` gave, and JavaScript uses none after freeing it.

/// `guise` is the number of its look, as `crew/avatar.rs` packs it.
#[unsafe(no_mangle)]
pub extern "C" fn agent_new(guise: u32) -> *mut Agent {
    Box::into_raw(Box::new(Agent::new(guise as usize)))
}
/// Its mood, by its place in `Mood::ALL`. Thinking is the turn at work.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn agent_mood(it: *mut Agent, mood: u32) {
    unsafe { (*it).feel(Mood::ALL[mood as usize % Mood::ALL.len()]) }
}
/// Leaves the frame of the second `now`, and says how many seconds there are until the next one worth drawing: none while it moves.
/// `poked` is how long ago it was, or less than zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn agent_frame(it: *mut Agent, now: f64, poked: f32, still: bool) -> f64 {
    let (made, wait) = unsafe { (*it).frame(now, poked, still) };
    show(made);
    wait
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn agent_free(it: *mut Agent) {
    drop(unsafe { Box::from_raw(it) })
}

#[unsafe(no_mangle)]
pub extern "C" fn bruh_new(shape: u32, head: bool) -> *mut Bruh {
    Box::into_raw(Box::new(Bruh::new(Shape::ALL[shape as usize % Shape::ALL.len()], head)))
}
/// Everything by its place in its list. Under zero: no activity, the colours of the mood, and no dance.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bruh_set(it: *mut Bruh, mood: u32, activity: i32, palette: i32, dance: i32) {
    unsafe { (*it).set(Mood::ALL[mood as usize % Mood::ALL.len()], activity, palette, dance) }
}
/// Moves him `seconds`, looking there, and leaves the frame. Says whether he asks for all of them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bruh_step(it: *mut Bruh, seconds: f32, x: f32, y: f32, still: bool) -> bool {
    let (made, moving) = unsafe { (*it).step(seconds, [x, y], still) };
    show(made);
    moving
}
/// A click on him or, with `pet`, a caress.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bruh_touch(it: *mut Bruh, pet: bool) {
    let motion = unsafe { &mut (*it).him.motion };
    if pet { motion.contact = 1.0 } else { motion.accent = 1.0 }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bruh_free(it: *mut Bruh) {
    drop(unsafe { Box::from_raw(it) })
}
