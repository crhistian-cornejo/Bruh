// Peaks, ice and stone, printed with grain.

// MARK: Aurora

fn curtain(p: vec2f, base: f32, seed: f32, tall: f32) -> f32 {
    let bend = (fbm(vec2f(p.x * 1.1 + seed, seed * 3.0), 3) - 0.45) * 0.42;
    let foot = base + bend + 0.035 * sin(p.x * 7.0 + seed * 9.0);
    let up = foot - p.y;
    let rays = 0.45 + 0.55 * noise(vec2f(p.x * 26.0 + bend * 40.0, seed)) * (0.55 + 0.45 * noise(vec2f(p.x * 70.0, seed + 2.0)));
    // Its foot is the brightest, and it goes out under it little by little.
    var light = 0.0;
    if (up > 0.0) { light = exp(-up / tall); } else { light = exp(up * mix(16.0, 34.0, noise(vec2f(p.x * 9.0, seed + 5.0)))); }
    return light * rays * (0.35 + 0.65 * ss(0.25, 0.7, fbm(vec2f(p.x * 0.9 + seed * 5.0, seed), 3)));
}
fn aurora(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit();
    if (!front) {
        var c = sky(p, dark, vec3u(0x060B1Eu, 0x0B2338u, 0x1C5058u), vec3u(0xD9E6FAu, 0xE3F3F1u, 0xF7F7E6u), 1.25);
        let q = rough(p, 0.020);
        let a = curtain(q, 0.48, 1.3, 0.22); let b = curtain(q + vec2f(0.31, 0.0), 0.36, 4.1, 0.19); let high = ss(0.50, 0.05, q.y);
        c = mix(c, mix(pk(dark, rgb(0x2FD39Au), rgb(0x8FE3C0u)), pk(dark, rgb(0x8A5CE8u), rgb(0xC9B4F8u)), high), saturate(a * pf(dark, 0.62, 0.74)));
        c = mix(c, mix(pk(dark, rgb(0x27A7C4u), rgb(0xA0DAF0u)), pk(dark, rgb(0xB04CC0u), rgb(0xEFBDEAu)), high), saturate(b * pf(dark, 0.44, 0.60)));
        c += pk(dark, vec3f(0.6), vec3f(0.0)) * stars(p, 38.0, 0.955) * ss(0.55, 0.10, p.y);
        for (var k = 0; k < 2; k++) {
            let n = f32(k); let x = p.x + 0.35 + n * 2.7; let seed = 21.0 + n * 4.0; let wide = 3.1 - 0.3 * n;
            let line = 0.735 + 0.075 * n - (0.44 - 0.09 * n) * sq(ridge(x, seed, wide, 1.0)) - 0.05 * ridge(x, 3.0 + n, 7.0, 1.0); let down = p.y - line;
            // A face takes the light when the crest over it falls towards it.
            let up1 = x + down * 0.55 + 0.05 * noise(vec2f(x * 9.0, down * 12.0)); let face = (ridge(up1 + 0.03, seed, wide, 1.6) - ridge(up1 - 0.03, seed, wide, 1.6)) * 5.0;
            var snow = melt(pk(dark, rgb(0x14304Cu), rgb(0xA9C3DCu)), pk(dark, rgb(0x6FC0B4u), rgb(0xF4FCF6u)), ss(-0.22, 0.42, face));
            snow = mix(snow, pk(dark, rgb(0x0C2036u), rgb(0xD6E8ECu)), ss(0.02, 0.22, down + g * 0.05) * 0.86);
            c = mix(c, snow, ss(-px, px, down));
        }
        return vec4f(c, 1.0);
    }
    var c = vec4f(0.0);
    let bank = 0.905 - 0.060 * sin(p.x * 2.4 + 0.6) - 0.02 * noise(vec2f(p.x * 6.0, 4.0));
    lay(&c, pk(dark, rgb(0x0B2030u), rgb(0x8FB4BCu)), ss(-px, px, p.y - bank + pines(p.x, 38.0, 5.0) * 0.050) * 0.94);
    let near1 = 1.0 - 0.050 * sin(p.x * 3.1 + 2.0);
    lay(&c, pk(dark, rgb(0x050E19u), rgb(0x6E979Eu)), ss(-px, px, p.y - near1 + pines(p.x + 3.0, 15.0, 9.0) * 0.150));
    return c;
}

