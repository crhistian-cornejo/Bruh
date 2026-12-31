// The web twin of apps/desktop/src/speech/matrix.rs: five by five dots that say what an agent is at. There is one matrix, with one
// gradient that crosses it on the diagonal; what is being done only chooses which dots are there and their colour, and they change
// into the next form from the first corner to the last.
import { beat, clamp, easeInOut, isDark, make, mix, SCHEME, within, type Clock } from './motion-core';

export type State = 'thinking' | 'reading' | 'searching' | 'making' | 'running' | 'helping' | 'waiting' | 'packing';
export type Options = {
  /** thinking, reading, searching, making, running, helping, waiting or packing; `all` shows the eight. */
  state: State | 'all';
  /** Beside the dots. Empty says the name of the state; it is not said in `all`. */
  label: string;
  /** 10 to 96px. The one of the app is 12.5. */
  size: number;
  /** 600 to 5000ms the gradient takes to cross it. */
  duration: number;
  /** 30 to 100: how large each dot is, in percent of its room. */
  dot: number;
  /** 0 to 100: how round a dot is, in percent. */
  round: number;
  motion: boolean;
};
export const defaults: Options = { state: 'all', label: '', size: 40, duration: 1900, dot: 66, round: 100, motion: true };

/** The dots that are there, a row in each number, and the two colours of the gradient over dark and over light. */
const FORMS: Record<State, [rows: number[], dark: string[], light: string[]]> = {
  thinking: [[0b11111, 0b11111, 0b11111, 0b11111, 0b11111], ['a78bfa', 'f0abfc'], ['7c3aed', 'c084fc']],
  reading: [[0b11111, 0b00000, 0b11111, 0b00000, 0b11111], ['2dd4bf', 'a7f3d0'], ['0d9488', '5ec9a8']],
  searching: [[0b01110, 0b10001, 0b10001, 0b10001, 0b01110], ['a3e635', 'fde68a'], ['5a9a0a', 'b5c93a']],
  making: [[0b11111, 0b11111, 0b01110, 0b01110, 0b00100], ['f472b6', 'fda4af'], ['db2777', 'f78fb3']],
  running: [[0b10101, 0b01010, 0b10101, 0b01010, 0b10101], ['fb7a5c', 'fdba74'], ['e2502f', 'f9a05a']],
  helping: [[0b11011, 0b11011, 0b00000, 0b11011, 0b11011], ['e879f9', 'c4b5fd'], ['b026d3', '9f8cf5']],
  waiting: [[0b00100, 0b01110, 0b11111, 0b01110, 0b00100], ['fbbf24', 'fde68a'], ['c98200', 'f2c14b']],
  packing: [[0b11111, 0b01110, 0b00100, 0b01110, 0b11111], ['b4b0d8', 'e4dff5'], ['6f6a99', 'b3aecf']],
};
export const states = Object.keys(FORMS) as State[];
/** What a dot takes to come or go, and how much later the last diagonal starts than the first. */
const TURN = 0.26, TRAIL = 0.18;
/** The diagonals of the gradient, more than the nine of the matrix; the last corner is full as the shine enters the words beside it. */
const LONG = 14, LEAD = 5.2;
/** What is left of a dot at the pale end. */
const PALE = 0.55;

const hues = (form: State, dark: boolean) => FORMS[form][dark ? 1 : 2].flatMap((c) => [0, 2, 4].map((n) => parseInt(c.slice(n, n + 2), 16)));

