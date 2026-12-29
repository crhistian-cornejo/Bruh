// Sand, grass and woods, printed with grain.

// MARK: Dunes

/// One dune: a crest that turns, the side in the sun and the one in the shade, which gives way grain by grain.
fn dune(c: ptr<function, vec4f>, p: vec2f, base: f32, tall: f32, seed: f32, wide: f32, lit: vec3f, shade: vec3f, px: f32) {
    let x = p.x * wide + seed; let turn = x * 2.1 + 0.9 * sin(x * 1.17 + seed);
    let crest = base - tall * (0.5 + 0.5 * sin(turn)) - tall * 0.14 * sin(x * 4.3 + seed * 2.0); let down = p.y - crest;
    if (down < -px) { return; }
    // The edge of the shade comes down from each top in a long curve.
    let slope = cos(turn + down / tall * 0.62); let ripple = 0.5 + 0.5 * sin(p.y * 150.0 + 3.0 * sin(p.x * 13.0 + seed) + 9.0 * noise(p * 5.0));
    var sand = melt(shade, lit, ss(-0.22, 0.30, slope) - 0.13 * ripple * ss(0.0, 0.06, down));
    sand = mix(sand, lit, 0.55 * ss(0.012, 0.0, down + grit() * 0.006));
    lay(c, sand, ss(-px, px, down));
}
fn dunes(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    if (!front) {
        var c = vec4f(sky(p, dark, vec3u(0x141338u, 0x4B2A5Au, 0xD87452u), vec3u(0xC6DEF0u, 0xFAE8DCu, 0xFFD6A8u), 1.55), 1.0);
        c = vec4f(disc(c.rgb, p, vec2f(1.16, 0.30), 0.070, pk(dark, rgb(0xFFD2A0u), rgb(0xFFFAEAu)), 0.55, px), 1.0);
        c += vec4f(pk(dark, vec3f(0.5), vec3f(0.0)) * stars(p, 36.0, 0.965) * ss(0.35, 0.0, p.y), 0.0);
        dune(&c, p, 0.615, 0.055, 2.2, 1.6, pk(dark, rgb(0xB4605Au), rgb(0xFBD9B2u)), pk(dark, rgb(0x6C3A60u), rgb(0xECB99Cu)), px);
        dune(&c, p, 0.720, 0.085, 5.1, 1.1, pk(dark, rgb(0xC46C50u), rgb(0xFACB98u)), pk(dark, rgb(0x4E2850u), rgb(0xDFA287u)), px);
        return vec4f(c.rgb, 1.0);
    }
    var c = vec4f(0.0);
    dune(&c, p, 0.870, 0.120, 8.6, 0.86, pk(dark, rgb(0xB85F44u), rgb(0xF8C088u)), pk(dark, rgb(0x351B40u), rgb(0xD0907Au)), px);
    dune(&c, p, 1.060, 0.130, 12.4, 0.66, pk(dark, rgb(0x7E3C3Cu), rgb(0xF2B27Au)), pk(dark, rgb(0x1E1230u), rgb(0xBE7E70u)), px);
    return c;
}

// MARK: Mist

fn mist(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit(); let air = pk(dark, rgb(0x5A7FA0u), rgb(0xF7F6F4u));
    if (!front) {
        var c = sky(p, dark, vec3u(0x0C1A34u, 0x2C4C72u, 0x8E97AEu), vec3u(0xBCD4EAu, 0xE2ECF4u, 0xFDEEDFu), 1.70);
        c = disc(c, p, vec2f(0.46, 0.25), 0.050, pk(dark, rgb(0xF0E6D8u), rgb(0xFFFCF4u)), 0.45, px);
        for (var k = 0; k < 4; k++) {
            let n = f32(k); let line = 0.475 + 0.085 * n - (0.24 - 0.03 * n) * ridge(p.x + n * 3.7, n + 1.0, 1.8 + n * 0.3, 0.9); let down = p.y - line;
            let rock = pk(dark, mix(rgb(0x4A6C90u), rgb(0x16304Eu), n / 3.0), mix(rgb(0xC3D6E6u), rgb(0x7FA2BEu), n / 3.0));
            let foot = ss(-0.02, 0.17, down + g * 0.06 + 0.05 * (noise(vec2f(p.x * 4.0, n * 5.0)) - 0.5));
            c = mix(c, mix(rock, air, foot * 0.90), ss(-px, px, down));
        }
        return vec4f(c, 1.0);
    }
    var c = vec4f(0.0);
    let mid = 0.875 - 0.170 * ridge(p.x + 11.0, 7.0, 1.9, 0.9); let foot = ss(0.0, 0.17, p.y - mid + g * 0.05);
    lay(&c, mix(pk(dark, rgb(0x102A46u), rgb(0x5F86A4u)), air, foot * 0.72), ss(-px, px, p.y - mid + pines(p.x, 46.0, 6.0) * 0.040));
    let fore = 1.02 - 0.110 * ridge(p.x + 19.0, 3.0, 1.5, 0.7);
    lay(&c, mix(pk(dark, rgb(0x071628u), rgb(0x3F6684u)), air, 0.30 * ss(0.92, 1.0, p.y + g * 0.05)), ss(-px, px, p.y - fore + pines(p.x, 17.0, 8.0) * 0.150));
    return c;
}

