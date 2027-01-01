// The end of the page and the opening of the inner ones. Where the hero is a cloth that folds, these are plain shapes seen out of focus:
// each has one lit edge and loses the rest in sand. The sand keeps still and only the shapes move, slowly. Lengths are thousands of CSS pixels, so a shape
// is as large on a phone as on a wide screen.
uniform float pixel;
uniform vec4 focus; // Where the chosen face is, its reach, and how much it is lit
uniform vec3 tint;

float sand(float seed) {
  vec2 g = floor(gl_FragCoord.xy / speck) + seed;
  return fract(sin(dot(g, vec2(41.317, 289.133))) * 15731.743) - .5;
}

// A lit body. `d` is how far its edge is and `face`, from 0 to 1, how much that side looks at the light.
float body(float d, float face, float soft, float deepness) {
  float blur = mix(soft, .005, face * face);
  d += sand(3.) * blur * 1.5;
  float inside = 1. - smoothstep(-blur, blur, d);
  float rim = exp(min(d, 0.) / deepness) * face * face;
  float air = exp(-max(d, 0.) * 13.) * face * face * face * .2;
  return mix(air, rim, inside);
}

float orb(vec2 p, vec2 at, float radius, vec2 sun, float soft) {
  vec2 v = p - at;
  float far = length(v);
  return body(far - radius, .5 + .5 * dot(v / max(far, .001), sun), soft, radius * .42);
}

// By night the light goes through the fur of Bruh; by day it is a stain on paper.
vec3 stain(float v, vec3 ground, bool night) {
  if (night) {
    vec3 c = mix(ground, vec3(.20, .085, .36), smoothstep(0., .2, v));
    c = mix(c, vec3(.66, .19, .47), smoothstep(.14, .46, v));
    c = mix(c, light, smoothstep(.42, .84, v));
    return mix(c, glow, smoothstep(.8, 1.15, v));
  }
  vec3 c = mix(ground, vec3(.855, .79, .985), smoothstep(0., .22, v));
  c = mix(c, vec3(.965, .64, .765), smoothstep(.18, .5, v));
  c = mix(c, vec3(1., .735, .52), smoothstep(.46, .84, v));
  return mix(c, vec3(1., .93, .78), smoothstep(.84, 1.15, v));
}

vec3 shapes(vec2 uv, float t) {
  vec2 room = size / pixel / 1000.;
  vec2 p = vec2(uv.x, 1. - uv.y) * room;
  bool narrow = room.x < .76;
  bool night = dark;
  vec3 ground = night ? vec3(.043, .031, .066) : vec3(.992, .966, .95);

  if (cut == 6) {
    // The light inside the letters of the end: three discs, one over the other, that never leave a letter in the dark
    float tall = room.y;
    float one = orb(p, vec2(room.x * (.16 + .05 * sin(t * .9)), tall * 1.12), tall * 1.02, normalize(vec2(.55 + .2 * sin(t), -.8)), .15);
    float two = orb(p, vec2(room.x * (.55 + .06 * sin(t * .7 + 2.)), tall * 1.25), tall * 1.12, normalize(vec2(-.3 + .3 * sin(t * .8), -.95)), .17);
    float three = orb(p, vec2(room.x * (.93 + .04 * sin(t * .8 + 4.)), tall * .98), tall * .92, normalize(vec2(-.75, -.6 + .2 * sin(t))), .15);
    float v = 1. - (1. - one * .9) * (1. - two * .8) * (1. - three * .95);
    v = v * .92 + .16 * p.y / tall;
    vec3 c = mix(vec3(.37, .19, .70), vec3(.79, .25, .57), smoothstep(.03, .36, v));
    c = mix(c, vec3(1., .54, .36), smoothstep(.32, .74, v));
    c = mix(c, vec3(1., .82, .56), smoothstep(.72, 1.05, v));
    vec2 q = p - focus.xy * room;
    return mix(c, mix(tint, vec3(1.), .12), exp(-dot(q, q) / (focus.z * focus.z)) * focus.w * .92);
  } else if (cut == 10) {
    // The opening of an inner page: a cloud of light out of focus that comes apart in sand, over the paper of the page
    ground = night ? vec3(.051, .059, .063) : vec3(.984, .984, .98);
    vec2 q = vec2((uv.x - .5) / (narrow ? .78 : .60), (.53 - uv.y) / .47);
    q += .10 * vec2(sin(q.y * 2.3 + t * .9), cos(q.x * 2.1 - t * .7));
    float far = length(q);
    float cloud = 1. - smoothstep(.10, 1.02, far + sand(5.) * (.10 + .34 * far));
    float low = smoothstep(-.62, .66, q.y + .20 * sin(q.x * 1.7 + t * .6)), side = smoothstep(-.9, .7, q.x + .2 * sin(t * .5));
    vec3 lit = night ? mix(vec3(.31, .33, .78), mix(vec3(.93, .47, .30), vec3(.80, .22, .50), side), low)
                     : mix(vec3(.72, .70, 1.), mix(vec3(1., .78, .56), vec3(.98, .62, .78), side), low);
    float ripple = .84 + .16 * sin(q.y * 5. + q.x * 1.4 - t * 1.1);
    return mix(ground, lit, cloud * ripple * (night ? .50 : .72));
  }

  // Behind the end of the page: it dawns as the letters come up. `focus.x` says how high it is, and the page is its paper
  ground = night ? vec3(.051, .059, .063) : vec3(.984, .984, .98);
  float up = focus.x, wide = narrow ? .62 : .36;
  vec2 at = vec2(room.x * (.5 + .012 * sin(t * .8)), room.y * (1.62 - .50 * up));
  float sun = orb(p, at, room.x * wide, normalize(vec2(.22 * sin(t * .7), -1.)), .10);
  float air = orb(p, at + vec2(0., .03), room.x * wide * 1.42, normalize(vec2(-.35 * sin(t * .5), -1.)), .19);
  float left = orb(p, vec2(room.x * (.03 + .01 * sin(t)), room.y * (1.66 - .38 * up)), room.x * wide * .92, normalize(vec2(.62, -.8)), .15);
  float right = orb(p, vec2(room.x * (.98 - .01 * sin(t * .9)), room.y * (1.60 - .26 * up)), room.x * wide * .84, normalize(vec2(-.6, -.82)), .17);
  float v = 1. - (1. - sun * .62) * (1. - air * .34) * (1. - left * .36) * (1. - right * .32);
  v *= smoothstep(.02, .55, uv.y < 1. ? 1. - uv.y : 0.) * (.35 + .65 * up);
  return stain(v * (night ? .74 : .80), ground, night);
}
