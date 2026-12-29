// MARK: Life

// What moves over each scene. It is drawn again many times a second, so each one does little, and its grain stays on the paper
// while the shapes go by under it.

/// Stars that shiver, and one that falls now and then.
fn twinkle(c: ptr<function, vec4f>, p: vec2f, t: f32, dark: bool, low: f32) {
    if (p.y > low) { return; }
    let there = ss(low, low - 0.30, p.y);
    for (var k = 0; k < 2; k++) {
        let q = p * pf(k == 0, 24.0, 13.0) + vec2f(f32(k) * 7.0); let i = floor(q); let h = hash(i + vec2f(5.0));
        if (h < 0.84) { continue; }
        let o = (vec2f(hash(i + vec2f(11.0)), hash(i + vec2f(23.0))) - 0.5) * 0.7; let beat = pow(0.5 + 0.5 * sin(t * mix(0.6, 2.2, hash(i + vec2f(2.0))) + h * 60.0), 3.0);
        lay(c, pk(dark, rgb(0xFFF1E0u), vec3f(1.0)), ss(0.085, 0.0, length(q - i - vec2f(0.5) - o)) * beat * 0.9 * there);
    }
    let turn = floor(t / 11.0); let go = fract(t / 11.0) * 11.0;
    if (go > 1.3) { return; }
    let start = vec2f(0.25 + hash(vec2f(turn, 1.0)), 0.05 + 0.20 * hash(vec2f(turn, 2.0))); let way = normalize(vec2f(pf(hash(vec2f(turn, 3.0)) > 0.5, 1.0, -1.0), 0.42));
    let d = p - start - way * go * 0.62; let along = -dot(d, way);
    lay(c, pk(dark, vec3f(1.0), rgb(0xA795E0u)), ss(0.0026, 0.0, length(d + way * along)) * step(0.0, along) * exp(-along * 13.0) * ss(1.3, 0.7, go) * 0.85 * there);
}
/// Clouds that go by, all grain at their edge.
fn drift(c: ptr<function, vec4f>, p: vec2f, t: f32, seed: f32, tint: vec3f, much: f32, from1: f32, to1: f32) {
    if (p.y > to1) { return; }
    lay(c, tint, cloud(vec2f(p.x - t * 0.011, p.y), vec2f(1.7, 6.2), seed, 0.46) * ss(from1 - 0.10, from1 + 0.04, p.y) * ss(to1, to1 - 0.16, p.y) * much);
}
/// The shade of a cloud over the land.
fn passing_shade(c: ptr<function, vec4f>, p: vec2f, t: f32, tint: vec3f, much: f32, from1: f32) {
    if (p.y < from1) { return; }
    lay(c, tint, ss(0.48, 0.72, fbm(vec2f(p.x * 1.5 - t * 0.026, p.y * 2.8 + 5.0), 3) + grit() * 0.06) * ss(from1, from1 + 0.10, p.y) * much);
}
/// Small things the air carries: petals, leaves, dust. How much there is, and which one it is.
fn carried(p: vec2f, t: f32, cells: f32, few: f32, way: vec2f, long: vec2f) -> vec2f {
    let q = (p - way * t) * cells + vec2f(cells); let i = floor(q); let h = hash(i + vec2f(42.0));
    if (h < few) { return vec2f(0.0); }
    let turn = t * mix(0.6, 1.7, hash(i + vec2f(3.0))) + h * 40.0; let at = vec2f(0.5) + vec2f(0.24 * sin(turn * 0.7), 0.16 * cos(turn * 0.5));
    let d = q - i - at; let a = turn * 0.8; let u = vec2f(d.x * cos(a) + d.y * sin(a), d.y * cos(a) - d.x * sin(a));
    // It turns in the air, and at times it is seen edge on.
    return vec2f(ss(1.0, 0.55, length(u / (long * vec2f(1.0, 0.35 + 0.65 * abs(cos(turn)))))), h);
}