// MARK: Hills

/// A hill, lit from one side, with its fields drawn in rows.
fn hill(c: ptr<function, vec4f>, p: vec2f, base: f32, tall: f32, seed: f32, wide: f32, lit: vec3f, shade: vec3f, gold: vec3f, px: f32) {
    let x = p.x * wide + seed; let turn = x + 0.7 * sin(x * 0.6 + seed);
    let top = base - tall * (0.5 + 0.5 * sin(turn)) - tall * 0.16 * sin(x * 2.7 + seed); let down = p.y - top;
    if (down < -px) { return; }
    let light = 0.5 + 0.5 * cos(turn - 0.7 + down * 2.5);
    let plot = floor(x * 1.7 + down * 5.0); let kind = hash(vec2f(plot, seed));
    let rows = 0.5 + 0.5 * sin((p.x * mix(-0.6, 0.6, kind) + down * 2.2) * 210.0 * wide * 0.4);
    var land = melt(shade, lit, light * (1.05 - ss(0.0, tall * 2.6, down) * 0.70) - 0.15 * rows * step(0.45, kind));
    land = mix(land, gold, step(0.68, kind) * 0.62 * light);
    lay(c, land, ss(-px, px, down));
}
/// Round trees seen from far, each with its own shade.
fn grove(c: ptr<function, vec4f>, p: vec2f, line: f32, cells: f32, few: f32, seed: f32, lit: vec3f, shade: vec3f, px: f32) {
    for (var k = -1; k <= 1; k++) {
        let i = floor(p.x * cells) + f32(k); let h = hash(vec2f(i, seed));
        if (h < few) { continue; }
        let r = (0.22 + 0.26 * hash(vec2f(i, seed + 2.0))) / cells; let d = p - vec2f((i + 0.5 + 0.5 * (h - 0.5)) / cells, line - r * 0.75);
        let body = length(d * vec2f(1.0, 0.86)) - r * (1.0 + 0.16 * (noise(p * 60.0) - 0.5));
        lay(c, melt(lit, shade, 0.5 + (d.x * 0.7 + d.y) / r * 0.55), ss(px, -px, body));
    }
}
fn hills(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let gold = pk(dark, rgb(0xB49A48u), rgb(0xF8E3A0u));
    if (!front) {
        var c = vec4f(sky(p, dark, vec3u(0x0D1A38u, 0x2F5068u, 0xD09A62u), vec3u(0xAFD8F2u, 0xDDF0F2u, 0xFFF0CCu), 1.50), 1.0);
        c = vec4f(disc(c.rgb, p, vec2f(0.36, 0.40), 0.062, pk(dark, rgb(0xFFDDA0u), rgb(0xFFFBE4u)), 0.55, px), 1.0);
        hill(&c, p, 0.610, 0.060, 1.0, 3.1, pk(dark, rgb(0x7E9A72u), rgb(0xD3E7C4u)), pk(dark, rgb(0x36585Cu), rgb(0xA5CBB4u)), gold, px);
        hill(&c, p, 0.705, 0.085, 4.4, 2.3, pk(dark, rgb(0x70964Eu), rgb(0xCDE59Eu)), pk(dark, rgb(0x214640u), rgb(0x8EC094u)), gold, px);
        return vec4f(c.rgb, 1.0);
    }
    var c = vec4f(0.0);
    let low = pk(dark, rgb(0x0C2622u), rgb(0x4F8E68u)); let high = pk(dark, rgb(0x5C8440u), rgb(0xA9D27Cu));
    grove(&c, p, 0.765 - 0.045 * sin(p.x * 3.4 + 0.5), 15.0, 0.45, 3.0, high, low, px);
    hill(&c, p, 0.850, 0.100, 7.9, 1.9, pk(dark, rgb(0x5E8A3Eu), rgb(0xBFE088u)), pk(dark, rgb(0x15362Cu), rgb(0x78B47Au)), gold, px);
    grove(&c, p, 0.935 - 0.030 * sin(p.x * 2.8 + 2.0), 6.5, 0.58, 9.0, high, low, px);
    hill(&c, p, 1.040, 0.120, 11.2, 1.4, pk(dark, rgb(0x3C6632u), rgb(0xA8D272u)), pk(dark, rgb(0x0B2220u), rgb(0x66A46Cu)), gold, px);
    return c;
}

