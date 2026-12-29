// What stands behind the window. Each scene is drawn in two sheets, what is far (opaque) and what is near (with holes), and over
// them goes what is alive in it. A gradient is only the far one, and never moves.

struct Look {
    size: vec2f,   // pixels of the sheet
    kind: u32,     // the order of the places
    dark: u32,
    front: u32,    // 0 what is far, 1 what is near
    time: f32,     // seconds, for what moves
    crop: vec2f,   // how much of the picture the window shows
    straight: u32, // 1 when whoever shows it wants the colour not multiplied by its light
    shift: f32,    // horizontal offset of the cropped frame, in sheet widths
    calm: u32,     // 0 gallery, 1 mobile paper, 2 window of the computer, 3 its wallpaper (both leave the paper grain to whoever shows them)
    haze: u32,     // the colour of its air, what its whites and its blacks lean to
};
@group(0) @binding(0) var<uniform> look: Look;
@group(0) @binding(1) var smoothly: sampler;

struct Spot { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn scene_vertex(@builtin(vertex_index) v: u32) -> Spot {
    let p = vec2f(f32((v << 1u) & 2u), f32(v & 2u));
    var out: Spot;
    out.pos = vec4f(p * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2f(p.x, 1.0 - p.y);
    return out;
}

// MARK: Tools

// Metal reverses an edge given the other way round; WGSL does not promise it, so the sum is written here.
fn ss(a: f32, b: f32, x: f32) -> f32 { let t = clamp((x - a) / (b - a), 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }
fn sq(x: f32) -> f32 { return x * x; }
// «d ? a : b» of the original, in the same order.
fn pk(d: bool, a: vec3f, b: vec3f) -> vec3f { return select(b, a, d); }
fn pf(d: bool, a: f32, b: f32) -> f32 { return select(b, a, d); }

fn hash(p: vec2f) -> f32 {
    var q = fract(vec3f(p.x, p.y, p.x) * 0.1031);
    q += vec3f(dot(q, q.yzx + vec3f(33.33)));
    return fract((q.x + q.y) * q.z);
}
fn noise(p: vec2f) -> f32 {
    let i = floor(p); let f = fract(p); let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x), mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x), u.y);
}
fn fbm(at: vec2f, octaves: i32) -> f32 {
    var p = at; var sum = 0.0; var part = 0.5;
    for (var i = 0; i < octaves; i++) { sum += noise(p) * part; p = mat2x2f(1.6, 1.2, -1.2, 1.6) * p + vec2f(7.3); part *= 0.5; }
    return sum;
}
fn rgb(c: u32) -> vec3f { return vec3f(f32((c >> 16u) & 255u), f32((c >> 8u) & 255u), f32(c & 255u)) / 255.0; }
/// A stop of colour at 0, 0.5 and 1.
fn ramp(a: u32, b: u32, c: u32, t: f32) -> vec3f { if (t < 0.5) { return mix(rgb(a), rgb(b), ss(0.0, 0.5, t)); } return mix(rgb(b), rgb(c), ss(0.5, 1.0, t)); }
/// The line of some mountains: the bigger `rough`, the more broken.
fn ridge(x: f32, seed: f32, wide: f32, rough: f32) -> f32 {
    let p = vec2f(x * wide, seed * 17.7);
    return noise(p) * 0.62 + noise(p * vec2f(2.3, 1.0) + vec2f(3.1)) * 0.26 + (noise(p * vec2f(6.1, 1.0) + vec2f(9.4)) * 0.09 + noise(p * vec2f(15.0, 1.0) + vec2f(1.7)) * 0.035 + noise(p * vec2f(39.0, 1.0) + vec2f(5.2)) * 0.012) * rough;
}
/// Over a sheet with holes: the colour comes already multiplied.
fn lay(under: ptr<function, vec4f>, colour: vec3f, a: f32) { let u = *under; *under = vec4f(colour * a + u.rgb * (1.0 - a), a + u.a * (1.0 - a)); }
fn stars(p: vec2f, cells: f32, few: f32) -> f32 {
    let q = p * cells; let i = floor(q); let f = fract(q) - 0.5;
    let h = hash(i + vec2f(3.7));
    if (h < few) { return 0.0; }
    let o = (vec2f(hash(i + vec2f(11.0)), hash(i + vec2f(23.0))) - 0.5) * 0.7;
    let size = mix(0.035, 0.085, hash(i + vec2f(41.0)));
    return ss(size, 0.0, length(f - o)) * mix(0.35, 1.0, hash(i + vec2f(57.0)));
}
/// Pines along a ridge: how much the tree at `x` rises over it.
fn pines(x: f32, tight: f32, seed: f32) -> f32 {
    var best = 0.0;
    for (var k = -2; k <= 2; k++) {
        let i = floor(x * tight) + f32(k); let c = (i + 0.5 + (hash(vec2f(i, seed)) - 0.5) * 0.9) / tight;
        let tall = mix(0.25, 1.0, pow(hash(vec2f(i, seed + 4.0)), 1.4)); let d = abs(x - c) * tight;
        // Slim, with the branches wider towards the foot.
        let wide = 0.20 + 0.34 * tall; var body = tall * (1.0 - pow(d / wide, 0.82));
        body -= 0.11 * tall * (0.5 + 0.5 * sin(body * 46.0 + hash(vec2f(i, seed + 9.0)) * 6.0)) * ss(0.0, 0.16, d);
        best = max(best, body);
    }
    return max(0.0, best);
}
