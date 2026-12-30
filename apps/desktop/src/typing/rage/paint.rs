//! How each reaction is painted over the words.
use super::*;

/// Overlay element drawn over the composer card while a rage animation is active.
/// Returns `None` at rest or under `reduce_motion` so zero animation frames are requested.
pub fn overlay(
    rage: &mut Rage,
    field: Entity<TextareaState>,
    window: &mut Window,
    cx: &App,
) -> Option<AnyElement> {
    let reduced = cx.reduce_motion();
    let (hit, age) = rage.live(reduced)?;
    let hit = hit.clone();
    if reduced {
        // One calm wakeup when the static tint should fade away; never loops at 60fps.
        let left = (hit.level.reduced_duration() - age).max(0.01);
        let f = field.clone();
        window.spawn(cx, async move |cx| {
            cx.background_executor().timer(Duration::from_secs_f32(left)).await;
            let _ = cx.update(|window, cx| {
                f.update(cx, |_, cx| cx.notify());
                window.refresh();
            });
        }).detach();
        return None;
    }
    let look = Look::of(cx);
    let dark = look.paper.l < 0.5;
    let ink = look.ink;
    let dur = hit.level.duration();
    let frozen = is_frozen();

    Some(
        canvas(
            |_, _, _| (),
            move |card_bounds, _, window, cx| {
                let age = crate::typing::since(hit.started);
                let state = field.read(cx);
                let full = state.value();
                if full.get(hit.range.clone()) != Some(hit.text.as_str()) {
                    if !frozen {
                        window.request_animation_frame();
                    }
                    return;
                }
                let segments = measure_segments(state, &full, &hit.range);
                if segments.is_empty() {
                    return;
                }
                let font = window.text_style().font();
                if age >= dur {
                    if !frozen {
                        window.request_animation_frame();
                    }
                    // Paint cleanly at rest on the boundary frame so hidden words never blink for a frame.
                    if hit.level.hides_text() {
                        for (word, at) in &segments {
                            paint_word(word, *at, point(px(0.0), px(0.0)), ink, &font, window, cx);
                        }
                    }
                    return;
                }
                if !frozen {
                    window.request_animation_frame();
                }
                // Skip painting if the matched line is scrolled completely outside the composer card.
                let Some(union) = union_bounds(&segments) else { return };
                if union.bottom() < card_bounds.top() - px(8.0) || union.top() > card_bounds.bottom() + px(8.0) {
                    return;
                }
                match hit.level {
                    Level::Warm => paint_warm(&segments, union, age, dur, dark, ink, &font, window, cx),
                    Level::Fury => paint_fury(&segments, union, age, dur, hit.seed, dark, ink, &font, window, cx),
                    Level::Cook => paint_cook(&segments, union, age, dur, dark, ink, &font, window, cx),
                    Level::Swarm => paint_swarm(union, age, dur, hit.seed, dark, window),
                    Level::Zerg => paint_zerg(union, age, dur, hit.seed, dark, window),
                    Level::Decode => paint_decode(&segments, age / dur, hit.seed, look.hue, ink, &font, window, cx),
                }
            },
        )
        .absolute()
        .inset_0()
        .into_any_element(),
    )
}

#[cfg(feature = "puppet")]
pub(super) fn is_frozen() -> bool {
    bruh_ui::beat::FROZEN.load(std::sync::atomic::Ordering::Relaxed) != u32::MAX
}
#[cfg(not(feature = "puppet"))]
pub(super) fn is_frozen() -> bool {
    false
}

/// Nivel 1 — Frustración: micro-temblor breve y tinte ámbar/naranja suave sobre la palabra.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_warm(
    segments: &[(SharedString, Bounds<Pixels>)],
    union: Bounds<Pixels>,
    age: f32,
    dur: f32,
    dark: bool,
    ink: Hsla,
    font: &Font,
    window: &mut Window,
    cx: &mut App,
) {
    let t = (age / dur).clamp(0.0, 1.0);
    let decay = (1.0 - t).powf(1.55);
    let dx = (t * 5.5 * TAU).sin() * 2.4 * decay;
    let dy = (t * 7.0 * TAU).cos() * 0.55 * decay;
    let color_env = (t * PI).sin().max(0.0).powf(0.65);
    let accent = Level::Warm.accent(dark);
    let word_color = tint(ink, accent, color_env * 0.92);

    // Subtle warm heat pill behind the matched phrase.
    let aura = color_env * if dark { 0.11 } else { 0.09 };
    if aura > 0.005 {
        let pad_x = px(3.5);
        let pad_y = px(1.0);
        let glow_box = Bounds::new(
            point(union.origin.x - pad_x + px(dx * 0.5), union.origin.y - pad_y + px(dy * 0.5)),
            size(union.size.width + pad_x * 2.0, union.size.height + pad_y * 2.0),
        );
        window.paint_quad(fill(glow_box, accent.opacity(aura)).corner_radii(px(6.0)));
    }

    let offset = point(px(dx), px(dy));
    for (word, at) in segments {
        paint_word(word, *at, offset, word_color, font, window, cx);
    }
}