fn curtains(p: vec2f, t: f32, dark: bool) -> vec4f {
    var c = vec4f(0.0);
    if (p.y > 0.72) { return c; }
    let q = rough(p, 0.020); let high = ss(0.50, 0.05, q.y); let breath = 0.70 + 0.30 * sin(t * 0.42 + p.x * 2.4);
    let a = curtain(q + vec2f(t * 0.026, 0.024 * sin(t * 0.17)), 0.47, 2.6, 0.20); let b = curtain(q + vec2f(3.0 - t * 0.020, 0.0), 0.38, 6.2, 0.17);
    let there = ss(0.66, 0.48, p.y);
    lay(&c, mix(pk(dark, rgb(0x3BE8A8u), rgb(0x7ADFB8u)), pk(dark, rgb(0x9A6CF6u), rgb(0xC0A6F8u)), high), saturate(a * breath) * pf(dark, 0.52, 0.56) * there);
    lay(&c, mix(pk(dark, rgb(0x35B6D8u), rgb(0x93D6F0u)), pk(dark, rgb(0xD05CC0u), rgb(0xF0B4E4u)), high), saturate(b * (1.6 - breath)) * pf(dark, 0.38, 0.46) * there);
    return c;
}
/// A bell that opens and shuts, and the threads that follow it.
fn medusa(c: ptr<function, vec4f>, p: vec2f, t: f32, at: vec2f, r: f32, tint: vec3f, edge: vec3f, much: f32) {
    let beat = sin(t * 0.95 + at.x * 9.0); let d = (p - at) / r;
    if (abs(d.x) > 1.6 || d.y < -1.4 || d.y > 4.2) { return; }
    let g = grit(); let wide = 1.0 + 0.13 * beat; let e = d / vec2f(wide, 0.92 - 0.10 * beat); let l = length(e);
    let skirt = 0.24 + 0.07 * cos(e.x * 15.0);
    let bell = ss(1.03, 0.95, l + g * 0.03) * ss(skirt + 0.05, skirt - 0.05, e.y);
    lay(c, mix(tint, edge, ss(0.45, 1.0, l + g * 0.16)), bell * much * (0.46 + 0.50 * ss(0.30, 1.0, l)));
    let down = (d.y - 0.20) / 3.6;
    if (down > 0.0 && down < 1.0) {
        for (var k = 0; k < 6; k++) {
            let n = (f32(k) - 2.5) / 2.5; let x = n * 0.66 * wide * (1.0 - 0.35 * down) + 0.20 * down * sin(down * 9.0 - t * 1.25 + f32(k) * 1.3);
            let long = 0.60 + 0.40 * hash(vec2f(f32(k), 3.0));
            lay(c, edge, ss(0.055 + 0.05 * step(abs(n), 0.3), 0.0, abs(d.x - x)) * ss(long, long * 0.25, down + g * 0.10) * much * 0.62);
        }
    }
}
/// A balloon far away, with its stripes.
fn balloon(c: ptr<function, vec4f>, p: vec2f, at: vec2f, r: f32, a: vec3f, b: vec3f, shade: vec3f, px: f32) {
    let d = (p - at) / r;
    if (abs(d.x) > 1.3 || d.y < -1.3 || d.y > 2.2) { return; }
    let body = max(length(d * vec2f(1.0, pf(d.y > 0.0, 0.76, 1.0))) - 1.0, abs(d.x) - 1.24 + 0.62 * d.y); let e = px / r * 1.6;
    let stripe = pk(cos(asin(clamp(d.x / max(sqrt(max(1.0 - d.y * d.y * 0.6, 0.0)), 0.05), -1.0, 1.0)) * 5.0) > 0.0, a, b);
    lay(c, melt(stripe, mix(stripe, shade, 0.75), 0.30 + 0.55 * d.x + 0.20 * d.y), ss(e, -e, body));
    lay(c, shade, ss(e, -e, max(abs(d.x) - 0.17, abs(d.y - 1.72) - 0.13)));
}
fn beacon(p: vec2f, t: f32, dark: bool) -> vec4f {
    var c = vec4f(0.0); let q = rough(p, 0.014) - LANTERN; let turn = sin(t * 0.48); let reach = abs(q.x);
    let across = abs(q.y + reach * (0.05 + 0.125 * cos(t * 0.48)));
    let beam = ss(0.016 + reach * 0.115, 0.0, across) * ss(1.35, 0.0, reach) * ss(0.0, 0.58, -turn * sign(q.x)) + exp(-length(q) * 34.0) * (1.0 - abs(turn));
    lay(&c, rgb(0xFFE9A6u), saturate(beam) * pf(dark, 0.52, 0.74));
    if (p.y > HORIZON && p.x < 0.92) {
        let wave = noise(p * vec2f(26.0, 190.0) + vec2f(t * 0.45, -t * 0.85)) + grit() * 0.14; let deep = p.y - HORIZON;
        lay(&c, pk(dark, rgb(0xFFC88Au), rgb(0xFFFBE6u)), exp(-sq((p.x - 0.54) / (0.07 + deep * 0.42)) - deep * 5.0) * ss(0.56, 0.86, wave) * 0.85);
    }
    return c;
}
/// The water that falls, its threads one after another, and the cloud it raises.
fn plunge(p: vec2f, t: f32, dark: bool) -> vec4f {
    var c = vec4f(0.0); let foam = pk(dark, rgb(0xE2F0F8u), vec3f(1.0)); let g = grit();
    if (abs(p.x - FALL.x) > 0.75) { return c; }
    let edge = fall_edge(p); let down = saturate((p.y - FALL.y) / (FALL.z - FALL.y));
    if (edge < 0.0 && p.y > FALL.y && p.y < FALL.z + 0.02) {
        // It falls faster the lower it is.
        let run = pow(down + 0.05, 0.62); let x = (p.x - FALL.x) / (1.0 + 0.5 * down);
        let thread = noise(vec2f(x * 62.0, run * 8.0 - t * 1.75)) * 0.60 + noise(vec2f(x * 128.0 + 9.0, run * 15.0 - t * 2.60)) * 0.40;
        lay(&c, foam, ss(0.50, 0.74, thread + g * 0.12) * ss(0.0, -0.022, edge) * 0.78);
        lay(&c, pk(dark, rgb(0x1C5474u), rgb(0x8CC8DAu)), ss(0.44, 0.26, thread + g * 0.12) * ss(0.0, -0.022, edge) * 0.42);
    }
    let q = p - vec2f(FALL.x, FALL.z - 0.012); let puff = fbm(vec2f(q.x * 6.0 + 0.4 * sin(t * 0.2), q.y * 8.0 + t * 0.30), 3) + g * 0.10;
    lay(&c, foam, ss(0.34, 0.66, puff) * exp(-sq(q.x / 0.27) - sq(q.y / 0.115)) * pf(dark, 0.62, 0.86));
    if (q.y > 0.03) {
        let r = length(q * vec2f(1.0, 2.9)); let ring = sin(r * 58.0 - t * 2.6) * 0.5 + 0.5;
        lay(&c, foam, ss(0.62, 0.96, ring + g * 0.20) * exp(-r * 4.6) * ss(0.03, 0.06, q.y) * 0.50);
    }
    return c;
}
/// The sea comes, wets the sand and goes back; behind it the next wave is already coming.
fn swash(p: vec2f, t: f32, dark: bool) -> vec4f {
    var c = vec4f(0.0); let d = strand(p); let g = grit(); let foam = pk(dark, rgb(0xE4F2ECu), vec3f(1.0));
    if (d < -0.62) { return c; }
    let ragged = 0.022 * (noise(p * 7.0 + vec2f(0.0, t * 0.06)) - 0.5) + 0.010 * sin(p.x * 13.0 - p.y * 7.0 + t * 0.35);
    let reach = 0.030 + 0.034 * sin(t * 0.62) + ragged;
    // What the last one left wet dries slowly.
    lay(&c, pk(dark, rgb(0x7E5C54u), rgb(0xDDBE96u)), ss(0.078 + ragged, 0.060 + ragged, d + g * 0.008) * step(0.0, d) * 0.55);
    let sheet = ss(reach + 0.004, reach - 0.006, d + g * 0.006);
    lay(&c, pk(dark, rgb(0x5FC0B4u), rgb(0xC6F2E6u)), sheet * ss(-0.10, 0.0, d) * 0.80);
    let lace = ss(0.38, 0.66, noise(p * 34.0 + vec2f(t * 0.10)) + 0.34 * ss(0.030, 0.0, reach - d) + g * 0.14);
    lay(&c, foam, sheet * max(ss(0.013, 0.004, reach - d), lace * ss(0.075, 0.0, reach - d) * 0.80));
    for (var k = 0; k < 3; k++) {
        let s = fract(t * 0.050 + f32(k) / 3.0); let line = d + 0.44 * (1.0 - s) - 0.010 + ragged * 1.4 + 0.020 * sin(p.x * 5.0 + f32(k) * 2.1);
        let broken = ss(0.30, 0.62, noise(vec2f(p.x * 8.0 - p.y * 5.0, f32(k) * 7.0 + floor(t * 0.050 + f32(k) / 3.0))) + 0.42 * s);
        lay(&c, foam, ss(0.016 * (0.4 + s), 0.0, abs(line + g * 0.006)) * broken * ss(0.0, 0.30, s) * ss(1.0, 0.90, s) * 0.86);
        lay(&c, pk(dark, rgb(0x0C3868u), rgb(0x7CC4DCu)), ss(0.055, 0.0, line) * step(0.0, line) * ss(0.0, 0.4, s) * ss(1.0, 0.8, s) * step(d, 0.0) * 0.26);
    }
    return c;
}

