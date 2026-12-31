//! Bruh himself, as he stands on the desktop (`pose` of `float/hub.rs`), with a beat of his own when he dances (`him` of `tunes/cabin.rs`).
use crate::{Activity, Figure, LOOKS, Mood, Out, Perch, Pose, Rhythm, Shape};

pub struct Bruh {
    pub him: Figure,
    pose: Pose,
    dance: Option<usize>,
    /// Seconds he has danced.
    song: f32,
}
impl Bruh {
    pub fn new(shape: Shape, head: bool) -> Self {
        // On a page there is no edge of the screen under him to hide the cut of his chest, so it fades.
        let pose = Pose { shape, head, dots: true, intensity: 0.0, perch: Some(Perch::Free), ..Pose::default() };
        Self { him: Figure::new(), pose, dance: None, song: 0.0 }
    }
    pub fn set(&mut self, mood: Mood, activity: i32, palette: i32, dance: i32) {
        let fresh = self.him.motion.u[7][0] == 0.0 && self.him.motion.u[8][3] == 0.0;
        self.pose.mood = mood;
        self.pose.activity = usize::try_from(activity).ok().and_then(|n| Activity::ALL.get(n)).copied();
        let look = usize::try_from(palette).ok().and_then(|n| LOOKS.get(n));
        self.pose.adaptive = look.is_none();
        self.pose.palette = look.copied().unwrap_or_else(|| mood.colors());
        self.dance = usize::try_from(dance).ok().map(|n| n % crate::rhythm::STYLES);
        // The first picture already has its final shape.
        if fresh { self.him.advance(&Pose { still: true, ..self.pose.clone() }, 0.0) }
    }
    pub fn step(&mut self, seconds: f32, look: [f32; 2], still: bool) -> (Out, bool) {
        self.pose.look = look;
        self.pose.still = still;
        self.pose.intensity = 0.0;
        if let Some(style) = self.dance {
            self.song += seconds;
            // After the build and the drop of the example: the steady part.
            self.pose.rhythm = Rhythm::example(20.0 + self.song % 600.0, style);
            self.pose.intensity = 1.0;
        }
        self.him.advance(&self.pose, seconds);
        let made = Out { uniforms: *self.him.uniforms(), shine: [0.0; 2], up: 0.0, squash: 0.0 };
        (made, self.him.motion.lively())
    }
}
