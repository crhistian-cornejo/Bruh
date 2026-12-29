// Sea, rivers and what lives in them, printed with grain.

// MARK: Tide

/// A rock with a door in it, standing on the water. Below zero is stone.
fn arch(q: vec2f, wide: vec2f, seed: f32) -> f32 {
    let rough = (fbm(q * vec2f(9.0, 6.0) + vec2f(seed), 4) - 0.5) * 0.035;
    // Wider at the foot, its top worn by the wind.
    let u = abs(q.x / wide.x);
    let body = max(abs(q.x) - wide.x * (1.0 - 0.16 * q.y / wide.y), q.y - wide.y * (1.0 + 0.05 * sin(q.x / wide.x * 1.6 + seed) - 0.16 * u * u * u)) + rough;
    let d = vec2f((q.x - wide.x * 0.14 * sin(seed)) / (wide.x * 0.50), q.y / (wide.y * 0.72));
    let door = (1.0 - length(vec2f(d.x, max(0.0, d.y - 0.25) / 0.75))) * wide.x * 0.5 - rough * 0.7;
    return max(body, door);
}
/// What is left of a rock when the sea has taken all it could.
fn stack(q: vec2f, wide: f32, tall: f32, seed: f32) -> f32 {
    let up = q.y / tall; let worn = (noise(vec2f(q.x * 40.0 + seed, q.y * 46.0)) - 0.5) * 0.016 + 0.008 * sin(q.y * 70.0 + seed);
    return max(abs(q.x - 0.12 * wide * sin(up * 3.0 + seed)) - wide * (0.42 + 0.58 * sqrt(max(1.0 - up, 0.0))) + worn, q.y - tall * (1.0 - 0.25 * sq(q.x / wide)));
}
fn tide(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit(); let sea = 0.575; let under = p.y - sea;
    let air = pk(dark, rgb(0xB9788Au), rgb(0xFFE9DAu)); let sun = vec2f(0.66, 0.40);
    var q = p;
    // Under the horizon everything is seen again, broken by the water.
    if (under > 0.0) { let wave = (noise(vec2f(p.x * 6.0, p.y * 60.0 / (0.25 + under * 2.2))) - 0.5) * (0.012 + under * 0.12); q = vec2f(p.x + wave, sea - under * 0.92 + wave * 0.3); }
    if (!front) {
        var c = sky(q, dark, vec3u(0x101C48u, 0x4C4684u, 0xEA8C74u), vec3u(0xB0D6F2u, 0xE4E8F6u, 0xFFDFC4u), 1.75);
        c = disc(c, q, sun, 0.066, pk(dark, rgb(0xFFDDB0u), rgb(0xFFFBEEu)), 0.55, px);
        let up = sea - q.y;
        let far = min(min(stack(vec2f(q.x - 1.02, up), 0.050, 0.135, 2.0), stack(vec2f(q.x - 1.105, up), 0.026, 0.066, 7.0)), min(stack(vec2f(q.x - 0.35, up), 0.040, 0.088, 5.0), stack(vec2f(q.x - 0.29, up), 0.018, 0.045, 1.0)));
        c = mix(c, mix(pk(dark, rgb(0x5C5084u), rgb(0xB9C4DEu)), air, 0.62 * ss(0.09, 0.0, sea - q.y + g * 0.03)), ss(px, -px, far));
        if (under > 0.0) {
            c = mix(c, pk(dark, rgb(0x16244Eu), rgb(0x9CC6DCu)), 0.24 + 0.52 * ss(0.0, 0.40, under + g * 0.06));
            let path = exp(-sq((p.x - sun.x) / (0.045 + under * 0.34))); let glint = ss(0.50, 0.78, noise(vec2f(p.x * 26.0, p.y * 130.0 / (0.3 + under * 2.0))) + g * 0.16);
            c = mix(c, pk(dark, rgb(0xFFC79Au), rgb(0xFFFAEEu)), path * glint * 0.72);
        }
        return vec4f(c, 1.0);
    }
    var c = vec4f(0.0);
    let big = vec2f(q.x - 1.36, sea + 0.015 - q.y); let low = vec2f(q.x - 0.05, sea + 0.015 - q.y);
    let d = min(arch(big, vec2f(0.17, 0.255), 1.0), arch(low, vec2f(0.15, 0.180), 3.6));
    let face = pf(q.x > 0.7, 0.5 + big.x * 4.6, 0.5 - low.x * 3.0) + 0.55 * (fbm(q * vec2f(13.0, 30.0), 4) - 0.47) * 1.3;
    var stone = melt(pk(dark, rgb(0xC8786Au), rgb(0xF2CBB4u)), pk(dark, rgb(0x2C2450u), rgb(0x8E92B8u)), face);
    stone = mix(stone, air, 0.55 * ss(0.10, 0.0, sea - q.y + g * 0.04));
    lay(&c, stone, ss(px, -px, d) * pf(under > 0.0, 0.66 * (1.0 - ss(0.02, 0.34, under + g * 0.05)), 1.0));
    return c;
}

