// Luminous sculpted silk folds for Bruh's full-screen start splash and in-app onboarding hero.
// Sweeping diagonal studio drapery with broad pillowy satin crests, deep velvety creases,
// 3-tap heightfield soft cast shadows, viscous pointer inertia, and platinum/obsidian worlds.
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

fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3. - 2. * f);
    return mix(
        mix(hash(i), hash(i + vec2f(1., 0.)), w.x),
        mix(hash(i + vec2f(0., 1.)), hash(i + vec2f(1., 1.)), w.x),
        w.y
    );
}

fn fbm(q: vec2f) -> f32 {
    var p = q;
    var v = 0.;
    var a = .55;
    for (var i = 0; i < 3; i++) {
        v += a * noise(p);
        p = vec2f(p.x * 1.64 - p.y * 1.16, p.x * 1.16 + p.y * 1.64) + vec2f(6.7, 3.9);
        a *= .48;
    }
    return v;
}

// True cloth pleat: subtracting pinch*sin(phase) broadens the luminous top dome into a soft
// satin pillow while pinching the valley into a deep, crisp draped crease.
fn cloth_pleat(phase: f32, pinch: f32, lean: f32) -> f32 {
    let w1 = phase - pinch * sin(phase - lean);
    let w2 = w1 - pinch * .38 * sin(w1 - lean * .65);
    return cos(w2);
}

// Tapered silk fold: starts wide and soft where tension gathers, sharpening smoothly as it deepens.
fn open_crease(x: f32, width: f32, depth: f32, ramp: f32) -> f32 {
    let w = mix(width * 1.9, width, ramp);
    let s = x / w;
    let groove = -exp(-s * s * 1.25) + .36 * exp(-(s - .92) * (s - .92) * .85);
    return groove * depth * (ramp * ramp);
}

// Sculpted silk heightfield H(p) at aspect-corrected coords p (center 0,0).
// Returns vec2f(height, crevice_occlusion).
fn drape(p: vec2f, t: f32, ptr: vec2f, ptr_on: f32, unfurl: f32) -> vec2f {
    // Sweeping architectural diagonal (~46 deg) from top-left toward bottom-right.
    let along_dir = vec2f(.690, .724);
    let across_dir = vec2f(.724, -.690);
    let along = dot(p, along_dir);
    let across = dot(p, across_dir);

    // Subtle fan: pleats gather slightly tighter toward top-left and open graciously down-right.
    let fan = 1. - .16 * along;

    // Languid organic suspension drift and curved cloth gravity bow.
    let flow = fbm(vec2f(along * .62 - t * .055, across * .70 + t * .04) + vec2f(2.4, 5.1)) - .5;
    let bow = .088 * sin(along * 1.42 - t * .25 + .45)
            + .036 * cos(along * 2.25 + across * .85 + t * .17)
            + .028 * (along * along);

    // Viscous satin deflection around the pointer.
    let dp = p - ptr;
    let r2 = dot(dp, dp);
    let touch = exp(-r2 * 3.5) * ptr_on;
    let ptr_shift = dot(dp, across_dir) * touch * .14;

    // Widen the central billowing sheet gracefully behind Bruh's wordmark while keeping bold
    // sculpted diagonal pleats sweeping across the left and right thirds.
    let s_raw = across * fan + bow + flow * .11 + ptr_shift + unfurl * .13;
    let s_wide = s_raw - .13 * sin(s_raw * 2.35) * exp(-s_raw * s_raw * 1.3);

    // Primary grand pleats: broad pillowy crest through center, deep flanking troughs on left/right.
    let ph1 = s_wide * 8.10 - .22 + .15 * sin(t * .28 + along * .75);
    let f1 = cloth_pleat(ph1, .50, .26);

    // Broad harmonic swell giving natural variation in fold depth and height across the frame.
    let ph_swell = (s_raw * 3.55 + .18 * sin(along * 1.2 + .6) - t * .14) + .18;
    let f_swell = cloth_pleat(ph_swell, .35, .18);

    // Tapered sculptural fold emerging smoothly from upper-center-right toward lower-right.
    let al_r = dot(p, vec2f(.602, .799));
    let ac_r = dot(p, vec2f(.799, -.602));
    let curve_r = .075 * sin(al_r * 1.65 - t * .22 + .3) + flow * .07;
    let right_ramp = ss(-.68, .42, al_r + .24);
    let right_crease = open_crease(ac_r - .28 + curve_r, .155, .42, right_ramp);

    // Bold upper-right sweeping fold curving out toward the right edge.
    let far_right_ramp = ss(-.75, .15, al_r + .36);
    let far_right_crease = open_crease(ac_r - .64 + curve_r * .75, .175, .48, far_right_ramp);

    // Dramatic left diagonal drapery fold from top-left down across bottom-left.
    let left_ramp = ss(-.86, -.08, along + .48);
    let left_crease = open_crease(s_raw + .36 - curve_r * .5, .155, .48, left_ramp);

    // Lower-left deep corner pleat.
    let corner_crease = open_crease(s_raw + .74 + bow * .4, .17, .42, 1.0);

    // Delicate tension ripple along taut cloth.
    let micro = sin(s_wide * 20.0 + along * 1.9 - t * .36) * .005;

    let h = f1 * .33
          + f_swell * .22
          + right_crease
          + far_right_crease
          + left_crease
          + corner_crease
          + micro
          + touch * .055;

    // Self-occlusion tucked deep inside pinched valleys and open creases.
    let v1 = pow(saturate(.5 - .5 * f1), 2.15);
    let vs = pow(saturate(.5 - .5 * f_swell), 2.0);
    let groove_dip = saturate(
        max(-right_crease, 0.) * 1.65
        + max(-far_right_crease, 0.) * 1.60
        + max(-left_crease, 0.) * 1.68
        + max(-corner_crease, 0.) * 1.55
    );
    let crevice = saturate(v1 * .68 + vs * .28 + groove_dip * .82);

    return vec2f(h, crevice);
}