/// Nivel 2 — Rage fuerte: sacudida marcada + pulso rojo + vapor y chispas rojas subiendo sobre la palabra.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_fury(
    segments: &[(SharedString, Bounds<Pixels>)],
    union: Bounds<Pixels>,
    age: f32,
    dur: f32,
    seed: u64,
    dark: bool,
    ink: Hsla,
    font: &Font,
    window: &mut Window,
    cx: &mut App,
) {
    let t = (age / dur).clamp(0.0, 1.0);
    // Word shakes hard during the first ~70% of the animation, then settles while steam/sparks finish rising.
    let shake_t = (age / 0.48).clamp(0.0, 1.0);
    let shake_decay = (1.0 - shake_t).powf(1.35);
    let dx = (shake_t * 6.5 * TAU).sin() * 4.2 * shake_decay;
    let dy = (shake_t * 9.0 * TAU + 0.85).sin() * 1.35 * shake_decay;

    let color_t = (age / 0.56).clamp(0.0, 1.0);
    let color_env = (color_t * PI).sin().max(0.0).powf(0.55);
    let red = Level::Fury.accent(dark);
    let word_red: Hsla = rgb(if dark { 0xFF645A } else { 0xD7261E }).into();
    let hot_orange: Hsla = rgb(if dark { 0xFF7A45 } else { 0xE64A19 }).into();
    let spark_gold: Hsla = rgb(if dark { 0xFFD166 } else { 0xFF8F00 }).into();
    let word_color = tint(ink, word_red, color_env);

    // 1. Soft crimson heat aura behind the word (subtle so the glowing red letters stay crisp).
    let halo = color_env * if dark { 0.15 } else { 0.11 };
    if halo > 0.005 {
        let pulse = 1.0 + 0.14 * (shake_t * 4.0 * TAU).sin().abs() * shake_decay;
        let pad_x = px(4.5 * pulse);
        let pad_y = px(1.5 * pulse);
        let glow_box = Bounds::new(
            point(union.origin.x - pad_x + px(dx * 0.45), union.origin.y - pad_y + px(dy * 0.45)),
            size(union.size.width + pad_x * 2.0, union.size.height + pad_y * 2.0),
        );
        window.paint_quad(fill(glow_box, red.opacity(halo)).corner_radii(px(6.5)));
    }

    // 2. Slender rising red steam wisps + soft vapor puffs above the word.
    let left = f32::from(union.origin.x);
    let top = f32::from(union.origin.y);
    let width = f32::from(union.size.width).max(18.0);

    for i in 0..3usize {
        let r0 = rand01(seed, i as u64 * 17 + 1);
        let r1 = rand01(seed, i as u64 * 17 + 2);
        let r2 = rand01(seed, i as u64 * 17 + 3);
        let delay = 0.01 + r0 * 0.09;
        let life = 0.54 + r1 * 0.12;
        let u = (age - delay) / life;
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let rise = ease_out(u);
        let fade = (u * 5.0).min(1.0) * (1.0 - u).powf(1.2);
        let alpha = fade * if dark { 0.42 } else { 0.36 };
        if alpha <= 0.01 {
            continue;
        }
        let base_x = left + width * (0.20 + i as f32 * 0.30 + (r2 - 0.5) * 0.08).clamp(0.12, 0.88);
        let base_y = top - 2.0 - rise * (9.0 + r1 * 6.0);
        let tall = 12.0 + rise * (12.0 + r0 * 6.0);
        let amp = 1.6 + r2 * 1.1;
        let phase = r0 * TAU + u * 2.4;

        // Sample a smooth vertical sine wave so the steam never forms sharp hooks.
        let stroke_w = mix(2.2, 1.1, u);
        let mut path = PathBuilder::stroke(px(stroke_w));
        let steps = 8usize;
        let mut tip = point(px(base_x), px(base_y));
        for s in 0..=steps {
            let f = s as f32 / steps as f32;
            let wave = (f * PI * 1.35 + phase).sin() * amp * (0.35 + 0.65 * f);
            let pt = point(px(base_x + wave), px(base_y - tall * f));
            if s == 0 {
                path.move_to(pt);
            } else {
                path.line_to(pt);
            }
            tip = pt;
        }
        let steam_color = tint(hot_orange, red, u * 0.65 + 0.25);
        if let Ok(built) = path.build() {
            window.paint_path(built, steam_color.opacity(alpha));
        }

        // Soft translucent vapor cloud puff near the upper tip.
        let puff_r = mix(2.8, 5.6, rise);
        let puff_box = Bounds::new(
            point(tip.x - px(puff_r), tip.y - px(puff_r)),
            size(px(puff_r * 2.0), px(puff_r * 2.0)),
        );
        window.paint_quad(fill(puff_box, steam_color.opacity(alpha * 0.28)).corner_radii(px(puff_r)));
    }

    // 3. Fiery red/orange sparks bursting upward above the word with bright cores and ember trails.
    for i in 0..10usize {
        let r0 = rand01(seed, 200 + i as u64 * 13);
        let r1 = rand01(seed, 200 + i as u64 * 13 + 1);
        let r2 = rand01(seed, 200 + i as u64 * 13 + 2);
        let r3 = rand01(seed, 200 + i as u64 * 13 + 3);
        let delay = r0 * 0.11;
        let life = 0.34 + r1 * 0.22;
        let u = (age - delay) / life;
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let frac = (i as f32 + 0.5) / 10.0;
        let sx = left + width * (0.04 + frac * 0.92 + (r2 - 0.5) * 0.08).clamp(0.0, 1.0);
        let sy = top - 1.0 + r3 * 2.5;
        // Fan upward with lively burst speed and gentle gravity arc.
        let angle = -PI * 0.5 + (frac - 0.5) * 1.25 + (r2 - 0.5) * 0.38;
        let speed = 52.0 + r3 * 42.0;
        let vx = angle.cos() * speed;
        let vy = angle.sin() * speed;
        let dt = u * life;
        let grav = 85.0;
        let x = sx + vx * dt;
        let y = sy + vy * dt + 0.5 * grav * dt * dt;

        // Tapered fiery trail behind the moving spark.
        let tail_dt = (dt - 0.042).max(0.0);
        let tx = sx + vx * tail_dt;
        let ty = sy + vy * tail_dt + 0.5 * grav * tail_dt * tail_dt;

        let alpha = (u * 9.0).min(1.0) * (1.0 - u).powf(1.25);
        if alpha <= 0.01 {
            continue;
        }
        let trail_col = tint(hot_orange, red, (u * 1.1).min(1.0));
        let core_col = tint(spark_gold, red, (u * 1.15).min(1.0));

        let mut streak = PathBuilder::stroke(px(mix(1.7, 0.75, u)));
        streak.move_to(point(px(tx), px(ty)));
        streak.line_to(point(px(x), px(y)));
        if let Ok(built) = streak.build() {
            window.paint_path(built, trail_col.opacity(alpha * 0.80));
        }

        // Soft red outer glow + crisp hot ember core.
        let glow_d = mix(5.8, 2.4, u);
        let glow_box = Bounds::new(point(px(x - glow_d * 0.5), px(y - glow_d * 0.5)), size(px(glow_d), px(glow_d)));
        window.paint_quad(fill(glow_box, red.opacity(alpha * 0.34)).corner_radii(px(glow_d * 0.5)));

        let dot = mix(3.0, 1.3, u);
        let dot_box = Bounds::new(point(px(x - dot * 0.5), px(y - dot * 0.5)), size(px(dot), px(dot)));
        window.paint_quad(fill(dot_box, core_col.opacity(alpha)).corner_radii(px(dot * 0.5)));
    }

    // 4. Shaking word itself, with a subtle red bloom pass at peak intensity.
    let offset = point(px(dx), px(dy));
    let bloom = color_env * if dark { 0.22 } else { 0.12 };
    for (word, at) in segments {
        if bloom > 0.02 && t < 0.75 {
            for (bx, by) in [(-0.75, 0.0), (0.75, 0.0)] {
                paint_word(word, *at, offset + point(px(bx), px(by)), red.opacity(bloom), font, window, cx);
            }
        }
        paint_word(word, *at, offset, word_color, font, window, cx);
    }
}

