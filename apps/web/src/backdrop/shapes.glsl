// The scenes under the opening. Where the hero is a cloth that folds, these are plain shapes seen out of focus: each has one lit edge
// and loses the rest in sand. The sand keeps still and only the shapes move, slowly. Lengths are thousands of CSS pixels, so a shape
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

float box(vec2 v, vec2 half_, float corner) {
  vec2 q = abs(v) - half_ + corner;
  return length(max(q, 0.)) + min(max(q.x, q.y), 0.) - corner;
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
  bool night = dark || cut == 5;
  vec3 ground = night ? vec3(.043, .031, .066) : vec3(.992, .966, .95);
  float v = 0.;

  if (cut == 3) {
    // One eclipse behind each subagent, and a larger one they all come from
    float tide = sin(t * 1.3);
    if (narrow) {
      v = orb(p, vec2(room.x * .98, .20), .19 + .008 * tide, normalize(vec2(-.55, .9)), .10) * .62;
      v = max(v, orb(p, vec2(room.x * .12, .74 + .012 * tide), .30, normalize(vec2(.7, -.8)), .13) * .8);
      v = max(v, orb(p, vec2(room.x * .95, .98 - .014 * tide), .27, normalize(vec2(-.5, -.9)), .11) * .7);
    } else {
      v = orb(p, vec2(room.x * .865, .05 + .012 * tide), .33, normalize(vec2(-.5, .86)), .17) * .66;
      for (int i = 0; i < 3; i++) {
        float n = float(i), sway = sin(t * 1.1 + n * 2.1);
        vec2 at = vec2(room.x * (.5 + (n - 1.) * .325), .87 + .022 * sway);
        float one = orb(p, at, .335, normalize(vec2(.34 * sway + (n - 1.) * .3, -1.)), .15);
        v = 1. - (1. - v) * (1. - one * (.6 + .16 * n));
      }
    }
  } else if (cut == 4) {
    // The outline of the phone, over and over, as a signal that gets to the Mac
    vec2 at = narrow ? vec2(room.x * .5, room.y * .74) : vec2(room.x - .24, room.y * .62);
    vec2 q = p - at;
    float d = box(q, vec2(.145, .30), .06);
    float ring = d * (narrow ? 5.2 : 4.1) - t * .22;
    float s = fract(ring + sand(3.) * .10), turn = .5 + .5 * dot(normalize(q), normalize(vec2(-.62, -.55 + .2 * sin(t * .7))));
    float wave = smoothstep(0., .035 + .16 * (1. - turn), s) * exp(-s * 2.5) + .5 * smoothstep(.72, 1., s) * s * .2;
    v = wave * exp(-max(d, 0.) * (narrow ? 2.6 : 1.75)) * (.24 + .9 * turn) + .30 * exp(-abs(d) * 9.);
  } else if (cut == 5) {
    // Capsules of light, one inside the other, that open under the notch
    vec2 q = p - vec2(room.x * .5, -.02);
    for (int i = 0; i < 3; i++) {
      float n = float(i), breath = sin(t * 1.2 - n * .9);
      vec2 half_ = vec2(.35 + n * .19 + .012 * breath, .30 + n * .155 + .014 * breath);
      if (narrow) half_ *= vec2(.62, .9);
      float d = box(q, half_, half_.y * .92);
      float down = smoothstep(-.25, 1., q.y / half_.y) * (.78 + .22 * sin(q.x * 3. + t + n));
      v = 1. - (1. - v) * (1. - body(d, down, .11, .15 + .05 * n) * (.86 - .22 * n));
    }
    v *= 1. - .9 * smoothstep(room.y * .42, room.y * .70, p.y);
    // And another one that answers from the Dock
    vec2 low = p - vec2(room.x * .5, room.y + .05), wide = narrow ? vec2(.21, .14) : vec2(.36, .165);
    v = max(v, body(box(low, wide + .008 * sin(t), wide.y * .92), smoothstep(-.1, 1., -low.y / wide.y) * (.8 + .2 * sin(low.x * 4. - t)), .08, .12) * .62);
  } else if (cut == 6) {
    // The light inside the letters of the end: three discs, one over the other, that never leave a letter in the dark
    float tall = room.y;
    float one = orb(p, vec2(room.x * (.16 + .05 * sin(t * .9)), tall * 1.12), tall * 1.02, normalize(vec2(.55 + .2 * sin(t), -.8)), .15);
    float two = orb(p, vec2(room.x * (.55 + .06 * sin(t * .7 + 2.)), tall * 1.25), tall * 1.12, normalize(vec2(-.3 + .3 * sin(t * .8), -.95)), .17);
    float three = orb(p, vec2(room.x * (.93 + .04 * sin(t * .8 + 4.)), tall * .98), tall * .92, normalize(vec2(-.75, -.6 + .2 * sin(t))), .15);
    v = 1. - (1. - one * .9) * (1. - two * .8) * (1. - three * .95);
    v = v * .92 + .16 * p.y / tall;
    vec3 c = mix(vec3(.37, .19, .70), vec3(.79, .25, .57), smoothstep(.03, .36, v));
    c = mix(c, vec3(1., .54, .36), smoothstep(.32, .74, v));
    c = mix(c, vec3(1., .82, .56), smoothstep(.72, 1.05, v));
    vec2 q = p - focus.xy * room;
    return mix(c, mix(tint, vec3(1.), .12), exp(-dot(q, q) / (focus.z * focus.z)) * focus.w * .92);
  } else if (cut == 8) {
    // Branches that bend until they are one
    float reach = narrow ? 1.1 : .78, k = smoothstep(-.08, reach, p.x / room.x);
    float trunk = room.y * (narrow ? .80 : .60) - (p.x - room.x * .5) * (narrow ? .3 : .52);
    for (int i = 0; i < 5; i++) {
      float n = float(i), thick = mix(narrow ? .062 : .088, narrow ? .045 : .066, k);
      float y = mix(room.y * (narrow ? .52 + .125 * n : .24 + .22 * n) + .022 * sin(t * 1.1 + n * 1.7), trunk + (n - 2.) * thick * .62, k);
      float d = abs(p.y - y) - thick, up = clamp(.5 - (p.y - y) / thick * .5, 0., 1.);
      float one = body(d * .82, up, .07, .13) * (.55 + .5 * k);
      v = mix(max(v, one), one, 1. - smoothstep(-.03, .02, d + sand(3.) * .04));
    }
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
  } else if (cut == 9) {
    // Behind the end of the page: it dawns as the letters come up. `focus.x` says how high it is, and the page is its paper
    ground = night ? vec3(.051, .059, .063) : vec3(.984, .984, .98);
    float up = focus.x, wide = narrow ? .62 : .36;
    vec2 at = vec2(room.x * (.5 + .012 * sin(t * .8)), room.y * (1.62 - .50 * up));
    float sun = orb(p, at, room.x * wide, normalize(vec2(.22 * sin(t * .7), -1.)), .10);
    float air = orb(p, at + vec2(0., .03), room.x * wide * 1.42, normalize(vec2(-.35 * sin(t * .5), -1.)), .19);
    float left = orb(p, vec2(room.x * (.03 + .01 * sin(t)), room.y * (1.66 - .38 * up)), room.x * wide * .92, normalize(vec2(.62, -.8)), .15);
    float right = orb(p, vec2(room.x * (.98 - .01 * sin(t * .9)), room.y * (1.60 - .26 * up)), room.x * wide * .84, normalize(vec2(-.6, -.82)), .17);
    v = 1. - (1. - sun * .62) * (1. - air * .34) * (1. - left * .36) * (1. - right * .32);
    v *= smoothstep(.02, .55, uv.y < 1. ? 1. - uv.y : 0.) * (.35 + .65 * up);
    return stain(v * (night ? .74 : .80), ground, night);
  } else {
    // A ring that goes to whoever is chosen, in the colour of that face
    vec2 at = focus.xy * room;
    float breath = 1. + .02 * sin(t * 2.4), reach = focus.z * breath;
    float one = orb(p, at, reach, normalize(vec2(.4 * sin(t * .9), -.94)), .10);
    float wider = orb(p, at + vec2(0., .02), reach * 1.72, normalize(vec2(-.4 * sin(t * .7), -.9)), .17);
    float widest = orb(p, at + vec2(0., .05), reach * 2.75, normalize(vec2(.5 * sin(t * .5), -.86)), .24);
    float far = length(p - at);
    float veil = exp(-far * far / (reach * reach * 5.));
    vec3 own = night ? mix(ground, tint, .9) : mix(ground, mix(tint, vec3(1.), .28), .92);
    vec3 c = mix(ground, stain(.24, ground, night), veil * .55 * focus.w);
    c = mix(c, stain(.30, ground, night), min(widest * .85, 1.) * focus.w);
    c = mix(c, mix(stain(.42, ground, night), own, .35), min(wider * 1.05, 1.) * focus.w);
    c = mix(c, own, min(one * 1.35, 1.) * focus.w);
    return mix(c, night ? glow : vec3(1., .96, .86), smoothstep(.66, 1., one) * .6 * focus.w);
  }

  // Quiet under the words
  float words = 0.;
  if (cut == 3) words = narrow ? 1. - smoothstep(.16, .36, p.y) : (1. - smoothstep(.5, .86, p.x)) * (1. - smoothstep(.22, .40, p.y));
  if (cut == 4) words = narrow ? 1. - smoothstep(.34, .52, p.y) : (1. - smoothstep(.66, 1.12, p.x)) * (1. - smoothstep(.24, .46, p.y));
  if (cut == 8) words = room.x < .985 ? 1. - smoothstep(.46, .62, p.y) : (1. - smoothstep(.27, .36, p.x / room.x)) * .9;
  if (cut < 5 || cut == 8) v *= night ? .8 : .86;
  v = mix(v, v * (night ? .34 : .4), words);
  return stain(min(v, 1.1), ground, night);
}