// MARK: Glacier

fn glacier(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit(); let shore = 0.640;
    let ice = pk(dark, rgb(0x9AD6E6u), rgb(0xFAFFFFu)); let deep = pk(dark, rgb(0x103A5Eu), rgb(0x7FBCD8u));
    if (!front) {
        let lake = p.y - shore; let ripple = noise(p * vec2f(12.0, 150.0));
        // The same mountains fold over the water, cut by small waves.
        let q = vec2f(p.x + max(lake, 0.0) * (ripple - 0.5) * 0.30, shore - abs(lake));
        var c = sky(q, dark, vec3u(0x0C1238u, 0x4A4488u, 0xE08A86u), vec3u(0xA9CDF2u, 0xF6D8DEu, 0xFFF1DCu), 1.65);
        c = disc(c, q, vec2f(0.50, 0.30), 0.062, pk(dark, rgb(0xFFE6C4u), rgb(0xFFFBEEu)), 0.50, px);
        for (var k = 0; k < 3; k++) {
            let n = f32(k); let x = q.x - (0.22 + 0.44 * n); let side = max(abs(x) - 0.004, 0.0);
            let peak = 0.355 - 0.080 * n * (2.0 - n) * 0.5 - 0.085 * step(1.5, n) + side * pf(x > 0.0, 0.78, 0.98) - 0.42 * side * side - 0.10 * (ridge(q.x, n + 13.0, 8.0, 1.6) - 0.5);
            let down = q.y - peak;
            let cut = x * 1.1 + 0.30 * down * sin(n * 2.0 + 1.0) + 0.17 * (fbm(q * vec2f(11.0, 5.0) + vec2f(n), 4) - 0.46);
            let lit = mix(pk(dark, rgb(0xF2A6A8u), rgb(0xFFF6F0u)), ice, ss(0.0, 0.24, down));
            var rock = melt(lit, mix(deep, ice, 0.12), ss(-0.09, 0.10, cut));
            rock = mix(rock, pk(dark, rgb(0x5C5C98u), rgb(0xCFE2F2u)), ss(0.10, 0.36, down + g * 0.06) * 0.80);
            c = mix(c, rock, ss(-px, px, down));
        }
        if (lake > 0.0) { c = mix(c, mix(deep, ice, ripple * 0.42), 0.40 + 0.35 * ss(0.0, 0.2, lake)); }
        return vec4f(c, 1.0);
    }
    var c = vec4f(0.0);
    // Walls of ice: a white lip, and blue where it goes down.
    for (var k = 0; k < 3; k++) {
        let n = f32(k); let x = p.x + n * 3.0;
        let top = 0.735 + 0.092 * n - 0.085 * ss(0.20, 0.85, abs(p.x - 0.72)) - 0.055 * ridge(x, n + 3.0, 2.3, 1.1); let down = p.y - top;
        let crack = noise(vec2f(x * 19.0 + down * 9.0, n * 7.0)) * 0.65 + noise(vec2f(x * 47.0 - down * 16.0, n * 3.0)) * 0.35;
        var wall = melt(deep, ice, 0.18 + 0.62 * crack - n * 0.08 - down * 1.4);
        wall = mix(wall, ice, ss(0.030 + 0.030 * crack, 0.004, down + g * 0.010) * 0.92);
        lay(&c, wall, ss(-px, px, down));
    }
    return c;
}

// MARK: Volcano