/// Cocina — barrido cálido naranja de derecha a izquierda sobre las letras + un hilito de vapor subiendo.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_cook(
    segments: &[(SharedString, Bounds<Pixels>)],
    union: Bounds<Pixels>,
    age: f32,
    dur: f32,
    dark: bool,
    ink: Hsla,
    font: &Font,
    window: &mut Window,
    cx: &mut App,
) {
    let t = (age / dur).clamp(0.0, 1.0);
    // Warm sweep travels right-to-left across the word while keeping typography completely crisp and still.
    let center = mix(1.22, -0.22, t);
    let half_w = 0.36;
    let edge_fade = (t * 8.0).min(1.0) * ((1.0 - t) * 7.0).min(1.0);
    let orange: Hsla = rgb(if dark { 0xFF7B29 } else { 0xEA580C }).into();
    let bright: Hsla = rgb(if dark { 0xFF6B1A } else { 0xC2410C }).into();

    let total_chars: usize = segments.iter().map(|(w, _)| w.chars().count()).sum();
    let denom = total_chars.saturating_sub(1).max(1) as f32;
    let mut char_idx = 0usize;

    for (word, at) in segments {
        let mut runs = Vec::with_capacity(word.chars().count());
        for ch in word.chars() {
            let pos = if total_chars <= 1 { 0.5 } else { char_idx as f32 / denom };
            char_idx += 1;
            let dist = ((pos - center) / half_w).abs().min(1.0);
            let wave = ((1.0 + (dist * PI).cos()) * 0.5).powf(0.85) * edge_fade;
            let warm = tint(orange, bright, wave);
            let color = tint(ink, warm, wave);
            runs.push(TextRun {
                len: ch.len_utf8(),
                font: font.clone(),
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            });
        }
        let line = window.text_system().shape_line(word.clone(), text::LEAD, &runs, None);
        let _ = line.paint(at.origin, at.size.height, TextAlign::Left, None, window, cx);
    }

    // Single slender S-shaped orange-coral steam wisp curling up from the upper-right middle of the word.
    let u = (age - 0.04) / (dur * 0.88);
    if (0.0..=1.0).contains(&u) {
        let rise = ease_out(u);
        let alpha = (u * 5.5).min(1.0) * (1.0 - u).powf(1.35) * if dark { 0.88 } else { 0.82 };
        if alpha > 0.01 {
            let left = f32::from(union.origin.x);
            let top = f32::from(union.origin.y);
            let width = f32::from(union.size.width).max(16.0);
            let base_x = left + width * 0.62;
            let base_y = top + 3.0 - rise * 5.2;
            let tall = 8.8 + rise * 3.0;
            let phase = 0.5 + u * 2.2;
            let mut path = PathBuilder::stroke(px(mix(1.75, 1.15, u)));
            let steps = 10usize;
            for s in 0..=steps {
                let f = s as f32 / steps as f32;
                let wave = (f * TAU * 0.85 + phase).sin() * 1.9;
                let pt = point(px(base_x + wave), px(base_y - tall * f));
                if s == 0 {
                    path.move_to(pt);
                } else {
                    path.line_to(pt);
                }
            }
            let steam_col: Hsla = rgb(if dark { 0xE86A3B } else { 0xD9531E }).into();
            if let Ok(built) = path.build() {
                window.paint_path(built, steam_col.opacity(alpha));
            }
        }
    }
}

