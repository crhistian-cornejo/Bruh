// MARK: Grain

// Everything behind the window is printed with grain. The grain is not only laid over the colour: it moves the point where one colour
// gives way to the next, as ink does on rough paper, so it gathers on the edges and leaves the flat parts calm.

/// The pixel being drawn: grain belongs to the paper, not to the picture.
var<private> pixel: vec2f;
/// From -1 to 1, mostly near nothing.
fn grit() -> f32 { return hash(pixel) + hash(pixel + vec2f(71.3)) - 1.0; }
/// How much grain goes over a tone: more where there is some light, less where the paper is almost white.
fn grain_of(dark: bool, tone: f32) -> f32 { return pf(dark, 0.024 + 0.060 * ss(0.02, 0.32, tone), 0.075 - 0.030 * ss(0.80, 1.0, tone)); }
/// A soft light, long and turned.
fn pool(p: vec2f, at: vec2f, size: vec2f, turn: f32) -> f32 {
    let d = p - at; let c = cos(turn); let s = sin(turn);
    let q = vec2f(d.x * c + d.y * s, d.y * c - d.x * s) / size;
    return exp(-dot(q, q));
}
fn rough(p: vec2f, much: f32) -> vec2f { return p + vec2f(grit(), hash(pixel + vec2f(13.7)) + hash(pixel + vec2f(37.1)) - 1.0) * much; }

// MARK: Meadow

/// Flowers out of focus: each one a round light in its cell.
fn blossoms(p: vec2f, cells: f32, few: f32, seed: f32) -> vec2f {
    let q = p * cells + vec2f(seed); let base = floor(q);
    var best = vec2f(0.0);
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let i = base + vec2f(f32(x), f32(y)); let h = hash(i + vec2f(seed, 5.0));
        if (h < few) { continue; }
        let at = i + vec2f(0.5) + (vec2f(hash(i + vec2f(9.0)), hash(i + vec2f(17.0))) - 0.5) * 0.8;
        let light = ss(0.62, 0.10, length((q - at) * vec2f(1.0, 0.86)) / mix(0.7, 1.15, hash(i + vec2f(3.0))));
        if (light > best.x) { best = vec2f(light, hash(i + vec2f(29.0))); }
    } }
    return best;
}
fn meadow(at: vec2f, dark: bool, front: bool) -> vec4f {
    let p = rough(at, 0.016);
    if (front) {
        // The nearest ones, almost on the lens.
        var c = vec4f(0.0);
        let near1 = max(ss(0.34, 0.12, length((p - vec2f(1.50, 0.95)) * vec2f(0.86, 1.0))), 0.9 * ss(0.22, 0.05, length(p - vec2f(1.17, 1.02))));
        lay(&c, pk(dark, rgb(0x9C79B8u), rgb(0xE9CDF6u)), near1 * 0.92);
        lay(&c, pk(dark, rgb(0xA8627Cu), rgb(0xF9D3DEu)), ss(0.24, 0.04, length(p - vec2f(0.06, 0.98))) * 0.85);
        return c;
    }
    let blades = noise(vec2f(p.x * 8.0 + p.y * 1.4, p.y * 1.9 + 3.0)) * 0.62 + noise(vec2f(p.x * 19.0 - p.y * 2.0, p.y * 3.2)) * 0.38;
    var c = pk(dark, ramp(0x0A2318u, 0x2C5A28u, 0x14382Bu, p.y), ramp(0xCFE7D3u, 0xDDEDB4u, 0xCBE5C6u, p.y));
    let lit = exp(-sq((p.y - 0.44 - 0.16 * noise(vec2f(p.x * 2.1, 4.0))) / 0.20));
    c = mix(c, pk(dark, rgb(0x86A636u), rgb(0xE9F19Au)), ss(0.36, 0.80, blades) * lit * 0.86);
    c = mix(c, pk(dark, rgb(0x0C2C22u), rgb(0xB2D8B4u)), ss(0.60, 0.26, blades) * ss(0.20, 0.75, p.y) * 0.62);
    let low = ss(0.46, 0.78, p.y);
    let far = blossoms(p, 8.0, 0.60, 2.0); let mid = blossoms(p, 4.6, 0.62, 7.0);
    c = mix(c, mix(pk(dark, rgb(0xB9798Fu), rgb(0xF8CBD6u)), pk(dark, rgb(0x8B87BCu), rgb(0xD8D2F6u)), step(0.5, far.y)), far.x * low * 0.62);
    c = mix(c, mix(pk(dark, rgb(0xB7B64Au), rgb(0xF6F2A2u)), pk(dark, rgb(0xA77FB4u), rgb(0xE8CDF2u)), step(0.45, mid.y)), mid.x * ss(0.58, 0.92, p.y) * 0.72);
    return vec4f(c, 1.0);
}

// MARK: Gradients

