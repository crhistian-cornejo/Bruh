//! His moods, silhouettes, colours and places. The same numbers as Mood, Figure, Palette, Activity and Placement in Swift.
use crate::V;

/// Seven colours: five from top to bottom, and the cool and warm lights.
pub type Palette = [V; 7];

/// Colours written as in the design: 0xRRGGBB.
pub const fn rgb(hex: [u32; 7]) -> Palette {
    let mut all = [[0.0; 4]; 7];
    let mut i = 0;
    while i < 7 {
        let n = hex[i];
        all[i] = [(n >> 16) as f32 / 255.0, (n >> 8 & 255) as f32 / 255.0, (n & 255) as f32 / 255.0, 1.0];
        i += 1;
    }
    all
}

/// The same, light enough for its eyes to be dark: it is told by the fourth number of the colour in the middle.
pub const fn light(hex: [u32; 7]) -> Palette {
    let mut all = rgb(hex);
    all[2][3] = 0.0;
    all
}

/// The colours of Bruh, those of his icon.
pub const BRUH: Palette = rgb([0xe6d2f4, 0xff6aa8, 0xff5a86, 0xff9238, 0xffc84a, 0x6fbdf2, 0xffb04a]);
/// Bruh, Océano, Aurora and Bosque, and the eight of the brand. The first four keep their places: the choice is kept by its number.
pub const LOOKS: [Palette; 12] = [
    BRUH,
    rgb([0xe9faff, 0x889af9, 0x6853ef, 0x308dff, 0x50f5eb, 0x7467ec, 0xc8faff]),
    rgb([0xffefbd, 0xffb873, 0xff5478, 0xb34ae7, 0x813dff, 0xfa85d8, 0xffdfad]),
    rgb([0xe4ffd8, 0x5ce2b5, 0x16b1aa, 0x2ee385, 0xe0ff77, 0x368a87, 0x95fcdc]),
    rgb([0xffe0c2, 0xff9c52, 0xff6a28, 0xf24a14, 0xdd3205, 0xffc08a, 0xff8a4a]),
    light([0xf0ffb4, 0xb8ec4c, 0x8fdc34, 0x5cc848, 0x3fb548, 0xdcff9a, 0xa6ea35]),
    light([0xdff3ff, 0x8accff, 0x55b0ff, 0x3a86fa, 0x2a5cf0, 0xbfe9ff, 0x7ab8ff]),
    rgb([0xf0e2ff, 0xb98cff, 0x9160f7, 0x6f3fe6, 0x5428c4, 0xd8baff, 0xa070ff]),
    rgb([0xffe3ee, 0xff9cc8, 0xff5fa6, 0xf03a88, 0xdd1c70, 0xffc4dc, 0xff7ab4]),
    light([0xfff6b8, 0xffe25c, 0xffc928, 0xffae1c, 0xff9318, 0xfff3a0, 0xffd978]),
    light([0xd6fff0, 0x9af5d8, 0x5fe0bd, 0x35c8a6, 0x1fa98e, 0xc0fff0, 0x7df0cb]),
    rgb([0x8a8698, 0x34313f, 0x1d1b25, 0x131119, 0x0b0a10, 0x4a4658, 0x2a2734]),
];