const CRATER: vec2f = vec2f(1.02, 0.235);
fn volcano(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit();
    if (!front) {
        let q = rough(p, 0.030);
        var c = pk(dark, ramp(0x111B3Au, 0x4B3158u, 0xC2684Au, q.y * 1.45), ramp(0xCFE0F0u, 0xF6E1D8u, 0xFBCFA4u, q.y * 1.45));
        c += pk(dark, vec3f(0.55), vec3f(0.0)) * stars(p, 34.0, 0.965) * ss(0.42, 0.08, p.y);
        // A slope that opens towards its foot, and a crater a little broken.
        let d = p.x - CRATER.x; let side = max(abs(d) - 0.052, 0.0);
        let rim = 0.010 * noise(vec2f(p.x * 46.0, 3.0)) * ss(0.12, 0.02, abs(d));
        let crest = CRATER.y + rim + 0.94 * side - 0.50 * side * side + 0.012 * (noise(vec2f(p.x * 17.0, 8.0)) - 0.5);
        let down = p.y - crest;
        let a = d / (p.y - CRATER.y + 0.10);
        let gully = noise(vec2f(a * 13.0, p.y * 2.4)) * 0.6 + noise(vec2f(a * 31.0, p.y * 5.0 + 4.0)) * 0.4;
        let shade = ss(-0.26, 0.44, a + (gully - 0.5) * 0.85 + g * 0.24);
        var rock = mix(pk(dark, rgb(0x9A5A58u), rgb(0xE9B49Cu)), pk(dark, rgb(0x241C3Au), rgb(0xA6889Cu)), shade);
        let snow = ss(0.05, -0.05, p.y - CRATER.y - 0.115 + (gully - 0.5) * 0.24 + g * 0.022);
        rock = mix(rock, mix(pk(dark, rgb(0xE9C9C2u), rgb(0xFFFAF4u)), pk(dark, rgb(0x6A6A98u), rgb(0xCFD0E4u)), shade), snow);
        rock = mix(rock, pk(dark, rgb(0x8A4C50u), rgb(0xF8D2B4u)), 0.78 * ss(0.44, 0.80, p.y + g * 0.05));
        return vec4f(mix(c, rock, ss(-px, px, down)), 1.0);
    }
    var c = vec4f(0.0);
    let mid = 0.775 - 0.12 * ridge(p.x, 4.0, 2.0, 0.7);
    lay(&c, mix(pk(dark, rgb(0x5A3448u), rgb(0xD7A796u)), pk(dark, rgb(0x2E2038u), rgb(0xE6BFA2u)), ss(0.0, 0.20, p.y - mid + g * 0.05)), ss(-px, px, p.y - mid));
    // The fields at its feet, each with its own light.
    let near1 = 0.865 - 0.055 * sin(p.x * 2.6 + 0.7) - 0.018 * noise(vec2f(p.x * 6.0, 2.0));
    let deep = p.y - near1; let row = floor(sqrt(max(deep, 0.0)) * 13.0 + 0.35 * sin(p.x * 5.0)); let plot = hash(vec2f(floor(p.x * 5.0 + row * 0.7 + deep * 3.0), row));
    let field = mix(pk(dark, rgb(0x1B2A2Eu), rgb(0xA8B98Au)), pk(dark, rgb(0x39422Fu), rgb(0xD8CE92u)), saturate(plot + g * 0.22));
    lay(&c, field, ss(-px, px, deep));
    return c;
}

// MARK: Terraces

