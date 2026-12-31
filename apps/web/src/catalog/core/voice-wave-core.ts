// The web twin of the wave of dictation in Bruh (typing/voice.rs): bars that travel to the left as the sound comes, and dots while
// there is none. Who listens says how loud it is; with nobody listening it can play a made up voice.
import { beat, clamp, isDark, make, mix, SCHEME, within } from './motion-core';

export type Options = {
  /** 0 to 100: how loud it is now. Update it as often as you hear. */
  level: number;
  /** A made up voice, in the place of `level`. */
  sample: boolean;
  /** 16 to 120px. */
  height: number;
  /** 1 to 8px. */
  bar: number;
  /** 1 to 8px between them. */
  gap: number;
  /** 40 to 300px a second. */
  speed: number;
  /** 0 to 8px. */
  radius: number;
  motion: boolean;
};
export const defaults: Options = { level: 0, sample: true, height: 26, bar: 3, gap: 2, speed: 125, radius: 2, motion: true };

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    level: within(next.level, 0, 100, kept.level), sample: next.sample ?? kept.sample, height: within(next.height, 16, 120, kept.height),
    bar: within(next.bar, 1, 8, kept.bar), gap: within(next.gap, 1, 8, kept.gap), speed: within(next.speed, 40, 300, kept.speed),
    radius: within(next.radius, 0, 8, kept.radius), motion: next.motion ?? kept.motion,
  };
}
/** Somebody who talks: syllables of different strength, words and a breath now and then. */
const voice = (t: number) => {
  const breath = clamp(Math.sin(t * 1.15) * 2.4 + 1.5), word = clamp(Math.sin(t * 4.3 + Math.sin(t * 0.7) * 2) * 1.6 + 0.7);
  return clamp(breath * word * (0.42 + 0.34 * Math.sin(t * 17.3) + 0.24 * Math.sin(t * 29.1 + 1)));
};

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial), now = 0;
  const less = matchMedia('(prefers-reduced-motion: reduce)');
  const canvas = document.createElement('canvas'), pen = canvas.getContext('2d');
  canvas.setAttribute('aria-hidden', 'true');
  const root = make('div', '', canvas);
  host.append(root);
  /** The bars, from the oldest: when each one was heard, and how loud. */
  let heard: { at: number; loud: number }[] = [];

  function draw() {
    const w = canvas.clientWidth, h = options.height, dpr = Math.min(3, window.devicePixelRatio || 1);
    if (!pen || !w) return;
    const [wide, tall] = [Math.round(w * dpr), Math.round(h * dpr)];
    if (canvas.width !== wide || canvas.height !== tall) { canvas.width = wide; canvas.height = tall; }
    const [dim, bright] = isDark(canvas) ? [[142, 142, 150], [246, 246, 250]] : [[152, 154, 162], [40, 40, 44]];
    pen.setTransform(dpr, 0, 0, dpr, 0, 0);
    pen.clearRect(0, 0, w, h);
    const { bar, gap, speed } = options, pitch = bar + gap;
    const mark = (x: number, high: number, loud: number, light: number) => {
      // Both ends fade out.
      const fade = clamp(Math.min(x / (w * 0.12), (w - x) / (w * 0.06)));
      pen.fillStyle = `rgb(${dim.map((v, i) => Math.round(mix(v, bright[i], loud))).join(' ')} / ${fade * light})`;
      pen.beginPath();
      pen.roundRect(x, (h - high) / 2, bar, high, Math.min(options.radius, bar / 2));
      pen.fill();
    };
    const first = heard[0]?.at ?? now;
    for (let x = w - ((now * speed) % pitch); x > -bar; x -= pitch) if (now - (w - x) / speed < first) mark(x, bar, 0, 0.48);
    for (const { at, loud } of heard) mark(w - (now - at) * speed, Math.max(bar, loud * h), clamp(0.22 + loud * 0.85), 1);
  }
  function tick(dt: number) {
    const still = !options.motion || less.matches, every = (options.bar + options.gap) / options.speed;
    if (still) {
      // At rest, one moment of it.
      now = 20;
      heard = Array.from({ length: Math.ceil(canvas.clientWidth / options.speed / every) }, (_, n) => ({ at: now - n * every, loud: options.sample ? voice(now - n * every) : options.level / 100 })).reverse();
    } else {
      now += dt;
      for (let last = heard.at(-1)?.at ?? now - every; last + every <= now; ) { last += every; heard.push({ at: last, loud: options.sample ? voice(last) : options.level / 100 }); }
      const seen = now - canvas.clientWidth / options.speed - 1;
      while (heard.length && heard[0].at < seen) heard.shift();
    }
    draw();
    // In silence it stops once the last bar went by.
    return !still && (options.sample || options.level > 0 || heard.some((b) => b.loud > 0.01));
  }
  const loop = beat(root, tick), sizes = new ResizeObserver(() => loop.wake());
  canvas.addEventListener('transitionend', loop.wake);
  sizes.observe(root);
  less.addEventListener('change', loop.wake);
  function look() {
    root.style.cssText = 'all:unset;box-sizing:border-box;display:block;width:min(420px, 100% - 32px)';
    canvas.style.cssText = `display:block;width:100%;height:${options.height}px;${SCHEME};transition:outline-color 1ms`;
    loop.wake();
  }
  look();
  return {
    update(next: Partial<Options>) { options = merge(options, next); look(); },
    destroy() { loop.drop(); sizes.disconnect(); less.removeEventListener('change', loop.wake); root.remove(); },
  };
}