/// Width, height, contour and vertical place of the head: the same in every mood, so the shape is the one the user chose.
pub const OUTLINE: V = [0.99, 1.0, 0.015, 0.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mood {
    #[default]
    Calm,
    Warm,
    Listening,
    Curious,
    Thinking,
    Unsure,
    Delighted,
    Startled,
    Angry,
    Deflated,
}

impl Mood {
    pub const ALL: [Self; 10] = [
        Self::Calm,
        Self::Warm,
        Self::Listening,
        Self::Curious,
        Self::Thinking,
        Self::Unsure,
        Self::Delighted,
        Self::Startled,
        Self::Angry,
        Self::Deflated,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Calm => "Calma",
            Self::Warm => "Saludo",
            Self::Listening => "Escuchando",
            Self::Curious => "Curiosidad",
            Self::Thinking => "Pensando",
            Self::Unsure => "Duda",
            Self::Delighted => "Alegría",
            Self::Startled => "Sorpresa",
            Self::Angry => "Error",
            Self::Deflated => "En pausa",
        }
    }
    pub fn colors(self) -> Palette {
        match self {
            // At rest he is as in his icon.
            Self::Calm => BRUH,
            Self::Warm => LOOKS[0],
            Self::Listening => rgb([0xd6f4ff, 0x71bffa, 0x50c0fa, 0x8beaa8, 0xe7ff84, 0x63c9bb, 0xb1eefe]),
            Self::Curious => rgb([0xdbc1ff, 0x8481fc, 0x68cbff, 0x79f698, 0xe0ff75, 0x66d9ba, 0xa0c7ff]),
            Self::Thinking => rgb([0xc0ccff, 0x6f65d9, 0xbb6ada, 0xa858cc, 0xf498ca, 0x8765c2, 0xbfdfff]),
            Self::Unsure => rgb([0xe4e4f8, 0xa29dc1, 0xa7accc, 0xa5c3b4, 0xffe898, 0x9a96b2, 0xdcebec]),
            Self::Delighted => rgb([0xffbbec, 0xff69c1, 0xff967b, 0xffcf47, 0xfff689, 0xff8dcc, 0xffdfb6]),
            Self::Startled => rgb([0xe1f9ff, 0x9fd4ff, 0xb0e7ff, 0xb7eee8, 0xffec86, 0x93bcdc, 0xcafff3]),
            Self::Angry => rgb([0xffc657, 0xf87512, 0xc82b08, 0xee2363, 0xac0f4d, 0xe1443c, 0xff9d52]),
            Self::Deflated => rgb([0x9fb0cd, 0x565a91, 0x515989, 0x606f98, 0x669780, 0x555786, 0xb8bbde]),
        }
    }
    /// Width and height of the eyes, the lid and how different they are from each other.
    /// No lid is under zero: it falls outwards and the face looks sad.
    pub fn eyes(self) -> V {
        match self {
            Self::Calm => [0.15, 0.175, 0.0, 0.0],
            Self::Warm => [0.19, 0.19, 0.49, 0.0],
            Self::Listening => [0.19, 0.24, 0.0, 0.04],
            Self::Curious => [0.16, 0.21, 0.0, 0.23],
            Self::Thinking => [0.14, 0.15, 0.0, -0.12],
            Self::Unsure => [0.15, 0.19, 0.0, 0.2],
            Self::Delighted => [0.22, 0.21, 0.61, 0.0],
            Self::Startled => [0.22, 0.28, 0.0, 0.0],
            Self::Angry => [0.19, 0.2, 0.0, 0.0],
            Self::Deflated => [0.14, 0.13, 0.0, 0.0],
        }
    }
}

/// His silhouette. The first is Bruh; the next five, his agents', and the rest the humanoid he was. Surface, colours and eyes are always the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Shape {
    #[default]
    Ears,
    Lock,
    Stone,
    Bear,
    Rabbit,
    Antenna,
    Original,
    Man,
    Woman,
    Round,
    Block,
    Drop,
}

