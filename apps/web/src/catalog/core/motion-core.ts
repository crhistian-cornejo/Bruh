// The movement of Bruh, shared by its components: the curves, numbers that move on a clock and a loop that rests when nothing does.
// The rules are the ones of crates/ui/src/motion.rs and of `live_code/reel.rs`.

export type Ease = (t: number) => number;
/** `cubic-bezier` as a function. */
export function curve(x1: number, y1: number, x2: number, y2: number): Ease {
  const at = (a: number, b: number, t: number) => 3 * (1 - t) ** 2 * t * a + 3 * (1 - t) * t * t * b + t ** 3;
  return (x) => {
    if (x <= 0) return 0;
    if (x >= 1) return 1;
    let low = 0, high = 1;
    for (let i = 0; i < 20; i++) { const t = (low + high) / 2; if (at(x1, x2, t) < x) low = t; else high = t; }
    return at(y1, y2, (low + high) / 2);
  };
}
/** The one movement of the work in Bruh: it leaves at once and takes its time to arrive. */
export const rise = curve(0.22, 1, 0.36, 1);
export const easeOut = curve(0, 0, 0.58, 1), easeIn = curve(0.42, 0, 1, 1), easeInOut = curve(0.42, 0, 0.58, 1);
export const mix = (a: number, b: number, t: number) => a + (b - a) * t;
export const clamp = (v: number, low = 0, high = 1) => Math.min(high, Math.max(low, v));
export const smooth = (t: number) => { const x = clamp(t); return x * x * (3 - 2 * x); };

/** In seconds. `still` is for who asked for less motion, and `until` when the last movement ends. */
export type Clock = { now: number; still: boolean; until: number };
/** A number that moves on a clock. With another goal half way it leaves from where it is seen. */
export function move(value: number) {
  let from = value, goal = value, start = 0, long = 0, ease = easeOut;
  const at = (c: Clock) => (long > 0 && c.now < start + long ? mix(from, goal, ease((c.now - start) / long)) : goal);
  const self = {
    at,
    goal: () => goal,
    over: (c: Clock) => c.now >= start + long,
    jump(to: number) { from = goal = to; long = 0; return self; },
    to(to: number, seconds: number, by: Ease, c: Clock) {
      if (to === goal) return self;
      [from, goal, start, long, ease] = [at(c), to, c.now, c.still ? 0 : seconds, by];
      c.until = Math.max(c.until, c.now + long);
      return self;
    },
  };
  return self;
}
export type Move = ReturnType<typeof move>;

/** A spring with no bounce that keeps its speed when its goal changes. */
export type Spring = { x: number; speed: number };
export function pull(s: Spring, goal: number, long: number, dt: number, still: boolean) {
  if (still) { s.x = goal; s.speed = 0; return; }
  const w = (Math.PI * 2) / long, off = s.x - goal, e = Math.exp(-w * dt), k = s.speed + w * off;
  s.x = goal + (off + k * dt) * e;
  s.speed = (s.speed - w * k * dt) * e;
  if (Math.abs(s.x - goal) < 0.05 && Math.abs(s.speed) < 0.5) { s.x = goal; s.speed = 0; }
}

/** Calls `tick` with the seconds that went by while it says there is more to do, `host` is in sight and the page is not hidden. */
export function beat(host: HTMLElement, tick: (dt: number) => boolean) {
  let frame = 0, last = 0, seen = typeof IntersectionObserver === 'undefined', gone = false;
  function step(at: number) {
    frame = 0;
    const dt = last ? Math.min(0.25, (at - last) / 1000) : 1 / 60;
    last = at;
    if (tick(dt)) frame = requestAnimationFrame(step); else last = 0;
  }
  function wake() {
    const goes = seen && !document.hidden && !gone;
    if (goes && !frame) { last = 0; frame = requestAnimationFrame(step); }
    if (!goes && frame) { cancelAnimationFrame(frame); frame = 0; }
  }
  const watch = seen ? null : new IntersectionObserver((all) => { seen = all[all.length - 1].isIntersecting; wake(); });
  watch?.observe(host);
  document.addEventListener('visibilitychange', wake);
  return { wake, drop() { gone = true; wake(); watch?.disconnect(); document.removeEventListener('visibilitychange', wake); } };
}

// MARK: What they are made of

export const within = (value: number | undefined, low: number, high: number, kept: number) => (typeof value === 'number' && Number.isFinite(value) ? clamp(value, low, high) : kept);
/** The ink of the words around, or some of it. */
export const ink = (share: number) => `color-mix(in srgb, currentColor ${share}%, transparent)`;
export type Rgb = [number, number, number];
export const rgb = (c: Rgb, alpha = 1) => `rgb(${c.join(' ')} / ${alpha})`;
/** Any colour CSS knows, in numbers. */
export function numbers(color: string, host: HTMLElement): Rgb {
  const was = host.style.color;
  host.style.color = color;
  const found = getComputedStyle(host).color.match(/[\d.]+/g)?.slice(0, 3).map(Number);
  host.style.color = was;
  return found?.length === 3 ? (found as Rgb) : [154, 123, 240];
}
/** Give it to what `isDark` will be asked about: `light-dark()` follows the scheme of the page or of any part of it. */
export const SCHEME = 'outline:0 solid light-dark(#000, #fff)';
export const isDark = (host: Element) => getComputedStyle(host).outlineColor === 'rgb(255, 255, 255)';

/** An element with nothing of the styles of the page. */
export function make(tag: string, css: string, ...inside: (Element | string)[]) {
  const e = document.createElement(tag);
  e.style.cssText = 'all:unset;box-sizing:border-box;' + css;
  e.append(...inside);
  return e;
}
/** An icon of one stroke, over 16 by 16. */
export function glyph(path: string, size: number) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), line = document.createElementNS('http://www.w3.org/2000/svg', 'path');
  svg.setAttribute('viewBox', '0 0 16 16');
  svg.setAttribute('aria-hidden', 'true');
  svg.style.cssText = `display:block;flex:none;width:${size}px;height:${size}px;fill:none;stroke:currentColor;stroke-width:1.2;stroke-linecap:round;stroke-linejoin:round`;
  line.setAttribute('d', path);
  svg.append(line);
  return svg;
}

/** The light of what is being read: a wave with no edge, that fades on both sides and leaves its trail behind. `down` is where it is,
 * `speed` from -1, up, to 1, `long` how far its trail reaches and `tall` how high its waves are. */
export function band(pen: CanvasRenderingContext2D, [w, high]: [number, number], { down, speed, strong, time, long, tall, color }: { down: number; speed: number; strong: number; time: number; long: number; tall: number; color: Rgb }) {
  // The trail is as long as the light is fast: where it turns it has none, so it never jumps from one side to the other.
  const short = long * 0.3, above = short + (long - short) * Math.max(0, speed), below = short + (long - short) * Math.max(0, -speed);
  pen.save();
  pen.beginPath();
  pen.rect(0, 0, w, high);
  pen.clip();
  for (let x = 0; x < w; x += 3) {
    const u = x / w, y = down + tall * (Math.sin(u * 5.2 + time * 1.5) + 0.55 * Math.sin(u * 9.1 - time * 1.1));
    const g = pen.createLinearGradient(0, y - above, 0, y + below);
    g.addColorStop(0, rgb(color, 0));
    g.addColorStop(above / (above + below), rgb(color, strong * (0.2 + 0.05 * Math.sin(u * 6.3 - time * 0.9))));
    g.addColorStop(1, rgb(color, 0));
    pen.fillStyle = g;
    pen.fillRect(x, y - above, 3, above + below);
  }
  pen.restore();
}