/// What goes by over the three places: smoke from the crater, the shadow of a cloud over the steps, mist between the tops.
fn passing(kind: u32, p: vec2f, t: f32, dark: bool) -> vec4f {
    var c = vec4f(0.0); let g = grit();
    if (kind == 15u) {
        let up = CRATER.y + 0.012 - p.y;
        if (up > 0.0 && up < 0.24) {
            let mid = CRATER.x + 0.01 + up * 0.72 + 0.030 * sin(up * 21.0 - t * 0.34) * ss(0.0, 0.14, up); let wide = 0.016 + up * 0.26;
            let puff = noise(vec2f((p.x - up * 0.7) * 15.0, p.y * 17.0 + t * 0.30)) + g * 0.22;
            lay(&c, pk(dark, rgb(0xC9A2A4u), vec3f(1.0)), exp(-sq((p.x - mid) / wide)) * ss(0.24, 0.02, up) * ss(0.20, 0.75, puff) * pf(dark, 0.42, 0.72));
        }
    } else if (kind == 16u) {
        let shadow = ss(0.50, 0.74, fbm(vec2f(p.x * 1.5 - t * 0.022, p.y * 2.6 + 5.0), 3) + g * 0.045);
        lay(&c, pk(dark, rgb(0x0B2226u), rgb(0x7E9E86u)), shadow * ss(0.33, 0.44, p.y) * pf(dark, 0.42, 0.26));
    } else {
        let mist1 = ss(0.44, 0.78, fbm(vec2f(p.x * 1.6 - t * 0.020, p.y * 6.0 + 11.0), 4) + g * 0.05);
        lay(&c, pk(dark, rgb(0x93A0C4u), vec3f(1.0)), mist1 * ss(0.46, 0.62, p.y) * ss(0.98, 0.76, p.y) * pf(dark, 0.34, 0.66));
    }
    return c;
}

