// The web twin of the dock of agents of the desktop app (crew/dock.rs): a notch at the left edge of its place, at half its height. Under
// the pointer it is the Dock of the Mac: a wave goes with the pointer, what it reaches grows out of the bar and the one under it says its
// name. Who is at work goes first and, after a line, the groups. Where there is no room for faces it is only marks until the pointer comes.
import { beat, clamp, easeInOut, ink, isDark, make, mix, pull, rgb, SCHEME, smooth, within, type Rgb, type Spring } from './motion-core';

/** What an agent is at. `asks` is waiting for an answer of the user and `news` has one that nobody has read. */
export type State = 'idle' | 'working' | 'asks' | 'news';
export type Shape = 'lock' | 'stone' | 'bear' | 'rabbit' | 'antenna' | 'ears';
export type Agent = {
  /** What `selected` and the events call it. Without one, its name. */
  id?: string;
  name: string;
  state?: State;
  /** What it does now, beside its name while it works. */
  doing?: string;
  /** How many questions or unread replies. */
  count?: number;
  /** The colours of its face: thirty by hand from 0, and any other number has its own. Without one they go by its place. */
  tone?: number;
  /** Its silhouette. Without one it goes with its tone. */
  shape?: Shape;
  /** 1 to 9, one of the nine ways of looking; 0 is the one of its tone. */
  portrait?: number;
};
export type Group = { id?: string; name: string; /** The ids of its agents. Its cover has the first three. */ members: string[]; /** There is something nobody has read. */ news?: boolean };
export type Options = {
  agents: Agent[];
  groups: Group[];
  /** The id of the one that is open, or nothing. */
  selected: string;
  /** 20 to 36px for a tile at rest. */
  size: number;
  /** 1 to 2.5: how many times bigger the one under the pointer gets. */
  magnify: number;
  /** 200 to 720px for its place. With more than fit the tiles shrink, and then the rest are counted in one. */
  height: number;
  /** Only marks until the pointer comes, for where words reach that edge. */
  narrow: boolean;
  /** The dot of what nobody has read. */
  color: string;
  motion: boolean;
};

export const defaults: Options = {
  agents: [
    { id: 'mira', name: 'Mira', state: 'working', doing: 'Running tests', tone: 0 },
    { id: 'otto', name: 'Otto', state: 'asks', count: 1, tone: 1 },
    { id: 'juno', name: 'Juno', tone: 2 },
    { id: 'pico', name: 'Pico', state: 'news', count: 2, tone: 3 },
    { id: 'wren', name: 'Wren', tone: 4 },
  ],
  groups: [
    { id: 'launch', name: 'Launch week', members: ['mira', 'pico', 'wren'] },
    { id: 'research', name: 'Research', members: ['juno', 'otto'] },
  ],
  selected: 'juno', size: 24, magnify: 2, height: 340, narrow: false, color: '#6f6bf0', motion: true,
};

/** Between two tiles at rest, and how far the wave goes at each side, in places: two whole neighbours and half of the third. */
const GAP = 6, REACH = 2.5;
/** The air at the left of a tile, where the dot of who works goes, at its right, and over the first one. */
const LEFT = 7, RIGHT = 5, END = 9;
/** What the line before the groups takes, and how the ground flares out of the edge. */
const LINE = 13, FLARE = 10, ROUND = 14;
/** As thin as it gets beside words, the mark of each one there, and what the pointer has to find. */
const SLIM = 9, MARK = 5, FIND = 14;
/** With more than fit they get smaller down to this, also the one under the pointer, which here has less room to grow than in the app; from
 * there on the rest are behind the last tile. */
const LEAST = 0.7;
/** The longest name, and how much of a tile its face takes. */
const NAME = 190, FACE = 0.76;
/** How much the picture of a face goes out of its place at each side, so that no ear is cut. */
const ROOM = 0.1;
const MORE = ' more';

const FLOAT = 'light-dark(#fff, #1e1e1e)', INK = 'light-dark(#1b1b1b, #ececec)', SOFT = 'light-dark(#565656, #adadad)';

const idOf = (one: { id?: string; name: string }) => one.id || one.name;
/** Only the first one of each id. */
const known = <T extends { id?: string; name: string }>(all: T[] | undefined, kept: T[]) =>
  (Array.isArray(all) ? all.filter((one, n) => one && one.name && all.findIndex((other) => other && idOf(other) === idOf(one)) === n) : kept);

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    agents: known(next.agents, kept.agents),
    groups: known(next.groups, kept.groups),
    selected: String(next.selected ?? kept.selected),
    size: within(next.size, 20, 36, kept.size),
    magnify: within(next.magnify, 1, 2.5, kept.magnify),
    height: within(next.height, 200, 720, kept.height),
    narrow: next.narrow ?? kept.narrow,
    color: next.color !== undefined && CSS.supports('color', next.color) ? next.color : kept.color,
    motion: next.motion ?? kept.motion,
  };
}

// MARK: The wave

/** The magnification of the Dock, by the formula of its patent (US 7,434,177): each edge goes away from the pointer by
 * `push · sin(π/2 · d/wave)`, and past the wave all go the same `push`, with their size. The pointer itself never moves: what is under it
 * is the same at rest and grown, so nothing slips away from it. */
const pushOf = (base: number, big: number, wave: number) => (big - base) / 2 / Math.sin(((Math.PI / 2) * base) / 2 / wave);
const lens = (at: number, push: number, wave: number) => (u: number) => u + push * Math.sin((Math.PI / 2) * clamp((u - at) / wave, -1, 1));

/** How many of each there are in it, how big, and where their middles go from the start of the first one. */
function plan(agents: number, groups: number, high: number, base: number) {
  const slot = base + GAP, whole = (n: number, both: boolean) => n * slot - GAP + (both ? LINE : 0);
  let a = agents, g = groups, more = 0;
  if (whole(a + g, a > 0 && g > 0) * LEAST > high) {
    const fit = Math.floor(Math.max(3, (high / LEAST - LINE + GAP) / slot));
    g = Math.min(groups, Math.floor(fit / 3));
    a = Math.min(agents, fit - g - 1);
    // What the agents leave free is for the groups.
    g = Math.min(groups, fit - a - 1);
    more = agents + groups - a - g;
  }
  const count = a + +(more > 0) + g, both = count > g && g > 0, first = count - g;
  const unit = count ? clamp(high / whole(count, both), LEAST, 1) : 1;
  return {
    unit, agents: a, groups: g, more,
    spots: Array.from({ length: count }, (_, n) => (n * slot + base / 2 + (both && n >= first ? LINE : 0)) * unit),
    line: both ? (first * slot - GAP / 2 + LINE / 2) * unit : -1,
    tall: count ? whole(count, both) * unit : 0,
  };
}

// MARK: The faces. The head of `crates/figure` (bruh.wgsl), without what it only needs to dance, talk or hold on to a window.

