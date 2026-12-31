// Silk lit from below for Bruh's full-screen start splash and in-app onboarding hero: the same
// folds as the cards of the website (`apps/web/src/backdrop/silk.glsl`), with their thread of
// light, their soft hollow, their embers over violet and their grain.
// Supports three continuous modes from the same clock:
//   1. Full-screen splash: blooms radially in greys out of the logo, sweeps into Bruh's colours.
//   2. Morph-to-card exit: contracts smoothly with rounded corners straight into the in-app
//      onboarding modal rect while melting its lower half into the card surface and revealing
//      the blurred fresh app around it.
//   3. Live onboarding banner: continues the exact same flowing silk wave as the upper luminous
//      canopy of the in-app onboarding card.
struct Silk {
    frame: vec4f,   // width, height (points), scale, elapsed seconds
    look: vec4f,    // pointer x, y (-1..1), pointer activity (0..1), dark mode (0 light, 1 dark)
    beat: vec4f,    // entrance reveal (0..1), exit progress (0..1), motion (0 still, 1 alive), colour wave (0..1)
    card: vec4f,    // morph destination rect in UV space: center_x, center_y, half_w, half_h
    card_fx: vec4f, // morph_mode (0..1), corner_radius_pt, banner_mode (0..1), banner_fade_y (0..1)
};
@group(0) @binding(0) var<uniform> u: Silk;

struct Raster { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn silk_vertex(@builtin(vertex_index) i: u32) -> Raster {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Raster(vec4f(uv * vec2f(2., -2.) + vec2f(-1., 1.), 0., 1.), uv);
}

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = saturate((x - a) / (b - a));
    return t * t * (3. - 2. * t);
}

// Integer hash so filmic dithering stays isotropic across GPU vendors without column banding.
fn hash(p: vec2f) -> f32 {
    var h = bitcast<u32>(i32(floor(p.x))) * 1597334677u ^ bitcast<u32>(i32(floor(p.y))) * 3812015801u;
    h = (h ^ (h >> 15u)) * 2246822519u;
    h = h ^ (h >> 13u);
    return f32(h >> 8u) / 16777216.;
}

// One fold, from the thread into the hollow and back to the edge. Both sides meet at .82, so the
// repeat has no seam.
fn pleat(x: f32, soft: f32) -> f32 {
    let s = fract(x);
    let crease = (s - .8) * 34.;
    let back = 1. - s;
    var cloth = (mix(.1, .3, s) + .5 * ss(.46 - soft, .46 + soft, s)) * (1. - .62 / (1. + crease * crease));
    cloth = mix(cloth, .42, 1. - ss(0., .16, back));
    return cloth + .4 * exp(-back * 26.) + .72 * exp(-s * 48.);
}

// The cloth at aspect-corrected coords p (centre 0,0): how much light each point gives back, and
// a slow swell without creases for the edges that travel over it.
fn drape(p: vec2f, t: f32, ptr: vec2f, ptr_on: f32, unfurl: f32) -> vec2f {
    // Satin gives way around the pointer.
    let dp = p - ptr;
    let touch = exp(-dot(dp, dp) * 3.5) * ptr_on;
    var q = vec2f(p.x + .86, .5 - p.y) * 1.06 + dp * touch * .16;
    q += .28 * vec2f(sin(q.y * 2.5 + t), cos(q.x * 1.9 - t * .8));
    q += .11 * vec2f(sin(q.y * 3.9 - t * 1.3 + 1.7), cos(q.x * 3.1 + t + .6));
    let soft = mix(.05, .3, .5 + .5 * sin(q.y * 3.2 + t * .7));
    let across = q.x * 1.36 + q.y * .5 - t * .1 + unfurl * .16;
    let swell = sin(across * 3.1 + 1.2) * .62 + sin(q.y * 2.3 - t) * .3;
    return vec2f(pleat(across, soft), swell);
}