// MARK: Fireflies

// Wider trees in the foreground need individual boughs, not just the distant skyline.
fn fir_line(p: vec2f, ground: f32, height: f32, density: f32, seed: f32, px: f32) -> f32 {
    let cell = p.x * density;
    let i = floor(cell);
    let h = max(0.001, height * (0.44 + 0.56 * hash(vec2f(i, seed))));
    let y = 1.0 + (p.y - ground) / h;
    let x = abs(fract(cell) - 0.5);
    let bough = fract(y * 11.0 - x * 1.9 + 0.36 * noise(p * 210.0));
    let width = y * (0.27 + 0.24 * bough) + 0.021 * sin(y * 90.0);
    return ss(px, -px, min(ground - p.y, (x - width) / density));
}
fn swarm(p: vec2f, t: f32, dark: bool, px: f32) -> vec4f {
    var c = vec4f(0.0);
    for (var i = 0; i < 2; i++) {
        let cells = pf(i == 0, 10.0, 5.0);
        let q = p * cells + vec2f(7.5 * f32(i));
        let id = floor(q);
        let h = hash(id + vec2f(61.0));
        if (h < 0.46) { continue; }
        let phase = 36.0 * h + t * (0.34 + 0.48 * hash(id));
        let at = vec2f(0.5) + 0.23 * vec2f(sin(phase), cos(phase * 1.47));
        let r = length(fract(q) - at) / cells;
        let pulse = 0.27 + 0.73 * sq(0.5 + 0.5 * sin(phase * 2.7));
        let glow = exp(-r * cells * 17.0) * 0.77 + ss(0.018 / cells + px, 0.0, r);
        let light = pk(dark, rgb(0xEAFF68u), rgb(0xFFB622u));
        lay(&c, light, saturate(glow * pulse * ss(0.12, 0.64, p.y)));
    }
    return c;
}
fn fireflies(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit(); let edge = abs(p.x - 0.84);
    let leaf = pk(dark, rgb(0x06221Eu), rgb(0x5F9C86u)); let glow = pk(dark, rgb(0xB7CC5Au), rgb(0xFFF7B8u));
    if (!front) {
        let q = rough(p, 0.036); let open = exp(-dot((q - vec2f(0.84, 0.50)) * vec2f(1.9, 2.4), (q - vec2f(0.84, 0.50)) * vec2f(1.9, 2.4)));
        let back = mix(pk(dark, ramp(0x072A38u, 0x0E4A44u, 0x1C5A3Au, q.y), ramp(0xB6E2E0u, 0xCFECD6u, 0xDDF0C4u, q.y)), glow, open * 0.86);
        var c = vec4f(back, 1.0);
        for (var k = 0; k < 3; k++) {
            let n = f32(k); let line = 0.66 + n * 0.095 - 0.34 * edge + 0.035 * sin(p.x * 12.0 + n * 4.0);
            let trees = fir_line(p, line, 0.15 + edge * (0.50 + n * 0.13), 20.0 - n * 7.0, n + 15.0, px);
            lay(&c, mix(leaf, back, 0.60 - 0.22 * n + 0.34 * ss(line - 0.26, line + 0.02, p.y + g * 0.05)), trees);
            lay(&c, mix(leaf, back, 0.68 - 0.22 * n), ss(-px, px, p.y - line));
        }
        return c;
    }
    var c = vec4f(0.0);
    let ground = 0.905 - 0.34 * edge + 0.045 * sin(p.x * 9.0); let tuft = 0.045 * noise(vec2f(p.x * 210.0 + p.y * 60.0, 4.0)) + 0.05 * noise(p * vec2f(9.0, 5.0));
    let down = p.y - ground + tuft;
    lay(&c, melt(mix(leaf, glow, 0.42), leaf, ss(0.0, 0.13, down) + 0.25), ss(-px, px, down));
    lay(&c, leaf * pf(dark, 0.62, 0.86), ss(-px, px, down - 0.115 - 0.04 * noise(vec2f(p.x * 170.0 - p.y * 40.0, 9.0))));
    return c;
}