fn alive(kind: u32, p: vec2f, t: f32, dark: bool, px: f32) -> vec4f {
    var c = vec4f(0.0); let g = grit(); let bird = pk(dark, rgb(0x141830u), rgb(0x54627Eu));
    switch kind {
        case 0u: { twinkle(&c, p, t, dark, 0.52); let a = curtains(p, t, dark); c = a + c * (1.0 - a.a); }
        case 1u: {
            // Sand carried by the wind, close to the ground.
            let gust = 0.30 + 0.70 * noise(vec2f(p.x * 1.1 - t * 0.32, 2.0 + t * 0.05)); let lift = p.y + 0.05 * sin(p.x * 4.0 + 1.0);
            let sand = noise(vec2f(p.x * 5.0 - t * 1.5, lift * 74.0)) * 0.62 + noise(vec2f(p.x * 15.0 - t * 3.2, lift * 150.0)) * 0.38;
            lay(&c, pk(dark, rgb(0xF2B084u), rgb(0xFFF6E6u)), ss(0.52, 0.78, sand + g * 0.16) * ss(0.54, 0.84, p.y) * gust * pf(dark, 0.46, 0.80));
            drift(&c, p, t, 3.0, pk(dark, rgb(0x8A4A66u), vec3f(1.0)), pf(dark, 0.40, 0.70), 0.06, 0.46);
        }
        case 2u: {
            lay(&c, bird, birds(p, t, 0.62, 0.30, px) * 0.75);
            let fog = ss(0.40, 0.72, fbm(vec2f(p.x * 1.3 - t * 0.026, p.y * 4.2 + 0.1 * sin(t * 0.08)), 4) + g * 0.07); let near1 = ss(0.42, 0.74, fbm(vec2f(p.x * 1.9 + t * 0.038 + 9.0, p.y * 5.6), 3) + g * 0.07);
            lay(&c, pk(dark, rgb(0x7C9AB6u), vec3f(1.0)), fog * ss(0.36, 0.62, p.y) * ss(1.0, 0.80, p.y) * pf(dark, 0.52, 0.80));
            lay(&c, pk(dark, rgb(0x5E7E9Eu), rgb(0xFDF6F0u)), near1 * ss(0.60, 0.86, p.y) * pf(dark, 0.50, 0.70));
        }
        case 3u: {
            let under = p.y - 0.575;
            if (under > 0.0) {
                let q = vec2f(p.x * 20.0, p.y * 104.0 / (0.3 + under * 2.0)); let wave = noise(q + vec2f(t * 0.35, -t * 0.9)) * 0.55 + noise(q * 0.6 + vec2f(-t * 0.5, t * 0.4)) * 0.45;
                lay(&c, pk(dark, rgb(0xFFCDA2u), vec3f(1.0)), ss(0.54, 0.80, wave + g * 0.12) * (0.14 + exp(-sq((p.x - 0.66) / (0.06 + under * 0.44)))) * ss(0.0, 0.03, under) * 0.72);
            }
            drift(&c, p, t, 17.0, pk(dark, rgb(0xC07A8Cu), vec3f(1.0)), pf(dark, 0.46, 0.76), 0.06, 0.42);
            // A boat that takes minutes to cross.
            let b = (p - vec2f((t * 0.0040 + 0.42) % 2.0 - 0.2, 0.578 + 0.0015 * sin(t * 1.1))) / 0.034;
            if (abs(b.x) < 1.5 && abs(b.y) < 2.0) {
                let sail = max(max(b.x - 0.04, -b.x - 0.62 * (b.y + 1.55)), b.y + 0.22); let jib = max(max(0.10 - b.x, b.x - 0.50 * (b.y + 1.30)), b.y + 0.22); let hull = max(abs(b.y) - 0.13, abs(b.x + 0.05) - 0.72 + 0.8 * (b.y + 0.13));
                let e = px / 0.034; lay(&c, melt(pk(dark, rgb(0xFFE2C6u), rgb(0xFFFFFFu)), pk(dark, rgb(0xB87482u), rgb(0xD8D2E4u)), 0.2 - b.x), ss(e, -e, min(sail, jib))); lay(&c, bird, ss(e, -e, hull) * 0.92);
            }
            lay(&c, bird, birds(p, t, 0.10, 0.24, px) * 0.78);
        }
        case 4u: {
            twinkle(&c, p, t, dark, 1.30);
            // A moon goes round the world, before it and behind it, along its ring.
            let a = t * 0.16; let q = vec2f(cos(a) * 2.45, sin(a) * 2.45 / 3.6) * WORLD.z; let d = p - WORLD.xy - vec2f(q.x * 0.940 - q.y * 0.342, q.x * 0.342 + q.y * 0.940);
            let hidden = sin(a) < 0.0 && length(p - WORLD.xy) < WORLD.z; let r = 0.0165;
            c *= step(WORLD.z, length(p - WORLD.xy));
            if (!hidden) { lay(&c, melt(pk(dark, rgb(0x3A2C66u), rgb(0xB09ED8u)), pk(dark, rgb(0xFFDCC0u), rgb(0xFFF8F2u)), 0.46 + 0.8 * dot(d / r, vec2f(-0.74, -0.52))), ss(px, -px, length(d) - r)); }
        }
        case 5u: {
            drift(&c, p, t, 30.0, pk(dark, rgb(0x8A8E98u), vec3f(1.0)), pf(dark, 0.50, 0.90), 0.05, 0.46);
            passing_shade(&c, p, t, pk(dark, rgb(0x0A2030u), rgb(0x4E8A78u)), pf(dark, 0.46, 0.34), 0.58);
            lay(&c, bird, birds(p, t, 0.35, 0.27, px) * 0.80);
        }
        case 6u: {
            twinkle(&c, p, t, dark, 0.34);
            let x = (t * 0.021 + 0.5) % 2.2 - 0.3; let y = 0.20 - x * 0.045;
            lay(&c, pk(dark, rgb(0xFF7A6Eu), rgb(0xD9695Eu)), ss(0.0044, 0.0, length(p - vec2f(x, y))) * step(0.55, fract(t * 0.8)));
            lay(&c, pk(dark, vec3f(1.0), rgb(0x7888B0u)), ss(0.0028, 0.0, length(p - vec2f(x - 0.010, y))) * 0.9);
            lay(&c, vec3f(1.0), ss(0.0022, 0.0, abs(p.y - 0.20 + p.x * 0.045 + 0.0006)) * step(p.x, x - 0.014) * exp((p.x - x) * 7.0) * pf(dark, 0.26, 0.70));
            let haze = ss(0.44, 0.76, fbm(vec2f(p.x * 1.2 - t * 0.018, p.y * 5.0 + 3.0), 4) + g * 0.08) * ss(0.36, 0.60, p.y) * ss(1.0, 0.74, p.y);
            lay(&c, pk(dark, rgb(0xE08A70u), rgb(0xFFF4EAu)), haze * pf(dark, 0.36, 0.66));
            lay(&c, bird, birds(p, t, 0.75, 0.42, px) * 0.60);
        }
        case 7u: {
            lay(&c, pk(dark, rgb(0xA6ECD2u), vec3f(1.0)), shafts(p, t) * pf(dark, 0.30, 0.56));
            let a = pk(dark, rgb(0xD8649Au), rgb(0xF4A8CCu)); let b = pk(dark, rgb(0xFFC0B0u), rgb(0xFFEAF0u));
            for (var k = 0; k < 4; k++) {
                let n = f32(k); let h = hash(vec2f(n, 12.0)); let rise = fract(h + n * 0.27 - t * (0.0050 + 0.0022 * h)); let r = 0.030 + 0.026 * hash(vec2f(n, 4.0));
                medusa(&c, p, t + n * 3.0, vec2f(0.20 + 0.40 * n + 0.05 * sin(t * 0.11 + n * 2.0), -0.22 + 1.36 * rise - 0.008 * sin(t * 0.95 + n)), r, a, b, 0.88);
            }
            for (var k = 0; k < 2; k++) {
                let cells = pf(k == 0, 7.0, 13.0); let q = vec2f(p.x + 0.012 * sin(t * 0.7 + p.y * 9.0 + f32(k)), p.y + t * (0.045 - 0.012 * f32(k))) * cells + vec2f(f32(k) * 9.0); let i = floor(q);
                if (hash(i + vec2f(19.0)) < 0.84) { continue; }
                let r = length(q - i - vec2f(0.5) - (vec2f(hash(i + vec2f(1.0)), hash(i + vec2f(2.0))) - 0.5) * 0.6); let big = mix(0.04, 0.10, hash(i + vec2f(6.0))); let e = px * cells * 1.4;
                lay(&c, pk(dark, rgb(0xBFF3EEu), vec3f(1.0)), ss(e, -e, abs(r - big) - 0.010) * 0.62 + ss(big, 0.0, r) * 0.14);
            }
        }
        case 8u: {
            // Far lightning lights the cloud from inside, slowly: it never flashes.
            let turn = floor(t / 7.0); let go = fract(t / 7.0) * 7.0; let at = vec2f(0.30 + 1.0 * hash(vec2f(turn, 4.0)), 0.16 + 0.12 * hash(vec2f(turn, 9.0)));
            let flare = ss(0.0, 0.35, go) * exp(-max(go - 0.35, 0.0) * 1.5);
            lay(&c, pk(dark, rgb(0xF6E2D8u), vec3f(1.0)), flare * pool(rough(p, 0.05), at, vec2f(0.34, 0.15), 0.1) * pf(dark, 0.62, 0.76));
            for (var k = 0; k < 2; k++) {
                let n = f32(k); let q = vec2f(p.x + p.y * 0.20, p.y); let cells = 54.0 - 22.0 * n; let i = floor(q.x * cells); let h = hash(vec2f(i, n + 3.0));
                if (h < 0.35) { continue; }
                let y = fract(q.y * (1.6 - 0.5 * n) - t * (0.95 + 0.35 * h + 0.35 * n) + h * 9.0); let d = abs(fract(q.x * cells) - 0.5) / cells;
                lay(&c, pk(dark, rgb(0xC6D0F0u), rgb(0x8CA0C4u)), ss(0.0016 + 0.0007 * n, 0.0, d) * ss(0.86, 0.97, y) * ss(1.0, 0.985, y) * ss(0.30, 0.46, p.y) * (0.42 + 0.26 * n));
            }
            passing_shade(&c, p, t * 1.4, pk(dark, rgb(0x101A3Cu), rgb(0x7088A8u)), pf(dark, 0.44, 0.32), 0.70);
        }
        case 9u: {
            // Smoke from the chimney of the near house.
            let up = 0.672 - p.y;
            if (up > 0.0 && up < 0.26) {
                let mid = 0.562 + up * 0.30 + 0.018 * sin(up * 26.0 - t * 0.55) * ss(0.0, 0.12, up); let puff = noise(vec2f((p.x - up * 0.3) * 22.0, p.y * 22.0 + t * 0.42)) + g * 0.20;
                lay(&c, pk(dark, rgb(0xC0B8D4u), vec3f(1.0)), exp(-sq((p.x - mid) / (0.008 + up * 0.17))) * ss(0.26, 0.04, up) * ss(0.22, 0.66, puff) * 0.62);
            }
            let s = snowfall(p, t, px, dark); c = s + c * (1.0 - s.a);
            lay(&c, rgb(0xFFE58Cu), (0.46 + 0.25 * sin(t * 1.8) + 0.14 * sin(t * 3.1)) * exp(-length(rough(p, 0.008) - TREE_TOP + vec2f(0.0, 0.009)) * 34.0));
        }
        case 10u: {
            drift(&c, p, t, 41.0, pk(dark, rgb(0xC0808Eu), vec3f(1.0)), pf(dark, 0.36, 0.60), 0.03, 0.34);
            let lake = p.y - 0.640;
            if (lake > 0.0 && p.y < 0.76) {
                let wave = noise(p * vec2f(13.0, 170.0) + vec2f(t * 0.30, -t * 0.55));
                lay(&c, pk(dark, rgb(0xFFC8B4u), vec3f(1.0)), ss(0.55, 0.80, wave + g * 0.14) * (0.22 + exp(-sq((p.x - 0.50) / (0.08 + lake)))) * ss(0.0, 0.02, lake) * ss(0.76, 0.70, p.y) * 0.62);
            }
            let s = snowfall(p, t * 0.62, px, dark); c = s + c * (1.0 - s.a);
        }
        case 11u: {
            drift(&c, p, t, 23.0, pk(dark, rgb(0xE07A5Cu), rgb(0xFFF6EAu)), pf(dark, 0.46, 0.80), 0.04, 0.42);
            let b = beacon(p, t, dark); c = b + c * (1.0 - b.a);
            lay(&c, bird, birds(p, t, 0.48, 0.30, px) * 0.78);
        }
        case 12u: {
            let mist1 = ss(0.46, 0.76, fbm(vec2f(p.x * 1.6 - t * 0.020, p.y * 5.0 + 11.0), 3) + g * 0.08);
            lay(&c, pk(dark, rgb(0x7E9E56u), rgb(0xFFFDE4u)), mist1 * ss(0.44, 0.64, p.y) * ss(0.92, 0.74, p.y) * pf(dark, 0.34, 0.60));
            let s = swarm(p, t, dark, px); c = s + c * (1.0 - s.a);
        }
        case 13u: {
            let depth = salt_depth(p);
            drift(&c, p, t, 9.0, pk(dark, rgb(0xC26E70u), rgb(0xFFF6ECu)), pf(dark, 0.46, 0.78), 0.05, 0.40);
            if (depth > 0.012) {
                let wave = noise(p * vec2f(19.0, 104.0) + vec2f(-t * 0.24, t * 0.40)); let there = ss(0.012, 0.085, depth);
                lay(&c, pk(dark, rgb(0xFFC79Eu), rgb(0xFFFDF2u)), ss(0.50, 0.80, wave + g * 0.14) * exp(-sq((p.x - 0.40) / (0.10 + 0.26 * depth))) * there * 0.62);
                // The clouds go by in the ponds too.
                lay(&c, pk(dark, rgb(0xE2A08Cu), vec3f(1.0)), cloud(vec2f(p.x - t * 0.014, p.y), vec2f(1.8, 3.6), 14.0, 0.47) * there * pf(dark, 0.26, 0.46));
            }
        }
        case 14u: {
            let d = estuary_shore(p);
            if (d < -0.014) {
                let sweep = noise(vec2f(d * 62.0 + p.y * 4.0, p.y * 8.0 - t * 0.34)) + g * 0.14;
                lay(&c, pk(dark, rgb(0x9CDCC4u), vec3f(1.0)), ss(0.54, 0.80, sweep) * ss(-0.014, -0.040, d) * ss(-0.40, -0.12, d) * pf(dark, 0.40, 0.60));
            }
            // Flamingos seen from above, and their shade on the water.
            lay(&c, pk(dark, rgb(0x0A2844u), rgb(0x4C8CA0u)), birds(p - vec2f(0.022, 0.030), t * 1.4, 0.55, 0.52, px) * 0.40);
            lay(&c, pk(dark, rgb(0xFFA0A6u), rgb(0xF07E92u)), birds(p, t * 1.4, 0.55, 0.52, px));
            passing_shade(&c, p, t, pk(dark, rgb(0x0A2038u), rgb(0x4C8A98u)), pf(dark, 0.26, 0.16), -0.20);
        }
        case 15u, 16u, 17u: { c = passing(kind, p, t, dark); if (kind == 17u) { lay(&c, bird, birds(p, t, 0.28, 0.24, px) * 0.80); } }
        case 18u: {
            drift(&c, p, t, 52.0, pk(dark, rgb(0xC46A66u), rgb(0xFFF8EEu)), pf(dark, 0.46, 0.80), 0.04, 0.40);
            passing_shade(&c, p, t, pk(dark, rgb(0x24123Cu), rgb(0xA0746Eu)), pf(dark, 0.50, 0.34), 0.66);
            // A condor that turns over the gap without beating its wings.
            let a = t * 0.20; let at = vec2f(0.66 + 0.17 * cos(a), 0.32 + 0.045 * sin(a)); let bank = 0.35 * cos(a); let d0 = p - at;
            let d = vec2f(d0.x * cos(bank) + d0.y * sin(bank), d0.y * cos(bank) - d0.x * sin(bank)) / 0.036; let x = abs(d.x);
            if (x < 1.1) { lay(&c, bird, max(ss(0.10, 0.02, abs(d.y + 0.20 * x * (1.5 - x) + 0.05) - 0.10 * (1.0 - 0.45 * x) - 0.02 * sin(x * 40.0) * step(0.8, x)) * step(x, 1.0), ss(0.05, 0.0, length(d * vec2f(1.0, 0.42)) - 0.12)) * 0.92); }
        }
        case 19u: { c = plunge(p, t, dark); lay(&c, bird, birds(p, t, 0.30, 0.13, px) * 0.80); }
        case 20u: {
            drift(&c, p, t, 61.0, pk(dark, rgb(0xC47490u), vec3f(1.0)), pf(dark, 0.44, 0.76), 0.04, 0.38);
            let shade = pk(dark, rgb(0x2A1A4Au), rgb(0x8A7CB4u));
            balloon(&c, p, vec2f((t * 0.0034 + 0.20) % 2.0 - 0.2, 0.215 + 0.010 * sin(t * 0.21)), 0.042, pk(dark, rgb(0xF2745Cu), rgb(0xFF9E86u)), pk(dark, rgb(0xFFD9A0u), rgb(0xFFF2D2u)), shade, px);
            balloon(&c, p, vec2f((t * 0.0026 + 1.06) % 2.0 - 0.2, 0.300 + 0.008 * sin(t * 0.17 + 2.0)), 0.023, pk(dark, rgb(0x9A74E0u), rgb(0xB79CF0u)), pk(dark, rgb(0xF7C6D8u), rgb(0xFFE8F0u)), shade, px);
            // The wind goes over the rows in waves.
            let f = furrow(p);
            if (f.y > 0.0) {
                let gust = noise(vec2f(p.x * 2.2 - t * 0.22, sqrt(f.y) * 7.0 - t * 0.34)) + g * 0.12; let bush = ss(0.95, 0.45, abs(fract(f.x) - 0.5) * 2.0);
                lay(&c, pk(dark, rgb(0xD9B2FFu), vec3f(1.0)), ss(0.50, 0.82, gust) * mix(0.6, bush, ss(0.02, 0.30, f.y)) * ss(0.0, 0.05, f.y) * pf(dark, 0.42, 0.56));
            }
        }
        case 21u: {
            let lean = p.x - p.y * 0.34; let ray = ss(0.46, 0.76, noise(vec2f(lean * 7.0 + t * 0.035, 2.0 + t * 0.03)) + g * 0.12) * exp(-sq((p.x - 0.90) / 0.52)) * ss(1.0, 0.30, p.y);
            lay(&c, pk(dark, rgb(0xDCE68Eu), rgb(0xFFFFF0u)), ray * pf(dark, 0.34, 0.62));
            for (var k = 0; k < 2; k++) {
                let n = f32(k); let leaf = carried(p, t + n * 9.0, 7.0 - 2.4 * n, 0.66, vec2f(0.014, 0.048 + 0.014 * n), vec2f(0.105, 0.030));
                lay(&c, mix(pk(dark, rgb(0xC8D468u), rgb(0xA8C860u)), pk(dark, rgb(0xE8B45Cu), rgb(0xE8C468u)), step(0.88, leaf.y)), leaf.x * 0.92);
            }
        }
        case 22u: {
            c = swash(p, t, dark);
            passing_shade(&c, p, t, pk(dark, rgb(0x0A1C44u), rgb(0x5C94B4u)), pf(dark, 0.36, 0.26), -0.20);
            lay(&c, pk(dark, rgb(0x0A2444u), rgb(0x4C88A8u)), birds(p - vec2f(0.028, 0.036), t * 1.3, 0.20, 0.36, px) * 0.42);
            lay(&c, vec3f(1.0), birds(p, t * 1.3, 0.20, 0.36, px));
        }
        case 23u: {
            drift(&c, p, t, 74.0, pk(dark, rgb(0xB483A8u), vec3f(1.0)), pf(dark, 0.40, 0.80), 0.04, 0.44);
            lay(&c, bird, birds(p, t, 0.66, 0.25, px) * 0.72);
            // The flowers fall from the tree and go with the wind.
            for (var k = 0; k < 3; k++) {
                let n = f32(k); let petal = carried(p, t + n * 13.0, 15.0 - 3.6 * n, 0.52, vec2f(-0.030 - 0.010 * n, 0.044 + 0.010 * n), vec2f(0.105, 0.072));
                let there = ss(0.30, 0.46, p.y + 0.22 * max(CROWN.x - p.x, 0.0)) * ss(0.40, -0.10, p.x - CROWN.x) * ss(-1.25, -0.30, p.x - CROWN.x);
                lay(&c, mix(pk(dark, rgb(0xCDAEFAu), rgb(0xB08CF0u)), pk(dark, rgb(0xF3DCFFu), rgb(0xCFB6FAu)), step(0.78, petal.y)), petal.x * there * 0.95);
            }
        }
        default: {}
    }
    return c;
}
/// Work in straight colour so a translucent particle has the same limit as an opaque sun.
/// Apply the limit after the grain: even a single bright fleck can cross a thin stroke.
fn printed(c: vec4f, dark: bool, grain: f32) -> vec4f {
    if (c.a <= 0.0) { return vec4f(0.0); }
    let weights = vec3f(0.2126, 0.7152, 0.0722);
    // The computer keeps the broken edges in the artwork, but prints the paper texture at the window's own scale.
    var colour = saturate(c.rgb / c.a + vec3f(select(grain, 0.0, look.calm >= 2u)));
    let tone = dot(colour, weights);
    if (look.calm == 0u || look.calm == 3u) {
        // Gallery swatches have no words and can carry more contrast.
        if (dark && tone > 0.40) { colour *= (0.40 + (tone - 0.40) * 0.52) / tone; }
        if (!dark && tone < 0.74) { colour += vec3f((0.74 - tone) * 0.45); }
    } else if (look.calm == 2u) {
        // Keep light and shadow apart even at the bright end of a sunset. Fit the hue to the
        // available headroom instead of adding the same tint to the sky and the foreground.
        let hue = colour - vec3f(tone);
        if (dark) {
            let level = 0.024 + 0.295 * pow(tone, 0.86);
            colour = max(vec3f(0.0), vec3f(level) + hue * (0.92 - 0.46 * tone));
            let value = sqrt(dot(colour * colour, weights));
            colour *= min(1.0, 0.314 / max(value, 0.001));
        } else {
            let level = 0.702 + 0.274 * pow(tone, 2.65);
            let peak = max(hue.r, max(hue.g, hue.b));
            colour = vec3f(level) + hue * min(1.32, (1.0 - level) / max(peak, 0.001));
        }
    } else {
        // Behind words everything lives in a band: by day neither white nor dark, by night neither black nor bright. Light and
        // shade are gathered into it and the colour is carried over whole, instead of being washed with white or put out.
        let air = rgb(look.haze); let breath = (air - vec3f(dot(air, weights))) * 0.35;
        var level = 0.0; var hue = colour - vec3f(tone);
        if (dark) {
            level = 0.095 + 0.275 * tone / (tone + 0.28);
            hue = hue * min(level / max(tone, 0.04), 1.8) + breath;
            // A pure red or blue behind white words tires the eye: the strongest ones are held back, the quiet ones are left alone.
            let strong = length(hue); hue /= 1.0 + 5.0 * strong * strong;
        } else {
            level = mix(0.705, 0.915, pow(saturate((tone - 0.42) / 0.58), 1.15));
            hue = hue * 1.15 + breath;
        }
        // As much of the colour as fits: past white or black it would turn into another one.
        let most = max(hue.r, max(hue.g, hue.b)); let least = min(hue.r, min(hue.g, hue.b));
        hue *= min(1.0, min((1.0 - level) / max(most, 0.0001), level / max(-least, 0.0001)));
        colour = vec3f(level) + hue;
        // RMS also catches saturated reds and blues that look dim in a simple average.
        let value = sqrt(dot(colour * colour, weights));
        if (dark && value > 0.26) { let over = value - 0.26; colour *= (0.26 + 0.064 * over / (0.064 + over)) / value; }
    }
    return vec4f(saturate(colour) * pf(look.straight != 0u, 1.0, c.a), c.a);
}

