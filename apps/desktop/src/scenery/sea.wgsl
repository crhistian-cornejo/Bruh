// The sea at dusk behind the welcome: waves with sharp crests, the sky they mirror, his colours on the water under him and the rings
// that open from the pointer. Lengths are points of the window, from its top left, with y going down.
struct Sea {
    size: vec4f,    // width and height in points, pixels in a point, seconds
    view: vec4f,    // height of the horizon, how much it is seen from above, for words, wind, marks of the pointer in use
    him: vec4f,     // the middle of his reflection, half his width, how much of it there is
    dye: array<vec4f,7>,
    marks: array<vec4f,24>, // where the pointer touched the water (x, z), its age, how wide it began
};
@group(0) @binding(0) var<uniform> s: Sea;

const LENS = 520.;     // points
const SUN = vec3f(0., .045, -.999);

struct Raster { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn sea_vertex(@builtin(vertex_index) i: u32) -> Raster {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Raster(vec4f(uv * vec2f(2., -2.) + vec2f(-1., 1.), 0., 1.), uv);
}

fn ss(a: f32, b: f32, x: f32) -> f32 { let t = saturate((x - a) / (b - a)); return t * t * (3. - 2. * t); }
fn rot(p: vec2f, a: f32) -> vec2f { let c = cos(a); let n = sin(a); return vec2f(c * p.x - n * p.y, n * p.x + c * p.y); }
// Whole numbers, or the grain falls in columns on some cards.
fn hash(p: vec2f) -> f32 {
    var h = bitcast<u32>(i32(floor(p.x))) * 1597334677u ^ bitcast<u32>(i32(floor(p.y))) * 3812015801u;
    h = (h ^ (h >> 15u)) * 2246822519u; h = h ^ (h >> 13u);
    return f32(h >> 8u) / 16777216.;
}
fn noise(p: vec2f) -> f32 {
    let i = floor(p); let f = fract(p); let u = f * f * (3. - 2. * f);
    return mix(mix(hash(i), hash(i + vec2f(1., 0.)), u.x), mix(hash(i + vec2f(0., 1.)), hash(i + 1.), u.x), u.y);
}
fn fbm(q: vec2f) -> f32 { var p = q; var v = 0.; var a = .5; for (var i = 0; i < 4; i++) { v += a * noise(p); p = rot(p, .5) * 2.07 + 11.3; a *= .5; } return v; }

fn sky(d: vec3f) -> vec3f {
    let h = max(d.y, 0.);
    var c = mix(vec3f(1.10, .50, .30), vec3f(.80, .24, .34), ss(0., .12, h));
    c = mix(c, vec3f(.27, .13, .42), ss(.06, .34, h));
    c = mix(c, vec3f(.035, .040, .15), ss(.22, .80, h));
    let far = dot(d, SUN);
    c += vec3f(1.2, .55, .26) * pow(saturate(far), 26.) * .75 + vec3f(1.4, .85, .5) * pow(saturate(far), 300.) * .8;
    // Long thin clouds, lit from below.
    let q = vec2f(d.x / (h + .16), 1. / (h + .16));
    let cloud = ss(.50, .82, fbm(q * vec2f(.55, 1.7) + vec2f(s.size.w * .008, 3.)));
    return mix(c, mix(vec3f(1.25, .46, .36), vec3f(.20, .10, .30), ss(.03, .36, h)), cloud * .62 * ss(.0, .07, h));
}
/// The swell at a place: its slope in x and z, and its height. Waves with sharp crests and wide troughs, each across the others.
fn swell(at: vec2f, count: i32) -> vec3f {
    var p = at; var out = vec3f(0.); var k = .62; var a = .30; var way = .35;
    let t = s.size.w * (.75 + .5 * s.view.z);
    for (var i = 0; i < count; i++) {
        let d = vec2f(sin(way), cos(way));
        let turn = dot(p, d) * k + t * sqrt(k) * 1.35 + f32(i) * 1.7;
        let e = a * exp(sin(turn) - 1.);
        let slope = e * cos(turn);
        out += vec3f(d * slope * k, e);
        // The small ones gather on the faces of the big ones.
        p -= d * slope * .34;
        way += 2.399963; k *= 1.31; a *= .735;
    }
    return out;
}
/// Rings that open from where the pointer went.
fn rings(p: vec2f) -> vec3f {
    var out = vec3f(0.);
    for (var i = 0; i < i32(s.view.w); i++) {
        let m = s.marks[i];
        let v = p - m.xy; let r = max(length(v), .0001);
        let w = m.w; let front = w * (.5 + m.z * 4.2);
        let x = (r - front) / w;
        if (abs(x) > 3.4) { continue; }
        let power = w * mix(.13, .055, s.view.y) * exp(-m.z * 1.55) * ss(0., .10, m.z + .03);
        let e = exp(-x * x * .55);
        let h = cos(x * 3.1) * e;
        let slope = (-3.1 * sin(x * 3.1) - 1.1 * x * cos(x * 3.1)) * e / w;
        out += vec3f(v / r * slope, h) * power;
    }
    return out;
}
/// What is seen at a point of the window.
fn scene(at: vec2f) -> vec3f {
    let across = (at.x - s.size.x * .5) / LENS; let up = (s.view.x - at.y) / LENS;
    let ray = normalize(vec3f(across, up, -1.));
    if (up > -.0008) { return sky(ray); }
    // To the water, then a few looks to find the wave that is really in front.
    let eye = mix(1.55, 2.7, s.view.y);
    var t = eye / -ray.y; var w = vec3f(0.); var p = vec2f(0.);
    let calm = 1. / (1. + t * .018);
    t *= .93;
    for (var i = 0; i < 7; i++) {
        p = ray.xz * t;
        w = swell(p, 6);
        t += clamp((eye + ray.y * t - (w.z - .42) * calm * .55) / -ray.y, -t * .2, t * .2) * .6;
    }
    p = ray.xz * t;
    // Far away there are more waves than pixels: what is left of them is their roughness.
    let fine = i32(clamp(17. - log2(1. + t) * 2.1, 5., 14.));
    w = swell(p, fine);
    let touch = rings(p);
    let level = 1. / (1. + t * .050);
    let slope = w.xy * .92 * level + touch.xy;
    let n = normalize(vec3f(-slope.x, 1., -slope.y));
    let facing = saturate(dot(n, -ray));
    let fresnel = .025 + .975 * pow(1. - facing, 5.);
    var back = reflect(ray, n); back.y = abs(back.y) + .004;
    var mirror = sky(normalize(back));
    // Him upside down, broken by the waves: the colour of his head where the wave sends the eye.
    if (s.him.w > .001) {
        let shift = vec2f(slope.x * 62., slope.y * 90.) * (.35 + max(at.y - s.him.y, 0.) * .010);
        let q = (at + shift - s.him.xy) / vec2f(s.him.z * .80, s.him.z * 1.15);
        let there = (1. - ss(.72, 1.08, length(q))) * s.him.w;
        let flow = saturate(.5 - q.y * .5) * 4.;
        let i = i32(min(flow, 3.));
        var c = mix(mix(s.dye[i].rgb, s.dye[i + 1].rgb, saturate(flow - f32(i))), s.dye[5].rgb, .55 * ss(.1, 1., q.y));
        mirror = mix(mirror, pow(c, vec3f(2.2)) * 1.15, there * .85);
    }
    // Under the surface: ink, and a little light through the tops of the waves.
    let deep = mix(vec3f(.012, .016, .060), vec3f(.050, .030, .105), saturate(1. - t * .03));
    let through = vec3f(.42, .17, .34) * pow(saturate(w.z * 1.05 - .22), 2.) * .55;
    var c = mix(deep + through, mirror, saturate(fresnel * 1.12));
    // Sparks of the sun, small and only where a wave is just right.
    let half_way = normalize(SUN - ray);
    c += vec3f(1.6, .85, .50) * pow(saturate(dot(n, half_way)), 420.) * 1.5 * level;
    // The rings carry a little of his light.
    c += mix(s.dye[2].rgb, s.dye[5].rgb, .5) * pow(saturate(touch.z * 16.), 2.) * .16;
    // The air between.
    return mix(c, vec3f(.92, .40, .32), (1. - exp(-t * .0075)) * .62);
}
/// From light to a screen, with the bright ends rolled off.
fn film(c: vec3f) -> vec3f { let x = c * .80; return pow(saturate((x * (2.51 * x + .03)) / (x * (2.43 * x + .59) + .14)), vec3f(1. / 2.2)); }


@fragment fn sea_fragment(in: Raster) -> @location(0) vec4f {
    let at = in.uv * s.size.xy; let v = in.uv;
    var c = scene(at);
    // Words are read over the water: calmer and darker there.
    c *= 1. - mix(.45 * ss(.45, .95, v.y), .42, s.view.y);
    let line = (v - vec2f(.5, .53)) * vec2f(1.35, 4.6);
    c *= 1. - .46 * (1. - s.view.y) * exp(-dot(line, line));
    c *= 1. - .42 * ss(.35, .85, length((v - vec2f(.5, .42)) * vec2f(1., 1.1)));
    return vec4f(saturate(film(c) + (hash(at * s.size.z + fract(s.size.w) * 91.) - .5) * .014), 1.);
}