// MARK: Salt flats

fn salt_depth(p: vec2f) -> f32 {
    return p.y - 0.49 + 0.052 * sin(p.x * 3.9 - 0.6) + 0.024 * sin(p.x * 8.6);
}
fn salt_terraces(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit(); let light = pk(dark, rgb(0xF2B890u), rgb(0xFFF4DAu)); let clay = pk(dark, rgb(0x43283Eu), rgb(0xBC8468u)); let depth = salt_depth(p);
    if (!front) {
        var c = sky(p, dark, vec3u(0x17204Au, 0x5A3F70u, 0xD98068u), vec3u(0xB4DAE4u, 0xF8DCCCu, 0xFFC49Eu), 1.80);
        c = disc(c, p, vec2f(0.40, 0.30), 0.052, light, 0.55, px);
        for (var k = 0; k < 2; k++) {
            let n = f32(k); let line = 0.475 + 0.045 * n - 0.120 * ridge(p.x + n * 2.0, 7.0 + n * 2.0, 2.7, 0.9);
            c = mix(c, mix(melt(pk(dark, rgb(0x8C5468u), rgb(0xF2C2A6u)), clay, 0.35 + 0.3 * n), c, 0.42 - 0.22 * n), ss(-px, px, p.y - line));
        }
        return vec4f(c, 1.0);
    }
    if (depth < -px) { return vec4f(0.0); }
    // Far steps are narrow, and the walls between the ponds lean each its own way.
    let level = 8.0 * (sqrt(max(depth, 0.0) + 0.027) - 0.1643) + 0.16 * sin(p.x * 8.2) + 0.085 * sin(p.x * 16.0 - depth * 4.0);
    let row = floor(level); let seed = hash(vec2f(row, 7.0)); let wide = (0.21 + 0.56 * max(depth, 0.0)) * (0.86 + 0.34 * seed);
    let across = (p.x + 0.16 * sin(p.x * 3.0 + row) + depth * (seed - 0.5)) / wide + seed * 4.0; let cell = hash(vec2f(floor(across), row));
    let side = min(fract(across), 1.0 - fract(across)) * wide; let tall = 0.25 * sqrt(max(depth, 0.0) + 0.027);
    let foot = (1.0 - fract(level)) * tall; let top = fract(level) * tall;
    // Each pond gives back the sky from its far edge to the near one.
    let brine = mix(pk(dark, rgb(0x39355Eu), rgb(0xD8A294u)), pk(dark, rgb(0x8A5E7Au), rgb(0xF9DCC2u)), cell);
    let sun = exp(-sq((p.x - 0.40) / (0.13 + 0.26 * depth)));
    var pond = melt(brine, light, 0.62 * sun + 0.42 * fract(level) - 0.16);
    let bank = 0.0028 + 0.014 * max(depth, 0.0);
    pond = mix(pond, clay, ss(bank * 2.0 + px, bank * 1.4 - px, min(side * 1.5, top) + g * bank * 0.6));
    pond = mix(pond, pk(dark, rgb(0xC9A2A6u), rgb(0xFFF8EAu)), ss(bank + px, bank - px, min(side, min(foot, top)) + g * bank * 0.3) * 0.88);
    let a = ss(-px, px, depth);
    return vec4f(pond * a, a);
}

// MARK: Lavender