/// Enjambre — 7 cursores blancos (3 arriba, 4 abajo) rodeando, picando y soltando la frase.
pub(super) fn paint_swarm(
    union: Bounds<Pixels>,
    age: f32,
    dur: f32,
    seed: u64,
    dark: bool,
    window: &mut Window,
) {
    let t = (age / dur).clamp(0.0, 1.0);
    let left = f32::from(union.origin.x);
    let top = f32::from(union.origin.y);
    let width = f32::from(union.size.width);
    let height = f32::from(union.size.height);
    let mid_x = left + width * 0.5;
    let mid_y = top + height * 0.5;
    let span = width.max(54.0);
    let span_left = mid_x - span * 0.5;
    let launch_x = left + width - 3.0;

    // 3 cursors along the top edge, 4 along the bottom edge (matching the reference choreography).
    let slots: [(f32, f32, f32); 7] = [
        // (horizontal fraction, row -1=top/+1=bottom, slight vertical stagger)
        (0.16, -1.0, 0.5),
        (0.50, -1.0, 1.8),
        (0.84, -1.0, 0.2),
        (0.06, 1.0, 1.6),
        (0.35, 1.0, 0.0),
        (0.65, 1.0, 2.0),
        (0.94, 1.0, 0.6),
    ];

    let fill_col: Hsla = rgb(0xFFFFFF).into();
    let edge_col: Hsla = rgb(if dark { 0x141418 } else { 0x18181B }).into();
    let tick_col: Hsla = rgb(if dark { 0xF4F4F5 } else { 0x3F3F46 }).into();

    for (i, &(frac, row, stagger)) in slots.iter().enumerate() {
        let r0 = rand01(seed, 400 + i as u64 * 11);
        let r1 = rand01(seed, 400 + i as u64 * 11 + 1);
        let delay = r0 * 0.04;
        let u = ((t - delay) / (1.0 - delay)).clamp(0.0, 1.0);
        if u <= 0.0 {
            continue;
        }

        // 1. Spread out from the right side of the phrase to surround it.
        let spread = ease_out((u / 0.26).min(1.0));
        // 2. Quick inward poke/click against the word around mid-animation.
        let poke = if (0.34..=0.62).contains(&u) {
            (((u - 0.34) / 0.28) * PI).sin().max(0.0).powf(0.8)
        } else {
            0.0
        };
        // 3. Gentle pullback and clean fade-out at the end.
        let exit = ((u - 0.70) / 0.30).clamp(0.0, 1.0);
        let alpha = (u * 10.0).min(1.0) * (1.0 - exit).powf(1.25);
        if alpha <= 0.01 {
            continue;
        }

        let hover_x = span_left + span * frac + (r1 - 0.5) * 2.5;
        let hover_y = if row < 0.0 {
            top - 2.2 - stagger
        } else {
            top + height + 3.8 + stagger
        };

        // Top cursors aim down-right (~62°..95°); bottom cursors aim up-left (~-118°..-88°).
        let aim_angle = if row < 0.0 {
            mix(1.12, 1.62, 1.0 - frac) + (r1 - 0.5) * 0.10
        } else {
            mix(-1.98, -1.62, frac) + (r1 - 0.5) * 0.10
        };
        let launch_angle = if row < 0.0 { PI - 0.25 } else { -PI * 0.65 };
        let angle = mix(launch_angle, aim_angle, spread);

        let base_x = mix(launch_x, hover_x, spread);
        let base_y = mix(mid_y + row * 4.5, hover_y, spread);
        let lunge = poke * 5.8 - exit * 2.4;
        let tip_x = base_x + angle.cos() * lunge;
        let tip_y = base_y + angle.sin() * lunge;
        let scale = mix(0.72, 1.0, spread);

        paint_cursor_arrow(
            tip_x,
            tip_y,
            angle,
            scale,
            fill_col.opacity(alpha),
            edge_col.opacity(alpha * if dark { 0.72 } else { 0.90 }),
            if dark { 0.75 } else { 0.95 },
            window,
        );

        // Subtle micro-click ticks right at the tip during peak poke.
        if poke > 0.62 {
            let click_a = ((poke - 0.62) / 0.38) * alpha * 0.65;
            for k in -1..=1 {
                let a = angle + k as f32 * 0.65;
                let mut tick = PathBuilder::stroke(px(0.95));
                tick.move_to(point(px(tip_x + a.cos() * 1.4), px(tip_y + a.sin() * 1.4)));
                tick.line_to(point(px(tip_x + a.cos() * 3.4), px(tip_y + a.sin() * 3.4)));
                if let Ok(built) = tick.build() {
                    window.paint_path(built, tick_col.opacity(click_a));
                }
            }
        }
    }
}