/// Round terraces going down to the middle of the valley, as those of Moray: a wall in shade and a step of grass.
fn terraces(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit();
    let horizon = 0.335 - 0.030 * sin(p.x * 2.2 + 0.4);
    if (!front) {
        let q = rough(p, 0.028);
        var c = pk(dark, ramp(0x10253Au, 0x2E5560u, 0xB59664u, q.y * 2.4), ramp(0xBFDDEAu, 0xE2EEE0u, 0xFBE7B8u, q.y * 2.4));
        for (var k = 0; k < 2; k++) {
            let n = f32(k); let line = 0.235 + 0.075 * n - (0.17 - 0.05 * n) * ridge(p.x + n * 3.0, 11.0 + n * 5.0, 3.0, 0.9);
            let tint = mix(pk(dark, rgb(0x3C5A68u), rgb(0xB9CFCFu)), pk(dark, rgb(0x234448u), rgb(0x9DBDA9u)), n);
            c = mix(c, mix(tint, pk(dark, rgb(0x8A7F5Eu), rgb(0xF0E6C2u)), 0.60 * ss(0.0, 0.16, p.y - line + g * 0.05)), ss(-px, px, p.y - line));
        }
        return vec4f(c, 1.0);
    }
    let land1 = p.y - horizon;
    if (land1 < -px) { return vec4f(0.0); }
    let d = (p - vec2f(0.98, 0.70)) * vec2f(1.0, 1.92);
    let swell = 1.0 + 0.034 * sin(atan2(d.y, d.x) * 2.0 + 0.8) + 0.012 * sin(atan2(d.y, d.x) * 3.0);
    let r = length(d) * swell; let steps = r * 11.5; let n = floor(steps); let f = fract(steps);
    let facing = dot(d / max(length(d), 0.001), normalize(vec2f(0.80, 0.60)));
    let tone = noise(vec2f(n * 3.1, 2.0));
    var grass = mix(pk(dark, rgb(0x2F6446u), rgb(0xBFDB97u)), pk(dark, rgb(0x5C7F3Eu), rgb(0xDDE6A0u)), saturate(tone + 0.42 * facing + g * 0.20));
    // Each step is lighter at its edge, and the wall under it takes the sun only on the far side.
    grass = mix(grass, pk(dark, rgb(0xA9A95Cu), rgb(0xF6F0BEu)), 0.55 * ss(0.62, 0.06, f + g * 0.16) * ss(-0.5, 0.9, facing));
    let wall = mix(pk(dark, rgb(0x152F2Eu), rgb(0x86A47Eu)), pk(dark, rgb(0x9C7B4Au), rgb(0xF0D59Au)), ss(-0.35, 0.55, facing + g * 0.35));
    let thick = 0.24 + 0.14 * ss(0.3, -0.8, d.y); let e = max(px * 14.0, 0.02);
    var c = mix(grass, wall, ss(1.0 - thick - e, 1.0 - thick + e, f) * step(0.5, n));
    let floor1 = ss(1.0 + e, 1.0 - e, steps);
    c = mix(c, mix(pk(dark, rgb(0x6F9150u), rgb(0xE8EFB2u)), grass, 0.35 + 0.3 * g), floor1);
    // Far from the middle the land goes back to being a hillside.
    c = mix(c, pk(dark, rgb(0x1F4038u), rgb(0xC3D8A2u)), ss(8.4, 12.5, steps + g * 0.9) * 0.88);
    c = mix(c, pk(dark, rgb(0x7F8058u), rgb(0xF2EABFu)), 0.42 * ss(0.12, 0.0, land1 + g * 0.03));
    let a = ss(-px, px, land1);
    return vec4f(c * a, a);
}

// MARK: Summits