const BARROW: f32 = 0.505;
/// Rows that open from a point far away.
fn furrow(p: vec2f) -> vec3f {
    let deep = p.y - BARROW - 0.018 * sin(p.x * 3.4 + 0.5); let far = 1.0 / max(deep + 0.012, 0.002);
    let across = (p.x - 0.98) * far * 0.55 + 0.4 * sin(far * 0.05 + 1.0);
    return vec3f(across, deep, far);
}
fn lavender(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit();
    if (!front) {
        var c = vec4f(sky(p, dark, vec3u(0x171640u, 0x5A3A78u, 0xEE9468u), vec3u(0xBCD8F6u, 0xF0DFF2u, 0xFFE3C0u), 1.75), 1.0);
        c = vec4f(disc(c.rgb, p, vec2f(0.98, 0.42), 0.064, pk(dark, rgb(0xFFDCA0u), rgb(0xFFFAE8u)), 0.55, px), 1.0);
        for (var k = 0; k < 2; k++) {
            let n = f32(k); let line = 0.490 + 0.030 * n - (0.13 - 0.05 * n) * ridge(p.x + n * 6.0, 14.0 + n, 2.0, 0.6);
            lay(&c, mix(pk(dark, mix(rgb(0x6A4A80u), rgb(0x3E3462u), n), mix(rgb(0xC9C2E6u), rgb(0xA3A6CEu), n)), pk(dark, rgb(0xC47E78u), rgb(0xF6E2E4u)), 0.6 * ss(0.0, 0.11, p.y - line + g * 0.04)), ss(-px, px, p.y - line));
        }
        return c;
    }
    var c = vec4f(0.0);
    grove(&c, p, BARROW + 0.012, 19.0, 0.52, 6.0, pk(dark, rgb(0x57704Eu), rgb(0xA5C79Au)), pk(dark, rgb(0x1E2A3Au), rgb(0x5F8C7Cu)), px);
    let f = furrow(p);
    if (f.y < -px) { return c; }
    let row = abs(fract(f.x) - 0.5) * 2.0; let near1 = ss(0.02, 0.34, f.y);
    // Spikes that go up out of each bush, finer the farther they are.
    let spike = noise(vec2f(p.x * 120.0, p.y * 34.0 + 3.0 * noise(p * 30.0))) - 0.5; let tuft = (noise(vec2f(f.x * 9.0, f.z * 3.0)) - 0.5) * 0.5 + spike * 0.7;
    let bush = ss(0.88, 0.70, row + tuft * 0.46 * near1 + g * 0.12);
    var tone = melt(pk(dark, rgb(0x3A2470u), rgb(0x9C88D8u)), pk(dark, rgb(0xA77BE0u), rgb(0xE2CFFAu)), 0.72 - 0.75 * row + 0.45 * tuft);
    tone = mix(tone, pk(dark, rgb(0xE79AB0u), rgb(0xFFE6EEu)), 0.50 * exp(-sq((p.x - 0.98) / 0.42)) * (1.0 - near1));
    let earth = pk(dark, rgb(0x241A34u), rgb(0xB79CA6u));
    lay(&c, mix(mix(tone, earth, 0.18), mix(earth, tone, bush), near1), ss(-px, px, f.y));
    return c;
}

// MARK: Bamboo