/// Draw a crisp UI pointer arrow whose tip sits at `(tip_x, tip_y)` pointing along `angle`.
pub(super) fn paint_cursor_arrow(
    tip_x: f32,
    tip_y: f32,
    angle: f32,
    scale: f32,
    fill_color: Hsla,
    stroke_color: Hsla,
    stroke_width: f32,
    window: &mut Window,
) {
    let (s, c) = angle.sin_cos();
    let xf = |lx: f32, ly: f32| {
        let sx = lx * scale;
        let sy = ly * scale;
        point(px(tip_x + sx * c - sy * s), px(tip_y + sx * s + sy * c))
    };
    let pts: [(f32, f32); 7] = [
        (0.0, 0.0),
        (-7.4, -3.9),
        (-5.3, -1.05),
        (-9.6, -0.85),
        (-9.6, 0.85),
        (-5.3, 1.05),
        (-7.4, 3.9),
    ];
    let trace = |mut path: PathBuilder| {
        path.move_to(xf(pts[0].0, pts[0].1));
        for &(lx, ly) in &pts[1..] {
            path.line_to(xf(lx, ly));
        }
        path.close();
        path.build().ok()
    };
    if let Some(body) = trace(PathBuilder::fill()) {
        window.paint_path(body, fill_color);
    }
    if let Some(edge) = trace(PathBuilder::stroke(px(stroke_width))) {
        window.paint_path(edge, stroke_color);
    }
}

