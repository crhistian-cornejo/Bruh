//! How he moves. It is Motion.swift, number by number: springs, breath, blinks, gaze and dance are only arithmetic.
use crate::{Activity, Mood, OUTLINE, Pose, Rhythm, Section, Uniforms, V};
use std::f32::consts::PI;

/// How many vectors the shader takes.
pub const SIZE: usize = 46;

/// The spring every movement of Bruh is made of: something pulls towards the goal and something slows it down.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub value: f32,
    pub speed: f32,
}

impl Spring {
    pub fn pull(&mut self, goal: f32, stiffness: f32, damping: f32, dt: f32) -> f32 {
        self.speed += ((goal - self.value) * stiffness - self.speed * damping) * dt;
        self.value += self.speed * dt;
        self.value
    }
    pub fn settle(&mut self, goal: f32) {
        *self = Self { value: goal, speed: 0.0 }
    }
    /// Straight to the goal without going past it, exact whatever the time between two frames: a late one does not shake it.
    fn glide(&mut self, goal: f32, quick: f32, dt: f32) {
        let (off, left) = (self.value - goal, (-quick * dt).exp());
        let push = self.speed + quick * off;
        *self = Self { value: goal + (off + push * dt) * left, speed: (self.speed - push * quick * dt) * left };
        if (self.value - goal).abs() < 0.05 && self.speed.abs() < 0.5 { self.settle(goal) }
    }
}

/// The edge of the window he holds on to, in points of the canvas, how far he ducks behind it, the side he leans to and whether his
/// hands are on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    pub edge: f32,
    pub duck: f32,
    pub side: f32,
    pub hands: bool,
}

/// A live conversation: how loud it is now, who speaks and the last levels, the newest first.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Talk {
    pub level: f32,
    pub his: bool,
    pub bars: [f32; 5],
}

#[derive(Clone, Debug)]
pub struct Motion {
    pub u: Uniforms,
    pub target: Uniforms,
    pub clock: f32,
    /// From the whole figure to only the head.
    pub morph: Spring,
    pub accent: f32,
    pub contact: f32,
    /// The gaze the pointer asks for.
    pub gaze: [f32; 2],
    pub rhythm: Rhythm,
    pub intensity: f32,
    pub sphere: bool,
    pub still: bool,
    pub answering: bool,
    pub veil: f32,
    pub talk: Option<Talk>,
    pub hold: Option<Hold>,
    pub glitch: f32,
    started: bool,
    eyes: [Spring; 2],
    sway: Spring,
    nod: Spring,
    shoulder: Spring,
    grip: Spring,
    duck: Spring,
    rebound: Spring,
    last_beat: u32,
    hue: f32,
    spin: f32,
    groove: f32,
    crest: f32,
    tilt_impulse: f32,
    hit: f32,
    groove_side: f32,
    accent_turn: f32,
    color_pulse: f32,
    blink_start: f32,
    double_blink: bool,
    last_mood: Option<Mood>,
    activity: Option<Activity>,
    activity_start: f32,
    breath: f32,
    flowing: f32,
    completion: f32,
    glitch_rest: f32,
    last_drop_age: f32,
    usual_hit: f32,
    chance: u32,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            u: [[0.0; 4]; SIZE],
            target: [[0.0; 4]; SIZE],
            clock: 0.0,
            morph: Spring::default(),
            accent: 0.0,
            contact: 0.0,
            gaze: [0.0; 2],
            rhythm: Rhythm::default(),
            intensity: 0.85,
            sphere: false,
            still: false,
            answering: false,
            veil: 0.0,
            talk: None,
            hold: None,
            glitch: 0.0,
            started: false,
            eyes: [Spring::default(); 2],
            sway: Spring::default(),
            nod: Spring::default(),
            shoulder: Spring::default(),
            grip: Spring::default(),
            duck: Spring::default(),
            rebound: Spring::default(),
            last_beat: 0,
            hue: 0.0,
            spin: 0.0,
            groove: 0.0,
            crest: 0.0,
            tilt_impulse: 0.0,
            hit: 0.0,
            groove_side: 1.0,
            accent_turn: 0.0,
            color_pulse: 0.0,
            blink_start: 1.9,
            double_blink: false,
            last_mood: None,
            activity: None,
            activity_start: 0.0,
            breath: 0.0,
            flowing: 0.0,
            completion: 0.0,
            glitch_rest: 0.0,
            last_drop_age: 10.0,
            usual_hit: 0.0,
            chance: 0x2545_F491,
        }
    }
}

