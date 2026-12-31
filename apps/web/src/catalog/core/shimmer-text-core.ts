// The web twin of the shimmer in crates/ui: one line of words with a soft light that crosses it, fading where it does not fit.
// It stands alone, so whoever copies this one file has the whole component.

export type Options = {
  text: string;
  /** 12 to 60px. */
  size: number;
  /** 600 to 5000ms for one pass of the light. */
  duration: number;
  /** 10 to 80: how far the light reaches each side of its centre, in percent of the line. */
  width: number;
  /** 25 to 80: how much of the words is seen away from the light, in percent. */
  dim: number;
  motion: boolean;
};

export const defaults: Options = { text: 'Thinking…', size: 36, duration: 1900, width: 38, dim: 42, motion: true };

const within = (value: number | undefined, low: number, high: number, kept: number) =>
  typeof value === 'number' && Number.isFinite(value) ? Math.min(high, Math.max(low, value)) : kept;

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    text: next.text ?? kept.text,
    size: within(next.size, 12, 60, kept.size),
    duration: within(next.duration, 600, 5000, kept.duration),
    width: within(next.width, 10, 80, kept.width),
    dim: within(next.dim, 25, 80, kept.dim),
    motion: next.motion ?? kept.motion,
  };
}

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial);
  const doc = host.ownerDocument, view = doc.defaultView ?? window;

  // `all: unset` keeps the page's own rules out and still inherits ink, type and colour scheme. The ink stays in `color`,
  // so the gradient can be made of it: only the fill of the letters is made clear.
  const words = doc.createElement('span');
  words.style.cssText = 'all:unset;display:inline-block;box-sizing:border-box;max-width:100%;min-width:0;overflow:hidden;white-space:nowrap;vertical-align:bottom;line-height:1.3';

  // How far through its pass the light is, from 0 to 1; kept while it rests, so it goes on where it was.
  let phase = 0.45;
  let last = 0;
  let frame = 0;
  let seen = typeof IntersectionObserver === 'undefined';
  let gone = false;
  const less = view.matchMedia('(prefers-reduced-motion: reduce)');
  const forced = view.matchMedia('(forced-colors: active)');
  const still = () => !options.motion || less.matches || forced.matches;

  function shine() {
    if (still()) {
      // At rest the words are whole, not dimmed.
      words.style.backgroundImage = 'none';
      words.style.setProperty('-webkit-text-fill-color', 'currentColor');
      return;
    }
    // From before the start to past the end.
    const centre = (-0.45 + 1.9 * phase) * 100, reach = options.width, dim = `color-mix(in srgb, currentColor ${options.dim}%, transparent)`;
    words.style.backgroundImage = `linear-gradient(90deg, ${dim} ${centre - reach}%, currentColor ${centre}%, ${dim} ${centre + reach}%)`;
    words.style.setProperty('-webkit-background-clip', 'text');
    words.style.backgroundClip = 'text';
    words.style.setProperty('-webkit-text-fill-color', 'transparent');
  }

  /** The last seventh of a line that does not fit fades away. */
  function fade() {
    const mask = words.scrollWidth > words.clientWidth + 1 ? 'linear-gradient(90deg, #000 86%, transparent)' : 'none';
    words.style.setProperty('-webkit-mask-image', mask);
    words.style.maskImage = mask;
  }

  function step(now: number) {
    frame = view.requestAnimationFrame(step);
    if (!last) { last = now; return; }
    // Thirty times a second is enough for a light this soft, and half the work.
    if (now - last < 1000 / 30 - 2) return;
    phase = (phase + (now - last) / options.duration) % 1;
    last = now;
    shine();
  }

  /** Runs only while it can be seen and is meant to move. */
  function run() {
    const goes = !still() && seen && !doc.hidden && options.text !== '';
    if (goes && !frame) {
      last = 0;
      frame = view.requestAnimationFrame(step);
    } else if (!goes && frame) {
      view.cancelAnimationFrame(frame);
      frame = 0;
    }
  }

  function draw() {
    words.textContent = options.text.replace(/\n/g, ' ');
    words.style.fontSize = `${options.size}px`;
    shine();
    fade();
    run();
  }

  const change = () => { shine(); run(); };
  less.addEventListener('change', change);
  forced.addEventListener('change', change);
  doc.addEventListener('visibilitychange', run);

  host.append(words);
  const watch = typeof IntersectionObserver === 'undefined' ? null : new IntersectionObserver((entries) => {
    seen = entries[entries.length - 1]?.isIntersecting ?? seen;
    run();
  });
  watch?.observe(words);
  const sizes = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(fade);
  sizes?.observe(words);
  draw();

  return {
    update(next: Partial<Options>) {
      if (gone) return;
      options = merge(options, next);
      draw();
    },
    destroy() {
      if (gone) return;
      gone = true;
      view.cancelAnimationFrame(frame);
      frame = 0;
      watch?.disconnect();
      sizes?.disconnect();
      less.removeEventListener('change', change);
      forced.removeEventListener('change', change);
      doc.removeEventListener('visibilitychange', run);
      words.remove();
    },
  };
}
