//! Bruh himself: how he moves (`motion`) and how he is drawn (`bruh.wgsl`), from one source for the Mac and Windows.
//!
//! There is no window here and nothing of GPUI: it gives back pixels, and whoever shows them decides where.
//!
//! ```no_run
//! use bruh_figure::{Figure, Mood, Pose, Renderer};
//! let mut renderer = Renderer::new().unwrap();
//! let mut him = Figure::new();
//! let pose = Pose { mood: Mood::Warm, look: [0.4, -0.2], ..Pose::default() };
//! him.advance(&pose, 1.0 / 60.0);
//! let pixels = renderer.render(him.uniforms(), 200, 210); // BGRA, premultiplied
//! ```
mod mood;
mod motion;
mod renderer;
mod rhythm;
mod signs;
#[cfg(target_os = "macos")]
mod surface;
pub mod rest;
pub mod work;

pub use mood::{Activity, BRUH, LOOKS, Mood, OUTLINE, Palette, Perch, Shape, light, rgb};
pub use motion::{Hold, Motion, SIZE, Spring, Sung, Talk};
pub use renderer::{Failure, Renderer, Sheet, Trip};
pub use rhythm::{Rhythm, STYLES, Section};
#[cfg(target_os = "macos")]
pub use surface::{Buffer, io_surface, read};

/// Four numbers, as the shader takes them.
pub type V = [f32; 4];
/// Everything the shader needs to know for one frame.
pub type Uniforms = [V; SIZE];

/// The canvas he is drawn on, in points. Ask for pictures in this proportion.
pub const CANVAS: (f32, f32) = (160.0, 168.0);
/// The one source of his drawing.
pub const SHADER: &str = include_str!("bruh.wgsl");

/// What the app wants to see. How he gets there is up to him.
#[derive(Clone, Debug)]
pub struct Pose {
    pub mood: Mood,
    /// The silhouette the user chose.
    pub shape: Shape,
    /// His colours at rest. See `LOOKS` for those of Bruh, or `Mood::colors`.
    pub palette: Palette,
    /// What he is doing. It only changes the colours and where he looks.
    pub activity: Option<Activity>,
    /// Whether what he does tints him.
    pub adaptive: bool,
    /// Only the head, as a sphere, instead of the whole figure.
    pub head: bool,
    pub mono: bool,
    pub dots: bool,
    pub ascii: bool,
    /// Where the pointer is from him, each way from -1 to 1.
    pub look: [f32; 2],
    /// How far his head leans at rest, in radians.
    pub tilt: f32,
    /// He is speaking an answer: his head follows it.
    pub answering: bool,
    /// From 0, whole, to 1, turned into characters.
    pub veil: f32,
    /// Reduce Motion.
    pub still: bool,
    pub perch: Option<Perch>,
    pub hold: Option<Hold>,
    pub talk: Option<Talk>,
    pub rhythm: Rhythm,
    /// How much he dances, from 0 to 1.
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

/// Him, alive: it keeps the springs, the breath and the blinks between frames.
#[derive(Clone, Debug, Default)]
pub struct Figure {
    pub motion: Motion,
}

impl Figure {
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves him `seconds` towards the pose. Long gaps are cut, so nothing jumps after a pause.
    pub fn advance(&mut self, pose: &Pose, seconds: f32) {
        self.motion.follow(pose);
        let elapsed = seconds.clamp(0.0, 0.1);
        // The springs are tuned for steps of a sixtieth.
        let steps = (elapsed * 60.0).round().max(1.0) as usize;
        for _ in 0..steps {
            self.motion.tick(elapsed / steps as f32)
        }
    }
    /// A click on him.
    pub fn poke(&mut self) {
        self.motion.accent = 1.0
    }
    /// A caress.
    pub fn pet(&mut self) {
        self.motion.contact = 1.0
    }
    pub fn uniforms(&self) -> &Uniforms {
        &self.motion.u
    }
    /// Whether anything asks for all the frames. At rest, 20 a second are enough.
    pub fn moving(&self) -> bool {
        self.motion.lively()
    }
    /// On his way behind the edge he holds on to, or back from it.
    pub fn ducking(&self) -> bool {
        self.motion.ducking()
    }
}

/// The frame of a pose after `seconds`, without keeping anything. For thumbnails and tests.
pub fn uniforms(pose: &Pose, seconds: f32) -> Uniforms {
    let mut motion = Motion::default();
    motion.follow(pose);
    for _ in 0..(seconds * 60.0).round() as usize {
        motion.tick(1.0 / 60.0)
    }
    motion.u
}