/// The tops of the range over a sea of cloud, each line of them farther into the light.
fn summits(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit();
    let cloud = pk(dark, rgb(0x6E7FA6u), rgb(0xFFF4EAu));
    if (!front) {
        let q = rough(p, 0.030);
        var c = pk(dark, ramp(0x0E1836u, 0x35447Au, 0xC98A86u, q.y * 1.55), ramp(0xBBD4F0u, 0xE7E4F2u, 0xFFDCC4u, q.y * 1.55));
        c = mix(c, pk(dark, rgb(0xF0B48Cu), rgb(0xFFF1D6u)), 0.62 * pool(q, vec2f(0.44, 0.46), vec2f(0.46, 0.17), 0.0));
        for (var k = 0; k < 3; k++) {
            let n = f32(k); let x = p.x + n * 2.7;
            let line = 0.555 + 0.085 * n - (0.36 - 0.03 * n) * sq(ridge(x, 21.0 + n * 4.0, 2.6 - 0.4 * n, 1.0)) - 0.05 * ridge(x, 3.0 + n, 7.0, 1.0);
            let down = p.y - line;
            // A face takes the sun when the crest over it falls towards it; the spurs come down leaning.
            let up1 = x + down * 0.55 + 0.05 * noise(vec2f(x * 9.0, down * 12.0)); let wide = 2.6 - 0.4 * n; let seed = 21.0 + n * 4.0;
            let face = (ridge(up1 + 0.030, seed, wide, 1.6) - ridge(up1 - 0.030, seed, wide, 1.6)) * 5.0;
            var rock = mix(pk(dark, rgb(0x55639Au), rgb(0xB9C2E0u)), pk(dark, rgb(0x232C58u), rgb(0x8C98C4u)), n * 0.5);
            rock = mix(rock, pk(dark, rgb(0xE2A692u), rgb(0xFFE3D2u)), 0.78 * ss(-0.10, 0.34, face + g * 0.26) * ss(0.30, 0.0, down));
            let mist1 = ss(0.03, 0.21, down + g * 0.045 + 0.05 * noise(vec2f(x * 5.0, 9.0)));
            c = mix(c, mix(rock, mix(cloud, c, 0.20), mist1), ss(-px, px, down));
        }
        return vec4f(c, 1.0);
    }
    // The billows close by: round above, lost below.
    var c = vec4f(0.0);
    for (var k = 0; k < 3; k++) {
        let n = f32(k); var top = 1.0;
        for (var i = -1; i <= 1; i++) {
            let cell = floor(p.x * (3.4 - 0.6 * n)) + f32(i); let h = hash(vec2f(cell, 31.0 + n)); let wide = 0.17 + 0.12 * h + 0.03 * n;
            let dx = (p.x - (cell + 0.2 + 0.6 * hash(vec2f(cell, 5.0 + n))) / (3.4 - 0.6 * n)) / wide;
            top = min(top, 0.79 + 0.085 * n - (0.075 + 0.05 * h) * sqrt(max(1.0 - dx * dx, 0.0)));
        }
        top -= 0.034 * noise(vec2f(p.x * 7.0 + n * 3.0, n * 5.0)) + 0.012 * noise(vec2f(p.x * 19.0, n * 5.0 + 2.0)) - 0.02;
        let down = p.y - top;
        let body = mix(pk(dark, rgb(0xC79AA0u), rgb(0xFFFFFFu)), pk(dark, mix(rgb(0x56669Cu), rgb(0x2C396Cu), n * 0.5), mix(rgb(0xE9DDEAu), rgb(0xD3D6ECu), n * 0.5)), ss(0.0, 0.13, down + g * 0.05));
        lay(&c, body, ss(-0.010, 0.012, down + g * 0.008) * 0.96);
    }
    return c;
}

// MARK: Canyon