/// Zerg — 4 pequeños zerglings morados con alas crema correteando arriba y abajo de la frase.
pub(super) fn paint_zerg(
    union: Bounds<Pixels>,
    age: f32,
    dur: f32,
    seed: u64,
    dark: bool,
    window: &mut Window,
) {
    let t = (age / dur).clamp(0.0, 1.0);
    let left = f32::from(union.origin.x);
    let top = f32::from(union.origin.y);
    let width = f32::from(union.size.width);
    let height = f32::from(union.size.height);
    let mid_x = left + width * 0.5;
    let mid_y = top + height * 0.5;
    let span = width.max(46.0);

    // 2 zerglings above (splaying slightly outward) and 2 below (huddling inward).
    let critters: [(f32, f32, f32); 4] = [
        // (side -1=left/+1=right, row -1=top/+1=bottom, x_offset_ratio)
        (-1.0, -1.0, 0.27),
        (1.0, -1.0, 0.27),
        (-1.0, 1.0, 0.24),
        (1.0, 1.0, 0.24),
    ];

    for (i, &(side, row, ratio)) in critters.iter().enumerate() {
        let r0 = rand01(seed, 700 + i as u64 * 19);
        let delay = r0 * 0.05;
        let u = ((t - delay) / (1.0 - delay)).clamp(0.0, 1.0);
        if u <= 0.0 {
            continue;
        }

        let emerge = ease_out((u / 0.18).min(1.0));
        let exit = ((u - 0.72) / 0.28).clamp(0.0, 1.0);
        let alpha = (u * 8.5).min(1.0) * (1.0 - exit).powf(1.2);
        if alpha <= 0.01 {
            continue;
        }

        let stride = u * 5.2 * TAU + i as f32 * 1.45;
        let scurry_progress = ((u - 0.15) / 0.58).clamp(0.0, 1.0);
        // Top pair fans slightly outward; bottom pair scurries slightly inward toward center.
        let drift_x = if row < 0.0 {
            side * (3.2 * scurry_progress)
        } else {
            -side * (2.6 * scurry_progress)
        };
        let home_x = mid_x + side * span * ratio + drift_x;
        let home_y = if row < 0.0 {
            top - 2.8 - stride.sin().abs() * 1.2
        } else {
            top + height + 4.2 + stride.cos().abs() * 1.2
        };

        // Lunge slightly toward the text right before fading out.
        let lunge = exit * 5.0;
        let x = mix(mid_x + side * span * 0.14, home_x, emerge) - side * lunge * 0.45;
        let y = mix(mid_y + row * 3.0, home_y, emerge) - row * lunge * 0.75;
        let scale = mix(0.38, 1.0, emerge) * mix(1.0, 0.82, exit);
        let tilt = if row < 0.0 {
            side * 0.18 * scurry_progress + (stride * 0.5).sin() * 0.09
        } else {
            -side * 0.10 * scurry_progress + (stride * 0.5).cos() * 0.09
        };

        paint_zergling(x, y, scale, tilt, side, stride, alpha, dark, window);
    }
}