// Filmic ACES-like curve preserving deep velvety shadows and smooth pearlescent rolloff.
fn film(c: vec3f) -> vec3f {
    let x = max(c, vec3f(0.));
    return (x * (2.51 * x + .03)) / (x * (2.43 * x + .59) + .14);
}

// Five-stop ramp for the brand hues that flow diagonally across the drapery (display space).
fn ramp5(d: f32, a: vec3f, b: vec3f, c: vec3f, e: vec3f, f: vec3f) -> vec3f {
    let x = saturate(d) * 4.;
    var col = mix(a, b, ss(0., 1., x));
    col = mix(col, c, ss(1., 2., x));
    col = mix(col, e, ss(2., 3., x));
    return mix(col, f, ss(3., 4., x));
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

    // Central-difference normal and concavity for sculptural 3D relief.
    let e = .003;
    let c0 = drape(q, t, ptr_q, ptr_on, unfurl);
    let hx = drape(q + vec2f(e, 0.), t, ptr_q, ptr_on, unfurl).x;
    let hmx = drape(q - vec2f(e, 0.), t, ptr_q, ptr_on, unfurl).x;
    let hy = drape(q + vec2f(0., e), t, ptr_q, ptr_on, unfurl).x;
    let hmy = drape(q - vec2f(0., e), t, ptr_q, ptr_on, unfurl).x;

    let slope = vec2f((hx - hmx) / (2. * e), (hy - hmy) / (2. * e));
    let n = normalize(vec3f(-slope.x * 1.42, -slope.y * 1.42, 1.));
    let lap = saturate(((hx + hmx + hy + hmy) - 4. * c0.x) / (e * e) * .016);

    let v = normalize(vec3f(-p.x * .16, -p.y * .16, 1.));

    // Studio softbox key light from upper-right-front, casting genuine silky penumbrae into troughs.
    let drift = vec2f(sin(t * .22), cos(t * .17)) * .045 * motion;
    let light_bias = vec2f(u.look.x * .15, u.look.y * .12) * ptr_on;
    let l_key = normalize(vec3f(.62 + drift.x + light_bias.x, -.48 + drift.y + light_bias.y, .62));
    let l_fill = normalize(vec3f(-.70, .48, .53));
    let l_rim = normalize(vec3f(.12, -.84, .52));

    // 3-tap heightfield soft self-shadowing along the key-light direction.
    let lxy = normalize(l_key.xy);
    let s1 = saturate((drape(q + lxy * .034, t, ptr_q, ptr_on, unfurl).x - c0.x - .012) * 5.6);
    let s2 = saturate((drape(q + lxy * .092, t, ptr_q, ptr_on, unfurl).x - c0.x - .034) * 3.8);
    let s3 = saturate((drape(q + lxy * .180, t, ptr_q, ptr_on, unfurl).x - c0.x - .068) * 2.5);
    let cast_sh = saturate(s1 * .56 + s2 * .48 + s3 * .34);
    let shadow_lit = 1. - cast_sh * .90;

    // Directional studio diffuse with strong shadow falloff for sculptural depth.
    let ndl = dot(n, l_key);
    let key_diff = pow(saturate((ndl + .02) / 1.02), 1.45) * shadow_lit;
    let fill_diff = pow(saturate((dot(n, l_fill) + .14) / 1.14), 1.6);

    // Broad liquid-satin sheen across pillowy domes plus subtle shoulder highlight.
    let h_key = normalize(l_key + v);
    let ndh = saturate(dot(n, h_key));
    let broad_sheen = pow(ndh, 4.2) * .42 * shadow_lit;
    let velvet_gleam = pow(ndh, 13.0) * .26 * shadow_lit;

    let h_rim = normalize(l_rim + v);
    let rim_sheen = pow(saturate(dot(n, h_rim)), 7.0) * .15 * (.25 + .75 * shadow_lit);

    // Grazing silk Fresnel along curved fold shoulders.
    let fresnel = pow(1. - saturate(dot(n, v)), 2.6);

    // Deep velvety crease occlusion in pinched valleys.
    let ao = saturate(1. - c0.y * .90 - lap * .28);
    let valley = pow(ao, 1.42);

    // Barely perceptible fine satin weave where light grazes.
    let weave_coord = (q.x * .690 + q.y * .724) * 620. + c0.x * 12.;
    let weave = (sin(weave_coord) * .5 + .5) * .005 * (broad_sheen + .22);

    // Subtle center composure behind Bruh's wordmark on full-screen splash; relaxed in banner.
    let center_d = length(p * vec2f(.80, 1.32));
    let clearing = exp(-center_d * center_d * 2.5) * (1. - gather * .55);
    let edge_vig = ss(.54, 1.32, length(p * vec2f(.82, 1.02)));

    // --- Light mode: sculpted platinum & silver-alabaster studio silk ---
    let l_trough = vec3f(.005, .006, .0075);
    let l_bounce = vec3f(.032, .036, .042);
    let l_body = vec3f(.245, .265, .288);
    let l_crest = vec3f(.68, .702, .724);
    let pearl = mix(vec3f(.86, .885, .915), vec3f(.93, .915, .902), saturate(.5 + p.x * .55));

    let l_lit = valley * (.22 + .78 * shadow_lit);
    var light_col = mix(l_trough, l_bounce, saturate(fill_diff * .52 + valley * .18));
    light_col = mix(light_col, l_body, saturate(l_lit * .74 + key_diff * .26));
    light_col = mix(light_col, l_crest, saturate(key_diff * (.28 + .72 * valley) * 1.12));
    light_col += pearl * (broad_sheen * .38 + velvet_gleam * .44 + rim_sheen * .22) * (.10 + .90 * valley);
    light_col += vec3f(.62, .66, .72) * fresnel * .08 * valley * shadow_lit;
    light_col = mix(light_col, vec3f(.42, .448, .475), clearing * .18);
    light_col *= 1. - edge_vig * .14;

    // --- Dark mode: deep obsidian & liquid-titanium satin (pure neutral, zero purple) ---
    let d_trough = vec3f(.0016, .0019, .0023);
    let d_bounce = vec3f(.008, .0092, .0112);
    let d_body = vec3f(.030, .0335, .0395);
    let d_crest = vec3f(.135, .148, .170);
    let d_sheen = mix(vec3f(.38, .415, .465), vec3f(.46, .475, .505), saturate(.5 - p.y * .55));

    let d_lit = valley * (.18 + .82 * shadow_lit);
    var dark_col = mix(d_trough, d_bounce, saturate(fill_diff * .48 + valley * .15));
    dark_col = mix(dark_col, d_body, saturate(d_lit * .68 + key_diff * .32));
    dark_col = mix(dark_col, d_crest, saturate(key_diff * (.25 + .75 * valley) * 1.06));
    dark_col += d_sheen * (broad_sheen * .30 + velvet_gleam * .48 + rim_sheen * .24) * (.08 + .92 * valley);
    dark_col += vec3f(.18, .205, .240) * fresnel * .10 * valley * shadow_lit;
    dark_col = mix(dark_col, vec3f(.016, .018, .022), clearing * .58);
    dark_col *= 1. - edge_vig * .24;

    var col = mix(light_col, dark_col, dark);
    col = col * (1. - weave);

    // Choreographed entrance light bloom & smooth exit settle.
    let bloom = mix(.76, 1., ss(0., 1., reveal)) * (1. - exit_p * .16 * (1. - morph_mode));
    col *= mix(bloom, 1.06, banner_mode);

    var rgb = pow(saturate(film(col * 1.12)), vec3f(1. / 2.2));

    // Farthest corner from the logo, so both waves are sure to cover any screen shape.
    let far_corner = length(vec2f(aspect * .5, .5));
    let fold_h = clamp(c0.x, -1., 1.);

    // --- Colour: a wave born at the logo that travels along the pleats ---
    // Start at Orejas, 140 viewBox units to the left of the wordmark centre.
    let face = vec2f(-.305 * clamp(u.frame.x * .188, 180., 282.) / u.frame.y, .01);
    let r_col = length((p_full - face) * vec2f(.86, 1.06)) - fold_h * .085;
    let band = .55;
    let col_edge = mix(-.15, far_corner * 1.06 + .16 + band, hue_wave);
    let color_mask = max(
        max(
            (1. - ss(col_edge - band, col_edge, r_col)) * ss(0., .04, hue_wave),
            ss(.96, 1., hue_wave)
        ),
        banner_mode
    );

    // Sky at the top left, through violet and rose, to peach and champagne at the bottom right.
    let d_span = mix(p.x / max(aspect, .5), (local_uv.x - .5) * 1.25, gather);
    let d = saturate(.5 + d_span * .62 + p.y * .55 + fold_h * .12);
    let tone = dot(rgb, vec3f(.2126, .7152, .0722));

    // Light: indigo-slate creases, nacre body, pearl crests.
    let lc_body = ramp5(d,
        vec3f(.565, .780, .975), vec3f(.670, .640, .988), vec3f(.950, .610, .775),
        vec3f(1.000, .665, .540), vec3f(1.000, .800, .545));
    let lc_shade = lc_body * vec3f(.56, .50, .80);
    let lc_crest = mix(lc_body, vec3f(1.000, .975, .985), .74);
    var lc = mix(vec3f(.115, .100, .265), lc_shade, ss(.08, .48, tone));
    lc = mix(lc, lc_body, ss(.42, .72, tone));
    lc = mix(lc, lc_crest, ss(.73, .95, tone));
    lc = mix(lc, vec3f(.905, .875, .965), clearing * .46);
    lc *= 1. - edge_vig * .05;

    // Dark: abyssal indigo creases, iridescent cosmic velvet, liquid lavender and rose-gold shine.
    let dc_body = ramp5(d,
        vec3f(.215, .400, .690), vec3f(.415, .390, .860), vec3f(.565, .285, .650),
        vec3f(.790, .335, .315), vec3f(.765, .490, .240));
    let dc_shine = mix(vec3f(.760, .835, 1.000), vec3f(1.000, .780, .700), ss(.25, .80, d));
    var dc = mix(vec3f(.022, .018, .075), dc_body * vec3f(.42, .38, .62), ss(.04, .19, tone));
    dc = mix(dc, dc_body, ss(.17, .43, tone));
    dc = mix(dc, dc_shine, ss(.43, .78, tone) * .88);
    dc = mix(dc, vec3f(.082, .070, .200), clearing * .72);
    dc *= 1. - edge_vig * .12;

    rgb = mix(rgb, mix(lc, dc, dark), color_mask);

    // Pearly iridescent halo riding the very front of the colour wave (screen blend).
    let wave_edge = color_mask * (1. - color_mask) * 4.;
    let halo = mix(vec3f(.72, .86, 1.00), vec3f(1.00, .80, .90), d);
    rgb = 1. - (1. - rgb) * (1. - halo * wave_edge * mix(.24, .15, dark) * (.30 + .70 * valley));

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
        let rim_tint = mix(vec3f(.62, .74, 1.0), vec3f(1.0, .74, .84), saturate(local_uv.x));
        rgb = saturate(rgb + rim_tint * rim * rim_pulse * mix(.26, .48, dark));
    }

    // --- Veil: straight alpha ---
    let r_veil = length(p_full * vec2f(.92, 1.04)) - fold_h * .075;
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

    let grain = (hash(in.uv * u.frame.xy * u.frame.z + fract(t) * 73.1) - .5) * .010;
    return vec4f(saturate(rgb + grain * veil_alpha), veil_alpha);
}