/// The window cuts the sheet at its sides, or above and below: `crop` is the part of it that is seen.
@fragment fn life_fragment(at: Spot) -> @location(0) vec4f {
    let uv = vec2f(0.5 + look.shift, 0.5) + (at.uv - 0.5) * look.crop; let p = vec2f(uv.x * 1.6, uv.y);
    let dark = look.dark != 0u;
    pixel = at.pos.xy;
    return printed(alive(look.kind, p, look.time, dark, 0.75 * look.crop.y / look.size.y), dark, 0.0);
}

// A still sheet is whole (`crop` of one); a picture of the settings is a window on a sheet of the same shape.
@fragment fn scene_fragment(at: Spot) -> @location(0) vec4f {
    let uv = vec2f(0.5 + look.shift, 0.5) + (at.uv - 0.5) * look.crop; let p = vec2f(uv.x * look.size.x / look.size.y * look.crop.y / look.crop.x, uv.y);
    let px = 0.75 * look.crop.y / look.size.y;
    let dark = look.dark != 0u; let front = look.front != 0u;
    pixel = at.pos.xy;
    var c = vec4f(0.0);
    switch look.kind {
        case 0u: { c = aurora(p, dark, front, px); }
        case 1u: { c = dunes(p, dark, front, px); }
        case 2u: { c = mist(p, dark, front, px); }
        case 3u: { c = tide(p, dark, front, px); }
        case 4u: { c = nebula(p, dark, front, px); }
        case 5u: { c = hills(p, dark, front, px); }
        case 6u: { c = city(p, dark, front, px); }
        case 7u: { c = abyss(p, dark, front, px); }
        case 8u: { c = rain(p, dark, front, px); }
        case 9u: { c = christmas_eve(p, dark, front, px); }
        case 10u: { c = glacier(p, dark, front, px); }
        case 11u: { c = lighthouse(p, dark, front, px); }
        case 12u: { c = fireflies(p, dark, front, px); }
        case 13u: { c = salt_terraces(p, dark, front, px); }
        case 14u: { c = estuary(p, dark, front, px); }
        case 15u: { c = volcano(p, dark, front, px); }
        case 16u: { c = terraces(p, dark, front, px); }
        case 17u: { c = summits(p, dark, front, px); }
        case 18u: { c = canyon(p, dark, front, px); }
        case 19u: { c = falls(p, dark, front, px); }
        case 20u: { c = lavender(p, dark, front, px); }
        case 21u: { c = bamboo(p, dark, front, px); }
        case 22u: { c = beach(p, dark, front, px); }
        case 23u: { c = jacaranda(p, dark, front, px); }
        case 24u: { c = meadow(p, dark, front); }
        default: { if (!front) { c = vec4f(gradient(look.kind, p, dark), 1.0); } }
    }
    let tone = dot(c.rgb, vec3f(0.2126, 0.7152, 0.0722)) / max(c.a, 0.001);
    return printed(c, dark, grit() * grain_of(dark, tone));
}

// MARK: The reveal

/// A new background opens like light from where it was chosen: its picture, seen through a circle that grows with a soft edge.
struct Reveal { from_px: vec2f, reach: f32, inner: f32, outer: f32, pad0: f32, pad1: f32, pad2: f32 };
@group(1) @binding(0) var<uniform> reveal: Reveal;
@group(1) @binding(1) var whole: texture_2d<f32>;
@fragment fn reveal_fragment(at: Spot) -> @location(0) vec4f {
    let c = textureSampleLevel(whole, smoothly, at.uv, 0.0);
    let r = length(at.pos.xy - reveal.from_px) / reveal.reach;
    let a = 1.0 - saturate((r - reveal.inner) / max(reveal.outer - reveal.inner, 0.0001));
    return vec4f(c.rgb, a * c.a);
}
