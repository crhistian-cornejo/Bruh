// What moves while something is at work, as the app draws it: the matrix of five by five (speech/matrix.rs), the bar of the
// subagents (crew/loom.rs) and the light over what is being read (live_code/paint.rs). One clock for all of them, that only
// goes while one of them is in sight.
export const calm = matchMedia('(prefers-reduced-motion: reduce)');
export const isDark = () => document.documentElement.dataset.theme === 'dark';
const mix = (a, b, t) => a + (b - a) * t;
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const ease = (t) => (t < 0.5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2);
const DPR = 2, FPS = 24;

const all = new Map();
let frame = 0, last = 0;
const seen = new IntersectionObserver((list) => { for (const e of list) { const it = all.get(e.target); if (it) { it.near = e.isIntersecting; if (it.near) { it.draw(performance.now() / 1000); wake(); } } } }, { rootMargin: '80px' });
function beat(now) {
  frame = 0;
  if (document.hidden) return;
  if (now - last >= 1000 / FPS - 2) {
    last = now;
    for (const [canvas, it] of all) {
      if (!canvas.isConnected) { if (it.was) drop(canvas); continue; }
      it.was = true;
      if (it.near && it.lives()) it.draw(now / 1000);
    }
  }
  for (const it of all.values()) if (it.near && it.lives()) { wake(); break; }
}
const wake = () => { if (!frame && !document.hidden) frame = requestAnimationFrame(beat); };
const drop = (canvas) => { seen.unobserve(canvas); all.delete(canvas); };
document.addEventListener('visibilitychange', wake);
new MutationObserver(() => { for (const it of all.values()) if (it.near) it.draw(performance.now() / 1000); }).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
function join(canvas, draw, lives = () => !calm.matches) { all.set(canvas, { draw, lives, near: false, was: false }); seen.observe(canvas); return { wake, drop: () => drop(canvas), draw: () => draw(performance.now() / 1000) }; }

// MARK: The matrix
const SHAPES = {
  think: [31, 31, 31, 31, 31], read: [31, 0, 31, 0, 31], search: [14, 17, 17, 17, 14], edit: [31, 31, 14, 14, 4],
  run: [21, 10, 21, 10, 21], help: [27, 27, 0, 27, 27], wait: [4, 14, 31, 14, 4],
};
const HUES = { // Over a dark ground they shine; over a light one they are deeper.
  think: [[167, 139, 250, 240, 171, 252], [124, 58, 237, 192, 132, 252]], read: [[45, 212, 191, 167, 243, 208], [13, 148, 136, 94, 201, 168]],
  search: [[163, 230, 53, 253, 230, 138], [90, 154, 10, 181, 201, 58]], edit: [[244, 114, 182, 253, 164, 175], [219, 39, 119, 247, 143, 179]],
  run: [[251, 122, 92, 253, 186, 116], [226, 80, 47, 249, 160, 90]], help: [[232, 121, 249, 196, 181, 253], [176, 38, 211, 159, 140, 245]],
  wait: [[251, 191, 36, 253, 230, 138], [201, 130, 0, 242, 193, 75]],
};
const SIDE = 2.5, DOT = 1.65, CROSS = 1.9, LONG = 14, LEAD = 5.2, PALE = 0.55, TURN = 0.26, TRAIL = 0.18;
/** Goes from one shape to the next, from its first corner to the last. */
export function matrix(canvas, shape = 'think') {
  const size = SIDE * 5, pen = canvas.getContext('2d');
  canvas.width = canvas.height = size * DPR; canvas.style.width = canvas.style.height = `${size}px`;
  let from = null, at = 0;
  const there = (n, s) => (SHAPES[s][n / 5 | 0] >> (4 - n % 5)) & 1;
  const dot = (n, now) => {
    const hues = HUES[shape][isDark() ? 0 : 1], to = there(n, shape);
    if (!from) return { there: to, hues };
    const t = ease(clamp((now - at - TRAIL * ((n / 5 | 0) + n % 5) / 8) / TURN)), was = from[n];
    return { there: mix(was.there, to, t), hues: hues.map((v, i) => mix(was.hues[i], v, t)) };
  };
  const draw = (now) => {
    pen.setTransform(DPR, 0, 0, DPR, 0, 0); pen.clearRect(0, 0, size, size);
    for (let n = 0; n < 25; n++) {
      const d = dot(n, now); if (d.there < 0.01) continue;
      const diagonal = (n / 5 | 0) + n % 5, turn = now / CROSS % 1;
      const full = 0.5 + 0.5 * Math.cos(Math.PI * 2 * (calm.matches ? diagonal / LONG : turn - (diagonal - LEAD) / LONG));
      const c = [0, 1, 2].map((i) => mix(d.hues[i + 3], d.hues[i], full) | 0);
      const s = DOT * d.there, x = (n % 5 + 0.5) * SIDE - s / 2, y = ((n / 5 | 0) + 0.5) * SIDE - s / 2;
      pen.fillStyle = `rgb(${c.join(' ')} / ${mix(PALE, 1, full) * d.there})`; pen.fillRect(x, y, s, s);
    }
  };
  const life = join(canvas, draw);
  return { set(next) { if (next === shape) return; const now = performance.now() / 1000; from = Array.from({ length: 25 }, (_, n) => dot(n, now)); at = now; shape = next; if (calm.matches) { from = null; life.draw(); } }, drop: life.drop };
}