// MARK: Abyss

/// Kelp: long ribbons with leaves, leaning together with the water.
fn kelp(p: vec2f, base: f32, tall: f32, tight: f32, seed: f32, aside: f32, px: f32) -> f32 {
    var best = 0.0;
    for (var k = -2; k <= 2; k++) {
        let i = floor(p.x * tight) + f32(k); let h = hash(vec2f(i, seed));
        // It keeps to the sides, so the middle stays open.
        if (h < 0.20 || abs((i + 0.5) / tight / 0.8 - 1.0) < aside) { continue; }
        let up = (base - p.y) / (tall * mix(0.35, 1.0, h));
        if (up < 0.0 || up > 1.0) { continue; }
        let at = (i + 0.5 + (hash(vec2f(i, seed + 3.0)) - 0.5) * 0.8) / tight + 0.035 * sin(up * 4.6 + seed + h * 2.0) * up + 0.02 * up * up;
        let turn = up * tall * mix(0.35, 1.0, h) * 74.0 + h * 20.0; let leaf = pow(abs(sin(turn)), 1.5) * 0.024 * (1.0 - up * 0.75);
        // The leaves go out to one side and then to the other.
        let d = p.x - at; let wide = 0.0034 * (1.15 - up) + pf(d * sin(turn * 0.5 + 0.4) > 0.0, leaf, leaf * 0.12);
        best = max(best, ss(px, -px, abs(d) - wide));
    }
    return best;
}
fn shafts(p: vec2f, t: f32) -> f32 {
    let lean = (p.x - 1.06) / (p.y + 0.46);
    return ss(0.42, 0.78, noise(vec2f(lean * 6.5 + 3.0 + t * 0.06, 1.0 + t * 0.05)) * 0.6 + noise(vec2f(lean * 15.0 - t * 0.08, 4.0)) * 0.4 + grit() * 0.12) * exp(-abs(lean) * 0.8) * ss(0.92, 0.0, p.y);
}
fn abyss(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit();
    if (!front) {
        let q = rough(p, 0.034);
        var c = pk(dark, ramp(0x2C8C9Cu, 0x124E78u, 0x0A1E48u, q.y * 1.05), ramp(0xE2F8EEu, 0xB4E4E8u, 0x8CC4DEu, q.y));
        c = mix(c, pk(dark, rgb(0xA6E8CCu), rgb(0xFFFFF0u)), 0.62 * pool(q, vec2f(1.06, -0.04), vec2f(0.56, 0.26), 0.0) + 0.34 * shafts(p, 0.0));
        // A shoal crossing the light, all of them the same way.
        for (var i = 0; i < 26; i++) {
            let a = hash(vec2f(f32(i), 3.0)); let b = hash(vec2f(f32(i), 8.0)); let big = mix(0.0055, 0.0095, hash(vec2f(f32(i), 5.0)));
            var f = p - vec2f(0.46 + (a - 0.5) * 0.50, 0.33 + (b - 0.5) * 0.15 + 0.10 * (a - 0.5)); f = vec2f(f.x * 0.97 + f.y * 0.24, f.y * 0.97 - f.x * 0.24) / big;
            let fish = min(length(f * vec2f(0.55, 1.5)) - 1.0, max(abs(f.y) - (f.x + 1.4) * -0.9 - 0.25, abs(f.x + 2.1) - 0.62));
            c = mix(c, pk(dark, rgb(0x0C2C58u), rgb(0x5FA0BCu)), ss(px / big * 1.4, -px / big * 1.4, fish) * 0.72);
        }
        for (var k = 0; k < 2; k++) {
            let n = f32(k); let line = 0.900 + n * 0.060 - (0.24 - 0.05 * n) * ridge(p.x + n * 5.3 + 2.0, n + 4.0, 2.1, 1.2); let down = p.y - line;
            let rock = pk(dark, mix(rgb(0x1E5C7Cu), rgb(0x123A64u), n), mix(rgb(0x9CD0DAu), rgb(0x78B6CCu), n));
            c = mix(c, mix(melt(mix(rock, pk(dark, rgb(0x7CC8BCu), rgb(0xE8FAEEu)), 0.5), rock, down * 9.0 + 0.25), c, 0.20), ss(-px, px, down));
        }
        c = mix(c, pk(dark, rgb(0x0E3A5Cu), rgb(0x74B4C0u)), kelp(p, 0.98, 0.34, 8.0, 2.0, 0.30, px) * 0.72);
        return vec4f(c, 1.0);
    }
    var c = vec4f(0.0);
    let weed = melt(pk(dark, rgb(0x3E8C74u), rgb(0x8CD0AEu)), pk(dark, rgb(0x0A2440u), rgb(0x4C94A6u)), ss(0.42, 0.98, p.y));
    lay(&c, weed, kelp(p, 1.03, 0.66, 5.6, 6.0, 0.55, px));
    let floor1 = 1.0 - 0.120 * ridge(p.x + 13.0, 9.0, 1.6, 1.2);
    lay(&c, melt(pk(dark, rgb(0x2C6E86u), rgb(0xA6DADCu)), pk(dark, rgb(0x081A3Au), rgb(0x5C9EB4u)), (p.y - floor1) * 13.0 + 0.2), ss(-px, px, p.y - floor1));
    return c;
}