type Mood = 'calm' | 'warm' | 'listening' | 'curious' | 'thinking' | 'unsure' | 'delighted' | 'startled' | 'angry' | 'deflated';
/** Width and height of the eyes, the lid and how different they are from each other. */
const EYES: Record<Mood, [number, number, number, number]> = {
  calm: [0.15, 0.175, 0, 0], warm: [0.19, 0.19, 0.49, 0], listening: [0.19, 0.24, 0, 0.04], curious: [0.16, 0.21, 0, 0.23], thinking: [0.14, 0.15, 0, -0.12],
  unsure: [0.15, 0.19, 0, 0.2], delighted: [0.22, 0.21, 0.61, 0], startled: [0.22, 0.28, 0, 0], angry: [0.19, 0.2, 0, 0], deflated: [0.14, 0.13, 0, 0],
};
type Way = [look: [number, number], tilt: number];
const STANCES: Way[] = [[[-0.55, -0.1], 0.1], [[0.55, 0.05], -0.06], [[0.1, -0.55], 0.16], [[-0.35, 0.4], -0.14], [[0.5, -0.4], -0.12], [[0, 0.1], 0.18], [[-0.6, 0.15], 0]];
const PORTRAITS: [Mood, ...Way][] = [
  ['curious', [0.63, -0.22], -0.19], ['listening', [-0.38, 0.28], 0.13], ['warm', [0.16, -0.55], 0.21], ['unsure', [-0.62, -0.36], -0.11], ['calm', [0.48, 0.42], 0.04],
  ['delighted', [-0.2, -0.42], -0.24], ['angry', [0.66, 0.04], 0.16], ['startled', [-0.55, 0.02], -0.05], ['deflated', [0.04, 0.38], 0.09],
];
/** Width, height, jaw and squareness of each head, how much smaller it is for its crest to fit, and how much lower. */
const HEADS: Record<Shape, [number, number, number, number, number, number]> = {
  lock: [0.26, -0.06, 0.17, 0, 0.88, 7], stone: [0.24, -0.08, 0.1, 2.4, 0.85, 0], bear: [0.26, -0.08, 0.17, 0, 0.84, 5],
  rabbit: [0.26, -0.08, 0.17, 0, 0.8, 13], antenna: [0.26, -0.08, 0.17, 0, 0.84, 10], ears: [0.3, -0.1, 0.17, 0, 0.9, 6],
};
const TEAM: Shape[] = ['lock', 'stone', 'bear', 'rabbit', 'antenna'];

/** The hues of the first ten; then each is moved a little, and after thirty they go by the golden angle. */
const HUES = [0.6, 0.07, 0.38, 0.91, 0.74, 0.145, 0.49, 0, 0.27, 0.82];
function hsb(h: number, s: number, b: number): Rgb {
  const at = (n: number) => { const k = (n + (((h % 1) + 1) % 1) * 6) % 6; return Math.round(clamp(b * (1 - s * clamp(Math.min(k, 4 - k)))) * 255); };
  return [at(5), at(3), at(1)];
}
type Who = { key: string; seed: number; colors: Rgb[]; pale: boolean; shape: Shape; look: [number, number]; tilt: number; mood: Mood };
/** How an agent looks: its colours, its silhouette, and its own way of looking and of leaning its head. */
function whoIs(agent: Agent, place: number): Who {
  const n = Math.max(0, Math.round(within(agent.tone, 0, 999, place))), band = Math.floor(n / 10), portrait = Math.round(within(agent.portrait, 0, 9, 0));
  const hue = band < 3 ? HUES[n % 10] + band * 0.033 : (n * 0.61803) % 1, depth = [1, 0.76, 0.92][band % 3], wash = [1, 1, 0.62][band % 3];
  // Five silhouettes against ten hues: the second round begins one further, so that nobody repeats both.
  const shape = agent.shape && agent.shape in HEADS ? agent.shape : TEAM[(n + Math.floor(n / 5)) % 5];
  const [look, tilt] = STANCES[n % 7], preset = PORTRAITS[portrait - 1];
  return {
    key: `${n} ${shape} ${portrait}`, seed: n, shape, pale: hue >= 0.11 && hue < 0.56,
    mood: preset?.[0] ?? 'calm', look: preset?.[1] ?? look, tilt: preset?.[2] ?? tilt,
    // Five from top to bottom, and the cool and warm lights.
    colors: [[0, 0.14, 1], [-0.02, 0.52, 0.98], [0, 0.78, 0.94], [0.035, 0.66, 1], [0.07, 0.36, 1], [-0.05, 0.64, 0.84], [0.05, 0.2, 1]].map(([shift, sat, light]) => hsb(hue + shift, sat * wash, light * depth)),
  };
}

const ease = (a: number, b: number, x: number) => smooth((x - a) / (b - a));
const cover = (d: number, aa: number) => 1 - ease(-aa, aa, d);
const blend = (a: number, b: number, k: number) => { const h = clamp(0.5 + (0.5 * (a - b)) / k); return mix(a, b, h) - k * h * (1 - h); };
function limb(x: number, y: number, ax: number, ay: number, bx: number, by: number, ra: number, rb: number) {
  const dx = bx - ax, dy = by - ay, t = clamp(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy));
  return Math.hypot(x - ax - t * dx, y - ay - t * dy) - mix(ra, rb, t);
}
/** A triangle with round corners. */
function wedge(x: number, y: number, all: number[], r: number) {
  let far = Infinity, inside = Infinity;
  const turn = Math.sign((all[2] - all[0]) * (all[1] - all[5]) - (all[3] - all[1]) * (all[0] - all[4]));
  for (let i = 0; i < 6; i += 2) {
    const ex = all[(i + 2) % 6] - all[i], ey = all[(i + 3) % 6] - all[i + 1], vx = x - all[i], vy = y - all[i + 1], t = clamp((vx * ex + vy * ey) / (ex * ex + ey * ey));
    far = Math.min(far, (vx - ex * t) ** 2 + (vy - ey * t) ** 2);
    inside = Math.min(inside, turn * (vx * ey - vy * ex));
  }
  return -Math.sqrt(far) * Math.sign(inside) - r;
}
/** What it wears on its head, measured in heads from the middle of the ball. */
const CRESTS: Record<Shape, (x: number, y: number) => number> = {
  ears: (x, y) => Math.min(wedge(x, y, [-0.8, -0.22, -0.7, -1.06, -0.12, -0.72], 0.11), wedge(x, y, [0.14, -0.74, 0.74, -1.18, 0.8, -0.26], 0.11)),
  lock: (x, y) => blend(limb(x, y, 0.06, -0.8, 0.02, -1.1, 0.3, 0.17), limb(x, y, 0.02, -1.1, -0.22, -1.25, 0.17, 0.08), 0.06),
  stone: () => 9,
  bear: (x, y) => Math.hypot(Math.abs(x) - 0.7, y + 0.8) - 0.33,
  rabbit: (x, y) => Math.min(limb(x, y, -0.36, -0.7, -0.46, -1.5, 0.22, 0.19), blend(limb(x, y, 0.36, -0.7, 0.48, -1.3, 0.22, 0.18), limb(x, y, 0.48, -1.3, 0.86, -1.36, 0.18, 0.15), 0.08)),
  antenna: (x, y) => blend(limb(x, y, 0, -0.8, 0.06, -1.24, 0.13, 0.07), Math.hypot(x - 0.08, y + 1.36) - 0.18, 0.07),
};

/** One moment of a head. `breath` goes from -1 to 1 and `shine` is the light that crosses it at work: where, and how strong. */
type Pose = { mood: Mood; look: [number, number]; tilt: number; open: number; smile: number; breath: number; shine?: [number, number] };