// MARK: The bar of the subagents
const BAYER = [0, 32, 8, 40, 2, 34, 10, 42, 48, 16, 56, 24, 50, 18, 58, 26, 12, 44, 4, 36, 14, 46, 6, 38, 60, 28, 52, 20, 62, 30, 54, 22, 3, 35, 11, 43, 1, 33, 9, 41, 51, 19, 59, 27, 49, 17, 57, 25, 15, 47, 7, 39, 13, 45, 5, 37, 63, 31, 55, 23, 61, 29, 53, 21];
export const bayer = (x, y) => (BAYER[(y & 7) * 8 + (x & 7)] + 0.5) / 64;
/** What is done is solid; what is under way, dots that thin out and sway while somebody works. */
export function loom(canvas) {
  const pen = canvas.getContext('2d', { willReadFrequently: false });
  let to = [0, 1], now = [0, 1], was = 0, w = 0, h = 0, picture;
  const size = () => { w = Math.round(canvas.clientWidth * DPR); h = Math.round(canvas.clientHeight * DPR); if (w && h) { canvas.width = w; canvas.height = h; picture = pen.createImageData(w, h); } };
  const sizes = new ResizeObserver(() => { size(); draw(performance.now() / 1000); });
  sizes.observe(canvas);
  function draw(t) {
    if (!w || !h) return;
    const dt = Math.min(0.1, was ? t - was : 0); was = t;
    const k = calm.matches || document.hidden ? 1 : 1 - Math.exp(-dt * 7);
    now = now.map((v, i) => { v += (to[i] - v) * k; return Math.abs(v - to[i]) < 0.002 ? to[i] : v; });
    const dark = isDark(), green = dark ? [0x30, 0xd1, 0x58] : [0x34, 0xc7, 0x59], ink = dark ? 255 : 20, px = picture.data;
    for (let i = 0; i < px.length; i += 4) { px[i] = px[i + 1] = px[i + 2] = ink; px[i + 3] = 28; }
    const put = (x, y) => { if (x < w && y < h) { const i = (y * w + x) * 4; [px[i], px[i + 1], px[i + 2]] = green; px[i + 3] = 255; } };
    const done = Math.round(now[0] * w), end = (now[0] + now[1]) * w, cell = 4, dot = 3;
    for (let y = 0; y < h; y++) for (let x = 0; x < done; x++) put(x, y);
    if (now[1] > 0.002) for (let i = done / cell | 0; i * cell < end; i++) {
      const x = i * cell, u = clamp((x - done) / Math.max(1, end - done));
      const swell = calm.matches ? 0 : 0.2 * Math.sin(x / DPR / 9 + t * 3.1) * (1 - u * 0.5);
      const full = 0.98 * (1 - u) ** 1.25 + 0.07 + swell * (1 - (1 - u) ** 8);
      if (x + 1 >= done) for (let j = 0; j < Math.ceil(h / cell); j++) if (full > bayer(i, j)) for (let a = 0; a < dot; a++) for (let b = 0; b < dot; b++) put(x + a, j * cell + b);
    }
    pen.putImageData(picture, 0, 0);
  }
  const life = join(canvas, draw, () => !calm.matches && (to[1] > 0 || now[0] !== to[0] || now[1] !== to[1]));
  return { set(done, works) { to = [done, works]; if (calm.matches || document.hidden) { if (!w) size(); life.draw(); } life.wake(); }, drop() { sizes.disconnect(); life.drop(); } };
}

