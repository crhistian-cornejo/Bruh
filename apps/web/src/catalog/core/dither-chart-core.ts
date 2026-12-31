// The web twin of the charts of Bruh (cards/{grain,chart}.rs): bars filled with dots in the order of Bayer, dense at the end that says
// the figure and loose towards the base. The end is drawn whole, so the measure is read as well as on a plain bar.
import { beat, clamp, ink, make, mix, move, rise, within, type Clock, type Move } from './motion-core';

export type Bar = { label: string; value: number };
export type Options = {
  title: string;
  data: Bar[];
  /** Goes after each figure. */
  unit: string;
  color: string;
  /** 100 to 320px, of the bars. */
  height: number;
  /** 2 to 8px that each dot and its air take. */
  cell: number;
  /** 20 to 100: how much of its room a dot takes, in percent. */
  dot: number;
  /** 0 to 12px, at the end of the bars. */
  radius: number;
  /** 0 to 2000ms that they take to grow. */
  duration: number;
  motion: boolean;
};
export const defaults: Options = {
  title: 'Jobs finished', data: [{ label: 'Mon', value: 18 }, { label: 'Tue', value: 26 }, { label: 'Wed', value: 22 }, { label: 'Thu', value: 41 }, { label: 'Fri', value: 37 }, { label: 'Sat', value: 12 }],
  unit: '', color: '#8b6cf0', height: 150, cell: 3, dot: 67, radius: 2, duration: 700, motion: true,
};
/** The order in which the dots of each eight by eight come as it gets denser. */
const BAYER = (() => {
  let m = [[0]];
  for (let n = 1; n < 8; n *= 2) m = Array.from({ length: n * 2 }, (_, y) => Array.from({ length: n * 2 }, (_, x) => 4 * m[y % n][x % n] + [[0, 2], [3, 1]][y < n ? 0 : 1][x < n ? 0 : 1]));
  return m.map((row) => row.map((v) => (v + 0.5) / 64));
})();
const CAP = 3, HEAD = 18, LATE = 0.05;

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    title: next.title ?? kept.title, data: next.data ?? kept.data, unit: next.unit ?? kept.unit, color: next.color !== undefined && CSS.supports('color', next.color) ? next.color : kept.color,
    height: within(next.height, 100, 320, kept.height), cell: Math.round(within(next.cell, 2, 8, kept.cell)), dot: within(next.dot, 20, 100, kept.dot),
    radius: within(next.radius, 0, 12, kept.radius), duration: within(next.duration, 0, 2000, kept.duration), motion: next.motion ?? kept.motion,
  };
}

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial), near = -1, starts: number[] = [], tall: Move[] = [], lit: Move[] = [];
  const less = matchMedia('(prefers-reduced-motion: reduce)'), clock: Clock = { now: 0, still: false, until: 0 };
  const canvas = document.createElement('canvas'), pen = canvas.getContext('2d');
  canvas.setAttribute('aria-hidden', 'true');
  const title = make('figcaption', 'display:block;font-weight:600;font-size:14px;line-height:20px;padding-bottom:10px'), over = make('div', 'position:absolute;inset:0;display:flex'), names = make('div', 'display:flex;padding-top:7px');
  const root = make('figure', '', title, make('div', 'display:block;position:relative', canvas, over), names);
  root.setAttribute('role', 'img');
  host.append(root);

  function draw() {
    const w = canvas.clientWidth, h = options.height + HEAD, dpr = Math.min(3, window.devicePixelRatio || 1), { data, cell, radius } = options;
    if (!pen || !w || !data.length) return;
    const [wide, high] = [Math.round(w * dpr), Math.round(h * dpr)];
    if (canvas.width !== wide || canvas.height !== high) { canvas.width = wide; canvas.height = high; }
    pen.setTransform(dpr, 0, 0, dpr, 0, 0);
    pen.clearRect(0, 0, w, h);
    const slot = w / data.length, thick = Math.max(cell, Math.floor((slot * 0.72) / cell) * cell), side = (cell * options.dot) / 100, air = (cell - side) / 2;
    const text = getComputedStyle(canvas).color;
    data.forEach((bar, n) => {
      const long = tall[n].at(clock) * options.height, x = Math.round((n + 0.5) * slot - thick / 2), y = h - long, dim = near < 0 ? 1 : mix(0.45, 1, lit[n].at(clock));
      if (long < 0.5) return;
      pen.fillStyle = options.color;
      const slab = (alpha: number, deep: number) => { pen.globalAlpha = alpha * dim; pen.beginPath(); const r = Math.min(radius, thick / 2, long); pen.roundRect(x, y, thick, deep, [r, r, 0, 0]); pen.fill(); };
      pen.save();
      pen.beginPath();
      const r = Math.min(radius, thick / 2, long);
      pen.roundRect(x, y, thick, long, [r, r, 0, 0]);
      pen.clip();
      slab(0.2, long);
      pen.globalAlpha = dim;
      for (let row = 0; CAP + row * cell < long; row++) {
        const down = CAP + row * cell, much = 1 - 0.72 * ((down + cell / 2) / long);
        for (let col = 0; col * cell < thick; col++) if (much > BAYER[row % 8][col % 8]) pen.fillRect(x + col * cell + air, y + down + air, side, side);
      }
      pen.fillRect(x, y, thick, Math.min(CAP, long));
      pen.restore();
      pen.globalAlpha = clamp(tall[n].at(clock) * 4) * (near < 0 ? 0.8 : mix(0.35, 1, lit[n].at(clock)));
      pen.fillStyle = text;
      pen.font = '600 12px system-ui, sans-serif';
      pen.textAlign = 'center';
      // The figure is counted as the bar grows.
      const share = tall[n].goal() ? clamp(tall[n].at(clock) / tall[n].goal()) : 1, whole = Number.isInteger(bar.value);
      pen.fillText(`${whole ? Math.round(bar.value * share) : (bar.value * share).toFixed(1)}${options.unit}`, (n + 0.5) * slot, y - 6);
      pen.globalAlpha = 1;
    });
  }
  function grow() {
    const { data, duration } = options, most = Math.max(...data.map((b) => b.value), 0) || 1;
    tall.forEach((bar, n) => { if (n < data.length && clock.now >= (starts[n] ?? 0)) bar.to(Math.max(0, data[n].value) / most, duration / 1000, rise, clock); });
  }
  function tick(dt: number) {
    clock.now += dt;
    grow();
    draw();
    return clock.now < clock.until || starts.some((s) => s > clock.now);
  }
  const loop = beat(root, tick);
  function look(again: boolean) {
    const { data, unit } = options;
    clock.still = !options.motion || less.matches;
    root.style.cssText = 'all:unset;box-sizing:border-box;display:block;width:min(440px, 100% - 40px);font-family:system-ui, sans-serif;letter-spacing:normal;text-align:start';
    canvas.style.cssText = `display:block;width:100%;height:${options.height + HEAD}px`;
    title.textContent = options.title;
    title.style.display = options.title ? 'block' : 'none';
    root.setAttribute('aria-label', `${options.title}: ${data.map((b) => `${b.label} ${b.value}${unit}`).join(', ')}`);
    if (again) {
      // New bars come up one after the other; the ones that were there go from their height to the next.
      const were = tall.length;
      tall = data.map((_, n) => tall[n] ?? move(0));
      lit = data.map((_, n) => lit[n] ?? move(0));
      starts = data.map((_, n) => (n < were || clock.still ? 0 : clock.now + (n - were) * LATE));
      names.replaceChildren(...data.map((b) => make('span', `flex:1;min-width:0;text-align:center;font-size:12px;line-height:16px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;color:${ink(70)}`, b.label)));
      over.replaceChildren(...data.map((_, n) => {
        const hit = make('span', 'flex:1');
        hit.dataset.bar = String(n + 1);
        hit.onpointerover = () => point(n);
        return hit;
      }));
      over.onpointerleave = () => point(-1);
    }
    loop.wake();
  }
  function point(n: number) {
    near = n;
    lit.forEach((l, i) => l.to(+(i === n), 0.2, rise, clock));
    loop.wake();
  }
  const sizes = new ResizeObserver(() => loop.wake()), again = () => look(false);
  sizes.observe(root);
  less.addEventListener('change', again);
  look(true);
  return {
    update(next: Partial<Options>) {
      const was = options;
      options = merge(options, next);
      look(JSON.stringify(was.data) !== JSON.stringify(options.data));
    },
    destroy() { loop.drop(); sizes.disconnect(); less.removeEventListener('change', again); root.remove(); },
  };
}