/// Tables of red stone, one behind another, with their layers. Each one is paler the farther it is.
fn mesa(x: f32, seed: f32, wide: f32) -> f32 {
    let h = noise(vec2f(x * wide, seed)); let steps = ss(0.40, 0.47, h) * 0.55 + ss(0.56, 0.61, h) * 0.45;
    return steps + 0.05 * noise(vec2f(x * 24.0, seed + 5.0)) + 0.02 * noise(vec2f(x * 70.0, seed));
}
/// The tables that stand alone at each distance: how high the ground is there, and which way it looks.
fn butte(x: f32, n: f32) -> vec2f {
    var at = array<vec3f, 9>(vec3f(0.30, 0.13, 0.155), vec3f(0.80, 0.045, 0.125), vec3f(1.46, 0.10, 0.170), vec3f(0.06, 0.07, 0.190), vec3f(0.62, 0.075, 0.130), vec3f(1.30, 0.032, 0.185), vec3f(0.36, 0.034, 0.140), vec3f(1.02, 0.09, 0.105), vec3f(1.60, 0.08, 0.150));
    var high = 0.012 * noise(vec2f(x * 9.0, n * 5.0 + 1.0)); var side = 0.0;
    for (var k = 0; k < 3; k++) {
        let b = at[i32(n) * 3 + k]; let worn = 0.012 * (noise(vec2f(x * 60.0, n * 7.0)) - 0.5); let d = abs(x - b.x) - b.y + worn;
        // A flat top, a step, a wall and the slope of what has fallen from it.
        let up = b.z * (0.42 * ss(0.004, -0.004, d) + 0.16 * ss(0.004, -0.004, d - 0.012) + 0.42 * sq(saturate(1.0 - max(d - 0.012, 0.0) / 0.10)));
        if (up > high) { high = up; side = (x - b.x) / b.y; }
    }
    return vec2f(high + 0.004 * noise(vec2f(x * 90.0, n)) * step(0.02, high), clamp(side, -1.0, 1.0));
}
fn canyon(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit();
    let sun = pk(dark, rgb(0xE88A54u), rgb(0xFFDDB4u)); let shade = pk(dark, rgb(0x4A2142u), rgb(0xD49A8Eu));
    if (!front) {
        var c = sky(p, dark, vec3u(0x141A40u, 0x5A3468u, 0xE07A55u), vec3u(0xB6DCEEu, 0xF7E6D6u, 0xFFD5A8u), 1.70);
        c = disc(c, p, vec2f(1.10, 0.335), 0.056, pk(dark, rgb(0xFFD79Eu), rgb(0xFFF8E2u)), 0.55, px);
        for (var k = 0; k < 3; k++) {
            let n = f32(k); let m = butte(p.x, n); let line = 0.640 + 0.040 * n - m.x; let down = p.y - line;
            // The wall goes straight down and its foot opens in rubble; the right side looks at the sun.
            let gully = noise(vec2f(p.x * 34.0 + 0.7 * noise(p * vec2f(9.0, 30.0)), n * 3.0)) - 0.5; let band = noise(vec2f(n * 4.0, p.y * 70.0 + 0.8 * noise(p * 6.0)));
            var rock = melt(shade, sun, 0.46 + 0.42 * m.y + 0.62 * gully * ss(0.0, 0.03, m.x));
            rock = mix(rock, mix(shade, sun, 0.30), ss(0.50, 0.66, band) * 0.42 * ss(0.006, 0.02, down));
            rock = mix(rock, sun, 0.50 * ss(0.010, 0.0, down) * step(0.01, m.x));
            c = mix(c, mix(rock, pk(dark, rgb(0xB0585Au), rgb(0xFBDCC4u)), 0.46 - 0.17 * n + 0.34 * ss(0.05, 0.17, down + g * 0.04)), ss(-px, px, down));
        }
        return vec4f(c, 1.0);
    }
    var c = vec4f(0.0);
    // The two walls the river has opened, and the river.
    let river = 0.80 + 0.20 * sin(p.y * 9.0 + 0.6) * ss(1.05, 0.70, p.y) - 0.10 * (p.y - 0.8);
    let gap = 0.010 + 0.55 * sq(max(p.y - 0.715, 0.0)) * 3.0;
    let off = p.x - river; let edge = abs(off) - gap; let low = p.y - 0.715;
    lay(&c, melt(pk(dark, rgb(0x2B4A6Eu), rgb(0x8CC4CEu)), pk(dark, rgb(0xE39A72u), rgb(0xFFF2D8u)), 0.62 * ss(0.95, 0.70, p.y) * noise(p * vec2f(9.0, 90.0))), ss(-px, px, low) * ss(px, -px, edge));
    let step1 = 7.0 * sqrt(max(edge, 0.0)) + 0.25 * noise(vec2f(p.x * 7.0, p.y * 9.0)); let f = fract(step1);
    let lit = pf(off < 0.0, 0.80, 0.22);
    var wall = melt(shade * 0.86, sun, lit * (1.0 - 0.55 * f) + 0.16 * (noise(p * vec2f(20.0, 44.0)) - 0.5));
    wall = mix(wall, shade * pf(dark, 0.42, 0.82), ss(0.74, 0.96, f + g * 0.10) * 0.85);
    let top = 0.745 - 0.110 * mesa(p.x + 7.0, 21.0, 2.1);
    lay(&c, mix(wall, mix(shade, sun, 0.55), 0.55 * ss(0.10, 0.0, p.y - top + g * 0.03)), ss(-px, px, p.y - top) * ss(-px, px, edge));
    return c;
}
