// The sky at night, the city and the storm, printed with grain.

// MARK: Nebula

const WORLD: vec3f = vec3f(1.12, 0.40, 0.185);
fn nebula(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit();
    if (!front) {
        let q = rough(p, 0.036); let w = fbm(q * 1.4 + vec2f(1.0), 3); let v = fbm(q * 1.6 + vec2f(w * 2.6, 8.0), 4);
        var c = pk(dark, ramp(0x0A0B26u, 0x1C1444u, 0x2C1A50u, q.y), ramp(0xDDE2FAu, 0xEEE4FAu, 0xFBE8EEu, q.y));
        c = mix(c, pk(dark, rgb(0x3A48B8u), rgb(0xB4C6FAu)), ss(0.40, 0.72, v) * 0.72);
        c = mix(c, pk(dark, rgb(0xC04C96u), rgb(0xF6BCDEu)), ss(0.48, 0.80, v + 0.35 * (w - 0.45)) * 0.80);
        c = mix(c, pk(dark, rgb(0xF6A07Au), rgb(0xFFE0CCu)), ss(0.62, 0.90, v + 0.35 * (w - 0.45)) * 0.80);
        c = mix(c, vec3f(1.0), saturate(stars(p, 52.0, 0.94) * 0.55 + stars(p + vec2f(5.0), 24.0, 0.96)) * pf(dark, 0.95, 0.90));
        return vec4f(c, 1.0);
    }
    // A world with its ring, lit from one side.
    var c = vec4f(0.0);
    let d = p - WORLD.xy; let r = length(d) / WORLD.z;
    let e = vec2f(d.x * 0.940 + d.y * 0.342, (d.y * 0.940 - d.x * 0.342) * 3.6) / WORLD.z; let ring = length(e);
    let bands = 0.55 + 0.45 * noise(vec2f(ring * 17.0, 3.0)); let edge = px / WORLD.z * 2.5;
    let sheet = ss(1.30 - edge, 1.30 + edge, ring) * ss(2.02 + edge, 2.02 - edge, ring) * (1.0 - 0.75 * ss(0.030, 0.012, abs(ring - 1.70))) * bands;
    let tint = pk(dark, rgb(0xF0C09Eu), rgb(0xD9A8C8u)); let back = e.y < 0.0;
    if (back) { lay(&c, tint, sheet * 0.86); }
    let stripe = noise(vec2f((d.y * 0.940 - d.x * 0.342) * 34.0 + 0.4 * sin(d.x * 18.0), 6.0));
    let turn = dot(d / WORLD.z, normalize(vec2f(-0.74, -0.52)));
    let ground = mix(pk(dark, rgb(0xF2A67Eu), rgb(0xFFE2CEu)), pk(dark, rgb(0xB85C8Cu), rgb(0xEDB6D2u)), ss(0.34, 0.66, stripe));
    lay(&c, melt(pk(dark, rgb(0x1A1244u), rgb(0xA48CD2u)), ground, 0.44 + 0.66 * turn), ss(edge, -edge, r - 1.0));
    if (!back) { lay(&c, tint, sheet * 0.92); }
    // The shade the world throws on its ring, and a moon.
    let m = p - vec2f(0.42, 0.72); let mr = 0.040;
    lay(&c, melt(pk(dark, rgb(0x2A2258u), rgb(0xAEA4DCu)), pk(dark, rgb(0xC9BCEAu), rgb(0xF8F4FFu)), 0.40 + 0.8 * dot(m / mr, vec2f(-0.74, -0.52))), ss(px, -px, length(m) - mr));
    return c;
}

// MARK: City