fn towards(from: &mut V, to: &V, by: f32) {
    for i in 0..4 {
        from[i] += (to[i] - from[i]) * by
    }
}
fn flag(on: bool) -> f32 {
    if on { 1.0 } else { 0.0 }
}

impl Motion {
    /// Only for the blinks: from 0 to 1.
    fn random(&mut self) -> f32 {
        self.chance ^= self.chance << 13;
        self.chance ^= self.chance >> 17;
        self.chance ^= self.chance << 5;
        self.chance as f32 / u32::MAX as f32
    }
    /// Tears the picture for an instant, never twice in a row.
    fn flicker(&mut self, force: f32, rest: f32) {
        if self.still || self.glitch_rest > 0.0 {
            return;
        }
        self.glitch = force;
        self.glitch_rest = rest;
    }
    /// Something asks for all the frames.
    pub(crate) fn lively(&self) -> bool {
        (self.intensity > 0.0 && self.rhythm.level > 0.003)
            || self.answering
            || self.accent > 0.0
            || self.contact > 0.0
            || self.glitch > 0.0
            || self.talk.is_some()
            || self.completion > 0.0
            || (self.morph.value - flag(self.sphere)).abs() > 0.002
            || self.grip.speed.abs() > 0.01
            || self.ducking()
    }
    /// On his way down behind the edge, or back up.
    pub(crate) fn ducking(&self) -> bool {
        self.hold.is_some_and(|h| h.duck != self.duck.value)
    }

    /// Takes what the app wants to see. It can be called every frame.
    pub fn follow(&mut self, pose: &Pose) {
        self.still = pose.still;
        self.sphere = pose.head;
        self.answering = pose.answering;
        self.veil = pose.veil;
        self.gaze = pose.look;
        self.talk = pose.talk;
        self.hold = pose.hold;
        if self.hold.is_none() {
            self.grip = Spring::default();
            self.duck = Spring::default()
        }
        self.rhythm.clone_from(&pose.rhythm);
        self.intensity = pose.intensity;

        let was_working = self.activity.is_some();
        if self.activity != pose.activity {
            self.activity_start = self.clock;
            self.completion = flag(pose.activity.is_none() && pose.mood == Mood::Delighted && !self.still);
        }
        self.activity = pose.activity;
        // At work the face is the one at rest, whatever the task.
        let mood = if pose.activity.is_some() { Mood::Calm } else { pose.mood };
        let colors = pose.activity.filter(|_| pose.adaptive).map_or(pose.palette, Activity::colors);
        self.target[..7].copy_from_slice(&colors);
        self.target[9] = mood.eyes();
        self.target[10] = [flag(pose.dots), flag(pose.ascii), flag(mood == Mood::Thinking), pose.perch.map_or(0.0, |p| p.sphere_rest())];
        self.target[41][3] = flag(pose.activity.is_some());
        self.target[38][0] = flag(pose.perch.is_some_and(|p| p != crate::Perch::Bottom));
        self.target[38][1] = flag(pose.mono);
        // In colour a new mood already shows as a change of palette.
        if self.started && self.last_mood.is_some_and(|last| last != mood) && pose.mono && !was_working && pose.activity.is_none() {
            self.flicker(0.8, 1.1);
        }
        self.last_mood = Some(mood);
        // One crest does not turn into another: it is there or it is not.
        self.target[38][3] = pose.shape.crest();
        self.u[38][3] = self.target[38][3];
        self.target[8][2] = pose.tilt;
        self.target[39] = pose.shape.head();
        self.target[40] = pose.shape.body();
        self.target[11] = OUTLINE;
        self.target[11][3] += pose.perch.map_or(0.0, |p| p.lift());
        if !self.started {
            self.started = true;
            self.u = self.target
        }
    }