/** The pixels of side a head is drawn at. It is shown smaller. */
const SIDE = 88;
function portrait(who: Who, pose: Pose) {
  const { look: [lx, ly], tilt, open, smile, breath } = pose, [wide, high, jaw, square, fit, low] = HEADS[who.shape], crest = CRESTS[who.shape];
  const [eyeW, eyeH, lid, uneven] = EYES[pose.mood], think = +(pose.mood === 'thinking'), c = who.colors.map((one) => one.map((v) => v / 255));
  // The canvas of the figure is measured in points, and a head takes 120 of them with its room.
  const point = 120 / SIDE, aa = Math.max(0.34, point * 0.72), fine = Math.max(0.019, aa / 44);
  const nod = smile * 0.46, midX = lx * 5, midY = clamp(breath * 2 + ly * 4 + low + nod * 12, -30, 79), cosT = Math.cos(tilt), sinT = Math.sin(tilt);
  const bow = ly * 0.36 + nod * 0.39, turn = lx * 0.47 + think * 0.16 * Math.sin(2.3), cb = Math.cos(bow), sb = Math.sin(bow), ct = Math.cos(turn), st = Math.sin(turn);
  const drift = Math.sin(0.79) * 0.09, grin = ease(0.4, 0.48, lid), bends = Math.max(grin, ease(0.15, 0.8, smile)), shy = 1 - 0.8 * grin;
  const ripple = think * 0.046 * Math.sin(4.4), wave = 1.2 * Math.sin(1.3);
  const night = c[4].map((v) => (who.pale ? v * v * 0.16 : 1));
  const made = new ImageData(SIDE, SIDE), out = made.data;
  for (let j = 0; j < SIDE; j++) for (let i = 0; i < SIDE; i++) {
    const px = (i + 0.5) * point - 60, py = (j + 0.5) * point - 60, dx = px - midX, dy = py - midY;
    if (dx * dx + dy * dy > 76 * 76) continue;
    const x = cosT * dx + sinT * dy, y = cosT * dy - sinT * dx, angle = Math.atan2(y, x);
    // Four soft lobes, part of the silhouette, and flat under it.
    const contour = (0.064 * Math.cos(angle * 3 + wave) + 0.046 * Math.sin(2 * angle + 1.45) + 0.025 * Math.cos(5 * angle - 1.7)) * (1 - 0.85 * ease(0.48, 0.98, Math.sin(angle + tilt)));
    const waves = 1 + breath * 0.009 + contour + ripple * Math.cos(4 * angle);
    let sx = 43.56 * waves * (1 + wide * 0.6) * fit * (1 + jaw * 0.55 * clamp(y / 42, -1, 1)) * (1 + 0.046 * nod), sy = 44 * waves * (1 + high * 0.6) * fit * (1 - 0.067 * nod);
    const held = Math.min(1, (midY + 82) / Math.max(0.1, sy));
    sx *= held;
    sy *= held;
    const ox = x / sx, oy = y / sy;
    let vx = ox, vy = oy, r = Math.hypot(ox, oy);
    if (square) {
      // Squarer, with the light still turning smoothly over it.
      const k = 2 + square, q = (Math.abs(vx) ** k + Math.abs(vy) ** k) ** (1 / k), by = q / Math.max(r, 0.001);
      vx *= by; vy *= by; r = q;
    }
    const edge = blend(r - 1, crest(ox, oy), 0.12), head = Math.max(edge * sx, py - 82), alpha = cover(head, aa);
    if (alpha <= 0) continue;
    // Out on an ear the light goes on as at the edge of the ball, without the flat rim.
    if (r > 0.93) { vx *= 0.93 / r; vy *= 0.93 / r; r = 0.93; }
    r = Math.max(r, clamp(1 + edge * 1.4));
    let z = Math.sqrt(Math.max(0, 1 - r * r)), ny = cb * vy - sb * z, nz = sb * vy + cb * z, nx = ct * vx - st * nz;
    nz = st * vx + ct * nz;
    const flow = clamp((0.49 + 0.46 * ny + 0.15 * Math.sin(2.4 * nx + drift * 4) + 0.08 * Math.cos(4 * ny - 0.55)) * 4, 0, 3.999), step = Math.floor(flow), part = smooth(flow - step);
    const cool = 0.7 * Math.exp(-2.6 * ((nx + 0.68 - drift) ** 2 + (ny + 0.3) ** 2)), warm = 0.51 * Math.exp(-3.1 * ((nx - 0.56) ** 2 + (ny - 0.5 - drift) ** 2));
    const rim = 0.38 * clamp(r) ** 6, gleam = 0.13 * Math.max(0, (-0.45 * nx - 0.55 * ny + 0.8 * nz) / 1.0700467) ** 7;
    let lon = Math.atan2(nx, nz), lat = Math.asin(clamp(ny, -1, 1));
    if (square) {
      // The eyes keep their shape on a square head.
      z = Math.sqrt(Math.max(0, 1 - ox * ox - oy * oy));
      ny = cb * oy - sb * z; nz = sb * oy + cb * z;
      lon = Math.atan2(ct * ox - st * nz, st * ox + ct * nz); lat = Math.asin(clamp(ny, -1, 1));
    }
    // The capsules of the icon, both leaning the same way.
    const side = Math.sign(lon), ex = Math.abs(lon) - 0.36, ey = lat - 0.018 + 0.125 * think, own = Math.max(0.45, 1 + side * uneven), rx = eyeW * own, ry = eyeH * open * own;
    const qx = 0.9877 * ex * side - 0.15636 * ey, qy = 0.15636 * ex * side + 0.9877 * ey, hw = rx * 0.74, hh = ry * 1.14;
    let eye = Math.hypot(qx, Math.max(Math.abs(qy) - Math.max(hh - hw, 0), 0)) - Math.min(hw, hh);
    if (lid > 0.01) eye = Math.max(eye, ey + ex * 0.32 + (0.55 - lid) * 0.22);
    if (bends > 0) {
      const arc = ex / Math.max(0.01, rx);
      eye = mix(eye, Math.max(Math.abs(ey + 0.105 - 0.11 * arc * arc) - 0.036, Math.abs(ex) - rx), bends);
    }
    const bright = cover(eye, fine) * alpha, glow = who.pale ? 0 : shy * 0.32 * Math.exp(-Math.max(0, eye) * 17);
    let light = 0;
    // A soft band of light across the head, leaning as the one of the words that shine.
    if (pose.shine) light = 0.42 * pose.shine[1] * Math.exp(-((((i + (j - SIDE / 2) * 0.45) / SIDE - pose.shine[0]) / 0.17) ** 2));
    const at = (j * SIDE + i) * 4;
    for (let k = 0; k < 3; k++) {
      const v = mix(mix(mix(mix(c[step][k], c[step + 1][k], part), c[5][k], cool), c[6][k], warm), c[0][k], rim) + gleam + glow;
      out[at + k] = mix(mix(clamp(v), night[k], bright), 1, light) * 255;
    }
    out[at + 3] = alpha * 255;
  }
  return made;
}

// MARK: How they live, as rest.rs and work.rs of the figure

/** Goes there from `a`, stays, and is back by `b`. */
const visit = (t: number, a: number, quick: number, b: number, slow: number) => smooth((t - a) / quick) * (1 - smooth((t - b + slow) / slow));
/** How open the eyes are with a blink at each of those moments. They close faster than they open. */
const blinks = (t: number, ...at: number[]) => Math.max(0.07, Math.min(1, ...at.map((b) => Math.abs(t - b) / (t < b ? 0.045 : 0.085))));
const HOP = 2, LONG = 1.5, EVERY = 5.5;
type Gesture = { look: [number, number, number]; open: number; smile: number; up: number; squash: number };
/** What a face does now and then while nobody asks it for anything. Each leaves from its rest and ends in it. */
function gesture(kind: number, t: number, [x, y]: [number, number]): Gesture {
  const other = x > 0 ? -1 : 1, none = { smile: 0, up: 0, squash: 0 };
  // Somebody went by.
  if (kind === 0) { const k = visit(t, 0.08, 0.12, 0.92, 0.18); return { ...none, look: [(other * 0.55 - x) * k, (-0.08 - y) * k, other * 0.085 * visit(t, 0.12, 0.2, 0.96, 0.26)], open: blinks(t, 0.13, 0.8) }; }
  // It tilts its head and smiles.
  if (kind === 1) { const k = visit(t, 0.06, 0.24, 0.96, 0.3); return { look: [-x * 0.7 * k, (-0.12 - y * 0.8) * k, -other * 0.19 * k], open: blinks(t, 0.42), smile: k, up: 0, squash: 0.02 * Math.sin(t * Math.PI) }; }
  // A hop: it gathers itself, goes up, lands and settles.
  if (kind === HOP) {
    const air = clamp((t - 0.18) / 0.34), land = clamp((t - 0.52) / 0.48), up = 4 * air * (1 - air);
    const bounce = Math.cos(land * Math.PI * 2.5) * Math.exp(-land * 5) * (1 - land) * smooth(land / 0.06);
    return { look: [0, -0.22 * up, 0], open: blinks(t, 0.55), smile: up, up: 0.15 * up, squash: 0.1 * visit(t, 0, 0.14, 0.24, 0.1) - 0.055 * up + 0.1 * bounce };
  }
  // Up, as if something came to its mind, and two blinks.
  const k = visit(t, 0.05, 0.16, 0.86, 0.2);
  return { ...none, look: [(other * 0.28 - x) * k, (-0.58 - y) * k, other * 0.06 * k], open: blinks(t, 0.1, 0.62, 0.78) };
}
/** What the one of `seed` does at the second `now`, or how long until it does something. They move in the same moments, one a little after
 * another, and a third of them stays out of each. */