/// A row of buildings, some with a narrower top, and the windows where somebody is still awake.
fn block(c: ptr<function, vec4f>, uv: vec2f, p: vec2f, base: f32, tall: f32, cells: f32, seed: f32, wall: vec3f, foot: vec3f, lamp: vec3f, awake: f32, px: f32) {
    let s = p.x * cells + seed * 3.7; let i = floor(s); let f = s - i; let edge = px * cells * 1.4;
    let h = hash(vec2f(i, seed)); let slim = 0.03 + 0.10 * hash(vec2f(i, seed + 2.0));
    let top = base - tall * (0.22 + 0.78 * pow(h, 1.5)); let step1 = pf(hash(vec2f(i, seed + 5.0)) > 0.5, 0.17, 0.0);
    let shoulder = top + tall * step1; let half1 = 0.5 - slim; let half2 = half1 - pf(step1 > 0.0, 0.13, 0.0); let d = abs(f - 0.5);
    let body = ss(-px, px, uv.y - shoulder) * ss(edge, -edge, d - half1); let head = ss(-px, px, uv.y - top) * ss(edge, -edge, d - half2);
    var mast = 0.0;
    if (hash(vec2f(i, seed + 7.0)) > 0.78) { mast = ss(edge * 1.5, 0.0, d) * step(top - tall * 0.15, uv.y) * step(uv.y, top + px); }
    let inside = max(max(body, head), mast * 0.8);
    if (inside <= 0.001) { return; }
    let down = saturate((base - uv.y) / tall);
    var colour = mix(foot, wall, ss(0.0, 0.75, down));
    // One face takes a little more of the light of the sky.
    colour *= 0.94 + 0.12 * step(0.5, f);
    let g = vec2f(f * floor(mix(5.0, 8.0, hash(vec2f(i, seed + 3.0)))), (uv.y - top) / 0.0135); let n = floor(g); let w = g - n;
    let open = step(1.0 - awake, hash(vec2f(n.x + i * 13.0, n.y + seed * 31.0))) * step(0.6, n.y);
    let pane = ss(0.16, 0.28, w.x) * ss(0.84, 0.72, w.x) * ss(0.20, 0.34, w.y) * ss(0.80, 0.66, w.y);
    // Too small to be seen in a small picture: there they are only a glow.
    let seen = ss(0.0062, 0.0022, px);
    colour = mix(colour, lamp, mix(awake * 0.22, open * pane, seen) * step(d, half2 - 0.02) * max(body, head) * (0.45 + 0.55 * hash(n + vec2f(i, seed))));
    lay(c, colour, inside);
}
fn city(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let lamp = pk(dark, rgb(0xFFD08Cu), rgb(0xFFF6D8u));
    if (!front) {
        var c = vec4f(sky(p, dark, vec3u(0x12163Eu, 0x54346Cu, 0xF08A5Cu), vec3u(0xB8D4F0u, 0xF0E2EEu, 0xFFDDBCu), 1.45), 1.0);
        c = vec4f(disc(c.rgb, p, vec2f(0.46, 0.34), 0.090, pk(dark, rgb(0xFFC890u), rgb(0xFFF9EAu)), 0.50, px), 1.0);
        block(&c, p, p, 0.90, 0.42, 19.0, 3.0, pk(dark, rgb(0x7E4A74u), rgb(0xD3CCE2u)), pk(dark, rgb(0xDC8468u), rgb(0xFFE6D2u)), lamp, 0.12, px);
        block(&c, p, p, 0.96, 0.37, 13.0, 7.0, pk(dark, rgb(0x4C3264u), rgb(0xB4B6D6u)), pk(dark, rgb(0xA85A66u), rgb(0xF6D8D2u)), lamp, 0.17, px);
        return vec4f(c.rgb, 1.0);
    }
    var c = vec4f(0.0);
    block(&c, p, p, 1.04, 0.31, 8.0, 12.0, pk(dark, rgb(0x2A2350u), rgb(0x94A0C8u)), pk(dark, rgb(0x5E3A5Eu), rgb(0xDCC2CEu)), lamp, 0.22, px);
    block(&c, p, p, 1.08, 0.20, 5.0, 17.0, pk(dark, rgb(0x15142Eu), rgb(0x7484B0u)), pk(dark, rgb(0x2C2044u), rgb(0xA8A2C0u)), lamp, 0.16, px);
    return c;
}

// MARK: Rain