/** The dots, on a canvas with `SCHEME` in its style and on a clock of whoever shows them. */
export function matrix(canvas: HTMLCanvasElement, first: State = 'thinking') {
  const pen = canvas.getContext('2d');
  let form = first, from: { there: number; hues: number[] }[] | null = null, at = 0;
  const seen = (n: number, now: number, dark: boolean) => {
    const row = Math.floor(n / 5), col = n % 5, there = (FORMS[form][0][row] >> (4 - col)) & 1, own = hues(form, dark);
    if (!from) return { there, hues: own };
    const t = easeInOut(clamp((now - at - (TRAIL * (row + col)) / 8) / TURN));
    return { there: mix(from[n].there, there, t), hues: own.map((v, i) => mix(from![n].hues[i], v, t)) };
  };
  return {
    set(next: State, clock: Clock) {
      if (next === form) return;
      // It leaves from what is seen, so another change can cut it short.
      const dark = isDark(canvas);
      from = clock.still ? null : Array.from({ length: 25 }, (_, n) => seen(n, clock.now, dark));
      [form, at] = [next, clock.now];
    },
    draw(clock: Clock, { duration = 1900, dot = 66, round = 100 } = {}) {
      const side = canvas.clientWidth, dpr = Math.min(3, window.devicePixelRatio || 1), room = side / 5;
      if (!pen || !side) return;
      const real = Math.round(side * dpr);
      if (canvas.width !== real) canvas.width = canvas.height = real;
      const dark = isDark(canvas);
      pen.setTransform(dpr, 0, 0, dpr, 0, 0);
      pen.clearRect(0, 0, side, side);
      for (let n = 0; n < 25; n++) {
        const { there, hues: own } = seen(n, clock.now, dark), row = Math.floor(n / 5), col = n % 5;
        if (there < 0.01) continue;
        const turn = clock.still ? (row + col) / LONG : ((clock.now * 1000) / duration) % 1 - (row + col - LEAD) / LONG;
        const full = 0.5 + 0.5 * Math.cos(Math.PI * 2 * turn);
        // A dot grows as it comes, instead of only getting lighter.
        const wide = room * (dot / 100) * mix(0.4, 1, there);
        pen.fillStyle = `rgb(${[0, 1, 2].map((i) => Math.round(mix(own[i + 3], own[i], full))).join(' ')} / ${there * mix(PALE, 1, full)})`;
        pen.beginPath();
        pen.roundRect((col + 0.5) * room - wide / 2, (row + 0.5) * room - wide / 2, wide, wide, (wide / 2) * (round / 100));
        pen.fill();
      }
    },
  };
}

function merge(kept: Options, next: Partial<Options>): Options {
  return {
    state: next.state !== undefined && (next.state === 'all' || states.includes(next.state)) ? next.state : kept.state, label: next.label ?? kept.label,
    size: within(next.size, 10, 96, kept.size), duration: within(next.duration, 600, 5000, kept.duration),
    dot: within(next.dot, 30, 100, kept.dot), round: within(next.round, 0, 100, kept.round), motion: next.motion ?? kept.motion,
  };
}
const said = (state: string) => state[0].toUpperCase() + state.slice(1);

export function mount(host: HTMLElement, initial: Partial<Options> = {}) {
  let options = merge(defaults, initial);
  const less = matchMedia('(prefers-reduced-motion: reduce)');
  const clock: Clock = { now: 0, still: false, until: 0 };
  const root = make('div', '');
  host.append(root);
  let all: { form: ReturnType<typeof matrix>; face: HTMLElement; words: HTMLElement }[] = [];

  function cell(state: State) {
    const face = document.createElement('canvas');
    face.style.cssText = `display:block;flex:none;${SCHEME};transition:outline-color 1ms`;
    face.setAttribute('aria-hidden', 'true');
    const words = make('span', '');
    root.append(make('span', '', face, words));
    all.push({ form: matrix(face, state), face, words });
  }
  function look() {
    const { state, size, label } = options, many = state === 'all';
    if (all.length !== (many ? states.length : 1)) {
      root.replaceChildren();
      all = [];
      for (const one of many ? states : [state as State]) cell(one);
    }
    root.style.cssText = `all:unset;box-sizing:border-box;${many ? `display:grid;grid-template-columns:repeat(4, auto);gap:${Math.round(12 + size / 4)}px ${Math.round(8 + size / 3)}px;padding:8px` : 'display:block'}`;
    all.forEach(({ form, face, words }, n) => {
      const one = many ? states[n] : (state as State);
      form.set(one, clock);
      face.style.width = face.style.height = `${size}px`;
      face.parentElement!.style.cssText = `all:unset;box-sizing:border-box;display:flex;align-items:center;${many ? 'flex-direction:column;gap:9px' : `gap:${Math.round(6 + size / 8)}px`}`;
      words.style.cssText = `all:unset;font:500 ${many ? 12 : clamp(size * 0.62, 12, 34)}px/1.35 system-ui, sans-serif;letter-spacing:normal;white-space:nowrap;${many ? 'opacity:.72' : ''}`;
      words.textContent = many ? said(one) : label || said(one);
    });
    clock.still = !options.motion || less.matches;
    // One more turn, also at rest: what changed has to be painted.
    loop.wake();
  }
  function tick(dt: number) {
    clock.now += dt;
    for (const { form } of all) form.draw(clock, options);
    return !clock.still;
  }
  const loop = beat(root, tick), sizes = new ResizeObserver(() => loop.wake());
  root.addEventListener('transitionend', loop.wake);
  sizes.observe(root);
  less.addEventListener('change', look);
  look();
  return {
    update(next: Partial<Options>) { options = merge(options, next); look(); },
    destroy() { loop.drop(); sizes.disconnect(); less.removeEventListener('change', look); root.remove(); },
  };
}