// MARK: The light over what is being read
/** A wave with no edge that leaves its trail behind. `state` says where it is, how fast and how strong: it is read at each frame. */
export function light(canvas, state) {
  const W = 180, H = 100, pen = canvas.getContext('2d'); canvas.width = W; canvas.height = H;
  const picture = pen.createImageData(W, H);
  return join(canvas, (t) => {
    const s = state(), tall = canvas.clientHeight || 198, unit = tall / H, ink = isDark() ? [150, 214, 176] : [58, 84, 52], px = picture.data;
    const long = clamp(tall * 0.42, 60, 240), short = long * 0.3, high = clamp(tall * 0.022, 5, 16);
    const above = short + (long - short) * Math.max(0, s.speed), below = short + (long - short) * Math.max(0, -s.speed);
    for (let x = 0; x < W; x++) {
      const u = x / W, y0 = s.down + high * (Math.sin(u * 5.2 + t * 1.5) + 0.55 * Math.sin(u * 9.1 - t * 1.1));
      const peak = s.strong * (0.2 + 0.05 * Math.sin(u * 6.3 - t * 0.9)) * (isDark() ? 1.35 : 1.2);
      for (let y = 0; y < H; y++) { const away = y * unit - y0, a = away < 0 ? 1 + away / above : 1 - away / below, i = (y * W + x) * 4; [px[i], px[i + 1], px[i + 2]] = ink; px[i + 3] = a > 0 ? a * peak * 255 : 0; }
    }
    pen.putImageData(picture, 0, 0);
  }, () => !calm.matches && state().strong > 0.01);
}

// MARK: The end of a conversation
/** Goes to the end of `el` and stays there while it grows, unless somebody went up to read. */
export function tail(el) {
  let frame = 0, held = false, until = 0, touch = 0; const gap = () => el.scrollHeight - el.clientHeight - el.scrollTop;
  el.addEventListener('wheel', (e) => { if (e.deltaY < 0 && el.scrollTop > 0) held = true; }, { passive: true });
  el.addEventListener('touchstart', (e) => { touch = e.touches[0].clientY; }, { passive: true }); el.addEventListener('touchmove', (e) => { if (e.touches[0].clientY > touch + 4) held = true; }, { passive: true });
  el.addEventListener('scroll', () => { if (held && gap() < 6) held = false; }, { passive: true });
  const step = (now) => { frame = 0; if (held || !el.isConnected) return; const far = gap(); if (far > 0.5) el.scrollTop += Math.max(1, far * 0.17); if (far > 1 || now < until) frame = requestAnimationFrame(step); };
  return (ms = 0) => { if (ms === true) held = false; if (calm.matches || ms === 'now') { el.scrollTop = el.scrollHeight; return; } until = Math.max(until, performance.now() + (+ms || 120)); if (!frame) frame = requestAnimationFrame(step); };
}