/// Draw a tiny stylized purple zergling with scurrying legs and pale curved sickle wings.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_zergling(
    cx: f32,
    cy: f32,
    scale: f32,
    angle: f32,
    flip_x: f32,
    stride: f32,
    alpha: f32,
    dark: bool,
    window: &mut Window,
) {
    let (s, c) = angle.sin_cos();
    let xf = |lx: f32, ly: f32| {
        let sx = lx * flip_x * scale;
        let sy = ly * scale;
        point(px(cx + sx * c - sy * s), px(cy + sx * s + sy * c))
    };

    let leg_col: Hsla = rgb(if dark { 0xA855F7 } else { 0x6B21A8 }).into();
    let body_dark: Hsla = rgb(if dark { 0x6D28D9 } else { 0x581C87 }).into();
    let body_hi: Hsla = rgb(if dark { 0x9333EA } else { 0x7E22CE }).into();
    let horn_edge: Hsla = rgb(0x3B0764).into();
    let horn_col: Hsla = rgb(if dark { 0xF6D7A7 } else { 0xEAB308 }).into();
    let eye_col: Hsla = rgb(if dark { 0xFEF08A } else { 0xF43F5E }).into();

    let step = stride.sin();
    let wing_lift = (stride * 0.5).cos() * 0.55;

    // 1. Four animated spindly insectoid legs scurrying underneath.
    let legs = [
        ((-3.0, 0.8), (-5.4, 2.2 + step * 1.1), (-6.7, 4.6 + step * 0.9)),
        ((-1.5, 1.4), (-2.7, 3.1 - step * 1.0), (-3.1, 5.1 - step * 0.8)),
        ((1.5, 1.4), (2.7, 3.1 + step * 1.0), (3.1, 5.1 + step * 0.8)),
        ((3.0, 0.8), (5.4, 2.2 - step * 1.1), (6.7, 4.6 - step * 0.9)),
    ];
    for (root, knee, foot) in legs {
        let mut p = PathBuilder::stroke(px((1.2 * scale).max(0.75)));
        p.move_to(xf(root.0, root.1));
        p.line_to(xf(knee.0, knee.1));
        p.line_to(xf(foot.0, foot.1));
        if let Ok(built) = p.build() {
            window.paint_path(built, leg_col.opacity(alpha * 0.95));
        }
    }

    // 2. Hunched purple carapace body.
    let trace_body = |mut p: PathBuilder| {
        p.move_to(xf(0.0, 2.9));
        p.line_to(xf(-3.7, 1.7));
        p.line_to(xf(-4.7, -0.7));
        p.curve_to(xf(0.0, -2.9), xf(-2.6, -2.9));
        p.curve_to(xf(4.7, -0.7), xf(2.6, -2.9));
        p.line_to(xf(3.7, 1.7));
        p.close();
        p.build().ok()
    };
    if let Some(body) = trace_body(PathBuilder::fill()) {
        window.paint_path(body, body_dark.opacity(alpha));
    }
    if !dark && let Some(outline) = trace_body(PathBuilder::stroke(px(0.75))) {
        window.paint_path(outline, horn_edge.opacity(alpha * 0.65));
    }

    // Brighter upper carapace ridge.
    let mut ridge = PathBuilder::fill();
    ridge.move_to(xf(-3.1, -0.3));
    ridge.curve_to(xf(3.1, -0.3), xf(0.0, -2.5));
    ridge.line_to(xf(2.1, 0.9));
    ridge.line_to(xf(-2.1, 0.9));
    ridge.close();
    if let Ok(built) = ridge.build() {
        window.paint_path(built, body_hi.opacity(alpha * 0.92));
    }

    // 3. Signature curved pale-cream / golden sickle wings arching over the carapace.
    let horns = [
        ((-1.0, -1.1), (-3.8, -4.9 - wing_lift), (-6.3, -3.4 - wing_lift)),
        ((1.0, -1.1), (3.8, -4.9 + wing_lift), (6.3, -3.4 + wing_lift)),
    ];
    for (start, ctrl, tip) in horns {
        if !dark {
            let mut shadow = PathBuilder::stroke(px((2.35 * scale).max(1.2)));
            shadow.move_to(xf(start.0, start.1));
            shadow.curve_to(xf(tip.0, tip.1), xf(ctrl.0, ctrl.1));
            if let Ok(built) = shadow.build() {
                window.paint_path(built, horn_edge.opacity(alpha * 0.65));
            }
        }
        let mut wing = PathBuilder::stroke(px((1.55 * scale).max(0.95)));
        wing.move_to(xf(start.0, start.1));
        wing.curve_to(xf(tip.0, tip.1), xf(ctrl.0, ctrl.1));
        if let Ok(built) = wing.build() {
            window.paint_path(built, horn_col.opacity(alpha));
        }
    }

    // 4. Tiny glowing eyes near the front snout.
    let eye_r = (0.9 * scale).max(0.6);
    for ex in [-1.5, 1.5] {
        let p = xf(ex, 0.85);
        let box_b = Bounds::new(
            point(p.x - px(eye_r), p.y - px(eye_r)),
            size(px(eye_r * 2.0), px(eye_r * 2.0)),
        );
        window.paint_quad(fill(box_b, eye_col.opacity(alpha)).corner_radii(px(eye_r)));
    }
}

/// What a letter goes through before it is itself: the same signs the corners of the window are woven with, and a few of code.
pub(super) const CIPHER: &[u8] = b"#%x*+=<>/{}01";
/// How many times a letter changes in the whole effect.
pub(super) const TURNS: f32 = 14.0;

/// What the letter in `place` (0 the first, 1 the last) shows at `t`: a sign of the cipher, or itself and how fresh it is, from 1 to 0.
pub(super) fn deciphered(place: f32, index: usize, t: f32, seed: u64) -> Result<f32, char> {
    let luck = rand01(seed, index as u64);
    let solved = 0.20 + 0.50 * place + 0.08 * luck;
    if t >= solved { return Ok(1.0 - ((t - solved) / 0.22).min(1.0)); }
    // Each one turns at its own moment, so that the word shimmers and does not blink.
    let turn = (t * TURNS + luck).floor() as u64;
    let sign = (rand01(seed ^ 0xDEC0, index as u64 * 64 + turn) * CIPHER.len() as f32) as usize;
    Err(CIPHER[sign.min(CIPHER.len() - 1)] as char)
}