// MARK: Lighthouse

const LANTERN: vec2f = vec2f(1.28, 0.345);
const HORIZON: f32 = 0.615;
fn lighthouse(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit(); let depth = p.y - HORIZON;
    let sun = pk(dark, rgb(0xFFA565u), rgb(0xFFF6DCu)); let sea = pk(dark, rgb(0x1B2452u), rgb(0x86BCD2u));
    if (!front) {
        var c = sky(p, dark, vec3u(0x151A46u, 0x6A3466u, 0xF0784Au), vec3u(0xAED8EAu, 0xFADCD0u, 0xFFDFA8u), 1.62);
        c = disc(c, p, vec2f(0.54, 0.520), 0.072, pk(dark, rgb(0xFFCB84u), rgb(0xFFFAE2u)), 0.60, px);
        let coast = 0.640 - 0.140 * ridge(p.x, 13.0, 3.4, 1.3) + 0.057 * sin(p.x * 4.2);
        c = mix(c, mix(pk(dark, rgb(0x5C2E58u), rgb(0xB9BED4u)), c, 0.30 + 0.35 * ss(0.10, 0.0, HORIZON - p.y + g * 0.03)), ss(-px, px, p.y - coast));
        if (depth > 0.0) {
            let wave = noise(p * vec2f(17.0, 170.0)) - 0.5; let path = exp(-sq((p.x - 0.54 + wave * 0.09) / (0.070 + depth * 0.30)));
            c = melt(mix(sea, pk(dark, rgb(0xB4505Cu), rgb(0xFFDCC4u)), 0.62 * exp(-depth * 9.0)), sea * pf(dark, 0.72, 0.94), depth * 2.4 + wave * 0.40 - 0.10);
            c = mix(c, sun, saturate(path * (0.52 + wave * 1.10 + g * 0.30)) * exp(-depth * 2.2) * 0.90);
        }
        return vec4f(c, 1.0);
    }
    var c = vec4f(0.0);
    let q = p - LANTERN; let x = abs(q.x);
    let stone = pk(dark, rgb(0x201C48u), rgb(0x5F7C98u)); let red = pk(dark, rgb(0xC84C40u), rgb(0xE26A56u)); let white = pk(dark, rgb(0xF2C2A0u), rgb(0xFFFAF0u));
    // The bands follow the taper of the tower, and one side is in the shade.
    let wall = x - 0.025 - 0.078 * q.y; let band = pk(abs(q.y - 0.129 + q.x * 0.52) < 0.032 || abs(q.y - 0.262 + q.x * 0.52) < 0.030, red, white);
    lay(&c, melt(band, mix(band, stone, 0.80), 0.42 + q.x * 22.0), ss(px, -px, max(wall, max(0.026 - q.y, q.y - 0.300))));
    lay(&c, stone, ss(px, -px, max(abs(q.x + 0.01) - 0.004, abs(abs(q.y - 0.134) - 0.063) - 0.011)));
    let gallery = max(x - 0.039, abs(q.y - 0.024) - 0.006); let roof = max(x - 0.036, max(q.y + 0.017, x * 0.67 - q.y - 0.041)); let spire = max(x - 0.002, abs(q.y + 0.044) - 0.014);
    lay(&c, stone, ss(px, -px, min(max(x - 0.025, abs(q.y) - 0.019), min(gallery, min(roof, spire)))));
    lay(&c, rgb(0xFFDA78u), ss(px, -px, max(x - 0.019, abs(q.y) - 0.014)));
    lay(&c, rgb(0xFFD883u), 0.72 * exp(-length(rough(q, 0.010)) * 24.0));
    let rock = fbm(p * vec2f(16.0, 8.0), 4);
    let cliff = 0.646 - 0.044 * sin(p.x * 6.4) + 0.14 * ss(1.21, 1.01, p.x) + 0.39 * ss(1.02, 0.48, p.x) - 0.053 * rock; let down = p.y - cliff;
    lay(&c, melt(pk(dark, rgb(0xB8564Cu), rgb(0xE4C6B4u)), stone, down * 5.0 + (rock - 0.45) * 1.5 + 0.22), ss(-px, px, down));
    let foot = 1.02 - 0.24 * ridge(p.x, 8.0, 2.6, 1.6) - 0.17 * ss(0.92, 1.5, p.x);
    lay(&c, melt(stone * pf(dark, 1.10, 1.06), stone * pf(dark, 0.55, 0.80), (p.y - foot) * 9.0 + 0.2), ss(-px, px, p.y - foot));
    return c;
}