/// Silk poured out: a fold of colour that turns on itself.
fn fluid(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.030);
    let q = p + 0.16 * vec2f(sin(p.y * 3.6 + 4.8), sin(p.x * 3.1 + -1.2));
    let bend = q.y * 1.25 - q.x * 0.62 + 0.24 * sin(q.x * 3.4 + 1.2 * sin(q.y * 2.6 + 0.6)) + 0.10 * sin(q.x * 6.4 - q.y * 3.2);
    let fold = 0.5 + 0.5 * sin(bend * 5.4 + 0.4);
    var c = pk(dark, ramp(0x160E22u, 0x96244Eu, 0xEB7438u, fold), ramp(0xFFF4E6u, 0xFFC7A8u, 0xF5A0BCu, fold));
    c = mix(c, pk(dark, rgb(0x3C4C9Cu), rgb(0xBFD3FAu)), pool(p, vec2f(1.32, 0.20), vec2f(0.62, 0.34), 0.5) * (1.0 - 0.55 * fold));
    return mix(c, pk(dark, rgb(0x0D0814u), rgb(0xFFFAF4u)), 0.72 * ss(0.40, 0.0, fold) * ss(0.0, 0.9, p.y));
}
/// The sun goes into the haze of the sea, and its foot is lost in it.
fn sunset(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.034);
    var c = pk(dark, ramp(0x101536u, 0x55254Fu, 0xB64F30u, p.y * 1.05), ramp(0xE4E6F6u, 0xF9D9D6u, 0xFCCB9Au, p.y * 1.05));
    let r = length(at - vec2f(1.02, 0.50)); let down = ss(0.28, 0.72, p.y);
    c = mix(c, pk(dark, rgb(0xE07A4Au), rgb(0xFFE0C0u)), 0.42 * exp(-sq(r / 0.42)));
    c = mix(c, pk(dark, ramp(0xF7A050u, 0xEE6A40u, 0xC64A3Au, (p.y - 0.26) * 2.0), ramp(0xFFB37Au, 0xF98C6Au, 0xF5A08Au, (p.y - 0.26) * 2.0)), ss(0.236, 0.228, r) * (1.0 - down));
    return mix(c, pk(dark, rgb(0x3A1836u), rgb(0xF6B9A0u)), 0.55 * ss(0.74, 1.05, p.y));
}
/// What is left of a fire: a long light under black.
fn ember(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.036);
    let arc = p.y - 0.70 + 0.52 * sq(p.x - 1.18) - 0.12 * p.x;
    let breath = 0.946;
    var c = pk(dark, rgb(0x100B0Au), rgb(0xFBF3EAu));
    c = mix(c, pk(dark, rgb(0x7C2413u), rgb(0xFBD2B4u)), exp(-sq(arc / (0.34 * breath))));
    c = mix(c, pk(dark, rgb(0xDB5320u), rgb(0xFAA877u)), 0.94 * exp(-sq((arc - 0.03) / 0.17)));
    c = mix(c, pk(dark, rgb(0xF79A4Cu), rgb(0xFFDD9Eu)), 0.80 * exp(-sq((arc - 0.07) / 0.065)) * ss(0.25, 1.2, p.x));
    return mix(c, pk(dark, rgb(0x0B0809u), rgb(0xF6E6DAu)), 0.90 * ss(0.10, 0.36, arc));
}
/// Shallow water over sand, seen from above.
fn lagoon(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.040);
    let q = p + 0.09 * vec2f(sin(p.y * 5.0 + 3.6), sin(p.x * 4.2 + 3.8));
    var c = pk(dark, rgb(0x062A35u), rgb(0xCDEBEAu));
    c = mix(c, pk(dark, rgb(0x0F6F78u), rgb(0x9CDDD8u)), pool(q, vec2f(0.46, 0.72), vec2f(0.72, 0.30), -0.42));
    c = mix(c, pk(dark, rgb(0x0A3A6Au), rgb(0xA6CDF0u)), pool(q, vec2f(0.20, 0.06), vec2f(0.62, 0.34), 0.30));
    c = mix(c, pk(dark, rgb(0x62B9A2u), rgb(0xD6F3CFu)), 0.86 * pool(q, vec2f(1.02, 0.54), vec2f(0.50, 0.15), -0.42));
    return mix(c, pk(dark, rgb(0xC79E66u), rgb(0xFBE6BEu)), 0.90 * pool(q, vec2f(1.52, 0.26), vec2f(0.46, 0.20), -0.50));
}
/// A dark round before a light, brighter where the light is about to come out.
fn eclipse(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.018); let d = p - vec2f(1.06, 0.50); let r = length(d) - 0.29;
    let turn = 0.5 + 0.5 * dot(d / max(length(d), 0.001), vec2f(cos(2.51), sin(2.51)));
    let hue1 = pk(dark, ramp(0x2B3FA8u, 0xB03A6Au, 0xF0823Cu, turn), ramp(0xB9CCFAu, 0xF6BBD2u, 0xFFC78Eu, turn));
    var c = pk(dark, rgb(0x0A0A14u), rgb(0xFAF6F2u));
    let out = step(0.0, r); let much = mix(0.24, 1.0, sq(turn));
    c = mix(c, hue1, out * much * (0.88 * exp(-r / 0.10) + 0.34 * exp(-r / 0.42)) / 1.12);
    c = mix(c, hue1, (1.0 - out) * much * exp(r / 0.030) * 0.80);
    return mix(c, pk(dark, rgb(0xFFC48Au), rgb(0xFFF3DCu)), much * much * exp(-abs(r) / 0.012) * 0.85);
}
/// The inside of a shell.
fn nacre(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.042);
    var c = pk(dark, rgb(0x1B1820u), rgb(0xFDFBF7u));
    c = mix(c, pk(dark, rgb(0x6E3F5Eu), rgb(0xFBC6DCu)), 0.92 * pool(p, vec2f(0.12, 0.16), vec2f(0.46, 0.34), 0.2));
    c = mix(c, pk(dark, rgb(0x5C4A86u), rgb(0xDCC4F8u)), 0.90 * pool(p, vec2f(0.67, 0.14), vec2f(0.40, 0.24), -0.3));
    c = mix(c, pk(dark, rgb(0x2C6A90u), rgb(0xA9DBFAu)), 0.94 * pool(p, vec2f(1.30, 0.10), vec2f(0.46, 0.28), -0.4));
    c = mix(c, pk(dark, rgb(0x8C7032u), rgb(0xFBE39Au)), 0.88 * pool(p, vec2f(0.24, 0.94), vec2f(0.50, 0.24), -0.25));
    return mix(c, pk(dark, rgb(0xA6522Fu), rgb(0xFBBE98u)), 0.92 * pool(p, vec2f(1.20, 0.794), vec2f(0.62, 0.16), -0.62));
}
/// Petals behind ribbed glass: each rib bends the colour that is behind it.
fn bougainvillea(at: vec2f, dark: bool) -> vec3f {
    let ribs = 15.0; let x = at.x * ribs; let i = floor(x); let f = fract(x) - 0.5;
    let p = rough(vec2f((i + 0.5 - f * 2.6) / ribs, at.y + 0.10 * f * f), 0.022);
    let q = p + 0.05 * vec2f(sin(p.y * 4.0 + 4.8), 0.0);
    var c = pk(dark, rgb(0x2A0B22u), rgb(0xFDE9EEu));
    c = mix(c, pk(dark, rgb(0xB01E63u), rgb(0xF8A9CBu)), pool(q, vec2f(0.62, 0.62), vec2f(0.52, 0.40), 0.5));
    c = mix(c, pk(dark, rgb(0xE2553Fu), rgb(0xFFBFA2u)), 0.94 * pool(q, vec2f(1.14, 0.38), vec2f(0.40, 0.28), 0.6));
    c = mix(c, pk(dark, rgb(0xF2944Au), rgb(0xFFE0A8u)), 0.80 * pool(q, vec2f(1.40, 0.20), vec2f(0.26, 0.18), 0.6));
    c = mix(c, pk(dark, rgb(0x16081Cu), rgb(0xF6D9F0u)), 0.80 * pool(q, vec2f(0.05, 0.10), vec2f(0.46, 0.40), 0.0));
    // The rib is darker at one side and has a thread of light at the other.
    c *= 1.0 - pf(dark, 0.26, 0.085) * ss(0.05, 0.5, f);
    return c + pk(dark, vec3f(0.10, 0.055, 0.07), vec3f(0.05)) * ss(-0.34, -0.5, f);
}