/// Técnicas — cada letra gira por signos en su propio sitio y se descifra de izquierda a derecha.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_decode(
    segments: &[(SharedString, Bounds<Pixels>)],
    t: f32,
    seed: u64,
    accent: Hsla,
    ink: Hsla,
    font: &Font,
    window: &mut Window,
    cx: &mut App,
) {
    let last = segments.iter().map(|(w, _)| w.chars().count()).sum::<usize>().saturating_sub(1).max(1) as f32;
    let mut index = 0usize;
    for (word, at) in segments {
        let run = |len: usize, color: Hsla| TextRun { len, font: font.clone(), color, background_color: None, underline: None, strikethrough: None };
        // The word keeps its own spacing whatever its letters show, so nothing around it moves.
        let whole = window.text_system().shape_line(word.clone(), text::LEAD, &[run(word.len(), ink)], None);
        for (from, c) in word.char_indices() {
            let (left, right) = (whole.x_for_index(from), whole.x_for_index(from + c.len_utf8()));
            let (shown, color) = match deciphered(index as f32 / last, index, t, seed) {
                Ok(fresh) => (c, tint(ink, accent, fresh)),
                Err(sign) => (sign, accent.opacity(0.75)),
            };
            index += 1;
            let line = window.text_system().shape_line(shown.to_string().into(), text::LEAD, &[run(shown.len_utf8(), color)], None);
            let aside = if shown == c { px(0.0) } else { (right - left - line.width()) / 2.0 };
            let _ = line.paint(at.origin + point(left + aside, px(0.0)), at.size.height, TextAlign::Left, None, window, cx);
        }
    }
}

pub(super) fn paint_word(
    word: &SharedString,
    at: Bounds<Pixels>,
    offset: Point<Pixels>,
    color: Hsla,
    font: &Font,
    window: &mut Window,
    cx: &mut App,
) {
    let run = TextRun {
        len: word.len(),
        font: font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(word.clone(), text::LEAD, &[run], None);
    let _ = line.paint(at.origin + offset, at.size.height, TextAlign::Left, None, window, cx);
}

/// Measure the matched range as single-line word segments (or per-character if a long word wraps).
pub(super) fn measure_segments(
    state: &TextareaState,
    full: &str,
    range: &Range<usize>,
) -> Vec<(SharedString, Bounds<Pixels>)> {
    let Some(slice) = full.get(range.clone()) else {
        return vec![];
    };
    // If the entire matched phrase sits cleanly on one line, paint it as a single shaped run.
    if let Some(whole) = state.range_to_bounds(range)
        && state
            .range_to_bounds(&(range.start..range.start))
            .is_none_or(|first| whole.size.height <= first.size.height * 1.5)
    {
        return vec![(slice.to_owned().into(), whole)];
    }
    // Otherwise split by whitespace (and by character if a word itself wraps across lines).
    let mut out = vec![];
    let mut word_start: Option<usize> = None;
    let push_word = |out: &mut Vec<(SharedString, Bounds<Pixels>)>, start: usize, end: usize| {
        let r = start..end;
        let Some(at) = state.range_to_bounds(&r) else { return };
        if state
            .range_to_bounds(&(start..start))
            .is_some_and(|first| at.size.height > first.size.height * 1.5)
        {
            for (i, c) in full[r.clone()].char_indices() {
                let lr = start + i..start + i + c.len_utf8();
                if let Some(here) = state.range_to_bounds(&lr).filter(|b| b.size.width > px(0.0)) {
                    out.push((c.to_string().into(), here));
                }
            }
        } else {
            out.push((full[r].to_owned().into(), at));
        }
    };
    for (rel, c) in slice.char_indices() {
        let abs = range.start + rel;
        if c.is_whitespace() {
            if let Some(s) = word_start.take() {
                push_word(&mut out, s, abs);
            }
        } else if word_start.is_none() {
            word_start = Some(abs);
        }
    }
    if let Some(s) = word_start {
        push_word(&mut out, s, range.end);
    }
    out
}

pub(super) fn union_bounds(segments: &[(SharedString, Bounds<Pixels>)]) -> Option<Bounds<Pixels>> {
    let first = segments.first()?.1;
    let mut left = f32::from(first.origin.x);
    let mut top = f32::from(first.origin.y);
    let mut right = f32::from(first.right());
    let mut bottom = f32::from(first.bottom());
    for (_, b) in &segments[1..] {
        left = left.min(f32::from(b.origin.x));
        top = top.min(f32::from(b.origin.y));
        right = right.max(f32::from(b.right()));
        bottom = bottom.max(f32::from(b.bottom()));
    }
    Some(Bounds::new(point(px(left), px(top)), size(px((right - left).max(1.0)), px((bottom - top).max(1.0)))))
}

pub(super) fn hash_seed(text: &str, at: usize) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ (at as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for b in text.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x1000_0000_01b3);
    }
    h
}

pub(super) fn rand01(seed: u64, salt: u64) -> f32 {
    let mut x = seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    ((x >> 40) as f32) / ((1u32 << 24) as f32)
}
