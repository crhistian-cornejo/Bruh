// The web twin of the two versions of a picture in Bruh (outputs/weigh.rs): one over the other, with a line that uncovers one or the
// other. It opens from the edge to the middle, which says by itself what the line does.
import { beat, clamp, glyph, make, move, rise, within, type Clock } from './motion-core';

export type Options = {
  /** The addresses of the two pictures: the older one is at the left. */
  before: string;
  after: string;
  /** What is said of each one. */
  first: string;
  second: string;
  /** 0 to 100: where the line is. */
  position: number;
  /** 0.4 to 3: how wide it is for its height. */
  ratio: number;
  /** 0 to 40px. */
  radius: number;
  /** 0 to 900ms that the line takes to get there when it is not dragged. */
  duration: number;
  motion: boolean;
};
const scene = (sky: string, sun: string, far: string, near: string) => `data:image/svg+xml,${encodeURIComponent(
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 400"><rect width="640" height="400" fill="${sky}"/><circle cx="430" cy="150" r="58" fill="${sun}"/><path d="M0 270 150 150 280 260 400 180 640 300V400H0Z" fill="${far}"/><path d="M0 330Q160 250 330 320T640 300V400H0Z" fill="${near}"/></svg>`)}`;
export const defaults: Options = {
  before: scene('#c9ccd1', '#eceef0', '#9a9ea5', '#6b7078'), after: scene('#f6b48f', '#fff1cf', '#a5628a', '#4a2f63'),
  first: 'v1', second: 'v2', position: 50, ratio: 1.6, radius: 14, duration: 420, motion: true,
};
function merge(kept: Options, next: Partial<Options>): Options {
  return {
    before: next.before ?? kept.before, after: next.after ?? kept.after, first: next.first ?? kept.first, second: next.second ?? kept.second,
    position: within(next.position, 0, 100, kept.position), ratio: within(next.ratio, 0.4, 3, kept.ratio), radius: within(next.radius, 0, 40, kept.radius),
    duration: within(next.duration, 0, 900, kept.duration), motion: next.motion ?? kept.motion,
  };
}

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial), held = false;
  const less = matchMedia('(prefers-reduced-motion: reduce)'), clock: Clock = { now: 0, still: false, until: 0 }, at = move(0);
  const face = () => { const e = document.createElement('img'); e.draggable = false; e.style.cssText = 'all:unset;position:absolute;inset:0;width:100%;height:100%;object-fit:cover;-webkit-user-drag:none'; return e; };
  const old = face(), fresh = face(), pill = 'position:absolute;bottom:10px;padding:3px 9px;border-radius:20px;background:#000000b3;color:#fff;font:600 12px/16px system-ui, sans-serif;letter-spacing:normal;';
  const left = make('span', `${pill}left:10px`), right = make('span', `${pill}right:10px`);
  left.dataset.part = 'first';
  right.dataset.part = 'second';
  const line = make('span', 'position:absolute;top:0;bottom:0;width:2px;margin-left:-1px;background:#fff;box-shadow:0 0 6px #0005');
  const knob = make('span', 'position:absolute;top:50%;display:grid;place-items:center;width:32px;height:32px;margin:-16px 0 0 -16px;border-radius:50%;background:#fff;color:#222;box-shadow:0 1px 6px #0006', glyph('M5.5 4.5 2 8l3.5 3.5M10.5 4.5 14 8l-3.5 3.5M2.5 8h11', 16));
  const root = make('div', '', fresh, old, left, right, line, knob);
  root.tabIndex = 0;
  root.setAttribute('role', 'slider');
  root.setAttribute('aria-valuemin', '0');
  root.setAttribute('aria-valuemax', '100');
  host.append(root);

  function paint() {
    const share = at.at(clock), w = root.clientWidth, x = w * share;
    old.style.clipPath = `inset(0 ${(1 - share) * 100}% 0 0)`;
    line.style.left = knob.style.left = `${x}px`;
    // Each name goes out before the line reaches it.
    left.style.opacity = String(clamp((x - left.offsetWidth - 24) / 16));
    right.style.opacity = String(clamp((w - x - right.offsetWidth - 24) / 16));
  }
  function tick(dt: number) { clock.now += dt; paint(); return clock.now < clock.until; }
  const loop = beat(root, tick);
  function go(to: number, seconds: number) {
    clock.still = !options.motion || less.matches;
    if (seconds) at.to(to, seconds, rise, clock); else at.jump(to);
    root.setAttribute('aria-valuenow', String(Math.round(to * 100)));
    root.setAttribute('aria-valuetext', `${Math.round(to * 100)}% ${options.first}`);
    paint();
    loop.wake();
  }
  function choose(share: number, seconds: number) {
    options = { ...options, position: Math.round(clamp(share) * 100) };
    go(seconds ? options.position / 100 : clamp(share), seconds);
  }
  const tell = () => root.dispatchEvent(new CustomEvent<number>('change', { bubbles: true, composed: true, detail: options.position }));
  const share = (e: PointerEvent) => { const b = root.getBoundingClientRect(); return (e.clientX - b.left) / b.width; };
  root.onpointerdown = (e) => {
    if (e.button) return;
    held = true;
    try { root.setPointerCapture(e.pointerId); } catch { /* A pointer that is not a real one cannot be captured. */ }
    choose(share(e), 0.22);
  };
  root.onpointermove = (e) => { if (held) choose(share(e), 0); };
  root.onpointerup = root.onpointercancel = () => { if (held) { held = false; tell(); } };
  root.onkeydown = (e) => {
    const to = { ArrowLeft: options.position - 5, ArrowDown: options.position - 5, ArrowRight: options.position + 5, ArrowUp: options.position + 5, Home: 0, End: 100 }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    choose(to / 100, 0.18);
    tell();
  };
  root.onfocus = () => { root.style.outline = root.matches(':focus-visible') ? '2px solid currentColor' : 'none'; };
  root.onblur = () => { root.style.outline = 'none'; };
  function look() {
    root.style.cssText = `all:unset;box-sizing:border-box;display:block;position:relative;width:min(520px, 100% - 32px);aspect-ratio:${options.ratio};max-height:100%;overflow:hidden;border-radius:${options.radius}px;outline-offset:3px;cursor:col-resize;touch-action:pan-y;user-select:none;-webkit-user-select:none;-webkit-tap-highlight-color:transparent`;
    if (old.src !== options.before) old.src = options.before;
    if (fresh.src !== options.after) fresh.src = options.after;
    old.alt = left.textContent = options.first;
    fresh.alt = right.textContent = options.second;
    root.setAttribute('aria-label', `Compare ${options.first} and ${options.second}`);
    paint();
  }
  const sizes = new ResizeObserver(paint);
  sizes.observe(root);
  look();
  go(options.position / 100, options.duration / 1000);
  return {
    update(next: Partial<Options>) {
      const was = options;
      options = merge(options, next);
      look();
      if (was.position !== options.position) go(options.position / 100, held ? 0 : options.duration / 1000);
    },
    destroy() { loop.drop(); sizes.disconnect(); root.remove(); },
  };
}