/// The first light: bands that lie on a horizon nobody sees.
fn dawn(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.034);
    let y = p.y + 0.10 * sin(p.x * 1.9 + 0.5) + 0.03 * sin(p.x * 4.7);
    var c = pk(dark, ramp(0x0D1330u, 0x3A2A63u, 0x8A3F62u, y * 1.10), ramp(0xCBDDF8u, 0xE9DDF6u, 0xFBD3D6u, y * 1.10));
    c = mix(c, pk(dark, rgb(0xEE7E52u), rgb(0xFFC49Cu)), 0.94 * exp(-sq((y - 0.70) / 0.13)));
    c = mix(c, pk(dark, rgb(0xFAC477u), rgb(0xFFF0C0u)), 0.86 * exp(-sq((y - 0.735) / 0.045)) * ss(1.5, 0.35, abs(p.x - 0.72) * 1.6));
    return mix(c, pk(dark, rgb(0x1B1638u), rgb(0xF0B9C4u)), ss(0.78, 1.04, y) * 0.92);
}
/// A blue that sinks in itself.
fn cobalt(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.040);
    let q = p + 0.12 * vec2f(sin(p.y * 3.4 + 1.0), sin(p.x * 2.6 + 0.4));
    var c = pk(dark, rgb(0x0A1138u), rgb(0xDCE5FCu));
    c = mix(c, pk(dark, rgb(0x2036A8u), rgb(0xA9BEFAu)), 0.96 * pool(q, vec2f(0.30, 0.24), vec2f(0.66, 0.34), 0.45));
    c = mix(c, pk(dark, rgb(0x4B6CF0u), rgb(0x88A9FBu)), 0.88 * pool(q, vec2f(1.24, 0.70), vec2f(0.50, 0.20), -0.55));
    c = mix(c, pk(dark, rgb(0xA9C3FFu), rgb(0xF6F9FFu)), 0.80 * pool(q, vec2f(1.36, 0.60), vec2f(0.34, 0.055), -0.55));
    return mix(c, pk(dark, rgb(0x050822u), rgb(0xC3D0F6u)), 0.85 * pool(q, vec2f(0.86, 0.98), vec2f(0.52, 0.20), 0.25));
}
/// White light opened by an edge of glass.
fn prism(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.020);
    let d = (p.x - 0.10) * 0.52 + (p.y - 0.78) * 0.86; let wide = 0.055 + 0.17 * saturate(p.x / 1.6);
    let s = d / wide;
    var c = pk(dark, rgb(0x0C0C14u), rgb(0xFBFAF8u));
    let lit = pf(dark, 0.90, 0.86) * ss(-0.10, 0.75, p.x);
    c = mix(c, pk(dark, rgb(0xD8443Cu), rgb(0xFFAFA4u)), lit * exp(-sq((s + 1.25) / 0.62)));
    c = mix(c, pk(dark, rgb(0xF0A040u), rgb(0xFFDD9Cu)), lit * exp(-sq((s + 0.55) / 0.50)));
    c = mix(c, pk(dark, rgb(0x4FB37Cu), rgb(0xBFEBC4u)), lit * exp(-sq((s - 0.10) / 0.48)));
    c = mix(c, pk(dark, rgb(0x3F7FE0u), rgb(0xABD0FCu)), lit * exp(-sq((s - 0.75) / 0.52)));
    c = mix(c, pk(dark, rgb(0x7448C8u), rgb(0xD5BDF8u)), lit * exp(-sq((s - 1.45) / 0.62)));
    return mix(c, pk(dark, rgb(0xF4F0FFu), vec3f(1.0)), 0.55 * pool(p, vec2f(0.02, 0.80), vec2f(0.22, 0.05), -0.54));
}
/// Rings of light one inside another.
fn halo(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.024); let r = length((p - vec2f(0.80, 1.06)) * vec2f(0.94, 1.0));
    var c = pk(dark, ramp(0x0B1022u, 0x171436u, 0x2B1A48u, p.y), ramp(0xEEF1FBu, 0xF6F0FAu, 0xFCEFF2u, p.y));
    c = mix(c, pk(dark, rgb(0x3B3F9Cu), rgb(0xC9D0FAu)), 0.90 * exp(-sq((r - 0.86) / 0.090)));
    c = mix(c, pk(dark, rgb(0x9A3F92u), rgb(0xF0C4EEu)), 0.94 * exp(-sq((r - 0.64) / 0.085)));
    c = mix(c, pk(dark, rgb(0xE8615Au), rgb(0xFFC0B2u)), 0.94 * exp(-sq((r - 0.44) / 0.078)));
    return mix(c, pk(dark, rgb(0xF9B25Cu), rgb(0xFFE6AEu)), 0.95 * ss(0.36, 0.12, r));
}
/// The flesh of the fruit, from the skin to the seeds.
fn papaya(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.036);
    let d = p.x * 0.62 + p.y * 0.95 + 0.13 * sin(p.x * 3.0 - 0.6) - 0.06 * sin(p.y * 6.0 + p.x);
    var c = pk(dark, ramp(0x7E8A2Eu, 0xE59238u, 0xD9502Eu, d * 0.92), ramp(0xE8EFB0u, 0xFFDDA0u, 0xFFB693u, d * 0.92));
    c = mix(c, pk(dark, rgb(0x8E2436u), rgb(0xF997A0u)), ss(0.92, 1.48, d) * 0.92);
    c = mix(c, pk(dark, rgb(0x2C0F1Cu), rgb(0xF3C3CCu)), pool(p, vec2f(1.52, 0.96), vec2f(0.40, 0.22), -0.5) * 0.92);
    return mix(c, pk(dark, rgb(0x18200Fu), rgb(0xF5F8DEu)), pool(p, vec2f(0.0, 0.0), vec2f(0.46, 0.30), -0.4) * 0.86);
}
/// A stone cut and polished: its bands follow one another round a heart nobody sees.
fn jade(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.022);
    let w = vec2f(sin(p.y * 3.1 + 0.7) + 0.5 * sin(p.x * 4.3 + 2.0), sin(p.x * 2.7 + 1.9) + 0.5 * sin(p.y * 5.1));
    let d = length((p - vec2f(1.22, 0.30) + 0.085 * w) * vec2f(0.80, 1.05));
    let band = 0.5 + 0.5 * sin(d * 21.0 + 1.3 * sin(d * 7.0)); let t = saturate(1.06 - d * 0.86);
    var c = pk(dark, ramp(0x05201Bu, 0x0F5B47u, 0x5FB889u, t), ramp(0xA9DAC4u, 0xCDEDD4u, 0xF6FCEAu, t));
    c = mix(c, pk(dark, rgb(0x93D6A4u), rgb(0xFFFFF4u)), 0.36 * band * band * ss(0.0, 0.30, t));
    return mix(c, pk(dark, rgb(0x03120Fu), rgb(0x93CDB6u)), 0.44 * sq(1.0 - band));
}
/// The faces of a cut stone, each one with its own light.
fn amethyst(at: vec2f, dark: bool) -> vec3f {
    let bent = at + 0.045 * vec2f(sin(at.y * 5.0 + 1.0), sin(at.x * 4.0));
    let q = vec2f(bent.x * 2.05 + bent.y * 0.95, bent.y * 2.35 - bent.x * 0.62) + vec2f(3.0); let i = floor(q); let f = q - i;
    let up = f.x + f.y > 1.0; let id = i + pf(up, 0.5, 0.0) * vec2f(1.0, 1.0);
    // How far each point of the face is from its three sides.
    let sides = pk(up, vec3f(1.0 - f.x, 1.0 - f.y, f.x + f.y - 1.0), vec3f(f.x, f.y, 1.0 - f.x - f.y)); let edge = min(sides.x, min(sides.y, sides.z));
    let way = hash(id + vec2f(31.0)) * 6.28; let face = hash(id + vec2f(19.0));
    let t = saturate(0.16 + 0.56 * face + 0.42 * dot(sides.xy - vec2f(0.33), vec2f(cos(way), sin(way))) + 0.24 * pool(at, vec2f(1.10, 0.30), vec2f(0.60, 0.50), 0.3) + grit() * 0.15);
    let c = pk(dark, ramp(0x150A30u, 0x54309Au, 0xC79CF4u, t), ramp(0xC3ABF0u, 0xE0D1FAu, 0xFFFAFFu, t));
    return mix(c, pk(dark, rgb(0xE3C2FFu), vec3f(1.0)), 0.34 * ss(0.022, 0.0, edge + grit() * 0.012));
}
/// Light through slats that lean, warm on one side and cold on the other.
fn lattice(at: vec2f, dark: bool) -> vec3f {
    let lean = at.x + at.y * 0.36; let x = lean * 9.0; let i = floor(x); let f = fract(x);
    let p = rough(vec2f(at.x + 0.05 * (f - 0.5), at.y + 0.045 * (hash(vec2f(i, 3.0)) - 0.5)), 0.022);
    var c = pk(dark, ramp(0x0B1B33u, 0x14506Au, 0x2B9A8Eu, p.y * 0.72 + 0.32 * p.x), ramp(0xD6E6F7u, 0xC8ECEBu, 0xE6F7DCu, p.y * 0.72 + 0.32 * p.x));
    c = mix(c, pk(dark, rgb(0xF2A65Au), rgb(0xFFE0B0u)), 0.92 * pool(p, vec2f(1.26, 0.24), vec2f(0.46, 0.30), 0.35));
    c = mix(c, pk(dark, rgb(0xD9584Eu), rgb(0xFFC2B4u)), 0.62 * pool(p, vec2f(0.86, 0.10), vec2f(0.32, 0.20), 0.35));
    // Each one throws its shade on the next.
    c *= 1.0 - pf(dark, 0.58, 0.13) * ss(0.42, 1.0, f + grit() * 0.10);
    return c + pk(dark, vec3f(0.07, 0.08, 0.08), vec3f(0.03)) * ss(0.12, 0.0, f + grit() * 0.05);
}
/// Light that hangs in folds: it is born at the hem and goes out as it climbs.
fn light_curtain(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.014);
    // No two folds are as wide, and they open on their way down.
    let x = p.x + 0.10 * (p.x - 0.95) * (1.0 - p.y);
    let u = x * 30.0 + 3.4 * sin(x * 3.1 + 0.6) + 1.5 * sin(x * 7.3 + 2.0);
    let fold = 0.5 + 0.5 * sin(u + 0.8 * cos(u)); let broad = 0.5 + 0.5 * sin(x * 5.2 + 0.9);
    let up = 0.90 - 0.30 * sq(x - 0.30) - 0.022 * fold - p.y;
    let reach = mix(0.20, 0.50, broad) * mix(0.72, 1.12, fold);
    let lit = ss(-0.010, 0.012, up) * exp(-sq(max(up, 0.0) / reach) * 0.8);
    var c = pk(dark, ramp(0x0A0A1Eu, 0x0D0F2Cu, 0x080D20u, p.y), ramp(0xF0EFFCu, 0xF5F5FDu, 0xFBFAF6u, p.y));
    let tint = pk(dark, ramp(0xE6EE8Cu, 0x35B2B4u, 0x4B3FC4u, up * 1.30 + 0.06), ramp(0xF7F1A4u, 0xA2E4E6u, 0xC0BAFAu, up * 1.30 + 0.06));
    c = mix(c, tint, lit * mix(0.30, 1.0, fold));
    // What falls on the floor under it.
    let fallen = ss(0.010, -0.016, up) * exp(min(up, 0.0) / 0.055);
    return mix(c, pk(dark, rgb(0x4C9A86u), rgb(0xE2F2BCu)), fallen * mix(0.26, 0.62, fold));
}
/// The colours of a film as thin as a soap bubble, one after another and back to the first.
fn film(at: f32, dark: bool) -> vec3f {
    let t = fract(at) * 5.0; let k = ss(0.0, 1.0, fract(t));
    if (t < 1.0) { return mix(pk(dark, rgb(0x1F6E96u), rgb(0xA9D8F6u)), pk(dark, rgb(0x5A4BB4u), rgb(0xCBC2FAu)), k); }
    if (t < 2.0) { return mix(pk(dark, rgb(0x5A4BB4u), rgb(0xCBC2FAu)), pk(dark, rgb(0xC0558Eu), rgb(0xFAC0DAu)), k); }
    if (t < 3.0) { return mix(pk(dark, rgb(0xC0558Eu), rgb(0xFAC0DAu)), pk(dark, rgb(0xE0A468u), rgb(0xFDE2B4u)), k); }
    if (t < 4.0) { return mix(pk(dark, rgb(0xE0A468u), rgb(0xFDE2B4u)), pk(dark, rgb(0x5DB39Au), rgb(0xBDEEDBu)), k); }
    return mix(pk(dark, rgb(0x5DB39Au), rgb(0xBDEEDBu)), pk(dark, rgb(0x1F6E96u), rgb(0xA9D8F6u)), k);
}
/// Only the slopes of the film shine; where it lies flat one sees through it.
fn iridescence(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.018);
    let q = p + 0.15 * vec2f(sin(p.y * 3.3 + 0.9), sin(p.x * 2.7 + 2.1)) + 0.05 * vec2f(sin(p.y * 6.7 + p.x * 2.0), sin(p.x * 5.9 - p.y));
    let s = (q.x * 0.86 + q.y * 1.02 + 0.16 * sin(q.x * 3.2 - q.y * 2.4)) * 5.6; let wave = sin(s + 0.4);
    let hue1 = film(0.30 * wave + 0.34 * q.x - 0.26 * q.y + 0.10, dark);
    // One side of each fold looks at the light and the other away from it.
    let lit = 0.5 + 0.5 * sin(s + 1.7); let glint = pow(lit, 22.0);
    var c = mix(pk(dark, rgb(0x0C0B15u), rgb(0xFCFBFDu)), hue1, pf(dark, 0.10 + 0.90 * pow(lit, 1.8), 0.18 + 0.82 * lit));
    return mix(c, pk(dark, rgb(0xF0E8FFu), vec3f(1.0)), pf(dark, 0.42, 0.85) * glint);
}
/// Rods of clear glass leaning before a light. What is seen through two of them is bent twice.
fn blown_glass(at: vec2f, dark: bool) -> vec3f {
    let way = vec2f(0.53, -0.848); let side = vec2f(0.848, 0.53);
    let g = grit(); var p = at; var rim = 0.0; var shade = 0.0;
    for (var k = 0; k < 4; k++) {
        let n = f32(k);
        let mid = vec2f(0.52 + 0.30 * n, 0.74 - 0.13 * n + 0.17 * f32(k & 1)); let r = 0.185 - 0.012 * n; let long = 0.27 + 0.05 * f32((k * 3) % 4);
        let d = at - mid; let along = dot(d, way); let across = dot(d, side);
        let near = vec2f(across, along - clamp(along, -long, long)); let deep = length(near) / r;
        if (deep < 1.0) {
            // The glass is flat in the middle and turns fast at its edge.
            let bend = pow(deep, 5.0); let out = (side * near.x + way * near.y) / max(length(near), 0.001);
            p -= out * bend * 0.46;
            rim += ss(0.90, 1.0, deep) * saturate(0.20 + 0.80 * dot(out, vec2f(-0.50, -0.866)));
            shade += ss(0.55, 1.0, deep) * saturate(dot(out, vec2f(0.50, 0.866)));
        } else { shade += 0.55 * exp(-(deep - 1.0) * r / 0.045) * saturate(dot(near, vec2f(0.6, 0.8)) / r); }
    }
    p += vec2f(g, hash(pixel + vec2f(13.7)) - 0.5) * 0.030;
    var c = pk(dark, ramp(0x10131Eu, 0x15202Eu, 0x0E1A22u, p.y), ramp(0xF3F5F8u, 0xEDF2F6u, 0xF7F4F1u, p.y));
    c = mix(c, pk(dark, rgb(0x3D78C8u), rgb(0xACD0FAu)), 0.92 * pool(p, vec2f(0.62, 0.86), vec2f(0.44, 0.30), -0.6));
    c = mix(c, pk(dark, rgb(0xE88C7Au), rgb(0xFFC9BCu)), 0.90 * pool(p, vec2f(1.04, 0.46), vec2f(0.34, 0.24), -0.5));
    c = mix(c, pk(dark, rgb(0xF2D9A0u), rgb(0xFFEFC2u)), 0.86 * pool(p, vec2f(1.38, 0.18), vec2f(0.28, 0.20), -0.5));
    c *= 1.0 - pf(dark, 0.44, 0.10) * saturate(shade);
    return mix(c, pk(dark, rgb(0xDCEBFFu), vec3f(1.0)), pf(dark, 0.50, 0.90) * saturate(rim));
}
/// Copper that the rain has turned: currents of green stone over the metal, with a bright vein where they meet.
fn verdigris(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.010);
    let w = vec2f(fbm(p * vec2f(1.5, 2.1) + vec2f(3.1), 4), fbm(p * vec2f(1.7, 1.9) + vec2f(8.7), 4)) - vec2f(0.47);
    let along = p.x * 0.94 + p.y * 0.34; let across = p.y * 0.94 - p.x * 0.34 + 0.62 * w.x;
    let run = fbm(vec2f(along * 0.9 + w.y, across * 4.4) + vec2f(5.3, 2.0), 4);
    // The layers in which both were laid down.
    let layer = 0.5 + 0.5 * sin(across * 62.0 + run * 30.0 + 6.0 * w.y);
    let t = run + 0.09 * (p.x - 0.8) - 0.50; let deep = abs(t);
    let sheen = pk(dark, ramp(0xE8A06Cu, 0xA8532Eu, 0x3A1812u, deep * 4.6), ramp(0xFFE9D6u, 0xFBD3B8u, 0xF3BFA2u, deep * 4.6));
    let stone = pk(dark, ramp(0x4FB3A2u, 0x17605Au, 0x06201Fu, deep * 4.6), ramp(0xDDF6EDu, 0xB2E3D8u, 0x90CEC5u, deep * 4.6));
    var c = mix(stone, sheen, ss(-0.010, 0.010, t));
    c *= 1.0 - pf(dark, 0.20, 0.045) * layer * ss(0.01, 0.06, deep);
    return mix(c, pk(dark, rgb(0xFBE3B4u), rgb(0xFFFDF4u)), pf(dark, 0.80, 0.95) * exp(-sq((t - 0.004) / 0.010)));
}
/// A fan of light, half open: every blade takes the light on one side and gives its shade to the next.
fn fan_blades(at: vec2f, dark: bool) -> vec3f {
    let d = at - vec2f(1.50, 1.22); let r = length(d) + grit() * 0.030; let turn = atan2(-d.y, -d.x);
    // The blades are wider where the fan is more open.
    let x = turn * 6.2 + 0.9 * sin(turn * 1.7 + 0.4) + 0.35; let i = floor(x); let f = saturate(fract(x) + grit() * 0.045);
    let own = hash(vec2f(i, 41.0)); let t = r / mix(1.16, 1.52, own) + 0.16 * (f - 0.5);
    let ground = pk(dark, rgb(0x0E1410u), rgb(0xFAFBF1u));
    var c = pk(dark, ramp(0xEEF0A0u, 0x9CBC3Cu, 0x2A6440u, t * 1.06 - 0.10), ramp(0xFFF7BCu, 0xF2F0A0u, 0xBFE4B4u, t * 1.06 - 0.10));
    c *= 1.0 - pf(dark, 0.74, 0.17) * pow(f, 1.6);
    c = mix(c, pk(dark, rgb(0xFFF9CCu), vec3f(1.0)), pf(dark, 0.26, 0.70) * ss(0.10, 0.0, f));
    return mix(c, ground, ss(0.52, 1.06, t));
}
/// Drops of liquid metal that reach for each other, and in them the sky of a room nobody sees.
fn mercury(at: vec2f, dark: bool) -> vec3f {
    let p = rough(at, 0.007);
    var drops = array<vec3f, 4>(vec3f(1.36, 0.27, 0.315), vec3f(0.90, 0.735, 0.185), vec3f(0.50, 0.50, 0.062), vec3f(1.33, 0.885, 0.080));
    var f = 0.0; var slope = vec2f(0.0); var size = 0.0;
    for (var k = 0; k < 4; k++) {
        let d = p - drops[k].xy; let far = max(dot(d, d), 0.00001); let w = sq(drops[k].z) / far;
        f += w; slope += 2.0 * w * d / far; size += w * drops[k].z;
    }
    // Of a single drop this is the normal of a ball; between two, the neck that joins them.
    var n = slope / sq(f) * (size / f) * 0.5; let steep = length(n); n = n / max(steep, 1.0);
    let z = sqrt(max(1.0 - dot(n, n), 0.0)); let look_up = -2.0 * z * n.y + 0.10 * sin(n.x * 5.0 + 0.8);
    var sheen = pk(dark, ramp(0x0B0E16u, 0x333C50u, 0xA9B6CEu, 0.62 + 0.62 * look_up), ramp(0xA9B4C8u, 0xD5DCE8u, 0xF6F8FBu, 0.62 + 0.62 * look_up));
    sheen = mix(sheen, pk(dark, rgb(0xE3E8F4u), vec3f(1.0)), pf(dark, 0.80, 0.90) * exp(-sq((look_up + 0.16) / 0.10)));
    sheen = mix(sheen, pk(dark, rgb(0x0A0C13u), rgb(0xA3AEC2u)), 0.86 * exp(-sq((look_up + 0.50) / 0.20)));
    sheen = mix(sheen, pk(dark, rgb(0xC98F74u), rgb(0xF6D3C2u)), 0.55 * ss(-0.72, -1.0, look_up));
    sheen = mix(sheen, vec3f(1.0), pf(dark, 0.86, 1.0) * exp(-dot((n - vec2f(-0.34, -0.50)) / vec2f(0.17, 0.10), (n - vec2f(-0.34, -0.50)) / vec2f(0.17, 0.10))));
    // The edge looks at the walls, which are darker.
    sheen *= 1.0 - pf(dark, 0.42, 0.15) * ss(0.42, 0.0, z);
    var c = pk(dark, ramp(0x141822u, 0x1B202Cu, 0x10131Bu, p.y), ramp(0xF7F8FAu, 0xEEF0F4u, 0xF8F6F4u, p.y));
    // The shade they leave on the table, a little lower than they are.
    var shade = 0.0;
    for (var k = 0; k < 4; k++) { shade = max(shade, ss(1.55, 0.70, length(at - drops[k].xy - vec2f(0.10, 0.26) * drops[k].z) / drops[k].z)); }
    c *= 1.0 - pf(dark, 0.60, 0.16) * shade;
    return mix(c, sheen, ss(0.97, 1.03, f));
}

