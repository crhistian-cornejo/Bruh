// The grain of colour in the corner of a card, as the app paints it (desktop/src/scenery/grain.rs, `wash` when it is bold).
// It keeps still: what moves in the card is somebody.
import { isDark } from './motion.js';
const W = 202, H = 114, DPR = 2, SPAN_X = 192, SPAN_Y = 104, ROUGH = 2.1;
// The colours of Bruh's fur, in the light and in the dark
const FUR = { light: [[255, 90, 134], [255, 146, 56], [111, 189, 242]], dark: [[255, 106, 168], [255, 90, 134], [111, 189, 242]] };
const { sin, cos, min, max, hypot, exp, imul } = Math, clamp = (v, a, b) => min(b, max(a, v));
const smooth = (from, to, v) => { const t = clamp((v - from) / (to - from), 0, 1); return t * t * (3 - 2 * t); };
const hash = (x, y, seed) => { let n = imul(x, 0x9e3779b1) ^ imul(y, 0x85ebca77) ^ seed; n = imul(n ^ (n >>> 16), 0x7feb352d); n = imul(n ^ (n >>> 15), 0x846ca68b); return ((n ^ (n >>> 16)) >>> 8) / 16777215; };
const grit = (x, y, seed) => (hash(x, y, seed) + hash(x, y, seed ^ 0x517cc1b7) - 1) * 0.72 + (hash(x >> 1, y >> 1, seed ^ 0x94d049bb) + hash(x >> 1, y >> 1, seed ^ 0x2545f491) - 1) * 0.28;

function wash(dark) {
  const w = W * DPR, h = H * DPR, picture = new ImageData(w, h), px = picture.data, stops = FUR[dark ? 'dark' : 'light'], strength = dark ? 0.86 : 0.8;
  for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) {
    // Inward from the corner at the top and right
    const x = (i + 0.5) / DPR, y = (j + 0.5) / DPR, sway = 0.58 * sin(x * 0.028 + y * 0.038) + 0.42 * cos(x * 0.019 - y * 0.048);
    const d = hypot(clamp(x / (SPAN_X + sway * 9), 0, 1.5), clamp(y / (SPAN_Y - sway * 6), 0, 1.5)); if (d >= 1.15) continue;
    const level = clamp((0.58 * exp(-((d * 1.95) ** 2)) + 0.42 * smooth(1.12, 0, d) ** 1.85) * (0.93 + 0.07 * sway), 0, 1); if (level <= 0.002) continue;
    const a = grit(i, j, 0x243f6a88), b = grit(i, j, 0x85a308d3), loose = clamp(level + a * 0.17 * ROUGH * clamp(min(1 - level, level * 2.8), 0, 1), 0, 1);
    const warp = 0.55 * sin(y * 0.032) + 0.45 * cos(x * 0.026), fold = 0.62 * sin(x * 0.036 - y * 0.042 + warp * 0.85) + 0.38 * cos(x * 0.02 + y * 0.03);
    const at = clamp((1 - loose) * 1.55 + 0.2 + fold * 0.48 + b * 0.22, 0, 2), n = at < 1 ? 0 : 1, c = stops[n].map((v, k) => (v + (stops[n + 1][k] - v) * smooth(0, 1, at - n)) / 255);
    const grain = ROUGH * a * (0.048 + 0.058 * smooth(0.06, 0.55, 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2])), o = (j * w + w - 1 - i) * 4;
    c.forEach((v, k) => { px[o + k] = clamp(v + grain, 0, 1) * 255; }); px[o + 3] = smooth(0.015, 0.96, loose) * strength * 255;
  }
  return picture;
}
const made = {};
/** Draws it in `canvas` for the theme of now. Each of the two is made once. */
export function corner(canvas) { const dark = isDark(); canvas.width = W * DPR; canvas.height = H * DPR; canvas.getContext('2d').putImageData(made[dark] ??= wash(dark), 0, 0); }