/// One row of canes: how much of a cane there is, where across it, and where along it.
fn canes(p: vec2f, cells: f32, thick: f32, seed: f32, few: f32, px: f32) -> vec4f {
    let lean = p.x + 0.030 * sin(p.y * 1.6 + seed); let i = floor(lean * cells); let h = hash(vec2f(i, seed));
    if (h < few) { return vec4f(0.0); }
    let slant = (hash(vec2f(i, seed + 8.0)) - 0.5) * 0.10;
    let x = (fract(lean * cells) - 0.5 - 0.30 * (hash(vec2f(i, seed + 4.0)) - 0.5) - slant * (p.y - 0.5) * cells * 0.5) / cells; let r = thick * (0.70 + 0.60 * h);
    let part = p.y * (4.6 + 2.0 * h) + h * 7.0; let ring = exp(-sq((fract(part) - 0.5) / 0.022));
    return vec4f(ss(px, -px, abs(x) - r * (1.0 + 0.13 * ring)), x / r, ring, fract(part));
}
fn blades(p: vec2f, cells: vec2f, seed: f32, few: f32) -> f32 {
    let q = p * cells + vec2f(seed); let i = floor(q); let h = hash(i);
    if (h < few) { return 0.0; }
    let a = mix(0.5, 2.4, hash(i + vec2f(5.0))); let d = q - i - vec2f(0.5); let u = d.x * cos(a) + d.y * sin(a); let v = d.y * cos(a) - d.x * sin(a);
    return step(abs(u), 0.48) * ss(0.02, -0.02, abs(v) - 0.10 * (1.0 - sq(u / 0.48)));
}
fn bamboo(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit(); let glow = pk(dark, rgb(0xC9D27Au), rgb(0xFFFBD2u)); let deep = pk(dark, rgb(0x0B2A26u), rgb(0x7DB48Cu));
    if (!front) {
        let q = rough(p, 0.040);
        var c = pk(dark, ramp(0x0E3A38u, 0x1F5A44u, 0x123A30u, q.y), ramp(0xC8EADCu, 0xE0F2CCu, 0xBFE0BCu, q.y));
        c = mix(c, glow, 0.80 * pool(q, vec2f(0.92, 0.42), vec2f(0.40, 0.46), 0.15));
        for (var k = 0; k < 2; k++) {
            let n = f32(k); let s = canes(p, 26.0 - 9.0 * n, 0.0060 + 0.0050 * n, 3.0 + n * 5.0, 0.22, px);
            let tint = mix(pk(dark, rgb(0x4E8458u), rgb(0xB9DDA8u)), pk(dark, rgb(0x2C5E46u), rgb(0x93C492u)), n);
            c = mix(c, mix(tint, glow, 0.30 * ss(0.4, -1.0, s.y + g * 0.6) * (1.0 - s.z)), s.x * (0.52 + 0.28 * n));
        }
        c = mix(c, deep, max(blades(p, vec2f(17.0, 12.0), 3.0, 0.42 + p.y * 1.1), blades(p, vec2f(12.0, 9.0), 8.0, 0.50 + p.y * 1.1)) * 0.46);
        return vec4f(c, 1.0);
    }
    var c = vec4f(0.0);
    let s = canes(p + vec2f(0.03, 0.0), 6.2, 0.0205, 21.0, 0.16, px);
    var cane = melt(pk(dark, rgb(0x9CB85Au), rgb(0xDDEBA0u)), pk(dark, rgb(0x16402Eu), rgb(0x6FAE74u)), 0.50 + 0.52 * s.y + 0.12 * (s.w - 0.5));
    cane = mix(cane, pk(dark, rgb(0xDCE6A4u), rgb(0xFBFBDCu)), 0.55 * ss(0.10, 0.0, abs(s.w - 0.54)) * ss(0.3, -0.8, s.y));
    cane = mix(cane, deep * 0.7, s.z * 0.55);
    lay(&c, cane, s.x);
    let near1 = max(blades(p, vec2f(8.0, 5.6), 13.0, 0.46 + p.y * 1.25), blades(p + vec2f(0.06, 0.03), vec2f(6.4, 4.6), 27.0, 0.52 + p.y * 1.2));
    lay(&c, melt(pk(dark, rgb(0x2F6A40u), rgb(0x8CC47Eu)), deep, 0.4 + 0.5 * noise(p * 11.0)), near1);
    let floor1 = 0.955 - 0.035 * sin(p.x * 4.0 + 1.0) - 0.050 * noise(vec2f(p.x * 85.0 + p.y * 30.0, 2.0));
    lay(&c, melt(pk(dark, rgb(0x1C4A34u), rgb(0x86BC84u)), deep, ss(0.0, 0.08, p.y - floor1)), ss(-px, px, p.y - floor1));
    return c;
}

// MARK: Jacaranda