/// One gradient, which never moves.
fn gradient(kind: u32, p: vec2f, dark: bool) -> vec3f {
    switch kind {
        case 25u: { return fluid(p, dark); }
        case 26u: { return sunset(p, dark); }
        case 27u: { return ember(p, dark); }
        case 28u: { return lagoon(p, dark); }
        case 29u: { return eclipse(p, dark); }
        case 30u: { return nacre(p, dark); }
        case 31u: { return bougainvillea(p, dark); }
        case 32u: { return dawn(p, dark); }
        case 33u: { return cobalt(p, dark); }
        case 34u: { return prism(p, dark); }
        case 35u: { return halo(p, dark); }
        case 36u: { return papaya(p, dark); }
        case 37u: { return jade(p, dark); }
        case 38u: { return amethyst(p, dark); }
        case 40u: { return light_curtain(p, dark); }
        case 41u: { return iridescence(p, dark); }
        case 42u: { return blown_glass(p, dark); }
        case 43u: { return verdigris(p, dark); }
        case 44u: { return fan_blades(p, dark); }
        case 45u: { return mercury(p, dark); }
        default: { return lattice(p, dark); }
    }
}

// MARK: What the scenes share

/// A sky in three colours that give way to each other grain by grain. `fast` is how soon it gets to the last one.
fn sky(at: vec2f, dark: bool, night: vec3u, day: vec3u, fast: f32) -> vec3f {
    let y = rough(at, 0.032).y * fast;
    return pk(dark, ramp(night.x, night.y, night.z, y), ramp(day.x, day.y, day.z, y));
}
/// From one colour to another, broken by the grain where they meet.
fn melt(a: vec3f, b: vec3f, t: f32) -> vec3f { return mix(a, b, ss(0.0, 1.0, t + grit() * 0.24)); }
/// A sun or a moon and the air it lights.
fn disc(c: vec3f, p: vec2f, at: vec2f, r: f32, tint: vec3f, air: f32, px: f32) -> vec3f {
    let d = length(p - at);
    let lit = mix(c, tint, air * exp(-d / (r * 2.6)) * (1.0 + 0.5 * grit()));
    return mix(lit, tint, ss(px, -px, d - r) * 0.92);
}
/// Clouds of ink: only grain at their edge.
fn cloud(p: vec2f, wide: vec2f, seed: f32, few: f32) -> f32 { return ss(few, few + 0.26, fbm(p * wide + vec2f(seed), 4) + grit() * 0.07); }
/// A few birds that cross far away. They beat their wings, and rest them.
fn birds(p: vec2f, t: f32, seed: f32, high: f32, px: f32) -> f32 {
    var ink = 0.0;
    let lead = fract(t * 0.011 + seed) * 2.2 - 0.3;
    if (abs(p.y - high) > 0.12 || abs(p.x - lead) > 0.24) { return 0.0; }
    for (var k = 0; k < 6; k++) {
        let n = f32(k); let h = hash(vec2f(n, seed + 3.0));
        let at = vec2f(lead - 0.030 * n - 0.012 * h, high + 0.024 * (n - 2.0) * (h - 0.35) + 0.008 * sin(t * 0.5 + n));
        let d = p - at; let wing = 0.0105 + 0.004 * h; let x = abs(d.x) / wing;
        if (x > 1.0) { continue; }
        let beat = sin(t * (3.4 + h) + n * 1.7) * ss(-0.4, 0.4, sin(t * 0.4 + n));
        ink = max(ink, ss(px * 1.4 + 0.0012, 0.0, abs(d.y + (0.10 + 0.55 * beat) * wing * x * (1.4 - x))) * (1.0 - 0.5 * x));
    }
    return ink;
}