function rest(seed: number, now: number): { kind: number; t: number } | { wait: number } {
  const round = Math.floor(now / EVERY), into = now - round * EVERY;
  let chance = Math.imul(seed + 1, 0x9e3779b9) ^ Math.imul(round + 1, 0x85ebca6b);
  chance = Math.imul(chance ^ (chance >>> 15), 0x2c1b3c6d);
  chance = (chance ^ (chance >>> 13)) >>> 0;
  const from = ((chance % 1000) / 1000) * 0.8;
  if ((seed + round) % 3 === 0 || into >= from + LONG) return { wait: EVERY - into };
  if (into < from) return { wait: from - into };
  return { kind: [[0, 1, 3][seed % 3], HOP][(chance >>> 12) % 2], t: (into - from) / LONG };
}
/** At work it reads two lines, looks up to think them over, blinks and goes back: when it gets to each place, how long it takes, and where. */
const TURN = 4, PATH = [
  [0, 0.05, -0.62, 0.2, -0.03], [0.09, 0.035, -0.08, 0.2, -0.005], [0.17, 0.035, 0.52, 0.22, 0.03], [0.27, 0.05, -0.62, 0.46, -0.03], [0.36, 0.035, -0.08, 0.46, -0.005],
  [0.44, 0.035, 0.52, 0.48, 0.03], [0.55, 0.08, 0.42, -0.62, 0.095], [0.74, 0.07, -0.3, -0.56, 0.06], [0.93, 0.07, -0.62, 0.2, -0.03],
];
function labour(who: Who, t: number): Pose {
  const at = PATH[0].slice(2), k = clamp((t - 0.56) / 0.36);
  for (const [start, long, ...goal] of PATH.slice(1)) { const go = smooth((t - start) / long); for (let i = 0; i < 3; i++) at[i] = mix(at[i], goal[i], go); }
  return {
    mood: 'thinking', look: [at[0], at[1]], tilt: who.tilt + at[2], smile: 0, breath: Math.sin(t * Math.PI * 2),
    open: Math.max(0.07, Math.min(1, Math.abs(t - 0.575) / 0.026, Math.abs(t - 0.955) / 0.026)), shine: [-0.35 + 1.7 * smooth(k), Math.sin(k * Math.PI)],
  };
}

/** How many frames a turn at work has, and a gesture: 24 a second. */
const FRAMES = 96, SOME = LONG * 24, PACE = 1 / 24;
/** The heads that are drawn, the last ones seen at the end. Each weighs 30 KB, and the docks of a page share them. */
const drawn = new Map<string, ImageData>();
const MOST = 768;
type Moment = { key: string; up: number; squash: number; /** Seconds until it changes. */ wait: number };
/** What a face shows now. `poked` is when the pointer came over it: it answers with a hop. */
function moment(who: Who, working: boolean, now: number, still: boolean, poked: number): Moment {
  const calm = { up: 0, squash: 0 };
  if (still) return { ...calm, key: `${who.key} ${working ? 'think' : 'rest'}`, wait: Infinity };
  if (working) return { ...calm, key: `${who.key} work ${Math.floor(((now / TURN) % 1) * FRAMES)}`, wait: PACE };
  const since = (now - poked) / LONG, does = since >= 0 && since < 1 ? { kind: HOP, t: since } : rest(who.seed, now);
  if ('wait' in does) return { ...calm, key: `${who.key} rest`, wait: does.wait };
  const { up, squash } = gesture(does.kind, does.t, [0, 0]);
  return { up, squash, key: `${who.key} ${does.kind} ${Math.floor(does.t * SOME)}`, wait: 0 };
}
function pictureOf(who: Who, key: string) {
  const kept = drawn.get(key);
  if (kept) { drawn.delete(key); drawn.set(key, kept); return kept; }
  const [what, frame] = key.slice(who.key.length + 1).split(' ');
  const pose: Pose = { mood: what === 'think' ? 'thinking' : who.mood, look: who.look, tilt: who.tilt + 0.037 - who.look[0] * 0.045, open: 1, smile: 0, breath: 0.909 };
  if (what === 'work') Object.assign(pose, labour(who, +frame / FRAMES));
  else if (frame !== undefined) {
    const g = gesture(+what, +frame / SOME, who.look);
    Object.assign(pose, { look: [who.look[0] + g.look[0], who.look[1] + g.look[1]], tilt: pose.tilt + g.look[2], open: g.open, smile: g.smile });
  }
  const made = portrait(who, pose);
  drawn.set(key, made);
  if (drawn.size > MOST) drawn.delete(drawn.keys().next().value!);
  return made;
}
let paper: HTMLCanvasElement | undefined;
/** Puts a picture in a canvas of `side` pixels, each time shrunk from the large one. */
function put(canvas: HTMLCanvasElement, picture: ImageData, side: number) {
  paper ??= document.createElement('canvas');
  if (paper.width !== picture.width || paper.height !== picture.height) { paper.width = picture.width; paper.height = picture.height; }
  paper.getContext('2d')!.putImageData(picture, 0, 0);
  canvas.width = canvas.height = side;
  const pen = canvas.getContext('2d')!;
  pen.imageSmoothingQuality = 'high';
  pen.drawImage(paper, 0, 0, side, side);
}

// MARK: The cover of a group: its faces over a round of silk