/// The plain under the storm.
fn rain(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit(); let ground = 0.735;
    if (!front) {
        let q = rough(p, 0.030);
        var c = pk(dark, ramp(0x1A2448u, 0x45517Eu, 0xE0A87Eu, q.y * 1.34), ramp(0xA8BCD8u, 0xD4DEEAu, 0xFFEBCCu, q.y * 1.34));
        // The bank of cloud: each billow has its light on the side it looks at, and a flat foot from where it rains.
        let at = p * vec2f(1.7, 3.3) + vec2f(2.0, 0.6); let puff = fbm(at + 0.35 * vec2f(noise(at * 2.0), noise(at * 2.0 + vec2f(9.0))), 5);
        let swell = puff - fbm(at + vec2f(0.10, 0.16) + 0.35 * vec2f(noise(at * 2.0), noise(at * 2.0 + vec2f(9.0))), 5);
        let foot = ss(0.480, 0.385, p.y + 0.050 * (noise(vec2f(p.x * 5.0, 1.0)) - 0.5) + g * 0.030); let light = 0.42 + 3.4 * swell + 0.9 * (puff - 0.46);
        var bank = melt(pk(dark, rgb(0x161D42u), rgb(0x7486B0u)), pk(dark, rgb(0x7D80B0u), rgb(0xF7F8FDu)), light);
        bank = mix(bank, pk(dark, rgb(0xC98A82u), rgb(0xFFE9D6u)), 0.60 * ss(0.20, 0.42, p.y) * ss(0.45, 0.95, light));
        c = mix(c, bank, foot * ss(0.16, 0.34, puff + 0.4 * p.y));
        // Two veils of rain far away.
        let lean = p.x + (p.y - 0.4) * 0.24; let veil = (exp(-sq((lean - 0.86) / 0.14)) + 0.8 * exp(-sq((lean - 1.36) / 0.20)) + 0.6 * exp(-sq((lean - 0.06) / 0.12))) * (0.72 + 0.5 * noise(vec2f(lean * 34.0, 2.0)));
        c = mix(c, pk(dark, rgb(0x353F70u), rgb(0x9FB1CEu)), saturate(veil + g * 0.10) * ss(0.36, 0.45, p.y) * 0.80);
        let line = ground - 0.060 - 0.070 * ridge(p.x, 11.0, 2.2, 0.6);
        c = mix(c, mix(pk(dark, rgb(0x34406Au), rgb(0x97ABC4u)), c, 0.30), ss(-px, px, p.y - line));
        return vec4f(c, 1.0);
    }
    var c = vec4f(0.0);
    let grass = pk(dark, rgb(0xA08A54u), rgb(0xEEDFA0u)); let deep = pk(dark, rgb(0x24304Au), rgb(0x8CA48Au));
    let down = p.y - ground - 0.014 * sin(p.x * 3.0); let far = 1.0 / (max(down, 0.0) + 0.05);
    let wave = noise(vec2f(p.x * 2.2 * sqrt(far), far * 2.6)) * 0.6 + noise(vec2f(p.x * 60.0 + p.y * 40.0, far * 5.0)) * 0.4;
    lay(&c, melt(grass, deep, 0.10 + down * 2.3 + 0.95 * (wave - 0.40)), ss(-px, px, down));
    // One tree alone, bent by the wind.
    let t = p - vec2f(0.40, 0.745);
    lay(&c, deep * pf(dark, 0.60, 0.70), ss(px, -px, max(abs(t.x - 0.18 * t.y * t.y * 4.0) - 0.0050, max(t.y, -t.y - 0.10))));
    var crown = 9.0;
    for (var k = 0; k < 6; k++) { let n = f32(k); crown = min(crown, length((t - vec2f(0.020 + 0.048 * cos(n * 2.4) * sqrt(n / 5.0), -0.125 + 0.030 * sin(n * 2.4))) * vec2f(0.8, 1.1)) - 0.040 - 0.012 * noise(p * 90.0)); }
    lay(&c, melt(pk(dark, rgb(0x66704Eu), rgb(0xA9BE8Au)), deep * pf(dark, 0.7, 0.8), 0.52 + (t.y + 0.125) * 9.0 - t.x * 3.0), ss(px, -px, crown));
    return c;
}

// MARK: Christmas Eve