impl Shape {
    pub const ALL: [Self; 12] = [
        Self::Ears,
        Self::Lock,
        Self::Stone,
        Self::Bear,
        Self::Rabbit,
        Self::Antenna,
        Self::Original,
        Self::Man,
        Self::Woman,
        Self::Round,
        Self::Block,
        Self::Drop,
    ];
    /// The name it is kept by. «original» was the humanoid everybody had: who never chose has the ears now.
    pub fn key(self) -> &'static str {
        match self {
            Self::Ears => "ears",
            Self::Lock => "lock",
            Self::Stone => "stone",
            Self::Bear => "bear",
            Self::Rabbit => "rabbit",
            Self::Antenna => "antenna",
            Self::Original => "human",
            Self::Man => "man",
            Self::Woman => "woman",
            Self::Round => "round",
            Self::Block => "block",
            Self::Drop => "drop",
        }
    }
    pub fn of(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }
    /// Those of the agents. The ears are only of Bruh.
    pub const TEAM: [Self; 5] = [Self::Lock, Self::Stone, Self::Bear, Self::Rabbit, Self::Antenna];
    /// What it wears on its head, as the shader numbers it.
    pub fn crest(self) -> f32 {
        match self {
            Self::Ears => 1.0,
            Self::Lock => 2.0,
            Self::Stone => 3.0,
            Self::Bear => 4.0,
            Self::Rabbit => 5.0,
            Self::Antenna => 6.0,
            _ => 0.0,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Ears => "Orejas",
            Self::Lock => "Mechón",
            Self::Stone => "Piedra",
            Self::Bear => "Osito",
            Self::Rabbit => "Conejo",
            Self::Antenna => "Antena",
            Self::Original => "Humanoide",
            Self::Man => "Hombre",
            Self::Woman => "Mujer",
            Self::Round => "Redonda",
            Self::Block => "Cuadrada",
            Self::Drop => "Gota",
        }
    }
    /// Added to the original: width and height of the head, jaw (positive is wider) and squareness.
    pub fn head(self) -> V {
        match self {
            Self::Ears => [0.30, -0.10, 0.17, 0.0],
            Self::Lock => [0.26, -0.06, 0.17, 0.0],
            Self::Stone => [0.24, -0.08, 0.10, 2.4],
            Self::Bear | Self::Rabbit | Self::Antenna => [0.26, -0.08, 0.17, 0.0],
            Self::Original => [0.0; 4],
            Self::Man => [0.05, 0.01, 0.085, 0.75],
            Self::Woman => [-0.045, 0.01, -0.05, 0.0],
            Self::Round => [0.20, -0.07, 0.15, 0.0],
            Self::Block => [0.10, -0.06, 0.15, 3.2],
            Self::Drop => [0.08, 0.03, 0.36, 0.0],
        }
    }
    /// Added to the original, in points: neck, shoulders, height of the shoulders and how soon they open.
    pub fn body(self) -> V {
        match self {
            Self::Ears | Self::Lock | Self::Stone | Self::Bear | Self::Rabbit | Self::Antenna => [9.0, -33.0, 0.10, 0.2],
            Self::Original => [0.0; 4],
            Self::Man => [5.0, 7.0, 0.05, 0.5],
            Self::Woman => [-4.0, -15.0, -0.05, -0.1],
            Self::Round => [2.0, -9.0, 0.02, 0.3],
            Self::Block => [3.0, 3.0, 0.06, 2.2],
            Self::Drop => [-3.0, -22.0, -0.06, -0.5],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Thinking,
    Terminal,
    Files,
    Search,
    Editing,
    Changing,
    Creating,
    Approval,
    Web,
    Tool,
    Writing,
}

impl Activity {
    pub const ALL: [Self; 11] = [
        Self::Thinking,
        Self::Terminal,
        Self::Files,
        Self::Search,
        Self::Editing,
        Self::Changing,
        Self::Creating,
        Self::Approval,
        Self::Web,
        Self::Tool,
        Self::Writing,
    ];
    /// A short caption also identifies the action without colour or motion.
    pub fn title(self) -> &'static str {
        match self {
            Self::Thinking => "Pensando",
            Self::Search => "Buscando",
            Self::Web => "En la web",
            Self::Files => "Leyendo",
            Self::Terminal => "Ejecutando",
            Self::Editing => "Editando",
            Self::Changing => "Aplicando",
            Self::Writing => "Escribiendo",
            Self::Creating => "Creando",
            Self::Tool => "Trabajando",
            Self::Approval => "Permiso",
        }
    }
    pub fn colors(self) -> Palette {
        match self {
            Self::Thinking => Mood::Thinking.colors(),
            Self::Search | Self::Web | Self::Writing => LOOKS[1],
            Self::Files | Self::Approval => Mood::Listening.colors(),
            Self::Terminal => LOOKS[3],
            Self::Editing => LOOKS[0],
            Self::Changing => Mood::Delighted.colors(),
            Self::Creating => LOOKS[2],
            Self::Tool => Mood::Calm.colors(),
        }
    }
    /// Fixate briefly while searching; read across a line and return quickly to the left. None follows the pointer.
    pub fn gaze(self, t: f32) -> Option<[f32; 2]> {
        Some(match self {
            Self::Thinking => [0.34 * (1.2 * t).cos(), -0.58],
            Self::Search | Self::Web => [0.82 * (2.8 * (2.65 * t - 1.0).sin()).tanh(), -0.12 + 0.21 * (1.32 * t).sin()],
            Self::Files | Self::Writing => {
                let line = (t / if self == Self::Files { 1.6 } else { 2.1 }) % 1.0;
                let x = (line / 0.82).min((1.0 - line) / 0.18);
                [(x - 0.5) * 1.25, 0.32 + 0.1 * x]
            }
            Self::Editing | Self::Terminal | Self::Changing => [0.24 * (3.8 * t).sin(), 0.38 + 0.09 * (7.6 * t).cos()],
            Self::Approval => [0.0; 2],
            Self::Creating | Self::Tool => return None,
        })
    }
}

/// Where he lives on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Perch {
    Left,
    Top,
    Bottom,
    Right,
    Free,
}

impl Perch {
    /// The sphere rests on the bottom edge, floats centred on the sides and moves up towards the bar at the top.
    pub fn sphere_rest(self) -> f32 {
        match self {
            Self::Bottom => 29.0,
            Self::Top => -8.0,
            _ => 0.0,
        }
    }
    pub fn lift(self) -> f32 {
        if self == Self::Top { -16.0 } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::Mood;
    #[test]
    fn no_mood_looks_sad() {
        for mood in Mood::ALL { assert!(mood.eyes()[2] >= 0.0, "{mood:?}"); }
    }
}