// Night: black, wine, rose, ember and candle.
fn ember(v: f32) -> vec3f {
    var c = mix(vec3f(.012, .008, .020), vec3f(.169, .059, .271), ss(0., .16, v));
    c = mix(c, vec3f(.678, .192, .400), ss(.12, .46, v));
    c = mix(c, vec3f(1.000, .541, .290), ss(.42, .86, v));
    return mix(c, vec3f(1.000, .839, .569), ss(.84, 1.2, v));
}

// Day: the same cloth in the morning, from milk to lilac, rose and apricot.
fn dawn(v: f32) -> vec3f {
    var c = mix(vec3f(1.000, .984, .973), vec3f(.868, .784, .988), ss(.02, .24, v));
    c = mix(c, vec3f(.940, .520, .700), ss(.20, .52, v));
    c = mix(c, vec3f(1.000, .690, .478), ss(.48, .88, v));
    return mix(c, vec3f(1.000, .894, .722), ss(.86, 1.2, v));
}

@fragment fn silk_fragment(in: Raster) -> @location(0) vec4f {
    let aspect = u.frame.x / max(u.frame.y, 1.);
    let motion = u.beat.z;
    let t = mix(2.1, u.frame.w, motion);
    let reveal = u.beat.x;
    let exit_p = u.beat.y;
    let hue_wave = u.beat.w;
    let dark = u.look.w;

    let morph_mode = u.card_fx.x;
    let banner_mode = u.card_fx.z;
    let fade_y = max(u.card_fx.w, .30);

    // --- Morph geometry (only active during splash exit into the in-app onboarding card) ---
    let px_pos = in.uv * u.frame.xy;
    // Ease into the pull for a few frames, then settle before the live card takes over.
    let pull = saturate(exit_p / .78) * morph_mode;
    let morph = 1. - pow(1. - pull * ss(0., .27, pull), 2.45);
    let start_center = u.frame.xy * .5;
    let start_half = u.frame.xy * .5 + vec2f(6.);
    let dest_center = u.card.xy * u.frame.xy;
    let dest_half = max(u.card.zw * u.frame.xy, vec2f(32.));
    let cur_center = mix(start_center, dest_center, morph);
    let cur_half = mix(start_half, dest_half, morph);
    let cur_rad = mix(0., u.card_fx.y, pow(morph, .72));

    let q_box = abs(px_pos - cur_center) - max(cur_half - vec2f(cur_rad), vec2f(0.));
    let d_box = length(max(q_box, vec2f(0.))) + min(max(q_box.x, q_box.y), 0.) - cur_rad;
    let box_mask = 1. - ss(-1.0, 1.0, d_box);

    // Local coordinates inside the active card (either during morph or in live banner mode).
    let morph_uv = (px_pos - (cur_center - cur_half)) / max(cur_half * 2., vec2f(1.));
    let local_uv = mix(morph_uv, in.uv, banner_mode);
    let dest_aspect = (dest_half.x * 2.) / max(dest_half.y * 2., 1.);
    let card_aspect = mix(dest_aspect, aspect, banner_mode);

    // The welcome banner fades at 88% of its height. Match its local UVs, including
    // the part of the silk below the fade, when the folds settle into the live header.
    let p_full = vec2f((in.uv.x - .5) * aspect, in.uv.y - .5);
    let hero_ratio = fade_y / .88;
    let hero_y = mix(local_uv.y / hero_ratio, local_uv.y, banner_mode);
    let banner_aspect = mix(dest_aspect / hero_ratio, aspect, banner_mode);
    let p_card = vec2f((local_uv.x - .5) * clamp(banner_aspect, 1.4, 3.2) * .62, (hero_y - .38) * .68);
    let gather = max(morph, banner_mode);
    let p = mix(p_full, p_card, gather);

    let ptr = vec2f(u.look.x * .5 * aspect, u.look.y * .5);
    let ptr_on = u.look.z * motion;
    let unfurl = (1. - reveal) * motion * (1. - banner_mode);

    // Sampling a wider field and closing in reads as the cloth spreading outwards, both on the
    // way in and on the way out (standalone exit). In morph/banner mode, keep folds poised.
    let zoom_in = mix(1.26, 1.0, ss(0., 1., reveal));
    let zoom_out = mix(1.0, 0.88, ss(0., 1., exit_p) * (1. - morph_mode));
    let zoom = mix(1., zoom_in * zoom_out, motion * (1. - banner_mode));
    let q = p * zoom;
    let ptr_q = ptr * zoom;

    let cloth = drape(q, t * .2, ptr_q, ptr_on, unfurl);
    let fold_h = clamp(cloth.y, -1., 1.);

    // The light comes from under the right side and grazes the far corner; the middle stays quiet
    // behind Bruh's wordmark. The card has no room for that calm and is lit all along.
    let slant = p.y + p.x * .34 / max(aspect * .62, 1.) + .05 * fold_h;
    let below = ss(-.30, .52, slant);
    let far = (1. - ss(-.62, -.12, slant)) * .74;
    let center_d = length((p - vec2f(0., -.01)) * vec2f(1.12, 2.35));
    let clearing = exp(-center_d * center_d * 2.1) * (1. - gather);
    let lit = mix(max(below, far), .80 + .16 * fold_h, gather) * (1. - clearing * .62);
    let v = cloth.x * lit * mix(1.34, 1.12, dark);
    // The grey entrance is lit whole, or there would be nothing to see growing out of the logo.
    let plain = cloth.x * mix(lit, .86, .62) * 1.1;

    // Choreographed entrance light bloom & smooth exit settle.
    let bloom = mix(.76, 1., ss(0., 1., reveal)) * (1. - exit_p * .16 * (1. - morph_mode));

    // Before the colour: the same folds in platinum or graphite.
    let grey_day = vec3f(.955 - .43 * ss(.08, .70, plain) + .40 * ss(.70, 1.15, plain));
    let grey_night = vec3f(.024 + .80 * plain * plain / (.42 + plain));
    var rgb = mix(grey_day, grey_night * bloom, dark);

    // Farthest corner from the logo, so both waves are sure to cover any screen shape.
    let far_corner = length(vec2f(aspect * .5, .5));
    // --- Colour: a wave born at the logo that travels along the pleats ---
    // Start at Orejas, 140 viewBox units to the left of the wordmark centre.
    let face = vec2f(-.305 * clamp(u.frame.x * .188, 180., 282.) / u.frame.y, .01);
    let r_col = length((p_full - face) * vec2f(.86, 1.06)) - fold_h * .06;
    let band = .55;
    let col_edge = mix(-.15, far_corner * 1.06 + .16 + band, hue_wave);
    let color_mask = max(
        max(
            (1. - ss(col_edge - band, col_edge, r_col)) * ss(0., .04, hue_wave),
            ss(.96, 1., hue_wave)
        ),
        banner_mode
    );

    // Violet where the light is far, fire where it is near.
    let d_span = mix(p.x / max(aspect, .5), (local_uv.x - .5) * 1.25, gather);
    let d = saturate(.5 + d_span * .72 + p.y * .62 + fold_h * .08);
    let cool = (1. - ss(.18, .66, d)) * (1. - ss(.62, 1.05, v));
    let night = mix(ember(v), vec3f(.46, .29, .92) * (.03 + v * 1.25), cool * .84);
    let day = mix(dawn(v), mix(vec3f(.985, .972, 1.), vec3f(.530, .470, .960), ss(.06, .54, v)), cool * .82);
    rgb = mix(rgb, mix(day, night * bloom, dark), color_mask);

    // A warm glow riding the very front of the colour wave (screen blend).
    let wave_edge = color_mask * (1. - color_mask) * 4.;
    let halo = mix(vec3f(.78, .66, 1.00), vec3f(1.00, .72, .52), d);
    rgb = 1. - (1. - rgb) * (1. - halo * wave_edge * mix(.10, .26, dark));

    // --- Card surface transition (used both during morph-to-card and in live banner mode) ---
    // Exact pure-neutral card ground colors matching `onboarding.rs`: #121212 in dark, #ffffff in light.
    let card_bg = mix(vec3f(1., 1., 1.), vec3f(.0706, .0706, .0706), dark);
    let lx = local_uv.x - .5;
    // Graceful organic wave curve dipping subtly under the centered mascot/badge.
    let arch = .045 * cos(lx * 3.14159) + .018 * sin(lx * 6.28318 + t * .28) + fold_h * .025;
    let cut_y = mix(.88, fade_y, banner_mode) + arch;
    // A soft curved edge travels up the fabric as the wordmark lifts away.
    let fold = ss(.09, .66, exit_p) * morph_mode;
    let edge = cut_y + (1. - fold) * (1. - banner_mode) * (1.1 + .23 * lx);
    let body_melt = ss(edge - .30, edge + .06, hero_y);
    let melt_strength = max(banner_mode, morph_mode * ss(.14, .82, morph));
    rgb = mix(rgb, card_bg, body_melt * melt_strength);

    // Delicate luminous rim glint along the rounded card silhouette during contraction.
    if (morph_mode > .5 && exit_p > .001) {
        let rim = exp(-abs(d_box) * .42) * box_mask;
        let rim_pulse = sin(morph * 3.14159) * .45 + morph * .14;
        let rim_tint = mix(vec3f(.76, .60, 1.0), vec3f(1.0, .66, .52), saturate(local_uv.x));
        rgb = saturate(rgb + rim_tint * rim * rim_pulse * mix(.26, .48, dark));
    }

    // --- Veil: straight alpha ---
    let r_veil = length(p_full * vec2f(.92, 1.04)) - fold_h * .055;
    let feather = .40;
    let veil_edge = mix(-.10, far_corner * 1.06 + .12 + feather, reveal);
    let bloomed = max(
        (1. - ss(veil_edge - feather, veil_edge, r_veil)) * ss(0., .06, reveal),
        ss(.94, .99, reveal)
    );

    // Exact anti-aliased top-left & top-right rounded corners in banner mode so the silk never
    // pokes out past the modal card's rounded corners (GPUI `img` ignores parent `overflow_hidden`).
    let top_r = max(u.card_fx.y, 0.);
    let b_half = vec2f(u.frame.x * .5, u.frame.y * .5 + top_r);
    let b_center = vec2f(u.frame.x * .5, u.frame.y * .5 + top_r);
    let b_q = abs(px_pos - b_center) - max(b_half - vec2f(top_r), vec2f(0.));
    let b_d = length(max(b_q, vec2f(0.))) + min(max(b_q.x, b_q.y), 0.) - top_r;
    let banner_mask = select(1.0, 1. - ss(-.75, .75, b_d), top_r > .5);

    // Standalone exit dissolves outwards from center; morph exit contracts cleanly to `card` rect
    // and crossfades smoothly into the real in-app onboarding modal sitting directly underneath.
    let hole_edge = exit_p * (far_corner + .60);
    let hole = (1. - ss(hole_edge - .60, hole_edge, r_veil)) * ss(0., .25, exit_p);
    let standalone_alpha = bloomed * (1. - hole * .62) * (1. - ss(.12, .99, exit_p));
    // Reveal the greeting first, keeping the header fully drawn through the crossover.
    let lead = .19 * ss(.33, .63, local_uv.y);
    let morph_alpha = bloomed * box_mask * (1. - ss(.60 - lead, .94 - lead, exit_p));
    let splash_alpha = mix(standalone_alpha, morph_alpha, morph_mode);
    let veil_alpha = mix(splash_alpha, banner_mask, banner_mode);

    // The grain of the cards: it stays with the cloth and shows where there is light, or colour by day.
    let speck = hash(in.pos.xy) + hash(in.pos.yx + vec2f(71., 113.)) - 1.;
    let energy = mix(1. - min(rgb.r, rgb.b), max(rgb.r, rgb.b), dark);
    let grain = speck * (.008 + .078 * ss(.1, .8, energy)) * (1. - body_melt * melt_strength);
    return vec4f(saturate(rgb + grain * veil_alpha), veil_alpha);
}
