//! Bruh at the top of the card, drawn away from the interface.
use super::*;

/// Interactive state machine for Step 0's live side-notch <-> breaking-characters <-> humanoid showcase.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum MorphPhase {
    Waiting,
    NotchPeek,
    FromNotch,
    Humanoid,
    ToNotch,
    NotchHold,
}

impl MorphPhase {
    pub(super) fn in_notch(self) -> bool {
        matches!(self, Self::NotchPeek | Self::NotchHold)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum HeroMode {
    /// Step 0: full humanoid <-> breaking characters <-> right-edge side notch choreography.
    Showcase,
    /// Steps 1–3: live reactive Orejas head floating calmly in the top silk canopy.
    MiniFace,
}

pub(super) struct HeroWish {
    pub(super) mode: HeroMode,
    pub(super) mood: Mood,
    pub(super) panel: (f32, f32),
    pub(super) scale: f32,
    pub(super) look: [f32; 2],
    pub(super) still: bool,
    pub(super) adaptive: bool,
    pub(super) trigger: Option<HeroCmd>,
    pub(super) started: bool,
    pub(super) closed: bool,
}

#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum HeroCmd {
    Toggle,
    ToNotch,
    ToHumanoid,
    Poke,
}

pub(super) struct HeroFrame {
    pub(super) figure: Option<(Vec<u8>, u32, u32)>,
    pub(super) rain: Option<(Vec<u8>, u32, u32)>,
    pub(super) tab: Option<(Vec<u8>, u32, u32)>,
    pub(super) mini: Option<(Vec<u8>, u32, u32)>,
    pub(super) phase: MorphPhase,
}

pub(super) fn sample_colours(renderer: &mut Renderer, pose: &Pose) -> Vec<[f32; 4]> {
    let Ok(pixels) = renderer.render(&uniforms(pose, 1.0), CANVAS.0 as u32, CANVAS.1 as u32) else {
        return Vec::new();
    };
    (0..32 * 28)
        .map(|i| {
            let at = (((i / 32) * 6 + 3) * 160 + (i % 32) * 5 + 2) * 4;
            let p = &pixels[at..at + 4];
            let a = p[3] as f32 / 255.0;
            if a > 0.05 {
                [p[2] as f32 / 255.0 / a, p[1] as f32 / 255.0 / a, p[0] as f32 / 255.0 / a, a]
            } else {
                [0.0; 4]
            }
        })
        .collect()
}

pub(super) fn hero_worker(wish: Arc<Mutex<HeroWish>>, active: Arc<AtomicBool>, mut send: mpsc::Sender<HeroFrame>) {
    let Ok(mut renderer) = Renderer::new() else { return };
    let mut him = Figure::new();
    let base_pose = Pose {
        mood: Mood::Warm,
        shape: Shape::Ears,
        palette: LOOKS[0],
        adaptive: true,
        head: false,
        dots: true,
        still: false,
        ..Pose::default()
    };
    him.advance(&Pose { still: true, ..base_pose.clone() }, 0.0);
    let rain_colours = sample_colours(&mut renderer, &base_pose);

    let mut phase = MorphPhase::Waiting;
    let mut phase_at = Instant::now();
    let mut auto_demo_done = false;
    let mut tab_wide = 1.0f32;
    let mut tab_tall = 46.0f32;
    let mut tab_eyes = 0.0f32;
    let mut last = Instant::now();
    let mut due = last;
    let mut born = Instant::now();

    loop {
        if send.is_closed() {
            return;
        }
        if !active.load(Ordering::Relaxed) {
            if wish.lock().unwrap().closed { return; }
            std::thread::park();
            last = Instant::now();
            due = last;
            continue;
        }

        let now = Instant::now();
        let dt = (now - last).as_secs_f32().min(0.05);
        last = now;

        let (mode, mood, panel, scale, look, still, adaptive, trigger, started) = {
            let mut w = wish.lock().unwrap();
            (w.mode, w.mood, w.panel, w.scale.max(1.0), w.look, w.still, w.adaptive, w.trigger.take(), w.started)
        };

        // Steps 1–3: render Orejas's live reactive head cleanly over the silk canopy.
        if mode == HeroMode::MiniFace {
            let s = scale.clamp(1.0, 2.0);
            let mw = (MINI_W * s).round().max(48.0) as u32;
            let mh = (MINI_H * s).round().max(48.0) as u32;
            let pose = Pose {
                mood,
                shape: Shape::Ears,
                palette: if adaptive { mood.colors() } else { LOOKS[0] },
                adaptive,
                head: true,
                dots: true,
                look,
                still,
                ..Pose::default()
            };
            him.advance(&pose, dt);
            let mini = renderer.render(him.uniforms(), mw, mh).ok().map(|mut px| {
                straight(&mut px);
                (px, mw, mh)
            });
            let frame = HeroFrame { figure: None, rain: None, tab: None, mini, phase: MorphPhase::Humanoid };
            if let Err(err) = send.try_send(frame) {
                if err.is_disconnected() {
                    return;
                }
            }
            if still { std::thread::park(); }
            due = (due + Duration::from_millis(33)).max(Instant::now());
            std::thread::park_timeout(due.saturating_duration_since(Instant::now()));
            continue;
        }

        if !started {
            std::thread::park_timeout(Duration::from_millis(40));
            last = Instant::now();
            due = last;
            continue;
        }

        if still && matches!(phase, MorphPhase::NotchPeek | MorphPhase::FromNotch | MorphPhase::ToNotch) {
            phase = MorphPhase::Humanoid;
            phase_at = now;
        }
        if phase == MorphPhase::Waiting {
            phase = if still { MorphPhase::Humanoid } else { MorphPhase::NotchPeek };
            phase_at = now;
            born = now;
        }

        if let Some(cmd) = trigger {
            match cmd {
                HeroCmd::Toggle => {
                    auto_demo_done = true;
                    match phase {
                        MorphPhase::Humanoid | MorphPhase::FromNotch => {
                            phase = if still { MorphPhase::NotchHold } else { MorphPhase::ToNotch };
                            phase_at = now;
                        }
                        MorphPhase::NotchHold | MorphPhase::NotchPeek | MorphPhase::ToNotch | MorphPhase::Waiting => {
                            phase = if still { MorphPhase::Humanoid } else { MorphPhase::FromNotch };
                            phase_at = now;
                            him.poke();
                        }
                    }
                }
                HeroCmd::ToNotch => {
                    auto_demo_done = true;
                    phase = if still { MorphPhase::NotchHold } else { MorphPhase::ToNotch };
                    phase_at = now;
                }
                HeroCmd::ToHumanoid => {
                    auto_demo_done = true;
                    phase = if still { MorphPhase::Humanoid } else { MorphPhase::FromNotch };
                    phase_at = now;
                    him.poke();
                }
                HeroCmd::Poke => {
                    him.poke();
                    if matches!(phase, MorphPhase::Humanoid) && !still {
                        auto_demo_done = true;
                        phase = MorphPhase::ToNotch;
                        phase_at = now;
                    }
                }
            }
        }

        let elapsed = (now - phase_at).as_secs_f32();
        let mut progress = 0.0f32;
        if !still {
            match phase {
                MorphPhase::Waiting => {}
                MorphPhase::NotchPeek => {
                    progress = (elapsed / 0.50).clamp(0.0, 1.0);
                    if elapsed >= 0.50 {
                        phase = MorphPhase::FromNotch;
                        phase_at = now;
                        progress = 0.0;
                    }
                }
                MorphPhase::FromNotch => {
                    progress = (elapsed / TRIP_SECS).clamp(0.0, 1.0);
                    if elapsed >= TRIP_SECS {
                        phase = MorphPhase::Humanoid;
                        phase_at = now;
                        him.poke();
                        progress = 1.0;
                    }
                }
                MorphPhase::Humanoid => {
                    progress = 1.0;
                    // Automatically demonstrate humanoid -> breaking characters -> side notch -> humanoid once.
                    if !auto_demo_done && elapsed >= 1.8 {
                        auto_demo_done = true;
                        phase = MorphPhase::ToNotch;
                        phase_at = now;
                        progress = 0.0;
                    }
                }
                MorphPhase::ToNotch => {
                    progress = (elapsed / TRIP_SECS).clamp(0.0, 1.0);
                    if elapsed >= TRIP_SECS {
                        phase = MorphPhase::NotchHold;
                        phase_at = now;
                        progress = 0.0;
                    }
                }
                MorphPhase::NotchHold => {
                    progress = (elapsed / 0.72).clamp(0.0, 1.0);
                    if elapsed >= 0.72 {
                        phase = MorphPhase::FromNotch;
                        phase_at = now;
                        progress = 0.0;
                    }
                }
            }
        }

        let (veil, rain_time, tab_want_out) = match phase {
            MorphPhase::Waiting => (1.0, None, false),
            MorphPhase::NotchPeek => (1.0, None, true),
            MorphPhase::FromNotch => {
                let v = ((1.0 - progress) / PARTING).clamp(0.0, 1.0);
                (v, Some(1.0 - progress), progress < 0.16)
            }
            MorphPhase::Humanoid => (0.0, None, false),
            MorphPhase::ToNotch => {
                let v = (progress / PARTING).clamp(0.0, 1.0);
                (v, Some(progress), progress >= PARTING)
            }
            MorphPhase::NotchHold => (1.0, None, true),
        };

        let (goal_w, goal_h) = if tab_want_out { (26.0, 88.0) } else { (1.0, 46.0) };
        let goal_eyes = if tab_want_out { 1.0 } else { 0.0 };
        let k = (dt * 14.0).min(1.0);
        tab_wide += (goal_w - tab_wide) * k;
        tab_tall += (goal_h - tab_tall) * k;
        tab_eyes += (goal_eyes - tab_eyes) * (dt * 12.0).min(1.0);

        let tab_img = if tab_wide > 1.5 || tab_eyes > 0.02 {
            let t_sec = (now - born).as_secs_f64();
            let blink_phase = ((now - phase_at).as_secs_f32() - 0.18).max(0.0);
            let open = if still { 1.0 } else { pulse::blink(blink_phase) };
            let tones = pulse::tones(&LOOKS[0].iter().map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>(), t_sec);
            let art = pulse::Art {
                left: false,
                wide: tab_wide,
                tall: tab_tall,
                face: tab_wide * 0.5,
                eye: (8.0, 10.5),
                eyes: tab_eyes.clamp(0.0, 1.0),
                push: (0.0, 0.0),
                swell: 1.0,
                open,
                light: if tab_want_out { 0.62 } else { 0.0 },
                heart: tab_wide * 0.5,
                blobs: [
                    (0.0, TAB_PANEL.1 * 0.35 + (t_sec * 1.4).sin() as f32 * 8.0, 0.9),
                    (0.0, TAB_PANEL.1 * 0.65 + (t_sec * 1.1).cos() as f32 * 8.0, 0.85),
                    (0.0, TAB_PANEL.1 * 0.50, 0.75),
                ],
                tones,
                drift: if still { 0.0 } else { t_sec as f32 },
            };
            let (pixels, w, h) = pulse::paint(&art, TAB_PANEL, scale.min(2.0));
            Some((pixels, w, h))
        } else {
            None
        };

        let fig_scale = scale.min(2.0);
        let fig_w = (FIGURE_W * fig_scale).round().max(32.0) as u32;
        let fig_h = (FIGURE_H * fig_scale).round().max(32.0) as u32;
        let mood = if matches!(phase, MorphPhase::Humanoid) && (now - phase_at).as_secs_f32() < 1.2 {
            Mood::Delighted
        } else {
            Mood::Warm
        };
        let look = if phase == MorphPhase::Humanoid && !still && elapsed < 1.25 {
            let weight = (elapsed / 0.26).min(1.0) * ((1.25 - elapsed) / 0.35).min(1.0);
            [mix(look[0], 0.0, weight), mix(look[1], 0.78, weight)]
        } else { look };
        let pose = Pose {
            mood,
            shape: Shape::Ears,
            palette: if adaptive { mood.colors() } else { LOOKS[0] },
            adaptive,
            head: false,
            dots: true,
            look,
            veil,
            still,
            ..Pose::default()
        };
        him.advance(&pose, dt);
        let figure_img = if veil < 0.995 {
            renderer.render(him.uniforms(), fig_w, fig_h).ok().map(|mut px| {
                straight(&mut px);
                (px, fig_w, fig_h)
            })
        } else {
            None
        };

        let rain_img = rain_time.and_then(|rt| {
            let pw = panel.0.max(240.0);
            let ph = panel.1.max(160.0);
            let body_left = (pw - FIGURE_W) * 0.5;
            let body_top = (ph - FIGURE_H) * 0.5 + 14.0;
            let trip = Trip {
                panel: (pw, ph),
                time: rt,
                body: [body_left, body_top, FIGURE_W, FIGURE_H],
                goal: (pw - 10.0, ph * 0.50),
                spread: 0.85,
                mono: false,
                colours: rain_colours.clone(),
            };
            let rs = scale.min(1.5);
            let rw = (pw * rs).round().max(64.0) as u32;
            let rh = (ph * rs).round().max(64.0) as u32;
            renderer.rain(&trip, rw, rh).ok().map(|mut px| {
                straight(&mut px);
                (px, rw, rh)
            })
        });

        let frame = HeroFrame {
            figure: figure_img,
            rain: rain_img,
            tab: tab_img,
            mini: None,
            phase,
        };
        if let Err(err) = send.try_send(frame) {
            if err.is_disconnected() {
                return;
            }
        }

        if still { std::thread::park(); }
        let step_ms = if rain_time.is_some() || tab_want_out || him.moving() { 16 } else { 33 };
        due = (due + Duration::from_millis(step_ms)).max(Instant::now());
        std::thread::park_timeout(due.saturating_duration_since(Instant::now()));
    }
}