    /// The eyes open into waves and the colours move with the voices. Out of a conversation it fades away.
    fn hearing(&mut self, dt: f32) {
        if self.talk.is_none() && self.u[42][0] <= 0.001 {
            self.u[42][0] = 0.0;
            return;
        }
        let now = self.talk.unwrap_or_default();
        let (quick, slow) = (1.0 - (-dt * 22.0).exp(), 1.0 - (-dt * 7.0).exp());
        let u = &mut self.u;
        u[42][0] += (flag(self.talk.is_some()) - u[42][0]) * if self.still { 1.0 } else { slow };
        // Up at once, down little by little, as a voice does.
        u[42][1] += (now.level - u[42][1]) * if now.level > u[42][1] { quick } else { slow };
        u[42][2] += (flag(now.his) - u[42][2]) * slow;
        // The fronts go in while the user speaks and out when he does.
        if !self.still {
            u[42][3] += dt * (0.25 + 2.3 * u[42][1]) * if now.his { -1.0 } else { 1.0 };
            if u[42][3].abs() > 512.0 {
                u[42][3] -= 512.0 * u[42][3].signum()
            }
        }
        for (i, goal) in now.bars.iter().enumerate() {
            u[43 + i / 4][i % 4] += (goal - u[43 + i / 4][i % 4]) * quick
        }
    }