/** Moments at which the folds leave the middle quiet. Each group keeps its own, by its id. */
const FOLDS = [22, 6, 30, 10, 46, 26, 18, 42];
const fold = (id: string) => FOLDS[([...new TextEncoder().encode(id)].reduce((h, b) => Math.imul(h ^ b, 0x01000193), 0x811c9dc5 | 0) >>> 0) % FOLDS.length];
type Ramp = [Rgb, ...[Rgb, number, number][]];
/** Night: black, wine, rose, ember and candle. Day: the same cloth in the morning. */
const EMBER: Ramp = [[0.012, 0.008, 0.02], [[0.169, 0.059, 0.271], 0, 0.16], [[0.678, 0.192, 0.4], 0.12, 0.46], [[1, 0.541, 0.29], 0.42, 0.86], [[1, 0.839, 0.569], 0.84, 1.2]];
const DAWN: Ramp = [[1, 0.984, 0.973], [[0.868, 0.784, 0.988], 0.02, 0.24], [[0.94, 0.52, 0.7], 0.2, 0.52], [[1, 0.69, 0.478], 0.48, 0.88], [[1, 0.894, 0.722], 0.86, 1.2]];
const silks = new Map<string, ImageData>();
/** The silk of the opening (splash_silk.wgsl), still and square. */
function silk(time: number, dark: boolean) {
  const name = `${time} ${dark}`, kept = silks.get(name);
  if (kept) return kept;
  const side = 96, made = new ImageData(side, side), t = time * 0.2;
  const speck = (x: number, y: number) => { let h = Math.imul(x, 1597334677) ^ Math.imul(y, 3812015801 | 0); h = Math.imul(h ^ (h >>> 15), 2246822519 | 0); h ^= h >>> 13; return (h >>> 8) / 16777216; };
  for (let j = 0; j < side; j++) for (let i = 0; i < side; i++) {
    const x = (i + 0.5) / side - 0.5, y = (j + 0.5) / side - 0.5;
    let u = (x + 0.86) * 1.06, w = (0.5 - y) * 1.06;
    [u, w] = [u + 0.28 * Math.sin(w * 2.5 + t), w + 0.28 * Math.cos(u * 1.9 - t * 0.8)];
    [u, w] = [u + 0.11 * Math.sin(w * 3.9 - t * 1.3 + 1.7), w + 0.11 * Math.cos(u * 3.1 + t + 0.6)];
    const soft = mix(0.05, 0.3, 0.5 + 0.5 * Math.sin(w * 3.2 + t * 0.7)), across = u * 1.36 + w * 0.5 - t * 0.1, swell = clamp(Math.sin(across * 3.1 + 1.2) * 0.62 + Math.sin(w * 2.3 - t) * 0.3, -1, 1);
    // One fold, from the thread into the hollow and back to the edge.
    const s = across - Math.floor(across), crease = (s - 0.8) * 34, back = 1 - s;
    const cloth = mix((mix(0.1, 0.3, s) + 0.5 * ease(0.46 - soft, 0.46 + soft, s)) * (1 - 0.62 / (1 + crease * crease)), 0.42, 1 - ease(0, 0.16, back)) + 0.4 * Math.exp(-back * 26) + 0.72 * Math.exp(-s * 48);
    const slant = y + x * 0.34 + 0.05 * swell, clearing = Math.exp(-2.1 * ((x * 1.12) ** 2 + ((y + 0.01) * 2.35) ** 2));
    const v = cloth * Math.max(ease(-0.3, 0.52, slant), (1 - ease(-0.62, -0.12, slant)) * 0.74) * (1 - clearing * 0.62) * (dark ? 1.12 : 1.34);
    // Violet where the light is far, fire where it is near.
    const d = clamp(0.5 + x * 0.72 + y * 0.62 + swell * 0.08), cool = (1 - ease(0.18, 0.66, d)) * (1 - ease(0.62, 1.05, v)), [first, ...others] = dark ? EMBER : DAWN;
    const color = first.map((c, k) => {
      const fire = others.reduce((was, [to, a, b]) => mix(was, to[k], ease(a, b, v)), c);
      return dark ? mix(fire, [0.46, 0.29, 0.92][k] * (0.03 + v * 1.25), cool * 0.84) : mix(fire, mix([0.985, 0.972, 1][k], [0.53, 0.47, 0.96][k], ease(0.06, 0.54, v)), cool * 0.82);
    });
    const grain = (speck(i, j) + speck(j + 71, i + 113) - 1) * (0.008 + 0.078 * ease(0.1, 0.8, dark ? Math.max(color[0], color[2]) : 1 - Math.min(color[0], color[2])));
    made.data.set([...color.map((c) => clamp(c + grain) * 255), 255], (j * side + i) * 4);
  }
  silks.set(name, made);
  return made;
}
/** Where each face goes in a cover of one point of side, `turn` of the way round, and how big it is. */
function ring(count: number, turn: number) {
  if (count === 1) return [[0.12, 0.12, 0.76]];
  const [far, side] = count === 2 ? [0.225, 0.54] : [0.245, 0.5];
  return Array.from({ length: count }, (_, n) => { const a = (n / count + turn) * Math.PI * 2 - Math.PI / 2; return [0.5 + far * Math.cos(a) - side / 2, 0.5 + far * Math.sin(a) - side / 2, side]; });
}
/** How far round it is: a lap in 6 seconds while somebody works; at rest, every 4 each face goes to the place of the next. */
function turned(count: number, busy: boolean, now: number): [turn: number, wait: number] {
  if (count < 2) return [0, Infinity];
  if (busy) return [(now / 6) % 1, PACE];
  const pass = Math.floor(now / 4), into = now - pass * 4;
  return [(((pass % count) + easeInOut(into / 1.5)) / count) % 1, into < 1.5 ? 0 : 4 - into];
}

// MARK: The dock