// The two depths of snow share the wind, but the nearer flakes fall faster.
fn snowfall(p: vec2f, t: f32, px: f32, dark: bool) -> vec4f {
    var c = vec4f(0.0);
    for (var k = 0; k < 2; k++) {
        let near = k == 1;
        let cells = pf(near, 9.0, 19.0);
        let wind = 0.018 * sin(t * 0.47 + p.y * 4.0) + 0.009 * sin(t * 0.81 - p.x * 6.0);
        let q = (p - vec2f(wind + t * 0.009, t * pf(near, 0.055, 0.032))) * cells;
        let i = floor(q);
        let h = hash(i + vec2f(42.0));
        if (h < 0.54) { continue; }
        let at = vec2f(hash(i), hash(i + vec2f(9.0))) * 0.64 + 0.18;
        let d = length(fract(q) - at - vec2f(0.09 * sin(t + h * 40.0), 0.0)) / cells;
        let r = mix(0.0012, 0.0038, h * h) * pf(near, 1.0, 0.57);
        lay(&c, vec3f(1.0), ss(r + px, 0.0, d) * pf(dark, 0.8, 1.0));
    }
    return c;
}
fn chalet(c: ptr<function, vec4f>, p: vec2f, dark: bool, px: f32, size: f32) {
    let q = p / size;
    if (abs(q.x) > 1.45 || abs(q.y) > 1.45) { return; }
    let e = px / size;
    let wood = pk(dark, rgb(0x382336u), rgb(0xAF6552u));
    let shadow = length((q - vec2f(0.28, 0.0)) * vec2f(0.77, 5.8));
    lay(c, rgb(0x416095u), ss(1.14, 0.0, shadow) * 0.46);
    let snow = pk(dark, rgb(0x869ABAu), rgb(0xFFFAF2u));
    let slope = abs(q.x + 0.32) * 0.93;
    let roof = max(-q.y - 1.14, q.y + 0.62);
    let gable = max(abs(q.x + 0.32) - 0.51, slope - q.y - 1.14);
    let side = max(abs(q.x - 0.54) - 0.38, -q.y - 0.66);
    let chimney = max(abs(q.x - 0.41) - 0.07, -q.y - 1.24);
    lay(c, wood * 0.78, ss(e, -e, max(q.y, min(side, chimney))));
    lay(c, wood, ss(e, -e, max(q.y, gable)));
    let cap = max(abs(q.x + 0.32) - 0.58, q.y + 0.60);
    lay(c, snow * 0.86, ss(e, -e, max(abs(q.x + 0.32 - (q.y + 1.14) / 0.93 - 0.39) - 0.39, roof)));
    lay(c, snow, ss(e, -e, max(cap, abs(q.y + 1.14 - slope) - 0.06)));
    let pane = vec2f(min(abs(q.x + 0.32), abs(abs(q.x - 0.55) - 0.17)), q.y + 0.38);
    let light = max(pane.x - 0.081, abs(pane.y) - 0.124);
    lay(c, rgb(0xFFAC4Du), exp(-length(pane) * 4.3) * 0.8);
    lay(c, rgb(0xFFE5A2u), ss(e, -e, light) * (0.42 + 0.58 * ss(0.0, e + 0.012, min(pane.x, abs(pane.y)))));
    lay(c, rgb(0xFFCD6Bu), ss(0.067 + e, 0.058 - e, length(vec2f(q.x + 0.32, q.y + 0.81))));
}
const TREE_TOP: vec2f = vec2f(1.28, 0.295);
fn fir(c: ptr<function, vec4f>, p: vec2f, dark: bool, px: f32) {
    let q = p - TREE_TOP;
    if (abs(q.x) > 0.24 || q.y < -0.1) { return; }
    let x = abs(q.x);
    let branch = q.y - 0.19 * x + 0.009 * (noise(q * 165.0) - 0.5);
    let tier = fract(branch * 14.0);
    let edge = x - branch * 0.34 - tier * 0.036 + 0.009 * noise(q * 270.0);
    let body = ss(px, -px, max(edge, max(-branch, branch - 0.424)));
    let green = pk(dark, rgb(0x0A2829u), rgb(0x43857Cu));
    let frost = pk(dark, rgb(0x56808Du), rgb(0xE3F5F1u));
    lay(c, green * 0.72, ss(px, -px, max(x - 0.013, max(0.38 - q.y, q.y - 0.52))));
    lay(c, mix(green, frost, ss(0.72, 0.99, tier) * (0.35 + 0.65 * noise(p * 84.0))), body);
    // The strings dip between the tips of the branches.
    let row = (q.y + 0.028 * sin(q.x * 16.0) + 0.65 * sq(q.x)) * 14.5;
    let bulb = vec2f((q.x + 0.006 * floor(row)) * 46.0, row);
    let dx = (fract(bulb.x) - 0.5) / 46.0;
    let bx = q.x - dx;
    let dy = q.y + 0.028 * sin(bx * 16.0) + 0.65 * sq(bx) - (floor(row) + 0.5) / 14.5;
    let r = length(vec2f(dx, dy));
    let gold = pk(hash(floor(bulb)) > 0.27, rgb(0xFFCA57u), rgb(0xFF5144u));
    lay(c, rgb(0xFFAF44u), body * (0.16 * ss(0.003, 0.0, abs(fract(row) - 0.5) / 14.5) + 0.50 * exp(-r * 88.0)));
    lay(c, gold, body * ss(0.011, 0.0, r));
    lay(c, mix(gold, vec3f(1.0), 0.34), body * ss(0.004 + px, 0.002 - px, r));
    let d = abs(q + vec2f(0.0, 0.009));
    let star = sq(sqrt(d.x) + sqrt(d.y * 0.78));
    lay(c, rgb(0xFFB23Eu), 0.84 * exp(-length(d) * 37.0));
    lay(c, pk(dark, rgb(0xFFF5B5u), rgb(0xFF9A1Du)), ss(0.034 + px, 0.029 - px, star));
}
fn christmas_eve(p: vec2f, dark: bool, front: bool, px: f32) -> vec4f {
    let g = grit(); let snow = pk(dark, rgb(0x7C9CC8u), rgb(0xFFFAF6u)); let deep = pk(dark, rgb(0x2A4478u), rgb(0xB4CCEAu));
    if (!front) {
        var c = vec4f(sky(p, dark, vec3u(0x0B1540u, 0x35407Eu, 0xE08C80u), vec3u(0xAECFF0u, 0xF6E0E4u, 0xFFEAC8u), 1.50), 1.0);
        c += vec4f(pk(dark, vec3f(0.62), vec3f(0.0)) * stars(p, 34.0, 0.92) * ss(0.50, 0.10, p.y), 0.0);
        c = vec4f(disc(c.rgb, p, vec2f(0.59, 0.245), 0.050, pk(dark, rgb(0xFFEBCCu), rgb(0xFFFCF0u)), 0.50, px), 1.0);
        let back = c.rgb;
        for (var k = 0; k < 3; k++) {
            let n = f32(k); let line = 0.61 + 0.07 * n - 0.16 * ridge(p.x + n, n + 6.0, 1.9, 0.72);
            let wood = melt(pk(dark, rgb(0x2C4674u), rgb(0x86ABC6u)), mix(back, snow, 0.45), ss(0.0, 0.14, p.y - line) - 0.10);
            lay(&c, mix(wood, back, 0.50 - n * 0.20), ss(-px, px, p.y - line + pines(p.x, 80.0 - n * 24.0, n + 7.0) * (0.013 + 0.018 * n)));
        }
        lay(&c, melt(snow, deep, 0.30 + 5.0 * (p.y - 0.70) + 0.3 * sin(p.x * 9.0)), ss(-px, px, p.y - 0.694 - 0.022 * sin(6.0 * p.x)));
        for (var i = 0; i < 11; i++) {
            let x = f32(i) * 0.147 + 0.04;
            if (i == 3 || i == 6) { continue; }
            let h = hash(vec2f(x, 3.0));
            chalet(&c, p - vec2f(x + h * 0.038, 0.72 + 0.023 * sin(6.0 * x)), dark, px, 0.03 + h * 0.034);
        }
        return c;
    }
    var c = vec4f(0.0);
    let bank = 0.747 + 0.029 * sin(5.7 * p.x);
    lay(&c, melt(snow, deep, (p.y - bank) * 7.0 + 0.10), ss(-px, px, p.y - bank));
    chalet(&c, p - vec2f(0.516, 0.806), dark, px, 0.112);
    fir(&c, p, dark, px);
    let drift = 0.80 + 0.031 * sin(6.4 * p.x + 2.6);
    lay(&c, melt(snow, deep, (p.y - drift) * 5.0 + 0.06), ss(-px, px, p.y - drift));
    let edge = ss(0.38, 0.77, abs(p.x - 0.8));
    lay(&c, melt(pk(dark, rgb(0x2C5078u), rgb(0x9CC4CCu)), pk(dark, rgb(0x0C1C3Au), rgb(0x5A8CA2u)), 0.45 + (p.y - 0.85) * 3.0), fir_line(p, 0.99 - edge * 0.085, edge * 0.35, 9.0, 11.0, px));
    return c;
}