// MARK: Estuary

// Positive distances are on land. The two channels part around a sand island
// and meet again downstream; the bay opens the left side into deeper water.
fn estuary_shore(p: vec2f) -> f32 {
    let bend = 0.96 + 0.24 * sin(p.y * 6.4 - 0.84) + 0.060 * sin(p.y * 12.8 + 0.4);
    let inlet = abs(p.x - bend) - (0.085 + 0.105 * sq(1.0 - p.y));
    let fork = max(0.0, 1.0 - sq((p.y - 0.50) / 0.46));
    let creek = abs(p.x - bend + (0.38 + 0.11 * sin(p.y * 10.0)) * fork) - (0.020 + 0.054 * fork);
    let bay = p.x - (0.36 + 0.57 * sq(1.0 - p.y) + 0.12 * sin(p.y * 6.7 + 0.7));
    // An oblique cut drains the marsh into the bay. A tapered bar splits the main reach.
    let cut = abs(p.y - 0.68 + p.x * 0.19 + 0.035 * sin(p.x * 12.0)) - (0.009 + 0.020 * ss(0.9, 0.3, p.x));
    let bar_tip = 1.0 - sq((p.y - 0.31) / 0.12);
    let bar = 0.028 * bar_tip - abs(p.x - bend + 0.042 - 0.016 * max(bar_tip, 0.0));
    return min(bay, min(creek, min(max(cut, p.x - bend), max(inlet, bar))));
}
fn estuary(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit(); let shore = estuary_shore(p) + (noise(p * vec2f(14.0, 10.0)) - 0.5) * 0.026;
    let sand = pk(dark, rgb(0xC09A72u), rgb(0xFBE6BAu));
    if (!front) {
        let q = shore + g * 0.030;
        var water = pk(dark, ramp(0x0B2A50u, 0x146A84u, 0x4FB0A4u, ss(-0.30, 0.0, q)), ramp(0x7CBEDCu, 0xA0DEDCu, 0xD6F4DCu, ss(-0.30, 0.0, q)));
        // Pale silt settles in ribbons along the inside of the bends.
        water = mix(water, sand, 0.50 * exp(-sq((q + 0.040 + 0.014 * sin(p.y * 14.0 + p.x * 3.0)) / 0.011)));
        return vec4f(mix(water, sand, 0.85 * ss(-0.026, 0.004, q)), 1.0);
    }
    if (shore < -px) { return vec4f(0.0); }
    let turf = fbm(p * vec2f(5.0, 4.0) + vec2f(3.0), 4); let clump = noise(p * vec2f(46.0, 34.0));
    var marsh = melt(pk(dark, rgb(0x1C4A48u), rgb(0x86B890u)), pk(dark, rgb(0x7E9A56u), rgb(0xDCE6A4u)), ss(0.28, 0.66, turf) + 0.30 * (clump - 0.5));
    // Small dry creeks drain it.
    marsh = mix(marsh, sand, 0.55 * ss(0.030, 0.006, abs(noise(p * vec2f(7.0, 6.0) + vec2f(turf * 3.0)) - 0.5) + g * 0.012));
    let island = mix(sand, marsh, ss(0.018, 0.070, shore + g * 0.030 + 0.03 * (clump - 0.5))); let a = ss(-px, px, shore);
    return vec4f(island * a, a);
}

