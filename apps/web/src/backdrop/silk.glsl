precision highp float;
uniform vec2 size;
uniform float time, speck;
uniform int cut;
uniform bool dark;

const vec3 deep = vec3(43., 15., 69.) / 255.;
const vec3 mid = vec3(173., 49., 102.) / 255.;
const vec3 light = vec3(255., 138., 74.) / 255.;
const vec3 glow = vec3(255., 214., 145.) / 255.;

// One fold of the card, from the thread into the hollow and back to the edge.
// Both sides meet at .82 so the repeat has no seam.
float fold(float x, float soft) {
  float s = fract(x);
  float cloth = mix(.1, .3, s) + .5 * smoothstep(.46 - soft, .46 + soft, s);
  float crease = (s - .8) * 34.;
  cloth *= 1. - .62 / (1. + crease * crease);
  float back = 1. - s;
  cloth = mix(cloth, .42, 1. - smoothstep(0., .16, back));
  return cloth + .4 * exp(-back * 26.) + .72 * exp(-s * 48.);
}

vec3 dye(float v) {
  vec3 c = mix(vec3(0.), deep, smoothstep(0., .16, v));
  c = mix(c, mid, smoothstep(.12, .46, v));
  c = mix(c, light, smoothstep(.42, .86, v));
  return mix(c, glow, smoothstep(.84, 1.2, v));
}

vec3 card(vec2 uv, float t) {
  vec2 q = vec2(uv.x * size.x / size.y, uv.y) * 1.15;
  q += .30 * vec2(sin(q.y * 2.6 + t), cos(q.x * 2.2 - t * .8));
  q += .13 * vec2(sin(q.y * 4.1 - t * 1.3 + 1.7), cos(q.x * 3.3 + t + .6));
  float soft = mix(.03, .3, .5 + .5 * sin(q.y * 3.2 + t * .7));
  float cloth = fold(q.x * 1.05 + q.y * .3 - t * .1, soft);
  float lit = 1. - smoothstep(.08, .68, uv.y - uv.x * .16 + .07 * sin(q.x * 3. + t));
  float v = cloth * lit * mix(.8, 1.1, uv.x);
  v += .6 * (1. - smoothstep(0., .3, uv.y)) * smoothstep(.05, .95, uv.x);
  vec2 label = size.x > .85 * size.y ? vec2(.44, .18) : vec2(.3, .15);
  float words = 1. - smoothstep(.8, 1.55, length((uv - label) / vec2(.62, .2)));
  v = mix(v, .47 * (1. - exp(-v * v * 3.2 - v * .5)), words);
  return dye(v);
}

// Turn the folds across the opening. Their crest dips behind the demo so the
// middle stays quiet even at the brightest point of the cycle.
vec3 opening(vec2 uv, float t) {
  float x = uv.x, y = 1. - uv.y;
  float narrow = 1. - smoothstep(.4, 1.05, size.x / size.y);
  float middle = .48 + .07 * sin(t * .54);
  float d = x - middle;
  float rim = smoothstep(.08, .54, abs(d));
  float crest = .53 + narrow * .055 - .36 * rim + .07 * sin(6.3*x + t) + .04 * cos(9.*x - t*.8);
  float z = y - crest + .034 * sin(y * 10. + x * 4. - t);
  float s = z * (2.5 + .5 * sin(t + x*6.)) + .08 * sin(12.*x + z*5. - t*.7);
  float softness = .13 + .11 * sin(x*7. + t*.8);
  float cloth = fold(s, softness) * .76 + .24 * fold(s*1.72 + .08, .24);
  float lit = smoothstep(-.22, .1, z);
  float thread = exp(-abs(s)*14.) * .48;
  float v = (.12 + .9 * cloth) * lit + thread;
  float violet = (1. - smoothstep(.05, .64, x)) * (1. - smoothstep(.32, .9, v)) * .84;
  vec3 color = mix(dye(v), vec3(.44, .27, .85) * (.25 + cloth), violet);
  vec3 base = dark ? vec3(.034,.026,.046) : vec3(1.,.986,.977);
  if (!dark) color = mix(vec3(.94,.79,.97), color, .38 + .42 * lit);
  float show = smoothstep(-.34, -.012, z) * (.64 + .36 * rim);
  if (cut == 2) show *= smoothstep(.24, .94, x);
  return mix(base, color, show);
}

#include <shapes>

void main() {
  vec2 uv = gl_FragCoord.xy / size;
  vec3 c = cut == 0 ? card(uv, time*.2) : cut <= 2 ? opening(uv, time*.2) : shapes(uv, time*.2);
  vec2 g = floor(gl_FragCoord.xy / speck);
  float n = fract(sin(dot(g, vec2(12.9898, 78.233))) * 43758.5453)
          + fract(sin(dot(g, vec2(39.346, 11.135))) * 24634.6345) - 1.;
  float energy = max(c.r, c.b);
  if (!dark && cut != 0 && cut != 5) energy = 1. - min(c.r, c.b);
  gl_FragColor = vec4(c + n * (.012 + (cut > 2 ? .095 : .078) * smoothstep(.1, .8, energy)), 1.);
}