const listed = (names: string[]) => (names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`);
const many = (n: number, one: string, more: string) => (n === 1 ? `1 ${one}` : `${n} ${more}`);

type Face = { canvas: HTMLCanvasElement; who: Who; agent: string; working: boolean; shown: string };
/** One of them: what it is, and the parts of its tile. */
type Tile = {
  id: string; name: string; says: string; shines: boolean; busy: boolean; round: boolean; color: string; tint: string; faces: Face[];
  /** Where its middle is. */
  seat: Spring; silk: HTMLCanvasElement | null; shade: string;
  el: HTMLButtonElement; plate: HTMLElement; box: HTMLElement; mark: HTMLElement; dot: HTMLElement; news: HTMLElement;
};

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial), gone = false;
  const doc = host.ownerDocument, view = doc.defaultView ?? window, less = view.matchMedia('(prefers-reduced-motion: reduce)');
  const still = () => !options.motion || less.matches;

  const svg = doc.createElementNS('http://www.w3.org/2000/svg', 'svg'), ground = doc.createElementNS('http://www.w3.org/2000/svg', 'path');
  svg.setAttribute('aria-hidden', 'true');
  svg.style.cssText = 'all:unset;display:block;position:absolute;left:0;top:0;width:1px;height:1px;overflow:visible;pointer-events:none';
  ground.style.cssText = `fill:${FLOAT};stroke:${ink(10)};stroke-width:1`;
  svg.append(ground);
  const catcher = make('div', 'display:block;position:absolute;left:0;cursor:default');
  const line = make('div', `display:block;position:absolute;height:1px;background:${ink(18)};pointer-events:none`);
  // Only its children take the pointer, so what is beside it stays free.
  const rail = make('div', 'display:block;position:absolute;left:0;top:0;width:0;height:0;touch-action:none;user-select:none;-webkit-user-select:none;-webkit-touch-callout:none', svg, catcher, line);
  rail.setAttribute('role', 'toolbar');
  rail.setAttribute('aria-orientation', 'vertical');
  rail.setAttribute('aria-label', 'Agents');
  const named = make('span', `display:block;flex:0 1 auto;min-width:0;max-width:${NAME}px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;font-weight:600`);
  const doing = make('span', `display:block;flex:0 1000 auto;min-width:0;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;color:${SOFT}`);
  const label = make('div', `display:none;position:absolute;left:0;top:0;height:28px;align-items:center;gap:7px;padding:0 10px;border:1px solid ${ink(12)};border-radius:9px;background:${FLOAT};`
    + 'box-shadow:0 2px 16px rgb(0 0 0 / .11);font-size:12px;line-height:16px;letter-spacing:normal;white-space:nowrap;pointer-events:none', named, doing);
  // The button already says it all to who reads the screen.
  label.setAttribute('aria-hidden', 'true');
  // A change of light is heard as the end of a transition: nothing else tells it when only a part of the page changes.
  const root = make('div', `display:block;position:relative;width:100%;min-width:0;color:${INK};text-align:start;direction:ltr;forced-color-adjust:none;${SCHEME};outline-color:light-dark(#000, #fff);transition:outline-color 1ms`, rail, label);

  let tiles: Tile[] = [], spots: number[] = [], gap = -1, unit = 1, goal = 0, hidden = 0;
  /** In hundredths: how far it has opened and how much of a mark it is. In pixels: its height, and how far the wave is from the pointer. */
  const open: Spring = { x: 0, speed: 0 }, slim: Spring = { x: 0, speed: 0 }, tall: Spring = { x: 0, speed: 0 }, slip: Spring = { x: 0, speed: 0 };
  /** The pointer or the keyboard is in it, where from the first tile at rest, and who is under it. */
  let over = false, keyed = false, at = 0, hot = '', held = '';
  let timer = 0, closing = 0, touched = -1e4;
  const poked = new Map<string, number>();
  const clock = () => view.performance.now() / 1000;

  const big = () => options.size * options.magnify * unit, wave = () => REACH * (options.size + GAP);
  /** What stays free over it and under it: the room it takes to grow. */
  const apart = () => pushOf(options.size, options.size * options.magnify, wave()) + END + FLARE + 2;
  const topOf = () => (options.height - tall.x) / 2;

  function makeTile(id: string): Tile {
    const el = make('button', 'display:block;position:absolute;left:0;cursor:pointer;border-radius:0 8px 8px 0;-webkit-tap-highlight-color:transparent') as HTMLButtonElement;
    const part = (css: string) => make('span', `display:block;position:absolute;pointer-events:none;${css}`);
    const plate = part(`background:color-mix(in srgb, ${INK} 16%, ${FLOAT})`), box = part(''), mark = part(`width:${MARK}px;border-radius:${MARK}px`);
    const dot = part(`left:2px;width:3px;height:3px;border-radius:50%;background:${ink(80)}`), news = part(`left:0;top:0;width:12px;height:12px;transform-origin:0 0;border:1.5px solid ${FLOAT};border-radius:50%`);
    el.type = 'button';
    el.dataset.id = id === MORE ? 'more' : id;
    el.append(plate, box, mark, dot, news);
    return { id, name: '', says: '', shines: false, busy: false, round: false, color: '', tint: '', faces: [], seat: { x: NaN, speed: 0 }, silk: null, shade: '', el, plate, box, mark, dot, news };
  }
  /** Faces keep their canvas while they are the same ones. */
  function facesOf(tile: Tile, all: { agent: string; who: Who; working: boolean }[]) {
    if (all.length === tile.faces.length && all.every((one, n) => one.agent === tile.faces[n].agent)) { all.forEach((one, n) => Object.assign(tile.faces[n], one)); return; }
    tile.faces.forEach((face) => face.canvas.remove());
    tile.faces = all.map((one) => ({ ...one, shown: '', canvas: make('canvas', 'display:block;position:absolute;transform-origin:50% 91.667%') as HTMLCanvasElement }));
    tile.box.append(...tile.faces.map((face) => face.canvas));
  }

  /** Who goes in it, each half with those at work first, and where. */
  function arrange() {
    const agents = options.agents.map((agent, n) => ({ agent, id: idOf(agent), who: whoIs(agent, n), state: agent.state ?? 'idle' }));
    const groups = options.groups.map((group) => {
      const all = (Array.isArray(group.members) ? group.members : []).map((id) => agents.find((a) => a.id === id)).filter((a) => !!a);
      const names = (state: State) => all.filter((a) => a.state === state).map((a) => a.agent.name);
      return { group, id: idOf(group), all, asks: names('asks'), busy: names('working') };
      // With nobody in it there is no group.
    }).filter((g) => g.all.length);
    const first = <T>(all: T[], busy: (one: T) => boolean) => [...all.filter(busy), ...all.filter((one) => !busy(one))];
    const sorted = first(agents, (a) => a.state === 'working' || a.state === 'asks'), bands = first(groups, (g) => g.asks.length + g.busy.length > 0);
    const made = plan(sorted.length, bands.length, options.height - 2 * apart(), options.size), was = new Map(tiles.map((tile) => [tile.id, tile]));
    // An agent and a group may be called the same.
    const taken = (id: string) => { const tile = was.get(id) ?? makeTile(id); was.delete(id); return tile; };
    const next: Tile[] = [];
    for (const { agent, id, who, state } of sorted.slice(0, made.agents)) {
      const tile = taken(id), count = Math.max(1, Math.round(within(agent.count, 1, 999, 1))), works = state === 'working';
      const own = who.colors[2];
      Object.assign(tile, {
        name: agent.name, busy: works || state === 'asks', shines: works, round: false, color: state === 'asks' ? INK : state === 'news' ? options.color : '', tint: rgb(own),
        says: works ? agent.doing || 'Working' : state === 'asks' ? many(count, 'question for you', 'questions for you') : state === 'news' ? many(count, 'unread reply', 'unread replies') : '',
      });
      tile.box.style.background = `linear-gradient(light-dark(${rgb(own, 0.36)}, ${rgb(own, 0.34)}), light-dark(${rgb(own, 0.17)}, ${rgb(own, 0.16)})), ${FLOAT}`;
      facesOf(tile, [{ agent: id, who, working: works }]);
      next.push(tile);
    }
    if (made.more) {
      const tile = taken(MORE), all = agents.length + groups.length;
      Object.assign(tile, { name: `See all (${all})`, says: '', busy: false, shines: false, round: true, color: '', tint: SOFT });
      tile.box.style.cssText += `;display:grid;place-items:center;font-weight:600;letter-spacing:normal;line-height:1;color:${SOFT};background:linear-gradient(${ink(9)}, ${ink(9)}), ${FLOAT}`;
      tile.box.textContent = `+${made.more}`;
      next.push(tile);
    }
    for (const { group, id, all, asks, busy } of bands.slice(0, made.groups)) {
      const tile = taken('group ' + id), some = all.slice(0, 3);
      Object.assign(tile, {
        name: group.name, busy: asks.length + busy.length > 0, shines: !asks.length, round: true, color: asks.length ? INK : group.news ? options.color : '', tint: some[0] ? rgb(some[0].who.colors[2]) : SOFT,
        says: asks.length ? `${listed(asks)} need${asks.length === 1 ? 's' : ''} you` : busy.length > 2 ? `${busy.length} are working` : busy.length ? `${listed(busy)} ${busy.length === 1 ? 'is' : 'are'} working` : '',
      });
      tile.el.dataset.id = id;
      tile.box.style.background = FLOAT;
      if (!tile.silk) {
        tile.silk = make('canvas', 'display:block;position:absolute;left:3%;top:0;width:94%;height:94%;border-radius:50%;overflow:clip') as HTMLCanvasElement;
        // By day its light is paler where the faces are, and without an edge the cloth would not end anywhere.
        const pale = 'light-dark(rgb(255 255 255 / 0), transparent) 35%, light-dark(rgb(255 255 255 / .55), transparent) 85%';
        tile.box.prepend(tile.silk, make('span', `display:block;position:absolute;left:3%;top:0;width:94%;height:94%;border-radius:50%;border:1px solid ${ink(8)};background:linear-gradient(${pale}) border-box`));
      }
      facesOf(tile, some.map((a) => ({ agent: a.id, who: a.who, working: a.state === 'working' })));
      next.push(tile);
    }

    const focus = doc.activeElement, moves = next.some((tile, n) => tile !== tiles[n]) || next.length !== tiles.length;
    was.forEach((tile) => tile.el.remove());
    tiles = next;
    ({ spots, unit, line: gap, tall: goal, more: hidden } = made);
    // The ones that are new come in where they go, and the rest make room.
    tiles.forEach((tile, n) => { if (Number.isNaN(tile.seat.x)) tile.seat.x = spots[n]; });
    if (!tall.x) tall.x = goal;
    if (moves) {
      rail.append(...tiles.map((tile) => tile.el));
      if (focus && tiles.some((tile) => tile.el === focus)) (focus as HTMLElement).focus({ preventScroll: true });
    }
    for (const tile of tiles) {
      const group = tile.id.startsWith('group ');
      tile.el.setAttribute('aria-label', [tile.name, group && 'group', tile.says].filter(Boolean).join(', '));
      if (openOne(tile)) tile.el.setAttribute('aria-current', 'true'); else tile.el.removeAttribute('aria-current');
    }
    if (!tiles.some((tile) => tile.id === hot)) hot = '';
    reachable();
    root.style.height = `${options.height}px`;
    rail.style.display = tiles.length ? 'block' : 'none';
  }
  const openOne = (tile: Tile) => tile.id !== MORE && options.selected !== '' && tile.el.dataset.id === options.selected && tiles.find((other) => other.el.dataset.id === options.selected) === tile;
  /** Tab comes to one of them, and the arrows go to the rest. */
  function reachable() {
    const one = tiles.find((tile) => tile.el === doc.activeElement) ?? tiles.find(openOne) ?? tiles[0];
    for (const tile of tiles) tile.el.tabIndex = tile === one ? 0 : -1;
  }

  // MARK: Under the hand

  /** Where the pointer is, from the first tile at rest, or that it left. The wave goes with it and never after it; only when it comes back
   * while it closes, or from far away, it is taken there from where it was. */
  function go(to: number | null) {
    if (to === null) {
      if (!over) return;
      over = false;
      loop.wake();
      return;
    }
    const came = !over, was = at + slip.x;
    if (came || Math.abs(to - was) > 1.5 * (options.size + GAP)) { slip.x = open.x > 2 ? was - to : 0; slip.speed = 0; } else if (keyed) slip.x = was - to;
    over = true;
    at = to;
    const near = spots.reduce((best, spot, n) => (Math.abs(spot - to) < Math.abs(spots[best] - to) ? n : best), 0), tile = tiles[near];
    // The one it comes to answers.
    if (tile && (came || tile.id !== hot)) {
      const now = clock();
      for (const face of tile.faces) if (now - (poked.get(face.agent) ?? -9) > LONG) poked.set(face.agent, now);
      hot = tile.id;
    }
    loop.wake();
  }
  const along = (event: PointerEvent) => clamp(event.clientY - root.getBoundingClientRect().top - topOf(), 0, tall.x);
  function point(event: PointerEvent) {
    if (!tiles.length || (event.pointerType === 'touch' && !held)) return;
    keyed = false;
    // A pointer that is only drawn, as the one of a demo, does not travel: the wave goes to what it presses.
    const n = event.isTrusted ? -1 : tiles.findIndex((tile) => tile.el.contains(event.target as Node));
    go(n < 0 ? along(event) : spots[n]);
  }
  function down(event: PointerEvent) {
    if (event.button !== 0 || !tiles.length) return;
    view.clearTimeout(closing);
    held = tiles.find((tile) => tile.el.contains(event.target as Node))?.id ?? MORE;
    point(event);
  }
  /** A finger goes along it, and where it lifts is the one it wants. Its name stays a moment. */
  function up(event: PointerEvent) {
    if (!held) return;
    held = '';
    if (event.pointerType === 'touch') {
      touched = event.timeStamp;
      const box = rail.getBoundingClientRect(), tile = tiles.find((one) => one.id === hot);
      // Far to the side it was let go of.
      if (tile && event.clientX - box.left < LEFT + big() + 40) pick(tile);
      closing = view.setTimeout(() => go(null), 900);
    }
    loop.wake();
  }
  function leave(event: PointerEvent) {
    if (event.pointerType === 'touch' && event.type !== 'pointercancel') return;
    held = '';
    go(null);
  }
  function pick(tile: Tile) {
    if (tile.id === MORE) { root.dispatchEvent(new CustomEvent<number>('more', { bubbles: true, composed: true, detail: hidden })); return; }
    const id = tile.el.dataset.id!;
    options = { ...options, selected: id };
    arrange();
    loop.wake();
    root.dispatchEvent(new CustomEvent<string>('change', { bubbles: true, composed: true, detail: id }));
  }
  function click(event: MouseEvent) {
    const tile = tiles.find((one) => one.el.contains(event.target as Node));
    // The finger has chosen already.
    if (tile && (event.detail === 0 || event.timeStamp - touched > 700)) pick(tile);
  }
  function focus(event: FocusEvent) {
    const n = tiles.findIndex((tile) => tile.el === event.target);
    if (n < 0) return;
    reachable();
    if (!tiles[n].el.matches(':focus-visible')) return;
    const was = keyed;
    keyed = true;
    tiles[n].box.style.outline = '2px solid currentColor';
    tiles[n].box.style.outlineOffset = '2px';
    if (!was && over) slip.x = at + slip.x - spots[n];
    go(spots[n]);
  }
  function blur(event: FocusEvent) {
    const tile = tiles.find((one) => one.el === event.target);
    if (tile) tile.box.style.outline = 'none';
    if (keyed && !rail.contains(event.relatedTarget as Node | null)) { keyed = false; go(null); }
  }
  function key(event: KeyboardEvent) {
    const n = tiles.findIndex((tile) => tile.el === event.target), last = tiles.length - 1;
    if (n < 0 || event.altKey || event.ctrlKey || event.metaKey) return;
    if (event.key === 'Escape') {
      if (!over) return;
      keyed = false;
      go(null);
    } else {
      const to = { ArrowDown: n === last ? 0 : n + 1, ArrowUp: n ? n - 1 : last, Home: 0, End: last }[event.key];
      if (to === undefined) return;
      tiles[to].el.focus({ preventScroll: true });
    }
    event.preventDefault();
    // A dialog around it must not close with the same Escape.
    event.stopPropagation();
  }

  // MARK: What is seen

  /** Draws the faces of a tile of `size`, and says when they change. */
  function live(tile: Tile, size: number, now: number, dark: boolean) {
    const calm = still(), base = options.size * unit, dpr = Math.min(3, view.devicePixelRatio || 1);
    // Drawn small at rest, and large once it is seen larger.
    const shown = size > base * 1.35 ? big() : base;
    let wait = Infinity, places = [[(1 - FACE) / 2, (1 - FACE) / 2, FACE]];
    if (tile.round) {
      const [turn, next] = calm ? [0, Infinity] : turned(tile.faces.length, tile.faces.some((face) => face.working), now);
      places = ring(tile.faces.length, turn);
      wait = next;
      if (tile.silk && tile.shade !== String(dark)) { tile.shade = String(dark); put(tile.silk, silk(fold(tile.el.dataset.id!), dark), 96); }
    }
    tile.faces.forEach((face, n) => {
      const [x, y, k] = places[n], what = moment(face.who, face.working, now, calm, poked.get(face.agent) ?? -9);
      const side = Math.max(1, Math.round(shown * k * (1 + 2 * ROOM) * dpr)), shows = `${what.key} ${side}`;
      wait = Math.min(wait, what.wait);
      if (face.shown !== shows) { face.shown = shows; put(face.canvas, pictureOf(face.who, what.key), side); }
      const out = k * (1 + 2 * ROOM), css = face.canvas.style;
      css.left = `${(x - k * ROOM) * 100}%`;
      css.top = `${(y - k * ROOM) * 100}%`;
      css.width = css.height = `${out * 100}%`;
      // It is squashed against its foot.
      css.transform = what.up || what.squash ? `translateY(${-what.up * 100}%) scale(${1 + what.squash}, ${1 - what.squash})` : 'none';
    });
    return wait;
  }

  /** Puts everything where it goes, and says how many seconds there are until something changes by itself. */
  function paint(now: number) {
    const base = options.size * unit, most = big(), slot = (options.size + GAP) * unit, top = topOf(), opened = clamp(open.x / 100), full = mix(1, opened, clamp(slim.x / 100));
    // Who asked for less motion sees them at rest, with their names.
    const place = lens(at + slip.x, still() ? 0 : (open.x / 100) * pushOf(base, most, wave()), wave()), y = (u: number) => top + place(u);
    // As in the Dock, the bar gets longer and never thicker: it is the tiles that come out of it.
    const bar = mix(SLIM, LEFT + base + RIGHT, full), head = y(-END), foot = y(tall.x + END), f = Math.min(FLARE, bar * 0.6), r = Math.min(ROUND, bar - f), dark = isDark(root);
    ground.setAttribute('d', `M0 ${head - f}A${f} ${f} 0 0 0 ${f} ${head}H${bar - r}A${r} ${r} 0 0 1 ${bar} ${head + r}V${foot - r}A${r} ${r} 0 0 1 ${bar - r} ${foot}H${f}A${f} ${f} 0 0 0 0 ${foot + f}`);
    Object.assign(catcher.style, { top: `${head}px`, height: `${foot - head}px`, width: `${over ? LEFT + most + RIGHT : Math.max(bar, FIND)}px` });
    const parts = gap >= 0 && full > 0;
    line.style.display = parts ? 'block' : 'none';
    if (parts) Object.assign(line.style, { left: `${LEFT}px`, top: `${y(gap) - 0.5}px`, width: `${Math.max(0, bar - LEFT - RIGHT)}px`, opacity: String(full) });

    let wait = Infinity, named = false;
    for (const tile of tiles) {
      const c = tile.seat.x, from = y(c - base / 2), to = y(c + base / 2), size = (to - from) * mix(MARK / options.size, 1, full);
      // It takes all of its place, so that between two of them there is nowhere to miss.
      const a = y(c - slot / 2), b = y(c + slot / 2), x = mix((SLIM - size) / 2, LEFT, full), up = (from + to - size) / 2 - a, wide = Math.max(bar, x + size + RIGHT);
      const grown = most > base ? clamp((size / base - 1) / (most / base - 1)) : 0, around = mix(2, 3.5, grown), corner = tile.round ? size / 2 : size * 0.23;
      const set = (part: HTMLElement, seen: number, css: Partial<CSSStyleDeclaration>) => { part.style.visibility = seen > 0 ? 'visible' : 'hidden'; part.style.opacity = String(seen); if (seen > 0) Object.assign(part.style, css); };
      const square = (left: number, over: number, side: number) => ({ left: `${left}px`, top: `${over}px`, width: `${side}px`, height: `${side}px` });
      Object.assign(tile.el.style, { top: `${a}px`, width: `${wide}px`, height: `${b - a}px`, opacity: held === tile.id ? '.72' : '1', transform: held === tile.id ? 'translateY(1px)' : 'none' });
      set(tile.plate, openOne(tile) ? full : 0, { ...square(x - around, up - around, size + 2 * around), borderRadius: `${corner + around}px` });
      set(tile.box, full, { ...square(x, up, size), borderRadius: `${corner}px`, boxShadow: grown > 0 ? `0 1.5px 10px rgb(0 0 0 / ${0.088 * grown})` : 'none', fontSize: `${size * 0.4}px` });
      const long = tile.busy ? MARK * 2.4 : MARK, side = mix(8, 12, grown);
      set(tile.mark, 1 - full, { left: `${(SLIM - MARK) / 2}px`, top: `${(b - a - long) / 2}px`, height: `${long}px`, background: tile.color || tile.tint });
      // As the Dock marks what is open.
      set(tile.dot, tile.busy ? full : 0, { top: `${(b - a) / 2 - 1.5}px` });
      set(tile.news, tile.color ? full : 0, { transform: `translate(${x + size - side * 0.7}px, ${up - side * 0.3}px) scale(${side / 12})`, background: tile.color });
      if (full > 0) wait = Math.min(wait, live(tile, size, now, dark));
      if (tile.id !== hot || !(over || open.x > 1)) continue;
      named = true;
      // At once, as there: it only fades when the pointer leaves.
      wait = Math.min(wait, tell(tile, now));
      Object.assign(label.style, { display: 'flex', opacity: String(over ? 1 : opened), transform: `translate(${wide + 5}px, ${(from + to) / 2 - 14}px)`, maxWidth: `${Math.max(64, Math.min(460, root.clientWidth) - wide - 11)}px` });
    }
    if (!named) label.style.display = 'none';
    return wait;
  }
  /** What the label says. While it works a light crosses it every 1.9 seconds. */
  function tell(tile: Tile, now: number) {
    if (named.textContent !== tile.name) named.textContent = tile.name;
    if (doing.textContent !== tile.says) doing.textContent = tile.says;
    doing.style.display = tile.says ? 'block' : 'none';
    const moves = tile.shines && tile.says !== '' && !still(), centre = (-0.45 + 1.9 * ((now / 1.9) % 1)) * 100;
    const mask = moves ? `linear-gradient(90deg, rgb(0 0 0 / .42) ${centre - 38}%, #000 ${centre}%, rgb(0 0 0 / .42) ${centre + 38}%)` : 'none';
    doing.style.setProperty('-webkit-mask-image', mask);
    doing.style.maskImage = mask;
    return moves ? 1 / 30 : Infinity;
  }

  function tick(dt: number) {
    view.clearTimeout(timer);
    const calm = still(), all: [Spring, number, number][] = [
      [open, over ? 100 : 0, over ? 0.2 : 0.26], [slip, 0, 0.14], [slim, options.narrow ? 100 : 0, 0.3], [tall, goal, 0.42], ...tiles.map((tile, n): [Spring, number, number] => [tile.seat, spots[n], 0.42]),
    ];
    for (const [spring, to, long] of all) pull(spring, to, long, dt, calm);
    const wait = paint(clock());
    if (wait < 0.01 || all.some(([spring, to]) => spring.x !== to || spring.speed !== 0)) return true;
    // Between two frames of a face nothing is drawn.
    if (wait < Infinity) timer = view.setTimeout(() => loop.wake(), wait * 1000);
    return false;
  }
  const loop = beat(root, tick);

  const heard: [string, (event: any) => void][] = [
    ['pointerover', point], ['pointermove', point], ['pointerdown', down], ['pointerup', up], ['pointerleave', leave], ['pointercancel', leave],
    ['click', click], ['focusin', focus], ['focusout', blur], ['keydown', key],
  ];
  for (const [name, does] of heard) rail.addEventListener(name, does);
  const wake = () => loop.wake();
  less.addEventListener('change', wake);
  root.addEventListener('transitionend', wake);
  const sizes = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(wake);

  arrange();
  slim.x = options.narrow ? 100 : 0;
  host.append(root);
  sizes?.observe(root);
  // It is there from the first moment, also where nothing moves.
  paint(clock());
  wake();

  return {
    update(next: Partial<Options>) {
      if (gone) return;
      options = merge(options, next);
      arrange();
      loop.wake();
    },
    destroy() {
      if (gone) return;
      gone = true;
      loop.drop();
      view.clearTimeout(timer);
      view.clearTimeout(closing);
      sizes?.disconnect();
      less.removeEventListener('change', wake);
      for (const [name, does] of heard) rail.removeEventListener(name, does);
      root.remove();
    },
  };
}