// MARK: Falls

const FALL: vec3f = vec3f(0.96, 0.225, 0.745);
/// How wide the water is at each height, and where it breaks on a ledge.
fn fall_edge(p: vec2f) -> f32 {
    let down = saturate((p.y - FALL.y) / (FALL.z - FALL.y));
    return abs(p.x - FALL.x - 0.012 * sin(p.y * 9.0)) - 0.085 - 0.050 * down - 0.022 * step(0.46, down) - 0.012 * noise(vec2f(p.y * 26.0, step(FALL.x, p.x) * 5.0));
}
fn falls(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit(); let foam = pk(dark, rgb(0xCFE4F2u), rgb(0xFFFFFFu)); let deep = pk(dark, rgb(0x1C5474u), rgb(0x8CC8DAu));
    if (!front) {
        var c = sky(p, dark, vec3u(0x0E2044u, 0x35608Au, 0xD8AE9Au), vec3u(0xA8D6EEu, 0xD6EEF2u, 0xFFF4DCu), 2.3);
        let far = 0.240 - 0.120 * ridge(p.x, 25.0, 2.4, 0.9);
        c = mix(c, mix(pk(dark, rgb(0x3C5E80u), rgb(0xBAD6E0u)), c, 0.35), ss(-px, px, p.y - far));
        // The wall: columns of wet stone, moss where it holds.
        let top = FALL.y - 0.012 + 0.060 * abs(p.x - FALL.x) - 0.030 * noise(vec2f(p.x * 14.0, 3.0)) - 0.085 * ss(0.12, 0.60, abs(p.x - FALL.x)); let down = p.y - top;
        let lean = p.x + 0.030 * fbm(p * vec2f(6.0, 11.0), 3);
        let column = noise(vec2f(lean * 26.0, p.y * 3.4)) * 0.50 + noise(vec2f(lean * 57.0, p.y * 11.0)) * 0.30 + noise(vec2f(lean * 120.0, p.y * 26.0)) * 0.20;
        var rock = melt(pk(dark, rgb(0x14283Eu), rgb(0x7C9AA2u)), pk(dark, rgb(0x6C8290u), rgb(0xDCE6DEu)), ss(0.22, 0.78, column) * (1.0 - 0.45 * down));
        let moss = ss(0.50, 0.62, fbm(p * vec2f(6.0, 10.0) + vec2f(5.0), 5) + 0.30 * ss(0.10, 0.0, down) - 0.10 * column + g * 0.06);
        rock = mix(rock, melt(pk(dark, rgb(0x1E4A36u), rgb(0x7CB47Cu)), pk(dark, rgb(0x7E9A4Au), rgb(0xD2E69Au)), column), moss * 0.88);
        c = mix(c, rock, ss(-px, px, down));
        // The water, in threads.
        let edge = fall_edge(p); let run = ss(px * 2.0, -0.010, edge + g * 0.008) * ss(-px, px, down);
        let thread = noise(vec2f((p.x - FALL.x) * 74.0, p.y * 3.2)) * 0.6 + noise(vec2f((p.x - FALL.x) * 150.0, p.y * 7.0)) * 0.4;
        c = mix(c, melt(deep, foam, 0.18 + 0.95 * thread), run * 0.95);
        return vec4f(c, 1.0);
    }
    var c = vec4f(0.0);
    let pool1 = p.y - FALL.z - 0.012 * sin(p.x * 7.0); let ripple = noise(vec2f(p.x * 11.0, p.y * 95.0));
    let round = length((p - vec2f(FALL.x, FALL.z + 0.035)) * vec2f(1.0, 2.9));
    lay(&c, melt(deep, mix(deep, foam, 0.75), 0.95 * exp(-round * 3.4) + 0.38 * (ripple - 0.5) + 0.10), ss(-px, px, pool1));
    lay(&c, foam, 0.88 * exp(-sq(length((rough(p, 0.045) - vec2f(FALL.x, FALL.z)) * vec2f(1.0, 2.1)) / 0.19)));
    // Banks that close the pool, with their ferns.
    let bank = 0.985 - 0.420 * sq(abs(p.x - 0.90)) - 0.050 * noise(vec2f(p.x * 9.0, 2.0)); let fern = 0.050 * noise(vec2f(p.x * 120.0 + p.y * 45.0, 7.0)) * ss(0.12, 0.5, abs(p.x - 0.90)); let down = p.y - bank + fern;
    lay(&c, melt(pk(dark, rgb(0x5C8446u), rgb(0xB8D888u)), pk(dark, rgb(0x0C2A2Cu), rgb(0x5C9A78u)), down * 7.0 + 0.6 * (noise(p * 26.0) - 0.5) + 0.12), ss(-px, px, down));
    return c;
}