    pub fn tick(&mut self, dt: f32) {
        let still = self.still;
        let f = if still { 1.0 } else { 1.0 - (-dt * 9.0).exp() };
        if !still {
            self.clock += dt
        }
        let clock = self.clock;
        self.morph.pull(flag(self.sphere), 124.0, 18.0, dt);
        if still {
            self.morph.settle(flag(self.sphere))
        }
        for i in [0, 1, 2, 3, 4, 5, 6, 9, 11, 38, 39, 40, 10] {
            towards(&mut self.u[i], &self.target[i], f)
        }
        self.hearing(dt);
        if let Some(hold) = self.hold {
            let goal = flag(hold.hands);
            self.grip.speed += ((goal - self.grip.value) * 95.0 - self.grip.speed * 15.0) * dt;
            self.grip.value = if still { goal } else { (self.grip.value + self.grip.speed * dt).clamp(0.0, 1.06) };
            let side = if self.u[45][3] == 0.0 { hold.side } else { self.u[45][2] + (hold.side - self.u[45][2]) * f };
            // The hand moves the window as often as the system says; he goes after it at the pace of his own frames.
            if still || self.u[45][3] == 0.0 { self.duck.settle(hold.duck) } else { self.duck.glide(hold.duck, 26.0, dt) }
            self.u[44][1] = self.duck.value;
            self.u[45] = [hold.edge, self.grip.value.min(1.0), side, ((84.0 - hold.edge) / 24.0).clamp(0.01, 1.0)];
        } else {
            self.u[45] = [0.0; 4];
            self.u[44][1] = 0.0
        }
        // Slow the breath without jumping its phase. A successful turn gets one nod.
        if !still {
            self.breath += dt * (2.0 - 0.85 * self.u[10][2])
        }
        self.completion = if still { 0.0 } else { (self.completion - dt / 0.72).max(0.0) };
        let smile = (PI * self.completion).sin();
        // The colours arrive slowly: a task is seen in them, never in the outline.
        self.flowing = if still { 0.0 } else { self.flowing + (self.target[41][3] - self.flowing) * (1.0 - (-dt * 2.2).exp()) };
        self.u[41] = [if still { 0.0 } else { self.breath.sin() }, self.veil, smile * smile, self.flowing];
        if clock - self.blink_start >= 0.22 {
            self.double_blink = !self.double_blink && self.random() < 0.18;
            self.blink_start = clock + if self.double_blink { 0.1 } else { 2.4 + 2.7 * self.random() };
        }
        let elapsed = clock - self.blink_start;
        let openness = if elapsed < 0.0 { 1.0 } else { ((elapsed - 0.06).abs() / if elapsed < 0.06 { 0.06 } else { 0.155 }).min(1.0) };
        self.contact = if still { 0.0 } else { (self.contact - dt * 0.86).max(0.0) };
        let nuzzle = (self.contact * PI).sin();
        let focus = self.activity.and_then(|a| a.gaze(clock - self.activity_start)).unwrap_or(self.gaze);
        for (eye, goal) in self.eyes.iter_mut().zip(focus) {
            if still {
                eye.settle(goal)
            } else {
                eye.pull(goal, 132.0, 19.0, dt);
            }
        }
        let gaze = [self.eyes[0].value, self.eyes[1].value];
        self.accent = (self.accent - dt * 1.45).max(0.0);
        let beat = if self.answering { 0.35 + 0.22 * (clock * 12.0).sin() + 0.15 * (clock * 17.0).sin() } else { 0.0 };
        let emphasis = if still { 0.0 } else { beat.max((self.accent * PI).sin()) };
        // A bass onset pushes the head down. The neck springs back before the next beat.
        let sensitivity = match self.rhythm.section {
            Section::Verse => 0.72,
            Section::BreakDown => 0.56,
            Section::Build => 1.08,
            _ => 1.0,
        };
        let intensity = self.intensity;
        let energy = if still { 0.0 } else { (self.rhythm.level * 1.65).min(1.0) * intensity * sensitivity };
        self.groove += (energy - self.groove) * (1.0 - (-dt * 6.0).exp());
        self.hit *= (-dt * 10.0).exp();
        if self.rhythm.beat != self.last_beat {
            self.last_beat = self.rhythm.beat;
            if self.rhythm.age < 0.18 && !still {
                self.land(clock, sensitivity)
            }
        }
        self.glitch = if still { 0.0 } else { (self.glitch - dt * 2.4).max(0.0) };
        self.glitch_rest -= dt;
        if intensity > 0.0 && self.rhythm.level > 0.003 {
            if self.rhythm.drop > 0.2 && self.rhythm.drop_age < 0.25 && self.rhythm.drop_age < self.last_drop_age {
                self.glitch_rest = 0.0;
                self.flicker(1.0, 1.1);
            }
        } else {
            self.usual_hit = 0.0
        }
        self.last_drop_age = self.rhythm.drop_age;
        let r = &self.rhythm;
        let period = r.period();
        let phase = (r.age / period.max(0.28)).min(1.0);
        let lock = (1.0 - (r.age - period).max(0.0) * 2.8).max(0.0);
        let lean = self.groove * (lock * self.groove_side * (PI * phase * 0.65).cos() + (1.0 - lock) * 0.42 * (clock * 3.8).sin())
            + self.accent_turn * self.hit * 0.34
            + self.groove * 0.14 * (clock * 2.7).sin();
        self.sway.pull(lean, 105.0, 15.0, dt);
        self.nod.pull(0.0, 185.0, 10.0, dt);
        if still {
            self.nod.settle(0.0);
            self.sway.settle(0.0);
            self.groove = 0.0;
            self.hit = 0.0
        }
        let (nod, sway) = (self.nod.value, self.sway.value);
        let high = if still { 0.0 } else { r.treble * intensity };
        self.u[12] = [nod, sway, self.hit, high];
        let age = r.drop_age.min(2.0);
        let burst = if still { 0.0 } else { (1.0 - age / 1.65).max(0.0) * r.drop * intensity };
        let style = r.style as f32;
        self.spin += dt * (1.0 / period.max(0.25)).min(5.0) * PI;
        if self.spin > 2.0 * PI {
            self.spin -= 2.0 * PI
        }
        let swing = (self.spin + style * 0.7).sin();
        let bass = r.bass * intensity;
        self.shoulder.speed += dt * (80.0 * (self.groove * swing * 0.46 - self.shoulder.value) - 11.0 * self.shoulder.speed);
        self.shoulder.value += dt * self.shoulder.speed;
        if still {
            self.shoulder.settle(0.0)
        }
        self.hue += dt * self.groove * (0.06 + 0.14 * bass + 0.19 * high + 0.33 * burst);
        self.hue -= self.hue.floor();
        self.u[30] = [style, self.hue, self.shoulder.value, if still { 0.0 } else { r.peak * intensity }];
        self.u[31] = [self.spin.sin(), self.spin.cos(), bass, if still { 0.0 } else { r.vocal }];
        // Separate release envelopes for the kick, metallic transients and
        // stereo accents. Spring back between beats instead of scaling on RMS.
        if r.detailed && !still && intensity > 0.0 && r.level > 0.003 {
            let detail = [r.sub, r.snare, r.sparkle, r.side].map(|x| x * intensity);
            towards(&mut self.u[33], &detail, 1.0 - (-dt * 28.0).exp());
            towards(&mut self.u[37], &[r.pan, r.hat, r.vocal, r.bass].map(|x| x * intensity), 1.0 - (-dt * 14.0).exp());
            let force = (0.42 * detail[0] + 0.40 * self.hit + 0.91 * burst).min(1.0);
            self.rebound.speed += dt * (155.0 * (force - self.rebound.value) - 15.0 * self.rebound.speed);
            self.rebound.value += dt * self.rebound.speed;
            self.tilt_impulse += (self.groove_side * detail[1] - self.tilt_impulse) * (1.0 - (-dt * 17.0).exp());
            self.u[34] = [self.rebound.value.max(0.0), self.tilt_impulse, self.crest * (1.0 - phase).max(0.0), phase];
            self.u[35] = [(burst + self.hit * 0.19).min(1.0), r.pulse, flag(r.section == Section::Build), 1.0];
        } else {
            self.rebound = Spring::default();
            self.tilt_impulse = 0.0;
            self.crest = 0.0;
            for i in [33, 34, 35, 37] {
                self.u[i] = [0.0; 4]
            }
        }
        self.color_pulse *= (-dt * 3.8).exp();
        self.u[13] = [burst, age, if still { 0.0 } else { self.color_pulse }, if still { 0.0 } else { r.attack * intensity }];
        if burst > 0.0 || self.groove > 0.01 {
            for i in 0..64 {
                let slot = &mut self.u[14 + i / 4][i % 4];
                *slot += (r.trace(i) - *slot) * 0.42
            }
        }
        self.u[7] = [clock, self.morph.value, emphasis, self.groove];
        self.u[38][2] = self.glitch;
        let roll = self.target[8][2] + if still { 0.0 } else { (clock * 1.8).sin() * 0.037 } + sway * 0.38;
        let angle = roll + self.tilt_impulse * 0.24 + nuzzle * 0.22 - gaze[0] * 0.045;
        self.u[8] = [
            gaze[0],
            gaze[1] - nuzzle * 0.3,
            if still { angle } else { self.u[8][2] + (angle - self.u[8][2]) * f },
            if still { 1.0 } else { (openness * (1.0 - 0.83 * nuzzle) * (1.0 - (nod.max(0.0) * 0.52).min(0.76))).max(0.07) },
        ];
    }