const CROWN: vec2f = vec2f(1.14, 0.400);
/// The tree in flower: round masses of petals, light above and deep below.
fn bloom(p: vec2f) -> vec2f {
    var body = 9.0; var tone = 0.0;
    for (var k = 0; k < 13; k++) {
        let n = f32(k); let a = n * 2.399; let far = sqrt(n / 13.0);
        let at = CROWN + vec2f(cos(a) * 0.300, sin(a) * 0.150) * far; let r = 0.085 + 0.045 * hash(vec2f(n, 6.0));
        let d = (p - at) * vec2f(0.90, 1.05) / r; let edge = length(d) - 1.0 - 0.34 * (noise(p * 34.0 + vec2f(n)) - 0.5) - 0.20 * (noise(p * 90.0) - 0.5);
        if (edge < 0.0) { tone = 0.5 - 0.52 * (d.x * 0.45 + d.y); }
        body = min(body, edge * r);
    }
    return vec2f(body, tone);
}
/// Petals on the grass: how likely it is that one lies here.
fn fallen_one(p: vec2f) -> f32 {
    let q = p * vec2f(105.0, 170.0); let i = floor(q); let o = vec2f(0.5) + 0.4 * (vec2f(hash(i + vec2f(3.0)), hash(i + vec2f(8.0))) - 0.5);
    return hash(i) * 0.62 * step(length(q - i - o), 0.40);
}
fn jacaranda(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit();
    if (!front) {
        var c = vec4f(sky(p, dark, vec3u(0x15204Eu, 0x4E4488u, 0xE59A8Eu), vec3u(0xBBDDF6u, 0xE6E6F8u, 0xFFE6D6u), 1.45), 1.0);
        c = vec4f(disc(c.rgb, p, vec2f(0.44, 0.36), 0.066, pk(dark, rgb(0xFFDDB8u), rgb(0xFFFBF0u)), 0.50, px), 1.0);
        for (var k = 0; k < 3; k++) {
            let n = f32(k); let line = 0.640 + 0.060 * n - (0.15 - 0.03 * n) * ridge(p.x + n * 4.0, 17.0 + n * 2.0, 2.0, 0.6);
            let tint = pk(dark, mix(rgb(0x7E6AA0u), rgb(0x35406Eu), n * 0.5), mix(rgb(0xCFD3EEu), rgb(0x9DB9CEu), n * 0.5));
            lay(&c, mix(tint, pk(dark, rgb(0xC98C9Cu), rgb(0xF7EAEAu)), 0.55 * ss(0.0, 0.13, p.y - line + g * 0.05)), ss(-px, px, p.y - line));
        }
        return c;
    }
    var c = vec4f(0.0);
    let lit = pk(dark, rgb(0x6E9250u), rgb(0xC4E09Au)); let shade = pk(dark, rgb(0x1C3A3Au), rgb(0x7DB48Cu));
    let top = 0.790 - 0.070 * sin((p.x - 0.35) * 1.9) - 0.012 * noise(vec2f(p.x * 90.0, 3.0)); let down = p.y - top;
    var grass = melt(lit, shade, ss(-0.02, 0.26, down) + 0.22 * (noise(vec2f(p.x * 40.0 + p.y * 12.0, p.y * 14.0)) - 0.5));
    // The shade of the tree, and what has fallen on it.
    let under = exp(-dot((p - vec2f(1.17, 0.800)) / vec2f(0.34, 0.055), (p - vec2f(1.17, 0.800)) / vec2f(0.34, 0.055)));
    grass = mix(grass, shade * 0.82, under * 0.60);
    let fallen = ss(0.0, 0.05, fallen_one(p) - 0.62 + 0.42 * exp(-dot((p - vec2f(1.14, 0.835)) / vec2f(0.42, 0.075), (p - vec2f(1.14, 0.835)) / vec2f(0.42, 0.075))));
    grass = mix(grass, pk(dark, rgb(0xA98AE8u), rgb(0xD9C2FAu)), fallen * 0.85);
    lay(&c, grass, ss(-px, px, down));
    // The trunk opens in three.
    let bark = melt(pk(dark, rgb(0x8A6468u), rgb(0xC09A90u)), pk(dark, rgb(0x2A1E38u), rgb(0x7C6474u)), 0.5 + (p.x - 1.14) * 14.0);
    let up = saturate((0.795 - p.y) / 0.36); let sway = 1.14 + 0.016 * sin(up * 5.0);
    let trunk = min(abs(p.x - sway) - 0.020 * (1.25 - up) - 0.022 * exp(-up * 16.0), min(abs(p.x - sway - max(up - 0.34, 0.0) * 0.30) - 0.010, abs(p.x - sway + max(up - 0.42, 0.0) * 0.26) - 0.010));
    lay(&c, bark, ss(px, -px, max(trunk, max(p.y - 0.800, 0.435 - p.y))));
    let t = bloom(p);
    let petal = pk(dark, ramp(0x3B2C7Cu, 0x7F62D2u, 0xD3B4F8u, saturate(t.y + g * 0.24)), ramp(0x9C86DCu, 0xC6B0F4u, 0xF5E9FFu, saturate(t.y + g * 0.24)));
    lay(&c, petal, ss(px, -px, t.x + g * 0.006));
    return c;
}