// MARK: Beach

/// How far from the edge of the sea, in the way it comes: below nothing is water.
fn strand(p: vec2f) -> f32 { return p.x * 0.52 + p.y * 0.86 - 0.900 + 0.045 * sin(p.x * 4.2 - p.y * 2.0) + 0.018 * sin(p.x * 11.0 + 1.0); }
/// A parasol from above: cloth in eight pieces, two colours in turn, that goes down towards the edge.
fn parasol(p: vec2f, at: vec2f, r: f32, turn: f32, dye: vec3f, cloth: vec3f, g: f32) -> vec4f {
    let q = p - at; let d = length(q) / r;
    if (d > 1.05) { return vec4f(0.0); }
    let a = fract((atan2(q.y, q.x) + turn) / 6.2832) * 8.0; let into = fract(a);
    // Between two ribs the edge is drawn in.
    let edge = 1.0 - 0.075 * sin(into * 3.1416);
    let piece = ss(-0.04, 0.04, sin((atan2(q.y, q.x) + turn) * 4.0) * min(d * 3.0, 1.0));
    var c = mix(cloth, dye, piece);
    // Each piece takes the light of the side it looks to, and folds at its rib.
    let looks = dot(q / max(length(q), 0.0001), vec2f(-0.60, -0.80));
    c *= 0.90 + 0.17 * looks * d + g * 0.10 - 0.16 * ss(0.10, 0.0, min(into, 1.0 - into)) * ss(0.08, 0.3, d);
    c = mix(c, cloth * 0.96, ss(0.085, 0.060, d));
    return vec4f(c, ss(edge + 0.012, edge - 0.012, d));
}
fn beach(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit(); let d = strand(p);
    if (!front) {
        let q = d + g * 0.036;
        var c = pk(dark, ramp(0x0A2456u, 0x14709Au, 0x54C0B0u, ss(-0.92, 0.0, q)), ramp(0x6CB4E4u, 0x98DCE4u, 0xDAF8E4u, ss(-0.92, 0.0, q)));
        // Reefs under the water.
        c = mix(c, pk(dark, rgb(0x0C3460u), rgb(0x74BCD0u)), 0.62 * ss(0.55, 0.72, fbm(p * vec2f(3.6, 4.4) + vec2f(6.0), 4) + g * 0.05) * ss(-0.06, -0.26, d));
        var sand = pk(dark, ramp(0xA07A62u, 0xCFA47Cu, 0xB98A66u, saturate(d * 1.7 + g * 0.12)), ramp(0xEBCFA6u, 0xFFEBC8u, 0xF9DDB0u, saturate(d * 1.7 + g * 0.12)));
        sand *= 1.0 - 0.060 * ss(0.45, 0.70, noise(vec2f(p.x * 12.0 + p.y * 20.0, p.y * 60.0 - p.x * 36.0)));
        c = mix(c, sand, ss(-0.004, 0.010, d + g * 0.007));
        // Waves that have already broken.
        for (var k = 0; k < 3; k++) {
            let n = f32(k); let line = d + 0.012 + 0.090 * n + 0.016 * sin(p.x * 9.0 - p.y * 5.0 + n * 2.0) + 0.020 * (noise(p * 7.0 + vec2f(n * 4.0)) - 0.5);
            c = mix(c, pk(dark, rgb(0xD6ECE6u), vec3f(1.0)), (0.86 - 0.24 * n) * ss(0.011, 0.002, abs(line + g * 0.006)) * ss(0.22, 0.50, noise(p * 9.0 + vec2f(n * 7.0)) + 0.24));
        }
        return vec4f(c, 1.0);
    }
    var c = vec4f(0.0);
    let cloth = pk(dark, rgb(0xE6CFB4u), rgb(0xFFF8ECu));
    for (var k = 0; k < 5; k++) {
        let n = f32(k); let odd = f32(k % 2);
        let at = vec2f(1.46 - 0.225 * n, 0.665 + 0.060 * n + 0.105 * odd); let r = 0.062 + 0.012 * hash(vec2f(n, 5.0));
        let dye = mix(pk(dark, rgb(0xC8503Eu), rgb(0xF4907Au)), pk(dark, rgb(0x2C7E94u), rgb(0x7CC4D0u)), step(0.5, fract(n * 0.34 + 0.2)));
        // A towel at its foot, half in the shade.
        let far = p - at - vec2f(0.078, 0.050); let along = vec2f(far.x * 0.86 + far.y * 0.51, far.y * 0.86 - far.x * 0.51);
        let towel = ss(0.004, -0.002, max(abs(along.x) - 0.050, abs(along.y) - 0.021));
        lay(&c, mix(cloth, dye, 0.35 + 0.5 * step(0.5, fract(along.x * 42.0))) * (0.94 + g * 0.10), towel);
        let under = length(p - at - vec2f(0.034, 0.030)) / r;
        lay(&c, pk(dark, rgb(0x5C3C50u), rgb(0xB48C80u)), 0.60 * ss(1.06, 0.88, under + g * 0.06));
        let top = parasol(p, at, r, n * 0.7, dye, cloth, g);
        lay(&c, top.rgb, top.a);
    }
    return c;
}