    /// A beat arrives.
    fn land(&mut self, clock: f32, sensitivity: f32) {
        let r = &self.rhythm;
        let (beat, style, treble) = (r.beat, r.style, r.treble);
        let drop = if r.drop_age < 0.21 { r.drop } else { 0.0 };
        let weight = 0.32 + r.bass * 0.5 + r.attack * 0.34 + drop * 0.26;
        // A peak stands out from the beats before it, so a steady song never tears.
        if self.usual_hit > 0.0 && weight > self.usual_hit * 1.28 {
            self.flicker(0.7, 2.6)
        }
        self.usual_hit = if self.usual_hit == 0.0 { weight } else { self.usual_hit + (weight - self.usual_hit) * 0.16 };
        self.hit = self.intensity * weight.min(1.08);
        self.crest = self.hit;
        let downbeat = beat % 4 == 1;
        let variation = 0.91 + 0.13 * (clock * 3.1).sin();
        let punch = match style % 4 {
            2 => 0.73,
            1 if !downbeat => 0.60,
            _ => 1.0,
        };
        self.nod.speed = if downbeat { 27.0 } else { 21.0 } * self.hit * variation * punch * sensitivity;
        self.shoulder.speed += if downbeat { 15.0 } else { 9.0 } * self.hit * self.groove_side;
        if downbeat || beat % 7 != 0 {
            self.groove_side *= -1.0
        }
        self.accent_turn = self.groove_side * (0.23 + treble + drop).min(1.0);
        self.color_pulse = self.hit.min(1.0);
    }

    /// The words of a song on his chest: how present the line is, the edges of the word being sung and how far it is.
    /// `dark` asks for dark ink. The picture of the line goes to `Renderer::lyric`.
    pub fn sing(&mut self, line: Option<Sung>) {
        self.u[32] = [0.0; 4];
        let Some(line) = line else { return };
        self.u[32] = [line.presence, line.word.0, line.word.1, line.progress];
        self.u[36] = [flag(line.dark), line.entrance, line.fade, flag(!self.still)];
    }
}

/// One line of a song at one moment. The edges of the word go from 0 to 1 over the picture of the line.
#[derive(Clone, Copy, Debug)]
pub struct Sung {
    pub presence: f32,
    pub word: (f32, f32),
    pub progress: f32,
    pub entrance: f32,
    pub fade: f32,
    pub dark: bool,
}
